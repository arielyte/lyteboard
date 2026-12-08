//! Native notification-area menu using the same actions as Linux.
use crate::{
    lifecycle::{self, Desktop},
    tray_common,
};
use std::time::Duration;
use tauri::{
    AppHandle, Manager,
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
};

pub(crate) fn setup(app: &AppHandle) -> tauri::Result<()> {
    let status = MenuItem::with_id(app, "status", "Checking daemon…", false, None::<&str>)?;
    let open = MenuItem::with_id(app, "open", "Open Lyteboard", true, None::<&str>)?;
    let send = MenuItem::with_id(
        app,
        "send",
        "Send clipboard to selected devices",
        false,
        None::<&str>,
    )?;
    let pause = MenuItem::with_id(
        app,
        "pause",
        "Pause automatic synchronization",
        false,
        None::<&str>,
    )?;
    let notice = MenuItem::with_id(app, "notice", "No recent action", false, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit GUI", true, None::<&str>)?;
    let stop = MenuItem::with_id(app, "stop", "Stop daemon and quit", false, None::<&str>)?;
    let menu = Menu::with_items(app, &[&status, &open, &send, &pause, &notice, &quit, &stop])?;
    let icon = app
        .default_window_icon()
        .ok_or_else(|| tauri::Error::AssetNotFound("window icon".into()))?;
    let tray = TrayIconBuilder::with_id("lyteboard")
        .icon(icon.clone())
        .tooltip("Lyteboard")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_tray_icon_event(|tray, event| {
            if matches!(
                event,
                TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                }
            ) {
                lifecycle::show(tray.app_handle());
            }
        })
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open" => lifecycle::show(app),
            "quit" => app.exit(0),
            "send" | "pause" | "stop" => {
                let app = app.clone();
                let action = event.id.0.clone();
                tauri::async_runtime::spawn(async move {
                    let result = match action.as_str() {
                        "send" => tray_common::send_selected(app.clone()).await,
                        "pause" => tray_common::toggle_sync(app.clone()).await,
                        _ => tray_common::stop_and_quit(app.clone()).await,
                    };
                    if let Err(error) = result {
                        lifecycle::notify(&app, error, true);
                    }
                });
            }
            _ => (),
        })
        .build(app)?;
    lifecycle::tray_status(app, true);
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        // Retain the icon and menu for the lifetime of this task.
        let mut timer = tokio::time::interval(Duration::from_secs(15));
        timer.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        let state = app.state::<Desktop>();
        loop {
            tokio::select! { _ = timer.tick() => (), _ = state.wake_tray.notified() => () }
            let info = tray_common::snapshot(&app).await;
            let updated = (|| -> tauri::Result<()> {
                status.set_text(&info.status)?;
                tray.set_tooltip(Some(&info.status))?;
                send.set_enabled(info.can_send)?;
                pause.set_enabled(info.paused.is_some())?;
                pause.set_text(if info.paused == Some(true) {
                    "Resume automatic synchronization"
                } else {
                    "Pause automatic synchronization"
                })?;
                stop.set_enabled(info.daemon_running)?;
                notice.set_text(info.last_action.as_deref().unwrap_or("No recent action"))?;
                Ok(())
            })();
            if let Err(error) = updated {
                lifecycle::tray_status(&app, false);
                lifecycle::notify(
                    &app,
                    format!("System tray update failed: {error}. Reopen Lyteboard to retry."),
                    true,
                );
                return;
            }
        }
    });
    Ok(())
}
