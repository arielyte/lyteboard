//! Event-driven Linux clipboard monitoring. Only the newest selection is retained.

use std::{
    os::{fd::OwnedFd, unix::net::UnixStream},
    sync::{Arc, Mutex},
    thread,
    time::Instant,
};

use lyteboard_protocol::peer::Media;
use rustix::event::{PollFd, PollFlags, poll};
use tokio::{
    io::AsyncReadExt,
    net::unix::pipe,
    sync::{Semaphore, oneshot, watch},
    time::timeout,
};
use wl_clipboard_rs::{
    paste::Seat,
    watch::{CancelHandle, ClipboardEvent, ClipboardType, Watcher},
};
use x11rb::{
    connection::Connection,
    protocol::{
        Event,
        xfixes::{ConnectionExt as _, SelectionEventMask},
        xproto::ConnectionExt as _,
    },
};
use zeroize::Zeroizing;

use super::{Backend, Clipboard, Error, TOOL_TIMEOUT};

static SNAPSHOT: Semaphore = Semaphore::const_new(1);
static WATCHER: Semaphore = Semaphore::const_new(1);

#[derive(Default)]
struct WaylandStop {
    stopped: bool,
    handle: Option<CancelHandle>,
}

pub struct Monitor {
    clipboard: Clipboard,
    updates: watch::Receiver<Option<Arc<Change>>>,
    wayland_stop: Arc<Mutex<WaylandStop>>,
    _x11_stop: UnixStream,
}

pub struct Change {
    pub at: Instant,
    source: Mutex<Option<Source>>,
    sensitive: bool,
}

enum Source {
    Ignore,
    Wayland(Media, OwnedFd),
    X11,
}

type Snapshot = Option<(Media, Zeroizing<Vec<u8>>)>;
type Updates = watch::Sender<Option<Arc<Change>>>;

impl Monitor {
    pub async fn start(clipboard: Clipboard) -> Result<Self, Error> {
        timeout(TOOL_TIMEOUT, Self::open(clipboard, false))
            .await
            .map_err(|_| unavailable(clipboard.0))?
    }

    async fn open(clipboard: Clipboard, snapshot: bool) -> Result<Self, Error> {
        let backend = clipboard.0;
        if backend == Backend::X11 {
            clipboard.check_writer().await?;
        }
        let (x11_stop, stop_rx) = UnixStream::pair().map_err(|_| unavailable(backend))?;
        let (tx, updates) = watch::channel(None);
        let (init, ready) = oneshot::channel();
        let wayland_stop = Arc::new(Mutex::new(WaylandStop::default()));
        let stop = Arc::clone(&wayland_stop);
        // Never queue replacement threads behind an initializer that has not exited.
        // Its permit stays with it until the OS/library call actually returns.
        let permits = if snapshot { &SNAPSHOT } else { &WATCHER };
        let claim = permits.try_acquire().map_err(|_| Error::Monitor("The previous watcher is still starting or stopping. Recovery is bounded; check the compositor connection and retry."))?;
        thread::Builder::new()
            .name(
                if snapshot {
                    "lyteboard-read"
                } else {
                    "lyteboard-clipboard"
                }
                .into(),
            )
            .spawn(move || {
                let _claim = claim;
                match backend {
                    Backend::Wayland => watch_wayland(tx, init, stop, snapshot),
                    Backend::X11 => {
                        let _ = watch_x11(tx, init, stop_rx);
                    }
                }
            })
            .map_err(|_| unavailable(backend))?;
        let monitor = Self {
            clipboard,
            updates,
            wayland_stop,
            _x11_stop: x11_stop,
        };
        ready.await.map_err(|_| unavailable(backend))?;
        Ok(monitor)
    }

    pub(super) async fn manual_snapshot(
        clipboard: Clipboard,
    ) -> Result<Option<(Media, Zeroizing<Vec<u8>>, bool)>, Error> {
        timeout(TOOL_TIMEOUT, async {
            let mut monitor = Self::open(clipboard, true).await?;
            let event = monitor.changed().await?;
            Ok(monitor
                .read(&event)
                .await?
                .map(|(media, bytes)| (media, bytes, !event.sensitive)))
        })
        .await
        .map_err(|_| unavailable(clipboard.0))?
    }

    pub async fn changed(&mut self) -> Result<Arc<Change>, Error> {
        self.updates
            .changed()
            .await
            .map_err(|_| unavailable(self.clipboard.0))?;
        Ok(Arc::clone(
            self.updates
                .borrow_and_update()
                .as_ref()
                .expect("change published"),
        ))
    }

    pub fn newer(&self) -> bool {
        // A disconnected watcher cannot vouch for the current selection.
        self.updates.has_changed().unwrap_or(true)
    }

