use crate::model::{AppSettings, SortDirection, SortMode, Track};
use std::collections::BTreeMap;

/// Strictly enforces the user's rule: only MP3 files strictly longer than 1 minute (> 60,000 ms).
pub const MIN_TRACK_DURATION_MS: u64 = 60_000;

/// Returns true iff a track is an MP3 file strictly longer than 1 minute.
pub fn is_eligible_mp3(track: &Track, settings: &AppSettings) -> bool {
    if !track.is_mp3() {
        return false;
    }
    if track.duration_ms <= MIN_TRACK_DURATION_MS {
        return false;
    }
    let path_lower = track.path.to_ascii_lowercase();
    for excl in &settings.excluded_folders {
        let pat = excl.trim().to_ascii_lowercase();
        if !pat.is_empty() && path_lower.contains(&pat) {
            return false;
        }
    }
    true
}

/// Filters tracks (> 1 min MP3 + search query + excluded folders) and sorts cleanly.
pub fn filter_and_sort_tracks<'a>(
    tracks: &'a [Track],
    settings: &AppSettings,
    query: &str,
    sort_mode: SortMode,
    sort_dir: SortDirection,
) -> Vec<&'a Track> {
    let q = query.trim().to_ascii_lowercase();
    let mut out: Vec<&'a Track> = tracks
        .iter()
        .filter(|t| is_eligible_mp3(t, settings) && t.matches_query(&q))
        .collect();

    out.sort_by(|a, b| {
        let primary = match sort_mode {
            SortMode::PlayCount => a.play_count.cmp(&b.play_count),
            SortMode::DateAdded => a.date_added.cmp(&b.date_added),
            SortMode::Title => a
                .display_title()
                .to_ascii_lowercase()
                .cmp(&b.display_title().to_ascii_lowercase()),
            SortMode::Artist => a
                .display_artist()
                .to_ascii_lowercase()
                .cmp(&b.display_artist().to_ascii_lowercase()),
            SortMode::Duration => a.duration_ms.cmp(&b.duration_ms),
        };

        let ordered = match sort_dir {
            SortDirection::Desc => primary.reverse(),
            SortDirection::Asc => primary,
        };

        // Deterministic tie-breakers so lists never jump randomly.
        ordered
            .then_with(|| b.date_added.cmp(&a.date_added))
            .then_with(|| {
                a.display_title()
                    .to_ascii_lowercase()
                    .cmp(&b.display_title().to_ascii_lowercase())
            })
    });

    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmartPlaylistKind {
    MostPlayed,
    RecentlyAdded,
    RecentlyPlayed,
    Favorites,
    NeverPlayed,
}

impl SmartPlaylistKind {
    pub const ALL: [SmartPlaylistKind; 5] = [
        SmartPlaylistKind::MostPlayed,
        SmartPlaylistKind::RecentlyAdded,
        SmartPlaylistKind::RecentlyPlayed,
        SmartPlaylistKind::Favorites,
        SmartPlaylistKind::NeverPlayed,
    ];

    pub fn label(self) -> &'static str {
        match self {
            SmartPlaylistKind::MostPlayed => "Most Played",
            SmartPlaylistKind::RecentlyAdded => "Recently Added",
            SmartPlaylistKind::RecentlyPlayed => "Recently Played",
            SmartPlaylistKind::Favorites => "Favorites",
            SmartPlaylistKind::NeverPlayed => "Unplayed Gems",
        }
    }

    pub fn subtitle(self) -> &'static str {
        match self {
            SmartPlaylistKind::MostPlayed => "Auto · Ranked high to low",
            SmartPlaylistKind::RecentlyAdded => "Auto · Latest downloads",
            SmartPlaylistKind::RecentlyPlayed => "Auto · Last played history",
            SmartPlaylistKind::Favorites => "Auto · Liked tracks",
            SmartPlaylistKind::NeverPlayed => "Auto · 0 plays so far",
        }
    }
}

pub fn compute_smart_playlist<'a>(
    kind: SmartPlaylistKind,
    tracks: &'a [Track],
    recent_ids: &[String],
    settings: &AppSettings,
) -> Vec<&'a Track> {
    let eligible: Vec<&'a Track> = tracks
        .iter()
        .filter(|t| is_eligible_mp3(t, settings))
        .collect();

    match kind {
        SmartPlaylistKind::MostPlayed => {
            let mut v: Vec<_> = eligible.into_iter().filter(|t| t.play_count > 0).collect();
            v.sort_by(|a, b| {
                b.play_count
                    .cmp(&a.play_count)
                    .then_with(|| b.date_added.cmp(&a.date_added))
            });
            v
        }
        SmartPlaylistKind::RecentlyAdded => {
            let mut v = eligible;
            v.sort_by(|a, b| b.date_added.cmp(&a.date_added));
            v
        }
        SmartPlaylistKind::RecentlyPlayed => {
            let mut v = Vec::new();
            for id in recent_ids {
                if let Some(t) = eligible.iter().find(|t| &t.id == id) {
                    v.push(*t);
                }
            }
            v
        }
        SmartPlaylistKind::Favorites => {
            let mut v: Vec<_> = eligible.into_iter().filter(|t| t.favorite).collect();
            v.sort_by(|a, b| b.play_count.cmp(&a.play_count));
            v
        }
        SmartPlaylistKind::NeverPlayed => {
            let mut v: Vec<_> = eligible.into_iter().filter(|t| t.play_count == 0).collect();
            v.sort_by(|a, b| b.date_added.cmp(&a.date_added));
            v
        }
    }
}

