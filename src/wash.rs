//! Pressure washing: washable surfaces and their grime, chemicals, runoff water flow,
//! washer units, nozzles and accessories, and the hose.
use crate::sim::{fbm, hash, Bx};
use glam::{Vec2, Vec3, Vec3Swizzles};

// ---------- surfaces ----------
// shader material ids (shaders/scene.wgsl fs_surf)
pub const S_CONCRETE: u32 = 0;
pub const S_STONE: u32 = 1;
pub const S_DOOR: u32 = 2;
pub const S_FRONT: u32 = 3; // brick plinth + render, painted windows
pub const S_RENDER: u32 = 4; // painted render (garage side, height chart)
pub const S_WALL: u32 = 5; // render with the 4 m window grid
pub const S_GLASS: u32 = 6;
pub const S_CLAD: u32 = 7; // softwood cladding / close-board fence
pub const S_DECK: u32 = 8; // softwood decking
pub const S_CAR: u32 = 9; // car paint, projected atlas
pub const S_TEAK: u32 = 10; // round table top

pub struct SurfDef {
    pub name: &'static str,
    pub o: Vec3,
    pub u: Vec3,
    pub v: Vec3,
    pub w: f32,
    pub h: f32,
    pub n: Vec3,
    pub mat: u32,
    pub density: f32, // texels per metre
    pub slope: Vec2,  // fall per metre along (u, v) for floors; walls drain along -v
}
const fn v3(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}
const fn sd(name: &'static str, o: Vec3, u: Vec3, v: Vec3, w: f32, h: f32, n: Vec3, mat: u32, density: f32, slope: Vec2) -> SurfDef {
    SurfDef { name, o, u, v, w, h, n, mat, density, slope }
}
const FLAT: Vec2 = Vec2::new(0.0, 0.0);
const WALL: Vec2 = Vec2::new(0.0, -1.0);
/// The car the washer can reach: a Porsche 718 Cayman GT4 (tools/carbake) parked nose-in on the driveway. The
/// paint atlas is a box mapping (car_uv) over this box; the mirrors stand a few cm outside it and clamp to its edge.
pub const CAR_X: (f32, f32) = (10.8, 15.32);
pub const CAR_Z: (f32, f32) = (6.35, 8.2);
pub const CAR_H: f32 = 1.3;
pub const SURFS: [SurfDef; 17] = [
    sd("Driveway", v3(0., 0.01, 4.), v3(1., 0., 0.), v3(0., 0., 1.), 20., 8., v3(0., 1., 0.), S_CONCRETE, 50., Vec2::new(-0.012, 0.004)),
    sd("Patio", v3(39.5, 0.02, 8.), v3(1., 0., 0.), v3(0., 0., 1.), 6., 14., v3(0., 1., 0.), S_STONE, 50., Vec2::new(0.015, 0.0)),
    // the house model's walls (indices 2..=7, see HOUSE_SURFS): not drawn as quads; the model's own faces
    // that lie on each rectangle sample its grime (render.rs groups them, scene.wgsl fs_house)
    sd("Garage door", v3(20.56, 0., 4.95), v3(0., 0., 1.), v3(0., 1., 0.), 6.1, 2.45, v3(-1., 0., 0.), S_DOOR, 50., WALL),
    sd("House front", v3(20., 0., 0.5), v3(0., 0., 1.), v3(0., 1., 0.), 25., 7., v3(-1., 0., 0.), S_FRONT, 30., WALL),
    sd("Garage side wall", v3(20., 0., 3.95), v3(1., 0., 0.), v3(0., 1., 0.), 7.6, 3.4, v3(0., 0., -1.), S_RENDER, 50., WALL),
    sd("House back wall", v3(39.6, 0., 25.5), v3(0., 0., -1.), v3(0., 1., 0.), 25., 7., v3(1., 0., 0.), S_WALL, 25., WALL),
    sd("House north wall", v3(40., 0., 7.), v3(-1., 0., 0.), v3(0., 1., 0.), 12.5, 7., v3(0., 0., -1.), S_WALL, 25., WALL),
    sd("House south wall", v3(19.5, 0., 24.6), v3(1., 0., 0.), v3(0., 1., 0.), 20.5, 7., v3(0., 0., 1.), S_WALL, 25., WALL),
    sd("Shed front", v3(94.98, 0., 3.), v3(0., 0., 1.), v3(0., 1., 0.), 6., 2.6, v3(-1., 0., 0.), S_CLAD, 30., WALL),
    sd("Shed side", v3(95., 0., 9.02), v3(1., 0., 0.), v3(0., 1., 0.), 6., 2.6, v3(0., 0., 1.), S_CLAD, 30., WALL),
    sd("Greenhouse west glass", v3(61.98, 0., 13.), v3(0., 0., -1.), v3(0., 1., 0.), 10., 3., v3(-1., 0., 0.), S_GLASS, 20., WALL),
    sd("Greenhouse north glass", v3(62., 0., 13.02), v3(1., 0., 0.), v3(0., 1., 0.), 14., 3., v3(0., 0., 1.), S_GLASS, 20., WALL),
    sd("Greenhouse east glass", v3(76.02, 0., 3.), v3(0., 0., 1.), v3(0., 1., 0.), 10., 3., v3(1., 0., 0.), S_GLASS, 20., WALL),
    sd("Greenhouse south glass", v3(76., 0., 2.98), v3(-1., 0., 0.), v3(0., 1., 0.), 14., 3., v3(0., 0., -1.), S_GLASS, 20., WALL),
    sd("Garden fence", v3(56., 0., 0.45), v3(1., 0., 0.), v3(0., 1., 0.), 14., 1.8, v3(0., 0., 1.), S_CLAD, 30., WALL),
    sd("Porsche Cayman", v3(CAR_X.0, 0., CAR_Z.0), v3(1., 0., 0.), v3(0., 1., 0.), CAR_X.1 - CAR_X.0, 2.0 * CAR_H + (CAR_Z.1 - CAR_Z.0), v3(0., 1., 0.), S_CAR, 40., FLAT),
    sd("Patio table", v3(42.5 - 0.62, 0.745, 15. - 0.62), v3(1., 0., 0.), v3(0., 0., 1.), 1.24, 1.24, v3(0., 1., 0.), S_TEAK, 50., FLAT),
];
/// The house walls: (surface, depth allowed behind the plane, in front of it), in priority order (the doors
/// before the facade they are set into). The facade rectangles project every setback (garage, bay, porch) onto
/// one plane, so a wall's texels are shared only with interior faces nobody sees.
pub const HOUSE_SURFS: [(usize, f32, f32); 6] = [(2, 0.25, 0.25), (4, 0.4, 0.4), (3, 4.6, 0.5), (5, 12.6, 0.4), (6, 1.2, 1.5), (7, 1.2, 1.4)];
pub fn is_house_surf(si: usize) -> bool {
    (2..=7).contains(&si)
}
/// Surfaces the washer cleans and that gather grime. Off for the house walls and garage door and for the
/// greenhouse glass (design call: washing whole buildings eats too much play time). They stay clean, the spray
/// just runs off them. Return `true` here to bring washing them back; rendering and the nozzle path still work.
pub fn washable(si: usize) -> bool {
    !is_house_surf(si) && !(10..=13).contains(&si)
}
/// Which washable house wall a face of the model (centroid `c`, unit normal `n`) belongs to, if any.
pub fn house_surf(c: Vec3, n: Vec3) -> Option<usize> {
    let on = |&&(si, behind, front): &&(usize, f32, f32)| {
        let d = &SURFS[si];
        let q = c - d.o;
        let off = q.dot(d.n); // + in front of the plane, - behind it
        n.dot(d.n) > 0.7 && off > -behind && off < front && (0.0..=d.w).contains(&q.dot(d.u)) && (-0.1..=d.h).contains(&q.dot(d.v))
    };
    HOUSE_SURFS.iter().find(on).map(|t| t.0)
}
pub const SI_DRIVEWAY: usize = 0;
pub const SI_CAR: usize = 15;
pub const SI_TABLE: usize = 16;
/// Saves before the timber deck was removed had a "Deck" surface at this index (sim.rs load drops it).
pub const SI_OLD_DECK: usize = 14;
pub fn is_floor(si: usize) -> bool {
    SURFS[si].n.y > 0.5 && si != SI_CAR
}
/// Car paint atlas: [0,H) driver side (z-), [H,2H) passenger side (z+), [2H, 2H+W) roof/bonnet (top).
pub fn car_uv(p: Vec3, n: Vec3) -> (f32, f32) {
    let u = (p.x - CAR_X.0).clamp(0.0, CAR_X.1 - CAR_X.0 - 0.001);
    let y = p.y.clamp(0.0, CAR_H - 0.001);
    if n.y > 0.6 {
        (u, 2.0 * CAR_H + (p.z - CAR_Z.0).clamp(0.0, CAR_Z.1 - CAR_Z.0 - 0.001))
    } else if n.z > 0.0 || (n.z.abs() < 0.3 && p.z > (CAR_Z.0 + CAR_Z.1) * 0.5) {
        (u, CAR_H + y)
    } else {
        (u, y)
    }
}

