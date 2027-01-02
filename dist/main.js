// web/assets.ts
var V = typeof { "assets/car_albedo.jpg": "1f921bca1b", "assets/car.bin": "bd4d94a28c", "assets/car_normal.jpg": "b3103eeced", "assets/dog_albedo.jpg": "7e10ea9b71", "assets/dog.bin": "d96e4d6048", "assets/dog_normal.jpg": "9b92bdbad5", "assets/ground_gravel.jpg": "31c14cb1c1", "assets/ground_h.jpg": "da708a9eb6", "assets/ground_lawn.jpg": "ea9a439486", "assets/house_albedo.jpg": "75325ba8e3", "assets/house.bin": "d6550cbf7c", "assets/house_normal.jpg": "bdda90c642", "assets/intro/car.jpg": "334aafee04", "assets/intro/dog.jpg": "1736959ad8", "assets/intro/dusk.jpg": "474bd7ca20", "assets/intro/garden.jpg": "e89ed06bdb", "assets/intro/night.jpg": "68d4f01538", "assets/intro/wash.jpg": "5a961f472c", "assets/intro/winter.jpg": "902ac34e0d", "assets/sfx/bark2.ogg": "b79424ee38", "assets/sfx/bark.ogg": "38de4444d8", "assets/sfx/birds.ogg": "2cf0449fe5", "assets/sfx/blower.ogg": "54b5cfc4e1", "assets/sfx/chainsaw.ogg": "d564a56f99", "assets/sfx/crickets.ogg": "afa8d33726", "assets/sfx/hedge.ogg": "b8b0b02fc0", "assets/sfx/hose.ogg": "c174e96a58", "assets/sfx/jet.ogg": "78f6a7cc99", "assets/sfx/mower_e.ogg": "6e0abb0f00", "assets/sfx/mower_p.ogg": "d55c89ef87", "assets/sfx/pull.ogg": "43f8a386c2", "assets/sfx/rain.ogg": "ae9a3730a3", "assets/sfx/rake.ogg": "2b07af3117", "assets/sfx/reel.ogg": "ae9cba0455", "assets/sfx/rider.ogg": "45fc178207", "assets/sfx/saw.ogg": "31c1e0e536", "assets/sfx/scoop.ogg": "321c44427a", "assets/sfx/scrape.ogg": "d38612104b", "assets/sfx/spade2.ogg": "4741559950", "assets/sfx/spade.ogg": "4feef2c1ca", "assets/sfx/split.ogg": "123cf3cd9d", "assets/sfx/start.ogg": "5479c15756", "assets/sfx/throw.ogg": "e66565c08c", "assets/sfx/trimmer.ogg": "c754ddacf2", "assets/sfx/washer.ogg": "46a2c66454", "assets/sfx/wind.ogg": "e90be1e43a" } === "undefined" ? {} : { "assets/car_albedo.jpg": "1f921bca1b", "assets/car.bin": "bd4d94a28c", "assets/car_normal.jpg": "b3103eeced", "assets/dog_albedo.jpg": "7e10ea9b71", "assets/dog.bin": "d96e4d6048", "assets/dog_normal.jpg": "9b92bdbad5", "assets/ground_gravel.jpg": "31c14cb1c1", "assets/ground_h.jpg": "da708a9eb6", "assets/ground_lawn.jpg": "ea9a439486", "assets/house_albedo.jpg": "75325ba8e3", "assets/house.bin": "d6550cbf7c", "assets/house_normal.jpg": "bdda90c642", "assets/intro/car.jpg": "334aafee04", "assets/intro/dog.jpg": "1736959ad8", "assets/intro/dusk.jpg": "474bd7ca20", "assets/intro/garden.jpg": "e89ed06bdb", "assets/intro/night.jpg": "68d4f01538", "assets/intro/wash.jpg": "5a961f472c", "assets/intro/winter.jpg": "902ac34e0d", "assets/sfx/bark2.ogg": "b79424ee38", "assets/sfx/bark.ogg": "38de4444d8", "assets/sfx/birds.ogg": "2cf0449fe5", "assets/sfx/blower.ogg": "54b5cfc4e1", "assets/sfx/chainsaw.ogg": "d564a56f99", "assets/sfx/crickets.ogg": "afa8d33726", "assets/sfx/hedge.ogg": "b8b0b02fc0", "assets/sfx/hose.ogg": "c174e96a58", "assets/sfx/jet.ogg": "78f6a7cc99", "assets/sfx/mower_e.ogg": "6e0abb0f00", "assets/sfx/mower_p.ogg": "d55c89ef87", "assets/sfx/pull.ogg": "43f8a386c2", "assets/sfx/rain.ogg": "ae9a3730a3", "assets/sfx/rake.ogg": "2b07af3117", "assets/sfx/reel.ogg": "ae9cba0455", "assets/sfx/rider.ogg": "45fc178207", "assets/sfx/saw.ogg": "31c1e0e536", "assets/sfx/scoop.ogg": "321c44427a", "assets/sfx/scrape.ogg": "d38612104b", "assets/sfx/spade2.ogg": "4741559950", "assets/sfx/spade.ogg": "4feef2c1ca", "assets/sfx/split.ogg": "123cf3cd9d", "assets/sfx/start.ogg": "5479c15756", "assets/sfx/throw.ogg": "e66565c08c", "assets/sfx/trimmer.ogg": "c754ddacf2", "assets/sfx/washer.ogg": "46a2c66454", "assets/sfx/wind.ogg": "e90be1e43a" };
var av = (path) => {
  const k = path.replace(/^\.\//, "");
  return V[k] ? `${path}?v=${V[k]}` : path;
};

// web/save.ts
var CURRENT = "game.homestead";
var isCheckpoint = (n) => n.startsWith("cp-") && n.endsWith(".homestead");
var opfs = () => navigator.storage.getDirectory();
async function gz(b, mode) {
  const s = new Blob([b]).stream().pipeThrough(mode === "c" ? new CompressionStream("gzip") : new DecompressionStream("gzip"));
  return new Uint8Array(await new Response(s).arrayBuffer());
}
function unpack(f) {
  const n = new DataView(f.buffer, f.byteOffset).getUint32(0, true);
  if (n > f.length - 4)
    throw new Error("not a save");
  return { header: JSON.parse(new TextDecoder().decode(f.subarray(4, 4 + n))), body: f.subarray(4 + n) };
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
async function removeFile(name) {
  await (await opfs()).removeEntry(name).catch(() => {});
}
async function listCheckpoints() {
  const out = [];
  for await (const name of (await opfs()).keys()) {
    if (!isCheckpoint(name))
      continue;
    const f = await readFile(name);
    try {
      if (f)
        out.push({ name, header: unpack(f).header });
    } catch {}
  }
  return out.sort((a, b) => (b.header.saved ?? 0) - (a.header.saved ?? 0));
}

// web/phone.ts
var esc = (s) => String(s ?? "").replace(/[&<>"]/g, (c) => `&#${c.charCodeAt(0)};`);
function plantRows(plants) {
  const groups = new Map;
  for (const pl of plants) {
    const k = `${pl[0]}|${pl[1]}`;
    const g = groups.get(k) ?? { n: 0, ripe: 0, pests: new Map };
    g.n++;
    if (pl[2] >= 0.95)
      g.ripe++;
    if (pl[4])
      g.pests.set(pl[4], (g.pests.get(pl[4]) ?? 0) + 1);
    groups.set(k, g);
  }
  const PEST = ["", "aphids", "slugs", "caterpillars", "birds", "rabbits"];
  return [...groups].map(([k, g]) => {
    const [name, stage] = k.split("|");
    const extra = [g.ripe ? `${g.ripe} ripe!` : "", ...[...g.pests].map(([p, n]) => `${PEST[p]} on ${n}`)].filter(Boolean).join(" · ");
    return `<div class="row"><span style="flex:1">${esc(name)}${g.n > 1 ? ` ×${g.n}` : ""}</span><span class="muted">${esc(stage)}${extra ? " · " + extra : ""}</span></div>`;
  }).join("");
}
var CSS = `
#phone { position: fixed; right: 3.5%; bottom: 4%; width: 354px; height: 760px; scale: var(--ps, 1); transform-origin: 100% 100%; background: linear-gradient(145deg, #2b2d31, #0c0d0f 40%, #1b1c1f);
  border-radius: 13% / 6.2%; padding: 11px; box-shadow: 0 30px 70px #000c, inset 0 0 0 2px #45474c, inset 0 0 0 4px #111; animation: ph-in .28s cubic-bezier(.2,.9,.3,1.1);
  font: 14px/1.35 -apple-system, "SF Pro Text", "Segoe UI", system-ui, sans-serif; color: #fff; overflow: visible; }
#phone.noanim, #phone.noanim .view { animation: none; }
@keyframes ph-in { from { transform: translateY(40%) scale(.9) rotate(4deg); opacity: 0 } }
#phone .scr { position: relative; width: 100%; height: 100%; border-radius: 11% / 5.3%; overflow: hidden; background: #000; }
#phone .wall { position: absolute; inset: 0; background: radial-gradient(120% 70% at 30% 0%, #ff8a5c 0%, #c2416a 35%, #3b2a6b 70%, #12122a 100%); background-size: cover; background-position: center; }
#phone .wall.photo::after { content: ""; position: absolute; inset: 0; background: linear-gradient(#0004, #0000 30%, #0007); }
#phone .island { position: absolute; top: 9px; left: 50%; transform: translateX(-50%); width: 31%; height: 26px; background: #000; border-radius: 20px; z-index: 5; }
#phone .island::after { content: ""; position: absolute; right: 12px; top: 8px; width: 10px; height: 10px; border-radius: 50%; background: radial-gradient(#2a3b6b, #070a14 60%); }
#phone .status { position: absolute; top: 0; left: 0; right: 0; height: 44px; display: flex; align-items: center; justify-content: space-between; padding: 6px 26px 0; z-index: 4; font-weight: 600; font-size: 14px; text-shadow: 0 1px 2px #0006; }
#phone .status .r { display: flex; gap: 5px; align-items: center; }
#phone .bat { width: 24px; height: 11px; border: 1.5px solid currentColor; border-radius: 3.5px; position: relative; padding: 1px; }
#phone .bat::after { content: ""; position: absolute; right: -4px; top: 3px; width: 2px; height: 4px; background: currentColor; border-radius: 0 1px 1px 0; }
#phone .bat i { display: block; height: 100%; background: currentColor; border-radius: 1.5px; }
#phone .home { position: absolute; inset: 44px 0 0; padding: 10px 16px 0; display: flex; flex-direction: column; }
#phone .clockw { text-align: center; margin: 8px 0 12px; text-shadow: 0 2px 8px #0005; }
#phone .clockw b { display: block; font-size: 64px; font-weight: 300; letter-spacing: -2px; line-height: 1; }
#phone .widgets { display: grid; grid-template-columns: 1fr 1fr; gap: 12px; margin-bottom: 14px; }
#phone .wdg { background: #ffffff26; backdrop-filter: blur(18px) saturate(1.4); border-radius: 20px; padding: 12px; min-height: 92px; cursor: pointer; box-shadow: inset 0 0 0 .5px #fff3; }
#phone .wdg .big { font-size: 30px; font-weight: 300; }
#phone .grid { display: grid; grid-template-columns: repeat(4, 1fr); gap: 16px 8px; }
#phone .app { display: flex; flex-direction: column; align-items: center; gap: 5px; cursor: pointer; background: none; border: 0; color: #fff; padding: 0; font: 11px system-ui; }
#phone .app:hover, #phone .app:focus-visible { background: none; outline: none; }
#phone .ico { position: relative; width: 56px; height: 56px; border-radius: 15px; display: grid; place-items: center; font-size: 29px; box-shadow: 0 3px 8px #0005, inset 0 1px 0 #fff4; transition: transform .1s; }
#phone .app:active .ico, #phone .app:hover .ico { transform: scale(.93); }
#phone .badge { position: absolute; top: -5px; right: -5px; min-width: 20px; height: 20px; padding: 0 5px; border-radius: 10px; background: #ff3b30; font: 600 12px/20px system-ui; text-align: center; box-shadow: 0 0 0 2px #0003; }
#phone .dock { margin-top: auto; margin-bottom: 26px; padding: 12px 10px; background: #ffffff2e; backdrop-filter: blur(22px) saturate(1.5); border-radius: 30px; display: grid; grid-template-columns: repeat(4, 1fr); }
#phone .dock .app > span:last-child { display: none; }
#phone * { scrollbar-width: none; } #phone *::-webkit-scrollbar { display: none; }
#phone button:hover, #phone button:focus-visible { outline: none; }
#phone .bar { position: absolute; bottom: 7px; left: 50%; transform: translateX(-50%); width: 36%; height: 5px; border-radius: 3px; background: #fffd; z-index: 6; cursor: pointer; }
#phone .view { position: absolute; inset: 0; background: #f2f2f7; color: #111; padding-top: 44px; display: flex; flex-direction: column; animation: ph-app .22s ease-out; z-index: 3; }
#phone .view.dark { background: #000; color: #fff; }
@keyframes ph-app { from { transform: scale(.85); opacity: 0; border-radius: 40px } }
#phone .view .status { color: #000; text-shadow: none; } #phone .view.dark .status { color: #fff; }
#phone .vh { display: flex; align-items: center; gap: 6px; padding: 4px 14px 8px; }
#phone .vh button { background: none; border: 0; color: #0a84ff; font: 17px system-ui; padding: 2px 4px; cursor: pointer; }
#phone .vh h2 { margin: 0; font-size: 26px; font-weight: 700; flex: 1; }
#phone .vb { flex: 1; overflow-y: auto; overflow-x: hidden; padding: 0 14px 44px; }
#phone .gt { width: 100%; border-collapse: collapse; font-size: 13px; line-height: 1.35; margin-top: 8px; }
#phone .gt td { padding: 6px 6px 6px 0; border-top: 1px solid #eee; vertical-align: top; }
#phone .gt td:first-child { width: 30%; }
#phone details.pc summary { cursor: pointer; list-style: none; }
#phone details.pc summary::after { content: "›"; float: right; color: #c7c7cc; transition: transform .2s; }
#phone details.pc[open] summary::after { transform: rotate(90deg); }
#phone .pc { background: #fff; border-radius: 14px; padding: 12px 14px; margin-bottom: 12px; box-shadow: 0 1px 2px #0001; }
#phone .view.dark .pc { background: #1c1c1e; }
#phone .muted { color: #8e8e93; font-size: 12px; }
#phone .row { display: flex; align-items: center; gap: 10px; padding: 10px 0; border-bottom: .5px solid #c6c6c8; }
#phone .row:last-child { border-bottom: 0; }
#phone .chk { flex: none; width: 24px; height: 24px; border-radius: 50%; border: 2px solid #c7c7cc; display: grid; place-items: center; font-size: 14px; color: #fff; cursor: default; background: none; padding: 0; }
#phone .chk.on { background: #34c759; border-color: #34c759; }
#phone .chk.man { cursor: pointer; border-color: #0a84ff; }
#phone .done .txt { text-decoration: line-through; color: #8e8e93; }
#phone .prog { height: 8px; border-radius: 4px; background: #e5e5ea; overflow: hidden; margin: 6px 0 2px; } #phone .prog i { display: block; height: 100%; background: linear-gradient(90deg, #34c759, #30d158); border-radius: 4px; transition: width .4s; }
#phone input, #phone select { background: #fff; color: #111; border: 1px solid #d1d1d6; border-radius: 10px; padding: 8px 10px; font: 15px system-ui; }
#phone .btn { background: #0a84ff; color: #fff; border: 0; border-radius: 12px; padding: 10px 16px; font: 600 15px system-ui; cursor: pointer; }
#phone .btn:hover { background: #2b95ff; outline: none; }
#phone .hours { display: flex; gap: 14px; overflow-x: auto; padding: 4px 0; } #phone .hours div { text-align: center; min-width: 38px; font-size: 13px; } #phone .hours b { display: block; font-size: 22px; margin: 4px 0; font-weight: 400; }
#phone .wx { background: linear-gradient(#3a7bd5, #5fa8e8); color: #fff; } #phone .wx.night { background: linear-gradient(#0f1c3f, #263a6b); } #phone .wx.rainy { background: linear-gradient(#4b5d73, #7b8ea3); }
#phone .wx .pc { background: #ffffff26; color: #fff; backdrop-filter: blur(10px); } #phone .wx .muted { color: #ffffffb0; } #phone .wx .vh h2 { display: none; } #phone .wx .vh button { color: #fff; }
#phone .range { flex: 1; height: 5px; border-radius: 3px; background: #ffffff33; position: relative; } #phone .range i { position: absolute; top: 0; bottom: 0; border-radius: 3px; background: linear-gradient(90deg, #8fd3fe, #ffd54f, #ff8a50); }
#phone .cork { background: #b98a5a radial-gradient(#0001 1px, transparent 1px) 0 0 / 6px 6px; } #phone .note { background: #fff8b0; color: #333; padding: 14px; margin: 14px 6px; box-shadow: 2px 4px 8px #0004; font: 14px/1.4 system-ui, sans-serif; position: relative; }
#phone .note::before { content: "\uD83D\uDCCC"; position: absolute; top: -12px; left: 46%; font-size: 20px; }
#phone .cal { display: grid; grid-template-columns: repeat(7, 1fr); gap: 2px; text-align: center; } #phone .cal div { padding: 6px 0; border-radius: 50%; aspect-ratio: 1; display: grid; place-items: center; font-size: 14px; position: relative; }
#phone .cal .today { background: #ff3b30; color: #fff; font-weight: 600; } #phone .cal .ev::after { content: ""; position: absolute; bottom: 2px; width: 5px; height: 5px; border-radius: 50%; background: #ff9500; }
#phone .ph { display: grid; grid-template-columns: repeat(3, 1fr); gap: 2px; } #phone .ph img { width: 100%; aspect-ratio: 1; object-fit: cover; cursor: pointer; }
#phone .ring { display: block; margin: 4px auto 8px; }
#phone .tabs { display: flex; gap: 6px; overflow-x: auto; margin: 0 -14px 12px; padding: 0 14px; }
#phone .tabs button { flex: none; border: 0; border-radius: 999px; padding: 6px 14px; font: 600 13px system-ui; background: #e5e5ea; color: #111; cursor: pointer; }
#phone .tabs button.on { background: #111; color: #fff; }
#phone .view.dark .tabs button { background: #2c2c2e; color: #fff; }
#phone .acts { display: flex; gap: 6px; margin-top: 8px; }
#phone .acts button { flex: 1; border: 0; border-radius: 10px; padding: 7px 4px; font: 600 12px system-ui; background: #e9f2ff; color: #0a84ff; cursor: pointer; }
#phone .acts button:hover { background: #d8e8ff; }
#phone input[type=checkbox] { appearance: none; flex: none; width: 44px; height: 26px; margin: 0; padding: 0; border: 0; border-radius: 13px; background: #e5e5ea; position: relative; cursor: pointer; transition: background .2s; vertical-align: middle; }
#phone input[type=checkbox]::after { content: ""; position: absolute; top: 2px; left: 2px; width: 22px; height: 22px; border-radius: 50%; background: #fff; box-shadow: 0 2px 4px #0003; transition: transform .2s; }
#phone input[type=checkbox]:checked { background: #34c759; } #phone input[type=checkbox]:checked::after { transform: translateX(18px); }
#phone .sel { font-size: 44px; font-weight: 200; border: 0; background: none; color: inherit; text-align: center; }
#phone .sel option { color: #111; }
#phone .banner { position: absolute; left: 10px; right: 10px; top: 46px; z-index: 8; padding: 12px 14px; border-radius: 18px; background: #f2f2f7f0; color: #111; backdrop-filter: blur(14px); box-shadow: 0 8px 24px #0004; font-size: 14px; animation: ph-ban 2.6s cubic-bezier(.33, 1, .68, 1) forwards; pointer-events: none; }
@keyframes ph-ban { 0% { transform: translateY(-140%); } 12%, 85% { transform: none; opacity: 1; } 100% { transform: translateY(-140%); opacity: 0; } }
#phone .flash { position: absolute; inset: 0; background: #fff; animation: ph-flash .4s forwards; z-index: 9; } @keyframes ph-flash { to { opacity: 0 } }
`;
var APPS = [
  { id: "Chores", ico: "✅", bg: "linear-gradient(135deg,#34c759,#1f9d48)" },
  { id: "Weather", ico: "⛅", bg: "linear-gradient(135deg,#4facfe,#2477d6)" },
  { id: "Mail", ico: "✉️", bg: "linear-gradient(135deg,#5ac8fa,#0a7aff)" },
  { id: "Calendar", ico: "\uD83D\uDCC5", bg: "linear-gradient(135deg,#fff,#e9e9ee)" },
  { id: "Photos", ico: "\uD83C\uDF3C", bg: "linear-gradient(135deg,#fff,#f1f1f4)" },
  { id: "Camera", ico: "\uD83D\uDCF7", bg: "linear-gradient(135deg,#8e8e93,#3a3a3c)" },
  { id: "Memories", ico: "\uD83D\uDCCC", bg: "linear-gradient(135deg,#c69c6d,#8b5e34)" },
  { id: "Clock", ico: "⏰", bg: "linear-gradient(135deg,#1c1c1e,#000)" },
  { id: "Shop", ico: "\uD83D\uDED2", bg: "linear-gradient(135deg,#ff2d55,#c21844)" },
  { id: "Bank", ico: "\uD83D\uDCB7", bg: "linear-gradient(135deg,#30d158,#0f7a35)" },
  { id: "Garden", ico: "\uD83E\uDD55", bg: "linear-gradient(135deg,#a2d149,#4f8a1b)" },
  { id: "Build", ico: "\uD83D\uDD28", bg: "linear-gradient(135deg,#ffcc00,#d68a00)" },
  { id: "Lawn", ico: "\uD83C\uDF31", bg: "linear-gradient(135deg,#34c759,#0a6b2b)" },
  { id: "Dog", ico: "\uD83D\uDC15", bg: "linear-gradient(135deg,#d6a36e,#8a5a2b)" },
  { id: "Radio", ico: "\uD83D\uDCFB", bg: "linear-gradient(135deg,#5e5ce6,#2c2a9e)" },
  { id: "Guide", ico: "\uD83D\uDCD6", bg: "linear-gradient(135deg,#f4a259,#c8553d)" }
];
var row = (...c) => `<tr>${c.map((x, i) => i ? `<td>${x}</td>` : `<td><b>${x}</b></td>`).join("")}</tr>`;
var GUIDE = [
  ["Start here", `<table class="gt">
    ${row("Move", "W A S D · Shift hurry · C crouch")}${row("Look", "click the view, then the mouse (or drag, or arrow keys)")}
    ${row("Use", "left mouse or Space")}${row("Adjust", "mouse wheel: tip, deck height, mode")}
    ${row("Tools", "hold Tab, or keys 1–9 and 0; H puts them away")}${row("Interact", "E: pick up, unpack, drain, weed, harvest")}
    ${row("Inspect", "hold F on anything: grime, grass, damage")}${row("Phone", "P · watch: hold Q")}</table>
    <p class="muted">Walk the lot and inspect things: jobs you spot go on Chores and tick themselves off when they're done. Sleep at the front door (Clock app).</p>`],
  ["Washing: what to use where", `<table class="gt">
    ${row("Driveway<br><span class=muted>concrete</span>", "Surface cleaner (R) for the open area; wand + yellow 15° for edges. Detergent for algae and oil, Degreaser on the oil patch, Efflorescence cleaner on white bloom. Seal when done. Red 0°: no closer than 50 cm.")}
    ${row("Patio<br><span class=muted>stone</span>", "Surface cleaner + Detergent. Shady, so algae regrows: Biocide and leave it 2–5 days. Red 0°: no closer than 55 cm.")}
    ${row("Car<br><span class=muted>paint</span>", "Wand, white 40° tip from 60 cm+ (green from 90 cm). Detergent first, rinse roof down. Never red or yellow. No surface cleaner.")}
    ${row("Fence, shed<br><span class=muted>softwood</span>", "White 40° from 30 cm or green from 60 cm. Detergent, or Biocide for algae. Hard jets fur the grain.")}
    ${row("Teak table", "White tip, or green from 50 cm. Detergent lifts the grey.")}
    ${row("Gutters", "Extension lance (R), aim up along the roof edge.")}</table>`],
  ["Grime: what it is, what shifts it", `<table class="gt">
    ${row("Dirt", "grey film", "Any tip. Comes straight off.")}
    ${row("Algae", "green, in shade", "Needs real pressure: Detergent first (3 min), a narrower tip close up, the surface cleaner or hot water. Biocide kills it over days.")}
    ${row("Oil", "dark patch", "Degreaser (2 min) or Detergent, then rinse. Hot water melts it.")}
    ${row("Mineral", "white bloom", "Only Efflorescence cleaner, then a hard rinse. Pressure alone never moves it.")}</table>
    <p class="muted">"% clean" counts a patch only when all four are gone. Hold F to see which are left.</p>`],
  ["Tips (nozzles)", `<table class="gt">
    ${row("\uD83D\uDD34 0°", "Pencil jet, full pressure. Stubborn spots on concrete only.")}
    ${row("\uD83D\uDFE1 15°", "Strong and narrow. Concrete and stone edges.")}
    ${row("\uD83D\uDFE2 25°", "The all-rounder for hard floors and walls.")}
    ${row("⚪ 40°", "Gentle and wide. Paint, wood, glass, rinsing.")}
    ${row("⚫ Soap", "Low pressure: puts on the chemical chosen with G. Doesn't clean.")}
    ${row("\uD83D\uDFE0 Turbo", "A spun 0° jet: fast on concrete, leaves swirls if you linger.")}</table>
    <p class="muted">Closer is stronger: halve the distance and the jet hits about four times harder. Too close and it etches, furs or strips; the prompt warns you.</p>`],
  ["Chemicals", `<table class="gt">
    ${row("How", "G picks it → wheel to the black soap tip → coat → wait for the timer → back to a cleaning tip → rinse.")}
    ${row("Detergent", "Algae, oil, general grime. Ready in ~3 min. Rinse within ~8 min (4 in heat) or it dries to a white residue.")}
    ${row("Degreaser", "Oil. Ready in ~2 min. Same rinse window.")}
    ${row("Efflorescence cleaner", "White mineral bloom. Ready in ~3 min, then rinse hard (surface cleaner, or yellow up close) within 20 min or the acid etches.")}
    ${row("Biocide", "Kills algae at the root over 2–5 days. No rinse: rain does it.")}
    ${row("Sealer", "On a clean, dry surface. Grime builds 4× slower for four months.")}</table>`],
  ["Washer kit", `<table class="gt">
    ${row("Wand", "The standard lance. The jet lands where you look.")}
    ${row("Surface cleaner", "Hood with spinning jets: fast, even, floors only.")}
    ${row("Extension lance", "Reaches high (gutters). Sways.")}
    ${row("Units", "V at the garage: electric 1,800 PSI, gas 3,100 PSI, hot-water. E at the garage drains the pump before frost.")}
    ${row("Hose", "25 m from the tap by the garage. A kink cuts the pressure.")}</table>`],
  ["Lawn", `<table class="gt">
    ${row("Mowing", "Never more than a third off at once: lower the deck in stages. Not when it's wet, frosty or below 5 °C.")}
    ${row("Bag or mulch", "G: bag the clippings for compost, or mulch them to feed the lawn.")}
    ${row("Sick patches", "One cause each: buried rubble, a leak, compaction, hunger, grubs, the dog. The Lawn app says what to test; the soil kit tests; the spade digs it out; reseed.")}
    ${row("Buried things", "Show in dry spells as brown patches, or where the dog paws. Probe (soil kit) → spade on the spot → E lifts it out → wheel to backfill → spreader, Grass seed. Finds go to Memories; show Ruth (west fence).")}
    ${row("Feeding", "Soil strips or the lab first. Low N: fertiliser. Acid: lime. Alkaline: sulfur. Spreader, straight overlapping lines.")}
    ${row("Care", "Aerate compacted ground, scarify thatch and moss, top-dress to level. Spring and autumn.")}
    ${row("Leaves", "Rake or blow, bag, compost. Left lying, they smother the grass.")}</table>`],
  ["Garden", `<table class="gt">
    ${row("Reading a bed", "Hold F on it: soil moisture, weeds, and the crop you're looking at (stage, health, pests).")}
    ${row("Watering", "Hose (7), aim at the bed. Under 25% is dry. Water at dawn. The greenhouse benches never get rain.")}
    ${row("Planting", "Seeds tool in a bed or on the greenhouse benches, a hand's width apart. Shop › Seeds lists each crop's months. Tender crops die in frost: greenhouse.")}
    ${row("Pests", "Slugs, aphids, caterpillars: empty hands, E on the plant (slug pellets clear a bed). Birds: Net. Rabbits: Fence (Garden app).")}
    ${row("Weeding", "Empty hands (H), face the bed, E. Mulch keeps weeds down.")}
    ${row("Greenhouse", "Vents open on warm days (E at the door), heater on frosty nights (Garden app).")}
    ${row("Compost", "Two parts browns (leaves) to one green (clippings). Turn it with E at the bays.")}
    ${row("Harvest", "E on a ripe plant. Sell at the roadside stand or cook.")}</table>`],
  ["Weather and seasons", `<table class="gt">
    ${row("Frost", "Drain the washer pump (washer out, E at the garage) or it cracks. Greenhouse heater on. Don't mow.")}
    ${row("Snow", "Shovel the front path and driveway, then grit. Two days snowed in and the council writes.")}
    ${row("Rain", "No washing (chemicals rinse off) or mowing (wet grass tears). Biocide likes it. Workbench day.")}
    ${row("Heatwave", "Water at dawn, raise the deck, wash early (detergent dries fast).")}
    ${row("Drought", "After three dry weeks: a hosepipe ban. No hose or washer until it rains.")}
    ${row("Storm", "Debris on the lawn (E to carry it to the compost), blocked gutters, cracked panes.")}
    ${row("Hurricane", "About two days without power: electric tools dead. Fallen trees need a chainsaw.")}
    ${row("Hail", "Cracks greenhouse panes. Replacements in the Shop.")}
    ${row("Winter", "Below 5 °C grass doesn't grow: leave the mower be.")}
    ${row("Night", "Hard to see grime. Sleep at the front door.")}</table>`],
  ["Around the lot", `<table class="gt">
    ${row("Workbench", "Behind the garage. Worn parts cause symptoms: clean, replace, sharpen, top up, adjust. A cracked pump is replaced here.")}
    ${row("Engines", "Petrol goes stale in a month: Fresh fuel or stabiliser. Winterise in November.")}
    ${row("Lights", "Ladder and an LED bulb; switch the outdoor circuit OFF at the panel under the carport first.")}
    ${row("Shop", "Orders arrive next morning as boxes on the driveway: E to unpack.")}
    ${row("Curb appeal", "How the neighbours see it from the road. Let it slide and the council writes, then fines.")}
    ${row("Sleep", "Front door, then Clock › Go to bed. The lot keeps living: grass grows, rain falls.")}</table>`]
];
var DOCK = ["Chores", "Shop", "Mail", "Camera"];
function wxIcon(h) {
  if (h.storm)
    return "⛈️";
  if (h.snow && h.rain > 0.05)
    return "\uD83C\uDF28️";
  if (h.rain > 2)
    return "\uD83C\uDF27️";
  if (h.rain > 0.1)
    return "\uD83C\uDF26️";
  if (h.cloud > 0.75)
    return "☁️";
  if (h.cloud > 0.35)
    return h.night ? "☁️" : "⛅";
  return h.night ? "\uD83C\uDF19" : "☀️";
}
function wxText(h) {
  if (h.storm)
    return "Thunderstorms";
  if (h.snow && h.rain > 0.05)
    return "Snow";
  if (h.rain > 2)
    return "Heavy rain";
  if (h.rain > 0.1)
    return "Showers";
  if (h.cloud > 0.75)
    return "Overcast";
  if (h.cloud > 0.35)
    return "Partly cloudy";
  return "Clear";
}
function makePhone(d) {
  const root = document.getElementById("phone");
  const style = document.createElement("style");
  style.textContent = CSS;
  document.head.append(style);
  const fit = () => root.style.setProperty("--ps", String(Math.min(1, innerHeight * 0.88 / 782, innerWidth * 0.45 / 376)));
  fit();
  addEventListener("resize", fit);
  let open = false;
  let app = "Home";
  let data = null;
  let mailOpen = null;
  let shopTab = "Tools";
  let photoView = null;
  const wallUrl = { url: "" };
  const photoUrls = [];
  async function refresh() {
    data = JSON.parse(await d.call("phone"));
  }
  const battery = () => {
    const [hh, mm] = String(data?.time ?? "12:00").split(":").map(Number);
    const h = hh + mm / 60;
    return Math.round(h < 7 ? 100 : Math.max(8, 100 - (h - 7) * 5.5));
  };
  const statusBar = () => `<div class="status"><span>${esc(data?.time ?? "")}</span><span class="r">
      <svg width="17" height="11" viewBox="0 0 17 11" fill="currentColor"><rect x="0" y="7" width="3" height="4" rx="1"/><rect x="4.5" y="5" width="3" height="6" rx="1"/><rect x="9" y="2.5" width="3" height="8.5" rx="1"/><rect x="13.5" y="0" width="3" height="11" rx="1"/></svg>
      <svg width="15" height="11" viewBox="0 0 15 11" fill="currentColor"><path d="M7.5 2.2c2.1 0 4 .8 5.5 2.1l1.1-1.2A9.5 9.5 0 0 0 7.5.6 9.5 9.5 0 0 0 .9 3.1L2 4.3a8 8 0 0 1 5.5-2.1Zm0 3.2c1.2 0 2.3.4 3.2 1.2l1.1-1.2a6.3 6.3 0 0 0-8.6 0l1.1 1.2c.9-.8 2-1.2 3.2-1.2Zm0 3.1-1.9 2 1.9 2 1.9-2-1.9-2Z"/></svg>
      <span class="bat"><i style="width:${battery()}%"></i></span></span></div>`;
  const badge = (id) => {
    const n = id === "Mail" ? d.hud().mail : id === "Chores" ? data?.chores.filter((c) => !c.done && !c.custom).length : 0;
    return n ? `<span class="badge">${n}</span>` : "";
  };
  const icon = (id) => {
    const a = APPS.find((x) => x.id === id);
    return `<button class="app" data-app="${a.id}" aria-label="${a.id}"><span class="ico" style="background:${a.bg}">${a.ico}${badge(a.id)}</span><span>${a.id}</span></button>`;
  };
  let lastBody = "";
  async function render(anim = true) {
    if (!open)
      return;
    await refresh();
    const wall = localStorage.getItem("hs-wallpaper");
    if (wall && !wallUrl.url) {
      const f = await readFile(wall);
      if (f)
        wallUrl.url = URL.createObjectURL(new Blob([f], { type: "image/png" }));
    }
    let body;
    if (app === "Home") {
      const g = data.chores.filter((c) => !c.custom);
      const done = g.filter((c) => c.done).length;
      body = `<div class="home">
        <div class="clockw"><span>${esc(data.dow)} ${esc(data.date.split(",")[0])}</span><b>${esc(data.time)}</b></div>
        <div class="widgets">
          <div class="wdg" data-app="Weather"><div class="muted" style="color:#fffc">${esc(data.place)}</div><div class="big">${wxIcon(data.now)} ${Math.round(data.now.t)}°</div><div>${wxText(data.now)}</div></div>
          <div class="wdg" data-app="Chores"><div class="muted" style="color:#fffc">Chores</div><div class="big">${g.length ? `${done}/${g.length}` : "✓"}</div><div>${g.length && done === g.length ? data.curb >= 70 ? "All done \uD83C\uDF89" : "Look around (F)" : g.length ? "jobs done today" : "Nothing known yet"}</div></div>
        </div>
        <div class="grid">${APPS.filter((a) => !DOCK.includes(a.id)).map((a) => icon(a.id)).join("")}</div>
        <div class="dock">${DOCK.map(icon).join("")}</div></div>`;
    } else
      body = await appView(app);
    const key = app + body;
    if (!anim && key === lastBody)
      return;
    lastBody = key;
    root.classList.toggle("noanim", !anim);
    root.innerHTML = `<div class="scr"><div class="wall${wallUrl.url ? " photo" : ""}" style="${wallUrl.url ? `background-image:url(${wallUrl.url})` : ""}"></div><div class="island"></div>${app === "Home" ? statusBar() : ""}${body}<div class="bar" title="Home"></div></div>`;
    wire();
  }
  function view(title, inner, cls = "") {
    return `<div class="view ${cls}">${statusBar()}<div class="vh"><button data-back>‹ Back</button><h2>${esc(title)}</h2></div><div class="vb">${inner}</div></div>`;
  }
  const ring = (v) => {
    const s = Math.round(v), r = 22, c = 2 * Math.PI * r, col = s > 75 ? "#34c759" : s > 50 ? "#ff9f0a" : "#ff3b30";
    return `<svg width="56" height="56" viewBox="0 0 56 56" style="flex:none"><circle cx="28" cy="28" r="${r}" fill="none" stroke="#e5e5ea" stroke-width="6"/><circle cx="28" cy="28" r="${r}" fill="none" stroke="${col}" stroke-width="6" stroke-linecap="round" stroke-dasharray="${c * s / 100} ${c}" transform="rotate(-90 28 28)"/><text x="28" y="33" text-anchor="middle" font-size="15" font-weight="700" fill="#111">${s}</text></svg>`;
  };
  async function appView(a) {
    const p = data;
    if (a === "Chores") {
      const g = p.chores.filter((c) => !c.custom);
      const done = g.filter((c) => c.done).length;
      const all = g.length > 0 && done === g.length;
      const rows = (list) => list.map((c) => `<div class="row ${c.done ? "done" : ""}"><button class="chk ${c.done ? "on" : ""} ${c.custom ? "man" : ""}" ${c.custom ? `data-tog="${c.i}"` : 'title="Ticks itself off when the job is done"'} aria-label="${c.done ? "done" : "to do"}">${c.done ? "✓" : ""}</button>
          <span class="txt" style="flex:1">${esc(c.text)}</span>${c.done ? `<span class="muted">${esc(c.done)}</span>` : ""}${c.custom || c.done ? `<button class="chk" data-del="${c.i}" title="Remove" style="border:0;color:#c7c7cc">✕</button>` : ""}</div>`).join("");
      return view("Chores", `
        ${all && p.curb >= 70 ? `<div class="pc" style="background:linear-gradient(135deg,#34c759,#30b0c7);color:#fff"><b style="font-size:18px">All done for today \uD83C\uDF89</b><div>The neighbours rate the place ${Math.round(p.curb)}/100.</div></div>` : ""}
        ${all && p.curb < 70 ? `<div class="pc" style="background:#eef6ff"><b>Nothing else on the list yet</b><div class="muted">The neighbours only rate the place ${Math.round(p.curb)}/100. Walk the lot and hold F on things to find the jobs.</div></div>` : ""}
        <div class="pc" style="display:flex;align-items:center;gap:14px">${ring(p.curb)}<div><b>Curb appeal</b><div class="muted">How the neighbours see the place. Worst: ${p.items.slice(0, 3).map((x) => esc(x[0].toLowerCase())).join(", ")}</div></div></div>
        <div class="pc"><b>Today</b> <span class="muted">· ${done} of ${g.length} done</span><div class="prog"><i style="width:${g.length ? 100 * done / g.length : 0}%"></i></div>
          ${g.length ? rows(g) : `<p class="muted">Walk the lot and inspect things (F) — jobs you spot land here and tick themselves off when they're done.</p>`}</div>
        ${p.alerts.length ? `<div class="pc" style="background:#fff4e5"><b>⚠️ Heads-up</b>${p.alerts.map((x) => `<div>${esc(x)}</div>`).join("")}</div>` : ""}
        <div class="pc"><b>My list</b>${rows(p.chores.filter((c) => c.custom))}
          <form data-add style="display:flex;gap:8px;margin-top:8px"><input name="t" placeholder="Add a to-do…" maxlength="80" style="flex:1"><button class="btn">Add</button></form></div>`);
    }
    if (a === "Weather") {
      const n = p.now;
      const cls = n.night ? "night" : n.rain > 0.1 || n.cloud > 0.75 ? "rainy" : "";
      const lo = Math.min(...p.forecast.map((f) => f.tmin)), hi = Math.max(...p.forecast.map((f) => f.tmax));
      return view("Weather", `
        <div style="text-align:center;margin:6px 0 18px"><div style="font-size:22px">${esc(p.place)}</div><div style="font-size:76px;font-weight:200;line-height:1">${Math.round(n.t)}°</div>
          <div>${wxText(n)}</div><div class="muted">Wind ${Math.round(n.wind)} km/h · Humidity ${Math.round(n.rh * 100)}%</div></div>
        ${p.alerts.length ? `<div class="pc">⚠️ ${p.alerts.map(esc).join("<br>⚠️ ")}</div>` : ""}
        <div class="pc"><div class="muted">NEXT 12 HOURS</div><div class="hours">${p.hourly.map((h, i) => `<div>${i ? esc(h.h.slice(0, 2)) : "Now"}<b>${wxIcon(h)}</b>${Math.round(h.t)}°</div>`).join("")}</div></div>
        <div class="pc"><div class="muted">7-DAY FORECAST</div>${p.forecast.map((f, i) => `<div class="row" style="border-color:#ffffff33"><span style="width:52px">${i ? esc(f.day) : "Today"}</span><span style="width:26px">${f.snow > 0.5 ? "\uD83C\uDF28️" : f.rain > 5 ? "\uD83C\uDF27️" : f.rain > 0.5 ? "\uD83C\uDF26️" : "☀️"}</span>
          <span style="width:30px;text-align:right" class="muted">${Math.round(f.tmin)}°</span><span class="range"><i style="left:${(f.tmin - lo) / Math.max(hi - lo, 1) * 100}%;right:${100 - (f.tmax - lo) / Math.max(hi - lo, 1) * 100}%"></i></span><span style="width:30px">${Math.round(f.tmax)}°</span></div>`).join("")}</div>
        <p class="muted" style="text-align:center">${p.mode === 0 ? "Weather data by Open-Meteo.com (CC BY 4.0)" : "Forecast from the climate preset"}</p>`, `wx ${cls}`);
    }
    if (a === "Mail") {
      if (mailOpen != null) {
        const m = p.mail.find((x) => x.i === mailOpen);
        if (m)
          return view("Mail", `<div class="pc"><b style="font-size:18px">${esc(m.subject)}</b><div class="muted">From ${esc(m.from)} · ${esc(m.date)}</div><p style="white-space:pre-line">${esc(m.body)}</p></div>`);
      }
      return view("Inbox", p.mail.length ? `<div class="pc">${p.mail.map((m) => `<div class="row" data-mail="${m.i}" style="cursor:pointer"><span style="width:10px;color:#0a84ff">${m.read ? "" : "●"}</span><span style="flex:1"><b>${esc(m.from)}</b> <span class="muted" style="float:right">${esc(m.date)}</span><br>${m.read ? esc(m.subject) : `<b>${esc(m.subject)}</b>`}<br><span class="muted">${esc(m.body.slice(0, 60))}…</span></span></div>`).join("")}</div>` : `<p class="muted">No mail. The postman comes most mornings.</p>`);
    }
    if (a === "Memories") {
      const st = p.story;
      const goals = ["Grow the Hale tomato from the found seeds", "Replant Mary's 1960s rose bed", "Rebuild the 1920s glasshouse"];
      const byEra = [0, 1, 2].map((e) => st.found.filter((f) => f.era === e));
      const titleOf = (i) => st.found.find((f) => f.i === i)?.title;
      return view("Memory board", `<div class="note" style="background:#fff">\uD83E\uDDF5 ${st.found.length} of ${st.total} found${st.ended ? " · the story is complete" : ""}<br>${goals.map((g, k) => `${st.goals[k] ? "✅" : "⬜"} ${g}`).join("<br>")}</div>` + byEra.map((fs, e) => `<div style="color:#fff;font:600 13px system-ui;margin:16px 6px 0;text-shadow:0 1px 2px #000">${esc(st.eras[e])}</div>` + (fs.length ? fs.map((f, i) => `<div class="note" style="transform:rotate(${f.i * 37 % 7 - 3}deg)"><b>${esc(f.title)}</b> <span style="font-size:11px;color:#777">${esc(f.day)}</span><br>${esc(f.text)}${f.links.filter(titleOf).length ? `<div style="font-size:11px;color:#a33;margin-top:6px">\uD83E\uDDF5 linked to ${f.links.filter(titleOf).map((l) => esc(titleOf(l))).join(", ")}</div>` : ""}</div>`).join("") : `<div class="note" style="opacity:.6">Nothing from this era yet.</div>`)).join(""), "cork");
    }
    if (a === "Shop") {
      const cat = JSON.parse(await d.call("shop_catalogue"));
      const cats = ["Tools", "Lawn", "Garden", "Build", "Home", "Seeds", "Used", "Orders"];
      const tab = shopTab;
      let body = "";
      if (tab === "Seeds")
        body = cat.seeds.map((x) => `<div class="row"><span style="flex:1">${esc(x[1])} <span class="muted">${esc(x[3])}</span></span><span>£${x[2].toFixed(2)}</span><button class="btn" data-seed="${x[0]}" style="padding:4px 10px">Buy</button></div>`).join("");
      else if (tab === "Used")
        body = p.eco.market.length ? p.eco.market.map((x, k) => `<div class="row"><span style="flex:1">Used ${esc(x[0])}<br><span class="muted">worn; may hide a fault</span></span><span>£${x[1].toFixed(0)}</span><button class="btn" data-used="${k}" style="padding:4px 10px">Buy</button></div>`).join("") : `<p class="muted">Nothing listed today.</p>`;
      else if (tab === "Orders")
        body = (p.eco.orders.length ? p.eco.orders.map((o) => `<div class="row"><span style="flex:1">${esc(o[0])} × ${o[1]}</span><span class="muted">arrives tomorrow morning</span></div>`).join("") : `<p class="muted">No orders on the way. Deliveries land on the driveway; walk up and press E.</p>`) + `<b>In the shed and pantry</b>` + p.eco.inv.map((x) => `<div class="row"><span style="flex:1">${esc(x[0])}</span><span>${(+x[1]).toFixed(x[1] % 1 ? 1 : 0)}</span></div>`).join("");
      else
        body = cat.items.filter((x) => x[2] === tab).map((x) => `<div class="row"><span style="flex:1">${esc(x[1])}${x[4] > 0 ? ` <span class="muted">(have ${(+x[4]).toFixed(x[4] % 1 ? 1 : 0)})</span>` : ""}</span><span>£${x[3].toFixed(2)}</span><button class="btn" data-buy="${x[0]}" style="padding:4px 10px">Buy</button></div>`).join("");
      return view("Shop", `<div class="tabs">${cats.map((c) => `<button data-tab="${c}" class="${c === tab ? "on" : ""}">${c}</button>`).join("")}</div>
        <div class="muted" style="margin:-4px 2px 10px">${p.eco.on ? `Balance £${p.eco.balance.toFixed(2)} · delivery £4.95 · arrives tomorrow` : "Zen: everything is free"}</div><div class="pc">${body}</div>`);
    }
    if (a === "Bank") {
      const e = p.eco;
      return view("Bank", `<div class="pc" style="background:linear-gradient(135deg,#0f7a35,#30d158);color:#fff"><div>Current account</div><div style="font-size:34px;font-weight:700">${e.on ? `£${e.balance.toFixed(2)}` : "Zen mode"}</div><div>Salary every Friday · bills quarterly · property tax monthly</div></div>
        <div class="pc"><b>Yard of the Month</b><div>Dave across the hedge: ${e.rival[0].toFixed(0)} · you: ${p.curb.toFixed(0)}</div><div class="muted">Months you've won: ${e.rival[2]} · relationship ${(e.rival[1] * 100).toFixed(0)}%${e.rival[3] ? " · the sign is on YOUR lawn \uD83C\uDFC6" : ""}</div></div>
        <div class="pc"><b>Recent transactions</b>${e.ledger.map((l) => `<div class="row"><span style="flex:1">${esc(l[1])}</span><span style="color:${l[2] < 0 ? "#ff3b30" : "#34c759"}">${l[2] < 0 ? "−" : "+"}£${Math.abs(l[2]).toFixed(2)}</span></div>`).join("") || `<p class="muted">Nothing yet.</p>`}</div>`);
    }
    if (a === "Garden") {
      const g = p.garden;
      const gh = g.gh;
      return view("Garden", `
        <div class="pc"><b>Greenhouse</b> ${gh.t.toFixed(1)}°C · humidity ${(gh.rh * 100).toFixed(0)}%${gh.mildew > 0.3 ? " · ⚠ mildew risk" : ""}${gh.broken_panes ? ` · ${gh.broken_panes} cracked panes` : ""}
          ${[["vents", "Vents", gh.vents], ["heater", "Heater", gh.heater], ["auto", "Auto vents", gh.auto_vents]].map(([k, t, on]) => `<label class="row" style="cursor:pointer"><span style="flex:1">${t}</span><input type="checkbox" data-gh="${k}" ${on ? "checked" : ""}></label>`).join("")}</div>
        <div class="pc"><b>Compost</b> ${g.compost.greens.toFixed(0)} kg greens · ${g.compost.browns.toFixed(0)} kg browns · ${g.compost.done.toFixed(0)} kg ready · ${g.compost.heat.toFixed(0)}°C
          <div class="muted">Aim for about two parts browns (leaves) to one part greens (clippings). Turn it at the bins (E).</div></div>
        ${g.beds.map((b) => `<div class="pc"><b>${esc(b.name)}</b> <span class="muted">soil ${(b.moist * 100).toFixed(0)}% · weeds ${(b.weeds * 100).toFixed(0)}%${b.mulch > 0.2 ? " · mulched" : ""}</span>
          ${plantRows(b.plants) || `<div class="muted">Empty — plant with the seeds tool.</div>`}
          <div class="acts"><button data-mulch="${b.i}">Mulch</button><button data-comp="${b.i}">Compost</button><button data-net="${b.i}">Net</button><button data-fence="${b.i}">Fence</button></div></div>`).join("")}
        ${g.sprinklers.length ? `<div class="pc"><b>Sprinkler timers</b>${g.sprinklers.map((sp) => `<div class="row">#${sp[0]} start <input type="number" min="0" max="23" value="${sp[1]}" data-sph="${sp[0]}" style="width:3.5em">:00 for <input type="number" min="0" max="240" value="${sp[2]}" data-spm="${sp[0]}" style="width:4em"> min <label><input type="checkbox" data-spon="${sp[0]}" ${sp[3] ? "checked" : ""}> on</label></div>`).join("")}<div class="muted">Water in the morning: evening watering breeds fungus.</div></div>` : ""}
        ${g.robot[0] ? `<div class="pc"><b>Robot mower</b> <button class="btn" data-robot style="padding:3px 8px">Start schedule (every other evening)</button></div>` : ""}
        <div class="pc"><b>Basket</b> ${g.produce.length ? g.produce.map((x) => `${x[1].toFixed(1)} kg ${esc(x[0])} (${(x[2] * 100).toFixed(0)}%)`).join(", ") + ` — sell at the stand by the road (E)` : `<span class="muted">empty</span>`}</div>
        <div class="pc"><b>Seeds</b> ${g.seeds.map((x) => `${esc(x[0])} ×${x[1]}`).join(", ") || "none"}</div>`);
    }
    if (a === "Build") {
      const ITEMS = [["bed", "Raised bed", 85], ["gravel", "Gravel path", 40], ["stones", "Stepping stones", 30], ["fence", "Fence panel", 45], ["sprinkler", "Sprinkler", 25], ["drip", "Drip line", 20], ["pathlight", "Path light", 18], ["bench", "Bench", 140], ["butt", "Rain butt", 55], ["pond", "Wildlife pond", 160], ["apple", "Apple sapling", 28], ["pear", "Pear sapling", 30], ["plum", "Plum sapling", 30], ["bin", "Compost bin", 45], ["potty", "Dog gravel potty", 35], ["birdhouse", "Birdhouse (built)", 0], ["firering", "Stone fire ring", 60], ["grill", "Gas grill", 320], ["kettle", "Charcoal kettle", 120], ["smoker", "Offset smoker", 450], ["picnic", "Picnic table (built)", 0], ["strings", "String lights", 35], ["planter", "Planter (built)", 0], ["doghouse", "Dog house (built)", 0]];
      const PRJ = [["deck", "Back deck extension"], ["pergola", "Pergola"], ["fence", "New fence line"], ["pad", "Concrete workshop pad"], ["glasshouse", "Rebuild the 1920s glasshouse"]];
      const REF = [["seal", "Driveway sealcoat"], ["stain_fence", "Fence stain"], ["paint_door", "Garage door repaint"]];
      return view("Build", `<div class="pc"><b>Place</b> <span class="muted">choose, then walk to the spot: left-click places, wheel rotates, Esc cancels. Labour takes in-game time.</span>
          ${ITEMS.map((x) => `<div class="row"><span style="flex:1">${esc(x[1])}</span><span>${x[2] ? `£${x[2]}` : ""}</span><button class="btn" data-place="${x[0]}" style="padding:3px 10px">Place</button></div>`).join("")}</div>
        <div class="pc"><b>Projects</b> <span class="muted">materials by delivery; work each stage on site (E); concrete must cure dry</span>
          ${p.life.projects.map((pr) => `<div class="row"><span style="flex:1"><b>${esc(pr.name)}</b><br><span class="muted">${pr.stage < pr.stages.length ? `Stage ${pr.stage + 1}/${pr.stages.length}: ${esc(pr.stages[pr.stage][0])} — tool: ${esc(pr.stages[pr.stage][1])}${pr.stages[pr.stage][2].length ? ", needs " + pr.stages[pr.stage][2].map((m) => `${m[1]}× ${esc(m[0])}`).join(", ") : ""}${pr.cure > 0 ? ` · curing ${pr.cure.toFixed(0)} h` : ""}` : "Finished ✓"}</span></span></div>`).join("")}
          ${PRJ.filter((x) => !p.life.projects.some((q) => q.kind === x[0])).map((x) => `<div class="row"><span style="flex:1">${esc(x[1])}</span><button class="btn" data-proj="${x[0]}" style="padding:3px 10px">Plan</button></div>`).join("")}</div>
        <div class="pc"><b>Refinishing</b> <span class="muted">wash first, needs dry weather and the material</span>${REF.map((x) => `<div class="row"><span style="flex:1">${esc(x[1])}</span><button class="btn" data-ref="${x[0]}" style="padding:3px 10px">Do it</button></div>`).join("")}</div>`);
    }
    if (a === "Lawn") {
      const h = p.lawn.here;
      return view("Lawn", `<div class="pc"><b>Where you're standing</b>${h ? `<div>Moisture ${(h.moist * 100).toFixed(0)}% · N ${(h.n * 40).toFixed(0)} ppm · pH ${h.ph.toFixed(1)} · compaction ${(h.comp * 100).toFixed(0)}% · shade ${(h.shade * 100).toFixed(0)}% of the day${h.weed ? ` · ${esc(h.weed)}` : ""}</div>${h.causes.length ? `<div style="color:#ff3b30">Suspected: ${h.causes.map(esc).join(", ")}</div>` : `<div class="muted">Nothing wrong you can measure here.</div>`}` : "Off the lot"}</div>
        <div class="pc"><b>Reading a patch</b><div class="muted">Every yellow patch has one physical cause. Read the shape, then use the soil kit (wheel cycles the tool): the probe for buried rubble, slabs and objects; the moisture meter for leaks; the penetrometer for compaction; test strips or a lab test for nutrients and pH; a turf pull for grubs. Then dig it out with the spade, backfill, and reseed.</div></div>
        <div class="pc"><b>Lab tests</b> ${p.lawn.lab ? `${p.lawn.lab} sample(s) at the lab — results by mail` : "none pending"}</div>`);
    }
    if (a === "Dog") {
      const dg = p.life.dog;
      if (!dg)
        return view("Dog", `<p class="muted">No dog yet. (New games let you pick one.)</p>`);
      const bar = (v, good) => `<div class="prog"><i style="width:${(good ? v : 1 - v) * 100}%"></i></div>`;
      return view(dg.name, `<div class="pc" style="text-align:center"><div style="font-size:64px">\uD83D\uDC15</div><b>${esc(dg.name)}</b> · ${esc(dg.breed)}<div class="muted">${esc(dg.state)} · ${esc(dg.mood)}</div></div>
        <div class="pc">Fed${bar(dg.hunger, false)}Water${bar(dg.thirst, false)}Energy${bar(dg.energy, true)}Bond${bar(dg.bond, true)}Clean${bar(dg.dirt, false)}</div>
        <div class="pc"><button class="btn" data-ball>Throw the ball (B)</button> <button class="btn" data-rename="${esc(dg.name)}">Rename</button><div class="muted" style="margin-top:6px">Bowls are by the back door (E). Bath: the hose on its gentle setting. A gravel potty area (Build) stops the yellow spots. If ${esc(dg.name)} paws at the lawn, something may be buried there.</div></div>`);
    }
    if (a === "Guide")
      return view("Guide", `<p class="muted" style="margin:0 4px 10px">Everything the tips told you, in one place.</p>` + GUIDE.map(([t, h]) => `<details class="pc"><summary><b>${t}</b></summary>${h}</details>`).join(""));
    if (a === "Radio") {
      const [on, ch] = p.life.radio;
      const CH = ["Rock 98", "Country Gold", "Classic Hits", "Chill FM", "SportsTalk 1210"];
      return view("Radio", `<div class="pc" style="text-align:center"><div style="font-size:54px">\uD83D\uDCFB</div><b>${on ? esc(CH[ch]) : "Off"}</b><div class="muted">The bulletin reads the real forecast and warnings.</div></div>
        <div class="pc">${CH.map((c, k) => `<div class="row"><span style="flex:1">${esc(c)}</span><button class="btn" data-radio="${k}" style="padding:3px 10px">${on && ch === k ? "On air" : "Tune"}</button></div>`).join("")}<button class="btn" data-radio="-1" style="margin-top:8px;background:#8e8e93">Switch off</button></div>`, "dark");
    }
    if (a === "Clock") {
      return view("Alarm", `<div class="pc" style="text-align:center"><div class="muted">WAKE ME AT</div>
        <select id="ph-wake" class="sel">${[4, 5, 6, 7, 8, 9, 10, 11].map((h) => `<option value="${h}" ${h === 6 ? "selected" : ""}>${String(h).padStart(2, "0")}:00</option>`).join("")}</select>
        <p><button class="btn" id="ph-sleep" style="width:100%">\uD83C\uDF19 Go to bed</button></p><p id="ph-sleepmsg" style="color:#ff3b30"></p>
        <div class="muted">You sleep in the house — stand at the front door. Time passes in a time-lapse and the lot keeps living: rain falls, grass grows, things get grubby.</div></div>`, "dark");
    }
    if (a === "Calendar") {
      const [, mon, yr] = p.date.split(",")[0].split(" ");
      const dayNum = +p.date.split(" ")[0];
      const monthIdx = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"].indexOf(mon);
      const first = new Date(Date.UTC(+yr, monthIdx, 1));
      const days = new Date(Date.UTC(+yr, monthIdx + 1, 0)).getUTCDate();
      const lead = (first.getUTCDay() + 6) % 7;
      const evDays = new Set;
      for (const e of p.weather.events)
        for (let k = 0;k < Math.ceil(e.days); k++) {
          const dt = new Date((e.start_day + k) * 86400000);
          if (dt.getUTCMonth() === monthIdx)
            evDays.add(dt.getUTCDate());
        }
      const cells = Array(lead).fill("<div></div>").concat(Array.from({ length: days }, (_, i) => `<div class="${i + 1 === dayNum ? "today" : ""} ${evDays.has(i + 1) ? "ev" : ""}">${i + 1}</div>`));
      return view(`${mon} ${yr}`, `<div class="pc"><div class="cal">${["M", "T", "W", "T", "F", "S", "S"].map((x) => `<div class="muted">${x}</div>`).join("")}${cells.join("")}</div></div>
        <div class="pc"><b>Coming up</b>${p.forecast.slice(0, 5).map((f, i) => `<div class="row"><span style="width:60px">${i ? esc(f.day) : "Today"}</span><span>${f.snow > 0.5 ? "\uD83C\uDF28️ Snow" : f.rain > 5 ? "\uD83C\uDF27️ Wet day" : f.gust > 60 ? "\uD83D\uDCA8 Gales" : f.tmax > 28 ? "\uD83D\uDD25 Hot" : f.tmin < 0 ? "❄️ Frost" : "\uD83D\uDE42 Fair"}</span><span class="muted" style="margin-left:auto">${Math.round(f.tmin)}–${Math.round(f.tmax)}°</span></div>`).join("")}
        ${p.weather.events.filter((e) => e.start_day + e.days >= p.weather.today).map((e) => `<div class="row"><span style="width:60px">${esc(e.date)}</span><span>\uD83D\uDDD3️ ${esc(e.name)} · ${e.days} days</span></div>`).join("")}</div>
        ${p.log.length ? `<div class="pc"><b>Recently</b>${p.log.slice(0, 12).map((x) => `<div class="row"><span>${esc(x)}</span></div>`).join("")}</div>` : ""}`);
    }
    if (a === "Photos") {
      photoUrls.splice(0).forEach((u) => URL.revokeObjectURL(u));
      const url = (f) => (photoUrls.push(URL.createObjectURL(new Blob([f], { type: "image/png" }))), photoUrls.at(-1));
      if (photoView) {
        const f = await readFile(photoView);
        const src = f ? url(f) : "";
        return view("Photo", `<img src="${src}" style="width:100%;border-radius:12px"><p style="display:flex;gap:8px"><a class="btn" href="${src}" download="${esc(photoView)}" style="text-decoration:none;flex:1;text-align:center">Download</a><button class="btn" data-wall>Wallpaper</button><button class="btn" data-delphoto style="background:#ff3b30">Delete</button></p>`, "dark");
      }
      const names = [];
      for await (const n of (await opfs()).keys())
        if (/^photo-\d+\.png$/.test(n))
          names.push(n);
      names.sort().reverse();
      const thumbs = [];
      for (const n of names.slice(0, 60)) {
        const f = await readFile(n);
        if (f)
          thumbs.push(`<img data-photo="${n}" src="${url(f)}" alt="photo">`);
      }
      return view("Photos", names.length ? `<div class="ph">${thumbs.join("")}</div><p class="muted" style="text-align:center">${names.length} photos</p>` : `<p class="muted">No photos yet. Open Camera, or press K any time.</p>`);
    }
    return view(a, "");
  }
  function wire() {
    root.querySelectorAll("[data-app]").forEach((el) => el.onclick = () => go(el.dataset.app));
    root.querySelector(".bar").onclick = () => go("Home");
    root.querySelector("[data-back]")?.addEventListener("click", back);
    root.querySelectorAll("[data-tog]").forEach((el) => el.onclick = async () => (await d.call("chore_toggle", +el.dataset.tog), render()));
    root.querySelectorAll("[data-del]").forEach((el) => el.onclick = async () => (await d.call("chore_remove", +el.dataset.del), render()));
    const add = root.querySelector("[data-add]");
    if (add)
      add.onsubmit = async (e) => {
        e.preventDefault();
        await d.call("chore_add", add.elements.namedItem("t").value);
        render();
      };
    root.querySelectorAll("[data-mail]").forEach((el) => el.onclick = async () => {
      mailOpen = +el.dataset.mail;
      await d.call("mail_read", mailOpen);
      render();
    });
    root.querySelectorAll("[data-photo]").forEach((el) => el.onclick = () => (photoView = el.dataset.photo, render()));
    root.querySelector("[data-wall]")?.addEventListener("click", () => {
      localStorage.setItem("hs-wallpaper", photoView);
      wallUrl.url = "";
      go("Home");
    });
    root.querySelector("[data-delphoto]")?.addEventListener("click", async () => {
      await removeFile(photoView);
      if (localStorage.getItem("hs-wallpaper") === photoView)
        localStorage.removeItem("hs-wallpaper"), wallUrl.url = "";
      photoView = null;
      render();
    });
    const on = (sel, f) => root.querySelectorAll(sel).forEach((el) => el.onclick = async () => {
      const r = await f(el);
      await render(false);
      if (typeof r === "string" && r)
        banner(r);
    });
    on("[data-tab]", (el) => void (shopTab = el.dataset.tab));
    on("[data-buy]", (el) => d.call("shop_order", el.dataset.buy, 1));
    on("[data-seed]", (el) => d.call("shop_seeds", +el.dataset.seed, 1));
    on("[data-used]", (el) => d.call("buy_used", +el.dataset.used));
    on("[data-mulch]", (el) => d.call("mulch_bed", +el.dataset.mulch));
    on("[data-comp]", (el) => d.call("compost_spread", +el.dataset.comp));
    on("[data-net]", (el) => d.call("protect_bed", +el.dataset.net, "net"));
    on("[data-fence]", (el) => d.call("protect_bed", +el.dataset.fence, "fence"));
    on("[data-robot]", () => (d.call("robot_start"), "Robot mower scheduled"));
    on("[data-proj]", (el) => d.call("start_project", el.dataset.proj));
    on("[data-ref]", (el) => d.call("refinish", el.dataset.ref));
    on("[data-ball]", () => (d.call("throw_ball"), "Fetch!"));
    on("[data-rename]", async (el) => {
      const n = prompt("What's his name?", el.dataset.rename)?.trim();
      if (n)
        return d.call("rename_dog", n).then(() => `Good boy, ${n}!`);
    });
    on("[data-radio]", (el) => {
      const k = +el.dataset.radio;
      d.call("set_radio", k >= 0, Math.max(k, 0));
    });
    root.querySelectorAll("[data-place]").forEach((el) => el.onclick = () => {
      d.call("build_select", el.dataset.place);
      d.toast("Build mode: walk to the spot and left-click to place (wheel rotates, Esc cancels)");
      toggle(false);
    });
    root.querySelectorAll("[data-gh]").forEach((el) => el.onchange = async () => (await d.call("greenhouse", el.dataset.gh, el.checked), render(false)));
    const spr = (k) => d.call("sprinkler", +k, +root.querySelector(`[data-sph="${k}"]`).value, +root.querySelector(`[data-spm="${k}"]`).value, root.querySelector(`[data-spon="${k}"]`).checked);
    root.querySelectorAll("[data-sph],[data-spm],[data-spon]").forEach((el) => el.onchange = () => spr(el.dataset.sph ?? el.dataset.spm ?? el.dataset.spon));
    const sleep = root.querySelector("#ph-sleep");
    if (sleep)
      sleep.onclick = async () => {
        const msg = await d.call("sleep", +root.querySelector("#ph-wake").value);
        if (msg)
          root.querySelector("#ph-sleepmsg").textContent = msg;
        else
          toggle();
      };
  }
  function go(a) {
    if (a === "Camera") {
      toggle();
      setTimeout(d.takePhoto, 250);
      return;
    }
    app = a;
    mailOpen = null;
    photoView = null;
    d.call("coach_note", a);
    render();
  }
  function back() {
    if (mailOpen != null || photoView) {
      mailOpen = null;
      photoView = null;
      render();
    } else if (app !== "Home")
      go("Home");
    else
      toggle();
  }
  function toggle(force) {
    open = force ?? !open;
    root.hidden = !open;
    if (open)
      render();
    d.onOpenChange(open);
  }
  setInterval(() => open && app !== "Photos" && !root.querySelector("input:focus:not([type=checkbox]), select:focus") && render(false), 3000);
  return {
    toggle,
    back,
    isOpen: () => open,
    show: (a) => {
      if (!open)
        toggle(true);
      go(a);
    },
    savedPhoto: () => toast()
  };
  function banner(msg) {
    const b = document.createElement("div");
    b.className = "banner";
    b.textContent = msg;
    root.querySelector(".scr")?.append(b);
    setTimeout(() => b.remove(), 2700);
  }
  function toast() {
    if (!open)
      return;
    const f = document.createElement("div");
    f.className = "flash";
    root.querySelector(".scr")?.append(f);
  }
}

// web/panels.ts
var esc2 = (s) => String(s ?? "").replace(/[&<>"]/g, (c) => `&#${c.charCodeAt(0)};`);
var ICONS = ["✋", "\uD83D\uDCA6", "\uD83C\uDF00", "❄️", "\uD83E\uDDC2", "\uD83C\uDF42", "\uD83D\uDEBF", "\uD83C\uDF3E", "\uD83D\uDCA8", "\uD83E\uDDEA", "⛏️", "\uD83E\uDEAE", "\uD83C\uDF31", "✂️", "\uD83E\uDE9A"];
var CSS2 = `
#wheel { position: fixed; inset: 0; display: grid; place-items: center; pointer-events: none; z-index: 20; backdrop-filter: blur(6px) brightness(.8); }
#wheel .ring { position: relative; width: 480px; height: 480px; }
#wheel svg { overflow: visible; filter: drop-shadow(0 6px 18px #0008); }
#wheel .seg path { fill: #ffffff26; stroke: #ffffff59; stroke-width: 1.2; stroke-linejoin: round; transition: fill .1s; }
#wheel .seg { transition: transform .1s ease-out; }
#wheel .seg text { font-size: 30px; text-anchor: middle; dominant-baseline: central; }
#wheel .seg.no text { opacity: .35; }
#wheel .seg text.nm { font: 600 10.5px system-ui; fill: #fff; letter-spacing: .02em; }
#wheel .seg.sel path { fill: url(#wsel); stroke: #fffc; stroke-width: 2; }
#wheel .hole { fill: #0000001f; stroke: #ffffff40; stroke-width: 1.2; }
#wheel .mid { position: absolute; left: 50%; top: 50%; transform: translate(-50%, -50%); width: 190px; text-align: center; color: #fff; text-shadow: 0 1px 3px #000a; }
#wheel .mid b { display: block; font: 800 21px/1.1 system-ui; text-transform: uppercase; letter-spacing: .02em; }
#wheel .mid span { display: block; margin-top: 4px; font: 600 11px system-ui; text-transform: uppercase; letter-spacing: .14em; opacity: .75; }
#vf { position: fixed; inset: 0; z-index: 12; pointer-events: none; color: #fff; font: 13px system-ui; }
#vf .frame { position: absolute; inset: 4% 6%; border: 1px solid #fff6; }
#vf .grid { position: absolute; inset: 4% 6%; background: linear-gradient(90deg, transparent calc(33.3% - .5px), #fff3 calc(33.3% - .5px), #fff3 calc(33.3% + .5px), transparent calc(33.3% + .5px), transparent calc(66.6% - .5px), #fff3 calc(66.6% - .5px), #fff3 calc(66.6% + .5px), transparent calc(66.6% + .5px)), linear-gradient(transparent calc(33.3% - .5px), #fff3 calc(33.3% - .5px), #fff3 calc(33.3% + .5px), transparent calc(33.3% + .5px), transparent calc(66.6% - .5px), #fff3 calc(66.6% - .5px), #fff3 calc(66.6% + .5px), transparent calc(66.6% + .5px)); }
#vf .af { position: absolute; left: 50%; top: 50%; width: 70px; height: 50px; margin: -25px -35px; border: 2px solid #ffd54f; border-radius: 4px; transition: border-color .2s; }
#vf .af.ok { border-color: #4cd964; }
#vf .info { position: absolute; left: 6%; right: 6%; bottom: 1.2%; display: flex; justify-content: space-between; text-shadow: 0 1px 2px #000; font-variant-numeric: tabular-nums; }
#vf .top { position: absolute; left: 6%; right: 6%; top: 1%; display: flex; justify-content: space-between; text-shadow: 0 1px 2px #000; }
#vf .shutter { position: absolute; right: 2.2%; top: 50%; width: 58px; height: 58px; margin-top: -29px; border-radius: 50%; border: 4px solid #fff; background: #fff3; }
#vf .flash { position: absolute; inset: 0; background: #fff; animation: vf-flash .35s forwards; } @keyframes vf-flash { to { opacity: 0 } }
#vf .rec { color: #ff3b30; }
`;
var SHORT = ["Hands", "Washer", "Mower", "Shovel", "Spreader", "Rake", "Hose", "Trimmer", "Blower", "Soil kit", "Spade", "Lawn care", "Seeds", "Hedge", "Saw"];
function makePanels(d) {
  const st = document.createElement("style");
  st.textContent = CSS2;
  document.head.append(st);
  const wheel = document.createElement("div");
  wheel.id = "wheel";
  wheel.hidden = true;
  document.body.append(wheel);
  let wheelOpen = false, sel = -1, vx = 0, vy = 0;
  function openWheel() {
    const tools = d.hud().tools ?? [];
    const cur = d.hud().tool_id ?? 0;
    vx = vy = 0;
    const n = tools.length, step = Math.PI * 2 / n, gap = 0.025, C = 240, R0 = 118, R1 = 228;
    const pt = (r, a) => `${(C + Math.cos(a) * r).toFixed(1)},${(C + Math.sin(a) * r).toFixed(1)}`;
    wheel.innerHTML = `<div class="ring"><svg width="480" height="480"><defs><radialGradient id="wsel" gradientUnits="userSpaceOnUse" cx="${C}" cy="${C}" r="${R1}">
      <stop offset=".5" stop-color="#8fd694" stop-opacity=".15"/><stop offset="1" stop-color="#8fd694" stop-opacity=".95"/></radialGradient></defs>
      <circle class="hole" cx="${C}" cy="${C}" r="${R0 - 8}"/>${tools.map((t, i) => {
      const a = i * step - Math.PI / 2, a0 = a - step / 2 + gap, a1 = a + step / 2 - gap;
      return `<g class="seg ${t[1] ? "" : "no"}" style="--dx:${(Math.cos(a) * 12).toFixed(1)}px;--dy:${(Math.sin(a) * 12).toFixed(1)}px">
        <path d="M${pt(R1, a0)}A${R1},${R1} 0 0 1 ${pt(R1, a1)}L${pt(R0, a1)}A${R0},${R0} 0 0 0 ${pt(R0, a0)}Z"/>
        <text transform="translate(${pt((R0 + R1) / 2 + 8, a)}) translate(0 -8)">${ICONS[i] ?? "•"}</text>
        <text class="nm" transform="translate(${pt((R0 + R1) / 2 + 8, a)}) translate(0 19)">${SHORT[i] ?? ""}</text></g>`;
    }).join("")}</svg><div class="mid" id="wheelmid"></div></div>`;
    wheel.hidden = false;
    wheelOpen = true;
    pick(cur, tools);
  }
  function pick(i, tools) {
    sel = i;
    wheel.querySelectorAll(".seg").forEach((el, k) => {
      el.classList.toggle("sel", k === i);
      el.style.transform = k === i ? "translate(var(--dx), var(--dy))" : "";
    });
    const sub = !tools[i]?.[1] ? "Not owned · Shop app" : i === 0 ? "Key 1 · H" : i < 10 ? `Key ${(i + 1) % 10}` : "Tool";
    wheel.querySelector("#wheelmid").innerHTML = `<b>${esc2(tools[i]?.[0] ?? "")}</b><span>${sub}</span>`;
  }
  function wheelMove(dx, dy) {
    if (!wheelOpen)
      return;
    vx += dx;
    vy += dy;
    if (Math.hypot(vx, vy) < 30)
      return;
    const tools = d.hud().tools ?? [];
    const n = tools.length;
    const a = Math.atan2(vy, vx) + Math.PI / 2;
    pick((Math.round(a / (Math.PI * 2) * n) % n + n) % n, tools);
    const len = Math.hypot(vx, vy);
    if (len > 200)
      vx *= 200 / len, vy *= 200 / len;
  }
  function closeWheel() {
    wheelOpen = false;
    wheel.hidden = true;
    return sel;
  }
  const vf = document.createElement("div");
  vf.id = "vf";
  vf.hidden = true;
  document.body.append(vf);
  const cam = { on: false, fov: 50, ev: 0, focus: 10, ap: 0, mm: 35 };
  const mmToFov = (mm) => 2 * Math.atan(12 / mm) * 180 / Math.PI;
  function vfDraw(msg = "") {
    const owned = d.hud().camera_owned;
    const fstop = cam.ap <= 0 ? 16 : Math.max(1.4, 16 / (1 + cam.ap / 2));
    vf.innerHTML = `<div class="grid"></div><div class="frame"></div><div class="af ${msg === "focus" ? "ok" : ""}"></div><div class="shutter"></div>
      <div class="top"><span>${owned ? "\uD83D\uDCF7 Mirrorless" : "\uD83D\uDCF1 Phone camera"} · time frozen</span><span>${esc2(msg && msg !== "focus" ? msg : "")}</span><span>Esc: back</span></div>
      <div class="info"><span>${cam.mm.toFixed(0)} mm · wheel: zoom</span><span>f/${fstop.toFixed(1)} · [ ]: aperture</span><span>EV ${cam.ev >= 0 ? "+" : ""}${cam.ev.toFixed(1)} · − =: exposure</span><span>focus ${cam.focus.toFixed(1)} m · F: focus</span><span>Click / Space: shoot</span></div>`;
  }
  function apply() {
    cam.fov = mmToFov(cam.mm);
    d.call("set_camera", cam.on, cam.fov, cam.ev, cam.focus, cam.ap);
    vfDraw();
  }
  function openCamera() {
    cam.on = true;
    const owned = d.hud().camera_owned;
    cam.mm = owned ? 35 : 26;
    cam.ap = owned ? 4 : 0;
    cam.ev = 0;
    vf.hidden = false;
    apply();
    focus();
  }
  function closeCamera() {
    cam.on = false;
    vf.hidden = true;
    d.call("set_camera", false, 50, 0, 10, 0);
  }
  async function focus() {
    cam.focus = await d.call("focus_distance");
    apply();
    vfDraw("focus");
  }
  function camKey(code) {
    if (!cam.on)
      return false;
    const owned = d.hud().camera_owned;
    if (code === "BracketLeft" && owned)
      cam.ap = Math.max(0, cam.ap - 2);
    else if (code === "BracketRight" && owned)
      cam.ap = Math.min(24, cam.ap + 2);
    else if (code === "Minus")
      cam.ev = Math.max(-3, cam.ev - 0.3);
    else if (code === "Equal")
      cam.ev = Math.min(3, cam.ev + 0.3);
    else if (code === "KeyF")
      return void focus(), true;
    else
      return false;
    apply();
    return true;
  }
  function camZoom(dir) {
    const owned = d.hud().camera_owned;
    const [lo, hi] = owned ? [16, 200] : [26, 78];
    cam.mm = Math.min(hi, Math.max(lo, cam.mm * (dir > 0 ? 1.12 : 1 / 1.12)));
    apply();
  }
  function flash() {
    const f = document.createElement("div");
    f.className = "flash";
    vf.append(f);
    setTimeout(() => f.remove(), 400);
  }
  return {
    openWheel,
    wheelMove,
    closeWheel,
    isWheel: () => wheelOpen,
    openCamera,
    closeCamera,
    camKey,
    camZoom,
    flash,
    cam
  };
}

// web/audio.ts
function makeAudio(getVol, subtitle) {
  let ac = null;
  let noise;
  const bus = {};
  let spray;
  let motor;
  let whine;
  let hiss;
  let wind;
  let rain;
  let crickets;
  let radio = null;
  const buf = {};
  const LOOPS = ["washer", "jet", "hose", "mower_p", "mower_e", "reel", "rider", "trimmer", "blower", "chainsaw", "hedge", "scrape", "rake", "rain", "wind", "birds", "crickets"];
  const AMB = new Set(["rain", "wind", "birds", "crickets"]);
  const BANKS = { bark: [0, 0.85, 1.6, 2.38], bark2: [0, 0.77, 1.54], spade: [0, 0.83, 1.64, 2.48], spade2: [0, 0.8, 1.61, 2.39], pull: [0, 1.15, 2.15, 3.1], start: [0, 3.15], scoop: [0, 0.92, 1.82, 2.73], throw: [0, 1.1], split: [0, 0.85, 1.69, 2.52], saw: [0, 1.45, 2.9] };
  const voice = {};
  const seenAt = {};
  let H = {};
  async function load(name) {
    const r = await fetch(av(`assets/sfx/${name}.ogg`));
    if (!r.ok)
      return;
    buf[name] = await ac.decodeAudioData(await r.arrayBuffer());
    if (LOOPS.includes(name)) {
      const s = ac.createBufferSource();
      s.buffer = buf[name];
      s.loop = true;
      const g = ac.createGain();
      g.gain.value = 0;
      s.connect(g).connect(AMB.has(name) ? bus.ambience : bus.effects);
      s.start(0, Math.random() * buf[name].duration);
      voice[name] = { s, g };
    }
  }
  function sample(bank, vol, rate = 1, pan = 0) {
    const b = buf[bank], o = BANKS[bank];
    if (!ac || !b || !o)
      return false;
    const k = Math.floor(Math.random() * (o.length - 1));
    const s = ac.createBufferSource();
    s.buffer = b;
    s.playbackRate.value = rate * (0.94 + Math.random() * 0.12);
    const g = ac.createGain();
    g.gain.value = vol;
    const p = ac.createStereoPanner();
    p.pan.value = Math.max(-1, Math.min(1, pan));
    s.connect(g).connect(p).connect(bus.effects);
    s.start(ac.currentTime, o[k], o[k + 1] - o[k] - 0.2);
    return true;
  }
  function place(x, z) {
    const [px, pz, yaw] = H.pos ?? [x, z, 0];
    const dx = x - px, dz = z - pz, d = Math.hypot(dx, dz);
    const pan = d > 0.5 ? (dx * -Math.sin(yaw) + dz * Math.cos(yaw)) / d : 0;
    return [1 / (1 + d / 4), pan * 0.8];
  }
  function noiseSrc() {
    const s = ac.createBufferSource();
    s.buffer = noise;
    s.loop = true;
    s.start();
    return s;
  }
  function filtered(type, hz, q, out) {
    const f = ac.createBiquadFilter();
    f.type = type;
    f.frequency.value = hz;
    f.Q.value = q;
    const g = ac.createGain();
    g.gain.value = 0;
    noiseSrc().connect(f).connect(g).connect(out);
    return { f, g };
  }
  function init() {
    if (ac)
      return;
    ac = new AudioContext;
    noise = ac.createBuffer(1, ac.sampleRate * 2, ac.sampleRate);
    const d = noise.getChannelData(0);
    for (let i = 0;i < d.length; i++)
      d[i] = Math.random() * 2 - 1;
    for (const k of ["effects", "ambience", "music"]) {
      bus[k] = ac.createGain();
      bus[k].connect(ac.destination);
    }
    spray = filtered("bandpass", 1500, 0.7, bus.effects);
    hiss = filtered("highpass", 2500, 0.5, bus.effects);
    const mo = ac.createOscillator();
    mo.type = "sawtooth";
    const mo2 = ac.createOscillator();
    mo2.type = "square";
    const mf = ac.createBiquadFilter();
    mf.type = "lowpass";
    mf.frequency.value = 500;
    const mg = ac.createGain();
    mg.gain.value = 0;
    mo.connect(mf);
    mo2.connect(mf);
    mf.connect(mg).connect(bus.effects);
    mo.start();
    mo2.start();
    motor = { o: mo, o2: mo2, f: mf, g: mg };
    const wo = ac.createOscillator();
    wo.type = "triangle";
    const wg = ac.createGain();
    wg.gain.value = 0;
    wo.connect(wg).connect(bus.effects);
    wo.start();
    whine = { o: wo, g: wg };
    wind = filtered("lowpass", 400, 0.3, bus.ambience);
    rain = filtered("bandpass", 3000, 0.4, bus.ambience);
    const co = ac.createOscillator();
    co.frequency.value = 4400;
    const lfo = ac.createOscillator();
    lfo.frequency.value = 28;
    const lg = ac.createGain();
    lg.gain.value = 0.5;
    const cg = ac.createGain();
    cg.gain.value = 0;
    const am = ac.createGain();
    am.gain.value = 0.5;
    lfo.connect(lg).connect(am.gain);
    co.connect(am).connect(cg).connect(bus.ambience);
    co.start();
    lfo.start();
    crickets = { o: co, lfo, g: cg };
    for (const n of [...LOOPS, ...Object.keys(BANKS)])
      load(n).catch(() => {});
  }
  function blip(freq, dur, type, vol, glide = 0) {
    if (!ac)
      return;
    const t = ac.currentTime;
    const o = ac.createOscillator();
    o.type = type;
    o.frequency.setValueAtTime(freq, t);
    if (glide)
      o.frequency.exponentialRampToValueAtTime(Math.max(20, freq * glide), t + dur);
    const g = ac.createGain();
    g.gain.setValueAtTime(vol, t);
    g.gain.exponentialRampToValueAtTime(0.0005, t + dur);
    o.connect(g).connect(bus.effects);
    o.start(t);
    o.stop(t + dur + 0.02);
  }
  function thump(hz, dur, vol) {
    if (!ac)
      return;
    const t = ac.currentTime;
    const s = ac.createBufferSource();
    s.buffer = noise;
    const f = ac.createBiquadFilter();
    f.type = "lowpass";
    f.frequency.value = hz;
    const g = ac.createGain();
    g.gain.setValueAtTime(vol, t);
    g.gain.exponentialRampToValueAtTime(0.0005, t + dur);
    s.connect(f).connect(g).connect(bus.effects);
    s.start(t, Math.random());
    s.stop(t + dur + 0.02);
  }
  function modal(partials, dur, vol) {
    partials.forEach((p, k) => blip(p, dur / (1 + k * 0.5), "sine", vol / (1 + k)));
  }
  const SHOTS = {
    clink: [() => modal([2100, 3390, 5120], 0.35, 0.25), "[clink]"],
    ring: [() => modal([880, 1760, 2640, 3960], 1.4, 0.2), "[metallic ring]"],
    thud: [() => thump(180, 0.25, 0.5), "[dull thud]"],
    beep: [() => blip(1800, 0.09, "square", 0.08), "[beep]"],
    clank: [() => (modal([600, 1400, 2900], 0.4, 0.35), thump(400, 0.2, 0.4)), "[clank! blade hits debris]"],
    pull: [() => (thump(300, 0.35, 0.35), blip(60, 0.3, "sawtooth", 0.15, 1.6)), "[pull cord]"],
    spade: [() => (thump(700, 0.12, 0.5), thump(160, 0.25, 0.35)), "[spade bites into soil]"],
    trowel: [() => thump(900, 0.1, 0.3), ""],
    click: [() => blip(2400, 0.03, "square", 0.08), ""],
    bark: [() => (blip(520, 0.12, "sawtooth", 0.25, 0.6), setTimeout(() => blip(480, 0.14, "sawtooth", 0.22, 0.55), 180)), "[dog barks]"],
    timber: [() => (thump(120, 1.6, 0.9), modal([90, 140], 1.2, 0.3)), "[creak… crash]"],
    split: [() => (thump(1200, 0.08, 0.5), thump(200, 0.3, 0.4)), "[log splits]"],
    saw: [() => thump(3000, 0.25, 0.2), ""],
    hedge: [() => thump(4000, 0.08, 0.15), ""],
    shutter: [() => (thump(5000, 0.03, 0.4), setTimeout(() => thump(3000, 0.04, 0.3), 60)), "[shutter]"],
    backfill: [() => thump(500, 0.2, 0.4), ""],
    throw: [() => thump(400, 0.25, 0.4), "[snow thrown aside]"]
  };
  const SAMPLED = {
    spade: [["spade", "spade2"], 0.9, 1],
    backfill: [["spade", "spade2"], 0.6, 0.85],
    pull: [["pull"], 0.8, 1],
    split: [["split"], 0.9, 1],
    saw: [["saw"], 0.6, 1],
    throw: [["throw", "scoop"], 0.8, 1]
  };
  const lastShot = {};
  function shot(name) {
    const s = SHOTS[name];
    if (!s || !ac)
      return;
    const now = ac.currentTime;
    if (now - (lastShot[name] ?? 0) < 0.08)
      return;
    lastShot[name] = now;
    const smp = SAMPLED[name];
    let played = false;
    if (name === "bark" && H.dog) {
      const [vol, pan] = place(H.dog.x, H.dog.z);
      played = sample(Math.random() < 0.6 ? "bark" : "bark2", 1.1 * vol, 1, pan);
    } else if (smp)
      played = sample(smp[0][Math.floor(Math.random() * smp[0].length)], smp[1], smp[2]);
    if (!played)
      s[0]();
    if (s[1])
      subtitle(s[1]);
  }
  const SCALES = [[0, 3, 5, 7, 10], [0, 2, 4, 7, 9], [0, 2, 4, 5, 7, 9, 11], [0, 3, 7, 10, 14], []];
  function radioOn(ch, bulletin) {
    if (!ac)
      return;
    radioOff();
    const g = ac.createGain();
    g.gain.value = 0.18;
    g.connect(bus.music);
    const r = { g, ch, timer: 0 };
    radio = r;
    const root = [110, 98, 130.8, 87.3][ch] ?? 110;
    let step = 0;
    const play = () => {
      if (radio !== r || !ac)
        return;
      if (ch === 4) {
        speak(["…and that's a tremendous strike from the Mill Lane Rovers! Unbelievable scenes at the Parkway.", "Coming up after the break: the weekend fixtures and the weather.", bulletin][step++ % 3]);
        r.timer = window.setTimeout(play, 9000);
        return;
      }
      const sc = SCALES[ch];
      const t = ac.currentTime;
      for (const k of [0, 2, 4]) {
        const o = ac.createOscillator();
        o.type = ch === 0 ? "sawtooth" : ch === 3 ? "sine" : "triangle";
        o.frequency.value = root * Math.pow(2, sc[(step + k) % sc.length] / 12);
        const og = ac.createGain();
        og.gain.setValueAtTime(0.06, t);
        og.gain.exponentialRampToValueAtTime(0.001, t + 0.9);
        o.connect(og).connect(g);
        o.start(t);
        o.stop(t + 1);
      }
      const o = ac.createOscillator();
      o.type = "square";
      o.frequency.value = root * 2 * Math.pow(2, sc[step * 3 % sc.length] / 12);
      const og = ac.createGain();
      og.gain.setValueAtTime(0.03, t + 0.25);
      og.gain.exponentialRampToValueAtTime(0.001, t + 0.6);
      o.connect(og).connect(g);
      o.start(t + 0.25);
      o.stop(t + 0.7);
      step++;
      if (step % 48 === 0)
        speak(bulletin);
      r.timer = window.setTimeout(play, ch === 3 ? 900 : 500);
    };
    play();
  }
  function radioOff() {
    if (radio) {
      clearTimeout(radio.timer);
      radio.g.disconnect();
      radio = null;
    }
    speechSynthesis?.cancel();
  }
  function speak(text) {
    if (!("speechSynthesis" in window) || !text)
      return;
    const u = new SpeechSynthesisUtterance(text);
    u.rate = 1.05;
    u.volume = getVol().master * getVol().music;
    speechSynthesis.speak(u);
    subtitle(`\uD83D\uDCFB ${text}`);
  }
  function update(h, active, env) {
    if (!ac)
      return;
    const t = ac.currentTime;
    const v = getVol();
    const on = active ? v.master : 0;
    bus.effects.gain.setTargetAtTime(on * v.effects, t, 0.1);
    bus.ambience.gain.setTargetAtTime(on * v.ambience, t, 0.3);
    bus.music.gain.setTargetAtTime(on * v.music * (1 - env.ducking * 0.7), t, 0.2);
    H = h;
    for (const n of h.sounds ?? [])
      seenAt[n] = t;
    const heard = (n, hold = 0.25) => t - (seenAt[n] ?? -9) < hold;
    const want = {};
    const has = (n) => !!voice[n];
    const MAT_HZ = [1500, 1700, 2600, 1300, 1200, 1200, 3800, 900, 950, 3200, 1000];
    const p = Math.min((h.spray_p ?? 0) / 0.15, 1);
    const near = 1.15 - Math.min(h.spray_dist ?? 0, 4) * 0.08;
    const jetOn = h.tool_id === 1 && (h.busy || p > 0);
    want.jet = [jetOn ? 0.18 + 0.32 * p : 0, 0.85 + 0.25 * p * near];
    spray.g.gain.setTargetAtTime(p * (has("jet") ? 0.12 : 0.3), t, 0.05);
    spray.f.frequency.setTargetAtTime((MAT_HZ[h.spray_mat ?? 0] ?? 1400) * (1.2 - Math.min(h.spray_dist ?? 0, 4) * 0.1), t, 0.05);
    let hz = 0, gain = 0, cutoff = 500, wh = 0, whHz = 0;
    if (h.tool_id === 1 && (h.busy || p > 0)) {
      want.washer = [h.gas ? 0.35 : 0.3, h.gas ? 0.78 : 1];
      if (h.gas || !has("washer"))
        hz = h.gas ? 38 : 95, gain = (h.gas ? 0.12 : 0.05) * (has("washer") ? 0.4 : 1);
    }
    if (h.tool_id === 2) {
      const load = Math.min(h.mow_load ?? 0, 2.5);
      const sag = 1 - Math.min(load, 1.5) * 0.12;
      if (h.mow_power === 2 && h.engine) {
        want[h.riding ? "rider" : "mower_p"] = [h.mowing ? 0.5 : 0.3, (h.mowing ? 1 : 0.8) * sag];
        if (!has("mower_p"))
          hz = (h.mowing ? 55 : 32) * (1 - Math.min(load, 1.5) * 0.18), gain = h.mowing ? 0.16 : 0.08, cutoff = 700 - load * 120;
      } else if (h.mow_power === 1 && h.mowing) {
        want.mower_e = [0.35, sag];
        if (!has("mower_e"))
          wh = 0.05, whHz = 1100 * (1 - Math.min(load, 1.5) * 0.15), hz = 190 * (1 - load * 0.1), gain = 0.03;
      } else if (h.mow_power === 0 && h.mowing) {
        want.reel = [0.45, 1];
      }
    }
    if (heard("trimmer"))
      want.trimmer = [0.4, 1];
    if (heard("chainsaw", 0.6))
      want.chainsaw = [0.5, 1];
    if (heard("hedge_e", 0.3))
      want.hedge = [0.4, 1];
    if (heard("blower"))
      want.blower = [0.45, 1];
    if (heard("hose"))
      want.hose = [0.35, 1];
    if (heard("shovel"))
      want.scrape = [0.45, 1];
    if (heard("rake", 0.4))
      want.rake = [0.5, 1];
    if (!has("trimmer") && heard("trimmer"))
      hz = 120, gain = 0.1, cutoff = 2500;
    if (!has("chainsaw") && heard("chainsaw", 0.6))
      hz = 140, gain = 0.18, cutoff = 3000;
    let hissHz = 0, hissG = 0;
    if (!has("blower") && heard("blower"))
      hissHz = 1200, hissG = 0.18;
    else if (!has("hose") && heard("hose"))
      hissHz = 3500, hissG = 0.07;
    else if (!has("reel") && h.tool_id === 2 && h.mow_power === 0 && h.mowing)
      hissHz = 4500, hissG = 0.06;
    if (hissHz)
      hiss.f.frequency.setTargetAtTime(hissHz, t, 0.05);
    hiss.g.gain.setTargetAtTime(hissG, t, hissG ? 0.05 : 0.15);
    motor.o.frequency.setTargetAtTime(Math.max(hz, 1), t, 0.12);
    motor.o2.frequency.setTargetAtTime(Math.max(hz * 0.5, 1), t, 0.12);
    motor.f.frequency.setTargetAtTime(cutoff, t, 0.1);
    motor.g.gain.setTargetAtTime(gain, t, 0.12);
    whine.o.frequency.setTargetAtTime(Math.max(whHz, 1), t, 0.1);
    whine.g.gain.setTargetAtTime(wh, t, 0.1);
    const w = Math.min(env.wind / 60, 1);
    want.wind = [w * 0.35, 0.8 + w * 0.4];
    want.rain = [Math.min(env.rain / 4, 1) * 0.5, 1];
    const day = env.hour > 5 && env.hour < 19.5 && env.rain < 0.5 && env.wind < 45;
    const spring = env.month >= 3 && env.month <= 8;
    const dawn = spring && env.hour > 4.5 && env.hour < 8.5;
    want.birds = [day || dawn ? dawn ? 0.4 : spring ? 0.22 : 0.07 : 0, 1];
    const summerNight = env.month >= 6 && env.month <= 8 && (env.hour > 21 || env.hour < 4);
    want.crickets = [summerNight ? 0.22 : 0, 1];
    for (const n of LOOPS) {
      const [g, r] = want[n] ?? [0, 1];
      voice[n]?.g.gain.setTargetAtTime(g, t, g > 0 ? 0.08 : 0.2);
      if (g > 0)
        voice[n]?.s.playbackRate.setTargetAtTime(r, t, 0.15);
    }
    if (!has("wind"))
      wind.g.gain.setTargetAtTime(w * 0.12, t, 0.5), wind.f.frequency.setTargetAtTime(250 + env.wind * 8, t, 0.5);
    else
      wind.g.gain.setTargetAtTime(0, t, 0.5);
    rain.g.gain.setTargetAtTime(has("rain") ? 0 : Math.min(env.rain / 4, 1) * 0.15, t, 0.5);
    crickets.g.gain.setTargetAtTime(summerNight && !has("crickets") ? 0.015 : 0, t, 1);
    if (dawn && !has("birds") && env.rain < 0.5 && Math.random() < 0.04) {
      const f = 2500 + Math.random() * 2500;
      const tt = ac.currentTime;
      const o = ac.createOscillator();
      o.frequency.setValueAtTime(f, tt);
      o.frequency.exponentialRampToValueAtTime(f * (0.7 + Math.random() * 0.6), tt + 0.12);
      const g = ac.createGain();
      g.gain.setValueAtTime(0.02, tt);
      g.gain.exponentialRampToValueAtTime(0.0005, tt + 0.15);
      o.connect(g).connect(bus.ambience);
      o.start(tt);
      o.stop(tt + 0.2);
    }
  }
  const debug = () => ({ loaded: Object.keys(buf).length, playing: Object.entries(voice).filter(([, v]) => v.g.gain.value > 0.01).map(([n, v]) => `${n}:${v.g.gain.value.toFixed(2)}@${v.s.playbackRate.value.toFixed(2)}`) });
  return { init, update, shot, radioOn, radioOff, speak, debug, get ctx() {
    return ac;
  } };
}

// web/main.ts
var $ = (id) => document.getElementById(id);
var canvas = $("c");
var esc3 = (s) => String(s).replace(/[&<>"]/g, (c) => `&#${c.charCodeAt(0)};`);
var SLIDES = [
  ["dusk", "The lot", "Two acres. It remembers everything."],
  ["dog", "Head of security", "Works for belly rubs. Sheds on everything."],
  ["wash", "The driveway", "Pressure makes perfect."],
  ["car", "Sunday best", "Wash it. Wax it. Watch it rain."],
  ["garden", "The back lawn", "Mow a third. Never more."],
  ["winter", "January", "Grit the path before the freeze."],
  ["night", "Lights out", "Tomorrow: the gutters."]
];
var SLIDE_MS = 7000;
$("slides").innerHTML = SLIDES.map(([f], i) => `<div class="slide" style="background-image:url(${av(`./assets/intro/${f}.jpg`)});--kx:${i % 2 ? -1.6 : 1.6}%;--ky:${i % 3 ? 0.8 : -0.8}%"></div>`).join("");
$("ticks").innerHTML = SLIDES.map(() => "<i></i>").join("");
$("ticks").style.setProperty("--dur", `${SLIDE_MS}ms`);
var slide = -1;
var slideTimer = 0;
function nextSlide() {
  slide = (slide + 1) % SLIDES.length;
  document.querySelectorAll("#slides .slide").forEach((el, i) => el.classList.toggle("on", i === slide));
  document.querySelectorAll("#ticks i").forEach((el, i) => el.className = i === slide ? "on" : i < slide ? "done" : "");
  const cap = $("slidecap");
  cap.innerHTML = `<i>${String(slide + 1).padStart(2, "0")} — ${esc3(SLIDES[slide][1])}</i><b>${esc3(SLIDES[slide][2])}</b>`;
  cap.classList.remove("in");
  cap.offsetWidth;
  cap.classList.add("in");
}
function show(id) {
  document.querySelectorAll(".screen").forEach((s) => {
    if (s.id === id)
      return s.hidden = false, s.classList.remove("leaving");
    if (s.hidden || s.classList.contains("leaving"))
      return;
    s.classList.add("leaving");
    setTimeout(() => s.classList.contains("leaving") && (s.hidden = true, s.classList.remove("leaving")), s.id === "loading" ? 500 : 220);
  });
  const on = id !== null && id !== "unsupported";
  $("intro").classList.toggle("off", !on);
  if (on)
    $("hud").hidden = true;
  else if (playing)
    $("hud").hidden = false;
  if (on && !slideTimer)
    nextSlide(), slideTimer = setInterval(nextSlide, SLIDE_MS);
  if (!on)
    clearInterval(slideTimer), slideTimer = 0;
}
var settings = { fov: 75, sens: 0.0025, invert: false, toggleUse: false, quality: 1, volume: 0.6, vfx: 1, vamb: 0.7, vmus: 0.6, turn: 2.2, subtitles: true, shake: true, bob: true, cb: false, dynres: false, cap: 60, keys: {}, ...JSON.parse(localStorage.getItem("hs-settings") || "{}") };
var saveSettings = () => localStorage.setItem("hs-settings", JSON.stringify(settings));
var shared = self.crossOriginIsolated && !location.search.includes("st");
var bus = new Int32Array(shared ? new SharedArrayBuffer(32) : new ArrayBuffer(32));
var worker = new Worker(new URL("./worker.js", import.meta.url), { type: "module" });
var rpcId = 0;
var pending = new Map;
var call = (fn, ...args) => new Promise((r) => (pending.set(++rpcId, r), worker.postMessage({ t: "call", id: rpcId, fn, args })));
var busAdd = (i, v) => Atomics.add(bus, i, Math.round(v));
var busOr = (i, v) => Atomics.or(bus, i, v);
var hud = {};
var playing = false;
var paused = false;
var phoneOpen = false;
var revealOpen = false;
var booted = false;
var modalOpen = false;
var camOn = false;
var pendingSetup = null;
var cpuMs = 0;
var frameMs = 16;
var engine = "";
var dtLog = [];
var photoWaiter = null;
var onSaved = null;
worker.onmessage = ({ data: m }) => {
  switch (m.t) {
    case "progress":
      $("loadbar").value = m.p;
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
      if (m.name !== CURRENT)
        toast("Checkpoint saved.");
      else
        onSaved?.(), onSaved = null;
      break;
    case "photo":
      if (photoWaiter) {
        photoWaiter(m.blob);
        photoWaiter = null;
      } else {
        m.blob.arrayBuffer().then((b) => writeFile(`photo-${Date.now()}.png`, new Uint8Array(b))).then(() => (toast("\uD83D\uDCF7 Saved to Photos"), phone.savedPhoto()));
      }
      break;
    case "error":
      console.error("game worker:", m.msg);
      if (m.id)
        pending.get(m.id)?.(null), pending.delete(m.id);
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
async function titleScreen() {
  playing = false;
  $("hud").hidden = true;
  const f = await readFile(CURRENT);
  let h = null;
  try {
    h = f && unpack(f).header;
  } catch {}
  $("continue").hidden = !f;
  $("continueinfo").textContent = h ? `${h.date} · ${h.place} · ${h.mode === 0 ? "Realistic" : "Set"} mode` : "Unreadable save";
  $("exportcur").hidden = !f;
  $("engine").textContent = `${engine} engine`;
  freeThumbs();
  $("lastplay").hidden = !h;
  if (h) {
    $("lastimg").src = await thumbUrl(THUMB) ?? av("./assets/intro/dusk.jpg");
    $("lastplace").textContent = h.place;
    $("lastwhen").textContent = `${h.date}${h.saved ? ` · played ${ago(h.saved)}` : ""}`;
  }
  show("menu");
  (f ? $("continue") : $("newgamebtn")).focus();
}
var rtf = new Intl.RelativeTimeFormat(undefined, { numeric: "auto" });
function ago(ms) {
  const min = (ms - Date.now()) / 60000;
  for (const [u, n] of [["day", 1440], ["hour", 60], ["minute", 1]])
    if (Math.abs(min) >= n || u === "minute")
      return rtf.format(Math.round(min / n), u);
}
var activeNav = () => [...document.querySelectorAll(".mlist")].find((n) => n.offsetParent && !n.closest(".leaving"));
function stepMenu(dir) {
  const nav = activeNav();
  if (!nav)
    return false;
  const items = [...nav.querySelectorAll(".mi:not([hidden])")];
  const i = items.indexOf(document.activeElement), n = items.length;
  items[i < 0 ? dir > 0 ? 0 : n - 1 : (i + dir + n) % n].focus({ preventScroll: true });
  return true;
}
addEventListener("keydown", (e) => {
  if (e.code !== "ArrowUp" && e.code !== "ArrowDown" || document.activeElement?.closest(".ppanel"))
    return;
  if (stepMenu(e.code === "ArrowDown" ? 1 : -1))
    e.preventDefault();
});
var navWheelT = 0;
addEventListener("wheel", (e) => {
  if (e.target.closest?.(".card, .ppanel, #phone") || Math.abs(e.deltaY) < 4)
    return;
  const now = performance.now();
  if (now - navWheelT > 240 && stepMenu(Math.sign(e.deltaY)))
    navWheelT = now;
}, { passive: true });
document.querySelectorAll(".mlist .mi").forEach((b) => wireMi(b));
function wireMi(b) {
  b.onpointermove = (e) => (e.movementX || e.movementY) && document.activeElement !== b && b.focus({ preventScroll: true });
  b.onfocus = () => {
    const nav = b.closest(".mlist");
    const bar = nav.querySelector(".mbar");
    bar.style.setProperty("--bh", `${b.offsetHeight - 20}px`);
    bar.style.transform = `translateY(${b.offsetTop + 10}px)`;
    bar.style.opacity = "1";
    const d = nav.parentElement.querySelector(".mdesc");
    if (!d)
      return;
    d.textContent = b.querySelector("span")?.textContent ?? "";
    d.classList.remove("in");
    d.offsetWidth;
    d.classList.add("in");
  };
}
$("continue").onclick = async () => {
  const f = await readFile(CURRENT);
  if (f)
    loadSave(f);
};
$("newgamebtn").onclick = async () => {
  if (await readFile(CURRENT) && !confirm("Start over? This replaces your homestead and deletes its checkpoints."))
    return;
  show("newgame");
};
$("cpbtn").onclick = () => checkpointsScreen("menu");
$("exportcur").onclick = async () => {
  const f = await readFile(CURRENT);
  if (f)
    download(URL.createObjectURL(new Blob([f])), "homestead.homestead");
};
$("importbtn").onclick = () => {
  const i = document.createElement("input");
  i.type = "file";
  i.accept = ".homestead";
  i.onchange = async () => {
    const f = new Uint8Array(await i.files[0].arrayBuffer());
    try {
      unpack(f);
    } catch {
      return alert("That file is not a Homestead save.");
    }
    if (await readFile(CURRENT) && !confirm("Replace your current homestead with the imported one?"))
      return;
    await writeFile(CURRENT, f);
    await removeFile(THUMB);
    titleScreen();
  };
  i.click();
};
var THUMB = "game.jpg";
var thumbOf = (save) => save.replace(/\.homestead$/, ".jpg");
function grabThumb(name) {
  return new Promise((done) => {
    const t = setTimeout(() => (photoWaiter = () => {}, done()), 1000);
    photoWaiter = async (b) => {
      clearTimeout(t);
      const bmp = await createImageBitmap(b);
      const c = new OffscreenCanvas(640, Math.round(640 * bmp.height / bmp.width));
      c.getContext("2d").drawImage(bmp, 0, 0, c.width, c.height);
      await writeFile(name, new Uint8Array(await (await c.convertToBlob({ type: "image/jpeg", quality: 0.8 })).arrayBuffer()));
      done();
    };
    worker.postMessage({ t: "photo" });
  });
}
var urls = [];
async function thumbUrl(name) {
  const f = await readFile(name);
  return f ? (urls.push(URL.createObjectURL(new Blob([f], { type: "image/jpeg" }))), urls.at(-1)) : null;
}
var freeThumbs = () => urls.splice(0).forEach((u) => URL.revokeObjectURL(u));
var cpBack = "menu";
async function checkpointsScreen(back) {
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
    row.innerHTML = `<div class="th" ${th ? `style="background-image:url(${th})"` : ""}></div><div class="meta"><b>${esc3(c.header.label || c.header.date)}</b><span>${esc3(c.header.date)} · ${esc3(c.header.place ?? "")}</span><span>Saved ${c.header.saved ? esc3(ago(c.header.saved) ?? "") : ""}</span></div><div class="act"></div>`;
    const btns = row.lastElementChild;
    const add = (label, fn) => {
      const b = document.createElement("button");
      b.textContent = label;
      b.onclick = fn;
      btns.append(b, " ");
    };
    add("Load", async () => {
      if (playing && !confirm("Load this checkpoint? Progress since your last checkpoint is lost."))
        return;
      const f = await readFile(c.name);
      if (f)
        loadSave(f, false);
    });
    add("Delete", async () => {
      if (confirm("Delete this checkpoint?"))
        await removeFile(c.name), await removeFile(thumbOf(c.name)), checkpointsScreen(back);
    });
    box.append(row);
  }
}
$("cpback").onclick = () => cpBack === "pause" ? openPause() : titleScreen();
var form = $("ngform");
var geo = null;
function syncForm() {
  const set = form.elements.namedItem("mode").value === "1";
  $("realopts").hidden = set;
  $("setopts").hidden = !set;
  $("arrive").hidden = set;
}
form.addEventListener("change", syncForm);
syncForm();
$("date").valueAsDate = new Date;
$("ngback").onclick = () => titleScreen();
$("geo").onclick = () => navigator.geolocation.getCurrentPosition((p) => {
  geo = { lat: p.coords.latitude, lon: p.coords.longitude };
  $("city").value = `${geo.lat.toFixed(2)}, ${geo.lon.toFixed(2)}`;
}, () => $("ngerr").textContent = "Location permission denied; type a city instead.");
function zoneMinutes(ms, tz) {
  const p = new Intl.DateTimeFormat("en-US", { timeZone: tz, hourCycle: "h23", year: "numeric", month: "2-digit", day: "2-digit", hour: "2-digit", minute: "2-digit", second: "2-digit" }).formatToParts(ms);
  const g = (t) => +p.find((x) => x.type === t).value;
  return Date.UTC(g("year"), g("month") - 1, g("day"), g("hour"), g("minute"), g("second")) / 60000;
}
form.onsubmit = async (e) => {
  e.preventDefault();
  $("ngerr").textContent = "";
  const mode = +form.elements.namedItem("mode").value;
  const seed = Math.floor(Math.random() * 2 ** 52);
  let opts;
  if (mode === 0) {
    const city = $("city").value.trim();
    let loc = geo;
    let name = city;
    let tz = Intl.DateTimeFormat().resolvedOptions().timeZone;
    if (!loc) {
      if (!city)
        return void ($("ngerr").textContent = "Type a city or use your location.");
      try {
        const r = await (await fetch(`https://geocoding-api.open-meteo.com/v1/search?count=1&name=${encodeURIComponent(city)}`)).json();
        if (!r.results?.length)
          return void ($("ngerr").textContent = "City not found.");
        loc = { lat: r.results[0].latitude, lon: r.results[0].longitude };
        name = r.results[0].name;
        tz = r.results[0].timezone || tz;
      } catch {
        return void ($("ngerr").textContent = "Could not reach the weather service. Try Set mode offline.");
      }
    }
    const morning = form.elements.namedItem("arrive").value === "1";
    let start;
    try {
      start = zoneMinutes(Date.now(), tz);
    } catch {
      start = (Date.now() - new Date().getTimezoneOffset() * 60000) / 60000;
    }
    opts = { seed, mode, preset: Math.abs(loc.lat) < 30 ? 4 : 0, lat: loc.lat, lon: loc.lon, city: name, start_min: start, morning };
  } else {
    const d = $("date").valueAsDate || new Date;
    opts = { seed, mode, preset: +$("preset").value, lat: null, lon: null, city: "", start_min: d.getTime() / 60000 };
  }
  pendingSetup = { dog: $("dogname").value.trim() || "Biscuit", preset: +form.elements.namedItem("difficulty").value, guided: form.elements.namedItem("tutorial").value === "0" };
  for (const c of await listCheckpoints())
    await removeFile(c.name), await removeFile(thumbOf(c.name));
  await removeFile(THUMB);
  startGame(null, JSON.stringify(opts), 0);
};
async function loadSave(f, catchUp = true) {
  try {
    const { header, body } = unpack(f);
    const raw = await gz(body, "d");
    startGame(raw, "", catchUp && header.saved > 0 ? Date.now() - header.saved : 0);
  } catch (e) {
    alert(`Could not load the save: ${e}`);
  }
}
function startGame(save, opts, elapsed) {
  playing = false;
  paused = false;
  $("pause").hidden = true;
  $("hud").hidden = true;
  $("loadbar").value = 0.25;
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
  setTimeout(() => (looked = true, updateLookHint()), 25000);
}
var TIPS = [
  "Click the game view to capture the mouse, then move the mouse to look around. Esc pauses.",
  "No mouse capture? Drag with the mouse, or turn with the arrow keys.",
  "The washer's 0° tip strips paint as easily as moss. Start wide, test in a corner.",
  "Hold F with the washer out to see a heat map of missed spots.",
  "Mow no more than a third of the blade at a time, or you scalp the lawn.",
  "Grit the path before a freeze; shovelling packed ice is miserable.",
  "Your phone (P) keeps the agenda, forecast, mail and the memory board."
];
var unlockingOnPurpose = false;
var lockFailed = false;
var looked = false;
function lock() {
  if (!playing || paused || phoneOpen || revealOpen)
    return;
  const p = canvas.requestPointerLock({ unadjustedMovement: true });
  p?.catch?.(() => canvas.requestPointerLock()?.catch?.(() => (lockFailed = true, updateLookHint())));
}
function unlock() {
  if (document.pointerLockElement) {
    unlockingOnPurpose = true;
    document.exitPointerLock();
  }
}
document.addEventListener("pointerlockchange", () => {
  const locked = document.pointerLockElement === canvas;
  if (locked)
    lockFailed = false;
  if (!locked && playing && !paused && !phoneOpen && !revealOpen && !unlockingOnPurpose)
    openPause();
  unlockingOnPurpose = false;
  updateLookHint();
});
document.addEventListener("pointerlockerror", () => (lockFailed = true, updateLookHint()));
function updateLookHint() {
  const locked = document.pointerLockElement === canvas;
  $("lookhint").hidden = !playing || paused || phoneOpen || revealOpen || locked || looked;
  $("lookhint").textContent = lockFailed ? "Drag with the mouse (or use the arrow keys) to look around · Esc pauses" : "Click to look around · then move the mouse to turn · Esc pauses";
}
canvas.addEventListener("click", () => lock());
document.querySelectorAll("#pausenav .mi").forEach((b) => b.onclick = () => pauseTab(b.dataset.tab));
function openPause(tab) {
  if (!playing)
    return;
  if (phoneOpen)
    togglePhone();
  if (!paused)
    grabThumb(THUMB).then(() => paused && worker.postMessage({ t: "pause", on: true }));
  paused = true;
  unlock();
  show(null);
  $("pause").hidden = false;
  $("pinfo").textContent = [hud.date, hud.temp != null && `${Math.round(hud.temp)}°C`, hud.money_on && `£${(+hud.money).toFixed(0)}`].filter(Boolean).join(" · ");
  $("pausebody").hidden = true;
  document.querySelectorAll("#pausenav .mi").forEach((b) => b.classList.remove("cur"));
  if (tab)
    pauseTab(tab);
  document.querySelector(`#pausenav .mi[data-tab="${tab ?? "Resume"}"]`).focus({ preventScroll: true });
  updateLookHint();
}
function resume() {
  paused = false;
  $("pause").hidden = true;
  worker.postMessage({ t: "pause", on: false });
  lock();
  updateLookHint();
}
async function pauseTab(tab) {
  if (tab === "Resume")
    return resume();
  if (tab === "Quit to title") {
    $("pause").hidden = true;
    paused = false;
    await new Promise((r) => (onSaved = r, setTimeout(r, 3000), worker.postMessage({ t: "save" })));
    return titleScreen();
  }
  if (tab === "Checkpoints") {
    $("pause").hidden = true;
    return checkpointsScreen("pause");
  }
  document.querySelectorAll("#pausenav .mi").forEach((b) => b.classList.toggle("cur", b.dataset.tab === tab));
  const el = $("pausebody");
  if (el.hidden || el.dataset.tab !== tab) {
    el.hidden = false;
    el.style.animation = "none";
    el.offsetWidth;
    el.style.animation = "";
  }
  el.dataset.tab = tab;
  if (tab === "Save")
    return panel("Save checkpoint", [{ name: "Save", rows: saveRows }]);
  if (tab === "Settings")
    return panel("Settings", SETTINGS);
  if (tab === "Weather")
    return panel("Weather", WEATHER);
  if (tab === "Controls")
    return panel("Controls", [{ name: "Controls", rows: controlRows }]);
}
var secOf = {};
var cycleSec = (_d) => {};
async function panel(title, secs, el = $("pausebody")) {
  if (!secs.some((s) => s.name === secOf[title]))
    secOf[title] = secs[0].name;
  el.innerHTML = `${secs.length > 1 ? `<nav class="ptabs">${secs.map((s) => `<button data-sec="${esc3(s.name)}">${esc3(s.name)}</button>`).join("")}<i class="tline"></i></nav>` : ""}
    <h2></h2><p class="psub" hidden></p><div class="pgrid"><div class="prows"></div><aside class="phelp" aria-live="polite"></aside></div>`;
  const tabs = [...el.querySelectorAll(".ptabs button")];
  const rowsEl = el.querySelector(".prows");
  const draw = async (keep = false) => {
    const sec = secs.find((s) => s.name === secOf[title]);
    tabs.forEach((t) => t.classList.toggle("on", t.dataset.sec === sec.name));
    const on = tabs.find((t) => t.classList.contains("on"));
    if (on)
      el.querySelector(".tline").style.transform = `translateX(${on.offsetLeft}px) scaleX(${on.offsetWidth / 100})`;
    el.querySelector("h2").textContent = secs.length > 1 ? sec.name : title;
    const idx = keep ? [...rowsEl.querySelectorAll(".opt")].indexOf(document.activeElement) : -1;
    const opts = await sec.rows();
    const sub = el.querySelector(".psub");
    sub.hidden = !sec.sub;
    sub.innerHTML = sec.sub ?? "";
    rowsEl.replaceChildren(...opts.map((o) => typeof o === "string" ? Object.assign(document.createElement("div"), { className: "pgroup", textContent: o }) : optRow(o, () => draw(true))));
    const rows = rowsEl.querySelectorAll(".opt");
    if (idx >= 0)
      return rows[Math.min(idx, rows.length - 1)]?.focus({ preventScroll: true });
    rowsEl.classList.remove("in");
    rowsEl.offsetWidth;
    rowsEl.classList.add("in");
    help(opts.find((o) => typeof o !== "string") ?? null);
    if (el.contains(document.activeElement))
      rows[0]?.focus({ preventScroll: true });
  };
  tabs.forEach((t) => t.onclick = () => (secOf[title] = t.dataset.sec, draw()));
  cycleSec = (d) => {
    if (secs.length < 2)
      return;
    const i = secs.findIndex((s) => s.name === secOf[title]);
    secOf[title] = secs[(i + d + secs.length) % secs.length].name;
    draw();
  };
  await draw();
}
function help(o) {
  const h = document.querySelector(".ov:not([hidden]) .phelp");
  if (!h)
    return;
  h.innerHTML = o ? `<b>${esc3(o.label)}</b>${o.desc ? `<p>${esc3(o.desc)}</p>` : ""}${o.img ? `<img src="${o.img}" alt="">` : ""}` : "";
  h.classList.remove("in");
  h.offsetWidth;
  h.classList.add("in");
}
var pickSel = new Map;
var chev = (c) => `<span class="ch">${c}</span>`;
function optRow(o, redraw) {
  const r = document.createElement("div");
  r.className = "opt";
  r.tabIndex = 0;
  r.innerHTML = `<span class="l">${esc3(o.label)}</span><span class="v"></span>`;
  const v = r.querySelector(".v");
  const meter = o.meter == null ? "" : `<span class="bar cond"><i style="transform:scaleX(${o.meter});background:${o.meter > 0.6 ? "#4cd964" : o.meter > 0.3 ? "#ffcc00" : "#ff3b30"}"></i></span><b class="num">${Math.round(o.meter * 100)}%</b>`;
  const paint = () => {
    if (o.pick)
      v.innerHTML = `${meter}${chev("‹")}<b>${esc3(o.pick[0][pickSel.get(o.label) ?? 0] ?? "")}</b>${chev("›")}`;
    else if (o.bool)
      v.innerHTML = `${chev("‹")}<b>${o.bool[0]() ? "On" : "Off"}</b>${chev("›")}`;
    else if (o.choice)
      v.innerHTML = `${chev("‹")}<b>${esc3(o.choice[2][o.choice[0]()] ?? "")}</b>${chev("›")}`;
    else if (o.range) {
      const [g, , lo, hi, , f] = o.range;
      v.innerHTML = `<span class="bar"><i style="transform:scaleX(${(g() - lo) / (hi - lo)})"></i></span><b class="num">${esc3(f(g()))}</b>`;
    } else if (o.act)
      v.innerHTML = `<b>${esc3(o.act[0]())}</b>${chev("›")}`;
    else if (o.info != null)
      v.innerHTML = o.info;
  };
  if (o.html != null)
    v.innerHTML = o.html;
  const done = async (p) => {
    await p;
    paint();
    saveSettings();
    if (o.redraw)
      redraw();
  };
  const step = (d) => {
    if (o.pick)
      return pickSel.set(o.label, ((pickSel.get(o.label) ?? 0) + d + o.pick[0].length) % o.pick[0].length), paint();
    if (o.bool)
      return done(o.bool[1](!o.bool[0]()));
    if (o.choice)
      return done(o.choice[1]((o.choice[0]() + d + o.choice[2].length) % o.choice[2].length));
    if (o.range) {
      const [g, s, lo, hi, st] = o.range;
      return done(s(Math.min(hi, Math.max(lo, +(g() + d * st).toFixed(4)))));
    }
  };
  const press = () => {
    if (o.pick)
      return done(o.pick[1](pickSel.get(o.label) ?? 0));
    if (o.act) {
      const p = o.act[1]();
      paint();
      return done(p);
    }
    if (o.html != null)
      return r.querySelector("input")?.focus();
    if (!o.range)
      step(1);
  };
  const setFrom = (e, bar) => {
    const [, s, lo, hi, st] = o.range;
    const f = Math.min(1, Math.max(0, (e.clientX - bar.getBoundingClientRect().left) / bar.offsetWidth));
    done(s(+(lo + Math.round(f * (hi - lo) / st) * st).toFixed(4)));
  };
  r.onkeydown = (e) => {
    if (e.target.tagName === "INPUT")
      return e.code === "Enter" && (e.preventDefault(), r.nextElementSibling?.press?.());
    if (e.code === "ArrowLeft" || e.code === "ArrowRight")
      return e.preventDefault(), step(e.code === "ArrowLeft" ? -1 : 1);
    if (e.code === "Enter" || e.code === "Space")
      return e.preventDefault(), press();
  };
  r.onpointerdown = (e) => {
    const t = e.target;
    const bar = t.closest(".bar");
    if (bar) {
      bar.setPointerCapture(e.pointerId);
      bar.onpointermove = (m) => m.buttons && setFrom(m, bar);
      return setFrom(e, bar);
    }
    if (t.closest(".ch"))
      return step(t.textContent === "‹" ? -1 : 1);
    if (t.tagName !== "INPUT")
      press();
  };
  r.onpointermove = (e) => (e.movementX || e.movementY) && !r.contains(document.activeElement) && r.focus({ preventScroll: true });
  r.onfocus = () => help(o);
  r.press = press;
  paint();
  return r;
}
var openOv = () => document.querySelector(".ov:not([hidden])");
addEventListener("keydown", (e) => {
  const ov = openOv();
  if (!ov)
    return;
  const body = ov.querySelector(".ppanel");
  const a = document.activeElement;
  if (a?.closest(".ppanel")) {
    if (a.tagName === "INPUT" && e.code !== "ArrowUp" && e.code !== "ArrowDown")
      return;
    if (e.code === "KeyQ" || e.code === "KeyE")
      return cycleSec(e.code === "KeyQ" ? -1 : 1);
    if (e.code !== "ArrowUp" && e.code !== "ArrowDown")
      return;
    e.preventDefault();
    const rows = [...body.querySelectorAll(".opt")];
    const i = rows.findIndex((r) => r.contains(a));
    rows[Math.min(rows.length - 1, Math.max(0, i + (e.code === "ArrowDown" ? 1 : -1)))]?.focus();
  } else if (a?.closest(".mlist") && e.code === "ArrowRight" && !body.hidden) {
    body.querySelector(".opt")?.focus();
  }
});
document.querySelectorAll(".ov").forEach((ov) => ov.addEventListener("focusin", () => {
  const inPanel = !!document.activeElement.closest(".ppanel");
  ov.querySelector(".hints").innerHTML = inPanel ? `<span><kbd>↑</kbd><kbd>↓</kbd> Move</span><span><kbd>←</kbd><kbd>→</kbd> Adjust</span>${ov.querySelector(".ptabs") ? "<span><kbd>Q</kbd><kbd>E</kbd> Section</span>" : ""}<span><kbd>Esc</kbd> Back</span>` : `<span><kbd>↑</kbd><kbd>↓</kbd> Move</span><span><kbd>${ov.id === "station" ? "→" : "Enter"}</kbd> Select</span><span><kbd>Esc</kbd> ${ov.dataset.esc}</span>`;
}));
var pct = (v) => `${Math.round(v * 100)}%`;
var keyName = (c) => c.replace(/^Key|^Digit/, "").replace(/^(Shift|Control|Alt)(Left|Right)$/, "$1").replace("Control", "Ctrl");
var ACTIONS = [["KeyW", "Forward"], ["KeyS", "Back"], ["KeyA", "Left"], ["KeyD", "Right"], ["KeyE", "Interact"], ["KeyF", "Inspect"], ["KeyP", "Phone"], ["KeyQ", "Watch"], ["KeyR", "Attachment / swap mower"], ["KeyG", "Chemical / grass bag"], ["KeyV", "Washer unit"], ["KeyK", "Camera"], ["ShiftLeft", "Sprint"], ["ControlLeft", "Crouch"], ["KeyB", "Throw the dog's ball"]];
var capturing = "";
var rebind = (code) => new Promise((res) => {
  capturing = code;
  const h = (ev) => {
    ev.preventDefault();
    ev.stopPropagation();
    if (ev.code !== "Escape")
      settings.keys[code] = ev.code;
    capturing = "";
    removeEventListener("keydown", h, true);
    res();
  };
  addEventListener("keydown", h, true);
});
var perf = () => worker.postMessage({ t: "perf", dynres: settings.dynres, cap: settings.cap, quality: settings.quality });
var SETTINGS = [
  { name: "Gameplay", rows: async () => {
    const p = JSON.parse(await call("phone"));
    const r = p.rules;
    const rules = () => call("set_rules", -1, r.money, r.appeal, r.neglect, r.fines, r.auto_return);
    const flag = (k, label, desc) => ({ label, desc, bool: [() => r[k], (v) => (r[k] = v, rules())] });
    return [
      { label: "Difficulty", desc: "Zen: no money, no fines, things decay at half speed. Homeowner: a budget, reminders, then fines. Hardcore: a tight budget and strict neighbours.", choice: [() => r.preset, (i) => call("set_rules", i, true, true, true, true, r.auto_return), ["Zen", "Homeowner", "Hardcore"]], redraw: true },
      flag("money", "Money", "Wages, bills and prices. Off, and everything is free."),
      flag("appeal", "Curb appeal", "The neighbours score how the place looks from the road."),
      flag("neglect", "Neglect", "Left alone, things grow, rot, stain and break."),
      flag("fines", "Fines and letters", "The council writes when things get bad, then it fines you."),
      flag("auto_return", "Auto-return tools", "Tools you leave lying about go back to the shed on their own."),
      ...p.mode === 1 ? [
        { label: "Clock speed", desc: "How fast time passes on the lot.", range: [() => p.clock, (v) => (p.clock = v, call("set_clock", v, p.keep_running)), 1, 60, 0.5, (v) => `${v}×`] },
        { label: "Keep time running", desc: "The lot carries on living while the game is closed.", bool: [() => p.keep_running, (v) => (p.keep_running = v, call("set_clock", p.clock, v))] }
      ] : [{ label: "Clock", desc: "Realistic mode follows real time and real weather: the clock runs at 1.5× and keeps going while you are away.", info: "<b>1.5× · always on</b>" }],
      "Tutorial",
      { label: "Tips", desc: "A short card the first time you meet a new tool, surface, kind of grime or weather. The full handbook is always in Phone › Guide.", bool: [() => p.tutorial.on, (v) => (p.tutorial.on = v, call("coach_set", v))], redraw: true },
      ...p.tutorial.guided ? [{ label: "Guided first day", desc: `You're on step ${p.tutorial.guided} of 8. Skipping keeps the tips.`, act: [() => "Skip", () => (p.tutorial.guided = 0, call("coach_skip"))], redraw: true }] : [],
      { label: "Show tips again", desc: "Forget which tips you've seen, so each shows again the next time it applies.", act: [() => "Reset", () => call("coach_reset")] }
    ];
  } },
  { name: "Graphics", rows: async () => [
    { label: "Quality", desc: "Low suits integrated graphics. Ultra wants a strong graphics card.", choice: [() => settings.quality, (i) => call("set_quality", settings.quality = i), ["Low", "Medium", "High", "Ultra"]] },
    { label: "Dynamic resolution", desc: "Steps the quality down when frames run long, and back up when there is headroom.", bool: [() => settings.dynres, (v) => (settings.dynres = v, perf())] },
    { label: "Frame cap", desc: "30 fps saves power on laptops.", choice: [() => Math.max(0, [30, 60, 0].indexOf(settings.cap)), (i) => (settings.cap = [30, 60, 0][i], perf()), ["30 fps", "60 fps", "Display rate"]] },
    { label: "Field of view", desc: "How wide you see. Wider shows more of the lot; narrower feels closer.", range: [() => settings.fov, (v) => call("set_fov", settings.fov = v), 70, 110, 1, (v) => `${v}°`] }
  ] },
  { name: "Controls", rows: async () => [
    { label: "Mouse sensitivity", desc: "How far the view turns for each movement of the mouse.", range: [() => settings.sens, (v) => settings.sens = v, 0.0005, 0.006, 0.0005, (v) => String(Math.round(v / 0.0005))] },
    { label: "Arrow-key turning", desc: "Turn speed for the arrow keys, for playing without the mouse.", range: [() => settings.turn, (v) => settings.turn = v, 0.5, 5, 0.1, (v) => v.toFixed(1)] },
    { label: "Invert look", desc: "Moving the mouse up looks down.", bool: [() => settings.invert, (v) => settings.invert = v] },
    { label: "Toggle to use tools", desc: "Click once to start using a tool and again to stop, instead of holding the button.", bool: [() => settings.toggleUse, (v) => settings.toggleUse = v] },
    { label: "Head bob", desc: "The view rises and falls with your steps.", bool: [() => settings.bob, (v) => call("set_access", settings.bob = v, settings.cb)] },
    { label: "Camera shake", desc: "Machines and storms shake the view.", bool: [() => settings.shake, (v) => settings.shake = v] },
    { label: "Subtitles", desc: "Captions for sounds that matter: a dripping tap, a barking dog, the postman.", bool: [() => settings.subtitles, (v) => settings.subtitles = v] },
    { label: "Colour-blind overlays", desc: "Heat maps and overlays in blue and orange instead of red and green.", bool: [() => settings.cb, (v) => call("set_access", settings.bob, settings.cb = v)] },
    "Keys",
    ...ACTIONS.map(([c, n]) => ({ label: n, desc: "Press Enter, then the new key. Esc cancels.", act: [() => capturing === c ? "Press a key…" : keyName(settings.keys[c] || c), () => rebind(c)] })),
    { label: "Reset keys", desc: "Every key back to its default.", act: [() => "Reset", () => settings.keys = {}], redraw: true }
  ] },
  { name: "Audio", rows: async () => [["volume", "Master", "Everything at once."], ["vfx", "Effects", "Tools, machines, footsteps."], ["vamb", "Ambience", "Birds, wind, rain, the road."], ["vmus", "Music and radio", "The radio in the shed and the music on the menus."]].map(([k, label, desc]) => ({ label, desc, range: [() => settings[k], (v) => settings[k] = v, 0, 1, 0.1, (v) => String(Math.round(v * 10))] })) }
];
var CHALLENGES = [["Summer of drought", "Weeks of heat and no rain: hosepipe bans and a lawn fighting to stay green."], ["The big freeze", "Two weeks of hard frost with snow either side. Drain the taps."], ["Wet spring", "Rain, rain and more rain, then hail. Slugs love it."], ["Storm season", "Gales, then a hurricane. Tie down what you can."]];
var newEv = { kind: 0, in: 1, days: 2, intensity: 0.7 };
async function weatherState() {
  const p = JSON.parse(await call("phone"));
  const w = p.weather;
  const apply = async (payload) => {
    const err = await call("set_weather_overrides", payload);
    if (err)
      help({ label: "That didn't work", desc: err });
  };
  const state = () => ({ enabled: w.enabled, events: w.events.map((e) => ({ kind: e.kind, start_day: e.start_day, days: e.days, intensity: e.intensity })) });
  return { p, w, apply, state };
}
var WEATHER = [
  { name: "Events", rows: async () => {
    const { p, w, apply, state } = await weatherState();
    return [
      ...p.mode === 0 ? [{ label: "Realistic mode", desc: "The sky follows the real forecast. Turning events off here changes that, and marks this save as modified.", info: "<b>Live weather</b>" }] : [],
      ...w.names.map((n, i) => ({ label: n, desc: `Whether ${n.toLowerCase()} can happen on the lot.`, bool: [() => w.enabled[i], (v) => (w.enabled[i] = v, apply(JSON.stringify(state())))] }))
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
      ...w.events.length ? w.events.map((e, i) => ({ label: `${e.name} · ${e.date}`, desc: `From ${e.date}, for ${e.days} days at ${pct(e.intensity)} intensity.`, act: [() => "Remove", () => {
        const s = state();
        s.events.splice(i, 1);
        return apply(JSON.stringify(s));
      }], redraw: true })) : [{ label: "Nothing scheduled", desc: "Add an event below, or start a challenge.", info: "" }],
      "New event",
      { label: "Kind", desc: "What the sky does.", choice: [() => newEv.kind, (i) => newEv.kind = i, w.names] },
      { label: "Starts in", desc: "Days from today.", range: [() => newEv.in, (v) => newEv.in = v, 0, 60, 1, (v) => v ? `${v} d` : "Today"] },
      { label: "Lasts", desc: "How long it goes on.", range: [() => newEv.days, (v) => newEv.days = v, 0.5, 14, 0.5, (v) => `${v} d`] },
      { label: "Intensity", desc: "From a light touch to the worst of it.", range: [() => newEv.intensity, (v) => newEv.intensity = v, 0, 1, 0.05, pct] },
      { label: "Add event", desc: "Puts it on the calendar.", act: [() => "Add", add], redraw: true }
    ];
  } },
  { name: "Challenges", rows: async () => {
    const { apply } = await weatherState();
    let armed = "", started = "";
    return CHALLENGES.map(([n, d]) => ({ label: n, desc: `${d} Press twice: it replaces everything on the schedule.`, act: [() => armed === n ? "Confirm" : started === n ? "Started ✓" : "Start", () => armed === n ? (armed = "", started = n, apply(n)) : armed = n] }));
  } }
];
async function controlRows() {
  const k = (...ks) => ks.map((x) => `<kbd>${x}</kbd>`).join("");
  const rows = [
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
    ["Gamepad", k("RT", "LB", "Y"), "Sticks move and look, RT uses, LB cycles tools, Y inspects, Start pauses."]
  ];
  return rows.map(([label, info, desc]) => ({ label, info, desc }));
}
async function saveRows() {
  const img = await thumbUrl(THUMB) ?? "";
  let saved = "";
  const desc = "A snapshot of the lot as it is now. Come back to it any time from Checkpoints.";
  return [
    { label: "Name", desc, img, html: `<input id="cpname" placeholder="Optional" maxlength="40" autocomplete="off">` },
    { label: "Save checkpoint", desc, img, act: [() => saved ? "Saved ✓" : "Save", () => {
      if (saved)
        return;
      const label = $("cpname").value.trim();
      const name = `cp-${Date.now()}.homestead`;
      worker.postMessage({ t: "save", name, label });
      readFile(THUMB).then((f) => f && writeFile(thumbOf(name), f));
      saved = name;
    }] }
  ];
}
document.addEventListener("visibilitychange", () => document.hidden && playing && worker.postMessage({ t: "save" }));
addEventListener("pagehide", () => playing && worker.postMessage({ t: "save" }));
var keys = new Set;
var lmb = false;
var useToggled = false;
var dragging = false;
var TOOL_KEYS = 15;
function mapped(code) {
  for (const [def, user] of Object.entries(settings.keys)) {
    if (user === code)
      return def;
    if (def === code && user !== code)
      return "Unbound:" + code;
  }
  return code;
}
addEventListener("keydown", (ev) => {
  if ((ev.target.tagName === "INPUT" || ev.target.tagName === "SELECT") && ev.code !== "Escape")
    return;
  const e = { code: mapped(ev.code), repeat: ev.repeat, preventDefault: () => ev.preventDefault() };
  if (e.code === "Escape") {
    if (revealOpen)
      return dismissReveal();
    if (!$("station").hidden) {
      const cur = $("stnav").querySelector(".mi.cur");
      if (cur && document.activeElement?.closest(".ppanel"))
        return cur.focus();
      return closeStation();
    }
    if (camOn)
      return closeCamera();
    if (phoneOpen)
      return phone.back();
    if (hud.building)
      return void call("build_select", "");
    if (!$("checkpoints").hidden)
      return $("cpback").click();
    if (!$("newgame").hidden)
      return titleScreen();
    if (paused && !$("pausebody").hidden) {
      $("pausebody").hidden = true;
      const cur = document.querySelector("#pausenav .mi.cur");
      cur?.classList.remove("cur");
      return cur?.focus({ preventScroll: true });
    }
    if (paused)
      return resume();
    if (playing)
      return openPause();
    return;
  }
  if (!playing || paused || modalOpen)
    return;
  if (camOn) {
    e.preventDefault();
    if (e.code === "Space")
      shoot();
    else
      panels.camKey(e.code);
    return;
  }
  keys.add(e.code);
  if (!e.repeat)
    busOr(6, 1);
  if (e.code === "Tab") {
    e.preventDefault();
    if (!e.repeat)
      panels.openWheel();
  }
  if (/^Digit[0-9]$/.test(e.code))
    Atomics.store(bus, 7, (+e.code.slice(5) + 9) % 10 + 1);
  if (e.code === "KeyH")
    Atomics.store(bus, 7, 1);
  if (e.code === "KeyE" && !e.repeat)
    busOr(6, 2);
  if (e.code === "KeyR" && !e.repeat)
    busOr(6, 4);
  if (e.code === "KeyG" && !e.repeat)
    busOr(6, 8);
  if (e.code === "KeyV" && !e.repeat)
    busOr(6, 16);
  if (e.code === "KeyP")
    togglePhone();
  if (e.code === "KeyB")
    call("throw_ball");
  if (e.code === "KeyK")
    openCamera();
  if (e.code.startsWith("Arrow") || e.code === "Space")
    e.preventDefault();
});
addEventListener("keyup", (ev) => {
  const e = { code: mapped(ev.code) };
  keys.delete(e.code);
  if (e.code === "Tab" && panels.isWheel()) {
    const t = panels.closeWheel();
    if (t >= 0)
      Atomics.store(bus, 7, t + 1);
  }
});
addEventListener("blur", () => keys.clear());
addEventListener("mousemove", (e) => {
  if (!playing || paused || phoneOpen)
    return;
  const locked = document.pointerLockElement === canvas;
  if (panels.isWheel())
    return panels.wheelMove(e.movementX, e.movementY);
  if (dragging && !looked)
    looked = true, updateLookHint();
  if (locked || dragging) {
    busAdd(0, e.movementX * settings.sens * 1e6 * (camOn ? Math.min(1, panels.cam.fov / 50) : 1));
    busAdd(1, e.movementY * settings.sens * 1e6 * (settings.invert ? -1 : 1));
  }
});
canvas.addEventListener("mousedown", (e) => {
  initAudio();
  if (camOn && document.pointerLockElement === canvas) {
    if (e.button === 0)
      shoot();
    return;
  }
  const locked = document.pointerLockElement === canvas;
  if (!locked) {
    dragging = true;
    return;
  }
  if (e.button === 0) {
    lmb = true;
    if (settings.toggleUse)
      useToggled = !useToggled;
  }
  if (e.button === 2)
    busAdd(2, 1);
});
addEventListener("mouseup", (e) => {
  dragging = false;
  if (e.button === 0)
    lmb = false;
});
canvas.addEventListener("contextmenu", (e) => e.preventDefault());
var wheelAcc = 0;
var wheelT = 0;
canvas.addEventListener("wheel", (e) => {
  if (!playing)
    return;
  if (camOn)
    return panels.camZoom(e.deltaY < 0 ? 1 : -1);
  wheelAcc += e.deltaY * (e.deltaMode === 1 ? 33 : e.deltaMode === 2 ? 400 : 1);
  const now = performance.now();
  if (Math.abs(wheelAcc) >= 100 && now - wheelT > 90) {
    busAdd(2, wheelAcc < 0 ? 1 : -1);
    wheelAcc = 0;
    wheelT = now;
  }
}, { passive: true });
var padPrev = [];
var lastT = performance.now();
var local = new Int32Array(8);
function pump(t) {
  requestAnimationFrame(pump);
  const dt = Math.min((t - lastT) / 1000, 0.1);
  lastT = t;
  if (!playing)
    return;
  const frozen = paused || phoneOpen || revealOpen || modalOpen || camOn;
  const k = (c) => keys.has(c) ? 1 : 0;
  let fwd = k("KeyW") - k("KeyS"), strafe = k("KeyD") - k("KeyA");
  let use = (settings.toggleUse ? useToggled : lmb) || keys.has("Space");
  let inspect = !!k("KeyF"), sprint = !!(k("ShiftLeft") || k("ShiftRight")), crouch = !!(k("ControlLeft") || k("KeyC"));
  const turn = settings.turn * dt;
  if (!frozen) {
    if (!looked && (k("ArrowRight") || k("ArrowLeft") || k("ArrowUp") || k("ArrowDown")))
      looked = true, updateLookHint();
    busAdd(0, (k("ArrowRight") - k("ArrowLeft")) * turn * 1e6);
    busAdd(1, (k("ArrowDown") - k("ArrowUp")) * turn * 0.7 * 1e6);
  }
  const gp = navigator.getGamepads?.()[0];
  if (gp) {
    const dz = (v) => Math.abs(v) < 0.15 ? 0 : v;
    const b = gp.buttons.map((x) => x.pressed);
    const edge = (i) => b[i] && !padPrev[i];
    fwd -= dz(gp.axes[1]);
    strafe += dz(gp.axes[0]);
    if (!frozen) {
      busAdd(0, dz(gp.axes[2]) * 3 * dt * 1e6);
      busAdd(1, dz(gp.axes[3]) * 3 * dt * 1e6 * (settings.invert ? -1 : 1));
    }
    use ||= b[7];
    if (edge(6) || edge(5))
      busAdd(2, 1);
    if (edge(4))
      Atomics.store(bus, 7, ((hud.tool_id ?? 0) + 1) % TOOL_KEYS + 1);
    inspect ||= b[3];
    sprint ||= b[10];
    crouch ||= b[1];
    if (edge(0))
      busOr(6, 2);
    if (edge(8))
      togglePhone();
    if (edge(9))
      paused ? resume() : openPause();
    if (b.some((x, i) => x && !padPrev[i]))
      busOr(6, 1);
    if (hud.busy)
      gp.vibrationActuator?.playEffect?.("dual-rumble", { duration: 50, strongMagnitude: 0.15, weakMagnitude: 0.3 });
    padPrev = b;
  }
  if (frozen)
    fwd = strafe = 0, use = inspect = false;
  Atomics.store(bus, 3, Math.round(fwd * 1000));
  Atomics.store(bus, 4, Math.round(strafe * 1000));
  Atomics.store(bus, 5, (use ? 1 : 0) | (inspect ? 2 : 0) | (sprint ? 4 : 0) | (crouch ? 8 : 0));
  if (!shared) {
    for (let i = 0;i < 8; i++)
      local[i] = Atomics.exchange(bus, i, i >= 3 && i <= 5 ? bus[i] : 0);
    worker.postMessage({ t: "input", v: local });
  }
  const watching = keys.has("KeyQ") || (gp?.buttons[12]?.pressed ?? false);
  if (watching && $("watch").hidden)
    call("coach_note", "watch");
  $("watch").hidden = !watching;
  updateAudio();
}
requestAnimationFrame(pump);
var audio = makeAudio(() => ({ master: settings.volume, effects: settings.vfx, ambience: settings.vamb, music: settings.vmus }), (txt) => subtitle(txt));
function initAudio() {
  audio.init();
}
var subT = 0;
function subtitle(txt) {
  if (!settings.subtitles)
    return;
  $("subs").textContent = txt;
  clearTimeout(subT);
  subT = setTimeout(() => $("subs").textContent = "", 3500);
}
function updateAudio() {
  const hr = (hud.game_min ?? 0) % 1440 / 60;
  const month = hud.date ? ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"].findIndex((m) => hud.date.includes(m)) + 1 : 6;
  const loud = hud.mowing && hud.mow_power === 2 || (hud.spray_p ?? 0) > 0 || (hud.sounds ?? []).some((x) => x === "chainsaw" || x === "blower" || x === "trimmer");
  audio.update(hud, playing && !paused, { rain: hud.rain ?? 0, wind: hud.wind ?? 0, hour: hr, month, ducking: loud ? 1 : 0 });
}
var radioState = "";
function sfx(h) {
  const seen = new Set;
  for (const s of h.sounds ?? [])
    if (!seen.has(s))
      seen.add(s), audio.shot(s);
  const rs = (h.radio ?? [0, 0]).join(",");
  if (rs !== radioState) {
    radioState = rs;
    if (h.radio?.[0])
      audio.radioOn(h.radio[1], `Here's the weather for ${h.date?.split(",")[0]}: ${h.sky?.toLowerCase()}, ${Math.round(h.temp)} degrees, wind ${Math.round(h.wind)} kilometres an hour. ${(h.alerts ?? []).join(". ")}`);
    else
      audio.radioOff();
  }
}
function playClick() {
  audio.shot("shutter");
}
var toastTimer = 0;
function toast(msg) {
  $("toast").innerHTML = `<div>${esc3(msg)}</div>`;
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => $("toast").innerHTML = "", 6000);
}
function drawHud() {
  $("prompt").textContent = hud.prompt;
  const left = hud.spray_left?.length ? ` · still here: ${hud.spray_left.join(", ")}` : "";
  $("spray").textContent = [hud.spraying ? `${hud.spraying[0]}: ${hud.spraying[1].toFixed(0)}% clean${left}` : "", hud.dwell ?? ""].filter(Boolean).join(`
`);
  drawCoach(hud.coach);
  $("inspect").hidden = !hud.inspect;
  $("inspect").textContent = hud.inspect;
  const tools = {
    1: `${hud.unit} · ${hud.attach} · ${hud.nozzle} tip${hud.chem !== "-" ? hud.nozzle.includes("soap") ? ` · spraying ${hud.chem}` : ` · ${hud.chem} loaded (black tip sprays it)` : ""} · hose ${hud.hose.toFixed(0)}/25 m${hud.kinked ? " · KINKED" : ""}${hud.gas ? ` · fuel ${(hud.fuel * 100).toFixed(0)}%` : ""}`,
    2: `Mower · deck ${hud.mow_h} mm · battery ${(hud.battery * 100).toFixed(0)}%`
  };
  $("toolbar").textContent = (hud.tool_id === 1 ? tools[1] : hud.tool_status || hud.tool) + (hud.owned === false ? " — not owned (Shop app)" : "") + "  ·  hold Tab: tools";
  $("status").textContent = [hud.money_on ? `£${hud.money.toFixed(0)}` : "", hud.mail ? `✉ ${hud.mail}` : "", hud.boxes ? `\uD83D\uDCE6 ${hud.boxes} on the driveway` : "", hud.power ? "" : "⚡ Power cut", hud.building ? "\uD83D\uDD28 Build mode" : ""].filter(Boolean).join("   ");
  $("heat").style.opacity = String(Math.min(0.6, hud.heat * 0.6));
  sfx(hud);
  if (!$("watch").hidden)
    $("watch").textContent = `${hud.date}
${hud.season} · ${hud.sky} · ${hud.temp.toFixed(0)}°C · wind ${hud.wind.toFixed(0)} km/h` + (hud.alerts.length ? `
⚠ ${hud.alerts.join(`
⚠ `)}` : "");
  $("lapse").hidden = hud.ff == null;
  if (hud.ff != null) {
    $("lapsebar").value = hud.ff;
    $("lapsetxt").textContent = `Time passes… ${hud.date}`;
  }
  for (const e of hud.events) {
    if (e === "UI:bench") {
      openBench();
      continue;
    }
    if (e === "UI:fridge") {
      openFridge();
      continue;
    }
    if (e === "JOLT") {
      jolt();
      continue;
    }
    if (e.startsWith("TOAST:")) {
      toast(e.slice(6));
      continue;
    }
    if (e.startsWith("FIND:"))
      findQueue.push(e.slice(5));
    else
      toast(e);
  }
  if (findQueue.length && !revealOpen && !hud.busy && !phoneOpen)
    showFind(findQueue.shift());
  if (hud.briefing) {
    phone.show("Chores");
  }
}
var coachKey = "";
function drawCoach(c) {
  const el = $("coach");
  const key = c ? c.key : "";
  if (key === coachKey)
    return;
  coachKey = key;
  if (!c) {
    el.classList.add("off");
    return void setTimeout(() => coachKey || (el.hidden = true), 400);
  }
  const title = esc3(c.title) + (/[.!?]$/.test(c.title) ? "" : ".");
  const body = esc3(c.body).replace(/\[([^\]]+)\]/g, "<kbd>$1</kbd>").replace(/\((<kbd>[^<]*<\/kbd>)\)/g, '<span class="nw">($1)</span>');
  el.innerHTML = `<b>${title}</b> ${body}${c.step ? `<div class="cf">${c.step} / ${c.steps} · skip: Esc › Settings › Gameplay</div>` : ""}`;
  el.hidden = false;
  el.classList.remove("in", "off");
  el.offsetWidth;
  el.classList.add("in");
}
var findQueue = [];
function showFind(txt) {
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
function setModal(open) {
  modalOpen = open;
  if (open)
    unlock();
  else
    lock();
  updateLookHint();
}
function closeStation() {
  $("station").hidden = true;
  $("stnav").querySelectorAll(".mi").forEach((x) => x.remove());
  $("stnav").querySelector(".mbar").style.opacity = "0";
  setModal(false);
}
var stInfo = (msg) => {
  const el = $("stinfo");
  el.textContent = msg;
  el.classList.remove("flash");
  el.offsetWidth;
  el.classList.add("flash");
};
var JOBS = ["Clean", "Replace", "Sharpen", "Top up", "Adjust"];
async function openBench() {
  setModal(true);
  $("station").hidden = false;
  $("stkick").textContent = "Workbench";
  $("stinfo").textContent = "Every machine is parts. Worn parts cause the symptoms; fix them here.";
  $("stfoot").textContent = "Homestead · Workbench";
  const p = JSON.parse(await call("phone"));
  const nav = $("stnav");
  nav.querySelectorAll(".mi").forEach((x) => x.remove());
  const status = (m) => m.symptoms.length ? m.symptoms.join(" · ") : "Running fine";
  p.machines.forEach((m, mi) => {
    const b = document.createElement("button");
    b.className = "mi";
    b.innerHTML = `<b>${esc3(m.name)}</b><span>${esc3(status(m))}</span>`;
    nav.insertBefore(b, nav.querySelector(".mbar"));
    wireMi(b);
    b.addEventListener("focus", () => machine(mi));
    b.onclick = () => $("stbody").querySelector(".opt")?.focus();
  });
  if (!p.machines.length)
    return $("stinfo").textContent = "Nothing to work on yet. Machines you buy turn up here.";
  nav.querySelector(".mi").focus({ preventScroll: true });
}
function machine(mi) {
  const body = $("stbody");
  body.hidden = false;
  const nav = $("stnav");
  nav.querySelectorAll(".mi").forEach((b, k) => b.classList.toggle("cur", k === mi));
  const rows = async () => {
    const m = JSON.parse(await call("phone")).machines[mi];
    nav.querySelectorAll(".mi span")[mi].textContent = m.symptoms.length ? m.symptoms.join(" · ") : "Running fine";
    const sec = secsOf[0];
    const engine = m.parts.some((x) => x[0] === "Spark plug"), fa = Math.round(m.fuel_age);
    sec.sub = `${m.hours.toFixed(0)} hours${engine && fa > 0 ? ` · fuel ${fa} day${fa === 1 ? "" : "s"} old` : ""} · ${m.symptoms.length ? `<span class="warn">${m.symptoms.map(esc3).join(" · ")}</span>` : "running fine"}`;
    const out = ["Parts", ...m.parts.map(([name, cond, ops, price], k) => ({
      label: name,
      desc: `${Math.round(cond * 100)}% condition. ${cond < 0.3 ? "Worn out: this is likely behind the symptoms." : cond < 0.6 ? "Getting worn." : "In good shape."} ←/→ picks the job, Enter does it.`,
      meter: cond,
      pick: [ops.map((o) => `${JOBS[o]}${(o === 1 || o === 3) && price ? ` £${price}` : ""}`), async (i) => stInfo(await call("bench_op", mi, k, ops[i]))],
      redraw: true
    }))];
    if (engine)
      out.push("Fuel", { label: "Fresh fuel", desc: "Drain the old petrol and fill up with fresh. Stale fuel makes engines hard to start.", act: [() => "Do it", async () => stInfo(await call("bench_misc", mi, "refuel"))], redraw: true }, { label: "Add stabiliser", desc: "Keeps the petrol fresh for months.", act: [() => "Do it", async () => stInfo(await call("bench_misc", mi, "stabiliser"))], redraw: true }, { label: "Winterise", desc: "Drain the tank and fog the engine before it is stored for the winter.", act: [() => "Do it", async () => stInfo(await call("bench_misc", mi, "drain"))], redraw: true });
    return out;
  };
  const secsOf = [{ name: nav.querySelectorAll(".mi b")[mi].textContent, rows }];
  return panel(secsOf[0].name, secsOf, body);
}
var DRINK_HELP = ["Power tools, ladders, the ride-on and the car wait until morning.", "All the taste; you can still use the mower after.", "Cold and fizzy. Takes the edge off a hot day.", "Cools you right down.", "Cools you right down.", "A pick-me-up for an early start.", "Straight from the tap. The best thing on a hot day."];
async function openFridge() {
  setModal(true);
  $("station").hidden = false;
  $("stkick").textContent = "Fridge";
  $("stinfo").textContent = "End the day with a cold one on the porch.";
  $("stfoot").textContent = "Homestead · Fridge";
  $("stnav").querySelectorAll(".mi").forEach((x) => x.remove());
  const rows = async () => {
    const p = JSON.parse(await call("phone"));
    const inv = Object.fromEntries(p.eco.inv);
    return [["Beer", "beer"], ["Alcohol-free beer", "na_beer"], ["Soda", "soda"], ["Iced tea", "iced_tea"], ["Lemonade", "lemonade"], ["Coffee", "coffee"], ["Water", "water"]].map(([label, id], k) => ({
      label,
      desc: DRINK_HELP[k],
      act: [() => id === "water" ? "Tap" : `${Math.floor(inv[id] ?? 0)} left`, async () => {
        const msg = await call("drink", k);
        closeStation();
        toast(msg);
      }]
    }));
  };
  const body = $("stbody");
  body.hidden = false;
  await panel("Drinks", [{ name: "Drinks", rows }], body);
  body.querySelector(".opt")?.focus();
}
var panels = makePanels({ call, hud: () => hud });
function openCamera() {
  camOn = true;
  worker.postMessage({ t: "freeze", on: true });
  panels.openCamera();
  $("hud").hidden = true;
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
  if (!settings.shake)
    return;
  canvas.animate([{ transform: "translate(0,0)" }, { transform: "translate(6px,-4px)" }, { transform: "translate(-5px,3px)" }, { transform: "translate(0,0)" }], { duration: 220 });
}
var phone = makePhone({
  call,
  toast: (m) => toast(m),
  hud: () => hud,
  takePhoto: () => openCamera(),
  onOpenChange: (open) => {
    phoneOpen = open;
    if (open)
      unlock();
    else
      lock();
    updateLookHint();
  }
});
function togglePhone() {
  if (!paused)
    phone.toggle();
}
function download(url, name) {
  const a = document.createElement("a");
  a.href = url;
  a.download = name;
  a.click();
  setTimeout(() => URL.revokeObjectURL(url), 2000);
}
async function purgeOldCheckpoints() {
  if (localStorage.getItem("hs-cp-purged"))
    return;
  const names = [];
  for await (const n of (await opfs()).keys())
    if (isCheckpoint(n) || /^cp-\d+\.jpg$/.test(n))
      names.push(n);
  for (const n of names)
    await removeFile(n);
  localStorage.setItem("hs-cp-purged", "1");
}
(async () => {
  await purgeOldCheckpoints();
  navigator.serviceWorker?.register("./sw.js").catch(() => {});
  const gpu = navigator.gpu;
  const adapter = gpu && await gpu.requestAdapter().catch(() => null);
  if (!adapter)
    return show("unsupported");
  show("loading");
  $("loadtip").textContent = TIPS[0];
  const off = canvas.transferControlToOffscreen();
  const [w, h] = canvasSize();
  off.width = w;
  off.height = h;
  worker.postMessage({ t: "boot", canvas: off, bus: shared ? bus.buffer : null, mt: shared, size: [w, h] }, [off]);
  window.__hs = {
    call,
    bus,
    keys,
    worker,
    audio,
    get cpu() {
      return { cpuMs, frameMs };
    },
    get hud() {
      return hud;
    },
    get dts() {
      return dtLog;
    },
    get state() {
      return { booted, playing, paused, phoneOpen, engine };
    },
    look: (x, y) => (busAdd(0, x * settings.sens * 1e6), busAdd(1, y * settings.sens * 1e6)),
    use: (v) => lmb = v,
    adjust: (n) => busAdd(2, n),
    save: () => worker.postMessage({ t: "save" }),
    photo: () => worker.postMessage({ t: "photo" }),
    snap: () => new Promise((r) => (photoWaiter = (b) => {
      const fr = new FileReader;
      fr.onload = () => r(fr.result);
      fr.readAsDataURL(b);
    }, worker.postMessage({ t: "photo" }))),
    newGame: (opts) => startGame(null, JSON.stringify(opts), 0),
    pause: openPause,
    resume,
    bench: openBench,
    fridge: openFridge
  };
})();