    pub async fn read(&self, change: &Change) -> Result<Snapshot, Error> {
        let input = change.source.lock().expect("clipboard event lock").take();
        match input {
            Some(Source::X11) => self.clipboard.read_selection(true).await,
            Some(Source::Wayland(media, fd)) => {
                let receiver =
                    pipe::Receiver::from_owned_fd(fd).map_err(|_| self.clipboard.0.access())?;
                let mut bytes = Zeroizing::new(Vec::new());
                timeout(
                    TOOL_TIMEOUT,
                    receiver
                        .take((media.limit() + 1) as u64)
                        .read_to_end(&mut bytes),
                )
                .await
                .map_err(|_| Error::Timeout(self.clipboard.0.hint()))?
                .map_err(|_| self.clipboard.0.access())?;
                if bytes.len() > media.limit() {
                    return Err(Error::TooLarge(media.limit()));
                }
                Ok((!bytes.is_empty()).then_some((media, bytes)))
            }
            Some(Source::Ignore) | None => Ok(None),
        }
    }
}

impl Drop for Monitor {
    fn drop(&mut self) {
        let mut stop = self.wayland_stop.lock().expect("clipboard stop lock");
        stop.stopped = true;
        if let Some(handle) = stop.handle.take() {
            handle.cancel();
        }
        // Dropping the X11 socket pair's local end wakes its blocking poll.
    }
}

fn unavailable(backend: Backend) -> Error {
    Error::Monitor(match backend {
        Backend::Wayland => {
            "Use a Wayland session with ext-data-control or wlr-data-control, such as current KDE Plasma. Retry after checking the session."
        }
        Backend::X11 => "Check DISPLAY and XAUTHORITY and ensure the X server supports XFixes.",
    })
}

fn publish(events: &Updates, at: Instant, source: Source, sensitive: bool) {
    events.send_replace(Some(Arc::new(Change {
        at,
        source: Mutex::new(Some(source)),
        sensitive,
    })));
}

pub(super) fn is_sensitive(mime: &str) -> bool {
    mime.eq_ignore_ascii_case("x-kde-passwordManagerHint")
        || mime.eq_ignore_ascii_case("application/x-kde-passwordManagerHint")
}

fn choose_offer(types: &[String]) -> Option<(Media, &str)> {
    for media in [Media::Png, Media::Jpeg, Media::Webp] {
        if let Some(mime) = types.iter().find(|mime| mime.as_str() == media.mime()) {
            return Some((media, mime));
        }
    }
    for preferred in [
        Media::Text.mime(),
        "UTF8_STRING",
        "text/plain",
        "TEXT",
        "STRING",
    ] {
        if let Some(mime) = types
            .iter()
            .find(|mime| mime.eq_ignore_ascii_case(preferred))
        {
            return Some((Media::Text, mime));
        }
    }
    None
}

fn recoverable_offer_error(error: &wl_clipboard_rs::paste::Error) -> bool {
    matches!(
        error,
        wl_clipboard_rs::paste::Error::PipeCreation(_)
            | wl_clipboard_rs::paste::Error::ClipboardEmpty
            | wl_clipboard_rs::paste::Error::NoMimeType
    )
}

fn watch_wayland(
    events: Updates,
    ready: oneshot::Sender<()>,
    stop: Arc<Mutex<WaylandStop>>,
    snapshot: bool,
) {
    if stop.lock().expect("clipboard stop lock").stopped {
        return;
    }
    let Ok(mut watcher) = Watcher::new(ClipboardType::Regular, Seat::Unspecified) else {
        return;
    };
    {
        let mut stop = stop.lock().expect("clipboard stop lock");
        if stop.stopped {
            return;
        }
        stop.handle = Some(watcher.cancel_handle());
    }
    // The initial event is the exact offer for an explicit snapshot. A watcher skips it.
    let Ok(Some(initial)) = watcher.next_event() else {
        return;
    };
    if snapshot {
        if publish_offer(&events, initial, true) && ready.send(()).is_ok() {
            // Keep the data-control connection alive while the compositor serves the pipe.
            while !events.is_closed() && matches!(watcher.next_event(), Ok(Some(_))) {}
        }
        return;
    }
    drop(initial);
    if ready.send(()).is_err() {
        return;
    }
    while !events.is_closed()
        && let Ok(Some(event)) = watcher.next_event()
    {
        if !publish_offer(&events, event, false) {
            return;
        }
    }
}

