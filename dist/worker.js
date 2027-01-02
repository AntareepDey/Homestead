// web/assets.ts
var V = typeof { "assets/car_albedo.jpg": "1f921bca1b", "assets/car.bin": "bd4d94a28c", "assets/car_normal.jpg": "b3103eeced", "assets/dog_albedo.jpg": "7e10ea9b71", "assets/dog.bin": "d96e4d6048", "assets/dog_normal.jpg": "9b92bdbad5", "assets/ground_gravel.jpg": "31c14cb1c1", "assets/ground_h.jpg": "da708a9eb6", "assets/ground_lawn.jpg": "ea9a439486", "assets/house_albedo.jpg": "75325ba8e3", "assets/house.bin": "d6550cbf7c", "assets/house_normal.jpg": "bdda90c642", "assets/intro/car.jpg": "334aafee04", "assets/intro/dog.jpg": "1736959ad8", "assets/intro/dusk.jpg": "474bd7ca20", "assets/intro/garden.jpg": "e89ed06bdb", "assets/intro/night.jpg": "68d4f01538", "assets/intro/wash.jpg": "5a961f472c", "assets/intro/winter.jpg": "902ac34e0d", "assets/sfx/bark2.ogg": "b79424ee38", "assets/sfx/bark.ogg": "38de4444d8", "assets/sfx/birds.ogg": "2cf0449fe5", "assets/sfx/blower.ogg": "54b5cfc4e1", "assets/sfx/chainsaw.ogg": "d564a56f99", "assets/sfx/crickets.ogg": "afa8d33726", "assets/sfx/hedge.ogg": "b8b0b02fc0", "assets/sfx/hose.ogg": "c174e96a58", "assets/sfx/jet.ogg": "78f6a7cc99", "assets/sfx/mower_e.ogg": "6e0abb0f00", "assets/sfx/mower_p.ogg": "d55c89ef87", "assets/sfx/pull.ogg": "43f8a386c2", "assets/sfx/rain.ogg": "ae9a3730a3", "assets/sfx/rake.ogg": "2b07af3117", "assets/sfx/reel.ogg": "ae9cba0455", "assets/sfx/rider.ogg": "45fc178207", "assets/sfx/saw.ogg": "31c1e0e536", "assets/sfx/scoop.ogg": "321c44427a", "assets/sfx/scrape.ogg": "d38612104b", "assets/sfx/spade2.ogg": "4741559950", "assets/sfx/spade.ogg": "4feef2c1ca", "assets/sfx/split.ogg": "123cf3cd9d", "assets/sfx/start.ogg": "5479c15756", "assets/sfx/throw.ogg": "e66565c08c", "assets/sfx/trimmer.ogg": "c754ddacf2", "assets/sfx/washer.ogg": "46a2c66454", "assets/sfx/wind.ogg": "e90be1e43a" } === "undefined" ? {} : { "assets/car_albedo.jpg": "1f921bca1b", "assets/car.bin": "bd4d94a28c", "assets/car_normal.jpg": "b3103eeced", "assets/dog_albedo.jpg": "7e10ea9b71", "assets/dog.bin": "d96e4d6048", "assets/dog_normal.jpg": "9b92bdbad5", "assets/ground_gravel.jpg": "31c14cb1c1", "assets/ground_h.jpg": "da708a9eb6", "assets/ground_lawn.jpg": "ea9a439486", "assets/house_albedo.jpg": "75325ba8e3", "assets/house.bin": "d6550cbf7c", "assets/house_normal.jpg": "bdda90c642", "assets/intro/car.jpg": "334aafee04", "assets/intro/dog.jpg": "1736959ad8", "assets/intro/dusk.jpg": "474bd7ca20", "assets/intro/garden.jpg": "e89ed06bdb", "assets/intro/night.jpg": "68d4f01538", "assets/intro/wash.jpg": "5a961f472c", "assets/intro/winter.jpg": "902ac34e0d", "assets/sfx/bark2.ogg": "b79424ee38", "assets/sfx/bark.ogg": "38de4444d8", "assets/sfx/birds.ogg": "2cf0449fe5", "assets/sfx/blower.ogg": "54b5cfc4e1", "assets/sfx/chainsaw.ogg": "d564a56f99", "assets/sfx/crickets.ogg": "afa8d33726", "assets/sfx/hedge.ogg": "b8b0b02fc0", "assets/sfx/hose.ogg": "c174e96a58", "assets/sfx/jet.ogg": "78f6a7cc99", "assets/sfx/mower_e.ogg": "6e0abb0f00", "assets/sfx/mower_p.ogg": "d55c89ef87", "assets/sfx/pull.ogg": "43f8a386c2", "assets/sfx/rain.ogg": "ae9a3730a3", "assets/sfx/rake.ogg": "2b07af3117", "assets/sfx/reel.ogg": "ae9cba0455", "assets/sfx/rider.ogg": "45fc178207", "assets/sfx/saw.ogg": "31c1e0e536", "assets/sfx/scoop.ogg": "321c44427a", "assets/sfx/scrape.ogg": "d38612104b", "assets/sfx/spade2.ogg": "4741559950", "assets/sfx/spade.ogg": "4feef2c1ca", "assets/sfx/split.ogg": "123cf3cd9d", "assets/sfx/start.ogg": "5479c15756", "assets/sfx/throw.ogg": "e66565c08c", "assets/sfx/trimmer.ogg": "c754ddacf2", "assets/sfx/washer.ogg": "46a2c66454", "assets/sfx/wind.ogg": "e90be1e43a" };
var av = (path) => {
  const k = path.replace(/^\.\//, "");
  return V[k] ? `${path}?v=${V[k]}` : path;
};

// web/save.ts
var CURRENT = "game.homestead";
var opfs = () => navigator.storage.getDirectory();
async function gz(b, mode) {
  const s = new Blob([b]).stream().pipeThrough(mode === "c" ? new CompressionStream("gzip") : new DecompressionStream("gzip"));
  return new Uint8Array(await new Response(s).arrayBuffer());
}
function pack(header, body) {
  const h = new TextEncoder().encode(JSON.stringify(header));
  const out = new Uint8Array(4 + h.length + body.length);
  new DataView(out.buffer).setUint32(0, h.length, true);
  out.set(h, 4);
  out.set(body, 4 + h.length);
  return out;
}
async function readFile(name) {
  try {
    const h = await (await opfs()).getFileHandle(name);
    return new Uint8Array(await (await h.getFile()).arrayBuffer());
  } catch {
    return null;
  }
}
async function writeFile(name, data) {
  const h = await (await opfs()).getFileHandle(name, { create: true });
  const w = await h.createWritable();
  await w.write(data);
  await w.close();
}

// web/worker.ts
var mod;
var game = null;
var canvas;
var bus;
var size = [1280, 720];
var paused = false;
var pausedAt = 0;
var frozen = false;
var hqFrames = -1;
var hqRestore = 1;
var dynres = false;
var cap = 60;
var baseQ = 1;
var curQ = 1;
var slowT = 0;
var fastT = 0;
var skip = false;
var hudT = 0;
var hudN = 0;
var dts = [];
var lastHour = -1;
var wasFF = false;
var last = 0;
var photoWanted = false;
var fetchedUntil = -1;
var fetching = false;
var post = (m, t) => self.postMessage(m, t ?? []);
var progress = (p, msg) => post({ t: "progress", p, msg });
async function rgba(url) {
  const blob = await (await fetch(new URL(url, import.meta.url))).blob();
  const bm = await createImageBitmap(blob, { colorSpaceConversion: "none", premultiplyAlpha: "none" });
  const cx = new OffscreenCanvas(bm.width, bm.height).getContext("2d", { willReadFrequently: true });
  cx.drawImage(bm, 0, 0);
  return { px: new Uint8Array(cx.getImageData(0, 0, bm.width, bm.height).data.buffer), size: bm.width };
}
var models = new Map;
function loadModel(name) {
  if (!models.has(name))
    models.set(name, Promise.all([fetch(new URL(av(`./assets/${name}.bin`), import.meta.url)).then((r) => r.arrayBuffer()), rgba(av(`./assets/${name}_albedo.jpg`)), rgba(av(`./assets/${name}_normal.jpg`))]).then(([bin, a, n]) => ({ bin: new Uint8Array(bin), albedo: a.px, normal: n.px, size: a.size })).catch((e) => (console.error(name + " assets:", e), null)));
  return models.get(name);
}
var ground = null;
function loadGround() {
  ground ??= Promise.all(["lawn", "gravel", "h"].map((n) => rgba(av(`./assets/ground_${n}.jpg`)))).then(([lawn, gravel, h]) => {
    for (let i = 0;i < h.px.length; i += 4) {
      lawn.px[i + 3] = h.px[i];
      gravel.px[i + 3] = h.px[i + 1];
    }
    return { lawn: lawn.px, gravel: gravel.px, size: lawn.size };
  }).catch((e) => (console.error("ground textures:", e), null));
  return ground;
}
async function boot(mt) {
  for (const m of ["dog", "house", "car"])
    loadModel(m);
  loadGround();
  const base = mt ? "./pkg-mt/" : "./pkg/";
  progress(0.02, "Downloading the engine");
  const r = await fetch(new URL(base + "homestead_bg.wasm", import.meta.url));
  const total = +(r.headers.get("content-length") || 0) || 12000000;
  const reader = r.body.getReader();
  const chunks = [];
  let got = 0;
  for (;; ) {
    const { done, value } = await reader.read();
    if (done)
      break;
    chunks.push(value);
    got += value.length;
    progress(0.02 + 0.18 * Math.min(got / total, 1), "Downloading the engine");
  }
  const bytes = new Uint8Array(got);
  let o = 0;
  for (const c of chunks)
    bytes.set(c, o), o += c.length;
  mod = await import(new URL(base + "homestead.js", import.meta.url).href);
  progress(0.22, "Compiling");
  await mod.default({ module_or_path: bytes });
  if (mt) {
    progress(0.25, "Starting worker threads");
    await mod.initThreadPool(Math.max(1, Math.min(navigator.hardwareConcurrency - 2, 4)));
  }
}
async function start(save, opts, elapsed, s) {
  if (game) {
    game.free();
    game = null;
  }
  game = await mod.Game.create(canvas, save ?? undefined, opts, progress);
  progress(0.88, "Building the house");
  const house = await loadModel("house");
  if (house)
    game.set_house_assets(house.bin, house.albedo, house.normal, house.size);
  progress(0.89, "Parking the car");
  const car = await loadModel("car");
  if (car)
    game.set_car_assets(car.bin, car.albedo, car.normal, car.size);
  progress(0.895, "Laying the lawn");
  const g = await loadGround();
  if (g)
    game.set_ground_textures(g.lawn, g.gravel, g.size);
  progress(0.9, "Fetching the dog");
  const dog = await loadModel("dog");
  if (dog)
    game.set_dog_assets(dog.bin, dog.albedo, dog.normal, dog.size);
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
async function saveTo(name, label = "") {
  if (!game)
    return;
  const now = Date.now();
  const body = await gz(game.save(now), "c");
  const header = { ...JSON.parse(game.header()), saved: now, label };
  if (name === CURRENT) {
    const old = await readFile(CURRENT);
    if (old)
      await writeFile("game.bak.homestead", old);
  }
  await writeFile(name, pack(header, body));
  post({ t: "saved", name });
}
function readInput() {
  const x = (i) => Atomics.exchange(bus, i, 0);
  const flags = Atomics.load(bus, 5), edges = x(6), tool = x(7);
  const input = new Float32Array([
    Atomics.load(bus, 3) / 1000,
    Atomics.load(bus, 4) / 1000,
    x(0) * 0.000001,
    x(1) * 0.000001,
    flags & 1,
    x(2),
    flags >> 1 & 1,
    flags >> 2 & 1,
    flags >> 3 & 1,
    tool - 1,
    edges & 1,
    edges >> 1 & 1,
    edges >> 2 & 1,
    edges >> 3 & 1,
    edges >> 4 & 1
  ]);
  return input;
}
function loop(t) {
  if (!game)
    return;
  requestAnimationFrame(loop);
  const dt = Math.min((t - last) / 1000, 0.1);
  last = t;
  if (paused)
    return;
  if (cap === 30 && (skip = !skip))
    return;
  const c0 = performance.now();
  game.frame(frozen ? 0 : dt, readInput(), size[0], size[1]);
  if (dynres && !frozen) {
    if (dt > 0.0185)
      slowT += dt, fastT = 0;
    else if (dt < 0.0155)
      fastT += dt, slowT = 0;
    if (slowT > 2 && curQ > 0)
      game.set_quality(--curQ), slowT = 0;
    if (fastT > 6 && curQ < baseQ)
      game.set_quality(++curQ), fastT = 0;
  }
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
      c.getContext("2d").putImageData(new ImageData(new Uint8ClampedArray(px), size[0], size[1]), 0, 0);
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
    dts = [];
    hudT = hudN = 0;
    if (hud.mode === 0 && !fetching && hud.hour >= fetchedUntil - 24)
      fetchWeather(hud.lat, hud.lon, hud.game_min);
    if (lastHour >= 0 && hud.hour !== lastHour && !hud.ff)
      saveTo(CURRENT);
    if (wasFF && !hud.ff)
      saveTo(CURRENT);
    lastHour = hud.hour;
    wasFF = hud.ff != null;
  }
}
async function fetchWeather(lat, lon, gameMin) {
  fetching = true;
  try {
    const day = Math.floor(gameMin / 1440);
    const iso = (d, yearShift = 0) => {
      const t = new Date(d * 86400000);
      t.setUTCFullYear(t.getUTCFullYear() - yearShift);
      return t.toISOString().slice(0, 10);
    };
    const now = new Date;
    const today = Math.floor(Date.UTC(now.getFullYear(), now.getMonth(), now.getDate()) / 86400000);
    const vars = "temperature_2m,precipitation,relative_humidity_2m,cloud_cover,wind_speed_10m,wind_gusts_10m,et0_fao_evapotranspiration,wind_direction_10m,soil_temperature_0cm,weather_code";
    let url;
    if (day - today >= -2 && day + 6 - today <= 15) {
      url = `https://api.open-meteo.com/v1/forecast?latitude=${lat}&longitude=${lon}&hourly=${vars}&timezone=auto&start_date=${iso(day)}&end_date=${iso(day + 6)}`;
    } else {
      let shift = 0;
      while (day + 6 - 365.25 * shift > today - 6)
        shift++;
      url = `https://archive-api.open-meteo.com/v1/archive?latitude=${lat}&longitude=${lon}&hourly=${vars}&timezone=auto&start_date=${iso(day, shift)}&end_date=${iso(day + 6, shift)}`;
    }
    const cache = await caches.open("open-meteo");
    let res = await cache.match(url);
    if (!res) {
      res = await fetch(url);
      if (!res.ok)
        throw new Error(`HTTP ${res.status}`);
      await cache.put(url, res.clone());
    }
    const j = await res.json();
    if (!j.hourly)
      throw new Error(j.reason || "no data");
    const h = j.hourly;
    const n = h.time.length;
    const data = new Float32Array(n * 10);
    const v = (x, s = 1) => x == null ? NaN : x * s;
    for (let i = 0;i < n; i++) {
      data.set([v(h.temperature_2m[i]), v(h.precipitation[i]), v(h.relative_humidity_2m[i], 0.01), v(h.cloud_cover[i], 0.01), v(h.wind_speed_10m[i]), v(h.wind_gusts_10m[i]), v(h.et0_fao_evapotranspiration[i]), v(h.wind_direction_10m?.[i]), v(h.soil_temperature_0cm?.[i]), v(h.weather_code?.[i])], i * 10);
    }
    game?.set_weather(day * 24, data);
    fetchedUntil = day * 24 + n;
  } catch (e) {
    console.warn("weather fetch failed; generator continues", e);
    fetchedUntil = Math.floor(gameMin / 60) + 6;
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
        if (m.on && !paused)
          pausedAt = Date.now();
        if (!m.on && paused && game) {
          game.catch_up(Date.now() - pausedAt);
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
        if (game)
          game.set_quality(curQ);
        break;
      case "call": {
        const v = game ? game[m.fn](...m.args ?? []) : null;
        post({ t: "ret", id: m.id, v });
        break;
      }
      case "input":
        for (const i of [0, 1, 2])
          bus[i] += m.v[i];
        bus[3] = m.v[3], bus[4] = m.v[4], bus[5] = m.v[5];
        bus[6] |= m.v[6];
        if (m.v[7])
          bus[7] = m.v[7];
        break;
    }
  } catch (e) {
    post({ t: "error", msg: String(e?.message ?? e), id: m.id });
  }
};
