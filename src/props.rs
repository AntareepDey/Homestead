//! Geometry for the living, changing parts of the lot (rebuilt from the simulation, not baked): plants by species and
//! stage, build-mode items, the dig pit, deliveries, hedge growth, the dead tree, the woodpile, the dog, mowers.
use crate::game::*;
use crate::garden::{Kind, SPECIES};
use crate::mesh::*;
use crate::sim::*;
use crate::soil::{DCELL, DN};
use glam::Vec3;

fn m(c: [f32; 3], mat: f32) -> [f32; 4] {
    [c[0], c[1], c[2], mat + 1.0]
}
/// Low-poly blob (octahedron stretched to radii `r`), for leaf masses, fruit and flower heads.
pub fn blob(out: &mut Vec<V>, c: Vec3, r: Vec3, col: [f32; 4]) {
    let d = [Vec3::X, Vec3::NEG_X, Vec3::Y, Vec3::NEG_Y, Vec3::Z, Vec3::NEG_Z];
    let faces = [(0, 2, 4), (4, 2, 1), (1, 2, 5), (5, 2, 0), (4, 3, 0), (1, 3, 4), (5, 3, 1), (0, 3, 5)];
    for (a, b, cc) in faces {
        let n = (d[a] + d[b] + d[cc]).normalize();
        for k in [a, b, cc] {
            let p = c + d[k] * r;
            out.push(V { p: p.to_array(), n: (d[k] * 0.6 + n * 0.4).normalize().to_array(), c: col });
        }
    }
}
fn hsh(a: f32, b: f32) -> f32 {
    ((a * 12.9898 + b * 78.233).sin() * 43758.547).fract().abs()
}

