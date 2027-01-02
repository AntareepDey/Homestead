//! Weather events and seasons acting on the property: snow cover with drifts, shovelling and salt,
//! frost, hail, storm/hurricane debris and power cuts, drought parch marks, autumn leaf fall,
//! gutters, the frozen pump, and the mail those events bring.
use crate::sim::{fbm, kind_at, Bx, BOXES, BUILT, HARD, LAWN, MEADOW, TH, TW};
use glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};

/// Buried structures from the soil history (turf.kind bits): an old path and the 1920s glasshouse footings.
pub const B_PATH: u8 = 64;
pub const B_FOOTING: u8 = 128;
pub fn buried_at(x: f32, z: f32) -> u8 {
    let mut b = 0;
    // 1920s market-garden glasshouse: 30 x 7 m footprint in the back lawn, 40 cm wide footings
    let (gx0, gx1, gz0, gz1) = (44.0, 74.0, 24.0, 31.0);
    let on_edge = (x > gx0 - 0.2 && x < gx1 + 0.2 && z > gz0 - 0.2 && z < gz1 + 0.2) && !(x > gx0 + 0.2 && x < gx1 - 0.2 && z > gz0 + 0.2 && z < gz1 - 0.2);
    let ribs = x > gx0 && x < gx1 && z > gz0 && z < gz1 && ((x - gx0) % 3.0) < 0.3;
    if on_edge || ribs {
        b |= B_FOOTING;
    }
    // old path from the back door toward the orchard, under the patio and the lawn
    let t = ((x - 39.2) / 64.8).clamp(0.0, 1.0);
    let pz = 13.0 + 29.0 * t * t;
    if x > 39.2 && x < 104.0 && (z - pz).abs() < 0.6 {
        b |= B_PATH;
    }
    b
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Letter {
    pub day: i64,
    pub from: String,
    pub subject: String,
    pub body: String,
    pub read: bool,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug)]
pub struct Debris {
    pub p: [f32; 3],
    pub yaw: f32,
    pub len: f32,
    pub kind: u8, // 0 twig, 1 branch, 2 roof tile, 3 fallen tree (needs a chainsaw)
    pub seed: u32,
}

/// Coarse shelter grid (50 cm) for drift deposition
const SH_W: usize = 270;
/// m³ of snow per cm of depth in one 10 cm cell
pub const CELL_M3: f32 = 1e-4;
const SH_H: usize = 120;

pub struct Env {
    pub snow: Vec<f32>, // cm of snow per 10 cm cell
    pub salt: Vec<f32>, // grit/salt amount per cell (0-1), decays
    pub leaves: Vec<f32>, // leaf litter density per cell (0-1+)
    pub leaf_age: Vec<u16>, // days the litter has lain (smothering)
    pub snow_dirty: Option<[usize; 4]>,
    pub leaves_dirty: Option<[usize; 4]>,
    shelter: Vec<f32>,
    shelter_dir: f32,
    pub frost: f32,       // rime on surfaces 0-1 (lot-wide; melts first where sunlit)
    pub frost_melt: f32,  // 0 at sunrise .. 1 when melted in the sun
    pub hail_hits: f32,   // accumulated hail exposure today
    pub debris: Vec<Debris>,
    pub held: Option<Debris>,
    pub power_out_until: f64, // game minute power returns
    pub gutter_clog: f32,
    pub washer_drained: bool,
    pub washer_broken: bool,
    pub tap_frozen: bool,
    pub frozen_hours: f32,
    pub mail: Vec<Letter>,
    pub ban_sent: bool,
    pub leaf_bag: f32,
    pub snow_on_path_days: f32,
}

