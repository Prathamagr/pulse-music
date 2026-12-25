pub mod icons;
pub mod theme;
pub mod ui;

#[cfg(target_os = "android")]
pub mod android_bridge;

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use egui::{pos2, vec2, Align2, CornerRadius, Frame, Margin, RichText, ScrollArea, Sense, Stroke};
use pulse_core::bridge::{BridgeCommand, BridgeEvent, ScannedTrack, TextPromptPurpose};
use pulse_core::{
    format_file_size, format_ms, hue_from_key, load_state, make_track_id, parse_lrc,
    parse_sync_payload, preview_sync, save_state, AppState, LoopAB, MergeStrategy, RepeatMode,
    SyncRecord, SyncReport, SyncedLyrics, Track,
};

use crate::icons::{
    paint_artwork_tile, paint_brand_logo, paint_explore, paint_home, paint_library, paint_next,
    paint_pause, paint_play, paint_search, paint_settings, paint_sync,
};
use crate::theme::{apply_theme, palette_for};
use crate::ui::explore::ExploreSubTab;
use crate::ui::{pill_chip, truncate_text, SheetOverlay, Tab};

/// Thread-safe event queue fed by Android Java callbacks (or desktop test harness).
static EVENT_QUEUE: OnceLock<Mutex<VecDeque<BridgeEvent>>> = OnceLock::new();

pub fn push_bridge_event(ev: BridgeEvent) {
    let q = EVENT_QUEUE.get_or_init(|| Mutex::new(VecDeque::new()));
    if let Ok(mut guard) = q.lock() {
        guard.push_back(ev);
    }
}

fn drain_bridge_events() -> Vec<BridgeEvent> {
    let q = EVENT_QUEUE.get_or_init(|| Mutex::new(VecDeque::new()));
    if let Ok(mut guard) = q.lock() {
        guard.drain(..).collect()
    } else {
        Vec::new()
    }
}

pub struct PulseApp {
    pub state: AppState,
    pub tracks: Vec<Track>,
    pub state_path: Option<PathBuf>,
    pub dirty: bool,
    pub last_save: Instant,

    // Navigation & overlays
    pub tab: Tab,
    pub sheet: SheetOverlay,
    pub explore_tab: ExploreSubTab,
    pub explore_detail: Option<(String, Vec<String>)>,
    pub active_playlist_id: Option<String>,
    pub selected_track_id: Option<String>,
    pub search_query: String,

    // Safe area insets (dp) for Android punch-hole & gesture nav bar
    pub inset_top_dp: f32,
    pub inset_bottom_dp: f32,

    // Playback state
    pub is_playing: bool,
    pub position_ms: u64,
    pub last_tick: Instant,
    pub played_ms_for_current: u64,
    pub counted_play_for_current: bool,
    pub loop_ab: LoopAB,
    pub sleep_timer_remaining_sec: Option<f32>,
    pub sleep_end_of_track: bool,

    // Lyrics
    pub show_lyrics: bool,
    pub active_lyrics_path: Option<String>,
    pub active_lyrics: Option<SyncedLyrics>,

    // Xiaomi sync flow
    pub sync_strategy: MergeStrategy,
    pub sync_source_label: String,
    pub sync_raw_records: Vec<SyncRecord>,
    pub sync_preview: Option<SyncReport>,

    // Desktop modal prompt fallback
    pub desktop_prompt: Option<(TextPromptPurpose, String, String, String)>,

    // Toast notification
    pub toast: Option<(String, Instant)>,

    // Platform command sink
    command_sink: Box<dyn Fn(BridgeCommand) + Send + Sync>,
    is_android: bool,
}

impl PulseApp {
    pub fn new(
        state_path: Option<PathBuf>,
        command_sink: Box<dyn Fn(BridgeCommand) + Send + Sync>,
        is_android: bool,
    ) -> Self {
        let state = state_path
            .as_ref()
            .map(|p| load_state(p))
            .unwrap_or_default();
        let mut tracks = state.cached_tracks.clone();
        state.apply_overrides_to_tracks(&mut tracks);

        let mut app = Self {
            state,
            tracks,
            state_path,
            dirty: false,
            last_save: Instant::now(),
            tab: Tab::Home,
            sheet: SheetOverlay::None,
            explore_tab: ExploreSubTab::Smart,
            explore_detail: None,
            active_playlist_id: None,
            selected_track_id: None,
            search_query: String::new(),
            inset_top_dp: if is_android { 28.0 } else { 0.0 },
            inset_bottom_dp: if is_android { 16.0 } else { 0.0 },
            is_playing: false,
            position_ms: 0,
            last_tick: Instant::now(),
            played_ms_for_current: 0,
            counted_play_for_current: false,
            loop_ab: LoopAB::default(),
            sleep_timer_remaining_sec: None,
            sleep_end_of_track: false,
            show_lyrics: false,
            active_lyrics_path: None,
            active_lyrics: None,
            sync_strategy: MergeStrategy::KeepHigher,
            sync_source_label: String::new(),
            sync_raw_records: Vec::new(),
            sync_preview: None,
            desktop_prompt: None,
            toast: None,
            command_sink,
            is_android,
        };

        if !is_android && app.tracks.is_empty() {
            app.seed_desktop_demo_library();
        }
        if is_android {
            app.request_scan();
        }
        app
    }

