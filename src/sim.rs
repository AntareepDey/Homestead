//! Homestead simulation: clock, weather, lawn, grime, player and tools.
//! Pure Rust (no GPU, no web) so `cargo test` runs it natively.
use glam::{Vec2, Vec3, Vec3Swizzles};
use serde::{Deserialize, Serialize};

pub const TW: usize = 1350; // turf cells along x (10 cm), lot is 135 m
pub const TH: usize = 600; // along z, lot is 60 m
pub const SAVE_VERSION: u32 = 4;
pub const DOOR: Vec2 = Vec2::new(20.3, 18.6); // foot of the front porch steps

// ground kinds stored in turf.kind
pub const LAWN: u8 = 0;
pub const MEADOW: u8 = 1;
pub const SOIL: u8 = 2;
pub const GRAVEL: u8 = 3;
pub const HARD: u8 = 4;
pub const BUILT: u8 = 5;

// ---------- deterministic randomness ----------
pub fn hash(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}
pub fn rand01(seed: u64, a: i64, b: i64) -> f32 {
    (hash(seed ^ hash(a as u64 ^ hash(b as u64))) >> 40) as f32 / 16_777_216.0
}
pub fn noise(seed: u64, x: f32, y: f32) -> f32 {
    let (ix, iy) = (x.floor(), y.floor());
    let (fx, fy) = (x - ix, y - iy);
    let s = |a: i64, b: i64| rand01(seed, ix as i64 + a, iy as i64 + b);
    let (ux, uy) = (fx * fx * (3. - 2. * fx), fy * fy * (3. - 2. * fy));
    let l = |a: f32, b: f32, t: f32| a + (b - a) * t;
    l(l(s(0, 0), s(1, 0), ux), l(s(0, 1), s(1, 1), ux), uy)
}
pub fn fbm(seed: u64, x: f32, y: f32) -> f32 {
    0.5 * noise(seed, x, y) + 0.3 * noise(seed + 1, x * 2.1, y * 2.1) + 0.2 * noise(seed + 2, x * 4.3, y * 4.3)
}
struct Rng(u64);
impl Rng {
    fn f(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(1);
        (hash(self.0) >> 40) as f32 / 16_777_216.0
    }
}

// ---------- calendar ----------
/// Days since 1970-01-01 -> (year, month 1-12, day 1-31). Hinnant's civil_from_days.
pub fn civil(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + (m <= 2) as i64, m, d)
}
pub fn day_of_year(day: i64) -> f32 {
    let (y, m, d) = civil(day);
    const CUM: [u32; 12] = [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334];
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    (CUM[m as usize - 1] + d + (leap && m > 2) as u32) as f32
}
pub const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/// Unit vector toward the sun. +x east, +z south, +y up.
pub fn sun_dir(lat_deg: f32, game_min: f64) -> Vec3 {
    let day = (game_min / 1440.0).floor() as i64;
    let hour = ((game_min - day as f64 * 1440.0) / 60.0) as f32;
    let (phi, dec) = (lat_deg.to_radians(), (-23.44f32).to_radians() * (std::f32::consts::TAU * (day_of_year(day) + 10.0) / 365.0).cos());
    let h = (15.0 * (hour - 12.0)).to_radians();
    let el = (phi.sin() * dec.sin() + phi.cos() * dec.cos() * h.cos()).asin();
    let az = h.sin().atan2(h.cos() * phi.sin() - dec.tan() * phi.cos()); // from south, + toward west
    Vec3::new(-az.sin() * el.cos(), el.sin(), az.cos() * el.cos())
}

// ---------- property layout ----------
pub struct Bx {
    pub min: Vec3,
    pub max: Vec3,
    pub col: [f32; 3],
    pub solid: bool,
    pub mat: u8, // shader material: 0 render, 1 roof, 2 wood, 3 glass (greenhouse: not drawn, see-through for rays), 4 leaves, 5 car paint, 6 rubber, 7 hedge, 8 bark, 9 proxy (a model or mesh.rs builder draws it)
}
const fn bx(a: [f32; 3], b: [f32; 3], col: [f32; 3], solid: bool, mat: u8) -> Bx {
    Bx { min: Vec3::new(a[0], a[1], a[2]), max: Vec3::new(b[0], b[1], b[2]), col, solid, mat }
}
const TRUNK: [f32; 3] = [0.3, 0.22, 0.14];
const LEAF: [f32; 3] = [0.2, 0.36, 0.14];
const SAGE: [f32; 3] = [0.62, 0.64, 0.55];
pub const BOXES: &[Bx] = &[
    // the house (Models/House, drawn from web/assets/house.bin): proxies for collision, the hose, wind shelter,
    // far shadows, ground AO and reflections. Heights are the mean roof height of each volume.
    bx([19.9, 0., 3.9], [27.9, 4.6, 12.7], SAGE, true, 9), // garage
    bx([19.9, 0., 11.9], [24.5, 8.0, 17.7], SAGE, true, 9), // front bay
    bx([24.3, 0., 6.9], [33.1, 8.0, 24.4], SAGE, true, 9), // main house
    bx([32.9, 0., 19.6], [37.9, 7.5, 24.4], SAGE, true, 9), // rear bay
    bx([32.9, 0., 7.4], [39.1, 0.7, 19.8], [0.55, 0.52, 0.47], true, 9), // back porch deck
    bx([32.9, 2.9, 7.2], [39.4, 3.6, 19.9], [0.36, 0.26, 0.22], false, 9), // back porch roof
    bx([21.7, 0., 17.5], [24.5, 0.75, 24.2], [0.55, 0.52, 0.47], true, 9), // front porch deck
    bx([20.6, 0., 17.5], [21.9, 0.6, 19.7], [0.45, 0.33, 0.22], true, 9), // front steps
    bx([21.5, 2.7, 17.4], [24.5, 3.3, 24.4], [0.62, 0.64, 0.66], false, 9), // front porch roof
    bx([23.0, 2.7, 0.75], [27.8, 3.4, 4.0], [0.62, 0.64, 0.66], false, 9), // carport roof
    bx([23.15, 0., 1.05], [23.4, 2.7, 1.3], [0.88, 0.88, 0.86], true, 9), // carport posts
    bx([27.3, 0., 1.05], [27.55, 2.7, 1.3], [0.88, 0.88, 0.86], true, 9),
    bx([26.1, 0., 24.2], [27.8, 11.7, 25.1], [0.6, 0.55, 0.45], true, 9), // south chimney
    bx([35.7, 0., 6.3], [37.3, 7.0, 7.9], [0.6, 0.55, 0.45], true, 9), // north chimney
    // shed, compost bays: proxies (mat 9) for collision and far shade; mesh.rs `shed` / `compost_bays` draw them
    bx([95., 0., 3.], [101., 2.6, 9.], [0.45, 0.33, 0.22], true, 9), // shed
    bx([94.8, 2.6, 2.8], [101.2, 3.2, 9.2], [0.25, 0.25, 0.25], false, 9), // its roof
    bx([95., 0., 11.], [99., 1., 14.], [0.35, 0.25, 0.15], true, 9), // compost bays
    // greenhouse (mesh.rs `greenhouse`): glass walls with the door gap at the west end, and the two staging
    // benches. Mat 3 boxes are not drawn from here, and the CPU ray and analytic sun see through them.
    bx([62., 0., 2.95], [76., 2.2, 3.05], [0.68, 0.8, 0.84], true, 3),
    bx([62., 0., 12.95], [76., 2.2, 13.05], [0.68, 0.8, 0.84], true, 3),
    bx([75.95, 0., 3.], [76.05, 2.2, 13.], [0.68, 0.8, 0.84], true, 3),
    bx([61.95, 0., 3.], [62.05, 2.2, 7.4], [0.68, 0.8, 0.84], true, 3),
    bx([61.95, 0., 8.6], [62.05, 2.2, 13.], [0.68, 0.8, 0.84], true, 3),
    bx([62.5, 0., 10.8], [75.5, 0.8, 12.4], [0.6, 0.6, 0.6], true, 3), // north staging
    bx([62.5, 0., 3.6], [75.5, 0.8, 5.2], [0.6, 0.6, 0.6], true, 3), // south staging
    bx([79., 0., 4.], [80.4, 0.3, 14.], [0.5, 0.35, 0.2], true, 2), // veg beds: raised timber frames, solid (mesh.rs `raised_bed` draws them)
    bx([82., 0., 4.], [83.4, 0.3, 14.], [0.5, 0.35, 0.2], true, 2),
    bx([85., 0., 4.], [86.4, 0.3, 14.], [0.5, 0.35, 0.2], true, 2),
    bx([88., 0., 4.], [89.4, 0.3, 14.], [0.5, 0.35, 0.2], true, 2),
    // the car (tools/carbake model, drawn by render.rs): invisible proxies for collision, shade and reflections
    bx([10.95, 0., 6.45], [15.17, 0.3, 8.1], [0.05, 0.05, 0.05], true, 5), // Porsche 718 Cayman GT4: underbody
    bx([10.8, 0.3, 6.35], [15.32, 0.95, 8.2], [0.6, 0.035, 0.03], true, 5), // body (Guards Red)
    bx([11.8, 0.95, 6.5], [14.0, 1.3, 8.05], [0.08, 0.09, 0.1], true, 3), // glasshouse
    bx([62.6, 0., 45.6], [63.4, 4., 46.4], TRUNK, true, 8), // oak
    bx([58., 3.5, 41.], [68., 10., 51.], LEAF, false, 4),
    bx([49.8, 0., 37.8], [50.2, 2., 38.2], TRUNK, true, 8), // old apple
    bx([47.5, 1.8, 35.5], [52.5, 5., 40.5], [0.25, 0.42, 0.18], false, 4),
    bx([100.85, 0., 41.85], [101.15, 1.6, 42.15], TRUNK, true, 8), // orchard
    bx([99.4, 1.5, 40.4], [102.6, 4., 43.6], LEAF, false, 4),
    bx([105.85, 0., 41.85], [106.15, 1.6, 42.15], TRUNK, true, 8),
    bx([104.4, 1.5, 40.4], [107.6, 4., 43.6], LEAF, false, 4),
    bx([110.85, 0., 41.85], [111.15, 1.6, 42.15], TRUNK, true, 8),
    bx([109.4, 1.5, 40.4], [112.6, 4., 43.6], LEAF, false, 4),
    bx([100.85, 0., 49.85], [101.15, 1.6, 50.15], TRUNK, true, 8),
    bx([99.4, 1.5, 48.4], [102.6, 4., 51.6], LEAF, false, 4),
    bx([105.85, 0., 49.85], [106.15, 1.6, 50.15], TRUNK, true, 8),
    bx([104.4, 1.5, 48.4], [107.6, 4., 51.6], LEAF, false, 4),
    bx([110.85, 0., 49.85], [111.15, 1.6, 50.15], TRUNK, true, 8),
    bx([109.4, 1.5, 48.4], [112.6, 4., 51.6], LEAF, false, 4),
    bx([0., 0., 59.], [135., 1.8, 60.], [0.15, 0.3, 0.12], true, 7), // boundary hedge
];

fn inr(x: f32, z: f32, x0: f32, z0: f32, x1: f32, z1: f32) -> bool {
    x >= x0 && x < x1 && z >= z0 && z < z1
}
/// Realistic mode, "arrive in the morning": if the sun is low or down at the city's local minute `start`, the next
/// sunrise plus an hour (a winter 08:00 in York is still before dawn); otherwise `start` itself.
pub fn arrival(lat: f32, start: f64) -> f64 {
    if sun_dir(lat, start).y > 0.09 {
        return start;
    }
    let mut t = start;
    while sun_dir(lat, t).y > 0.0 && t < start + 1440.0 {
        t += 10.0; // the sun's still up but setting: wait for it to go down first
    }
    while sun_dir(lat, t).y <= 0.0 && t < start + 2880.0 {
        t += 5.0;
    }
    (t / 5.0).round() * 5.0 + 60.0
}

pub fn kind_at(x: f32, z: f32) -> u8 {
    // house footprint (garage, front bay, main house, rear bay, porches), shed, greenhouse, compost
    let built = [(20., 3.95, 27.8, 12.6), (20., 12., 24.4, 17.6), (24.4, 7., 33., 24.3), (33., 19.7, 37.8, 24.3), (33., 7.5, 39., 19.7), (20.7, 17.6, 24.4, 24.1), (26.2, 24.3, 27.7, 25.), (95., 3., 101., 9.), (62., 3., 76., 13.), (95., 11., 99., 14.)];
    if inr(x, z, 18.6, 12.2, 19.95, 17.6) || inr(x, z, 20.25, 19.75, 21.65, 24.35) {
        return SOIL; // the flower borders (garden.rs beds 6 and 7), ahead of the porch's footprint
    }
    if built.iter().any(|&(a, b, c, d)| inr(x, z, a, b, c, d)) {
        BUILT
    } else if inr(x, z, 0., 4., 20., 12.) || inr(x, z, 39.5, 8., 45.5, 22.) || inr(x, z, 0., 17.85, 20.7, 19.35) || inr(x, z, 23., 0.75, 27.8, 3.95) {
        // driveway, patio, front path to the porch steps, carport
        HARD
    } else if (0..4).any(|i| inr(x, z, 79. + 3. * i as f32, 4., 80.4 + 3. * i as f32, 14.)) || z >= 59. {
        SOIL
    } else if inr(x, z, 60., 0., 92., 20.) {
        GRAVEL
    } else if inr(x, z, 105., 0., 135., 30.) {
        MEADOW
    } else {
        LAWN
    }
}

pub use crate::weather::*;

// ---------- lawn ----------
pub struct Turf {
    pub h: Vec<f32>,      // blade height mm
    pub health: Vec<f32>, // 0-1
    pub stripe: Vec<f32>, // bend strength 0-1
    pub sdir: Vec<u8>,    // bend direction 0:+x 1:-x 2:+z 3:-z
    pub torn: Vec<bool>,  // a blunt blade's grey torn tips (until the next clean cut)
    pub kind: Vec<u8>,
    pub dirty: Option<[usize; 4]>, // x0,z0,x1,z1 cells
}

