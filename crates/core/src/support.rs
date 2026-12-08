//! Opt-in maintenance metadata and bounded diagnostics; never accepts payload/error strings.
#[cfg(target_os = "linux")]
use crate::peer::storage::open_private_dir;
use crate::peer::storage::{lock_named, read_private_json, write_private_json};
use serde::{Deserialize, Serialize};
use std::{fs::File, path::Path};

pub const RELEASE_API: &str = "https://api.github.com/repos/arielyte/lyteboard/releases/latest";
pub const LIMIT: usize = 65536;
#[derive(Default, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Choices {
    pub updates: bool,
    pub diagnostics: bool,
    pub last_check: Option<u64>,
}
pub struct Store {
    dir: File,
    _lock: File,
}
impl Store {
    pub fn open(path: &Path) -> Result<Self, String> {
        #[cfg(target_os = "linux")]
        let dir = open_private_dir(path).map_err(|_| "Support storage unavailable.")?;
        #[cfg(target_os = "android")]
        let dir = {
            if path.file_name().and_then(|v| v.to_str()) != Some("support") {
                return Err("Invalid support path.".into());
            }
            crate::peer::storage::open_android_support(
                path.parent().ok_or("Invalid support path.")?,
            )
            .map_err(|_| "Support storage unavailable.")?
        };
        let lock = lock_named(&dir, "support.lock").map_err(|_| "Support settings are busy.")?;
        let store = Self { dir, _lock: lock };
        let _ = store.prune(); // A damaged log must not prevent settings access or Clear.
        Ok(store)
    }
    fn prune(&self) -> Result<(), String> {
        let Some(mut entries): Option<Vec<(u64, Event)>> =
            read_private_json(&self.dir, "diagnostics.json", LIMIT)
                .map_err(|_| "Diagnostics unreadable.")?
        else {
            return Ok(());
        };
        let before = entries.len();
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |v| v.as_secs());
        entries.retain(|(at, _)| *at <= now && now - *at < 7 * 86400);
        if entries.len() > 256 {
            entries.drain(..entries.len() - 256);
        }
        if before != entries.len() {
            write_private_json(&self.dir, "diagnostics.json", &entries, LIMIT)
                .map_err(|_| "Diagnostics cleanup failed.")?;
        }
        Ok(())
    }
    pub fn choices(&self) -> Result<Choices, String> {
        read_private_json(&self.dir, "choices.json", 1024)
            .map(|v| v.unwrap_or_default())
            .map_err(|_| "Support settings unreadable.".into())
    }
    pub fn save(&self, choices: &Choices) -> Result<(), String> {
        write_private_json(&self.dir, "choices.json", choices, 1024)
            .map_err(|_| "Could not save support settings.".into())
    }
    pub fn claim(&self, manual: bool, now: u64) -> Result<bool, String> {
        let mut choices = self.choices()?;
        if !manual
            && (!choices.updates
                || choices
                    .last_check
                    .is_some_and(|last| now.saturating_sub(last) < 86400))
        {
            return Ok(false);
        }
        choices.last_check = Some(now);
        self.save(&choices)?;
        Ok(true)
    }
    pub fn event(&self, now: u64, event: Event) -> Result<(), String> {
        if !self.choices()?.diagnostics {
            return Ok(());
        }
        let mut entries: Vec<(u64, Event)> =
            read_private_json(&self.dir, "diagnostics.json", LIMIT)
                .map_err(|_| "Diagnostics unreadable.")?
                .unwrap_or_default();
        entries.retain(|(at, _)| *at <= now && now - at < 7 * 86400);
        entries.push((now, event));
        if entries.len() > 256 {
            entries.drain(..entries.len() - 256);
        }
        write_private_json(&self.dir, "diagnostics.json", &entries, LIMIT)
            .map_err(|_| "Could not save diagnostics.".into())
    }
    pub fn logs(&self) -> Result<String, String> {
        let entries: Vec<(u64, Event)> = read_private_json(&self.dir, "diagnostics.json", LIMIT)
            .map_err(|_| "Diagnostics unreadable.")?
            .unwrap_or_default();
        serde_json::to_string_pretty(&entries).map_err(|_| "Diagnostics unavailable.".into())
    }
    pub fn clear(&self) -> Result<(), String> {
        write_private_json(
            &self.dir,
            "diagnostics.json",
            &Vec::<(u64, Event)>::new(),
            LIMIT,
        )
        .map_err(|_| "Could not clear diagnostics.".into())
    }
}
#[derive(Clone, Copy, Serialize, Deserialize)]
pub enum Event {
    ApplicationOpened,
    UpdateStarted,
    UpdateAvailable,
    UpdateCurrent,
    UpdateUnavailable,
    IncomingAccepted,
    SendRequested,
    ShutdownRequested,
    MaintenanceTick,
}

