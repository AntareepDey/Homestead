//! The lawn's soil: a 25 cm grid under the 10 cm turf grid (doc: Mowing and lawn care, Yellow patches and digging).
//! Moisture, N-P-K, pH, organic matter, compaction, thatch, weeds and a seed bank, grubs, fungus, contaminants,
//! shade, and one physical cause per patch. Diagnosis tools read it; the spade's dig site changes it.
use crate::sim::{fbm, hash, Hour, LAWN, MEADOW, TH, TW};
use glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};

pub const SW: usize = 540; // 25 cm cells over 135 m
pub const SH: usize = 240; // over 60 m
pub const SCELL: f32 = 0.25;

// patch causes stored in the grid (the dynamic ones — grubs, fungus, compaction, nutrients, shade, leaves — are read from their own channels)
pub const C_NONE: u8 = 0;
pub const C_RUBBLE: u8 = 1;
pub const C_SLAB: u8 = 2;
pub const C_URINE: u8 = 3;
pub const C_CONTAM: u8 = 7; // fuel, oil or salt
pub const C_PIPE: u8 = 9;
pub const C_OBJECT: u8 = 11; // buried story object (slot id in `slot`)
pub const CAUSE_NAMES: [&str; 13] = [
    "", "Buried rock or builder's rubble", "Old path or slab", "Dog urine", "Grubs", "Fungal disease", "Compaction", "Fuel, oil or salt", "Nutrient deficiency or wrong pH",
    "Leaking irrigation pipe", "Tree roots and shade", "Buried object", "Leaf litter left too long",
];
pub const WEEDS: [&str; 5] = ["", "Dandelion", "Clover", "Crabgrass", "Moss"];

/// The leaking pipe runs from the house's back wall to the greenhouse; the leak is one cell on it.
pub const PIPE_A: Vec2 = Vec2::new(44.0, 30.0); // by the old rose bed, clear of the patio and deck
pub const PIPE_B: Vec2 = Vec2::new(62.0, 12.0);
pub const PIPE_DEPTH: u8 = 30;

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct Soil {
    pub moist: Vec<f32>, // 0-1 of field capacity
    pub n: Vec<f32>,     // 0-1 (0.5 = adequate); above ~1.25 burns
    pub p: Vec<f32>,
    pub k: Vec<f32>,
    pub ph: Vec<f32>,
    pub om: Vec<f32>,     // organic matter 0-1
    pub comp: Vec<f32>,   // compaction 0-1
    pub thatch: Vec<f32>, // 0-1
    pub cause: Vec<u8>,
    pub depth: Vec<u8>,  // cm to the top of a buried cause
    pub slot: Vec<u8>,   // story slot of a buried object (0 none)
    pub urine: Vec<f32>, // fresh urine spot strength
    pub weed: Vec<u8>,   // species
    pub weed_d: Vec<f32>,
    pub seeds: Vec<f32>, // weed seed bank
    pub grubs: Vec<f32>,
    pub fungus: Vec<f32>,
    pub contam: Vec<f32>,
    pub shade: Vec<f32>,  // fraction of the day's sun blocked (baked from the house, trees, fences)
    pub sown: Vec<f32>,   // >0: grass seed sown, days of germination progress
    pub ph_due: Vec<f32>, // lime (+) or sulfur (−) still working in
    pub edge: Vec<f32>,   // edging crispness of lawn-border cells 0-1
    pub evening_water: f32,
    pub lab: Vec<LabSample>,
}
#[derive(Serialize, Deserialize, Clone, Default)]
pub struct LabSample {
    pub cell: u32,
    pub due_day: i64,
}

pub fn cell(x: f32, z: f32) -> Option<usize> {
    (x >= 0.0 && z >= 0.0 && x < 135.0 && z < 60.0).then(|| (z / SCELL) as usize * SW + (x / SCELL) as usize)
}
pub fn centre(i: usize) -> Vec2 {
    Vec2::new(((i % SW) as f32 + 0.5) * SCELL, ((i / SW) as f32 + 0.5) * SCELL)
}
fn seg_dist(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0);
    p.distance(a + ab * t)
}

