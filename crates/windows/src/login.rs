//! Current-user Run registration. Never touches machine-wide startup configuration.
use crate::wide;
use std::{io, ptr};
use windows_sys::Win32::System::Registry::*;
struct Key(HKEY);
impl Drop for Key {
    fn drop(&mut self) {
        unsafe {
            RegCloseKey(self.0);
        }
    }
}
pub struct LoginEntry {
    key: Key,
    name: Vec<u16>,
}
impl LoginEntry {
    pub fn open() -> io::Result<Self> {
        Self::at(
            r"Software\Microsoft\Windows\CurrentVersion\Run",
            "Lyteboard",
        )
    }
    fn at(path: &str, name: &str) -> io::Result<Self> {
        let path = wide(path)?;
        let mut key = ptr::null_mut();
        let result = unsafe {
            RegCreateKeyExW(
                HKEY_CURRENT_USER,
                path.as_ptr(),
                0,
                ptr::null(),
                0,
                KEY_QUERY_VALUE | KEY_SET_VALUE,
                ptr::null(),
                &mut key,
                ptr::null_mut(),
            )
        };
        if result != 0 {
            return Err(io::Error::from_raw_os_error(result as i32));
        }
        Ok(Self {
            key: Key(key),
            name: wide(name)?,
        })
    }
    pub fn read(&self) -> io::Result<Option<String>> {
        let mut kind = 0;
        let mut size = 0;
        let result = unsafe {
            RegQueryValueExW(
                self.key.0,
                self.name.as_ptr(),
                ptr::null(),
                &mut kind,
                ptr::null_mut(),
                &mut size,
            )
        };
        if result == 2 {
            return Ok(None);
        }
        if result != 0 {
            return Err(io::Error::from_raw_os_error(result as i32));
        }
        if kind != REG_SZ || size > 4096 || size % 2 != 0 {
            return Err(io::Error::other(
                "Unrecognized Lyteboard startup registration.",
            ));
        }
        let mut bytes = vec![0u16; size as usize / 2];
        let result = unsafe {
            RegQueryValueExW(
                self.key.0,
                self.name.as_ptr(),
                ptr::null(),
                &mut kind,
                bytes.as_mut_ptr().cast(),
                &mut size,
            )
        };
        if result != 0 {
            return Err(io::Error::from_raw_os_error(result as i32));
        }
        if kind != REG_SZ || size % 2 != 0 {
            return Err(io::Error::other("Startup registration changed."));
        }
        bytes.truncate(size as usize / 2);
        if bytes.pop() != Some(0) || bytes.contains(&0) {
            return Err(io::Error::other("Invalid startup registration."));
        }
        String::from_utf16(&bytes)
            .map(Some)
            .map_err(io::Error::other)
    }
    /// Refuse to replace or delete an entry changed by another application/user action.
    pub fn update(&self, expected: Option<&str>, value: Option<&str>) -> io::Result<()> {
        if self.read()?.as_deref() != expected {
            return Err(io::Error::other(
                "Startup registration changed; refresh Settings.",
            ));
        }
        let result = unsafe {
            if let Some(value) = value {
                let value = wide(value)?;
                RegSetValueExW(
                    self.key.0,
                    self.name.as_ptr(),
                    0,
                    REG_SZ,
                    value.as_ptr().cast(),
                    (value.len() * 2) as u32,
                )
            } else {
                RegDeleteValueW(self.key.0, self.name.as_ptr())
            }
        };
        if result == 0 || (value.is_none() && result == 2) {
            Ok(())
        } else {
            Err(io::Error::from_raw_os_error(result as i32))
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn isolated_user_registration_roundtrip_and_conflict() {
        let path = format!(r"Software\LyteboardTests\Run-{}", std::process::id());
        let entry = LoginEntry::at(&path, "Lyteboard").unwrap();
        assert_eq!(entry.read().unwrap(), None);
        entry
            .update(None, Some(r#""C:\Test Dir\Lyteboard.exe""#))
            .unwrap();
        assert!(entry.update(None, None).is_err());
        let old = entry.read().unwrap();
        entry.update(old.as_deref(), None).unwrap();
        drop(entry);
        unsafe {
            assert_eq!(
                RegDeleteKeyW(HKEY_CURRENT_USER, wide(&path).unwrap().as_ptr()),
                0
            );
        }
    }
}
