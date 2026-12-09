// Homestead UI thread: loading screen, title, pause menu + settings, checkpoints, input bus, diegetic HUD, phone, audio.
// The game itself (wasm + WebGPU) runs in worker.ts on an OffscreenCanvas.
import { CURRENT, gz, listCheckpoints, readFile, removeFile, unpack, writeFile } from "./save";
import { makePhone } from "./phone";
import { makePanels } from "./panels";
import { makeAudio } from "./audio";

const $ = <T extends HTMLElement = HTMLElement>(id: string) => document.getElementById(id) as T;
const canvas = $<HTMLCanvasElement>("c");
const show = (id: string | null) => document.querySelectorAll<HTMLElement>(".screen").forEach((s) => (s.hidden = s.id !== id));
const esc = (s: string) => String(s).replace(/[&<>"]/g, (c) => `&#${c.charCodeAt(0)};`);

// ---------- settings (localStorage) ----------
const settings = { fov: 75, sens: 0.0025, invert: false, toggleUse: false, quality: 1, volume: 0.6, vfx: 1, vamb: 0.7, vmus: 0.6, turn: 2.2, subtitles: true, shake: true, bob: true, cb: false, dynres: false, cap: 60, keys: {} as Record<string, string>, ...JSON.parse(localStorage.getItem("hs-settings") || "{}") };
const saveSettings = () => localStorage.setItem("hs-settings", JSON.stringify(settings));

// ---------- worker + input bus ----------
// bus (Int32): 0 look x µrad (+=), 1 look y µrad (+=), 2 adjust (+=), 3 fwd ×1000, 4 strafe ×1000,
// 5 held flags (1 use, 2 inspect, 4 sprint, 8 crouch), 6 edge flags (|=: 1 skip, 2 interact, 4 attachment, 8 chemical, 16 unit), 7 tool+1
const shared = self.crossOriginIsolated && !location.search.includes("st");
const bus = new Int32Array(shared ? new SharedArrayBuffer(32) : new ArrayBuffer(32));
const worker = new Worker(new URL("./worker.js", import.meta.url), { type: "module" });
let rpcId = 0;
const pending = new Map<number, (v: any) => void>();
const call = (fn: string, ...args: any[]) => new Promise<any>((r) => (pending.set(++rpcId, r), worker.postMessage({ t: "call", id: rpcId, fn, args })));
const busAdd = (i: number, v: number) => Atomics.add(bus, i, Math.round(v));
const busOr = (i: number, v: number) => Atomics.or(bus, i, v);

let hud: any = {};
let playing = false, paused = false, phoneOpen = false, revealOpen = false, booted = false, modalOpen = false, camOn = false;
let pendingSetup: { dog: string; breed: number; preset: number } | null = null;
let cpuMs = 0, frameMs = 16, engine = "";
let dtLog: number[] = [];
let photoWaiter: ((url: string) => void) | null = null;
worker.onmessage = ({ data: m }) => {
  switch (m.t) {
    case "progress":
      $<HTMLProgressElement>("loadbar").value = m.p;
      $("loadmsg").textContent = m.msg;
      break;
    case "booted":
      booted = true;
      engine = m.mt ? "threaded" : "single-threaded";
      titleScreen();
      break;
    case "ready":
      hud = m.hud;
      enterGame();
      break;
    case "hud":
      hud = m.hud;
      cpuMs = cpuMs * 0.9 + m.cpu * 0.1;
      frameMs = frameMs * 0.9 + m.dt * 1000 * 0.1;
      dtLog = dtLog.concat(m.dts).slice(-300);
      drawHud();
      break;
    case "ret":
      pending.get(m.id)?.(m.v);
      pending.delete(m.id);
      break;
    case "saved":
      if (m.name !== CURRENT) toast("Checkpoint saved.");
      break;
    case "photo":
      if (photoWaiter) {
        const fr = new FileReader();
        const r = photoWaiter;
        fr.onload = () => r(fr.result as string);
        fr.readAsDataURL(m.blob);
        photoWaiter = null;
      } else {
        // photos go to the phone's Photos app (OPFS); download from there
        m.blob.arrayBuffer().then((b: ArrayBuffer) => writeFile(`photo-${Date.now()}.png`, new Uint8Array(b))).then(() => (toast("📷 Saved to Photos"), phone.savedPhoto()));
      }
      break;
    case "error":
      console.error("game worker:", m.msg);
      if (m.id) pending.get(m.id)?.(null), pending.delete(m.id);
      if (!playing) {
        show("loading");
        $("loadmsg").textContent = `Something went wrong: ${m.msg}`;
      }
      break;
  }
};
function canvasSize() {
  const dpr = Math.min(devicePixelRatio || 1, 1.5);
  return [Math.floor(innerWidth * dpr), Math.floor(innerHeight * dpr)];
}
addEventListener("resize", () => {
  const [w, h] = canvasSize();
  worker.postMessage({ t: "resize", w, h });
});

// ---------- title, new game, checkpoints ----------
async function titleScreen() {
  playing = false;
  $("hud").hidden = true;
  const f = await readFile(CURRENT);
  let info = "";
  if (f) {
    try {
      const h = unpack(f).header;
      info = `${esc(h.date)} · ${esc(h.place)} · ${h.mode === 0 ? "Realistic" : "Set"} mode`;
    } catch {
      info = "Unreadable save";
    }
  }
  $("continue").hidden = !f;
  $("continueinfo").innerHTML = info;
  $("exportcur").hidden = !f;
  show("menu");
  (f ? $("continue") : $("newgamebtn")).focus();
}
$("continue").onclick = async () => {
  const f = await readFile(CURRENT);
  if (f) loadSave(f);
};
$("newgamebtn").onclick = async () => {
  if ((await readFile(CURRENT)) && !confirm("Start over? This replaces your homestead and deletes its checkpoints.")) return;
  show("newgame");
};
$("cpbtn").onclick = () => checkpointsScreen("menu");
$("exportcur").onclick = async () => {
  const f = await readFile(CURRENT);
  if (f) download(URL.createObjectURL(new Blob([f as BlobPart])), "homestead.homestead");
};
$("importbtn").onclick = () => {
  const i = document.createElement("input");
  i.type = "file";
  i.accept = ".homestead";
  i.onchange = async () => {
    const f = new Uint8Array(await i.files![0].arrayBuffer());
    try {
      unpack(f);
    } catch {
      return alert("That file is not a Homestead save.");
    }
    if ((await readFile(CURRENT)) && !confirm("Replace your current homestead with the imported one?")) return;
    await writeFile(CURRENT, f);
    titleScreen();
  };
  i.click();
};
let cpBack = "menu";
async function checkpointsScreen(back: string) {
  cpBack = back;
  const box = $("cplist");
  box.innerHTML = "<p class='muted'>Loading…</p>";
  show("checkpoints");
  const cps = await listCheckpoints();
  box.innerHTML = cps.length ? "" : "<p class='muted'>No checkpoints yet. Pause the game (Esc) and choose “Save checkpoint”.</p>";
  for (const c of cps) {
    const row = document.createElement("div");
    row.className = "slot";
    const when = c.header.saved ? new Date(c.header.saved).toLocaleString() : "";
    row.innerHTML = `<span><b>${esc(c.header.label || c.header.date)}</b><br><span class="muted">${esc(c.header.date)} · saved ${esc(when)}</span></span><span></span>`;
    const btns = row.lastElementChild!;
    const add = (label: string, fn: () => void) => {
      const b = document.createElement("button");
      b.textContent = label;
      b.onclick = fn;
      btns.append(b, " ");
    };
    add("Load", async () => {
      if (playing && !confirm("Load this checkpoint? Progress since your last checkpoint is lost.")) return;
      const f = await readFile(c.name);
      if (f) loadSave(f, false);
    });
    add("Delete", async () => {
      if (confirm("Delete this checkpoint?")) await removeFile(c.name), checkpointsScreen(back);
    });
    box.append(row);
  }
}
$("cpback").onclick = () => (cpBack === "pause" ? openPause("Checkpoints") : titleScreen());

const form = $<HTMLFormElement>("ngform");
let geo: { lat: number; lon: number } | null = null;
form.addEventListener("change", () => {
  const set = (form.elements.namedItem("mode") as RadioNodeList).value === "1";
  $("realopts").hidden = set;
  $("setopts").hidden = !set;
});
$<HTMLInputElement>("date").valueAsDate = new Date();
$("ngback").onclick = () => titleScreen();
$("geo").onclick = () =>
  navigator.geolocation.getCurrentPosition(
    (p) => {
      geo = { lat: p.coords.latitude, lon: p.coords.longitude };
      $<HTMLInputElement>("city").value = `${geo.lat.toFixed(2)}, ${geo.lon.toFixed(2)}`;
    },
    () => ($("ngerr").textContent = "Location permission denied; type a city instead."),
  );
const localMinutes = (ms: number) => (ms - new Date(ms).getTimezoneOffset() * 60000) / 60000;
form.onsubmit = async (e) => {
  e.preventDefault();
  $("ngerr").textContent = "";
  const mode = +(form.elements.namedItem("mode") as RadioNodeList).value;
  const seed = Math.floor(Math.random() * 2 ** 52);
  let opts: Record<string, unknown>;
  if (mode === 0) {
    const city = $<HTMLInputElement>("city").value.trim();
    let loc = geo;
    let name = city;
    if (!loc) {
      if (!city) return void ($("ngerr").textContent = "Type a city or use your location.");
      try {
        const r = await (await fetch(`https://geocoding-api.open-meteo.com/v1/search?count=1&name=${encodeURIComponent(city)}`)).json();
        if (!r.results?.length) return void ($("ngerr").textContent = "City not found.");
        loc = { lat: r.results[0].latitude, lon: r.results[0].longitude };
        name = r.results[0].name;
      } catch {
        return void ($("ngerr").textContent = "Could not reach the weather service. Try Set mode offline.");
      }
    }
    opts = { seed, mode, preset: Math.abs(loc.lat) < 30 ? 4 : 0, lat: loc.lat, lon: loc.lon, city: name, start_min: localMinutes(Date.now()) };
  } else {
    const d = $<HTMLInputElement>("date").valueAsDate || new Date();
    opts = { seed, mode, preset: +$<HTMLSelectElement>("preset").value, lat: null, lon: null, city: "", start_min: d.getTime() / 60000 };
  }
  pendingSetup = { dog: $<HTMLInputElement>("dogname").value || "Biscuit", breed: +$<HTMLSelectElement>("breed").value, preset: +$<HTMLSelectElement>("difficulty").value };
  for (const c of await listCheckpoints()) await removeFile(c.name); // one game: a new homestead starts a fresh checkpoint history
  startGame(null, JSON.stringify(opts), 0);
};

async function loadSave(f: Uint8Array, catchUp = true) {
  try {
    const { header, body } = unpack(f);
    const raw = await gz(body, "d");
    // offline catch-up: real time since the save (the sim ignores it in Set mode unless "keep running" is on)
    startGame(raw, "", catchUp && header.saved > 0 ? Date.now() - header.saved : 0);
  } catch (e) {
    alert(`Could not load the save: ${e}`);
  }
}
function startGame(save: Uint8Array | null, opts: string, elapsed: number) {
  playing = false;
  paused = false;
  $("pause").hidden = true;
  $("hud").hidden = true;
  $<HTMLProgressElement>("loadbar").value = 0.25;
  $("loadmsg").textContent = "Preparing the lot";
  $("loadtip").textContent = TIPS[Math.floor(Math.random() * TIPS.length)];
  show("loading");
  worker.postMessage({ t: "start", save, opts, elapsed, settings });
}
function enterGame() {
  if (pendingSetup) {
    const s = pendingSetup;
    pendingSetup = null;
    call("adopt_dog", s.dog, s.breed);
    call("set_rules", s.preset, true, true, true, true, false);
  }
  show(null);
  $("hud").hidden = false;
  playing = true;
  lock();
}
const TIPS = [
  "Click the game view to capture the mouse, then move the mouse to look around. Esc pauses.",
  "No mouse capture? Drag with the mouse, or turn with the arrow keys.",
  "The washer's 0° tip strips paint as easily as moss. Start wide, test in a corner.",
  "Hold F with the washer out to see a heat map of missed spots.",
  "Mow no more than a third of the blade at a time, or you scalp the lawn.",
  "Grit the path before a freeze; shovelling packed ice is miserable.",
  "Your phone (P) keeps the agenda, forecast, mail and the memory board.",
];

// ---------- pointer lock, pause ----------
let unlockingOnPurpose = false, lockFailed = false;
function lock() {
  if (!playing || paused || phoneOpen || revealOpen) return;
  const p = canvas.requestPointerLock({ unadjustedMovement: true } as any) as any;
  p?.catch?.(() => (canvas.requestPointerLock() as any)?.catch?.(() => ((lockFailed = true), updateLookHint())));
}
function unlock() {
  if (document.pointerLockElement) {
    unlockingOnPurpose = true;
    document.exitPointerLock();
  }
}
document.addEventListener("pointerlockchange", () => {
  const locked = document.pointerLockElement === canvas;
  if (locked) lockFailed = false;
  if (!locked && playing && !paused && !phoneOpen && !revealOpen && !unlockingOnPurpose) openPause(); // Esc released the mouse
  unlockingOnPurpose = false;
  updateLookHint();
});
document.addEventListener("pointerlockerror", () => ((lockFailed = true), updateLookHint()));
function updateLookHint() {
  const locked = document.pointerLockElement === canvas;
  $("lookhint").hidden = !playing || paused || phoneOpen || revealOpen || locked;
  $("lookhint").textContent = lockFailed ? "Drag with the mouse (or use the arrow keys) to look around · Esc pauses" : "Click to look around · then move the mouse to turn · Esc pauses";
}
canvas.addEventListener("click", () => lock());

const PAUSE_TABS = ["Resume", "Settings", "Weather", "Checkpoints", "Controls", "Quit to title"] as const;
type PauseTab = (typeof PAUSE_TABS)[number];
function openPause(tab: PauseTab = "Settings") {
  if (!playing) return;
  if (phoneOpen) togglePhone();
  paused = true;
  worker.postMessage({ t: "pause", on: true });
  unlock();
  show(null);
  $("pause").hidden = false;
  pauseTab(tab);
  updateLookHint();
}
function resume() {
  paused = false;
  $("pause").hidden = true;
  worker.postMessage({ t: "pause", on: false });
  lock();
  updateLookHint();
}
async function pauseTab(tab: PauseTab) {
  if (tab === "Resume") return resume();
  if (tab === "Quit to title") {
    worker.postMessage({ t: "save" });
    $("pause").hidden = true;
    paused = false;
    return titleScreen();
  }
  if (tab === "Checkpoints") {
    $("pause").hidden = true;
    return checkpointsScreen("pause");
  }
  $("pausetabs").innerHTML = "";
  for (const name of PAUSE_TABS) {
    const b = document.createElement("button");
    b.textContent = name;
    b.setAttribute("aria-selected", String(name === tab));
    b.onclick = () => pauseTab(name);
    $("pausetabs").append(b);
  }
  const el = $("pausebody");
  if (tab === "Settings") {
    const p = JSON.parse(await call("phone"));
    const r = p.rules;
    const ACTIONS: [string, string][] = [["KeyW", "Forward"], ["KeyS", "Back"], ["KeyA", "Left"], ["KeyD", "Right"], ["KeyE", "Interact"], ["KeyF", "Inspect"], ["KeyP", "Phone"], ["KeyQ", "Watch"], ["KeyR", "Attachment / swap mower"], ["KeyG", "Chemical / grass bag"], ["KeyV", "Washer unit"], ["KeyK", "Camera"], ["ShiftLeft", "Sprint"], ["ControlLeft", "Crouch"], ["KeyB", "Throw the dog's ball"]];
    el.innerHTML = `<h2>Settings</h2>
      <h3>Gameplay</h3>
      <label>Difficulty <select id="s-pre"><option value="0">Zen — no money or fines, decay at half speed</option><option value="1">Homeowner — budget, reminders then fines</option><option value="2">Hardcore — tight budget, strict</option></select></label>
      <label><input type="checkbox" id="s-money" ${r.money ? "checked" : ""}> Money</label> <label><input type="checkbox" id="s-appeal" ${r.appeal ? "checked" : ""}> Curb appeal</label>
      <label><input type="checkbox" id="s-neglect" ${r.neglect ? "checked" : ""}> Neglect</label> <label><input type="checkbox" id="s-fines" ${r.fines ? "checked" : ""}> Fines and letters</label>
      <label><input type="checkbox" id="s-ret" ${r.auto_return ? "checked" : ""}> Auto-return tools</label>
      ${p.mode === 1 ? `<label>Clock speed <input id="s-clock" type="range" min="1" max="60" step="0.5" value="${p.clock}"> <span id="s-clockv">${p.clock}×</span></label>
      <label><input id="s-keep" type="checkbox" ${p.keep_running ? "checked" : ""}> Keep time running while the game is closed</label>` : `<p class="muted">Realistic mode: the clock runs at 1.5× and keeps running while paused or closed.</p>`}
      <h3>Graphics</h3>
      <label>Tier <select id="s-q"><option value="0">Low (iGPU floor)</option><option value="1">Medium (iGPU default)</option><option value="2">High (mid-range GPU)</option><option value="3">Ultra (high-end GPU)</option></select></label>
      <label><input id="s-dyn" type="checkbox" ${settings.dynres ? "checked" : ""}> Dynamic resolution (holds the frame rate by stepping the tier down and back up)</label>
      <label>Frame cap <select id="s-cap"><option value="30">30</option><option value="60">60</option><option value="0">Uncapped (display rate)</option></select></label>
      <label>Field of view <input id="s-fov" type="range" min="70" max="110" value="${settings.fov}"> <span id="s-fovv">${settings.fov}°</span></label>
      <h3>Controls and accessibility</h3>
      <label>Mouse sensitivity <input id="s-sens" type="range" min="0.0005" max="0.006" step="0.0005" value="${settings.sens}"></label>
      <label>Arrow-key turn speed <input id="s-turn" type="range" min="0.5" max="5" step="0.1" value="${settings.turn}"></label>
      <label><input id="s-inv" type="checkbox" ${settings.invert ? "checked" : ""}> Invert look</label>
      <label><input id="s-tog" type="checkbox" ${settings.toggleUse ? "checked" : ""}> Toggle instead of hold to use tools</label>
      <label><input id="s-bob" type="checkbox" ${settings.bob ? "checked" : ""}> Head bob</label> <label><input id="s-shake" type="checkbox" ${settings.shake ? "checked" : ""}> Camera shake</label>
      <label><input id="s-subs" type="checkbox" ${settings.subtitles ? "checked" : ""}> Subtitles for meaningful sounds</label>
      <label><input id="s-cb" type="checkbox" ${settings.cb ? "checked" : ""}> Colour-blind-safe overlays (blue–orange)</label>
      <details><summary>Rebind keys</summary><table class="keys">${ACTIONS.map(([c, n]) => `<tr><td>${n}</td><td><button data-bind="${c}">${(settings.keys[c] || c).replace(/^Key|^Digit/, "")}</button></td></tr>`).join("")}</table><button id="s-keyreset">Reset to defaults</button></details>
      <h3>Audio</h3>
      <label>Master <input id="s-vol" type="range" min="0" max="1" step="0.05" value="${settings.volume}"></label>
      <label>Effects <input id="s-vfx" type="range" min="0" max="1" step="0.05" value="${settings.vfx}"></label>
      <label>Ambience <input id="s-vamb" type="range" min="0" max="1" step="0.05" value="${settings.vamb}"></label>
      <label>Music and radio <input id="s-vmus" type="range" min="0" max="1" step="0.05" value="${settings.vmus}"></label>
      <p class="muted">Weather data by Open-Meteo.com (CC BY 4.0).</p>`;
    $<HTMLSelectElement>("s-pre").value = String(r.preset);
    $<HTMLSelectElement>("s-q").value = String(settings.quality);
    $<HTMLSelectElement>("s-cap").value = String(settings.cap);
    const rules = (preset: number) => call("set_rules", preset, $<HTMLInputElement>("s-money").checked, $<HTMLInputElement>("s-appeal").checked, $<HTMLInputElement>("s-neglect").checked, $<HTMLInputElement>("s-fines").checked, $<HTMLInputElement>("s-ret").checked);
    $("s-pre").onchange = async (e) => (await rules(+(e.target as HTMLSelectElement).value), pauseTab("Settings"));
    for (const id of ["s-money", "s-appeal", "s-neglect", "s-fines", "s-ret"]) $(id).onchange = () => rules(-1);
    $("s-q").onchange = (e) => call("set_quality", (settings.quality = +(e.target as HTMLSelectElement).value));
    $("s-dyn").onchange = (e) => worker.postMessage({ t: "perf", dynres: (settings.dynres = (e.target as HTMLInputElement).checked), cap: settings.cap, quality: settings.quality });
    $("s-cap").onchange = (e) => worker.postMessage({ t: "perf", dynres: settings.dynres, cap: (settings.cap = +(e.target as HTMLSelectElement).value), quality: settings.quality });
    $("s-fov").oninput = (e) => (call("set_fov", (settings.fov = +(e.target as HTMLInputElement).value)), ($("s-fovv").textContent = `${settings.fov}°`));
    $("s-sens").oninput = (e) => (settings.sens = +(e.target as HTMLInputElement).value);
    $("s-turn").oninput = (e) => (settings.turn = +(e.target as HTMLInputElement).value);
    $("s-inv").onchange = (e) => (settings.invert = (e.target as HTMLInputElement).checked);
    $("s-tog").onchange = (e) => (settings.toggleUse = (e.target as HTMLInputElement).checked);
    $("s-bob").onchange = (e) => call("set_access", (settings.bob = (e.target as HTMLInputElement).checked), settings.cb);
    $("s-cb").onchange = (e) => call("set_access", settings.bob, (settings.cb = (e.target as HTMLInputElement).checked));
    $("s-shake").onchange = (e) => (settings.shake = (e.target as HTMLInputElement).checked);
    $("s-subs").onchange = (e) => (settings.subtitles = (e.target as HTMLInputElement).checked);
    for (const [id, k] of [["s-vol", "volume"], ["s-vfx", "vfx"], ["s-vamb", "vamb"], ["s-vmus", "vmus"]] as const) $(id).oninput = (e) => ((settings as any)[k] = +(e.target as HTMLInputElement).value);
    el.querySelectorAll<HTMLElement>("[data-bind]").forEach((b) => (b.onclick = () => {
      b.textContent = "press a key…";
      const h = (ev: KeyboardEvent) => {
        ev.preventDefault();
        ev.stopPropagation();
        if (ev.code !== "Escape") settings.keys[b.dataset.bind!] = ev.code;
        saveSettings();
        removeEventListener("keydown", h, true);
        pauseTab("Settings");
      };
      addEventListener("keydown", h, true);
    }));
    $("s-keyreset").onclick = () => ((settings.keys = {}), saveSettings(), pauseTab("Settings"));
    el.oninput = el.onchange = saveSettings;
    if (p.mode === 1) {
      const apply = () => {
        const v = +$<HTMLInputElement>("s-clock").value;
        $("s-clockv").textContent = `${v}×`;
        call("set_clock", v, $<HTMLInputElement>("s-keep").checked);
      };
      $("s-clock").oninput = apply;
      $("s-keep").onchange = apply;
    }
  } else if (tab === "Weather") {
    weatherTab(el);
  } else if (tab === "Controls") {
    el.innerHTML = `<h2>Controls</h2><table class="keys">
      <tr><td>Look around</td><td><b>Click the game view</b> to capture the mouse, then move the mouse. No capture? Drag with the mouse, or use <b>← → ↑ ↓</b></td></tr>
      <tr><td>Move</td><td>W A S D · Shift sprint · Ctrl or C crouch</td></tr>
      <tr><td>Use tool</td><td>Left mouse (or Space)</td></tr>
      <tr><td>Adjust (nozzle, deck height…)</td><td>Mouse wheel / right mouse</td></tr>
      <tr><td>Tools</td><td>Hold Tab for the tool wheel (move the mouse, release) · 1–9, 0 · H hands</td></tr>
      <tr><td>Mower</td><td>Wheel: deck height notch · R: swap mower (at the garage or shed) · G: grass bag / mulching</td></tr>
      <tr><td>Soil kit, spreader, aerator, seeds, saw…</td><td>Wheel cycles the mode (probe, meter, test strip…; fertiliser, seed, lime…)</td></tr>
      <tr><td>Spade</td><td>Hold use to dig; wheel switches to backfill; E lifts out what you uncover</td></tr>
      <tr><td>Camera (K or phone)</td><td>Wheel zoom · F focus · [ ] aperture · − = exposure · click/Space shoot · Esc back</td></tr>
      <tr><td>Dog</td><td>B throws the ball</td></tr>
      <tr><td>Washer</td><td>R attachment (wand / surface cleaner / lance) · G chemical · V swap washer unit</td></tr>
      <tr><td>Inspect</td><td>F (with the washer: missed-spot heat map)</td></tr>
      <tr><td>Interact</td><td>E (refuel, pick up debris, mail, empty the leaf bag…)</td></tr>
      <tr><td>Watch / phone</td><td>Q hold · P phone</td></tr>
      <tr><td>Photo</td><td>K</td></tr>
      <tr><td>Pause</td><td>Esc</td></tr>
      <tr><td>Gamepad</td><td>Sticks move/look · RT use · LB tools · RB/LT adjust · Y inspect · View phone · Start pause</td></tr></table>`;
  }
}
async function weatherTab(el: HTMLElement) {
  const p = JSON.parse(await call("phone"));
  const w = p.weather;
  const realistic = p.mode === 0;
  el.innerHTML = `<h2>Weather</h2>
    ${realistic ? `<p class="worst">Realistic mode follows real weather. Adding events layers them on top and marks this save “modified”.</p>` : ""}
    <h3>Events that can happen</h3><div id="w-en" class="grid"></div>
    <h3>Challenge presets</h3><p id="w-pre"></p>
    <h3>Scheduled events</h3><div id="w-list"></div>
    <h3>Add an event</h3>
    <p><select id="w-kind">${w.names.map((n: string, i: number) => `<option value="${i}">${esc(n)}</option>`).join("")}</select>
      in <input id="w-in" type="number" min="0" max="365" value="1" style="width:4em"> days,
      lasting <input id="w-days" type="number" min="0.1" max="60" step="0.5" value="2" style="width:4em"> days,
      intensity <input id="w-int" type="range" min="0" max="1" step="0.05" value="0.7">
      <button id="w-add">Add</button></p><p id="w-err" class="worst"></p>`;
  const apply = async (payload: string) => {
    const err = await call("set_weather_overrides", payload);
    if (err) $("w-err").textContent = err;
    else weatherTab(el);
  };
  const state = () => ({ enabled: w.enabled, events: w.events.map((e: any) => ({ kind: e.kind, start_day: e.start_day, days: e.days, intensity: e.intensity })) });
  w.names.forEach((n: string, i: number) => {
    const l = document.createElement("label");
    l.innerHTML = `<input type="checkbox" ${w.enabled[i] ? "checked" : ""}> ${esc(n)}`;
    l.querySelector("input")!.onchange = (e) => {
      const s = state();
      s.enabled[i] = (e.target as HTMLInputElement).checked;
      apply(JSON.stringify(s));
    };
    $("w-en").append(l);
  });
  for (const name of ["Summer of drought", "The big freeze", "Wet spring", "Storm season"]) {
    const b = document.createElement("button");
    b.textContent = name;
    b.onclick = () => confirm(`Replace the scheduled events with “${name}”?`) && apply(name);
    $("w-pre").append(b, " ");
  }
  $("w-list").innerHTML = w.events.length ? "" : "<p class='muted'>None.</p>";
  w.events.forEach((e: any, i: number) => {
    const row = document.createElement("div");
    row.className = "slot";
    row.innerHTML = `<span>${esc(e.name)} from ${esc(e.date)} for ${e.days} days · intensity ${(e.intensity * 100).toFixed(0)}%</span>`;
    const b = document.createElement("button");
    b.textContent = "Remove";
    b.onclick = () => {
      const s = state();
      s.events.splice(i, 1);
      apply(JSON.stringify(s));
    };
    row.append(b);
    $("w-list").append(row);
  });
  $("w-add").onclick = () => {
    const s = state();
    s.events.push({ kind: +$<HTMLSelectElement>("w-kind").value, start_day: w.today + +$<HTMLInputElement>("w-in").value, days: +$<HTMLInputElement>("w-days").value, intensity: +$<HTMLInputElement>("w-int").value });
    apply(JSON.stringify(s));
  };
}
$("cpsave").onclick = () => {
  const label = prompt("Name this checkpoint (optional):", "") ?? "";
  worker.postMessage({ t: "save", name: `cp-${Date.now()}.homestead`, label });
};
document.addEventListener("visibilitychange", () => document.hidden && playing && worker.postMessage({ t: "save" }));
addEventListener("pagehide", () => playing && worker.postMessage({ t: "save" }));

// ---------- input ----------
const keys = new Set<string>();
let lmb = false, useToggled = false, dragging = false;
const TOOL_KEYS = 15;
/** Rebinding: a user-bound key acts as the default key of its action. */
function mapped(code: string) {
  for (const [def, user] of Object.entries(settings.keys)) {
    if (user === code) return def;
    if (def === code && user !== code) return "Unbound:" + code; // its default key now does nothing
  }
  return code;
}
addEventListener("keydown", (ev) => {
  if ((ev.target as HTMLElement).tagName === "INPUT" || (ev.target as HTMLElement).tagName === "SELECT") return;
  const e = { code: mapped(ev.code), repeat: ev.repeat, preventDefault: () => ev.preventDefault() };
  if (e.code === "Escape") {
    if (revealOpen) return dismissReveal();
    if (panels.isModal()) return panels.close();
    if (camOn) return closeCamera();
    if (phoneOpen) return phone.back();
    if (hud.building) return void call("build_select", "");
    if (paused) return resume();
    if (playing) return openPause();
    return;
  }
  if (!playing || paused || modalOpen) return;
  if (camOn) {
    e.preventDefault();
    if (e.code === "Space") shoot();
    else panels.camKey(e.code);
    return;
  }
  keys.add(e.code);
  if (!e.repeat) busOr(6, 1); // any key skips a time-lapse
  if (e.code === "Tab") {
    e.preventDefault();
    if (!e.repeat) panels.openWheel(); // hold Tab: tool wheel
  }
  if (/^Digit[0-9]$/.test(e.code)) Atomics.store(bus, 7, ((+e.code.slice(5) + 9) % 10) + 1); // 1-9, 0 = tool 10
  if (e.code === "KeyH") Atomics.store(bus, 7, 1);
  if (e.code === "KeyE" && !e.repeat) busOr(6, 2);
  if (e.code === "KeyR" && !e.repeat) busOr(6, 4);
  if (e.code === "KeyG" && !e.repeat) busOr(6, 8);
  if (e.code === "KeyV" && !e.repeat) busOr(6, 16);
  if (e.code === "KeyP") togglePhone();
  if (e.code === "KeyB") call("throw_ball");
  if (e.code === "KeyK") openCamera();
  if (e.code.startsWith("Arrow") || e.code === "Space") e.preventDefault();
});
addEventListener("keyup", (ev) => {
  const e = { code: mapped(ev.code) };
  keys.delete(e.code);
  if (e.code === "Tab" && panels.isWheel()) {
    const t = panels.closeWheel();
    if (t >= 0) Atomics.store(bus, 7, t + 1);
  }
});
addEventListener("blur", () => keys.clear());
addEventListener("mousemove", (e) => {
  if (!playing || paused || phoneOpen) return;
  const locked = document.pointerLockElement === canvas;
  if (panels.isWheel()) return panels.wheelMove(e.movementX, e.movementY);
  if (locked || dragging) {
    busAdd(0, e.movementX * settings.sens * 1e6 * (camOn ? Math.min(1, panels.cam.fov / 50) : 1));
    busAdd(1, e.movementY * settings.sens * 1e6 * (settings.invert ? -1 : 1));
  }
});
canvas.addEventListener("mousedown", (e) => {
  initAudio();
  if (camOn && document.pointerLockElement === canvas) {
    if (e.button === 0) shoot();
    return;
  }
  const locked = document.pointerLockElement === canvas;
  if (!locked) {
    dragging = true; // fallback look: drag the view
    return;
  }
  if (e.button === 0) {
    lmb = true;
    if (settings.toggleUse) useToggled = !useToggled;
  }
  if (e.button === 2) busAdd(2, 1);
});
addEventListener("mouseup", (e) => {
  dragging = false;
  if (e.button === 0) lmb = false;
});
canvas.addEventListener("contextmenu", (e) => e.preventDefault());
// wheel: one adjust step per notch. Trackpads and smooth-scrolling mice send many small events per gesture, so
// accumulate the distance (normalised to pixels) and step once per ~100 px, at most every 90 ms; wheel up = up/more.
let wheelAcc = 0, wheelT = 0;
canvas.addEventListener("wheel", (e) => {
  if (!playing) return;
  if (camOn) return panels.camZoom(e.deltaY < 0 ? 1 : -1);
  wheelAcc += e.deltaY * (e.deltaMode === 1 ? 33 : e.deltaMode === 2 ? 400 : 1);
  const now = performance.now();
  if (Math.abs(wheelAcc) >= 100 && now - wheelT > 90) {
    busAdd(2, wheelAcc < 0 ? 1 : -1);
    wheelAcc = 0;
    wheelT = now;
  }
}, { passive: true });

let padPrev: boolean[] = [];
let lastT = performance.now();
const local = new Int32Array(8); // non-shared fallback: accumulate here, post each frame
function pump(t: number) {
  requestAnimationFrame(pump);
  const dt = Math.min((t - lastT) / 1000, 0.1);
  lastT = t;
  if (!playing) return;
  const frozen = paused || phoneOpen || revealOpen || modalOpen || camOn;
  const k = (c: string) => (keys.has(c) ? 1 : 0);
  let fwd = k("KeyW") - k("KeyS"), strafe = k("KeyD") - k("KeyA");
  let use = (settings.toggleUse ? useToggled : lmb) || keys.has("Space");
  let inspect = !!k("KeyF"), sprint = !!(k("ShiftLeft") || k("ShiftRight")), crouch = !!(k("ControlLeft") || k("KeyC"));
  // arrow keys turn and look up/down (works without mouse capture)
  const turn = settings.turn * dt;
  if (!frozen) {
    busAdd(0, (k("ArrowRight") - k("ArrowLeft")) * turn * 1e6);
    busAdd(1, (k("ArrowDown") - k("ArrowUp")) * turn * 0.7 * 1e6);
  }
  const gp = navigator.getGamepads?.()[0];
  if (gp) {
    const dz = (v: number) => (Math.abs(v) < 0.15 ? 0 : v);
    const b = gp.buttons.map((x) => x.pressed);
    const edge = (i: number) => b[i] && !padPrev[i];
    fwd -= dz(gp.axes[1]);
    strafe += dz(gp.axes[0]);
    if (!frozen) {
      busAdd(0, dz(gp.axes[2]) * 3 * dt * 1e6);
      busAdd(1, dz(gp.axes[3]) * 3 * dt * 1e6 * (settings.invert ? -1 : 1));
    }
    use ||= b[7];
    if (edge(6) || edge(5)) busAdd(2, 1);
    if (edge(4)) Atomics.store(bus, 7, ((hud.tool_id ?? 0) + 1) % TOOL_KEYS + 1);
    inspect ||= b[3];
    sprint ||= b[10];
    crouch ||= b[1];
    if (edge(0)) busOr(6, 2);
    if (edge(8)) togglePhone();
    if (edge(9)) paused ? resume() : openPause();
    if (b.some((x, i) => x && !padPrev[i])) busOr(6, 1);
    if (hud.busy) (gp as any).vibrationActuator?.playEffect?.("dual-rumble", { duration: 50, strongMagnitude: 0.15, weakMagnitude: 0.3 });
    padPrev = b;
  }
  if (frozen) fwd = strafe = 0, use = inspect = false;
  Atomics.store(bus, 3, Math.round(fwd * 1000));
  Atomics.store(bus, 4, Math.round(strafe * 1000));
  Atomics.store(bus, 5, (use ? 1 : 0) | (inspect ? 2 : 0) | (sprint ? 4 : 0) | (crouch ? 8 : 0));
  if (!shared) {
    for (let i = 0; i < 8; i++) local[i] = Atomics.exchange(bus, i, i >= 3 && i <= 5 ? bus[i] : 0);
    worker.postMessage({ t: "input", v: local });
  }
  $("watch").hidden = !(keys.has("KeyQ") || (gp?.buttons[12]?.pressed ?? false));
  updateAudio();
}
requestAnimationFrame(pump);

// ---------- audio (web/audio.ts) ----------
const audio = makeAudio(() => ({ master: settings.volume, effects: settings.vfx, ambience: settings.vamb, music: settings.vmus }), (txt) => subtitle(txt));
function initAudio() {
  audio.init();
}
let subT = 0;
function subtitle(txt: string) {
  if (!settings.subtitles) return;
  $("subs").textContent = txt;
  clearTimeout(subT);
  subT = setTimeout(() => ($("subs").textContent = ""), 3500) as unknown as number;
}
function updateAudio() {
  const hr = ((hud.game_min ?? 0) % 1440) / 60;
  const month = hud.date ? ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"].findIndex((m) => hud.date.includes(m)) + 1 : 6;
  const loud = (hud.mowing && hud.mow_power === 2) || (hud.spray_p ?? 0) > 0 || (hud.sounds ?? []).some((x: string) => x === "chainsaw" || x === "blower" || x === "trimmer");
  audio.update(hud, playing && !paused, { rain: hud.rain ?? 0, wind: hud.wind ?? 0, hour: hr, month, ducking: loud ? 1 : 0 });
}
let radioState = "";
/** Once per HUD message: one-shot sounds, and the radio following its switch. */
function sfx(h: any) {
  const seen = new Set<string>();
  for (const s of h.sounds ?? []) if (!seen.has(s)) seen.add(s), audio.shot(s);
  const rs = (h.radio ?? [0, 0]).join(",");
  if (rs !== radioState) {
    radioState = rs;
    if (h.radio?.[0]) audio.radioOn(h.radio[1], `Here's the weather for ${h.date?.split(",")[0]}: ${h.sky?.toLowerCase()}, ${Math.round(h.temp)} degrees, wind ${Math.round(h.wind)} kilometres an hour. ${(h.alerts ?? []).join(". ")}`);
    else audio.radioOff();
  }
}
function playClick() {
  audio.shot("shutter");
}

// ---------- HUD ----------
let toastTimer = 0;
function toast(msg: string) {
  $("toast").innerHTML = `<div>${esc(msg)}</div>`;
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => ($("toast").innerHTML = ""), 6000) as unknown as number;
}
function drawHud() {
  $("prompt").textContent = hud.prompt;
  $("spray").textContent = hud.spraying ? `${hud.spraying[0]}: ${hud.spraying[1].toFixed(0)}% clean` : "";
  $("inspect").hidden = !hud.inspect;
  $("inspect").textContent = hud.inspect;
  const tools: Record<number, string> = {
    1: `${hud.unit} · ${hud.attach} · ${hud.nozzle} tip${hud.chem !== "-" ? ` · ${hud.chem}` : ""} · hose ${hud.hose.toFixed(0)}/25 m${hud.kinked ? " · KINKED" : ""}${hud.gas ? ` · fuel ${(hud.fuel * 100).toFixed(0)}%` : ""}`,
    2: `Mower · deck ${hud.mow_h} mm · battery ${(hud.battery * 100).toFixed(0)}%`,
  };
  $("toolbar").textContent = (hud.tool_id === 1 ? tools[1] : hud.tool_status || hud.tool) + (hud.owned === false ? " — not owned (Shop app)" : "") + "  ·  hold Tab: tools";
  $("status").textContent = [hud.money_on ? `£${hud.money.toFixed(0)}` : "", hud.mail ? `✉ ${hud.mail}` : "", hud.boxes ? `📦 ${hud.boxes} on the driveway` : "", hud.power ? "" : "⚡ Power cut", hud.building ? "🔨 Build mode" : ""].filter(Boolean).join("   ");
  $("heat").style.opacity = String(Math.min(0.6, hud.heat * 0.6));
  sfx(hud);
  if (!$("watch").hidden)
    $("watch").textContent = `${hud.date}\n${hud.season} · ${hud.sky} · ${hud.temp.toFixed(0)}°C · wind ${hud.wind.toFixed(0)} km/h` + (hud.alerts.length ? `\n⚠ ${hud.alerts.join("\n⚠ ")}` : "");
  $("lapse").hidden = hud.ff == null;
  if (hud.ff != null) {
    $<HTMLProgressElement>("lapsebar").value = hud.ff;
    $("lapsetxt").textContent = `Time passes… ${hud.date}`;
  }
  for (const e of hud.events) {
    if (e === "UI:bench") { panels.bench(); continue; }
    if (e === "UI:fridge") { panels.fridge(); continue; }
    if (e === "JOLT") { jolt(); continue; }
    if (e.startsWith("TOAST:")) { toast(e.slice(6)); continue; }
    if (e.startsWith("FIND:")) {
      $("revealtxt").textContent = e.slice(5);
      $("reveal").hidden = false;
      revealOpen = true;
      unlock();
    } else toast(e);
  }
  if (hud.briefing) {
    phone.show("Chores"); // morning briefing: today's list
  }
}
function dismissReveal() {
  $("reveal").hidden = true;
  revealOpen = false;
  lock();
}
$("revealok").onclick = dismissReveal;

// ---------- panels (web/panels.ts): tool wheel, workbench, fridge, camera ----------
const panels = makePanels({
  call,
  hud: () => hud,
  toast: (m) => toast(m),
  onModal: (open) => {
    modalOpen = open;
    if (open) unlock();
    else lock();
    updateLookHint();
  },
});
function openCamera() {
  camOn = true;
  worker.postMessage({ t: "freeze", on: true }); // time freezes while framing
  panels.openCamera();
  $("hud").hidden = true; // a clean viewfinder
  lock();
}
function closeCamera() {
  camOn = false;
  panels.closeCamera();
  $("hud").hidden = false;
  worker.postMessage({ t: "freeze", on: false });
}
function shoot() {
  panels.flash();
  playClick();
  worker.postMessage({ t: "photo", hq: true });
}
function jolt() {
  if (!settings.shake) return;
  canvas.animate([{ transform: "translate(0,0)" }, { transform: "translate(6px,-4px)" }, { transform: "translate(-5px,3px)" }, { transform: "translate(0,0)" }], { duration: 220 });
}

// ---------- phone (web/phone.ts) ----------
const phone = makePhone({
  call,
  toast: (m) => toast(m),
  hud: () => hud,
  takePhoto: () => openCamera(),
  onOpenChange: (open) => {
    phoneOpen = open;
    if (open) unlock();
    else lock();
    updateLookHint();
  },
});
function togglePhone() {
  if (!paused) phone.toggle();
}
function download(url: string, name: string) {
  const a = document.createElement("a");
  a.href = url;
  a.download = name;
  a.click();
  setTimeout(() => URL.revokeObjectURL(url), 2000);
}

// ---------- boot ----------
(async () => {
  navigator.serviceWorker?.register("./sw.js").catch(() => {}); // offline play after the first visit
  const gpu = (navigator as any).gpu;
  const adapter = gpu && (await gpu.requestAdapter().catch(() => null));
  if (!adapter) return show("unsupported");
  show("loading");
  $("loadtip").textContent = TIPS[0];
  const off = canvas.transferControlToOffscreen();
  const [w, h] = canvasSize();
  off.width = w;
  off.height = h;
  worker.postMessage({ t: "boot", canvas: off, bus: shared ? bus.buffer : null, mt: shared, size: [w, h] }, [off]);
  // dev/test handle (console + automated checks)
  (window as any).__hs = {
    call, bus, keys, worker,
    get cpu() { return { cpuMs, frameMs }; },
    get hud() { return hud; },
    get dts() { return dtLog; },
    get state() { return { booted, playing, paused, phoneOpen, engine }; },
    look: (x: number, y: number) => (busAdd(0, x * settings.sens * 1e6), busAdd(1, y * settings.sens * 1e6)),
    use: (v: boolean) => (lmb = v),
    adjust: (n: number) => busAdd(2, n),
    save: () => worker.postMessage({ t: "save" }),
    photo: () => worker.postMessage({ t: "photo" }),
    snap: () => new Promise<string>((r) => ((photoWaiter = r), worker.postMessage({ t: "photo" }))),
    newGame: (opts: object) => startGame(null, JSON.stringify(opts), 0),
    pause: openPause, resume,
  };
})();
