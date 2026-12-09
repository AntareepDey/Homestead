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
var CSS = `
#phone { position: fixed; right: 3.5%; bottom: 3%; height: min(86vh, 820px); aspect-ratio: 9 / 19.3; background: linear-gradient(145deg, #2b2d31, #0c0d0f 40%, #1b1c1f);
  border-radius: 13% / 6.2%; padding: 11px; box-shadow: 0 30px 70px #000c, inset 0 0 0 2px #45474c, inset 0 0 0 4px #111; transform-origin: 80% 100%; animation: ph-in .28s cubic-bezier(.2,.9,.3,1.1);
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
#phone .bat { width: 24px; height: 11px; border: 1.5px solid #fffc; border-radius: 3.5px; position: relative; padding: 1px; }
#phone .bat::after { content: ""; position: absolute; right: -4px; top: 3px; width: 2px; height: 4px; background: #fffc; border-radius: 0 1px 1px 0; }
#phone .bat i { display: block; height: 100%; background: #fff; border-radius: 1.5px; }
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
#phone .vb { flex: 1; overflow-y: auto; overflow-x: hidden; padding: 0 14px 34px; }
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
#phone .cork { background: #b98a5a radial-gradient(#0001 1px, transparent 1px) 0 0 / 6px 6px; } #phone .note { background: #fff8b0; color: #333; padding: 14px; margin: 14px 6px; box-shadow: 2px 4px 8px #0004; font: 15px "Comic Sans MS", "Segoe Print", cursive; position: relative; }
#phone .note::before { content: "\uD83D\uDCCC"; position: absolute; top: -12px; left: 46%; font-size: 20px; }
#phone .cal { display: grid; grid-template-columns: repeat(7, 1fr); gap: 2px; text-align: center; } #phone .cal div { padding: 6px 0; border-radius: 50%; aspect-ratio: 1; display: grid; place-items: center; font-size: 14px; position: relative; }
#phone .cal .today { background: #ff3b30; color: #fff; font-weight: 600; } #phone .cal .ev::after { content: ""; position: absolute; bottom: 2px; width: 5px; height: 5px; border-radius: 50%; background: #ff9500; }
#phone .ph { display: grid; grid-template-columns: repeat(3, 1fr); gap: 2px; } #phone .ph img { width: 100%; aspect-ratio: 1; object-fit: cover; cursor: pointer; }
#phone .ring { display: block; margin: 4px auto 8px; }
#phone .flash { position: absolute; inset: 0; background: #fff; animation: ph-flash .4s forwards; z-index: 9; } @keyframes ph-flash { to { opacity: 0 } }
`;
var APPS = [
  { id: "Chores", ico: "✅", bg: "linear-gradient(135deg,#34c759,#1f9d48)" },
  { id: "Weather", ico: "⛅", bg: "linear-gradient(135deg,#4facfe,#2477d6)" },
  { id: "Mail", ico: "✉️", bg: "linear-gradient(135deg,#5ac8fa,#0a7aff)" },
  { id: "Calendar", ico: "\uD83D\uDCC5", bg: "linear-gradient(135deg,#fff,#e9e9ee)" },
  { id: "Photos", ico: "\uD83C\uDF3C", bg: "linear-gradient(135deg,#fff,#f1f1f4)" },
  { id: "Camera", ico: "\uD83D\uDCF7", bg: "linear-gradient(135deg,#8e8e93,#3a3a3c)" },
  { id: "Neighbour", ico: "\uD83C\uDFE1", bg: "linear-gradient(135deg,#ff9f0a,#ff6a00)" },
  { id: "Memories", ico: "\uD83D\uDCCC", bg: "linear-gradient(135deg,#c69c6d,#8b5e34)" },
  { id: "Clock", ico: "⏰", bg: "linear-gradient(135deg,#1c1c1e,#000)" },
  { id: "Log", ico: "\uD83D\uDCCB", bg: "linear-gradient(135deg,#af52de,#7d2ea8)" },
  { id: "Shop", ico: "\uD83D\uDED2", bg: "linear-gradient(135deg,#ff2d55,#c21844)" },
  { id: "Bank", ico: "\uD83D\uDCB7", bg: "linear-gradient(135deg,#30d158,#0f7a35)" },
  { id: "Garden", ico: "\uD83E\uDD55", bg: "linear-gradient(135deg,#a2d149,#4f8a1b)" },
  { id: "Build", ico: "\uD83D\uDD28", bg: "linear-gradient(135deg,#ffcc00,#d68a00)" },
  { id: "Lawn", ico: "\uD83C\uDF31", bg: "linear-gradient(135deg,#34c759,#0a6b2b)" },
  { id: "Dog", ico: "\uD83D\uDC15", bg: "linear-gradient(135deg,#d6a36e,#8a5a2b)" },
  { id: "Radio", ico: "\uD83D\uDCFB", bg: "linear-gradient(135deg,#5e5ce6,#2c2a9e)" }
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
  let open = false;
  let app = "Home";
  let data = null;
  let mailOpen = null;
  let shopTab = "Tools";
  let photoView = null;
  const wallUrl = { url: "" };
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
          <div class="wdg" data-app="Chores"><div class="muted" style="color:#fffc">Chores</div><div class="big">${g.length ? `${done}/${g.length}` : "✓"}</div><div>${g.length && done === g.length ? "All done \uD83C\uDF89" : g.length ? "jobs done today" : "Nothing known yet"}</div></div>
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
  async function appView(a) {
    const p = data;
    if (a === "Chores") {
      const g = p.chores.filter((c) => !c.custom);
      const done = g.filter((c) => c.done).length;
      const all = g.length > 0 && done === g.length;
      const rows = (list) => list.map((c) => `<div class="row ${c.done ? "done" : ""}"><button class="chk ${c.done ? "on" : ""} ${c.custom ? "man" : ""}" ${c.custom ? `data-tog="${c.i}"` : 'title="Ticks itself off when the job is done"'} aria-label="${c.done ? "done" : "to do"}">${c.done ? "✓" : ""}</button>
          <span class="txt" style="flex:1">${esc(c.text)}</span>${c.done ? `<span class="muted">${esc(c.done)}</span>` : ""}${c.custom || c.done ? `<button class="chk" data-del="${c.i}" title="Remove" style="border:0;color:#c7c7cc">✕</button>` : ""}</div>`).join("");
      return view("Chores", `
        ${all ? `<div class="pc" style="background:linear-gradient(135deg,#34c759,#30b0c7);color:#fff"><b style="font-size:18px">All done for today \uD83C\uDF89</b><div>The neighbours rate the place ${Math.round(p.curb)}/100.</div></div>` : ""}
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
    if (a === "Neighbour") {
      const s = Math.round(p.curb), r = 52, c = 2 * Math.PI * r;
      const col = s > 75 ? "#34c759" : s > 50 ? "#ff9f0a" : "#ff3b30";
      return view("Neighbour's eye", `<div class="pc" style="text-align:center"><svg class="ring" width="140" height="140" viewBox="0 0 140 140"><circle cx="70" cy="70" r="${r}" fill="none" stroke="#e5e5ea" stroke-width="12"/><circle cx="70" cy="70" r="${r}" fill="none" stroke="${col}" stroke-width="12" stroke-linecap="round" stroke-dasharray="${c * s / 100} ${c}" transform="rotate(-90 70 70)"/><text x="70" y="80" text-anchor="middle" font-size="34" font-weight="700" fill="#111">${s}</text></svg>
        <b>Curb appeal</b><div class="muted">Front yard counts 70%, back 30%</div></div>
        <div class="pc">${p.items.map((x, i) => `<div class="row"><span style="flex:1;${i < 3 ? "color:#ff3b30" : ""}">${esc(x[0])}</span><span class="prog" style="width:90px"><i style="width:${Math.max(0, Math.min(100, x[1]))}%;${x[1] < 50 ? "background:#ff3b30" : ""}"></i></span><span style="width:30px;text-align:right">${Math.round(x[1])}</span></div>`).join("")}</div>`);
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
      return view("Shop", `<div class="pc"><div style="display:flex;flex-wrap:wrap;gap:6px">${cats.map((c) => `<button class="btn" data-tab="${c}" style="padding:4px 10px;${c === tab ? "" : "background:#c7c7cc;color:#111"}">${c}</button>`).join("")}</div>
        ${p.eco.on ? `<div class="muted" style="margin-top:6px">Balance £${p.eco.balance.toFixed(2)} · delivery £4.95</div>` : `<div class="muted" style="margin-top:6px">Zen: everything is free</div>`}</div><div class="pc">${body}</div>`);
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
          <div><label><input type="checkbox" data-gh="vents" ${gh.vents ? "checked" : ""}> Vents open</label> <label><input type="checkbox" data-gh="heater" ${gh.heater ? "checked" : ""}> Heater</label> <label><input type="checkbox" data-gh="auto" ${gh.auto_vents ? "checked" : ""}> Auto vents</label></div></div>
        <div class="pc"><b>Compost</b> ${g.compost.greens.toFixed(0)} kg greens · ${g.compost.browns.toFixed(0)} kg browns · ${g.compost.done.toFixed(0)} kg ready · ${g.compost.heat.toFixed(0)}°C
          <div class="muted">Aim for about two parts browns (leaves) to one part greens (clippings). Turn it at the bins (E).</div></div>
        ${g.beds.map((b) => `<div class="pc"><b>${esc(b.name)}</b> <span class="muted">soil ${(b.moist * 100).toFixed(0)}% · weeds ${(b.weeds * 100).toFixed(0)}%${b.mulch > 0.2 ? " · mulched" : ""}</span>
          ${b.plants.map((pl) => `<div class="row"><span style="flex:1">${esc(pl[0])}</span><span class="muted">${esc(pl[1])}${pl[2] >= 0.95 ? " · ripe!" : ""}${pl[4] ? [" ", " · aphids", " · slugs", " · caterpillars", " · birds", " · rabbits"][pl[4]] : ""}</span></div>`).join("") || `<div class="muted">Empty — plant with the seeds tool.</div>`}
          <div><button class="btn" data-mulch="${b.i}" style="padding:3px 8px">Mulch</button> <button class="btn" data-comp="${b.i}" style="padding:3px 8px">Add compost</button> <button class="btn" data-net="${b.i}" style="padding:3px 8px">Net</button> <button class="btn" data-fence="${b.i}" style="padding:3px 8px">Rabbit fence</button></div></div>`).join("")}
        ${g.sprinklers.length ? `<div class="pc"><b>Sprinkler timers</b>${g.sprinklers.map((sp) => `<div class="row">#${sp[0]} start <input type="number" min="0" max="23" value="${sp[1]}" data-sph="${sp[0]}" style="width:3.5em">:00 for <input type="number" min="0" max="240" value="${sp[2]}" data-spm="${sp[0]}" style="width:4em"> min <label><input type="checkbox" data-spon="${sp[0]}" ${sp[3] ? "checked" : ""}> on</label></div>`).join("")}<div class="muted">Water in the morning: evening watering breeds fungus.</div></div>` : ""}
        ${g.robot[0] ? `<div class="pc"><b>Robot mower</b> <button class="btn" data-robot style="padding:3px 8px">Start schedule (every other evening)</button></div>` : ""}
        <div class="pc"><b>Basket</b> ${g.produce.length ? g.produce.map((x) => `${x[1].toFixed(1)} kg ${esc(x[0])} (${(x[2] * 100).toFixed(0)}%)`).join(", ") + ` — sell at the stand by the road (E)` : `<span class="muted">empty</span>`}</div>
        <div class="pc"><b>Seeds</b> ${g.seeds.map((x) => `${esc(x[0])} ×${x[1]}`).join(", ") || "none"}</div>`);
    }
    if (a === "Build") {
      const ITEMS = [["bed", "Raised bed", 85], ["gravel", "Gravel path", 40], ["stones", "Stepping stones", 30], ["fence", "Fence panel", 45], ["sprinkler", "Sprinkler", 25], ["drip", "Drip line", 20], ["pathlight", "Path light", 18], ["bench", "Bench", 140], ["butt", "Rain butt", 55], ["pond", "Wildlife pond", 160], ["apple", "Apple sapling", 28], ["pear", "Pear sapling", 30], ["plum", "Plum sapling", 30], ["bin", "Compost bin", 45], ["potty", "Dog gravel potty", 35], ["birdhouse", "Birdhouse (built)", 0], ["firering", "Stone fire ring", 60], ["grill", "Gas grill", 320], ["kettle", "Charcoal kettle", 120], ["smoker", "Offset smoker", 450], ["picnic", "Picnic table (built)", 0], ["strings", "String lights", 35], ["planter", "Planter (built)", 0], ["doghouse", "Dog house (built)", 0]];
      const PRJ = [["deck", "Back deck extension"], ["pergola", "Pergola"], ["fence", "New fence line"], ["pad", "Concrete workshop pad"], ["glasshouse", "Rebuild the 1920s glasshouse"]];
      const REF = [["seal", "Driveway sealcoat"], ["stain_deck", "Deck stain"], ["stain_fence", "Fence stain"], ["paint_door", "Garage door repaint"]];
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
        <div class="pc"><button class="btn" data-ball>Throw the ball (B)</button><div class="muted" style="margin-top:6px">Bowls are by the back door (E). Bath: the hose on its gentle setting. A gravel potty area (Build) stops the yellow spots. If ${esc(dg.name)} paws at the lawn, something may be buried there.</div></div>`);
    }
    if (a === "Radio") {
      const [on, ch] = p.life.radio;
      const CH = ["Rock 98", "Country Gold", "Classic Hits", "Chill FM", "SportsTalk 1210"];
      return view("Radio", `<div class="pc" style="text-align:center"><div style="font-size:54px">\uD83D\uDCFB</div><b>${on ? esc(CH[ch]) : "Off"}</b><div class="muted">The bulletin reads the real forecast and warnings.</div></div>
        <div class="pc">${CH.map((c, k) => `<div class="row"><span style="flex:1">${esc(c)}</span><button class="btn" data-radio="${k}" style="padding:3px 10px">${on && ch === k ? "On air" : "Tune"}</button></div>`).join("")}<button class="btn" data-radio="-1" style="margin-top:8px;background:#8e8e93">Switch off</button></div>`, "dark");
    }
    if (a === "Log") {
      return view("Log", p.log.length ? `<div class="pc">${p.log.map((x) => `<div class="row"><span>${esc(x)}</span></div>`).join("")}</div>` : `<p class="muted">Quiet so far.</p>`);
    }
    if (a === "Clock") {
      return view("Alarm", `<div class="pc" style="text-align:center"><div class="muted">WAKE ME AT</div>
        <select id="ph-wake" style="font-size:44px;font-weight:200;border:0;background:none;text-align:center">${[4, 5, 6, 7, 8, 9, 10, 11].map((h) => `<option value="${h}" ${h === 6 ? "selected" : ""}>${String(h).padStart(2, "0")}:00</option>`).join("")}</select>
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
        ${p.weather.events.map((e) => `<div class="row"><span style="width:60px">${esc(e.date)}</span><span>\uD83D\uDDD3️ ${esc(e.name)} · ${e.days} days</span></div>`).join("")}</div>`);
    }
    if (a === "Photos") {
      if (photoView) {
        const f = await readFile(photoView);
        const url = f ? URL.createObjectURL(new Blob([f], { type: "image/png" })) : "";
        return view("Photo", `<img src="${url}" style="width:100%;border-radius:12px"><p style="display:flex;gap:8px"><a class="btn" href="${url}" download="${esc(photoView)}" style="text-decoration:none;flex:1;text-align:center">Download</a><button class="btn" data-wall>Wallpaper</button><button class="btn" data-delphoto style="background:#ff3b30">Delete</button></p>`, "dark");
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
          thumbs.push(`<img data-photo="${n}" src="${URL.createObjectURL(new Blob([f], { type: "image/png" }))}" alt="photo">`);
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
      if (typeof r === "string" && r)
        d.toast(r);
      render(false);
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
    on("[data-radio]", (el) => {
      const k = +el.dataset.radio;
      d.call("set_radio", k >= 0, Math.max(k, 0));
    });
    root.querySelectorAll("[data-place]").forEach((el) => el.onclick = () => {
      d.call("build_select", el.dataset.place);
      d.toast("Build mode: walk to the spot and left-click to place (wheel rotates, Esc cancels)");
      toggle(false);
    });
    root.querySelectorAll("[data-gh]").forEach((el) => el.onchange = () => d.call("greenhouse", el.dataset.gh, el.checked));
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
  setInterval(() => open && app !== "Photos" && !root.contains(document.activeElement) && render(false), 3000);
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
#wheel { position: fixed; inset: 0; display: grid; place-items: center; pointer-events: none; z-index: 20; }
#wheel .ring { position: relative; width: 460px; height: 460px; border-radius: 50%; background: radial-gradient(#0008 30%, #000b 31%, #000a 70%, #0000 71%); }
#wheel .it { position: absolute; width: 74px; height: 74px; margin: -37px; border-radius: 50%; display: grid; place-items: center; text-align: center; font: 11px/1.1 system-ui; color: #fff; background: #ffffff18; transition: transform .08s, background .08s; }
#wheel .it b { font-size: 26px; display: block; }
#wheel .it.sel { background: #5a8a5acc; transform: scale(1.18); }
#wheel .it.no { opacity: .35; }
#wheel .mid { position: absolute; left: 50%; top: 50%; transform: translate(-50%, -50%); font: 600 15px system-ui; color: #fff; text-align: center; width: 160px; }
.panel { position: fixed; left: 50%; top: 50%; transform: translate(-50%, -50%); width: min(760px, 92vw); max-height: 84vh; overflow: auto; background: #1b1d1b; border: 1px solid #3a4a3a; border-radius: 14px; padding: 18px 22px; z-index: 15; box-shadow: 0 20px 60px #000c; }
.panel h2 { margin: 0 0 10px; } .panel .close { position: absolute; right: 14px; top: 12px; }
.panel .mach { border-top: 1px solid #2c362c; padding: 10px 0; }
.panel .part { display: grid; grid-template-columns: 170px 1fr auto; gap: 10px; align-items: center; margin: 4px 0; }
.panel .bar { height: 8px; border-radius: 4px; background: #333; overflow: hidden; } .panel .bar i { display: block; height: 100%; }
.panel .sym { color: #f99; font-size: 13px; } .panel button { margin: 2px; padding: 3px 9px; font-size: 13px; }
.panel .drinks { display: grid; grid-template-columns: repeat(auto-fill, minmax(150px, 1fr)); gap: 10px; }
.panel .drink { padding: 14px; border-radius: 12px; background: #263026; text-align: center; cursor: pointer; border: 1px solid #3a4a3a; }
.panel .drink b { font-size: 34px; display: block; }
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
    sel = cur;
    vx = vy = 0;
    const n = tools.length;
    wheel.innerHTML = `<div class="ring">${tools.map((t, i) => {
      const a = i / n * Math.PI * 2 - Math.PI / 2;
      return `<div class="it ${i === cur ? "sel" : ""} ${t[1] ? "" : "no"}" data-i="${i}" style="left:${230 + Math.cos(a) * 185}px;top:${230 + Math.sin(a) * 185}px"><span><b>${ICONS[i] ?? "•"}</b>${esc2(t[0])}</span></div>`;
    }).join("")}<div class="mid" id="wheelmid">${esc2(tools[cur]?.[0] ?? "")}</div></div>`;
    wheel.hidden = false;
    wheelOpen = true;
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
    sel = (Math.round(a / (Math.PI * 2) * n) % n + n) % n;
    wheel.querySelectorAll(".it").forEach((el, i) => el.classList.toggle("sel", i === sel));
    const mid = wheel.querySelector("#wheelmid");
    if (mid)
      mid.textContent = `${tools[sel]?.[0] ?? ""}${tools[sel]?.[1] ? "" : " (not owned)"}`;
    const len = Math.hypot(vx, vy);
    if (len > 200)
      vx *= 200 / len, vy *= 200 / len;
  }
  function closeWheel() {
    wheelOpen = false;
    wheel.hidden = true;
    return sel;
  }
  const panel = document.createElement("div");
  panel.className = "panel";
  panel.hidden = true;
  document.body.append(panel);
  let modal = false;
  function show(html) {
    panel.innerHTML = `<button class="close">Close (Esc)</button>${html}`;
    panel.hidden = false;
    panel.querySelector(".close").onclick = close;
    if (!modal)
      d.onModal(modal = true);
  }
  function close() {
    panel.hidden = true;
    if (modal)
      d.onModal(modal = false);
  }
  const OPS = ["Clean", "Replace", "Sharpen", "Top up", "Adjust"];
  async function bench() {
    const p = JSON.parse(await d.call("phone"));
    const col = (c) => c > 0.6 ? "#4cd964" : c > 0.3 ? "#ffcc00" : "#ff3b30";
    show(`<h2>\uD83D\uDD27 Workbench</h2><p class="muted">Every machine is parts with a condition; symptoms come from worn parts. Fix them here.</p>` + p.machines.map((m, mi) => `<div class="mach"><b>${esc2(m.name)}</b> <span class="muted">${m.hours.toFixed(0)} h${m.fuel_age > 0 && m.parts.some((x) => x[0] === "Spark plug") ? ` · fuel ${m.fuel_age.toFixed(0)} days old` : ""}</span>
        ${m.symptoms.length ? `<div class="sym">⚠ ${m.symptoms.map(esc2).join(" · ")}</div>` : `<div class="muted">Running fine.</div>`}
        ${m.parts.map((pt, pi) => `<div class="part"><span>${esc2(pt[0])}</span><span class="bar"><i style="width:${pt[1] * 100}%;background:${col(pt[1])}"></i></span><span>${pt[2].map((o) => `<button data-op="${mi},${pi},${o}">${OPS[o]}${o === 1 || o === 3 ? ` £${pt[3]}` : ""}</button>`).join("")}</span></div>`).join("")}
        ${m.parts.some((x) => x[0] === "Spark plug") ? `<div><button data-misc="${mi},refuel">Fresh fuel</button><button data-misc="${mi},stabiliser">Add stabiliser</button><button data-misc="${mi},drain">Winterise (drain + fog)</button></div>` : ""}</div>`).join(""));
    panel.querySelectorAll("[data-op]").forEach((b) => b.onclick = async () => {
      const [m, pt, o] = b.dataset.op.split(",").map(Number);
      d.toast(await d.call("bench_op", m, pt, o));
      bench();
    });
    panel.querySelectorAll("[data-misc]").forEach((b) => b.onclick = async () => {
      const [m, w] = b.dataset.misc.split(",");
      d.toast(await d.call("bench_misc", +m, w));
      bench();
    });
  }
  const DRINKS = [["\uD83C\uDF7A", "Beer", "beer"], ["\uD83C\uDF7B", "Alcohol-free beer", "na_beer"], ["\uD83E\uDD64", "Soda", "soda"], ["\uD83E\uDDCB", "Iced tea", "iced_tea"], ["\uD83C\uDF4B", "Lemonade", "lemonade"], ["☕", "Coffee", "coffee"], ["\uD83D\uDCA7", "Water", "water"]];
  async function fridge() {
    const p = JSON.parse(await d.call("phone"));
    const inv = Object.fromEntries(p.eco.inv);
    show(`<h2>\uD83E\uDDCA Fridge</h2><p class="muted">End the day with a cold one on the porch. After a beer, power tools, ladders, the ride-on and the car wait until morning. Water and iced drinks clear the heat.</p>
      <div class="drinks">${DRINKS.map((x, k) => `<div class="drink" data-k="${k}"><b>${x[0]}</b>${x[1]}<div class="muted">${x[2] === "water" ? "tap" : `${Math.floor(inv[x[2]] ?? 0)} left`}</div></div>`).join("")}</div>`);
    panel.querySelectorAll("[data-k]").forEach((b) => b.onclick = async () => {
      d.toast(await d.call("drink", +b.dataset.k));
      close();
    });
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
    bench,
    fridge,
    close,
    isModal: () => modal,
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
    shutter: [() => (thump(5000, 0.03, 0.4), setTimeout(() => thump(3000, 0.04, 0.3), 60)), "[shutter]"]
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
    const MAT_HZ = [1500, 1700, 2600, 1300, 1200, 1200, 3800, 900, 950, 3200, 1000];
    const p = Math.min((h.spray_p ?? 0) / 0.15, 1);
    spray.g.gain.setTargetAtTime(p * 0.3, t, 0.05);
    spray.f.frequency.setTargetAtTime((MAT_HZ[h.spray_mat ?? 0] ?? 1400) * (1.2 - Math.min(h.spray_dist ?? 0, 4) * 0.1), t, 0.05);
    let hz = 0, gain = 0, cutoff = 500, wh = 0, whHz = 0;
    if (h.tool_id === 1 && h.busy) {
      hz = h.gas ? 38 : 95;
      gain = h.gas ? 0.12 : 0.05;
    }
    if (h.tool_id === 2) {
      const load = Math.min(h.mow_load ?? 0, 2.5);
      if (h.mow_power === 2 && h.engine) {
        hz = (h.mowing ? 55 : 32) * (1 - Math.min(load, 1.5) * 0.18);
        gain = h.mowing ? 0.16 : 0.08;
        cutoff = 700 - load * 120;
      } else if (h.mow_power === 1 && h.mowing) {
        wh = 0.05;
        whHz = 1100 * (1 - Math.min(load, 1.5) * 0.15);
        hz = 190 * (1 - load * 0.1);
        gain = 0.03;
      } else if (h.mow_power === 0 && h.mowing) {
        hiss.f.frequency.setTargetAtTime(4500, t, 0.05);
        hiss.g.gain.setTargetAtTime(0.06, t, 0.05);
      }
    }
    if ((h.sounds ?? []).includes("trimmer"))
      hz = 120, gain = 0.1, cutoff = 2500;
    if ((h.sounds ?? []).includes("chainsaw"))
      hz = 140, gain = 0.18, cutoff = 3000;
    if ((h.sounds ?? []).includes("blower")) {
      hiss.f.frequency.setTargetAtTime(1200, t, 0.05);
      hiss.g.gain.setTargetAtTime(0.18, t, 0.05);
    } else if ((h.sounds ?? []).includes("hose")) {
      hiss.f.frequency.setTargetAtTime(3500, t, 0.05);
      hiss.g.gain.setTargetAtTime(0.07, t, 0.05);
    } else if (!(h.tool_id === 2 && h.mow_power === 0 && h.mowing))
      hiss.g.gain.setTargetAtTime(0, t, 0.15);
    motor.o.frequency.setTargetAtTime(Math.max(hz, 1), t, 0.12);
    motor.o2.frequency.setTargetAtTime(Math.max(hz * 0.5, 1), t, 0.12);
    motor.f.frequency.setTargetAtTime(cutoff, t, 0.1);
    motor.g.gain.setTargetAtTime(gain, t, 0.12);
    whine.o.frequency.setTargetAtTime(Math.max(whHz, 1), t, 0.1);
    whine.g.gain.setTargetAtTime(wh, t, 0.1);
    wind.g.gain.setTargetAtTime(Math.min(env.wind / 60, 1) * 0.12, t, 0.5);
    wind.f.frequency.setTargetAtTime(250 + env.wind * 8, t, 0.5);
    rain.g.gain.setTargetAtTime(Math.min(env.rain / 4, 1) * 0.15, t, 0.5);
    const summerNight = env.month >= 6 && env.month <= 8 && (env.hour > 21 || env.hour < 4);
    crickets.g.gain.setTargetAtTime(summerNight ? 0.015 : 0, t, 1);
    const dawn = env.month >= 3 && env.month <= 7 && env.hour > 4.5 && env.hour < 8.5 && env.rain < 0.5;
    if (dawn && Math.random() < 0.04) {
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
  return { init, update, shot, radioOn, radioOff, speak, get ctx() {
    return ac;
  } };
}

// web/main.ts
var $ = (id) => document.getElementById(id);
var canvas = $("c");
var show = (id) => document.querySelectorAll(".screen").forEach((s) => s.hidden = s.id !== id);
var esc3 = (s) => String(s).replace(/[&<>"]/g, (c) => `&#${c.charCodeAt(0)};`);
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
      break;
    case "photo":
      if (photoWaiter) {
        const fr = new FileReader;
        const r = photoWaiter;
        fr.onload = () => r(fr.result);
        fr.readAsDataURL(m.blob);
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
  let info = "";
  if (f) {
    try {
      const h = unpack(f).header;
      info = `${esc3(h.date)} · ${esc3(h.place)} · ${h.mode === 0 ? "Realistic" : "Set"} mode`;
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
    titleScreen();
  };
  i.click();
};
var cpBack = "menu";
async function checkpointsScreen(back) {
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
    row.innerHTML = `<span><b>${esc3(c.header.label || c.header.date)}</b><br><span class="muted">${esc3(c.header.date)} · saved ${esc3(when)}</span></span><span></span>`;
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
        await removeFile(c.name), checkpointsScreen(back);
    });
    box.append(row);
  }
}
$("cpback").onclick = () => cpBack === "pause" ? openPause("Checkpoints") : titleScreen();
var form = $("ngform");
var geo = null;
form.addEventListener("change", () => {
  const set = form.elements.namedItem("mode").value === "1";
  $("realopts").hidden = set;
  $("setopts").hidden = !set;
});
$("date").valueAsDate = new Date;
$("ngback").onclick = () => titleScreen();
$("geo").onclick = () => navigator.geolocation.getCurrentPosition((p) => {
  geo = { lat: p.coords.latitude, lon: p.coords.longitude };
  $("city").value = `${geo.lat.toFixed(2)}, ${geo.lon.toFixed(2)}`;
}, () => $("ngerr").textContent = "Location permission denied; type a city instead.");
var localMinutes = (ms) => (ms - new Date(ms).getTimezoneOffset() * 60000) / 60000;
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
    if (!loc) {
      if (!city)
        return void ($("ngerr").textContent = "Type a city or use your location.");
      try {
        const r = await (await fetch(`https://geocoding-api.open-meteo.com/v1/search?count=1&name=${encodeURIComponent(city)}`)).json();
        if (!r.results?.length)
          return void ($("ngerr").textContent = "City not found.");
        loc = { lat: r.results[0].latitude, lon: r.results[0].longitude };
        name = r.results[0].name;
      } catch {
        return void ($("ngerr").textContent = "Could not reach the weather service. Try Set mode offline.");
      }
    }
    opts = { seed, mode, preset: Math.abs(loc.lat) < 30 ? 4 : 0, lat: loc.lat, lon: loc.lon, city: name, start_min: localMinutes(Date.now()) };
  } else {
    const d = $("date").valueAsDate || new Date;
    opts = { seed, mode, preset: +$("preset").value, lat: null, lon: null, city: "", start_min: d.getTime() / 60000 };
  }
  pendingSetup = { dog: $("dogname").value || "Biscuit", breed: +$("breed").value, preset: +$("difficulty").value };
  for (const c of await listCheckpoints())
    await removeFile(c.name);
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
    call("adopt_dog", s.dog, s.breed);
    call("set_rules", s.preset, true, true, true, true, false);
  }
  show(null);
  $("hud").hidden = false;
  playing = true;
  lock();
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
  $("lookhint").hidden = !playing || paused || phoneOpen || revealOpen || locked;
  $("lookhint").textContent = lockFailed ? "Drag with the mouse (or use the arrow keys) to look around · Esc pauses" : "Click to look around · then move the mouse to turn · Esc pauses";
}
canvas.addEventListener("click", () => lock());
var PAUSE_TABS = ["Resume", "Settings", "Weather", "Checkpoints", "Controls", "Quit to title"];
function openPause(tab = "Settings") {
  if (!playing)
    return;
  if (phoneOpen)
    togglePhone();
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
async function pauseTab(tab) {
  if (tab === "Resume")
    return resume();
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
    const ACTIONS = [["KeyW", "Forward"], ["KeyS", "Back"], ["KeyA", "Left"], ["KeyD", "Right"], ["KeyE", "Interact"], ["KeyF", "Inspect"], ["KeyP", "Phone"], ["KeyQ", "Watch"], ["KeyR", "Attachment / swap mower"], ["KeyG", "Chemical / grass bag"], ["KeyV", "Washer unit"], ["KeyK", "Camera"], ["ShiftLeft", "Sprint"], ["ControlLeft", "Crouch"], ["KeyB", "Throw the dog's ball"]];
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
    $("s-pre").value = String(r.preset);
    $("s-q").value = String(settings.quality);
    $("s-cap").value = String(settings.cap);
    const rules = (preset) => call("set_rules", preset, $("s-money").checked, $("s-appeal").checked, $("s-neglect").checked, $("s-fines").checked, $("s-ret").checked);
    $("s-pre").onchange = async (e) => (await rules(+e.target.value), pauseTab("Settings"));
    for (const id of ["s-money", "s-appeal", "s-neglect", "s-fines", "s-ret"])
      $(id).onchange = () => rules(-1);
    $("s-q").onchange = (e) => call("set_quality", settings.quality = +e.target.value);
    $("s-dyn").onchange = (e) => worker.postMessage({ t: "perf", dynres: settings.dynres = e.target.checked, cap: settings.cap, quality: settings.quality });
    $("s-cap").onchange = (e) => worker.postMessage({ t: "perf", dynres: settings.dynres, cap: settings.cap = +e.target.value, quality: settings.quality });
    $("s-fov").oninput = (e) => (call("set_fov", settings.fov = +e.target.value), $("s-fovv").textContent = `${settings.fov}°`);
    $("s-sens").oninput = (e) => settings.sens = +e.target.value;
    $("s-turn").oninput = (e) => settings.turn = +e.target.value;
    $("s-inv").onchange = (e) => settings.invert = e.target.checked;
    $("s-tog").onchange = (e) => settings.toggleUse = e.target.checked;
    $("s-bob").onchange = (e) => call("set_access", settings.bob = e.target.checked, settings.cb);
    $("s-cb").onchange = (e) => call("set_access", settings.bob, settings.cb = e.target.checked);
    $("s-shake").onchange = (e) => settings.shake = e.target.checked;
    $("s-subs").onchange = (e) => settings.subtitles = e.target.checked;
    for (const [id, k] of [["s-vol", "volume"], ["s-vfx", "vfx"], ["s-vamb", "vamb"], ["s-vmus", "vmus"]])
      $(id).oninput = (e) => settings[k] = +e.target.value;
    el.querySelectorAll("[data-bind]").forEach((b) => b.onclick = () => {
      b.textContent = "press a key…";
      const h = (ev) => {
        ev.preventDefault();
        ev.stopPropagation();
        if (ev.code !== "Escape")
          settings.keys[b.dataset.bind] = ev.code;
        saveSettings();
        removeEventListener("keydown", h, true);
        pauseTab("Settings");
      };
      addEventListener("keydown", h, true);
    });
    $("s-keyreset").onclick = () => (settings.keys = {}, saveSettings(), pauseTab("Settings"));
    el.oninput = el.onchange = saveSettings;
    if (p.mode === 1) {
      const apply = () => {
        const v = +$("s-clock").value;
        $("s-clockv").textContent = `${v}×`;
        call("set_clock", v, $("s-keep").checked);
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
async function weatherTab(el) {
  const p = JSON.parse(await call("phone"));
  const w = p.weather;
  const realistic = p.mode === 0;
  el.innerHTML = `<h2>Weather</h2>
    ${realistic ? `<p class="worst">Realistic mode follows real weather. Adding events layers them on top and marks this save “modified”.</p>` : ""}
    <h3>Events that can happen</h3><div id="w-en" class="grid"></div>
    <h3>Challenge presets</h3><p id="w-pre"></p>
    <h3>Scheduled events</h3><div id="w-list"></div>
    <h3>Add an event</h3>
    <p><select id="w-kind">${w.names.map((n, i) => `<option value="${i}">${esc3(n)}</option>`).join("")}</select>
      in <input id="w-in" type="number" min="0" max="365" value="1" style="width:4em"> days,
      lasting <input id="w-days" type="number" min="0.1" max="60" step="0.5" value="2" style="width:4em"> days,
      intensity <input id="w-int" type="range" min="0" max="1" step="0.05" value="0.7">
      <button id="w-add">Add</button></p><p id="w-err" class="worst"></p>`;
  const apply = async (payload) => {
    const err = await call("set_weather_overrides", payload);
    if (err)
      $("w-err").textContent = err;
    else
      weatherTab(el);
  };
  const state = () => ({ enabled: w.enabled, events: w.events.map((e) => ({ kind: e.kind, start_day: e.start_day, days: e.days, intensity: e.intensity })) });
  w.names.forEach((n, i) => {
    const l = document.createElement("label");
    l.innerHTML = `<input type="checkbox" ${w.enabled[i] ? "checked" : ""}> ${esc3(n)}`;
    l.querySelector("input").onchange = (e) => {
      const s = state();
      s.enabled[i] = e.target.checked;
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
  w.events.forEach((e, i) => {
    const row = document.createElement("div");
    row.className = "slot";
    row.innerHTML = `<span>${esc3(e.name)} from ${esc3(e.date)} for ${e.days} days · intensity ${(e.intensity * 100).toFixed(0)}%</span>`;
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
    s.events.push({ kind: +$("w-kind").value, start_day: w.today + +$("w-in").value, days: +$("w-days").value, intensity: +$("w-int").value });
    apply(JSON.stringify(s));
  };
}
$("cpsave").onclick = () => {
  const label = prompt("Name this checkpoint (optional):", "") ?? "";
  worker.postMessage({ t: "save", name: `cp-${Date.now()}.homestead`, label });
};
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
  if (ev.target.tagName === "INPUT" || ev.target.tagName === "SELECT")
    return;
  const e = { code: mapped(ev.code), repeat: ev.repeat, preventDefault: () => ev.preventDefault() };
  if (e.code === "Escape") {
    if (revealOpen)
      return dismissReveal();
    if (panels.isModal())
      return panels.close();
    if (camOn)
      return closeCamera();
    if (phoneOpen)
      return phone.back();
    if (hud.building)
      return void call("build_select", "");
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
  $("watch").hidden = !(keys.has("KeyQ") || (gp?.buttons[12]?.pressed ?? false));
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
  $("spray").textContent = hud.spraying ? `${hud.spraying[0]}: ${hud.spraying[1].toFixed(0)}% clean` : "";
  $("inspect").hidden = !hud.inspect;
  $("inspect").textContent = hud.inspect;
  const tools = {
    1: `${hud.unit} · ${hud.attach} · ${hud.nozzle} tip${hud.chem !== "-" ? ` · ${hud.chem}` : ""} · hose ${hud.hose.toFixed(0)}/25 m${hud.kinked ? " · KINKED" : ""}${hud.gas ? ` · fuel ${(hud.fuel * 100).toFixed(0)}%` : ""}`,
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
      panels.bench();
      continue;
    }
    if (e === "UI:fridge") {
      panels.fridge();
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
    if (e.startsWith("FIND:")) {
      $("revealtxt").textContent = e.slice(5);
      $("reveal").hidden = false;
      revealOpen = true;
      unlock();
    } else
      toast(e);
  }
  if (hud.briefing) {
    phone.show("Chores");
  }
}
function dismissReveal() {
  $("reveal").hidden = true;
  revealOpen = false;
  lock();
}
$("revealok").onclick = dismissReveal;
var panels = makePanels({
  call,
  hud: () => hud,
  toast: (m) => toast(m),
  onModal: (open) => {
    modalOpen = open;
    if (open)
      unlock();
    else
      lock();
    updateLookHint();
  }
});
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
(async () => {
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
    snap: () => new Promise((r) => (photoWaiter = r, worker.postMessage({ t: "photo" }))),
    newGame: (opts) => startGame(null, JSON.stringify(opts), 0),
    pause: openPause,
    resume
  };
})();
