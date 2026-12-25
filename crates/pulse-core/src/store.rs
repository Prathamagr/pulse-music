use crate::model::AppState;
use std::fs;
use std::path::Path;

/// Atomically writes AppState JSON to disk (write temp file -> rename) to prevent corruption on crash.
pub fn save_state(path: &Path, state: &AppState) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("mkdir failed: {e}"))?;
    }
    let json = serde_json::to_string(state).map_err(|e| format!("serialize failed: {e}"))?;
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, json.as_bytes()).map_err(|e| format!("write tmp failed: {e}"))?;
    fs::rename(&tmp, path).map_err(|e| format!("rename failed: {e}"))?;
    Ok(())
}

pub fn load_state(path: &Path) -> AppState {
    if let Ok(raw) = fs::read_to_string(path) {
        if let Ok(state) = serde_json::from_str::<AppState>(&raw) {
            return state;
        }
    }
    AppState::default()
}

pub fn export_backup_json(state: &AppState) -> Result<String, String> {
    serde_json::to_string_pretty(state).map_err(|e| format!("export failed: {e}"))
}

pub fn import_backup_json(raw: &str) -> Result<AppState, String> {
    serde_json::from_str::<AppState>(raw).map_err(|e| format!("invalid backup JSON: {e}"))
}
