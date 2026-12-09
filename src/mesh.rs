//! Procedural geometry: buildings and their details, branching trees with leaf cards,
//! the hedge, cars, neighbouring houses and the distant tree line.
use crate::sim::*;
use glam::Vec3;

/// Opaque mesh vertex. `c.a` carries the material id + 1 (see shaders/scene.wgsl `fs_mesh`).
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct V {
    pub p: [f32; 3],
    pub n: [f32; 3],
    pub c: [f32; 4],
}

/// Foliage card vertex.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct FV {
    pub p: [f32; 3],
    pub n: [f32; 3],  // crown "sphere" normal for soft canopy lighting
    pub cn: [f32; 3], // card face normal
    pub uv: [f32; 2],
    pub seed: f32,
    pub sway: f32, // 0 at the trunk, 1 at the crown edge
    pub kind: f32, // 0 oak, 1 apple/orchard, 2 hedge
}

// material ids
pub const M_RENDER: f32 = 0.0;
pub const M_ROOF: f32 = 1.0;
pub const M_WOOD: f32 = 2.0;
pub const M_GLASS: f32 = 3.0;
pub const M_LEAF: f32 = 4.0;
pub const M_PAINT: f32 = 5.0;
pub const M_RUBBER: f32 = 6.0;
pub const M_HEDGE: f32 = 7.0;
pub const M_BARK: f32 = 8.0;
pub const M_HOUSE: f32 = 9.0;
pub const M_TRIM: f32 = 10.0;
pub const M_METAL: f32 = 11.0;
pub const M_BRICK: f32 = 12.0;
pub const M_LAMP: f32 = 13.0;

pub(crate) fn col(c: [f32; 3], m: f32) -> [f32; 4] {
    [c[0], c[1], c[2], m + 1.0]
}