/// Slowly changing props: rebuilt every half second or so.
pub fn world_props(w: &World, out: &mut Vec<V>) {
    let x = &w.x;
    // ---- plants ----
    for p in &x.garden.plants {
        let s = &SPECIES[p.sp as usize];
        let g = (p.bio / s.max_bio).clamp(0.0, 1.0);
        let base = Vec3::new(p.x, 0.3 * (p.bed < 4) as u8 as f32 + if x.garden.beds.get(p.bed as usize).is_some_and(|b| b.inside) { 0.8 } else { 0.0 }, p.z);
        let dead = p.stage == 7;
        let leaf = if dead { [0.35, 0.27, 0.15] } else { let y = (p.water_stress * 0.5 + p.disease * 0.5).min(1.0); [0.16 + 0.3 * y, 0.38 - 0.1 * y, 0.1] };
        let lc = m(leaf, M_HEDGE);
        let h = (s.height * g.powf(0.6)).max(0.03);
        let r = (0.05 + h * 0.35).min(0.45);
        let seed = p.x * 7.0 + p.z * 3.0;
        match s.kind {
            Kind::Veg | Kind::Herb => {
                blob(out, base + Vec3::Y * h * 0.4, Vec3::new(r, h * 0.45, r), lc);
                if s.name == "Carrot" || s.name == "Onion" || s.name == "Garlic" {
                    for k in 0..5 {
                        let a = k as f32 * 1.26 + seed;
                        push_cyl(out, base, base + Vec3::new(a.cos() * 0.05, h * 1.2, a.sin() * 0.05), 0.008, 0.003, 4, lc);
                    }
                }
            }
            Kind::Fruit => {
                let tall = s.height > 1.0;
                if tall && p.stage >= 2 {
                    push_cyl(out, base, base + Vec3::Y * (s.height + 0.2), 0.012, 0.012, 5, m([0.5, 0.38, 0.22], M_WOOD)); // cane or stake
                }
                blob(out, base + Vec3::Y * h * 0.5, Vec3::new(r * 0.8, h * 0.5, r * 0.8), lc);
                let n = (p.fruit * 6.0).min(12.0) as usize;
                for k in 0..n {
                    let a = k as f32 * 2.4 + seed;
                    let fy = h * (0.25 + 0.6 * hsh(k as f32, seed));
                    let ripe = p.ripe;
                    let fc = [0.25 + (s.color[0] - 0.25) * ripe, 0.45 + (s.color[1] - 0.45) * ripe, 0.12 + (s.color[2] - 0.12) * ripe];
                    let fr = if s.name.contains("Pumpkin") { 0.12 } else if s.name.contains("berry") { 0.012 } else { 0.03 };
                    blob(out, base + Vec3::new(a.cos() * r * 0.9, fy, a.sin() * r * 0.9), Vec3::splat(fr), m(fc, M_TRIM));
                }
            }
            Kind::Annual | Kind::Perennial | Kind::Bulb | Kind::Rose => {
                blob(out, base + Vec3::Y * h * 0.25, Vec3::new(r * 0.8, h * 0.3, r * 0.8), lc);
                push_cyl(out, base, base + Vec3::Y * h, 0.006, 0.004, 4, lc);
                if p.stage >= 4 && !dead {
                    let n = if s.kind == Kind::Rose { 7 } else { 4 };
                    for k in 0..n {
                        let a = k as f32 * 2.1 + seed;
                        let fp = base + Vec3::new(a.cos() * r * 0.6, h * (0.75 + 0.25 * hsh(k as f32, seed)), a.sin() * r * 0.6);
                        let fr = if s.name == "Sunflower" { 0.12 } else if s.kind == Kind::Rose { 0.04 } else { 0.03 };
                        blob(out, fp, Vec3::new(fr, fr * 0.5, fr), m(s.color, M_TRIM));
                    }
                }
            }
            Kind::Tree => {
                push_cyl(out, base, base + Vec3::Y * h * 0.6, 0.03, 0.02, 6, m([0.3, 0.22, 0.14], M_BARK));
                blob(out, base + Vec3::Y * h * 0.8, Vec3::new(r, h * 0.3, r), lc);
            }
        }
    }
    // weeds in the beds
    for b in &x.garden.beds {
        if b.inside || b.weeds < 0.15 {
            continue;
        }
        let n = (b.area() * b.weeds * 4.0) as usize;
        for k in 0..n.min(60) {
            let px = b.x0 + hsh(k as f32, b.x0) * (b.x1 - b.x0);
            let pz = b.z0 + hsh(b.z0, k as f32) * (b.z1 - b.z0);
            blob(out, Vec3::new(px, 0.33, pz), Vec3::new(0.06, 0.05 + 0.08 * b.weeds, 0.06), m([0.2, 0.36, 0.12], M_HEDGE));
        }
        if b.mulch > 0.2 {
            push_aabb(out, Vec3::new(b.x0 + 0.05, 0.3, b.z0 + 0.05), Vec3::new(b.x1 - 0.05, 0.315, b.z1 - 0.05), m([0.3, 0.2, 0.12], M_WOOD));
        }
    }
    // ---- build-mode items ----
    for it in &x.garden.placed {
        let c = Vec3::new(it.x, 0.0, it.z);
        let (f, s) = (Vec3::new(it.rot.cos(), 0.0, it.rot.sin()), Vec3::new(-it.rot.sin(), 0.0, it.rot.cos()));
        let wood = m([0.48, 0.34, 0.2], M_WOOD);
        match it.id.as_str() {
            "bed" => {
                for (o, a) in [(f * 1.2, s * 0.6), (-f * 1.2, s * 0.6), (s * 0.6, f * 1.2), (-s * 0.6, f * 1.2)] {
                    push_box(out, c + o + Vec3::Y * 0.15, [a, Vec3::Y * 0.15, o.normalize() * 0.03], wood);
                }
                push_box(out, c + Vec3::Y * 0.27, [f * 1.17, Vec3::Y * 0.02, s * 0.57], m([0.25, 0.17, 0.1], M_RENDER));
            }
            "gravel" => push_box(out, c + Vec3::Y * 0.012, [f * 1.0, Vec3::Y * 0.012, s * 0.45], m([0.62, 0.6, 0.55], M_RENDER)),
            "stones" => {
                for k in 0..4 {
                    disc_facing(out, c + f * (k as f32 * 0.55 - 0.8) + Vec3::Y * 0.02, Vec3::Y, 0.22, 1.0, m([0.55, 0.53, 0.5], M_RENDER));
                }
            }
            "fence" => {
                for e in [-0.9f32, 0.9] {
                    push_box(out, c + f * e + Vec3::Y * 0.9, [f * 0.05, Vec3::Y * 0.9, s * 0.05], wood);
                }
                push_box(out, c + Vec3::Y * 0.85, [f * 0.9, Vec3::Y * 0.75, s * 0.015], wood);
            }
            "sprinkler" => {
                push_cyl(out, c, c + Vec3::Y * 0.08, 0.12, 0.1, 10, m([0.2, 0.5, 0.25], M_PAINT));
                push_cyl(out, c + Vec3::Y * 0.08 - f * 0.18, c + Vec3::Y * 0.08 + f * 0.18, 0.015, 0.015, 6, m([0.6, 0.6, 0.62], M_METAL));
            }
            "drip" => push_cyl(out, c - f * 1.2 + Vec3::Y * 0.31, c + f * 1.2 + Vec3::Y * 0.31, 0.006, 0.006, 4, m([0.03, 0.03, 0.03], M_RUBBER)),
            "pathlight" => {
                push_cyl(out, c, c + Vec3::Y * 0.45, 0.025, 0.025, 6, m([0.1, 0.1, 0.1], M_METAL));
                push_cyl(out, c + Vec3::Y * 0.45, c + Vec3::Y * 0.55, 0.06, 0.04, 8, m([0.95, 0.85, 0.6], M_LAMP));
            }
            "bench" | "picnic" => {
                let (len, h) = if it.id == "bench" { (0.75, 0.45) } else { (0.9, 0.75) };
                push_box(out, c + Vec3::Y * h, [f * len, Vec3::Y * 0.025, s * if it.id == "bench" { 0.22 } else { 0.4 }], wood);
                for e in [-len * 0.85, len * 0.85] {
                    push_box(out, c + f * e + Vec3::Y * h * 0.5, [f * 0.03, Vec3::Y * h * 0.5, s * 0.2], wood);
                }
                if it.id == "picnic" {
                    for e in [-0.6f32, 0.6] {
                        push_box(out, c + s * e + Vec3::Y * 0.45, [f * 0.9, Vec3::Y * 0.02, s * 0.12], wood);
                    }
                }
            }
            "butt" => push_cyl(out, c, c + Vec3::Y * 0.95, 0.3, 0.28, 14, m([0.15, 0.3, 0.15], M_PAINT)),
            "pond" => {
                disc_facing(out, c + Vec3::Y * 0.01, Vec3::Y, 1.25, 1.4, m([0.25, 0.23, 0.2], M_RENDER));
                disc_facing(out, c + Vec3::Y * 0.015, Vec3::Y, 1.05, 1.4, m([0.03, 0.06, 0.07], M_GLASS));
            }
            "bin" => push_box(out, c + Vec3::Y * 0.5, [f * 0.5, Vec3::Y * 0.5, s * 0.5], m([0.12, 0.2, 0.12], M_PAINT)),
            "potty" => push_box(out, c + Vec3::Y * 0.015, [f * 0.75, Vec3::Y * 0.015, s * 0.75], m([0.66, 0.63, 0.58], M_RENDER)),
            "birdhouse" => {
                push_cyl(out, c, c + Vec3::Y * 1.6, 0.03, 0.03, 6, wood);
                push_box(out, c + Vec3::Y * 1.75, [f * 0.13, Vec3::Y * 0.15, s * 0.13], wood);
            }
            "firering" => {
                for k in 0..12 {
                    let a = k as f32 / 12.0 * std::f32::consts::TAU;
                    blob(out, c + Vec3::new(a.cos() * 0.6, 0.1, a.sin() * 0.6), Vec3::new(0.14, 0.11, 0.12), m([0.45, 0.43, 0.4], M_RENDER));
                }
                disc_facing(out, c + Vec3::Y * 0.02, Vec3::Y, 0.5, 1.0, m([0.06, 0.05, 0.05], M_RUBBER));
            }
            "grill" => {
                push_box(out, c + Vec3::Y * 0.95, [f * 0.6, Vec3::Y * 0.2, s * 0.3], m([0.08, 0.08, 0.09], M_METAL));
                push_box(out, c + Vec3::Y * 0.4, [f * 0.55, Vec3::Y * 0.35, s * 0.28], m([0.12, 0.12, 0.13], M_PAINT));
            }
            "kettle" => {
                blob(out, c + Vec3::Y * 0.85, Vec3::new(0.3, 0.25, 0.3), m([0.05, 0.05, 0.05], M_PAINT));
                for k in 0..3 {
                    let a = k as f32 * 2.09;
                    push_cyl(out, c + Vec3::new(a.cos() * 0.25, 0.0, a.sin() * 0.25), c + Vec3::Y * 0.7, 0.012, 0.012, 4, m([0.5, 0.5, 0.5], M_METAL));
                }
            }
            "smoker" => {
                push_cyl(out, c - f * 0.45 + Vec3::Y * 0.85, c + f * 0.35 + Vec3::Y * 0.85, 0.3, 0.3, 14, m([0.06, 0.06, 0.06], M_METAL));
                push_box(out, c + f * 0.6 + Vec3::Y * 0.75, [f * 0.22, Vec3::Y * 0.22, s * 0.22], m([0.06, 0.06, 0.06], M_METAL));
                push_cyl(out, c - f * 0.45 + Vec3::Y * 1.1, c - f * 0.45 + Vec3::Y * 1.75, 0.06, 0.06, 8, m([0.06, 0.06, 0.06], M_METAL));
            }
            "strings" => {
                for e in [-2.0f32, 2.0] {
                    push_cyl(out, c + f * e, c + f * e + Vec3::Y * 2.5, 0.04, 0.04, 6, wood);
                }
                for k in 0..12 {
                    let t = k as f32 / 11.0;
                    let p = c + f * (t * 4.0 - 2.0) + Vec3::Y * (2.45 - (t - 0.5) * (t - 0.5) * -1.6 - 0.4);
                    blob(out, p, Vec3::splat(0.03), m([1.0, 0.85, 0.5], M_LAMP));
                }
            }
            "planter" => push_box(out, c + Vec3::Y * 0.2, [f * 0.4, Vec3::Y * 0.2, s * 0.2], m([0.55, 0.32, 0.22], M_RENDER)),
            "doghouse" => {
                push_box(out, c + Vec3::Y * 0.4, [f * 0.5, Vec3::Y * 0.4, s * 0.6], wood);
                push_box(out, c + Vec3::Y * 0.85, [f * 0.55, Vec3::Y * 0.06, s * 0.65], m([0.35, 0.15, 0.1], M_ROOF));
            }
            _ => {}
        }
    }
    // ---- deliveries on the driveway ----
    for (k, _) in x.boxes.iter().enumerate() {
        let c = Vec3::new(DROP.x + (k % 3) as f32 * 0.55, 0.2 + (k / 3) as f32 * 0.4, DROP.y + 0.3);
        push_box(out, c, [Vec3::X * 0.25, Vec3::Y * 0.2, Vec3::Z * 0.2], m([0.62, 0.48, 0.3], M_RENDER));
    }
    // ---- hedge: soft growth standing proud of the clipped line, bare wood after hard cuts ----
    for hg in &x.garden.hedges {
        for (k, &g) in hg.grow.iter().enumerate() {
            let x0 = hg.x0 + k as f32 * 0.5;
            if g > 0.05 {
                let top = hg.top[k] + g * 0.35;
                blob(out, Vec3::new(x0 + 0.25, top - g * 0.1, hg.z), Vec3::new(0.32, g * 0.35 + 0.05, 0.55 + g * 0.2), m([0.16, 0.32, 0.12], M_HEDGE));
                blob(out, Vec3::new(x0 + 0.25, 1.0, hg.z - 0.5 - g * 0.15), Vec3::new(0.3, 0.7, g * 0.25 + 0.03), m([0.17, 0.33, 0.12], M_HEDGE));
            }
            if hg.bare[k] > 0.1 {
                push_aabb(out, Vec3::new(x0, 0.6, hg.z - 0.52), Vec3::new(x0 + 0.5, 1.7, hg.z - 0.49), m([0.32, 0.24, 0.15], M_BARK));
            }
        }
    }
    // ---- trees that change: the dead plum (standing), young trees handled as plants ----
    for t in &x.garden.trees {
        if t.dead && !t.felled {
            let b = Vec3::new(t.x, 0.0, t.z);
            push_cyl(out, b, b + Vec3::Y * 2.2, 0.16, 0.08, 8, m([0.35, 0.3, 0.26], M_BARK));
            for k in 0..5 {
                let a = k as f32 * 1.3;
                let s = b + Vec3::Y * (1.2 + k as f32 * 0.2);
                push_cyl(out, s, s + Vec3::new(a.cos() * 1.1, 0.7, a.sin() * 1.1), 0.05, 0.015, 5, m([0.35, 0.3, 0.26], M_BARK));
            }
        }
        if t.name.starts_with("Young") {
            let b = Vec3::new(t.x, 0.0, t.z);
            push_cyl(out, b, b + Vec3::Y * 1.4, 0.03, 0.02, 6, m([0.32, 0.24, 0.15], M_BARK));
            blob(out, b + Vec3::Y * 1.6, Vec3::new(0.5, 0.45, 0.5), m([0.2, 0.38, 0.14], M_HEDGE));
        }
    }
    // ---- woodpile: split logs on a pallet, rounds waiting ----
    let wp = &x.life.woodpile;
    if !wp.logs.is_empty() || wp.rounds > 0 {
        let b = Vec3::new(WOODPILE.x, 0.0, WOODPILE.y);
        push_box(out, b + Vec3::Y * 0.06, [Vec3::X * 1.0, Vec3::Y * 0.06, Vec3::Z * 0.45], m([0.5, 0.4, 0.25], M_WOOD));
        for k in 0..wp.logs.len().min(120) {
            let (col, row) = (k % 10, k / 10);
            let p = b + Vec3::new(col as f32 * 0.2 - 0.9, 0.2 + row as f32 * 0.13, 0.0);
            let seasoned = wp.logs[k].0 > 180.0;
            push_cyl(out, p - Vec3::Z * 0.4, p + Vec3::Z * 0.4, 0.065, 0.065, 6, m(if seasoned { [0.55, 0.45, 0.32] } else { [0.62, 0.5, 0.32] }, M_WOOD));
        }
        for k in 0..wp.rounds.min(20) {
            let p = b + Vec3::new(-1.6 - (k % 4) as f32 * 0.45, 0.0, (k / 4) as f32 * 0.45 - 0.5);
            push_cyl(out, p, p + Vec3::Y * 0.4, 0.2, 0.2, 10, m([0.58, 0.46, 0.3], M_WOOD));
        }
    }
    // ---- the dig site ----
    if let Some(d) = &w.dig {
        let step = 2; // 8 cm cells
        let n = DN / step;
        let cs = DCELL * step as f32;
        let col_at = |depth: f32, sod: bool| -> [f32; 4] {
            if !sod { m([0.18, 0.3, 0.1], M_HEDGE) } else if depth < 0.05 { m([0.26, 0.2, 0.12], M_RENDER) } else if depth < 0.3 { m([0.3, 0.2, 0.12], M_RENDER) } else { m([0.55, 0.38, 0.24], M_RENDER) }
        };
        let dep = |ix: usize, iz: usize| d.depth[(iz * step).min(DN - 1) * DN + (ix * step).min(DN - 1)];
        for iz in 0..n {
            for ix in 0..n {
                let y = -dep(ix, iz);
                let sod = d.sod[(iz * step) * DN + ix * step];
                let p0 = Vec3::new(d.x0 + ix as f32 * cs, y + 0.003, d.z0 + iz as f32 * cs);
                push_aabb(out, p0, p0 + Vec3::new(cs, 0.0005, cs), col_at(-y, sod));
                // walls toward deeper neighbours
                for (dx, dz) in [(1i32, 0i32), (0, 1)] {
                    let (jx, jz) = (ix as i32 + dx, iz as i32 + dz);
                    if jx >= n as i32 || jz >= n as i32 {
                        continue;
                    }
                    let y2 = -dep(jx as usize, jz as usize);
                    if (y - y2).abs() > 0.01 {
                        let (lo, hi) = (y.min(y2), y.max(y2));
                        let a = if dx == 1 { Vec3::new(d.x0 + (ix + 1) as f32 * cs, lo, d.z0 + iz as f32 * cs) } else { Vec3::new(d.x0 + ix as f32 * cs, lo, d.z0 + (iz + 1) as f32 * cs) };
                        let b = a + if dx == 1 { Vec3::new(0.002, hi - lo, cs) } else { Vec3::new(cs, hi - lo, 0.002) };
                        push_aabb(out, a, b, col_at(-lo, true));
                    }
                }
            }
        }
        // tarp and spoil heap, the cut sod stacked
        let t = Vec3::new(d.x0 + 2.6, 0.0, d.z0 + 1.0);
        push_aabb(out, t - Vec3::new(0.6, 0.0, 0.8), t + Vec3::new(0.6, 0.01, 0.8), m([0.1, 0.25, 0.6], M_PAINT));
        let vol = d.spoil.max(0.0);
        if vol > 0.001 {
            let r = (vol * 3.0 / std::f32::consts::PI).powf(1.0 / 3.0).clamp(0.08, 0.6);
            push_cyl(out, t + Vec3::Y * 0.01, t + Vec3::Y * (r * 0.9), r * 1.3, 0.02, 12, m([0.3, 0.21, 0.12], M_RENDER));
        }
        for (cause, _, fx, fz) in &d.found {
            let p = Vec3::new(*fx, -d.at(*fx, *fz) + 0.06, *fz);
            let c = match *cause {
                crate::soil::C_SLAB => [0.55, 0.53, 0.5],
                crate::soil::C_PIPE => [0.05, 0.05, 0.05],
                crate::soil::C_OBJECT => [0.45, 0.25, 0.12],
                _ => [0.5, 0.48, 0.44],
            };
            push_box(out, p, [Vec3::X * 0.14, Vec3::Y * 0.06, Vec3::Z * 0.1], m(c, if *cause == crate::soil::C_OBJECT { M_METAL } else { M_RENDER }));
        }
    }
}