    fn seed_desktop_demo_library(&mut self) {
        let now = self.now_sec();
        let demo = [
            ("Midnight Echoes", "Aria Vance", "Neon Drift", "Music", 234_000_u64, 87_u32, 64_u32, 86400 * 2, true),
            ("Rain Over Tokyo", "Kaito", "Subway Tapes", "Downloads", 198_000, 62, 50, 86400 * 5, true),
            ("Velvet Horizon", "Sora & Miles", "After Hours", "MIUI/Music", 268_000, 49, 41, 86400 * 1, false),
            ("Solaris Drive", "Helios", "Orbit 04", "Music", 215_000, 31, 18, 86400 * 12, false),
            ("Paper Planes (Acoustic)", "Nadia Chen", "Rooftop", "Music", 185_000, 24, 24, 86400 * 3, true),
            ("Obsidian Bassline", "Rift", "Low End", "Downloads", 242_000, 19, 10, 86400 * 8, false),
            ("Static Lullaby", "Luma", "Glass Room", "MIUI/Music", 204_000, 14, 14, 86400 * 20, false),
            ("Golden Hour Loop", "Devon Park", "SummerTape", "Music", 164_000, 6, 0, 86400 * 0, false),
            ("Night Bus Home", "Elena Cruz", "City Lights", "Music", 281_000, 2, 0, 86400 * 4, false),
        ];

        for (title, artist, album, folder, dur, plays, mi_plays, age, fav) in demo {
            let path = format!("/storage/emulated/0/{}/{}.mp3", folder, title.to_lowercase().replace(' ', "_"));
            let id = make_track_id(&path);
            self.tracks.push(Track {
                id: id.clone(),
                filename: path.rsplit('/').next().unwrap_or(&path).to_string(),
                path,
                title: title.to_string(),
                artist: artist.to_string(),
                album: album.to_string(),
                genre: "Electronic".to_string(),
                year: Some(2026),
                duration_ms: dur,
                size_bytes: (dur / 1000) * 32_000,
                bitrate_kbps: 256,
                sample_rate_hz: 44100,
                date_added: now - age,
                date_modified: now - age,
                folder: folder.to_string(),
                play_count: plays,
                xiaomi_play_count: mi_plays,
                last_played_at: Some(now - age / 2),
                favorite: fav,
                content_uri: None,
                has_art: false,
                accent_hue: hue_from_key(title),
            });
        }
        self.state.filtered_short_count = 14;
        self.state.filtered_non_mp3_count = 3;
        self.state.settings.last_xiaomi_sync_at = Some(now - 3600 * 6);
        self.state.settings.last_xiaomi_sync_count = 7;
        self.state.playback.current_track_id = self.tracks.first().map(|t| t.id.clone());
        self.state.playback.queue_ids = self.tracks.iter().map(|t| t.id.clone()).collect();
        self.position_ms = 64_000;
        self.active_lyrics = Some(parse_lrc(
            "[00:00.00]City lights blur through the window glass\n\
             [00:18.00]Bassline rolling slow across the midnight sky\n\
             [00:36.00]Every echo keeps the rhythm alive tonight\n\
             [00:54.00]Turn the dial down, let the static drift away\n\
             [01:12.00]Pulse keeps counting every mile we replay\n\
             [01:30.00]Lost inside the dark where the music stays clear\n",
        ));
    }