/// Oriented box from centre and three half-extent vectors.
pub fn push_box(out: &mut Vec<V>, c: Vec3, ax: [Vec3; 3], col: [f32; 4]) {
    for k in 0..3 {
        let (a, b) = (ax[(k + 1) % 3], ax[(k + 2) % 3]);
        for s in [-1.0, 1.0] {
            let fc = c + ax[k] * s;
            let n = (ax[k] * s).normalize().to_array();
            for q in [fc - a - b, fc + a - b, fc + a + b, fc - a - b, fc + a + b, fc - a + b] {
                out.push(V { p: q.to_array(), n, c: col });
            }
        }
    }
}
pub fn push_aabb(out: &mut Vec<V>, mn: Vec3, mx: Vec3, col: [f32; 4]) {
    let (c, e) = ((mn + mx) * 0.5, (mx - mn) * 0.5);
    push_box(out, c, [Vec3::X * e.x, Vec3::Y * e.y, Vec3::Z * e.z], col);
}
/// Camera-facing strip from a to b (jets, streaks).
pub fn push_line(out: &mut Vec<V>, a: Vec3, b: Vec3, cam: Vec3, width: f32, col: [f32; 4]) {
    let side = (b - a).cross(cam - a).normalize_or_zero() * width;
    let n = (cam - a).normalize_or_zero().to_array();
    for q in [a - side, b - side, b + side, a - side, b + side, a + side] {
        out.push(V { p: q.to_array(), n, c: col });
    }
}
/// Camera-facing square (mist puffs, splashes).
/// Motion-blurred raindrop: a thin streak that fades out at both ends.
pub fn push_streak(out: &mut Vec<V>, a: Vec3, b: Vec3, cam: Vec3, width: f32, col: [f32; 4]) {
    let side = (b - a).cross(cam - a).normalize_or_zero() * width;
    let m = (a + b) * 0.5;
    let n = (cam - m).normalize_or_zero().to_array();
    let clear = [col[0], col[1], col[2], 0.0];
    for (p, c) in [(a, clear), (m - side, col), (m + side, col), (b, clear), (m + side, col), (m - side, col)] {
        out.push(V { p: p.to_array(), n, c });
    }
}
/// Soft round sprite: a triangle fan whose alpha falls to zero at the rim.
pub fn push_billboard(out: &mut Vec<V>, c: Vec3, r: f32, right: Vec3, up: Vec3, col: [f32; 4]) {
    let n = right.cross(up).to_array();
    let rim = [col[0], col[1], col[2], 0.0];
    for i in 0..8 {
        let (a0, a1) = (i as f32 / 8.0 * std::f32::consts::TAU, (i + 1) as f32 / 8.0 * std::f32::consts::TAU);
        let (p0, p1) = (c + (right * a0.cos() + up * a0.sin()) * r, c + (right * a1.cos() + up * a1.sin()) * r);
        out.push(V { p: c.to_array(), n, c: col });
        out.push(V { p: p0.to_array(), n, c: rim });
        out.push(V { p: p1.to_array(), n, c: rim });
    }
}
fn tri(out: &mut Vec<V>, a: Vec3, b: Vec3, c: Vec3, centre: Vec3, col: [f32; 4]) {
    let mut n = (b - a).cross(c - a).normalize();
    if n.dot((a + b + c) / 3.0 - centre) < 0.0 {
        n = -n;
    }
    for q in [a, b, c] {
        out.push(V { p: q.to_array(), n: n.to_array(), c: col });
    }
}
/// Pitched roof over a box: ridge along the longer horizontal axis.
pub fn push_gable(out: &mut Vec<V>, mn: Vec3, mx: Vec3, col: [f32; 4]) {
    push_gable_end(out, mn, mx, col, [0.86, 0.82, 0.72, M_HOUSE + 1.0]);
}
pub fn push_gable_end(out: &mut Vec<V>, mn: Vec3, mx: Vec3, col: [f32; 4], wall: [f32; 4]) {
    let along_z = mx.z - mn.z >= mx.x - mn.x;
    let p = |a: f32, y: f32, l: f32| if along_z { Vec3::new(a, y, l) } else { Vec3::new(l, y, a) };
    let (a0, a1, l0, l1) = if along_z { (mn.x, mx.x, mn.z, mx.z) } else { (mn.z, mx.z, mn.x, mx.x) };
    let ac = (a0 + a1) * 0.5;
    let centre = (mn + mx) * 0.5;
    for e in [a0, a1] {
        let (e0, e1, r0, r1) = (p(e, mn.y, l0), p(e, mn.y, l1), p(ac, mx.y, l0), p(ac, mx.y, l1));
        tri(out, e0, e1, r1, centre, col);
        tri(out, e0, r1, r0, centre, col);
    }
    // gable ends sit in the wall plane (inset by the overhang)
    let inset = 0.4f32.min((l1 - l0) * 0.05);
    for (l, s) in [(l0 + inset, 1.0), (l1 - inset, -1.0)] {
        let _ = s;
        let k = (a1 - a0) * 0.5 - inset;
        tri(out, p(ac - k, mn.y, l), p(ac + k, mn.y, l), p(ac, mx.y - inset * (mx.y - mn.y) / ((a1 - a0) * 0.5), l), centre, wall);
    }
    // roof underside so the overhang is not see-through
    for (a, b, c, d) in [(p(a0, mn.y, l0), p(a1, mn.y, l0), p(a1, mn.y, l1), p(a0, mn.y, l1))] {
        let dark = [0.25, 0.24, 0.22, M_WOOD + 1.0];
        let n = [0.0, -1.0, 0.0];
        for q in [a, b, c, a, c, d] {
            out.push(V { p: q.to_array(), n, c: dark });
        }
    }
}
/// Tapered cylinder from a to b.
pub fn push_cyl(out: &mut Vec<V>, a: Vec3, b: Vec3, ra: f32, rb: f32, sides: usize, col: [f32; 4]) {
    let ax = (b - a).normalize();
    let t = if ax.y.abs() < 0.9 { Vec3::Y } else { Vec3::X };
    let (s1, s2) = (ax.cross(t).normalize(), ax.cross(ax.cross(t)).normalize());
    for i in 0..sides {
        let (a0, a1) = (i as f32 / sides as f32 * std::f32::consts::TAU, (i + 1) as f32 / sides as f32 * std::f32::consts::TAU);
        let (d0, d1) = (s1 * a0.cos() + s2 * a0.sin(), s1 * a1.cos() + s2 * a1.sin());
        for (p, n) in [(a + d0 * ra, d0), (a + d1 * ra, d1), (b + d1 * rb, d1), (a + d0 * ra, d0), (b + d1 * rb, d1), (b + d0 * rb, d0)] {
            out.push(V { p: p.to_array(), n: n.to_array(), c: col });
        }
    }
}
/// Generalised cylinder along a polyline with parallel-transport frames: bark furrows and,
/// for trunks, buttress root flare near the ground.
pub fn push_tube(out: &mut Vec<V>, pts: &[(Vec3, f32)], sides: usize, c: [f32; 4], flare: bool, seed: u64) {
    if pts.len() < 2 {
        return;
    }
    let mut frames = Vec::with_capacity(pts.len());
    let t0 = (pts[1].0 - pts[0].0).normalize_or(Vec3::Y);
    let mut nrm = t0.cross(if t0.y.abs() < 0.9 { Vec3::Y } else { Vec3::X }).normalize();
    for i in 0..pts.len() {
        let t = (pts[(i + 1).min(pts.len() - 1)].0 - pts[i.saturating_sub(1)].0).normalize_or(t0);
        nrm = (nrm - t * nrm.dot(t)).normalize_or(nrm);
        frames.push((t, nrm, t.cross(nrm)));
    }
    let ring = |i: usize, k: usize| {
        let (p, r) = pts[i];
        let (_, n, b) = frames[i];
        let a = k as f32 / sides as f32 * std::f32::consts::TAU;
        let d = n * a.cos() + b * a.sin();
        let mut rr = r;
        if r > 0.06 {
            rr *= 1.0 + 0.045 * (a * 7.0 + 3.0 * noise(seed, p.y * 0.8, a)).sin(); // vertical bark furrows
        }
        if flare && p.y < 1.2 {
            let lobes = 0.55 + 0.45 * (a * 5.0 + seed as f32).cos();
            rr *= 1.0 + 1.25 * (-p.y.max(0.0) * 3.2).exp() * lobes; // buttress roots
        }
        (p + d * rr, d)
    };
    for i in 0..pts.len() - 1 {
        for k in 0..sides {
            let q = [ring(i, k), ring(i + 1, k), ring(i + 1, k + 1), ring(i, k), ring(i + 1, k + 1), ring(i, k + 1)];
            for (pp, n) in q {
                out.push(V { p: pp.to_array(), n: n.to_array(), c });
            }
        }
    }
}
/// Lumpy displaced sphere (distant trees).
pub fn push_blob(out: &mut Vec<V>, c: Vec3, r: Vec3, col: [f32; 4], seed: u64, nu: usize, nv: usize) {
    let pt = |i: usize, j: usize| {
        let (th, ph) = (i as f32 / nu as f32 * std::f32::consts::TAU, j as f32 / nv as f32 * std::f32::consts::PI);
        let d = Vec3::new(ph.sin() * th.cos(), ph.cos(), ph.sin() * th.sin());
        let k = 0.8 + 0.4 * fbm(seed, d.x * 1.7 + d.y * 2.3 + 5.0, d.z * 1.7 - d.y * 1.1 + 5.0);
        (c + d * r * k, d)
    };
    for j in 0..nv {
        for i in 0..nu {
            for (p, n) in [pt(i, j), pt(i + 1, j), pt(i + 1, j + 1), pt(i, j), pt(i + 1, j + 1), pt(i, j + 1)] {
                out.push(V { p: p.to_array(), n: n.to_array(), c: col });
            }
        }
    }
}

