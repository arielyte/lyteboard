//! Native freedesktop notifications. Content is withheld: the wire has no privacy provenance.
use super::Shared;
use lyteboard_protocol::peer::TransferId;
use std::{rc::Rc, time::Duration};
use tokio::{process::Command, sync::Semaphore, time::timeout};

static SLOTS: Semaphore = Semaphore::const_new(16);

pub(super) fn received(activity: &Shared, id: TransferId) {
    let Ok(slot) = SLOTS.try_acquire() else {
        return;
    };
    let enabled = activity
        .borrow()
        .notification_preferences
        .values()
        .is_ok_and(|v| v.notification_previews);
    // No current wire record authenticates sensitivity, including queued/history sends.
    let body = lyteboard_core::notification::preview(enabled, None, None)
        .unwrap_or_else(|| "Open Lyteboard to view. Content hidden for privacy.".into());
    let activity = Rc::downgrade(activity);
    tokio::task::spawn_local(async move {
        let _slot = slot;
        let mut command = Command::new("notify-send");
        command.kill_on_drop(true).args([
            "--app-name=Lyteboard",
            "--icon=edit-paste",
            "--wait",
            "--expire-time=60000",
            "--action=copy=Copy",
            "--",
            "Clipboard received",
            &body,
        ]);
        let Ok(Ok(result)) = timeout(Duration::from_secs(65), command.output()).await else {
            return;
        };
        if !result.status.success() || result.stdout != b"copy\n" {
            return;
        }
        let Some(activity) = activity.upgrade() else {
            return;
        };
        let payload = activity.borrow().inbox.by_id(id);
        let Some(payload) = payload else {
            let _ = Command::new("notify-send")
                .args([
                    "--app-name=Lyteboard",
                    "--",
                    "Clipboard unavailable",
                    "This item is no longer available. Open Lyteboard to receive it again.",
                ])
                .kill_on_drop(true)
                .status()
                .await;
            return;
        };
        if let Ok(prepared) = lyteboard_core::bulk::clipboard_payload(payload).await
            && let Ok(clipboard) = lyteboard_core::clipboard::Clipboard::for_session()
        {
            activity.borrow().clipboard_writes.remember(&prepared);
            let _ = clipboard
                .write_content(prepared.media(), prepared.bytes())
                .await;
        }
    });
}