impl Soil {
    /// Soil history from the save seed: builder's rubble by the house, the buried 1920s path and glasshouse footings,
    /// a former pet area, a fairy ring, a leaking pipe, grubs, an acid patch under the oak, a hungry front lawn,
    /// and the story slots.
    pub fn new(seed: u64, kind: impl Fn(f32, f32) -> u8, story_slots: &[(u8, f32, f32, u8)]) -> Self {
        let n = SW * SH;
        let mut s = Soil {
            moist: vec![0.55; n], n: vec![0.5; n], p: vec![0.5; n], k: vec![0.5; n], ph: vec![6.5; n], om: vec![0.35; n], comp: vec![0.2; n],
            thatch: vec![0.25; n], cause: vec![0; n], depth: vec![0; n], slot: vec![0; n], urine: vec![0.0; n], weed: vec![0; n], weed_d: vec![0.0; n],
            seeds: vec![0.0; n], grubs: vec![0.0; n], fungus: vec![0.0; n], contam: vec![0.0; n], shade: vec![0.0; n], sown: vec![0.0; n],
            ph_due: vec![0.0; n], edge: vec![0.3; n], evening_water: 0.0, lab: vec![],
        };
        let leak = PIPE_A.lerp(PIPE_B, 0.35 + 0.3 * (hash(seed + 5) % 100) as f32 / 100.0);
        let grub_c = Vec2::new(86.0 + (hash(seed + 6) % 10) as f32, 28.0 + (hash(seed + 7) % 8) as f32);
        for i in 0..n {
            let c = centre(i);
            let (x, z) = (c.x, c.y);
            let f = |o: u64, sc: f32| fbm(seed + o, x * sc, z * sc);
            s.n[i] = 0.35 + 0.35 * f(11, 0.05);
            s.p[i] = 0.4 + 0.3 * f(12, 0.04);
            s.k[i] = 0.4 + 0.3 * f(13, 0.04);
            s.ph[i] = 6.1 + 1.0 * f(14, 0.03);
            s.om[i] = 0.25 + 0.3 * f(15, 0.05);
            s.comp[i] = 0.12 + 0.2 * f(16, 0.08);
            s.seeds[i] = (f(17, 0.1) - 0.45).max(0.0) * 2.0;
            if x < 20.0 && z > 23.0 {
                s.n[i] *= 0.45; // the front lawn by the road has been starved for years
                s.k[i] *= 0.6;
            }
            if c.distance(Vec2::new(63.0, 46.0)) < 6.0 {
                s.ph[i] = 5.2 + 0.4 * f(18, 0.2); // oak leaves acidified the soil
            }
            // builder's rubble near the house walls and garage
            let near_house = (x > 24.5 && x < 33.0 && z > 24.5 && z < 27.0) || (x > 17.0 && x < 19.9 && z > 12.2 && z < 17.5) || (x > 46.0 && x < 52.0 && z > 12.0 && z < 17.0);
            if near_house && f(19, 0.9) > 0.58 {
                s.cause[i] = C_RUBBLE;
                s.depth[i] = 5 + (hash(seed + i as u64) % 11) as u8;
            }
            // the 1920s path and glasshouse footings (the same history the turf's buried flag shows)
            if crate::env::buried_at(x, z) != 0 && s.cause[i] == C_NONE {
                s.cause[i] = C_SLAB;
                s.depth[i] = 8 + (hash(seed + i as u64 + 1) % 5) as u8;
            }
            // a former pet area: salty, compacted
            if c.distance(Vec2::new(71.0, 41.0)) < 2.2 {
                s.contam[i] = 0.35 + 0.3 * f(20, 1.0);
                s.comp[i] = 0.6;
            }
            // fairy ring: a fungal ring 3 m across, with lush grass just inside
            let dr = (c.distance(Vec2::new(84.0, 46.0)) - 3.0).abs();
            if dr < 0.35 {
                s.fungus[i] = 0.7;
            }
            if c.distance(grub_c) < 3.5 {
                s.grubs[i] = 0.3 * (1.0 - c.distance(grub_c) / 3.5);
            }
            if seg_dist(c, PIPE_A, PIPE_B) < 0.15 && c.distance(leak) < 0.2 {
                s.cause[i] = C_PIPE;
                s.depth[i] = PIPE_DEPTH;
            }
            if kind(x, z) > MEADOW {
                s.edge[i] = 1.0;
            }
        }
        for &(slot, x, z, depth) in story_slots {
            for dz in -1..=1i32 {
                for dx in -1..=1i32 {
                    if let Some(k) = cell(x + dx as f32 * SCELL, z + dz as f32 * SCELL) {
                        s.cause[k] = C_OBJECT;
                        s.slot[k] = slot;
                        s.depth[k] = depth;
                    }
                }
            }
        }
        s
    }

    /// Water-holding capacity relative to deep loam: shallow soil over rubble and slabs dries first (parch marks).
    pub fn capacity(&self, i: usize) -> f32 {
        let base = 0.75 + 0.5 * self.om[i];
        base * match self.cause[i] {
            C_RUBBLE => 0.45,
            C_SLAB => 0.4,
            C_OBJECT => 0.6,
            _ => 1.0,
        }
    }

    /// One 10-minute (or longer) step: water balance, drainage, leaks, pH drift, germination.
    pub fn step(&mut self, dt_min: f32, w: &Hour, snowmelt_mm: f32, sprinklers: &[(Vec2, f32, f32)]) {
        use rayon::prelude::*;
        let h = dt_min / 60.0;
        let rain = if w.snowing() { 0.0 } else { w.rain } * h + snowmelt_mm;
        let et = w.et0 * h;
        let soil_t = w.soil_t;
        // per-cell arrays processed in parallel (the turf step runs at the same cadence)
        let (cause, comp, shade, om) = (&self.cause, &self.comp, &self.shade, &self.om);
        self.moist.par_iter_mut().enumerate().with_min_len(2048).for_each(|(i, m)| {
            let cap = (25.0 * (0.75 + 0.5 * om[i]) * match cause[i] {
                C_RUBBLE => 0.45,
                C_SLAB => 0.4,
                C_OBJECT => 0.6,
                _ => 1.0,
            })
            .max(4.0); // mm of plant-available water in the root zone
            let mut mm = *m * cap + rain - et * (1.0 - 0.55 * shade[i]) * (0.4 + 0.6 * *m);
            if cause[i] == C_PIPE {
                mm += 3.0 * h; // the leak never stops
            }
            // drainage above field capacity: slow through compacted soil, so it stays soggy
            if mm > cap {
                mm = cap + (mm - cap) * (1.0 - (0.5 * (1.0 - comp[i])).min(0.9) * h.min(1.0));
            }
            *m = (mm / cap).clamp(0.0, 1.4);
        });
        for &(c, r, mm) in sprinklers {
            self.water(c, r, mm * h);
        }
        // the leak soaks its neighbours too
        for i in 0..self.cause.len() {
            if self.cause[i] == C_PIPE {
                let (x, z) = ((i % SW) as i32, (i / SW) as i32);
                for dz in -3..=3i32 {
                    for dx in -3..=3i32 {
                        let (xx, zz) = (x + dx, z + dz);
                        if xx >= 0 && zz >= 0 && (xx as usize) < SW && (zz as usize) < SH {
                            let k = zz as usize * SW + xx as usize;
                            self.moist[k] = (self.moist[k] + 0.04 * h / (1.0 + (dx * dx + dz * dz) as f32 * 0.3)).min(1.3);
                        }
                    }
                }
            }
        }
        let days = dt_min / 1440.0;
        for i in 0..self.ph.len() {
            if self.ph_due[i] != 0.0 {
                let d = self.ph_due[i] * (days / 21.0).min(1.0); // lime and sulfur work in over weeks
                self.ph[i] = (self.ph[i] + d).clamp(4.0, 8.5);
                self.ph_due[i] -= d;
            }
            if self.sown[i] > 0.0 && soil_t > 6.0 && self.moist[i] > 0.3 {
                self.sown[i] += days * ((soil_t - 6.0) / 8.0).min(1.5) * (self.moist[i] / 0.6).min(1.0);
            }
            if self.urine[i] > 0.0 {
                self.urine[i] = (self.urine[i] - days * 0.08 - rain * 0.004).max(0.0);
            }
        }
        self.evening_water = (self.evening_water - days * 0.3).max(0.0);
    }

