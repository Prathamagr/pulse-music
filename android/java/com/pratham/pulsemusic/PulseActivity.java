package com.pratham.pulsemusic;

import android.Manifest;
import android.app.AlertDialog;
import android.app.NativeActivity;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.ContentResolver;
import android.content.ContentUris;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.database.Cursor;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.provider.MediaStore;
import android.provider.OpenableColumns;
import android.util.DisplayMetrics;
import android.view.View;
import android.view.WindowInsets;
import android.widget.EditText;
import android.widget.Toast;

import org.json.JSONArray;
import org.json.JSONObject;

import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileOutputStream;
import java.io.InputStream;
import java.io.OutputStream;
import java.nio.charset.StandardCharsets;

public class PulseActivity extends NativeActivity {
    static {
        System.loadLibrary("pulse_android");
    }

    private static final int REQ_PERM_AUDIO = 1001;
    private static final int REQ_IMPORT_FILE = 1002;
    private static final int REQ_EXPORT_BACKUP = 1003;

    private static PulseActivity activeInstance;
    private final Handler mainHandler = new Handler(Looper.getMainLooper());
    private String pendingExportJson = null;
    private boolean backgroundPlayEnabled = true;

    // Native Rust callbacks
    private static native void nativeOnLibraryScanned(String json, int filteredShort, int filteredNonMp3);
    private static native void nativeOnPermissionDenied();
    private static native void nativeOnPlaybackState(boolean isPlaying, long posMs, long durMs, boolean completed);
    private static native void nativeOnMediaAction(int action);
    private static native void nativeOnSafeInsets(float topDp, float bottomDp);
    private static native void nativeOnImportLoaded(String filename, String payload);
    private static native void nativeOnImportError(String message);
    private static native void nativeOnTextPromptSubmitted(String text);
    private static native void nativeOnLifecycle(boolean isBackground);

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        activeInstance = this;
        super.onCreate(savedInstanceState);
        reportSafeInsets();
    }

    @Override
    protected void onResume() {
        super.onResume();
        activeInstance = this;
        reportSafeInsets();
        try {
            nativeOnLifecycle(false);
        } catch (Throwable ignored) {}
    }

    @Override
    protected void onPause() {
        super.onPause();
        try {
            nativeOnLifecycle(true);
        } catch (Throwable ignored) {}
        if (!backgroundPlayEnabled && PlaybackService.hasActivePlayer()) {
            pausePlayback();
        }
    }

    @Override
    protected void onDestroy() {
        if (activeInstance == this) {
            activeInstance = null;
        }
        super.onDestroy();
    }

    public static void dispatchPlaybackState(boolean isPlaying, long posMs, long durMs, boolean completed) {
        if (activeInstance != null) {
            try {
                nativeOnPlaybackState(isPlaying, posMs, durMs, completed);
            } catch (Throwable ignored) {}
        }
    }

    public static void dispatchMediaAction(int action) {
        if (activeInstance != null) {
            try {
                nativeOnMediaAction(action);
            } catch (Throwable ignored) {}
        }
    }

    private void reportSafeInsets() {
        mainHandler.post(() -> {
            try {
                View decor = getWindow().getDecorView();
                WindowInsets insets = decor.getRootWindowInsets();
                DisplayMetrics dm = getResources().getDisplayMetrics();
                float density = dm.density > 0 ? dm.density : 1f;
                float topDp = 24f;
                float bottomDp = 12f;
                if (insets != null) {
                    topDp = insets.getSystemWindowInsetTop() / density;
                    bottomDp = insets.getSystemWindowInsetBottom() / density;
                }
                nativeOnSafeInsets(topDp, bottomDp);
            } catch (Throwable ignored) {}
        });
    }

    // --- Called from Rust via JNI ---

    public void requestPermissionsAndScan() {
        mainHandler.post(() -> {
            if (Build.VERSION.SDK_INT >= 33) {
                boolean hasAudio = checkSelfPermission(Manifest.permission.READ_MEDIA_AUDIO)
                        == PackageManager.PERMISSION_GRANTED;
                boolean hasNotif = checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS)
                        == PackageManager.PERMISSION_GRANTED;
                if (!hasAudio) {
                    if (!hasNotif) {
                        requestPermissions(new String[]{
                                Manifest.permission.READ_MEDIA_AUDIO,
                                Manifest.permission.POST_NOTIFICATIONS
                        }, REQ_PERM_AUDIO);
                    } else {
                        requestPermissions(new String[]{Manifest.permission.READ_MEDIA_AUDIO}, REQ_PERM_AUDIO);
                    }
                    return;
                }
            } else {
                if (checkSelfPermission(Manifest.permission.READ_EXTERNAL_STORAGE)
                        != PackageManager.PERMISSION_GRANTED) {
                    requestPermissions(new String[]{Manifest.permission.READ_EXTERNAL_STORAGE}, REQ_PERM_AUDIO);
                    return;
                }
            }
            scanMediaStoreAsync();
        });
    }

    @Override
    public void onRequestPermissionsResult(int requestCode, String[] permissions, int[] grantResults) {
        super.onRequestPermissionsResult(requestCode, permissions, grantResults);
        if (requestCode == REQ_PERM_AUDIO) {
            boolean granted = false;
            if (grantResults != null && grantResults.length > 0) {
                for (int i = 0; i < permissions.length; i++) {
                    String perm = permissions[i];
                    if ((Manifest.permission.READ_MEDIA_AUDIO.equals(perm)
                            || Manifest.permission.READ_EXTERNAL_STORAGE.equals(perm))
                            && grantResults[i] == PackageManager.PERMISSION_GRANTED) {
                        granted = true;
                        break;
                    }
                }
            }
            if (granted) {
                scanMediaStoreAsync();
            } else {
                nativeOnPermissionDenied();
            }
        }
    }

    private void scanMediaStoreAsync() {
        new Thread(() -> {
            JSONArray arr = new JSONArray();
            int filteredShort = 0;
            int filteredNonMp3 = 0;

            String[] projection = new String[]{
                    MediaStore.Audio.Media._ID,
                    MediaStore.Audio.Media.DATA,
                    MediaStore.Audio.Media.DISPLAY_NAME,
                    MediaStore.Audio.Media.TITLE,
                    MediaStore.Audio.Media.ARTIST,
                    MediaStore.Audio.Media.ALBUM,
                    MediaStore.Audio.Media.DURATION,
                    MediaStore.Audio.Media.SIZE,
                    MediaStore.Audio.Media.DATE_ADDED,
                    MediaStore.Audio.Media.DATE_MODIFIED,
                    MediaStore.Audio.Media.MIME_TYPE
            };

            ContentResolver cr = getContentResolver();
            Cursor c = null;
            try {
                c = cr.query(
                        MediaStore.Audio.Media.EXTERNAL_CONTENT_URI,
                        projection,
                        MediaStore.Audio.Media.IS_MUSIC + "!=0 OR " + MediaStore.Audio.Media.DURATION + ">60000",
                        null,
                        MediaStore.Audio.Media.DATE_ADDED + " DESC"
                );
                if (c != null) {
                    int colId = c.getColumnIndex(MediaStore.Audio.Media._ID);
                    int colData = c.getColumnIndex(MediaStore.Audio.Media.DATA);
                    int colDisp = c.getColumnIndex(MediaStore.Audio.Media.DISPLAY_NAME);
                    int colTitle = c.getColumnIndex(MediaStore.Audio.Media.TITLE);
                    int colArtist = c.getColumnIndex(MediaStore.Audio.Media.ARTIST);
                    int colAlbum = c.getColumnIndex(MediaStore.Audio.Media.ALBUM);
                    int colDur = c.getColumnIndex(MediaStore.Audio.Media.DURATION);
                    int colSize = c.getColumnIndex(MediaStore.Audio.Media.SIZE);
                    int colAdded = c.getColumnIndex(MediaStore.Audio.Media.DATE_ADDED);
                    int colMod = c.getColumnIndex(MediaStore.Audio.Media.DATE_MODIFIED);
                    int colMime = c.getColumnIndex(MediaStore.Audio.Media.MIME_TYPE);

                    while (c.moveToNext()) {
                        long id = colId >= 0 ? c.getLong(colId) : 0;
                        String path = colData >= 0 ? safe(c.getString(colData)) : "";
                        String fname = colDisp >= 0 ? safe(c.getString(colDisp)) : "";
                        String mime = colMime >= 0 ? safe(c.getString(colMime)) : "";
                        long durMs = colDur >= 0 ? c.getLong(colDur) : 0;

                        boolean isMp3 = path.toLowerCase().endsWith(".mp3")
                                || fname.toLowerCase().endsWith(".mp3")
                                || "audio/mpeg".equalsIgnoreCase(mime);

                        if (!isMp3) {
                            filteredNonMp3++;
                            continue;
                        }
                        if (durMs <= 60000L) {
                            filteredShort++;
                            continue;
                        }

                        Uri uri = ContentUris.withAppendedId(MediaStore.Audio.Media.EXTERNAL_CONTENT_URI, id);
                        JSONObject obj = new JSONObject();
                        obj.put("path", path.isEmpty() ? uri.toString() : path);
                        obj.put("filename", fname.isEmpty() ? "track.mp3" : fname);
                        obj.put("title", colTitle >= 0 ? safe(c.getString(colTitle)) : "");
                        String artist = colArtist >= 0 ? safe(c.getString(colArtist)) : "";
                        if ("<unknown>".equalsIgnoreCase(artist)) artist = "";
                        obj.put("artist", artist);
                        String album = colAlbum >= 0 ? safe(c.getString(colAlbum)) : "";
                        if ("<unknown>".equalsIgnoreCase(album)) album = "";
                        obj.put("album", album);
                        obj.put("genre", "");
                        obj.put("duration_ms", durMs);
                        obj.put("size_bytes", colSize >= 0 ? c.getLong(colSize) : 0L);
                        obj.put("date_added", colAdded >= 0 ? c.getLong(colAdded) : 0L);
                        obj.put("date_modified", colMod >= 0 ? c.getLong(colMod) : 0L);
                        obj.put("content_uri", uri.toString());
                        arr.put(obj);
                    }
                }
            } catch (Throwable t) {
                t.printStackTrace();
            } finally {
                if (c != null) c.close();
            }

            final String payload = arr.toString();
            final int fShort = filteredShort;
            final int fNon = filteredNonMp3;
            nativeOnLibraryScanned(payload, fShort, fNon);
        }).start();
    }

    private static String safe(String s) {
        return s == null ? "" : s;
    }

    public void playTrack(
            String path,
            String contentUri,
            String title,
            String artist,
            String album,
            long durationMs,
            float speed,
            boolean backgroundPlay
    ) {
        this.backgroundPlayEnabled = backgroundPlay;
        Intent i = new Intent(this, PlaybackService.class);
        i.setAction(PlaybackService.ACTION_PLAY);
        i.putExtra("path", path);
        i.putExtra("uri", contentUri);
        i.putExtra("title", title);
        i.putExtra("artist", artist);
        i.putExtra("album", album);
        i.putExtra("duration", durationMs);
        i.putExtra("speed", speed);
        i.putExtra("bg", backgroundPlay);
        if (backgroundPlay && Build.VERSION.SDK_INT >= 26) {
            startForegroundService(i);
        } else {
            startService(i);
        }
    }

    public void pausePlayback() {
        if (PlaybackService.hasActivePlayer()) {
            Intent i = new Intent(this, PlaybackService.class);
            i.setAction(PlaybackService.ACTION_PAUSE);
            startService(i);
        }
    }

    public void resumePlayback() {
        Intent i = new Intent(this, PlaybackService.class);
        i.setAction(PlaybackService.ACTION_RESUME);
        startService(i);
    }

    public void stopPlayback() {
        Intent i = new Intent(this, PlaybackService.class);
        i.setAction(PlaybackService.ACTION_STOP);
        startService(i);
    }

    public void seekTo(long posMs) {
        Intent i = new Intent(this, PlaybackService.class);
        i.setAction(PlaybackService.ACTION_SEEK);
        i.putExtra("pos", posMs);
        startService(i);
    }

    public void setSpeed(float speed) {
        Intent i = new Intent(this, PlaybackService.class);
        i.setAction(PlaybackService.ACTION_SPEED);
        i.putExtra("speed", speed);
        startService(i);
    }

    public void setBackgroundPlay(boolean enabled) {
        this.backgroundPlayEnabled = enabled;
        Intent i = new Intent(this, PlaybackService.class);
        i.setAction(PlaybackService.ACTION_SET_BG);
        i.putExtra("bg", enabled);
        startService(i);
    }

    public void setEqualizer(boolean enabled, int b0, int b1, int b2, int b3, int b4, int bass) {
        Intent i = new Intent(this, PlaybackService.class);
        i.setAction(PlaybackService.ACTION_EQ);
        i.putExtra("enabled", enabled);
        i.putExtra("bands", new int[]{b0, b1, b2, b3, b4});
        i.putExtra("bass", bass);
        startService(i);
    }

    public void setNoisyPause(boolean enabled) {
        Intent i = new Intent(this, PlaybackService.class);
        i.setAction(PlaybackService.ACTION_NOISY);
        i.putExtra("enabled", enabled);
        startService(i);
    }

    public void openImportFilePicker() {
        mainHandler.post(() -> {
            Intent intent = new Intent(Intent.ACTION_OPEN_DOCUMENT);
            intent.addCategory(Intent.CATEGORY_OPENABLE);
            intent.setType("*/*");
            startActivityForResult(intent, REQ_IMPORT_FILE);
        });
    }

    public void openExportBackupPicker(String suggestedName, String jsonPayload) {
        this.pendingExportJson = jsonPayload;
        mainHandler.post(() -> {
            Intent intent = new Intent(Intent.ACTION_CREATE_DOCUMENT);
            intent.addCategory(Intent.CATEGORY_OPENABLE);
            intent.setType("application/json");
            intent.putExtra(Intent.EXTRA_TITLE, suggestedName);
            startActivityForResult(intent, REQ_EXPORT_BACKUP);
        });
    }

    @Override
    protected void onActivityResult(int requestCode, int resultCode, Intent data) {
        super.onActivityResult(requestCode, resultCode, data);
        if (resultCode != RESULT_OK || data == null || data.getData() == null) {
            return;
        }
        Uri uri = data.getData();
        if (requestCode == REQ_IMPORT_FILE) {
            new Thread(() -> handleImportUri(uri)).start();
        } else if (requestCode == REQ_EXPORT_BACKUP && pendingExportJson != null) {
            final String payload = pendingExportJson;
            pendingExportJson = null;
            new Thread(() -> {
                try (OutputStream os = getContentResolver().openOutputStream(uri)) {
                    if (os != null) {
                        os.write(payload.getBytes(StandardCharsets.UTF_8));
                        os.flush();
                    }
                    showToast("Backup exported!");
                } catch (Throwable t) {
                    showToast("Export failed: " + t.getMessage());
                }
            }).start();
        }
    }

    private void handleImportUri(Uri uri) {
        String fname = queryDisplayName(uri);
        String lower = fname.toLowerCase();
        try {
            if (lower.endsWith(".db") || lower.endsWith(".sqlite") || lower.endsWith(".sqlite3")) {
                File tmp = new File(getCacheDir(), "xiaomi_import_tmp.db");
                try (InputStream is = getContentResolver().openInputStream(uri);
                     FileOutputStream fos = new FileOutputStream(tmp)) {
                    if (is == null) {
                        nativeOnImportError("Unable to open database stream.");
                        return;
                    }
                    byte[] buf = new byte[8192];
                    int n;
                    while ((n = is.read(buf)) > 0) {
                        fos.write(buf, 0, n);
                    }
                }
                String json = XiaomiDbReader.readPlayCountsJson(tmp);
                tmp.delete();
                nativeOnImportLoaded(fname, json);
            } else {
                ByteArrayOutputStream out = new ByteArrayOutputStream();
                try (InputStream is = getContentResolver().openInputStream(uri)) {
                    if (is == null) {
                        nativeOnImportError("Unable to open selected file.");
                        return;
                    }
                    byte[] buf = new byte[8192];
                    int n;
                    while ((n = is.read(buf)) > 0) {
                        out.write(buf, 0, n);
                        if (out.size() > 8 * 1024 * 1024) break;
                    }
                }
                String text = new String(out.toByteArray(), StandardCharsets.UTF_8);
                nativeOnImportLoaded(fname, text);
            }
        } catch (Throwable t) {
            nativeOnImportError(t.getMessage() == null ? "Failed reading import file" : t.getMessage());
        }
    }

    private String queryDisplayName(Uri uri) {
        Cursor c = null;
        try {
            c = getContentResolver().query(uri, new String[]{OpenableColumns.DISPLAY_NAME}, null, null, null);
            if (c != null && c.moveToFirst()) {
                return safe(c.getString(0));
            }
        } catch (Throwable ignored) {} finally {
            if (c != null) c.close();
        }
        return "import.csv";
    }

    public void openTextPrompt(String title, String initial, String hint) {
        mainHandler.post(() -> {
            EditText input = new EditText(this);
            input.setSingleLine(true);
            input.setText(initial);
            input.setHint(hint);
            input.setSelection(input.getText().length());

            new AlertDialog.Builder(this, android.R.style.Theme_DeviceDefault_Dialog_Alert)
                    .setTitle(title)
                    .setView(input)
                    .setPositiveButton("OK", (d, w) -> {
                        String val = input.getText() == null ? "" : input.getText().toString();
                        nativeOnTextPromptSubmitted(val);
                    })
                    .setNegativeButton("Cancel", null)
                    .show();
        });
    }

    public void copyToClipboard(String text) {
        mainHandler.post(() -> {
            ClipboardManager cb = (ClipboardManager) getSystemService(Context.CLIPBOARD_SERVICE);
            if (cb != null) {
                cb.setPrimaryClip(ClipData.newPlainText("Pulse Music", text));
            }
        });
    }

    public void showToast(String msg) {
        mainHandler.post(() -> Toast.makeText(this, msg, Toast.LENGTH_SHORT).show());
    }
}