// ---------- trees ----------
struct Gen<'a> {
    geo: &'a mut Vec<V>,
    fol: &'a mut Vec<FV>,
    seed: u64,
    n: i64,
    crown_c: Vec3,
    crown_r: Vec3,
    leaf: f32,
    kind: f32,
    cards_per_tip: usize,
}
impl Gen<'_> {
    fn r(&mut self) -> f32 {
        self.n += 1;
        rand01(self.seed, self.n, 77)
    }
    fn unit(&mut self) -> Vec3 {
        loop {
            let v = Vec3::new(self.r() * 2.0 - 1.0, self.r() * 2.0 - 1.0, self.r() * 2.0 - 1.0);
            if v.length_squared() < 1.0 && v.length_squared() > 1e-3 {
                return v.normalize();
            }
        }
    }
    fn card(&mut self, c: Vec3, size: f32) {
        let mut b = (self.unit() * 0.6 + ((c - self.crown_c) / self.crown_r).normalize_or_zero() + Vec3::Y * 0.3).normalize();
        if b.length_squared() < 0.5 {
            b = Vec3::Y;
        }
        let a = b.cross(self.unit()).normalize_or(Vec3::X);
        let cn = a.cross(b).normalize();
        let sn = ((c - self.crown_c) / self.crown_r).normalize_or(Vec3::Y);
        let sway = ((c - self.crown_c) / self.crown_r).length().min(1.2);
        let seed = self.r();
        let (ha, hb) = (a * size * 0.5, b * size * 0.5);
        let corners = [(c - ha - hb, [0.0, 1.0]), (c + ha - hb, [1.0, 1.0]), (c + ha + hb, [1.0, 0.0]), (c - ha + hb, [0.0, 0.0])];
        for k in [0, 1, 2, 0, 2, 3] {
            let (p, uv) = corners[k];
            self.fol.push(FV { p: p.to_array(), n: sn.to_array(), cn: cn.to_array(), uv, seed, sway, kind: self.kind });
        }
    }
    fn inside(&self, p: Vec3) -> f32 {
        ((p - self.crown_c) / self.crown_r).length()
    }
    fn branch(&mut self, p: Vec3, dir: Vec3, len: f32, rad: f32, depth: u32) {
        let mut end = p + dir * len;
        let mut l = len;
        while self.inside(end) > 1.0 && l > 0.3 && depth < 3 {
            l *= 0.8;
            end = p + dir * l;
        }
        // gently curved limb: bend sideways and droop under its own weight
        let side = dir.cross(Vec3::Y).normalize_or(Vec3::X) * (self.r() - 0.5) * l * 0.18;
        let mid = p + (end - p) * 0.5 + side - Vec3::Y * l * 0.04 * (1.0 - dir.y.abs());
        let sides = if rad > 0.12 { 12 } else if rad > 0.05 { 8 } else { 5 };
        let seed = self.seed + self.n as u64;
        push_tube(self.geo, &[(p - dir * rad * 0.5, rad), (mid, rad * 0.86), (end, rad * 0.72)], sides, col([0.3, 0.24, 0.18], M_BARK), false, seed);
        if depth == 0 {
            for _ in 0..self.cards_per_tip {
                let off = self.unit() * self.leaf * (0.4 + 1.2 * self.r());
                self.card(end + off, self.leaf);
            }
            return;
        }
        let kids = 2 + (self.r() * 2.2) as u32;
        for k in 0..kids {
            let t = if k == kids - 1 { 1.0 } else { 0.45 + 0.5 * self.r() };
            let s = p + (end - p) * t;
            let out = Vec3::new(s.x - self.crown_c.x, 0.0, s.z - self.crown_c.z).normalize_or(self.unit());
            let nd = (dir * 0.55 + self.unit() * 0.75 + out * 0.45 + Vec3::Y * 0.2).normalize();
            let nl = l * (0.62 + 0.15 * self.r());
            self.branch(s, nd, nl, rad * 0.6, depth - 1);
        }
        if depth <= 1 {
            for _ in 0..self.cards_per_tip / 3 {
                let s = p + (end - p) * self.r();
                let off = self.unit() * self.leaf * 0.8;
                self.card(s + off, self.leaf);
            }
        }
    }
}
fn tree(geo: &mut Vec<V>, fol: &mut Vec<FV>, trunk: &Bx, crown: &Bx, seed: u64, kind: f32) {
    let base = Vec3::new((trunk.min.x + trunk.max.x) * 0.5, 0.0, (trunk.min.z + trunk.max.z) * 0.5);
    let crown_c = (crown.min + crown.max) * 0.5;
    let crown_r = (crown.max - crown.min) * 0.5;
    let trunk_r = (trunk.max.x - trunk.min.x) * 0.5;
    let big = crown_r.x > 3.0;
    let mut g = Gen { geo, fol, seed, n: 0, crown_c, crown_r, leaf: if big { 0.55 } else { 0.4 }, kind, cards_per_tip: if big { 26 } else { 18 } };
    let top = Vec3::new(base.x, crown.min.y + crown_r.y * 0.35, base.z);
    // sinuous trunk with root flare, tapering upward
    let lean = Vec3::new(g.r() - 0.5, 0.0, g.r() - 0.5) * 0.5;
    let pts: Vec<(Vec3, f32)> = (0..9)
        .map(|i| {
            let f = i as f32 / 8.0;
            let wob = Vec3::new(noise(seed, f * 3.0, 1.0) - 0.5, 0.0, noise(seed, f * 3.0, 7.0) - 0.5) * 0.35 * f;
            (base + (top - base) * f + lean * f * f + wob - Vec3::Y * 0.25 * (1.0 - f).powi(8), trunk_r * (1.15 - 0.4 * f))
        })
        .collect();
    push_tube(g.geo, &pts, 16, col([0.3, 0.24, 0.18], M_BARK), true, seed);
    let top = pts[8].0;
    let limbs = if big { 6 } else { 4 };
    for i in 0..limbs {
        let a = i as f32 / limbs as f32 * std::f32::consts::TAU + g.r();
        let d = Vec3::new(a.cos(), 0.9 + 0.5 * g.r(), a.sin()).normalize();
        let start = base + (top - base) * (0.75 + 0.25 * g.r());
        g.branch(start, d, crown_r.x * 0.75, trunk_r * 0.55, if big { 4 } else { 3 });
    }
    g.branch(top, Vec3::Y, crown_r.y * 0.8, trunk_r * 0.5, 3);
    // fill the shell so the crown reads as a full mass from a distance
    for _ in 0..(if big { 60 } else { 25 }) {
        let d = g.unit();
        let c = crown_c + d * crown_r * (0.55 + 0.4 * g.r());
        for _ in 0..8 {
            let off = g.unit() * g.leaf * 0.9;
            g.card(c + off, g.leaf);
        }
    }
}

