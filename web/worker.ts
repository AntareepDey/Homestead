// Game worker: owns the wasm Game, renders to the transferred OffscreenCanvas, saves to OPFS, fetches Open-Meteo.
// Threaded build (rayon over wasm threads) when the page is cross-origin isolated, single-threaded build otherwise.
import { av } from "./assets";
import { CURRENT, gz, pack, readFile, writeFile } from "./save";

declare const self: DedicatedWorkerGlobalScope;
let mod: any; // wasm-bindgen module
let game: any = null;
let canvas: OffscreenCanvas;
let bus: Int32Array; // input bus, see main.ts
let size = [1280, 720];
let paused = false, pausedAt = 0, frozen = false;
let hqFrames = -1, hqRestore = 1;
let dynres = false, cap = 60, baseQ = 1, curQ = 1, slowT = 0, fastT = 0, skip = false;
let hudT = 0, hudN = 0, dts: number[] = [], lastHour = -1, wasFF = false, last = 0;
let photoWanted = false;
let fetchedUntil = -1, fetching = false;
const post = (m: any, t?: Transferable[]) => self.postMessage(m, t ?? []);
const progress = (p: number, msg: string) => post({ t: "progress", p, msg });

// Baked models (tools/dogbake, housebake, carbake): <name>.bin + two JPEG texture atlases (square layers stacked
// vertically), fetched once alongside the engine and decoded by the browser.
type ModelAssets = { bin: Uint8Array; albedo: Uint8Array; normal: Uint8Array; size: number };
async function rgba(url: string) {
  const blob = await (await fetch(new URL(url, import.meta.url))).blob();
  // no colour management or premultiplication: the normal map's bytes are data, not colour
  const bm = await createImageBitmap(blob, { colorSpaceConversion: "none", premultiplyAlpha: "none" });
  const cx = new OffscreenCanvas(bm.width, bm.height).getContext("2d", { willReadFrequently: true })!;
  cx.drawImage(bm, 0, 0);
  return { px: new Uint8Array(cx.getImageData(0, 0, bm.width, bm.height).data.buffer), size: bm.width };
}
const models = new Map<string, Promise<ModelAssets | null>>();
function loadModel(name: "dog" | "house" | "car") {
  if (!models.has(name))
    models.set(
      name,
      Promise.all([fetch(new URL(av(`./assets/${name}.bin`), import.meta.url)).then((r) => r.arrayBuffer()), rgba(av(`./assets/${name}_albedo.jpg`)), rgba(av(`./assets/${name}_normal.jpg`))])
        .then(([bin, a, n]) => ({ bin: new Uint8Array(bin), albedo: a.px, normal: n.px, size: a.size }))
        .catch((e) => (console.error(name + " assets:", e), null)),
    );
  return models.get(name)!;
}

// Ground textures (tools/groundbake): lawn and gravel colour, heights; packed as two RGBA layers, height in alpha.
let ground: Promise<{ lawn: Uint8Array; gravel: Uint8Array; size: number } | null> | null = null;
function loadGround() {
  ground ??= Promise.all(["lawn", "gravel", "h"].map((n) => rgba(av(`./assets/ground_${n}.jpg`))))
    .then(([lawn, gravel, h]) => {
      for (let i = 0; i < h.px.length; i += 4) {
        lawn.px[i + 3] = h.px[i];
        gravel.px[i + 3] = h.px[i + 1];
      }
      return { lawn: lawn.px, gravel: gravel.px, size: lawn.size };
    })
    .catch((e) => (console.error("ground textures:", e), null));
  return ground;
}

async function boot(mt: boolean) {
  for (const m of ["dog", "house", "car"] as const) loadModel(m);
  loadGround();
  const base = mt ? "./pkg-mt/" : "./pkg/";
  progress(0.02, "Downloading the engine");
  const r = await fetch(new URL(base + "homestead_bg.wasm", import.meta.url));
  const total = +(r.headers.get("content-length") || 0) || 12e6;
  const reader = r.body!.getReader();
  const chunks: Uint8Array[] = [];
  let got = 0;
  for (;;) {
    const { done, value } = await reader.read();
    if (done) break;
    chunks.push(value);
    got += value.length;
    progress(0.02 + 0.18 * Math.min(got / total, 1), "Downloading the engine");
  }
  const bytes = new Uint8Array(got);
  let o = 0;
  for (const c of chunks) bytes.set(c, o), (o += c.length);
  mod = await import(/* bun ignore */ new URL(base + "homestead.js", import.meta.url).href);
  progress(0.22, "Compiling");
  await mod.default({ module_or_path: bytes });
  if (mt) {
    progress(0.25, "Starting worker threads");
    await mod.initThreadPool(Math.max(1, Math.min(navigator.hardwareConcurrency - 2, 4)));
  }
}

