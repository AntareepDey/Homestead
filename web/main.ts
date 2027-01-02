// Homestead UI thread: loading screen, title, pause menu + settings, checkpoints, input bus, diegetic HUD, phone, audio.
// The game itself (wasm + WebGPU) runs in worker.ts on an OffscreenCanvas.
import { av } from "./assets";
import { CURRENT, gz, isCheckpoint, listCheckpoints, opfs, readFile, removeFile, unpack, writeFile } from "./save";
import { makePhone } from "./phone";
import { makePanels } from "./panels";
import { makeAudio } from "./audio";

const $ = <T extends HTMLElement = HTMLElement>(id: string) => document.getElementById(id) as T;
const canvas = $<HTMLCanvasElement>("c");
const esc = (s: string) => String(s).replace(/[&<>"]/g, (c) => `&#${c.charCodeAt(0)};`);

// ---------- title backdrop: in-game shots (web/assets/intro) crossfading under a slow push-in ----------
const SLIDES: [string, string, string][] = [
  ["dusk", "The lot", "Two acres. It remembers everything."],
  ["dog", "Head of security", "Works for belly rubs. Sheds on everything."],
  ["wash", "The driveway", "Pressure makes perfect."],
  ["car", "Sunday best", "Wash it. Wax it. Watch it rain."],
  ["garden", "The back lawn", "Mow a third. Never more."],
  ["winter", "January", "Grit the path before the freeze."],
  ["night", "Lights out", "Tomorrow: the gutters."],
];
const SLIDE_MS = 7000;
$("slides").innerHTML = SLIDES.map(([f], i) => `<div class="slide" style="background-image:url(${av(`./assets/intro/${f}.jpg`)});--kx:${i % 2 ? -1.6 : 1.6}%;--ky:${i % 3 ? 0.8 : -0.8}%"></div>`).join("");
$("ticks").innerHTML = SLIDES.map(() => "<i></i>").join("");
$("ticks").style.setProperty("--dur", `${SLIDE_MS}ms`);
let slide = -1, slideTimer = 0;
function nextSlide() {
  slide = (slide + 1) % SLIDES.length;
  document.querySelectorAll("#slides .slide").forEach((el, i) => el.classList.toggle("on", i === slide));
  document.querySelectorAll("#ticks i").forEach((el, i) => (el.className = i === slide ? "on" : i < slide ? "done" : ""));
  const cap = $("slidecap");
  cap.innerHTML = `<i>${String(slide + 1).padStart(2, "0")} — ${esc(SLIDES[slide][1])}</i><b>${esc(SLIDES[slide][2])}</b>`;
  cap.classList.remove("in");
  void cap.offsetWidth; // restart the caption's entrance animation
  cap.classList.add("in");
}
/** Show one full-screen UI screen (null = the game view). The backdrop runs behind every screen, stops in game. */
function show(id: string | null) {
  document.querySelectorAll<HTMLElement>(".screen").forEach((s) => {
    if (s.id === id) return (s.hidden = false), s.classList.remove("leaving");
    if (s.hidden || s.classList.contains("leaving")) return;
    s.classList.add("leaving"); // fade out, then hide (unless it was shown again meanwhile)
    setTimeout(() => s.classList.contains("leaving") && ((s.hidden = true), s.classList.remove("leaving")), s.id === "loading" ? 500 : 220);
  });
  const on = id !== null && id !== "unsupported";
  $("intro").classList.toggle("off", !on);
  if (on) $("hud").hidden = true;
  else if (playing) $("hud").hidden = false; // back from a menu screen to the (paused) game
  if (on && !slideTimer) nextSlide(), (slideTimer = setInterval(nextSlide, SLIDE_MS));
  if (!on) clearInterval(slideTimer), (slideTimer = 0);
}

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
let pendingSetup: { dog: string; preset: number; guided: boolean } | null = null;
let cpuMs = 0, frameMs = 16, engine = "";
let dtLog: number[] = [];
let photoWaiter: ((b: Blob) => void) | null = null;
let onSaved: (() => void) | null = null;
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
      else onSaved?.(), (onSaved = null);
      break;
    case "photo":
      if (photoWaiter) {
        photoWaiter(m.blob);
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
  let h: any = null;
  try {
    h = f && unpack(f).header;
  } catch {}
  $("continue").hidden = !f;
  $("continueinfo").textContent = h ? `${h.date} · ${h.place} · ${h.mode === 0 ? "Realistic" : "Set"} mode` : "Unreadable save";
  $("exportcur").hidden = !f;
  $("engine").textContent = `${engine} engine`;
  // the "last played" postcard: a photo from your last pause, where and when
  freeThumbs();
  $("lastplay").hidden = !h;
  if (h) {
    $<HTMLImageElement>("lastimg").src = (await thumbUrl(THUMB)) ?? av("./assets/intro/dusk.jpg");
    $("lastplace").textContent = h.place;
    $("lastwhen").textContent = `${h.date}${h.saved ? ` · played ${ago(h.saved)}` : ""}`;
  }
  show("menu");
  (f ? $("continue") : $("newgamebtn")).focus();
}
const rtf = new Intl.RelativeTimeFormat(undefined, { numeric: "auto" });
function ago(ms: number) {
  const min = (ms - Date.now()) / 60000;
  for (const [u, n] of [["day", 1440], ["hour", 60], ["minute", 1]] as const) if (Math.abs(min) >= n || u === "minute") return rtf.format(Math.round(min / n), u);
}
// ---------- menu lists (title, pause, workbench): one bar glides to the focused item; ↑/↓ or the mouse wheel step through ----------
const activeNav = () => [...document.querySelectorAll<HTMLElement>(".mlist")].find((n) => n.offsetParent && !n.closest(".leaving"));
function stepMenu(dir: number) {
  const nav = activeNav();
  if (!nav) return false;
  const items = [...nav.querySelectorAll<HTMLElement>(".mi:not([hidden])")];
  const i = items.indexOf(document.activeElement as HTMLElement), n = items.length;
  items[i < 0 ? (dir > 0 ? 0 : n - 1) : (i + dir + n) % n].focus({ preventScroll: true });
  return true;
}
addEventListener("keydown", (e) => {
  if ((e.code !== "ArrowUp" && e.code !== "ArrowDown") || (document.activeElement as HTMLElement)?.closest(".ppanel")) return;
  if (stepMenu(e.code === "ArrowDown" ? 1 : -1)) e.preventDefault();
});
let navWheelT = 0;
addEventListener("wheel", (e) => {
  if ((e.target as Element).closest?.(".card, .ppanel, #phone") || Math.abs(e.deltaY) < 4) return;
  const now = performance.now();
  if (now - navWheelT > 240 && stepMenu(Math.sign(e.deltaY))) navWheelT = now; // one item per notch, however fast the wheel spins
}, { passive: true });
document.querySelectorAll<HTMLElement>(".mlist .mi").forEach((b) => wireMi(b));
function wireMi(b: HTMLElement) {
  // mouse and keys share one highlight. Only real pointer movement counts: an item sliding under a resting pointer
  // fires synthetic events with no movement, and following those made the highlight fight the keys and wheel.
  b.onpointermove = (e) => (e.movementX || e.movementY) && document.activeElement !== b && b.focus({ preventScroll: true });
  b.onfocus = () => {
    const nav = b.closest(".mlist")!;
    const bar = nav.querySelector<HTMLElement>(".mbar")!;
    bar.style.setProperty("--bh", `${b.offsetHeight - 20}px`);
    bar.style.transform = `translateY(${b.offsetTop + 10}px)`;
    bar.style.opacity = "1";
    const d = nav.parentElement!.querySelector<HTMLElement>(".mdesc");
    if (!d) return;
    d.textContent = b.querySelector("span")?.textContent ?? "";
    d.classList.remove("in");
    void d.offsetWidth; // restart the fade
    d.classList.add("in");
  };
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
    await removeFile(THUMB);
    titleScreen();
  };
  i.click();
};
// ---------- thumbnails: a 640 px JPEG of the game view, beside each save (game.jpg, cp-….jpg) ----------
const THUMB = "game.jpg";
const thumbOf = (save: string) => save.replace(/\.homestead$/, ".jpg");
/** Photograph the current frame into `name`. The worker only renders unpaused, so call before pausing it. */
function grabThumb(name: string) {
  return new Promise<void>((done) => {
    const t = setTimeout(() => ((photoWaiter = () => {}), done()), 1000); // a late photo is dropped, not filed in Photos
    photoWaiter = async (b) => {
      clearTimeout(t);
      const bmp = await createImageBitmap(b);
      const c = new OffscreenCanvas(640, Math.round((640 * bmp.height) / bmp.width));
      c.getContext("2d")!.drawImage(bmp, 0, 0, c.width, c.height);
      await writeFile(name, new Uint8Array(await (await c.convertToBlob({ type: "image/jpeg", quality: 0.8 })).arrayBuffer()));
      done();
    };
    worker.postMessage({ t: "photo" });
  });
}
const urls: string[] = [];
/** Object URL for a stored thumbnail (or null); revoked the next time a screen lists thumbnails. */
async function thumbUrl(name: string) {
  const f = await readFile(name);
  return f ? (urls.push(URL.createObjectURL(new Blob([f as BlobPart], { type: "image/jpeg" }))), urls.at(-1)!) : null;
}
const freeThumbs = () => urls.splice(0).forEach((u) => URL.revokeObjectURL(u));

let cpBack = "menu";
async function checkpointsScreen(back: string) {
  cpBack = back;
  const box = $("cplist");
  box.innerHTML = "<p class='muted'>Loading…</p>";
  show("checkpoints");
  const cps = await listCheckpoints();
  box.innerHTML = cps.length ? "" : "<p class='muted'>No checkpoints yet. Pause the game (Esc) and choose “Save checkpoint”.</p>";
  freeThumbs();
  for (const c of cps) {
    const row = document.createElement("div");
    row.className = "cp";
    const th = await thumbUrl(thumbOf(c.name));
    row.innerHTML = `<div class="th" ${th ? `style="background-image:url(${th})"` : ""}></div><div class="meta"><b>${esc(c.header.label || c.header.date)}</b><span>${esc(c.header.date)} · ${esc(c.header.place ?? "")}</span><span>Saved ${c.header.saved ? esc(ago(c.header.saved) ?? "") : ""}</span></div><div class="act"></div>`;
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
      if (confirm("Delete this checkpoint?")) await removeFile(c.name), await removeFile(thumbOf(c.name)), checkpointsScreen(back);
    });
    box.append(row);
  }
}
$("cpback").onclick = () => (cpBack === "pause" ? openPause() : titleScreen());

