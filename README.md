# Nubless

Change your monitor's settings from the desktop, for when the buttons on the monitor are broken. Windows only.

## Why

I broke the nub: the little joystick on the back of my monitor that opens its menu. Without it I couldn't change anything on the monitor. No brightness, no picture mode, no input. The monitor still worked, but its settings were stuck where they were.

It turns out a monitor doesn't need its buttons to be told what to do. Most monitors also listen through the video cable, over a standard called DDC/CI, and Windows can talk to them that way. Other people have been here before: tools like Twinkle Tray and ControlMyMonitor use the same channel. I wanted one of my own, one that's safe for a monitor you can't rescue by hand. It asks the monitor what it did after every change, lets you take any change back, and refuses the few commands that could leave a screen dark with no buttons to bring it back.

So: Nubless, for monitors that have lost their nub.

## Install

Windows 10 or 11 only.

1. Download `Nubless_<version>_x64-setup.exe` from the [latest release](https://github.com/wajenaqv/nubless/releases/latest).
2. Run it. It installs for your user only, with no admin rights needed, and adds Nubless to the Start menu.

The installer isn't code-signed, so Windows SmartScreen will say "Windows protected your PC". Click **More info**, then **Run anyway**. To remove Nubless, uninstall it from Windows' Installed apps like any other.

Your monitor needs DDC/CI switched on, which it is on most monitors by default. Laptop screens, and some docks and adapters, don't pass it through.

## What's in it

It talks to the monitor through Windows' own `dxva2.dll`. There are two programs:

- **Nubless** (`nubless.exe`): a window. Your screens on the left, drawn where they stand on your desk; the picked screen's settings in the middle; and at the bottom what your last change did ("Brightness: 50 → 40"), with "take that back" and "as you were".
- **nubless-cli** (`nubless-cli.exe`): the same from the command line.

## The window

- Sliders change the monitor while you drag; letting go is the change that is logged and can be taken back.
- A change that could lock you out (input, power) makes the monitor ask first and say why.
- After every change Nubless asks the monitor what it has now. If the monitor took the change but kept its old value, Nubless says so ("LG FHD kept contrast at 70. Its own menu is locking it, usually its picture mode.") and marks the setting "locked by the monitor for now".
- A setting from someone else's notes (see the Samsung below) that the monitor refuses is shown read-only from then on, marked "only the monitor's own menu can change this", with "try again" to clear that.

### When a monitor won't change a setting

Monitors lock some settings while a picture mode is on. The LG FHD here takes brightness, sharpness and volume, but holds contrast, colour temperature and red/green/blue at their values, and it doesn't offer its picture mode over the cable, so Nubless can't unlock them. Set the monitor's picture mode to Custom (or User) in its own menu, or with the maker's app (LG's OnScreen Control, Samsung's Display Manager), and the locked settings will move.
- "not tried on this monitor yet" marks a setting whose code comes from someone else's notes; the mark goes once the monitor has kept a change to it.
- "read again" finds the monitors and reads everything afresh.

The look is a settings sheet on dark green "ledger" paper, picked from the mocks in `docs/ideas/` (`bun tools/serve.js`, then http://localhost:5330/docs/ideas/dear-monitor-mockup.html). Colours are in the `:root` block of `src/style.css` only.

## The command line

```
nubless-cli                                 every monitor and its settings
nubless-cli <monitor>                       one monitor's settings
nubless-cli <monitor> <setting>             read a setting
nubless-cli <monitor> <setting> <value>     change it: 40, +5, -5 or a name (6500k, off)

nubless-cli <monitor> caps                  what the monitor says it supports
nubless-cli <monitor> scan                  every code that answers, listed or not
nubless-cli <monitor> raw <code>            read a code by its hex number (DC)
nubless-cli <monitor> raw <code> <value>    write one
```

`<monitor>` is its number or part of its name: `1`, `samsung`, `lg`.

Settings differ by monitor; `nubless-cli <monitor>` lists the ones it has. A standard monitor gets brightness, contrast, sharpness, colour, red, green, blue, volume, mute, input, power.

Changes that could lock you out need `--yes`: input (a black screen if nothing is plugged into that input), power (may need the monitor's own button to come back), the reset codes, and any code the monitor doesn't list.

## Before you switch inputs

Switching a monitor to an input with nothing plugged in leaves it black, and the command to switch back has to travel down a cable that's plugged into that monitor. With no nub, that black screen can be permanent. Only switch to an input that has a working source on it, ideally a second cable from the same PC, so you can switch back from there.

## Samsung Odyssey OLED G6 (G60SD)

Samsung gives some standard codes its own values and keeps its game settings on codes it doesn't list. For this model (`SAM75CB`) Nubless uses the codes and values from the [odyssey-ctl](https://github.com/deddroid/odyssey-ctl) project's protocol notes, which were checked on the same monitor:

- `colour` (tone): cool, standard, warm1, warm2, natural
- `mode`: entertain, graphic, eco, game, rpg, rts, fps, sports, original, custom
- `equalizer` (black equalizer): 0 to 10
- `eyesaver`: off, low, high

Rules taken from the same notes: codes E0 and EB are never written (not even with `--yes`), a setting that reads FD is switched off by the current mode and is left alone, and a scan skips EE and EF. Never try unlisted codes on this monitor by guessing.

Adaptive sync, the lighting and the aim point are behind a profile switch (EB) that Nubless does not send, so they are out of reach for now.

## Build and run

```
bun install
bun run tauri dev                         the window, reloading as you edit (Vite on localhost:5340)
bun run tauri build --no-bundle           target/release/nubless.exe
cargo build --release -p nubless-cli      target/release/nubless-cli.exe
cargo test -p nubless-core
```

The icon is drawn in `assets/icon.svg`. After changing it: `bun run tauri icon assets/icon.svg`, delete `src-tauri/icons/android` and `ios`, then `bun scripts/icon-ico.js` (Windows wants bitmaps up to 128 px in `icon.ico`, which `tauri icon` doesn't make), and `cargo clean -p nubless --release` so the next build embeds it.

`bun run dev` alone opens the page in a browser with two sample monitors standing in for the real ones (`src/backend.js`).

## Tested on

- Samsung Odyssey G60SD over DisplayPort: brightness, contrast, sharpness and red/green/blue change. Its own settings (mode, equalizer, eye saver, colour tone) read correctly, but this unit's firmware refuses writes to them: it keeps the old value. odyssey-ctl's notes say some firmware versions ignore writes to codes the monitor doesn't list and others accept them; this one ignores them.
- LG FHD over HDMI: brightness, sharpness and volume change; contrast, colour temperature and red/green/blue are locked by its current picture mode.

## Layout

```
core/        finding monitors, reading and writing codes, the rules (no dependencies)
  src/ddc.rs       the Windows calls
  src/settings.rs  names for the codes, per model; the capabilities reader
  src/lib.rs       what must never be written; write and read back
cli/         nubless-cli.exe
src-tauri/   nubless.exe: the two commands the window calls (screens, change)
src/         the window: main.js, backend.js (app or stand-in), style.css
docs/ideas/  the mocks the look and name were picked from
tools/       serve.js for the mocks
```

## Licence

MIT.
