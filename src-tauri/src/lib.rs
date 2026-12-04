//! The app's side of the window: the two commands the page calls.
//! `screens` finds the monitors and reads their settings; `change` writes one.

use nubless_core::Outcome;
use nubless_core::ddc::{self, Monitor};
use nubless_core::settings::{self, Listed, Setting};
use serde::Serialize;
use std::collections::HashMap;
use std::sync::Mutex;
use tauri::State;

/// The monitors as last found, kept so a change doesn't look for them again.
/// It sits in a Mutex (a lock): only one command talks to a monitor at a
/// time, which DDC/CI needs anyway.
#[derive(Default)]
struct Desk {
    monitors: Vec<Monitor>,
    /// A standard monitor's own list of codes and values, by model id.
    /// Asking for it takes a second or two, so it's asked once.
    lists: HashMap<String, Vec<Listed>>,
}

// `Serialize` lets Tauri hand these to the page as JSON.
#[derive(Serialize)]
struct Screen {
    number: usize,
    name: String,
    id: String,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    controls: Vec<Control>,
}

#[derive(Serialize)]
struct Control {
    name: &'static str,
    title: &'static str,
    group: &'static str,
    hint: &'static str,
    value: u32,
    /// The top of a number's range; 0 for a choice.
    max: u32,
    /// Empty for a number.
    choices: Vec<Choice>,
    /// Set when changing it could lock you out; the page must ask first.
    caution: Option<&'static str>,
    unproven: bool,
}

#[derive(Serialize)]
struct Choice {
    value: u32,
    name: String,
}

/// What the monitor reports after a change, and whether that is what was sent.
#[derive(Serialize)]
struct Change {
    value: u32,
    kept: bool,
}

/// Find the monitors again and read every setting they answer for.
// `(async)` runs it off the main thread: reading takes a second or more and
// would freeze the window otherwise.
#[tauri::command(async)]
fn screens(desk: State<Mutex<Desk>>) -> Vec<Screen> {
    read_screens(&mut desk.lock().unwrap())
}

fn read_screens(desk: &mut Desk) -> Vec<Screen> {
    desk.monitors = ddc::all();
    // Borrow the two fields separately: one is read while the other is filled.
    let Desk { monitors, lists } = desk;

    let mut found = Vec::new();
    for m in monitors.iter() {
        let table = settings::for_model(&m.id);
        // Read first; only a monitor that answers is worth asking for its list.
        let read: Vec<(&Setting, ddc::Value)> = table
            .iter()
            .filter_map(|s| m.get(s.code, 2).map(|v| (s, v)))
            .collect();
        if !read.is_empty() && settings::is_standard(&m.id) && !lists.contains_key(&m.id) {
            let capabilities = m.capabilities().unwrap_or_default();
            lists.insert(m.id.clone(), settings::listed(&capabilities));
        }
        let listed = lists.get(&m.id);

        let controls = read
            .into_iter()
            .map(|(s, v)| {
                let is_choice = !s.choices.is_empty();
                // A choice's value is its low byte; some monitors put more above it.
                let value = if is_choice { v.current & 0xFF } else { v.current };
                Control {
                    name: s.name,
                    title: s.title,
                    group: s.group,
                    hint: s.hint,
                    value,
                    max: if is_choice { 0 } else { v.max },
                    choices: choices_for(s, listed, value),
                    caution: settings::risk(&m.id, s.code),
                    unproven: s.unproven,
                }
            })
            .collect();

        found.push(Screen {
            number: m.number,
            name: m.name.clone(),
            id: m.id.clone(),
            x: m.x,
            y: m.y,
            width: m.width,
            height: m.height,
            controls,
        });
    }
    found
}

/// A setting's choices: the ones the monitor itself lists when it lists any,
/// else every one in the table. The current value is always among them.
fn choices_for(setting: &Setting, listed: Option<&Vec<Listed>>, current: u32) -> Vec<Choice> {
    if setting.choices.is_empty() {
        return Vec::new();
    }
    let own: Vec<u32> = listed
        .and_then(|list| list.iter().find(|l| l.code == setting.code))
        .map(|l| l.values.iter().map(|v| *v as u32).collect())
        .unwrap_or_default();
    let mut values: Vec<u32> = if own.is_empty() {
        setting.choices.iter().map(|(value, _)| *value).collect()
    } else {
        own
    };
    if !values.contains(&current) {
        values.push(current);
    }
    values
        .into_iter()
        .map(|value| Choice { value, name: settings::describe(Some(setting), value) })
        .collect()
}

/// Change one setting on one monitor, then say what the monitor reports.
/// `confirmed` must be true for a setting that carries a caution.
#[tauri::command(async)]
fn change(
    desk: State<Mutex<Desk>>,
    number: usize,
    name: String,
    value: u32,
    confirmed: bool,
) -> Result<Change, String> {
    let desk = desk.lock().unwrap();
    let m = desk
        .monitors
        .iter()
        .find(|m| m.number == number)
        .ok_or("That monitor is no longer there. Read the screens again.")?;
    let setting = settings::by_name(settings::for_model(&m.id), &name)
        .ok_or_else(|| format!("{} has no setting called {name}.", m.name))?;
    let before = m
        .get(setting.code, 3)
        .ok_or_else(|| format!("{} gave no answer for {}.", m.name, setting.title))?;

    if let Some(why) = nubless_core::refusal(m, setting.code, setting.title, Some(before)) {
        return Err(why);
    }
    // Only values the setting allows: inside a number's range, or one of the choices.
    let is_choice = !setting.choices.is_empty();
    if is_choice && !setting.choices.iter().any(|(v, _)| *v == value) {
        return Err(format!("{value} is not one of the choices for {}.", setting.title));
    }
    if !is_choice && before.max > 0 && value > before.max {
        return Err(format!("{} goes from 0 to {}.", setting.title, before.max));
    }
    if settings::risk(&m.id, setting.code).is_some() && !confirmed {
        return Err(format!("Changing {} needs a yes first.", setting.title));
    }

    match nubless_core::write(m, setting.code, value)? {
        Outcome::Kept => Ok(Change { value, kept: true }),
        Outcome::Reports(other) => Ok(Change {
            value: if is_choice { other & 0xFF } else { other },
            kept: false,
        }),
        Outcome::Unread => Err(format!(
            "{} took the change to {} but gave no answer afterwards.",
            m.name, setting.title
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Reads this PC's real monitors and prints what the window would get.
    /// It changes nothing. Run it with:
    /// cargo test -p nubless live_screens -- --ignored --nocapture
    #[test]
    #[ignore]
    fn live_screens() {
        let mut desk = Desk::default();
        for screen in read_screens(&mut desk) {
            println!(
                "{} {} ({}) {}x{} at {},{}",
                screen.number, screen.name, screen.id, screen.width, screen.height, screen.x, screen.y
            );
            for c in &screen.controls {
                let choices: Vec<&str> = c.choices.iter().map(|x| x.name.as_str()).collect();
                println!(
                    "   {:<10} {:<16} {:<13} value {:<4} max {:<4} {}{}{}",
                    c.name,
                    c.title,
                    c.group,
                    c.value,
                    c.max,
                    choices.join(" "),
                    if c.caution.is_some() { "  [asks first]" } else { "" },
                    if c.unproven { "  [unproven]" } else { "" },
                );
            }
        }
    }
}

pub fn run() {
    tauri::Builder::default()
        .manage(Mutex::new(Desk::default()))
        .invoke_handler(tauri::generate_handler![screens, change])
        .run(tauri::generate_context!())
        .expect("Nubless could not start");
}