const form = $<HTMLFormElement>("ngform");
let geo: { lat: number; lon: number } | null = null;
function syncForm() {
  const set = (form.elements.namedItem("mode") as RadioNodeList).value === "1";
  $("realopts").hidden = set;
  $("setopts").hidden = !set;
  // Realistic mode starts at the real time of day *there*: the question covers arriving while it's dark in that city
  $("arrive").hidden = set;
}
form.addEventListener("change", syncForm);
syncForm();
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
/// Wall-clock minutes (as if UTC) in a time zone: the game's clock runs on the chosen city's local time, not this device's.
function zoneMinutes(ms: number, tz: string) {
  const p = new Intl.DateTimeFormat("en-US", { timeZone: tz, hourCycle: "h23", year: "numeric", month: "2-digit", day: "2-digit", hour: "2-digit", minute: "2-digit", second: "2-digit" }).formatToParts(ms);
  const g = (t: string) => +p.find((x) => x.type === t)!.value;
  return Date.UTC(g("year"), g("month") - 1, g("day"), g("hour"), g("minute"), g("second")) / 60000;
}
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
    let tz = Intl.DateTimeFormat().resolvedOptions().timeZone; // your own location: this device's zone
    if (!loc) {
      if (!city) return void ($("ngerr").textContent = "Type a city or use your location.");
      try {
        const r = await (await fetch(`https://geocoding-api.open-meteo.com/v1/search?count=1&name=${encodeURIComponent(city)}`)).json();
        if (!r.results?.length) return void ($("ngerr").textContent = "City not found.");
        loc = { lat: r.results[0].latitude, lon: r.results[0].longitude };
        name = r.results[0].name;
        tz = r.results[0].timezone || tz;
      } catch {
        return void ($("ngerr").textContent = "Could not reach the weather service. Try Set mode offline.");
      }
    }
    // arriving in the dark is the player's call: now, or an hour after the next sunrise there (the sim works it out)
    const morning = (form.elements.namedItem("arrive") as RadioNodeList).value === "1";
    let start: number;
    try {
      start = zoneMinutes(Date.now(), tz);
    } catch {
      start = (Date.now() - new Date().getTimezoneOffset() * 60000) / 60000;
    }
    opts = { seed, mode, preset: Math.abs(loc.lat) < 30 ? 4 : 0, lat: loc.lat, lon: loc.lon, city: name, start_min: start, morning };
  } else {
    const d = $<HTMLInputElement>("date").valueAsDate || new Date();
    opts = { seed, mode, preset: +$<HTMLSelectElement>("preset").value, lat: null, lon: null, city: "", start_min: d.getTime() / 60000 };
  }
  pendingSetup = { dog: $<HTMLInputElement>("dogname").value.trim() || "Biscuit", preset: +(form.elements.namedItem("difficulty") as RadioNodeList).value, guided: (form.elements.namedItem("tutorial") as RadioNodeList).value === "0" };
  for (const c of await listCheckpoints()) await removeFile(c.name), await removeFile(thumbOf(c.name)); // one game: a new homestead starts a fresh checkpoint history
  await removeFile(THUMB);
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
    call("adopt_dog", s.dog);
    call("set_rules", s.preset, true, true, true, true, false);
    call("coach_start", s.guided);
  }
  show(null);
  $("hud").hidden = false;
  playing = true;
  lock();
  setTimeout(() => ((looked = true), updateLookHint()), 25000); // it has done its job by now; don't let it sit over the game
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
let unlockingOnPurpose = false, lockFailed = false, looked = false; // looked: the drag/arrow hint has done its job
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
  $("lookhint").hidden = !playing || paused || phoneOpen || revealOpen || locked || looked;
  $("lookhint").textContent = lockFailed ? "Drag with the mouse (or use the arrow keys) to look around · Esc pauses" : "Click to look around · then move the mouse to turn · Esc pauses";
}
canvas.addEventListener("click", () => lock());

