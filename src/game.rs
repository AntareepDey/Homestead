//! Glue between the World and milestones 3 and 5–9: the extended save block, the full tool set (mowers, hose, trimmer,
//! blower, soil kit, spade, aerator, seeds, hedge trimmer, saw), location-aware interactions, and the step/daily hooks
//! for soil, garden, economy, life and story.
use crate::economy::*;
use crate::garden::{self, Garden, Placed, SPECIES};
use crate::life::{self, Dog, Life};
use crate::sim::*;
use crate::soil::{self, DigSite, Soil, DECK, MOWERS};
use crate::story::{self, Story, Trigger};
use crate::workshop::{Machine, Op};
use glam::{Vec2, Vec3, Vec3Swizzles};
use serde::{Deserialize, Serialize};

pub const T_HOSE: u8 = 6;
pub const T_TRIM: u8 = 7;
pub const T_BLOW: u8 = 8;
pub const T_KIT: u8 = 9;
pub const T_SPADE: u8 = 10;
pub const T_AERATE: u8 = 11;
pub const T_SEEDS: u8 = 12;
pub const T_HEDGE: u8 = 13;
pub const T_SAW: u8 = 14;

pub const BENCH: Vec2 = Vec2::new(28.4, 5.6); // behind the garage, in the lee of the main house
pub const PANEL: Vec2 = Vec2::new(26.4, 3.5); // under the carport, by the garage side door
pub const FRIDGE: Vec2 = Vec2::new(39.6, 12.9); // the back door, across the back porch
pub const BOWLS: Vec2 = Vec2::new(38.4, 21.6); // beside the rear bay
pub const RUTH: Vec2 = Vec2::new(0.8, 40.0);
pub const SHED_DOOR: Vec2 = Vec2::new(98.0, 2.2); // the ledged door on the south gable
pub const POTTING: Vec2 = Vec2::new(74.3, 8.0); // the potting bench, inside the greenhouse's east end
pub const GH_DOOR: Vec2 = Vec2::new(61.6, 8.0);
pub const STAND: Vec2 = Vec2::new(1.0, 5.0);
pub const DROP: Vec2 = Vec2::new(6.0, 5.0); // deliveries on the driveway
pub const WOODPILE: Vec2 = Vec2::new(93.0, 14.0);
pub const PORCH: Vec2 = Vec2::new(40.4, 18.8); // the foot of the back porch steps, on the patio
pub const ROBOT_DOCK: Vec2 = Vec2::new(44.6, 30.5);

/// Everything the newer systems keep, saved as JSON (fields default, so later additions never break old saves).
#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct Ext {
    pub rules: Rules,
    pub eco: Economy,
    pub garden: Garden,
    pub life: Life,
    pub story: Story,
    pub machines: Vec<Machine>,
    pub mower: u8,
    pub deck_i: usize,
    pub bag: bool,
    pub bag_fill: f32,
    pub mow_dir: f32,
    pub mow_load: f32,
    pub engine_on: bool,
    pub kit_mode: u8,
    pub spread_mode: u8,
    pub aerate_mode: u8,
    pub hose_mode: u8,
    pub plant_sel: usize,
    pub saw_mode: u8,
    pub hedge_h: f32,
    pub robot: (bool, f32, f32, f32), // active, x, z, heading
    pub robot_next: f64,
    pub boxes: Vec<(String, u32, Option<u64>)>,
    pub build: Option<String>,
    pub build_rot: f32,
    pub humid_days: f32,
    pub sounds: Vec<String>,
    pub water_today: f32,
    pub bed_water: Vec<f32>,
    pub breaker_off: bool,
    pub hints: u32, // place introductions already shown (World::place_hints)
    pub fines_day: i64,
    pub appeal_hist: Vec<f32>,
    pub started: bool,
    pub camera_mode: bool,
    pub tool_cool: f32,
    pub sitting: bool,
    pub slipped: f32,
    pub last_tool: u8,
    /// Snow on the shovel blade (m³); thrown where you look when you let go
    pub shovel_load: f32,
    pub coach: crate::coach::Coach,
    /// The spade waits for the button to be let go after a hole is filled (holding on would start the next one).
    #[serde(skip)]
    pub spade_lock: bool,
}

pub const TOOL_ITEMS: [&[&str]; 15] = [
    &[],
    &["washer_e", "gas_washer", "hot_washer"],
    &["mower_reel", "mower_e", "mower_p", "rider", "robot"],
    &["shovel"],
    &["spreader"],
    &["rake"],
    &["hose"],
    &["trimmer"],
    &["blower"],
    &["soil_kit"],
    &["spade"],
    &["aerator", "scarifier"],
    &[],
    &["shears", "hedge"],
    &["saw", "chainsaw"],
];
pub const MOWER_IDS: [&str; 5] = ["mower_reel", "mower_e", "mower_p", "rider", "robot"];

