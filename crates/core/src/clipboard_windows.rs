//! Native Windows adapter; transport, preferences and echo suppression remain shared.
use crate::{bulk::Payload, windows::clipboard as native};
use lyteboard_protocol::peer::Media;
use zeroize::Zeroizing;
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("Windows clipboard access failed; check the interactive session and retry.")]
    Access,
    #[error("Clipboard has no text.")]
    Empty,
    #[error("Clipboard has no supported content.")]
    NoSupportedContent,
    #[error("Clipboard content is invalid or exceeds its limits.")]
    Invalid,
}
#[derive(Clone, Copy)]
pub struct Clipboard;
impl Clipboard {
    pub fn for_session() -> Result<Self, Error> {
        Ok(Self)
    }
    pub async fn check_writer(self) -> Result<(), Error> {
        // Register a listener to verify access without reading or replacing the clipboard.
        tokio::task::spawn_blocking(|| native::Listener::start().map(drop))
            .await
            .map_err(|_| Error::Access)?
            .map_err(|_| Error::Access)
    }
    pub async fn read_content(self) -> Result<(Media, Zeroizing<Vec<u8>>), Error> {
        read(None).await?.ok_or(Error::NoSupportedContent)
    }
    pub async fn write_content(self, media: Media, bytes: &[u8]) -> Result<(), Error> {
        let payload = Payload::validate(media, Zeroizing::new(bytes.to_vec()), None)
            .await
            .map_err(|_| Error::Invalid)?;
        tokio::task::spawn_blocking(move || {
            if media == Media::Text {
                let text = payload.as_text().ok_or(Error::Invalid)?;
                let wide: Zeroizing<Vec<u8>> = Zeroizing::new(
                    text.encode_utf16()
                        .chain(Some(0))
                        .flat_map(u16::to_le_bytes)
                        .collect(),
                );
                native::write(Some(&wide), None, None).map_err(|_| Error::Access)
            } else {
                let (png, dib) = crate::bulk::windows_clipboard_image(media, payload.bytes())
                    .map_err(|_| Error::Invalid)?;
                native::write(None, Some(&png), Some(&dib)).map_err(|_| Error::Access)
            }
        })
        .await
        .map_err(|_| Error::Access)?
    }
}
async fn read(sequence: Option<u32>) -> Result<Option<(Media, Zeroizing<Vec<u8>>)>, Error> {
    tokio::task::spawn_blocking(move || {
        let Some((kind, bytes)) = native::read(sequence).map_err(|_| Error::Access)? else {
            return Ok(None);
        };
        let (media, mut bytes) = match kind {
            "text" => {
                if bytes.len() % 2 != 0 {
                    return Err(Error::Invalid);
                }
                let units: Zeroizing<Vec<u16>> = Zeroizing::new(
                    bytes
                        .as_chunks::<2>()
                        .0
                        .iter()
                        .map(|b| u16::from_le_bytes([b[0], b[1]]))
                        .take_while(|v| *v != 0)
                        .collect(),
                );
                let text = Zeroizing::new(String::from_utf16(&units).map_err(|_| Error::Invalid)?);
                (Media::Text, Zeroizing::new(text.as_bytes().to_vec()))
            }
            "PNG" | "image/png" => (Media::Png, bytes),
            "JFIF" | "image/jpeg" => (Media::Jpeg, bytes),
            "WebP" | "image/webp" => (Media::Webp, bytes),
            "DIB" => (
                Media::Png,
                crate::bulk::windows_dib_png(&bytes).map_err(|_| Error::Invalid)?,
            ),
            _ => return Err(Error::NoSupportedContent),
        };
        // HGLOBAL allocation size can include padding beyond the encoded container.
        if media == Media::Png {
            let mut end = 8usize;
            loop {
                let chunk = bytes.get(end..end + 8).ok_or(Error::Invalid)?;
                let size =
                    u32::from_be_bytes(chunk[..4].try_into().map_err(|_| Error::Invalid)?) as usize;
                let last = &chunk[4..8] == b"IEND";
                end = end
                    .checked_add(12)
                    .and_then(|n| n.checked_add(size))
                    .ok_or(Error::Invalid)?;
                if end > bytes.len() {
                    return Err(Error::Invalid);
                }
                if last {
                    bytes.truncate(end);
                    break;
                }
            }
        } else if media == Media::Webp {
            let size = bytes.get(4..8).ok_or(Error::Invalid)?;
            let end = u32::from_le_bytes(size.try_into().map_err(|_| Error::Invalid)?) as usize + 8;
            if end > bytes.len() {
                return Err(Error::Invalid);
            }
            bytes.truncate(end);
        } else if media == Media::Jpeg {
            while bytes.last() == Some(&0) {
                bytes.pop();
            }
        }
        if bytes.is_empty() || bytes.len() > media.limit() {
            return Err(Error::Invalid);
        }
        Ok(Some((media, bytes)))
    })
    .await
    .map_err(|_| Error::Access)?
}
pub mod monitor {
    use super::*;
    pub struct Monitor {
        _listener: native::Listener,
        updates: tokio::sync::watch::Receiver<(u32, std::time::Instant)>,
    }
    pub struct Change {
        pub at: std::time::Instant,
        pub(super) sequence: u32,
    }
    impl Monitor {
        pub async fn start(_: Clipboard) -> Result<Self, Error> {
            let (listener, mut updates) = tokio::task::spawn_blocking(native::Listener::start)
                .await
                .map_err(|_| Error::Access)?
                .map_err(|_| Error::Access)?;
            // Skip everything present before subscription completes.
            updates.borrow_and_update();
            Ok(Self {
                _listener: listener,
                updates,
            })
        }
        pub async fn changed(&mut self) -> Result<Change, Error> {
            self.updates.changed().await.map_err(|_| Error::Access)?;
            let (sequence, at) = *self.updates.borrow_and_update();
            Ok(Change { sequence, at })
        }
        pub fn newer(&self) -> bool {
            self.updates.has_changed().unwrap_or(true)
        }
        pub async fn read(
            &self,
            change: &Change,
        ) -> Result<Option<(Media, Zeroizing<Vec<u8>>)>, Error> {
            read(Some(change.sequence)).await
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Run only in a disposable interactive desktop: replaces the system clipboard.
    #[tokio::test]
    #[ignore = "requires disposable Windows interactive clipboard"]
    async fn native_unicode_notifications_privacy_and_images() {
        let clipboard = Clipboard::for_session().unwrap();
        let mut monitor = monitor::Monitor::start(clipboard).await.unwrap();
        let text = "שלום 🌍\nsecond line\r\nthird";
        clipboard
            .write_content(Media::Text, text.as_bytes())
            .await
            .unwrap();
        tokio::time::timeout(std::time::Duration::from_secs(2), monitor.changed())
            .await
            .unwrap()
            .unwrap();
        let (media, bytes) = clipboard.read_content().await.unwrap();
        assert_eq!(media, Media::Text);
        assert_eq!(&*bytes, text.as_bytes());
        let change = monitor::Change {
            at: std::time::Instant::now(),
            sequence: native::sequence(),
        };
        assert!(monitor.read(&change).await.unwrap().is_none());
        for media in [Media::Png, Media::Jpeg, Media::Webp] {
            let image = image::DynamicImage::new_rgb8(2, 2);
            let mut encoded = std::io::Cursor::new(Vec::new());
            let format = match media {
                Media::Png => image::ImageFormat::Png,
                Media::Jpeg => image::ImageFormat::Jpeg,
                _ => image::ImageFormat::WebP,
            };
            image.write_to(&mut encoded, format).unwrap();
            clipboard
                .write_content(media, encoded.get_ref())
                .await
                .unwrap();
            let (kind, read) = clipboard.read_content().await.unwrap();
            assert_eq!(kind, Media::Png);
            assert_eq!(
                image::load_from_memory(&read).unwrap().to_rgb8(),
                image.to_rgb8()
            );
        }
    }
}