type PauseTab = "Resume" | "Save" | "Checkpoints" | "Settings" | "Weather" | "Controls" | "Quit to title";
document.querySelectorAll<HTMLElement>("#pausenav .mi").forEach((b) => (b.onclick = () => pauseTab(b.dataset.tab as PauseTab)));
/** Open the pause menu, optionally with one of its panels showing. */
function openPause(tab?: PauseTab) {
  if (!playing) return;
  if (phoneOpen) togglePhone();
  if (!paused) grabThumb(THUMB).then(() => paused && worker.postMessage({ t: "pause", on: true })); // the title's "last played" postcard
  paused = true;
  unlock();
  show(null);
  $("pause").hidden = false;
  $("pinfo").textContent = [hud.date, hud.temp != null && `${Math.round(hud.temp)}°C`, hud.money_on && `£${(+hud.money).toFixed(0)}`].filter(Boolean).join(" · ");
  $("pausebody").hidden = true;
  document.querySelectorAll("#pausenav .mi").forEach((b) => b.classList.remove("cur"));
  if (tab) pauseTab(tab);
  document.querySelector<HTMLElement>(`#pausenav .mi[data-tab="${tab ?? "Resume"}"]`)!.focus({ preventScroll: true });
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
    $("pause").hidden = true;
    paused = false;
    await new Promise<void>((r) => ((onSaved = r), setTimeout(r, 3000), worker.postMessage({ t: "save" }))); // the title reads this save's header
    return titleScreen();
  }
  if (tab === "Checkpoints") {
    $("pause").hidden = true;
    return checkpointsScreen("pause");
  }
  document.querySelectorAll<HTMLElement>("#pausenav .mi").forEach((b) => b.classList.toggle("cur", b.dataset.tab === tab));
  const el = $("pausebody");
  if (el.hidden || el.dataset.tab !== tab) {
    el.hidden = false;
    el.style.animation = "none";
    void el.offsetWidth; // replay the slide-in for a new panel
    el.style.animation = "";
  }
  el.dataset.tab = tab;
  if (tab === "Save") return panel("Save checkpoint", [{ name: "Save", rows: saveRows }]);
  if (tab === "Settings") return panel("Settings", SETTINGS);
  if (tab === "Weather") return panel("Weather", WEATHER);
  if (tab === "Controls") return panel("Controls", [{ name: "Controls", rows: controlRows }]);
}