async function start(save: Uint8Array | null, opts: string, elapsed: number, s: any) {
  if (game) {
    game.free();
    game = null;
  }
  game = await mod.Game.create(canvas, save ?? undefined, opts, progress);
  progress(0.88, "Building the house");
  const house = await loadModel("house");
  if (house) game.set_house_assets(house.bin, house.albedo, house.normal, house.size);
  progress(0.89, "Parking the car");
  const car = await loadModel("car");
  if (car) game.set_car_assets(car.bin, car.albedo, car.normal, car.size);
  progress(0.895, "Laying the lawn");
  const g = await loadGround();
  if (g) game.set_ground_textures(g.lawn, g.gravel, g.size);
  progress(0.9, "Fetching the dog");
  const dog = await loadModel("dog");
  if (dog) game.set_dog_assets(dog.bin, dog.albedo, dog.normal, dog.size);
  game.set_fov(s.fov);
  game.set_quality(s.quality);
  baseQ = curQ = s.quality;
  dynres = !!s.dynres;
  cap = s.cap ?? 60;
  game.set_access(s.bob ?? true, !!s.cb);
  if (elapsed > 0) {
    progress(0.95, "Catching up on the time you were away");
    game.catch_up(elapsed);
  }
  fetchedUntil = -1;
  lastHour = -1;
  paused = false;
  await saveTo(CURRENT);
  progress(1, "Ready");
  post({ t: "ready", hud: JSON.parse(game.hud()) });
  last = performance.now();
  requestAnimationFrame(loop);
}

async function saveTo(name: string, label = "") {
  if (!game) return;
  const now = Date.now();
  const body = await gz(game.save(now), "c");
  const header = { ...JSON.parse(game.header()), saved: now, label };
  if (name === CURRENT) {
    const old = await readFile(CURRENT);
    if (old) await writeFile("game.bak.homestead", old); // rolling backup
  }
  await writeFile(name, pack(header, body));
  post({ t: "saved", name });
}

function readInput() {
  const x = (i: number) => Atomics.exchange(bus, i, 0);
  const flags = Atomics.load(bus, 5), edges = x(6), tool = x(7);
  const input = new Float32Array([
    Atomics.load(bus, 3) / 1000, Atomics.load(bus, 4) / 1000, x(0) * 1e-6, x(1) * 1e-6,
    flags & 1, x(2), (flags >> 1) & 1, (flags >> 2) & 1, (flags >> 3) & 1, tool - 1,
    edges & 1, (edges >> 1) & 1, (edges >> 2) & 1, (edges >> 3) & 1, (edges >> 4) & 1,
  ]);
  return input;
}

function loop(t: number) {
  if (!game) return;
  requestAnimationFrame(loop);
  const dt = Math.min((t - last) / 1000, 0.1);
  last = t;
  if (paused) return; // the last frame stays on the canvas behind the pause menu
  if (cap === 30 && (skip = !skip)) return; // 30 fps cap: render every other display frame
  const c0 = performance.now();
  game.frame(frozen ? 0 : dt, readInput(), size[0], size[1]); // camera framing freezes time but you can still look
  // dynamic resolution: step the tier down when frames run long, back up when there is headroom
  if (dynres && !frozen) {
    if (dt > 0.0185) (slowT += dt), (fastT = 0);
    else if (dt < 0.0155) (fastT += dt), (slowT = 0);
    if (slowT > 2 && curQ > 0) game.set_quality(--curQ), (slowT = 0);
    if (fastT > 6 && curQ < baseQ) game.set_quality(++curQ), (fastT = 0);
  }
  // high-quality photo: render a few frames at the top tier (TAA settles), shoot, then go back
  if (hqFrames > 0 && --hqFrames === 0) {
    photoWanted = true;
    game.photo();
  }
  const cpu = performance.now() - c0;
  if (photoWanted) {
    const px = game.photo_take();
    if (px) {
      photoWanted = false;
      const c = new OffscreenCanvas(size[0], size[1]);
      c.getContext("2d")!.putImageData(new ImageData(new Uint8ClampedArray(px), size[0], size[1]), 0, 0);
      c.convertToBlob({ type: "image/png" }).then((blob) => post({ t: "photo", blob }));
      if (hqFrames === 0) {
        hqFrames = -1;
        game.set_quality(hqRestore);
      }
    }
  }
  hudT += dt;
  hudN++;
  dts.push(Math.round(dt * 1000));
  if (hudT > 0.1) {
    const hud = JSON.parse(game.hud());
    post({ t: "hud", hud, cpu, dt: hudT / hudN, dts });
    dts = []; // mean frame time over the interval (a sampled dt is length-biased)
    hudT = hudN = 0;
    if (hud.mode === 0 && !fetching && hud.hour >= fetchedUntil - 24) fetchWeather(hud.lat, hud.lon, hud.game_min);
    if (lastHour >= 0 && hud.hour !== lastHour && !hud.ff) saveTo(CURRENT); // autosave every in-game hour
    if (wasFF && !hud.ff) saveTo(CURRENT);
    lastHour = hud.hour;
    wasFF = hud.ff != null;
  }
}

