//! Porsche 911 (992 Carrera S) in Guards Red with black accents, built from its published dimensions:
//! 4.519 m long, 1.852 m wide, 1.300 m tall, 2.450 m wheelbase, ~1.0 m front / ~1.07 m rear overhang,
//! 245/35 R20 front and 305/30 R21 rear tyres. The body is lofted from 170 cross-sections of 24 points per
//! half. Each section comes from nine monotone-spline profiles:
//! - sills and centreline height: the fastback falls in one curve from above the front seats to the decklid;
//! - front wing crests stand above the bonnet around the round headlamps (the 911 "frog eyes");
//! - high, wide rear haunches;
//! - a narrow glasshouse with strong tumblehome.
//! Nose and tail are rounded in plan view, and the wheel openings are cut from the sides.
//! Details (lamps, intakes, grille slats, lettering, door gaps) are sampled onto the lofted surface.
//! Nose points +x.
use crate::mesh::{col, disc_facing, push_box, push_cyl, V, M_GLASS, M_LAMP, M_METAL, M_PAINT, M_RUBBER};
use glam::{Vec2, Vec3};

const L: f32 = 4.52;
const RA: f32 = 1.07; // rear axle, from the tail
const FA: f32 = 3.52; // front axle
const RR: f32 = 0.358; // 305/30 R21
const FR: f32 = 0.337; // 245/35 R20
const NP: usize = 31; // points per half section
const NS: usize = 170; // stations

/// Monotone cubic (Fritsch–Carlson) through (x, y) knots: smooth, no overshoot.
fn spline(k: &[(f32, f32)], x: f32) -> f32 {
    let n = k.len();
    if x <= k[0].0 {
        return k[0].1;
    }
    if x >= k[n - 1].0 {
        return k[n - 1].1;
    }
    let i = k.windows(2).position(|w| x < w[1].0).unwrap();
    let d = |j: usize| (k[j + 1].1 - k[j].1) / (k[j + 1].0 - k[j].0);
    let m = |j: usize| -> f32 {
        if j == 0 {
            return d(0);
        }
        if j == n - 1 {
            return d(n - 2);
        }
        let (a, b) = (d(j - 1), d(j));
        if a * b <= 0.0 { 0.0 } else { 2.0 * a * b / (a + b) } // harmonic mean keeps it monotone
    };
    let h = k[i + 1].0 - k[i].0;
    let t = (x - k[i].0) / h;
    let (t2, t3) = (t * t, t * t * t);
    (2.0 * t3 - 3.0 * t2 + 1.0) * k[i].1 + (t3 - 2.0 * t2 + t) * h * m(i) + (-2.0 * t3 + 3.0 * t2) * k[i + 1].1 + (t3 - t2) * h * m(i + 1)
}

// side elevation and plan profiles, metres from the tail
const BOTTOM: &[(f32, f32)] = &[(0.0, 0.27), (0.12, 0.21), (0.35, 0.18), (RA, 0.155), (2.3, 0.135), (FA, 0.14), (4.15, 0.15), (4.4, 0.18), (L, 0.23)];
const CENTRE: &[(f32, f32)] = &[
    (0.0, 0.975), (0.12, 0.995), (0.4, 1.01), (0.75, 1.045), (1.0, 1.095), (1.3, 1.17), (1.6, 1.243), (1.9, 1.287), (2.15, 1.3), (2.4, 1.293), (2.62, 1.265),
    (2.78, 1.2), (2.95, 1.07), (3.12, 0.935), (3.24, 0.885), (3.5, 0.82), (3.8, 0.76), (4.1, 0.705), (4.3, 0.655), (4.45, 0.6), (L, 0.56),
];
const SHOULDER_Y: &[(f32, f32)] = &[
    (0.0, 0.9), (0.25, 0.93), (0.6, 0.952), (RA, 0.958), (1.5, 0.94), (2.0, 0.908), (2.6, 0.892), (3.1, 0.882), (3.3, 0.866), (FA, 0.848), (3.8, 0.823), (4.05, 0.795), (4.25, 0.755), (4.4, 0.7), (L, 0.62),
];
const SHOULDER_W: &[(f32, f32)] = &[(0.0, 0.76), (0.3, 0.835), (0.7, 0.858), (RA, 0.862), (1.5, 0.84), (1.9, 0.8), (2.3, 0.79), (3.0, 0.786), (FA, 0.76), (4.0, 0.72), (4.3, 0.668), (L, 0.6)];
const HIP_W: &[(f32, f32)] = &[(0.0, 0.84), (0.3, 0.905), (0.7, 0.924), (RA, 0.926), (1.5, 0.914), (2.0, 0.893), (2.5, 0.887), (3.0, 0.894), (FA, 0.906), (3.9, 0.9), (4.2, 0.877), (4.4, 0.83), (L, 0.76)];
const HIP_Y: &[(f32, f32)] = &[(0.0, 0.66), (0.6, 0.72), (RA, 0.752), (1.6, 0.68), (2.2, 0.53), (2.8, 0.56), (FA, 0.705), (4.2, 0.64), (L, 0.5)];
const RAIL_W: &[(f32, f32)] = &[(0.0, 0.5), (0.6, 0.5), (1.0, 0.51), (1.35, 0.555), (1.7, 0.6), (2.1, 0.623), (2.5, 0.62), (2.75, 0.6), (3.0, 0.56), (3.3, 0.5), (3.8, 0.49), (4.3, 0.45), (L, 0.4)];
const CROWN: &[(f32, f32)] = &[(0.0, 0.02), (0.9, 0.025), (1.4, 0.045), (1.8, 0.055), (2.6, 0.055), (2.9, 0.04), (3.2, 0.012), (L, 0.008)];
const CABIN: &[(f32, f32)] = &[(0.0, 0.0), (0.95, 0.0), (1.35, 0.75), (1.6, 1.0), (2.7, 1.0), (3.0, 0.7), (3.15, 0.0), (L, 0.0)];