/// Animated props, rebuilt every frame: the dog, the robot mower.
pub fn live_props(w: &World, out: &mut Vec<V>) {
    if let Some(d) = &w.x.life.dog {
        dog(out, d);
    }
    if w.x.robot.0 || w.x.eco.has("robot") {
        let (_, x, z, h) = if w.x.robot.0 { w.x.robot } else { (false, ROBOT_DOCK.x, ROBOT_DOCK.y, 0.0) };
        let c = Vec3::new(x, 0.1, z);
        let f = Vec3::new(h.cos(), 0.0, h.sin());
        push_box(out, c, [f * 0.32, Vec3::Y * 0.09, f.cross(Vec3::Y) * 0.25], m([0.85, 0.85, 0.82], M_PAINT));
        push_box(out, c + Vec3::Y * 0.1 - f * 0.05, [f * 0.18, Vec3::Y * 0.02, f.cross(Vec3::Y) * 0.15], m([0.9, 0.35, 0.05], M_PAINT));
    }
}

/// The dog (baked by tools/dogbake from Models/Dog): the mesh and textures are fetched at runtime (web/assets),
/// only the rig header is compiled in for the CPU-side pose. Drawn from static GPU buffers and posed in the vertex
/// shader (scene.wgsl `vs_dog`) from a `DogU` per frame.
pub const DOG_RIG: &[u8] = include_bytes!("assets/dog_rig.bin");
pub const DOG_HDR: usize = 16 + 12 * 16;
fn rig_f(i: usize) -> Vec3 {
    let f = |k: usize| f32::from_le_bytes(DOG_RIG[16 + i * 16 + k * 4..][..4].try_into().unwrap());
    Vec3::new(f(0), f(1), f(2))
}
/// (vertices, LOD0 indices, LOD1 indices) of a dog.bin / dog_rig.bin header
pub fn dog_counts(hdr: &[u8]) -> (usize, usize, usize) {
    let u = |k: usize| u32::from_le_bytes(hdr[k * 4..k * 4 + 4].try_into().unwrap()) as usize;
    (u(0), u(1), u(2))
}