// ---------- Open-Meteo (Realistic mode), cached with the Cache API ----------
async function fetchWeather(lat: number, lon: number, gameMin: number) {
  fetching = true;
  try {
    const day = Math.floor(gameMin / 1440);
    const iso = (d: number, yearShift = 0) => {
      const t = new Date(d * 86400000);
      t.setUTCFullYear(t.getUTCFullYear() - yearShift);
      return t.toISOString().slice(0, 10);
    };
    const now = new Date();
    const today = Math.floor(Date.UTC(now.getFullYear(), now.getMonth(), now.getDate()) / 86400000);
    const vars = "temperature_2m,precipitation,relative_humidity_2m,cloud_cover,wind_speed_10m,wind_gusts_10m,et0_fao_evapotranspiration,wind_direction_10m,soil_temperature_0cm,weather_code";
    let url: string;
    if (day - today >= -2 && day + 6 - today <= 15) {
      url = `https://api.open-meteo.com/v1/forecast?latitude=${lat}&longitude=${lon}&hourly=${vars}&timezone=auto&start_date=${iso(day)}&end_date=${iso(day + 6)}`;
    } else {
      // same calendar days from the most recent archived year
      let shift = 0;
      while (day + 6 - 365.25 * shift > today - 6) shift++;
      url = `https://archive-api.open-meteo.com/v1/archive?latitude=${lat}&longitude=${lon}&hourly=${vars}&timezone=auto&start_date=${iso(day, shift)}&end_date=${iso(day + 6, shift)}`;
    }
    const cache = await caches.open("open-meteo");
    let res = await cache.match(url);
    if (!res) {
      res = await fetch(url);
      if (!res.ok) throw new Error(`HTTP ${res.status}`);
      await cache.put(url, res.clone());
    }
    const j = await res.json();
    if (!j.hourly) throw new Error(j.reason || "no data");
    const h = j.hourly;
    const n = h.time.length;
    const data = new Float32Array(n * 10);
    const v = (x: number | null | undefined, s = 1) => (x == null ? NaN : x * s);
    for (let i = 0; i < n; i++) {
      data.set([v(h.temperature_2m[i]), v(h.precipitation[i]), v(h.relative_humidity_2m[i], 0.01), v(h.cloud_cover[i], 0.01), v(h.wind_speed_10m[i]), v(h.wind_gusts_10m[i]), v(h.et0_fao_evapotranspiration[i]), v(h.wind_direction_10m?.[i]), v(h.soil_temperature_0cm?.[i]), v(h.weather_code?.[i])], i * 10);
    }
    game?.set_weather(day * 24, data);
    fetchedUntil = day * 24 + n;
  } catch (e) {
    console.warn("weather fetch failed; generator continues", e);
    fetchedUntil = Math.floor(gameMin / 60) + 6; // retry in a few game hours
  }
  fetching = false;
}

self.onmessage = async ({ data: m }) => {
  try {
    switch (m.t) {
      case "boot":
        canvas = m.canvas;
        bus = m.bus ? new Int32Array(m.bus) : new Int32Array(8);
        size = m.size;
        await boot(m.mt);
        console.log(`engine: ${m.mt ? "threaded (rayon)" : "single-threaded"} build`);
        post({ t: "booted", mt: m.mt });
        break;
      case "start":
        await start(m.save, m.opts, m.elapsed, m.settings);
        break;
      case "resize":
        size = [m.w, m.h];
        canvas.width = m.w;
        canvas.height = m.h;
        break;
      case "pause":
        if (m.on && !paused) pausedAt = Date.now();
        if (!m.on && paused && game) {
          game.catch_up(Date.now() - pausedAt); // Realistic mode: real time kept passing
          last = performance.now();
        }
        paused = m.on;
        break;
      case "save":
        await saveTo(m.name ?? CURRENT, m.label);
        break;
      case "photo":
        if (m.hq && game) {
          hqRestore = curQ;
          game.set_quality(3);
          hqFrames = 10;
        } else {
          photoWanted = true;
          game?.photo();
        }
        break;
      case "freeze":
        frozen = m.on;
        break;
      case "perf":
        dynres = m.dynres;
        cap = m.cap;
        baseQ = curQ = m.quality;
        if (game) game.set_quality(curQ);
        break;
      case "call": {
        const v = game ? game[m.fn](...(m.args ?? [])) : null;
        post({ t: "ret", id: m.id, v });
        break;
      }
      case "input": // no SharedArrayBuffer: the UI posts its bus snapshot instead
        for (const i of [0, 1, 2]) bus[i] += m.v[i];
        bus[3] = m.v[3], bus[4] = m.v[4], bus[5] = m.v[5];
        bus[6] |= m.v[6];
        if (m.v[7]) bus[7] = m.v[7];
        break;
    }
  } catch (e: any) {
    post({ t: "error", msg: String(e?.message ?? e), id: m.id });
  }
};