fn ang_diff(a: f32, b: f32) -> f32 {
    (a - b + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI
}

impl Ext {
    pub fn new(seed: u64) -> Self {
        let mut x = Ext { eco: Economy::new(seed), garden: Garden::new(), life: Life::new(), deck_i: 9, mower: 1, hedge_h: 1.8, bag: false, ..Default::default() };
        for id in ["mower_reel", "mower_e", "washer", "porch", "flood", "car"] {
            if let Some(m) = Machine::new(id) {
                x.machines.push(m);
            }
        }
        // the inherited kit has seen some years
        for m in x.machines.iter_mut() {
            m.run(25.0); // blades about half worn: sharpen them at the bench before long
        }
        x.started = true;
        x
    }
    pub fn machine(&mut self, id: &str) -> Option<&mut Machine> {
        self.machines.iter_mut().find(|m| m.id == id)
    }
}

impl World {
    pub fn tool_owned(&self, t: u8) -> bool {
        let items = TOOL_ITEMS.get(t as usize).copied().unwrap_or(&[]);
        items.is_empty() || items.iter().any(|i| self.x.eco.has(i))
    }
    pub fn mower_def(&self) -> &'static soil::MowerDef {
        &MOWERS[self.x.mower as usize % MOWERS.len()]
    }
    pub fn deck_h(&self) -> f32 {
        DECK[self.x.deck_i.min(DECK.len() - 1)]
    }
    fn sound(&mut self, s: &str) {
        self.x.sounds.push(s.to_string());
    }
    fn day_i(&self) -> i64 {
        (self.game_min / 1440.0).floor() as i64
    }

    /// Mouse wheel / RMB for the newer tools.
    pub fn adjust2(&mut self, a: i32) {
        let wrap = |v: u8, n: usize| ((v as i32 + a).rem_euclid(n as i32)) as u8;
        match self.tool {
            T_MOWER => {
                self.x.deck_i = (self.x.deck_i as i32 + a).clamp(0, DECK.len() as i32 - 1) as usize;
                self.mow_h = self.deck_h();
                self.sound("click");
            }
            T_SALT => self.x.spread_mode = wrap(self.x.spread_mode, soil::SPREAD.len()),
            T_KIT => {
                let n = if self.x.eco.has("metal_detector") { 7 } else { 6 };
                self.x.kit_mode = wrap(self.x.kit_mode, n);
            }
            T_AERATE => self.x.aerate_mode = wrap(self.x.aerate_mode, 3),
            T_HOSE => self.x.hose_mode = wrap(self.x.hose_mode, 3),
            T_TRIM => self.x.saw_mode = wrap(self.x.saw_mode, 2),
            T_SEEDS => {
                let n = self.x.garden.seeds.len().max(1);
                self.x.plant_sel = (self.x.plant_sel as i32 + a).rem_euclid(n as i32) as usize;
            }
            T_HEDGE => self.x.hedge_h = (self.x.hedge_h + 0.1 * a as f32).clamp(0.8, 2.4),
            T_SAW => self.x.saw_mode = wrap(self.x.saw_mode, 3),
            T_SPADE => {
                if let Some(d) = self.dig.as_mut() {
                    d.backfill = !d.backfill;
                }
            }
            _ => {}
        }
    }

    /// Accessory key (R) with the mower: swap to the next owned mower (at the garage or shed).
    pub fn swap_mower(&mut self) {
        if self.pos.xz().distance(GARAGE) > 7.0 && self.pos.xz().distance(SHED_DOOR) > 6.0 {
            self.prompt = "Swap mowers at the garage or the shed".into();
            return;
        }
        for k in 1..=MOWERS.len() {
            let m = (self.x.mower as usize + k) % MOWERS.len();
            if self.x.eco.has(MOWER_IDS[m]) && m != 4 {
                self.x.mower = m as u8;
                self.x.engine_on = false;
                self.events.push(format!("TOAST:Using the {}", MOWERS[m].name.to_lowercase()));
                return;
            }
        }
    }

    // ---------------- mowing ----------------
    /// Mowing physics: the mower turns at a limited rate toward where you push it, the deck sweeps a rectangle,
    /// cut height follows the deck notch, quality depends on the mower, speed, wetness and blade; thick grass loads
    /// the engine and slows you; clippings mulch into the soil or fill the bag.
    pub fn mow(&mut self, use_: bool, dt: f32) {
        let m = self.mower_def();
        let mid = MOWER_IDS[self.x.mower as usize];
        let rate = if m.ride { 1.4 } else { 3.5 };
        let d = ang_diff(self.yaw, self.x.mow_dir);
        self.x.mow_dir += d.clamp(-rate * dt, rate * dt);
        let hd = Vec2::from_angle(self.x.mow_dir);
        let deck = self.pos.xz() + hd * if m.ride { 0.15 } else { 0.7 };
        if !use_ {
            self.last_mow = None;
            self.x.mow_load *= 1.0 - (3.0 * dt).min(1.0);
            if m.power == 2 && self.x.engine_on {
                self.x.engine_on = false;
            }
            return;
        }
        // power and engine
        if m.power == 1 && self.battery <= 0.0 {
            self.prompt = "Battery flat: it recharges overnight".into();
            return;
        }
        if m.power == 2 {
            if self.x.eco.count("fuel") <= 0.0 && self.fuel <= 0.0 {
                self.prompt = "Out of petrol: buy a can in the Shop app".into();
                return;
            }
            if !self.x.engine_on {
                let roll = (hash(self.seed ^ (self.rt * 1000.0) as u64) >> 40) as f32 / 16_777_216.0;
                let starts = self.x.machine(mid).is_none_or(|mc| mc.starts(roll));
                self.sound("pull");
                if !starts {
                    self.prompt = "It coughs but won't start. Pull again — or check the plug and fuel at the bench".into();
                    self.last_mow = None;
                    return;
                }
                self.x.engine_on = true;
            }
        }
        if !self.power() && m.power == 1 && false {
            return;
        }
        if self.env.debris_near(deck, 0.4).is_some() {
            if self.x.mower == 0 {
                self.prompt = "A twig jammed the reel. Clear the debris first (E)".into();
                self.last_mow = None;
                return;
            }
            // a rotary blade throws it and chips
            let k = self.env.debris_near(deck, 0.4).unwrap();
            self.env.debris.remove(k);
            if let Some(mc) = self.x.machine(mid) {
                if let Some(b) = mc.parts.iter_mut().find(|p| p.name.contains("Blade")) {
                    b.cond = (b.cond - 0.12).max(0.0);
                }
            }
            self.sound("clank");
            self.events.push("TOAST:Clank! The blade hit debris and threw it — that chipped the blade.".into());
        }
        if self.env.snow_at(deck.x, deck.y) > 2.0 {
            self.prompt = "Snow on the lawn: the deck just clogs and skids. Wait for the thaw".into();
            self.last_mow = None;
            return;
        }
        // frozen blades shatter under the deck and brown off in tracks; wait for the sun to thaw the frost
        let frosty = self.env.frost > 0.3;
        let Some(prev) = self.last_mow else {
            self.last_mow = Some(deck);
            return;
        };
        let seg = deck - prev;
        let len = seg.length();
        if len < 0.03 {
            return;
        }
        let speed = len / dt.max(1e-3);
        let target = self.deck_h();
        let wet = self.wet > 0.4;
        let blade = self.x.machines.iter().find(|mc| mc.id == mid).map_or(1.0, |mc| mc.parts.iter().filter(|p| p.name.contains("lade")).map(|p| p.cond).fold(1.0, f32::min));
        let half = m.width * 0.5;
        let side = Vec2::new(-hd.y, hd.x);
        let lo = prev.min(deck) - Vec2::splat(half + 0.1);
        let hi = prev.max(deck) + Vec2::splat(half + 0.1);
        let c = |v: f32, n: usize| ((v * 10.0).max(0.0) as usize).min(n);
        let (x0, x1, z0, z1) = (c(lo.x, TW), c(hi.x, TW), c(lo.y, TH), c(hi.y, TH));
        let dir = if hd.x.abs() > hd.y.abs() { (hd.x < 0.0) as u8 } else { 2 + (hd.y < 0.0) as u8 };
        let (mut removed, mut scalped, mut missed, mut too_tall) = (0.0f32, 0u32, 0u32, 0u32);
        let frame = (self.rt * 60.0) as u64;
        for z in z0..z1 {
            for x in x0..x1 {
                let p = Vec2::new(x as f32 + 0.5, z as f32 + 0.5) / 10.0;
                let t = ((p - prev).dot(seg) / (len * len)).clamp(0.0, 1.0);
                let q = p - (prev + seg * t);
                if q.dot(side).abs() > half || q.dot(hd).abs() > 0.16 {
                    continue;
                }
                let i = z * TW + x;
                if !soil::is_lawn(self.turf.kind[i]) {
                    continue;
                }
                let h = self.turf.h[i];
                if h > m.tall_limit {
                    too_tall += 1;
                    continue; // it chokes on grass this long
                }
                if h > target {
                    let rnd = (hash(i as u64 ^ frame << 21) >> 40) as f32 / 16_777_216.0;
                    let mut nh = target + (rnd - 0.5) * (1.0 - m.quality) * 9.0 + if blade < 0.4 { rnd * 4.0 } else { 0.0 };
                    if speed > m.speed * 0.85 && h > target * 1.6 && rnd < 0.3 {
                        nh = target + (h - target) * 0.55; // pushed too fast through long grass: uneven, missed tufts
                        missed += 1;
                    }
                    if h - nh > h / 3.0 {
                        self.turf.health[i] = (self.turf.health[i] - 0.25).max(0.0); // one-third rule
                        scalped += 1;
                    }
                    if wet {
                        self.turf.health[i] = (self.turf.health[i] - 0.02).max(0.0); // ragged wet cut
                    }
                    if frosty {
                        self.turf.health[i] = (self.turf.health[i] - 0.04).max(0.0);
                    }
                    if blade < 0.4 {
                        self.turf.torn[i] = true; // torn grey tips
                        self.turf.health[i] = (self.turf.health[i] - 0.004).max(0.0);
                    } else {
                        self.turf.torn[i] = false;
                    }
                    removed += h - nh.max(5.0);
                    self.turf.h[i] = nh.max(5.0);
                }
                if m.stripe > 0.0 {
                    self.turf.stripe[i] = m.stripe.min(1.0);
                    self.turf.sdir[i] = dir;
                }
                if wet || m.ride {
                    let si = soil::of_turf(i);
                    self.soil.comp[si] = (self.soil.comp[si] + if m.ride { 0.004 } else { 0.002 } * if wet { 2.0 } else { 0.5 }).min(1.0);
                }
            }
        }
        self.turf.dirty = Some(match self.turf.dirty { Some(d) => [d[0].min(x0), d[1].min(z0), d[2].max(x1), d[3].max(z1)], None => [x0, z0, x1, z1] });
        // clippings: removed mm·cells → grams; mulch feeds the soil, the bag fills
        let grams = removed * 0.12;
        if self.x.bag && m.power != 0 {
            self.x.bag_fill = (self.x.bag_fill + grams / 25_000.0).min(1.0);
            if self.x.bag_fill >= 1.0 {
                self.prompt = "Grass bag full: empty it on the compost heap (E)".into();
            }
        } else if let Some(si) = soil::cell(deck.x, deck.y) {
            self.soil.n[si] = (self.soil.n[si] + grams * 2e-5).min(1.4);
            self.soil.thatch[si] = (self.soil.thatch[si] + grams * 4e-6).min(1.0);
        }
        self.env.rake(prev, deck, half); // leaves get mulched or bagged too
        // engine load: 1.0 ≈ taking 30 mm off at full width and walking pace (mm·cells per second)
        let full = 30.0 * m.width * m.speed * 100.0;
        let inst = removed / dt.max(1e-3) / full;
        self.x.mow_load += (inst - self.x.mow_load) * (4.0 * dt).min(1.0);
        self.x.mow_load = self.x.mow_load.clamp(0.0, 3.0);
        let hours = dt / 3600.0;
        if let Some(mc) = self.x.machine(mid) {
            mc.run(hours);
        }
        if m.power == 1 {
            self.battery = (self.battery - dt / if self.x.mower == 1 { 2400.0 } else { 9000.0 }).max(0.0);
        }
        if m.power == 2 {
            self.x.eco.fuel_l += hours * if m.ride { 1.8 } else { 0.6 };
            self.fuel = (self.fuel - hours * 0.4).max(0.0);
        } else if m.power == 1 {
            self.x.eco.power_kwh += hours * 0.6;
        }
        if frosty && removed > 0.0 {
            self.prompt = "Frosty grass: the frozen blades shatter and brown in your tracks. Wait until the sun has melted it".into();
        } else if scalped > 20 {
            self.prompt = "Scalping! That takes more than a third off. Raise the deck (wheel up) and cut in stages.".into();
        } else if too_tall > 30 {
            self.prompt = format!("Grass too long for the {} — raise the deck, use the trimmer, or a petrol mower", m.name.to_lowercase());
        } else if missed > 15 {
            self.prompt = "Leaving uncut tufts: slow down in long grass".into();
        }
        self.last_mow = Some(deck);
    }
    /// Movement speed cap while mowing: thick grass bogs the mower down.
    pub fn mow_speed_cap(&self) -> f32 {
        let m = self.mower_def();
        m.speed / (1.0 + (self.x.mow_load - 0.8).max(0.0) * 0.6) // only heavy going slows you
    }

    // ---------------- other tools ----------------
    pub fn tool2(&mut self, use_: bool, dt: f32, fwd: Vec3, eye: Vec3, look: Vec3) {
        self.x.tool_cool = (self.x.tool_cool - dt).max(0.0);
        if self.x.last_tool != self.tool {
            self.x.last_tool = self.tool; // a fresh tool is ready at once
            self.x.tool_cool = 0.0;
        }
        let ahead = self.pos.xz() + fwd.xz() * 1.0;
        let aim = self.aim_ground(eye, look, 9.0).unwrap_or(ahead);
        if !use_ {
            self.x.spade_lock = false;
            return;
        }
        if !self.tool_owned(self.tool) {
            self.prompt = format!("You don't own a {} yet: order one in the Shop app", TOOLS[self.tool as usize].to_lowercase());
            return;
        }
        let power_tool = matches!(self.tool, T_TRIM | T_BLOW | T_SAW) || (self.tool == T_HEDGE && self.x.eco.has("hedge"));
        if power_tool && self.game_min < self.x.life.drink_lock_until {
            self.prompt = "Not after a beer — power tools wait until morning".into();
            return;
        }
        // motors run the whole time the trigger's held, not just when the blade bites
        if self.tool == T_SAW && self.x.eco.has("chainsaw") {
            self.sound("chainsaw");
        } else if self.tool == T_HEDGE && self.x.eco.has("hedge") {
            self.sound("hedge_e");
        }
        match self.tool {
            T_HOSE => {
                // a hose stream lands further the higher you aim; it waters soil, beds, plants — and bathes the dog
                let reach = (3.0 + (self.pitch + 0.6).clamp(0.0, 1.0) * 6.0) * [1.0, 0.6, 0.35][self.x.hose_mode as usize % 3];
                // looking down, it lands where you look; looking up throws it as far as it goes
                let land = self.aim_ground(eye, look, reach).unwrap_or(self.pos.xz() + fwd.xz() * reach);
                let r = [0.4, 1.0, 1.6][self.x.hose_mode as usize % 3];
                let mm = 12.0 * dt; // ~12 L/min spread over the pattern
                self.soil.water(land, r, mm / (r * r));
                self.x.eco.water_l += 12.0 * dt / 60.0 * 60.0 / 60.0;
                self.x.water_today += 12.0 * dt / 60.0;
                if let Some(b) = self.x.garden.bed_at(land) {
                    if self.x.bed_water.len() < self.x.garden.beds.len() {
                        self.x.bed_water.resize(self.x.garden.beds.len(), 0.0);
                    }
                    self.x.bed_water[b] += mm * 0.5;
                }
                let hour = self.game_min.rem_euclid(1440.0) / 60.0;
                if hour > 17.0 {
                    self.soil.evening_water = (self.soil.evening_water + dt * 0.002).min(1.0); // evening watering breeds fungus
                }
                if let Some(d) = self.x.life.dog.as_mut() {
                    if Vec2::new(d.x, d.z).distance(land) < 1.2 {
                        d.dirt = (d.dirt - dt * 0.2).max(0.0);
                        self.prompt = format!("Giving {} a bath on the gentle setting", d.name);
                    }
                }
                if self.dry_days >= 21.0 {
                    self.prompt = "Hosepipe ban in force — a neighbour may report you".into();
                }
                self.sound("hose");
            }
            T_TRIM => {
                // string trimmer cuts what the mower can't reach; edging mode crisps the lawn borders
                let p = ahead;
                let edging = self.x.saw_mode % 2 == 1;
                let (cx, cz) = ((p.x * 10.0) as i32, (p.y * 10.0) as i32);
                for dz in -3..=3i32 {
                    for dx in -3..=3i32 {
                        let (x, z) = (cx + dx, cz + dz);
                        if x < 0 || z < 0 || x as usize >= TW || z as usize >= TH || dx * dx + dz * dz > 9 {
                            continue;
                        }
                        let i = z as usize * TW + x as usize;
                        if soil::is_lawn(self.turf.kind[i]) && !edging {
                            self.turf.h[i] = self.turf.h[i].min(40.0);
                        }
                    }
                }
                if edging {
                    self.soil.each(p, 0.4, |s, i, _| s.edge[i] = 1.0);
                }
                self.turf.dirty = Some([(cx - 4).max(0) as usize, (cz - 4).max(0) as usize, ((cx + 5) as usize).min(TW), ((cz + 5) as usize).min(TH)]);
                if let Some(m) = self.x.machine("trimmer") {
                    m.run(dt / 3600.0);
                    if m.part("Line") < 0.05 {
                        self.prompt = "Out of trimmer line: refill at the bench".into();
                    }
                }
                self.sound("trimmer");
            }
            T_BLOW => {
                // blow leaves (and clippings) downwind of the nozzle, out of the beds and off the paths
                let (dir, from) = (fwd.xz(), self.pos.xz() + fwd.xz() * 0.8);
                let mut moved = 0.0;
                for k in 0..30 {
                    let r = (hash(k ^ (self.rt * 100.0) as u64) >> 40) as f32 / 16_777_216.0;
                    let a = from + dir * (r * 2.5) + Vec2::new(-dir.y, dir.x) * ((k as f32 / 30.0 - 0.5) * 1.5);
                    if let (Some(i), Some(j)) = (self.turf.cell(a.x, a.y), self.turf.cell(a.x + dir.x * 1.5, a.y + dir.y * 1.5)) {
                        let take = self.env.leaves[i] * 0.3;
                        self.env.leaves[i] -= take;
                        self.env.leaves[j] = (self.env.leaves[j] + take).min(1.5);
                        moved += take;
                    }
                }
                if moved > 0.0 {
                    let (cx, cz) = ((from.x * 10.0) as usize, (from.y * 10.0) as usize);
                    self.env.leaves_dirty = Some([cx.saturating_sub(45), cz.saturating_sub(45), (cx + 45).min(TW), (cz + 45).min(TH)]);
                }
                self.x.eco.power_kwh += dt / 3600.0 * 0.5;
                self.sound("blower");
            }
            T_KIT if self.x.tool_cool <= 0.0 => {
                self.x.tool_cool = 0.8;
                let Some(i) = soil::cell(aim.x, aim.y) else { return };
                let mode = self.x.kit_mode as usize;
                if mode == 3 && !self.x.eco.take("test_strips", 1.0) {
                    self.prompt = "No test strips left — buy some in the Shop app".into();
                    return;
                }
                if mode == 4 {
                    if !self.x.eco.pay(&self.x.rules, self.day_i(), "Soil lab test", 25.0) {
                        self.prompt = "Can't afford the lab fee".into();
                        return;
                    }
                    self.soil.lab.push(soil::LabSample { cell: i as u32, due_day: self.day_i() + 2 });
                }
                let near = self.nearest_object(aim);
                let (txt, snd) = soil::read_tool(&self.soil, mode, i, near);
                if mode == 0 && matches!(snd, "clink" | "ring") {
                    self.events.push("JOLT".into());
                }
                if mode == 0 && self.soil.cause[i] != soil::C_NONE {
                    self.x.coach.flag("probe_hit");
                }
                if mode == 3 {
                    self.x.coach.flag("strip");
                }
                self.inspect_txt = format!("{}\n{txt}", soil::KIT[mode]);
                self.events.push(format!("TOAST:{txt}"));
                if !snd.is_empty() {
                    self.sound(snd);
                }
            }
            T_SPADE if self.x.tool_cool <= 0.0 && !self.x.spade_lock => {
                self.x.tool_cool = 0.55;
                self.spade(aim, fwd.xz());
            }
            T_AERATE => {
                let p = ahead;
                let mode = self.x.aerate_mode;
                self.soil.each(p, 0.35, |s, i, f| match mode {
                    0 => s.comp[i] = (s.comp[i] - 0.4 * f * dt).max(0.05),
                    1 => {
                        s.thatch[i] = (s.thatch[i] - 0.5 * f * dt).max(0.0);
                        if s.weed[i] == 4 {
                            s.weed_d[i] = (s.weed_d[i] - 0.5 * f * dt).max(0.0); // raking out moss
                        }
                    }
                    _ => s.om[i] = (s.om[i] + 0.1 * f * dt).min(1.0),
                });
                if mode == 1 {
                    if let Some(c) = self.turf.cell(p.x, p.y) {
                        self.turf.health[c] = (self.turf.health[c] - 0.05 * dt).max(0.1); // looks rough for a fortnight
                    }
                }
                if mode == 2 && self.x.tool_cool <= 0.0 {
                    self.x.tool_cool = 3.0;
                    if !self.x.eco.take("topsoil", 0.05) {
                        self.prompt = "No topsoil for top-dressing".into();
                    }
                }
                self.sound(if mode == 0 { "aerate" } else { "scarify" });
            }
            T_SEEDS if self.x.tool_cool <= 0.0 => {
                self.x.tool_cool = 0.7;
                self.sow(aim);
            }
            T_HEDGE => {
                let elec = self.x.eco.has("hedge");
                if self.x.tool_cool > 0.0 {
                    return;
                }
                self.x.tool_cool = if elec { 0.1 } else { 0.35 };
                let side = self.pitch.abs() < 0.25;
                let p = self.pos.xz() + fwd.xz() * 1.2;
                if let Some(cut) = self.x.garden.trim_hedge(p, self.x.hedge_h, side) {
                    if cut > 0.05 {
                        self.sound("hedge");
                    }
                    let k = (((p.x - 0.0) / 0.5) as usize).min(269);
                    if self.x.garden.hedges.first().is_some_and(|h| h.bare[k] > 0.9) {
                        self.prompt = "Cut into old bare wood: it'll look bare for a season".into();
                    }
                } else {
                    self.prompt = "Walk up to the hedge to trim it".into();
                }
            }
            T_SAW if self.x.tool_cool <= 0.0 => {
                self.x.tool_cool = 0.5;
                self.saw(ahead, fwd);
            }
            _ => {}
        }
    }

    /// Fresh powder is ~100 kg/m³; snow near thawing is wet and packs to ~350.
    pub fn snow_density(&self) -> f32 {
        (100.0 + (self.hour().t + 6.0) * 36.0).clamp(100.0, 350.0)
    }
    pub fn shovel_kg(&self) -> f32 {
        self.x.shovel_load * self.snow_density()
    }
    /// Snow shovel. Held down and pushed forward, the blade lifts snow until it holds ~45 L, then ploughs and the
    /// rest rolls off its ends. Pulling back scoops nothing. Let go and the load is thrown where you look (up to
    /// ~3 m, less when it's heavy wet snow), so you can pitch it off the path onto the lawn.
    pub fn shovel(&mut self, use_: bool, fwd: Vec3, eye: Vec3, look: Vec3) {
        const ROOM: f32 = 0.045;
        let blade = self.pos.xz() + fwd.xz() * 0.75;
        if !use_ {
            self.last_mow = None;
            if self.x.shovel_load > 0.001 {
                let kg = self.shovel_kg();
                let reach = if kg > 14.0 { 1.8 } else { 3.0 };
                // where you look if it's in reach; otherwise a toss off to the right, not onto the path ahead
                let right = Vec2::new(-fwd.z, fwd.x);
                let to = self.aim_ground(eye, look, reach).filter(|a| a.distance(self.pos.xz()) > 0.9).unwrap_or(self.pos.xz() + fwd.xz() * 0.6 + right * (reach - 0.4));
                let vol = std::mem::take(&mut self.x.shovel_load);
                self.env.dump(to, 0.35, vol);
                self.sound("throw");
            }
            return;
        }
        if self.x.shovel_load >= ROOM - 1e-4 {
            self.prompt = format!("Blade full ({:.0} kg): let go to throw it where you're looking, off the path", self.shovel_kg());
        }
        let Some(prev) = self.last_mow else {
            self.last_mow = Some(blade);
            return;
        };
        let step = blade - prev;
        if step.length() < 0.05 {
            return;
        }
        self.last_mow = Some(blade);
        if step.dot(fwd.xz()) <= 0.0 {
            return; // dragging it backwards lifts nothing
        }
        let room = (ROOM - self.x.shovel_load).max(0.0);
        let got = self.env.scoop(prev, blade, 0.28, room);
        self.x.shovel_load += got;
        if got > 0.0 || room <= 0.0 {
            self.sound("shovel");
        }
        if self.env.snow_at(blade.x, blade.y) < 0.6 && self.x.shovel_load < 0.002 {
            self.prompt = "Nothing to shovel here".into();
        }
    }

    /// Where the view ray meets the ground, within `max` m.
    pub fn aim_ground(&self, eye: Vec3, look: Vec3, max: f32) -> Option<Vec2> {
        if look.y >= -0.02 {
            return None;
        }
        let t = -eye.y / look.y;
        (t < max).then(|| (eye + look * t).xz())
    }
    fn nearest_object(&self, p: Vec2) -> Option<f32> {
        story::SLOTS.iter().filter(|s| !self.x.story.has(story::Story::find_for_slot(s.0).unwrap_or(99))).map(|s| Vec2::new(s.1, s.2).distance(p)).fold(None, |a: Option<f32>, d| Some(a.map_or(d, |a| a.min(d))))
    }

    fn spade(&mut self, aim: Vec2, facing: Vec2) {
        let Some(i) = soil::cell(aim.x, aim.y) else { return };
        let t = self.turf.cell(aim.x, aim.y).unwrap_or(0);
        if (self.turf.kind[t] & 15) > MEADOW && (self.turf.kind[t] & 15) != SOIL {
            self.prompt = "You can't dig that".into();
            return;
        }
        if self.dig.as_ref().is_some_and(|d| !d.contains(aim)) {
            self.prompt = "Finish (backfill) the open hole first".into();
            return;
        }
        // the frost crust is thinner under snow, which insulates the ground
        let frozen = DigSite::frozen_depth(self.hour().soil_t) * if self.env.snow_at(aim.x, aim.y) > 5.0 { 0.3 } else { 1.0 };
        let soil_ref = &self.soil;
        let d = self.dig.get_or_insert_with(|| DigSite::new(aim));
        let (msg, _) = d.stroke(aim, facing, soil_ref, frozen);
        let back = d.backfill;
        let _ = i;
        self.sound(if msg.contains("frozen") || msg.contains("scrapes stone") { "clink" } else if back { "backfill" } else { "spade" });
        self.prompt = msg;
        // turf inside the hole goes; grass stops rendering there
        let d = self.dig.as_ref().unwrap();
        let (x0, z0) = ((d.x0 * 10.0) as usize, (d.z0 * 10.0) as usize);
        for z in z0..(z0 + 20).min(TH) {
            for x in x0..(x0 + 20).min(TW) {
                let k = z * TW + x;
                if d.at((x as f32 + 0.5) / 10.0, (z as f32 + 0.5) / 10.0) > 0.0 && soil::is_lawn(self.turf.kind[k]) {
                    self.turf.h[k] = 0.0;
                    self.turf.health[k] = 0.15;
                }
            }
        }
        self.turf.dirty = Some([x0.saturating_sub(1), z0.saturating_sub(1), (x0 + 21).min(TW), (z0 + 21).min(TH)]);
        // backfilled level: close the site and update the soil
        if d.backfill && d.open_volume() < 0.002 {
            let d = self.dig.take().unwrap();
            let removed = d.removed.clone();
            let c = Vec2::new(d.x0 + 1.0, d.z0 + 1.0);
            self.soil.each(c, 1.1, |s, i, _| {
                if removed.contains(&s.cause[i]) || s.cause[i] == soil::C_PIPE && removed.contains(&soil::C_PIPE) {
                    s.cause[i] = soil::C_NONE;
                    s.slot[i] = 0;
                }
                s.comp[i] = 0.1;
                s.om[i] = (s.om[i] + 0.1).min(1.0);
                if d.bad_spoil > 0.0 {
                    s.contam[i] = 0.0;
                }
            });
            // turf rolls in the shed go straight down on it (green at once); otherwise it wants seed
            let turfed = self.x.eco.take("turf", 2.0);
            if turfed {
                let (x0, z0) = ((d.x0 * 10.0) as usize, (d.z0 * 10.0) as usize);
                for z in z0..(z0 + 20).min(TH) {
                    for x in x0..(x0 + 20).min(TW) {
                        let k = z * TW + x;
                        if soil::is_lawn(self.turf.kind[k]) && self.turf.h[k] < 10.0 {
                            (self.turf.h[k], self.turf.health[k]) = (40.0, 0.8);
                        }
                    }
                }
                self.turf.dirty = Some([x0, z0, (x0 + 20).min(TW), (z0 + 20).min(TH)]);
                self.mark_buried();
                self.x.spade_lock = true;
                self.events.push("TOAST:Hole filled and two rolls of turf laid over it. Keep it watered for a fortnight while it roots.".into());
                return;
            }
            self.x.coach.flag("filled");
            self.x.spade_lock = true; // let go of the button before the next hole
            self.mark_buried(); // no frost mark over it any more
            self.events.push("TOAST:Hole filled and firmed. Reseed it (spreader: grass seed): it takes 2–3 weeks to knit in. Turf rolls in the shed go down by themselves next time.".into());
        }
    }

    fn sow(&mut self, aim: Vec2) {
        if self.x.garden.seeds.is_empty() {
            self.prompt = "No seeds: buy them in the Shop app".into();
            return;
        }
        let k = self.x.plant_sel % self.x.garden.seeds.len();
        let (sp, n) = self.x.garden.seeds[k];
        let Some(bed) = self.x.garden.bed_at(aim) else {
            self.prompt = "Plant in a bed (vegetable beds, borders, the greenhouse benches, or a raised bed you build)".into();
            return;
        };
        if self.x.garden.plant_near(aim, 0.25).is_some() {
            self.prompt = "Too close to another plant".into();
            return;
        }
        let s = &SPECIES[sp as usize];
        let year = civil(self.day_i()).0;
        self.x.garden.plant(sp as usize, bed, aim, 0.0, year);
        if n <= 1 {
            self.x.garden.seeds.remove(k);
        } else {
            self.x.garden.seeds[k].1 -= 1;
        }
        let doy = day_of_year(self.day_i()) as u16;
        let in_window = if s.sow.0 <= s.sow.1 { (s.sow.0..=s.sow.1).contains(&doy) } else { doy >= s.sow.0 || doy <= s.sow.1 };
        let inside = self.x.garden.beds[bed].inside;
        if s.frost >= 0.0 && !inside {
            self.x.coach.flag("tender");
        }
        if !in_window && !inside {
            self.x.coach.flag("window");
        }
        self.events.push(format!(
            "TOAST:Planted {} in {}{}",
            s.name.to_lowercase(),
            self.x.garden.beds[bed].name.to_lowercase(),
            if in_window || self.x.garden.beds[bed].inside { "" } else { " — outside its usual sowing window" }
        ));
        self.sound("trowel");
    }

    fn saw(&mut self, ahead: Vec2, fwd: Vec3) {
        let chainsaw = self.x.eco.has("chainsaw");
        // fallen trees and big debris: cut into logs
        if let Some(k) = self.env.debris_near(ahead, 1.8) {
            if self.env.debris[k].kind == 3 && !chainsaw {
                self.prompt = "A fallen tree needs a chainsaw".into();
                return;
            }
            let d = self.env.debris.remove(k);
            let logs = if d.kind == 3 { 8 } else { 1 };
            self.x.life.woodpile.rounds += logs;
            self.events.push(format!("TOAST:Cut into {} round{} — split them at the woodpile", logs, if logs > 1 { "s" } else { "" }));
            self.sound(if chainsaw { "chainsaw" } else { "saw" });
            if let Some(m) = self.x.machine("chainsaw") {
                m.run(0.02);
            }
            return;
        }
        // felling the dead tree: notch first (facing where it should fall), then the back cut
        let p = self.pos.xz();
        if let Some(ti) = self.x.garden.trees.iter().position(|t| t.dead && !t.felled && Vec2::new(t.x, t.z).distance(p) < 2.0) {
            let w = self.hour();
            if !chainsaw {
                self.prompt = "Felling needs a chainsaw".into();
                return;
            }
            let f = self.x.life.felling.get_or_insert(life::Felling { tree: ti, ..Default::default() });
            if f.notch.is_none() {
                let tv = Vec2::new(self.x.garden.trees[ti].x, self.x.garden.trees[ti].z) - p;
                f.notch = Some(tv.to_angle()); // the notch faces away from you, the way you look
                self.events.push("TOAST:Notch cut on the side facing where you want it to fall. Now the back cut from the other side, a little higher.".into());
            } else {
                f.back_cut += 0.25;
                if f.back_cut >= 1.0 {
                    let tv = Vec2::new(self.x.garden.trees[ti].x, self.x.garden.trees[ti].z) - p;
                    let hinge_ok = ang_diff(tv.to_angle(), f.notch.unwrap()).abs() < 0.9;
                    let (wx, wz) = w.wind_vec();
                    let dir = life::fall_direction(f.notch.unwrap(), 0.3, 1.2, w.wind, wz.atan2(wx), hinge_ok, 0.8);
                    f.fallen = Some(dir);
                    let t = &mut self.x.garden.trees[ti];
                    t.felled = true;
                    let tip = Vec2::new(t.x, t.z) + Vec2::from_angle(dir) * 4.0;
                    self.env.debris.push(crate::env::Debris { p: [(t.x + tip.x) * 0.5, 0.0, (t.z + tip.y) * 0.5], yaw: dir, len: 4.0, kind: 3, seed: 7 });
                    let hit_gh = tip.x > 60.0 && tip.x < 78.0 && tip.y < 15.0;
                    self.events.push(format!("TOAST:Timber! {}", if hinge_ok { "It went down where you aimed." } else { "The hinge failed and it twisted as it fell." }));
                    if hit_gh {
                        self.x.garden.gh.broken_panes += 4;
                    }
                    self.sound("timber");
                }
            }
            return;
        }
        // pruning: the nearest tree limb; collar cuts heal, flush cuts and stubs invite rot; winter is the time
        if let Some(ti) = self.x.garden.trees.iter().position(|t| !t.dead && Vec2::new(t.x, t.z).distance(p) < 4.5) {
            let month = civil(self.day_i()).1;
            let dormant = matches!(month, 11 | 12 | 1 | 2) ^ (self.lat < 0.0);
            let year = civil(self.day_i()).0;
            let mode = self.x.saw_mode % 3;
            let t = &mut self.x.garden.trees[ti];
            if let Some(l) = t.limbs.iter_mut().max_by(|a, b| a.total_cmp(b)) {
                *l = (*l - 0.5).max(0.0);
            }
            if mode != 1 {
                t.rot = (t.rot + 0.15).min(1.0);
            }
            if !dormant {
                t.rot = (t.rot + 0.05).min(1.0);
            }
            t.pruned_year = year;
            let name = t.name.clone();
            let tx = t.x;
            let tz = t.z;
            self.env.debris.push(crate::env::Debris { p: [tx + fwd.x * 1.5, 0.0, tz + fwd.z * 1.5], yaw: 0.7, len: 1.4, kind: 1, seed: 3 });
            self.events.push(format!(
                "TOAST:{} cut on the {}{}",
                ["Flush", "Collar", "Long-stub"][mode as usize],
                name.to_lowercase(),
                if mode == 1 && dormant { " — clean, it will heal" } else if mode == 1 { " — fine cut, but summer pruning stresses it" } else { " — that will invite rot" }
            ));
            if name == "Oak" {
                self.story_trigger(Trigger::Prune("Oak"));
            }
            self.sound("saw");
            return;
        }
        self.prompt = "Nothing to cut here".into();
    }

    // ---------------- interactions ----------------
    /// Location-aware E. Returns true when something handled it.
    pub fn interact2(&mut self, fwd: Vec3) -> bool {
        let p = self.pos.xz();
        let ahead = p + fwd.xz() * 1.0;
        let day = self.day_i();
        let near = |q: Vec2, r: f32| p.distance(q) < r;
        // dig site: lift out what you've uncovered
        if let Some(d) = self.dig.as_mut() {
            if d.contains(ahead) || d.contains(p) {
                if let Some(&(cause, slot, _, _)) = d.found.iter().find(|f| !d.removed.contains(&f.0)) {
                    d.removed.push(cause);
                    d.found.retain(|f| f.0 != cause);
                    let msg = match cause {
                        soil::C_RUBBLE => "You lever out a barrowload of builder's rubble.".to_string(),
                        soil::C_SLAB => "You break up the old slab and lift it out in pieces.".to_string(),
                        soil::C_PIPE => {
                            self.soil.each(Vec2::new(d.x0 + 1.0, d.z0 + 1.0), 1.2, |s, i, _| {
                                if s.cause[i] == soil::C_PIPE {
                                    s.cause[i] = soil::C_NONE;
                                }
                            });
                            "Joint cut out and replaced: the leak is fixed.".to_string()
                        }
                        soil::C_OBJECT => "You lift it out carefully.".to_string(),
                        _ => String::new(),
                    };
                    self.events.push(format!("TOAST:{msg}"));
                    if cause == soil::C_OBJECT {
                        self.story_trigger(Trigger::Dig(slot));
                    }
                    return true;
                }
            }
        }
        // deliveries on the driveway
        if near(DROP, 3.0) && !self.x.boxes.is_empty() {
            let boxes = std::mem::take(&mut self.x.boxes);
            let mut names = vec![];
            for (id, qty, used) in boxes {
                self.receive(&id, qty, used);
                names.push(item(&id).map_or(id.clone(), |i| i.1.to_string()));
            }
            self.events.push(format!("TOAST:Unpacked: {}", names.join(", ")));
            return true;
        }
        if self.env.tap_frozen && near(TAP3.xz(), 2.5) {
            self.env.tap_frozen = false;
            self.env.frozen_hours = 0.0;
            self.events.push("TOAST:A kettle of warm water over the tap and it coughs back to life. In a hard frost it'll freeze again in a few hours.".into());
            return true;
        }
        if near(PANEL, 2.0) && p.distance(PANEL) < p.distance(BENCH) {
            self.x.breaker_off = !self.x.breaker_off;
            self.x.life.breaker_tripped = false;
            self.events.push(format!("TOAST:Outdoor circuit {}", if self.x.breaker_off { "switched OFF — safe to work on the lights" } else { "back ON" }));
            self.sound("click");
            return true;
        }
        if near(BENCH, 2.5) {
            self.events.push("UI:bench".into());
            return true;
        }
        if near(FRIDGE, 2.2) {
            self.events.push("UI:fridge".into());
            return true;
        }
        if near(BOWLS, 2.0) {
            if self.x.eco.take("dog_food", 0.05) {
                if let Some(d) = self.x.life.dog.as_mut() {
                    d.hunger = 0.0;
                    d.thirst = 0.0;
                    d.bond = (d.bond + 0.05).min(1.0);
                }
                self.events.push("TOAST:Bowls filled".into());
            } else {
                self.events.push("TOAST:Out of dog food — order some".into());
            }
            return true;
        }
        if near(RUTH, 3.5) {
            let (line, got) = self.x.story.talk(day);
            self.events.push(format!("TOAST:{line}"));
            for g in got {
                self.announce_find(g);
            }
            return true;
        }
        if near(STAND, 2.5) && !self.x.garden.produce.is_empty() {
            let mut total = 0.0;
            for (_, kg, q) in std::mem::take(&mut self.x.garden.produce) {
                total += kg * (1.5 + 3.5 * q);
            }
            self.x.eco.earn(day, "Roadside stand", total);
            self.events.push(format!("TOAST:Sold at the roadside stand: £{total:.2}"));
            return true;
        }
        if near(SHED_DOOR, 2.5) && !self.x.story.has(20) {
            self.x.story.shed_cleared += 1.0;
            if self.x.story.shed_cleared >= 4.0 {
                self.story_trigger(Trigger::Shed);
            } else {
                self.events.push("TOAST:Clearing out the shed… (keep at it)".into());
            }
            return true;
        }
        if near(POTTING, 1.8) && !self.x.story.has(21) {
            self.story_trigger(Trigger::Greenhouse);
            self.x.garden.seeds.push((garden::HERITAGE_TOMATO as u8, 5));
            return true;
        }
        if near(GH_DOOR, 2.5) {
            let gh = &mut self.x.garden.gh;
            gh.vents = !gh.vents;
            self.events.push(format!("TOAST:Greenhouse vents {} ({:.0}°C inside)", if gh.vents { "opened" } else { "closed" }, gh.t));
            return true;
        }
        if near(COMPOST, 3.0) {
            if self.x.bag_fill > 0.0 {
                self.x.garden.compost.greens += self.x.bag_fill * 25.0;
                self.x.bag_fill = 0.0;
                self.events.push("TOAST:Clippings on the heap (greens)".into());
                return false; // let the old handler empty the leaf bag too
            }
            if self.env.leaf_bag <= 0.0 && self.env.held.is_none() {
                self.x.garden.compost.turned_day = day_of_year(day) as i64;
                let c = &self.x.garden.compost;
                self.events.push(format!("TOAST:Turned the compost: {:.0} kg greens, {:.0} kg browns, {:.0} kg finished. {}", c.greens, c.browns, c.done, if c.browns < c.greens { "Too green — add leaves or cardboard." } else if c.browns > c.greens * 4.0 { "Too brown — add clippings." } else { "Nicely balanced." }));
                return true;
            }
        }
        if near(WOODPILE, 3.0) && self.x.life.woodpile.rounds > 0 {
            let n = self.x.life.woodpile.rounds;
            self.x.life.woodpile.rounds = 0;
            for _ in 0..n * 3 {
                self.x.life.woodpile.logs.push((0.0, true));
            }
            self.events.push(format!("TOAST:Split and stacked {} logs, covered and off the ground. Seasoned in 6–12 months.", n * 3));
            self.sound("split");
            return true;
        }
        // cooking and fire at placed items
        if let Some(k) = self.x.garden.placed.iter().position(|it| Vec2::new(it.x, it.z).distance(p) < 2.2 && matches!(it.id.as_str(), "grill" | "kettle" | "smoker" | "firering")) {
            let id = self.x.garden.placed[k].id.clone();
            self.cook_or_fire(&id);
            return true;
        }
        // lights: needs the ladder, a bulb, and the circuit off
        if let Some(k) = self.x.life.lights.iter().position(|l| l.broken && Vec2::new(l.x, l.z).distance(p) < 2.5) {
            if !self.x.eco.has("ladder") {
                self.events.push("TOAST:You need a ladder to reach it".into());
            } else if self.game_min < self.x.life.drink_lock_until {
                self.events.push("TOAST:Not on a ladder after a beer".into());
            } else if !self.x.breaker_off {
                self.events.push("TOAST:Zap! You forgot to switch the circuit off at the panel. The bulb drops from your hand.".into());
                self.events.push("JOLT".into());
            } else if self.x.eco.take("led_bulb", 1.0) {
                let l = &mut self.x.life.lights[k];
                l.broken = false;
                l.hours = 0.0;
                l.led = true;
                l.life = 15_000.0;
                self.events.push("TOAST:New LED bulb in. Switch the circuit back on at the panel.".into());
            } else {
                self.events.push("TOAST:No bulbs — order an LED bulb".into());
            }
            return true;
        }
        // project site work
        if let Some(k) = self.x.life.projects.iter().position(|pr| Vec2::new(pr.x, pr.z).distance(p) < 3.0 && pr.stage < life::PROJECTS.iter().find(|d| d.0 == pr.kind).map_or(0, |d| d.2.len())) {
            self.project_work(k, 10.0);
            return true;
        }
        // plants: harvest, deadhead, weed
        if let Some(i) = self.x.garden.plant_near(ahead, 0.6) {
            let sp = self.x.garden.plants[i].sp as usize;
            if let Some((name, kg, q)) = self.x.garden.harvest(i) {
                self.events.push(format!("TOAST:Harvested {kg:.1} kg of {name} (quality {:.0}%)", q * 100.0));
                if sp == garden::HERITAGE_TOMATO {
                    self.x.story.goals[0] = true;
                    self.story_trigger(Trigger::Restore(1));
                }
                return true;
            }
            // pests you can pick off by hand (slug pellets clear the whole bed of slugs)
            let pl = &self.x.garden.plants[i];
            if self.tool == 0 && (1..=3).contains(&pl.pest_kind) {
                let (kind, bed) = (pl.pest_kind, pl.bed);
                let name = ["", "aphids", "slugs", "caterpillars"][kind as usize];
                let pellets = kind == 2 && self.x.eco.take("slug_pellets", 0.25);
                let g = &mut self.x.garden;
                for (k, q) in g.plants.iter_mut().enumerate() {
                    if q.pest_kind == kind && (k == i || pellets && q.bed == bed) {
                        q.pest = if k == i && !pellets { (q.pest - 0.5).max(0.0) } else { 0.0 };
                        if q.pest < 0.05 {
                            (q.pest, q.pest_kind) = (0.0, 0);
                        }
                    }
                }
                self.events.push(format!("TOAST:{}", if pellets { format!("Slug pellets round the {}: the slugs are gone", g.beds[bed as usize].name.to_lowercase()) } else { format!("Picked off the {name}{}", if g.plants[i].pest_kind == 0 { "" } else { " (some left: again)" }) }));
                return true;
            }
            let pl = &mut self.x.garden.plants[i];
            if pl.stage == 5 && matches!(SPECIES[sp].kind, garden::Kind::Annual | garden::Kind::Perennial | garden::Kind::Rose) {
                pl.deadheaded = (pl.deadheaded + 6.0).min(0.0);
                self.events.push("TOAST:Deadheaded: more flowers to come".into());
                return true;
            }
        }
        if let Some(b) = self.x.garden.bed_at(ahead) {
            let bed = &mut self.x.garden.beds[b];
            if bed.weeds > 0.05 && self.tool == 0 {
                bed.weeds = (bed.weeds - 0.2).max(0.0);
                self.events.push(format!("TOAST:Weeding {} ({:.0}% weeds left)", bed.name.to_lowercase(), bed.weeds * 100.0));
                return true;
            }
        }
        // the orchard: pick fruit in season
        if let Some(t) = self.x.garden.trees.iter_mut().find(|t| t.sp < 255 && !t.dead && t.fruit > 0.5 && Vec2::new(t.x, t.z).distance(p) < 3.0) {
            let kg = t.fruit;
            t.fruit = 0.0;
            let name = SPECIES[t.sp as usize].harvest.0.to_string();
            self.x.garden.produce.push((name.clone(), kg, 0.8 - t.rot * 0.5));
            self.events.push(format!("TOAST:Picked {kg:.1} kg of {name}"));
            return true;
        }
        // hand-weeding the lawn: a dandelion comes out with its tap root, crabgrass before it seeds; moss won't pull
        if self.tool == 0 && !near(PORCH, 2.0) && self.env.held.is_none() && self.env.debris_near(ahead, 1.6).is_none() {
            if let Some(i) = soil::cell(ahead.x, ahead.y).filter(|&i| self.soil.weed[i] != 0 && self.soil.weed_d[i] > 0.05) {
                let kind = self.soil.weed[i];
                if kind == 4 {
                    self.events.push("TOAST:Moss doesn't pull out: scarify it (aerator, wheel → Scarify) and sort out the shade and damp that let it in.".into());
                    return true;
                }
                self.soil.each(ahead, 0.35, |s, j, f| {
                    if s.weed[j] == kind {
                        s.weed_d[j] = (s.weed_d[j] - 0.6 * f).max(0.0);
                        if s.weed_d[j] < 0.02 {
                            (s.weed[j], s.weed_d[j]) = (0, 0.0);
                        }
                    }
                });
                self.events.push(format!("TOAST:{}", ["", "Dandelions out, tap root and all: a fork under the root stops them coming back.", "Clover pulled: it spreads by runners, so a fed lawn is the real cure.", "Crabgrass pulled before it seeds: it's an annual, so every plant out now is hundreds fewer next year."][kind as usize]));
                return true;
            }
        }
        // sit on the porch with a drink: time passes faster
        if near(PORCH, 2.0) {
            self.x.sitting = !self.x.sitting;
            self.events.push(format!("TOAST:{}", if self.x.sitting { "You sit on the porch. Time drifts by… (E to get up)" } else { "Back to it." }));
            return true;
        }
        false
    }

    fn cook_or_fire(&mut self, id: &str) {
        let c = &mut self.x.life.cook;
        if id == "firering" {
            if self.dry_days >= 21.0 {
                self.events.push("TOAST:Fire ban: the drought makes it too risky".into());
                return;
            }
            let dry = self.x.life.dry_logs();
            if dry == 0 && self.x.life.woodpile.logs.is_empty() {
                self.events.push("TOAST:No firewood".into());
                return;
            }
            let green = dry == 0;
            if let Some(k) = self.x.life.woodpile.logs.iter().position(|l| !green || l.0 >= 0.0) {
                self.x.life.woodpile.logs.remove(k);
            }
            self.x.life.fire_lit_until = self.game_min + 120.0;
            self.events.push(format!("TOAST:{}", if green { "Green wood: it hisses and smokes. Season logs for 6 months." } else { "The fire catches. Sparks rise into the night." }));
            return;
        }
        if c.kind == 0 || c.done {
            if c.done {
                let what = if c.kind == 2 { "brisket" } else { "food from the grill" };
                self.events.push(format!("TOAST:{} — {}", if c.ruined { "Overcooked" } else { "Perfect" }, what));
                *c = life::Cook::default();
                return;
            }
            let smoker = id == "smoker";
            let need = if smoker { "brisket" } else { "burgers" };
            if !self.x.eco.take(need, 1.0) {
                self.events.push(format!("TOAST:Nothing to cook — order {}", if smoker { "a brisket" } else { "burgers or steaks" }));
                return;
            }
            *c = life::Cook { kind: if smoker { 2 } else { 1 }, start: self.game_min, fire: 1.0, temp: 15.0, meat: 4.0, vents: 0.4, ..Default::default() };
            self.events.push(format!("TOAST:{}", if smoker { "Brisket on. 10–14 hours: check the fire every hour or so (E)." } else { "On the grill. Check the probe (E)." }));
        } else {
            c.fire = 1.0;
            self.events.push(format!("TOAST:Added fuel. Pit {:.0}°C, meat {:.0}°C{}", c.temp, c.meat, if (65.0..75.0).contains(&c.meat) { " — the stall" } else { "" }));
        }
    }

    fn receive(&mut self, id: &str, qty: u32, used: Option<u64>) {
        match id {
            "mower_p" | "rider" | "robot" | "trimmer" | "chainsaw" | "hedge" | "blower" => {
                self.x.eco.add(id, 1.0);
                let m = match used { Some(s) => Machine::used(id, s), None => Machine::new(id) };
                if let Some(m) = m {
                    self.x.machines.push(m);
                }
            }
            "auto_vents" => {
                self.x.garden.gh.auto_vents = true;
                self.x.eco.add(id, 1.0);
            }
            "gh_heater" => {
                self.x.garden.gh.heater = true;
                self.x.eco.add(id, 1.0);
            }
            "shade_paint" => self.x.garden.gh.shade_paint = true,
            "glass_pane" => self.x.garden.gh.broken_panes = self.x.garden.gh.broken_panes.saturating_sub(qty),
            "groceries" => {
                for d in ["coffee", "soda", "iced_tea", "lemonade"] {
                    self.x.eco.add(d, 2.0);
                }
            }
            "gas_washer" | "hot_washer" => {
                self.x.eco.add(id, 1.0);
            }
            _ if id.starts_with("seed:") => {
                let sp: u8 = id[5..].parse().unwrap_or(0);
                match self.x.garden.seeds.iter_mut().find(|s| s.0 == sp) {
                    Some(s) => s.1 += qty * 6,
                    None => self.x.garden.seeds.push((sp, qty * 6)),
                }
            }
            "beer" | "na_beer" | "soda" | "iced_tea" | "lemonade" | "burgers" | "steaks" => self.x.eco.add(id, qty as f32 * if id.contains("beer") || id == "soda" || id.contains("tea") || id == "lemonade" { 6.0 } else { 1.0 }),
            _ => self.x.eco.add(id, qty as f32),
        }
        if let Some(i) = item(id) {
            if i.2 == "Tools" && id != "metal_detector" {
                // a new tool: make sure its machine exists
            }
        }
    }

    pub fn drink(&mut self, k: usize) -> String {
        let Some(&(id, name, alcohol)) = life::DRINKS.get(k) else { return String::new() };
        if id != "water" && !self.x.eco.take(id, 1.0) {
            return format!("No {} left in the fridge", name.trim_start_matches("a ").trim_start_matches("an "));
        }
        if alcohol {
            let next_morning = (self.game_min / 1440.0).floor() * 1440.0 + 1440.0 + 6.0 * 60.0;
            self.x.life.drink_lock_until = next_morning;
        }
        if !alcohol || id == "na_beer" {
            self.x.life.heat = (self.x.life.heat - 0.6).max(0.0);
        }
        format!("You crack open {name}.{}", if alcohol { " Power tools, ladders, the ride-on and the car wait until morning." } else { "" })
    }

    pub fn bench_op(&mut self, m: usize, part: usize, op: usize) -> String {
        let op = match op {
            0 => Op::Clean,
            1 => Op::Replace,
            2 => Op::Sharpen,
            3 => Op::Refill,
            _ => Op::Adjust,
        };
        let day = self.day_i();
        let Some(mc) = self.x.machines.get_mut(m) else { return "No such machine".into() };
        match mc.operate(part, op) {
            Ok(cost) => {
                let name = format!("{} — {}", mc.name, mc.parts[part].name);
                let pump_fixed = mc.id == "washer" && mc.parts[part].name == "Pump" && op == Op::Replace;
                if cost > 0.0 && !self.x.eco.pay(&self.x.rules, day, &format!("Part: {name}"), cost) {
                    return "Can't afford the part".into();
                }
                if pump_fixed {
                    self.env.washer_broken = false;
                }
                format!("Done: {name}")
            }
            Err(e) => e,
        }
    }

    pub fn place_build(&mut self, ahead: Vec2) -> String {
        let Some(id) = self.x.build.clone() else { return String::new() };
        let Some(def) = garden::ITEMS.iter().find(|i| i.0 == id) else { return "Unknown item".into() };
        if let Some(c) = self.turf.cell(ahead.x, ahead.y) {
            if (self.turf.kind[c] & 15) == BUILT {
                return "Can't build there".into();
            }
        } else {
            return "Outside the lot".into();
        }
        let day = self.day_i();
        if !self.x.eco.pay(&self.x.rules, day, def.1, def.2) {
            return format!("Not enough money ({:.0})", def.2);
        }
        let snap = |v: f32| (v * 2.0).round() / 2.0;
        let (x, z) = (snap(ahead.x), snap(ahead.y));
        self.x.garden.placed.push(Placed { id: id.clone(), x, z, rot: self.x.build_rot, on: true, timer: (6, 30), weather: 0.0, water: 0.0 });
        if id == "bed" {
            let (w, d) = (def.4 .0 * 0.5, def.4 .1 * 0.5);
            self.x.garden.beds.push(garden::Bed { name: format!("Raised bed {}", self.x.garden.beds.len() - 7), x0: x - w, z0: z - d, x1: x + w, z1: z + d, moist: 0.6, n: 0.6, om: 0.6, ph: 6.5, ..Default::default() });
        }
        if matches!(id.as_str(), "apple" | "pear" | "plum") {
            let sp = match id.as_str() { "apple" => 21, "pear" => 22, _ => 23 };
            self.x.garden.trees.push(garden::Tree { name: format!("Young {}", id), x, z, sp, limbs: vec![0.1; 3], pruned_year: -1, ..Default::default() });
        }
        if id == "pathlight" {
            self.x.life.lights.push(life::Light { id: "porch".into(), name: "Path light".into(), x, z, h: 0.5, hours: 0.0, life: 15_000.0, led: true, broken: false, timer_drift: 0.0 });
        }
        // labour costs time (Zen can hire it done instead)
        if self.x.rules.preset != 0 {
            let t = self.game_min + def.3 as f64;
            self.advance_to(t, 10.0);
        }
        self.x.build = None;
        format!("Built: {}", def.1)
    }

    pub fn start_project(&mut self, kind: &str) -> String {
        if !life::PROJECTS.iter().any(|p| p.0 == kind) {
            return "Unknown project".into();
        }
        if self.x.life.projects.iter().any(|p| p.kind == kind) {
            return "Already planned".into();
        }
        let (x, z) = match kind {
            "glasshouse" => (58.0, 27.5),
            "deck" => (40.5, 27.0),
            "pergola" => (42.5, 15.0),
            "pad" => (31.0, 3.2),
            _ => (self.pos.x, self.pos.z),
        };
        if kind == "glasshouse" && !self.x.story.has(4) && !self.x.story.has(17) {
            return "You don't know where the old glasshouse stood yet".into();
        }
        self.x.life.projects.push(life::Project { kind: kind.into(), x, z, ..Default::default() });
        "Project marked out. Materials arrive by delivery; work the stages on site (E).".into()
    }

    fn project_work(&mut self, k: usize, secs: f32) {
        let pr = &self.x.life.projects[k];
        let def = life::PROJECTS.iter().find(|d| d.0 == pr.kind).unwrap();
        let st = def.2[pr.stage];
        if self.game_min < pr.cure_until {
            self.events.push(format!("TOAST:Concrete still curing — {:.0} h to go", (pr.cure_until - self.game_min) / 60.0));
            return;
        }
        if st.1 == "auger" && !self.x.eco.has("auger") {
            self.events.push("TOAST:You need a post-hole auger (Shop)".into());
            return;
        }
        if pr.progress == 0.0 {
            for (m, n) in st.2 {
                if self.x.eco.count(m) < *n {
                    self.events.push(format!("TOAST:Need {} × {} on site", n, item(m).map_or(*m, |i| i.1)));
                    return;
                }
            }
            for (m, n) in st.2 {
                self.x.eco.take(m, *n);
            }
        }
        let pr = &mut self.x.life.projects[k];
        pr.progress += secs;
        if pr.progress >= st.3 {
            pr.progress = 0.0;
            pr.stage += 1;
            if st.4 > 0.0 {
                pr.cure_until = self.game_min + st.4 as f64 * 1440.0;
            }
            let done = pr.stage >= def.2.len();
            let kind = pr.kind.clone();
            self.events.push(format!("TOAST:{} — {}", def.1, if done { "finished!".to_string() } else { format!("next: {}", def.2[pr.stage].0) }));
            if done && kind == "glasshouse" {
                self.x.story.goals[2] = true;
                self.story_trigger(Trigger::Restore(3));
            }
            if done && kind == "deck" {
                self.story_trigger(Trigger::DeckBoard);
            }
        } else {
            self.events.push(format!("TOAST:{}: {:.0}%", st.0, pr.progress / st.3 * 100.0));
        }
    }

    // ---------------- story ----------------
    pub fn story_trigger(&mut self, t: Trigger) {
        if let Some(i) = story::FINDS.iter().position(|f| f.trigger == t) {
            if !self.x.story.has(i) {
                self.x.story.add(i, self.day_i());
                self.announce_find(i);
            }
        }
    }
    fn announce_find(&mut self, i: usize) {
        let f = &story::FINDS[i];
        self.journal.push(format!("{} — {}", f.title, f.text));
        self.events.push(format!("FIND:{}: {}", f.title, f.text));
        if i == 23 {
            // the rose photo comes with cuttings
            self.x.garden.seeds.push((garden::HERITAGE_ROSE as u8, 6));
        }
        if i == 10 || i == 24 {
            self.x.eco.add("metal_detector", 1.0);
        }
    }

    // ---------------- per-frame, step and daily hooks ----------------
    pub fn frame2(&mut self, dt: f32) {
        let player = self.pos.xz();
        let w = self.hour();
        let sun = sun_dir(self.lat, self.game_min);
        let hint = self.x.story.hint_slot;
        let story_spot = (hint != 0).then(|| story::SLOTS.iter().find(|s| s.0 == hint).map(|s| Vec2::new(s.1, s.2))).flatten();
        let storm = w.gust > 55.0 || self.weather.at(self.game_min + 120.0).gust > 65.0;
        let mut seed = hash(self.seed ^ (self.rt * 977.0) as u64);
        let mut rng = || {
            seed = hash(seed);
            (seed >> 40) as f32 / 16_777_216.0
        };
        // a butterfly on fair days: warm (13 °C, or 10 in sunshine), dry, calm and light
        let fair = sun.y > 0.1 && w.rain < 0.05 && w.wind < 25.0 && (w.t >= 13.0 || w.t >= 10.0 && w.cloud < 0.4);
        let dog_at = self.x.life.dog.as_ref().map(|d| Vec2::new(d.x, d.z));
        let fly = self.x.life.fly.tick(dt, fair, dog_at, &mut rng).then(|| self.x.life.fly.p.xz());
        if let Some(d) = self.x.life.dog.as_mut() {
            let fx = d.tick(dt, player, w.t > 27.0, storm, sun.y < -0.05, story_spot, fly, &mut rng);
            if let Some(p) = fx.urine {
                if let Some(i) = soil::cell(p.x, p.y) {
                    if !self.x.garden.placed.iter().any(|it| it.id == "potty" && Vec2::new(it.x, it.z).distance(p) < 12.0) {
                        self.soil.each(p, 0.2, |s, k, f| s.urine[k] = (s.urine[k] + 0.6 * f).min(1.0));
                        self.soil.each(p, 0.4, |s, k, f| s.n[k] = (s.n[k] + 0.15 * f).min(1.4)); // the dark green ring
                        let _ = i;
                    }
                }
            }
            if let Some(p) = fx.dig {
                // he digs on the lawn now (he keeps off the beds): a scuffed, torn-up spot that browns for a while
                let (cx, cz) = ((p.x * 10.0) as i32, (p.y * 10.0) as i32);
                for dz in -2..=2i32 {
                    for dx in -2..=2i32 {
                        if dx * dx + dz * dz > 5 || cx + dx < 0 || cz + dz < 0 || (cx + dx) as usize >= TW || (cz + dz) as usize >= TH {
                            continue;
                        }
                        let k = (cz + dz) as usize * TW + (cx + dx) as usize;
                        if soil::is_lawn(self.turf.kind[k]) {
                            self.turf.health[k] *= 0.6;
                            self.turf.h[k] = self.turf.h[k].min(20.0);
                        }
                    }
                }
                let r = [(cx - 3).max(0) as usize, (cz - 3).max(0) as usize, ((cx + 4).max(0) as usize).min(TW), ((cz + 4).max(0) as usize).min(TH)];
                self.turf.dirty = Some(match self.turf.dirty { Some(d) => [d[0].min(r[0]), d[1].min(r[1]), d[2].max(r[2]), d[3].max(r[3])], None => r });
                d.dirt = (d.dirt + 0.3).min(1.0);
            }
            if fx.bark {
                self.x.sounds.push("bark".into());
            }
        }
        // robot mower: crosses the back lawn by itself in a bounce pattern (no stripes)
        if self.x.robot.0 {
            let (_, mut x, mut z, mut h) = self.x.robot;
            let v = Vec2::from_angle(h) * 0.5 * dt * self.clock;
            let np = Vec2::new(x, z) + v;
            if np.x < 42.0 || np.x > 104.0 || np.y < 16.0 || np.y > 58.0 || self.turf.cell(np.x, np.y).is_some_and(|c| !soil::is_lawn(self.turf.kind[c])) {
                h += 2.0 + rng() * 1.5;
            } else {
                let (ox, oz) = (x, z);
                x = np.x;
                z = np.y;
                let saved = (self.last_mow, self.x.mower, self.x.deck_i, self.pos, self.x.mow_dir, self.yaw);
                self.x.mower = 4;
                self.x.deck_i = 3;
                self.last_mow = Some(Vec2::new(ox, oz));
                self.pos = Vec3::new(x, 0.0, z);
                self.x.mow_dir = h;
                self.yaw = h;
                self.mow(true, dt);
                (self.last_mow, self.x.mower, self.x.deck_i, self.pos, self.x.mow_dir, self.yaw) = saved;
            }
            self.x.robot = (true, x, z, h);
        }
        // heat strain in a heatwave's midday sun
        if w.t > 30.0 && sun.y > 0.6 && self.tool != 0 {
            self.x.life.heat = (self.x.life.heat + dt / 900.0).min(1.0);
        } else {
            self.x.life.heat = (self.x.life.heat - dt / 1800.0).max(0.0);
        }
        // slipping on algae-slick paving when wet (neglect has teeth)
        self.x.slipped = (self.x.slipped - dt).max(0.0);
        if self.wet > 0.5 && self.x.rules.neglect && self.x.slipped <= 0.0 {
            for (si, sur) in [(0usize, &self.surfaces[0]), (1, &self.surfaces[1])] {
                let d = &SURFS[si];
                let (u, v) = (player.x - d.o.x, player.y - d.o.z);
                if u > 0.0 && v > 0.0 && u < d.w && v < d.h {
                    let k = ((v * sur.density) as usize).min(sur.nv - 1) * sur.nu + ((u * sur.density) as usize).min(sur.nu - 1);
                    if sur.g[k][1] > 0.6 && rng() < dt * 0.15 {
                        self.x.slipped = 20.0;
                        self.events.push("TOAST:Whoa — your feet go from under you on the slimy algae. Treat it with biocide and wash it.".into());
                        self.events.push("JOLT".into());
                    }
                }
            }
        }
        // the spoil tarp beside an open hole lies on the grass and keeps it pressed flat
        if let Some(d) = &self.dig {
            if (self.rt * 2.0).fract() < dt * 2.0 {
                let c = Vec2::new(d.x0 + 2.6, d.z0 + 1.0);
                for dz in [-0.45f32, 0.0, 0.45] {
                    self.flatten(c + Vec2::new(0.0, dz), 0.6, 0.0);
                }
            }
        }
        // rinse water left on the driveway or patio freezes below 0 °C: black ice until it's gritted or thaws
        if w.t < 0.0 && self.x.slipped <= 0.0 {
            let salted = self.turf.cell(player.x, player.y).is_some_and(|c| self.env.salt[c] > 0.05);
            for si in [0usize, 1] {
                let (d, sur) = (&SURFS[si], &self.surfaces[si]);
                let (u, v) = (player.x - d.o.x, player.y - d.o.z);
                if u > 0.0 && v > 0.0 && u < d.w && v < d.h && !salted {
                    let (iu, iv) = (((u * sur.density) as usize).min(sur.nu - 1), ((v * sur.density) as usize).min(sur.nv - 1));
                    let wi = (iv / crate::wash::WCELL) * sur.water.w + iu / crate::wash::WCELL;
                    if sur.water.depth.get(wi).is_some_and(|&h| h > 0.05) && rng() < dt * 0.4 {
                        self.x.slipped = 20.0;
                        self.x.coach.flag("black_ice");
                        self.events.push("TOAST:Your feet shoot from under you: the rinse water has frozen into black ice. Grit it (spreader [5] › Grit), or wash when it's above freezing.".into());
                        self.events.push("JOLT".into());
                    }
                }
            }
        }
    }

    /// 10-minute step: soil water and turf growth on soil, greenhouse, cooking, sprinklers, robot schedule.
    pub fn step2(&mut self, dt_min: f32, w: &Hour, snowmelt_mm: f32) {
        // the neighbour's frost warning comes the evening before, while there's still time to drain the washer
        let today = (self.game_min / 1440.0).floor() as i64;
        if today - self.x.coach.frost_mail > 60 && self.weather.warnings(self.game_min, self.dry_days).iter().any(|x| x.starts_with("Frost")) {
            self.x.coach.frost_mail = today;
            self.env.post(today, "Mrs Pritchard, next door", "Frost tonight", "They say frost tonight. Drain that pressure washer of yours (in the garage, E) or the pump will split, and get anything tender into the greenhouse.");
        }
        // sprinklers on timers throw their arc of water
        let tod = self.game_min.rem_euclid(1440.0);
        let mut spr = vec![];
        let mut litres = 0.0;
        for it in self.x.garden.placed.iter().filter(|it| it.id == "sprinkler" && it.on) {
            let start = it.timer.0 as f64 * 60.0;
            if tod >= start && tod < start + it.timer.1 as f64 {
                spr.push((Vec2::new(it.x, it.z), 4.0, 8.0)); // ~8 mm/h over a 4 m radius
                litres += 13.0 * dt_min;
                if tod > 17.0 * 60.0 {
                    self.soil.evening_water = (self.soil.evening_water + 0.05).min(1.0);
                }
            }
        }
        self.x.eco.water_l += litres;
        self.soil.step(dt_min, w, snowmelt_mm, &spr);
        for (c, _, mm) in &spr {
            for (k, b) in self.x.garden.beds.iter().enumerate() {
                if Vec2::new((b.x0 + b.x1) * 0.5, (b.z0 + b.z1) * 0.5).distance(*c) < 4.5 {
                    if self.x.bed_water.len() < self.x.garden.beds.len() {
                        self.x.bed_water.resize(self.x.garden.beds.len(), 0.0);
                    }
                    self.x.bed_water[k] += mm * dt_min / 60.0;
                }
            }
        }
        // rain butts fill
        for it in self.x.garden.placed.iter_mut().filter(|it| it.id == "butt") {
            it.water = (it.water + w.rain * dt_min / 60.0 * 8.0).min(200.0);
        }
        let leaves = &self.env.leaf_age;
        let soil = &self.soil;
        self.turf.grow_soil(dt_min, w, soil, leaves, self.snow, self.dormant_days);
        // lot-wide moisture (watch, curb appeal) as the mean over lawn cells
        let (mut s, mut n) = (0.0, 0);
        for i in (0..self.soil.moist.len()).step_by(37) {
            s += self.soil.moist[i];
            n += 1;
        }
        self.moisture = (s / n.max(1) as f32).min(1.0);
        let clean = (10..14).map(|k| self.clean_cache[k]).sum::<f32>() / 400.0;
        let sun = sun_dir(self.lat, self.game_min);
        for _ in 0..(dt_min / 10.0).ceil() as usize {
            self.x.garden.greenhouse_hour(w.t, w.rh, sun.y.max(0.0), w.cloud, clean);
        }
        self.x.life.cook_tick(dt_min, w.t, w.wind, w.rain);
        if self.x.sitting {
            self.ff = Some((self.game_min + 30.0, 8.0)); // time drifts while you sit
        }
        // robot mower schedule: every other evening if owned and started from the Garden app
        if self.x.eco.has("robot") && self.x.robot_next > 0.0 && self.game_min >= self.x.robot_next {
            self.x.robot = (true, ROBOT_DOCK.x, ROBOT_DOCK.y, 0.0);
            self.x.robot_next = self.game_min + 2.0 * 1440.0;
        }
        if self.x.robot.0 && tod > 23.5 * 60.0 {
            self.x.robot = (false, ROBOT_DOCK.x, ROBOT_DOCK.y, 0.0);
        }
        // hourly: lights
        if (tod / 60.0).fract() < dt_min as f64 / 60.0 + 1e-6 {
            let night = sun.y < -0.05;
            let storm = w.gust > 80.0;
            let mut seed = hash(self.seed ^ self.game_min as u64);
            let mut rng = || {
                seed = hash(seed);
                (seed >> 40) as f32 / 16_777_216.0
            };
            for e in self.x.life.lights_hour(night, storm, &mut rng) {
                self.log.push(e.clone());
                self.events.push(format!("TOAST:{e}"));
            }
            if w.rh > 0.85 && w.t > 15.0 {
                self.x.humid_days += 1.0 / 24.0;
            } else {
                self.x.humid_days = (self.x.humid_days - 0.5 / 24.0).max(0.0);
            }
            // the frost and parch story beats
            let doy = day_of_year(self.day_i());
            if self.dry_days > 14.0 && w.t > 20.0 && !self.x.story.has(17) {
                self.story_trigger(Trigger::Parch);
            }
            if self.env.frost > 0.6 && sun.y > 0.05 && sun.y < 0.25 && !self.x.story.has(18) && (doy < 70.0 || doy > 320.0) {
                self.story_trigger(Trigger::Frost);
            }
        }
    }

    /// Daily: soil ecology, garden growth, money, deliveries, the dog, story goals, the neighbourhood.
    pub fn daily2(&mut self) {
        let day = self.day_i();
        let (y, mo, md) = civil(day);
        let doy = day_of_year(day);
        let south = self.lat < 0.0;
        let hrs = self.weather.day_hours(day - 1).unwrap_or_default();
        let (tmin, tmax) = hrs.iter().fold((99.0f32, -99.0f32), |a, h| (a.0.min(h.t), a.1.max(h.t)));
        let (tmin, tmax) = if hrs.is_empty() { (8.0, 16.0) } else { (tmin, tmax) };
        let rain: f32 = hrs.iter().map(|h| if h.t > 0.5 { h.rain } else { 0.0 }).sum();
        let et0: f32 = hrs.iter().map(|h| h.et0).sum::<f32>().max(0.5);
        let rh = hrs.iter().map(|h| h.rh).sum::<f32>() / hrs.len().max(1) as f32;
        let cloud = hrs.iter().map(|h| h.cloud).sum::<f32>() / hrs.len().max(1) as f32;
        let hail = hrs.iter().any(|h| h.hail());
        // turf/soil
        let turf_h = &self.turf.h;
        let turf_hp = &self.turf.health;
        let probe = |si: usize| {
            let (x, z) = (si % soil::SW, si / soil::SW);
            let t = (z * 5 / 2).min(TH - 1) * TW + (x * 5 / 2).min(TW - 1);
            (turf_hp[t], turf_h[t])
        };
        self.soil.daily(self.seed, day, doy, south, (tmin + tmax) * 0.5, self.x.humid_days, &probe);
        // weeds show on the turf (kind bits 4-5)
        for t in (0..TW * TH).step_by(1) {
            if !soil::is_lawn(self.turf.kind[t]) {
                continue;
            }
            let si = soil::of_turf(t);
            let wd = self.soil.weed_d[si];
            let show = wd > 0.05 && ((hash(t as u64 * 2_654_435_761) >> 40) as f32 / 16_777_216.0) < wd * 0.6;
            self.turf.kind[t] = (self.turf.kind[t] & !48) | if show { (self.soil.weed[si].min(3)) << 4 } else { 0 };
            // grass seed germinates into a new sward
            if self.soil.sown[si] >= 10.0 && self.turf.h[t] < 10.0 {
                self.turf.h[t] = 18.0;
                self.turf.health[t] = 0.6;
            }
        }
        for s in self.soil.sown.iter_mut() {
            if *s >= 10.0 {
                *s = 0.0;
            }
        }
        self.turf.dirty = Some([0, 0, TW, TH]);
        // garden
        let daylen = 12.0 + 4.0 * ((doy - 80.0) / 365.0 * std::f32::consts::TAU).sin() * (self.lat.abs() / 50.0).min(1.3) * if south { -1.0 } else { 1.0 };
        let gday = garden::Day { tmin, tmax, rain, et0, rh, sun: 1.0 - 0.7 * cloud, daylen, doy, year: y, hail };
        let gh_clean = (10..14).map(|k| self.clean_cache[k]).sum::<f32>() / 400.0;
        let soil = &self.soil;
        let bed_sun = |b: &garden::Bed| -> f32 {
            if b.inside {
                0.5 + 0.5 * gh_clean
            } else {
                1.0 - soil::cell((b.x0 + b.x1) * 0.5, (b.z0 + b.z1) * 0.5).map_or(0.0, |i| soil.shade[i]) * 0.7
            }
        };
        let mut seed = hash(self.seed ^ day as u64 ^ 0xA11);
        let mut rng = || {
            seed = hash(seed);
            (seed >> 40) as f32 / 16_777_216.0
        };
        let watered = std::mem::take(&mut self.x.bed_water);
        let ev = self.x.garden.daily(&gday, &mut rng, &bed_sun, &watered);
        for e in ev {
            self.log.push(e);
        }
        // the rose bed restoration
        if !self.x.story.goals[1] {
            let roses = self.x.garden.plants.iter().filter(|p| p.sp as usize == garden::HERITAGE_ROSE && p.bed == 7 && p.stage >= 5).count();
            if roses >= 5 {
                self.x.story.goals[1] = true;
                self.story_trigger(Trigger::Restore(2));
            }
        }
        if self.x.story.goals.iter().all(|&g| g) && !self.x.story.ended {
            self.x.story.ended = true;
            self.story_trigger(Trigger::Ending);
        }
        if let Some(slot) = self.x.story.pity(day) {
            let _ = slot; // the dog paws there (frame2) and the patch above it dries first
        }
        // economy
        let weekday = ((day + 3).rem_euclid(7)) as u32; // 0 Monday
        for e in self.x.eco.daily(&self.x.rules, day, weekday, md, self.seed) {
            self.events.push(format!("TOAST:{e}"));
            self.log.push(e);
        }
        for o in self.x.eco.deliveries(day) {
            self.x.boxes.push((o.id, o.qty, o.used));
        }
        if !self.x.boxes.is_empty() {
            self.env.post(day, "Courier", "Delivered", &format!("{} parcel(s) left on your driveway.", self.x.boxes.len()));
        }
        // machines: fuel goes stale
        for m in self.x.machines.iter_mut() {
            m.age_day();
        }
        // lab results arrive
        let due: Vec<_> = self.soil.lab.iter().filter(|l| l.due_day <= day).cloned().collect();
        self.soil.lab.retain(|l| l.due_day > day);
        for l in due {
            let i = l.cell as usize;
            let s = &self.soil;
            let c = soil::centre(i);
            let causes: Vec<_> = s.diagnose(i, 0.0).iter().map(|c| soil::CAUSE_NAMES[c.0 as usize]).collect();
            let body = format!(
                "Sample from ({:.0}, {:.0}): N {:.0} ppm, P {:.0} ppm, K {:.0} ppm, pH {:.1}, organic matter {:.1}%. Moisture {:.0}%. Compaction {:.0}%. {}",
                c.x, c.y, s.n[i] * 40.0, s.p[i] * 30.0, s.k[i] * 200.0, s.ph[i], s.om[i] * 8.0, s.moist[i] * 100.0, s.comp[i] * 100.0,
                if causes.is_empty() { "No problems found.".to_string() } else { format!("Likely issues: {}.", causes.join(", ")) }
            );
            self.env.post(day, "County Soil Lab", "Your soil test results", &body);
        }
        // the dog: walks and needs
        if let Some(d) = self.x.life.dog.as_mut() {
            if d.hunger > 0.8 {
                self.log.push(format!("{} is hungry: fill the bowls by the back door", d.name));
            }
            d.hair_in_car = (d.hair_in_car + 0.02).min(1.0);
        }
        self.x.life.season_wood(1.0);
        // the rival's lawn follows the same weather; Yard of the Month on the 1st
        let r = &mut self.x.eco.rival;
        r.score = (r.score + if self.dry_days > 10.0 { -0.4 } else { 0.15 } + if weekday == 5 { 0.6 } else { 0.0 }).clamp(55.0, 96.0);
        let (mine, _) = self.curb_appeal();
        self.x.appeal_hist.push(mine);
        if self.x.appeal_hist.len() > 60 {
            self.x.appeal_hist.remove(0);
        }
        if md == 1 && self.x.rules.appeal {
            let r = &mut self.x.eco.rival;
            let avg = self.x.appeal_hist.iter().rev().take(30).sum::<f32>() / self.x.appeal_hist.len().clamp(1, 30) as f32;
            if avg > r.score {
                r.wins += 1;
                r.sign = true;
                r.relation = (r.relation + 0.15).min(1.0);
                self.env.post(day, "Village Garden Committee", "Yard of the Month!", &format!("Your garden ({avg:.0}) is this month's Yard of the Month. Dave next door ({:.0}) came round to ask how you did your edges.", r.score));
                self.x.eco.earn(day, "Best Kept Garden prize", 50.0);
            } else {
                r.sign = false;
                self.env.post(day, "Village Garden Committee", "Yard of the Month", &format!("This month's winner: Dave Morris across the hedge ({:.0}). Your average was {avg:.0}. 'Nice stripes,' he says, 'but have you thought about edging?'", r.score));
            }
        }
        // neglect letters and fines (Homeowner: reminders first)
        if self.x.rules.fines && day - self.x.fines_day > 7 {
            let front_h = (0..200).step_by(7).map(|x| self.turf.h[300 * TW + x]).sum::<f32>() / 29.0;
            let snow_path = self.env.snow_at(10.0, 21.7) > 6.0;
            let issue = if front_h > 150.0 { Some("the front lawn is overgrown") } else if snow_path { Some("the path to your door is not cleared of snow") } else if self.dry_days > 21.0 && self.x.water_today > 50.0 { Some("you were seen using a hosepipe during the ban") } else { None };
            if let Some(what) = issue {
                self.x.fines_day = day;
                let e = &mut self.x.eco;
                if e.warnings < 1 || self.x.rules.preset == 0 {
                    e.warnings += 1;
                    self.env.post(day, "Parish Council", "A friendly reminder", &format!("A neighbour mentioned that {what}. We're sure you'll sort it."));
                } else {
                    let fine = if self.x.rules.preset == 2 { 120.0 } else { 60.0 };
                    e.pay(&self.x.rules, day, "Council fine", fine);
                    self.env.post(day, "Parish Council", "Penalty notice", &format!("Despite our reminder, {what}. A fixed penalty of £{fine:.0} has been charged."));
                }
            }
        }
        self.x.water_today = 0.0;
        // a new month bakes the shade map for the sun's new path
        if md == 1 || self.soil.shade.iter().all(|&s| s == 0.0) {
            self.bake_shade();
        }
        let _ = mo;
    }

    /// Shade per soil cell from the house, trees, fences: 12 sun positions across mid-month day, on a 1 m grid.
    pub fn bake_shade(&mut self) {
        let day0 = (self.game_min / 1440.0).floor() * 1440.0;
        let path: Vec<Vec3> = (0..12).map(|k| sun_dir(self.lat, day0 + 6.0 * 60.0 + k as f64 * 60.0)).filter(|d| d.y > 0.05).collect();
        if path.is_empty() {
            return;
        }
        let blocked = |p: Vec3, d: Vec3| {
            let o = p + d * 0.05;
            BOXES.iter().filter(|b| b.mat == 4 || b.mat == 8 || b.solid || b.mat == 7).any(|b| {
                let inv = d.recip();
                let (t1, t2) = ((b.min - o) * inv, (b.max - o) * inv);
                let (tn, tf) = (t1.min(t2).max_element(), t1.max(t2).min_element());
                tn <= tf && tf > 0.0 && (b.mat != 4 || tn < 60.0)
            })
        };
        // coarse 1 m bake, spread to the 25 cm cells
        let (cw, ch) = (135usize, 60usize);
        use rayon::prelude::*;
        let coarse: Vec<f32> = (0..cw * ch).into_par_iter().map(|k| {
            let p = Vec3::new((k % cw) as f32 + 0.5, 0.15, (k / cw) as f32 + 0.5);
            path.iter().filter(|&&d| blocked(p, d)).count() as f32 / path.len() as f32
        }).collect();
        for i in 0..self.soil.shade.len() {
            let c = soil::centre(i);
            self.soil.shade[i] = coarse[(c.y as usize).min(ch - 1) * cw + (c.x as usize).min(cw - 1)];
        }
    }

    /// Hints for the newer interactions (shown when nothing else is prompting).
    /// The first time you walk up to the greenhouse, the shed or the compost bays: what each is for.
    pub fn place_hints(&mut self) {
        const PLACES: [(Vec2, f32, &str); 3] = [
            (Vec2::new(69.0, 8.0), 8.5, "The greenhouse: raise seedlings and tender crops on the benches, safe from frost. Open the vents on warm days (E at the door): heat and damp bring mildew. On frosty nights run the heater (Phone › Garden)."),
            (Vec2::new(98.0, 4.0), 4.5, "The tool shed: your mowers live here. Swap between them at the door (R). It's still full of the last owner's things; clearing it out (E) turns up a few."),
            (Vec2::new(97.0, 11.0), 3.5, "The compost bays: tip grass clippings (greens) and raked leaves (browns) here and turn the heap (E). About two parts browns to one of greens rots down into compost for the beds."),
        ];
        let p = self.pos.xz();
        for (k, (at, r, text)) in PLACES.iter().enumerate() {
            if self.x.hints & (1 << k) == 0 && p.distance(*at) < *r {
                self.x.hints |= 1 << k;
                self.events.push(format!("TOAST:{text}"));
            }
        }
    }
    pub fn hint2(&self, fwd: Vec3) -> Option<String> {
        let p = self.pos.xz();
        let ahead = p + fwd.xz();
        let near = |q: Vec2, r: f32| p.distance(q) < r;
        if self.dig.as_ref().is_some_and(|d| d.contains(ahead) && d.found.iter().any(|f| !d.removed.contains(&f.0))) {
            return Some("E: lift out what you uncovered".into());
        }
        if near(DROP, 3.0) && !self.x.boxes.is_empty() {
            return Some(format!("E: unpack {} delivery box(es)", self.x.boxes.len()));
        }
        if self.env.tap_frozen && near(TAP3.xz(), 2.5) {
            return Some("The tap's frozen. E: pour a kettle of warm water over it".into());
        }
        if near(PANEL, 2.0) && p.distance(PANEL) < p.distance(BENCH) {
            return Some(format!("E: breaker panel — outdoor circuit is {}", if self.x.breaker_off { "OFF" } else { "ON" }));
        }
        if near(BENCH, 2.5) {
            return Some("E: workbench (repairs and maintenance)".into());
        }
        if near(FRIDGE, 2.2) {
            return Some("E: fridge".into());
        }
        if near(BOWLS, 2.0) && self.x.life.dog.is_some() {
            return Some("E: fill the dog's bowls".into());
        }
        if near(RUTH, 3.5) {
            return Some("E: talk to Ruth over the fence".into());
        }
        if near(STAND, 2.5) && !self.x.garden.produce.is_empty() {
            return Some("E: sell produce at the roadside stand".into());
        }
        if near(SHED_DOOR, 2.5) && !self.x.story.has(20) {
            return Some("E: clear out the shed".into());
        }
        if near(POTTING, 1.8) && !self.x.story.has(21) {
            return Some("E: look through the potting bench".into());
        }
        if near(GH_DOOR, 2.5) {
            return Some(format!("E: greenhouse vents ({:.0}°C inside, {})", self.x.garden.gh.t, if self.x.garden.gh.vents { "open" } else { "closed" }));
        }
        if near(WOODPILE, 3.0) && self.x.life.woodpile.rounds > 0 {
            return Some("E: split and stack the rounds".into());
        }
        if near(COMPOST, 3.0) && self.env.held.is_none() {
            let c = &self.x.garden.compost;
            return Some(if self.x.bag_fill > 0.0 || self.env.leaf_bag > 0.0 { "E: empty the bag onto the heap".into() } else { format!("E: turn the compost ({:.0} kg greens, {:.0} kg browns, {:.0} kg ready)", c.greens, c.browns, c.done) });
        }
        if near(PORCH, 2.0) {
            return Some(if self.x.sitting { "E: get up".into() } else { "E: sit on the porch".into() });
        }
        if let Some(i) = self.x.garden.plant_near(ahead, 0.6) {
            let pl = &self.x.garden.plants[i];
            let s = &SPECIES[pl.sp as usize];
            return Some(format!("{} — {}{}", s.name, garden::STAGES[pl.stage as usize], if pl.ripe >= 0.95 && s.harvest.1 > 0.0 { " · E: harvest" } else { "" }));
        }
        if self.x.build.is_some() {
            return Some("Build mode: use (LMB) to place, wheel to rotate, Esc to cancel".into());
        }
        if self.tool == 0 {
            if let Some(i) = soil::cell(ahead.x, ahead.y).filter(|&i| self.soil.weed[i] != 0 && self.soil.weed_d[i] > 0.15) {
                return Some(format!("{} in the lawn · E: pull it out by hand", soil::WEEDS[self.soil.weed[i] as usize]));
            }
        }
        None
    }

    /// The tool line for the HUD.
    pub fn tool_status(&self) -> String {
        match self.tool {
            T_MOWER => {
                let m = self.mower_def();
                format!("{} · deck {:.0} mm (notch {}/{}) · {}{}", m.name, self.deck_h(), self.x.deck_i + 1, DECK.len(), if m.power == 1 { format!("battery {:.0}%", self.battery * 100.0) } else if m.power == 2 { format!("fuel {:.0}%", self.fuel * 100.0) } else { "no engine".into() }, if self.x.bag { format!(" · bag {:.0}%", self.x.bag_fill * 100.0) } else { " · mulching".into() })
            }
            T_SALT => format!("Spreader · {} ({} left)", soil::SPREAD[self.x.spread_mode as usize], self.x.eco.count(soil::SPREAD_IDS[self.x.spread_mode as usize % soil::SPREAD_IDS.len()])),
            T_KIT => format!("Soil kit · {}", soil::KIT[self.x.kit_mode as usize]),
            T_AERATE => format!("Lawn care · {}", soil::AERATE[self.x.aerate_mode as usize]),
            T_HOSE => format!("Hose · {}", ["jet", "shower", "mist"][self.x.hose_mode as usize % 3]),
            T_TRIM => format!("String trimmer · {}", if self.x.saw_mode % 2 == 0 { "trimming" } else { "edging" }),
            T_SEEDS => self.x.garden.seeds.get(self.x.plant_sel % self.x.garden.seeds.len().max(1)).map_or("Seeds · none".into(), |s| format!("Planting · {} ({} left)", SPECIES[s.0 as usize].name, s.1)),
            T_HEDGE => format!("{} · cut height {:.1} m (look level to cut the side)", if self.x.eco.has("hedge") { "Hedge trimmer" } else { "Hand shears" }, self.x.hedge_h),
            T_SAW => format!("{} · {} cut", if self.x.eco.has("chainsaw") { "Chainsaw" } else { "Pruning saw" }, ["flush", "collar", "long-stub"][self.x.saw_mode as usize % 3]),
            T_SPADE => format!("Spade{}", self.dig.as_ref().map_or(String::new(), |d| format!(" · {} · {:.0} L on the tarp", if d.backfill { "backfilling (wheel: dig)" } else { "digging (wheel: backfill)" }, d.spoil * 1000.0))),
            T_BLOW => "Leaf blower".into(),
            T_RAKE => format!("Rake · leaf bag {:.0}%{}", self.env.leaf_bag * 100.0, if self.env.leaf_bag >= 1.0 { " (full: E at the compost bays)" } else { "" }),
            T_SHOVEL => if self.x.shovel_load > 0.001 { format!("Snow shovel · {:.0} kg on the blade{} · let go to throw it where you look", self.shovel_kg(), if self.x.shovel_load >= 0.044 { " (full)" } else { "" }) } else { format!("Snow shovel · push forward to scoop{}", if self.snow_density() > 250.0 { " · wet, heavy snow" } else { "" }) },
            _ => String::new(),
        }
    }

    /// Spreader modes beyond grit: fertiliser, seed, lime, sulfur, nematodes — in a real broadcast pattern.
    pub fn spread2(&mut self, c: Vec2, dt: f32) -> bool {
        let mode = self.x.spread_mode;
        if mode == 0 {
            return false; // grit handled by the original code
        }
        let id = soil::SPREAD_IDS[mode as usize % soil::SPREAD_IDS.len()];
        if !self.x.eco.take(id, 0.02 * dt) {
            self.prompt = format!("Spreader empty — buy {}", item(id).map_or(id, |i| i.1));
            return true;
        }
        // a broadcast spreader throws a triangular band: overlapping passes double up (burn), gaps stay pale
        self.soil.each(c, 1.3, |s, i, f| match mode {
            1 => s.n[i] = (s.n[i] + 0.35 * f * dt).min(1.8),
            2 => {
                if s.sown[i] <= 0.0 {
                    s.sown[i] = 0.01;
                }
            }
            3 => s.ph_due[i] = (s.ph_due[i] + 0.6 * f * dt).min(1.5),
            4 => s.ph_due[i] = (s.ph_due[i] - 0.6 * f * dt).max(-1.5),
            6 => s.fungus[i] = (s.fungus[i] - 0.8 * f * dt).max(0.0),
            7 => {
                // selective: kills broadleaf weeds (dandelion, clover) in the lawn, not the grass; moss needs scarifying
                if matches!(s.weed[i], 1 | 2) {
                    s.weed_d[i] = (s.weed_d[i] - 0.8 * f * dt).max(0.0);
                    if s.weed_d[i] < 0.05 {
                        s.weed[i] = 0;
                    }
                }
            }
            _ => s.grubs[i] = (s.grubs[i] - 0.8 * f * dt).max(0.0),
        });
        self.sound("spreader");
        true
    }
}