impl Env {
    pub fn new() -> Self {
        let n = TW * TH;
        Env {
            snow: vec![0.0; n],
            salt: vec![0.0; n],
            leaves: vec![0.0; n],
            leaf_age: vec![0; n],
            snow_dirty: Some([0, 0, TW, TH]),
            leaves_dirty: Some([0, 0, TW, TH]),
            shelter: vec![0.0; SH_W * SH_H],
            shelter_dir: -999.0,
            frost: 0.0,
            frost_melt: 1.0,
            hail_hits: 0.0,
            debris: vec![],
            held: None,
            power_out_until: 0.0,
            gutter_clog: 0.25,
            washer_drained: false,
            washer_broken: false,
            tap_frozen: false,
            frozen_hours: 0.0,
            mail: vec![],
            ban_sent: false,
            leaf_bag: 0.0,
            snow_on_path_days: 0.0,
        }
    }
    pub fn post(&mut self, day: i64, from: &str, subject: &str, body: &str) {
        if self.mail.iter().any(|m| m.subject == subject && day - m.day < 7) {
            return;
        }
        self.mail.push(Letter { day, from: from.into(), subject: subject.into(), body: body.into(), read: false });
    }
    pub fn mean_snow(&self) -> f32 {
        let mut s = 0.0;
        let mut n = 0;
        for z in (0..TH).step_by(12) {
            for x in (0..TW).step_by(12) {
                s += self.snow[z * TW + x];
                n += 1;
            }
        }
        s / n as f32
    }
    pub fn snow_at(&self, x: f32, z: f32) -> f32 {
        if x < 0.0 || z < 0.0 || x >= 135.0 || z >= 60.0 {
            return self.mean_snow();
        }
        self.snow[(z * 10.0) as usize * TW + (x * 10.0) as usize]
    }
    fn mark(d: &mut Option<[usize; 4]>, a: [usize; 4]) {
        *d = Some(match *d { Some(o) => [o[0].min(a[0]), o[1].min(a[1]), o[2].max(a[2]), o[3].max(a[3])], None => a });
    }
    /// Shelter from the wind (0 open .. 1 deep lee) on the coarse grid, rebuilt when the wind turns.
    fn rebuild_shelter(&mut self, wind_to: Vec2) {
        let solid: Vec<&Bx> = BOXES.iter().filter(|b| b.solid && b.max.y > 1.0).collect();
        for gz in 0..SH_H {
            for gx in 0..SH_W {
                let p = Vec2::new(gx as f32 * 0.5 + 0.25, gz as f32 * 0.5 + 0.25);
                // march upwind: a wall within ~4 x its height shelters this cell
                let mut s: f32 = 0.0;
                for k in 1..12 {
                    let q = p - wind_to * (k as f32 * 0.6);
                    if let Some(b) = solid.iter().find(|b| q.x >= b.min.x && q.x <= b.max.x && q.y >= b.min.z && q.y <= b.max.z) {
                        let dist = k as f32 * 0.6;
                        s = s.max((1.0 - dist / (b.max.y * 4.0)).clamp(0.0, 1.0));
                        break;
                    }
                }
                self.shelter[gz * SH_W + gx] = s;
            }
        }
    }
    /// Snowfall (cm) with wind-driven redistribution: scoured in the open, drifted in the lee.
    pub fn snow_step(&mut self, fall_cm: f32, wind_kmh: f32, wind_to: Vec2, wind_deg: f32, melt_cm_open: f32, temp: f32) {
        // nothing falling and nothing lying: melt has nothing to act on (this used to sweep all 810k cells every
        // step whenever it was above freezing, i.e. most of the year)
        if fall_cm <= 0.0 && !self.snow.iter().any(|&s| s > 0.0) {
            return;
        }
        if fall_cm > 0.0 && (wind_deg - self.shelter_dir).abs() > 20.0 {
            self.rebuild_shelter(wind_to);
            self.shelter_dir = wind_deg;
        }
        let blow = (wind_kmh / 40.0).clamp(0.0, 1.5);
        for z in 0..TH {
            for x in 0..TW {
                let i = z * TW + x;
                let (fx, fz) = (x as f32 * 0.1 + 0.05, z as f32 * 0.1 + 0.05);
                let k = kind_at(fx, fz);
                if k == BUILT {
                    continue;
                }
                let sh = self.shelter[(z / 5).min(SH_H - 1) * SH_W + (x / 5).min(SH_W - 1)];
                if fall_cm > 0.0 {
                    let ripple = 0.75 + 0.5 * fbm(77, fx * 0.4 + wind_to.x * 3.0, fz * 0.4 + wind_to.y * 3.0);
                    let dep = fall_cm * (1.0 + blow * (2.4 * sh - 0.5)) * ripple;
                    self.snow[i] += dep.max(0.0);
                }
                let mut melt = melt_cm_open * if k == HARD { 1.6 } else { 1.0 };
                if self.salt[i] > 0.02 && temp > -9.0 {
                    melt += 0.4 * self.salt[i];
                }
                if melt > 0.0 && self.snow[i] > 0.0 {
                    self.snow[i] = (self.snow[i] - melt).max(0.0);
                }
            }
        }
        Self::mark(&mut self.snow_dirty, [0, 0, TW, TH]);
    }
    /// Push the shovel blade from `a` to `b` (half-width `half_w` m). The blade lifts what it passes over until
    /// it holds `room` m³; past that it ploughs, and the excess rolls off both ends of the blade into windrows.
    /// A blade skims, so a thin skin (~0.5 cm) stays behind for grit to deal with. Returns m³ picked up.
    pub fn scoop(&mut self, a: Vec2, b: Vec2, half_w: f32, mut room: f32) -> f32 {
        let d = b - a;
        if d.length_squared() < 1e-6 {
            return 0.0;
        }
        let side = Vec2::new(-d.y, d.x).normalize() * (half_w + 0.12);
        let (lo, hi) = (a.min(b) - half_w, a.max(b) + half_w);
        let c = |v: f32, n: usize| ((v * 10.0).max(0.0) as usize).min(n);
        let (x0, x1, z0, z1) = (c(lo.x, TW), c(hi.x + 0.1, TW), c(lo.y, TH), c(hi.y + 0.1, TH));
        let mut got = 0.0;
        let mut spill = [0.0f32; 2];
        for z in z0..z1 {
            for x in x0..x1 {
                let p = Vec2::new(x as f32 + 0.5, z as f32 + 0.5) / 10.0;
                let t = ((p - a).dot(d) / d.length_squared()).clamp(0.0, 1.0);
                let q = p - (a + d * t);
                if q.length() > half_w {
                    continue;
                }
                let i = z * TW + x;
                let take = (self.snow[i] - 0.5).max(0.0);
                if take <= 0.0 {
                    continue;
                }
                self.snow[i] -= take;
                let v = take * CELL_M3;
                let keep = v.min(room);
                room -= keep;
                got += keep;
                spill[(q.dot(side) > 0.0) as usize] += v - keep;
            }
        }
        // what the full blade can't hold rolls off its ends along the stroke
        for (k, s) in spill.into_iter().enumerate() {
            if s > 0.0 {
                let sgn = if k == 1 { 1.0 } else { -1.0 };
                for j in 0..4 {
                    self.dump(a + d * (j as f32 + 0.5) / 4.0 + side * sgn, 0.15, s / 4.0);
                }
            }
        }
        Self::mark(&mut self.snow_dirty, [x0.saturating_sub(6), z0.saturating_sub(6), (x1 + 6).min(TW), (z1 + 6).min(TH)]);
        got
    }
    /// Drop `vol` m³ of snow as a rounded heap of radius `r` m around `c` (a thrown shovelful, or a windrow).
    pub fn dump(&mut self, c: Vec2, r: f32, vol: f32) {
        let n = (r * 10.0).ceil() as i32;
        let (cx, cz) = ((c.x * 10.0) as i32, (c.y * 10.0) as i32);
        let mut cells = vec![];
        let mut wsum = 0.0;
        for dz in -n..=n {
            for dx in -n..=n {
                let (x, z) = (cx + dx, cz + dz);
                let p = Vec2::new(x as f32 + 0.5, z as f32 + 0.5) / 10.0;
                let w = 1.0 - p.distance(c) / (r + 0.05);
                if w > 0.0 && x >= 0 && z >= 0 && (x as usize) < TW && (z as usize) < TH && kind_at(p.x, p.y) != BUILT {
                    cells.push((z as usize * TW + x as usize, w));
                    wsum += w;
                }
            }
        }
        for (i, w) in &cells {
            self.snow[*i] += vol / CELL_M3 * w / wsum.max(1e-6);
        }
        let k = (n + 2) as usize;
        Self::mark(&mut self.snow_dirty, [(cx.max(0) as usize).saturating_sub(k), (cz.max(0) as usize).saturating_sub(k), (cx.max(0) as usize + k).min(TW), (cz.max(0) as usize + k).min(TH)]);
    }
    /// Broadcast grit/salt around `c`.
    pub fn spread_salt(&mut self, c: Vec2, r: f32, amount: f32) {
        let (x0, x1) = (((c.x - r) * 10.0).max(0.0) as usize, (((c.x + r) * 10.0) as usize + 1).min(TW));
        let (z0, z1) = (((c.y - r) * 10.0).max(0.0) as usize, (((c.y + r) * 10.0) as usize + 1).min(TH));
        for z in z0..z1 {
            for x in x0..x1 {
                let p = Vec2::new(x as f32 + 0.5, z as f32 + 0.5) / 10.0;
                if p.distance(c) < r {
                    let i = z * TW + x;
                    self.salt[i] = (self.salt[i] + amount * (1.0 - p.distance(c) / r)).min(1.0);
                }
            }
        }
    }
    /// Rake leaves from a strip into the bag. Returns the amount collected.
    pub fn rake(&mut self, a: Vec2, b: Vec2, half_w: f32) -> f32 {
        let (lo, hi) = (a.min(b) - half_w, a.max(b) + half_w);
        let c = |v: f32, n: usize| ((v * 10.0).max(0.0) as usize).min(n);
        let (x0, x1, z0, z1) = (c(lo.x, TW), c(hi.x + 0.1, TW), c(lo.y, TH), c(hi.y + 0.1, TH));
        let d = b - a;
        let mut got = 0.0;
        for z in z0..z1 {
            for x in x0..x1 {
                let p = Vec2::new(x as f32 + 0.5, z as f32 + 0.5) / 10.0;
                let t = if d.length_squared() > 0.0 { ((p - a).dot(d) / d.length_squared()).clamp(0.0, 1.0) } else { 0.0 };
                if p.distance(a + d * t) > half_w {
                    continue;
                }
                let i = z * TW + x;
                let take = self.leaves[i] * 0.7;
                self.leaves[i] -= take;
                if self.leaves[i] < 0.05 {
                    self.leaf_age[i] = 0;
                }
                got += take;
            }
        }
        Self::mark(&mut self.leaves_dirty, [x0, z0, x1, z1]);
        got / 100.0
    }
    /// Daily autumn leaf fall from the deciduous trees, blown downwind.
    pub fn leaf_fall(&mut self, amount: f32, wind_to: Vec2, seed: u64) {
        for (i, b) in BOXES.iter().enumerate() {
            if b.mat != 4 {
                continue;
            }
            let c = Vec2::new((b.min.x + b.max.x) * 0.5, (b.min.z + b.max.z) * 0.5) + wind_to * 1.5;
            let r = (b.max.x - b.min.x) * 0.5 * 1.6;
            let (x0, x1) = (((c.x - r) * 10.0).max(0.0) as usize, (((c.x + r) * 10.0) as usize).min(TW));
            let (z0, z1) = (((c.y - r) * 10.0).max(0.0) as usize, (((c.y + r) * 10.0) as usize).min(TH));
            for z in z0..z1 {
                for x in x0..x1 {
                    let p = Vec2::new(x as f32 + 0.5, z as f32 + 0.5) / 10.0;
                    let f = 1.0 - p.distance(c) / r;
                    if f <= 0.0 {
                        continue;
                    }
                    let clump = fbm(seed + i as u64, p.x * 0.9, p.y * 0.9);
                    self.leaves[z * TW + x] = (self.leaves[z * TW + x] + amount * f * (0.4 + clump)).min(1.5);
                }
            }
            Self::mark(&mut self.leaves_dirty, [x0, z0, x1, z1]);
        }
    }
    /// Storm debris: twigs and branches under and downwind of trees, a few on the driveway.
    pub fn spawn_debris(&mut self, n: usize, wind_to: Vec2, seed: u64, big: bool) {
        let mut k = seed;
        let mut r = || {
            k = crate::sim::hash(k.wrapping_add(0x9E37));
            (k >> 40) as f32 / 16_777_216.0
        };
        let trees: Vec<&Bx> = BOXES.iter().filter(|b| b.mat == 4 || b.mat == 7).collect();
        for _ in 0..n {
            if self.debris.len() > 160 {
                break;
            }
            let (x, z) = if r() < 0.8 {
                let b = trees[(r() * trees.len() as f32) as usize % trees.len()];
                let c = Vec2::new(b.min.x + r() * (b.max.x - b.min.x), b.min.z + r() * (b.max.z - b.min.z)) + wind_to * (2.0 + r() * 6.0);
                (c.x, c.y)
            } else {
                (r() * 30.0, 2.0 + r() * 55.0)
            };
            if !(0.5..134.5).contains(&x) || !(0.5..58.5).contains(&z) || kind_at(x, z) == BUILT {
                continue;
            }
            let roll = r();
            let kind = if big && roll < 0.08 { 3 } else if big && roll < 0.3 { 2 } else if roll < 0.55 { 0 } else { 1 };
            let len = match kind {
                0 => 0.3 + r() * 0.5,
                1 => 1.0 + r() * 2.0,
                2 => 0.4,
                _ => 5.0 + r() * 3.0,
            };
            self.debris.push(Debris { p: [x, 0.0, z], yaw: r() * std::f32::consts::TAU, len, kind, seed: (r() * 1e6) as u32 });
        }
    }
    /// Index of the debris piece nearest to `p` within reach.
    pub fn debris_near(&self, p: Vec2, reach: f32) -> Option<usize> {
        self.debris.iter().enumerate().map(|(i, d)| (i, Vec2::new(d.p[0], d.p[2]).distance(p))).filter(|(_, d)| *d < reach).min_by(|a, b| a.1.total_cmp(&b.1)).map(|(i, _)| i)
    }
    /// Turf cells smothered by lying leaves, parched over footings, burnt by salt (applied by the world).
    pub fn lawn_effects(&mut self, health: &mut [f32], kind: &[u8], dry: bool, days: f32) {
        for i in 0..health.len() {
            let k = kind[i] & 15;
            if k != LAWN && k != MEADOW {
                continue;
            }
            if self.leaves[i] > 0.6 {
                self.leaf_age[i] = self.leaf_age[i].saturating_add(days as u16);
                if self.leaf_age[i] > 10 {
                    health[i] = (health[i] - 0.03 * days).max(0.0); // smothered under wet leaves
                }
            }
            if dry && kind[i] & B_FOOTING != 0 {
                health[i] = (health[i] - 0.05 * days).max(0.05); // parch marks over buried walls
            }
            if self.salt[i] > 0.1 {
                health[i] = (health[i] - 0.06 * self.salt[i] * days).max(0.0); // salt burn at the edges
            }
        }
        for s in self.salt.iter_mut() {
            *s = (*s - 0.12 * days).max(0.0);
        }
    }
}