/// Material strength: impact pressure above this etches, furs or strips (doc table).
pub fn damage_strength(si: usize, v: f32) -> f32 {
    match SURFS[si].mat {
        S_CONCRETE => 1.0,
        S_STONE => 0.9,
        S_DOOR => 0.5,
        S_FRONT if v < 0.8 => 0.8,
        S_FRONT | S_RENDER | S_WALL => 0.45,
        S_GLASS => 2.5,
        S_CLAD => 0.3,
        S_DECK => 0.32,
        S_CAR => 0.16,
        _ => 0.35,
    }
}
/// Daily grime build-up (dirt, organic, stain, mineral) from shade, height, cars and exposure.
pub fn grime_rates(seed: u64, si: usize, u: f32, v: f32) -> [f32; 4] {
    if !washable(si) {
        return [0.0; 4];
    }
    let d = &SURFS[si];
    let wall = d.n.y.abs() < 0.5;
    let n = if wall {
        let streak = fbm(seed + si as u64 * 13, u * 4.0, v * 0.35);
        let drip = (fbm(seed + 3, u * 9.0, v * 0.12) - 0.45).max(0.0) * 2.0 * (1.0 - v / d.h);
        (0.35 * streak + 0.35 * fbm(seed + 7, u * 0.8, v * 0.8) + drip).min(1.0)
    } else {
        fbm(seed + si as u64 * 13, u * 1.3, v * 1.3)
    };
    // north-facing (+z is south here, so n.z < 0 faces north) and shaded surfaces grow algae
    let north = if d.n.z < -0.5 { 1.6 } else { 1.0 };
    let shade = north
        * match si {
            0 if !(0.6..=7.4).contains(&v) => 1.5,
            0 => 0.4,
            1 => 2.5,
            2 if v < 0.3 => 2.0,
            2 => 0.6,
            3 if v < 0.8 => 1.2,
            3 => 0.4,
            4 => 2.0,
            10..=13 => 1.4, // greenhouse glass: algae film in the humid air
            14 => 1.6, // garden fence
            SI_CAR => 0.15,
            SI_TABLE => 0.8,
            _ => 0.6,
        };
    let mut r = [0.004 * (0.6 + 0.8 * n), 0.002 * shade * (0.5 + n), 0.0, 0.0];
    if si == SI_DRIVEWAY {
        // oil drips under the Cayman's mid engine (rear, toward the street) and its tyre tracks
        let cy = (CAR_Z.0 + CAR_Z.1) * 0.5 - 4.0;
        let ex = CAR_X.0 + 1.3;
        let dd = ((u - ex) / 0.55).powi(2) + ((v - cy) / 0.4).powi(2);
        if dd < 1.0 {
            r[2] += 0.012 * (1.0 - dd) * (0.5 + n);
        }
        let tracks = [CAR_Z.0 - 4.0 + 0.25, CAR_Z.1 - 4.0 - 0.25];
        if u < CAR_X.1 && tracks.iter().any(|t| (v - t).abs() < 0.12) {
            r[2] += 0.0015;
        }
    }
    if si == 0 || si == 1 {
        r[3] = 0.002 * ((fbm(seed + 9, u * 0.7, v * 0.7) - 0.62) / 0.12).clamp(0.0, 1.0); // efflorescence
    }
    if wall && v < 0.4 {
        r[0] += 0.003; // splash zone
    }
    if si == SI_CAR {
        r = [0.006 * (0.6 + 0.8 * n), 0.0002, 0.0005, 0.0];
        if v < 0.45 || (v > CAR_H && v < CAR_H + 0.45) {
            r[0] += 0.006; // road grime on the sills
        }
    }
    r
}