    /// Daily ecology: weeds spread by their own rules, grubs follow the season, fungus follows humid weeks.
    pub fn daily(&mut self, seed: u64, day: i64, doy: f32, south: bool, w_mean_t: f32, humid_days: f32, turf_ok: &dyn Fn(usize) -> (f32, f32)) {
        let season = if south { (doy + 182.0) % 365.0 } else { doy };
        let growing = w_mean_t > 8.0;
        let n = self.weed.len();
        let mut add: Vec<(usize, u8, f32)> = vec![];
        for i in 0..n {
            let (health, h) = turf_ok(i);
            let dense = (health * (h / 60.0).min(1.0)).clamp(0.0, 1.0); // thick healthy turf crowds weeds out
            let r = |k: u64| (hash(seed ^ (day as u64) << 20 ^ (i as u64) << 2 ^ k) >> 40) as f32 / 16_777_216.0;
            if self.weed_d[i] > 0.0 {
                let wd = self.weed_d[i];
                match self.weed[i] {
                    1 => {
                        // dandelion: grows, then sets seed in spring/summer that blows downwind
                        if growing {
                            self.weed_d[i] = (wd + 0.03 * (1.0 - dense)).min(1.0);
                        }
                        if (100.0..250.0).contains(&season) && wd > 0.4 && r(1) < 0.15 {
                            for k in 0..3u64 {
                                let j = (i as i64 + ((r(10 + k) * 40.0 - 20.0) as i64) + ((r(20 + k) * 40.0 - 20.0) as i64) * SW as i64).rem_euclid(n as i64) as usize;
                                self.seeds[j] = (self.seeds[j] + 0.2).min(3.0);
                            }
                        }
                    }
                    2 => {
                        // clover: creeps by runners, loves nitrogen-poor turf
                        if growing {
                            self.weed_d[i] = (wd + 0.02 * (1.2 - self.n[i]).max(0.0) * (1.0 - dense * 0.5)).min(1.0);
                            if wd > 0.5 && r(2) < 0.08 {
                                add.push((neighbour(i, r(3)), 2, 0.1));
                            }
                        }
                    }
                    3 => {
                        // crabgrass: an annual of hot summers in thin turf; frost kills it
                        if w_mean_t > 16.0 {
                            self.weed_d[i] = (wd + 0.05 * (1.0 - dense)).min(1.0);
                            if wd > 0.6 && r(4) < 0.06 {
                                self.seeds[i] = (self.seeds[i] + 0.3).min(3.0);
                            }
                        }
                        if w_mean_t < 2.0 {
                            self.weed_d[i] = 0.0;
                        }
                    }
                    4 => {
                        // moss: shade, wet, compacted, acid soil
                        let suit = self.shade[i] * 0.5 + (self.moist[i] - 0.6).max(0.0) + self.comp[i] * 0.3 + (6.0 - self.ph[i]).max(0.0) * 0.3;
                        self.weed_d[i] = (wd + 0.02 * (suit - 0.35)).clamp(0.0, 1.0);
                        if wd > 0.5 && r(5) < 0.05 * suit {
                            add.push((neighbour(i, r(6)), 4, 0.1));
                        }
                    }
                    _ => {}
                }
                if self.weed_d[i] <= 0.0 {
                    self.weed[i] = 0;
                }
            } else if self.seeds[i] > 0.05 && growing && r(7) < 0.01 * self.seeds[i] * (1.0 - dense) {
                // germination from the seed bank where the turf is thin
                let sp = if w_mean_t > 16.0 && r(8) < 0.5 { 3 } else if self.n[i] < 0.35 { 2 } else { 1 };
                self.weed[i] = sp;
                self.weed_d[i] = 0.1;
                self.seeds[i] *= 0.8;
            } else if self.shade[i] > 0.5 && self.moist[i] > 0.7 && r(9) < 0.004 {
                self.weed[i] = 4;
                self.weed_d[i] = 0.08;
            }
            // grubs: beetles lay eggs in sunny turf in midsummer; larvae feed in late summer–autumn and spring
            if (185.0..215.0).contains(&season) && self.grubs[i] > 0.05 {
                add.push((neighbour(i, r(11)), 99, self.grubs[i] * 0.2));
            }
            if (215.0..300.0).contains(&season) || (95.0..140.0).contains(&season) {
                self.grubs[i] = (self.grubs[i] * 1.01).min(1.0);
            } else if season > 300.0 || season < 60.0 {
                self.grubs[i] *= 0.995;
            }
            // fungus: humid weeks, evening watering and hungry turf; dries out in sunny spells
            let risk = (humid_days / 7.0).min(1.0) * (0.6 + self.evening_water) * (1.3 - self.n[i]).max(0.3);
            if risk > 0.5 && r(12) < 0.002 * risk {
                self.fungus[i] = (self.fungus[i] + 0.3).min(1.0);
            }
            if self.fungus[i] > 0.0 {
                self.fungus[i] = (self.fungus[i] + if risk > 0.4 { 0.02 } else { -0.03 }).clamp(0.0, 1.0);
                if self.fungus[i] > 0.6 && r(13) < 0.05 * risk {
                    add.push((neighbour(i, r(14)), 98, 0.2));
                }
            }
            // nitrogen is used by growth and leached by heavy rain; organic matter mineralises slowly
            self.n[i] = (self.n[i] - 0.004 + self.om[i] * 0.002).clamp(0.0, 1.6);
            self.thatch[i] = (self.thatch[i] + 0.0008).min(1.0);
        }
        for (j, sp, v) in add {
            match sp {
                99 => self.grubs[j] = (self.grubs[j] + v).min(1.0),
                98 => self.fungus[j] = (self.fungus[j] + v).min(1.0),
                _ => {
                    if self.weed[j] == 0 {
                        self.weed[j] = sp;
                        self.weed_d[j] = v;
                    }
                }
            }
        }
    }