impl Turf {
    pub fn new(seed: u64) -> Self {
        let n = TW * TH;
        let (mut t, s) = (Turf { h: vec![0.; n], health: vec![0.; n], stripe: vec![0.; n], sdir: vec![0; n], torn: vec![false; n], kind: vec![0; n], dirty: None }, seed + 77);
        for z in 0..TH {
            for x in 0..TW {
                let (fx, fz) = ((x as f32 + 0.5) / 10.0, (z as f32 + 0.5) / 10.0);
                let i = z * TW + x;
                let k = kind_at(fx, fz);
                let f = fbm(s, fx * 0.3, fz * 0.3);
                t.kind[i] = k | crate::env::buried_at(fx, fz);
                t.h[i] = match k { LAWN if fx < 20.0 => 80.0 + 25.0 * f, LAWN => 100.0 + 35.0 * f, MEADOW => 350.0 + 100.0 * f, _ => 0.0 };
                t.health[i] = 0.7 + 0.3 * fbm(s + 5, fx * 0.5, fz * 0.5);
            }
        }
        t.dirty = Some([0, 0, TW, TH]);
        t
    }
    fn mark(&mut self, x0: usize, z0: usize, x1: usize, z1: usize) {
        self.dirty = Some(match self.dirty { Some(d) => [d[0].min(x0), d[1].min(z0), d[2].max(x1), d[3].max(z1)], None => [x0, z0, x1, z1] });
    }
    /// One growth step of `dt` minutes: G_max · f(T) · f(moisture) · health.
    pub fn grow(&mut self, dt: f32, w: &Hour, moisture: f32, snow: f32, dormant_days: f32) {
        let ft = if w.t < 5.0 || w.t > 32.0 { 0.0 } else if w.t < 16.0 { (w.t - 5.0) / 11.0 } else if w.t <= 24.0 { 1.0 } else { (32.0 - w.t) / 8.0 };
        let fw = ((moisture - 0.15) / 0.35).clamp(0.0, 1.0);
        let g = if snow > 1.0 { 0.0 } else { 7.0 * ft * fw * dt / 1440.0 };
        let heal = 0.03 * ft * fw * dt / 1440.0;
        let die = if dormant_days > 28.0 { 0.05 * dt / 1440.0 } else { 0.0 };
        use rayon::prelude::*;
        (&mut self.h, &mut self.health, &mut self.stripe, &self.kind).into_par_iter().enumerate().with_min_len(4096).for_each(|(i, (h, health, stripe, kind))| {
            let k = kind & 15;
            if k > MEADOW {
                return;
            }
            let hp = *health;
            *h = (*h + g * (0.4 + 0.6 * hp) * if k == MEADOW { 1.3 } else { 1.0 }).min(if k == MEADOW { 700.0 } else { 300.0 });
            *stripe = (*stripe - g / 15.0).max(0.0);
            let weak = (hash(i as u64) >> 54) as f32 / 1024.0; // per-cell variation so dying lawn patches
            *health = (hp + heal - die * (0.4 + weak)).clamp(0.0, 1.0);
        });
        self.dirty = Some([0, 0, TW, TH]);
    }
    /// Mower pass along a..b. Returns (cells cut, cells scalped).
    pub fn mow(&mut self, a: Vec2, b: Vec2, half_w: f32, cut_mm: f32, wet: bool) -> (u32, u32) {
        let (lo, hi) = (a.min(b) - half_w, a.max(b) + half_w);
        let c = |v: f32, n: usize| ((v * 10.0).max(0.0) as usize).min(n);
        let (x0, x1, z0, z1) = (c(lo.x, TW), c(hi.x + 0.1, TW), c(lo.y, TH), c(hi.y + 0.1, TH));
        let d = b - a;
        let dir = if d.x.abs() > d.y.abs() { (d.x < 0.0) as u8 } else { 2 + (d.y < 0.0) as u8 };
        let (mut cut, mut scalped) = (0, 0);
        for z in z0..z1 {
            for x in x0..x1 {
                let p = Vec2::new(x as f32 + 0.5, z as f32 + 0.5) / 10.0;
                let t = if d.length_squared() > 0.0 { ((p - a).dot(d) / d.length_squared()).clamp(0.0, 1.0) } else { 0.0 };
                let i = z * TW + x;
                if p.distance(a + d * t) > half_w || (self.kind[i] & 15) > MEADOW {
                    continue;
                }
                if self.h[i] > cut_mm {
                    // one-third rule: removing more than a third scalps the cell
                    if self.h[i] - cut_mm > self.h[i] / 3.0 {
                        self.health[i] = (self.health[i] - 0.25).max(0.0);
                        scalped += 1;
                    }
                    if wet {
                        self.health[i] = (self.health[i] - 0.02).max(0.0); // ragged cut
                    }
                    self.h[i] = cut_mm;
                    cut += 1;
                }
                self.stripe[i] = 1.0;
                self.sdir[i] = dir;
            }
        }
        self.mark(x0, z0, x1, z1);
        (cut, scalped)
    }
    pub fn rgba(&self, i: usize) -> [u8; 4] {
        [self.h[i].min(255.0) as u8, (self.health[i] * 255.0) as u8, self.sdir[i] << 6 | (self.torn[i] as u8) << 5 | (self.stripe[i] * 31.0) as u8, self.kind[i]]
    }
    pub fn cell(&self, x: f32, z: f32) -> Option<usize> {
        (x >= 0.0 && z >= 0.0 && x < 135.0 && z < 60.0).then(|| (z * 10.0) as usize * TW + (x * 10.0) as usize)
    }
}

// ---------- washable surfaces and grime ----------
pub use crate::wash::*;
pub use crate::env::*;

/// Story finds: (surface, u0, v0, u1, v1, journal text)



// ---------- world ----------
#[derive(Default, Clone, Copy)]
pub struct Input {
    pub fwd: f32,
    pub strafe: f32,
    pub look: Vec2,
    pub use_: bool,
    pub adjust: i32,
    pub inspect: bool,
    pub sprint: bool,
    pub crouch: bool,
    pub tool: Option<u8>,
    pub skip: bool,
    pub interact: bool,
    pub accessory: bool,
    pub chemical: bool,
    pub unit: bool,
}
impl Input {
    /// [fwd, strafe, look x, look y, use, adjust, inspect, sprint, crouch, tool (-1 keep), skip, interact, accessory, chemical, unit]
    pub fn from_slice(s: &[f32]) -> Self {
        let g = |i: usize| s.get(i).copied().unwrap_or(0.0);
        Input {
            fwd: g(0),
            strafe: g(1),
            look: Vec2::new(g(2), g(3)),
            use_: g(4) > 0.5,
            adjust: g(5) as i32,
            inspect: g(6) > 0.5,
            sprint: g(7) > 0.5,
            crouch: g(8) > 0.5,
            tool: (g(9) >= 0.0).then(|| g(9) as u8),
            skip: g(10) > 0.5,
            interact: g(11) > 0.5,
            accessory: g(12) > 0.5,
            chemical: g(13) > 0.5,
            unit: g(14) > 0.5,
        }
    }
}

pub const TOOLS: [&str; 15] = ["Hands", "Pressure washer", "Mower", "Snow shovel", "Spreader", "Rake", "Hose", "String trimmer", "Leaf blower", "Soil kit", "Spade", "Aerator / scarifier", "Seeds and trowel", "Hedge trimmer", "Saw"];
pub const T_WASHER: u8 = 1;
pub const T_MOWER: u8 = 2;
pub const T_SHOVEL: u8 = 3;
pub const T_SALT: u8 = 4;
pub const T_RAKE: u8 = 5;
pub const GARAGE: Vec2 = Vec2::new(19.3, 8.0);
pub const COMPOST: Vec2 = Vec2::new(97.0, 12.5);
pub const TAP3: Vec3 = Vec3::new(19.88, 0.5, 13.0);
/// Centre of the round teak table on the patio (wash.rs SURFS "Patio table" sits on it).
pub const PATIO_TABLE: Vec3 = Vec3::new(42.5, 0.0, 15.0);
pub const SEEN_FRONT: usize = 18;
pub const SEEN_BACK: usize = 19;

/// What one pixel of the GPU nozzle view (rendered through the spray fan) hit.
#[derive(Clone, Copy, Debug)]
pub struct NozzleSample {
    pub si: i32, // surface index, -1 occluder, -2 ground / nothing washable
    pub u: f32,
    pub v: f32,
    pub t: f32,   // distance from the nozzle, m
    pub cos: f32, // incidence cosine
    pub ang: f32, // position across the fan, -0.5..0.5
}
/// Camera for the nozzle view: from the tip, through the fan.
#[derive(Clone, Copy, Debug)]
pub struct NozzleView {
    pub origin: Vec3,
    pub dir: Vec3,
    pub up: Vec3,
    pub fan_deg: f32,
    pub thick_deg: f32,
}

pub struct World {
    pub seed: u64,
    pub mode: u8, // 0 realistic, 1 set
    pub city: String,
    pub lat: f32,
    pub lon: f32,
    pub game_min: f64,
    pub epoch: f64, // world start minute; surface timers are relative to it (f32 precision)
    pub clock: f32, // game-time multiplier
    pub keep_running: bool,
    pub weather: Weather,
    pub turf: Turf,
    pub surfaces: Vec<Surface>,
    pub env: Env,
    pub moisture: f32,
    pub snow: f32, // mean snow depth, cm (the grid lives in env)
    pub wet: f32,
    pub puddle: f32, // standing water level 0-1 (fills in rain, drains and evaporates)
    pub dry_days: f32,
    pub dormant_days: f32,
    pub rain_today: f32,
    pub hot_days: u32,
    pub next_step: f64,
    pub pos: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub tool: u8,
    pub crouch: bool,
    pub nozzle: usize,
    pub unit: usize,
    pub attach: usize,
    pub chem: u8,
    pub fuel: f32,
    pub mow_h: f32,
    pub battery: f32,
    pub finds: Vec<u8>,
    pub journal: Vec<String>,
    pub seen: [bool; 20], // surfaces, front lawn, back lawn
    pub log: Vec<String>, // event log (phone)
    // transient
    pub hose: Hose,
    pub nozzle_samples: Vec<NozzleSample>,
    pub samples_age: f32,
    pub ff: Option<(f64, f64)>, // fast-forward (target minute, game minutes per real second)
    pub events: Vec<String>,
    pub briefing: bool,
    pub prompt: String,
    pub inspect_txt: String,
    pub overlay: bool,
    pub last_mow: Option<Vec2>,
    /// Trampled grass: (real seconds when flattened, flatten direction) per 10 cm cell; springs back over time.
    pub trample: Vec<[f32; 2]>,
    pub trample_dirty: Option<[usize; 4]>,
    pub rt: f32, // real seconds since load
    pub spraying: Option<usize>,
    pub spray_p: f32,
    pub spray_dist: f32,
    pub spray_view: Option<NozzleView>,
    pub clean_cache: Vec<f32>,
    pub plant_damage: f32,
    pub realtime: bool,
    pub chores: Vec<Chore>,
    pub soil: crate::soil::Soil,
    pub dig: Option<crate::soil::DigSite>,
    pub x: crate::game::Ext,
    find_timer: f32,
}

pub struct NewGame {
    pub seed: u64,
    pub mode: u8,
    pub preset: usize,
    pub lat: f32,
    pub lon: f32,
    pub city: String,
    pub start_min: f64,
}

pub struct Spray {
    pub from: Vec3,
    pub to: Vec3,
}

fn ring_hit(n: Vec3) -> Vec3 {
    n
}

impl World {
    pub fn new(o: NewGame) -> Self {
        let start = (o.start_min / 1440.0).floor() * 1440.0 + 7.0 * 60.0; // first morning, 07:00
        let start = if o.mode == 0 { o.start_min } else { start };
        let pos = Vec3::new(-1.0, 0.0, 18.6); // on the pavement at the end of the front path
        let mut w = World {
            seed: o.seed,
            mode: o.mode,
            city: o.city,
            lat: o.lat,
            lon: o.lon,
            game_min: start,
            epoch: start,
            clock: 1.5,
            keep_running: o.mode == 0,
            weather: Weather::new(o.preset, o.seed, (start / 60.0) as i64),
            turf: Turf::new(o.seed),
            surfaces: (0..SURFS.len()).map(|i| Surface::new(i, o.seed, 180.0)).collect(),
            env: Env::new(),
            moisture: 0.6,
            snow: 0.0,
            wet: 0.0,
            puddle: 0.0,
            dry_days: 0.0,
            dormant_days: 0.0,
            rain_today: 0.0,
            hot_days: 0,
            next_step: (start / 10.0).floor() * 10.0 + 10.0,
            pos,
            yaw: 0.0,
            pitch: -0.1,
            tool: 0,
            crouch: false,
            nozzle: 2,
            unit: 0,
            attach: 0,
            chem: CH_DETERGENT,
            fuel: 1.0,
            mow_h: 75.0,
            battery: 1.0,
            finds: vec![],
            journal: vec![],
            seen: [false; 20],
            log: vec![],
            hose: Hose::new(TAP3, pos + Vec3::Y),
            nozzle_samples: vec![],
            samples_age: 9.0,
            ff: None,
            events: vec![],
            briefing: true,
            prompt: String::new(),
            inspect_txt: String::new(),
            overlay: false,
            last_mow: None,
            trample: vec![[-1e6, 0.0]; TW * TH],
            trample_dirty: None,
            rt: 0.0,
            spraying: None,
            spray_p: 0.0,
            spray_dist: 0.0,
            spray_view: None,
            clean_cache: vec![0.0; SURFS.len()],
            plant_damage: 0.0,
            realtime: false,
            chores: vec![],
            soil: crate::soil::Soil::new(o.seed, kind_at, &crate::story::SLOTS),
            dig: None,
            x: crate::game::Ext::new(o.seed),
            find_timer: 0.0,
        };
        w.refresh_weather();
        w.clean_cache = w.surfaces.iter().map(|s| s.clean_pct()).collect();
        w.bake_shade();
        w.mark_buried();
        w.warm_rates();
        // moving in mid-autumn: the leaves that fell before you came are already lying (the garden's been left to itself)
        let d = day_of_year(w.day());
        let d = if w.lat < 0.0 { (d + 182.0) % 365.0 } else { d };
        let fallen: f32 = (285..(d as i32).min(330)).map(|k| leaf_fall_rate(k as f32, false)).sum::<f32>() * if d >= 330.0 { 0.7 } else { 1.0 };
        if fallen > 0.0 {
            w.env.leaf_fall(fallen, Vec2::ZERO, w.seed);
            w.env.gutter_clog = (fallen * 0.4).min(1.0);
        }
        w.mow_h = w.deck_h();
        let day = (start / 1440.0).floor() as i64;
        w.env.post(day, "The previous owner's solicitor", "Welcome to the house", "The keys are under the mat. The garden has been left to itself for a while, I'm afraid. The pressure washer and mower are in the garage; the tap is by the garage door.");
        w
    }
    pub fn now_rel(&self) -> f32 {
        (self.game_min - self.epoch) as f32
    }
    pub fn day(&self) -> i64 {
        (self.game_min / 1440.0).floor() as i64
    }
    pub fn refresh_weather(&mut self) {
        let h = (self.game_min / 60.0) as i64;
        self.weather.ensure(h, h + 8 * 24);
    }
    pub fn hour(&self) -> Hour {
        self.weather.at(self.game_min)
    }
    pub fn power(&self) -> bool {
        self.game_min >= self.env.power_out_until
    }
    pub fn eye(&self) -> Vec3 {
        let riding = self.tool == T_MOWER && self.mower_def().ride;
        self.pos + Vec3::Y * if riding { 1.35 } else if self.crouch { 1.0 } else { 1.65 }
    }
    pub fn cam_basis(&self) -> (Vec3, Vec3, Vec3) {
        let look = self.look_dir();
        let right = Vec3::new(-self.yaw.sin(), 0.0, self.yaw.cos());
        (look, right, right.cross(look).normalize())
    }
    pub fn hand_pos(&self) -> Vec3 {
        let (look, right, up) = self.cam_basis();
        self.eye() + right * 0.2 - up * 0.45 + look * 0.2
    }
    /// Lance tip: a 1 m lance held at the hip points where you look; the extension lance is 2.4 m and sways.
    pub fn nozzle_pos(&self) -> Vec3 {
        let (look, right, up) = self.cam_basis();
        if self.attach == 2 {
            return self.eye() + right * 0.1 - up * 0.3 + self.lance_dir() * 2.4;
        }
        self.eye() + right * 0.15 - up * 0.55 + look * 1.0
    }
    fn lance_dir(&self) -> Vec3 {
        let (look, right, up) = self.cam_basis();
        if self.attach == 2 {
            // a long lance is hard to aim: it wobbles
            (look + up * (self.rt * 2.9).sin() * 0.035 + right * (self.rt * 2.1).cos() * 0.035).normalize()
        } else {
            // the wand is held at the hip, below the eye: point it at whatever the crosshair covers, so the jet
            // lands where you look (no closer than 1.6 m, or the aim point would be behind the tip)
            let eye = self.eye();
            let t = self.raycast(eye, look, 12.0).map_or(12.0, |h| h.0).max(1.6);
            (eye + look * t - self.nozzle_pos()).normalize_or(look)
        }
    }
    pub fn look_dir(&self) -> Vec3 {
        Vec3::new(self.pitch.cos() * self.yaw.cos(), self.pitch.sin(), self.pitch.cos() * self.yaw.sin())
    }