// ---------- chemicals ----------
pub const CH_NONE: u8 = 0;
pub const CH_DETERGENT: u8 = 1;
pub const CH_DEGREASER: u8 = 2;
pub const CH_BIOCIDE: u8 = 3;
pub const CH_EFFLOR: u8 = 4;
pub const CH_SEALER: u8 = 5;
pub const CHEMICALS: [&str; 6] = ["-", "Detergent", "Degreaser", "Biocide", "Efflorescence cleaner", "Sealer"];

// ---------- washer units, nozzles, accessories ----------
pub struct Unit {
    pub name: &'static str,
    pub p0: f32,
    pub hot: bool,
    pub gas: bool,
}
pub const UNITS: [Unit; 3] = [
    Unit { name: "Electric 1,800 PSI", p0: 2.0, hot: false, gas: false },
    Unit { name: "Gas 3,100 PSI", p0: 3.4, hot: false, gas: true },
    Unit { name: "Hot-water 3,100 PSI", p0: 3.4, hot: true, gas: true },
];
/// (name, fan angle, pressure factor, colour)
pub const NOZZLES: [(&str, f32, f32, [f32; 3]); 6] = [
    ("0° red", 0.0, 1.0, [0.9, 0.1, 0.1]),
    ("15° yellow", 15.0, 0.55, [0.95, 0.85, 0.1]),
    ("25° green", 25.0, 0.35, [0.1, 0.7, 0.2]),
    ("40° white", 40.0, 0.2, [0.95, 0.95, 0.95]),
    ("65° black soap", 65.0, 0.05, [0.05, 0.05, 0.05]),
    ("Rotary turbo", 25.0, 1.0, [0.95, 0.45, 0.05]),
];
pub const NZ_SOAP: usize = 4;
pub const NZ_TURBO: usize = 5;
pub const ATTACH: [&str; 3] = ["Wand", "Surface cleaner", "Extension lance"];
pub const D0: f32 = 0.5;
const THR: [f32; 4] = [0.02, 0.12, 0.2, 9.0]; // mineral needs the specialist cleaner
const KCH: [f32; 4] = [20.0, 8.0, 3.0, 2.0];
pub const NO_T: f32 = -1e9;

/// Coarse water grid over a surface (one cell per 4×4 texels): film depth (mm), suspended dirt, biocide,
/// and pore saturation (0-1) for porous materials.
pub struct Water {
    pub w: usize,
    pub h: usize,
    pub depth: Vec<f32>,
    pub sed: Vec<f32>,
    pub bio: Vec<f32>,
    pub damp: Vec<f32>,
    /// per-cell pore capacity variation (dense and open patches), so drying is blotchy, not uniform
    pub var: Vec<f32>,
    /// sun visibility on a 0.5 m grid (raycast), and when it was computed (game minute)
    pub sun: Vec<f32>,
    pub sun_w: usize,
    pub sun_t: f64,
    pub active: bool,
    pub dirty: bool,
    pub since_upload: f32,
}
pub const WCELL: usize = 4;

pub struct Surface {
    pub nu: usize,
    pub nv: usize,
    pub density: f32,
    pub g: Vec<[f32; 4]>,
    pub dmg: Vec<f32>,
    pub wet_t: Vec<f32>,  // game minute last wetted (relative to the world epoch)
    pub chem_t: Vec<f32>, // game minute a chemical was applied
    pub chem_k: Vec<u8>,
    pub seal: Vec<f32>, // game day the sealer wears off
    pub water: Water,
    pub dirty: Option<[usize; 4]>,
    pub chem_active: bool,
    /// grime_rates per texel: a fixed function of the seed and position, so it's worked out once (filled on
    /// the first daily regrowth; never saved)
    pub rates: Vec<[f32; 4]>,
}

