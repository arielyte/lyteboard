//! Bounded native clipboard access. All handles remain on their creating thread.
use std::{
    io, ptr, thread,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::*,
    System::{DataExchange::*, Memory::*},
    UI::WindowsAndMessaging::*,
};
use zeroize::Zeroizing;

fn format(name: &str) -> io::Result<u32> {
    let name: Vec<u16> = name.encode_utf16().chain(Some(0)).collect();
    let id = unsafe { RegisterClipboardFormatW(name.as_ptr()) };
    if id == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(id)
    }
}
struct Window(HWND);
impl Window {
    fn new() -> io::Result<Self> {
        let class: Vec<u16> = "STATIC\0".encode_utf16().collect();
        let hwnd = unsafe {
            CreateWindowExW(
                0,
                class.as_ptr(),
                ptr::null(),
                0,
                0,
                0,
                0,
                0,
                HWND_MESSAGE,
                ptr::null_mut(),
                ptr::null_mut(),
                ptr::null(),
            )
        };
        if hwnd.is_null() {
            Err(io::Error::last_os_error())
        } else {
            Ok(Self(hwnd))
        }
    }
}
impl Drop for Window {
    fn drop(&mut self) {
        unsafe {
            DestroyWindow(self.0);
        }
    }
}
struct Open;
impl Open {
    fn new(hwnd: HWND) -> io::Result<Self> {
        let until = Instant::now() + Duration::from_millis(500);
        loop {
            if unsafe { OpenClipboard(hwnd) } != 0 {
                return Ok(Self);
            }
            if Instant::now() >= until {
                return Err(io::Error::new(
                    io::ErrorKind::WouldBlock,
                    "Clipboard is busy; retry.",
                ));
            }
            thread::sleep(Duration::from_millis(10));
        }
    }
}
impl Drop for Open {
    fn drop(&mut self) {
        unsafe {
            CloseClipboard();
        }
    }
}
fn get(id: u32, limit: usize) -> io::Result<Option<Zeroizing<Vec<u8>>>> {
    unsafe {
        if IsClipboardFormatAvailable(id) == 0 {
            return Ok(None);
        }
        let handle = GetClipboardData(id);
        if handle.is_null() {
            return Err(io::Error::last_os_error());
        }
        let size = GlobalSize(handle);
        if size == 0 || size > limit {
            return Err(io::Error::other("Clipboard format exceeds its size limit."));
        }
        let data = GlobalLock(handle);
        if data.is_null() {
            return Err(io::Error::last_os_error());
        }
        let bytes = Zeroizing::new(std::slice::from_raw_parts(data.cast::<u8>(), size).to_vec());
        GlobalUnlock(handle);
        Ok(Some(bytes))
    }
}
fn put(id: u32, bytes: &[u8]) -> io::Result<()> {
    unsafe {
        let handle = GlobalAlloc(GMEM_MOVEABLE, bytes.len());
        if handle.is_null() {
            return Err(io::Error::last_os_error());
        }
        let data = GlobalLock(handle);
        if data.is_null() {
            GlobalFree(handle);
            return Err(io::Error::last_os_error());
        }
        ptr::copy_nonoverlapping(bytes.as_ptr(), data.cast(), bytes.len());
        GlobalUnlock(handle);
        if SetClipboardData(id, handle).is_null() {
            GlobalFree(handle);
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }
}
pub fn sequence() -> u32 {
    unsafe { GetClipboardSequenceNumber() }
}
/// Returns a format name and bounded bytes; privacy markers suppress unattended reads.
pub type Snapshot = (&'static str, Zeroizing<Vec<u8>>);
pub fn read(expected: Option<u32>) -> io::Result<Option<Snapshot>> {
    let _open = Open::new(ptr::null_mut())?;
    if expected.is_some_and(|n| n != sequence()) {
        return Ok(None);
    }
    if expected.is_some() {
        if unsafe {
            IsClipboardFormatAvailable(format("ExcludeClipboardContentFromMonitorProcessing")?)
        } != 0
        {
            return Ok(None);
        }
        for name in ["CanIncludeInClipboardHistory", "CanUploadToCloudClipboard"] {
            if let Some(value) = get(format(name)?, 16)?
                && value.len() >= 4
                && value[..4] == [0; 4]
            {
                return Ok(None);
            }
        }
    }
    for name in [
        "PNG",
        "image/png",
        "JFIF",
        "image/jpeg",
        "WebP",
        "image/webp",
    ] {
        if let Some(bytes) = get(format(name)?, 10 * 1024 * 1024)? {
            return Ok(Some((name, bytes)));
        }
    }
    for id in [17, 8] {
        if let Some(bytes) = get(id, 64 * 1024 * 1024 + 124)? {
            return Ok(Some(("DIB", bytes)));
        }
    }
    if let Some(bytes) = get(13, 2 * (1024 * 1024 + 1))? {
        return Ok(Some(("text", bytes)));
    }
    Ok(None)
}
pub fn write(text: Option<&[u8]>, png: Option<&[u8]>, dib: Option<&[u8]>) -> io::Result<()> {
    let window = Window::new()?;
    let _open = Open::new(window.0)?;
    unsafe {
        if EmptyClipboard() == 0 {
            return Err(io::Error::last_os_error());
        }
    }
    // Privacy formats precede content, so partial publication also stays marked.
    put(
        format("ExcludeClipboardContentFromMonitorProcessing")?,
        &[0; 4],
    )?;
    put(format("CanIncludeInClipboardHistory")?, &[0; 4])?;
    put(format("CanUploadToCloudClipboard")?, &[0; 4])?;
    if let Some(text) = text {
        put(13, text)?;
    }
    if let Some(png) = png {
        put(format("PNG")?, png)?;
    }
    if let Some(dib) = dib {
        put(17, dib)?;
    }
    Ok(())
}
/// Native event listener: no clipboard polling or reads. Drop wakes and joins the thread.
pub struct Listener {
    hwnd: isize,
    thread: Option<thread::JoinHandle<()>>,
}
impl Listener {
    pub fn start() -> io::Result<(Self, tokio::sync::watch::Receiver<(u32, Instant)>)> {
        let (tx, rx) = tokio::sync::watch::channel((sequence(), Instant::now()));
        let (ready, initialized) = std::sync::mpsc::sync_channel(1);
        let worker = thread::spawn(move || {
            let window = match Window::new() {
                Ok(w) => w,
                Err(e) => {
                    let _ = ready.send(Err(e));
                    return;
                }
            };
            if unsafe { AddClipboardFormatListener(window.0) } == 0 {
                let _ = ready.send(Err(io::Error::last_os_error()));
                return;
            }
            let _ = ready.send(Ok(window.0 as isize));
            unsafe {
                let mut msg: MSG = std::mem::zeroed();
                while GetMessageW(&mut msg, ptr::null_mut(), 0, 0) > 0 {
                    if msg.message == WM_CLOSE {
                        break;
                    }
                    if msg.message == WM_CLIPBOARDUPDATE {
                        tx.send_replace((sequence(), Instant::now()));
                    }
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
                RemoveClipboardFormatListener(window.0);
            }
        });
        let hwnd = initialized.recv().map_err(io::Error::other)??;
        Ok((
            Self {
                hwnd,
                thread: Some(worker),
            },
            rx,
        ))
    }
}
impl Drop for Listener {
    fn drop(&mut self) {
        unsafe {
            PostMessageW(self.hwnd as HWND, WM_CLOSE, 0, 0);
        }
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires disposable Windows interactive clipboard"]
    fn locked_clipboard_has_bounded_retry_and_recovers() {
        let owner = Window::new().unwrap();
        let held = Open::new(owner.0).unwrap();
        let started = Instant::now();
        let result = thread::spawn(|| read(None)).join().unwrap();
        assert!(result.is_err());
        assert!(started.elapsed() < Duration::from_secs(2));
        drop(held);
        assert!(Open::new(owner.0).is_ok());
    }
}
