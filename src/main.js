// Nubless's window: your screens on the left, the picked screen's settings in
// the middle, and at the bottom the monitor's reply to the last change, in its own voice, with undo.
import "./style.css";
import * as backend from "./backend.js";

let screens = [];        // as the backend gave them; each control also gets .ignored
let chosen = null;       // the picked screen's number
let asking = null;       // { name, value }: a cautioned change waiting for a yes
let busy = false;        // an undo or a re-read is running
const changes = [];      // { number, screen, name, title, from, to } since the app opened

const $ = (id) => document.getElementById(id);
const el = (tag, cls, text) => {
  const node = document.createElement(tag);
  if (cls) node.className = cls;
  if (text != null) node.textContent = text;
  return node;
};

// The command line's one-word names, as people would say them.
const NAMES = {
  dp: "displayport", dp1: "displayport 1", dp2: "displayport 2", srgb: "sRGB",
  user1: "my own 1", user2: "my own 2", user3: "my own 3", "hard-off": "off, fully",
};
const pretty = (name) => NAMES[name] ?? name.replace(/^([a-z]+)(\d+)$/, "$1 $2");

const isChoice = (control) => control.choices.length > 0;
/** A control's value in words: a choice's name, or the number. */
function show(control, value) {
  if (!isChoice(control)) return String(value);
  const found = control.choices.find((c) => c.value === value);
  return found ? pretty(found.name) : String(value);
}

const picked = () => screens.find((s) => s.number === chosen) ?? null;
function find(number, name) {
  const screen = screens.find((s) => s.number === number);
  const control = screen?.controls.find((c) => c.name === name);
  return control ? { screen, control } : null;
}

// A setting taken from someone else's notes counts as tried on this model
// once the monitor has kept a change to it; remembered between runs.
const provenKey = (screen, control) => `nubless:proven:${screen.id}:${control.name}`;
const proven = (screen, control) => !control.unproven || localStorage.getItem(provenKey(screen, control)) === "1";

// Such a setting that the monitor refused (its firmware ignores writes to
// codes it doesn't list; the Samsung G60SD's mode, tone, equalizer and eye
// saver on this owner's unit) is shown read-only from then on, remembered
// between runs, with "try again" to clear it.
const refusedKey = (screen, control) => `nubless:refused:${screen.id}:${control.name}`;
const refused = (screen, control) => control.unproven && localStorage.getItem(refusedKey(screen, control)) === "1";

/** Find the monitors and read everything (a second or two). */
async function read() {
  busy = true;
  $("status").textContent = "reading your monitors…";
  drawFooter();
  try {
    screens = await backend.screens();
  } catch (error) {
    screens = [];
    say(String(error), true);
  }
  busy = false;
  const answering = screens.filter((s) => s.controls.length > 0).length;
  $("status").textContent =
    screens.length === 0 ? "no monitor found"
    : answering === screens.length ? (answering > 1 ? `${answering} monitors are listening` : "one monitor is listening")
    : `${answering} of ${screens.length} monitors are listening`;
  if (!picked()) chosen = (screens.find((s) => s.controls.length > 0) ?? screens[0])?.number ?? null;
  asking = null;
  drawNav();
  drawMain();
  drawFooter();
}

function subtitle(screen) {
  const size = `${screen.width} × ${screen.height}`;
  const input = screen.controls.find((c) => c.name === "input");
  if (screen.controls.length === 0) return `${size} · doesn't answer`;
  return input ? `${size} · ${show(input, input.value)}` : size;
}

function drawNav() {
  const desk = $("desk");
  const list = $("list");
  desk.replaceChildren();
  list.replaceChildren();
  if (screens.length === 0) {
    desk.style.height = "0";
    return;
  }
  // the screens at their real places on the desktop, scaled to the column
  const left = Math.min(...screens.map((s) => s.x));
  const top = Math.min(...screens.map((s) => s.y));
  const right = Math.max(...screens.map((s) => s.x + s.width));
  const bottom = Math.max(...screens.map((s) => s.y + s.height));
  const scale = Math.min(276 / (right - left), 200 / (bottom - top));
  desk.style.height = (bottom - top) * scale + "px";

  for (const screen of screens) {
    const on = screen.number === chosen;
    const tile = el("button", "screen");
    tile.setAttribute("aria-pressed", on);
    tile.setAttribute("aria-label", screen.name);
    tile.style.cssText = `left:${(screen.x - left) * scale}px;top:${(screen.y - top) * scale}px;width:${screen.width * scale}px;height:${screen.height * scale}px`;
    const brightness = screen.controls.find((c) => c.name === "brightness");
    const lit = el("i", "lit");
    lit.style.opacity = brightness && brightness.max ? 0.04 + 0.2 * (brightness.value / brightness.max) : 0.04;
    tile.append(lit, el("span", "", String(screen.number)));
    tile.onclick = () => choose(screen.number);
    desk.append(tile);

    const row = el("button", "mon");
    row.setAttribute("aria-pressed", on);
    row.append(el("b", "", screen.name), el("small", "", subtitle(screen)));
    row.onclick = () => choose(screen.number);
    list.append(row);
  }
}