// ---------- pause panels: rows of options (label · value) on the dimmed game, a help pane for the focused row ----------
type Opt = {
  label: string;
  desc?: string;
  img?: string; // shown in the help pane
  bool?: [() => boolean, (v: boolean) => unknown];
  choice?: [() => number, (i: number) => unknown, string[]];
  range?: [() => number, (v: number) => unknown, number, number, number, (v: number) => string]; // get, set, min, max, step, format
  act?: [() => string, () => unknown]; // value text, action (Enter / click)
  info?: string; // read-only value (HTML)
  meter?: number; // 0..1 condition bar shown before the value
  pick?: [string[], (i: number) => unknown]; // jobs to choose from (←/→) and do (Enter)
  html?: string; // a control of its own (HTML), e.g. a text field
  redraw?: boolean; // the change alters other rows: rebuild the list
};
type Sec = { name: string; sub?: string; rows: () => Promise<(Opt | string)[]> }; // a string is a group heading
const secOf: Record<string, string> = {}; // the section last open in each panel
let cycleSec = (_d: number) => {};
async function panel(title: string, secs: Sec[], el = $("pausebody")) {
  if (!secs.some((s) => s.name === secOf[title])) secOf[title] = secs[0].name;
  el.innerHTML = `${secs.length > 1 ? `<nav class="ptabs">${secs.map((s) => `<button data-sec="${esc(s.name)}">${esc(s.name)}</button>`).join("")}<i class="tline"></i></nav>` : ""}
    <h2></h2><p class="psub" hidden></p><div class="pgrid"><div class="prows"></div><aside class="phelp" aria-live="polite"></aside></div>`;
  const tabs = [...el.querySelectorAll<HTMLElement>(".ptabs button")];
  const rowsEl = el.querySelector<HTMLElement>(".prows")!;
  const draw = async (keep = false) => {
    const sec = secs.find((s) => s.name === secOf[title])!;
    tabs.forEach((t) => t.classList.toggle("on", t.dataset.sec === sec.name));
    const on = tabs.find((t) => t.classList.contains("on"));
    if (on) el.querySelector<HTMLElement>(".tline")!.style.transform = `translateX(${on.offsetLeft}px) scaleX(${on.offsetWidth / 100})`;
    el.querySelector("h2")!.textContent = secs.length > 1 ? sec.name : title;
    const idx = keep ? [...rowsEl.querySelectorAll(".opt")].indexOf(document.activeElement as HTMLElement) : -1;
    const opts = await sec.rows(); // may fill in sec.sub
    const sub = el.querySelector<HTMLElement>(".psub")!;
    sub.hidden = !sec.sub;
    sub.innerHTML = sec.sub ?? "";
    rowsEl.replaceChildren(...opts.map((o) => (typeof o === "string" ? Object.assign(document.createElement("div"), { className: "pgroup", textContent: o }) : optRow(o, () => draw(true)))));
    const rows = rowsEl.querySelectorAll<HTMLElement>(".opt");
    if (idx >= 0) return rows[Math.min(idx, rows.length - 1)]?.focus({ preventScroll: true });
    rowsEl.classList.remove("in");
    void rowsEl.offsetWidth; // fade the new section in
    rowsEl.classList.add("in");
    help(opts.find((o): o is Opt => typeof o !== "string") ?? null);
    if (el.contains(document.activeElement)) rows[0]?.focus({ preventScroll: true }); // switching sections from the keyboard
  };
  tabs.forEach((t) => (t.onclick = () => ((secOf[title] = t.dataset.sec!), draw())));
  cycleSec = (d) => {
    if (secs.length < 2) return;
    const i = secs.findIndex((s) => s.name === secOf[title]);
    secOf[title] = secs[(i + d + secs.length) % secs.length].name;
    draw();
  };
  await draw();
}
function help(o: Opt | null) {
  const h = document.querySelector<HTMLElement>(".ov:not([hidden]) .phelp");
  if (!h) return;
  h.innerHTML = o ? `<b>${esc(o.label)}</b>${o.desc ? `<p>${esc(o.desc)}</p>` : ""}${o.img ? `<img src="${o.img}" alt="">` : ""}` : "";
  h.classList.remove("in");
  void h.offsetWidth;
  h.classList.add("in");
}
const pickSel = new Map<string, number>(); // the job last chosen on each picker row
const chev = (c: string) => `<span class="ch">${c}</span>`;
function optRow(o: Opt, redraw: () => void) {
  const r = document.createElement("div");
  r.className = "opt";
  r.tabIndex = 0;
  r.innerHTML = `<span class="l">${esc(o.label)}</span><span class="v"></span>`;
  const v = r.querySelector<HTMLElement>(".v")!;
  const meter = o.meter == null ? "" : `<span class="bar cond"><i style="transform:scaleX(${o.meter});background:${o.meter > 0.6 ? "#4cd964" : o.meter > 0.3 ? "#ffcc00" : "#ff3b30"}"></i></span><b class="num">${Math.round(o.meter * 100)}%</b>`;
  const paint = () => {
    if (o.pick) v.innerHTML = `${meter}${chev("‹")}<b>${esc(o.pick[0][pickSel.get(o.label) ?? 0] ?? "")}</b>${chev("›")}`;
    else if (o.bool) v.innerHTML = `${chev("‹")}<b>${o.bool[0]() ? "On" : "Off"}</b>${chev("›")}`;
    else if (o.choice) v.innerHTML = `${chev("‹")}<b>${esc(o.choice[2][o.choice[0]()] ?? "")}</b>${chev("›")}`;
    else if (o.range) {
      const [g, , lo, hi, , f] = o.range;
      v.innerHTML = `<span class="bar"><i style="transform:scaleX(${(g() - lo) / (hi - lo)})"></i></span><b class="num">${esc(f(g()))}</b>`;
    } else if (o.act) v.innerHTML = `<b>${esc(o.act[0]())}</b>${chev("›")}`;
    else if (o.info != null) v.innerHTML = o.info;
  };
  if (o.html != null) v.innerHTML = o.html;
  const done = async (p: unknown) => {
    await p;
    paint();
    saveSettings();
    if (o.redraw) redraw();
  };
  const step = (d: number) => {
    if (o.pick) return pickSel.set(o.label, ((pickSel.get(o.label) ?? 0) + d + o.pick[0].length) % o.pick[0].length), paint();
    if (o.bool) return done(o.bool[1](!o.bool[0]()));
    if (o.choice) return done(o.choice[1]((o.choice[0]() + d + o.choice[2].length) % o.choice[2].length));
    if (o.range) {
      const [g, s, lo, hi, st] = o.range;
      return done(s(Math.min(hi, Math.max(lo, +(g() + d * st).toFixed(4)))));
    }
  };
  const press = () => {
    if (o.pick) return done(o.pick[1](pickSel.get(o.label) ?? 0));
    if (o.act) {
      const p = o.act[1]();
      paint(); // e.g. "Press a key…" while it waits
      return done(p);
    }
    if (o.html != null) return r.querySelector<HTMLElement>("input")?.focus();
    if (!o.range) step(1);
  };
  const setFrom = (e: PointerEvent, bar: HTMLElement) => {
    const [, s, lo, hi, st] = o.range!;
    const f = Math.min(1, Math.max(0, (e.clientX - bar.getBoundingClientRect().left) / bar.offsetWidth));
    done(s(+(lo + Math.round((f * (hi - lo)) / st) * st).toFixed(4)));
  };
  r.onkeydown = (e) => {
    if ((e.target as HTMLElement).tagName === "INPUT") return e.code === "Enter" && (e.preventDefault(), (r.nextElementSibling as any)?.press?.()); // Enter in a field presses the next row
    if (e.code === "ArrowLeft" || e.code === "ArrowRight") return e.preventDefault(), step(e.code === "ArrowLeft" ? -1 : 1);
    if (e.code === "Enter" || e.code === "Space") return e.preventDefault(), press();
  };
  r.onpointerdown = (e) => {
    const t = e.target as HTMLElement;
    const bar = t.closest<HTMLElement>(".bar");
    if (bar) {
      bar.setPointerCapture(e.pointerId);
      bar.onpointermove = (m) => m.buttons && setFrom(m, bar);
      return setFrom(e, bar);
    }
    if (t.closest(".ch")) return step(t.textContent === "‹" ? -1 : 1);
    if (t.tagName !== "INPUT") press();
  };
  r.onpointermove = (e) => (e.movementX || e.movementY) && !r.contains(document.activeElement) && r.focus({ preventScroll: true });
  r.onfocus = () => help(o);
  (r as any).press = press;
  paint();
  return r;
}
// ↑/↓ inside a panel walk its rows, Q/E switch its sections, → from the menu steps into the open panel
const openOv = () => document.querySelector<HTMLElement>(".ov:not([hidden])");
addEventListener("keydown", (e) => {
  const ov = openOv();
  if (!ov) return;
  const body = ov.querySelector<HTMLElement>(".ppanel")!;
  const a = document.activeElement as HTMLElement | null;
  if (a?.closest(".ppanel")) {
    if (a.tagName === "INPUT" && e.code !== "ArrowUp" && e.code !== "ArrowDown") return;
    if (e.code === "KeyQ" || e.code === "KeyE") return cycleSec(e.code === "KeyQ" ? -1 : 1);
    if (e.code !== "ArrowUp" && e.code !== "ArrowDown") return;
    e.preventDefault();
    const rows = [...body.querySelectorAll<HTMLElement>(".opt")];
    const i = rows.findIndex((r) => r.contains(a));
    rows[Math.min(rows.length - 1, Math.max(0, i + (e.code === "ArrowDown" ? 1 : -1)))]?.focus();
  } else if (a?.closest(".mlist") && e.code === "ArrowRight" && !body.hidden) {
    body.querySelector<HTMLElement>(".opt")?.focus();
  }
});
document.querySelectorAll<HTMLElement>(".ov").forEach((ov) => ov.addEventListener("focusin", () => {
  const inPanel = !!(document.activeElement as HTMLElement).closest(".ppanel");
  ov.querySelector(".hints")!.innerHTML = inPanel
    ? `<span><kbd>↑</kbd><kbd>↓</kbd> Move</span><span><kbd>←</kbd><kbd>→</kbd> Adjust</span>${ov.querySelector(".ptabs") ? "<span><kbd>Q</kbd><kbd>E</kbd> Section</span>" : ""}<span><kbd>Esc</kbd> Back</span>`
    : `<span><kbd>↑</kbd><kbd>↓</kbd> Move</span><span><kbd>${ov.id === "station" ? "→" : "Enter"}</kbd> Select</span><span><kbd>Esc</kbd> ${ov.dataset.esc}</span>`;
}));