/// A culling unit of foliage: vertex range plus bounding sphere.
#[derive(Clone, Copy)]
pub struct Chunk {
    pub start: u32,
    pub count: u32,
    pub c: Vec3,
    pub r: f32,
}

/// Static scene geometry (opaque; vertices before `split` are on the lot and cast shadows),
/// foliage cards and the foliage culling chunks.
pub fn build() -> (Vec<V>, usize, Vec<FV>, Vec<Chunk>) {
    let mut chunks: Vec<Chunk> = Vec::new();
    let (mut geo, mut fol) = (Vec::new(), Vec::new());
    for (i, b) in BOXES.iter().enumerate() {
        let c = col(b.col, b.mat as f32);
        match b.mat {
            _ if ROOFS.contains(&i) => push_gable(&mut geo, b.min, b.max, c),
            4 => {} // canopies: generated trees below
            8 => {} // trunks: generated with the tree
            7 => {
                // hedge: dark core plus leaf cards
                push_aabb(&mut geo, b.min + Vec3::new(0.0, 0.0, 0.18), b.max - Vec3::new(0.0, 0.25, 0.18), col([0.06, 0.12, 0.04], M_HEDGE));
                let mut n = 0i64;
                let mut r = || {
                    n += 1;
                    rand01(99, n, 5)
                };
                let len = b.max.x - b.min.x;
                let segs = (len / 10.0).ceil() as usize;
                for seg in 0..segs {
                let start = fol.len() as u32;
                let sx0 = b.min.x + seg as f32 * 10.0;
                let slen = (b.max.x - sx0).min(10.0);
                let count = (slen * 95.0) as usize;
                for _ in 0..count {
                    let face = r();
                    let x = sx0 + r() * slen;
                    let (p, nrm) = if face < 0.4 {
                        (Vec3::new(x, r() * 1.75, b.min.z + r() * 0.12), Vec3::NEG_Z)
                    } else if face < 0.8 {
                        (Vec3::new(x, r() * 1.75, b.max.z - r() * 0.12), Vec3::Z)
                    } else {
                        (Vec3::new(x, b.max.y - r() * 0.15, b.min.z + r() * (b.max.z - b.min.z)), Vec3::Y)
                    };
                    let rnd = Vec3::new(r() - 0.5, r() - 0.5, r() - 0.5);
                    let bvec = (Vec3::Y * 0.7 + nrm * 0.4 + rnd).normalize();
                    let avec = bvec.cross(rnd + nrm).normalize_or(Vec3::X);
                    let cn = avec.cross(bvec).normalize();
                    let s = 0.27 + 0.12 * r();
                    let seed = r();
                    let sn = (nrm + rnd * 0.6).normalize();
                    let corners = [(p - avec * s * 0.5 - bvec * s * 0.5, [0.0, 1.0]), (p + avec * s * 0.5 - bvec * s * 0.5, [1.0, 1.0]), (p + avec * s * 0.5 + bvec * s * 0.5, [1.0, 0.0]), (p - avec * s * 0.5 + bvec * s * 0.5, [0.0, 0.0])];
                    for k in [0, 1, 2, 0, 2, 3] {
                        let (q, uv) = corners[k];
                        fol.push(FV { p: q.to_array(), n: sn.to_array(), cn: cn.to_array(), uv, seed, sway: (q.y / 1.8) * 0.3, kind: 2.0 });
                    }
                }
                chunks.push(Chunk { start, count: fol.len() as u32 - start, c: Vec3::new(sx0 + slen * 0.5, 0.9, (b.min.z + b.max.z) * 0.5), r: slen * 0.5 + 1.2 });
                }
            }
            6 => {
                // chassis: only the dark underbody between the wheels (body, wheels and glass come from `car`)
                push_aabb(&mut geo, Vec3::new(b.min.x + 0.3, 0.14, b.min.z + 0.3), Vec3::new(b.max.x - 0.3, 0.28, b.max.z - 0.3), c);
            }
            3 if b.min.y > 0.5 && b.max.y < 2.0 => {} // glasshouse: part of the car body below
            5 => crate::porsche::build(&mut geo, b.min.x, b.max.x, b.min.z, b.max.z, b.col),
            _ => push_aabb(&mut geo, b.min, b.max, c),
        }
    }
    // generated trees: each trunk box followed by its canopy box
    for i in 0..BOXES.len() - 1 {
        if BOXES[i].mat == 8 && BOXES[i + 1].mat == 4 {
            let kind = if BOXES[i + 1].max.x - BOXES[i + 1].min.x > 8.0 { 0.0 } else { 1.0 };
            let start = fol.len() as u32;
            tree(&mut geo, &mut fol, &BOXES[i], &BOXES[i + 1], 1000 + i as u64, kind);
            let (mn, mx) = (BOXES[i + 1].min, BOXES[i + 1].max);
            chunks.push(Chunk { start, count: fol.len() as u32 - start, c: (mn + mx) * 0.5, r: (mx - mn).length() * 0.5 + 1.0 });
        }
    }
    greenhouse(&mut geo);
    house_details(&mut geo);
    props(&mut geo, &mut fol, &mut chunks);
    let split = geo.len();
    surroundings(&mut geo);
    (geo, split, fol, chunks)
}

