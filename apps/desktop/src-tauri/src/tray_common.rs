//! Shared tray actions and daemon snapshot for native platform menus.
use crate::{
    desktop,
    lifecycle::{self, Desktop},
};
use lyteboard_core::ipc::{
    Client, ClientError,
    network::{Command, Reply},
};
use tauri::{AppHandle, Manager};
#[derive(Default, PartialEq, Eq)]
pub(crate) struct Snapshot {
    pub status: String,
    pub daemon_running: bool,
    pub paused: Option<bool>,
    pub can_send: bool,
    pub last_action: Option<String>,
    #[cfg(target_os = "linux")]
    pub received_id: Option<String>,
}

pub(crate) async fn send_selected(app: AppHandle) -> Result<(), String> {
    let recipients = app
        .state::<Desktop>()
        .recipients
        .lock()
        .expect("tray recipients")
        .clone();
    if recipients.is_empty() {
        return Err("Select at least one device in Lyteboard first.".into());
    }
    let replies = desktop::send_clipboard(recipients).await?;
    let sent = replies
        .iter()
        .filter(|delivery| delivery.error.is_none() && !delivery.queued)
        .count();
    let total = replies.len();
    let queued = replies.iter().filter(|delivery| delivery.queued).count();
    let mut status = format!("Clipboard delivered to {sent} of {total} devices.");
    if queued > 0 {
        status.push_str(&format!(" {queued} queued offline."));
    }
    if let Some(reason) = replies
        .iter()
        .find_map(|delivery| delivery.error.as_deref())
    {
        status.push(' ');
        status.push_str(reason);
    }
    lifecycle::notify(&app, status, sent + queued != total);
    Ok(())
}

pub(crate) async fn toggle_sync(app: AppHandle) -> Result<(), String> {
    let current = desktop::clipboard_preferences().await?;
    let status = desktop::set_clipboard_pause(!current.paused).await?;
    if let Some(error) = status.send_error.or(status.apply_error) {
        return Err(error);
    }
    lifecycle::notify(
        &app,
        if status.paused {
            "Automatic synchronization paused."
        } else {
            "Automatic synchronization resumed."
        }
        .into(),
        false,
    );
    Ok(())
}

pub(crate) async fn stop_and_quit(app: AppHandle) -> Result<(), String> {
    lifecycle::stop_daemon(app.clone()).await?;
    app.exit(0);
    Ok(())
}

pub(crate) async fn snapshot(app: &AppHandle) -> Snapshot {
    let state = app.state::<Desktop>();
    let mut snapshot = Snapshot {
        status: "Daemon unavailable".into(),
        last_action: state
            .last_notice
            .lock()
            .expect("desktop notice")
            .as_ref()
            .map(|notice| notice.message.chars().take(100).collect()),
        ..Default::default()
    };
    let Ok(client) = Client::from_env() else {
        return snapshot;
    };
    match client.status().await {
        Ok(_) => {
            snapshot.status = "Daemon running".into();
            snapshot.daemon_running = true;
            let (network, clipboard, received) = tokio::join!(
                client.network(Command::Status),
                desktop::clipboard_preferences(),
                client.network(Command::LatestReceived)
            );
            #[cfg(target_os = "linux")]
            if let Ok(Reply::LatestReceived(Some(item))) = received {
                snapshot.received_id = Some(hex::encode(item.id));
            }
            #[cfg(target_os = "windows")]
            let _ = received;
            if let Ok(Reply::Status { sessions, .. }) = network {
                snapshot.status = format!("Daemon running · {sessions} connected");
            }
            if let Ok(prefs) = clipboard {
                snapshot.paused = Some(prefs.paused);
                #[cfg(target_os = "linux")]
                lifecycle::background_changed(app, prefs.send);
            }
            snapshot.can_send = !state.recipients.lock().expect("tray recipients").is_empty();
        }
        Err(ClientError::Offline) => snapshot.status = "Daemon offline".into(),
        Err(_) => (),
    }
    snapshot
}
