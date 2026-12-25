use serde::{Deserialize, Serialize};

/// Raw track record delivered from Android MediaStore scan or desktop folder scan.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScannedTrack {
    pub path: String,
    pub filename: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub genre: String,
    pub duration_ms: u64,
    pub size_bytes: u64,
    pub date_added: i64,
    pub date_modified: i64,
    pub content_uri: Option<String>,
    #[serde(default)]
    pub bitrate_kbps: u32,
    #[serde(default)]
    pub sample_rate_hz: u32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PlaybackSnapshot {
    pub is_playing: bool,
    pub position_ms: u64,
    pub duration_ms: u64,
    pub completed: bool,
    pub active_path: Option<String>,
    pub audio_session_id: i32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EqInfo {
    pub band_count: usize,
    pub min_mb: i16,
    pub max_mb: i16,
    pub center_hz: Vec<u32>,
}

/// Commands pushed from Rust UI to the platform backend (Android JNI or Desktop stub).
#[derive(Debug, Clone)]
pub enum BridgeCommand {
    RequestPermissionsAndScan,
    PlayTrack {
        path: String,
        content_uri: Option<String>,
        title: String,
        artist: String,
        album: String,
        duration_ms: u64,
        speed: f32,
        background_play: bool,
    },
    Pause,
    Resume,
    Stop,
    SeekTo(u64),
    SetSpeed(f32),
    SetBackgroundPlay(bool),
    SetEqualizer {
        enabled: bool,
        bands_mb: [i16; 5],
        bass_boost: u16,
    },
    SetNoisyPause(bool),
    OpenImportFilePicker,
    OpenExportBackupPicker {
        suggested_name: String,
        json_payload: String,
    },
    OpenTextPrompt {
        purpose: TextPromptPurpose,
        title: String,
        initial: String,
        hint: String,
    },
    CopyToClipboard(String),
    LoadLyricsForPath(String),
    ShowToast(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TextPromptPurpose {
    Search,
    NewPlaylist,
    RenamePlaylist(String),
    EditPlayCount(String),
    AddExcludedFolder,
}

/// Events pushed from the platform backend back into the Rust UI thread.
#[derive(Debug, Clone)]
pub enum BridgeEvent {
    LibraryScanned {
        tracks: Vec<ScannedTrack>,
        filtered_short_count: usize,
        filtered_non_mp3_count: usize,
    },
    PermissionDenied,
    PlaybackState(PlaybackSnapshot),
    MediaActionNext,
    MediaActionPrev,
    MediaActionTogglePlay,
    SafeInsets {
        top_dp: f32,
        bottom_dp: f32,
    },
    ImportFileLoaded {
        filename: String,
        payload: String,
    },
    ImportError(String),
    TextPromptSubmitted {
        purpose: TextPromptPurpose,
        text: String,
    },
    LyricsLoaded {
        path: String,
        content: Option<String>,
    },
    CoverArtLoaded {
        track_id: String,
        rgba: Vec<u8>,
        width: usize,
        height: usize,
    },
    StatusMessage(String),
    FilesDirReady(String),
    AppLifecycleBackground,
    AppLifecycleForeground,
}