function choose(number) {
  chosen = number;
  asking = null;
  drawNav();
  drawMain();
}

function drawMain() {
  const main = $("main");
  const screen = picked();
  if (!screen) {
    main.replaceChildren(el("p", "empty", busy ? "" : "No monitor was found. Check the cable, then read again."));
    return;
  }
  main.replaceChildren(el("h1", "", screen.name), el("div", "sub", subtitle(screen)));
  if (screen.controls.length === 0) {
    main.append(el("p", "empty", "This screen doesn't answer over its cable, so there is no way to write to it. Laptop screens, some adapters and docks, and monitors with DDC/CI switched off behave like this."));
    return;
  }
  // one section per group, in the order the groups first appear
  const groups = new Map();
  for (const control of screen.controls) {
    if (!groups.has(control.group)) groups.set(control.group, []);
    groups.get(control.group).push(control);
  }
  for (const [title, controls] of groups) {
    const section = el("section");
    section.append(el("h2", "", title));
    for (const control of controls) {
      section.append(isChoice(control) ? choiceRow(screen, control) : rangeRow(screen, control));
      if (asking && asking.name === control.name) section.append(askBox(screen, control));
    }
    main.append(section);
  }
}

/** The name on the left, with what there is to say about it underneath. */
function labelFor(screen, control) {
  const label = el("label", "", control.title);
  const fill = () => {
    label.replaceChildren(control.title);
    if (control.hint) label.append(el("small", "", control.hint));
    if (refused(screen, control)) {
      label.append(el("small", "", "only the monitor's own menu can change this"));
      const again = el("button", "again", "try again");
      again.onclick = () => {
        localStorage.removeItem(refusedKey(screen, control));
        drawMain();
      };
      label.append(again);
    } else if (control.ignored) label.append(el("small", "caution", "locked by the monitor for now"));
    else if (!proven(screen, control)) label.append(el("small", "", "not tried on this monitor yet"));
  };
  fill();
  label.refresh = fill;
  return label;
}

function rangeRow(screen, control) {
  const row = el("div", "row");
  const label = labelFor(screen, control);
  const track = el("div", "track");
  const bar = el("span", "bar");
  bar.append(el("i"), el("b"));
  const input = el("input");
  input.type = "range";
  input.min = 0;
  input.max = control.max || 100;
  input.value = control.value;
  input.setAttribute("aria-label", control.title);
  input.disabled = refused(screen, control);
  if (input.disabled) row.classList.add("fixed");
  const out = el("output", "", control.value);

  const paint = (value) => {
    track.style.setProperty("--p", value / (control.max || 100));
    out.textContent = value;
  };
  paint(control.value);

  // While dragging, the monitor follows: one write at a time, and if more
  // values arrive meanwhile only the newest is sent next.
  let running = null;
  let waiting = null;
  const send = (value) => {
    waiting = value;
    running ??= (async () => {
      let last = null;
      while (waiting !== null) {
        const next = waiting;
        waiting = null;
        if (last && !last.error && last.wanted === next) continue;   // already sent
        try {
          last = { wanted: next, result: await backend.change(screen.number, control.name, next, false) };
        } catch (error) {
          last = { wanted: next, error: String(error) };
        }
      }
      running = null;
      return last;
    })();
    return running;
  };

  input.oninput = () => {
    paint(Number(input.value));
    send(Number(input.value));
  };
  // Letting go is the change that gets logged and can be undone.
  input.onchange = async () => {
    const from = control.value;
    const last = await send(Number(input.value));
    if (waiting !== null || running) return;       // a newer drag is already on its way
    if (last.error) say(last.error, true);
    else settle(screen, control, from, last.wanted, last.result, true);
    input.value = control.value;
    paint(control.value);
    label.refresh();
    drawNav();
    drawFooter();
  };

  track.append(bar, input);
  row.append(label, track, out);
  return row;
}

function choiceRow(screen, control) {
  const row = el("div", "row wide");
  const opts = el("div", "opts");
  const fixed = refused(screen, control);
  if (fixed) row.classList.add("fixed");
  for (const option of control.choices) {
    const b = el("button", "opt", pretty(option.name));
    b.setAttribute("aria-pressed", option.value === control.value);
    b.disabled = fixed;
    b.dataset.control = control.name;
    b.dataset.value = option.value;
    b.onclick = async () => {
      if (option.value === control.value) return;
      if (control.caution) {
        asking = { name: control.name, value: option.value };
        drawMain();
        return;
      }
      opts.classList.add("busy");
      await write(screen, control, option.value);
      redraw(control.name, option.value);
    };
    opts.append(b);
  }
  row.append(labelFor(screen, control), opts);
  return row;
}

/** Draw everything again and put the keyboard back on the button that was pressed. */
function redraw(name, value) {
  drawNav();
  drawMain();
  drawFooter();
  document.querySelector(`.opt[data-control="${name}"][data-value="${value}"]`)?.focus();
}

