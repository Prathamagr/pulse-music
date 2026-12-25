package com.pratham.pulsemusic;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.Service;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.content.pm.ServiceInfo;
import android.media.AudioAttributes;
import android.media.AudioFocusRequest;
import android.media.AudioManager;
import android.media.MediaMetadata;
import android.media.MediaPlayer;
import android.media.PlaybackParams;
import android.media.audiofx.BassBoost;
import android.media.audiofx.Equalizer;
import android.media.session.MediaSession;
import android.media.session.PlaybackState;
import android.net.Uri;
import android.os.Build;
import android.os.Handler;
import android.os.IBinder;
import android.os.Looper;
import android.os.PowerManager;

public class PlaybackService extends Service {
    public static final String ACTION_PLAY = "com.pratham.pulsemusic.SERVICE_PLAY";
    public static final String ACTION_PAUSE = "com.pratham.pulsemusic.SERVICE_PAUSE";
    public static final String ACTION_RESUME = "com.pratham.pulsemusic.SERVICE_RESUME";
    public static final String ACTION_STOP = "com.pratham.pulsemusic.SERVICE_STOP";
    public static final String ACTION_SEEK = "com.pratham.pulsemusic.SERVICE_SEEK";
    public static final String ACTION_SPEED = "com.pratham.pulsemusic.SERVICE_SPEED";
    public static final String ACTION_SET_BG = "com.pratham.pulsemusic.SERVICE_BG";
    public static final String ACTION_EQ = "com.pratham.pulsemusic.SERVICE_EQ";
    public static final String ACTION_NOISY = "com.pratham.pulsemusic.SERVICE_NOISY";
    public static final String ACTION_TOGGLE = "com.pratham.pulsemusic.ACTION_TOGGLE";
    public static final String ACTION_NEXT = "com.pratham.pulsemusic.ACTION_NEXT";
    public static final String ACTION_PREV = "com.pratham.pulsemusic.ACTION_PREV";
    public static final String ACTION_CLOSE = "com.pratham.pulsemusic.ACTION_CLOSE";

    private static final String CHANNEL_ID = "pulse_playback_channel";
    private static final int NOTIF_ID = 4201;

    private static volatile boolean activePlayer = false;

    private MediaPlayer player;
    private boolean isPrepared = false;
    private Equalizer equalizer;
    private BassBoost bassBoost;
    private MediaSession mediaSession;
    private AudioManager audioManager;
    private AudioFocusRequest focusRequest;
    private final Handler handler = new Handler(Looper.getMainLooper());

    private String curTitle = "Pulse Music";
    private String curArtist = "";
    private String curAlbum = "";
    private long curDurationMs = 0;
    private float curSpeed = 1.0f;
    private boolean backgroundPlay = true;
    private boolean noisyPauseEnabled = true;
    private boolean eqEnabled = false;
    private int[] eqBands = new int[]{0, 0, 0, 0, 0};
    private int bassStrength = 0;

    private final BroadcastReceiver noisyReceiver = new BroadcastReceiver() {
        @Override
        public void onReceive(Context context, Intent intent) {
            if (noisyPauseEnabled && AudioManager.ACTION_AUDIO_BECOMING_NOISY.equals(intent.getAction())) {
                pauseInternal();
            }
        }
    };

    public static boolean hasActivePlayer() {
        return activePlayer;
    }

    private final Runnable progressTicker = new Runnable() {
        @Override
        public void run() {
            if (player != null && isPrepared) {
                try {
                    boolean playing = player.isPlaying();
                    long pos = player.getCurrentPosition();
                    long dur = player.getDuration();
                    PulseActivity.dispatchPlaybackState(playing, pos, dur > 0 ? dur : curDurationMs, false);
                    if (playing) {
                        updateMediaSession(true, pos);
                    }
                } catch (Throwable ignored) {}
            }
            handler.postDelayed(this, 350);
        }
    };

    @Override
    public void onCreate() {
        super.onCreate();
        audioManager = (AudioManager) getSystemService(Context.AUDIO_SERVICE);
        createNotificationChannel();
        initMediaSession();
        if (Build.VERSION.SDK_INT >= 33) {
            registerReceiver(
                    noisyReceiver,
                    new IntentFilter(AudioManager.ACTION_AUDIO_BECOMING_NOISY),
                    Context.RECEIVER_NOT_EXPORTED
            );
        } else {
            registerReceiver(noisyReceiver, new IntentFilter(AudioManager.ACTION_AUDIO_BECOMING_NOISY));
        }
        handler.post(progressTicker);
    }