fn bez(p: [Vec2; 4], u: f32) -> Vec2 {
    let v = 1.0 - u;
    p[0] * v * v * v + p[1] * 3.0 * v * v * u + p[2] * 3.0 * v * u * u + p[3] * u * u * u
}

/// Half cross-section at `x` (metres from the tail): (z outward, y up) from the bottom centre round to the
/// top centre, and the part each point belongs to: 0 underside, 1 lower side, 2 shoulder, 3 glasshouse side, 4 crown.
fn section(x: f32) -> [(Vec2, u8); NP] {
    let (b, yc, ys, ws, wm, hh, wg, dr, cab) = (
        spline(BOTTOM, x), spline(CENTRE, x), spline(SHOULDER_Y, x), spline(SHOULDER_W, x), spline(HIP_W, x),
        spline(HIP_Y, x), spline(RAIL_W, x), spline(CROWN, x), spline(CABIN, x),
    );
    let mut out = [(Vec2::ZERO, 0u8); NP];
    let mut n = 0;
    let mut put = |p: Vec2, k: u8| {
        out[n] = (p, k);
        n += 1;
    };
    for f in [0.0, 0.34, 0.67, 1.0] {
        put(Vec2::new((wm - 0.14) * f, b), 0);
    }
    put(Vec2::new(wm - 0.05, b + 0.035), 1);
    put(Vec2::new(wm - 0.015, b + 0.1), 1);
    for f in [0.36f32, 0.7] {
        put(Vec2::new(wm - 0.015 * (1.0 - f) * (1.0 - f), b + 0.1 + (hh - b - 0.1) * f), 1);
    }
    let hip = Vec2::new(wm, hh);
    put(hip, 1);
    let s = Vec2::new(ws, ys);
    let tumble = [hip, Vec2::new(wm, hh + (ys - hh) * 0.55), Vec2::new(ws + (wm - ws) * 0.55, ys - 0.012), s];
    for u in [0.2, 0.4, 0.6, 0.8, 1.0] {
        put(bez(tumble, u), 2);
    }
    let g = Vec2::new(wg, yc - dr);
    let k = s.distance(g) * 0.4;
    let ds = Vec2::new(-1.0, 0.0).lerp(Vec2::new(-0.33, 1.0).normalize(), cab).normalize();
    let dg = Vec2::new(1.0, -2.0 * dr / wg).normalize().lerp(Vec2::new(0.3, -1.0).normalize(), cab).normalize();
    let side = [s, s + ds * k, g + dg * k, g];
    for u in [0.111, 0.222, 0.333, 0.444, 0.556, 0.667, 0.778, 0.889, 1.0] {
        put(bez(side, u), 3);
    }
    for f in [0.125f32, 0.25, 0.375, 0.5, 0.625, 0.75, 0.875, 1.0] {
        let z = wg * (1.0 - f);
        put(Vec2::new(z, yc - dr * (z / wg) * (z / wg)), 4);
    }
    // wheel openings: the lower side steps up round each tyre
    for (xa, r) in [(RA, RR), (FA, FR)] {
        let (dx, ar) = ((x - xa).abs(), r + 0.04);
        if dx < ar {
            let ay = (r + (ar * ar - dx * dx).sqrt()).min(hh - 0.015);
            for p in out.iter_mut().take(8) {
                p.0.y = p.0.y.max(ay);
            }
        }
    }
    // nose and tail: each point is held inside the plan outline (a gently bowed face with big rounded corners)
    // and the elevation outline (the chin tucks under, the top edge rolls into the bonnet / decklid)
    let (d, e) = if x > L * 0.5 { (L - x, &NOSE) } else { (x, &TAIL) };
    if d < 0.6 {
        for p in out.iter_mut() {
            p.0 = e.clamp(d, p.0);
        }
    }
    out
}

