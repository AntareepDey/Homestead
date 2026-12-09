// In-world panels: the tool wheel (hold Tab), the workbench (part-graph repairs), the fridge, and the camera viewfinder.
const esc = (s: unknown) => String(s ?? "").replace(/[&<>"]/g, (c) => `&#${c.charCodeAt(0)};`);
const ICONS = ["✋", "💦", "🌀", "❄️", "🧂", "🍂", "🚿", "🌾", "💨", "🧪", "⛏️", "🪮", "🌱", "✂️", "🪚"];
const CSS = `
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

type Deps = { call: (fn: string, ...a: any[]) => Promise<any>; hud: () => any; toast: (s: string) => void; onModal: (open: boolean) => void };

export function makePanels(d: Deps) {
  const st = document.createElement("style");
  st.textContent = CSS;
  document.head.append(st);
  // ---------- tool wheel ----------
  const wheel = document.createElement("div");
  wheel.id = "wheel";
  wheel.hidden = true;
  document.body.append(wheel);
  let wheelOpen = false, sel = -1, vx = 0, vy = 0;
  function openWheel() {
    const tools: [string, boolean][] = d.hud().tools ?? [];
    const cur = d.hud().tool_id ?? 0;
    sel = cur;
    vx = vy = 0;
    const n = tools.length;
    wheel.innerHTML = `<div class="ring">${tools.map((t, i) => {
      const a = (i / n) * Math.PI * 2 - Math.PI / 2;
      return `<div class="it ${i === cur ? "sel" : ""} ${t[1] ? "" : "no"}" data-i="${i}" style="left:${230 + Math.cos(a) * 185}px;top:${230 + Math.sin(a) * 185}px"><span><b>${ICONS[i] ?? "•"}</b>${esc(t[0])}</span></div>`;
    }).join("")}<div class="mid" id="wheelmid">${esc(tools[cur]?.[0] ?? "")}</div></div>`;
    wheel.hidden = false;
    wheelOpen = true;
  }
  function wheelMove(dx: number, dy: number) {
    if (!wheelOpen) return;
    vx += dx;
    vy += dy;
    if (Math.hypot(vx, vy) < 30) return;
    const tools: [string, boolean][] = d.hud().tools ?? [];
    const n = tools.length;
    const a = Math.atan2(vy, vx) + Math.PI / 2;
    sel = ((Math.round((a / (Math.PI * 2)) * n) % n) + n) % n;
    wheel.querySelectorAll(".it").forEach((el, i) => el.classList.toggle("sel", i === sel));
    const mid = wheel.querySelector("#wheelmid");
    if (mid) mid.textContent = `${tools[sel]?.[0] ?? ""}${tools[sel]?.[1] ? "" : " (not owned)"}`;
    const len = Math.hypot(vx, vy);
    if (len > 200) (vx *= 200 / len), (vy *= 200 / len);
  }
  /** Close the wheel; returns the chosen tool (or next tool on a quick tap). */
  function closeWheel(): number {
    wheelOpen = false;
    wheel.hidden = true;
    return sel;
  }

  // ---------- modal panels ----------
  const panel = document.createElement("div");
  panel.className = "panel";
  panel.hidden = true;
  document.body.append(panel);
  let modal = false;
  function show(html: string) {
    panel.innerHTML = `<button class="close">Close (Esc)</button>${html}`;
    panel.hidden = false;
    panel.querySelector<HTMLElement>(".close")!.onclick = close;
    if (!modal) d.onModal((modal = true));
  }
  function close() {
    panel.hidden = true;
    if (modal) d.onModal((modal = false));
  }
  const OPS = ["Clean", "Replace", "Sharpen", "Top up", "Adjust"];
  async function bench() {
    const p = JSON.parse(await d.call("phone"));
    const col = (c: number) => (c > 0.6 ? "#4cd964" : c > 0.3 ? "#ffcc00" : "#ff3b30");
    show(`<h2>🔧 Workbench</h2><p class="muted">Every machine is parts with a condition; symptoms come from worn parts. Fix them here.</p>` +
      p.machines.map((m: any, mi: number) => `<div class="mach"><b>${esc(m.name)}</b> <span class="muted">${m.hours.toFixed(0)} h${m.fuel_age > 0 && m.parts.some((x: any) => x[0] === "Spark plug") ? ` · fuel ${m.fuel_age.toFixed(0)} days old` : ""}</span>
        ${m.symptoms.length ? `<div class="sym">⚠ ${m.symptoms.map(esc).join(" · ")}</div>` : `<div class="muted">Running fine.</div>`}
        ${m.parts.map((pt: any, pi: number) => `<div class="part"><span>${esc(pt[0])}</span><span class="bar"><i style="width:${pt[1] * 100}%;background:${col(pt[1])}"></i></span><span>${pt[2].map((o: number) => `<button data-op="${mi},${pi},${o}">${OPS[o]}${o === 1 || o === 3 ? ` £${pt[3]}` : ""}</button>`).join("")}</span></div>`).join("")}
        ${m.parts.some((x: any) => x[0] === "Spark plug") ? `<div><button data-misc="${mi},refuel">Fresh fuel</button><button data-misc="${mi},stabiliser">Add stabiliser</button><button data-misc="${mi},drain">Winterise (drain + fog)</button></div>` : ""}</div>`).join(""));
    panel.querySelectorAll<HTMLElement>("[data-op]").forEach((b) => (b.onclick = async () => {
      const [m, pt, o] = b.dataset.op!.split(",").map(Number);
      d.toast(await d.call("bench_op", m, pt, o));
      bench();
    }));
    panel.querySelectorAll<HTMLElement>("[data-misc]").forEach((b) => (b.onclick = async () => {
      const [m, w] = b.dataset.misc!.split(",");
      d.toast(await d.call("bench_misc", +m, w));
      bench();
    }));
  }
  const DRINKS: [string, string, string][] = [["🍺", "Beer", "beer"], ["🍻", "Alcohol-free beer", "na_beer"], ["🥤", "Soda", "soda"], ["🧋", "Iced tea", "iced_tea"], ["🍋", "Lemonade", "lemonade"], ["☕", "Coffee", "coffee"], ["💧", "Water", "water"]];
  async function fridge() {
    const p = JSON.parse(await d.call("phone"));
    const inv: Record<string, number> = Object.fromEntries(p.eco.inv);
    show(`<h2>🧊 Fridge</h2><p class="muted">End the day with a cold one on the porch. After a beer, power tools, ladders, the ride-on and the car wait until morning. Water and iced drinks clear the heat.</p>
      <div class="drinks">${DRINKS.map((x, k) => `<div class="drink" data-k="${k}"><b>${x[0]}</b>${x[1]}<div class="muted">${x[2] === "water" ? "tap" : `${Math.floor(inv[x[2]] ?? 0)} left`}</div></div>`).join("")}</div>`);
    panel.querySelectorAll<HTMLElement>("[data-k]").forEach((b) => (b.onclick = async () => {
      d.toast(await d.call("drink", +b.dataset.k!));
      close();
    }));
  }

  // ---------- camera viewfinder ----------
  const vf = document.createElement("div");
  vf.id = "vf";
  vf.hidden = true;
  document.body.append(vf);
  const cam = { on: false, fov: 50, ev: 0, focus: 10, ap: 0, mm: 35 };
  const mmToFov = (mm: number) => (2 * Math.atan(12 / mm) * 180) / Math.PI; // full-frame vertical
  function vfDraw(msg = "") {
    const owned = d.hud().camera_owned;
    const fstop = cam.ap <= 0 ? 16 : Math.max(1.4, 16 / (1 + cam.ap / 2));
    vf.innerHTML = `<div class="grid"></div><div class="frame"></div><div class="af ${msg === "focus" ? "ok" : ""}"></div><div class="shutter"></div>
      <div class="top"><span>${owned ? "📷 Mirrorless" : "📱 Phone camera"} · time frozen</span><span>${esc(msg && msg !== "focus" ? msg : "")}</span><span>Esc: back</span></div>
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
  function camKey(code: string): boolean {
    if (!cam.on) return false;
    const owned = d.hud().camera_owned;
    if (code === "BracketLeft" && owned) cam.ap = Math.max(0, cam.ap - 2);
    else if (code === "BracketRight" && owned) cam.ap = Math.min(24, cam.ap + 2);
    else if (code === "Minus") cam.ev = Math.max(-3, cam.ev - 0.3);
    else if (code === "Equal") cam.ev = Math.min(3, cam.ev + 0.3);
    else if (code === "KeyF") return void focus(), true;
    else return false;
    apply();
    return true;
  }
  function camZoom(dir: number) {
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
    openWheel, wheelMove, closeWheel, isWheel: () => wheelOpen,
    bench, fridge, close, isModal: () => modal,
    openCamera, closeCamera, camKey, camZoom, flash, cam,
  };
}
