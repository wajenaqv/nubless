// The two calls the window makes. In the app they go to Rust
// (src-tauri/src/lib.rs). Opened in a plain browser (bun run dev), a stand-in
// answers with sample monitors, so the page can be worked on without the app.
import { invoke } from "@tauri-apps/api/core";

const inApp = "__TAURI_INTERNALS__" in window;

/** Find the monitors and read their settings. */
export function screens() {
  return inApp ? invoke("screens") : standIn.screens();
}

/** Change one setting; resolves to { value, kept }: what the monitor reports now. */
export function change(number, name, value, confirmed) {
  return inApp ? invoke("change", { number, name, value, confirmed }) : standIn.change(number, name, value, confirmed);
}

const number = (name, title, group, value, max, hint = "") => ({ name, title, group, hint, value, max, choices: [], caution: null, unproven: false });
const choice = (name, title, group, value, names, extra = {}) => ({
  name, title, group, hint: "", value, max: 0,
  choices: names.map(([v, n]) => ({ value: v, name: n })), caution: null, unproven: false, ...extra,
});
const INPUT_CAUTION = "switching to an input with nothing plugged in can leave the screen black, and without the monitor's buttons there may be no way back";

const sample = [
  {
    number: 1, name: "Samsung Odyssey G60SD", id: "SAM75CB", x: 0, y: 0, width: 2560, height: 1440,
    controls: [
      number("brightness", "brightness", "picture", 50, 50),
      number("contrast", "contrast", "picture", 50, 50),
      number("sharpness", "sharpness", "picture", 10, 20),
      { ...number("equalizer", "black equalizer", "picture", 5, 10, "lifts the dark parts in games"), unproven: true },
      choice("mode", "mode", "picture mode", 0, [[0, "entertain"], [1, "graphic"], [2, "eco"], [3, "game"], [4, "rpg"], [5, "rts"], [6, "fps"], [7, "sports"], [8, "original"], [9, "custom"]], { unproven: true }),
      choice("colour", "tone", "colour", 1, [[0, "cool"], [1, "standard"], [2, "warm1"], [3, "warm2"], [4, "natural"]], { unproven: true }),
      number("red", "red", "colour", 50, 100),
      number("green", "green", "colour", 50, 100),
      number("blue", "blue", "colour", 50, 100),
      choice("eyesaver", "eye saver", "comfort", 0, [[0, "off"], [1, "low"], [2, "high"]], { unproven: true, hint: "less blue light" }),
      choice("input", "input", "input", 15, [[15, "dp"], [17, "hdmi1"], [18, "hdmi2"]], { caution: INPUT_CAUTION }),
    ],
  },
  {
    number: 2, name: "LG FHD", id: "GSM5C64", x: 2560, y: -487, width: 1080, height: 1920,
    controls: [
      number("brightness", "brightness", "picture", 100, 100),
      number("contrast", "contrast", "picture", 70, 100),
      number("sharpness", "sharpness", "picture", 50, 100),
      choice("colour", "temperature", "colour", 5, [[5, "6500k"], [6, "7500k"], [8, "9300k"], [11, "user1"]]),
      number("red", "red", "colour", 50, 100),
      number("green", "green", "colour", 50, 100),
      number("blue", "blue", "colour", 50, 100),
      number("volume", "volume", "sound", 50, 255),
      choice("mute", "mute", "sound", 2, [[1, "on"], [2, "off"]]),
      choice("input", "input", "input", 17, [[17, "hdmi1"], [1, "vga1"]], { caution: INPUT_CAUTION }),
    ],
  },
];

const wait = (ms) => new Promise((done) => setTimeout(done, ms));

const standIn = {
  async screens() {
    await wait(300);
    return structuredClone(sample);
  },
  async change(screenNumber, name, value, confirmed) {
    await wait(220);
    const control = sample.find((s) => s.number === screenNumber).controls.find((c) => c.name === name);
    if (control.caution && !confirmed) throw `Changing ${control.title} needs a yes first.`;
    // like the real LG in its current picture mode: it takes these changes and keeps the old values
    if (screenNumber === 2 && ["contrast", "colour", "red", "green", "blue"].includes(name)) return { value: control.value, kept: false };
    // like the real Samsung G60SD: its firmware ignores writes to its own (unlisted) codes
    if (screenNumber === 1 && ["equalizer", "mode", "colour", "eyesaver"].includes(name)) return { value: control.value, kept: false };
    control.value = value;
    return { value, kept: true };
  },
};