/// Plan + elevation outline of one end of the car.
struct End {
    bow: f32,   // how far the centre of the face stands ahead of its corners
    rc: f32,    // plan-view corner radius
    w: f32,     // half-width the bow is measured over
    lo: (f32, f32), // below y = lo.0 the face tucks under by lo.1·(lo.0 − y)²
    hi: (f32, f32), // above y = hi.0 the face rolls back by hi.1·(y − hi.0)²
}
const NOSE: End = End { bow: 0.15, rc: 0.4, w: 0.9, lo: (0.4, 2.4), hi: (0.5, 4.0) };
const TAIL: End = End { bow: 0.12, rc: 0.5, w: 0.93, lo: (0.44, 1.3), hi: (0.9, 7.0) };
impl End {
    fn setback(&self, z: f32) -> f32 {
        let z0 = self.w - self.rc;
        let corner = if z <= z0 { 0.0 } else if z < self.w { self.rc - (self.rc * self.rc - (z - z0) * (z - z0)).max(0.0).sqrt() } else { self.rc + (z - self.w) * 10.0 };
        self.bow * (z / self.w) * (z / self.w) + corner
    }
    fn under(&self, y: f32) -> f32 {
        if y < self.lo.0 { self.lo.1 * (self.lo.0 - y).powi(2) } else if y > self.hi.0 { self.hi.1 * (y - self.hi.0).powi(2) } else { 0.0 }
    }
    /// Move (z, y) inside the outline at distance `d` from the extreme end.
    fn clamp(&self, d: f32, p: Vec2) -> Vec2 {
        let y = p.y.clamp(self.lo.0 - (d / self.lo.1).sqrt(), self.hi.0 + (d / self.hi.1).sqrt());
        let avail = (d - self.under(y)).max(0.0);
        if self.setback(p.x) <= avail {
            return Vec2::new(p.x, y);
        }
        let (mut a, mut b) = (0.0f32, p.x);
        for _ in 0..22 {
            let m = (a + b) * 0.5;
            if self.setback(m) <= avail { a = m } else { b = m }
        }
        Vec2::new(a, y)
    }
}

/// Side window (daylight opening) at station `x`: the y range of glass, if any. The classic 911 outline:
/// raked A-pillar, the top edge following the roof, the rear quarter window tapering to a point.
fn dlo(x: f32) -> Option<(f32, f32)> {
    let (ys, yg) = (spline(SHOULDER_Y, x), spline(CENTRE, x) - spline(CROWN, x));
    let lo = ys + (0.02f32).max((1.75 - x) * 0.09);
    let mut hi = yg - 0.035;
    if x > 3.075 - 0.4 {
        let f = (3.075 - x) / 0.4;
        if f <= 0.0 {
            return None;
        }
        hi = hi.min(ys + f * (yg - ys));
    }
    (x > 1.3 && hi > lo + 0.005).then_some((lo, hi))
}

/// Body half-width at height `y` (outermost crossing of the section outline), if the section reaches `y`.
fn half_width(x: f32, y: f32) -> Option<f32> {
    let s = section(x);
    let mut best: Option<f32> = None;
    for w in s.windows(2) {
        let (a, b) = (w[0].0, w[1].0);
        if (a.y - y) * (b.y - y) <= 0.0 {
            let z = if (a.y - b.y).abs() < 1e-4 { a.x.max(b.x) } else { a.x + (b.x - a.x) * (y - a.y) / (b.y - a.y) };
            best = Some(best.map_or(z, |v: f32| v.max(z)));
        }
    }
    best
}
/// Highest body point above lateral offset `z` at station `x`.
fn top_y(x: f32, z: f32) -> f32 {
    let s = section(x);
    let mut best = 0.0f32;
    for w in s.windows(2) {
        let (a, b) = (w[0].0, w[1].0);
        if (a.x - z) * (b.x - z) <= 0.0 {
            let y = if (a.x - b.x).abs() < 1e-4 { a.y.max(b.y) } else { a.y + (b.y - a.y) * (z - a.x) / (b.x - a.x) };
            best = best.max(y);
        }
    }
    best
}
/// Where the tail (or nose) surface is at (y, z): bisection on the station that just reaches |z|.
fn end_x(y: f32, z: f32, nose: bool) -> Option<f32> {
    let inside = |x: f32| half_width(x, y).is_some_and(|w| w >= z.abs());
    let (mut out, mut inn) = if nose { (L, L - 0.55) } else { (0.0, 0.55) }; // stop short of the wheel openings
    if !inside(inn) {
        return None;
    }
    for _ in 0..24 {
        let m = (out + inn) * 0.5;
        if inside(m) { inn = m } else { out = m }
    }
    Some((out + inn) * 0.5)
}

/// 5×7 pixel letters for the PORSCHE wordmark.
fn glyph(c: char) -> [u8; 7] {
    match c {
        'P' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000],
        'O' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        'R' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001],
        'S' => [0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110],
        'C' => [0b01111, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b01111],
        'H' => [0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        'E' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111],
        '9' => [0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00010, 0b01100],
        '1' => [0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
        _ => [0; 7],
    }
}
/// Lit pixels of a word as (column, row from the top), `gap` blank columns between letters.
fn word(s: &str, gap: usize) -> (Vec<(usize, usize)>, usize) {
    let mut px = vec![];
    for (li, ch) in s.chars().enumerate() {
        for (r, bits) in glyph(ch).iter().enumerate() {
            for c in 0..5 {
                if bits >> (4 - c) & 1 == 1 {
                    px.push((li * (5 + gap) + c, r));
                }
            }
        }
    }
    (px, s.len() * (5 + gap) - gap)
}