impl Turf {
    /// Growth on the soil model: growth = G_max · f(T) · f(water) · f(N) · f(light) · health; health drifts toward
    /// what the soil allows (patch causes pull it down).
    pub fn grow_soil(&mut self, dt: f32, w: &Hour, soil: &Soil, leaf_age: &[u16], snow: f32, dormant_days: f32) {
        let ft = if w.t < 5.0 || w.t > 32.0 { 0.0 } else if w.t < 16.0 { (w.t - 5.0) / 11.0 } else if w.t <= 24.0 { 1.0 } else { (32.0 - w.t) / 8.0 };
        let g = if snow > 1.0 { 0.0 } else { 7.0 * ft * dt / 1440.0 };
        let die = if dormant_days > 28.0 { 0.05 * dt / 1440.0 } else { 0.0 };
        let rate = (dt / 1440.0 * 0.6).min(1.0);
        use rayon::prelude::*;
        // the soil's part once per 25 cm cell (about six grass cells share one), the leaf litter per grass cell
        let base: Vec<(f32, f32)> = (0..soil::SW * soil::SH).into_par_iter().with_min_len(4096).map(|si| soil.soil_factors(si)).collect();
        (&mut self.h, &mut self.health, &mut self.stripe, &self.kind).into_par_iter().enumerate().with_min_len(4096).for_each(|(i, (h, health, stripe, kind))| {
            let k = kind & 15;
            if k > MEADOW {
                return;
            }
            let (t0, growth) = base[soil::of_turf(i)];
            let target = t0 * soil::leaf_factor(leaf_age.get(i).copied().unwrap_or(0) as f32);
            let hp = *health;
            *h = (*h + g * growth * (0.4 + 0.6 * hp) * if k == MEADOW { 1.3 } else { 1.0 }).min(if k == MEADOW { 700.0 } else { 300.0 });
            *stripe = (*stripe - g / 15.0).max(0.0);
            let weak = (hash(i as u64) >> 54) as f32 / 1024.0;
            *health = (hp + (target - hp) * rate - die * (0.4 + weak)).clamp(0.0, 1.0);
        });
        self.dirty = Some([0, 0, TW, TH]);
    }
}