    private void initMediaSession() {
        mediaSession = new MediaSession(this, "PulseMusicSession");
        mediaSession.setCallback(new MediaSession.Callback() {
            @Override
            public void onPlay() {
                resumeInternal();
            }

            @Override
            public void onPause() {
                pauseInternal();
            }

            @Override
            public void onSkipToNext() {
                PulseActivity.dispatchMediaAction(2);
            }

            @Override
            public void onSkipToPrevious() {
                PulseActivity.dispatchMediaAction(3);
            }

            @Override
            public void onSeekTo(long pos) {
                seekInternal(pos);
            }
        });
        mediaSession.setActive(true);
    }

    @Override
    public int onStartCommand(Intent intent, int flags, int startId) {
        if (intent == null || intent.getAction() == null) {
            return START_NOT_STICKY;
        }
        String action = intent.getAction();
        switch (action) {
            case ACTION_PLAY:
                curTitle = safe(intent.getStringExtra("title"), "Unknown");
                curArtist = safe(intent.getStringExtra("artist"), "");
                curAlbum = safe(intent.getStringExtra("album"), "");
                curDurationMs = intent.getLongExtra("duration", 0);
                curSpeed = intent.getFloatExtra("speed", 1.0f);
                backgroundPlay = intent.getBooleanExtra("bg", true);
                if (backgroundPlay) {
                    // Must call startForeground promptly on Android 12-15 after startForegroundService.
                    startForegroundCompat(buildNotification(false));
                }
                playSource(intent.getStringExtra("path"), intent.getStringExtra("uri"));
                break;
            case ACTION_PAUSE:
                pauseInternal();
                break;
            case ACTION_RESUME:
                resumeInternal();
                break;
            case ACTION_STOP:
            case ACTION_CLOSE:
                stopPlaybackAndService();
                break;
            case ACTION_SEEK:
                seekInternal(intent.getLongExtra("pos", 0));
                break;
            case ACTION_SPEED:
                curSpeed = intent.getFloatExtra("speed", 1.0f);
                applySpeed();
                break;
            case ACTION_SET_BG:
                backgroundPlay = intent.getBooleanExtra("bg", true);
                if (!backgroundPlay) {
                    stopForeground(true);
                } else if (player != null && player.isPlaying()) {
                    startForegroundCompat(buildNotification(true));
                }
                break;
            case ACTION_EQ:
                eqEnabled = intent.getBooleanExtra("enabled", false);
                int[] b = intent.getIntArrayExtra("bands");
                if (b != null && b.length == 5) eqBands = b;
                bassStrength = intent.getIntExtra("bass", 0);
                applyAudioFx();
                break;
            case ACTION_NOISY:
                noisyPauseEnabled = intent.getBooleanExtra("enabled", true);
                break;
            case ACTION_TOGGLE:
                if (player != null && player.isPlaying()) {
                    pauseInternal();
                } else {
                    resumeInternal();
                }
                break;
            case ACTION_NEXT:
                PulseActivity.dispatchMediaAction(2);
                break;
            case ACTION_PREV:
                PulseActivity.dispatchMediaAction(3);
                break;
        }
        return backgroundPlay ? START_STICKY : START_NOT_STICKY;
    }

    private void playSource(String path, String uriStr) {
        try {
            requestAudioFocus();
            releaseFx();
            isPrepared = false;
            if (player != null) {
                try {
                    player.stop();
                    player.reset();
                } catch (Throwable ignored) {}
            } else {
                player = new MediaPlayer();
                player.setWakeMode(getApplicationContext(), PowerManager.PARTIAL_WAKE_LOCK);
            }
            activePlayer = true;

            player.setAudioAttributes(new AudioAttributes.Builder()
                    .setUsage(AudioAttributes.USAGE_MEDIA)
                    .setContentType(AudioAttributes.CONTENT_TYPE_MUSIC)
                    .build());

            if (uriStr != null && !uriStr.isEmpty()) {
                player.setDataSource(this, Uri.parse(uriStr));
            } else if (path != null && !path.isEmpty()) {
                player.setDataSource(path);
            } else {
                activePlayer = false;
                return;
            }

            player.setOnErrorListener((mp, what, extra) -> {
                isPrepared = false;
                activePlayer = false;
                PulseActivity.dispatchPlaybackState(false, 0, curDurationMs, false);
                return true;
            });

            player.setOnCompletionListener(mp ->
                    PulseActivity.dispatchPlaybackState(false, mp.getDuration(), mp.getDuration(), true));

            player.setOnPreparedListener(mp -> {
                isPrepared = true;
                curDurationMs = mp.getDuration();
                attachAudioFx(mp.getAudioSessionId());
                mp.start();
                applySpeed();
                updateMetadata();
                updateMediaSession(true, 0);
                if (backgroundPlay) {
                    startForegroundCompat(buildNotification(true));
                }
                PulseActivity.dispatchPlaybackState(true, 0, curDurationMs, false);
            });
            player.prepareAsync();
        } catch (Throwable t) {
            isPrepared = false;
            activePlayer = false;
            t.printStackTrace();
        }
    }

