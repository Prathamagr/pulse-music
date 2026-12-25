package com.pratham.pulsemusic;

import android.database.Cursor;
import android.database.sqlite.SQLiteDatabase;

import org.json.JSONArray;
import org.json.JSONObject;

import java.io.File;
import java.util.Arrays;
import java.util.HashSet;
import java.util.Set;

/**
 * Safely inspects an imported Xiaomi Mi Music (com.miui.player) or third-party SQLite database
 * using Android's built-in SQLite engine (0 KB extra APK size, 100% offline).
 */
public final class XiaomiDbReader {
    private static final String[] COUNT_COLS = new String[]{
            "play_count", "playcount", "played_count", "times_played", "play_times", "count"
    };
    private static final String[] TITLE_COLS = new String[]{
            "title", "song_name", "name", "display_name"
    };
    private static final String[] ARTIST_COLS = new String[]{
            "artist", "artist_name", "singer"
    };
    private static final String[] PATH_COLS = new String[]{
            "_data", "data", "path", "file_path", "local_path"
    };
    private static final String[] DUR_COLS = new String[]{
            "duration", "duration_ms"
    };
    private static final String[] LAST_COLS = new String[]{
            "last_played_time", "last_played", "play_time", "date_modified"
    };

    private XiaomiDbReader() {}

    public static String readPlayCountsJson(File dbFile) throws Exception {
        SQLiteDatabase db = SQLiteDatabase.openDatabase(
                dbFile.getAbsolutePath(),
                null,
                SQLiteDatabase.OPEN_READONLY | SQLiteDatabase.NO_LOCALIZED_COLLATORS
        );
        JSONArray out = new JSONArray();
        Cursor tables = null;
        try {
            tables = db.rawQuery(
                    "SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%'",
                    null
            );
            while (tables != null && tables.moveToNext()) {
                String table = tables.getString(0);
                if (table == null) continue;
                inspectTable(db, table, out);
            }
        } finally {
            if (tables != null) tables.close();
            db.close();
        }
        if (out.length() == 0) {
            throw new IllegalStateException("No play_count column found in SQLite database.");
        }
        return out.toString();
    }

    private static void inspectTable(SQLiteDatabase db, String table, JSONArray out) {
        Cursor c = null;
        try {
            c = db.rawQuery("SELECT * FROM \"" + table.replace("\"", "\"\"") + "\" LIMIT 10000", null);
            if (c == null) return;
            String[] cols = c.getColumnNames();
            Set<String> lowerMap = new HashSet<>();
            for (String col : cols) lowerMap.add(col.toLowerCase());

            String cCount = findCol(cols, COUNT_COLS);
            if (cCount == null) return;

            String cTitle = findCol(cols, TITLE_COLS);
            String cArtist = findCol(cols, ARTIST_COLS);
            String cPath = findCol(cols, PATH_COLS);
            String cDur = findCol(cols, DUR_COLS);
            String cLast = findCol(cols, LAST_COLS);

            int iCount = c.getColumnIndex(cCount);
            int iTitle = cTitle != null ? c.getColumnIndex(cTitle) : -1;
            int iArtist = cArtist != null ? c.getColumnIndex(cArtist) : -1;
            int iPath = cPath != null ? c.getColumnIndex(cPath) : -1;
            int iDur = cDur != null ? c.getColumnIndex(cDur) : -1;
            int iLast = cLast != null ? c.getColumnIndex(cLast) : -1;

            while (c.moveToNext()) {
                int plays = c.getInt(iCount);
                if (plays <= 0) continue;
                JSONObject obj = new JSONObject();
                obj.put("title", iTitle >= 0 ? safeStr(c.getString(iTitle)) : "");
                obj.put("artist", iArtist >= 0 ? safeStr(c.getString(iArtist)) : "");
                obj.put("path", iPath >= 0 ? safeStr(c.getString(iPath)) : "");
                long dur = iDur >= 0 ? c.getLong(iDur) : 0;
                if (dur > 0 && dur < 3600) dur *= 1000L;
                obj.put("duration_ms", dur);
                obj.put("play_count", plays);
                obj.put("last_played_at", iLast >= 0 ? c.getLong(iLast) : 0L);
                out.put(obj);
            }
        } catch (Throwable ignored) {
        } finally {
            if (c != null) c.close();
        }
    }

    private static String findCol(String[] cols, String[] candidates) {
        Set<String> set = new HashSet<>(Arrays.asList(candidates));
        for (String col : cols) {
            if (set.contains(col.toLowerCase())) return col;
        }
        for (String col : cols) {
            String lc = col.toLowerCase();
            for (String cand : candidates) {
                if (lc.contains(cand)) return col;
            }
        }
        return null;
    }

    private static String safeStr(String s) {
        return s == null ? "" : s;
    }
}