pub fn new_dog(name: &str) -> Dog {
    Dog::new(name)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn world() -> World {
        let mut w = World::new(NewGame { seed: 9, mode: 1, preset: 0, lat: 51.0, lon: 0.0, city: String::new(), start_min: 29_000_000.0 });
        w.x.rules = Rules::preset(0);
        for id in ["trimmer", "blower", "aerator", "hedge", "chainsaw"] {
            w.x.eco.add(id, 1.0);
            if let Some(m) = Machine::new(id) {
                w.x.machines.push(m);
            }
        }
        w.x.eco.add("fert", 5.0);
        w
    }
    fn run(w: &mut World, tool: u8, frames: usize, inp: Input) {
        w.tool = tool;
        for _ in 0..frames {
            w.update(&inp, 1.0 / 30.0);
        }
    }
    fn use_() -> Input {
        Input { use_: true, ..Default::default() }
    }
    #[test]
    fn every_tool_does_its_job() {
        let mut w = world();
        let at = |w: &mut World, x: f32, z: f32, yaw: f32, pitch: f32| {
            w.pos = Vec3::new(x, 0.0, z);
            (w.yaw, w.pitch) = (yaw, pitch);
        };
        // spreader: fertiliser feeds the soil
        at(&mut w, 60.0, 40.0, 0.0, -0.3);
        w.x.spread_mode = 1;
        let i = soil::cell(61.4, 40.0).unwrap();
        let n0 = w.soil.n[i];
        run(&mut w, T_SALT, 30, use_());
        assert!(w.soil.n[i] > n0 + 0.05, "fertiliser: {} -> {}", n0, w.soil.n[i]);
        // hose: water lands ahead
        at(&mut w, 60.0, 30.0, 0.0, -0.3);
        let m0: f32 = (0..soil::SW * soil::SH).step_by(3).map(|k| w.soil.moist[k]).sum();
        run(&mut w, T_HOSE, 60, use_());
        let m1: f32 = (0..soil::SW * soil::SH).step_by(3).map(|k| w.soil.moist[k]).sum();
        assert!(m1 > m0, "hose waters");
        // trimmer: cuts long grass
        at(&mut w, 115.0, 20.0, 0.0, -0.4); // meadow
        let c = w.turf.cell(116.0, 20.0).unwrap();
        run(&mut w, T_TRIM, 10, use_());
        assert!(w.turf.h[c] <= 40.0, "trimmer cut to {}", w.turf.h[c]);
        // blower: moves leaves
        let k = w.turf.cell(50.8, 20.0).unwrap();
        for d in -20..20i32 {
            w.env.leaves[(k as i32 + d) as usize] = 1.0;
        }
        at(&mut w, 50.0, 20.0, 0.0, 0.0);
        let before: f32 = w.env.leaves.iter().sum();
        let near0 = w.env.leaves[k];
        run(&mut w, T_BLOW, 40, use_());
        assert!(w.env.leaves[k] < near0, "blower moves leaves ({} -> {})", near0, w.env.leaves[k]);
        assert!((w.env.leaves.iter().sum::<f32>() - before).abs() < 1.0, "leaves conserved");
        // soil kit: probe reads the ground
        at(&mut w, 45.0, 26.0, 0.0, -0.8);
        run(&mut w, T_KIT, 3, use_());
        assert!(w.events.iter().any(|e| e.starts_with("TOAST:")), "probe reports");
        // aerator: relieves compaction
        at(&mut w, 70.0, 40.0, 0.0, -0.3);
        let ci = soil::cell(71.0, 40.0).unwrap();
        w.soil.comp[ci] = 0.8;
        run(&mut w, T_AERATE, 30, use_());
        assert!(w.soil.comp[ci] < 0.6);
        // spade: opens a dig site and fills the tarp
        at(&mut w, 70.0, 30.0, 0.0, -0.9);
        run(&mut w, T_SPADE, 60, use_());
        assert!(w.dig.as_ref().is_some_and(|d| d.spoil > 0.0), "digging");
        // hands: pull weeds from a bed (E)
        w.dig = None;
        at(&mut w, 78.7, 9.0, 0.0, 0.0);
        let b = w.x.garden.bed_at(Vec2::new(79.7, 9.0)).expect("bed ahead");
        w.x.garden.beds[b].weeds = 0.5;
        run(&mut w, 0, 1, Input { interact: true, ..Default::default() });
        assert!(w.x.garden.beds[b].weeds < 0.5, "hands weed");
        // the greenhouse is walk-in: straight through the door gap at the west end, then along the path
        at(&mut w, 60.0, 8.0, 0.0, 0.0);
        run(&mut w, 0, 150, Input { fwd: 1.0, ..Default::default() });
        assert!(w.pos.x > 64.0 && (w.pos.z - 8.0).abs() < 1.0, "into the greenhouse: {:?}", w.pos);
        at(&mut w, 60.0, 5.0, 0.0, 0.0); // but not through its glass
        run(&mut w, 0, 150, Input { fwd: 1.0, ..Default::default() });
        assert!(w.pos.x < 62.0, "walked through the glass: {:?}", w.pos);
        // the raised beds are solid: walking at one stops at its frame
        at(&mut w, 77.5, 9.0, 0.0, 0.0);
        run(&mut w, 0, 90, Input { fwd: 1.0, ..Default::default() });
        assert!(w.pos.x > 78.2 && w.pos.x < 78.75, "walked into the bed: x = {}", w.pos.x);
        // seeds: plant in a cleared vegetable bed, reaching in from the path (the raised beds are solid)
        w.x.garden.plants.retain(|p| p.bed != 0);
        at(&mut w, 78.55, 9.0, 0.0, -1.0);
        let p0 = w.x.garden.plants.len();
        run(&mut w, T_SEEDS, 4, use_());
        assert!(w.x.garden.plants.len() > p0, "planted");
        // hedge trimmer: clips the soft growth
        at(&mut w, 30.0, 58.0, std::f32::consts::FRAC_PI_2, 0.0);
        let g0: f32 = w.x.garden.hedges[0].grow.iter().sum();
        run(&mut w, T_HEDGE, 10, use_());
        assert!(w.x.garden.hedges[0].grow.iter().sum::<f32>() < g0, "hedge trimmed");
        // saw: cut storm debris into rounds
        w.env.debris.push(crate::env::Debris { p: [40.6, 0.0, 40.0], yaw: 0.0, len: 1.2, kind: 1, seed: 1 });
        at(&mut w, 40.0, 40.0, 0.0, 0.0);
        run(&mut w, T_SAW, 3, use_());
        assert!(w.x.life.woodpile.rounds > 0, "debris sawn into rounds");
        // shovel and rake (snow and leaves)
        for c in w.env.snow.iter_mut() {
            *c = 8.0;
        }
        at(&mut w, 10.0, 8.0, 0.0, 0.0);
        let s0: f32 = w.env.snow_at(10.7, 8.0);
        run(&mut w, T_SHOVEL, 30, Input { use_: true, fwd: 1.0, ..Default::default() });
        assert!(w.env.snow_at(11.0, 8.0) < s0, "shovel clears");
        // rake: walk through leaves, the bag fills
        w.env.leaves.iter_mut().for_each(|l| *l = 1.0);
        w.env.leaf_bag = 0.0;
        at(&mut w, 60.0, 35.0, 0.0, 0.0);
        run(&mut w, T_RAKE, 60, Input { use_: true, fwd: 1.0, ..Default::default() });
        assert!(w.env.leaf_bag > 0.0, "rake bags leaves");
        // pressure washer: spraying the driveway through the real input path lifts grime
        w.env.snow.iter_mut().for_each(|c| *c = 0.0);
        at(&mut w, 10.0, 10.5, 0.0, -0.8); // open driveway: the jet lands where you look, so don't look at the car
        let grime = |w: &World| w.surfaces[0].g.iter().map(|g| g[0]).sum::<f32>();
        let g0 = grime(&w);
        run(&mut w, T_WASHER, 60, use_());
        assert!(grime(&w) < g0, "washer cleans the driveway");
    }
}
