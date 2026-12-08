use std::{collections::HashSet, time::Duration};

use clap::{Subcommand, ValueEnum};
use lyteboard_core::{
    clipboard::Clipboard,
    ipc::{
        Client,
        network::{
            ClipboardSyncCommand, Command as Request, Delivery, MAX_RECIPIENTS, QueueOutcome, Reply,
        },
    },
};
use tokio::time::{Instant, sleep, timeout_at};

use crate::{
    linux::CommandError,
    network::{parse_key, request, unexpected},
};

#[derive(Subcommand)]
pub enum ClipboardCommand {
    /// List offline delivery receipts without clipboard content.
    Queue,
    /// Cancel an offline transfer that has not started.
    Cancel { id: String },
    /// Send the current clipboard text or image to one or more paired devices.
    Send {
        #[arg(required = true, value_parser = parse_key)]
        devices: Vec<[u8; 32]>,
    },
    /// Put a received message on the local clipboard, newest first.
    Copy {
        #[arg(long, default_value_t = 1, value_parser = clap::value_parser!(u8).range(1..=16))]
        index: u8,
    },
    /// Check or change automatic application of newly received text and images.
    Auto {
        #[arg(value_enum, default_value = "status")]
        mode: AutoMode,
    },
    /// Configure automatic sending of new local clipboard content.
    Sync {
        #[command(subcommand)]
        command: Option<SyncCommand>,
    },
}

#[derive(Subcommand)]
pub enum SyncCommand {
    /// Show automatic sending and its selected devices.
    Status,
    /// Start sending future clipboard changes to selected online devices.
    On,
    /// Stop sending clipboard changes.
    Off,
    /// Select a trusted device for automatic sending.
    Add {
        #[arg(value_parser = parse_key)]
        device: [u8; 32],
    },
    /// Deselect a device for automatic sending.
    Remove {
        #[arg(value_parser = parse_key)]
        device: [u8; 32],
    },
}

#[derive(Clone, Copy, ValueEnum)]
pub enum AutoMode {
    On,
    Off,
    Status,
}

pub async fn run(client: &Client, command: ClipboardCommand) -> Result<(), CommandError> {
    match command {
        ClipboardCommand::Queue => {
            let mut offset = 0;
            loop {
                let Reply::Outbox { entries, more } =
                    request(client, Request::Outbox { offset }).await?
                else {
                    return Err(unexpected());
                };
                offset += entries.len();
                for row in entries {
                    println!(
                        "{}\t{}\t{}\t{}",
                        hex::encode(row.id),
                        hex::encode(row.peer),
                        row.state.label(),
                        row.created
                    );
                }
                if !more {
                    break;
                }
            }
            Ok(())
        }
        ClipboardCommand::Cancel { id } => {
            let mut transfer = [0; 16];
            hex::decode_to_slice(id, &mut transfer)
                .map_err(|_| CommandError::Network("Invalid offline transfer ID.".into()))?;
            if !matches!(
                request(client, Request::CancelOutgoing { id: transfer }).await?,
                Reply::Ok
            ) {
                return Err(unexpected());
            }
            println!("Cancelled");
            Ok(())
        }
        ClipboardCommand::Send { devices } => send_clipboard(client, devices).await,
        ClipboardCommand::Copy { index } => {
            let clipboard = Clipboard::for_session().map_err(clipboard_error)?;
            let (media, bytes) = client
                .download_bulk(usize::from(index - 1))
                .await?
                .ok_or_else(|| {
                    CommandError::Network("No received content at that index.".into())
                })?;
            clipboard
                .write_content(media, &bytes)
                .await
                .map_err(clipboard_error)?;
            println!(
                "Copied received {}",
                if media == lyteboard_core::bulk::Media::Text {
                    "text"
                } else {
                    "image"
                }
            );
            Ok(())
        }
        ClipboardCommand::Sync { command } => {
            sync(client, command.unwrap_or(SyncCommand::Status)).await
        }
        ClipboardCommand::Auto { mode } => {
            let reply = request(
                client,
                match mode {
                    AutoMode::On => Request::SetClipboardAuto { enabled: true },
                    AutoMode::Off => Request::SetClipboardAuto { enabled: false },
                    AutoMode::Status => Request::ClipboardAutoStatus,
                },
            )
            .await?;
            let Reply::ClipboardAuto {
                enabled,
                last_error,
            } = reply
            else {
                return Err(unexpected());
            };
            println!(
                "Automatic clipboard application {}",
                if enabled { "on" } else { "off" }
            );
            if let Some(error) = last_error {
                eprintln!("Last automatic write failed. {error}");
            }
            Ok(())
        }
    }
}