pub(crate) fn disc_facing(g: &mut Vec<V>, c: Vec3, n: Vec3, r: f32, aspect: f32, cc: [f32; 4]) {
    let a = n.cross(Vec3::Y).normalize_or(Vec3::Z);
    let b = a.cross(n).normalize();
    for i in 0..18 {
        let (t0, t1) = (i as f32 / 18.0 * std::f32::consts::TAU, (i + 1) as f32 / 18.0 * std::f32::consts::TAU);
        for p in [c, c + (a * t0.cos() * aspect + b * t0.sin()) * r, c + (a * t1.cos() * aspect + b * t1.sin()) * r] {
            g.push(V { p: p.to_array(), n: n.to_array(), c: cc });
        }
    }
}


fn greenhouse(g: &mut Vec<V>) {
    let (x0, x1, z0, z1, h) = (62.0f32, 76.0, 3.0, 13.0, 3.0);
    let frame = col([0.75, 0.76, 0.78], M_METAL);
    push_gable_end(g, Vec3::new(x0, h, z0), Vec3::new(x1, h + 1.6, z1), col([0.68, 0.8, 0.84], M_GLASS), col([0.68, 0.8, 0.84], M_GLASS));
    let bar = 0.035;
    let mut x = x0;
    while x <= x1 + 0.01 {
        for z in [z0, z1] {
            push_aabb(g, Vec3::new(x - bar, 0.0, z - bar), Vec3::new(x + bar, h, z + bar), frame);
        }
        x += 1.0;
    }
    let mut z = z0;
    while z <= z1 + 0.01 {
        for x in [x0, x1] {
            push_aabb(g, Vec3::new(x - bar, 0.0, z - bar), Vec3::new(x + bar, h, z + bar), frame);
        }
        z += 1.0;
    }
    for y in [0.6f32, h] {
        push_aabb(g, Vec3::new(x0 - bar, y - bar, z0 - bar), Vec3::new(x1 + bar, y + bar, z0 + bar), frame);
        push_aabb(g, Vec3::new(x0 - bar, y - bar, z1 - bar), Vec3::new(x1 + bar, y + bar, z1 + bar), frame);
        push_aabb(g, Vec3::new(x0 - bar, y - bar, z0 - bar), Vec3::new(x0 + bar, y + bar, z1 + bar), frame);
        push_aabb(g, Vec3::new(x1 - bar, y - bar, z0 - bar), Vec3::new(x1 + bar, y + bar, z1 + bar), frame);
    }
    push_aabb(g, Vec3::new(x0, h + 1.6 - bar, (z0 + z1) * 0.5 - bar), Vec3::new(x1, h + 1.6 + bar, (z0 + z1) * 0.5 + bar), frame);
}

