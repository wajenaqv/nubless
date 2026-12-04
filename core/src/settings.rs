//! Names for the standard settings (the VESA MCCS list), the Samsung G60SD's
//! own, and a reader for the monitor's list of what it supports.

#[derive(Clone, Copy)]
pub struct Setting {
    /// One word, for the command line: "equalizer".
    pub name: &'static str,
    /// As the app shows it: "black equalizer".
    pub title: &'static str,
    /// The heading the app puts it under: "picture".
    pub group: &'static str,
    /// A few words under the title in the app, or empty.
    pub hint: &'static str,
    pub code: u8,
    /// Empty for a plain number (brightness); otherwise the values and their names.
    pub choices: &'static [(u32, &'static str)],
    /// True when the code comes from someone else's notes and this project
    /// has not yet seen a monitor accept a write to it.
    pub unproven: bool,
}

// Short ways to write a table row. `const fn` means they run while compiling.
const fn number(name: &'static str, title: &'static str, group: &'static str, code: u8) -> Setting {
    Setting { name, title, group, hint: "", code, choices: &[], unproven: false }
}

const fn choice(
    name: &'static str,
    title: &'static str,
    group: &'static str,
    code: u8,
    choices: &'static [(u32, &'static str)],
) -> Setting {
    Setting { name, title, group, hint: "", code, choices, unproven: false }
}

const fn hinted(setting: Setting, hint: &'static str) -> Setting {
    Setting { hint, ..setting }
}

const fn unproven(setting: Setting) -> Setting {
    Setting { unproven: true, ..setting }
}

pub const SETTINGS: &[Setting] = &[
    number("brightness", "brightness", "picture", 0x10),
    number("contrast", "contrast", "picture", 0x12),
    number("sharpness", "sharpness", "picture", 0x87),
    choice("colour", "temperature", "colour", 0x14, COLOURS),
    number("red", "red", "colour", 0x16),
    number("green", "green", "colour", 0x18),
    number("blue", "blue", "colour", 0x1A),
    number("volume", "volume", "sound", 0x62),
    choice("mute", "mute", "sound", 0x8D, &[(1, "on"), (2, "off")]),
    choice("input", "input", "input", 0x60, INPUTS),
    choice("power", "power", "power", 0xD6, POWER),
];

const COLOURS: &[(u32, &str)] = &[
    (0x01, "srgb"),
    (0x02, "native"),
    (0x03, "4000k"),
    (0x04, "5000k"),
    (0x05, "6500k"),
    (0x06, "7500k"),
    (0x07, "8200k"),
    (0x08, "9300k"),
    (0x09, "10000k"),
    (0x0A, "11500k"),
    (0x0B, "user1"),
    (0x0C, "user2"),
    (0x0D, "user3"),
];

const INPUTS: &[(u32, &str)] = &[
    (0x01, "vga1"),
    (0x02, "vga2"),
    (0x03, "dvi1"),
    (0x04, "dvi2"),
    (0x0F, "dp1"),
    (0x10, "dp2"),
    (0x11, "hdmi1"),
    (0x12, "hdmi2"),
];

const POWER: &[(u32, &str)] = &[(1, "on"), (2, "standby"), (3, "suspend"), (4, "off"), (5, "hard-off")];

/// Samsung Odyssey OLED G6 G60SD. Samsung reuses some standard codes with its
/// own values (colour is a tone, not a temperature) and keeps its game
/// settings on codes it doesn't list. Codes and values are from the
/// odyssey-ctl project's protocol notes, which were checked on this model:
/// https://github.com/deddroid/odyssey-ctl/blob/main/docs/PROTOCOL.md
/// Only the ones this monitor answers for are here.
const SAMSUNG_G60SD: &[Setting] = &[
    number("brightness", "brightness", "picture", 0x10),
    number("contrast", "contrast", "picture", 0x12),
    number("sharpness", "sharpness", "picture", 0x87),
    unproven(hinted(number("equalizer", "black equalizer", "picture", 0x2F), "lifts the dark parts in games")),
    unproven(choice(
        "mode",
        "mode",
        "picture mode",
        0x2D,
        &[
            (0, "entertain"),
            (1, "graphic"),
            (2, "eco"),
            (3, "game"),
            (4, "rpg"),
            (5, "rts"),
            (6, "fps"),
            (7, "sports"),
            (8, "original"),
            (9, "custom"),
        ],
    )),
    unproven(choice(
        "colour",
        "tone",
        "colour",
        0x14,
        &[(0, "cool"), (1, "standard"), (2, "warm1"), (3, "warm2"), (4, "natural")],
    )),
    number("red", "red", "colour", 0x16),
    number("green", "green", "colour", 0x18),
    number("blue", "blue", "colour", 0x1A),
    unproven(hinted(
        choice("eyesaver", "eye saver", "comfort", 0x0A, &[(0, "off"), (1, "low"), (2, "high")]),
        "less blue light",
    )),
    choice("input", "input", "input", 0x60, &[(0x0F, "dp"), (0x11, "hdmi1"), (0x12, "hdmi2")]),
];