#[derive(Debug, Clone)]
pub struct GroupSummary {
    pub name: String,
    pub track_count: usize,
    pub total_plays: u32,
    pub total_duration_ms: u64,
    pub track_ids: Vec<String>,
    pub accent_hue: f32,
}

pub fn group_by_artist(tracks: &[Track], settings: &AppSettings) -> Vec<GroupSummary> {
    build_groups(tracks, settings, |t| t.display_artist().to_string())
}

pub fn group_by_album(tracks: &[Track], settings: &AppSettings) -> Vec<GroupSummary> {
    build_groups(tracks, settings, |t| t.display_album().to_string())
}

pub fn group_by_folder(tracks: &[Track], settings: &AppSettings) -> Vec<GroupSummary> {
    build_groups(tracks, settings, |t| {
        if t.folder.trim().is_empty() {
            "Music".to_string()
        } else {
            t.folder.clone()
        }
    })
}

fn build_groups<F: Fn(&Track) -> String>(
    tracks: &[Track],
    settings: &AppSettings,
    key_fn: F,
) -> Vec<GroupSummary> {
    let mut map: BTreeMap<String, GroupSummary> = BTreeMap::new();
    for t in tracks.iter().filter(|t| is_eligible_mp3(t, settings)) {
        let key = key_fn(t);
        let entry = map.entry(key.clone()).or_insert_with(|| GroupSummary {
            name: key,
            track_count: 0,
            total_plays: 0,
            total_duration_ms: 0,
            track_ids: Vec::new(),
            accent_hue: t.accent_hue,
        });
        entry.track_count += 1;
        entry.total_plays = entry.total_plays.saturating_add(t.play_count);
        entry.total_duration_ms = entry.total_duration_ms.saturating_add(t.duration_ms);
        entry.track_ids.push(t.id.clone());
    }
    let mut list: Vec<GroupSummary> = map.into_values().collect();
    list.sort_by(|a, b| {
        b.total_plays
            .cmp(&a.total_plays)
            .then_with(|| b.track_count.cmp(&a.track_count))
            .then_with(|| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()))
    });
    list
}

#[derive(Debug, Clone, Default)]
pub struct ListeningStats {
    pub eligible_tracks: usize,
    pub total_plays: u64,
    pub xiaomi_imported_plays: u64,
    pub total_duration_ms: u64,
    pub favorites_count: usize,
    pub never_played_count: usize,
    pub top_artists: Vec<(String, u32)>,
    pub top_tracks: Vec<(String, String, u32)>, // (track_id, title, plays)
}

pub fn build_stats(tracks: &[Track], settings: &AppSettings) -> ListeningStats {
    let mut stats = ListeningStats::default();
    let mut artist_plays: BTreeMap<String, u32> = BTreeMap::new();
    let mut ranked: Vec<&Track> = Vec::new();

    for t in tracks.iter().filter(|t| is_eligible_mp3(t, settings)) {
        stats.eligible_tracks += 1;
        stats.total_plays += t.play_count as u64;
        stats.xiaomi_imported_plays += t.xiaomi_play_count as u64;
        stats.total_duration_ms += t.duration_ms;
        if t.favorite {
            stats.favorites_count += 1;
        }
        if t.play_count == 0 {
            stats.never_played_count += 1;
        }
        *artist_plays
            .entry(t.display_artist().to_string())
            .or_default() += t.play_count;
        ranked.push(t);
    }

    let mut artists: Vec<(String, u32)> = artist_plays.into_iter().collect();
    artists.sort_by(|a, b| b.1.cmp(&a.1));
    artists.truncate(5);
    stats.top_artists = artists;

    ranked.sort_by(|a, b| b.play_count.cmp(&a.play_count));
    ranked.truncate(8);
    stats.top_tracks = ranked
        .into_iter()
        .map(|t| (t.id.clone(), t.display_title().to_string(), t.play_count))
        .collect();

    stats
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::hue_from_key;

    fn mk_track(id: &str, path: &str, dur_ms: u64, plays: u32, added: i64) -> Track {
        Track {
            id: id.into(),
            path: path.into(),
            filename: path.rsplit('/').next().unwrap_or(path).into(),
            title: id.into(),
            artist: "Artist".into(),
            album: "Album".into(),
            genre: "Pop".into(),
            year: Some(2025),
            duration_ms: dur_ms,
            size_bytes: 5_000_000,
            bitrate_kbps: 320,
            sample_rate_hz: 44100,
            date_added: added,
            date_modified: added,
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
    fn test_strict_one_minute_mp3_filter_and_sort() {
        let s = AppSettings::default();
        let tracks = vec![
            mk_track("short_59s", "/music/short.mp3", 59_000, 99, 500),
            mk_track("exact_60s", "/music/exact.mp3", 60_000, 50, 400),
            mk_track("not_mp3", "/music/lossless.flac", 240_000, 100, 600),
            mk_track("song_a", "/music/a.mp3", 180_000, 12, 300),
            mk_track("song_b", "/music/b.mp3", 210_000, 45, 100),
            mk_track("song_c", "/music/c.mp3", 195_000, 7, 900),
        ];

        let by_plays = filter_and_sort_tracks(&tracks, &s, "", SortMode::PlayCount, SortDirection::Desc);
        let ids: Vec<&str> = by_plays.iter().map(|t| t.id.as_str()).collect();
        assert_eq!(ids, vec!["song_b", "song_a", "song_c"]);

        let by_date = filter_and_sort_tracks(&tracks, &s, "", SortMode::DateAdded, SortDirection::Desc);
        let ids2: Vec<&str> = by_date.iter().map(|t| t.id.as_str()).collect();
        assert_eq!(ids2, vec!["song_c", "song_a", "song_b"]);
    }
}