/// Per-frame pose, matches `DogU` in scene.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Default, bytemuck::Pod, bytemuck::Zeroable)]
pub struct DogU {
    pub m: [[f32; 4]; 4],    // local (x forward, y up, ground at 0) -> world, with body pitch and lean
    pub piv: [[f32; 4]; 10], // xyz joint; w: 4 hips swing (+ = paw forward), tail wag amplitude, neck pitch (+ = up), 4 wrists/hocks flex
    pub q: [[f32; 4]; 2],    // dequantization: bbox min, bbox size
    pub tint: [f32; 4],      // coat multiplier, w = dirt
    pub misc: [f32; 4],      // tail droop, head turn, body lift (nap drop, bob, breath), tail wag phase
    pub fur: [f32; 4],       // shell length (m, 0 = off), shell count, unused, unused
}

pub fn dog_size(breed: u8) -> f32 {
    match breed {
        4 => 0.75,
        2 => 0.9,
        3 => 1.1,
        _ => 1.0,
    }
}

/// The rig's joint angles from the dog's smoothed animation state (life::DogAnim).
pub fn dog_pose(d: &crate::life::Dog) -> DogU {
    use std::f32::consts::PI;
    const GOLDEN: [f32; 3] = [0.85, 0.6, 0.3]; // the scan's own coat
    let coat = match d.breed {
        0 => [0.85, 0.7, 0.45],
        2 => [0.08, 0.08, 0.08],
        3 => [0.45, 0.3, 0.15],
        4 => [0.7, 0.45, 0.2],
        5 => [0.5, 0.38, 0.25],
        _ => GOLDEN,
    };
    let a = &d.anim;
    let (t, ph) = (d.anim_t, d.stride);
    let mv = (a.speed / 1.2).clamp(0.0, 1.0); // how much of the walk cycle shows
    let amp = crate::life::swing_amp(a.speed);
    let mut hip = [0.0f32; 4];
    let mut knee = [0.0f32; 4];
    for k in 0..4 {
        let phase = ph + if k == 0 || k == 3 { 0.0 } else { PI }; // trot: diagonal pairs together
        hip[k] = phase.sin() * amp * mv;
        // swing phase (paw travelling forward): the wrist folds the paw back, the hock lifts it forward; stance: straight
        let lift = phase.cos().max(0.0).powf(1.5) * mv;
        knee[k] = if k < 2 { -0.9 * lift } else { 0.75 * lift };
    }
    // digging: front paws scrape alternately, paws curling back on the pull
    for k in 0..2 {
        let s = (t * 14.0 + k as f32 * PI).sin();
        hip[k] += (0.3 + 0.5 * s - hip[k]) * a.dig;
        knee[k] += (-0.8 * s.max(0.0) - knee[k]) * a.dig;
    }
    // pawing at the lawn: one front paw
    let s = (t * 7.0).sin().max(0.0);
    hip[0] += (0.7 * s - hip[0]) * a.paw;
    knee[0] += (-0.6 * s - knee[0]) * a.paw;
    // lying down: front legs stretched forward (sphinx), hind legs folded under
    const NAP_HIP: [f32; 4] = [1.35, 1.35, 1.2, 1.2];
    const NAP_KNEE: [f32; 4] = [0.15, 0.15, -2.0, -2.0];
    for k in 0..4 {
        hip[k] += (NAP_HIP[k] - hip[k]) * a.nap;
        knee[k] += (NAP_KNEE[k] - knee[k]) * a.nap;
    }
    let bob = (ph * 2.0).cos(); // two bounces per stride
    let pitch = a.pitch - 0.04 * bob * mv + (t * 16.0).sin() * 0.025 * a.pant;
    let lift = (0.012 * bob * mv) * (1.0 - a.nap) - 0.22 * a.nap + (t * 1.4).sin() * 0.004 * a.nap;
    let mut piv = [[0.0; 4]; 10];
    for (k, p) in piv.iter_mut().enumerate() {
        let v = rig_f(k);
        let w = match k {
            0..=3 => hip[k],
            4 => a.wag,
            5 => pitch,
            _ => knee[k - 6],
        };
        *p = [v.x, v.y, v.z, w];
    }
    // the body pitches with the trot and when digging, and leans into turns
    let body_pitch = 0.02 * (ph * 2.0).sin() * mv - 0.1 * a.dig;
    let roll = (-a.yaw_rate * a.speed * 0.03).clamp(-0.15, 0.15) * (1.0 - a.nap);
    let m = glam::Mat4::from_translation(Vec3::new(d.x, 0.0, d.z))
        * glam::Mat4::from_rotation_y(-d.yaw)
        * glam::Mat4::from_rotation_z(body_pitch)
        * glam::Mat4::from_rotation_x(roll)
        * glam::Mat4::from_scale(Vec3::splat(dog_size(d.breed)));
    let (q0, q1) = (rig_f(10), rig_f(11));
    DogU {
        m: m.to_cols_array_2d(),
        piv,
        q: [[q0.x, q0.y, q0.z, 0.0], [q1.x, q1.y, q1.z, 0.0]],
        tint: [coat[0] / GOLDEN[0], coat[1] / GOLDEN[1], coat[2] / GOLDEN[2], d.dirt.clamp(0.0, 1.0)],
        misc: [a.droop + 0.08 * bob * mv, a.look, lift, a.wag_ph],
        fur: [0.0; 4],
    }
}