    /// What is wrong with the turf in this cell, strongest cause first, as (cause id, severity 0-1).
    pub fn diagnose(&self, i: usize, leaves_age_days: f32) -> Vec<(u8, f32)> {
        let mut v = vec![];
        let dry = (0.35 - self.moist[i]).max(0.0) * 3.0;
        match self.cause[i] {
            C_RUBBLE | C_SLAB | C_OBJECT => v.push((self.cause[i], 0.3 + dry)),
            C_PIPE => v.push((C_PIPE, 0.8)),
            _ => {}
        }
        if self.urine[i] > 0.05 {
            v.push((C_URINE, self.urine[i]));
        }
        if self.grubs[i] > 0.3 {
            v.push((4, self.grubs[i]));
        }
        if self.fungus[i] > 0.3 {
            v.push((5, self.fungus[i]));
        }
        if self.comp[i] > 0.6 {
            v.push((6, (self.comp[i] - 0.5) * 2.0));
        }
        if self.contam[i] > 0.2 {
            v.push((C_CONTAM, self.contam[i]));
        }
        if self.n[i] < 0.25 || (self.ph[i] - 6.5).abs() > 1.0 {
            v.push((8, (0.25 - self.n[i]).max(0.0) * 3.0 + ((self.ph[i] - 6.5).abs() - 1.0).max(0.0)));
        }
        if self.shade[i] > 0.6 {
            v.push((10, self.shade[i] - 0.4));
        }
        if leaves_age_days > 10.0 {
            v.push((12, (leaves_age_days / 30.0).min(1.0)));
        }
        v.sort_by(|a, b| b.1.total_cmp(&a.1));
        v
    }

    /// Health target and growth factor for turf over this cell (1 = perfect).
    pub fn turf_factors(&self, i: usize, leaves_age_days: f32) -> (f32, f32) {
        let (h, g) = self.soil_factors(i);
        (h * leaf_factor(leaves_age_days), g)
    }
    /// `turf_factors` without the leaf litter (which varies per 10 cm grass cell): once per 25 cm soil cell.
    pub fn soil_factors(&self, i: usize) -> (f32, f32) {
        let m = self.moist[i];
        let water = if m < 0.15 { 0.0 } else if m < 0.4 { (m - 0.15) / 0.25 } else if m > 1.05 { (1.35 - m).max(0.2) * 2.0 } else { 1.0 };
        let nf = (self.n[i] / 0.45).min(1.0) * (1.0 - (self.n[i] - 1.25).max(0.0) * 3.0).max(0.0); // over-fertilised burns
        let phf = 1.0 - ((self.ph[i] - 6.5).abs() - 0.8).max(0.0) * 0.4;
        let light = 1.0 - (self.shade[i] - 0.45).max(0.0) * 1.2;
        let growth = water.min(nf.max(0.2)) * phf.max(0.3) * light.max(0.2);
        let mut health = growth.min(1.0);
        health *= 1.0 - (self.comp[i] - 0.6).max(0.0) * 1.2;
        health *= 1.0 - (self.grubs[i] - 0.3).max(0.0) * 1.3;
        health *= 1.0 - (self.fungus[i] - 0.25).max(0.0) * 1.0;
        health *= 1.0 - (self.contam[i] * 2.5).min(1.0);
        health *= 1.0 - self.urine[i].min(1.0);
        (health.clamp(0.0, 1.0), growth.clamp(0.0, 1.2))
    }

    pub fn water(&mut self, c: Vec2, r: f32, mm: f32) {
        self.each(c, r, |s, i, f| s.moist[i] = (s.moist[i] + mm * f / 25.0).min(1.35));
    }
    /// Apply something with a soft circular falloff (1 at the centre).
    pub fn each(&mut self, c: Vec2, r: f32, mut f: impl FnMut(&mut Soil, usize, f32)) {
        let n = (r / SCELL).ceil() as i32 + 1;
        let (cx, cz) = ((c.x / SCELL) as i32, (c.y / SCELL) as i32);
        for dz in -n..=n {
            for dx in -n..=n {
                let (x, z) = (cx + dx, cz + dz);
                if x < 0 || z < 0 || x as usize >= SW || z as usize >= SH {
                    continue;
                }
                let i = z as usize * SW + x as usize;
                let d = centre(i).distance(c);
                if d <= r {
                    f(self, i, 1.0 - (d / r) * (d / r));
                }
            }
        }
    }

