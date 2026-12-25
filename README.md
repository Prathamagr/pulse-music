# Pulse Music

An ultra-lightweight, **dark-mode-only**, YouTube Music-inspired offline MP3 player built in **Rust**.

Designed specifically to keep the APK tiny (`opt-level = "z"`, fat LTO, stripped symbols, zero Gradle/AndroidX/Flutter/WebView bloat) while delivering every essential feature of modern Android MP3 players.

---

## Features

### Library & Smart Filtering
- **Strict `> 1 minute` MP3 filter** — scans device storage via Android `MediaStore` and automatically excludes short clips, voice notes, notifications (≤ 60s), and non-MP3 files (displays a live count of hidden files).
- **Two Primary Sorts Front & Center**:
  1. **Most Played (High → Low)** — with visible play count badges on every track row and rank numbers.
  2. **Date Added / Created** — toggle newest/oldest anytime.
  - Secondary sorts also available: *Title*, *Artist*, *Duration*.
- **Instant Search** across title, artist, album, filename, and folder.
- **Categories & Smart Lists**: *Most Played*, *Recently Added*, *Recently Played*, *Favorites*, *Unplayed Gems*, plus *Artists*, *Albums*, *Folders*, and *Listening Stats*.

### Xiaomi Mi Music Play Count Sync
- Carry over your existing play history from **Xiaomi Mi Music (`com.miui.player`)** so nothing is lost:
  - Imports **SQLite databases** (`.db` / `.sqlite` / `.sqlite3`) using Android's built-in `SQLiteDatabase` engine (0 KB extra APK size, 100% offline).
  - Also supports **JSON**, **CSV/TSV**, **M3U/M3U8** (`#PLAYCOUNT:N`), and **Pulse Backup JSON**.
  - **Smart Fuzzy Matcher**: matches by exact path → filename → title+artist → title+duration (±2.5s) → title.
  - **Merge Modes**: *Keep Higher* (safe default), *Add Together*, or *Replace Local*, with a live preview before applying.
  - **Continuous Play Tracking**: counts a play only after reaching a configurable threshold (default 40% / 25s) so quick skips don't inflate counts.
  - **Honest Android note**: Android sandboxes `/data/data/com.miui.player/databases/` from non-root apps, so direct silent reads are blocked by the OS. Use the in-app **Mi Sync** tab to import an exported `.db`, backup, or CSV/JSON file. Helper scripts are included in [`tools/`](tools/).

### Full MP3 Player Capabilities
- **Playback**: Play/Pause, Next/Prev, Seek bar, Shuffle, Repeat (Off / All / One), Playback Speed (0.5x–2.0x), Audio Focus, Auto-pause on headset unplug.
- **Background Play ON/OFF Toggle** (like YouTube Music):
  - **ON**: Foreground Service with `MediaSession`, lock-screen controls, and notification media buttons.
  - **OFF**: Cleanly pauses playback when leaving the app.
- **Queue / Up Next**: Play Next, reorder tracks up/down, remove items, clear queue.
- **Playlists**: Create, Rename, Delete, Add/Remove songs, Favorites shortcut.
- **5-Band Equalizer & Bass Boost**: Presets (*Flat, Bass, Rock, Pop, Acoustic, Vocal, EDM, Night*) + custom sliders powered by hardware `android.media.audiofx`.
- **Synced Lyrics (`.lrc` & embedded ID3 `USLT`)**: tap any lyric line to seek.
- **Sleep Timer**: 10, 15, 30, 45, 60 min, or End of Track.
- **A-B Loop**: repeat any section of a song.
- **Track Info & Manual Play Count Editor**: inspect bitrate, sample rate, size, path, total/Xiaomi plays.
- **Exclude Folders** (e.g. `CallRecordings`, `WhatsApp`).
- **Atomic Persistence & Backup Export/Import**: crash-safe temp-file + rename JSON store.

### UI & Dark-Mode-Only Themes (in Settings)
All themes are strictly dark mode and switch instantly:
1. **YT Music Dark** *(default)* — pure `#030303` canvas, crimson `#FF0033` accent, rounded cards.
2. **OLED Pitch Black** — true `#000000` AMOLED black, crisp white accent.
3. **Midnight Slate** — deep navy `#0A0E1A` surfaces, electric blue `#5B9DFF` accent.
4. **Studio Charcoal** — warm console `#101012` with amber `#F5A623` play-count meters.
- Plus **Comfortable** / **Compact** layout density toggle.

---

## Architecture (100% Rust Core & UI)

```text
pulse-music/
├── crates/
│   ├── pulse-core/     # Pure-Rust models, ID3v1/v2 & MPEG parser, LRC lyrics, Xiaomi fuzzy sync, filter/sort, atomic store
│   └── pulse-app/      # Pure-Rust dark-mode UI (egui + glow), custom vector icons, desktop preview & Android JNI bridge
├── android/            # Ultra-thin pure Android SDK glue (PulseActivity, PlaybackService, MediaReceiver, XiaomiDbReader)
├── tools/              # Companion ADB helper scripts for Xiaomi Mi Music play count extraction
├── ci/
│   └── build-apk.yml   # Ready-to-enable GitHub Actions APK build & release workflow
```

## Download APK & Enable Auto-Build
The ready-to-run GitHub Actions APK pipeline is saved at [`ci/build-apk.yml`](ci/build-apk.yml).

To build and publish the signed Android APK automatically on GitHub (no local Android SDK/NDK required):
1. Grant the `workflow` scope once: `gh auth refresh -h github.com -s workflow` (or open your repo → **Actions** → **set up a workflow yourself** and paste `ci/build-apk.yml`).
2. Move `ci/build-apk.yml` to `.github/workflows/build-apk.yml` and push `main`.
3. GitHub Actions compiles stripped `arm64-v8a` + `armeabi-v7a` Rust libs with zero Gradle/AndroidX bloat, signs the APK, and publishes it directly to **Releases → `v1.0.0`**.

## Build Locally
```bash
# Run pure-Rust unit tests
cargo test -p pulse-core

# Launch desktop phone-size preview (Windows/Linux/macOS)
cargo run -p pulse-app --bin pulse-desktop
```
