use crate::mobile::MobileError;
use lyteboard_core::support::{Event, Store};
#[derive(uniffi::Record)]
pub struct SupportChoices {
    pub updates: bool,
    pub diagnostics: bool,
}
fn open(path: String) -> Result<Store, MobileError> {
    Store::open(std::path::Path::new(&path)).map_err(MobileError::message)
}
#[uniffi::export]
pub fn support_settings(path: String) -> Result<SupportChoices, MobileError> {
    let c = open(path)?.choices().map_err(MobileError::message)?;
    Ok(SupportChoices {
        updates: c.updates,
        diagnostics: c.diagnostics,
    })
}
#[uniffi::export]
pub fn save_support(path: String, updates: bool, diagnostics: bool) -> Result<(), MobileError> {
    let s = open(path)?;
    let mut c = s.choices().map_err(MobileError::message)?;
    c.updates = updates;
    c.diagnostics = diagnostics;
    s.save(&c).map_err(MobileError::message)
}
#[uniffi::export]
pub fn claim_update(path: String, manual: bool, now: u64) -> Result<bool, MobileError> {
    open(path)?.claim(manual, now).map_err(MobileError::message)
}
#[uniffi::export]
pub fn release_update(bytes: Vec<u8>) -> Result<Option<String>, MobileError> {
    lyteboard_core::support::release(&bytes, lyteboard_core::VERSION).map_err(MobileError::message)
}
#[uniffi::export]
pub fn clear_diagnostics(path: String) -> Result<(), MobileError> {
    open(path)?.clear().map_err(MobileError::message)
}
#[uniffi::export]
pub fn diagnostic_event(path: String, now: u64, kind: u8) -> Result<(), MobileError> {
    let event = match kind {
        0 => Event::ApplicationOpened,
        1 => Event::UpdateStarted,
        2 => Event::UpdateAvailable,
        3 => Event::UpdateCurrent,
        4 => Event::UpdateUnavailable,
        5 => Event::IncomingAccepted,
        8 => Event::MaintenanceTick,
        _ => Event::SendRequested,
    };
    open(path)?.event(now, event).map_err(MobileError::message)
}

#[uniffi::export]
pub fn diagnostic_logs(path: String) -> Result<String, MobileError> {
    open(path)?.logs().map_err(MobileError::message)
}