    /// Bake shade from the static geometry: the fraction of today's sun path that is blocked, per cell.
    pub fn bake_shade(&mut self, sun_path: &[Vec3], blocked: impl Fn(Vec3, Vec3) -> bool + Sync) {
        use rayon::prelude::*;
        let n = sun_path.len().max(1) as f32;
        self.shade.par_iter_mut().enumerate().with_min_len(512).for_each(|(i, s)| {
            let c = centre(i);
            let p = Vec3::new(c.x, 0.15, c.y);
            *s = sun_path.iter().filter(|&&d| blocked(p, d)).count() as f32 / n;
        });
    }

    /// Compact binary form for the save (each channel quantised to a byte).
    pub fn pack(&self) -> Vec<u8> {
        let q = |v: &Vec<f32>, lo: f32, hi: f32| -> Vec<u8> { v.iter().map(|&x| (((x - lo) / (hi - lo)).clamp(0.0, 1.0) * 255.0).round() as u8).collect() };
        let c = SoilBytes {
            ch: vec![
                q(&self.moist, 0.0, 1.4), q(&self.n, 0.0, 1.6), q(&self.p, 0.0, 1.0), q(&self.k, 0.0, 1.0), q(&self.ph, 4.0, 8.5), q(&self.om, 0.0, 1.0), q(&self.comp, 0.0, 1.0),
                q(&self.thatch, 0.0, 1.0), q(&self.urine, 0.0, 1.0), q(&self.weed_d, 0.0, 1.0), q(&self.seeds, 0.0, 3.0), q(&self.grubs, 0.0, 1.0), q(&self.fungus, 0.0, 1.0),
                q(&self.contam, 0.0, 1.0), q(&self.sown, 0.0, 30.0), q(&self.ph_due, -2.0, 2.0), q(&self.edge, 0.0, 1.0), q(&self.shade, 0.0, 1.0),
            ],
            cause: self.cause.clone(),
            depth: self.depth.clone(),
            slot: self.slot.clone(),
            weed: self.weed.clone(),
            lab: self.lab.clone(),
            evening_water: self.evening_water,
        };
        postcard::to_allocvec(&c).unwrap_or_default()
    }
    pub fn unpack(&mut self, b: &[u8]) -> bool {
        let Ok(c) = postcard::from_bytes::<SoilBytes>(b) else { return false };
        let n = SW * SH;
        if c.ch.len() != 18 || c.ch.iter().any(|v| v.len() != n) || c.cause.len() != n {
            return false;
        }
        let dq = |v: &Vec<u8>, lo: f32, hi: f32| -> Vec<f32> { v.iter().map(|&x| lo + x as f32 / 255.0 * (hi - lo)).collect() };
        let ch = &c.ch;
        (self.moist, self.n, self.p, self.k, self.ph, self.om, self.comp) = (dq(&ch[0], 0.0, 1.4), dq(&ch[1], 0.0, 1.6), dq(&ch[2], 0.0, 1.0), dq(&ch[3], 0.0, 1.0), dq(&ch[4], 4.0, 8.5), dq(&ch[5], 0.0, 1.0), dq(&ch[6], 0.0, 1.0));
        (self.thatch, self.urine, self.weed_d, self.seeds, self.grubs, self.fungus) = (dq(&ch[7], 0.0, 1.0), dq(&ch[8], 0.0, 1.0), dq(&ch[9], 0.0, 1.0), dq(&ch[10], 0.0, 3.0), dq(&ch[11], 0.0, 1.0), dq(&ch[12], 0.0, 1.0));
        (self.contam, self.sown, self.ph_due, self.edge, self.shade) = (dq(&ch[13], 0.0, 1.0), dq(&ch[14], 0.0, 30.0), dq(&ch[15], -2.0, 2.0), dq(&ch[16], 0.0, 1.0), dq(&ch[17], 0.0, 1.0));
        (self.cause, self.depth, self.slot, self.weed, self.lab, self.evening_water) = (c.cause, c.depth, c.slot, c.weed, c.lab, c.evening_water);
        true
    }
}
#[derive(Serialize, Deserialize)]
struct SoilBytes {
    ch: Vec<Vec<u8>>,
    cause: Vec<u8>,
    depth: Vec<u8>,
    slot: Vec<u8>,
    weed: Vec<u8>,
    lab: Vec<LabSample>,
    evening_water: f32,
}
fn neighbour(i: usize, r: f32) -> usize {
    let o = [1i64, -1, SW as i64, -(SW as i64), SW as i64 + 1, -(SW as i64) - 1][(r * 5.99) as usize];
    (i as i64 + o).clamp(0, (SW * SH - 1) as i64) as usize
}
/// Turf cell (10 cm) → soil cell (25 cm).
/// Smothering by leaf litter lying more than 8 days (a multiplier on health; clamping commutes with it).
pub fn leaf_factor(leaves_age_days: f32) -> f32 {
    1.0 - (leaves_age_days / 25.0).min(0.9) * (leaves_age_days > 8.0) as u8 as f32
}
pub fn of_turf(t: usize) -> usize {
    let (x, z) = (t % TW, t / TW);
    (z * 2 / 5).min(SH - 1) * SW + (x * 2 / 5).min(SW - 1)
}
pub fn is_lawn(k: u8) -> bool {
    (k & 15) == LAWN || (k & 15) == MEADOW
}
pub const _GRID_CHECK: () = assert!(TW * 2 / 5 == SW && TH * 2 / 5 == SH);

