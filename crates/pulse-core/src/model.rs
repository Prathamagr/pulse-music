use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Minimum track length enforced by the player: strictly greater than 1 minute (60,000 ms).
pub const MIN_TRACK_DURATION_MS: u64 = 60_000;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Track {
    /// Stable normalized identifier derived from canonical file path / filename.
    pub id: String,
    pub path: String,
    pub filename: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub genre: String,
    pub year: Option<u16>,
    /// Duration in milliseconds.
    pub duration_ms: u64,
    pub size_bytes: u64,
    pub bitrate_kbps: u32,
    pub sample_rate_hz: u32,
    /// Unix timestamp in seconds when the file was added/created on device.
    pub date_added: i64,
    /// Unix timestamp in seconds when the file was last modified.
    pub date_modified: i64,
    /// Parent folder display name.
    pub folder: String,
    /// Total play count (synchronized with Xiaomi Mi Music + tracked locally).
    pub play_count: u32,
    /// Original play count imported from Xiaomi Mi Music (for transparency).
    pub xiaomi_play_count: u32,
    /// Unix timestamp in seconds when last played.
    pub last_played_at: Option<i64>,
    pub favorite: bool,
    /// Optional Android MediaStore content URI string (`content://media/external/audio/media/...`).
    pub content_uri: Option<String>,
    /// Whether embedded album art exists in ID3 APIC frame.
    pub has_art: bool,
    /// Deterministic hue (0.0..360.0) for fallback artwork tiles.
    pub accent_hue: f32,
}

impl Track {
    pub fn display_title(&self) -> &str {
        if self.title.trim().is_empty() {
            &self.filename
        } else {
            &self.title
        }
    }

    pub fn display_artist(&self) -> &str {
        if self.artist.trim().is_empty() {
            "Unknown Artist"
        } else {
            &self.artist
        }
    }

    pub fn display_album(&self) -> &str {
        if self.album.trim().is_empty() {
            "Unknown Album"
        } else {
            &self.album
        }
    }

    pub fn duration_label(&self) -> String {
        format_ms(self.duration_ms)
    }

    pub fn is_mp3(&self) -> bool {
        let lower = self.path.to_ascii_lowercase();
        lower.ends_with(".mp3") || self.filename.to_ascii_lowercase().ends_with(".mp3")
    }

    pub fn matches_query(&self, query_lower: &str) -> bool {
        if query_lower.is_empty() {
            return true;
        }
        self.title.to_ascii_lowercase().contains(query_lower)
            || self.artist.to_ascii_lowercase().contains(query_lower)
            || self.album.to_ascii_lowercase().contains(query_lower)
            || self.filename.to_ascii_lowercase().contains(query_lower)
            || self.folder.to_ascii_lowercase().contains(query_lower)
    }
}

/// Persistent per-track stats that survive rescans and Xiaomi imports.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct TrackOverride {
    pub play_count: u32,
    pub xiaomi_play_count: u32,
    pub last_played_at: Option<i64>,
    pub favorite: bool,
    #[serde(default)]
    pub total_listened_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Playlist {
    pub id: String,
    pub name: String,
    pub description: String,
    pub track_ids: Vec<String>,
    pub created_at: i64,
    pub updated_at: i64,
}