impl Surface {
    pub fn new(si: usize, seed: u64, neglect_days: f32) -> Self {
        let d = &SURFS[si];
        let (nu, nv) = ((d.w * d.density) as usize, (d.h * d.density) as usize);
        let mut g = vec![[0.0; 4]; nu * nv];
        for iv in 0..nv {
            for iu in 0..nu {
                let (u, v) = ((iu as f32 + 0.5) / d.density, (iv as f32 + 0.5) / d.density);
                let r = grime_rates(seed, si, u, v);
                let var = 0.6 + 0.8 * fbm(seed + 31, u * 2.0, v * 2.0);
                let neglect = if si == SI_CAR { 21.0 } else { neglect_days };
                g[iv * nu + iu] = r.map(|x| (x * neglect * var).min(1.0));
            }
        }
        let (ww, wh) = (nu.div_ceil(WCELL), nv.div_ceil(WCELL));
        Surface {
            nu,
            nv,
            density: d.density,
            g,
            dmg: vec![0.0; nu * nv],
            wet_t: vec![NO_T; nu * nv],
            chem_t: vec![NO_T; nu * nv],
            chem_k: vec![0; nu * nv],
            seal: vec![0.0; nu * nv],
            water: {
                let cell = WCELL as f32 / d.density;
                let var = (0..ww * wh).map(|i| 0.55 + 0.9 * fbm(seed + 77 + si as u64, (i % ww) as f32 * cell * 1.7, (i / ww) as f32 * cell * 1.7)).collect();
                let sun_w = (d.w / 0.5).ceil() as usize;
                let sun_h = (d.h / 0.5).ceil() as usize;
                Water { w: ww, h: wh, depth: vec![0.0; ww * wh], sed: vec![0.0; ww * wh], bio: vec![0.0; ww * wh], damp: vec![0.0; ww * wh], var, sun: vec![1.0; sun_w * sun_h], sun_w, sun_t: f64::MIN, active: false, dirty: true, since_upload: 0.0 }
            },
            dirty: Some([0, 0, nu, nv]),
            chem_active: false,
            rates: Vec::new(),
        }
    }
    pub fn mark(&mut self, a: [usize; 4]) {
        self.dirty = Some(match self.dirty { Some(d) => [d[0].min(a[0]), d[1].min(a[1]), d[2].max(a[2]), d[3].max(a[3])], None => a });
    }
    pub fn clean_pct(&self) -> f32 {
        100.0 * self.g.iter().filter(|g| g.iter().fold(0.0f32, |a, &b| a.max(b)) < 0.1).count() as f32 / self.g.len() as f32
    }
    pub fn region_grime(&self, u0: f32, v0: f32, u1: f32, v1: f32) -> f32 {
        let (mut s, mut n) = (0.0, 0);
        for iv in (v0 * self.density) as usize..((v1 * self.density) as usize).min(self.nv) {
            for iu in (u0 * self.density) as usize..((u1 * self.density) as usize).min(self.nu) {
                s += self.g[iv * self.nu + iu].iter().fold(0.0f32, |a, &b| a.max(b));
                n += 1;
            }
        }
        s / n.max(1) as f32
    }
}

/// What one spray footprint does, in world units.
pub struct Jet {
    pub p: f32,         // impact pressure (P0·k/(1+(d/d0)²)·cosθ)
    pub r: f32,         // footprint radius, m
    pub soap: bool,     // soap tip: applies the selected chemical instead of blasting
    pub chem: u8,       // selected chemical
    pub hot: bool,      // hot-water unit
    pub dt: f32,        // real seconds
    pub now: f32,       // game minutes (relative)
    pub day: f32,       // game day (for the sealer)
    pub temp: f32,      // air temperature (detergent dries on hot concrete)
}

/// Impact pressure each grime channel needs at texel `i`, after the chemical on it (and hot water) has worked.
pub fn thresholds(s: &Surface, i: usize, now: f32, hot: bool) -> [f32; 4] {
    let age = now - s.chem_t[i];
    let has = s.chem_t[i] > NO_T;
    let ramp = |minutes: f32| if has { (age / minutes).clamp(0.0, 1.0) } else { 0.0 };
    let mut thr = THR;
    match s.chem_k[i] {
        CH_DETERGENT => {
            let e = ramp(5.0);
            thr[1] *= 1.0 - 0.7 * e;
            thr[2] *= 1.0 - 0.7 * e;
        }
        CH_DEGREASER => thr[2] *= 1.0 - 0.85 * ramp(3.0),
        CH_BIOCIDE => thr[1] *= 1.0 - 0.9 * (((age - 2880.0) / 4320.0).clamp(0.0, 1.0) * has as u8 as f32),
        CH_EFFLOR => thr[3] = 9.0 - 8.85 * ramp(5.0),
        _ => {}
    }
    if hot {
        thr[1] *= 0.6;
        thr[2] *= 0.6;
    }
    thr
}
/// Texel index at (u, v) metres on a surface.
pub fn texel(s: &Surface, u: f32, v: f32) -> usize {
    ((v * s.density) as usize).min(s.nv - 1) * s.nu + ((u * s.density) as usize).min(s.nu - 1)
}

/// Stamp one footprint: Δgrime = -k · max(0, P - threshold) · dt, chemistry, damage above material
/// strength, and water + loosened dirt into the runoff grid.
pub fn stamp(s: &mut Surface, si: usize, u: f32, v: f32, j: &Jet) {
    if !washable(si) {
        return;
    }
    let dens = s.density;
    let (cu, cv, rt) = (u * dens, v * dens, (j.r * dens).max(0.7));
    let (u0, u1) = (((cu - rt).floor().max(0.0)) as usize, ((cu + rt).ceil() as usize).min(s.nu));
    let (v0, v1) = (((cv - rt).floor().max(0.0)) as usize, ((cv + rt).ceil() as usize).min(s.nv));
    let ww = s.water.w;
    // water laid down: ~7 L/min spread over the fan's 16 footprints (j.dt already carries this footprint's share),
    // as depth over the footprint; each texel adds its 1/16 share of a 4×4-texel water cell
    let r_mm = (rt / dens * 1000.0).max(5.0);
    let film = 7.0e6 / 60.0 * j.dt / 16.0 / (std::f32::consts::PI * r_mm * r_mm) / (WCELL * WCELL) as f32;
    for iv in v0..v1 {
        for iu in u0..u1 {
            if (iu as f32 + 0.5 - cu).powi(2) + (iv as f32 + 0.5 - cv).powi(2) > rt * rt {
                continue;
            }
            let i = iv * s.nu + iu;
            let wi = (iv / WCELL) * ww + iu / WCELL;
            s.wet_t[i] = j.now;
            if j.soap {
                if j.chem == CH_SEALER {
                    // sealer only bonds to clean, dry surfaces; on grime it seals the dirt in
                    let dry = j.now - s.wet_t[i] > 30.0 || s.wet_t[i] <= NO_T + 1.0;
                    let _ = dry;
                    s.seal[i] = j.day + 120.0;
                } else if s.chem_k[i] != j.chem || s.chem_t[i] <= NO_T {
                    s.chem_k[i] = j.chem;
                    s.chem_t[i] = j.now;
                }
                s.chem_active = true;
                s.water.depth[wi] += film * 0.3; // the soap tip runs at low flow
                continue;
            }
            let k = s.chem_k[i];
            let has = s.chem_t[i] > NO_T;
            let thr = thresholds(s, i, j.now, j.hot);
            let mut removed = 0.0;
            for ch in 0..4 {
                let take = (KCH[ch] * (j.p - thr[ch]).max(0.0) * j.dt).min(s.g[i][ch]);
                s.g[i][ch] -= take;
                removed += take;
            }
            if j.p > 0.03 && has {
                if k == CH_BIOCIDE {
                    s.water.bio[wi] += 1.0 / 16.0; // rinsed biocide runs off with the water
                }
                s.chem_t[i] = NO_T;
                s.chem_k[i] = CH_NONE;
            }
            let strength = damage_strength(si, iv as f32 / dens);
            s.dmg[i] = (s.dmg[i] + (j.p - strength).max(0.0) * 0.6 * j.dt).min(1.0);
            // water film and loosened dirt go into the runoff grid
            s.water.depth[wi] += film;
            s.water.sed[wi] += removed * 0.25 / 16.0;
        }
    }
    s.water.active = true;
    s.mark([u0, v0, u1, v1]);
}