    private void pauseInternal() {
        if (player != null && player.isPlaying()) {
            player.pause();
            long pos = player.getCurrentPosition();
            updateMediaSession(false, pos);
            PulseActivity.dispatchPlaybackState(false, pos, curDurationMs, false);
            if (backgroundPlay) {
                NotificationManager nm = (NotificationManager) getSystemService(NOTIFICATION_SERVICE);
                if (nm != null) nm.notify(NOTIF_ID, buildNotification(false));
                stopForeground(false);
            }
        }
    }

    private void resumeInternal() {
        if (player != null && !player.isPlaying()) {
            requestAudioFocus();
            player.start();
            long pos = player.getCurrentPosition();
            updateMediaSession(true, pos);
            PulseActivity.dispatchPlaybackState(true, pos, curDurationMs, false);
            if (backgroundPlay) {
                startForegroundCompat(buildNotification(true));
            }
        } else {
            PulseActivity.dispatchMediaAction(1);
        }
    }

    private void seekInternal(long posMs) {
        if (player != null) {
            try {
                player.seekTo((int) posMs);
                updateMediaSession(player.isPlaying(), posMs);
            } catch (Throwable ignored) {}
        }
    }

    private void applySpeed() {
        if (player != null) {
            try {
                PlaybackParams pp = player.getPlaybackParams();
                pp.setSpeed(Math.max(0.5f, Math.min(2.0f, curSpeed)));
                if (player.isPlaying()) {
                    player.setPlaybackParams(pp);
                }
            } catch (Throwable ignored) {}
        }
    }

    private void attachAudioFx(int sessionId) {
        try {
            equalizer = new Equalizer(0, sessionId);
            bassBoost = new BassBoost(0, sessionId);
            applyAudioFx();
        } catch (Throwable ignored) {}
    }

    private void applyAudioFx() {
        try {
            if (equalizer != null) {
                equalizer.setEnabled(eqEnabled);
                short numBands = equalizer.getNumberOfBands();
                for (short i = 0; i < numBands && i < eqBands.length; i++) {
                    short[] range = equalizer.getBandLevelRange();
                    short lvl = (short) Math.max(range[0], Math.min(range[1], eqBands[i]));
                    equalizer.setBandLevel(i, lvl);
                }
            }
            if (bassBoost != null) {
                bassBoost.setEnabled(bassStrength > 0);
                bassBoost.setStrength((short) Math.max(0, Math.min(1000, bassStrength)));
            }
        } catch (Throwable ignored) {}
    }

    private void releaseFx() {
        if (equalizer != null) {
            try { equalizer.release(); } catch (Throwable ignored) {}
            equalizer = null;
        }
        if (bassBoost != null) {
            try { bassBoost.release(); } catch (Throwable ignored) {}
            bassBoost = null;
        }
    }