// ---------- diagnosis tools ----------
pub const KIT: [&str; 7] = ["Probe rod", "Moisture meter", "Penetrometer", "Soil test strip", "Lab test", "Turf pull", "Metal detector"];

/// What a diagnosis tool tells you at a cell, plus a sound cue for the UI/audio ("clink", "thud", "ring", "beep").
pub fn read_tool(s: &Soil, mode: usize, i: usize, near_object: Option<f32>) -> (String, &'static str) {
    let c = s.cause[i];
    let d = s.depth[i];
    match mode {
        0 => match c {
            C_RUBBLE => (format!("The probe jars to a stop at {d} cm with a gritty clink: stone or rubble."), "clink"),
            C_SLAB => (format!("Stops dead at {d} cm on something flat and hard, the same depth all along: a slab or old path."), "clink"),
            C_OBJECT => (format!("A dull metallic tock at {d} cm: something man-made is buried here."), "ring"),
            C_PIPE => (format!("Squelching wet, then a hollow knock at {d} cm: a pipe, and water seeping round it."), "thud"),
            _ if s.comp[i] > 0.6 => ("Hard to push in past 5 cm: compacted soil.".into(), "thud"),
            _ => ("Slides in easily to 40 cm through topsoil into clay. Nothing buried here.".into(), "thud"),
        },
        1 => {
            let m = s.moist[i] * 100.0;
            (format!("Moisture {m:.0}% of field capacity: {}", if m > 105.0 { "saturated — while the rest is dry? Look for a leak" } else if m > 70.0 { "moist" } else if m > 35.0 { "drying" } else { "dry: drought stress" }), "beep")
        }
        2 => {
            let psi = 80.0 + s.comp[i] * 350.0;
            (format!("Penetrometer: {psi:.0} psi — {}", if psi > 300.0 { "compacted, roots can't get through. Aerate." } else if psi > 200.0 { "firm" } else { "fine" }), "beep")
        }
        3 => {
            let lvl = |v: f32| if v < 0.3 { "low" } else if v < 0.7 { "ok" } else { "high" };
            (format!("Test strip (rough): N {}  P {}  K {}  pH ~{:.0}", lvl(s.n[i]), lvl(s.p[i]), lvl(s.k[i]), s.ph[i]), "beep")
        }
        4 => ("Sample bagged and posted to the lab: results in the mail in 2 days.".into(), "beep"),
        5 => {
            let g = (s.grubs[i] * 40.0).round();
            if g >= 5.0 {
                (format!("The turf peels back like a carpet: {g:.0} fat C-shaped grubs in a square foot. Nematodes in late summer, or new turf."), "thud")
            } else {
                (format!("Roots hold firm. {g:.0} grubs: normal."), "thud")
            }
        }
        6 => match near_object {
            Some(dist) if dist < 1.6 => (format!("Beep… beep-beep — {}", if dist < 0.4 { "strong signal right here" } else { "a signal close by" }), "beep"),
            _ => ("Silence.".into(), ""),
        },
        _ => (String::new(), ""),
    }
}