/// One explicit step of the runoff model ("virtual pipes" shallow water on the coarse grid):
/// water flows to lower neighbours by bed slope + water surface, carries suspended dirt and
/// biocide, deposits dirt as streaks where the film dries, and leaves at the edges.
/// Returns world positions (and biocide amounts) of water that ran off the surface.
pub fn flow(s: &mut Surface, si: usize, dt: f32) -> Vec<(Vec3, f32)> {
    let mut exits = vec![];
    if !s.water.active {
        return exits;
    }
    let d = &SURFS[si];
    let (w, h) = (s.water.w, s.water.h);
    let cell_m = WCELL as f32 / s.density;
    // bed height in mm: floors fall along `slope`, walls drop 1000 mm per metre
    let wall = d.n.y.abs() < 0.5;
    let bed = |x: usize, y: usize| -> f32 {
        let (um, vm) = ((x as f32 + 0.5) * cell_m, (y as f32 + 0.5) * cell_m);
        if wall { vm * 1000.0 } else { -(d.slope.x * um + d.slope.y * vm) * 1000.0 + (fbm(si as u64, um * 0.8, vm * 0.8) - 0.5) * 3.0 }
    };
    let dt = dt.min(0.05);
    // sheet flow (Manning): v = h^(2/3)·√S / n, roughness n ≈ 0.013 smooth concrete … 0.02 timber; a retention film
    // (surface tension) never flows and has to evaporate or soak in
    let n_man = match d.mat { S_GLASS | S_CAR | S_DOOR => 0.011, S_DECK | S_CLAD | S_TEAK => 0.02, _ => 0.014 };
    let retain = match d.mat { S_GLASS | S_CAR => 0.03, S_DOOR => 0.04, _ => 0.07 }; // mm
    let cell_mm = cell_m * 1000.0;
    let mut nd = s.water.depth.clone();
    let mut ns = s.water.sed.clone();
    let mut nb = s.water.bio.clone();
    let mut any = false;
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            let dep = s.water.depth[i];
            if dep < 1e-4 {
                continue;
            }
            any = true;
            let mobile = dep - retain;
            if mobile <= 0.0 {
                continue;
            }
            let hi = bed(x, y) + dep;
            let nbrs = [(x as i32 - 1, y as i32), (x as i32 + 1, y as i32), (x as i32, y as i32 - 1), (x as i32, y as i32 + 1)];
            let mut out = [0.0f32; 4];
            let mut tot = 0.0;
            for (n, &(nx, ny)) in nbrs.iter().enumerate() {
                let hn = if nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32 {
                    hi - 40.0 - if wall && ny < 0 { 1000.0 } else { 0.0 } // edge: falls off
                } else {
                    let j = ny as usize * w + nx as usize;
                    bed(nx as usize, ny as usize) + s.water.depth[j]
                };
                let dh = hi - hn;
                if dh > 0.0 {
                    let v = (dep / 1000.0).powf(2.0 / 3.0) * (dh / cell_mm).min(1.0).sqrt() / n_man; // m/s
                    out[n] = mobile * (v * dt / cell_m).min(0.24);
                }
                tot += out[n];
            }
            if tot <= 0.0 {
                continue;
            }
            let scale = (mobile / tot).min(1.0);
            let frac = tot * scale / dep;
            let (sed, bio) = (s.water.sed[i] * frac, s.water.bio[i] * frac);
            nd[i] -= tot * scale;
            ns[i] -= sed;
            nb[i] -= bio;
            for (n, &(nx, ny)) in nbrs.iter().enumerate() {
                let f = out[n] * scale;
                if f <= 0.0 {
                    continue;
                }
                let share = f / (tot * scale);
                if nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32 {
                    if bio * share > 1e-4 || f > 0.02 {
                        let (um, vm) = ((nx as f32 + 0.5).clamp(-0.5, w as f32 + 0.5) * cell_m, (ny as f32 + 0.5).clamp(-0.5, h as f32 + 0.5) * cell_m);
                        exits.push((d.o + d.u * um + d.v * vm, bio * share));
                    }
                    continue;
                }
                let j = ny as usize * w + nx as usize;
                nd[j] += f;
                ns[j] += sed * share;
                nb[j] += bio * share;
            }
        }
    }
    s.water.depth = nd;
    s.water.sed = ns;
    s.water.bio = nb;
    s.water.active = any || s.water.damp.iter().any(|&d| d > 1e-3);
    if any {
        s.water.dirty = true;
    }
    exits
}

