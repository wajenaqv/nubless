//! nubless-cli: change a monitor's settings from the desktop, for when the buttons
//! on the monitor itself are broken. Windows only.

use nubless_core::ddc::{self, Monitor, Value};
use nubless_core::settings::{self, Setting};
use nubless_core::Outcome;

const USAGE: &str = "\
nubless-cli                                 every monitor and its settings
nubless-cli <monitor>                       one monitor's settings
nubless-cli <monitor> <setting>             read a setting
nubless-cli <monitor> <setting> <value>     change it: 40, +5, -5 or a name (6500k, off)

nubless-cli <monitor> caps                  what the monitor says it supports
nubless-cli <monitor> scan                  every code that answers, listed or not
nubless-cli <monitor> raw <code>            read a code by its hex number (DC)
nubless-cli <monitor> raw <code> <value>    write one

<monitor> is its number or part of its name: 1, samsung, lg.
Settings differ by monitor; `nubless-cli <monitor>` lists the ones it has.
Changes that could lock you out (input, power, resets, unlisted codes) need --yes.
";

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let yes = args.iter().any(|a| a == "--yes");
    args.retain(|a| a != "--yes");
    if args.iter().any(|a| a == "help" || a == "--help" || a == "-h") {
        print!("{USAGE}");
        return;
    }

    let monitors = ddc::all();
    let result = if monitors.is_empty() {
        Err("No monitor found.".to_string())
    } else if args.is_empty() {
        for m in &monitors {
            show(m);
        }
        Ok(())
    } else {
        pick(&monitors, &args[0]).and_then(|m| run(m, &args[1..], yes))
    };

    if let Err(message) = result {
        eprintln!("{message}");
        std::process::exit(1);
    }
}

/// The monitor a word means: its number, or part of its name or model id.
fn pick<'a>(monitors: &'a [Monitor], word: &str) -> Result<&'a Monitor, String> {
    let matches: Vec<&Monitor> = match word.parse::<usize>() {
        Ok(number) => monitors.iter().filter(|m| m.number == number).collect(),
        Err(_) => {
            let word = word.to_lowercase();
            monitors
                .iter()
                .filter(|m| format!("{} {}", m.name, m.id).to_lowercase().contains(&word))
                .collect()
        }
    };
    if matches.len() == 1 {
        return Ok(matches[0]);
    }
    let mut message = if matches.is_empty() {
        format!("No monitor matches \"{word}\".")
    } else {
        format!("\"{word}\" matches more than one monitor.")
    };
    message.push_str(" Use a number or part of a name:\n");
    for m in monitors {
        message.push_str(&format!("  {}  {}\n", m.number, m.name));
    }
    Err(message)
}

fn run(m: &Monitor, words: &[String], yes: bool) -> Result<(), String> {
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    match words.as_slice() {
        [] => {
            show(m);
            Ok(())
        }
        ["caps"] => {
            let caps = m
                .capabilities()
                .ok_or_else(|| format!("{}: no answer over DDC/CI", m.name))?;
            println!("{caps}");
            Ok(())
        }
        ["scan"] => scan(m),
        ["raw", code] => read(m, parse_code(code)?, None),
        ["raw", code, value] => change(m, parse_code(code)?, None, value, yes),
        [name] => {
            let s = named(m, name)?;
            read(m, s.code, Some(s))
        }
        [name, value] => {
            let s = named(m, name)?;
            change(m, s.code, Some(s), value, yes)
        }
        _ => Err(USAGE.to_string()),
    }
}

/// A setting by name, from the list for this monitor's model.
fn named(m: &Monitor, name: &str) -> Result<&'static Setting, String> {
    let list = settings::for_model(&m.id);
    settings::by_name(list, name).ok_or_else(|| {
        let names: Vec<&str> = list.iter().map(|s| s.name).collect();
        format!("{} has no setting called \"{name}\". It has: {}.", m.name, names.join(", "))
    })
}

fn parse_code(text: &str) -> Result<u8, String> {
    let digits = text.trim_start_matches("0x").trim_start_matches("0X");
    u8::from_str_radix(digits, 16).map_err(|_| format!("\"{text}\" is not a code: use two hex digits, 00 to FF."))
}

/// "brightness" for a named setting, "code DC" for a raw one.
fn label(code: u8, setting: Option<&Setting>) -> String {
    match setting {
        Some(s) => s.name.to_string(),
        None => format!("code {code:02X}"),
    }
}

/// One line of a listing: the name, the value, and the range when it's a number.
fn line(label: &str, setting: Option<&Setting>, v: Value) -> String {
    let is_number = setting.is_none_or(|s| s.choices.is_empty());
    if is_number && v.max > 0 {
        format!("{label:<12}{:<8}0 to {}", v.current, v.max)
    } else {
        format!("{label:<12}{}", settings::describe(setting, v.current))
    }
}

/// A monitor and every named setting it answers for.
fn show(m: &Monitor) {
    println!("{}  {}  ({}, {}x{})", m.number, m.name, m.id, m.width, m.height);
    let mut any = false;
    for s in settings::for_model(&m.id) {
        if let Some(v) = m.get(s.code, 2) {
            any = true;
            println!("     {}", line(s.name, Some(s), v));
        }
    }
    if !any {
        println!("     doesn't answer over DDC/CI");
    }
    println!();
}

