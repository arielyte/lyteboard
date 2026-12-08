//! Linux-only maintenance; no connection to clipboard or daemon lifecycle state.
use lyteboard_core::support::{Choices, Event, Store};
use std::{
    path::PathBuf,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tauri::AppHandle;
use tokio::process::Command;
static HTTP_SLOT: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(1);
fn path() -> Result<PathBuf, String> {
    let root = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|v| PathBuf::from(v).join(".config")))
        .ok_or("Configuration directory unavailable.")?;
    Ok(root.join("lyteboard/support"))
}
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |v| v.as_secs())
}
#[tauri::command]
pub(crate) fn support_settings() -> Result<Choices, String> {
    Store::open(&path()?)?.choices()
}
#[tauri::command]
pub(crate) fn save_support(updates: bool, diagnostics: bool) -> Result<Choices, String> {
    let s = Store::open(&path()?)?;
    let mut c = s.choices()?;
    c.updates = updates;
    c.diagnostics = diagnostics;
    s.save(&c)?;
    Ok(c)
}
#[tauri::command]
pub(crate) fn clear_diagnostics() -> Result<(), String> {
    Store::open(&path()?)?.clear()
}
#[tauri::command]
pub(crate) async fn open_diagnostics() -> Result<(), String> {
    Command::new("xdg-open")
        .arg(path()?)
        .spawn()
        .map_err(|_| "Could not open diagnostics folder.")?;
    Ok(())
}
#[tauri::command]
pub(crate) async fn open_releases() -> Result<(), String> {
    Command::new("xdg-open")
        .arg("https://github.com/arielyte/lyteboard/releases/latest")
        .spawn()
        .map_err(|_| "Could not open GitHub Releases.")?;
    Ok(())
}
pub(crate) fn event(event: Event) {
    if let Ok(path) = path()
        && let Ok(s) = Store::open(&path)
    {
        let _ = s.event(now(), event);
    }
}
#[tauri::command]
pub(crate) async fn check_updates(manual: bool) -> Result<Option<String>, String> {
    let _slot = HTTP_SLOT
        .try_acquire()
        .map_err(|_| "An update check is already running.")?;
    {
        let s = Store::open(&path()?)?;
        if !s.claim(manual, now())? {
            return Ok(None);
        }
    }
    event(Event::UpdateStarted);
    let result = fetch().await;
    event(match &result {
        Ok(Some(_)) => Event::UpdateAvailable,
        Ok(None) => Event::UpdateCurrent,
        Err(_) => Event::UpdateUnavailable,
    });
    result
}
async fn fetch() -> Result<Option<String>, String> {
    let output = run(
        Command::new("curl").kill_on_drop(true).args([
            "--disable",
            "--silent",
            "--proto",
            "=https",
            "--max-time",
            "10",
            "--connect-timeout",
            "5",
            "--max-filesize",
            "65536",
            "--max-redirs",
            "0",
            "--user-agent",
            "Lyteboard-update-check",
            "--header",
            "Accept: application/vnd.github+json",
            "--write-out",
            "\n%{http_code}",
            lyteboard_core::support::RELEASE_API,
        ]),
        Duration::from_secs(12),
    )
    .await?;
    if !output.status.success() {
        return Err("Could not check updates. Check internet access and try later.".into());
    }
    parse_response(&output.stdout)
}

async fn run(command: &mut Command, limit: Duration) -> Result<std::process::Output, String> {
    command.kill_on_drop(true);
    tokio::time::timeout(limit, command.output())
        .await
        .map_err(|_| "Update check timed out.")?
        .map_err(|_| {
            "Update check unavailable. Install curl or check your internet connection.".into()
        })
}

fn parse_response(bytes: &[u8]) -> Result<Option<String>, String> {
    if bytes.len() > lyteboard_core::support::LIMIT + 4 {
        return Err("Release response too large.".into());
    }
    let split = bytes
        .iter()
        .rposition(|b| *b == b'\n')
        .ok_or("Invalid update response.")?;
    match &bytes[split + 1..] {
        b"200" => lyteboard_core::support::release(&bytes[..split], lyteboard_core::VERSION),
        b"404" => Err("No stable GitHub release is available yet.".into()),
        b"403" | b"429" => Err("GitHub rate limit reached. Try later.".into()),
        _ => Err("GitHub is temporarily unavailable.".into()),
    }
}
pub(crate) fn setup(app: AppHandle) {
    event(Event::ApplicationOpened);
    tauri::async_runtime::spawn(async move {
        let mut timer = tokio::time::interval(Duration::from_secs(3600));
        loop {
            timer.tick().await;
            event(Event::MaintenanceTick);
            if let Ok(Some(_)) = check_updates(false).await {
                crate::lifecycle::notify(&app,"A newer stable Lyteboard release is available on GitHub. Open Settings → Updates and diagnostics.".into(),false);
                let _ = tokio::time::timeout(Duration::from_secs(5), Command::new("notify-send").kill_on_drop(true).args(["--app-name=Lyteboard", "--", "Lyteboard update available", "Open Settings → Updates and diagnostics to view the official GitHub release."]).status()).await;
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mocked_http_outcomes() {
        assert!(
            parse_response(b"{}\n429")
                .unwrap_err()
                .contains("rate limit")
        );
        assert!(
            parse_response(b"{}\n404")
                .unwrap_err()
                .contains("No stable")
        );
        assert!(parse_response(b"broken\n200").is_err());
        assert!(parse_response(b"{}\n503").is_err());
        assert!(parse_response(b"{}").is_err());
        assert!(
            parse_response(b"{\"tag_name\":\"v0.2.0\",\"draft\":false,\"prerelease\":false}\n200")
                .unwrap()
                .is_some()
        );
    }
    #[tokio::test]
    async fn timeout_and_offline_adapter_errors() {
        assert!(
            run(Command::new("sleep").arg("1"), Duration::from_millis(1))
                .await
                .unwrap_err()
                .contains("timed out")
        );
        assert!(
            run(
                &mut Command::new("/nonexistent/lyteboard-http"),
                Duration::from_secs(1)
            )
            .await
            .unwrap_err()
            .contains("unavailable")
        );
    }
}