// ---------- dig site (doc: the dig simulation) ----------
/// A 2 × 2 m excavation at 4 cm resolution: depth per column, sod lifted or not, spoil on the tarp, and what was found.
#[derive(Serialize, Deserialize, Clone, Default)]
pub struct DigSite {
    pub x0: f32,
    pub z0: f32,
    pub depth: Vec<f32>, // m below ground, per 4 cm column (50 × 50)
    pub sod: Vec<bool>,  // sod cut and lifted
    pub spoil: f32,      // m³ on the tarp
    pub bad_spoil: f32,  // contaminated part of it
    pub found: Vec<(u8, u8, f32, f32)>, // (cause, slot, x, z) uncovered and still in the hole
    pub removed: Vec<u8>,
    pub backfill: bool,
    pub stroke: f32,
    pub version: u32,
}
pub const DN: usize = 50;
pub const DCELL: f32 = 0.04;
impl DigSite {
    pub fn new(c: Vec2) -> Self {
        DigSite { x0: c.x - 1.0, z0: c.y - 1.0, depth: vec![0.0; DN * DN], sod: vec![false; DN * DN], ..Default::default() }
    }
    pub fn contains(&self, p: Vec2) -> bool {
        p.x >= self.x0 && p.y >= self.z0 && p.x < self.x0 + 2.0 && p.y < self.z0 + 2.0
    }
    pub fn at(&self, x: f32, z: f32) -> f32 {
        let (ix, iz) = (((x - self.x0) / DCELL) as isize, ((z - self.z0) / DCELL) as isize);
        if ix < 0 || iz < 0 || ix >= DN as isize || iz >= DN as isize { 0.0 } else { self.depth[iz as usize * DN + ix as usize] }
    }
    pub fn volume(&self) -> f32 {
        self.depth.iter().sum::<f32>() * DCELL * DCELL
    }
    /// Material at a depth below a point: turf mat, topsoil, clay subsoil — or the buried cause.
    pub fn layer(d: f32) -> &'static str {
        if d < 0.05 { "turf and root mat" } else if d < 0.3 { "topsoil" } else { "clay subsoil" }
    }
    /// One spade stroke at `p`, the blade square to `facing`: a 20 cm wide blade levers out a ~14 cm thick slice.
    /// The first stroke on fresh ground cuts and lifts the turf; after that each stroke lifts a spit, deeper in
    /// loose topsoil than in clay. Compaction, sticky wet clay, sun-baked clay and a frozen crust (`frozen` m deep)
    /// all make it harder. Returns a message for the prompt, and the buried cause if the blade struck one.
    pub fn stroke(&mut self, p: Vec2, facing: Vec2, soil: &Soil, frozen: f32) -> (String, Option<(u8, u8)>) {
        let f = facing.try_normalize().unwrap_or(Vec2::X);
        let side = Vec2::new(-f.y, f.x);
        let msg;
        let mut hit = None;
        let i0 = cell(p.x, p.y);
        let (cause, cdepth, slot, contam) = i0.map_or((0, 0.0, 0, 0.0), |i| (soil.cause[i], soil.depth[i] as f32 / 100.0, soil.slot[i], soil.contam[i]));
        let moist = i0.map_or(0.5, |i| soil.moist[i]);
        let blocked = |d: f32| matches!(cause, C_RUBBLE | C_SLAB | C_OBJECT | C_PIPE) && d >= cdepth - 0.005 && !self.removed.contains(&cause);
        let blade: Vec<usize> = (0..DN * DN)
            .filter(|&k| {
                let c = Vec2::new(self.x0 + ((k % DN) as f32 + 0.5) * DCELL, self.z0 + ((k / DN) as f32 + 0.5) * DCELL) - p;
                c.dot(side).abs() <= 0.10 && c.dot(f).abs() <= 0.07
            })
            .collect();
        let mut moved = 0.0;
        let mut note = "";
        if self.backfill {
            for &k in &blade {
                let take = 0.12f32.min(self.depth[k]).min((self.spoil - self.bad_spoil).max(0.0) / (DCELL * DCELL));
                self.depth[k] -= take;
                self.spoil -= take * DCELL * DCELL;
                moved += take;
            }
        } else if blade.iter().any(|&k| !self.sod[k]) {
            // cut round the blade and lift the turf off in one slab (it goes back on top later)
            for &k in &blade {
                self.sod[k] = true;
            }
            moved = 0.001;
            note = "turf cut and lifted off";
        } else {
            let deepest = blade.iter().map(|&k| self.depth[k]).fold(0.0f32, f32::max);
            for &k in &blade {
                let d = self.depth[k];
                if blocked(d) {
                    hit = Some((cause, slot));
                    continue;
                }
                let clay = d > 0.3;
                let mut bite = if clay { 0.08 } else { 0.15 } * (1.0 - soil_comp(soil, i0) * 0.5);
                if clay && moist > 0.9 {
                    bite *= 0.6;
                    note = "wet clay, sticking to the blade";
                } else if clay && moist < 0.2 {
                    bite *= 0.5;
                    note = "clay baked hard";
                }
                if d < frozen {
                    bite = 0.015;
                    note = "frozen solid: the blade rings off it";
                }
                let nd = (d + bite).min(if blocked(d + bite) { cdepth } else { 0.9 });
                moved += nd - d;
                self.depth[k] = nd;
            }
            if deepest >= 0.9 {
                note = "as deep as you can dig from up here";
            }
        }
        let v = moved * DCELL * DCELL;
        if !self.backfill {
            self.spoil += v * 1.25; // dug soil bulks up
            if contam > 0.2 && self.depth.iter().any(|&d| d < 0.25 && d > 0.0) {
                self.bad_spoil += v * 1.25;
            }
        }
        self.version += 1;
        if let Some((c, s)) = hit {
            if !self.found.iter().any(|f| f.0 == c) {
                self.found.push((c, s, p.x, p.y));
            }
            msg = match c {
                C_RUBBLE => "The spade scrapes stone: builder's rubble. E: lever it out".into(),
                C_SLAB => "A flat slab under the turf — the old path. E: break it up and lift it".into(),
                C_OBJECT => "Something buried! E: lift it out".into(),
                C_PIPE => "There's the pipe, weeping water at a cracked joint. E: repair it".into(),
                _ => String::new(),
            };
        } else if self.backfill {
            msg = format!("Backfilling and firming — {:.0} L of good spoil left{}", (self.spoil - self.bad_spoil).max(0.0) * 1000.0, if self.bad_spoil > 0.001 { " (the contaminated soil can't go back: buy topsoil)" } else { "" });
        } else {
            let deepest = self.depth.iter().fold(0.0f32, |a, &b| a.max(b));
            msg = format!("Digging: {:.0} cm, {}{}{} · {:.0} L on the tarp", deepest * 100.0, Self::layer(deepest), if note.is_empty() { "" } else { " · " }, note, self.spoil * 1000.0);
        }
        (msg, hit)
    }
    /// Frost in the top of the soil (m) for a surface soil temperature: a crust a few cm deep after a cold night.
    pub fn frozen_depth(soil_t: f32) -> f32 {
        (-soil_t * 0.035).clamp(0.0, 0.2)
    }
    /// The part of the site actually cut open (turf lifted), in world x0, z0, x1, z1; the ground is drawn
    /// everywhere else. Snapped to the 8 cm cells the pit mesh is built from.
    pub fn open_rect(&self) -> [f32; 4] {
        let (mut a, mut b) = ((DN, DN), (0, 0));
        for k in 0..DN * DN {
            if self.sod[k] {
                let (x, z) = (k % DN / 2 * 2, k / DN / 2 * 2);
                a = (a.0.min(x), a.1.min(z));
                b = (b.0.max(x + 2), b.1.max(z + 2));
            }
        }
        if b.0 == 0 {
            return [1.0, 1.0, 0.0, 0.0];
        }
        [self.x0 + a.0 as f32 * DCELL, self.z0 + a.1 as f32 * DCELL, self.x0 + b.0.min(DN) as f32 * DCELL, self.z0 + b.1.min(DN) as f32 * DCELL]
    }
    /// Remaining hole volume (m³). Zero means backfilled level.
    pub fn open_volume(&self) -> f32 {
        self.volume()
    }
}
fn soil_comp(s: &Soil, i: Option<usize>) -> f32 {
    i.map_or(0.0, |i| s.comp[i])
}