/** Ask before a change that could lock you out. */
function askBox(screen, control) {
  const box = el("div", "ask");
  const to = show(control, asking.value);
  const now = show(control, control.value);
  const why = control.caution.charAt(0).toUpperCase() + control.caution.slice(1);
  const question =
    control.name === "input" ? `Switch ${screen.name} to ${to}? If nothing is plugged into ${to}, the screen goes dark, and without the monitor's buttons there may be no way back.`
    : control.name === "power" ? `Switch ${screen.name} ${to}? You may need the monitor's own power button to turn it back on.`
    : `Change ${control.title} on ${screen.name} to ${to}? ${why}.`;
  box.append(question);
  const buttons = el("div");
  const switching = control.name === "input";
  const no = el("button", "btn", switching ? `stay on ${now}` : `keep ${now}`);
  const yes = el("button", "btn", switching ? "switch anyway" : "change anyway");
  no.onclick = () => {
    asking = null;
    drawMain();
  };
  yes.onclick = async () => {
    const value = asking.value;
    asking = null;
    yes.disabled = no.disabled = true;
    await write(screen, control, value, { confirmed: true });
    redraw(control.name, value);
    // After an input or power change the monitor may come and go: look again.
    setTimeout(read, 4000);
  };
  buttons.append(no, yes);
  box.append(buttons);
  return box;
}

/** Send one change and take in the answer. True when the monitor kept it. */
async function write(screen, control, value, { confirmed = false, log = true } = {}) {
  const from = control.value;
  try {
    const result = await backend.change(screen.number, control.name, value, confirmed);
    return settle(screen, control, from, value, result, log);
  } catch (error) {
    say(String(error), true);
    return false;
  }
}

function settle(screen, control, from, wanted, result, log) {
  control.value = result.value;
  control.ignored = !result.kept;
  const kept = show(control, result.value);
  if (!result.kept && control.unproven && !proven(screen, control)) {
    // A code from someone else's notes that this monitor has never taken:
    // its firmware ignores it. Show it read-only from now on.
    localStorage.setItem(refusedKey(screen, control), "1");
    say(`${screen.name} doesn't take changes to ${control.title} over the cable; it stays at ${kept}. Only its own menu can change it.`, true);
    drawMain();
    return false;
  }
  if (!result.kept) {
    // Monitors take the command and then keep their old value when something
    // in their own menu locks the setting: usually the picture mode (Reader,
    // Game, sRGB, HDR, energy saving), and red/green/blue only move with the
    // colour on a "my own" setting. Say so, instead of a bare refusal.
    say(`${screen.name} kept ${control.title} at ${kept}. Its own menu is locking it, usually its picture mode.`, true);
    return false;
  }
  if (control.unproven) localStorage.setItem(provenKey(screen, control), "1");
  if (wanted === from) return true;
  if (log) changes.push({ number: screen.number, screen: screen.name, name: control.name, title: control.title, from, to: wanted });
  if (log) say(`${cap(control.title)}: ${show(control, from)} → ${show(control, wanted)}`, false, screen.name);
  return true;
}

const cap = (text) => text.charAt(0).toUpperCase() + text.slice(1);

/** Put a line in the bottom bar; `wrong` colours it as a problem. `who`, when
    given, names the monitor after it. */
function say(text, wrong = false, who = "") {
  const what = $("what");
  what.replaceChildren(text);
  if (who) what.append(el("cite", "", who));
  what.className = "what " + (wrong ? "wrong" : "said");
}

function drawFooter() {
  $("undo").disabled = busy || changes.length === 0;
  $("back").disabled = busy || changes.length === 0;
  $("reread").disabled = busy;
  const what = $("what");
  if (!what.textContent) {
    what.className = "what";
    what.textContent = "Nothing changed yet. Your monitors are as you found them.";
  }
}

$("undo").onclick = async () => {
  const last = changes.pop();
  const found = last && find(last.number, last.name);
  if (!found) return drawFooter();
  busy = true;
  drawFooter();
  const ok = await write(found.screen, found.control, last.from, { confirmed: true, log: false });
  busy = false;
  if (ok) say(`${cap(last.title)} back to ${show(found.control, last.from)}`, false, last.screen);
  else changes.push(last);
  chosen = last.number;
  redraw(last.name, last.from);
};

$("back").onclick = async () => {
  // each changed setting goes back to what it was before its first change
  const first = new Map();
  for (const c of changes) {
    const key = `${c.number}/${c.name}`;
    if (!first.has(key)) first.set(key, c);
  }
  busy = true;
  drawFooter();
  let failed = 0;
  const who = new Set([...first.values()].map((c) => c.screen));
  for (const c of first.values()) {
    const found = find(c.number, c.name);
    if (!found || found.control.value === c.from) continue;
    if (!(await write(found.screen, found.control, c.from, { confirmed: true, log: false }))) failed++;
  }
  busy = false;
  if (failed === 0) {
    changes.length = 0;
    say("Everything is back as you found it.", false, who.size === 1 ? [...who][0] : "");
  } else {
    say(`${failed} setting${failed > 1 ? "s" : ""} could not be put back.`, true);
  }
  drawNav();
  drawMain();
  drawFooter();
};

$("reread").onclick = () => {
  if (!busy) read();
};

read();