    pub fn now_sec(&self) -> i64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0)
    }

    pub fn mark_dirty(&mut self) {
        self.dirty = true;
    }

    pub fn send_command(&self, cmd: BridgeCommand) {
        (self.command_sink)(cmd);
    }

    pub fn request_scan(&mut self) {
        self.send_command(BridgeCommand::RequestPermissionsAndScan);
        if !self.is_android {
            self.set_toast("Desktop demo library refreshed");
        }
    }

    pub fn set_toast(&mut self, msg: &str) {
        self.toast = Some((msg.to_string(), Instant::now()));
    }

    pub fn current_track_id(&self) -> Option<String> {
        self.state.playback.current_track_id.clone()
    }

    pub fn current_track(&self) -> Option<&Track> {
        let id = self.state.playback.current_track_id.as_deref()?;
        self.tracks.iter().find(|t| t.id == id)
    }

    pub fn play_track_from_list(&mut self, track_id: &str, queue_ids: Vec<String>) {
        if let Some(t) = self.tracks.iter().find(|x| x.id == track_id).cloned() {
            self.state.playback.current_track_id = Some(track_id.to_string());
            self.state.playback.queue_ids = queue_ids;
            self.position_ms = 0;
            self.played_ms_for_current = 0;
            self.counted_play_for_current = false;
            self.loop_ab.clear();
            self.is_playing = true;
            self.active_lyrics_path = None;
            self.active_lyrics = None;
            if self.show_lyrics {
                self.ensure_lyrics_loaded(&t.path);
            }
            self.send_command(BridgeCommand::PlayTrack {
                path: t.path.clone(),
                content_uri: t.content_uri.clone(),
                title: t.display_title().to_string(),
                artist: t.display_artist().to_string(),
                album: t.display_album().to_string(),
                duration_ms: t.duration_ms,
                speed: self.state.settings.playback_speed,
                background_play: self.state.settings.background_play,
            });
            self.push_equalizer();
            self.mark_dirty();
        }
    }

    pub fn play_shuffled(&mut self, mut ids: Vec<String>) {
        if ids.is_empty() {
            return;
        }
        // Deterministic-free fast Fisher-Yates shuffle seeded by system time
        let mut seed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(1234567);
        for i in (1..ids.len()).rev() {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            let j = (seed as usize) % (i + 1);
            ids.swap(i, j);
        }
        self.state.playback.shuffle = true;
        let first = ids[0].clone();
        self.play_track_from_list(&first, ids);
    }

    pub fn toggle_shuffle(&mut self) {
        self.state.playback.shuffle = !self.state.playback.shuffle;
        self.set_toast(if self.state.playback.shuffle {
            "Shuffle ON"
        } else {
            "Shuffle OFF"
        });
        self.mark_dirty();
    }

    pub fn toggle_play_pause(&mut self) {
        if self.current_track().is_none() {
            if let Some(first) = self.tracks.first().cloned() {
                let ids: Vec<String> = self.tracks.iter().map(|t| t.id.clone()).collect();
                self.play_track_from_list(&first.id, ids);
            }
            return;
        }
        self.is_playing = !self.is_playing;
        if self.is_playing {
            self.send_command(BridgeCommand::Resume);
        } else {
            self.send_command(BridgeCommand::Pause);
        }
    }

    pub fn play_next(&mut self) {
        if self.sleep_end_of_track {
            self.sleep_end_of_track = false;
            self.is_playing = false;
            self.send_command(BridgeCommand::Pause);
            self.set_toast("Sleep timer finished");
            return;
        }
        let q = self.state.playback.queue_ids.clone();
        if q.is_empty() {
            return;
        }
        let cur = self.current_track_id();
        let next_idx = if let Some(ref cid) = cur {
            if let Some(i) = q.iter().position(|x| x == cid) {
                if self.state.playback.repeat == RepeatMode::One {
                    i
                } else if i + 1 < q.len() {
                    i + 1
                } else if self.state.playback.repeat == RepeatMode::All {
                    0
                } else {
                    self.is_playing = false;
                    self.send_command(BridgeCommand::Pause);
                    return;
                }
            } else {
                0
            }
        } else {
            0
        };
        let next_id = q[next_idx].clone();
        self.play_track_from_list(&next_id, q);
    }

    pub fn play_prev(&mut self) {
        if self.position_ms > 3500 {
            self.seek_to(0);
            return;
        }
        let q = self.state.playback.queue_ids.clone();
        if q.is_empty() {
            return;
        }
        let cur = self.current_track_id();
        let prev_idx = cur
            .as_ref()
            .and_then(|cid| q.iter().position(|x| x == cid))
            .map(|i| if i == 0 { q.len() - 1 } else { i - 1 })
            .unwrap_or(0);
        let prev_id = q[prev_idx].clone();
        self.play_track_from_list(&prev_id, q);
    }

    pub fn seek_to(&mut self, ms: u64) {
        self.position_ms = ms;
        self.send_command(BridgeCommand::SeekTo(ms));
    }

    pub fn set_speed(&mut self, speed: f32) {
        self.state.settings.playback_speed = speed.clamp(0.5, 2.0);
        self.send_command(BridgeCommand::SetSpeed(self.state.settings.playback_speed));
        self.mark_dirty();
    }

    pub fn set_background_play(&mut self, enabled: bool) {
        self.state.settings.background_play = enabled;
        self.send_command(BridgeCommand::SetBackgroundPlay(enabled));
        self.set_toast(if enabled {
            "Background Play ON (notification controls active)"
        } else {
            "Background Play OFF (pauses when leaving app)"
        });
        self.mark_dirty();
    }

    pub fn push_equalizer(&self) {
        self.send_command(BridgeCommand::SetEqualizer {
            enabled: self.state.settings.eq_enabled,
            bands_mb: self.state.settings.eq_bands_mb,
            bass_boost: self.state.settings.bass_boost,
        });
    }

    pub fn toggle_favorite(&mut self, track_id: &str) {
        let fav = self.state.toggle_favorite(track_id);
        if let Some(t) = self.tracks.iter_mut().find(|x| x.id == track_id) {
            t.favorite = fav;
        }
        self.mark_dirty();
    }

    pub fn ensure_lyrics_loaded(&mut self, path: &str) {
        if self.active_lyrics_path.as_deref() == Some(path) {
            return;
        }
        self.active_lyrics_path = Some(path.to_string());
        self.send_command(BridgeCommand::LoadLyricsForPath(path.to_string()));
    }

    pub fn cycle_ab_loop(&mut self) {
        match (self.loop_ab.a_ms, self.loop_ab.b_ms) {
            (None, _) => {
                self.loop_ab.a_ms = Some(self.position_ms);
                self.set_toast(&format!("Loop Point A set at {}", format_ms(self.position_ms)));
            }
            (Some(a), None) => {
                if self.position_ms > a + 500 {
                    self.loop_ab.b_ms = Some(self.position_ms);
                    self.set_toast("A-B Loop Active");
                } else {
                    self.loop_ab.clear();
                    self.set_toast("Point B must be after A");
                }
            }
            (Some(_), Some(_)) => {
                self.loop_ab.clear();
                self.set_toast("A-B Loop Cleared");
            }
        }
    }

    pub fn sleep_timer_label(&self) -> Option<String> {
        if self.sleep_end_of_track {
            return Some("End".to_string());
        }
        self.sleep_timer_remaining_sec.map(|s| {
            let mins = ((s / 60.0).ceil() as u32).max(1);
            format!("{mins}m")
        })
    }

    pub fn open_text_prompt(&mut self, purpose: TextPromptPurpose, title: &str, initial: &str, hint: &str) {
        if self.is_android {
            self.send_command(BridgeCommand::OpenTextPrompt {
                purpose,
                title: title.to_string(),
                initial: initial.to_string(),
                hint: hint.to_string(),
            });
        } else {
            self.desktop_prompt = Some((purpose, title.to_string(), initial.to_string(), hint.to_string()));
        }
    }

    pub fn recompute_sync_preview(&mut self) {
        if self.sync_raw_records.is_empty() {
            return;
        }
        self.sync_preview = Some(preview_sync(
            &self.sync_source_label,
            &self.sync_raw_records,
            &self.tracks,
            self.sync_strategy,
        ));
    }

    fn handle_text_prompt_submit(&mut self, purpose: TextPromptPurpose, text: String) {
        let now = self.now_sec();
        match purpose {
            TextPromptPurpose::Search => {
                self.search_query = text.trim().to_string();
                self.tab = Tab::Home;
                self.sheet = SheetOverlay::None;
            }
            TextPromptPurpose::NewPlaylist => {
                if !text.trim().is_empty() {
                    let id = self.state.create_playlist(text, now);
                    self.active_playlist_id = Some(id);
                    self.tab = Tab::Library;
                    self.mark_dirty();
                    self.set_toast("Playlist created");
                }
            }
            TextPromptPurpose::RenamePlaylist(pl_id) => {
                self.state.rename_playlist(&pl_id, text, now);
                self.mark_dirty();
            }
            TextPromptPurpose::EditPlayCount(track_id) => {
                if let Ok(val) = text.trim().parse::<u32>() {
                    self.state.set_play_count(&track_id, val);
                    if let Some(t) = self.tracks.iter_mut().find(|x| x.id == track_id) {
                        t.play_count = val;
                    }
                    self.mark_dirty();
                    self.set_toast(&format!("Play count updated to {val}"));
                }
            }
            TextPromptPurpose::AddExcludedFolder => {
                let clean = text.trim().to_string();
                if !clean.is_empty() && !self.state.settings.excluded_folders.contains(&clean) {
                    self.state.settings.excluded_folders.push(clean);
                    self.mark_dirty();
                }
            }
        }
    }

    fn apply_scanned_library(
        &mut self,
        scanned: Vec<ScannedTrack>,
        filtered_short_count: usize,
        filtered_non_mp3_count: usize,
    ) {
        let mut tracks = Vec::with_capacity(scanned.len());
        for s in scanned {
            let id = make_track_id(&s.path);
            let folder = s
                .path
                .replace('\\', "/")
                .rsplit('/')
                .nth(1)
                .unwrap_or("Music")
                .to_string();
            let title = if s.title.trim().is_empty() {
                s.filename
                    .strip_suffix(".mp3")
                    .or_else(|| s.filename.strip_suffix(".MP3"))
                    .unwrap_or(&s.filename)
                    .to_string()
            } else {
                s.title
            };
            let hue = hue_from_key(&title);
            tracks.push(Track {
                id,
                path: s.path,
                filename: s.filename,
                title,
                artist: s.artist,
                album: s.album,
                genre: s.genre,
                year: None,
                duration_ms: s.duration_ms,
                size_bytes: s.size_bytes,
                bitrate_kbps: s.bitrate_kbps,
                sample_rate_hz: s.sample_rate_hz,
                date_added: s.date_added,
                date_modified: s.date_modified,
                folder,
                play_count: 0,
                xiaomi_play_count: 0,
                last_played_at: None,
                favorite: false,
                content_uri: s.content_uri,
                has_art: false,
                accent_hue: hue,
            });
        }
        self.state.apply_overrides_to_tracks(&mut tracks);
        self.state.filtered_short_count = filtered_short_count;
        self.state.filtered_non_mp3_count = filtered_non_mp3_count;
        self.state.cached_tracks = tracks.clone();
        self.tracks = tracks;
        self.mark_dirty();
        self.set_toast(&format!(
            "Found {} MP3s (>1m), {} short hidden",
            self.tracks.len(),
            filtered_short_count
        ));
    }

    fn process_events_and_timers(&mut self) {
        for ev in drain_bridge_events() {
            match ev {
                BridgeEvent::LibraryScanned {
                    tracks,
                    filtered_short_count,
                    filtered_non_mp3_count,
                } => self.apply_scanned_library(tracks, filtered_short_count, filtered_non_mp3_count),
                BridgeEvent::PermissionDenied => {
                    self.set_toast("Audio permission denied — enable in Android Settings");
                }
                BridgeEvent::PlaybackState(snap) => {
                    self.is_playing = snap.is_playing;
                    if snap.duration_ms > 0 {
                        self.position_ms = snap.position_ms;
                    }
                    if snap.completed {
                        self.play_next();
                    }
                }
                BridgeEvent::MediaActionNext => self.play_next(),
                BridgeEvent::MediaActionPrev => self.play_prev(),
                BridgeEvent::MediaActionTogglePlay => self.toggle_play_pause(),
                BridgeEvent::SafeInsets { top_dp, bottom_dp } => {
                    self.inset_top_dp = top_dp.max(0.0);
                    self.inset_bottom_dp = bottom_dp.max(0.0);
                }
                BridgeEvent::ImportFileLoaded { filename, payload } => {
                    match parse_sync_payload(&payload) {
                        Ok(records) => {
                            self.sync_source_label = filename;
                            self.sync_raw_records = records;
                            self.recompute_sync_preview();
                            self.tab = Tab::Sync;
                            self.set_toast("Parsed sync file — review preview");
                        }
                        Err(err) => {
                            self.set_toast(&format!("Import error: {err}"));
                        }
                    }
                }
                BridgeEvent::ImportError(e) => {
                    self.set_toast(&format!("Import failed: {e}"));
                }
                BridgeEvent::TextPromptSubmitted { purpose, text } => {
                    self.handle_text_prompt_submit(purpose, text);
                }
                BridgeEvent::LyricsLoaded { path, content } => {
                    if self.active_lyrics_path.as_deref() == Some(path.as_str()) {
                        self.active_lyrics = content.map(|raw| parse_lrc(&raw));
                    }
                }
                BridgeEvent::CoverArtLoaded { .. } => {}
                BridgeEvent::StatusMessage(m) => self.set_toast(&m),
                BridgeEvent::FilesDirReady(dir) => {
                    let p = PathBuf::from(dir).join("pulse_state.json");
                    if self.state_path.is_none() {
                        let loaded = load_state(&p);
                        self.state = loaded;
                        self.tracks = self.state.cached_tracks.clone();
                        self.state.apply_overrides_to_tracks(&mut self.tracks);
                        self.state_path = Some(p);
                    }
                }
                BridgeEvent::AppLifecycleBackground => {
                    if !self.state.settings.background_play && self.is_playing {
                        self.is_playing = false;
                        self.send_command(BridgeCommand::Pause);
                    }
                }
                BridgeEvent::AppLifecycleForeground => {}
            }
        }

        // Advance playback timers & play-count threshold tracker
        let now = Instant::now();
        let dt_ms = now.duration_since(self.last_tick).as_millis() as u64;
        self.last_tick = now;

        if self.is_playing && dt_ms < 2000 {
            if !self.is_android {
                self.position_ms = self.position_ms.saturating_add(
                    (dt_ms as f32 * self.state.settings.playback_speed) as u64,
                );
            }
            self.played_ms_for_current = self.played_ms_for_current.saturating_add(dt_ms);
            self.state.total_listening_ms = self.state.total_listening_ms.saturating_add(dt_ms);

            if let Some(track) = self.current_track().cloned() {
                // Enforce A-B loop
                if self.loop_ab.is_active() {
                    if let (Some(a), Some(b)) = (self.loop_ab.a_ms, self.loop_ab.b_ms) {
                        if self.position_ms >= b {
                            self.seek_to(a);
                        }
                    }
                }

                // Increment play count once threshold is met (so quick skips never inflate stats!)
                if !self.counted_play_for_current {
                    let min_ms = (self.state.settings.play_count_min_sec as u64) * 1000;
                    let pct_ms = track.duration_ms.saturating_mul(self.state.settings.play_count_threshold_pct as u64) / 100;
                    let target = pct_ms.min(min_ms.max(15_000));
                    if self.played_ms_for_current >= target {
                        self.counted_play_for_current = true;
                        let now_sec = self.now_sec();
                        self.state.record_play(&track.id, now_sec);
                        if let Some(t) = self.tracks.iter_mut().find(|x| x.id == track.id) {
                            t.play_count = t.play_count.saturating_add(1);
                            t.last_played_at = Some(now_sec);
                        }
                        self.mark_dirty();
                    }
                }

                if !self.is_android && self.position_ms >= track.duration_ms {
                    self.play_next();
                }
            }
        }

        // Sleep timer countdown
        if let Some(rem) = self.sleep_timer_remaining_sec.as_mut() {
            if self.is_playing {
                *rem -= dt_ms as f32 / 1000.0;
                if *rem <= 0.0 {
                    self.sleep_timer_remaining_sec = None;
                    self.is_playing = false;
                    self.send_command(BridgeCommand::Pause);
                    self.set_toast("Sleep timer paused playback");
                }
            }
        }

        // Clear expired toast
        if let Some((_, t)) = &self.toast {
            if t.elapsed().as_secs_f32() > 3.0 {
                self.toast = None;
            }
        }

        // Atomic debounced save to disk
        if self.dirty && self.last_save.elapsed().as_millis() > 600 {
            if let Some(path) = &self.state_path {
                let _ = save_state(path, &self.state);
            }
            self.dirty = false;
            self.last_save = Instant::now();
        }
    }
}