/// True when a monitor gets the standard list, whose choices its own
/// capabilities list can narrow down. A model with its own table already
/// has exactly its choices.
pub fn is_standard(id: &str) -> bool {
    std::ptr::eq(for_model(id), SETTINGS)
}

/// The settings to offer for a monitor, by its model id.
pub fn for_model(id: &str) -> &'static [Setting] {
    match id {
        "SAM75CB" => SAMSUNG_G60SD,
        _ => SETTINGS,
    }
}

pub fn by_name(list: &'static [Setting], name: &str) -> Option<&'static Setting> {
    let name = name.to_lowercase();
    let name = if name == "color" { "colour" } else { name.as_str() };
    list.iter().find(|s| s.name == name)
}

pub fn by_code(list: &'static [Setting], code: u8) -> Option<&'static Setting> {
    list.iter().find(|s| s.code == code)
}

/// Codes that must never be written on a model, with or without --yes.
pub fn forbidden(id: &str, code: u8) -> Option<&'static str> {
    if !id.starts_with("SAM") {
        return None;
    }
    match code {
        0xE0 => Some("the notes for this model say never to write E0 in its normal profile"),
        0xEB => Some("EB switches the monitor's command profile, and one of its values (C1) must never be sent"),
        _ => None,
    }
}

/// Samsung answers FD for a setting the current mode has switched off;
/// writing to it then is not allowed.
pub fn switched_off(id: &str, value: u32) -> bool {
    id.starts_with("SAM") && value & 0xFF == 0xFD
}

/// Codes not to read in a scan of everything: on Samsung, reading EE and EF
/// changes what they answer next.
pub fn skip_in_scan(id: &str, code: u8) -> bool {
    id.starts_with("SAM") && (code == 0xEE || code == 0xEF)
}

/// A value in words: "6500k" for a choice, "50" for a number.
pub fn describe(setting: Option<&Setting>, value: u32) -> String {
    if let Some(s) = setting {
        // Choices live in the low byte; some monitors put other things above it.
        if let Some((_, name)) = s.choices.iter().find(|(v, _)| *v == value & 0xFF) {
            return name.to_string();
        }
    }
    value.to_string()
}

/// Why changing this code needs `--yes`, if it does.
pub fn risk(id: &str, code: u8) -> Option<&'static str> {
    match code {
        0x60 => Some("switching to an input with nothing plugged in can leave the screen black, and without the monitor's buttons there may be no way back"),
        0xD6 => Some("a monitor turned off this way may need its own power button to come back on"),
        // Reset codes on a standard monitor. A model with its own table may use
        // one of these numbers for something else (0A is eye saver on the G60SD).
        0x04 | 0x05 | 0x06 | 0x08 | 0x0A if by_code(for_model(id), code).is_none() => {
            Some("this code resets settings to their factory values")
        }
        _ => None,
    }
}

/// What other standard codes mean, for the scan's notes.
pub fn note(code: u8) -> &'static str {
    match code {
        0x02 => "new control value",
        0x04 => "restore factory defaults",
        0x05 => "restore brightness and contrast",
        0x06 => "restore geometry",
        0x08 => "restore colour",
        0x0B => "colour temperature step",
        0x0C => "colour temperature",
        0x52 => "active control",
        0x6C => "black level red",
        0x6E => "black level green",
        0x70 => "black level blue",
        0x72 => "gamma",
        0x86 => "scaling",
        0xAA => "screen orientation",
        0xAC => "horizontal frequency",
        0xAE => "vertical frequency",
        0xB2 => "sub-pixel layout",
        0xB6 => "display technology",
        0xC0 => "hours used",
        0xC6 => "application enable key",
        0xC8 => "display controller",
        0xC9 => "firmware level",
        0xCA => "on-screen menu",
        0xCC => "menu language",
        0xDB => "image mode",
        0xDC => "picture mode",
        0xDF => "VCP version",
        0xE0..=0xFF => "maker's own",
        _ => "",
    }
}