const pct = (v: number) => `${Math.round(v * 100)}%`;
const keyName = (c: string) => c.replace(/^Key|^Digit/, "").replace(/^(Shift|Control|Alt)(Left|Right)$/, "$1").replace("Control", "Ctrl");
const ACTIONS: [string, string][] = [["KeyW", "Forward"], ["KeyS", "Back"], ["KeyA", "Left"], ["KeyD", "Right"], ["KeyE", "Interact"], ["KeyF", "Inspect"], ["KeyP", "Phone"], ["KeyQ", "Watch"], ["KeyR", "Attachment / swap mower"], ["KeyG", "Chemical / grass bag"], ["KeyV", "Washer unit"], ["KeyK", "Camera"], ["ShiftLeft", "Sprint"], ["ControlLeft", "Crouch"], ["KeyB", "Throw the dog's ball"]];
let capturing = "";
/** Rebind: wait for the next key (Esc cancels). */
const rebind = (code: string) => new Promise<void>((res) => {
  capturing = code;
  const h = (ev: KeyboardEvent) => {
    ev.preventDefault();
    ev.stopPropagation();
    if (ev.code !== "Escape") settings.keys[code] = ev.code;
    capturing = "";
    removeEventListener("keydown", h, true);
    res();
  };
  addEventListener("keydown", h, true);
});
const perf = () => worker.postMessage({ t: "perf", dynres: settings.dynres, cap: settings.cap, quality: settings.quality });
const SETTINGS: Sec[] = [
  { name: "Gameplay", rows: async () => {
    const p = JSON.parse(await call("phone"));
    const r = p.rules;
    const rules = () => call("set_rules", -1, r.money, r.appeal, r.neglect, r.fines, r.auto_return);
    const flag = (k: string, label: string, desc: string): Opt => ({ label, desc, bool: [() => r[k], (v) => ((r[k] = v), rules())] });
    return [
      { label: "Difficulty", desc: "Zen: no money, no fines, things decay at half speed. Homeowner: a budget, reminders, then fines. Hardcore: a tight budget and strict neighbours.", choice: [() => r.preset, (i) => call("set_rules", i, true, true, true, true, r.auto_return), ["Zen", "Homeowner", "Hardcore"]], redraw: true },
      flag("money", "Money", "Wages, bills and prices. Off, and everything is free."),
      flag("appeal", "Curb appeal", "The neighbours score how the place looks from the road."),
      flag("neglect", "Neglect", "Left alone, things grow, rot, stain and break."),
      flag("fines", "Fines and letters", "The council writes when things get bad, then it fines you."),
      flag("auto_return", "Auto-return tools", "Tools you leave lying about go back to the shed on their own."),
      ...(p.mode === 1
        ? [
            { label: "Clock speed", desc: "How fast time passes on the lot.", range: [() => p.clock, (v: number) => ((p.clock = v), call("set_clock", v, p.keep_running)), 1, 60, 0.5, (v: number) => `${v}×`] } as Opt,
            { label: "Keep time running", desc: "The lot carries on living while the game is closed.", bool: [() => p.keep_running, (v: boolean) => ((p.keep_running = v), call("set_clock", p.clock, v))] } as Opt,
          ]
        : [{ label: "Clock", desc: "Realistic mode follows real time and real weather: the clock runs at 1.5× and keeps going while you are away.", info: "<b>1.5× · always on</b>" } as Opt]),
      "Tutorial",
      { label: "Tips", desc: "A short card the first time you meet a new tool, surface, kind of grime or weather. The full handbook is always in Phone › Guide.", bool: [() => p.tutorial.on, (v) => ((p.tutorial.on = v), call("coach_set", v))], redraw: true },
      ...(p.tutorial.guided ? [{ label: "Guided first day", desc: `You're on step ${p.tutorial.guided} of 8. Skipping keeps the tips.`, act: [() => "Skip", () => ((p.tutorial.guided = 0), call("coach_skip"))], redraw: true } as Opt] : []),
      { label: "Show tips again", desc: "Forget which tips you've seen, so each shows again the next time it applies.", act: [() => "Reset", () => call("coach_reset")] },
    ];
  } },
  { name: "Graphics", rows: async () => [
    { label: "Quality", desc: "Low suits integrated graphics. Ultra wants a strong graphics card.", choice: [() => settings.quality, (i) => call("set_quality", (settings.quality = i)), ["Low", "Medium", "High", "Ultra"]] },
    { label: "Dynamic resolution", desc: "Steps the quality down when frames run long, and back up when there is headroom.", bool: [() => settings.dynres, (v) => ((settings.dynres = v), perf())] },
    { label: "Frame cap", desc: "30 fps saves power on laptops.", choice: [() => Math.max(0, [30, 60, 0].indexOf(settings.cap)), (i) => ((settings.cap = [30, 60, 0][i]), perf()), ["30 fps", "60 fps", "Display rate"]] },
    { label: "Field of view", desc: "How wide you see. Wider shows more of the lot; narrower feels closer.", range: [() => settings.fov, (v) => call("set_fov", (settings.fov = v)), 70, 110, 1, (v) => `${v}°`] },
  ] },
  { name: "Controls", rows: async () => [
    { label: "Mouse sensitivity", desc: "How far the view turns for each movement of the mouse.", range: [() => settings.sens, (v) => (settings.sens = v), 0.0005, 0.006, 0.0005, (v) => String(Math.round(v / 0.0005))] },
    { label: "Arrow-key turning", desc: "Turn speed for the arrow keys, for playing without the mouse.", range: [() => settings.turn, (v) => (settings.turn = v), 0.5, 5, 0.1, (v) => v.toFixed(1)] },
    { label: "Invert look", desc: "Moving the mouse up looks down.", bool: [() => settings.invert, (v) => (settings.invert = v)] },
    { label: "Toggle to use tools", desc: "Click once to start using a tool and again to stop, instead of holding the button.", bool: [() => settings.toggleUse, (v) => (settings.toggleUse = v)] },
    { label: "Head bob", desc: "The view rises and falls with your steps.", bool: [() => settings.bob, (v) => call("set_access", (settings.bob = v), settings.cb)] },
    { label: "Camera shake", desc: "Machines and storms shake the view.", bool: [() => settings.shake, (v) => (settings.shake = v)] },
    { label: "Subtitles", desc: "Captions for sounds that matter: a dripping tap, a barking dog, the postman.", bool: [() => settings.subtitles, (v) => (settings.subtitles = v)] },
    { label: "Colour-blind overlays", desc: "Heat maps and overlays in blue and orange instead of red and green.", bool: [() => settings.cb, (v) => call("set_access", settings.bob, (settings.cb = v))] },
    "Keys",
    ...ACTIONS.map(([c, n]): Opt => ({ label: n, desc: "Press Enter, then the new key. Esc cancels.", act: [() => (capturing === c ? "Press a key…" : keyName(settings.keys[c] || c)), () => rebind(c)] })),
    { label: "Reset keys", desc: "Every key back to its default.", act: [() => "Reset", () => (settings.keys = {})], redraw: true },
  ] },
  { name: "Audio", rows: async () => ([["volume", "Master", "Everything at once."], ["vfx", "Effects", "Tools, machines, footsteps."], ["vamb", "Ambience", "Birds, wind, rain, the road."], ["vmus", "Music and radio", "The radio in the shed and the music on the menus."]] as const).map(([k, label, desc]): Opt => ({ label, desc, range: [() => settings[k], (v) => (settings[k] = v), 0, 1, 0.1, (v) => String(Math.round(v * 10))] })) },
];