impl eframe::App for PulseApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.process_events_and_timers();
        apply_theme(ctx, self.state.settings.theme, self.state.settings.density);
        let p = palette_for(self.state.settings.theme);

        if self.is_playing || self.toast.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(200));
        }

        // Full-screen Now Playing / Queue / Equalizer overlay
        if matches!(
            self.sheet,
            SheetOverlay::NowPlaying | SheetOverlay::Queue | SheetOverlay::Equalizer
        ) {
            egui::CentralPanel::default()
                .frame(
                    Frame::NONE
                        .fill(p.bg)
                        .inner_margin(Margin {
                            left: 16,
                            right: 16,
                            top: (self.inset_top_dp as i8).saturating_add(10),
                            bottom: (self.inset_bottom_dp as i8).saturating_add(12),
                        }),
                )
                .show(ctx, |ui| match self.sheet {
                    SheetOverlay::NowPlaying => ui::player::render(self, ui, &p),
                    SheetOverlay::Queue => {
                        ScrollArea::vertical().show(ui, |ui| ui::queue::render(self, ui, &p));
                    }
                    SheetOverlay::Equalizer => {
                        ScrollArea::vertical().show(ui, |ui| ui::equalizer::render(self, ui, &p));
                    }
                    _ => {}
                });
        } else {
            // Top bar (YouTube Music style: brand logo, title, search, sync indicator)
            egui::TopBottomPanel::top("pulse_top_bar")
                .frame(
                    Frame::NONE
                        .fill(p.bg)
                        .inner_margin(Margin {
                            left: 14,
                            right: 12,
                            top: (self.inset_top_dp as i8).saturating_add(10),
                            bottom: 8,
                        }),
                )
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        let (lr, _) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::hover());
                        paint_brand_logo(ui.painter(), lr.center(), 26.0, p.accent);
                        ui.label(RichText::new("Pulse").size(20.0).strong().color(p.text));
                        ui.label(
                            RichText::new(if self.state.settings.background_play {
                                "BG"
                            } else {
                                "FG"
                            })
                            .size(9.5)
                            .color(if self.state.settings.background_play {
                                p.accent
                            } else {
                                p.text_muted
                            })
                            .strong(),
                        );

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let (sr, sresp) = ui.allocate_exact_size(vec2(36.0, 34.0), Sense::click());
                            paint_search(ui.painter(), sr.center(), 20.0, p.text);
                            if sresp.clicked() {
                                let cur = self.search_query.clone();
                                self.open_text_prompt(
                                    TextPromptPurpose::Search,
                                    "Search MP3 Library",
                                    &cur,
                                    "Song, artist, album or folder…",
                                );
                            }

                            if ui
                                .add(
                                    egui::Button::new(RichText::new("Scan").size(11.5).color(p.text_secondary))
                                        .fill(p.surface_elevated)
                                        .corner_radius(CornerRadius::same(14))
                                        .min_size(vec2(48.0, 26.0)),
                                )
                                .clicked()
                            {
                                self.request_scan();
                            }
                        });
                    });
                });

            // Bottom area: persistent floating mini-player + 5-tab navigation bar
            egui::TopBottomPanel::bottom("pulse_bottom_dock")
                .frame(
                    Frame::NONE
                        .fill(p.surface)
                        .stroke(Stroke::new(1.0, p.divider))
                        .inner_margin(Margin {
                            left: 8,
                            right: 8,
                            top: 6,
                            bottom: (self.inset_bottom_dp as i8).saturating_add(6),
                        }),
                )
                .show(ctx, |ui| {
                    // Persistent Mini-Player (if a track is loaded)
                    if let Some(track) = self.current_track().cloned() {
                        let dur = track.duration_ms.max(1) as f32;
                        let prog = (self.position_ms as f32 / dur).clamp(0.0, 1.0);
                        let (mini_rect, mini_resp) =
                            ui.allocate_exact_size(vec2(ui.available_width(), 56.0), Sense::click());
                        let pt = ui.painter();
                        pt.rect_filled(mini_rect, CornerRadius::same(10), p.surface_elevated);
                        // Thin hairline progress bar along bottom edge
                        let pb_y = mini_rect.bottom() - 2.0;
                        pt.line_segment(
                            [pos2(mini_rect.left() + 8.0, pb_y), pos2(mini_rect.right() - 8.0, pb_y)],
                            Stroke::new(2.0, p.divider),
                        );
                        pt.line_segment(
                            [
                                pos2(mini_rect.left() + 8.0, pb_y),
                                pos2(
                                    mini_rect.left() + 8.0 + (mini_rect.width() - 16.0) * prog,
                                    pb_y,
                                ),
                            ],
                            Stroke::new(2.2, p.accent),
                        );

                        let art_r = egui::Rect::from_center_size(
                            pos2(mini_rect.left() + 28.0, mini_rect.center().y - 1.0),
                            vec2(40.0, 40.0),
                        );
                        paint_artwork_tile(
                            pt,
                            art_r,
                            track.accent_hue,
                            track.display_title(),
                            7,
                            self.is_playing,
                            p.accent,
                        );

                        let next_r = egui::Rect::from_center_size(
                            pos2(mini_rect.right() - 22.0, mini_rect.center().y - 1.0),
                            vec2(34.0, 38.0),
                        );
                        let pp_r = egui::Rect::from_center_size(
                            pos2(next_r.left() - 20.0, mini_rect.center().y - 1.0),
                            vec2(34.0, 38.0),
                        );

                        if self.is_playing {
                            paint_pause(pt, pp_r.center(), 18.0, p.text);
                        } else {
                            paint_play(pt, pp_r.center(), 18.0, p.text);
                        }
                        paint_next(pt, next_r.center(), 18.0, p.text);

                        let txt_left = art_r.right() + 10.0;
                        let max_c = ((pp_r.left() - txt_left - 6.0).max(40.0) / 7.2) as usize;
                        pt.text(
                            pos2(txt_left, mini_rect.center().y - 9.0),
                            Align2::LEFT_CENTER,
                            truncate_text(track.display_title(), max_c),
                            egui::FontId::proportional(13.5),
                            p.text,
                        );
                        pt.text(
                            pos2(txt_left, mini_rect.center().y + 9.0),
                            Align2::LEFT_CENTER,
                            truncate_text(
                                &format!("{} · {} plays", track.display_artist(), track.play_count),
                                max_c + 2,
                            ),
                            egui::FontId::proportional(11.5),
                            p.text_secondary,
                        );

                        let pp_resp = ui.interact(pp_r, ui.id().with("mini_pp"), Sense::click());
                        let nx_resp = ui.interact(next_r, ui.id().with("mini_nx"), Sense::click());
                        if pp_resp.clicked() {
                            self.toggle_play_pause();
                        } else if nx_resp.clicked() {
                            self.play_next();
                        } else if mini_resp.clicked() {
                            self.sheet = SheetOverlay::NowPlaying;
                        }
                        ui.add_space(6.0);
                    }

                    // Bottom Navigation Bar
                    let total_w = ui.available_width();
                    let (nav_rect, _) = ui.allocate_exact_size(vec2(total_w, 48.0), Sense::hover());
                    let tabs = [
                        (Tab::Home, "Home"),
                        (Tab::Explore, "Explore"),
                        (Tab::Library, "Playlists"),
                        (Tab::Sync, "Mi Sync"),
                        (Tab::Settings, "Settings"),
                    ];
                    let col_w = total_w / tabs.len() as f32;
                    for (idx, (t, label)) in tabs.iter().enumerate() {
                        let cell = egui::Rect::from_min_size(
                            pos2(nav_rect.left() + idx as f32 * col_w, nav_rect.top()),
                            vec2(col_w, nav_rect.height()),
                        );
                        let active = self.tab == *t;
                        let col = if active { p.text } else { p.text_muted };
                        let ic = pos2(cell.center().x, cell.top() + 16.0);
                        match t {
                            Tab::Home => paint_home(ui.painter(), ic, 20.0, col, active),
                            Tab::Explore => paint_explore(ui.painter(), ic, 20.0, col, active),
                            Tab::Library => paint_library(ui.painter(), ic, 20.0, col, active),
                            Tab::Sync => paint_sync(ui.painter(), ic, 20.0, col),
                            Tab::Settings => paint_settings(ui.painter(), ic, 20.0, col),
                        }
                        ui.painter().text(
                            pos2(cell.center().x, cell.bottom() - 8.0),
                            Align2::CENTER_CENTER,
                            *label,
                            egui::FontId::proportional(10.5),
                            if active { p.accent } else { p.text_muted },
                        );
                        if ui.interact(cell, ui.id().with(("nav", idx)), Sense::click()).clicked() {
                            self.tab = *t;
                        }
                    }
                });

            // Main scrolling content area
            egui::CentralPanel::default()
                .frame(Frame::NONE.fill(p.bg).inner_margin(Margin::symmetric(12, 6)))
                .show(ctx, |ui| {
                    ScrollArea::vertical()
                        .id_salt(("main_scroll", self.tab as u8))
                        .show(ui, |ui| {
                            match self.tab {
                                Tab::Home => ui::home::render(self, ui, &p),
                                Tab::Explore => ui::explore::render(self, ui, &p),
                                Tab::Library => ui::playlists::render(self, ui, &p),
                                Tab::Sync => ui::sync::render(self, ui, &p),
                                Tab::Settings => ui::settings::render(self, ui, &p),
                            }
                            ui.add_space(16.0);
                        });
                });
        }

        // Action sheets / dialogs
        self.render_modals(ctx, &p);

        // Floating toast message
        if let Some((msg, _)) = &self.toast {
            egui::Area::new(egui::Id::new("pulse_toast"))
                .anchor(Align2::CENTER_TOP, vec2(0.0, self.inset_top_dp + 54.0))
                .show(ctx, |ui| {
                    Frame::NONE
                        .fill(p.surface_elevated)
                        .stroke(Stroke::new(1.0, p.accent))
                        .corner_radius(CornerRadius::same(18))
                        .inner_margin(Margin::symmetric(16, 8))
                        .show(ui, |ui| {
                            ui.label(RichText::new(msg).size(12.5).color(p.text).strong());
                        });
                });
        }
    }
}

