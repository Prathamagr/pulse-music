use crate::model::{AppState, Track};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Step-by-step transparent guide shown in-app explaining Android sandboxing & Xiaomi Mi Music sync.
pub const XIAOMI_SYNC_GUIDE: &str = "\
How to sync play counts from Xiaomi Mi Music (com.miui.player):

Android prevents third-party apps from silently reading another app's private /data/data/ database without root. You can import your Xiaomi history cleanly in 3 ways:

1. Direct Mi Music SQLite DB (Root / Local Backup)
   Tap 'Import Xiaomi File' and pick music.db, miui_music.db, or any .sqlite/.db exported from Mi Music. Pulse reads the play_count, title, artist, path & duration directly on your phone using Android's built-in SQLite engine (zero internet, 100% private).

2. Non-Root ADB Backup (PC + USB Cable)
   On your PC run:
   adb backup -f mi_music.ab -noapk com.miui.player
   (or use the companion script in this repo's tools/ folder to extract play_counts.json / .csv), then copy the file to your phone and import it here.

3. Pulse / CSV / JSON / M3U8 Backup
   Import any CSV (title,artist,path,play_count,last_played) or JSON play-count list — and export your Pulse counts anytime so you never lose them again!";

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum MergeStrategy {
    /// Keep whichever count is higher between Xiaomi and Pulse (safest, prevents double-counting).
    #[default]
    KeepHigher,
    /// Add imported counts onto existing Pulse counts.
    AddTogether,
    /// Replace Pulse counts with imported counts.
    Replace,
}

impl MergeStrategy {
    pub const ALL: [MergeStrategy; 3] = [
        MergeStrategy::KeepHigher,
        MergeStrategy::AddTogether,
        MergeStrategy::Replace,
    ];

    pub fn label(self) -> &'static str {
        match self {
            MergeStrategy::KeepHigher => "Keep Higher",
            MergeStrategy::AddTogether => "Add Together",
            MergeStrategy::Replace => "Replace Local",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            MergeStrategy::KeepHigher => "Takes max(local, imported). Safe to re-sync anytime.",
            MergeStrategy::AddTogether => "Adds imported plays onto current Pulse counts.",
            MergeStrategy::Replace => "Overwrites local counts with imported values.",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SyncRecord {
    pub title: String,
    #[serde(default)]
    pub artist: String,
    #[serde(default)]
    pub path: String,
    #[serde(default)]
    pub duration_ms: u64,
    pub play_count: u32,
    #[serde(default)]
    pub last_played_at: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncMatchConfidence {
    ExactPath,
    Filename,
    TitleAndArtist,
    TitleAndDuration,
    TitleOnly,
}

impl SyncMatchConfidence {
    pub fn label(self) -> &'static str {
        match self {
            SyncMatchConfidence::ExactPath => "Path",
            SyncMatchConfidence::Filename => "Filename",
            SyncMatchConfidence::TitleAndArtist => "Title+Artist",
            SyncMatchConfidence::TitleAndDuration => "Title+Length",
            SyncMatchConfidence::TitleOnly => "Title",
        }
    }
}

#[derive(Debug, Clone)]
pub struct SyncPreviewItem {
    pub track_id: String,
    pub track_title: String,
    pub old_count: u32,
    pub imported_count: u32,
    pub new_count: u32,
    pub last_played_at: Option<i64>,
    pub confidence: SyncMatchConfidence,
}

#[derive(Debug, Clone, Default)]
pub struct SyncReport {
    pub source_label: String,
    pub parsed_records: usize,
    pub matched: Vec<SyncPreviewItem>,
    pub unmatched_titles: Vec<String>,
    pub total_plays_imported: u64,
}

/// Parses JSON (Pulse or XiaomiDbReader output), CSV, TSV, or M3U8 play-count payloads.
pub fn parse_sync_payload(raw: &str) -> Result<Vec<SyncRecord>, String> {
    let trimmed = raw.trim().trim_start_matches('\u{feff}');
    if trimmed.is_empty() {
        return Err("File is empty.".to_string());
    }

    // 1) JSON array or object wrapper
    if trimmed.starts_with('[') || trimmed.starts_with('{') {
        if let Ok(records) = serde_json::from_str::<Vec<SyncRecord>>(trimmed) {
            return Ok(records.into_iter().filter(|r| r.play_count > 0 || !r.path.is_empty()).collect());
        }
        if let Ok(val) = serde_json::from_str::<serde_json::Value>(trimmed) {
            let arr = val
                .get("tracks")
                .or_else(|| val.get("records"))
                .or_else(|| val.get("songs"))
                .or_else(|| val.get("items"))
                .or_else(|| val.get("audio_meta"))
                .and_then(|v| v.as_array());
            if let Some(list) = arr {
                let mut out = Vec::new();
                for item in list {
                    if let Some(rec) = json_value_to_record(item) {
                        out.push(rec);
                    }
                }
                if !out.is_empty() {
                    return Ok(out);
                }
            }
            // Also support Pulse backup format `{ "overrides": { track_id: { play_count, ... } } }`
            if let Some(ov) = val.get("overrides").and_then(|v| v.as_object()) {
                let mut out = Vec::new();
                if let Some(cached) = val.get("cached_tracks").and_then(|v| v.as_array()) {
                    let mut by_id: HashMap<&str, &serde_json::Value> = HashMap::new();
                    for t in cached {
                        if let Some(id) = t.get("id").and_then(|v| v.as_str()) {
                            by_id.insert(id, t);
                        }
                    }
                    for (id, entry) in ov {
                        let pc = entry.get("play_count").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
                        let lp = entry.get("last_played_at").and_then(|v| v.as_i64());
                        let (title, artist, path, dur) = if let Some(t) = by_id.get(id.as_str()) {
                            (
                                t.get("title").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                                t.get("artist").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                                t.get("path").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                                t.get("duration_ms").and_then(|v| v.as_u64()).unwrap_or(0),
                            )
                        } else {
                            (id.clone(), String::new(), String::new(), 0)
                        };
                        if pc > 0 {
                            out.push(SyncRecord {
                                title,
                                artist,
                                path,
                                duration_ms: dur,
                                play_count: pc,
                                last_played_at: lp,
                            });
                        }
                    }
                }
                if !out.is_empty() {
                    return Ok(out);
                }
            }
        }
        return Err("Unrecognized JSON structure. Expected array of {title, artist, path, play_count}.".to_string());
    }

    // 2) M3U / M3U8 with optional `#PLAYCOUNT:N`
    if trimmed.contains("#EXTM3U") || trimmed.contains("#EXTINF:") {
        let mut out = Vec::new();
        let mut pending_title = String::new();
        let mut pending_artist = String::new();
        let mut pending_dur = 0u64;
        let mut pending_count = 0u32;

        for line in trimmed.lines() {
            let l = line.trim();
            if l.is_empty() {
                continue;
            }
            if let Some(rest) = l.strip_prefix("#EXTINF:") {
                if let Some((dur_s, info)) = rest.split_once(',') {
                    if let Ok(sec) = dur_s.trim().parse::<i64>() {
                        pending_dur = (sec.max(0) as u64) * 1000;
                    }
                    if let Some((a, t)) = info.split_once(" - ") {
                        pending_artist = a.trim().to_string();
                        pending_title = t.trim().to_string();
                    } else {
                        pending_title = info.trim().to_string();
                    }
                }
            } else if let Some(pc_s) = l.strip_prefix("#PLAYCOUNT:") {
                pending_count = pc_s.trim().parse().unwrap_or(0);
            } else if !l.starts_with('#') {
                if pending_count > 0 {
                    out.push(SyncRecord {
                        title: pending_title.clone(),
                        artist: pending_artist.clone(),
                        path: l.to_string(),
                        duration_ms: pending_dur,
                        play_count: pending_count,
                        last_played_at: None,
                    });
                }
                pending_title.clear();
                pending_artist.clear();
                pending_dur = 0;
                pending_count = 0;
            }
        }
        if !out.is_empty() {
            return Ok(out);
        }
    }

    // 3) CSV or TSV table
    let delim = if trimmed.lines().next().unwrap_or("").contains('\t') {
        '\t'
    } else {
        ','
    };
    let mut lines = trimmed.lines().filter(|l| !l.trim().is_empty());
    let header_line = lines.next().ok_or("No rows found.")?;
    let headers: Vec<String> = split_csv_line(header_line, delim)
        .into_iter()
        .map(|h| h.trim().to_ascii_lowercase())
        .collect();

    let find_col = |names: &[&str]| -> Option<usize> {
        headers.iter().position(|h| names.iter().any(|n| h == n || h.contains(n)))
    };

    let idx_title = find_col(&["title", "name", "song", "track"]);
    let idx_artist = find_col(&["artist", "singer", "author"]);
    let idx_path = find_col(&["path", "_data", "file", "data", "location"]);
    let idx_count = find_col(&["play_count", "playcount", "played_count", "times_played", "plays", "count"]);
    let idx_dur = find_col(&["duration"]);
    let idx_last = find_col(&["last_played", "play_time", "last_time"]);

    let Some(c_idx) = idx_count else {
        return Err("CSV/TSV is missing a play_count / plays column.".to_string());
    };

    let mut records = Vec::new();
    for line in lines {
        let cols = split_csv_line(line, delim);
        let get = |idx: Option<usize>| -> String {
            idx.and_then(|i| cols.get(i))
                .map(|s| s.trim().trim_matches('"').to_string())
                .unwrap_or_default()
        };
        let play_count = get(Some(c_idx)).parse::<u32>().unwrap_or(0);
        if play_count == 0 {
            continue;
        }
        let duration_raw = get(idx_dur).parse::<u64>().unwrap_or(0);
        let duration_ms = if duration_raw > 0 && duration_raw < 3600 {
            duration_raw * 1000 // Likely seconds
        } else {
            duration_raw
        };
        let last_played_at = get(idx_last).parse::<i64>().ok().filter(|&v| v > 0);
        records.push(SyncRecord {
            title: get(idx_title),
            artist: get(idx_artist),
            path: get(idx_path),
            duration_ms,
            play_count,
            last_played_at,
        });
    }

    if records.is_empty() {
        return Err("No valid play-count records found in file.".to_string());
    }
    Ok(records)
}

fn json_value_to_record(v: &serde_json::Value) -> Option<SyncRecord> {
    let play_count = v
        .get("play_count")
        .or_else(|| v.get("playCount"))
        .or_else(|| v.get("playcount"))
        .or_else(|| v.get("played_count"))
        .or_else(|| v.get("times_played"))
        .or_else(|| v.get("plays"))
        .and_then(|x| x.as_u64())
        .unwrap_or(0) as u32;
    let title = v
        .get("title")
        .or_else(|| v.get("name"))
        .or_else(|| v.get("display_name"))
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string();
    let artist = v
        .get("artist")
        .or_else(|| v.get("singer"))
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string();
    let path = v
        .get("path")
        .or_else(|| v.get("_data"))
        .or_else(|| v.get("data"))
        .or_else(|| v.get("file"))
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string();
    let duration_ms = v
        .get("duration_ms")
        .or_else(|| v.get("duration"))
        .and_then(|x| x.as_u64())
        .unwrap_or(0);
    let last_played_at = v
        .get("last_played_at")
        .or_else(|| v.get("last_played_time"))
        .or_else(|| v.get("last_played"))
        .and_then(|x| x.as_i64())
        .filter(|&x| x > 0);
    if play_count == 0 && path.is_empty() {
        return None;
    }
    Some(SyncRecord {
        title,
        artist,
        path,
        duration_ms,
        play_count,
        last_played_at,
    })
}

fn split_csv_line(line: &str, delim: char) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_quotes = false;
    for ch in line.chars() {
        if ch == '"' {
            in_quotes = !in_quotes;
        } else if ch == delim && !in_quotes {
            out.push(cur.clone());
            cur.clear();
        } else {
            cur.push(ch);
        }
    }
    out.push(cur);
    out
}

fn norm(s: &str) -> String {
    s.to_ascii_lowercase()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect()
}

fn norm_path(p: &str) -> String {
    p.replace('\\', "/").trim().to_ascii_lowercase()
}

fn filename_only(p: &str) -> String {
    let np = norm_path(p);
    let f = np.rsplit('/').next().unwrap_or(&np);
    norm(f.strip_suffix(".mp3").unwrap_or(f))
}

/// Computes a live preview of how imported Xiaomi / CSV / JSON play counts match local device tracks.
pub fn preview_sync(
    source_label: &str,
    records: &[SyncRecord],
    tracks: &[Track],
    strategy: MergeStrategy,
) -> SyncReport {
    let mut report = SyncReport {
        source_label: source_label.to_string(),
        parsed_records: records.len(),
        ..Default::default()
    };

    // Track best match per track_id to avoid overwriting with duplicates in messy exports.
    let mut best_by_track: HashMap<String, SyncPreviewItem> = HashMap::new();

    for rec in records {
        if rec.play_count == 0 {
            continue;
        }
        let rec_path = norm_path(&rec.path);
        let rec_fname = filename_only(&rec.path);
        let rec_title = norm(&rec.title);
        let rec_artist = norm(&rec.artist);

        let matched: Option<(&Track, SyncMatchConfidence)> = tracks
            .iter()
            .find(|t| !rec_path.is_empty() && norm_path(&t.path) == rec_path)
            .map(|t| (t, SyncMatchConfidence::ExactPath))
            .or_else(|| {
                if rec_fname.len() >= 3 {
                    tracks
                        .iter()
                        .find(|t| filename_only(&t.path) == rec_fname || filename_only(&t.filename) == rec_fname)
                        .map(|t| (t, SyncMatchConfidence::Filename))
                } else {
                    None
                }
            })
            .or_else(|| {
                if !rec_title.is_empty() && !rec_artist.is_empty() {
                    tracks
                        .iter()
                        .find(|t| norm(t.display_title()) == rec_title && norm(t.display_artist()) == rec_artist)
                        .map(|t| (t, SyncMatchConfidence::TitleAndArtist))
                } else {
                    None
                }
            })
            .or_else(|| {
                if !rec_title.is_empty() && rec.duration_ms > 0 {
                    tracks
                        .iter()
                        .find(|t| {
                            norm(t.display_title()) == rec_title
                                && t.duration_ms.abs_diff(rec.duration_ms) <= 2500
                        })
                        .map(|t| (t, SyncMatchConfidence::TitleAndDuration))
                } else {
                    None
                }
            })
            .or_else(|| {
                if rec_title.len() >= 4 {
                    tracks
                        .iter()
                        .find(|t| norm(t.display_title()) == rec_title)
                        .map(|t| (t, SyncMatchConfidence::TitleOnly))
                } else {
                    None
                }
            });

        if let Some((track, conf)) = matched {
            let new_count = match strategy {
                MergeStrategy::KeepHigher => track.play_count.max(rec.play_count),
                MergeStrategy::AddTogether => track.play_count.saturating_add(rec.play_count),
                MergeStrategy::Replace => rec.play_count,
            };
            let entry = best_by_track.entry(track.id.clone()).or_insert_with(|| SyncPreviewItem {
                track_id: track.id.clone(),
                track_title: track.display_title().to_string(),
                old_count: track.play_count,
                imported_count: rec.play_count,
                new_count,
                last_played_at: rec.last_played_at,
                confidence: conf,
            });
            if rec.play_count > entry.imported_count {
                entry.imported_count = rec.play_count;
                entry.new_count = new_count;
                entry.confidence = conf;
                if rec.last_played_at.is_some() {
                    entry.last_played_at = rec.last_played_at;
                }
            }
        } else {
            let label = if !rec.title.is_empty() {
                rec.title.clone()
            } else {
                rec.path.clone()
            };
            if report.unmatched_titles.len() < 40 {
                report.unmatched_titles.push(label);
            }
        }
    }

    let mut matched: Vec<SyncPreviewItem> = best_by_track.into_values().collect();
    matched.sort_by(|a, b| b.imported_count.cmp(&a.imported_count));
    report.total_plays_imported = matched.iter().map(|m| m.imported_count as u64).sum();
    report.matched = matched;
    report
}

/// Applies a reviewed sync report to persistent AppState and live track list.
pub fn apply_sync_records(
    report: &SyncReport,
    state: &mut AppState,
    tracks: &mut [Track],
    now_sec: i64,
) -> usize {
    let mut updated = 0usize;
    for item in &report.matched {
        let ov = state.overrides.entry(item.track_id.clone()).or_default();
        ov.play_count = item.new_count;
        ov.xiaomi_play_count = ov.xiaomi_play_count.max(item.imported_count);
        if let Some(lp) = item.last_played_at {
            ov.last_played_at = Some(ov.last_played_at.map_or(lp, |prev| prev.max(lp)));
        }
        if let Some(t) = tracks.iter_mut().find(|t| t.id == item.track_id) {
            t.play_count = ov.play_count;
            t.xiaomi_play_count = ov.xiaomi_play_count;
            t.last_played_at = ov.last_played_at;
        }
        updated += 1;
    }
    state.settings.last_xiaomi_sync_at = Some(now_sec);
    state.settings.last_xiaomi_sync_count = updated;
    updated
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::hue_from_key;

    fn sample_track(id: &str, title: &str, artist: &str, path: &str, plays: u32) -> Track {
        Track {
            id: id.into(),
            path: path.into(),
            filename: path.rsplit('/').next().unwrap_or(path).into(),
            title: title.into(),
            artist: artist.into(),
            album: "".into(),
            genre: "".into(),
            year: None,
            duration_ms: 210_000,
            size_bytes: 4_000_000,
            bitrate_kbps: 256,
            sample_rate_hz: 44100,
            date_added: 1000,
            date_modified: 1000,
            folder: "Music".into(),
            play_count: plays,
            xiaomi_play_count: 0,
            last_played_at: None,
            favorite: false,
            content_uri: None,
            has_art: false,
            accent_hue: hue_from_key(id),
        }
    }

    #[test]
    fn test_xiaomi_csv_and_json_sync_keep_higher() {
        let csv = "title,artist,path,play_count,last_played\nBlinding Lights,The Weeknd,/storage/emulated/0/Music/blinding.mp3,42,1760000000\nStarboy,The Weeknd,/other/starboy.mp3,15,1750000000\nMissing Song,Nobody,/x/miss.mp3,8,0\n";
        let recs = parse_sync_payload(csv).expect("csv should parse");
        assert_eq!(recs.len(), 3);

        let mut tracks = vec![
            sample_track("t1", "Blinding Lights", "The Weeknd", "/storage/emulated/0/Music/blinding.mp3", 10),
            sample_track("t2", "Starboy", "The Weeknd", "/Music/different_name.mp3", 20),
        ];

        let report = preview_sync("mi_music.csv", &recs, &tracks, MergeStrategy::KeepHigher);
        assert_eq!(report.matched.len(), 2);
        assert_eq!(report.unmatched_titles.len(), 1);

        let mut state = AppState::default();
        let updated = apply_sync_records(&report, &mut state, &mut tracks, 1765000000);
        assert_eq!(updated, 2);
        assert_eq!(tracks[0].play_count, 42);
        assert_eq!(tracks[0].xiaomi_play_count, 42);
        assert_eq!(tracks[1].play_count, 20); // Kept higher local count
        assert_eq!(tracks[1].xiaomi_play_count, 15);
    }
}
