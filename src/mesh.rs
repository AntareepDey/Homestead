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
pub const M_SOIL: f32 = 18.0;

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
        let sn = ((c - self.crown_c) / self.crown_r).normalize_or(Vec3::Y);
        let sway = ((c - self.crown_c) / self.crown_r).length().min(1.2);
        let seed = self.r();
        card(self.fol, c, a * size * 0.5, b * size * 0.5, sn, seed, sway, self.kind);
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
    let mut g = Gen { geo, fol, seed, n: 0, crown_c, crown_r, leaf: if big { 0.62 } else { 0.42 }, kind, cards_per_tip: if big { 22 } else { 18 } };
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
    // billowing lobes around the crown surface, so it reads as a full mass with a lumpy outline (the oak's
    // crown in Models/Trees is a dense ovoid of twig clusters; ours is the broad crown of an open-grown oak)
    let lobes = if big { 16 } else { 7 };
    for _ in 0..lobes {
        let mut d = g.unit();
        d.y = d.y.abs() * 0.85 + 0.1; // more lobes toward the top than under the crown
        let lobe = crown_c + d.normalize() * crown_r * 0.72;
        let lr = crown_r.x * if big { 0.26 + 0.1 * g.r() } else { 0.32 + 0.1 * g.r() };
        for _ in 0..(if big { 13 } else { 8 }) {
            let c = lobe + g.unit() * lr * (0.25 + 0.75 * g.r());
            if g.inside(c) > 1.08 {
                continue;
            }
            for _ in 0..7 {
                let off = g.unit() * g.leaf * 0.75;
                let size = g.leaf * (0.85 + 0.3 * g.r());
                g.card(c + off, size);
            }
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
/// Static scene: opaque geometry (lot first, then `split`, then horizon scenery), foliage cards, their culling
/// chunks, and the greenhouse glazing (drawn see-through by the glass pass).
pub fn build() -> (Vec<V>, usize, Vec<FV>, Vec<Chunk>, Vec<V>) {
    let mut chunks: Vec<Chunk> = Vec::new();
    let (mut geo, mut fol, mut glass) = (Vec::new(), Vec::new(), Vec::new());
    for b in BOXES.iter() {
        let c = col(b.col, b.mat as f32);
        match b.mat {
            9 => {} // the house: proxies for the model (render.rs draws web/assets/house.bin)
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
                    // a clipped hedge: cards lie nearly flat on the top and nearly flush with each face, tilted a
                    // little, so nothing sticks up out of the line (upright top cards made a sawtooth)
                    let top = nrm.y > 0.5;
                    let (p, avec, bvec) = if top {
                        let a = Vec3::new(rnd.x, rnd.y * 0.3, rnd.z).normalize_or(Vec3::X);
                        (p - Vec3::Y * (0.03 + 0.06 * r()), a, Vec3::Y.cross(a).normalize() + Vec3::Y * rnd.y * 0.4)
                    } else {
                        let along = Vec3::X * (1.0 + rnd.x) + Vec3::Y * rnd.y;
                        (p + nrm * (0.02 + 0.08 * r()), along.normalize(), (Vec3::Y + nrm * 0.35 + Vec3::X * rnd.z * 0.6).normalize())
                    };
                    let p = Vec3::new(p.x, p.y.min(b.max.y - 0.04), p.z);
                    let cn = avec.cross(bvec).normalize();
                    let s = 0.24 + 0.1 * r();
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
            3 => {} // greenhouse walls and staging, the car's glasshouse: drawn by their own builders
            2 if b.max.y < 0.35 => raised_bed(&mut geo, b.min, b.max),
            5 => {} // car proxies: the model is drawn by render.rs (tools/carbake)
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
    greenhouse(&mut geo, &mut glass);
    shed(&mut geo);
    compost_bays(&mut geo);
    props(&mut geo);
    let split = geo.len();
    surroundings(&mut geo);
    (geo, split, fol, chunks, glass)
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


/// Oriented box between two points, `r` half-thick: frame members, rails, handles.
fn beam(g: &mut Vec<V>, a: Vec3, b: Vec3, r: f32, c: [f32; 4]) {
    let ax = (b - a) * 0.5;
    let d = ax.normalize();
    let t = if d.y.abs() < 0.9 { Vec3::Y } else { Vec3::X };
    let s1 = d.cross(t).normalize() * r;
    push_box(g, (a + b) * 0.5, [ax, s1, d.cross(s1).normalize() * r], c);
}
/// Two triangles a-b-c-d with a shared normal.
fn quad(g: &mut Vec<V>, a: Vec3, b: Vec3, c: Vec3, d: Vec3, col: [f32; 4]) {
    let n = (b - a).cross(d - a).normalize_or(Vec3::Y).to_array();
    for q in [a, b, c, a, c, d] {
        g.push(V { p: q.to_array(), n, c: col });
    }
}
/// Greenhouse geometry shared with props.rs (vents): footprint, dwarf wall, eave and ridge heights, vent bays.
pub const GH: (f32, f32, f32, f32) = (62.0, 76.0, 3.0, 13.0);
pub const GH_WALL: f32 = 0.45;
pub const GH_EAVE: f32 = 2.2;
pub const GH_RIDGE: f32 = 3.6;
pub const GH_VENTS: [f32; 3] = [64.0, 68.0, 72.0]; // west edge of each 1 m roof-vent bay, both slopes
/// Walk-in greenhouse, 14 × 10 m: brick dwarf wall, aluminium frame and glazing bars, glass (into `glass`, drawn
/// see-through), a door gap at the west end with the sliding door pushed open, a slabbed path, and slatted
/// staging along both long sides holding seed trays and pots (the benches' own plants come from the garden).
fn greenhouse(g: &mut Vec<V>, glass: &mut Vec<V>) {
    let (x0, x1, z0, z1) = GH;
    let (wall, eave, ridge) = (GH_WALL, GH_EAVE, GH_RIDGE);
    let zc = (z0 + z1) * 0.5;
    let (d0, d1) = (7.4f32, 8.6f32); // the door gap, west end
    let alu = col([0.8, 0.81, 0.82], M_METAL);
    let pane = col([0.72, 0.8, 0.8], M_GLASS);
    let brick = col([0.56, 0.3, 0.22], M_BRICK);
    let v = Vec3::new;
    let roof_y = |z: f32| eave + (ridge - eave) * (1.0 - ((z - zc).abs() / (zc - z0)).min(1.0));
    // dwarf wall, capped
    for (a, b) in [(v(x0 - 0.1, 0.0, z0 - 0.1), v(x1 + 0.1, wall, z0 + 0.1)), (v(x0 - 0.1, 0.0, z1 - 0.1), v(x1 + 0.1, wall, z1 + 0.1)), (v(x1 - 0.1, 0.0, z0), v(x1 + 0.1, wall, z1)), (v(x0 - 0.1, 0.0, z0), v(x0 + 0.1, wall, d0)), (v(x0 - 0.1, 0.0, d1), v(x0 + 0.1, wall, z1))] {
        push_aabb(g, a, b, brick);
        push_aabb(g, v(a.x - 0.02, wall, a.z - 0.02), v(b.x + 0.02, wall + 0.04, b.z + 0.02), alu);
    }
    // glazing: side walls, ends (the west around the door), gables, roof slopes (vent bays leave their top open)
    quad(glass, v(x0, wall, z0), v(x1, wall, z0), v(x1, eave, z0), v(x0, eave, z0), pane);
    quad(glass, v(x1, wall, z1), v(x0, wall, z1), v(x0, eave, z1), v(x1, eave, z1), pane);
    quad(glass, v(x1, wall, z0), v(x1, wall, z1), v(x1, eave, z1), v(x1, eave, z0), pane);
    quad(glass, v(x0, wall, z1), v(x0, wall, d1), v(x0, eave, d1), v(x0, eave, z1), pane);
    quad(glass, v(x0, wall, d0), v(x0, wall, z0), v(x0, eave, z0), v(x0, eave, d0), pane);
    quad(glass, v(x0, 2.05, d1), v(x0, 2.05, d0), v(x0, eave, d0), v(x0, eave, d1), pane);
    for x in [x0, x1] {
        tri(glass, v(x, eave, z0), v(x, eave, z1), v(x, ridge, zc), v(if x == x0 { x + 1.0 } else { x - 1.0 }, eave, zc), pane);
    }
    let slope = |x: f32, t: f32, south: bool| { let z = if south { z0 + (zc - z0) * t } else { z1 - (z1 - zc) * t }; v(x, eave + (ridge - eave) * t, z) };
    let mut x = x0;
    while x < x1 - 0.01 {
        let vent = GH_VENTS.iter().any(|&vx| (vx - x).abs() < 0.01);
        let top = if vent { 0.86 } else { 1.0 };
        for south in [true, false] {
            let (a, b, c, d) = (slope(x, 0.0, south), slope(x + 1.0, 0.0, south), slope(x + 1.0, top, south), slope(x, top, south));
            if south { quad(glass, a, b, c, d, pane) } else { quad(glass, b, a, d, c, pane) }
        }
        x += 1.0;
    }
    // the sliding door, pushed open along the inside of the end wall
    quad(glass, v(x0 + 0.06, 0.05, d0 - 1.05), v(x0 + 0.06, 0.05, d0 - 0.05), v(x0 + 0.06, 2.0, d0 - 0.05), v(x0 + 0.06, 2.0, d0 - 1.05), pane);
    for (a, b) in [(v(x0 + 0.06, 0.05, d0 - 1.05), v(x0 + 0.06, 2.0, d0 - 1.05)), (v(x0 + 0.06, 0.05, d0 - 0.05), v(x0 + 0.06, 2.0, d0 - 0.05)), (v(x0 + 0.06, 0.05, d0 - 1.05), v(x0 + 0.06, 0.05, d0 - 0.05)), (v(x0 + 0.06, 2.0, d0 - 1.05), v(x0 + 0.06, 2.0, d0 - 0.05))] {
        beam(g, a, b, 0.022, alu);
    }
    // frame: posts and rafters every metre, eave, sill, mid and ridge rails, gable posts, the door frame
    let mut x = x0;
    while x <= x1 + 0.01 {
        for (z, zr) in [(z0, z0), (z1, z1)] {
            beam(g, v(x, wall, z), v(x, eave, z), 0.028, alu);
            beam(g, v(x, eave, zr), v(x, ridge, zc), 0.028, alu);
        }
        x += 1.0;
    }
    for z in [z0, z1] {
        for y in [wall + 0.03, 1.3, eave] {
            beam(g, v(x0, y, z), v(x1, y, z), 0.025, alu);
        }
    }
    beam(g, v(x0, ridge, zc), v(x1, ridge, zc), 0.045, alu);
    for xe in [x0, x1] {
        let mut z = z0 + 1.0;
        while z < z1 - 0.01 {
            let door = xe == x0 && z > d0 - 0.01 && z < d1 + 0.01;
            if !door {
                beam(g, v(xe, wall, z), v(xe, roof_y(z), z), 0.028, alu);
            }
            z += 1.0;
        }
        for y in [wall + 0.03, 1.3, eave] {
            if xe == x0 && y < 2.0 {
                beam(g, v(xe, y, z0), v(xe, y, d0), 0.025, alu);
                beam(g, v(xe, y, d1), v(xe, y, z1), 0.025, alu);
            } else {
                beam(g, v(xe, y, z0), v(xe, y, z1), 0.025, alu);
            }
        }
        beam(g, v(xe, eave, z0), v(xe, ridge, zc), 0.028, alu);
        beam(g, v(xe, eave, z1), v(xe, ridge, zc), 0.028, alu);
    }
    for z in [d0, d1] {
        beam(g, v(x0, 0.0, z), v(x0, 2.05, z), 0.035, alu);
    }
    beam(g, v(x0, 2.05, d0), v(x0, 2.05, d1), 0.035, alu);
    // floor: a slabbed path down the middle, gravel under the staging
    let slab = col([0.6, 0.59, 0.56], M_RENDER);
    let mut x = x0 + 0.05;
    while x < x1 - 0.1 {
        push_aabb(g, v(x, 0.0, zc - 1.2), v((x + 0.6).min(x1 - 0.05), 0.03, zc - 0.01), slab);
        push_aabb(g, v(x, 0.0, zc + 0.01), v((x + 0.6).min(x1 - 0.05), 0.03, zc + 1.2), slab);
        x += 0.61;
    }
    push_aabb(g, v(x0 + 0.1, 0.0, z0 + 0.1), v(x1 - 0.1, 0.015, z1 - 0.1), col([0.52, 0.48, 0.42], M_RENDER));
    // staging: aluminium legs and frame, a slatted timber top at 0.8 m (= the bench beds' soil level)
    let slat = col([0.55, 0.42, 0.28], M_WOOD);
    let tray = col([0.05, 0.05, 0.05], M_RUBBER);
    let pot = col([0.66, 0.36, 0.22], M_TRIM);
    let soil = col([0.18, 0.13, 0.09], M_SOIL);
    let mut n = 0i64;
    let mut r = || {
        n += 1;
        rand01(777, n, 3)
    };
    for (za, zb) in [(10.8f32, 12.4f32), (3.6, 5.2)] {
        let mut x = 62.5f32;
        while x <= 75.51 {
            for z in [za + 0.05, zb - 0.05] {
                beam(g, v(x, 0.0, z), v(x, 0.76, z), 0.022, alu);
            }
            x += 1.625;
        }
        for z in [za + 0.05, zb - 0.05] {
            beam(g, v(62.5, 0.74, z), v(75.5, 0.74, z), 0.025, alu);
            beam(g, v(62.5, 0.25, z), v(75.5, 0.25, z), 0.018, alu);
        }
        let mut z = za;
        while z < zb - 0.05 {
            push_aabb(g, v(62.5, 0.765, z), v(75.5, 0.795, z + 0.17), slat);
            z += 0.2;
        }
        // seed trays and pots along the bench
        let mut x = 62.8f32;
        while x < 75.2 {
            if r() < 0.55 {
                let (tz, w) = (za + 0.15 + r() * (zb - za - 0.6), 0.36);
                push_aabb(g, v(x, 0.8, tz), v(x + w, 0.86, tz + 0.23), tray);
                quad(g, v(x + 0.015, 0.852, tz + 0.015), v(x + w - 0.015, 0.852, tz + 0.015), v(x + w - 0.015, 0.852, tz + 0.215), v(x + 0.015, 0.852, tz + 0.215), soil);
            } else {
                for k in 0..3 {
                    let c = v(x + 0.12 + 0.13 * k as f32, 0.8, za + 0.2 + r() * (zb - za - 0.4));
                    let pr = 0.055 + r() * 0.03;
                    push_cyl(g, c, c + Vec3::Y * pr * 1.6, pr * 0.75, pr, 10, pot);
                    push_disc(g, c + Vec3::Y * pr * 1.45, pr * 0.92, 1.0, soil);
                }
            }
            x += 0.5;
        }
    }
    // potting bench at the east end, under the gable: a deep shelf, a watering can, compost sack
    push_aabb(g, v(74.6, 0.88, 6.6), v(75.8, 0.92, 9.4), slat);
    for (px, pz) in [(74.65, 6.65), (75.75, 6.65), (74.65, 9.35), (75.75, 9.35)] {
        beam(g, v(px, 0.0, pz), v(px, 0.88, pz), 0.025, alu);
    }
    let can = col([0.2, 0.42, 0.3], M_PAINT);
    push_cyl(g, v(75.2, 0.92, 7.2), v(75.2, 1.16, 7.2), 0.11, 0.1, 14, can);
    beam(g, v(75.2, 1.08, 7.1), v(74.95, 1.2, 6.8), 0.012, can);
    push_aabb(g, v(74.8, 0.92, 8.4), v(75.5, 1.22, 9.1), col([0.3, 0.42, 0.28], M_RUBBER));
}

/// Tool shed, 6 × 6 m, where the mowers and tools live: shiplap walls (the wood shader's grain lines fall on the
/// board joins), a shingled gable roof with fascia boards, a ledged door and a four-pane window on the south
/// (gable) face, corner trims, a water butt, a rake and spade by the door.
fn shed(g: &mut Vec<V>) {
    let v = Vec3::new;
    let (x0, x1, z0, z1, eave, ridge) = (95.0f32, 101.0, 3.0, 9.0, 2.6, 3.5);
    let clad = col([0.4, 0.3, 0.2], M_WOOD);
    let trim = col([0.86, 0.85, 0.8], M_TRIM);
    push_aabb(g, v(x0, 0.0, z0), v(x1, eave, z1), clad);
    push_gable_end(g, v(x0 - 0.3, eave, z0 - 0.3), v(x1 + 0.3, ridge, z1 + 0.3), col([0.2, 0.2, 0.21], M_ROOF), clad);
    for (a, b) in [(v(x0, 0.0, z0), v(x0, eave, z0)), (v(x1, 0.0, z0), v(x1, eave, z0)), (v(x0, 0.0, z1), v(x0, eave, z1)), (v(x1, 0.0, z1), v(x1, eave, z1))] {
        beam(g, a, b, 0.05, trim);
    }
    // bargeboards on the gable ends (the ridge runs east–west) and fascia boards along the eaves
    let zc = (z0 + z1) * 0.5;
    for x in [x0 - 0.31, x1 + 0.31] {
        beam(g, v(x, eave - 0.04, z0 - 0.3), v(x, ridge - 0.04, zc), 0.04, trim);
        beam(g, v(x, eave - 0.04, z1 + 0.3), v(x, ridge - 0.04, zc), 0.04, trim);
    }
    for z in [z0 - 0.31, z1 + 0.31] {
        beam(g, v(x0 - 0.3, eave - 0.06, z), v(x1 + 0.3, eave - 0.06, z), 0.04, trim);
    }
    // ledged and braced door, painted sage green, in a white frame
    let door = col([0.3, 0.38, 0.32], M_WOOD);
    push_aabb(g, v(97.45, 0.0, z0 - 0.05), v(98.55, 2.0, z0), door);
    for y in [0.2f32, 1.0, 1.8] {
        push_aabb(g, v(97.5, y - 0.06, z0 - 0.08), v(98.5, y + 0.06, z0 - 0.05), door);
    }
    beam(g, v(97.55, 0.26, z0 - 0.065), v(98.45, 0.94, z0 - 0.065), 0.04, door);
    beam(g, v(97.55, 1.06, z0 - 0.065), v(98.45, 1.74, z0 - 0.065), 0.04, door);
    for (a, b) in [(v(97.4, 0.0, z0 - 0.04), v(97.4, 2.06, z0 - 0.04)), (v(98.6, 0.0, z0 - 0.04), v(98.6, 2.06, z0 - 0.04)), (v(97.4, 2.06, z0 - 0.04), v(98.6, 2.06, z0 - 0.04))] {
        beam(g, a, b, 0.05, trim);
    }
    push_aabb(g, v(98.35, 0.98, z0 - 0.1), v(98.45, 1.02, z0 - 0.08), col([0.2, 0.2, 0.2], M_METAL));
    // four-pane window
    let (wx0, wx1, wy0, wy1) = (99.3f32, 100.5, 1.1, 1.9);
    quad(g, v(wx0, wy0, z0 - 0.02), v(wx1, wy0, z0 - 0.02), v(wx1, wy1, z0 - 0.02), v(wx0, wy1, z0 - 0.02), col([0.5, 0.55, 0.56], M_GLASS));
    for (a, b) in [(v(wx0, wy0, z0 - 0.04), v(wx1, wy0, z0 - 0.04)), (v(wx0, wy1, z0 - 0.04), v(wx1, wy1, z0 - 0.04)), (v(wx0, wy0, z0 - 0.04), v(wx0, wy1, z0 - 0.04)), (v(wx1, wy0, z0 - 0.04), v(wx1, wy1, z0 - 0.04))] {
        beam(g, a, b, 0.04, trim);
    }
    beam(g, v((wx0 + wx1) * 0.5, wy0, z0 - 0.035), v((wx0 + wx1) * 0.5, wy1, z0 - 0.035), 0.018, trim);
    beam(g, v(wx0, (wy0 + wy1) * 0.5, z0 - 0.035), v(wx1, (wy0 + wy1) * 0.5, z0 - 0.035), 0.018, trim);
    push_aabb(g, v(wx0 - 0.08, wy0 - 0.06, z0 - 0.1), v(wx1 + 0.08, wy0 - 0.02, z0), trim); // sill
    // water butt off the downpipe corner, and tools leaning by the door
    let butt = col([0.13, 0.25, 0.16], M_PAINT);
    push_cyl(g, v(101.45, 0.0, 3.55), v(101.45, 0.95, 3.55), 0.3, 0.34, 18, butt);
    push_disc(g, v(101.45, 0.95, 3.55), 0.34, 1.0, butt);
    beam(g, v(101.05, 2.5, 3.05), v(101.35, 0.98, 3.4), 0.03, col([0.2, 0.2, 0.2], M_PAINT));
    let handle = col([0.55, 0.42, 0.28], M_WOOD);
    let steel = col([0.45, 0.46, 0.47], M_METAL);
    beam(g, v(96.9, 0.05, z0 - 0.35), v(96.75, 1.55, z0 - 0.04), 0.016, handle); // rake
    push_aabb(g, v(96.6, 0.02, z0 - 0.42), v(97.2, 0.08, z0 - 0.3), steel);
    beam(g, v(99.0, 0.25, z0 - 0.3), v(98.92, 1.15, z0 - 0.05), 0.018, handle); // spade
    push_aabb(g, v(98.9, 0.0, z0 - 0.36), v(99.12, 0.28, z0 - 0.3), steel);
}

/// Compost bays: three open-fronted slatted timber bins facing the garden (fresh, rotting, finished);
/// their heaps are props.rs `compost_heaps`, sized from the simulation.
fn compost_bays(g: &mut Vec<V>) {
    let v = Vec3::new;
    let (x0, x1, z0, z1, h) = (95.0f32, 99.0, 11.0, 14.0, 1.0);
    let wood = col([0.45, 0.34, 0.22], M_WOOD);
    let post = col([0.38, 0.28, 0.18], M_WOOD);
    let bay = (x1 - x0) / 3.0;
    for k in 0..4 {
        let x = x0 + bay * k as f32;
        for z in [z0, z1] {
            push_aabb(g, v(x - 0.045, 0.0, z - 0.045), v(x + 0.045, h + 0.05, z + 0.045), post);
        }
        let mut y = 0.02;
        while y < h {
            push_aabb(g, v(x - 0.012, y, z0), v(x + 0.012, y + 0.13, z1), wood); // sides and dividers
            y += 0.16;
        }
    }
    let mut y = 0.02;
    while y < h {
        push_aabb(g, v(x0, y, z1 - 0.012), v(x1, y + 0.13, z1 + 0.012), wood); // back
        y += 0.16;
    }
    for k in 0..3 {
        // a couple of removable front boards each
        let (a, b) = (x0 + bay * k as f32 + 0.05, x0 + bay * (k + 1) as f32 - 0.05);
        for y in [0.02f32, 0.18] {
            push_aabb(g, v(a, y, z0 - 0.012), v(b, y + 0.13, z0 + 0.012), wood);
        }
    }
}

/// A raised bed: two stacked 150 mm timber boards a side on 70 mm corner posts, filled with tilled soil 40 mm
/// below the rim (the board grain lines of the wood shader fall on the board joins).
fn raised_bed(g: &mut Vec<V>, mn: Vec3, mx: Vec3) {
    let wood = col([0.46, 0.33, 0.21], M_WOOD);
    let t = 0.045; // board thickness
    for y in [0.0f32, 0.15] {
        let (y0, y1) = (y + 0.003, y + 0.147);
        push_aabb(g, Vec3::new(mn.x, y0, mn.z), Vec3::new(mx.x, y1, mn.z + t), wood);
        push_aabb(g, Vec3::new(mn.x, y0, mx.z - t), Vec3::new(mx.x, y1, mx.z), wood);
        push_aabb(g, Vec3::new(mn.x, y0, mn.z + t), Vec3::new(mn.x + t, y1, mx.z - t), wood);
        push_aabb(g, Vec3::new(mx.x - t, y0, mn.z + t), Vec3::new(mx.x, y1, mx.z - t), wood);
    }
    let post = col([0.4, 0.29, 0.19], M_WOOD);
    for (x, z) in [(mn.x, mn.z), (mx.x - 0.07, mn.z), (mn.x, mx.z - 0.07), (mx.x - 0.07, mx.z - 0.07)] {
        push_aabb(g, Vec3::new(x - 0.012, 0.0, z - 0.012), Vec3::new(x + 0.082, 0.34, z + 0.082), post);
    }
    // soil: only the top face shows inside the boards
    let (a, b) = (Vec3::new(mn.x + t, 0.26, mn.z + t), Vec3::new(mx.x - t, 0.26, mx.z - t));
    let soil = col([0.2, 0.14, 0.09], M_SOIL);
    for p in [a, Vec3::new(b.x, a.y, a.z), b, a, b, Vec3::new(a.x, a.y, b.z)] {
        g.push(V { p: p.to_array(), n: [0.0, 1.0, 0.0], c: soil });
    }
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
/// Lived-in details: fences, patio set, bins, hose reel, tap, mailbox.
fn props(g: &mut Vec<V>) {
    let wood = col([0.5, 0.4, 0.28], M_WOOD);
    // post-and-rail fence along the street, open at the driveway and path
    for (za, zb) in [(0.2f32, 4.0f32), (12.0, 17.85), (19.35, 58.8)] {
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
    // patio table, chairs and parasol (patio: x 39.5..45.5, z 8..22, off the back porch steps)
    let tc = PATIO_TABLE;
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
    // outdoor tap on the front bay (hose reach is measured from here) and the hose reel below it
    push_aabb(g, Vec3::new(19.88, 0.45, 12.95), Vec3::new(19.98, 0.6, 13.05), col([0.7, 0.55, 0.2], M_METAL));
    // mailbox at the end of the driveway
    push_aabb(g, Vec3::new(-0.6, 0.0, 12.6), Vec3::new(-0.52, 1.05, 12.68), col([0.3, 0.22, 0.15], M_WOOD));
    push_aabb(g, Vec3::new(-0.75, 1.05, 12.5), Vec3::new(-0.35, 1.3, 12.8), col([0.15, 0.2, 0.15], M_METAL));
    let hr = Vec3::new(19.55, 0.0, 13.7);
    push_cyl(g, hr + Vec3::new(0.0, 0.35, -0.15), hr + Vec3::new(0.0, 0.35, 0.15), 0.28, 0.28, 18, col([0.15, 0.45, 0.2], M_PAINT));
    push_aabb(g, hr + Vec3::new(-0.05, 0.0, -0.18), hr + Vec3::new(0.05, 0.62, 0.18), col([0.3, 0.3, 0.32], M_METAL));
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
        let shade = 0.65 + 0.35 * rand01(5, k, 6);
        let warm = rand01(5, k, 7);
        let c = col([(0.11 + 0.06 * warm) * shade, (0.22 + 0.05 * warm) * shade, (0.1 - 0.03 * warm) * shade], M_LEAF);
        push_blob(g, Vec3::new(x, h * 0.6, z), Vec3::new(w, h * 0.36, w), c, k as u64, 6, 4);
        for l in 0..(2 + (rand01(5, k, 8) * 3.0) as i64) {
            let a = rand01(5, k * 7 + l, 9) * std::f32::consts::TAU;
            let lc = Vec3::new(x + a.cos() * w * 0.55, h * (0.55 + 0.25 * rand01(5, k * 7 + l, 10)), z + a.sin() * w * 0.55);
            push_blob(g, lc, Vec3::new(w * 0.55, h * 0.26, w * 0.55), c, (k * 7 + l) as u64, 6, 4);
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn geometry_budget() {
        let (g, _, f, c, _) = super::build();
        println!("static verts {} leaf verts {} chunks {}", g.len(), f.len(), c.len());
        for ch in &c {
            if ch.count > 30_000 { println!("big chunk at {:?}: {} verts", ch.c, ch.count); }
        }
        assert!(f.len() < 600_000, "foliage vertex budget");
    }
}