impl PulseApp {
    fn render_modals(&mut self, ctx: &egui::Context, p: &theme::Palette) {
        // Track Menu
        if self.sheet == SheetOverlay::TrackMenu {
            if let Some(tid) = self.selected_track_id.clone() {
                if let Some(track) = self.tracks.iter().find(|t| t.id == tid).cloned() {
                    egui::Window::new(track.display_title())
                        .collapsible(false)
                        .resizable(false)
                        .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
                        .show(ctx, |ui| {
                            ui.label(
                                RichText::new(format!("{} · {} plays", track.display_artist(), track.play_count))
                                    .size(12.0)
                                    .color(p.text_secondary),
                            );
                            ui.add_space(8.0);
                            if ui.button("Play Next in Queue").clicked() {
                                let mut q = self.state.playback.queue_ids.clone();
                                q.retain(|x| x != &tid);
                                let pos = self
                                    .current_track_id()
                                    .and_then(|c| q.iter().position(|x| x == &c))
                                    .map(|i| i + 1)
                                    .unwrap_or(0);
                                q.insert(pos.min(q.len()), tid.clone());
                                self.state.playback.queue_ids = q;
                                self.mark_dirty();
                                self.sheet = SheetOverlay::None;
                                self.set_toast("Added to Play Next");
                            }
                            if ui.button("Add to Playlist").clicked() {
                                self.sheet = SheetOverlay::AddToPlaylist;
                            }
                            if ui.button(if track.favorite { "Remove Favorite" } else { "Add to Favorites" }).clicked() {
                                self.toggle_favorite(&tid);
                                self.sheet = SheetOverlay::None;
                            }
                            if ui.button("Edit Play Count").clicked() {
                                self.sheet = SheetOverlay::None;
                                self.open_text_prompt(
                                    TextPromptPurpose::EditPlayCount(tid.clone()),
                                    "Edit Play Count",
                                    &track.play_count.to_string(),
                                    "e.g. 42",
                                );
                            }
                            if ui.button("Song Details & File Info").clicked() {
                                self.sheet = SheetOverlay::TrackInfo;
                            }
                            ui.add_space(4.0);
                            if ui.button("Close").clicked() {
                                self.sheet = SheetOverlay::None;
                            }
                        });
                }
            }
        } else if self.sheet == SheetOverlay::AddToPlaylist {
            if let Some(tid) = self.selected_track_id.clone() {
                egui::Window::new("Add to Playlist")
                    .collapsible(false)
                    .resizable(false)
                    .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
                    .show(ctx, |ui| {
                        let pls = self.state.playlists.clone();
                        for pl in pls {
                            if ui.button(format!("{} ({})", pl.name, pl.track_ids.len())).clicked() {
                                let added = self.state.add_track_to_playlist(&pl.id, &tid, self.now_sec());
                                self.mark_dirty();
                                self.set_toast(if added { "Added to playlist" } else { "Already in playlist" });
                                self.sheet = SheetOverlay::None;
                            }
                        }
                        if ui.button("+ Create New Playlist").clicked() {
                            self.sheet = SheetOverlay::None;
                            self.open_text_prompt(TextPromptPurpose::NewPlaylist, "New Playlist", "", "Playlist name");
                        }
                        if ui.button("Cancel").clicked() {
                            self.sheet = SheetOverlay::None;
                        }
                    });
            }
        } else if self.sheet == SheetOverlay::TrackInfo {
            if let Some(tid) = self.selected_track_id.clone() {
                if let Some(t) = self.tracks.iter().find(|x| x.id == tid) {
                    egui::Window::new("Track Details")
                        .collapsible(false)
                        .resizable(false)
                        .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
                        .show(ctx, |ui| {
                            ui.label(format!("Title: {}", t.display_title()));
                            ui.label(format!("Artist: {}", t.display_artist()));
                            ui.label(format!("Album: {}", t.display_album()));
                            ui.label(format!("Duration: {}", format_ms(t.duration_ms)));
                            ui.label(format!("Size: {}", format_file_size(t.size_bytes)));
                            if t.bitrate_kbps > 0 {
                                ui.label(format!("Bitrate: {} kbps · {} Hz", t.bitrate_kbps, t.sample_rate_hz));
                            }
                            ui.label(format!("Total Plays: {} (Xiaomi: {})", t.play_count, t.xiaomi_play_count));
                            ui.label(RichText::new(format!("Path: {}", t.path)).size(11.0).color(p.text_muted));
                            if ui.button("Close").clicked() {
                                self.sheet = SheetOverlay::None;
                            }
                        });
                }
            }
        } else if self.sheet == SheetOverlay::SleepTimer {
            egui::Window::new("Sleep Timer")
                .collapsible(false)
                .resizable(false)
                .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
                .show(ctx, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        for m in [10_u32, 15, 30, 45, 60] {
                            if pill_chip(ui, &format!("{m} min"), false, p).clicked() {
                                self.sleep_timer_remaining_sec = Some(m as f32 * 60.0);
                                self.sleep_end_of_track = false;
                                self.set_toast(&format!("Sleep timer set for {m}m"));
                                self.sheet = SheetOverlay::NowPlaying;
                            }
                        }
                        if pill_chip(ui, "End of Track", self.sleep_end_of_track, p).clicked() {
                            self.sleep_timer_remaining_sec = None;
                            self.sleep_end_of_track = true;
                            self.set_toast("Will pause at end of track");
                            self.sheet = SheetOverlay::NowPlaying;
                        }
                        if pill_chip(ui, "Off", false, p).clicked() {
                            self.sleep_timer_remaining_sec = None;
                            self.sleep_end_of_track = false;
                            self.sheet = SheetOverlay::NowPlaying;
                        }
                    });
                    if ui.button("Close").clicked() {
                        self.sheet = SheetOverlay::NowPlaying;
                    }
                });
        }

        // Desktop-only text prompt fallback (Android uses native AlertDialog+EditText for full keyboard support)
        if let Some((purpose, title, mut val, hint)) = self.desktop_prompt.clone() {
            let mut close = false;
            let mut submit = false;
            egui::Window::new(&title)
                .collapsible(false)
                .resizable(false)
                .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
                .show(ctx, |ui| {
                    ui.add(egui::TextEdit::singleline(&mut val).hint_text(&hint).desired_width(240.0));
                    ui.horizontal(|ui| {
                        if ui.button("OK").clicked() {
                            submit = true;
                            close = true;
                        }
                        if ui.button("Cancel").clicked() {
                            close = true;
                        }
                    });
                });
            if submit {
                self.desktop_prompt = None;
                self.handle_text_prompt_submit(purpose, val);
            } else if close {
                self.desktop_prompt = None;
            } else {
                self.desktop_prompt = Some((purpose, title, val, hint));
            }
        }
    }
}

/// Android entry point invoked by `NativeActivity` / `PulseActivity`.
#[cfg(target_os = "android")]
#[no_mangle]
fn android_main(app: android_activity::AndroidApp) {
    android_logger::init_once(
        android_logger::Config::default()
            .with_max_level(log::LevelFilter::Info)
            .with_tag("PulseMusic"),
    );
    log::info!("Pulse Music starting on Android");

    android_bridge::init_jvm(app.vm_as_ptr(), app.activity_as_ptr());

    let state_path = app
        .internal_data_path()
        .map(|p| p.join("pulse_state.json"));

    let options = eframe::NativeOptions {
        android_app: Some(app),
        ..Default::default()
    };

    let _ = eframe::run_native(
        "Pulse Music",
        options,
        Box::new(move |_cc| {
            Ok(Box::new(PulseApp::new(
                state_path,
                Box::new(android_bridge::handle_command),
                true,
            )))
        }),
    );
}