    /// One simulation step of `dt` game minutes (10 normally, coarser while catching up).
    pub fn dry_env(&self) -> crate::wash::DryEnv {
        let w = self.hour();
        crate::wash::DryEnv { t_air: w.t, rh: w.rh, wind: w.wind, sun: sun_dir(self.lat, self.game_min), cloud: w.cloud, rain: if w.snowing() { 0.0 } else { w.rain } }
    }
    /// Evaporation, soak-in, dew and rain on every surface carrying water, over `dt_h` game hours.
    pub fn dry_surfaces(&mut self, dt_h: f64, frame: bool) {
        let e = self.dry_env();
        let now = self.game_min;
        use rayon::prelude::*;
        let work = |(si, s): (usize, &mut Surface)| {
            if !s.water.active {
                return;
            }
            // sun visibility on a 0.5 m grid, refreshed every 10 game minutes while the surface is wet
            if now - s.water.sun_t > 10.0 {
                s.water.sun_t = now;
                let d = &SURFS[si];
                let sw = s.water.sun_w;
                let sh = s.water.sun.len() / sw;
                for y in 0..sh {
                    for x in 0..sw {
                        let (um, vm) = (((x as f32 + 0.5) * 0.5).min(d.w - 0.01), ((y as f32 + 0.5) * 0.5).min(d.h - 0.01));
                        let (p, n) = crate::wash::cell_world(si, um, vm);
                        s.water.sun[y * sw + x] = if e.sun.y <= 0.0 || n.dot(e.sun) <= 0.0 || ray(p + n * 0.03, e.sun, 80.0).is_some() { 0.0 } else { 1.0 };
                    }
                }
            }
            // minute-sized substeps: soak-in and evaporation compete, so a 10-minute jump must not let one win outright
            let n = ((dt_h * 60.0).ceil() as usize).clamp(1, 60);
            for _ in 0..n {
                crate::wash::dry(s, si, dt_h as f32 / n as f32, &e);
                if !s.water.active {
                    break;
                }
            }
        };
        if frame && self.surfaces.iter().filter(|s| s.water.active).count() <= 1 {
            self.surfaces.iter_mut().enumerate().for_each(work);
        } else {
            self.surfaces.par_iter_mut().enumerate().for_each(work);
        }
    }
    fn step(&mut self, dt: f64) {
        self.refresh_chores();
        let dtf = dt as f32;
        let w = self.hour();
        let snowing = w.snowing();
        let sun = sun_dir(self.lat, self.game_min);
        let (wx, wz) = w.wind_vec();
        let wind_to = Vec2::new(wx, wz);
        // snow grid: 1 mm of water ≈ 1 cm of snow; melt from warmth, rain and sunshine
        let fall = if snowing { w.rain * dtf / 60.0 } else { 0.0 };
        let melt = if w.t > 0.5 { (0.08 * w.t + 0.1 * w.rain) * dtf / 60.0 } else { 0.0 } + if w.t > -3.0 { sun.y.max(0.0) * 0.06 * (1.0 - w.cloud) * dtf / 60.0 } else { 0.0 };
        self.env.snow_step(fall, w.wind, wind_to, w.wdir, melt, w.t);
        let mean = self.env.mean_snow();
        if self.snow > mean {
            self.moisture += (self.snow - mean) / 25.0;
        }
        self.snow = mean;
        let rain = if snowing { 0.0 } else { w.rain };
        self.rain_today += w.rain * dtf / 60.0;
        let kc = if self.snow > 0.5 { 0.0 } else { 0.9 };
        self.moisture = (self.moisture + (rain - w.et0 * kc) * dtf / 60.0 / 25.0).clamp(0.0, 1.0);
        // open ground and lawn: the rain film (wet = film / 0.3 mm) dries at the open-ground evaporation rate,
        // half in sun, half in shade; dew wets it on clear calm nights
        let de = self.dry_env();
        let e_open = 0.5 * (crate::wash::evap_rate(&de, Vec3::Y, 0.6, 1.0, true) + crate::wash::evap_rate(&de, Vec3::Y, 0.6, 0.0, true));
        self.wet = if rain > 0.2 { 1.0 } else { (self.wet - e_open * dtf / 60.0 / 0.3).clamp(0.0, 1.0) };
        // puddles: ~6 mm of rain fills the low spots; drainage plus evaporation empty them over hours
        self.puddle = (self.puddle + (rain / 6.0 - 0.06 - e_open.max(0.0) / 6.0) * dtf / 60.0).clamp(0.0, 1.0);
        if rain > 0.1 {
            for s in &mut self.surfaces {
                s.water.active = true; // rain soaks every surface; drying takes over afterwards
            }
        }
        if !self.realtime {
            self.dry_surfaces(dtf as f64 / 60.0, false); // sleep, catch-up, time skips: dry in bulk
        }
        if self.moisture < 0.15 && w.t > 25.0 {
            self.dormant_days += dtf / 1440.0;
        } else if self.moisture > 0.3 {
            self.dormant_days = (self.dormant_days - 2.0 * dtf / 1440.0).max(0.0);
        }
        // frost: rime forms on clear cold nights and melts after sunrise, first where the sun reaches
        let env = &mut self.env;
        if w.t < 0.5 && sun.y < 0.05 && w.cloud < 0.65 && w.rh > 0.55 {
            env.frost = (env.frost + dtf / 150.0).min(1.0);
            env.frost_melt = 0.0;
        } else if sun.y > 0.02 {
            env.frost_melt += dtf / 100.0 * (1.0 + w.t.max(0.0) / 4.0);
            if env.frost_melt > 2.0 {
                env.frost = 0.0;
            }
        }
        if w.t > 4.0 {
            env.frost = (env.frost - dtf / 40.0).max(0.0);
        }
        // the pump and the outdoor tap freeze if left full
        if w.t < -1.0 {
            env.frozen_hours += dtf / 60.0;
            if env.frozen_hours > 3.0 {
                if !env.washer_drained && !env.washer_broken {
                    env.washer_broken = true;
                    self.events.push("The hard frost cracked the pressure washer pump: it was never drained.".into());
                    let d = (self.game_min / 1440.0).floor() as i64;
                    env.post(d, "Note to self", "Pressure washer pump cracked", "Should have drained it before the freeze. It will need a new pump before it can be used again.");
                }
                env.tap_frozen = true;
            }
        } else if w.t > 2.0 {
            env.frozen_hours = 0.0;
            env.tap_frozen = false;
        }
        let day = (self.game_min / 1440.0).floor() as i64;
        let mut rng = Rng(hash(self.seed ^ (self.game_min as u64)));
        // storms: debris, cracked panes, clogged gutters; hurricanes cut the power and flood the lot
        if w.gust > 70.0 {
            let n = ((w.gust - 70.0) / 12.0 * dtf / 60.0 * 4.0 + rng.f()) as usize;
            let big = w.wind >= 119.0 || w.gust > 115.0;
            self.env.spawn_debris(n * if big { 3 } else { 1 }, wind_to, rng.0, big);
            self.env.gutter_clog = (self.env.gutter_clog + 0.05 * dtf / 60.0).min(1.0);
            if w.gust > 90.0 {
                self.crack_glass(&mut rng, (w.gust - 90.0) / 20.0 * dtf / 60.0);
            }
        }
        if w.wind >= 119.0 {
            if self.game_min >= self.env.power_out_until {
                self.env.post(day, "Electricity network", "Power cut", "Hurricane damage to the lines: supply to your road is off for about two days. Corded and electric tools will not work.");
            }
            self.env.power_out_until = self.env.power_out_until.max(self.game_min + 2.0 * 1440.0);
            self.puddle = 1.0;
        }
        // hail: cracked greenhouse glass and dents in the car
        if w.hail() && w.t > 0.5 {
            self.env.hail_hits += dtf / 60.0;
            self.crack_glass(&mut rng, dtf / 60.0 * 1.5);
            let car = &mut self.surfaces[SI_CAR];
            for _ in 0..(dtf * 3.0) as usize {
                let i = (rng.f() * car.dmg.len() as f32) as usize % car.dmg.len();
                car.dmg[i] = (car.dmg[i] + 0.5).min(1.0);
            }
            car.dirty = Some([0, 0, car.nu, car.nv]);
        }
        // blocked gutters overflow down the walls in heavy rain
        if self.env.gutter_clog > 0.5 && rain > 2.0 {
            for si in [3usize, 5, 6, 7] {
                let s = &mut self.surfaces[si];
                let top = (s.nv as f32 * 0.88) as usize;
                for iv in top..s.nv {
                    for iu in 0..s.nu {
                        if fbm(self.seed + si as u64, iu as f32 * 0.15, 3.0) > 0.55 {
                            s.g[iv * s.nu + iu][1] = (s.g[iv * s.nu + iu][1] + 0.01 * dtf / 60.0).min(1.0);
                        }
                    }
                }
                s.dirty = Some([0, 0, s.nu, s.nv]);
            }
        }
        self.step2(dtf, &w, 0.0);
        // chemicals: detergent/degreaser dry to residue (faster on hot concrete), acids etch if left
        let now = self.now_rel();
        let dry_after = if w.t > 28.0 { 6.0 } else { 12.0 };
        for s in self.surfaces.iter_mut().filter(|s| s.chem_active) {
            let mut any = false;
            for i in 0..s.g.len() {
                if s.chem_t[i] <= NO_T {
                    continue;
                }
                let age = now - s.chem_t[i];
                match s.chem_k[i] {
                    CH_DETERGENT | CH_DEGREASER if age > dry_after => {
                        s.chem_t[i] = NO_T;
                        s.chem_k[i] = CH_NONE;
                        s.g[i][3] = (s.g[i][3] + 0.15).min(1.0);
                    }
                    CH_EFFLOR if age > 30.0 => {
                        s.dmg[i] = (s.dmg[i] + 0.05).min(1.0);
                        s.chem_t[i] = NO_T;
                        s.chem_k[i] = CH_NONE;
                    }
                    CH_BIOCIDE if age > 8.0 * 1440.0 => {
                        s.chem_t[i] = NO_T;
                        s.chem_k[i] = CH_NONE;
                    }
                    _ => any = true,
                }
            }
            s.chem_active = any;
            s.dirty = Some([0, 0, s.nu, s.nv]);
        }
        // rain rinses biocide-killed growth slowly and keeps surfaces wet
        let _ = ring_hit(Vec3::ZERO);
    }
    fn crack_glass(&mut self, rng: &mut Rng, amount: f32) {
        for si in 10..=13 {
            let s = &mut self.surfaces[si];
            let n = (amount * 6.0 + rng.f()) as usize;
            for _ in 0..n {
                let (cu, cv) = (rng.f() * s.nu as f32, rng.f() * s.nv as f32);
                for k in 0..30 {
                    let a = k as f32 * 2.4;
                    let r = (k as f32).sqrt() * 1.5;
                    let (x, y) = ((cu + a.cos() * r) as usize, (cv + a.sin() * r) as usize);
                    if x < s.nu && y < s.nv {
                        s.dmg[y * s.nu + x] = 1.0;
                    }
                }
            }
            s.dirty = Some([0, 0, s.nu, s.nv]);
        }
    }
    /// Work out each washable texel's grime growth rates (fixed per seed) up front, behind the loading screen,
    /// so the first midnight doesn't stall on them.
    pub fn warm_rates(&mut self) {
        use rayon::prelude::*;
        let seed = self.seed;
        self.surfaces.par_iter_mut().enumerate().filter(|(si, _)| washable(*si)).for_each(|(si, s)| {
            let dens = s.density;
            s.rates = (0..s.nu * s.nv).map(|i| grime_rates(seed, si, ((i % s.nu) as f32 + 0.5) / dens, ((i / s.nu) as f32 + 0.5) / dens)).collect();
        });
    }
    fn daily(&mut self, days: f32) {
        let today0 = (self.game_min / 1440.0).floor() * 1440.0;
        self.chores.retain(|c| c.done.is_none_or(|d| d >= today0 - 1440.0)); // ticked items clear after a day
        let day = self.day();
        if self.rain_today < 1.0 * days {
            self.dry_days += days;
        } else if self.rain_today > 5.0 * days {
            if self.dry_days >= 21.0 && self.env.ban_sent {
                self.env.post(day, "Water company", "Hosepipe ban lifted", "Thank you for saving water. Normal use may resume.");
                self.env.ban_sent = false;
            }
            self.dry_days = 0.0;
        }
        let heavy = self.rain_today > 20.0 * days;
        let hum = 0.5 + self.hour().rh;
        let doy = day_of_year(day);
        let south = self.lat < 0.0;
        let spring = { let d = if south { (doy + 182.0) % 365.0 } else { doy }; (90.0..150.0).contains(&d) };
        let today_day = self.game_min as f32 / 1440.0;
        use rayon::prelude::*;
        let seed = self.seed;
        self.surfaces.par_iter_mut().enumerate().filter(|(si, _)| washable(*si)).for_each(|(si, s)| {
            let dens = s.density;
            if s.rates.len() != s.nu * s.nv {
                s.rates = (0..s.nu * s.nv).map(|i| grime_rates(seed, si, ((i % s.nu) as f32 + 0.5) / dens, ((i / s.nu) as f32 + 0.5) / dens)).collect();
            }
            for iv in 0..s.nv {
                for iu in 0..s.nu {
                    let v = (iv as f32 + 0.5) / dens;
                    let mut r = s.rates[iv * s.nu + iu];
                    r[1] *= hum;
                    if heavy {
                        if SURFS[si].n.y.abs() < 0.5 && v < 0.4 {
                            r[0] += 0.08; // mud splash on wall bases
                        }
                        r[1] *= 1.5; // moss and algae boost
                    }
                    if spring {
                        r[0] += 0.002; // pollen
                    }
                    let i = iv * s.nu + iu;
                    let sealed = if s.seal[i] > today_day { 0.25 } else { 1.0 };
                    let g = &mut s.g[i];
                    for k in 0..4 {
                        g[k] = (g[k] + r[k] * days * sealed).min(1.0);
                    }
                }
            }
            s.dirty = Some([0, 0, s.nu, s.nv]);
        });
        // seasons: autumn leaf fall (also into the gutters)
        let fall = leaf_fall_rate(doy, south);
        let (wx, wz) = self.hour().wind_vec();
        if fall > 0.0 {
            self.env.leaf_fall(fall * days, Vec2::new(wx, wz), self.seed + day as u64);
            self.env.gutter_clog = (self.env.gutter_clog + fall * 0.4 * days).min(1.0);
        }
        let parched = self.dry_days > 14.0 && self.moisture < 0.25;
        self.env.lawn_effects(&mut self.turf.health, &self.turf.kind, parched, days);
        self.turf.dirty = Some([0, 0, TW, TH]);
        // the day's events: log, letters, the neighbour
        let heat = CLIMATES[self.weather.preset].heat;
        let tmax = self.weather.day_summary(day - 1).map_or(0.0, |s| s.1);
        self.hot_days = if tmax > heat { self.hot_days + 1 } else { 0 };
        for e in self.weather.day_events(day - 1, self.dry_days, self.hot_days) {
            let (y, m, d) = civil(day - 1);
            let _ = y;
            self.log.push(format!("{d} {}: {}", MONTHS[m as usize - 1], EVENT_NAMES[e as usize]));
            match e {
                EV_STORM => self.env.post(day, "Mrs Pritchard, next door", "That wind!", "Your oak dropped a few limbs into the lawn last night. Mind the greenhouse glass when you clear up."),
                EV_HURRICANE => self.env.post(day, "Council emergency team", "After the hurricane", "Please report fallen trees blocking the road. Keep clear of downed lines."),
                _ => {}
            }
        }
        if self.dry_days >= 21.0 && !self.env.ban_sent {
            self.env.post(day, "Water company", "Hosepipe ban", "Due to the prolonged dry weather a temporary use ban is now in force. Using a hosepipe to wash paths, cars or to water gardens is prohibited until further notice.");
            self.env.ban_sent = true;
        }
        // snow left on the front path brings a council letter
        let path_snow = self.env.snow_at(10.0, 21.7);
        self.env.snow_on_path_days = if path_snow > 5.0 { self.env.snow_on_path_days + days } else { 0.0 };
        if self.env.snow_on_path_days >= 2.0 {
            self.env.post(day, "Borough council", "Please clear your path", "Residents are reminded to clear snow and ice from the path to their front door. Packed ice is a hazard for delivery staff and neighbours.");
        }
        self.rain_today = 0.0;
        self.clean_cache = self.surfaces.iter().map(|s| s.clean_pct()).collect();
        self.daily2();
    }
    /// Advance the clock to `target`, running every 10-minute step and day boundary crossed.
    pub fn advance_to(&mut self, target: f64, step: f64) {
        while self.next_step <= target {
            let prev = self.game_min;
            self.game_min = self.next_step;
            if (self.game_min / 1440.0).floor() as i64 != (prev / 1440.0).floor() as i64 {
                self.daily(1.0);
            }
            let mod_prev = prev.rem_euclid(1440.0);
            let mod_now = self.game_min.rem_euclid(1440.0);
            if (mod_prev < 360.0 && mod_now >= 360.0) || (self.game_min - prev >= 1440.0) {
                self.briefing = true;
            }
            self.refresh_weather();
            self.step(step);
            self.next_step += step;
        }
        self.game_min = target;
    }
    /// Go to bed: time-lapse to the wake hour (only from the house).
    pub fn sleep(&mut self, wake_hour: f64) -> Result<(), String> {
        if self.pos.xz().distance(DOOR) > 4.0 {
            return Err("Go to the front door of the house to sleep.".into());
        }
        let day0 = (self.game_min / 1440.0).floor() * 1440.0;
        let mut t = day0 + wake_hour * 60.0;
        if t <= self.game_min + 30.0 {
            t += 1440.0;
        }
        self.ff = Some((t, (t - self.game_min) / 6.0)); // ~6 real seconds
        self.battery = 1.0;
        Ok(())
    }
    /// Catch-up after the game was closed: coarse daily steps beyond 14 days, then a time-lapse.
    pub fn catch_up(&mut self, real_elapsed_ms: f64) {
        if !(self.mode == 0 || self.keep_running) || real_elapsed_ms <= 0.0 {
            return;
        }
        let mut gap = real_elapsed_ms / 60_000.0 * self.clock as f64;
        let full = 14.0 * 1440.0;
        if gap > full {
            let coarse = ((gap - full) / 1440.0).floor();
            for _ in 0..coarse as usize {
                self.next_step = self.game_min + 1440.0;
                self.advance_to(self.game_min + 1440.0, 1440.0);
            }
            gap -= coarse * 1440.0;
        }
        if gap > 10.0 {
            self.ff = Some((self.game_min + gap, (gap / 8.0).max(80.0)));
        } else {
            self.advance_to(self.game_min + gap, 10.0); // a short pause in Realistic mode: the clock kept going
        }
    }
    pub fn summary(&self) -> String {
        let (mut fs, mut fn_, mut bs, mut bn) = (0.0, 0, 0.0, 0);
        for z in (0..TH).step_by(4) {
            for x in (0..TW).step_by(4) {
                let i = z * TW + x;
                if self.turf.kind[i] & 15 == LAWN {
                    if x < 200 { fs += self.turf.h[i]; fn_ += 1 } else { bs += self.turf.h[i]; bn += 1 }
                }
            }
        }
        let mut s = format!("Front lawn is {:.0} cm, back lawn {:.0} cm.", fs / fn_.max(1) as f32 / 10.0, bs / bn.max(1) as f32 / 10.0);
        if self.snow > 0.5 {
            s += &format!(" {:.0} cm of snow on the driveway.", self.env.snow_at(10.0, 8.0));
        }
        if !self.env.debris.is_empty() {
            s += &format!(" {} pieces of storm debris on the lot.", self.env.debris.len());
        }
        let unread = self.env.mail.iter().filter(|m| !m.read).count();
        if unread > 0 {
            s += &format!(" {unread} new letters.");
        }
        s += &format!(" Driveway {:.0}% clean.", self.clean_cache[0]);
        s
    }

