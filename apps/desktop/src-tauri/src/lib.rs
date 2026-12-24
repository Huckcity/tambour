//! Native Tauri v2 command bridge for Tambour Studio desktop.

use std::path::PathBuf;
use tambour_model::LicenceStatus;

/// Read and verify the licence stored in `TAMBOUR_LICENCE_KEY` or the user config directory.
#[tauri::command]
fn read_installed_licence() -> LicenceStatus {
    let revoked = tambour_licence::load_cached_revoked();
    tambour_licence::load_installed_licence(&revoked)
}

/// Verify a `TMB1.` key offline and persist it to the Tambour config directory.
#[tauri::command]
fn save_licence_key(key: String) -> Result<LicenceStatus, String> {
    tambour_licence::install_licence(&key).map_err(|e| e.to_string())
}

/// Remove the persisted licence key from disk.
#[tauri::command]
fn remove_licence_key() -> Result<(), String> {
    tambour_licence::remove_licence().map_err(|e| e.to_string())
}

/// Write exported machine stitch bytes or project JSON cleanly to a local file path.
#[tauri::command]
fn save_binary_file(path: String, bytes: Vec<u8>) -> Result<String, String> {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return Err("File path cannot be empty.".into());
    }
    let target = PathBuf::from(trimmed);
    if let Some(parent) = target.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Could not create parent folder: {e}"))?;
    }
    std::fs::write(&target, bytes).map_err(|e| format!("Could not write file: {e}"))?;
    Ok(target.to_string_lossy().into_owned())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            read_installed_licence,
            save_licence_key,
            remove_licence_key,
            save_binary_file,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Tambour Studio desktop");
}