const CHALLENGES: [string, string][] = [["Summer of drought", "Weeks of heat and no rain: hosepipe bans and a lawn fighting to stay green."], ["The big freeze", "Two weeks of hard frost with snow either side. Drain the taps."], ["Wet spring", "Rain, rain and more rain, then hail. Slugs love it."], ["Storm season", "Gales, then a hurricane. Tie down what you can."]];
const newEv = { kind: 0, in: 1, days: 2, intensity: 0.7 };
async function weatherState() {
  const p = JSON.parse(await call("phone"));
  const w = p.weather;
  const apply = async (payload: string) => {
    const err = await call("set_weather_overrides", payload);
    if (err) help({ label: "That didn't work", desc: err });
  };
  const state = () => ({ enabled: w.enabled, events: w.events.map((e: any) => ({ kind: e.kind, start_day: e.start_day, days: e.days, intensity: e.intensity })) });
  return { p, w, apply, state };
}
const WEATHER: Sec[] = [
  { name: "Events", rows: async () => {
    const { p, w, apply, state } = await weatherState();
    return [
      ...(p.mode === 0 ? [{ label: "Realistic mode", desc: "The sky follows the real forecast. Turning events off here changes that, and marks this save as modified.", info: "<b>Live weather</b>" } as Opt] : []),
      ...w.names.map((n: string, i: number): Opt => ({ label: n, desc: `Whether ${n.toLowerCase()} can happen on the lot.`, bool: [() => w.enabled[i], (v) => ((w.enabled[i] = v), apply(JSON.stringify(state())))] })),
    ];
  } },
  { name: "Schedule", rows: async () => {
    const { w, apply, state } = await weatherState();
    const add = () => {
      const s = state();
      s.events.push({ kind: newEv.kind, start_day: w.today + newEv.in, days: newEv.days, intensity: newEv.intensity });
      return apply(JSON.stringify(s));
    };
    return [
      "Coming up",
      ...(w.events.length ? w.events.map((e: any, i: number): Opt => ({ label: `${e.name} · ${e.date}`, desc: `From ${e.date}, for ${e.days} days at ${pct(e.intensity)} intensity.`, act: [() => "Remove", () => { const s = state(); s.events.splice(i, 1); return apply(JSON.stringify(s)); }], redraw: true })) : [{ label: "Nothing scheduled", desc: "Add an event below, or start a challenge.", info: "" } as Opt]),
      "New event",
      { label: "Kind", desc: "What the sky does.", choice: [() => newEv.kind, (i) => (newEv.kind = i), w.names] },
      { label: "Starts in", desc: "Days from today.", range: [() => newEv.in, (v) => (newEv.in = v), 0, 60, 1, (v) => (v ? `${v} d` : "Today")] },
      { label: "Lasts", desc: "How long it goes on.", range: [() => newEv.days, (v) => (newEv.days = v), 0.5, 14, 0.5, (v) => `${v} d`] },
      { label: "Intensity", desc: "From a light touch to the worst of it.", range: [() => newEv.intensity, (v) => (newEv.intensity = v), 0, 1, 0.05, pct] },
      { label: "Add event", desc: "Puts it on the calendar.", act: [() => "Add", add], redraw: true },
    ];
  } },
  { name: "Challenges", rows: async () => {
    const { apply } = await weatherState();
    let armed = "", started = "";
    return CHALLENGES.map(([n, d]): Opt => ({ label: n, desc: `${d} Press twice: it replaces everything on the schedule.`, act: [() => (armed === n ? "Confirm" : started === n ? "Started ✓" : "Start"), () => (armed === n ? ((armed = ""), (started = n), apply(n)) : (armed = n))] }));
  } },
];