    pub(crate) fn flatten(&mut self, c: Vec2, r: f32, dir: f32) {
        let (x0, x1) = (((c.x - r) * 10.0).max(0.0) as usize, (((c.x + r) * 10.0).max(0.0) as usize + 1).min(TW));
        let (z0, z1) = (((c.y - r) * 10.0).max(0.0) as usize, (((c.y + r) * 10.0).max(0.0) as usize + 1).min(TH));
        if x0 >= x1 || z0 >= z1 {
            return;
        }
        for z in z0..z1 {
            for x in x0..x1 {
                let p = Vec2::new(x as f32 + 0.5, z as f32 + 0.5) / 10.0;
                if p.distance(c) <= r {
                    self.trample[z * TW + x] = [self.rt, dir];
                }
            }
        }
        let d = [x0, z0, x1, z1];
        self.trample_dirty = Some(match self.trample_dirty { Some(o) => [o[0].min(d[0]), o[1].min(d[1]), o[2].max(d[2]), o[3].max(d[3])], None => d });
    }

    fn collide(&self, mut p: Vec3) -> Vec3 {
        let r = 0.3;
        for b in BOXES.iter().filter(|b| b.solid) {
            let c = Vec2::new(p.x.clamp(b.min.x, b.max.x), p.z.clamp(b.min.z, b.max.z));
            let d = p.xz() - c;
            let l = d.length();
            if l < r {
                let push = if l > 1e-5 { d / l * (r - l) } else { Vec2::X * r };
                p.x += push.x;
                p.z += push.y;
            }
        }
        p.x = p.x.clamp(-8.0, 134.7);
        p.z = p.z.clamp(0.3, 58.7);
        p
    }

    /// CPU ray against washable surfaces (the car as its body box), solid boxes and the ground.
    /// (The GPU nozzle view replaces this for spraying when available; inspect and tests use it.)
    pub fn raycast(&self, ro: Vec3, rd: Vec3, max: f32) -> Option<(f32, Option<(usize, f32, f32)>)> {
        ray(ro, rd, max)
    }
}
/// The lot's static geometry only (surfaces, boxes, ground), so it is usable without a World borrow.
pub fn ray(ro: Vec3, rd: Vec3, max: f32) -> Option<(f32, Option<(usize, f32, f32)>)> {
    {
        let mut best: Option<(f32, Option<(usize, f32, f32)>)> = None;
        let mut take = |t: f32, h: Option<(usize, f32, f32)>| {
            if t > 0.0 && t < max && best.is_none_or(|b| t < b.0) {
                best = Some((t, h));
            }
        };
        for (si, d) in SURFS.iter().enumerate() {
            if si == SI_CAR {
                continue;
            }
            let den = rd.dot(d.n);
            if den.abs() < 1e-5 {
                continue;
            }
            let t = (d.o - ro).dot(d.n) / den;
            let p = ro + rd * t - d.o;
            let (u, v) = (p.dot(d.u), p.dot(d.v));
            if u >= 0.0 && v >= 0.0 && u < d.w && v < d.h {
                if si == SI_TABLE && Vec2::new(u - d.w * 0.5, v - d.h * 0.5).length() > 0.62 {
                    continue;
                }
                take(t, Some((si, u, v)));
            }
        }
        let slab = |mn: Vec3, mx: Vec3| {
            let inv = rd.recip();
            let (t1, t2) = ((mn - ro) * inv, (mx - ro) * inv);
            let (tn, tf) = (t1.min(t2).max_element(), t1.max(t2).min_element());
            (tn <= tf && tf > 0.0).then_some(tn)
        };
        // the car as two boxes, body below the waistline and the narrower cabin above it: one box round the whole
        // car put the crosshair's aim point in mid-air beside the windows, and the washer jet sailed over the roof
        let waist = 0.85;
        let car = [
            (Vec3::new(CAR_X.0, 0.15, CAR_Z.0), Vec3::new(CAR_X.1, waist, CAR_Z.1)),
            (Vec3::new(CAR_X.0 + 1.1, waist, CAR_Z.0 + 0.25), Vec3::new(CAR_X.0 + 3.2, CAR_H, CAR_Z.1 - 0.25)),
        ];
        for (cmn, cmx) in car {
            if let Some(t) = slab(cmn, cmx) {
                let p = ro + rd * t;
                let n = if (p.y - cmx.y).abs() < 0.01 { Vec3::Y } else if (p.z - cmn.z).abs() < 0.01 { Vec3::NEG_Z } else if (p.z - cmx.z).abs() < 0.01 { Vec3::Z } else { Vec3::X };
                let (u, v) = car_uv(p, n);
                take(t, Some((SI_CAR, u, v)));
            }
        }
        for b in BOXES.iter().filter(|b| (b.solid || b.min.y > 1.0) && b.mat != 5 && b.mat != 3) {
            if let Some(t) = slab(b.min, b.max) {
                take(t, None);
            }
        }
        if rd.y < 0.0 {
            take(-ro.y / rd.y, None);
        }
        best
    }
}

impl World {

    pub fn update(&mut self, i: &Input, dt: f32) -> Vec<Spray> {
        self.prompt.clear();
        self.samples_age += dt;
        self.rt += dt;
        // ---- clock ----
        if let Some((target, rate)) = self.ff {
            let t = if i.skip { target } else { (self.game_min + rate * dt as f64).min(target) };
            let step = if rate > 200.0 { 60.0 } else { 10.0 };
            self.advance_to(t, step);
            if self.game_min >= target {
                self.ff = None;
                self.next_step = (self.game_min / 10.0).floor() * 10.0 + 10.0;
                self.events.push(self.summary());
            }
            self.coach_tick(dt);
            return vec![];
        }
        self.realtime = true; // drying is done per frame below, not in the 10-minute steps
        self.advance_to(self.game_min + dt as f64 * self.clock as f64 / 60.0, 10.0);
        self.realtime = false;

        // ---- look and move ----
        self.yaw += i.look.x;
        self.pitch = (self.pitch - i.look.y).clamp(-1.5, 1.5);
        if let Some(t) = i.tool {
            let t = t.min(TOOLS.len() as u8 - 1);
            if t == T_WASHER && self.tool != T_WASHER {
                self.hose = Hose::new(TAP3, self.hand_pos());
            }
            self.tool = t;
            self.last_mow = None;
        }
        let fwd = Vec3::new(self.yaw.cos(), 0.0, self.yaw.sin());
        let right = Vec3::new(-self.yaw.sin(), 0.0, self.yaw.cos());
        let mut speed: f32 = if i.crouch { 0.8 } else if i.sprint { 4.0 } else { 1.6 };
        if self.tool == T_SHOVEL || self.env.held.is_some() {
            speed = speed.min(1.2) * (1.0 - self.shovel_kg() / 45.0).max(0.55); // a heavy blade of wet snow slows you
        }
        if self.tool == T_MOWER {
            speed = if self.mower_def().ride && i.use_ { self.mow_speed_cap() } else { speed.min(self.mow_speed_cap()) };
        }
        speed *= 1.0 - self.x.life.heat * 0.35; // heat strain slows you
        speed *= 1.0 - (self.env.snow_at(self.pos.x, self.pos.z) / 70.0).min(0.6); // wading through snow
        self.crouch = i.crouch;
        let mv = (fwd * i.fwd + right * i.strafe).clamp_length_max(1.0);
        let old = self.pos;
        self.pos = self.collide(self.pos + mv * speed * dt);
        // the hose holds you back once it is taut
        if self.tool == T_WASHER {
            let hand = self.hand_pos();
            self.hose.step(TAP3, hand, dt, BOXES);
            if let Some(lim) = self.hose.reach_limit(hand) {
                let back = hand - lim;
                self.pos.x -= back.x;
                self.pos.z -= back.z;
                self.prompt = "Hose at full length".into();
            }
        }
        let step = self.pos - old;
        if step.length_squared() > 1e-6 {
            // feet (and the mower deck) flatten the grass they pass over
            let dir = step.z.atan2(step.x);
            self.flatten(self.pos.xz(), 0.28, dir);
            if self.tool == T_MOWER {
                self.flatten(self.pos.xz() + Vec2::new(self.yaw.cos(), self.yaw.sin()) * 0.6, 0.33, dir);
            }
        }
        let eye = self.eye();
        let look = self.look_dir();

        // ---- adjust / accessories / chemicals / units ----
        if i.adjust != 0 {
            if self.x.build.is_some() {
                self.x.build_rot += 0.785 * i.adjust as f32;
            } else {
                match self.tool {
                    T_WASHER => self.nozzle = (self.nozzle as i32 + i.adjust).rem_euclid(NOZZLES.len() as i32) as usize,
                    _ => self.adjust2(i.adjust),
                }
            }
        }
        if self.tool == T_MOWER {
            if i.accessory {
                self.swap_mower();
            }
            if i.chemical {
                self.x.bag = !self.x.bag;
                self.events.push(format!("TOAST:{}", if self.x.bag { "Grass bag on: clippings collected for the compost" } else { "Mulching: clippings feed the lawn" }));
            }
        }
        if self.tool == T_WASHER {
            if i.accessory {
                self.attach = (self.attach + 1) % ATTACH.len();
            }
            if i.chemical {
                self.chem = self.chem % 5 + 1;
            }
            if i.unit {
                if self.pos.xz().distance(GARAGE) < 5.0 {
                    self.unit = (self.unit + 1) % UNITS.len();
                    self.events.push(format!("TOAST:Switched to the {}", UNITS[self.unit].name));
                } else {
                    self.prompt = "Change washer units at the garage".into();
                }
            }
        }

        // ---- interact: debris, leaf bag, washer service ----
        if i.interact && !self.interact2(fwd) {
            self.interact(fwd);
        }
        self.frame2(dt);

        // ---- inspect ----
        self.inspect_txt.clear();
        self.overlay = i.inspect && self.tool == T_WASHER;
        if i.inspect {
            self.inspect_txt = self.inspect(eye, look);
            // story marks on walls that are no longer washed (the height chart, the date stone): look closely
            if let Some((t, Some((si, u, v)))) = self.raycast(eye, look, 4.0) {
                for f in crate::story::FINDS.iter() {
                    if let crate::story::Trigger::Wash(fs, u0, v0, u1, v1) = f.trigger {
                        if fs == si && !washable(si) && t < 4.0 && (u0 - 0.3..u1 + 0.3).contains(&u) && (v0 - 0.3..v1 + 0.3).contains(&v) {
                            self.story_trigger(f.trigger);
                        }
                    }
                }
            }
        }

        // ---- tools ----
        let mut sprays = vec![];
        self.spraying = None;
        self.spray_view = None;
        self.x.coach.hurt = None;
        if self.tool != T_WASHER || !i.use_ {
            self.x.coach.spray_g = None;
            self.x.coach.spray_mat = None;
        }
        self.spray_p = 0.0;
        let deck = self.pos.xz() + fwd.xz() * 0.6;
        match self.tool {
            T_WASHER if i.use_ => {
                let u = &UNITS[self.unit];
                let blocked = if self.env.washer_broken {
                    Some("The pump is cracked: it needs repairing")
                } else if self.env.tap_frozen {
                    Some("The outdoor tap is frozen solid")
                } else if !u.gas && !self.power() {
                    Some("Power cut: the electric washer is dead. A gas unit would work")
                } else if u.gas && self.fuel <= 0.0 {
                    Some("Out of fuel: refuel at the garage (E)")
                } else {
                    None
                };
                if let Some(m) = blocked {
                    self.prompt = m.into();
                } else {
                    self.env.washer_drained = false;
                    if u.gas {
                        self.fuel = (self.fuel - dt / 2700.0).max(0.0);
                    }
                    if self.hose.kinked {
                        self.prompt = "Hose kinked: pressure drops. Pull it straight".into();
                    }
                    if self.dry_days >= 21.0 {
                        self.prompt = "Hosepipe ban in force: a neighbour may report you".into(); // the ban matters more than a kink
                    }
                    if self.hour().t < 0.5 && self.prompt.is_empty() {
                        self.prompt = "Below freezing: the rinse water will ice over the ground. Grit it afterwards".into();
                    }
                    sprays = self.spray(eye, look, dt);
                    self.spraying = self.spraying.filter(|&si| washable(si)); // the spray just runs off the house and greenhouse
                }
            }
            _ if self.x.build.is_some() => {
                if i.use_ && self.x.tool_cool <= 0.0 {
                    self.x.tool_cool = 0.6;
                    let msg = self.place_build(deck);
                    self.events.push(format!("TOAST:{msg}"));
                }
            }
            T_MOWER => self.mow(i.use_, dt),
            T_SHOVEL => self.shovel(i.use_, fwd, eye, look),
            T_SALT if i.use_ && self.x.spread_mode != 0 => {
                self.spread2(self.pos.xz() + fwd.xz() * 1.4, dt);
            }
            T_SALT if i.use_ => {
                let c = self.pos.xz() + fwd.xz() * 1.4;
                self.env.spread_salt(c, 1.1, 0.8 * dt);
                // salt scales concrete and stone it lands on
                for si in [0usize, 1] {
                    let d = &SURFS[si];
                    let (u, v) = (c.x - d.o.x, c.y - d.o.z);
                    if u > 0.0 && v > 0.0 && u < d.w && v < d.h {
                        let s = &mut self.surfaces[si];
                        let (iu, iv) = ((u * s.density) as usize, (v * s.density) as usize);
                        let r = (s.density * 1.0) as i32;
                        for dy in -r..=r {
                            for dx in -r..=r {
                                let (x, y) = (iu as i32 + dx, iv as i32 + dy);
                                if x >= 0 && y >= 0 && (x as usize) < s.nu && (y as usize) < s.nv && dx * dx + dy * dy <= r * r {
                                    let k = y as usize * s.nu + x as usize;
                                    s.g[k][3] = (s.g[k][3] + 0.03 * dt).min(1.0);
                                    s.dmg[k] = (s.dmg[k] + 0.004 * dt).min(1.0);
                                }
                            }
                        }
                        s.mark([iu.saturating_sub(r as usize), iv.saturating_sub(r as usize), (iu + r as usize + 1).min(s.nu), (iv + r as usize + 1).min(s.nv)]);
                    }
                }
            }
            T_RAKE if i.use_ => {
                if self.env.leaf_bag >= 1.0 {
                    self.prompt = "Leaf bag full: empty it at the compost bins (E)".into();
                } else if let Some(prev) = self.last_mow {
                    if prev.distance(deck) > 0.05 {
                        self.env.leaf_bag = (self.env.leaf_bag + self.env.rake(prev, deck, 0.35)).min(1.0);
                        self.last_mow = Some(deck);
                        self.x.sounds.push("rake".into());
                    }
                } else {
                    self.last_mow = Some(deck);
                }
            }
            T_SALT | T_RAKE | T_WASHER => self.last_mow = None,
            _ => {
                self.last_mow = None;
                self.tool2(i.use_, dt, fwd, eye, look);
            }
        }
        // runoff on every wet surface; biocide that runs off kills what it lands on
        use rayon::prelude::*;
        // per-frame work: only wake the thread pool when several surfaces carry water (idle workers spinning cost iGPU clocks)
        let exits: Vec<(Vec3, f32)> = if self.surfaces.iter().filter(|s| s.water.active).count() > 1 {
            self.surfaces.par_iter_mut().enumerate().filter(|(_, s)| s.water.active).flat_map_iter(|(si, s)| s.water_flow(si, dt)).collect()
        } else {
            self.surfaces.iter_mut().enumerate().filter(|(_, s)| s.water.active).flat_map(|(si, s)| s.water_flow(si, dt)).collect()
        };
        // drying runs on game time (the clock multiplier), in step with the weather
        self.dry_surfaces(dt as f64 * self.clock as f64 / 3600.0, true);
        for (p, bio) in exits {
            if bio <= 0.0 {
                continue;
            }
            if let Some(c) = self.turf.cell(p.x, p.z) {
                let (cx, cz) = (c % TW, c / TW);
                for dz in -3i32..=3 {
                    for dx in -3i32..=3 {
                        let (x, z) = (cx as i32 + dx, cz as i32 + dz);
                        if x >= 0 && z >= 0 && (x as usize) < TW && (z as usize) < TH {
                            let k = z as usize * TW + x as usize;
                            self.turf.health[k] = (self.turf.health[k] - bio * 2.0).max(0.0);
                        }
                    }
                }
                self.turf.dirty = Some([cx.saturating_sub(4), cz.saturating_sub(4), (cx + 5).min(TW), (cz + 5).min(TH)]);
            }
            if (p.x > 18.5 && p.x < 20.0 && p.z > 12.0 && p.z < 17.6) || (p.x > 20.2 && p.x < 21.7 && p.z > 19.7 && p.z < 24.4) {
                self.plant_damage = (self.plant_damage + bio).min(1.0); // the flower borders
            }
        }
        self.place_hints();
        if let Some(si) = self.x.coach.hurt {
            let what = match SURFS[si].mat { S_CAR => "stripping the paint", S_CLAD | S_DECK | S_TEAK => "furring the wood", _ => "etching the surface" };
            self.prompt = format!("Too close: you're {what}. Step back or use a wider tip");
        }
        if self.pos.xz().distance(DOOR) < 3.0 && self.prompt.is_empty() {
            self.prompt = "Front door. Phone (P) > Sleep".into();
        }
        if self.prompt.is_empty() {
            if let Some(hint) = self.hint2(fwd).or_else(|| self.hint(fwd)) {
                self.prompt = hint;
            }
        }
        self.coach_tick(dt);
        sprays
    }