pub fn release(bytes: &[u8], installed: &str) -> Result<Option<String>, String> {
    if bytes.len() > LIMIT {
        return Err("Release response too large.".into());
    }
    #[derive(Deserialize)]
    struct Release {
        tag_name: String,
        draft: bool,
        prerelease: bool,
    }
    let info: Release =
        serde_json::from_slice(bytes).map_err(|_| "Invalid release information.")?;
    if info.draft || info.prerelease {
        return Ok(None);
    }
    let mut latest =
        semver::Version::parse(info.tag_name.strip_prefix('v').unwrap_or(&info.tag_name))
            .map_err(|_| "Invalid release version.")?;
    let mut current =
        semver::Version::parse(installed).map_err(|_| "Invalid installed version.")?;
    latest.build = semver::BuildMetadata::EMPTY;
    current.build = semver::BuildMetadata::EMPTY;
    if !latest.pre.is_empty() || latest <= current {
        return Ok(None);
    }
    Ok(Some(format!(
        "https://github.com/arielyte/lyteboard/releases/tag/{}",
        info.tag_name
    )))
}
#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;
    #[test]
    fn stable_versions_and_hostile_responses() {
        for (tag, draft, pre, newer) in [
            ("v0.2.0", false, false, true),
            ("v0.1.0+build", false, false, false),
            ("v0.10.0", false, false, true),
            ("v1.0.0-rc.1", false, false, false),
            ("v2.0.0", true, false, false),
            ("v2.0.0", false, true, false),
        ] {
            let bytes = serde_json::to_vec(
                &serde_json::json!({"tag_name":tag,"draft":draft,"prerelease":pre}),
            )
            .unwrap();
            assert_eq!(release(&bytes, "0.1.0").unwrap().is_some(), newer);
        }
        assert!(release(b"{}", "0.1.0").is_err());
        assert!(release(&vec![b'a'; LIMIT + 1], "0.1.0").is_err());
    }
    #[test]
    fn consent_cooldown_persistence_and_log_bounds() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("support");
        let s = Store::open(&path).unwrap();
        assert!(!s.claim(false, 100000).unwrap());
        s.event(100000, Event::UpdateUnavailable).unwrap();
        assert!(!path.join("diagnostics.json").exists());
        s.save(&Choices {
            updates: true,
            diagnostics: false,
            last_check: None,
        })
        .unwrap();
        assert!(s.claim(false, 0).unwrap());
        assert!(!s.claim(false, 0).unwrap());
        assert!(s.claim(true, 10000).unwrap());
        let mut c = s.choices().unwrap();
        c.updates = true;
        c.diagnostics = true;
        s.save(&c).unwrap();
        assert!(s.claim(false, 100000).unwrap());
        assert!(!s.claim(false, 100001).unwrap());
        assert!(!s.claim(false, 99999).unwrap());
        for _ in 0..300 {
            s.event(100000, Event::UpdateUnavailable).unwrap();
        }
        let entries: Vec<(u64, Event)> = read_private_json(&s.dir, "diagnostics.json", LIMIT)
            .unwrap()
            .unwrap();
        assert_eq!(entries.len(), 256);
        s.event(100000 + 8 * 86400, Event::ApplicationOpened)
            .unwrap();
        let entries: Vec<(u64, Event)> = read_private_json(&s.dir, "diagnostics.json", LIMIT)
            .unwrap()
            .unwrap();
        assert_eq!(entries.len(), 1);
        s.clear().unwrap();
        drop(s);
        let s = Store::open(&path).unwrap();
        assert!(s.choices().unwrap().updates && s.choices().unwrap().diagnostics);
        assert_eq!(s.logs().unwrap(), "[]");
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            std::fs::metadata(path.join("diagnostics.json"))
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o600
        );
        assert_eq!(
            std::fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o700
        );
        assert!(!s.claim(false, 100001).unwrap());
        assert!(s.claim(true, 100001).unwrap());
    }
}

/// Best-effort local metadata only. Busy or unavailable diagnostics never stop sharing.
pub fn local_event(event: Event) {
    let root = std::env::var_os("XDG_CONFIG_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|v| std::path::PathBuf::from(v).join(".config")));
    if let Some(root) = root
        && root.join("lyteboard/support/choices.json").is_file()
        && let Ok(store) = Store::open(&root.join("lyteboard/support"))
    {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |v| v.as_secs());
        let _ = store.event(now, event);
    }
}