async function controlRows(): Promise<(Opt | string)[]> {
  const k = (...ks: string[]) => ks.map((x) => `<kbd>${x}</kbd>`).join("");
  const rows: [string, string, string][] = [
    ["Look", k("Mouse"), "Click the game view to capture the mouse, then move it. No capture? Drag, or use the arrow keys."],
    ["Move", k("W", "A", "S", "D"), "Shift sprints, C or Ctrl crouches."],
    ["Use tool", k("Click"), "Left mouse, or Space. Settings › Controls can make it a toggle."],
    ["Adjust", k("Wheel"), "Nozzle, deck height, mode: whatever the tool in your hand can change. Right mouse works too."],
    ["Tools", k("Tab"), "Hold Tab for the tool wheel, move the mouse, release. 1–9 and 0 pick directly, H puts them away."],
    ["Interact", k("E"), "Refuel, pick up debris, fetch the post, empty the leaf bag…"],
    ["Inspect", k("F"), "With the washer out, shows a heat map of missed spots."],
    ["Washer", k("R", "G", "V"), "R swaps the attachment, G the chemical, V the washer unit."],
    ["Mower", k("R", "G"), "R swaps the mower at the garage or shed, G the grass bag."],
    ["Phone", k("P"), "Chores, weather, mail, the shop and the rest."],
    ["Watch", k("Q"), "Hold for the time and the forecast."],
    ["Camera", k("K"), "Wheel zooms, F focuses, click shoots."],
    ["Dog", k("B"), "Throws the ball."],
    ["Pause", k("Esc"), "This menu."],
    ["Gamepad", k("RT", "LB", "Y"), "Sticks move and look, RT uses, LB cycles tools, Y inspects, Start pauses."],
  ];
  return rows.map(([label, info, desc]) => ({ label, info, desc }));
}
async function saveRows(): Promise<(Opt | string)[]> {
  const img = (await thumbUrl(THUMB)) ?? "";
  let saved = "";
  const desc = "A snapshot of the lot as it is now. Come back to it any time from Checkpoints.";
  return [
    { label: "Name", desc, img, html: `<input id="cpname" placeholder="Optional" maxlength="40" autocomplete="off">` },
    { label: "Save checkpoint", desc, img, act: [() => (saved ? "Saved ✓" : "Save"), () => {
      if (saved) return;
      const label = ($("cpname") as HTMLInputElement).value.trim();
      const name = `cp-${Date.now()}.homestead`;
      worker.postMessage({ t: "save", name, label });
      readFile(THUMB).then((f) => f && writeFile(thumbOf(name), f)); // the photo taken when you paused
      saved = name;
    }] },
  ];
}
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
  if (((ev.target as HTMLElement).tagName === "INPUT" || (ev.target as HTMLElement).tagName === "SELECT") && ev.code !== "Escape") return; // typing; Esc still backs out
  const e = { code: mapped(ev.code), repeat: ev.repeat, preventDefault: () => ev.preventDefault() };
  if (e.code === "Escape") {
    if (revealOpen) return dismissReveal();
    if (!$("station").hidden) {
      const cur = $("stnav").querySelector<HTMLElement>(".mi.cur"); // rows → the machine list → closed (the fridge has no list)
      if (cur && (document.activeElement as HTMLElement)?.closest(".ppanel")) return cur.focus();
      return closeStation();
    }
    if (camOn) return closeCamera();
    if (phoneOpen) return phone.back();
    if (hud.building) return void call("build_select", "");
    if (!$("checkpoints").hidden) return $("cpback").click(); // Esc steps back out of sub-screens and panels first
    if (!$("newgame").hidden) return titleScreen();
    if (paused && !$("pausebody").hidden) {
      $("pausebody").hidden = true;
      const cur = document.querySelector<HTMLElement>("#pausenav .mi.cur");
      cur?.classList.remove("cur");
      return cur?.focus({ preventScroll: true });
    }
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
  if (dragging && !looked) (looked = true), updateLookHint();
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
    if (!looked && (k("ArrowRight") || k("ArrowLeft") || k("ArrowUp") || k("ArrowDown"))) (looked = true), updateLookHint();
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
  const watching = keys.has("KeyQ") || (gp?.buttons[12]?.pressed ?? false);
  if (watching && $("watch").hidden) call("coach_note", "watch");
  $("watch").hidden = !watching;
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
  // "% clean" counts a patch only once every kind of grime is gone, so say what's still there under the jet
  const left = hud.spray_left?.length ? ` · still here: ${hud.spray_left.join(", ")}` : "";
  $("spray").textContent = [hud.spraying ? `${hud.spraying[0]}: ${hud.spraying[1].toFixed(0)}% clean${left}` : "", hud.dwell ?? ""].filter(Boolean).join("\n");
  drawCoach(hud.coach);
  $("inspect").hidden = !hud.inspect;
  $("inspect").textContent = hud.inspect;
  const tools: Record<number, string> = {
    1: `${hud.unit} · ${hud.attach} · ${hud.nozzle} tip${hud.chem !== "-" ? (hud.nozzle.includes("soap") ? ` · spraying ${hud.chem}` : ` · ${hud.chem} loaded (black tip sprays it)`) : ""} · hose ${hud.hose.toFixed(0)}/25 m${hud.kinked ? " · KINKED" : ""}${hud.gas ? ` · fuel ${(hud.fuel * 100).toFixed(0)}%` : ""}`,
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
    if (e === "UI:bench") { openBench(); continue; }
    if (e === "UI:fridge") { openFridge(); continue; }
    if (e === "JOLT") { jolt(); continue; }
    if (e.startsWith("TOAST:")) { toast(e.slice(6)); continue; }
    if (e.startsWith("FIND:")) findQueue.push(e.slice(5));
    else toast(e);
  }
  if (findQueue.length && !revealOpen && !hud.busy && !phoneOpen) showFind(findQueue.shift()!);
  if (hud.briefing) {
    phone.show("Chores"); // morning briefing: today's list
  }
}
// ---------- coach: the tutorial card (src/coach.rs decides what to show) ----------
let coachKey = "";
function drawCoach(c: any) {
  const el = $("coach");
  const key = c ? c.key : "";
  if (key === coachKey) return;
  coachKey = key;
  if (!c) {
    el.classList.add("off"); // fade, then hide (unless a new card came in meanwhile)
    return void setTimeout(() => coachKey || (el.hidden = true), 400);
  }
  // the title reads as the bold lead-in of the text, the way a game's help box does
  const title = esc(c.title) + (/[.!?]$/.test(c.title) ? "" : ".");
  const body = esc(c.body).replace(/\[([^\]]+)\]/g, "<kbd>$1</kbd>").replace(/\((<kbd>[^<]*<\/kbd>)\)/g, '<span class="nw">($1)</span>');
  el.innerHTML = `<b>${title}</b> ${body}${c.step ? `<div class="cf">${c.step} / ${c.steps} · skip: Esc › Settings › Gameplay</div>` : ""}`;
  el.hidden = false;
  el.classList.remove("in", "off");
  void el.offsetWidth;
  el.classList.add("in");
}
// story finds wait until you put the tool down: a modal mid-spray is a surprise, not a reward
const findQueue: string[] = [];
function showFind(txt: string) {
  $("revealtxt").textContent = txt;
  $("reveal").hidden = false;
  revealOpen = true;
  unlock();
}
function dismissReveal() {
  $("reveal").hidden = true;
  revealOpen = false;
  lock();
}
$("revealok").onclick = dismissReveal;