fn tri(g: &mut Vec<V>, p: [Vec3; 3], n: [Vec3; 3], c: [f32; 4]) {
    for k in 0..3 {
        g.push(V { p: p[k].to_array(), n: n[k].to_array(), c });
    }
}
/// A patch conformed to the nose or tail surface over (y0..y1) × (z0..z1), standing `lift` proud of it.
#[allow(clippy::too_many_arguments)]
fn end_patch(g: &mut Vec<V>, x0: f32, zc: f32, nose: bool, y: (f32, f32), z: (f32, f32), lift: f32, c: [f32; 4]) {
    const N: usize = 8;
    let sgn = if nose { 1.0 } else { -1.0 };
    let pt = |iy: usize, iz: usize| -> Option<Vec3> {
        let (yy, zz) = (y.0 + (y.1 - y.0) * iy as f32 / N as f32, z.0 + (z.1 - z.0) * iz as f32 / N as f32);
        end_x(yy, zz, nose).map(|x| Vec3::new(x0 + x, yy, zc + zz))
    };
    let grid: Vec<Vec<Option<Vec3>>> = (0..=N).map(|iy| (0..=N).map(|iz| pt(iy, iz)).collect()).collect();
    let nrm = |iy: usize, iz: usize| -> Vec3 {
        let p = |a: usize, b: usize| grid[a.min(N)][b.min(N)].or(grid[iy][iz]).unwrap();
        let (dy, dz) = (p(iy + 1, iz) - p(iy.saturating_sub(1), iz), p(iy, iz + 1) - p(iy, iz.saturating_sub(1)));
        let n = dz.cross(dy).normalize_or(Vec3::X * sgn);
        if n.x * sgn < 0.0 { -n } else { n }
    };
    for iy in 0..N {
        for iz in 0..N {
            let q = [(iy, iz), (iy + 1, iz), (iy + 1, iz + 1), (iy, iz + 1)];
            if q.iter().any(|&(a, b)| grid[a][b].is_none()) {
                continue;
            }
            let v = q.map(|(a, b)| {
                let n = nrm(a, b);
                (grid[a][b].unwrap() + n * lift, n)
            });
            tri(g, [v[0].0, v[1].0, v[2].0], [v[0].1, v[1].1, v[2].1], c);
            tri(g, [v[0].0, v[2].0, v[3].0], [v[0].1, v[2].1, v[3].1], c);
        }
    }
}
fn ellipsoid(g: &mut Vec<V>, c: Vec3, r: Vec3, cc: [f32; 4]) {
    let (nu, nv) = (16, 10);
    let at = |i: usize, j: usize| {
        let (u, v) = (i as f32 / nu as f32 * std::f32::consts::TAU, j as f32 / nv as f32 * std::f32::consts::PI);
        let d = Vec3::new(v.sin() * u.cos(), v.cos(), v.sin() * u.sin());
        (c + d * r, (d / r).normalize())
    };
    for i in 0..nu {
        for j in 0..nv {
            let q = [at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)];
            tri(g, [q[0].0, q[1].0, q[2].0], [q[0].1, q[1].1, q[2].1], cc);
            tri(g, [q[0].0, q[2].0, q[3].0], [q[0].1, q[2].1, q[3].1], cc);
        }
    }
}