async fn sync(client: &Client, command: SyncCommand) -> Result<(), CommandError> {
    let command = match command {
        SyncCommand::Status => ClipboardSyncCommand::Status,
        SyncCommand::On => ClipboardSyncCommand::Set { enabled: true },
        SyncCommand::Off => ClipboardSyncCommand::Set { enabled: false },
        SyncCommand::Add { device } => ClipboardSyncCommand::Recipient {
            peer: device,
            enabled: true,
        },
        SyncCommand::Remove { device } => ClipboardSyncCommand::Recipient {
            peer: device,
            enabled: false,
        },
    };
    let Reply::ClipboardSync {
        enabled,
        peers,
        last_error,
    } = request(client, Request::ClipboardSync(command)).await?
    else {
        return Err(unexpected());
    };
    println!(
        "Automatic clipboard sending {}",
        if enabled { "on" } else { "off" }
    );
    for peer in peers {
        println!("{peer}");
    }
    if let Some(error) = last_error {
        eprintln!("{error}");
    }
    Ok(())
}

pub fn selection(mut peers: Vec<[u8; 32]>) -> Result<Vec<[u8; 32]>, CommandError> {
    let mut seen = HashSet::new();
    peers.retain(|peer| seen.insert(*peer));
    if peers.len() > MAX_RECIPIENTS {
        return Err(CommandError::Network(
            "Select at most 32 paired devices.".into(),
        ));
    }
    Ok(peers)
}

async fn send_clipboard(client: &Client, peers: Vec<[u8; 32]>) -> Result<(), CommandError> {
    let peers = selection(peers)?;
    let clipboard = Clipboard::for_session().map_err(clipboard_error)?;
    #[cfg(target_os = "linux")]
    let (media, bytes, offline_allowed) =
        clipboard.read_for_send().await.map_err(clipboard_error)?;
    #[cfg(target_os = "windows")]
    let (media, bytes, offline_allowed) = {
        let (media, bytes) = clipboard.read_content().await.map_err(clipboard_error)?;
        (media, bytes, false)
    };
    let keys = peers.iter().map(hex::encode).collect();
    let outcomes = client
        .upload_clipboard(keys, media, &bytes, offline_allowed)
        .await?;
    drop(bytes);
    report_deliveries(client, peers, outcomes).await
}

pub async fn report_deliveries(
    client: &Client,
    peers: Vec<[u8; 32]>,
    outcomes: Vec<QueueOutcome>,
) -> Result<(), CommandError> {
    let total = peers.len();
    if outcomes.len() != total {
        return Err(unexpected());
    }
    let mut delivered = 0;
    let mut queued = 0;
    let mut pending = Vec::new();
    for (peer, outcome) in peers.into_iter().zip(outcomes) {
        match outcome {
            QueueOutcome::Queued(id) => pending.push((peer, id)),
            QueueOutcome::Offline(id) => {
                queued += 1;
                println!(
                    "{}: Queued for offline delivery: {}",
                    hex::encode(peer),
                    hex::encode(id)
                );
            }
            QueueOutcome::Error(error) => eprintln!("{}: {error}", hex::encode(peer)),
        }
    }

    let deadline = Instant::now() + Duration::from_secs(75);
    while !pending.is_empty() && Instant::now() < deadline {
        let mut next = Vec::new();
        for (peer, id) in pending {
            match timeout_at(deadline, request(client, Request::Delivery { id })).await {
                Ok(Ok(Reply::Delivery(Delivery::Pending))) => next.push((peer, id)),
                Ok(Ok(Reply::Delivery(Delivery::Delivered))) => delivered += 1,
                Ok(Ok(Reply::Delivery(Delivery::Failed(error)))) => {
                    eprintln!("{}: {error}", hex::encode(peer))
                }
                Ok(Err(error)) => eprintln!("{}: {error}", hex::encode(peer)),
                Ok(Ok(_)) => eprintln!("{}: {}", hex::encode(peer), unexpected()),
                Err(_) => next.push((peer, id)),
            }
        }
        pending = next;
        if !pending.is_empty() {
            sleep(Duration::from_millis(100)).await;
        }
    }

    for (peer, _) in pending {
        eprintln!("{}: delivery was not confirmed in time.", hex::encode(peer));
    }
    println!("Clipboard delivered to {delivered}/{total} devices");
    if delivered + queued == total {
        Ok(())
    } else {
        Err(CommandError::Network(
            "Some clipboard deliveries failed.".into(),
        ))
    }
}

pub fn clipboard_error(error: lyteboard_core::clipboard::Error) -> CommandError {
    CommandError::Network(error.to_string())
}
