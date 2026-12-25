pub mod bridge;
pub mod library;
pub mod lyrics;
pub mod model;
pub mod mp3;
pub mod store;
pub mod xiaomi_sync;

pub use bridge::{BridgeCommand, BridgeEvent, EqInfo, PlaybackSnapshot, ScannedTrack};
pub use library::{
    build_stats, compute_smart_playlist, filter_and_sort_tracks, group_by_album, group_by_artist,
    group_by_folder, is_eligible_mp3, GroupSummary, ListeningStats, SmartPlaylistKind,
    MIN_TRACK_DURATION_MS,
};
pub use lyrics::{parse_lrc, LyricLine, SyncedLyrics};
pub use model::{
    format_file_size, format_listening_duration, format_ms, format_relative_date, hue_from_key,
    make_track_id, AppSettings, AppState, EqPreset, LoopAB, PlaybackState, Playlist, RepeatMode,
    SortDirection, SortMode, Track, TrackOverride, UiDensity, UiTheme,
};
pub use mp3::{extract_mp3_cover_art, parse_mp3_file, parse_mp3_metadata, Mp3Meta};
pub use store::{load_state, save_state, export_backup_json, import_backup_json};
pub use xiaomi_sync::{
    apply_sync_records, parse_sync_payload, preview_sync, MergeStrategy, SyncMatchConfidence,
    SyncPreviewItem, SyncRecord, SyncReport, XIAOMI_SYNC_GUIDE,
};