/// What the dog carries: the ball sits in its mouth, following the head.
pub fn dog(out: &mut Vec<V>, d: &crate::life::Dog) {
    if !d.has_ball {
        return;
    }
    let p = dog_pose(d);
    let neck = Vec3::from_slice(&p.piv[5][..3]);
    let mouth = Vec3::new(rig_f(10).x + rig_f(11).x - 0.04, neck.y + 0.1, 0.0); // the snout tip, a little behind and below
    let r = glam::Quat::from_rotation_y(p.misc[1]) * glam::Quat::from_rotation_z(p.piv[5][3]);
    let local = neck + r * (mouth - neck) + Vec3::Y * p.misc[2];
    let w = glam::Mat4::from_cols_array_2d(&p.m).transform_point3(local);
    blob(out, w, Vec3::splat(0.035), m([0.8, 0.95, 0.2], M_TRIM));
}

/// The mower in front of the player (or under them on the ride-on), by type.
pub fn mower(out: &mut Vec<V>, w: &World) {
    let md = w.mower_def();
    let hd = Vec3::new(w.x.mow_dir.cos(), 0.0, w.x.mow_dir.sin());
    let sd = hd.cross(Vec3::Y).normalize();
    let p = w.pos;
    match w.x.mower {
        0 => {
            let c = p + hd * 0.7 + Vec3::Y * 0.12;
            push_cyl(out, c - sd * 0.22, c + sd * 0.22, 0.11, 0.11, 10, m([0.2, 0.45, 0.2], M_PAINT));
            for e in [-0.24f32, 0.24] {
                push_cyl(out, c + sd * e - sd * 0.02, c + sd * e + sd * 0.02, 0.13, 0.13, 12, m([0.08, 0.08, 0.08], M_RUBBER));
                push_cyl(out, c + sd * e, p + hd * 0.18 + sd * e * 0.8 + Vec3::Y * 0.95, 0.011, 0.011, 5, m([0.5, 0.5, 0.52], M_METAL));
            }
        }
        3 => {
            // ride-on: you sit on it
            let c = p + Vec3::Y * 0.45;
            push_box(out, c + hd * 0.35, [hd * 0.55, Vec3::Y * 0.22, sd * 0.42], m([0.1, 0.45, 0.15], M_PAINT));
            push_box(out, c - hd * 0.2 + Vec3::Y * 0.3, [hd * 0.2, Vec3::Y * 0.2, sd * 0.25], m([0.08, 0.08, 0.08], M_RUBBER));
            push_box(out, c + hd * 0.1 - Vec3::Y * 0.3, [hd * 0.45, Vec3::Y * 0.05, sd * 0.55], m([0.12, 0.4, 0.15], M_PAINT));
            for (fx, sx, r) in [(0.7f32, 0.45f32, 0.18f32), (0.7, -0.45, 0.18), (-0.35, 0.5, 0.28), (-0.35, -0.5, 0.28)] {
                let wc = p + hd * fx + sd * sx + Vec3::Y * r;
                push_cyl(out, wc - sd * 0.08, wc + sd * 0.08, r, r, 12, m([0.05, 0.05, 0.05], M_RUBBER));
            }
            push_cyl(out, c + hd * 0.35 + Vec3::Y * 0.2, c + hd * 0.1 + Vec3::Y * 0.6, 0.015, 0.015, 5, m([0.1, 0.1, 0.1], M_METAL));
            disc_facing(out, c + hd * 0.08 + Vec3::Y * 0.62, (Vec3::Y - hd * 0.6).normalize(), 0.16, 1.0, m([0.05, 0.05, 0.05], M_RUBBER));
        }
        _ => {
            let col = if w.x.mower == 2 { [0.7, 0.1, 0.06] } else { [0.12, 0.45, 0.18] };
            let deck = p + hd * 0.7 + Vec3::Y * 0.15;
            push_box(out, deck, [hd * 0.3, Vec3::Y * 0.11, sd * md.width * 0.55], m(col, M_PAINT));
            if w.x.mower == 2 {
                push_cyl(out, deck + Vec3::Y * 0.1, deck + Vec3::Y * 0.3, 0.12, 0.1, 10, m([0.15, 0.15, 0.15], M_METAL));
            }
            if w.x.bag {
                push_box(out, deck - hd * 0.42 + Vec3::Y * 0.08, [hd * 0.15, Vec3::Y * 0.14 + Vec3::Y * w.x.bag_fill * 0.05, sd * 0.2], m([0.15, 0.15, 0.15], M_RUBBER));
            }
            for e in [-0.2f32, 0.2] {
                push_cyl(out, deck - hd * 0.25 + sd * e, p + hd * 0.15 + sd * e + Vec3::Y * 0.95, 0.012, 0.012, 5, m([0.2, 0.2, 0.2], M_METAL));
                for fx in [-0.22f32, 0.22] {
                    let wc = deck + hd * fx + sd * (e * 1.15) - Vec3::Y * 0.06;
                    push_cyl(out, wc - sd * 0.03, wc + sd * 0.03, 0.09, 0.09, 10, m([0.05, 0.05, 0.05], M_RUBBER));
                }
            }
        }
    }
}