fn read(m: &Monitor, code: u8, setting: Option<&Setting>) -> Result<(), String> {
    let name = label(code, setting);
    let v = m
        .get(code, 3)
        .ok_or_else(|| format!("{}: no answer for {name}", m.name))?;
    println!("{}", line(&name, setting, v));

    // For a setting with choices, say which ones this monitor lists.
    if let Some(s) = setting {
        if !s.choices.is_empty() {
            let caps = m.capabilities().unwrap_or_default();
            let listed = settings::listed(&caps);
            if let Some(entry) = listed.iter().find(|l| l.code == code) {
                let names: Vec<String> = entry
                    .values
                    .iter()
                    .map(|v| settings::describe(setting, *v as u32))
                    .collect();
                if !names.is_empty() {
                    println!("{:<12}{}", "choices", names.join(", "));
                }
            }
        }
    }
    Ok(())
}

fn change(m: &Monitor, code: u8, setting: Option<&Setting>, text: &str, yes: bool) -> Result<(), String> {
    let name = label(code, setting);
    let before = m.get(code, 3);
    // Some writes never happen, whatever the flags.
    if let Some(why) = nubless_core::refusal(m, code, &name, before) {
        return Err(why);
    }
    if before.is_none() && setting.is_some() {
        return Err(format!("{}: no answer for {name}", m.name));
    }
    let value = parse_value(text, &name, setting, before)?;

    if !yes {
        let mut why = settings::risk(&m.id, code).map(str::to_string);
        if why.is_none() && setting.is_none() {
            // A raw code: is it in the monitor's own list?
            let caps = m.capabilities().unwrap_or_default();
            if !settings::listed(&caps).iter().any(|l| l.code == code) {
                why = Some("the monitor doesn't list this code, so what it does is unknown".to_string());
            }
        }
        if let Some(why) = why {
            return Err(format!("Not done: {why}.\nAdd --yes to do it anyway."));
        }
    }

    let was = match before {
        Some(v) => settings::describe(setting, v.current),
        None => "?".to_string(),
    };
    let wanted = settings::describe(setting, value);
    match nubless_core::write(m, code, value)? {
        Outcome::Kept => println!("{}: {name} {was} -> {wanted}", m.name),
        Outcome::Reports(other) => println!(
            "{}: sent {name} {wanted}, but the monitor reports {}",
            m.name,
            settings::describe(setting, other)
        ),
        Outcome::Unread => println!("{}: sent {name} {wanted} (no answer when reading it back)", m.name),
    }
    Ok(())
}

/// The number a value means: a choice's name, a plain number, or a step (+5, -5).
fn parse_value(text: &str, name: &str, setting: Option<&Setting>, now: Option<Value>) -> Result<u32, String> {
    let choices: &[(u32, &str)] = match setting {
        Some(s) => s.choices,
        None => &[],
    };
    let word = text.to_lowercase();
    if let Some((value, _)) = choices.iter().find(|(_, choice)| *choice == word) {
        return Ok(*value);
    }

    let parsed = match word.strip_prefix("0x") {
        Some(hex) => i64::from_str_radix(hex, 16),
        None => word.parse::<i64>(),
    };
    let Ok(number) = parsed else {
        if choices.is_empty() {
            return Err(format!("\"{text}\" is not a value for {name}: use a number, or +5 / -5 to step."));
        }
        let names: Vec<&str> = choices.iter().map(|(_, choice)| *choice).collect();
        return Err(format!("\"{text}\" is not a value for {name}. Choices: {}.", names.join(", ")));
    };

    // The top of the range, when the monitor gave one.
    let max = match now {
        Some(v) if v.max > 0 => v.max as i64,
        _ => 0xFFFF,
    };
    let is_step = text.starts_with('+') || text.starts_with('-');
    let value = if is_step {
        let Some(now) = now else {
            return Err(format!("Can't step {name}: the monitor gave no current value."));
        };
        (now.current as i64 + number).clamp(0, max)
    } else {
        number
    };
    // Only a named plain number has a range worth holding to; a choice's or a
    // raw code's "max" often means something else.
    let is_named_number = setting.is_some() && choices.is_empty();
    if value < 0 || value > 0xFFFF || (is_named_number && value > max) {
        let top = if is_named_number { max } else { 0xFFFF };
        return Err(format!("{name} goes from 0 to {top}."));
    }
    Ok(value as u32)
}

/// Ask for all 256 codes and list the ones that answer.
fn scan(m: &Monitor) -> Result<(), String> {
    let caps = m.capabilities().unwrap_or_default();
    let listed = settings::listed(&caps);
    println!("{}  {}", m.number, m.name);
    println!("     code  now     max     listed  what");
    let mut answered = 0;
    let named = settings::for_model(&m.id);
    for code in 0..=255u8 {
        if settings::skip_in_scan(&m.id, code) {
            continue;
        }
        let Some(v) = m.get(code, 1) else {
            continue;
        };
        answered += 1;
        let what = match settings::by_code(named, code) {
            Some(s) => s.name,
            None => settings::note(code),
        };
        let mark = if listed.iter().any(|l| l.code == code) { "yes" } else { "-" };
        println!("     {code:02X}    {:<8}{:<8}{mark:<8}{what}", v.current, v.max);
    }
    if answered == 0 {
        return Err(format!("{}: no answer over DDC/CI", m.name));
    }
    Ok(())
}
