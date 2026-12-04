# Nubless

Change your monitor's settings from the desktop, for when the buttons on the monitor are broken. Windows only.

## Why

I broke the nub: the little joystick on the back of my monitor that opens its menu. Without it I couldn't change anything on the monitor. No brightness, no picture mode, no input. The monitor still worked, but its settings were stuck where they were.

It turns out a monitor doesn't need its buttons to be told what to do. Most monitors also listen through the video cable, over a standard called DDC/CI, and Windows can talk to them that way. Other people have been here before: tools like Twinkle Tray and ControlMyMonitor use the same channel. I wanted one of my own, one that's safe for a monitor you can't rescue by hand. It asks the monitor what it did after every change, lets you take any change back, and refuses the few commands that could leave a screen dark with no buttons to bring it back.

So: Nubless, for monitors that have lost their nub.

## What's in it

It talks to the monitor through Windows' own `dxva2.dll`. There are two programs:

- **Nubless** (`nubless.exe`): a window. Your screens on the left, drawn where they stand on your desk; the picked screen's settings in the middle; and at the bottom the monitor's reply to your last change, in its own voice ("Done. My brightness is 40 now; it was 50."), with "take that back" and "as you were".
- **nubless-cli** (`nubless-cli.exe`): the same from the command line.

## The window

- Sliders change the monitor while you drag; letting go is the change that is logged and can be taken back.
- A change that could lock you out (input, power) makes the monitor ask first and say why.
- After every change Nubless asks the monitor what it has now. If the monitor took the change but kept its old value, it says so ("I read your letter, but my contrast stays at 70.") and the setting is marked "this monitor ignores it".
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

`bun run dev` alone opens the page in a browser with two sample monitors standing in for the real ones (`src/backend.js`).

## Tested on

- Samsung Odyssey G60SD over DisplayPort: brightness changes and reads back. Its own settings (mode, equalizer, eyesaver, colour tone) read values that fit the documented ranges; none of them has been written yet.
- LG FHD over HDMI: brightness and sharpness change; contrast is accepted but ignored by the monitor.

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