/// One code from the monitor's list, with the values it allows (when it says).
pub struct Listed {
    pub code: u8,
    pub values: Vec<u8>,
}

/// Read the `vcp(...)` part of a capabilities string, such as
/// `vcp(10 12 14(05 08 0B) 60(1101) 62)`. Values may or may not have spaces.
pub fn listed(capabilities: &str) -> Vec<Listed> {
    let mut found: Vec<Listed> = Vec::new();
    let Some(start) = capabilities.find("vcp(") else {
        return found;
    };
    let mut depth = 1;
    let mut digits = String::new();
    for c in capabilities[start + 4..].chars() {
        match c {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    break;
                }
            }
            _ if c.is_ascii_hexdigit() => {
                digits.push(c);
                if digits.len() == 2 {
                    let byte = u8::from_str_radix(&digits, 16).unwrap_or(0);
                    digits.clear();
                    if depth == 1 {
                        found.push(Listed { code: byte, values: Vec::new() });
                    } else if let Some(last) = found.last_mut() {
                        last.values.push(byte);
                    }
                }
            }
            _ => digits.clear(),
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_both_monitors_lists() {
        let samsung = "(prot(monitor)type(lcd)model(FALCON)cmds(01 02 03 07 0C E3 F3)vcp(02 04 05 08 10 12 14(05 08 0B 0C) 16 18 1A 52 60(01 03 04 11 12 0F 10) 62 8D FF)mswhql(1)mccs_ver(2.0))";
        let list = listed(samsung);
        assert_eq!(list.len(), 15);
        let colour = list.iter().find(|l| l.code == 0x14).unwrap();
        assert_eq!(colour.values, [0x05, 0x08, 0x0B, 0x0C]);
        assert!(list.iter().any(|l| l.code == 0xFF));

        // LG writes its values with no spaces between them.
        let lg = "vcp(02 10 14(0506080B) D6(01 02 04 05) DF 60(1101) 62) mswhql(1)";
        let list = listed(lg);
        assert_eq!(list.iter().find(|l| l.code == 0x14).unwrap().values, [0x05, 0x06, 0x08, 0x0B]);
        assert_eq!(list.iter().find(|l| l.code == 0x60).unwrap().values, [0x11, 0x01]);
        assert_eq!(list.last().unwrap().code, 0x62);
    }

    #[test]
    fn names_values() {
        assert_eq!(describe(by_name(SETTINGS, "colour"), 5), "6500k");
        assert_eq!(describe(by_name(SETTINGS, "color"), 0x0B), "user1");
        assert_eq!(describe(by_name(SETTINGS, "brightness"), 40), "40");
        assert_eq!(describe(by_name(SETTINGS, "input"), 0x0F), "dp1");
    }

    #[test]
    fn samsung_has_its_own_meanings() {
        let list = for_model("SAM75CB");
        // 1 on code 14 is "standard" tone here, sRGB on a standard monitor.
        assert_eq!(describe(by_name(list, "colour"), 1), "standard");
        assert_eq!(describe(by_name(list, "mode"), 8), "original");
        assert!(by_name(list, "power").is_none());
        assert!(by_name(for_model("GSM5C64"), "mode").is_none());

        assert!(forbidden("SAM75CB", 0xE0).is_some());
        assert!(forbidden("SAM75CB", 0xEB).is_some());
        assert!(forbidden("SAM75CB", 0x10).is_none());
        assert!(forbidden("GSM5C64", 0xE0).is_none());
        assert!(switched_off("SAM75CB", 0xFD));
        assert!(!switched_off("SAM75CB", 5));
        assert!(skip_in_scan("SAM75CB", 0xEE));

        // 0A resets a standard monitor; here it is eye saver, an ordinary setting.
        assert!(risk("GSM5C64", 0x0A).is_some());
        assert!(risk("SAM75CB", 0x0A).is_none());
        assert!(risk("SAM75CB", 0x04).is_some());
        assert!(risk("SAM75CB", 0x60).is_some());
    }
}