/// Lathed tyre (sidewall bulge, tread shoulders) on a satin-black ten-spoke rim, with a drilled disc and a red caliper.
fn wheel(g: &mut Vec<V>, c: Vec3, side: f32, r: f32, w: f32) {
    let (sr, sw) = (r / 0.331, w / 0.226);
    let prof: [(f32, f32); 12] =
        [(0.215, -0.1), (0.252, -0.114), (0.3, -0.11), (0.322, -0.096), (0.33, -0.075), (0.331, -0.03), (0.331, 0.03), (0.33, 0.075), (0.322, 0.096), (0.3, 0.11), (0.252, 0.114), (0.215, 0.1)]
            .map(|(a, b)| (a * sr, b * sw));
    let tyre = col([0.03, 0.03, 0.032], M_RUBBER);
    let seg = 40;
    let tau = std::f32::consts::TAU;
    let at = |a: f32, r: f32, z: f32| c + Vec3::new(a.cos() * r, a.sin() * r, z * side);
    for i in 0..seg {
        let (a0, a1) = (i as f32 / seg as f32 * tau, (i + 1) as f32 / seg as f32 * tau);
        for k in 0..prof.len() - 1 {
            let (p, q) = (prof[k], prof[k + 1]);
            let e = Vec2::new(q.0 - p.0, q.1 - p.1).normalize();
            let pn = Vec2::new(e.y, -e.x);
            let nn = |a: f32| Vec3::new(a.cos() * pn.x, a.sin() * pn.x, pn.y * side).normalize_or_zero();
            tri(g, [at(a0, p.0, p.1), at(a1, p.0, p.1), at(a1, q.0, q.1)], [nn(a0), nn(a1), nn(a1)], tyre);
            tri(g, [at(a0, p.0, p.1), at(a1, q.0, q.1), at(a0, q.0, q.1)], [nn(a0), nn(a1), nn(a0)], tyre);
        }
    }
    let face = |g: &mut Vec<V>, r0: f32, r1: f32, z: f32, a0: f32, a1: f32, cc: [f32; 4]| {
        let n = Vec3::Z * side;
        tri(g, [at(a0, r0, z), at(a1, r0, z), at(a1, r1, z)], [n; 3], cc);
        tri(g, [at(a0, r0, z), at(a1, r1, z), at(a0, r1, z)], [n; 3], cc);
    };
    let rim = col([0.025, 0.025, 0.028], M_METAL);
    let lip = col([0.06, 0.06, 0.065], M_METAL);
    let disc = col([0.42, 0.42, 0.44], M_METAL);
    for i in 0..seg {
        let (a0, a1) = (i as f32 / seg as f32 * tau, (i + 1) as f32 / seg as f32 * tau);
        face(g, 0.0, 0.215 * sr, 0.03 * sw, a0, a1, col([0.02, 0.02, 0.02], M_RUBBER)); // inner barrel
        face(g, 0.06 * sr, 0.16 * sr, 0.05 * sw, a0, a1, disc); // brake disc
        face(g, 0.19 * sr, 0.215 * sr, 0.1 * sw, a0, a1, lip);
        face(g, 0.0, 0.06 * sr, 0.104 * sw, a0, a1, rim); // centre
    }
    // ten spokes in five pairs, tapering toward the lip
    for k in 0..10 {
        let a = k as f32 / 10.0 * tau + 0.1;
        let n = Vec3::Z * side;
        let p = [at(a - 0.11, 0.055 * sr, 0.1 * sw), at(a + 0.11, 0.055 * sr, 0.1 * sw), at(a + 0.05, 0.195 * sr, 0.097 * sw), at(a - 0.05, 0.195 * sr, 0.097 * sw)];
        tri(g, [p[0], p[1], p[2]], [n; 3], rim);
        tri(g, [p[0], p[2], p[3]], [n; 3], rim);
    }
    // red caliper over the top-rear of the disc, centre crest
    face(g, 0.11 * sr, 0.175 * sr, 0.075 * sw, 1.25, 2.05, col([0.72, 0.03, 0.02], M_PAINT));
    disc_facing(g, c + Vec3::Z * side * 0.106 * sw, Vec3::Z * side, 0.022 * sr, 1.0, col([0.8, 0.62, 0.2], M_METAL));
}