impl Default for Env {
    fn default() -> Self {
        Self::new()
    }
}

/// Seasonal foliage state for the shaders: (autumn colour 0-1, leaves remaining 0-1, blossom 0-1).
pub fn foliage_season(doy: f32, south: bool) -> (f32, f32, f32) {
    let d = if south { (doy + 182.0) % 365.0 } else { doy };
    let colour = ((d - 255.0) / 40.0).clamp(0.0, 1.0);
    let drop = if d > 290.0 { 1.0 - ((d - 290.0) / 35.0).clamp(0.0, 1.0) } else if d < 95.0 { 0.0 } else { ((d - 95.0) / 30.0).clamp(0.0, 1.0) };
    let blossom = (1.0 - ((d - 115.0).abs() / 15.0)).clamp(0.0, 1.0);
    (colour, drop, blossom)
}
pub fn leaf_fall_rate(doy: f32, south: bool) -> f32 {
    let d = if south { (doy + 182.0) % 365.0 } else { doy };
    if (285.0..330.0).contains(&d) { 0.12 * (1.0 - ((d - 305.0).abs() / 22.0)).max(0.2) } else { 0.0 }
}
pub fn debris_mesh_pos(d: &Debris) -> (Vec3, Vec3) {
    let dir = Vec3::new(d.yaw.cos(), 0.0, d.yaw.sin());
    let c = Vec3::new(d.p[0], d.p[1], d.p[2]);
    (c - dir * d.len * 0.5, c + dir * d.len * 0.5)
}