impl Playlist {
    pub fn new(id: String, name: String, now_sec: i64) -> Self {
        Self {
            id,
            name,
            description: String::new(),
            track_ids: Vec::new(),
            created_at: now_sec,
            updated_at: now_sec,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum SortMode {
    /// Primary sort #1: Play count high -> low (default).
    #[default]
    PlayCount,
    /// Primary sort #2: Date added / created.
    DateAdded,
    Title,
    Artist,
    Duration,
}

impl SortMode {
    pub fn label(&self) -> &'static str {
        match self {
            SortMode::PlayCount => "Most Played",
            SortMode::DateAdded => "Date Added",
            SortMode::Title => "Title",
            SortMode::Artist => "Artist",
            SortMode::Duration => "Duration",
        }
    }

    pub fn short_label(&self) -> &'static str {
        match self {
            SortMode::PlayCount => "Plays",
            SortMode::DateAdded => "Date",
            SortMode::Title => "Title",
            SortMode::Artist => "Artist",
            SortMode::Duration => "Length",
        }
    }

    pub const PRIMARY: [SortMode; 2] = [SortMode::PlayCount, SortMode::DateAdded];
    pub const ALL: [SortMode; 5] = [
        SortMode::PlayCount,
        SortMode::DateAdded,
        SortMode::Title,
        SortMode::Artist,
        SortMode::Duration,
    ];
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum SortDirection {
    #[default]
    Desc,
    Asc,
}

impl SortDirection {
    pub fn toggle(self) -> Self {
        match self {
            SortDirection::Desc => SortDirection::Asc,
            SortDirection::Asc => SortDirection::Desc,
        }
    }

    pub fn arrow(self) -> &'static str {
        match self {
            SortDirection::Desc => "↓",
            SortDirection::Asc => "↑",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum RepeatMode {
    #[default]
    Off,
    All,
    One,
}

impl RepeatMode {
    pub fn next(self) -> Self {
        match self {
            RepeatMode::Off => RepeatMode::All,
            RepeatMode::All => RepeatMode::One,
            RepeatMode::One => RepeatMode::Off,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            RepeatMode::Off => "Off",
            RepeatMode::All => "All",
            RepeatMode::One => "One",
        }
    }
}

/// Strictly Dark-Mode-Only UI themes selectable in Settings.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum UiTheme {
    /// YouTube Music signature pure dark (#030303) + crimson (#FF0033).
    #[default]
    YtMusic,
    /// True AMOLED zero-power black (#000000) + crisp white accent.
    OledPitch,
    /// Deep navy-charcoal (#0A0F1E) + periwinkle blue (#5B9DFF).
    MidnightSlate,
    /// Warm studio console charcoal (#111113) + amber VU-meter (#F5A623).
    CompactStudio,
}

impl UiTheme {
    pub const ALL: [UiTheme; 4] = [
        UiTheme::YtMusic,
        UiTheme::OledPitch,
        UiTheme::MidnightSlate,
        UiTheme::CompactStudio,
    ];

    pub fn label(self) -> &'static str {
        match self {
            UiTheme::YtMusic => "YT Music Dark",
            UiTheme::OledPitch => "OLED Pitch Black",
            UiTheme::MidnightSlate => "Midnight Slate",
            UiTheme::CompactStudio => "Studio Charcoal",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            UiTheme::YtMusic => "Signature dark canvas with crimson accent & rounded cards",
            UiTheme::OledPitch => "True #000 black for AMOLED battery savings & sharp contrast",
            UiTheme::MidnightSlate => "Deep indigo-slate surfaces with cool electric blue highlight",
            UiTheme::CompactStudio => "Warm studio console aesthetic with amber play-count meters",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum UiDensity {
    #[default]
    Comfortable,
    Compact,
}

impl UiDensity {
    pub fn label(self) -> &'static str {
        match self {
            UiDensity::Comfortable => "Comfortable",
            UiDensity::Compact => "Compact",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum EqPreset {
    #[default]
    Flat,
    BassBoost,
    Rock,
    Pop,
    Acoustic,
    Vocal,
    Electronic,
    LateNight,
    Custom,
}

impl EqPreset {
    pub const PRESETS: [EqPreset; 8] = [
        EqPreset::Flat,
        EqPreset::BassBoost,
        EqPreset::Rock,
        EqPreset::Pop,
        EqPreset::Acoustic,
        EqPreset::Vocal,
        EqPreset::Electronic,
        EqPreset::LateNight,
    ];

    pub fn label(self) -> &'static str {
        match self {
            EqPreset::Flat => "Flat",
            EqPreset::BassBoost => "Bass",
            EqPreset::Rock => "Rock",
            EqPreset::Pop => "Pop",
            EqPreset::Acoustic => "Acoustic",
            EqPreset::Vocal => "Vocal",
            EqPreset::Electronic => "EDM",
            EqPreset::LateNight => "Night",
            EqPreset::Custom => "Custom",
        }
    }

    /// 5-band gains in millibels (-1200..+1200 = -12 dB .. +12 dB): [60Hz, 230Hz, 910Hz, 3.6kHz, 14kHz].
    pub fn bands_mb(self) -> [i16; 5] {
        match self {
            EqPreset::Flat => [0, 0, 0, 0, 0],
            EqPreset::BassBoost => [650, 420, 80, -50, 120],
            EqPreset::Rock => [450, 220, -120, 260, 480],
            EqPreset::Pop => [-120, 240, 420, 240, -80],
            EqPreset::Acoustic => [300, 180, 120, 320, 260],
            EqPreset::Vocal => [-220, -80, 450, 360, 120],
            EqPreset::Electronic => [580, 260, -100, 220, 520],
            EqPreset::LateNight => [280, 100, -180, -100, -250],
            EqPreset::Custom => [0, 0, 0, 0, 0],
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Default)]
pub struct LoopAB {
    pub a_ms: Option<u64>,
    pub b_ms: Option<u64>,
}

impl LoopAB {
    pub fn is_active(&self) -> bool {
        matches!((self.a_ms, self.b_ms), (Some(a), Some(b)) if b > a + 500)
    }

    pub fn clear(&mut self) {
        self.a_ms = None;
        self.b_ms = None;
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AppSettings {
    pub theme: UiTheme,
    pub density: UiDensity,
    /// Like YouTube Music: ON keeps playing in background with media notification.
    /// OFF pauses playback cleanly when the app leaves the foreground.
    pub background_play: bool,
    pub sort_mode: SortMode,
    pub sort_direction: SortDirection,
    pub show_play_count_badge: bool,
    pub pause_on_headset_unplug: bool,
    pub resume_on_startup: bool,
    /// Minimum percent of song played before counting a play (default 40%).
    pub play_count_threshold_pct: u8,
    /// Hard minimum seconds before counting a play (default 25s).
    pub play_count_min_sec: u32,
    /// Folder substrings to hide from library.
    pub excluded_folders: Vec<String>,
    /// Playback speed multiplier (0.5 .. 2.0).
    pub playback_speed: f32,
    pub eq_enabled: bool,
    pub eq_preset: EqPreset,
    /// 5-band gains in millibels (-1200..+1200).
    pub eq_bands_mb: [i16; 5],
    /// Bass boost strength (0..1000).
    pub bass_boost: u16,
    /// Optional Xiaomi sync history summary.
    pub last_xiaomi_sync_at: Option<i64>,
    pub last_xiaomi_sync_count: usize,
    /// Always enforced true by design per user requirement (> 1 minute MP3 filter).
    pub min_duration_filter_enabled: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: UiTheme::YtMusic,
            density: UiDensity::Comfortable,
            background_play: true,
            sort_mode: SortMode::PlayCount,
            sort_direction: SortDirection::Desc,
            show_play_count_badge: true,
            pause_on_headset_unplug: true,
            resume_on_startup: false,
            play_count_threshold_pct: 40,
            play_count_min_sec: 25,
            excluded_folders: Vec::new(),
            playback_speed: 1.0,
            eq_enabled: false,
            eq_preset: EqPreset::Flat,
            eq_bands_mb: [0, 0, 0, 0, 0],
            bass_boost: 0,
            last_xiaomi_sync_at: None,
            last_xiaomi_sync_count: 0,
            min_duration_filter_enabled: true,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PlaybackState {
    pub current_track_id: Option<String>,
    pub position_ms: u64,
    pub shuffle: bool,
    pub repeat: RepeatMode,
    pub queue_ids: Vec<String>,
}

/// Complete persisted app state.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppState {
    pub schema_version: u32,
    pub settings: AppSettings,
    pub overrides: BTreeMap<String, TrackOverride>,
    pub playlists: Vec<Playlist>,
    pub playback: PlaybackState,
    /// Track IDs in recently played order (newest first, capped at 100).
    pub recent_track_ids: Vec<String>,
    /// Total cumulative listening time in milliseconds.
    pub total_listening_ms: u64,
    /// Total tracks hidden by the > 1 minute filter during the last scan.
    pub filtered_short_count: usize,
    /// Total non-MP3 audio files skipped during last scan.
    pub filtered_non_mp3_count: usize,
    /// Cached track metadata for instant cold-start before fresh MediaStore scan finishes.
    #[serde(default)]
    pub cached_tracks: Vec<Track>,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            schema_version: 1,
            settings: AppSettings::default(),
            overrides: BTreeMap::new(),
            playlists: Vec::new(),
            playback: PlaybackState::default(),
            recent_track_ids: Vec::new(),
            total_listening_ms: 0,
            filtered_short_count: 0,
            filtered_non_mp3_count: 0,
            cached_tracks: Vec::new(),
        }
    }
}

impl AppState {
    pub fn record_play(&mut self, track_id: &str, now_sec: i64) {
        let entry = self.overrides.entry(track_id.to_string()).or_default();
        entry.play_count = entry.play_count.saturating_add(1);
        entry.last_played_at = Some(now_sec);

        self.recent_track_ids.retain(|id| id != track_id);
        self.recent_track_ids.insert(0, track_id.to_string());
        if self.recent_track_ids.len() > 100 {
            self.recent_track_ids.truncate(100);
        }

        if let Some(t) = self.cached_tracks.iter_mut().find(|t| t.id == track_id) {
            t.play_count = entry.play_count;
            t.last_played_at = entry.last_played_at;
        }
    }

    pub fn set_play_count(&mut self, track_id: &str, count: u32) {
        let entry = self.overrides.entry(track_id.to_string()).or_default();
        entry.play_count = count;
        if let Some(t) = self.cached_tracks.iter_mut().find(|t| t.id == track_id) {
            t.play_count = count;
        }
    }

    pub fn toggle_favorite(&mut self, track_id: &str) -> bool {
        let entry = self.overrides.entry(track_id.to_string()).or_default();
        entry.favorite = !entry.favorite;
        let fav = entry.favorite;
        if let Some(t) = self.cached_tracks.iter_mut().find(|t| t.id == track_id) {
            t.favorite = fav;
        }
        fav
    }

    pub fn apply_overrides_to_tracks(&self, tracks: &mut [Track]) {
        for t in tracks.iter_mut() {
            if let Some(ov) = self.overrides.get(&t.id) {
                t.play_count = ov.play_count;
                t.xiaomi_play_count = ov.xiaomi_play_count;
                t.last_played_at = ov.last_played_at;
                t.favorite = ov.favorite;
            }
        }
    }

    pub fn create_playlist(&mut self, name: String, now_sec: i64) -> String {
        let clean = name.trim();
        let id = format!("pl_{}_{}", now_sec, self.playlists.len() + 1);
        let pl = Playlist::new(id.clone(), clean.to_string(), now_sec);
        self.playlists.push(pl);
        id
    }

    pub fn add_track_to_playlist(&mut self, playlist_id: &str, track_id: &str, now_sec: i64) -> bool {
        if let Some(pl) = self.playlists.iter_mut().find(|p| p.id == playlist_id) {
            if !pl.track_ids.iter().any(|id| id == track_id) {
                pl.track_ids.push(track_id.to_string());
                pl.updated_at = now_sec;
                return true;
            }
        }
        false
    }

    pub fn remove_track_from_playlist(&mut self, playlist_id: &str, track_id: &str, now_sec: i64) {
        if let Some(pl) = self.playlists.iter_mut().find(|p| p.id == playlist_id) {
            pl.track_ids.retain(|id| id != track_id);
            pl.updated_at = now_sec;
        }
    }

    pub fn rename_playlist(&mut self, playlist_id: &str, new_name: String, now_sec: i64) {
        let clean = new_name.trim();
        if clean.is_empty() {
            return;
        }
        if let Some(pl) = self.playlists.iter_mut().find(|p| p.id == playlist_id) {
            pl.name = clean.to_string();
            pl.updated_at = now_sec;
        }
    }

    pub fn delete_playlist(&mut self, playlist_id: &str) {
        self.playlists.retain(|p| p.id != playlist_id);
    }
}

/// Stable normalized track ID derived from lowercase path or filename.
pub fn make_track_id(path: &str) -> String {
    let norm = path.replace('\\', "/").trim().to_ascii_lowercase();
    // FNV-1a 64-bit hash: tiny, deterministic across platforms, zero dependencies.
    let mut hash: u64 = 0xcbf29ce484222325;
    for b in norm.bytes() {
        hash ^= b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    let fname = norm.rsplit('/').next().unwrap_or(&norm);
    let slug: String = fname
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .take(24)
        .collect();
    format!("trk_{}_{:016x}", slug, hash)
}

pub fn hue_from_key(key: &str) -> f32 {
    let mut hash: u32 = 2166136261;
    for b in key.bytes() {
        hash ^= b as u32;
        hash = hash.wrapping_mul(16777619);
    }
    (hash % 360) as f32
}

pub fn format_ms(ms: u64) -> String {
    let total_sec = ms / 1000;
    let h = total_sec / 3600;
    let m = (total_sec % 3600) / 60;
    let s = total_sec % 60;
    if h > 0 {
        format!("{}:{:02}:{:02}", h, m, s)
    } else {
        format!("{}:{:02}", m, s)
    }
}

pub fn format_relative_date(unix_sec: i64, now_sec: i64) -> String {
    if unix_sec <= 0 {
        return "Unknown".to_string();
    }
    let diff = now_sec.saturating_sub(unix_sec);
    if diff < 60 {
        "Just now".to_string()
    } else if diff < 3600 {
        format!("{}m ago", diff / 60)
    } else if diff < 86_400 {
        format!("{}h ago", diff / 3600)
    } else if diff < 86_400 * 30 {
        format!("{}d ago", diff / 86_400)
    } else if diff < 86_400 * 365 {
        format!("{}mo ago", diff / (86_400 * 30))
    } else {
        format!("{}y ago", diff / (86_400 * 365))
    }
}

pub fn format_listening_duration(ms: u64) -> String {
    let mins = ms / 60_000;
    let hrs = mins / 60;
    if hrs > 0 {
        format!("{}h {}m", hrs, mins % 60)
    } else {
        format!("{}m", mins)
    }
}

pub fn format_file_size(bytes: u64) -> String {
    if bytes >= 1_048_576 {
        format!("{:.1} MB", bytes as f64 / 1_048_576.0)
    } else if bytes >= 1024 {
        format!("{} KB", bytes / 1024)
    } else {
        format!("{} B", bytes)
    }
}