/// Porous materials soak water up and stay dark after the shine has gone: (pore capacity mm, soak rate mm/min,
/// darkening when saturated, solar absorptivity). Soak rates are aged, weathered material (initial sorption). Non-porous ones (paint, glass, car) hold only a film.
pub fn porosity(mat: u32) -> (f32, f32, f32, f32) {
    match mat {
        S_CONCRETE => (1.2, 0.035, 0.45, 0.65),
        S_STONE => (0.8, 0.025, 0.4, 0.6),
        S_DOOR => (0.0, 0.0, 0.0, 0.3),
        S_FRONT => (1.0, 0.03, 0.35, 0.55),
        S_RENDER | S_WALL => (0.6, 0.04, 0.3, 0.4),
        S_GLASS => (0.0, 0.0, 0.0, 0.1),
        S_CLAD => (1.5, 0.03, 0.35, 0.7),
        S_DECK => (2.0, 0.03, 0.4, 0.7),
        S_CAR => (0.0, 0.0, 0.0, 0.62),
        S_TEAK => (0.8, 0.01, 0.35, 0.65),
        _ => (0.5, 0.03, 0.3, 0.5),
    }
}
/// Saturation vapour pressure over water, hPa (Magnus).
pub fn es_hpa(t: f32) -> f32 {
    6.112 * (17.62 * t / (243.12 + t)).exp()
}
/// Weather a drying surface sees.
#[derive(Clone, Copy)]
pub struct DryEnv {
    pub t_air: f32,
    pub rh: f32,
    pub wind: f32, // km/h at 10 m
    pub sun: Vec3,
    pub cloud: f32,
    pub rain: f32, // mm/h (not snow)
}
/// Evaporation from a wet surface in mm per hour (negative = dew forming), Penman-style: a wind function times the
/// vapour deficit at the *surface* temperature, plus the share of absorbed sunshine that goes into evaporation.
/// Sunlit dark surfaces run far hotter than the air (wet ones less, evaporation cools them); clear calm nights chill
/// upward-facing surfaces a few degrees below the air, which is when dew forms.
pub fn evap_rate(e: &DryEnv, n: Vec3, absorb: f32, lit: f32, wet: bool) -> f32 {
    let insol = if e.sun.y > 0.0 { n.dot(e.sun).max(0.0) * (1.0 - 0.75 * e.cloud) * lit } else { 0.0 };
    let night = if e.sun.y < 0.05 { 3.5 * (1.0 - e.cloud) * (1.0 - (e.wind / 20.0).min(1.0)) * n.y.max(0.25) } else { 0.0 };
    let ts = e.t_air + 30.0 * absorb * insol * if wet { 0.55 } else { 1.0 } - night;
    let u2 = (e.wind / 3.6 * 0.75).max(0.3);
    let fu = 0.26 * (1.0 + 0.54 * u2) / 24.0; // mm/h per hPa
    if ts < 0.0 && e.t_air < 0.5 {
        return 0.02 * fu * (es_hpa(ts) - e.rh * es_hpa(e.t_air)).max(0.0); // frozen: slow sublimation only
    }
    fu * (es_hpa(ts) - e.rh.clamp(0.0, 1.0) * es_hpa(e.t_air)) + 0.6 * absorb * insol
}
/// World position and outward normal of a water cell (for sun visibility).
pub fn cell_world(si: usize, u: f32, v: f32) -> (Vec3, Vec3) {
    let d = &SURFS[si];
    if si == SI_CAR {
        let h = CAR_H;
        return if v < h {
            (Vec3::new(CAR_X.0 + u, v, CAR_Z.0), Vec3::NEG_Z)
        } else if v < 2.0 * h {
            (Vec3::new(CAR_X.0 + u, v - h, CAR_Z.1), Vec3::Z)
        } else {
            (Vec3::new(CAR_X.0 + u, h, CAR_Z.0 + v - 2.0 * h), Vec3::Y)
        };
    }
    (d.o + d.u * u + d.v * v, d.n)
}