    fn hint(&self, fwd: Vec3) -> Option<String> {
        let ahead = self.pos.xz() + fwd.xz() * 1.0;
        if self.env.held.is_some() {
            return Some(if self.pos.xz().distance(COMPOST) < 3.0 { "E: drop it on the compost heap".into() } else { "Carrying debris. E: drop".into() });
        }
        if let Some(k) = self.env.debris_near(ahead, 1.6) {
            return Some(if self.env.debris[k].kind == 3 { "Fallen tree: needs a chainsaw".into() } else { "E: pick up the debris".into() });
        }
        if self.env.leaf_bag > 0.0 && self.pos.xz().distance(COMPOST) < 3.0 {
            return Some("E: empty the leaf bag".into());
        }
        if self.tool == T_WASHER && self.pos.xz().distance(GARAGE) < 4.0 {
            let u = &UNITS[self.unit];
            return Some(format!("E: service the washer ({}{}). V: change unit", if u.gas { "refuel, " } else { "" }, if self.env.washer_drained { "prime pump" } else { "drain pump for winter" }));
        }
        None
    }

    fn interact(&mut self, fwd: Vec3) {
        let ahead = self.pos.xz() + fwd.xz() * 1.0;
        if let Some(mut d) = self.env.held.take() {
            if self.pos.xz().distance(COMPOST) < 3.0 {
                self.events.push("TOAST:Debris composted".into());
            } else {
                d.p = [ahead.x, 0.0, ahead.y];
                self.env.debris.push(d);
            }
            return;
        }
        if self.env.leaf_bag > 0.0 && self.pos.xz().distance(COMPOST) < 3.0 {
            self.env.leaf_bag = 0.0;
            self.events.push("TOAST:Leaves added to the compost".into());
            return;
        }
        if let Some(k) = self.env.debris_near(ahead, 1.6) {
            if self.env.debris[k].kind == 3 {
                self.events.push("TOAST:Too big to move by hand: it needs a chainsaw".into());
            } else {
                self.env.held = Some(self.env.debris.remove(k));
            }
            return;
        }
        if self.tool == T_WASHER && self.pos.xz().distance(GARAGE) < 4.0 {
            if UNITS[self.unit].gas {
                self.fuel = 1.0;
            }
            if !self.env.washer_broken {
                self.env.washer_drained = !self.env.washer_drained;
                self.events.push(format!("TOAST:{}", if self.env.washer_drained { "Pump drained and stored for the cold" } else { "Pump primed and ready" }));
            }
        }
    }

    /// The nozzle-view camera while spraying (the renderer draws it and returns samples a frame later).
    fn view_for(&self) -> NozzleView {
        let (_, right, _) = self.cam_basis();
        let dir = self.lance_dir();
        let up = right.cross(dir).normalize_or(Vec3::Y);
        let fan = match self.nozzle {
            0 => 1.2,
            NZ_TURBO => 26.0,
            n => NOZZLES[n].1,
        };
        NozzleView { origin: self.nozzle_pos(), dir, up, fan_deg: fan, thick_deg: if self.nozzle == NZ_TURBO { 26.0 } else { 2.0 } }
    }

    fn spray(&mut self, eye: Vec3, look: Vec3, dt: f32) -> Vec<Spray> {
        let _ = (eye, look);
        let u = &UNITS[self.unit];
        let (_, fan, k, _) = NOZZLES[self.nozzle];
        let p0 = u.p0 * if self.hose.kinked { 0.35 } else { 1.0 };
        let now = self.now_rel();
        let day = self.game_min as f32 / 1440.0;
        let temp = self.hour().t;
        let mut out = vec![];
        let jet = |p: f32, r: f32, soap: bool| Jet { p, r, soap, chem: 0, hot: false, dt, now, day, temp };
        let (chem, hot) = (self.chem, u.hot);
        let soap = self.nozzle == NZ_SOAP;
        // surface cleaner: a disc on the ground with two spinning jets: even, streak-free, floors only
        if self.attach == 1 {
            let (look, _, _) = self.cam_basis();
            let c = self.pos + Vec3::new(look.x, 0.0, look.z).normalize_or(Vec3::X) * 0.9;
            match self.raycast(c + Vec3::Y * 0.8, Vec3::NEG_Y, 1.0) {
                Some((_, Some((si, uu, vv)))) if is_floor(si) => {
                    let mut j = jet(p0 * 0.55 * 0.4, 0.23, false);
                    j.chem = chem;
                    j.hot = hot;
                    stamp(&mut self.surfaces[si], si, uu, vv, &j);
                    self.spraying = Some(si);
                    self.seen[si] = true;
                    self.spray_p = j.p;
                    self.spray_dist = 0.05;
                    self.coach_sample(si, uu, vv, j.p, false, hot, dt);
                    out.push(Spray { from: c + Vec3::Y * 0.12, to: c });
                }
                _ => self.prompt = "The surface cleaner only works on flat paving and decking".into(),
            }
            self.check_finds(dt);
            return out;
        }
        let view = self.view_for();
        self.spray_view = Some(view);
        let side = view.dir.cross(view.up).normalize_or(Vec3::X);
        let fresh = !self.nozzle_samples.is_empty() && self.samples_age < 0.25;
        let mut hits: Vec<(usize, f32, f32, f32, f32, f32)> = vec![]; // si, u, v, t, cos, ang
        if fresh {
            for s in &self.nozzle_samples {
                if s.si >= 0 {
                    hits.push((s.si as usize, s.u, s.v, s.t, s.cos, s.ang));
                }
            }
            // visual jets: a fan of 12 lines at the sampled distances
            for kk in 0..12 {
                let a = kk as f32 / 11.0 - 0.5;
                let t = self.nozzle_samples.iter().min_by(|x, y| (x.ang - a).abs().total_cmp(&(y.ang - a).abs())).map_or(4.0, |s| if s.si == -3 { 6.0 } else { s.t });
                let ang = a * view.fan_deg.to_radians();
                let rd = (view.dir * ang.cos() + side * ang.sin()).normalize();
                out.push(Spray { from: view.origin, to: view.origin + rd * t.min(6.0) });
            }
        } else {
            let rays = if fan == 0.0 { 1 } else { 16 };
            for r in 0..rays {
                let a = if rays == 1 { 0.0 } else { r as f32 / (rays - 1) as f32 - 0.5 };
                let ang = a * view.fan_deg.to_radians();
                let rd = (view.dir * ang.cos() + side * ang.sin()).normalize();
                let hit = self.raycast(view.origin, rd, 6.0);
                let t = hit.map_or(6.0, |h| h.0);
                out.push(Spray { from: view.origin, to: view.origin + rd * t });
                if let Some((t, Some((si, uu, vv)))) = hit {
                    let n = if si == SI_CAR { Vec3::Y } else { SURFS[si].n };
                    hits.push((si, uu, vv, t, rd.dot(n).abs().max(0.3), a));
                }
            }
        }
        let (mut centre, mut gutter) = ((f32::MAX, None), false);
        let n_hits = hits.len().max(1) as f32;
        let per_sample = if fresh { 16.0 / n_hits.max(16.0) } else { 1.0 };
        for (si, uu, vv, t, cos, a) in hits {
            let mut p = p0 * k / (1.0 + (t / D0).powi(2)) * cos;
            let mut r = if fan == 0.0 { 0.008 + 0.01 * t } else { (0.6 * 2.0 * t * (view.fan_deg.to_radians() / 2.0).tan() / 16.0 + 0.004).max(0.02) };
            let (mut su, mut sv) = (uu, vv);
            if self.nozzle == NZ_TURBO {
                // rotary turbo: a 0° jet whirling round a cone; dwell unevenly and it leaves swirls
                let th = self.rt * 45.0 + a * 40.0;
                let rr = t * (12.5f32).to_radians().tan();
                su += th.cos() * rr * 0.6;
                sv += th.sin() * rr * 0.6;
                p = p0 / (1.0 + (t / D0).powi(2)) * cos * 0.6;
                r = 0.012 + 0.01 * t;
            }
            let mut j = jet(p, r, soap);
            j.chem = chem;
            j.hot = hot;
            j.dt = dt * per_sample;
            stamp(&mut self.surfaces[si], si, su, sv, &j);
            self.spraying = Some(si);
            self.seen[si] = true;
            self.spray_p = self.spray_p.max(p);
            self.spray_dist = t;
            if a.abs() < centre.0 {
                centre = (a.abs(), Some((si, su, sv, p)));
            }
            if !soap && washable(si) && p > damage_strength(si, sv) {
                self.x.coach.hurt = Some(si);
            }
            gutter |= self.attach == 2 && is_house_surf(si) && sv > SURFS[si].h * 0.6;
        }
        if gutter {
            self.env.gutter_clog = (self.env.gutter_clog - 0.025 * dt).max(0.0); // the lance flushes the eaves out
        }
        if let Some((si, u, v, p)) = centre.1 {
            self.coach_sample(si, u, v, p, soap, hot, dt);
        }
        self.check_finds(dt);
        out
    }

    /// What the middle of the jet is doing, for the coach and the HUD: the grime there, whether this pressure can
    /// shift it, and how long the surface has stayed barely clean.
    fn coach_sample(&mut self, si: usize, u: f32, v: f32, p: f32, soap: bool, hot: bool, dt: f32) {
        if !washable(si) {
            return;
        }
        let s = &self.surfaces[si];
        let i = texel(s, u, v);
        let g = s.g[i];
        let thr = thresholds(s, i, self.now_rel(), hot);
        let c = &mut self.x.coach;
        c.spray_g = Some(g);
        c.spray_mat = Some(SURFS[si].mat);
        if soap {
            c.soap = Some((self.chem, self.game_min));
            return;
        }
        for k in 0..3 {
            // mineral has its own tip: no pressure ever moves it
            c.stuck[k] = if g[k] > 0.1 && p <= thr[k] { c.stuck[k] + dt } else { 0.0 };
        }
        c.low_clean = if self.clean_cache[si] < 5.0 { c.low_clean + dt } else { 0.0 };
    }

    fn check_finds(&mut self, dt: f32) {
        self.find_timer -= dt;
        if self.find_timer > 0.0 {
            return;
        }
        self.find_timer = 0.5;
        if let Some(si) = self.spraying {
            self.clean_cache[si] = self.surfaces[si].clean_pct();
        }
        // story finds hidden under grime surface when that patch is washed clean
        for f in crate::story::FINDS.iter() {
            if let crate::story::Trigger::Wash(si, u0, v0, u1, v1) = f.trigger {
                if Some(si) == self.spraying && self.surfaces[si].region_grime(u0, v0, u1, v1) < 0.15 {
                    self.story_trigger(f.trigger);
                }
            }
        }
    }

    /// Samples from the GPU nozzle view (rendered a frame or two ago).
    pub fn set_nozzle_samples(&mut self, s: Vec<NozzleSample>) {
        self.nozzle_samples = s;
        self.samples_age = 0.0;
    }

