use lyteboard_core::{
    peer::storage::{open_private_dir, read_private_json, write_private_json},
    windows::PrivateDir,
};
use serde::{Deserialize, Serialize};
#[derive(Clone, Copy, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub(crate) struct Preferences {
    pub start_daemon: bool,
    pub close_to_tray: bool,
    pub minimize_to_tray: bool,
}
pub(crate) struct Store {
    directory: PrivateDir,
    pub choices: Preferences,
}
impl Store {
    pub fn open() -> Result<Self, String> {
        Self::in_directory(
            &lyteboard_core::windows::app_data()
                .map_err(|e| e.to_string())?
                .join("settings"),
        )
    }
    fn in_directory(path: &std::path::Path) -> Result<Self, String> {
        let directory = open_private_dir(path).map_err(|e| e.to_string())?;
        let choices = read_private_json(&directory, "desktop.json", 1024)
            .map_err(|e| e.to_string())?
            .unwrap_or_default();
        Ok(Self { directory, choices })
    }
    pub fn save(&mut self, choices: Preferences) -> Result<(), String> {
        write_private_json(&self.directory, "desktop.json", &choices, 1024)
            .map_err(|e| e.to_string())?;
        self.choices = choices;
        Ok(())
    }
    pub fn starts_at_login(&self) -> Result<bool, String> {
        let entry = lyteboard_core::windows::login::LoginEntry::open().map_err(login_error)?;
        match entry.read().map_err(login_error)? {
            None => Ok(false),
            Some(value) if value == login_command(&std::env::current_exe().map_err(login_error)?)? => Ok(true),
            Some(_) => Err("The Lyteboard login entry points elsewhere. Check the Lyteboard value in your user Run registry key before changing it.".into()),
        }
    }
    pub fn set_login(&self, enabled: bool) -> Result<(), String> {
        let command = login_command(&std::env::current_exe().map_err(login_error)?)?;
        let entry = lyteboard_core::windows::login::LoginEntry::open().map_err(login_error)?;
        let old = entry.read().map_err(login_error)?;
        if old.as_ref().is_some_and(|old| old != &command) {
            return Err("Refusing to replace an unrecognized Lyteboard login entry. Check your user Run registry key.".into());
        }
        entry
            .update(old.as_deref(), enabled.then_some(command.as_str()))
            .map_err(login_error)
    }
}
fn login_error(error: std::io::Error) -> String {
    format!(
        "Could not access your Lyteboard login registration: {error}. Check current-user startup permissions; no administrator access is needed."
    )
}
fn login_command(path: &std::path::Path) -> Result<String, String> {
    let path = path
        .to_str()
        .filter(|s| !s.chars().any(|c| c.is_control() || c == '\"'))
        .filter(|_| path.is_absolute())
        .ok_or("Unsupported executable path for login startup.")?;
    let command = format!("\"{path}\"");
    if command.encode_utf16().count() > 260 {
        return Err("Executable path is too long for Windows login startup. Move Lyteboard to a shorter path.".into());
    }
    Ok(command)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn windows_desktop_preferences_persist_separate_from_login() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("settings");
        let mut store = Store::in_directory(&path).unwrap();
        assert!(!store.choices.start_daemon);
        store
            .save(Preferences {
                start_daemon: true,
                close_to_tray: true,
                minimize_to_tray: true,
            })
            .unwrap();
        drop(store);
        let store = Store::in_directory(&path).unwrap();
        assert!(
            store.choices.start_daemon
                && store.choices.close_to_tray
                && store.choices.minimize_to_tray
        );
    }
    #[test]
    fn quoted_unicode_login_command_and_opt_in_defaults() {
        assert_eq!(
            login_command(std::path::Path::new(r"C:\Test Dir\שלום\lyteboard.exe")).unwrap(),
            "\"C:\\Test Dir\\שלום\\lyteboard.exe\""
        );
        assert!(login_command(std::path::Path::new("relative.exe")).is_err());
        assert!(
            login_command(std::path::Path::new(&format!(
                "C:\\{}.exe",
                "x".repeat(260)
            )))
            .is_err()
        );
        let choices = Preferences::default();
        assert!(!choices.start_daemon && !choices.close_to_tray && !choices.minimize_to_tray);
    }
}