/// The newer tools held in hand.
pub fn tool_in_hand(out: &mut Vec<V>, w: &World, hand: Vec3, look: Vec3, right: Vec3, up: Vec3) {
    let fwd = Vec3::new(w.yaw.cos(), 0.0, w.yaw.sin());
    let rod = |out: &mut Vec<V>, a: Vec3, b: Vec3, r: f32, c: [f32; 4]| push_cyl(out, a, b, r, r, 6, c);
    let wood = m([0.5, 0.36, 0.2], M_WOOD);
    let steel = m([0.6, 0.6, 0.62], M_METAL);
    match w.tool {
        T_HOSE => {
            rod(out, hand, hand + look * 0.25, 0.018, m([0.2, 0.55, 0.2], M_PAINT));
            push_box(out, hand - up * 0.05, [look * 0.04, right * 0.015, up * 0.06], m([0.1, 0.1, 0.1], M_RUBBER));
        }
        T_TRIM => {
            let head = w.pos + fwd * 1.0 + Vec3::Y * 0.08;
            rod(out, hand, head, 0.014, m([0.85, 0.4, 0.05], M_PAINT));
            push_cyl(out, head - Vec3::Y * 0.03, head + Vec3::Y * 0.03, 0.08, 0.08, 10, m([0.1, 0.1, 0.1], M_RUBBER));
        }
        T_BLOW => {
            rod(out, hand, hand + look * 0.8 - up * 0.2, 0.035, m([0.85, 0.5, 0.05], M_PAINT));
            push_box(out, hand - right * 0.05, [look * 0.12, right * 0.06, up * 0.1], m([0.85, 0.5, 0.05], M_PAINT));
        }
        T_KIT => match w.x.kit_mode {
            0 | 2 => {
                let tip = w.pos + fwd * 0.9;
                rod(out, hand, tip, 0.006, steel);
                push_box(out, hand, [right * 0.08, up * 0.012, look * 0.012], m([0.85, 0.1, 0.05], M_PAINT));
            }
            6 => {
                let head = w.pos + fwd * 0.9 + Vec3::Y * 0.05;
                rod(out, hand, head, 0.012, m([0.15, 0.15, 0.15], M_METAL));
                disc_facing(out, head, Vec3::Y, 0.13, 1.3, m([0.1, 0.1, 0.1], M_RUBBER));
            }
            _ => push_box(out, hand + look * 0.15, [look * 0.02, right * 0.04, up * 0.07], m([0.95, 0.75, 0.1], M_PAINT)),
        },
        T_SPADE => {
            let blade = w.pos + fwd * 0.75 + Vec3::Y * 0.12;
            rod(out, hand, blade + Vec3::Y * 0.12, 0.016, wood);
            push_box(out, blade, [fwd.cross(Vec3::Y) * 0.1, Vec3::Y * 0.14, fwd * 0.01], steel);
        }
        T_AERATE => {
            let b = w.pos + fwd * 0.8;
            rod(out, hand, b + Vec3::Y * 0.3, 0.015, steel);
            for k in 0..4 {
                let o = fwd.cross(Vec3::Y) * (k as f32 * 0.07 - 0.1);
                rod(out, b + o + Vec3::Y * 0.3, b + o, 0.008, steel);
            }
        }
        T_SEEDS => {
            rod(out, hand, hand + look * 0.15, 0.012, wood);
            push_box(out, hand + look * 0.2, [look * 0.06, right * 0.025, up * 0.004], steel);
        }
        T_HEDGE => {
            let c = if w.x.eco.has("hedge") { m([0.9, 0.55, 0.05], M_PAINT) } else { wood };
            rod(out, hand, hand + look * 0.25, 0.022, c);
            push_box(out, hand + look * 0.55, [look * 0.3, right * 0.03, up * 0.006], steel);
        }
        T_SAW => {
            if w.x.eco.has("chainsaw") {
                push_box(out, hand, [look * 0.15, right * 0.06, up * 0.09], m([0.9, 0.45, 0.05], M_PAINT));
                push_box(out, hand + look * 0.4, [look * 0.25, right * 0.006, up * 0.03], steel);
            } else {
                push_box(out, hand + look * 0.25, [look * 0.22, right * 0.003, up * 0.04], steel);
                rod(out, hand, hand + look * 0.05, 0.02, wood);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn props_build() {
        let mut w = World::new(NewGame { seed: 7, mode: 1, preset: 0, lat: 51.0, lon: 0.0, city: String::new(), start_min: 29_000_000.0 });
        w.x.life.dog = Some(crate::life::Dog::new("Rex", 0));
        let mut v = vec![];
        world_props(&w, &mut v);
        live_props(&w, &mut v);
        mower(&mut v, &w);
        assert!(v.len() > 1000 && v.len() < 400_000, "{} verts", v.len());
        // the baked dog: counts match the file, indices in range, rig bones valid, header matches the compiled rig
        let bin = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/web/assets/dog.bin")).unwrap();
        assert_eq!(&bin[..DOG_HDR], DOG_RIG, "web/assets/dog.bin and src/assets/dog_rig.bin come from the same bake");
        let (nv, ni0, ni1) = dog_counts(&bin);
        let pad = |n: usize| (n * 2).next_multiple_of(4);
        assert_eq!(bin.len(), DOG_HDR + nv * 16 + pad(ni0) + pad(ni1));
        let ib = &bin[DOG_HDR + nv * 16..];
        let idx = |i: usize| u16::from_le_bytes([ib[i * 2], ib[i * 2 + 1]]) as usize;
        assert!((0..ni0).chain((0..ni1).map(|i| i + pad(ni0) / 2)).all(|i| idx(i) < nv));
        assert!((0..nv).all(|i| bin[DOG_HDR + i * 16 + 7] >> 4 <= 10));
        let mut d = crate::life::Dog::new("Rex", 1);
        d.has_ball = true;
        let p = dog_pose(&d);
        assert!(p.m[3][0] == d.x && p.tint[..3].iter().all(|&t| (t - 1.0).abs() < 1e-6), "golden retriever is the scan's own coat");
        let mut b = vec![];
        dog(&mut b, &d);
        let ball = Vec3::from(b[0].p);
        assert!((ball.x - d.x - 0.55).abs() < 0.15 && ball.y > 0.4 && ball.y < 0.75, "ball in the mouth: {ball:?}");
    }
}
