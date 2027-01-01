// In-world panels: the tool wheel (hold Tab) and the camera viewfinder.
const esc = (s: unknown) => String(s ?? "").replace(/[&<>"]/g, (c) => `&#${c.charCodeAt(0)};`);
const ICONS = ["✋", "💦", "🌀", "❄️", "🧂", "🍂", "🚿", "🌾", "💨", "🧪", "⛏️", "🪮", "🌱", "✂️", "🪚"];
const CSS = `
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

type Deps = { call: (fn: string, ...a: any[]) => Promise<any>; hud: () => any };

// names under the icons: an emoji alone doesn't say which tool it is
const SHORT = ["Hands", "Washer", "Mower", "Shovel", "Spreader", "Rake", "Hose", "Trimmer", "Blower", "Soil kit", "Spade", "Lawn care", "Seeds", "Hedge", "Saw"];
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
    vx = vy = 0;
    const n = tools.length, step = (Math.PI * 2) / n, gap = 0.025, C = 240, R0 = 118, R1 = 228;
    const pt = (r: number, a: number) => `${(C + Math.cos(a) * r).toFixed(1)},${(C + Math.sin(a) * r).toFixed(1)}`;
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
  /** Highlight tool `i`: pop its segment out and name it in the centre. */
  function pick(i: number, tools: [string, boolean][]) {
    sel = i;
    wheel.querySelectorAll<SVGGElement>(".seg").forEach((el, k) => {
      el.classList.toggle("sel", k === i);
      el.style.transform = k === i ? "translate(var(--dx), var(--dy))" : "";
    });
    const sub = !tools[i]?.[1] ? "Not owned · Shop app" : i === 0 ? "Key 1 · H" : i < 10 ? `Key ${(i + 1) % 10}` : "Tool";
    wheel.querySelector("#wheelmid")!.innerHTML = `<b>${esc(tools[i]?.[0] ?? "")}</b><span>${sub}</span>`;
  }
  function wheelMove(dx: number, dy: number) {
    if (!wheelOpen) return;
    vx += dx;
    vy += dy;
    if (Math.hypot(vx, vy) < 30) return;
    const tools: [string, boolean][] = d.hud().tools ?? [];
    const n = tools.length;
    const a = Math.atan2(vy, vx) + Math.PI / 2;
    pick(((Math.round((a / (Math.PI * 2)) * n) % n) + n) % n, tools);
    const len = Math.hypot(vx, vy);
    if (len > 200) (vx *= 200 / len), (vy *= 200 / len);
  }
  /** Close the wheel; returns the chosen tool (or next tool on a quick tap). */
  function closeWheel(): number {
    wheelOpen = false;
    wheel.hidden = true;
    return sel;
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

    openCamera, closeCamera, camKey, camZoom, flash, cam,
  };
}