/// Evaporate, soak in and dry out over `dt_h` game hours; dew on clear calm nights; rain wets and soaks.
/// Film that finishes evaporating in strong sun on glass and paint leaves mineral spots.
pub fn dry(s: &mut Surface, si: usize, dt_h: f32, e: &DryEnv) {
    let d = &SURFS[si];
    let (cap, soak, _, absorb) = porosity(d.mat);
    let wall = d.n.y.abs() < 0.5 && si != SI_CAR;
    let (w, h) = (s.water.w, s.water.h);
    let cell_m = WCELL as f32 / s.density;
    // the rate only depends on orientation and sun, so compute it for the few distinct cases
    let rates = |n: Vec3| [evap_rate(e, n, absorb, 0.0, true), evap_rate(e, n, absorb, 1.0, true), evap_rate(e, n, absorb, 1.0, false)];
    let r_main = rates(d.n);
    let r_car = [rates(Vec3::NEG_Z), rates(Vec3::Z), rates(Vec3::Y)];
    let mut any = false;
    let mut marks: Vec<[usize; 4]> = vec![];
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            let (um, vm) = ((x as f32 + 0.5) * cell_m, (y as f32 + 0.5) * cell_m);
            let lit = s.water.sun[((vm / 0.5) as usize).min(s.water.sun.len() / s.water.sun_w - 1) * s.water.sun_w + ((um / 0.5) as usize).min(s.water.sun_w - 1)];
            let r = if si == SI_CAR { r_car[if vm < CAR_H { 0 } else if vm < 2.0 * CAR_H { 1 } else { 2 }] } else { r_main };
            let film0 = s.water.depth[i];
            let mut film = film0;
            let mut damp = s.water.damp[i];
            let pc = cap * s.water.var[i];
            let rate = if film > 1e-4 || damp > 1e-3 { r[0] + (r[1] - r[0]) * lit } else { r[0] + (r[2] - r[0]) * lit };
            // rain: exposed surfaces (walls only under driven rain) pick up water
            if e.rain > 0.1 {
                let expo = if wall { 0.15 } else { 1.0 };
                if pc > 0.0 {
                    damp = (damp + e.rain * expo * dt_h * 3.0 / pc).min(1.0);
                } else {
                    film = film.max(0.08 * expo); // beads on glass and paint
                }
            }
            let mut budget = rate * dt_h;
            if budget < 0.0 {
                // dew condenses (more on still, smooth surfaces); porous ones take it into the pores
                let dew = -budget * (0.6 + 0.4 * s.water.var[i]);
                if pc > 0.0 { damp = (damp + dew / pc).min(1.0) } else { film = (film + dew).min(0.25) }
                budget = 0.0;
            }
            let ev = film.min(budget);
            film -= ev;
            budget -= ev;
            if pc > 0.0 && film > 0.0 {
                let take = film.min(soak * (1.0 - damp) * 60.0 * dt_h).min((1.0 - damp) * pc); // sorption slows as pores fill
                film -= take;
                damp += take / pc;
            }
            if film <= 1e-5 && pc > 0.0 && budget > 0.0 {
                // falling-rate period: the emptier the pores, the slower they give up water
                damp = (damp - budget * (0.15 + 0.85 * damp.sqrt()) / pc).max(0.0);
            }
            // dirt settles where the film gets thin (streaks), spots where it vanished in hot sun
            let (tx, ty) = (x * WCELL, y * WCELL);
            if s.water.sed[i] > 1e-5 && film < 0.25 {
                let settle = s.water.sed[i] * (1.0 - film / 0.25).clamp(0.2, 1.0) * (dt_h * 7200.0).min(1.0);
                s.water.sed[i] -= settle;
                for yy in ty..(ty + WCELL).min(s.nv) {
                    for xx in tx..(tx + WCELL).min(s.nu) {
                        let ti = yy * s.nu + xx;
                        s.g[ti][0] = (s.g[ti][0] + settle * (0.7 + 0.6 * fbm(9, xx as f32 * 0.7, yy as f32 * 0.9))).min(1.0);
                    }
                }
                marks.push([tx, ty, (tx + WCELL).min(s.nu), (ty + WCELL).min(s.nv)]);
            }
            if pc == 0.0 && film0 > 0.03 && film <= 0.01 && lit > 0.5 && rate > 0.35 {
                for yy in ty..(ty + WCELL).min(s.nv) {
                    for xx in tx..(tx + WCELL).min(s.nu) {
                        if hash((xx * 7919 + yy * 104_729 + si * 31) as u64 + (film0 * 1e4) as u64) % 5 == 0 {
                            let ti = yy * s.nu + xx;
                            s.g[ti][3] = (s.g[ti][3] + 0.08).min(0.6);
                        }
                    }
                }
                marks.push([tx, ty, (tx + WCELL).min(s.nu), (ty + WCELL).min(s.nv)]);
            }
            if film <= 0.0 {
                s.water.bio[i] = 0.0;
            }
            s.water.depth[i] = film.max(0.0);
            s.water.damp[i] = damp;
            any |= film > 1e-4 || damp > 1e-3;
        }
    }
    for m in marks {
        s.mark(m);
    }
    s.water.active = any;
    s.water.since_upload += dt_h * 3600.0;
    if s.water.since_upload > 15.0 || !any {
        s.water.since_upload = 0.0;
        s.water.dirty = true;
    }
}