    fn inspect(&mut self, eye: Vec3, look: Vec3) -> String {
        match self.raycast(eye, look, 15.0) {
            Some((_, Some((si, u, v)))) => {
                self.seen[si] = true;
                let s = &self.surfaces[si];
                let i = ((v * s.density) as usize).min(s.nv - 1) * s.nu + ((u * s.density) as usize).min(s.nu - 1);
                let g = s.g[i];
                let chem = if s.chem_t[i] > NO_T { format!("\n{} on, {:.0} min", CHEMICALS[s.chem_k[i] as usize], self.now_rel() - s.chem_t[i]) } else { String::new() };
                let sealed = if s.seal[i] > self.game_min as f32 / 1440.0 { "  Sealed" } else { "" };
                format!(
                    "{}: {:.0}% clean{sealed}\nDirt {:.0}%  Organic {:.0}%  Stains {:.0}%  Mineral {:.0}%\nDamage {:.0}%{chem}",
                    SURFS[si].name, self.clean_cache[si], g[0] * 100.0, g[1] * 100.0, g[2] * 100.0, g[3] * 100.0, s.dmg[i] * 100.0
                )
            }
            Some((t, None)) => {
                let p = eye + look * t;
                let snow = self.env.snow_at(p.x, p.z);
                let snow_txt = if snow > 0.3 { format!("\nSnow {snow:.0} cm") } else { String::new() };
                if let Some(b) = self.x.garden.bed_at(p.xz()) {
                    return self.bed_text(b, p.xz()) + &snow_txt;
                }
                match self.turf.cell(p.x, p.z) {
                    Some(c) if self.turf.kind[c] & 15 <= MEADOW => {
                        self.seen[if p.x < 20.0 { SEEN_FRONT } else { SEEN_BACK }] = true;
                        let state = if self.dormant_days > 7.0 { "dormant" } else if self.turf.health[c] < 0.4 { "stressed / scalped" } else { "healthy" };
                        let leaves = if self.env.leaves[c] > 0.3 { "  Leaf litter" } else { "" };
                        let moist = crate::soil::cell(p.x, p.z).map_or(self.moisture, |i| self.soil.moist[i]);
                        let sick = if self.turf.health[c] < 0.6 && self.dormant_days <= 7.0 { "\nSomething's wrong here: P › Lawn, then the soil kit" } else { "" };
                        format!(
                            "{}: {:.0} mm, {}{leaves}\nHealth {:.0}%  Soil moisture {:.0}%  Soil {:.0}°C{snow_txt}{sick}",
                            if self.turf.kind[c] & 15 == MEADOW { "Meadow" } else { "Lawn" },
                            self.turf.h[c],
                            state,
                            self.turf.health[c] * 100.0,
                            moist * 100.0,
                            self.hour().soil_t
                        )
                    }
                    Some(c) => format!("{}{snow_txt}", ["", "", "Soil bed", "Gravel", "Hard surface", "Building"][(self.turf.kind[c] & 15).min(5) as usize]),
                    None => "Outside the property".into(),
                }
            }
            None => String::new(),
        }
    }

    /// What F shows on a bed: its soil and weeds, and the plant you're looking at.
    pub(crate) fn bed_text(&self, b: usize, at: Vec2) -> String {
        let g = &self.x.garden;
        let bed = &g.beds[b];
        let soil = if bed.moist < 0.25 { "dry: water it" } else if bed.moist > 1.05 { "waterlogged" } else if bed.moist < 0.4 { "drying" } else { "moist" };
        let mut t = format!("{}\nSoil {:.0}% ({soil})  Weeds {:.0}%{}", bed.name, bed.moist * 100.0, bed.weeds * 100.0, if bed.mulch > 0.2 { "  Mulched" } else { "" });
        if let Some(i) = g.plant_near(at, 0.5) {
            let pl = &g.plants[i];
            let s = &crate::garden::SPECIES[pl.sp as usize];
            let pest = ["", "aphids", "slugs", "caterpillars", "birds", "rabbits"][pl.pest_kind.min(5) as usize];
            t += &format!(
                "\n{}: {}{}  Health {:.0}%{}",
                s.name,
                crate::garden::STAGES[pl.stage.min(7) as usize],
                if pl.ripe >= 0.95 && s.harvest.1 > 0.0 { ", ripe (E: harvest)" } else { "" },
                pl.health * 100.0,
                if pest.is_empty() { String::new() } else { format!("  Pests: {pest}") }
            );
        }
        t
    }

    /// Frost lingers longest over things buried shallow (the old path, and rubble and objects in the top 30 cm): flag
    /// their turf cells for the frost shader (kind bit 64). Called after the soil changes: a new lot, a load, a dig filled.
    pub fn mark_buried(&mut self) {
        use crate::soil::{C_OBJECT, C_RUBBLE, SCELL, SW};
        for i in 0..self.turf.kind.len() {
            let (x, z) = ((i % TW) as f32 / 10.0 + 0.05, (i / TW) as f32 / 10.0 + 0.05);
            let path = crate::env::buried_at(x, z) & crate::env::B_PATH;
            let si = (z / SCELL) as usize * SW + (x / SCELL) as usize;
            let hard = self.soil.cause.get(si).is_some_and(|&c| matches!(c, C_OBJECT | C_RUBBLE) && self.soil.depth[si] <= 30);
            self.turf.kind[i] = (self.turf.kind[i] & !crate::env::B_PATH) | if hard { crate::env::B_PATH } else { path };
        }
        self.turf.dirty = Some([0, 0, TW, TH]);
    }

    /// Curb appeal 0-100 from what a passer-by sees: front 70%, back 30%.
    pub fn curb_appeal(&self) -> (f32, Vec<(String, f32)>) {
        let lawn = |x0: usize, x1: usize| {
            let (mut n, mut s, mut s2, mut hp, mut st) = (0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32);
            for z in (0..TH).step_by(3) {
                for x in (x0..x1).step_by(3) {
                    let i = z * TW + x;
                    if self.turf.kind[i] & 15 == LAWN {
                        let h = self.turf.h[i];
                        n += 1.0;
                        s += h;
                        s2 += h * h;
                        hp += self.turf.health[i];
                        st += (self.turf.stripe[i] > 0.3) as u8 as f32;
                    }
                }
            }
            let n = n.max(1.0);
            let (mean, sd) = (s / n, (s2 / n - (s / n).powi(2)).max(0.0).sqrt());
            let dorm = (1.0 - self.dormant_days / 14.0).clamp(0.3, 1.0);
            100.0 * (0.3 * (1.0 - sd / 30.0).clamp(0.0, 1.0) + 0.35 * hp / n * dorm + 0.2 * (1.0 - (mean - 50.0).abs() / 60.0).clamp(0.0, 1.0) + 0.15 * st / n)
        };
        let c = &self.clean_cache;
        let debris_pen = (self.env.debris.len() as f32 * 2.0).min(30.0);
        let items = vec![
            ("Front lawn".to_string(), lawn(0, 200)),
            ("Driveway".to_string(), c[0]),
            ("House front".to_string(), c[3]),
            ("Garage door".to_string(), c[2]),
            ("Car".to_string(), c[SI_CAR]),
            ("Back lawn".to_string(), lawn(400, TW)),
            ("Patio".to_string(), c[1]),
            ("Greenhouse glass".to_string(), (c[10] + c[11] + c[12] + c[13]) / 4.0),
            ("Storm debris".to_string(), 100.0 - debris_pen * 3.0),
        ];
        let front = 0.35 * items[0].1 + 0.25 * items[1].1 + 0.2 * items[2].1 + 0.1 * items[3].1 + 0.1 * items[4].1;
        let back = 0.6 * items[5].1 + 0.2 * items[6].1 + 0.2 * items[7].1;
        let snow_pen = if self.env.snow_at(10.0, 21.7) > 3.0 { 0.85 } else { 1.0 };
        (((0.7 * front + 0.3 * back) * snow_pen - debris_pen).max(0.0), items)
    }

    pub fn agenda(&self) -> Vec<String> {
        let mut a = self.weather.warnings(self.game_min, self.dry_days);
        a.extend(self.todo_items().into_iter().map(|(_, t)| t));
        if self.env.washer_broken {
            a.push("Pressure washer pump cracked by frost".into());
        }
        if !self.power() {
            a.push("Power cut: electric tools are out".into());
        }
        a
    }
    /// Jobs that need doing right now, each with a stable key (the chore list tracks them by key).
    pub fn todo_items(&self) -> Vec<(String, String)> {
        let mut a = vec![];
        for (si, d) in SURFS.iter().enumerate() {
            if self.seen[si] && self.clean_cache[si] < 80.0 {
                a.push((format!("wash:{si}"), format!("Wash the {} ({:.0}% clean)", d.name.to_lowercase(), self.clean_cache[si])));
            }
        }
        let avg = |x0: usize, x1: usize| {
            let (mut s, mut n) = (0.0, 0);
            for z in (0..TH).step_by(5) {
                for x in (x0..x1).step_by(5) {
                    if self.turf.kind[z * TW + x] & 15 == LAWN {
                        s += self.turf.h[z * TW + x];
                        n += 1;
                    }
                }
            }
            s / n.max(1) as f32
        };
        // no mowing while the grass is dormant in the cold: it isn't growing, and cutting it only stresses it
        let growing = self.weather.day_summary((self.game_min / 1440.0).floor() as i64).is_none_or(|s| s.1 >= 8.0);
        for (k, name, x0, x1) in [(SEEN_FRONT, "front", 0, 200), (SEEN_BACK, "back", 400, TW)] {
            let h = avg(x0, x1);
            if self.seen[k] && h > 65.0 && growing {
                a.push((format!("mow:{name}"), format!("Mow the {name} lawn (avg {h:.0} mm, max 1/3 per cut)")));
            }
        }
        if !self.env.debris.is_empty() {
            a.push(("debris".into(), format!("Clear storm debris ({} pieces)", self.env.debris.len())));
        }
        if self.env.snow_at(10.0, 21.7) > 3.0 {
            a.push(("shovel".into(), "Shovel the front path and driveway".into()));
        }
        if self.env.gutter_clog > 0.6 {
            a.push(("gutters".into(), "Clear the gutters with the extension lance".into()));
        }
        if self.env.leaves.iter().step_by(211).any(|l| *l > 0.6) {
            a.push(("rake".into(), "Rake the autumn leaves before they smother the lawn".into()));
        }
        if self.env.mail.iter().any(|m| !m.read) {
            a.push(("mail".into(), "Read the post".into()));
        }
        a
    }
    /// Sync the to-do list with the lot: new jobs appear, jobs that no longer need doing cross themselves off.
    pub fn refresh_chores(&mut self) {
        let need = self.todo_items();
        let now = self.game_min;
        for (k, t) in &need {
            match self.chores.iter_mut().find(|c| &c.key == k && c.done.is_none()) {
                Some(c) => c.text = t.clone(),
                None => {
                    // the same job crossed off in the last few hours stays crossed off (no flicker at the threshold)
                    if !self.chores.iter().any(|c| &c.key == k && c.done.is_some_and(|d| now - d < 240.0)) {
                        self.chores.push(Chore { key: k.clone(), text: t.clone(), added: now, done: None, custom: false });
                    }
                }
            }
        }
        for c in self.chores.iter_mut().filter(|c| !c.custom && c.done.is_none()) {
            if !need.iter().any(|(k, _)| *k == c.key) {
                c.done = Some(now);
                if let Some(p) = c.text.find(" (") {
                    c.text.truncate(p); // drop the stale "(43% clean)" detail
                }
            }
        }
    }
    pub fn save(&self, real_ms: f64) -> Vec<u8> {
        let q = |x: f32| (x.clamp(0.0, 1.0) * 255.0).round() as u8;
        let epoch_day = (self.epoch / 1440.0) as f32;
        let s = SaveData {
            version: SAVE_VERSION,
            seed: self.seed,
            mode: self.mode,
            city: self.city.clone(),
            lat: self.lat,
            lon: self.lon,
            game_min: self.game_min,
            epoch: self.epoch,
            real_ms,
            clock: self.clock,
            keep_running: self.keep_running,
            weather: self.weather.clone(),
            env: [self.moisture, self.snow, self.wet, self.dry_days, self.dormant_days, self.rain_today, self.puddle, self.plant_damage],
            player: [self.pos.x, self.pos.z, self.yaw, self.pitch, self.mow_h, self.battery, self.fuel],
            tool: [self.tool, self.nozzle as u8, self.unit as u8, self.attach as u8, self.chem],
            hot_days: self.hot_days,
            finds: self.finds.clone(),
            journal: self.journal.clone(),
            seen: self.seen.to_vec(),
            log: self.log.clone(),
            turf_h: self.turf.h.iter().map(|&h| (h * 10.0).min(65535.0) as u16).collect(),
            turf_health: self.turf.health.iter().map(|&x| q(x)).collect(),
            turf_stripe: (0..self.turf.h.len()).map(|i| self.turf.sdir[i] << 6 | (self.turf.stripe[i] * 63.0) as u8).collect(),
            grime: self.surfaces.iter().map(|s| s.g.iter().map(|g| g.map(q)).collect()).collect(),
            damage: self.surfaces.iter().map(|s| s.dmg.iter().map(|&x| q(x)).collect()).collect(),
            seal: self.surfaces.iter().map(|s| s.seal.iter().map(|&d| (d - epoch_day).clamp(0.0, 65535.0) as u16).collect()).collect(),
            snow: self.env.snow.iter().map(|&c| (c * 10.0).min(65535.0) as u16).collect(),
            salt: self.env.salt.iter().map(|&x| q(x)).collect(),
            leaves: self.env.leaves.iter().map(|&x| q(x / 1.5)).collect(),
            debris: self.env.debris.clone(),
            mail: self.env.mail.clone(),
            flags: [self.env.washer_drained, self.env.washer_broken, self.env.ban_sent, self.env.tap_frozen],
            env2: [self.env.frost, self.env.frost_melt, self.env.gutter_clog, self.env.leaf_bag, self.env.snow_on_path_days, self.env.frozen_hours],
            power_out_until: self.env.power_out_until,
            chores: self.chores.clone(),
            soil: self.soil.pack(),
            ext: serde_json::to_vec(&self.x).unwrap_or_default(),
        };
        postcard::to_allocvec(&s).unwrap_or_default()
    }
    pub fn load(bytes: &[u8]) -> Result<Self, String> {
        let version = postcard::from_bytes::<(u32,)>(bytes).map_err(|e| format!("save unreadable: {e}"))?.0;
        if version == 1 {
            return Self::load_v1(bytes);
        }
        if version > SAVE_VERSION {
            return Err(format!("save version {version} is newer than this game"));
        }
        let mut s: SaveData = postcard::from_bytes(&v2_to_v3(bytes, version)).map_err(|e| format!("save unreadable: {e}"))?;
        if s.grime.len() == SURFS.len() + 1 {
            // saved with the timber deck (since removed): drop its surface, the later ones move down one
            s.grime.remove(SI_OLD_DECK);
            s.damage.remove(SI_OLD_DECK);
            s.seal.remove(SI_OLD_DECK);
            if s.seen.len() > SURFS.len() {
                s.seen.remove(SI_OLD_DECK);
                s.seen.insert(SURFS.len(), false);
            }
        }
        let mut w = World::new(NewGame { seed: s.seed, mode: s.mode, preset: s.weather.preset, lat: s.lat, lon: s.lon, city: s.city, start_min: s.game_min });
        w.game_min = s.game_min;
        w.epoch = s.epoch;
        w.clock = s.clock;
        w.keep_running = s.keep_running;
        w.weather = s.weather;
        [w.moisture, w.snow, w.wet, w.dry_days, w.dormant_days, w.rain_today, w.puddle, w.plant_damage] = s.env;
        w.pos = Vec3::new(s.player[0], 0.0, s.player[1]);
        (w.yaw, w.pitch, w.mow_h, w.battery, w.fuel) = (s.player[2], s.player[3], s.player[4], s.player[5], s.player[6]);
        w.tool = s.tool[0].min(TOOLS.len() as u8 - 1);
        w.nozzle = (s.tool[1] as usize).min(NOZZLES.len() - 1);
        w.unit = (s.tool[2] as usize).min(UNITS.len() - 1);
        w.attach = (s.tool[3] as usize).min(ATTACH.len() - 1);
        w.chem = s.tool[4].clamp(1, 5);
        w.hot_days = s.hot_days;
        w.finds = s.finds;
        w.journal = s.journal;
        for (k, v) in s.seen.iter().enumerate().take(20) {
            w.seen[k] = *v;
        }
        w.log = s.log;
        w.briefing = false;
        let n = TW * TH;
        if s.turf_h.len() != n || s.grime.len() != SURFS.len() || s.snow.len() != n {
            return Err("save is corrupt".into());
        }
        for i in 0..n {
            w.turf.h[i] = s.turf_h[i] as f32 / 10.0;
            w.turf.health[i] = s.turf_health[i] as f32 / 255.0;
            w.turf.sdir[i] = s.turf_stripe[i] >> 6;
            w.turf.stripe[i] = (s.turf_stripe[i] & 63) as f32 / 63.0;
            w.env.snow[i] = s.snow[i] as f32 / 10.0;
            w.env.salt[i] = s.salt[i] as f32 / 255.0;
            w.env.leaves[i] = s.leaves[i] as f32 / 255.0 * 1.5;
        }
        let epoch_day = (w.epoch / 1440.0) as f32;
        for (si, surf) in w.surfaces.iter_mut().enumerate() {
            if s.grime[si].len() != surf.g.len() || s.damage[si].len() != surf.g.len() || s.seal[si].len() != surf.g.len() {
                continue; // the surface was resized (the house walls when the model replaced the box house): keep fresh grime
            }
            if !washable(si) {
                continue; // no longer washed: it stays clean
            }
            for i in 0..surf.g.len() {
                surf.g[i] = s.grime[si][i].map(|x| x as f32 / 255.0);
                surf.dmg[i] = s.damage[si][i] as f32 / 255.0;
                surf.seal[i] = if s.seal[si][i] > 0 { epoch_day + s.seal[si][i] as f32 } else { 0.0 };
            }
        }
        w.env.debris = s.debris;
        w.env.mail = s.mail;
        w.chores = s.chores;
        if !s.ext.is_empty() {
            if let Ok(x) = serde_json::from_slice::<crate::game::Ext>(&s.ext) {
                w.x = x;
            }
        }
        if !w.x.started {
            w.x = crate::game::Ext::new(w.seed); // a pre-v4 save: start the new systems fresh
        }
        for &f in &w.finds {
            w.x.story.add(f as usize, w.day()); // the two finds from before the story layer
        }
        if !s.soil.is_empty() && !w.soil.unpack(&s.soil) {
            web_log("soil grid unreadable; regenerated");
        }
        w.mark_buried();
        w.mow_h = w.deck_h();
        [w.env.washer_drained, w.env.washer_broken, w.env.ban_sent, w.env.tap_frozen] = s.flags;
        [w.env.frost, w.env.frost_melt, w.env.gutter_clog, w.env.leaf_bag, w.env.snow_on_path_days, w.env.frozen_hours] = s.env2;
        w.env.power_out_until = s.power_out_until;
        w.next_step = (w.game_min / 10.0).floor() * 10.0 + 10.0;
        w.clean_cache = w.surfaces.iter().map(|s| s.clean_pct()).collect();
        w.refresh_weather();
        w.warm_rates();
        Ok(w)
    }
    /// Migration from save version 1 (5 surfaces, 7-field weather hours).
    fn load_v1(bytes: &[u8]) -> Result<Self, String> {
        let s: SaveDataV1 = postcard::from_bytes(bytes).map_err(|e| format!("save unreadable: {e}"))?;
        let weather: Weather = s.weather.into();
        let mut w = World::new(NewGame { seed: s.seed, mode: s.mode, preset: weather.preset, lat: s.lat, lon: s.lon, city: s.city, start_min: s.game_min });
        w.game_min = s.game_min;
        w.epoch = s.epoch;
        w.clock = s.clock;
        w.keep_running = s.keep_running;
        w.weather = weather;
        [w.moisture, w.snow, w.wet, w.dry_days, w.dormant_days, w.rain_today] = s.env;
        w.pos = Vec3::new(s.player[0], 0.0, s.player[1]);
        (w.yaw, w.pitch, w.mow_h, w.battery) = (s.player[2], s.player[3], s.player[4], s.player[5]);
        (w.tool, w.nozzle) = (s.tool[0].min(2), (s.tool[1] as usize).min(4));
        w.finds = s.finds;
        w.journal = s.journal;
        for (k, v) in s.seen.iter().enumerate().take(5) {
            w.seen[k] = *v;
        }
        w.briefing = false;
        let n = TW * TH;
        if s.turf_h.len() != n || s.grime.len() != 5 {
            return Err("save is corrupt".into());
        }
        for i in 0..n {
            w.turf.h[i] = s.turf_h[i] as f32 / 10.0;
            w.turf.health[i] = s.turf_health[i] as f32 / 255.0;
            w.turf.sdir[i] = s.turf_stripe[i] >> 6;
            w.turf.stripe[i] = (s.turf_stripe[i] & 63) as f32 / 63.0;
        }
        for si in 0..5 {
            let surf = &mut w.surfaces[si];
            if s.grime[si].len() == surf.g.len() {
                for i in 0..surf.g.len() {
                    surf.g[i] = s.grime[si][i].map(|x| x as f32 / 255.0);
                    surf.dmg[i] = s.damage[si][i] as f32 / 255.0;
                }
            }
        }
        w.next_step = (w.game_min / 10.0).floor() * 10.0 + 10.0;
        w.clean_cache = w.surfaces.iter().map(|s| s.clean_pct()).collect();
        w.refresh_weather();
        w.warm_rates();
        Ok(w)
    }
    pub fn saved_real_ms(bytes: &[u8]) -> f64 {
        match postcard::from_bytes::<(u32,)>(bytes) {
            Ok((1,)) => postcard::from_bytes::<SaveDataV1>(bytes).map_or(0.0, |s| s.real_ms),
            Ok((v,)) => postcard::from_bytes::<SaveData>(&v2_to_v3(bytes, v)).map_or(0.0, |s| s.real_ms),
            _ => 0.0,
        }
    }
    pub fn date_string(&self) -> String {
        let day = (self.game_min / 1440.0).floor() as i64;
        let (y, m, d) = civil(day);
        let mins = (self.game_min - day as f64 * 1440.0) as u32;
        format!("{d} {} {y}, {:02}:{:02}", MONTHS[m as usize - 1], mins / 60, mins % 60)
    }
    pub fn season(&self) -> &'static str {
        let (_, m, _) = civil((self.game_min / 1440.0).floor() as i64);
        let m = if self.lat < 0.0 { (m + 5) % 12 + 1 } else { m };
        ["Winter", "Winter", "Spring", "Spring", "Spring", "Summer", "Summer", "Summer", "Autumn", "Autumn", "Autumn", "Winter"][m as usize - 1]
    }
}