fn push_disc(g: &mut Vec<V>, c: Vec3, r: f32, up: f32, cc: [f32; 4]) {
    for i in 0..20 {
        let (a0, a1) = (i as f32 / 20.0 * std::f32::consts::TAU, (i + 1) as f32 / 20.0 * std::f32::consts::TAU);
        for p in [c, c + Vec3::new(a0.cos(), 0.0, a0.sin()) * r, c + Vec3::new(a1.cos(), 0.0, a1.sin()) * r] {
            g.push(V { p: p.to_array(), n: [0.0, up, 0.0], c: cc });
        }
    }
}
fn card(fol: &mut Vec<FV>, c: Vec3, a: Vec3, b: Vec3, sn: Vec3, seed: f32, sway: f32, kind: f32) {
    let cn = a.cross(b).normalize_or(Vec3::Y);
    let corners = [(c - a - b, [0.0, 1.0]), (c + a - b, [1.0, 1.0]), (c + a + b, [1.0, 0.0]), (c - a + b, [0.0, 0.0])];
    for k in [0, 1, 2, 0, 2, 3] {
        let (q, uv) = corners[k];
        fol.push(FV { p: q.to_array(), n: sn.to_array(), cn: cn.to_array(), uv, seed, sway, kind });
    }
}
/// Lived-in details: fences, patio set, bins, hose reel, vegetables and a flower border.
fn props(g: &mut Vec<V>, fol: &mut Vec<FV>, chunks: &mut Vec<Chunk>) {
    let wood = col([0.5, 0.4, 0.28], M_WOOD);
    let mut n = 0i64;
    let mut r = || {
        n += 1;
        rand01(4242, n, 1)
    };
    // post-and-rail fence along the street, open at the driveway and path
    for (za, zb) in [(0.2f32, 4.0f32), (12.0, 21.0), (22.5, 58.8)] {
        let mut z = za;
        while z <= zb + 0.01 {
            push_aabb(g, Vec3::new(-0.36, 0.0, z - 0.05), Vec3::new(-0.26, 1.1, z + 0.05), wood);
            z += 2.4;
        }
        for y in [0.45f32, 0.95] {
            push_aabb(g, Vec3::new(-0.33, y - 0.05, za), Vec3::new(-0.29, y + 0.05, zb), wood);
        }
    }
    // post-and-wire on the open boundaries
    let wire = col([0.45, 0.46, 0.48], M_METAL);
    for (a, b, along_x, fixed) in [(0.0f32, 135.0f32, true, 0.12f32), (0.0, 59.0, false, 134.85)] {
        let mut t = a;
        while t <= b {
            let (px, pz) = if along_x { (t, fixed) } else { (fixed, t) };
            push_aabb(g, Vec3::new(px - 0.04, 0.0, pz - 0.04), Vec3::new(px + 0.04, 1.2, pz + 0.04), wood);
            t += 3.0;
        }
        for y in [0.4f32, 0.75, 1.1] {
            let (mn, mx) = if along_x { (Vec3::new(a, y - 0.004, fixed - 0.004), Vec3::new(b, y + 0.004, fixed + 0.004)) } else { (Vec3::new(fixed - 0.004, y - 0.004, a), Vec3::new(fixed + 0.004, y + 0.004, b)) };
            push_aabb(g, mn, mx, wire);
        }
    }
    // patio table, chairs and parasol
    let tc = Vec3::new(37.2, 0.0, 24.0);
    let teak = col([0.42, 0.28, 0.16], M_WOOD);
    push_cyl(g, tc + Vec3::Y * 0.7, tc + Vec3::Y * 0.74, 0.62, 0.62, 20, teak);
    push_disc(g, tc + Vec3::Y * 0.74, 0.62, 1.0, teak);
    push_cyl(g, tc, tc + Vec3::Y * 0.7, 0.05, 0.05, 8, teak);
    for k in 0..4 {
        let a = k as f32 * std::f32::consts::FRAC_PI_2 + 0.4;
        let d = Vec3::new(a.cos(), 0.0, a.sin());
        let c = tc + d * 0.95;
        let sd = Vec3::new(-d.z, 0.0, d.x);
        push_box(g, c + Vec3::Y * 0.44, [d * 0.22, Vec3::Y * 0.025, sd * 0.22], teak);
        push_box(g, c + d * 0.2 + Vec3::Y * 0.7, [d * 0.02, Vec3::Y * 0.25, sd * 0.22], teak);
        for (u2, v2) in [(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            push_box(g, c + d * 0.19 * u2 + sd * 0.19 * v2 + Vec3::Y * 0.22, [d * 0.018, Vec3::Y * 0.22, sd * 0.018], teak);
        }
    }
    push_cyl(g, tc + Vec3::Y * 0.74, tc + Vec3::Y * 2.35, 0.022, 0.02, 8, col([0.85, 0.85, 0.82], M_TRIM));
    push_cyl(g, tc + Vec3::Y * 2.0, tc + Vec3::Y * 2.45, 1.35, 0.03, 16, col([0.75, 0.68, 0.55], M_WOOD));
    push_cyl(g, tc + Vec3::Y * 1.98, tc + Vec3::Y * 2.0, 1.35, 1.35, 16, col([0.75, 0.68, 0.55], M_WOOD));
    // wheelie bins by the garage, hose reel at the tap
    for (k, cc) in [(0, [0.12, 0.3, 0.14]), (1, [0.1, 0.1, 0.11])] {
        let x = 30.4 + k as f32 * 0.7;
        push_aabb(g, Vec3::new(x, 0.05, 4.35), Vec3::new(x + 0.58, 0.98, 5.08), col(cc, M_PAINT));
        push_aabb(g, Vec3::new(x - 0.02, 0.98, 4.32), Vec3::new(x + 0.6, 1.04, 5.12), col(cc, M_PAINT));
        for z in [4.4f32, 5.03] {
            push_cyl(g, Vec3::new(x + 0.05, 0.1, z), Vec3::new(x + 0.05, 0.1, z + 0.05), 0.1, 0.1, 10, col([0.05, 0.05, 0.05], M_RUBBER));
        }
    }
    let hr = Vec3::new(19.55, 0.0, 13.7);
    push_cyl(g, hr + Vec3::new(0.0, 0.35, -0.15), hr + Vec3::new(0.0, 0.35, 0.15), 0.28, 0.28, 18, col([0.15, 0.45, 0.2], M_PAINT));
    push_aabb(g, hr + Vec3::new(-0.05, 0.0, -0.18), hr + Vec3::new(0.05, 0.62, 0.18), col([0.3, 0.3, 0.32], M_METAL));
    // vegetables in the raised beds: leafy rosettes
    for bed in 0..4 {
        let start = fol.len() as u32;
        let x = 79.7 + bed as f32 * 3.0;
        let mut z = 4.35;
        while z < 13.7 {
            for row in [-0.35f32, 0.35] {
                let c = Vec3::new(x + row, 0.32, z);
                let k = 7 + (r() * 3.0) as usize;
                let sz = 0.12 + r() * 0.06;
                for i in 0..k {
                    let a = i as f32 / k as f32 * std::f32::consts::TAU + r();
                    let d = Vec3::new(a.cos(), 0.0, a.sin());
                    let tilt = (d * 0.8 + Vec3::Y * (0.5 + r() * 0.5)).normalize();
                    let side = Vec3::Y.cross(d).normalize_or(Vec3::X);
                    card(fol, c + tilt * sz * 0.9, side * sz * 0.8, tilt * sz, (d + Vec3::Y).normalize(), r(), 0.15, 3.0);
                }
            }
            z += 0.45;
        }
        chunks.push(Chunk { start, count: fol.len() as u32 - start, c: Vec3::new(x, 0.4, 9.0), r: 5.5 });
    }
    // flower border along the facade (either side of the path)
    let start = fol.len() as u32;
    for (za, zb) in [(12.4f32, 20.6f32), (22.9, 31.6)] {
        let count = ((zb - za) * 22.0) as usize;
        for _ in 0..count {
            let c = Vec3::new(18.9 + r() * 0.95, 0.0, za + r() * (zb - za));
            let h = 0.22 + r() * 0.3;
            let seed = r();
            for ang in [0.0f32, std::f32::consts::FRAC_PI_2] {
                let d = Vec3::new(ang.cos(), 0.0, ang.sin());
                card(fol, c + Vec3::Y * h, d * 0.09, Vec3::Y * 0.09, Vec3::Y, seed, 0.4, 4.0);
            }
            let d = Vec3::new(r() - 0.5, 0.0, r() - 0.5).normalize_or(Vec3::X);
            card(fol, c + Vec3::Y * h * 0.45, d * 0.1, Vec3::Y * h * 0.45, (d + Vec3::Y).normalize(), seed, 0.3, 3.0);
        }
    }
    chunks.push(Chunk { start, count: fol.len() as u32 - start, c: Vec3::new(19.4, 0.3, 22.0), r: 10.5 });
}

fn house_details(g: &mut Vec<V>) {
    let sill = col([0.82, 0.8, 0.76], M_TRIM);
    let gutter = col([0.9, 0.9, 0.88], M_METAL);
    // front facade (x = 20): sills under the painted windows of the washable surface
    for wx in [2.5f32, 6.0, 12.0, 15.5] {
        for y in [1.2f32, 3.4] {
            push_aabb(g, Vec3::new(19.82, y - 0.08, 12.0 + wx - 0.06), Vec3::new(20.0, y, 12.0 + wx + 2.06), sill);
            push_aabb(g, Vec3::new(19.9, y + 1.2, 12.0 + wx - 0.06), Vec3::new(20.0, y + 1.32, 12.0 + wx + 2.06), sill);
        }
    }
    // sides and back: windows follow the 4 m grid used by `house_window` in the shader
    let win = |a: f32| (a / 4.0).fract();
    for (fixed, along_z, out) in [(34.0f32, true, 1.0f32), (12.0, false, -1.0), (32.0, false, 1.0)] {
        let (a0, a1) = if along_z { (12.0, 32.0) } else { (20.0, 34.0) };
        let mut a: f32 = a0;
        while a < a1 {
            let k = (a / 4.0).floor();
            let s = k * 4.0 + 1.2;
            if s > a0 + 0.2 && s + 1.8 < a1 - 0.2 && win(s + 0.1) > 0.29 {
                for y in [1.2f32, 3.4] {
                    let (mn, mx) = if along_z {
                        (Vec3::new(fixed.min(fixed + 0.18 * out), y - 0.08, s - 0.06), Vec3::new(fixed.max(fixed + 0.18 * out), y, s + 1.86))
                    } else {
                        (Vec3::new(s - 0.06, y - 0.08, fixed.min(fixed + 0.18 * out)), Vec3::new(s + 1.86, y, fixed.max(fixed + 0.18 * out)))
                    };
                    push_aabb(g, mn, mx, sill);
                }
            }
            a += 4.0;
        }
    }
    // gutters and downpipes along the eaves
    for x in [19.45f32, 34.55] {
        push_aabb(g, Vec3::new(x - 0.07, 5.36, 11.6), Vec3::new(x + 0.07, 5.5, 32.4), gutter);
        for z in [11.75f32, 32.25] {
            push_aabb(g, Vec3::new(x - 0.04, 0.0, z - 0.04), Vec3::new(x + 0.04, 5.4, z + 0.04), gutter);
        }
    }
    for z in [3.7f32, 12.3] {
        push_aabb(g, Vec3::new(19.8, 2.7, z - 0.06), Vec3::new(30.2, 2.82, z + 0.06), gutter);
    }
    // chimney with a cap and two pots
    push_aabb(g, Vec3::new(27.0, 6.0, 25.0), Vec3::new(28.2, 9.8, 26.2), col([0.5, 0.25, 0.18], M_BRICK));
    push_aabb(g, Vec3::new(26.9, 9.8, 24.9), Vec3::new(28.3, 9.95, 26.3), col([0.6, 0.6, 0.58], M_TRIM));
    for z in [25.3f32, 25.9] {
        push_cyl(g, Vec3::new(27.6, 9.95, z), Vec3::new(27.6, 10.35, z), 0.13, 0.11, 10, col([0.6, 0.35, 0.25], M_BRICK));
    }
    // porch: canopy, brackets, step
    push_aabb(g, Vec3::new(18.9, 2.3, 20.5), Vec3::new(20.0, 2.42, 22.5), col([0.3, 0.3, 0.32], M_ROOF));
    for z in [20.6f32, 22.4] {
        push_aabb(g, Vec3::new(19.6, 1.9, z - 0.04), Vec3::new(20.0, 2.3, z + 0.04), sill);
    }
    push_aabb(g, Vec3::new(19.2, 0.0, 20.6), Vec3::new(20.0, 0.16, 22.4), col([0.6, 0.59, 0.56], M_TRIM));
    // outdoor tap by the garage (hose reach is measured from here)
    push_aabb(g, Vec3::new(19.88, 0.45, 12.95), Vec3::new(19.98, 0.6, 13.05), col([0.7, 0.55, 0.2], M_METAL));
    // mailbox at the end of the driveway
    push_aabb(g, Vec3::new(-0.6, 0.0, 12.6), Vec3::new(-0.52, 1.05, 12.68), col([0.3, 0.22, 0.15], M_WOOD));
    push_aabb(g, Vec3::new(-0.75, 1.05, 12.5), Vec3::new(-0.35, 1.3, 12.8), col([0.15, 0.2, 0.15], M_METAL));
}

fn neighbour_house(g: &mut Vec<V>, mn: Vec3, mx: Vec3, wall: [f32; 3], roof: [f32; 3]) {
    push_aabb(g, mn, mx, col(wall, M_HOUSE));
    let o = 0.4;
    push_gable(g, Vec3::new(mn.x - o, mx.y, mn.z - o), Vec3::new(mx.x + o, mx.y + 3.0, mx.z + o), col(roof, M_ROOF));
}

fn surroundings(g: &mut Vec<V>) {
    neighbour_house(g, Vec3::new(22.0, 0.0, 72.0), Vec3::new(36.0, 5.5, 88.0), [0.9, 0.88, 0.82], [0.25, 0.25, 0.27]);
    neighbour_house(g, Vec3::new(-42.0, 0.0, 8.0), Vec3::new(-28.0, 3.2, 24.0), [0.78, 0.7, 0.6], [0.4, 0.2, 0.15]);
    neighbour_house(g, Vec3::new(150.0, 0.0, 30.0), Vec3::new(162.0, 5.0, 44.0), [0.85, 0.85, 0.86], [0.3, 0.32, 0.3]);
    // tree line on the horizon: clusters around the lot, kept out of the street corridor
    let mut k = 0i64;
    while k < 260 {
        k += 1;
        let a = rand01(5, k, 1) * std::f32::consts::TAU;
        let r = 140.0 + rand01(5, k, 2) * 260.0;
        let (x, z) = (67.0 + a.cos() * r * 1.3, 30.0 + a.sin() * r);
        if (-14.0..0.0).contains(&x) {
            continue;
        }
        let h = 8.0 + rand01(5, k, 3) * 10.0;
        let w = h * (0.35 + rand01(5, k, 4) * 0.2);
        push_cyl(g, Vec3::new(x, 0.0, z), Vec3::new(x, h * 0.45, z), w * 0.08, w * 0.06, 5, col([0.25, 0.2, 0.15], M_BARK));
        let shade = 0.7 + 0.3 * rand01(5, k, 6);
        push_blob(g, Vec3::new(x, h * 0.62, z), Vec3::new(w, h * 0.42, w), col([0.13 * shade, 0.24 * shade, 0.09 * shade], M_LEAF), k as u64, 8, 6);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn geometry_budget() {
        let (g, _, f, c) = super::build();
        println!("static verts {} leaf verts {} chunks {}", g.len(), f.len(), c.len());
        for ch in &c {
            if ch.count > 30_000 { println!("big chunk at {:?}: {} verts", ch.c, ch.count); }
        }
        assert!(f.len() < 600_000, "foliage vertex budget");
    }
}