// ---------- hose: position-based dynamics rod ----------
pub const HOSE_NODES: usize = 41;
pub const HOSE_LEN: f32 = 25.0;
pub struct Hose {
    pub p: Vec<Vec3>,
    prev: Vec<Vec3>,
    pub kinked: bool,
    pub taut: bool,
}
impl Hose {
    pub fn new(tap: Vec3, end: Vec3) -> Self {
        let p: Vec<Vec3> = (0..HOSE_NODES).map(|i| tap + (end - tap) * (i as f32 / (HOSE_NODES - 1) as f32)).collect();
        Hose { prev: p.clone(), p, kinked: false, taut: false }
    }
    /// Step the rod: gravity, ground and building collision with friction, stretch and bend
    /// constraints. The tap end is pinned; the wand end follows the hands. Detects kinks.
    pub fn step(&mut self, tap: Vec3, hand: Vec3, dt: f32, boxes: &[Bx]) {
        let seg = HOSE_LEN / (HOSE_NODES - 1) as f32;
        let n = HOSE_NODES;
        let dt = dt.clamp(0.001, 0.033);
        for i in 1..n - 1 {
            let v = (self.p[i] - self.prev[i]) * 0.98;
            self.prev[i] = self.p[i];
            self.p[i] += v + Vec3::new(0.0, -9.8, 0.0) * dt * dt;
        }
        self.p[0] = tap;
        self.p[n - 1] = hand;
        for _ in 0..10 {
            for i in 0..n - 1 {
                let d = self.p[i + 1] - self.p[i];
                let l = d.length().max(1e-5);
                if l > seg {
                    let corr = d * ((l - seg) / l);
                    let (wa, wb) = (if i == 0 { 0.0 } else { 0.5 }, if i + 1 == n - 1 { 0.0 } else { 0.5 });
                    let s = wa + wb;
                    if s > 0.0 {
                        self.p[i] += corr * (wa / s);
                        self.p[i + 1] -= corr * (wb / s);
                    }
                }
            }
            // light bending stiffness (rubber hose resists folding)
            for i in 1..n - 2 {
                let mid = (self.p[i - 1] + self.p[i + 1]) * 0.5;
                let pi = self.p[i];
                self.p[i] = pi + (mid - pi) * 0.04;
            }
            for i in 1..n - 1 {
                let q = &mut self.p[i];
                if q.y < 0.015 {
                    q.y = 0.015;
                    // ground friction
                    let pv = &mut self.prev[i];
                    pv.x += (q.x - pv.x) * 0.6;
                    pv.z += (q.z - pv.z) * 0.6;
                }
                for b in boxes.iter().filter(|b| b.solid && b.max.y > 0.3) {
                    if q.y > b.max.y + 0.02 {
                        continue;
                    }
                    let c = Vec2::new(q.x.clamp(b.min.x, b.max.x), q.z.clamp(b.min.z, b.max.z));
                    let dd = q.xz() - c;
                    let l = dd.length();
                    let r = 0.02;
                    if l < r {
                        let push = if l > 1e-5 { dd / l * (r - l) } else {
                            // inside: push to the nearest face
                            let (dx0, dx1, dz0, dz1) = (q.x - b.min.x, b.max.x - q.x, q.z - b.min.z, b.max.z - q.z);
                            let m = dx0.min(dx1).min(dz0).min(dz1);
                            if m == dx0 { Vec2::new(-dx0 - r, 0.0) } else if m == dx1 { Vec2::new(dx1 + r, 0.0) } else if m == dz0 { Vec2::new(0.0, -dz0 - r) } else { Vec2::new(0.0, dz1 + r) }
                        };
                        q.x += push.x;
                        q.z += push.y;
                    }
                }
            }
        }
        // a kink: the hose folds back on itself over a short length (around a sharp corner)
        self.kinked = (2..n - 2).any(|i| {
            let (a, b) = ((self.p[i] - self.p[i - 2]).normalize_or_zero(), (self.p[i + 2] - self.p[i]).normalize_or_zero());
            a.dot(b) < -0.35
        });
        let path: f32 = (0..n - 1).map(|i| self.p[i].distance(self.p[i + 1])).sum();
        self.taut = path > HOSE_LEN * 0.995;
    }
    /// How far the hands may be from the hose's second-to-last node (the hose holds you back).
    pub fn reach_limit(&self, hand: Vec3) -> Option<Vec3> {
        let seg = HOSE_LEN / (HOSE_NODES - 1) as f32;
        let a = self.p[HOSE_NODES - 2];
        let d = hand - a;
        (self.taut && d.length() > seg * 1.05).then(|| a + d.normalize() * seg * 1.05)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::BOXES;
    /// The baked model (web/assets/house.bin) has faces on every washable house wall, the garage door rectangle
    /// catches the wooden doors, and every interaction point and the spawn stay outside the house's collision.
    #[test]
    fn car_model_fills_the_wash_box() {
        let bin = include_bytes!("../web/assets/car.bin");
        let rd = |o: usize| u32::from_le_bytes(bin[o..o + 4].try_into().unwrap()) as usize;
        let (nv, n0, ng) = (rd(0), rd(4), rd(8));
        let (vmin, vext) = (Vec3::new(10.5, -0.05, 6.0), Vec3::new(5.2, 1.4, 2.6)); // tools/carbake QMIN/QEXT
        let (mut lo, mut hi) = (Vec3::MAX, Vec3::MIN);
        let mut paint_out = 0;
        for i in 0..nv {
            let q = &bin[16 + i * 20..];
            let u = |k: usize| u16::from_le_bytes([q[k * 2], q[k * 2 + 1]]);
            let p = vmin + Vec3::new(u(0) as f32, u(1) as f32, u(2) as f32) / 65535.0 * vext;
            (lo, hi) = (lo.min(p), hi.max(p));
            let inside = p.x >= CAR_X.0 - 0.01 && p.x <= CAR_X.1 + 0.01 && p.z >= CAR_Z.0 - 0.01 && p.z <= CAR_Z.1 + 0.01 && p.y <= CAR_H + 0.01;
            paint_out += (u(3) & 255 == 0 && !inside) as usize;
        }
        println!("car bbox {lo:?} .. {hi:?}, {} opaque + {} glass tris, paint vertices outside the atlas box {paint_out}", n0 / 3, ng / 3);
        assert!(lo.y.abs() < 0.005, "tyres stand on the driveway");
        assert!(hi.y > CAR_H - 0.05 && hi.y < CAR_H + 0.01, "roof at the box height");
        assert!(paint_out * 100 < nv, "the paint maps into the wash atlas (mirrors may poke a few cm out)");
        assert!(ng > 0 && n0 / 3 < 200_000, "glass baked and LOD0 within budget");
    }
    #[test]
    fn house_model_walls_and_layout() {
        let bin = include_bytes!("../web/assets/house.bin");
        let rd = |o: usize| u32::from_le_bytes(bin[o..o + 4].try_into().unwrap()) as usize;
        let (nv, ni0, isz) = (rd(0), rd(4), rd(12));
        let (vmin, vext) = (Vec3::new(18.0, -0.5, -1.0), Vec3::new(24.0, 13.0, 28.0)); // render.rs HOUSE_MIN/EXT
        let vert = |i: usize| {
            let q = &bin[16 + i * 20..];
            let u = |k: usize| u16::from_le_bytes([q[k * 2], q[k * 2 + 1]]);
            (vmin + Vec3::new(u(0) as f32, u(1) as f32, u(2) as f32) / 65535.0 * vext, u(3))
        };
        let ib = &bin[16 + nv * 20..];
        let idx = |k: usize| if isz == 4 { u32::from_le_bytes(ib[k * 4..k * 4 + 4].try_into().unwrap()) as usize } else { u16::from_le_bytes([ib[k * 2], ib[k * 2 + 1]]) as usize };
        let mut count = [0usize; 8];
        let mut door_wood = 0;
        for t in (0..ni0).step_by(3) {
            let [(a, ma), (b, _), (c, _)] = [vert(idx(t)), vert(idx(t + 1)), vert(idx(t + 2))];
            if let Some(si) = house_surf((a + b + c) / 3.0, (b - a).cross(c - a).normalize_or_zero()) {
                count[si] += 1;
                door_wood += (si == 2 && ma == 7) as usize;
            }
        }
        println!("faces per house wall {:?}, wooden of the door's {}", &count[2..], door_wood);
        assert!(count[2..].iter().all(|&n| n > 40), "every house wall gets faces: {count:?}");
        assert!(door_wood * 2 > count[2], "the garage door rectangle is mostly the wooden doors");
        let solid = |p: glam::Vec2| BOXES.iter().filter(|b| b.solid).any(|b| p.x > b.min.x - 0.25 && p.x < b.max.x + 0.25 && p.y > b.min.z - 0.25 && p.y < b.max.z + 0.25);
        use crate::game::*;
        use crate::sim::{DOOR, GARAGE};
        for (name, p) in [("door", DOOR), ("garage", GARAGE), ("bench", BENCH), ("panel", PANEL), ("fridge", FRIDGE), ("bowls", BOWLS), ("porch", PORCH), ("spawn", glam::Vec2::new(-1.0, 18.6))] {
            assert!(!solid(p), "{name} at {p:?} is inside the house");
        }
    }
}