impl Surface {
    pub fn water_flow(&mut self, si: usize, dt: f32) -> Vec<(Vec3, f32)> {
        crate::wash::flow(self, si, dt)
    }
}

/// Version 3 only appended the chore list: a version-2 body plus an empty Vec (postcard length 0) is a valid v3 body.
/// Older bodies are a prefix of the current layout: append empty values (postcard length 0) for each field added since.
fn v2_to_v3(bytes: &[u8], version: u32) -> std::borrow::Cow<'_, [u8]> {
    let missing = match version {
        2 => 3, // chores, soil, ext
        3 => 2, // soil, ext
        _ => 0,
    };
    if missing == 0 {
        return bytes.into();
    }
    let mut b = bytes.to_vec();
    b.extend(std::iter::repeat_n(0u8, missing));
    b.into()
}

fn web_log(_m: &str) {}

/// One line of the phone's to-do app. Game chores cross themselves off when the job is done; custom ones are ticked by hand.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Chore {
    pub key: String,
    pub text: String,
    pub added: f64,
    pub done: Option<f64>,
    pub custom: bool,
}

#[derive(Serialize, Deserialize)]
struct SaveData {
    version: u32,
    seed: u64,
    mode: u8,
    city: String,
    lat: f32,
    lon: f32,
    game_min: f64,
    epoch: f64,
    real_ms: f64,
    clock: f32,
    keep_running: bool,
    weather: Weather,
    env: [f32; 8],
    player: [f32; 7],
    tool: [u8; 5],
    hot_days: u32,
    finds: Vec<u8>,
    journal: Vec<String>,
    seen: Vec<bool>,
    log: Vec<String>,
    turf_h: Vec<u16>,
    turf_health: Vec<u8>,
    turf_stripe: Vec<u8>,
    grime: Vec<Vec<[u8; 4]>>,
    damage: Vec<Vec<u8>>,
    seal: Vec<Vec<u16>>,
    snow: Vec<u16>,
    salt: Vec<u8>,
    leaves: Vec<u8>,
    debris: Vec<Debris>,
    mail: Vec<Letter>,
    flags: [bool; 4],
    env2: [f32; 6],
    power_out_until: f64,
    chores: Vec<Chore>, // v3: appended; a v2 save decodes with an empty list (see `load`)
    soil: Vec<u8>,      // v4: the soil grid (Soil::pack)
    ext: Vec<u8>,       // v4: everything else of milestones 3, 5–9, as JSON (fields default)
}

/// Save layout of version 1, kept for migration.
#[derive(Serialize, Deserialize)]
struct SaveDataV1 {
    version: u32,
    seed: u64,
    mode: u8,
    city: String,
    lat: f32,
    lon: f32,
    game_min: f64,
    epoch: f64,
    real_ms: f64,
    clock: f32,
    keep_running: bool,
    weather: WeatherV1,
    env: [f32; 6],
    player: [f32; 6],
    tool: [u8; 2],
    finds: Vec<u8>,
    journal: Vec<String>,
    seen: [bool; 7],
    turf_h: Vec<u16>,
    turf_health: Vec<u8>,
    turf_stripe: Vec<u8>,
    grime: Vec<Vec<[u8; 4]>>,
    damage: Vec<Vec<u8>>,
}

#[cfg(test)]
mod tests {
    #[test]
    fn arrival_is_an_hour_after_sunrise() {
        let day = 20089.0 * 1440.0; // 1 Jan 2025, local midnight
        let t = super::arrival(54.0, day + 8.0 * 60.0); // York, 08:00 in January: still dark
        let h = (t - day) / 60.0;
        assert!((9.0..9.9).contains(&h), "York in January: arrive about 09:20, got {h:.2}");
        let t = super::arrival(54.0, day + 22.0 * 60.0); // 22:00: the next morning
        assert!(((t - day) / 60.0 - 24.0 - 9.3).abs() < 0.6);
        let noon = day + 12.0 * 60.0;
        assert_eq!(super::arrival(54.0, noon), noon, "daylight: arrive now");
    }
    use super::*;
    fn world() -> World {
        World::new(NewGame { seed: 7, mode: 1, preset: 0, lat: 51.0, lon: 0.0, city: String::new(), start_min: 29_000_000.0 })
    }

    const P0: f32 = 2.0;
    const TEX_PER_M: f32 = 50.0;
    fn jet(p: f32, r: f32, soap: bool, chem: u8, dt: f32, now: f32) -> Jet {
        Jet { p, r, soap, chem, hot: false, dt, now, day: 0.0, temp: 15.0 }
    }

    #[test]
    fn spray_cleans_and_zero_tip_etches_concrete() {
        let mut w = world();
        let si = 0;
        let i = (4.0 * TEX_PER_M) as usize * w.surfaces[si].nu + (5.0 * TEX_PER_M) as usize;
        let before = w.surfaces[si].g[i][0];
        assert!(before > 0.1);
        let pressure = |k: f32, d: f32| P0 * k / (1.0 + (d / D0).powi(2));
        for _ in 0..60 {
            stamp(&mut w.surfaces[si], si, 5.01, 4.01, &jet(pressure(0.35, 0.3), 0.05, false, 0, 1.0 / 60.0, 0.0));
        }
        assert!(w.surfaces[si].g[i][0] < 0.02, "25° at 30 cm should strip dirt");
        assert_eq!(w.surfaces[si].dmg[i], 0.0, "25° must not etch concrete");
        for _ in 0..60 {
            stamp(&mut w.surfaces[si], si, 5.01, 4.01, &jet(pressure(1.0, 0.1), 0.02, false, 0, 1.0 / 60.0, 0.0));
        }
        assert!(w.surfaces[si].dmg[i] > 0.05, "0° at 10 cm etches concrete");
        // and the softwood fence boards fur under a 15° tip held close
        let d = 14;
        assert_eq!(SURFS[d].mat, S_CLAD);
        let k = (1.0 * 30.0) as usize * w.surfaces[d].nu + (2.0 * 30.0) as usize;
        for _ in 0..60 {
            stamp(&mut w.surfaces[d], d, 2.01, 1.01, &jet(pressure(0.55, 0.12), 0.02, false, 0, 1.0 / 60.0, 0.0));
        }
        assert!(w.surfaces[d].dmg[k] > 0.05, "15° close to softwood furs it");
    }

    #[test]
    fn detergent_dwell_lifts_organic() {
        let mut w = world();
        let si = 1; // patio, heavy algae
        let i = (3.0 * TEX_PER_M) as usize * w.surfaces[si].nu + (3.0 * TEX_PER_M) as usize;
        w.surfaces[si].g[i][1] = 0.9;
        let p = P0 * 0.35 / (1.0 + (1.2f32 / D0).powi(2)); // 25° from 1.2 m: too weak alone
        let mut a = w.surfaces[si].g[i][1];
        stamp(&mut w.surfaces[si], si, 3.01, 3.01, &jet(p, 0.03, false, 0, 1.0, 0.0));
        assert!(a - w.surfaces[si].g[i][1] < 0.05);
        stamp(&mut w.surfaces[si], si, 3.01, 3.01, &jet(0.01, 0.03, true, CH_DETERGENT, 0.1, 0.0)); // soap
        a = w.surfaces[si].g[i][1];
        stamp(&mut w.surfaces[si], si, 3.01, 3.01, &jet(p, 0.03, false, 0, 1.0, 6.0)); // after 6 min dwell
        assert!(a - w.surfaces[si].g[i][1] > 0.3, "soaped algae should rinse off");
    }

    #[test]
    fn biocide_needs_days_and_efflorescence_needs_its_cleaner() {
        let mut w = world();
        let si = 1;
        let i = (5.0 * TEX_PER_M) as usize * w.surfaces[si].nu + (2.0 * TEX_PER_M) as usize;
        w.surfaces[si].g[i] = [0.0, 0.9, 0.0, 0.8];
        let weak = P0 * 0.35 / (1.0 + (1.5f32 / D0).powi(2));
        stamp(&mut w.surfaces[si], si, 2.01, 5.01, &jet(0.01, 0.03, true, CH_BIOCIDE, 0.1, 0.0));
        stamp(&mut w.surfaces[si], si, 2.01, 5.01, &jet(weak, 0.03, false, 0, 1.0, 60.0)); // an hour later: still alive
        assert!(w.surfaces[si].g[i][1] > 0.8);
        stamp(&mut w.surfaces[si], si, 2.01, 5.01, &jet(0.01, 0.03, true, CH_BIOCIDE, 0.1, 0.0));
        stamp(&mut w.surfaces[si], si, 2.01, 5.01, &jet(weak, 0.03, false, 0, 1.0, 5.0 * 1440.0)); // five days on: rinses away
        assert!(w.surfaces[si].g[i][1] < 0.5, "dead growth rinses off");
        let strong = P0 * 0.55 / (1.0 + (0.3f32 / D0).powi(2));
        stamp(&mut w.surfaces[si], si, 2.01, 5.01, &jet(strong, 0.03, false, 0, 1.0, 9000.0));
        assert!(w.surfaces[si].g[i][3] > 0.75, "water alone cannot shift efflorescence");
        stamp(&mut w.surfaces[si], si, 2.01, 5.01, &jet(0.01, 0.03, true, CH_EFFLOR, 0.1, 9000.0));
        stamp(&mut w.surfaces[si], si, 2.01, 5.01, &jet(strong, 0.03, false, 0, 1.0, 9006.0));
        assert!(w.surfaces[si].g[i][3] < 0.4, "the cleaner lifts it after dwell");
    }