// ---------- stations: the workbench and the fridge, in the pause menu's language ----------
function setModal(open: boolean) {
  modalOpen = open;
  if (open) unlock();
  else lock();
  updateLookHint();
}
function closeStation() {
  $("station").hidden = true;
  $("stnav").querySelectorAll(".mi").forEach((x) => x.remove());
  $("stnav").querySelector<HTMLElement>(".mbar")!.style.opacity = "0"; // the next station starts without a stale highlight
  setModal(false);
}
const stInfo = (msg: string) => {
  const el = $("stinfo");
  el.textContent = msg;
  el.classList.remove("flash");
  void el.offsetWidth; // the result of what you just did, fading in
  el.classList.add("flash");
};
const JOBS = ["Clean", "Replace", "Sharpen", "Top up", "Adjust"];
async function openBench() {
  setModal(true);
  $("station").hidden = false;
  $("stkick").textContent = "Workbench";
  $("stinfo").textContent = "Every machine is parts. Worn parts cause the symptoms; fix them here.";
  $("stfoot").textContent = "Homestead · Workbench";
  const p = JSON.parse(await call("phone"));
  const nav = $("stnav");
  nav.querySelectorAll(".mi").forEach((x) => x.remove());
  const status = (m: any) => (m.symptoms.length ? m.symptoms.join(" · ") : "Running fine");
  p.machines.forEach((m: any, mi: number) => {
    const b = document.createElement("button");
    b.className = "mi";
    b.innerHTML = `<b>${esc(m.name)}</b><span>${esc(status(m))}</span>`;
    nav.insertBefore(b, nav.querySelector(".mbar"));
    wireMi(b);
    b.addEventListener("focus", () => machine(mi));
    b.onclick = () => $("stbody").querySelector<HTMLElement>(".opt")?.focus();
  });
  if (!p.machines.length) return ($("stinfo").textContent = "Nothing to work on yet. Machines you buy turn up here.");
  nav.querySelector<HTMLElement>(".mi")!.focus({ preventScroll: true });
}
/** One machine's parts: condition, and the jobs each part allows. */
function machine(mi: number) {
  const body = $("stbody");
  body.hidden = false;
  const nav = $("stnav");
  nav.querySelectorAll(".mi").forEach((b, k) => b.classList.toggle("cur", k === mi));
  const rows = async (): Promise<(Opt | string)[]> => {
    const m = JSON.parse(await call("phone")).machines[mi];
    nav.querySelectorAll(".mi span")[mi].textContent = m.symptoms.length ? m.symptoms.join(" · ") : "Running fine";
    const sec = secsOf[0];
    const engine = m.parts.some((x: any) => x[0] === "Spark plug"), fa = Math.round(m.fuel_age);
    sec.sub = `${m.hours.toFixed(0)} hours${engine && fa > 0 ? ` · fuel ${fa} day${fa === 1 ? "" : "s"} old` : ""} · ${m.symptoms.length ? `<span class="warn">${m.symptoms.map(esc).join(" · ")}</span>` : "running fine"}`;
    const out: (Opt | string)[] = ["Parts", ...m.parts.map(([name, cond, ops, price]: [string, number, number[], number], k: number): Opt => ({
      label: name,
      desc: `${Math.round(cond * 100)}% condition. ${cond < 0.3 ? "Worn out: this is likely behind the symptoms." : cond < 0.6 ? "Getting worn." : "In good shape."} ←/→ picks the job, Enter does it.`,
      meter: cond,
      pick: [ops.map((o) => `${JOBS[o]}${(o === 1 || o === 3) && price ? ` £${price}` : ""}`), async (i) => stInfo(await call("bench_op", mi, k, ops[i]))],
      redraw: true,
    }))];
    if (engine) out.push("Fuel",
      { label: "Fresh fuel", desc: "Drain the old petrol and fill up with fresh. Stale fuel makes engines hard to start.", act: [() => "Do it", async () => stInfo(await call("bench_misc", mi, "refuel"))], redraw: true },
      { label: "Add stabiliser", desc: "Keeps the petrol fresh for months.", act: [() => "Do it", async () => stInfo(await call("bench_misc", mi, "stabiliser"))], redraw: true },
      { label: "Winterise", desc: "Drain the tank and fog the engine before it is stored for the winter.", act: [() => "Do it", async () => stInfo(await call("bench_misc", mi, "drain"))], redraw: true });
    return out;
  };
  const secsOf: Sec[] = [{ name: nav.querySelectorAll(".mi b")[mi].textContent!, rows }];
  return panel(secsOf[0].name, secsOf, body);
}
const DRINK_HELP = ["Power tools, ladders, the ride-on and the car wait until morning.", "All the taste; you can still use the mower after.", "Cold and fizzy. Takes the edge off a hot day.", "Cools you right down.", "Cools you right down.", "A pick-me-up for an early start.", "Straight from the tap. The best thing on a hot day."];
async function openFridge() {
  setModal(true);
  $("station").hidden = false;
  $("stkick").textContent = "Fridge";
  $("stinfo").textContent = "End the day with a cold one on the porch.";
  $("stfoot").textContent = "Homestead · Fridge";
  $("stnav").querySelectorAll(".mi").forEach((x) => x.remove());
  const rows = async (): Promise<(Opt | string)[]> => {
    const p = JSON.parse(await call("phone"));
    const inv: Record<string, number> = Object.fromEntries(p.eco.inv);
    return [["Beer", "beer"], ["Alcohol-free beer", "na_beer"], ["Soda", "soda"], ["Iced tea", "iced_tea"], ["Lemonade", "lemonade"], ["Coffee", "coffee"], ["Water", "water"]].map(([label, id], k): Opt => ({
      label,
      desc: DRINK_HELP[k],
      act: [() => (id === "water" ? "Tap" : `${Math.floor(inv[id] ?? 0)} left`), async () => {
        const msg = await call("drink", k);
        closeStation();
        toast(msg);
      }],
    }));
  };
  const body = $("stbody");
  body.hidden = false;
  await panel("Drinks", [{ name: "Drinks", rows }], body);
  body.querySelector<HTMLElement>(".opt")?.focus();
}

// ---------- panels (web/panels.ts): tool wheel, camera ----------
const panels = makePanels({ call, hud: () => hud });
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
async function purgeOldCheckpoints() {
  if (localStorage.getItem("hs-cp-purged")) return;
  const names: string[] = [];
  for await (const n of (await opfs() as any).keys()) if (isCheckpoint(n) || /^cp-\d+\.jpg$/.test(n)) names.push(n);
  for (const n of names) await removeFile(n);
  localStorage.setItem("hs-cp-purged", "1");
}
(async () => {
  await purgeOldCheckpoints();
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
    call, bus, keys, worker, audio,
    get cpu() { return { cpuMs, frameMs }; },
    get hud() { return hud; },
    get dts() { return dtLog; },
    get state() { return { booted, playing, paused, phoneOpen, engine }; },
    look: (x: number, y: number) => (busAdd(0, x * settings.sens * 1e6), busAdd(1, y * settings.sens * 1e6)),
    use: (v: boolean) => (lmb = v),
    adjust: (n: number) => busAdd(2, n),
    save: () => worker.postMessage({ t: "save" }),
    photo: () => worker.postMessage({ t: "photo" }),
    snap: () => new Promise<string>((r) => ((photoWaiter = (b) => {
      const fr = new FileReader();
      fr.onload = () => r(fr.result as string);
      fr.readAsDataURL(b);
    }), worker.postMessage({ t: "photo" }))),
    newGame: (opts: object) => startGame(null, JSON.stringify(opts), 0),
    pause: openPause, resume, bench: openBench, fridge: openFridge,
  };
})();