fn publish_offer(events: &Updates, event: ClipboardEvent<'_>, snapshot: bool) -> bool {
    let at = Instant::now();
    let (source, sensitive) = match event {
        ClipboardEvent::Changed {
            mime_types,
            mut offer,
            ..
        } => {
            let sensitive = mime_types.iter().any(|mime| is_sensitive(mime));
            let selected = (snapshot || !sensitive)
                .then(|| choose_offer(&mime_types))
                .flatten();
            let source = match selected {
                Some((media, mime)) => match offer.receive(mime) {
                    Ok(fd) => Source::Wayland(media, fd.into()),
                    Err(error) if recoverable_offer_error(&error) => Source::Ignore,
                    Err(_) => return false,
                },
                None => Source::Ignore,
            };
            (source, sensitive)
        }
        ClipboardEvent::Cleared { .. } => (Source::Ignore, false),
    };
    publish(events, at, source, sensitive);
    true
}

fn watch_x11(
    events: Updates,
    ready: oneshot::Sender<()>,
    stop: UnixStream,
) -> Result<(), Box<dyn std::error::Error>> {
    let (connection, screen) = x11rb::connect(None)?;
    let version = connection.xfixes_query_version(2, 0)?.reply()?;
    if version.major_version < 2 {
        return Ok(());
    }
    let clipboard = connection.intern_atom(false, b"CLIPBOARD")?.reply()?.atom;
    let root = connection.setup().roots[screen].root;
    connection
        .xfixes_select_selection_input(
            root,
            clipboard,
            SelectionEventMask::SET_SELECTION_OWNER
                | SelectionEventMask::SELECTION_WINDOW_DESTROY
                | SelectionEventMask::SELECTION_CLIENT_CLOSE,
        )?
        .check()?;
    if ready.send(()).is_err() {
        return Ok(());
    }

    let mut fds = [
        PollFd::new(connection.stream(), PollFlags::IN),
        PollFd::new(&stop, PollFlags::IN),
    ];
    loop {
        // Requests during setup can already have read events into X11's receive buffer.
        while !events.is_closed()
            && let Some(event) = connection.poll_for_event()?
        {
            if let Event::XfixesSelectionNotify(event) = event
                && event.selection == clipboard
            {
                let source = if event.owner == 0 {
                    Source::Ignore
                } else {
                    Source::X11
                };
                publish(&events, Instant::now(), source, false);
            }
        }
        if events.is_closed() {
            return Ok(());
        }
        match poll(&mut fds, None) {
            Err(rustix::io::Errno::INTR) => continue,
            result => {
                result?;
            }
        }
        if !fds[1].revents().is_empty()
            || fds[0]
                .revents()
                .intersects(PollFlags::HUP | PollFlags::ERR | PollFlags::NVAL)
        {
            return Ok(());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offer_resource_failures_are_recoverable_but_connection_failures_are_not() {
        use wl_clipboard_rs::paste::Error;
        assert!(recoverable_offer_error(&Error::PipeCreation(
            std::io::Error::from(std::io::ErrorKind::WouldBlock)
        )));
        assert!(recoverable_offer_error(&Error::ClipboardEmpty));
        assert!(!recoverable_offer_error(&Error::NoSeats));
    }

    #[tokio::test]
    async fn timed_out_initializer_retains_single_permit_and_observes_cancellation() {
        let claim = WATCHER.try_acquire().unwrap();
        let stop = Arc::new(Mutex::new(WaylandStop::default()));
        let (release, blocked) = std::sync::mpsc::channel();
        let worker_stop = stop.clone();
        let worker = thread::spawn(move || {
            let _claim = claim;
            blocked.recv().unwrap(); // simulate a library constructor that cannot be interrupted
            assert!(worker_stop.lock().unwrap().stopped);
        });
        let (socket, _other) = UnixStream::pair().unwrap();
        let (_sender, updates) = watch::channel(None);
        let monitor = Monitor {
            clipboard: Clipboard(Backend::Wayland),
            updates,
            wayland_stop: stop,
            _x11_stop: socket,
        };
        drop(monitor); // cancellation is responsive even before the cancel handle exists
        assert!(WATCHER.try_acquire().is_err());
        release.send(()).unwrap();
        worker.join().unwrap();
        assert!(WATCHER.try_acquire().is_ok());
    }

    #[test]
    fn sensitive_offers_are_ignored_and_supported_images_take_priority() {
        let offer = |types: &[&str]| {
            types
                .iter()
                .map(|mime| (*mime).to_owned())
                .collect::<Vec<_>>()
        };
        let sensitive = offer(&["text/plain", "image/png", "x-kde-passwordManagerHint"]);
        assert!(sensitive.iter().any(|mime| is_sensitive(mime)));
        let regular = offer(&["text/plain", "image/webp", "image/png"]);
        assert_eq!(choose_offer(&regular), Some((Media::Png, "image/png")));
        let unknown = offer(&["text/uri-list", "application/pdf"]);
        assert_eq!(choose_offer(&unknown), None);
    }
}