    #[test]
    fn runoff_carries_dirt_downhill_and_dries_as_streaks() {
        let mut w = world();
        let si = 0;
        let s = &mut w.surfaces[si];
        for g in s.g.iter_mut() {
            *g = [0.0; 4];
        }
        // a wet, dirty patch in the middle of the driveway
        let (cx, cy) = (s.water.w / 2, s.water.h / 2);
        for y in cy - 2..cy + 2 {
            for x in cx - 2..cx + 2 {
                s.water.depth[y * s.water.w + x] = 2.0;
                s.water.sed[y * s.water.w + x] = 0.05;
            }
        }
        s.water.active = true;
        let e = crate::wash::DryEnv { t_air: 22.0, rh: 0.5, wind: 10.0, sun: Vec3::new(0.3, 0.8, 0.2).normalize(), cloud: 0.2, rain: 0.0 };
        for _ in 0..600 {
            crate::wash::flow(s, si, 1.0 / 30.0);
            crate::wash::dry(s, si, 1.0 / 30.0 / 3600.0 * 40.0, &e); // a sped-up summer afternoon
        }
        // the driveway falls toward the street (-u): dirt must have settled downhill of the patch
        let row = (cy * WCELL + 2) * s.nu;
        let down: f32 = (0..(cx - 3) * WCELL).map(|u| s.g[row + u][0]).sum();
        let up: f32 = ((cx + 3) * WCELL..s.nu).map(|u| s.g[row + u][0]).sum();
        assert!(down > up * 3.0 && down > 0.01, "streaks downhill ({down}) vs uphill ({up})");
    }

    #[test]
    fn surfaces_dry_by_sun_shade_and_weather_and_dew_forms_at_night() {
        use crate::wash::{dry, DryEnv};
        let minutes_to_dry = |si: usize, e: &DryEnv, lit: f32, film: f32| -> (f32, f32) {
            let mut w = world();
            let s = &mut w.surfaces[si];
            s.water.sun.iter_mut().for_each(|v| *v = lit);
            s.water.depth.iter_mut().for_each(|d| *d = film);
            s.water.active = true;
            let (mut film_gone, mut t) = (f32::NAN, 0.0);
            while s.water.active && t < 24.0 * 60.0 {
                dry(s, si, 1.0 / 60.0, e);
                t += 1.0;
                if film_gone.is_nan() && s.water.depth.iter().all(|&d| d < 1e-4) {
                    film_gone = t;
                }
            }
            (film_gone, t)
        };
        let summer = DryEnv { t_air: 24.0, rh: 0.5, wind: 10.0, sun: Vec3::new(0.2, 0.9, 0.3).normalize(), cloud: 0.1, rain: 0.0 };
        let (sun_film, sun_dry) = minutes_to_dry(SI_DRIVEWAY, &summer, 1.0, 0.3);
        let (shade_film, shade_dry) = minutes_to_dry(SI_DRIVEWAY, &summer, 0.0, 0.3);
        println!("driveway, summer sun: shine gone {sun_film} min, dry {sun_dry} min; shade: {shade_film} / {shade_dry}");
        assert!(sun_film > 3.0 && sun_film < 25.0 && sun_dry > sun_film + 5.0 && sun_dry < 90.0, "sunlit concrete: shine goes in minutes, darkness lingers");
        assert!(shade_dry > sun_dry * 1.8, "shade dries much slower");
        let dull = DryEnv { t_air: 9.0, rh: 0.88, wind: 5.0, sun: Vec3::new(0.2, 0.4, 0.3).normalize(), cloud: 0.95, rain: 0.0 };
        let (_, dull_dry) = minutes_to_dry(SI_DRIVEWAY, &dull, 1.0, 0.3);
        println!("driveway, damp grey day: {dull_dry} min");
        assert!(dull_dry > sun_dry * 4.0, "grey humid days barely dry");
        let west_sun = DryEnv { sun: Vec3::new(-0.6, 0.7, 0.2).normalize(), ..summer };
        let (glass_film, _) = minutes_to_dry(10, &west_sun, 1.0, 0.08); // what's left on upright glass once it has run off
        assert!(glass_film < 20.0, "sunlit glass clears quickly ({glass_film} min)");
        // a clear, calm, humid night: dew on the car by morning
        let night = DryEnv { t_air: 11.0, rh: 0.95, wind: 2.0, sun: Vec3::new(0.0, -0.4, 0.9).normalize(), cloud: 0.0, rain: 0.0 };
        let mut w = world();
        let s = &mut w.surfaces[SI_CAR];
        s.water.active = true;
        for _ in 0..8 * 60 {
            dry(s, SI_CAR, 1.0 / 60.0, &night);
        }
        let roof = s.water.depth[s.water.depth.len() - s.water.w * 2];
        println!("dew on the car's roof after a clear night: {roof} mm");
        assert!(roof > 0.03, "dew forms on the roof");
    }

    #[test]
    fn chores_appear_and_cross_themselves_off() {
        let mut w = world();
        w.seen[SI_DRIVEWAY] = true;
        w.clean_cache[SI_DRIVEWAY] = 30.0;
        w.refresh_chores();
        let c = w.chores.iter().find(|c| c.key == "wash:0").expect("a driveway chore");
        assert!(c.done.is_none() && c.text.contains("30%"));
        w.clean_cache[SI_DRIVEWAY] = 85.0;
        w.refresh_chores();
        let c = w.chores.iter().find(|c| c.key == "wash:0").unwrap();
        assert!(c.done.is_some() && c.text == "Wash the driveway", "crossed off and tidied: {c:?}");
        // a version-2 save (the current body minus the chore list, soil and ext blocks) still loads
        w.chores.clear();
        let b = w.save(0.0);
        let tail = |v: &[u8]| postcard::to_allocvec(&v.to_vec()).unwrap().len();
        let cut = tail(&w.soil.pack()) + tail(&serde_json::to_vec(&w.x).unwrap()) + 1;
        let mut v2 = b[..b.len() - cut].to_vec();
        assert_eq!(v2[0], SAVE_VERSION as u8);
        v2[0] = 2;
        let l = World::load(&v2).expect("v2 loads");
        assert!(l.x.started, "new systems start fresh on an old save");
    }

    /// The cached grime rates are exactly what grime_rates gives (the cache only saves recomputing them daily).
    #[test]
    fn cached_grime_rates_match() {
        let w = world();
        for (si, s) in w.surfaces.iter().enumerate().filter(|(si, _)| washable(*si)) {
            for i in (0..s.nu * s.nv).step_by(997) {
                let (u, v) = (((i % s.nu) as f32 + 0.5) / s.density, ((i / s.nu) as f32 + 0.5) / s.density);
                assert_eq!(s.rates[i], grime_rates(w.seed, si, u, v));
            }
        }
    }

    #[test]
    fn shovel_conserves_snow_and_storms_drop_debris() {
        let mut w = world();
        for c in w.env.snow.iter_mut() {
            *c = 10.0;
        }
        let total: f32 = w.env.snow.iter().sum();
        // a blade's worth lifts off the strip; what it can't hold rolls off its ends; nothing is lost
        let load = w.env.scoop(Vec2::new(5.0, 8.0), Vec2::new(6.2, 8.0), 0.28, 0.045);
        assert!((load - 0.045).abs() < 1e-4, "the blade fills to its capacity ({load})");
        let after: f32 = w.env.snow.iter().sum();
        assert!((total - after - load / crate::env::CELL_M3).abs() / total < 1e-3, "mass is conserved");
        assert!(w.env.snow_at(5.6, 8.0) < 1.0 && w.env.snow_at(5.6, 8.45) > 10.0, "a cleared strip, windrows at the blade's ends");
        w.env.dump(Vec2::new(8.0, 14.0), 0.35, load);
        let thrown: f32 = w.env.snow.iter().sum();
        assert!((total - thrown).abs() / total < 1e-3 && w.env.snow_at(8.0, 14.0) > 15.0, "the throw lands as a heap");
        w.env.spawn_debris(30, Vec2::new(1.0, 0.0), 3, false);
        assert!(!w.env.debris.is_empty());
    }

    #[test]
    fn manual_events_and_toggles_shape_the_weather() {
        let mut wt = Weather::new(0, 42, 500_000);
        wt.ensure(500_000, 500_000 + 24 * 30);
        let day = 500_000 / 24 + 3;
        wt.ov.events = challenge("The big freeze", day - 1).unwrap();
        let s = wt.day_summary(day).unwrap();
        assert!(s.0 < -1.0 && s.4 > 1.0, "the big freeze brings frost and snow: {s:?}");
        wt.ov.enabled[EV_SNOW as usize] = false;
        wt.ov.enabled[EV_FROST as usize] = false;
        let s2 = wt.day_summary(day).unwrap();
        assert!(s2.0 >= 0.5 && s2.4 < 0.01, "toggled off: {s2:?}");
        assert!(!wt.warnings(day as f64 * 1440.0 - 600.0, 0.0).iter().any(|w| w.contains("Snow")));
    }

    #[test]
    fn one_third_rule_scalps() {
        let mut w = world();
        let (a, b) = (Vec2::new(5.0, 40.0), Vec2::new(8.0, 40.0));
        let c = w.turf.cell(6.0, 40.0).unwrap();
        w.turf.h[c] = 100.0;
        w.turf.health[c] = 1.0;
        let (_, sc) = w.turf.mow(a, b, 0.27, 75.0, false);
        assert_eq!(w.turf.h[c], 75.0);
        assert_eq!(sc, 0);
        assert_eq!(w.turf.health[c], 1.0);
        let (_, sc) = w.turf.mow(a, b, 0.27, 30.0, false);
        assert!(sc > 0 && w.turf.health[c] < 0.8, "cutting 75→30 removes more than a third");
        assert!(w.turf.stripe[c] == 1.0 && w.turf.sdir[c] == 0);
    }

    #[test]
    fn weather_is_deterministic_and_grass_grows() {
        let (mut a, mut b) = (Weather::new(1, 42, 500_000), Weather::new(1, 42, 500_000));
        a.ensure(500_000, 500_000 + 24 * 30);
        b.ensure(500_000, 500_000 + 24 * 30);
        assert_eq!(a.hours, b.hours);
        assert!(a.hours.iter().any(|h| h.rain > 0.0));
        let mut w = world();
        w.game_min = 20_000.0 * 1440.0 + 170.0 * 1440.0; // mid June
        w.next_step = w.game_min + 10.0;
        w.weather = Weather::new(0, 1, (w.game_min / 60.0) as i64);
        w.refresh_weather();
        let c = w.turf.cell(60.0, 30.0).unwrap();
        let h0 = w.turf.h[c];
        w.moisture = 0.7;
        let t = w.game_min + 3.0 * 1440.0;
        w.advance_to(t, 10.0);
        assert!(w.turf.h[c] > h0, "grass grows over three June days");
    }

    #[test]
    fn save_from_before_the_deck_was_removed_loads() {
        let mut w = world();
        w.surfaces[SI_CAR].g[5] = [0.0, 0.0, 0.7, 0.0];
        let mut s: SaveData = postcard::from_bytes(&w.save(0.0)).unwrap();
        // the old layout: an 8 x 4 m deck at 40 texels/m sat at index 14
        let n = 160 * 320;
        s.grime.insert(SI_OLD_DECK, vec![[9; 4]; n]);
        s.damage.insert(SI_OLD_DECK, vec![0; n]);
        s.seal.insert(SI_OLD_DECK, vec![0; n]);
        let l = World::load(&postcard::to_allocvec(&s).unwrap()).expect("old save loads");
        assert!((l.surfaces[SI_CAR].g[5][2] - 0.7).abs() < 0.01, "the car's grime moved down with it");
    }
    #[test]
    fn save_round_trip() {
        let mut w = world();
        w.turf.h[1234] = 42.0;
        w.surfaces[0].g[99] = [0.0, 0.5, 1.0, 0.25];
        w.finds.push(1);
        w.env.snow[777] = 12.5;
        w.env.debris.push(Debris { p: [5.0, 0.0, 5.0], yaw: 0.0, len: 1.0, kind: 1, seed: 1 });
        w.weather.ov.events.push(ManualEvent { kind: EV_STORM, start_day: 3, days: 1.0, intensity: 0.5 });
        let bytes = w.save(123.0);
        let l = World::load(&bytes).unwrap();
        assert_eq!(l.game_min, w.game_min);
        assert!((l.turf.h[1234] - 42.0).abs() < 0.11);
        assert!((l.surfaces[0].g[99][1] - 0.5).abs() < 0.01);
        assert_eq!(l.finds, vec![1]);
        assert!((l.env.snow[777] - 12.5).abs() < 0.11);
        assert_eq!(l.env.debris.len(), 1);
        assert_eq!(l.weather.ov.events.len(), 1);
        assert_eq!(World::saved_real_ms(&bytes), 123.0);
    }

    #[test]
    fn sun_rises_east_and_peaks_south() {
        let noon = 20_250.0 * 1440.0 + 720.0;
        let s = sun_dir(51.0, noon);
        assert!(s.y > 0.0 && s.z > 0.9 * s.length() * 0.5); // high and toward south (+z)
        assert!(sun_dir(51.0, noon - 300.0).x > 0.0, "morning sun in the east");
        assert!(sun_dir(51.0, noon - 720.0).y < 0.0, "midnight below horizon");
    }
}
#[cfg(test)]
mod spray_probe {
    use super::*;
    #[test]
    fn standing_spray_cleans_a_patch() {
        let mut w = World::new(NewGame { seed: 7, mode: 1, preset: 0, lat: 51.0, lon: 0.0, city: String::new(), start_min: 29_000_000.0 });
        w.pos = Vec3::new(1.4, 0.0, 9.2);
        w.pitch = -0.85;
        w.tool = 1;
        let before: Vec<_> = w.surfaces[0].g.iter().map(|g| g[0]).collect();
        for f in 0..120 {
            // sweep across the fan line by tilting the lance
            let inp = Input { use_: true, look: Vec2::new(0.0, if f % 60 < 30 { 0.006 } else { -0.006 }), ..Default::default() };
            w.update(&inp, 1.0 / 60.0);
        }
        let s = &w.surfaces[0];
        let changed: Vec<usize> = (0..s.g.len()).filter(|&i| before[i] - s.g[i][0] > 0.05).collect();
        let (us, vs): (Vec<_>, Vec<_>) = changed.iter().map(|&i| (i % s.nu, i / s.nu)).unzip();
        println!("cleaned {} texels, u {:?}..{:?}, v {:?}..{:?}", changed.len(), us.iter().min(), us.iter().max(), vs.iter().min(), vs.iter().max());
        assert!(changed.len() > 250, "a 2 s sweep should clean the swept ~0.4 x 0.34 m patch");
    }
}
#[cfg(test)]
mod mow_probe {
    use super::*;
    #[test]
    fn walking_mower_cuts_stripes() {
        let mut w = World::new(NewGame { seed: 7, mode: 1, preset: 0, lat: 51.0, lon: 0.0, city: String::new(), start_min: 29_000_000.0 });
        w.pos = Vec3::new(5.0, 0.0, 30.0);
        w.yaw = std::f32::consts::FRAC_PI_2; // +z
        w.tool = 2;
        w.x.deck_i = 11; // 95 mm
        let inp = Input { use_: true, fwd: 1.0, ..Default::default() };
        for _ in 0..180 {
            w.update(&inp, 1.0 / 60.0);
        }
        assert!(w.pos.z > 33.0, "mower walked, z = {}", w.pos.z);
        let c = w.turf.cell(5.0, 32.0).unwrap();
        assert!(w.turf.stripe[c] > 0.8 && w.turf.sdir[c] == 2 && w.turf.h[c] <= 97.0, "stripe {} dir {} h {}", w.turf.stripe[c], w.turf.sdir[c], w.turf.h[c]);
    }
}
