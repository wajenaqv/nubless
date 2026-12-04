//! What both the command line and the app are built on: finding monitors,
//! reading and writing their settings, and the rules about what not to write.

pub mod ddc;
pub mod settings;

use ddc::{Monitor, Value};
use std::thread::sleep;
use std::time::Duration;

/// What the monitor said after a write.
pub enum Outcome {
    /// It reads back the value that was sent.
    Kept,
    /// It took the message but reports this other value (some monitors
    /// ignore a setting in their current mode).
    Reports(u32),
    /// It took the message and gave no answer when asked.
    Unread,
}

/// Why a write must not happen at all, if so: a code that is never written
/// on this model, or a setting the monitor has switched off.
pub fn refusal(m: &Monitor, code: u8, name: &str, before: Option<Value>) -> Option<String> {
    if let Some(why) = settings::forbidden(&m.id, code) {
        return Some(format!("Not done, and --yes doesn't change that: {why}."));
    }
    if let Some(v) = before {
        if settings::switched_off(&m.id, v.current) {
            return Some(format!("Not done: the monitor has {name} switched off in its current mode."));
        }
    }
    None
}

/// Send a value, give the monitor a moment, and ask what it has now.
pub fn write(m: &Monitor, code: u8, value: u32) -> Result<Outcome, String> {
    if !m.set(code, value) {
        return Err(format!("{}: the monitor didn't take the change", m.name));
    }
    sleep(Duration::from_millis(200));
    Ok(match m.get(code, 3) {
        Some(after) if after.current == value => Outcome::Kept,
        Some(after) => Outcome::Reports(after.current),
        None => Outcome::Unread,
    })
}