/// The whole car inside the box x0..x1, z0..z1 (nose toward +x), body in `paint`.
pub fn build(g: &mut Vec<V>, x0: f32, x1: f32, z0: f32, z1: f32, paint: [f32; 3]) {
    let _ = x1;
    let zc = (z0 + z1) * 0.5;
    let red = col(paint, M_PAINT);
    let black = col([0.012, 0.012, 0.014], M_PAINT); // gloss black roof, mirror caps, decals
    let satin = col([0.02, 0.02, 0.022], M_RUBBER); // trim, skirts, diffuser, wheel wells
    let glass = col([0.04, 0.05, 0.055], M_GLASS);
    let trim = col([0.72, 0.73, 0.75], M_METAL); // brushed aluminium window surround
    let lamp_red = col([0.7, 0.02, 0.02], M_LAMP);
    let lamp_white = col([0.92, 0.94, 1.0], M_LAMP);

    // ---- lofted body ----
    let xs: Vec<f32> = (0..NS).map(|i| L * (0.5 - 0.5 * (std::f32::consts::PI * i as f32 / (NS - 1) as f32).cos())).collect();
    let secs: Vec<[(Vec2, u8); NP]> = xs.iter().map(|&x| section(x)).collect();
    let ring = 2 * NP - 2; // right half bottom→top, then the left half back down
    let rk = |j: usize| if j < NP { (j, 1.0f32) } else { (2 * NP - 2 - j, -1.0) };
    let pos = |i: usize, j: usize| {
        let (k, s) = rk(j % ring);
        let p = secs[i][k].0;
        Vec3::new(x0 + xs[i], p.y, zc + s * p.x)
    };
    let kind = |i: usize, j: usize| secs[i][rk(j % ring).0].1;
    let normal = |i: usize, j: usize, under: bool| {
        // underside and body are separate smoothing groups (crisp sill edge)
        let same = |jj: usize| (kind(i, jj) == 0) == under;
        let (jp, jn) = (if same(j + ring - 1) { j + ring - 1 } else { j }, if same(j + 1) { j + 1 } else { j });
        let di = pos((i + 1).min(NS - 1), j) - pos(i.saturating_sub(1), j);
        let dj = pos(i, jn) - pos(i, jp);
        let p = pos(i, j);
        let mut n = di.cross(dj).normalize_or(Vec3::new(if i < NS / 2 { -1.0 } else { 1.0 }, 0.0, 0.0));
        if n.dot(p - Vec3::new(p.x, 0.62, zc)) < 0.0 && !(under && n.y < 0.0) {
            n = -n;
        }
        n
    };
    // what a body quad is made of, from its centre (x from the tail, y, |z|), its part and its normal
    let material = |x: f32, y: f32, az: f32, k: u8, n: Vec3| -> [f32; 4] {
        let (wg, b) = (spline(RAIL_W, x), spline(BOTTOM, x));
        if k == 0 {
            return satin;
        }
        if k == 1 && y < b + 0.105 && n.y.abs() < 0.9 && x > RA + 0.4 && x < FA - 0.38 {
            return satin; // side skirts
        }
        if n.x > 0.5 && y < 0.215 {
            return satin; // front splitter
        }
        if k == 4 {
            if x > 2.68 && x < 3.11 && az < wg - 0.035 {
                return glass; // windscreen
            }
            if x > 1.03 && x < 1.57 && az < wg - 0.05 {
                return glass; // rear window
            }
            if (x > 2.64 && x < 3.15 && az < wg + 0.01) || (x > 0.99 && x < 1.61 && az < wg - 0.01) {
                return trim; // glass surrounds
            }
            if x >= 1.57 && x <= 2.68 && az < wg - 0.06 {
                return black; // contrast roof panel between body-colour rails
            }
            if x > 0.16 && x < 0.62 && az < 0.42 {
                return satin; // engine-lid grille (slats added below)
            }
        }
        if k == 3 || k == 2 {
            if dlo(x).is_some_and(|(lo, hi)| y > lo && y < hi) {
                return glass;
            }
        }
        red
    };
    for i in 0..NS - 1 {
        for j in 0..ring {
            let q = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)];
            let k = kind(i, j + 1).max(kind(i, j)).min(kind(i, j + 1).max(kind(i + 1, j + 1)));
            let under = kind(i, j) == 0 && kind(i, j + 1) == 0;
            let p = q.map(|(a, b)| pos(a, b));
            let cen = (p[0] + p[1] + p[2] + p[3]) * 0.25;
            if (p[0] - p[1]).length_squared() + (p[1] - p[2]).length_squared() < 1e-10 {
                continue;
            }
            let fn_ = (p[2] - p[0]).cross(p[3] - p[1]).normalize_or_zero();
            let fn_ = if fn_.dot(cen - Vec3::new(cen.x, 0.62, zc)) < 0.0 { -fn_ } else { fn_ };
            let m = material(cen.x - x0, cen.y, (cen.z - zc).abs(), if under { 0 } else { k.max(1) }, fn_);
            let n = q.map(|(a, b)| normal(a, b, under));
            tri(g, [p[0], p[1], p[2]], [n[0], n[1], n[2]], m);
            tri(g, [p[0], p[2], p[3]], [n[0], n[2], n[3]], m);
        }
    }

    // ---- rear: full-width light bar, black PORSCHE lettering, diffuser, tailpipes ----
    // smoked light bar across the tail with the lit red line along its top and the silver wordmark inside it
    end_patch(g, x0, zc, false, (0.872, 0.942), (-0.77, 0.77), 0.004, col([0.09, 0.006, 0.006], M_LAMP));
    end_patch(g, x0, zc, false, (0.925, 0.937), (-0.76, 0.76), 0.007, col([1.0, 0.1, 0.06], M_LAMP));
    end_patch(g, x0, zc, false, (0.21, 0.37), (-0.74, 0.74), 0.004, satin); // diffuser
    let (px, cols) = word("PORSCHE", 4);
    let ps = 0.0058;
    for (c, r) in &px {
        let z = (*c as f32 - cols as f32 * 0.5 + 0.5) * ps;
        let y = 0.917 - *r as f32 * ps;
        if let Some(x) = end_x(y, z, false) {
            push_box(g, Vec3::new(x0 + x - 0.007, y, zc + z), [Vec3::X * 0.002, Vec3::Y * ps * 0.48, Vec3::Z * ps * 0.48], col([0.8, 0.8, 0.82], M_METAL));
        }
    }
    // number plate
    end_patch(g, x0, zc, false, (0.47, 0.58), (-0.26, 0.26), 0.006, col([0.92, 0.92, 0.9], M_PAINT));
    let (px, cols) = word("HS 911", 2);
    let ps = 0.011;
    for (c, r) in &px {
        let z = (*c as f32 - cols as f32 * 0.5 + 0.5) * ps;
        let y = 0.563 - *r as f32 * ps;
        if let Some(x) = end_x(y, z, false) {
            push_box(g, Vec3::new(x0 + x - 0.009, y, zc + z), [Vec3::X * 0.002, Vec3::Y * ps * 0.45, Vec3::Z * ps * 0.45], col([0.02, 0.02, 0.02], M_RUBBER));
        }
    }
    for s in [-1.0f32, 1.0] {
        let z = s * 0.13;
        if let Some(x) = end_x(0.27, z, false).map(|x| x + 0.004) {
            push_cyl(g, Vec3::new(x0 + x + 0.1, 0.27, zc + z), Vec3::new(x0 + x - 0.03, 0.27, zc + z), 0.05, 0.052, 16, col([0.62, 0.62, 0.65], M_METAL));
            disc_facing(g, Vec3::new(x0 + x - 0.031, 0.27, zc + z), Vec3::NEG_X, 0.042, 1.0, col([0.01, 0.01, 0.01], M_RUBBER));
        }
    }
    // engine-lid grille: slender longitudinal slats over the black louvre field, the third brake light at the front
    for k in 0..21 {
        let z = -0.39 + k as f32 * 0.039;
        for s in 0..6 {
            let (xa, xb) = (0.18 + s as f32 * 0.068, 0.18 + (s + 1) as f32 * 0.068);
            let (ya, yb) = (top_y(xa, z.abs()) + 0.006, top_y(xb, z.abs()) + 0.006);
            let (pa, pb) = (Vec3::new(x0 + xa, ya, zc + z), Vec3::new(x0 + xb, yb, zc + z));
            push_box(g, (pa + pb) * 0.5, [(pb - pa) * 0.5, Vec3::Y * 0.006, Vec3::Z * 0.007], col([0.2, 0.2, 0.21], M_RUBBER));
        }
    }
    {
        let x = 0.6;
        let y = top_y(x, 0.0) + 0.008;
        push_box(g, Vec3::new(x0 + x, y, zc), [Vec3::X * 0.012, Vec3::Y * 0.006, Vec3::Z * 0.3], lamp_red);
    }

    // ---- front: round headlamps with four-point daytime lights, intakes, LED strips, crest ----
    for s in [-1.0f32, 1.0] {
        let (y, z) = (0.66, 0.6);
        let Some(xs) = end_x(y, z, true) else { continue };
        let (xy, xz) = (end_x(y + 0.02, z, true).unwrap_or(xs), end_x(y, z + 0.02, true).unwrap_or(xs));
        let sn = Vec3::new(1.0, (xs - xy) / 0.02, s * (xs - xz) / 0.02).normalize(); // nose surface normal
        let n = (sn + Vec3::new(0.6, 0.0, 0.0)).normalize();
        let c = Vec3::new(x0 + xs, y, zc + s * z);
        disc_facing(g, c + sn * 0.012, n, 0.135, 0.86, red); // lamp pod blends into the wing
        disc_facing(g, c + sn * 0.02, n, 0.12, 0.86, col([0.12, 0.12, 0.13], M_METAL)); // bezel
        disc_facing(g, c + sn * 0.024, n, 0.108, 0.86, col([0.72, 0.74, 0.78], M_LAMP)); // clear lens over the reflector
        disc_facing(g, c + sn * 0.028, n, 0.042, 1.0, col([0.2, 0.2, 0.22], M_METAL)); // projector
        disc_facing(g, c + sn * 0.03, n, 0.03, 1.0, lamp_white);
        let (a, b) = (n.cross(Vec3::Y).normalize(), n.cross(n.cross(Vec3::Y)).normalize());
        for k in 0..4 {
            let ang = k as f32 * std::f32::consts::FRAC_PI_2 + std::f32::consts::FRAC_PI_4;
            disc_facing(g, c + sn * 0.03 + (a * ang.cos() * 0.86 + b * ang.sin()) * 0.075, n, 0.016, 1.0, lamp_white);
        }
        end_patch(g, x0, zc, true, (0.2, 0.37), (s * 0.46, s * 0.73), 0.004, satin); // side intakes
        end_patch(g, x0, zc, true, (0.4, 0.415), (s * 0.48, s * 0.7), 0.006, lamp_white); // LED strips
    }
    end_patch(g, x0, zc, true, (0.21, 0.35), (-0.33, 0.33), 0.004, satin); // central intake
    if let Some(x) = end_x(0.6, 0.0, true) {
        disc_facing(g, Vec3::new(x0 + x - 0.08, top_y(x - 0.08, 0.0) + 0.004, zc), Vec3::new(0.35, 1.0, 0.0).normalize(), 0.026, 1.25, col([0.8, 0.62, 0.2], M_METAL));
    }

    // ---- sides: door gaps, flush handles, door mirrors, black PORSCHE decals ----
    let side_pt = |x: f32, y: f32, s: f32, lift: f32| half_width(x, y).map(|w| Vec3::new(x0 + x, y, zc + s * (w + lift)));
    for s in [-1.0f32, 1.0] {
        for (xb, rake) in [(3.06f32, 0.05f32), (1.78, -0.06)] {
            let ys = spline(SHOULDER_Y, xb);
            let mut y = spline(BOTTOM, xb) + 0.11;
            while y < ys - 0.01 {
                let x = xb + rake * (y - 0.5);
                if let (Some(a), Some(b)) = (side_pt(x, y, s, 0.001), side_pt(x + rake * 0.04, y + 0.04, s, 0.001)) {
                    push_box(g, (a + b) * 0.5, [(b - a) * 0.5, Vec3::X * 0.0025, Vec3::Z * 0.002], satin);
                }
                y += 0.04;
            }
        }
        if let Some(h) = side_pt(2.48, 0.84, s, 0.002) {
            push_box(g, h, [Vec3::X * 0.075, Vec3::Y * 0.012, Vec3::Z * 0.003], black);
        }
        // mirror: teardrop housing (black cap) on a short arm from the door
        let base = side_pt(3.0, 0.93, s, -0.005).unwrap_or(Vec3::new(x0 + 3.0, 0.93, zc + s * 0.79));
        let head = base + Vec3::new(-0.03, 0.06, s * 0.15);
        push_box(g, (base + head) * 0.5 - Vec3::Y * 0.02, [(head - base) * 0.5, Vec3::Y * 0.012, Vec3::X.cross(head - base).normalize() * 0.012], satin);
        ellipsoid(g, head, Vec3::new(0.105, 0.052, 0.07), black);
        disc_facing(g, head - Vec3::X * 0.075, Vec3::NEG_X, 0.045, 1.8, col([0.5, 0.55, 0.6], M_GLASS));
        // lower-door decal, reading front to back on each side as seen from that side
        let (px, cols) = word("PORSCHE", 2);
        let ps = 0.024;
        let x_mid = (RA + FA) * 0.5;
        for (c, r) in &px {
            let off = (*c as f32 - cols as f32 * 0.5 + 0.5) * ps;
            let x = x_mid + off * s;
            let y = 0.445 - *r as f32 * ps;
            if let Some(p) = side_pt(x, y, s, 0.002) {
                push_box(g, p, [Vec3::X * ps * 0.47, Vec3::Y * ps * 0.47, Vec3::Z * 0.0025], black);
            }
        }
    }

    // ---- brushed-aluminium window surrounds, laid on the surface so the 911 window outline reads crisply ----
    let strip = |g: &mut Vec<V>, pts: &[Vec3], up: Vec3, w: f32| {
        for p in pts.windows(2) {
            let d = p[1] - p[0];
            if d.length_squared() < 1e-8 {
                continue;
            }
            let o = d.cross(up).normalize_or_zero() * w;
            let n = up;
            tri(g, [p[0] - o, p[1] - o, p[1] + o], [n; 3], trim);
            tri(g, [p[0] - o, p[1] + o, p[0] + o], [n; 3], trim);
        }
    };
    for s in [-1.0f32, 1.0] {
        let xs: Vec<f32> = (0..=200).map(|i| 1.28 + i as f32 * 0.0092).filter(|&x| dlo(x).is_some()).collect();
        let at = |x: f32, y: f32| half_width(x, y).map(|w| Vec3::new(x0 + x, y, zc + s * (w + 0.003)));
        let mut ring: Vec<Vec3> = xs.iter().filter_map(|&x| at(x, dlo(x).unwrap().0)).collect();
        ring.extend(xs.iter().rev().filter_map(|&x| at(x, dlo(x).unwrap().1)));
        if let Some(&f) = ring.first() {
            ring.push(f);
        }
        strip(g, &ring, Vec3::new(0.0, 0.35, s * 0.94).normalize(), 0.012);
    }
    for (xa, xb, inset) in [(2.68f32, 3.11f32, 0.035f32), (1.03, 1.57, 0.05)] {
        let edge = |x: f32, sgn: f32| {
            let z = spline(RAIL_W, x) - inset;
            Vec3::new(x0 + x, top_y(x, z) + 0.003, zc + sgn * z)
        };
        let n = 24;
        let mut ring: Vec<Vec3> = (0..=n).map(|i| edge(xa + (xb - xa) * i as f32 / n as f32, 1.0)).collect();
        ring.extend((0..=n).map(|i| edge(xb - (xb - xa) * i as f32 / n as f32, -1.0)));
        ring.push(ring[0]);
        let mid = (xa + xb) * 0.5;
        let up = Vec3::new(if mid > 2.0 { 0.7 } else { -0.5 }, 1.0, 0.0).normalize();
        strip(g, &ring, up, 0.012);
    }

    // ---- wheels, flush with the arches ----
    for (xw, r, w, track) in [(RA, RR, 0.305, 0.765f32), (FA, FR, 0.245, 0.775)] {
        for s in [-1.0f32, 1.0] {
            wheel(g, Vec3::new(x0 + xw, r, zc + s * track), s, r, w);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn proportions_match_the_992() {
        // height 1.30 at the roof peak, 1.852 m wide at the rear haunches, closed ends, frog-eye wings above the bonnet
        let peak = (0..100).map(|i| top_y(i as f32 * L / 99.0, 0.0)).fold(0.0, f32::max);
        assert!((peak - 1.3).abs() < 0.02, "roof peak {peak}");
        let w = (0..100).filter_map(|i| half_width(i as f32 * L / 99.0, 0.7)).fold(0.0, f32::max) * 2.0;
        assert!((w - 1.852).abs() < 0.03, "width {w}");
        assert!(top_y(3.9, 0.66) > top_y(3.9, 0.0) + 0.02, "front wings stand above the bonnet");
        assert!(half_width(0.0, 0.6).unwrap_or(0.0) < 0.02 && half_width(L, 0.45).unwrap_or(0.0) < 0.02, "rounded ends close");
        assert!(half_width(L - 0.05, 0.45).unwrap_or(0.0) > 0.5, "broad nose, not a point");
        let mut g = vec![];
        build(&mut g, 0.0, L, 0.0, 1.85, [0.6, 0.03, 0.02]);
        assert!(g.len() > 60_000 && g.len() < 400_000, "{} vertices", g.len());
    }
}
