// The in-game phone: status bar, home screen with widgets, app grid + dock, and the apps themselves.
// Data comes from Game.phone() (JSON) through the worker; photos live in OPFS as photo-<ms>.png.
import { opfs, readFile, removeFile } from "./save";

type Deps = {
  toast: (s: string) => void;
  call: (fn: string, ...args: any[]) => Promise<any>;
  hud: () => any;
  onOpenChange: (open: boolean) => void;
  takePhoto: () => void;
};
const esc = (s: unknown) => String(s ?? "").replace(/[&<>"]/g, (c) => `&#${c.charCodeAt(0)};`);
/** One row per crop and stage in a bed ("Cabbage ×24 · seedling · 3 ripe · slugs on 2"), not one per plant. */
function plantRows(plants: any[]) {
  const groups = new Map<string, { n: number; ripe: number; pests: Map<number, number> }>();
  for (const pl of plants) {
    const k = `${pl[0]}|${pl[1]}`;
    const g = groups.get(k) ?? { n: 0, ripe: 0, pests: new Map() };
    g.n++;
    if (pl[2] >= 0.95) g.ripe++;
    if (pl[4]) g.pests.set(pl[4], (g.pests.get(pl[4]) ?? 0) + 1);
    groups.set(k, g);
  }
  const PEST = ["", "aphids", "slugs", "caterpillars", "birds", "rabbits"];
  return [...groups].map(([k, g]) => {
    const [name, stage] = k.split("|");
    const extra = [g.ripe ? `${g.ripe} ripe!` : "", ...[...g.pests].map(([p, n]) => `${PEST[p]} on ${n}`)].filter(Boolean).join(" · ");
    return `<div class="row"><span style="flex:1">${esc(name)}${g.n > 1 ? ` ×${g.n}` : ""}</span><span class="muted">${esc(stage)}${extra ? " · " + extra : ""}</span></div>`;
  }).join("");
}

const CSS = `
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
#phone .note::before { content: "📌"; position: absolute; top: -12px; left: 46%; font-size: 20px; }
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

const APPS = [
  { id: "Chores", ico: "✅", bg: "linear-gradient(135deg,#34c759,#1f9d48)" },
  { id: "Weather", ico: "⛅", bg: "linear-gradient(135deg,#4facfe,#2477d6)" },
  { id: "Mail", ico: "✉️", bg: "linear-gradient(135deg,#5ac8fa,#0a7aff)" },
  { id: "Calendar", ico: "📅", bg: "linear-gradient(135deg,#fff,#e9e9ee)" },
  { id: "Photos", ico: "🌼", bg: "linear-gradient(135deg,#fff,#f1f1f4)" },
  { id: "Camera", ico: "📷", bg: "linear-gradient(135deg,#8e8e93,#3a3a3c)" },
  { id: "Memories", ico: "📌", bg: "linear-gradient(135deg,#c69c6d,#8b5e34)" },
  { id: "Clock", ico: "⏰", bg: "linear-gradient(135deg,#1c1c1e,#000)" },
  { id: "Shop", ico: "🛒", bg: "linear-gradient(135deg,#ff2d55,#c21844)" },
  { id: "Bank", ico: "💷", bg: "linear-gradient(135deg,#30d158,#0f7a35)" },
  { id: "Garden", ico: "🥕", bg: "linear-gradient(135deg,#a2d149,#4f8a1b)" },
  { id: "Build", ico: "🔨", bg: "linear-gradient(135deg,#ffcc00,#d68a00)" },
  { id: "Lawn", ico: "🌱", bg: "linear-gradient(135deg,#34c759,#0a6b2b)" },
  { id: "Dog", ico: "🐕", bg: "linear-gradient(135deg,#d6a36e,#8a5a2b)" },
  { id: "Radio", ico: "📻", bg: "linear-gradient(135deg,#5e5ce6,#2c2a9e)" },
  { id: "Guide", ico: "📖", bg: "linear-gradient(135deg,#f4a259,#c8553d)" },
] as const;

// The handbook: what the coach cards (src/coach.rs) say once, kept here for good. Numbers match wash.rs for the
// electric washer; the gas and hot-water units hit harder, so stand about half as far again back.
const row = (...c: string[]) => `<tr>${c.map((x, i) => (i ? `<td>${x}</td>` : `<td><b>${x}</b></td>`)).join("")}</tr>`;
const GUIDE: [string, string][] = [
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
    ${row("🔴 0°", "Pencil jet, full pressure. Stubborn spots on concrete only.")}
    ${row("🟡 15°", "Strong and narrow. Concrete and stone edges.")}
    ${row("🟢 25°", "The all-rounder for hard floors and walls.")}
    ${row("⚪ 40°", "Gentle and wide. Paint, wood, glass, rinsing.")}
    ${row("⚫ Soap", "Low pressure: puts on the chemical chosen with G. Doesn't clean.")}
    ${row("🟠 Turbo", "A spun 0° jet: fast on concrete, leaves swirls if you linger.")}</table>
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
    ${row("Sleep", "Front door, then Clock › Go to bed. The lot keeps living: grass grows, rain falls.")}</table>`],
];
type App = (typeof APPS)[number]["id"] | "Home";
const DOCK: App[] = ["Chores", "Shop", "Mail", "Camera"];