    private void requestAudioFocus() {
        if (audioManager == null) return;
        if (Build.VERSION.SDK_INT >= 26) {
            focusRequest = new AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN)
                    .setAudioAttributes(new AudioAttributes.Builder()
                            .setUsage(AudioAttributes.USAGE_MEDIA)
                            .setContentType(AudioAttributes.CONTENT_TYPE_MUSIC)
                            .build())
                    .setOnAudioFocusChangeListener(change -> {
                        if (change == AudioManager.AUDIOFOCUS_LOSS
                                || change == AudioManager.AUDIOFOCUS_LOSS_TRANSIENT) {
                            pauseInternal();
                        }
                    })
                    .build();
            audioManager.requestAudioFocus(focusRequest);
        }
    }

    private void updateMetadata() {
        mediaSession.setMetadata(new MediaMetadata.Builder()
                .putString(MediaMetadata.METADATA_KEY_TITLE, curTitle)
                .putString(MediaMetadata.METADATA_KEY_ARTIST, curArtist)
                .putString(MediaMetadata.METADATA_KEY_ALBUM, curAlbum)
                .putLong(MediaMetadata.METADATA_KEY_DURATION, curDurationMs)
                .build());
    }

    private void updateMediaSession(boolean playing, long posMs) {
        int state = playing ? PlaybackState.STATE_PLAYING : PlaybackState.STATE_PAUSED;
        long actions = PlaybackState.ACTION_PLAY | PlaybackState.ACTION_PAUSE
                | PlaybackState.ACTION_SKIP_TO_NEXT | PlaybackState.ACTION_SKIP_TO_PREVIOUS
                | PlaybackState.ACTION_SEEK_TO;
        mediaSession.setPlaybackState(new PlaybackState.Builder()
                .setActions(actions)
                .setState(state, posMs, curSpeed)
                .build());
    }

    private void createNotificationChannel() {
        if (Build.VERSION.SDK_INT >= 26) {
            NotificationChannel ch = new NotificationChannel(
                    CHANNEL_ID,
                    "Pulse Playback",
                    NotificationManager.IMPORTANCE_LOW
            );
            ch.setShowBadge(false);
            NotificationManager nm = (NotificationManager) getSystemService(NOTIFICATION_SERVICE);
            if (nm != null) nm.createNotificationChannel(ch);
        }
    }

    private void startForegroundCompat(Notification notif) {
        if (Build.VERSION.SDK_INT >= 29) {
            startForeground(NOTIF_ID, notif, ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK);
        } else {
            startForeground(NOTIF_ID, notif);
        }
    }

    private Notification buildNotification(boolean playing) {
        Intent openIntent = new Intent(this, PulseActivity.class);
        PendingIntent contentPi = PendingIntent.getActivity(
                this, 0, openIntent,
                PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT
        );

        PendingIntent prevPi = actionPi(ACTION_PREV, 1);
        PendingIntent togglePi = actionPi(ACTION_TOGGLE, 2);
        PendingIntent nextPi = actionPi(ACTION_NEXT, 3);
        PendingIntent closePi = actionPi(ACTION_CLOSE, 4);

        return new Notification.Builder(this, CHANNEL_ID)
                .setContentTitle(curTitle)
                .setContentText(curArtist.isEmpty() ? "Pulse Music" : curArtist)
                .setSmallIcon(R.drawable.ic_notif_music)
                .setContentIntent(contentPi)
                .setOngoing(playing)
                .setColor(0xFFFF0033)
                .addAction(new Notification.Action.Builder(
                        android.R.drawable.ic_media_previous, "Prev", prevPi).build())
                .addAction(new Notification.Action.Builder(
                        playing ? android.R.drawable.ic_media_pause : android.R.drawable.ic_media_play,
                        playing ? "Pause" : "Play", togglePi).build())
                .addAction(new Notification.Action.Builder(
                        android.R.drawable.ic_media_next, "Next", nextPi).build())
                .addAction(new Notification.Action.Builder(
                        android.R.drawable.ic_menu_close_clear_cancel, "Stop", closePi).build())
                .setStyle(new Notification.MediaStyle()
                        .setMediaSession(mediaSession.getSessionToken())
                        .setShowActionsInCompactView(0, 1, 2))
                .build();
    }

    private PendingIntent actionPi(String action, int req) {
        Intent i = new Intent(this, MediaReceiver.class);
        i.setAction(action);
        return PendingIntent.getBroadcast(
                this, req, i,
                PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT
        );
    }

    private void stopPlaybackAndService() {
        isPrepared = false;
        activePlayer = false;
        releaseFx();
        if (player != null) {
            try {
                player.stop();
                player.release();
            } catch (Throwable ignored) {}
            player = null;
        }
        PulseActivity.dispatchPlaybackState(false, 0, curDurationMs, false);
        stopForeground(true);
        stopSelf();
    }

    private static String safe(String s, String fallback) {
        return (s == null || s.isEmpty()) ? fallback : s;
    }

    @Override
    public void onDestroy() {
        isPrepared = false;
        activePlayer = false;
        handler.removeCallbacks(progressTicker);
        try { unregisterReceiver(noisyReceiver); } catch (Throwable ignored) {}
        releaseFx();
        if (player != null) {
            try { player.release(); } catch (Throwable ignored) {}
            player = null;
        }
        if (mediaSession != null) {
            mediaSession.release();
        }
        super.onDestroy();
    }

    @Override
    public IBinder onBind(Intent intent) {
        return null;
    }
}
