//! Preserve command registration across targets without enabling Windows maintenance.
#[tauri::command]
pub(crate) fn support_settings() -> Result<(), String> {
    Err("Unavailable on Windows.".into())
}
#[tauri::command]
pub(crate) fn save_support(updates: bool, diagnostics: bool) -> Result<(), String> {
    let _ = (updates, diagnostics);
    support_settings()
}
#[tauri::command]
pub(crate) fn clear_diagnostics() -> Result<(), String> {
    support_settings()
}
#[tauri::command]
pub(crate) fn open_diagnostics() -> Result<(), String> {
    support_settings()
}
#[tauri::command]
pub(crate) fn open_releases() -> Result<(), String> {
    support_settings()
}
#[tauri::command]
pub(crate) fn check_updates(manual: bool) -> Result<(), String> {
    let _ = manual;
    support_settings()
}