function wxIcon(h: { cloud: number; rain: number; snow?: boolean; storm?: boolean; night?: boolean }) {
  if (h.storm) return "⛈️";
  if (h.snow && h.rain > 0.05) return "🌨️";
  if (h.rain > 2) return "🌧️";
  if (h.rain > 0.1) return "🌦️";
  if (h.cloud > 0.75) return "☁️";
  if (h.cloud > 0.35) return h.night ? "☁️" : "⛅";
  return h.night ? "🌙" : "☀️";
}
function wxText(h: { cloud: number; rain: number; snow?: boolean; storm?: boolean }) {
  if (h.storm) return "Thunderstorms";
  if (h.snow && h.rain > 0.05) return "Snow";
  if (h.rain > 2) return "Heavy rain";
  if (h.rain > 0.1) return "Showers";
  if (h.cloud > 0.75) return "Overcast";
  if (h.cloud > 0.35) return "Partly cloudy";
  return "Clear";
}

export function makePhone(d: Deps) {
  const root = document.getElementById("phone")!;
  const style = document.createElement("style");
  style.textContent = CSS;
  document.head.append(style);
  // one fixed layout (354 × 760), scaled as a whole to fit the window: nothing inside ever reflows or clips
  const fit = () => root.style.setProperty("--ps", String(Math.min(1, (innerHeight * 0.88) / 782, (innerWidth * 0.45) / 376)));
  fit();
  addEventListener("resize", fit);
  let open = false;
  let app: App = "Home";
  let data: any = null;
  let mailOpen: number | null = null;
  let shopTab = "Tools";
  let photoView: string | null = null;
  const wallUrl = { url: "" };
  const photoUrls: string[] = [];

  async function refresh() {
    data = JSON.parse(await d.call("phone"));
  }
  const battery = () => {
    // a phone that's on the charger overnight and drains through the day
    const [hh, mm] = String(data?.time ?? "12:00").split(":").map(Number);
    const h = hh + mm / 60;
    return Math.round(h < 7 ? 100 : Math.max(8, 100 - (h - 7) * 5.5));
  };
  const statusBar = () => `<div class="status"><span>${esc(data?.time ?? "")}</span><span class="r">
      <svg width="17" height="11" viewBox="0 0 17 11" fill="currentColor"><rect x="0" y="7" width="3" height="4" rx="1"/><rect x="4.5" y="5" width="3" height="6" rx="1"/><rect x="9" y="2.5" width="3" height="8.5" rx="1"/><rect x="13.5" y="0" width="3" height="11" rx="1"/></svg>
      <svg width="15" height="11" viewBox="0 0 15 11" fill="currentColor"><path d="M7.5 2.2c2.1 0 4 .8 5.5 2.1l1.1-1.2A9.5 9.5 0 0 0 7.5.6 9.5 9.5 0 0 0 .9 3.1L2 4.3a8 8 0 0 1 5.5-2.1Zm0 3.2c1.2 0 2.3.4 3.2 1.2l1.1-1.2a6.3 6.3 0 0 0-8.6 0l1.1 1.2c.9-.8 2-1.2 3.2-1.2Zm0 3.1-1.9 2 1.9 2 1.9-2-1.9-2Z"/></svg>
      <span class="bat"><i style="width:${battery()}%"></i></span></span></div>`;
  const badge = (id: App) => {
    const n = id === "Mail" ? d.hud().mail : id === "Chores" ? data?.chores.filter((c: any) => !c.done && !c.custom).length : 0;
    return n ? `<span class="badge">${n}</span>` : "";
  };
  const icon = (id: App) => {
    const a = APPS.find((x) => x.id === id)!;
    return `<button class="app" data-app="${a.id}" aria-label="${a.id}"><span class="ico" style="background:${a.bg}">${a.ico}${badge(a.id)}</span><span>${a.id}</span></button>`;
  };

  let lastBody = "";
  /** `anim` only for navigation; the periodic refresh swaps content in place, and skips identical content entirely. */
  async function render(anim = true) {
    if (!open) return;
    await refresh();
    const wall = localStorage.getItem("hs-wallpaper");
    if (wall && !wallUrl.url) {
      const f = await readFile(wall);
      if (f) wallUrl.url = URL.createObjectURL(new Blob([f as BlobPart], { type: "image/png" }));
    }
    let body: string;
    if (app === "Home") {
      const g = data.chores.filter((c: any) => !c.custom);
      const done = g.filter((c: any) => c.done).length;
      body = `<div class="home">
        <div class="clockw"><span>${esc(data.dow)} ${esc(data.date.split(",")[0])}</span><b>${esc(data.time)}</b></div>
        <div class="widgets">
          <div class="wdg" data-app="Weather"><div class="muted" style="color:#fffc">${esc(data.place)}</div><div class="big">${wxIcon(data.now)} ${Math.round(data.now.t)}°</div><div>${wxText(data.now)}</div></div>
          <div class="wdg" data-app="Chores"><div class="muted" style="color:#fffc">Chores</div><div class="big">${g.length ? `${done}/${g.length}` : "✓"}</div><div>${g.length && done === g.length ? (data.curb >= 70 ? "All done 🎉" : "Look around (F)") : g.length ? "jobs done today" : "Nothing known yet"}</div></div>
        </div>
        <div class="grid">${APPS.filter((a) => !DOCK.includes(a.id)).map((a) => icon(a.id)).join("")}</div>
        <div class="dock">${DOCK.map(icon).join("")}</div></div>`;
    } else body = await appView(app);
    const key = app + body;
    if (!anim && key === lastBody) return;
    lastBody = key;
    root.classList.toggle("noanim", !anim);
    root.innerHTML = `<div class="scr"><div class="wall${wallUrl.url ? " photo" : ""}" style="${wallUrl.url ? `background-image:url(${wallUrl.url})` : ""}"></div><div class="island"></div>${app === "Home" ? statusBar() : ""}${body}<div class="bar" title="Home"></div></div>`;
    wire();
  }

  function view(title: string, inner: string, cls = "") {
    return `<div class="view ${cls}">${statusBar()}<div class="vh"><button data-back>‹ Back</button><h2>${esc(title)}</h2></div><div class="vb">${inner}</div></div>`;
  }

  const ring = (v: number) => {
    const s = Math.round(v), r = 22, c = 2 * Math.PI * r, col = s > 75 ? "#34c759" : s > 50 ? "#ff9f0a" : "#ff3b30";
    return `<svg width="56" height="56" viewBox="0 0 56 56" style="flex:none"><circle cx="28" cy="28" r="${r}" fill="none" stroke="#e5e5ea" stroke-width="6"/><circle cx="28" cy="28" r="${r}" fill="none" stroke="${col}" stroke-width="6" stroke-linecap="round" stroke-dasharray="${(c * s) / 100} ${c}" transform="rotate(-90 28 28)"/><text x="28" y="33" text-anchor="middle" font-size="15" font-weight="700" fill="#111">${s}</text></svg>`;
  };
  async function appView(a: App): Promise<string> {
    const p = data;
    if (a === "Chores") {
      const g = p.chores.filter((c: any) => !c.custom);
      const done = g.filter((c: any) => c.done).length;
      const all = g.length > 0 && done === g.length;
      const rows = (list: any[]) =>
        list.map((c) => `<div class="row ${c.done ? "done" : ""}"><button class="chk ${c.done ? "on" : ""} ${c.custom ? "man" : ""}" ${c.custom ? `data-tog="${c.i}"` : 'title="Ticks itself off when the job is done"'} aria-label="${c.done ? "done" : "to do"}">${c.done ? "✓" : ""}</button>
          <span class="txt" style="flex:1">${esc(c.text)}</span>${c.done ? `<span class="muted">${esc(c.done)}</span>` : ""}${c.custom || c.done ? `<button class="chk" data-del="${c.i}" title="Remove" style="border:0;color:#c7c7cc">✕</button>` : ""}</div>`).join("");
      return view("Chores", `
        ${all && p.curb >= 70 ? `<div class="pc" style="background:linear-gradient(135deg,#34c759,#30b0c7);color:#fff"><b style="font-size:18px">All done for today 🎉</b><div>The neighbours rate the place ${Math.round(p.curb)}/100.</div></div>` : ""}
        ${all && p.curb < 70 ? `<div class="pc" style="background:#eef6ff"><b>Nothing else on the list yet</b><div class="muted">The neighbours only rate the place ${Math.round(p.curb)}/100. Walk the lot and hold F on things to find the jobs.</div></div>` : ""}
        <div class="pc" style="display:flex;align-items:center;gap:14px">${ring(p.curb)}<div><b>Curb appeal</b><div class="muted">How the neighbours see the place. Worst: ${p.items.slice(0, 3).map((x: [string, number]) => esc(x[0].toLowerCase())).join(", ")}</div></div></div>
        <div class="pc"><b>Today</b> <span class="muted">· ${done} of ${g.length} done</span><div class="prog"><i style="width:${g.length ? (100 * done) / g.length : 0}%"></i></div>
          ${g.length ? rows(g) : `<p class="muted">Walk the lot and inspect things (F) — jobs you spot land here and tick themselves off when they're done.</p>`}</div>
        ${p.alerts.length ? `<div class="pc" style="background:#fff4e5"><b>⚠️ Heads-up</b>${p.alerts.map((x: string) => `<div>${esc(x)}</div>`).join("")}</div>` : ""}
        <div class="pc"><b>My list</b>${rows(p.chores.filter((c: any) => c.custom))}
          <form data-add style="display:flex;gap:8px;margin-top:8px"><input name="t" placeholder="Add a to-do…" maxlength="80" style="flex:1"><button class="btn">Add</button></form></div>`);
    }
    if (a === "Weather") {
      const n = p.now;
      const cls = n.night ? "night" : n.rain > 0.1 || n.cloud > 0.75 ? "rainy" : "";
      const lo = Math.min(...p.forecast.map((f: any) => f.tmin)), hi = Math.max(...p.forecast.map((f: any) => f.tmax));
      return view("Weather", `
        <div style="text-align:center;margin:6px 0 18px"><div style="font-size:22px">${esc(p.place)}</div><div style="font-size:76px;font-weight:200;line-height:1">${Math.round(n.t)}°</div>
          <div>${wxText(n)}</div><div class="muted">Wind ${Math.round(n.wind)} km/h · Humidity ${Math.round(n.rh * 100)}%</div></div>
        ${p.alerts.length ? `<div class="pc">⚠️ ${p.alerts.map(esc).join("<br>⚠️ ")}</div>` : ""}
        <div class="pc"><div class="muted">NEXT 12 HOURS</div><div class="hours">${p.hourly.map((h: any, i: number) => `<div>${i ? esc(h.h.slice(0, 2)) : "Now"}<b>${wxIcon(h)}</b>${Math.round(h.t)}°</div>`).join("")}</div></div>
        <div class="pc"><div class="muted">7-DAY FORECAST</div>${p.forecast.map((f: any, i: number) => `<div class="row" style="border-color:#ffffff33"><span style="width:52px">${i ? esc(f.day) : "Today"}</span><span style="width:26px">${f.snow > 0.5 ? "🌨️" : f.rain > 5 ? "🌧️" : f.rain > 0.5 ? "🌦️" : "☀️"}</span>
          <span style="width:30px;text-align:right" class="muted">${Math.round(f.tmin)}°</span><span class="range"><i style="left:${((f.tmin - lo) / Math.max(hi - lo, 1)) * 100}%;right:${100 - ((f.tmax - lo) / Math.max(hi - lo, 1)) * 100}%"></i></span><span style="width:30px">${Math.round(f.tmax)}°</span></div>`).join("")}</div>
        <p class="muted" style="text-align:center">${p.mode === 0 ? "Weather data by Open-Meteo.com (CC BY 4.0)" : "Forecast from the climate preset"}</p>`, `wx ${cls}`);
    }
    if (a === "Mail") {
      if (mailOpen != null) {
        const m = p.mail.find((x: any) => x.i === mailOpen);
        if (m) return view("Mail", `<div class="pc"><b style="font-size:18px">${esc(m.subject)}</b><div class="muted">From ${esc(m.from)} · ${esc(m.date)}</div><p style="white-space:pre-line">${esc(m.body)}</p></div>`);
      }
      return view("Inbox", p.mail.length ? `<div class="pc">${p.mail.map((m: any) => `<div class="row" data-mail="${m.i}" style="cursor:pointer"><span style="width:10px;color:#0a84ff">${m.read ? "" : "●"}</span><span style="flex:1"><b>${esc(m.from)}</b> <span class="muted" style="float:right">${esc(m.date)}</span><br>${m.read ? esc(m.subject) : `<b>${esc(m.subject)}</b>`}<br><span class="muted">${esc(m.body.slice(0, 60))}…</span></span></div>`).join("")}</div>` : `<p class="muted">No mail. The postman comes most mornings.</p>`);
    }
    if (a === "Memories") {
      const st = p.story;
      const goals = ["Grow the Hale tomato from the found seeds", "Replant Mary's 1960s rose bed", "Rebuild the 1920s glasshouse"];
      const byEra = [0, 1, 2].map((e) => st.found.filter((f: any) => f.era === e));
      const titleOf = (i: number) => st.found.find((f: any) => f.i === i)?.title;
      return view("Memory board", `<div class="note" style="background:#fff">🧵 ${st.found.length} of ${st.total} found${st.ended ? " · the story is complete" : ""}<br>${goals.map((g, k) => `${st.goals[k] ? "✅" : "⬜"} ${g}`).join("<br>")}</div>` +
        byEra.map((fs, e) => `<div style="color:#fff;font:600 13px system-ui;margin:16px 6px 0;text-shadow:0 1px 2px #000">${esc(st.eras[e])}</div>` + (fs.length ? fs.map((f: any, i: number) => `<div class="note" style="transform:rotate(${((f.i * 37) % 7) - 3}deg)"><b>${esc(f.title)}</b> <span style="font-size:11px;color:#777">${esc(f.day)}</span><br>${esc(f.text)}${f.links.filter(titleOf).length ? `<div style="font-size:11px;color:#a33;margin-top:6px">🧵 linked to ${f.links.filter(titleOf).map((l: number) => esc(titleOf(l))).join(", ")}</div>` : ""}</div>`).join("") : `<div class="note" style="opacity:.6">Nothing from this era yet.</div>`)).join(""), "cork");
    }
    if (a === "Shop") {
      const cat = JSON.parse(await d.call("shop_catalogue"));
      const cats = ["Tools", "Lawn", "Garden", "Build", "Home", "Seeds", "Used", "Orders"];
      const tab = shopTab;
      let body = "";
      if (tab === "Seeds") body = cat.seeds.map((x: any) => `<div class="row"><span style="flex:1">${esc(x[1])} <span class="muted">${esc(x[3])}</span></span><span>£${x[2].toFixed(2)}</span><button class="btn" data-seed="${x[0]}" style="padding:4px 10px">Buy</button></div>`).join("");
      else if (tab === "Used") body = p.eco.market.length ? p.eco.market.map((x: any, k: number) => `<div class="row"><span style="flex:1">Used ${esc(x[0])}<br><span class="muted">worn; may hide a fault</span></span><span>£${x[1].toFixed(0)}</span><button class="btn" data-used="${k}" style="padding:4px 10px">Buy</button></div>`).join("") : `<p class="muted">Nothing listed today.</p>`;
      else if (tab === "Orders") body = (p.eco.orders.length ? p.eco.orders.map((o: any) => `<div class="row"><span style="flex:1">${esc(o[0])} × ${o[1]}</span><span class="muted">arrives tomorrow morning</span></div>`).join("") : `<p class="muted">No orders on the way. Deliveries land on the driveway; walk up and press E.</p>`) + `<b>In the shed and pantry</b>` + p.eco.inv.map((x: any) => `<div class="row"><span style="flex:1">${esc(x[0])}</span><span>${(+x[1]).toFixed(x[1] % 1 ? 1 : 0)}</span></div>`).join("");
      else body = cat.items.filter((x: any) => x[2] === tab).map((x: any) => `<div class="row"><span style="flex:1">${esc(x[1])}${x[4] > 0 ? ` <span class="muted">(have ${(+x[4]).toFixed(x[4] % 1 ? 1 : 0)})</span>` : ""}</span><span>£${x[3].toFixed(2)}</span><button class="btn" data-buy="${x[0]}" style="padding:4px 10px">Buy</button></div>`).join("");
      return view("Shop", `<div class="tabs">${cats.map((c) => `<button data-tab="${c}" class="${c === tab ? "on" : ""}">${c}</button>`).join("")}</div>
        <div class="muted" style="margin:-4px 2px 10px">${p.eco.on ? `Balance £${p.eco.balance.toFixed(2)} · delivery £4.95 · arrives tomorrow` : "Zen: everything is free"}</div><div class="pc">${body}</div>`);
    }
    if (a === "Bank") {
      const e = p.eco;
      return view("Bank", `<div class="pc" style="background:linear-gradient(135deg,#0f7a35,#30d158);color:#fff"><div>Current account</div><div style="font-size:34px;font-weight:700">${e.on ? `£${e.balance.toFixed(2)}` : "Zen mode"}</div><div>Salary every Friday · bills quarterly · property tax monthly</div></div>
        <div class="pc"><b>Yard of the Month</b><div>Dave across the hedge: ${e.rival[0].toFixed(0)} · you: ${p.curb.toFixed(0)}</div><div class="muted">Months you've won: ${e.rival[2]} · relationship ${(e.rival[1] * 100).toFixed(0)}%${e.rival[3] ? " · the sign is on YOUR lawn 🏆" : ""}</div></div>
        <div class="pc"><b>Recent transactions</b>${e.ledger.map((l: any) => `<div class="row"><span style="flex:1">${esc(l[1])}</span><span style="color:${l[2] < 0 ? "#ff3b30" : "#34c759"}">${l[2] < 0 ? "−" : "+"}£${Math.abs(l[2]).toFixed(2)}</span></div>`).join("") || `<p class="muted">Nothing yet.</p>`}</div>`);
    }
    if (a === "Garden") {
      const g = p.garden;
      const gh = g.gh;
      return view("Garden", `
        <div class="pc"><b>Greenhouse</b> ${gh.t.toFixed(1)}°C · humidity ${(gh.rh * 100).toFixed(0)}%${gh.mildew > 0.3 ? " · ⚠ mildew risk" : ""}${gh.broken_panes ? ` · ${gh.broken_panes} cracked panes` : ""}
          ${[["vents", "Vents", gh.vents], ["heater", "Heater", gh.heater], ["auto", "Auto vents", gh.auto_vents]].map(([k, t, on]) => `<label class="row" style="cursor:pointer"><span style="flex:1">${t}</span><input type="checkbox" data-gh="${k}" ${on ? "checked" : ""}></label>`).join("")}</div>
        <div class="pc"><b>Compost</b> ${g.compost.greens.toFixed(0)} kg greens · ${g.compost.browns.toFixed(0)} kg browns · ${g.compost.done.toFixed(0)} kg ready · ${g.compost.heat.toFixed(0)}°C
          <div class="muted">Aim for about two parts browns (leaves) to one part greens (clippings). Turn it at the bins (E).</div></div>
        ${g.beds.map((b: any) => `<div class="pc"><b>${esc(b.name)}</b> <span class="muted">soil ${(b.moist * 100).toFixed(0)}% · weeds ${(b.weeds * 100).toFixed(0)}%${b.mulch > 0.2 ? " · mulched" : ""}</span>
          ${plantRows(b.plants) || `<div class="muted">Empty — plant with the seeds tool.</div>`}
          <div class="acts"><button data-mulch="${b.i}">Mulch</button><button data-comp="${b.i}">Compost</button><button data-net="${b.i}">Net</button><button data-fence="${b.i}">Fence</button></div></div>`).join("")}
        ${g.sprinklers.length ? `<div class="pc"><b>Sprinkler timers</b>${g.sprinklers.map((sp: any) => `<div class="row">#${sp[0]} start <input type="number" min="0" max="23" value="${sp[1]}" data-sph="${sp[0]}" style="width:3.5em">:00 for <input type="number" min="0" max="240" value="${sp[2]}" data-spm="${sp[0]}" style="width:4em"> min <label><input type="checkbox" data-spon="${sp[0]}" ${sp[3] ? "checked" : ""}> on</label></div>`).join("")}<div class="muted">Water in the morning: evening watering breeds fungus.</div></div>` : ""}
        ${g.robot[0] ? `<div class="pc"><b>Robot mower</b> <button class="btn" data-robot style="padding:3px 8px">Start schedule (every other evening)</button></div>` : ""}
        <div class="pc"><b>Basket</b> ${g.produce.length ? g.produce.map((x: any) => `${x[1].toFixed(1)} kg ${esc(x[0])} (${(x[2] * 100).toFixed(0)}%)`).join(", ") + ` — sell at the stand by the road (E)` : `<span class="muted">empty</span>`}</div>
        <div class="pc"><b>Seeds</b> ${g.seeds.map((x: any) => `${esc(x[0])} ×${x[1]}`).join(", ") || "none"}</div>`);
    }
    if (a === "Build") {
      const ITEMS: [string, string, number][] = [["bed", "Raised bed", 85], ["gravel", "Gravel path", 40], ["stones", "Stepping stones", 30], ["fence", "Fence panel", 45], ["sprinkler", "Sprinkler", 25], ["drip", "Drip line", 20], ["pathlight", "Path light", 18], ["bench", "Bench", 140], ["butt", "Rain butt", 55], ["pond", "Wildlife pond", 160], ["apple", "Apple sapling", 28], ["pear", "Pear sapling", 30], ["plum", "Plum sapling", 30], ["bin", "Compost bin", 45], ["potty", "Dog gravel potty", 35], ["birdhouse", "Birdhouse (built)", 0], ["firering", "Stone fire ring", 60], ["grill", "Gas grill", 320], ["kettle", "Charcoal kettle", 120], ["smoker", "Offset smoker", 450], ["picnic", "Picnic table (built)", 0], ["strings", "String lights", 35], ["planter", "Planter (built)", 0], ["doghouse", "Dog house (built)", 0]];
      const PRJ: [string, string][] = [["deck", "Back deck extension"], ["pergola", "Pergola"], ["fence", "New fence line"], ["pad", "Concrete workshop pad"], ["glasshouse", "Rebuild the 1920s glasshouse"]];
      const REF: [string, string][] = [["seal", "Driveway sealcoat"], ["stain_fence", "Fence stain"], ["paint_door", "Garage door repaint"]];
      return view("Build", `<div class="pc"><b>Place</b> <span class="muted">choose, then walk to the spot: left-click places, wheel rotates, Esc cancels. Labour takes in-game time.</span>
          ${ITEMS.map((x) => `<div class="row"><span style="flex:1">${esc(x[1])}</span><span>${x[2] ? `£${x[2]}` : ""}</span><button class="btn" data-place="${x[0]}" style="padding:3px 10px">Place</button></div>`).join("")}</div>
        <div class="pc"><b>Projects</b> <span class="muted">materials by delivery; work each stage on site (E); concrete must cure dry</span>
          ${p.life.projects.map((pr: any) => `<div class="row"><span style="flex:1"><b>${esc(pr.name)}</b><br><span class="muted">${pr.stage < pr.stages.length ? `Stage ${pr.stage + 1}/${pr.stages.length}: ${esc(pr.stages[pr.stage][0])} — tool: ${esc(pr.stages[pr.stage][1])}${pr.stages[pr.stage][2].length ? ", needs " + pr.stages[pr.stage][2].map((m: any) => `${m[1]}× ${esc(m[0])}`).join(", ") : ""}${pr.cure > 0 ? ` · curing ${pr.cure.toFixed(0)} h` : ""}` : "Finished ✓"}</span></span></div>`).join("")}
          ${PRJ.filter((x) => !p.life.projects.some((q: any) => q.kind === x[0])).map((x) => `<div class="row"><span style="flex:1">${esc(x[1])}</span><button class="btn" data-proj="${x[0]}" style="padding:3px 10px">Plan</button></div>`).join("")}</div>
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
      if (!dg) return view("Dog", `<p class="muted">No dog yet. (New games let you pick one.)</p>`);
      const bar = (v: number, good: boolean) => `<div class="prog"><i style="width:${(good ? v : 1 - v) * 100}%"></i></div>`;
      return view(dg.name, `<div class="pc" style="text-align:center"><div style="font-size:64px">🐕</div><b>${esc(dg.name)}</b> · ${esc(dg.breed)}<div class="muted">${esc(dg.state)} · ${esc(dg.mood)}</div></div>
        <div class="pc">Fed${bar(dg.hunger, false)}Water${bar(dg.thirst, false)}Energy${bar(dg.energy, true)}Bond${bar(dg.bond, true)}Clean${bar(dg.dirt, false)}</div>
        <div class="pc"><button class="btn" data-ball>Throw the ball (B)</button> <button class="btn" data-rename="${esc(dg.name)}">Rename</button><div class="muted" style="margin-top:6px">Bowls are by the back door (E). Bath: the hose on its gentle setting. A gravel potty area (Build) stops the yellow spots. If ${esc(dg.name)} paws at the lawn, something may be buried there.</div></div>`);
    }
    if (a === "Guide") return view("Guide", `<p class="muted" style="margin:0 4px 10px">Everything the tips told you, in one place.</p>` + GUIDE.map(([t, h]) => `<details class="pc"><summary><b>${t}</b></summary>${h}</details>`).join(""));
    if (a === "Radio") {
      const [on, ch] = p.life.radio;
      const CH = ["Rock 98", "Country Gold", "Classic Hits", "Chill FM", "SportsTalk 1210"];
      return view("Radio", `<div class="pc" style="text-align:center"><div style="font-size:54px">📻</div><b>${on ? esc(CH[ch]) : "Off"}</b><div class="muted">The bulletin reads the real forecast and warnings.</div></div>
        <div class="pc">${CH.map((c, k) => `<div class="row"><span style="flex:1">${esc(c)}</span><button class="btn" data-radio="${k}" style="padding:3px 10px">${on && ch === k ? "On air" : "Tune"}</button></div>`).join("")}<button class="btn" data-radio="-1" style="margin-top:8px;background:#8e8e93">Switch off</button></div>`, "dark");
    }
    if (a === "Clock") {
      return view("Alarm", `<div class="pc" style="text-align:center"><div class="muted">WAKE ME AT</div>
        <select id="ph-wake" class="sel">${[4, 5, 6, 7, 8, 9, 10, 11].map((h) => `<option value="${h}" ${h === 6 ? "selected" : ""}>${String(h).padStart(2, "0")}:00</option>`).join("")}</select>
        <p><button class="btn" id="ph-sleep" style="width:100%">🌙 Go to bed</button></p><p id="ph-sleepmsg" style="color:#ff3b30"></p>
        <div class="muted">You sleep in the house — stand at the front door. Time passes in a time-lapse and the lot keeps living: rain falls, grass grows, things get grubby.</div></div>`, "dark");
    }
    if (a === "Calendar") {
      const [, mon, yr] = p.date.split(",")[0].split(" ");
      const dayNum = +p.date.split(" ")[0];
      const monthIdx = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"].indexOf(mon);
      const first = new Date(Date.UTC(+yr, monthIdx, 1));
      const days = new Date(Date.UTC(+yr, monthIdx + 1, 0)).getUTCDate();
      const lead = (first.getUTCDay() + 6) % 7;
      const evDays = new Set<number>();
      for (const e of p.weather.events) for (let k = 0; k < Math.ceil(e.days); k++) {
        const dt = new Date((e.start_day + k) * 86400000);
        if (dt.getUTCMonth() === monthIdx) evDays.add(dt.getUTCDate());
      }
      const cells = Array(lead).fill("<div></div>").concat(Array.from({ length: days }, (_, i) => `<div class="${i + 1 === dayNum ? "today" : ""} ${evDays.has(i + 1) ? "ev" : ""}">${i + 1}</div>`));
      return view(`${mon} ${yr}`, `<div class="pc"><div class="cal">${["M", "T", "W", "T", "F", "S", "S"].map((x) => `<div class="muted">${x}</div>`).join("")}${cells.join("")}</div></div>
        <div class="pc"><b>Coming up</b>${p.forecast.slice(0, 5).map((f: any, i: number) => `<div class="row"><span style="width:60px">${i ? esc(f.day) : "Today"}</span><span>${f.snow > 0.5 ? "🌨️ Snow" : f.rain > 5 ? "🌧️ Wet day" : f.gust > 60 ? "💨 Gales" : f.tmax > 28 ? "🔥 Hot" : f.tmin < 0 ? "❄️ Frost" : "🙂 Fair"}</span><span class="muted" style="margin-left:auto">${Math.round(f.tmin)}–${Math.round(f.tmax)}°</span></div>`).join("")}
        ${p.weather.events.filter((e: any) => e.start_day + e.days >= p.weather.today).map((e: any) => `<div class="row"><span style="width:60px">${esc(e.date)}</span><span>🗓️ ${esc(e.name)} · ${e.days} days</span></div>`).join("")}</div>
        ${p.log.length ? `<div class="pc"><b>Recently</b>${p.log.slice(0, 12).map((x: string) => `<div class="row"><span>${esc(x)}</span></div>`).join("")}</div>` : ""}`);
    }
    if (a === "Photos") {
      photoUrls.splice(0).forEach((u) => URL.revokeObjectURL(u)); // the previous visit's images
      const url = (f: Uint8Array) => (photoUrls.push(URL.createObjectURL(new Blob([f as BlobPart], { type: "image/png" }))), photoUrls.at(-1)!);
      if (photoView) {
        const f = await readFile(photoView);
        const src = f ? url(f) : "";
        return view("Photo", `<img src="${src}" style="width:100%;border-radius:12px"><p style="display:flex;gap:8px"><a class="btn" href="${src}" download="${esc(photoView)}" style="text-decoration:none;flex:1;text-align:center">Download</a><button class="btn" data-wall>Wallpaper</button><button class="btn" data-delphoto style="background:#ff3b30">Delete</button></p>`, "dark");
      }
      const names: string[] = [];
      for await (const n of (await opfs() as any).keys()) if (/^photo-\d+\.png$/.test(n)) names.push(n);
      names.sort().reverse();
      const thumbs: string[] = [];
      for (const n of names.slice(0, 60)) {
        const f = await readFile(n);
        if (f) thumbs.push(`<img data-photo="${n}" src="${url(f)}" alt="photo">`);
      }
      return view("Photos", names.length ? `<div class="ph">${thumbs.join("")}</div><p class="muted" style="text-align:center">${names.length} photos</p>` : `<p class="muted">No photos yet. Open Camera, or press K any time.</p>`);
    }
    return view(a, "");
  }

  function wire() {
    root.querySelectorAll<HTMLElement>("[data-app]").forEach((el) => (el.onclick = () => go(el.dataset.app as App)));
    root.querySelector<HTMLElement>(".bar")!.onclick = () => go("Home");
    root.querySelector<HTMLElement>("[data-back]")?.addEventListener("click", back);
    root.querySelectorAll<HTMLElement>("[data-tog]").forEach((el) => (el.onclick = async () => (await d.call("chore_toggle", +el.dataset.tog!), render())));
    root.querySelectorAll<HTMLElement>("[data-del]").forEach((el) => (el.onclick = async () => (await d.call("chore_remove", +el.dataset.del!), render())));
    const add = root.querySelector<HTMLFormElement>("[data-add]");
    if (add) add.onsubmit = async (e) => {
      e.preventDefault();
      await d.call("chore_add", (add.elements.namedItem("t") as HTMLInputElement).value);
      render();
    };
    root.querySelectorAll<HTMLElement>("[data-mail]").forEach((el) => (el.onclick = async () => {
      mailOpen = +el.dataset.mail!;
      await d.call("mail_read", mailOpen);
      render();
    }));
    root.querySelectorAll<HTMLElement>("[data-photo]").forEach((el) => (el.onclick = () => ((photoView = el.dataset.photo!), render())));
    root.querySelector<HTMLElement>("[data-wall]")?.addEventListener("click", () => {
      localStorage.setItem("hs-wallpaper", photoView!);
      wallUrl.url = "";
      go("Home");
    });
    root.querySelector<HTMLElement>("[data-delphoto]")?.addEventListener("click", async () => {
      await removeFile(photoView!);
      if (localStorage.getItem("hs-wallpaper") === photoView) localStorage.removeItem("hs-wallpaper"), (wallUrl.url = "");
      photoView = null;
      render();
    });
    const on = (sel: string, f: (el: HTMLElement) => Promise<any> | string | void) => root.querySelectorAll<HTMLElement>(sel).forEach((el) => (el.onclick = async () => { const r = await f(el); await render(false); if (typeof r === "string" && r) banner(r); }));
    on("[data-tab]", (el) => void (shopTab = el.dataset.tab!));
    on("[data-buy]", (el) => d.call("shop_order", el.dataset.buy, 1));
    on("[data-seed]", (el) => d.call("shop_seeds", +el.dataset.seed!, 1));
    on("[data-used]", (el) => d.call("buy_used", +el.dataset.used!));
    on("[data-mulch]", (el) => d.call("mulch_bed", +el.dataset.mulch!));
    on("[data-comp]", (el) => d.call("compost_spread", +el.dataset.comp!));
    on("[data-net]", (el) => d.call("protect_bed", +el.dataset.net!, "net"));
    on("[data-fence]", (el) => d.call("protect_bed", +el.dataset.fence!, "fence"));
    on("[data-robot]", () => (d.call("robot_start"), "Robot mower scheduled"));
    on("[data-proj]", (el) => d.call("start_project", el.dataset.proj));
    on("[data-ref]", (el) => d.call("refinish", el.dataset.ref));
    on("[data-ball]", () => (d.call("throw_ball"), "Fetch!"));
    on("[data-rename]", async (el) => {
      const n = prompt("What's his name?", el.dataset.rename)?.trim();
      if (n) return d.call("rename_dog", n).then(() => `Good boy, ${n}!`);
    });
    on("[data-radio]", (el) => { const k = +el.dataset.radio!; d.call("set_radio", k >= 0, Math.max(k, 0)); });
    root.querySelectorAll<HTMLElement>("[data-place]").forEach((el) => (el.onclick = () => { d.call("build_select", el.dataset.place); d.toast("Build mode: walk to the spot and left-click to place (wheel rotates, Esc cancels)"); toggle(false); }));
    root.querySelectorAll<HTMLInputElement>("[data-gh]").forEach((el) => (el.onchange = async () => (await d.call("greenhouse", el.dataset.gh, el.checked), render(false))));
    const spr = (k: string) => d.call("sprinkler", +k, +root.querySelector<HTMLInputElement>(`[data-sph="${k}"]`)!.value, +root.querySelector<HTMLInputElement>(`[data-spm="${k}"]`)!.value, root.querySelector<HTMLInputElement>(`[data-spon="${k}"]`)!.checked);
    root.querySelectorAll<HTMLInputElement>("[data-sph],[data-spm],[data-spon]").forEach((el) => (el.onchange = () => spr(el.dataset.sph ?? el.dataset.spm ?? el.dataset.spon!)));
    const sleep = root.querySelector<HTMLElement>("#ph-sleep");
    if (sleep) sleep.onclick = async () => {
      const msg = await d.call("sleep", +(root.querySelector<HTMLSelectElement>("#ph-wake")!.value));
      if (msg) root.querySelector("#ph-sleepmsg")!.textContent = msg;
      else toggle();
    };
  }

  function go(a: App) {
    if (a === "Camera") {
      toggle();
      setTimeout(d.takePhoto, 250); // let the phone slide away first
      return;
    }
    app = a;
    mailOpen = null;
    photoView = null;
    d.call("coach_note", a);
    render();
  }
  /** Back: inside an app → its list → home → close. Returns false once the phone is closed. */
  function back() {
    if (mailOpen != null || photoView) {
      mailOpen = null;
      photoView = null;
      render();
    } else if (app !== "Home") go("Home");
    else toggle();
  }
  function toggle(force?: boolean) {
    open = force ?? !open;
    root.hidden = !open;
    if (open) render();
    d.onOpenChange(open);
  }
  // keep the open phone live (clock, chores crossing off) without stealing focus from inputs
  setInterval(() => open && app !== "Photos" && !root.querySelector("input:focus:not([type=checkbox]), select:focus") && render(false), 3000);
  return {
    toggle,
    back,
    isOpen: () => open,
    show: (a: App) => {
      if (!open) toggle(true);
      go(a);
    },
    savedPhoto: () => toast(),
  };
  /** A notification banner across the top of the phone screen: results of what you just tapped. */
  function banner(msg: string) {
    const b = document.createElement("div");
    b.className = "banner";
    b.textContent = msg;
    root.querySelector(".scr")?.append(b);
    setTimeout(() => b.remove(), 2700);
  }
  function toast() {
    if (!open) return;
    const f = document.createElement("div");
    f.className = "flash";
    root.querySelector(".scr")?.append(f);
  }
}