// ---------- mowers (doc table) ----------
pub struct MowerDef {
    pub name: &'static str,
    pub width: f32,
    pub speed: f32,   // max walking/driving speed m/s
    pub quality: f32, // cut evenness 0-1
    pub noise: f32,
    pub power: u8,    // 0 none (reel), 1 battery, 2 petrol
    pub tall_limit: f32, // mm the mower can cope with before it chokes
    pub stripe: f32,
    pub ride: bool,
}
pub const MOWERS: [MowerDef; 5] = [
    MowerDef { name: "Push reel mower", width: 0.4, speed: 1.3, quality: 1.0, noise: 0.05, power: 0, tall_limit: 90.0, stripe: 1.3, ride: false },
    MowerDef { name: "Electric rotary", width: 0.46, speed: 1.4, quality: 0.8, noise: 0.35, power: 1, tall_limit: 160.0, stripe: 0.9, ride: false },
    MowerDef { name: "Self-propelled petrol", width: 0.53, speed: 1.7, quality: 0.85, noise: 1.0, power: 2, tall_limit: 260.0, stripe: 1.0, ride: false },
    MowerDef { name: "Ride-on tractor", width: 1.07, speed: 3.2, quality: 0.8, noise: 1.0, power: 2, tall_limit: 220.0, stripe: 1.1, ride: true },
    MowerDef { name: "Robot mower", width: 0.22, speed: 0.5, quality: 0.75, noise: 0.15, power: 1, tall_limit: 70.0, stripe: 0.0, ride: false },
];
/// Deck height positions (mm), like the lever notches on a real mower.
pub const DECK: [f32; 12] = [25.0, 32.0, 38.0, 45.0, 51.0, 57.0, 64.0, 70.0, 76.0, 83.0, 89.0, 95.0];
pub const SPREAD: [&str; 8] = ["Grit", "Lawn fertiliser", "Grass seed", "Garden lime", "Sulfur", "Nematodes", "Lawn fungicide", "Lawn weedkiller"];
/// What each spreader mode takes from the shed (shop ids).
pub const SPREAD_IDS: [&str; 8] = ["grit", "fert", "grass_seed", "lime", "sulfur", "nematodes", "fungicide", "herbicide"];
pub const AERATE: [&str; 3] = ["Aerate", "Scarify", "Top-dress"];

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn soil_history_and_diagnosis() {
        let s = Soil::new(7, crate::sim::kind_at, &[(1, 50.0, 38.0, 30)]);
        let slab = (0..s.cause.len()).find(|&i| s.cause[i] == C_SLAB).expect("old path");
        assert!(read_tool(&s, 0, slab, None).0.contains("flat"));
        let pipe = (0..s.cause.len()).find(|&i| s.cause[i] == C_PIPE).expect("leak");
        let mut s2 = s.clone();
        let w = Hour { t: 25.0, rain: 0.0, rh: 0.4, cloud: 0.1, wind: 10.0, gust: 15.0, et0: 0.5, wdir: 240.0, soil_t: 20.0, code: 0.0 };
        for _ in 0..6 * 24 * 7 {
            s2.step(10.0, &w, 0.0, &[]);
        }
        assert!(s2.moist[pipe] > 1.0, "the leak keeps its cell saturated in a dry week ({})", s2.moist[pipe]);
        let open = (0..s.cause.len()).find(|&i| s.cause[i] == C_NONE && s.contam[i] == 0.0 && s.shade[i] == 0.0).unwrap();
        assert!(s2.moist[open] < 0.3 && s2.moist[slab] <= s2.moist[open] + 0.01, "a dry week dries the shallow soil over the path first");
        assert!(s2.turf_factors(slab, 0.0).0 < 0.3, "parch marks over the path");
        // dig down to the slab
        let c = centre(slab);
        let mut d = DigSite::new(c);
        let mut hit = None;
        for _ in 0..12 {
            let (_, h) = d.stroke(c, Vec2::X, &s, 0.0);
            hit = hit.or(h);
        }
        assert_eq!(hit.map(|h| h.0), Some(C_SLAB), "a dozen spits reach the old path");
        assert!(d.spoil > 0.001);
        // a spit is 20 × 14 cm: the first stroke lifts the turf, the next goes ~15 cm into the topsoil
        let mut d = DigSite::new(Vec2::new(30.0, 40.0));
        let open = cell(30.0, 40.0).unwrap();
        d.stroke(Vec2::new(30.0, 40.0), Vec2::X, &s, 0.0);
        assert!(d.volume() < 1e-3 && d.sod.iter().filter(|&&b| b).count() > 15, "turf first");
        d.stroke(Vec2::new(30.0, 40.0), Vec2::X, &s, 0.0);
        let litres = d.volume() * 1000.0;
        assert!(litres > 2.0 && litres < 6.0, "one spit is a few litres ({litres:.1} L, comp {})", s.comp[open]);
        // frozen ground: the same stroke barely marks it
        let mut fz = DigSite::new(Vec2::new(30.0, 40.0));
        fz.stroke(Vec2::new(30.0, 40.0), Vec2::X, &s, 0.0);
        let (m, _) = fz.stroke(Vec2::new(30.0, 40.0), Vec2::X, &s, DigSite::frozen_depth(-3.0));
        assert!(fz.volume() < d.volume() * 0.2 && m.contains("frozen"), "{m}");
    }
}
