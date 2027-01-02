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
/// One crop plant for the instanced crop pass (shaders/scene.wgsl `vs_crop`): its leaves are generated on the GPU.
/// a = position, unused · b = leaves, leaf length m, width/length, lod · c = outer/inner pitch (rad from upright),
/// cup, ruffle · d = head closure, variant, stress, seed · e.x = curl along a leaf (rad)
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct CropI {
    pub a: [f32; 4],
    pub b: [f32; 4],
    pub c: [f32; 4],
    pub d: [f32; 4],
    pub e: [f32; 4],
}
/// Leaf rosette of a species: (leaves, leaf length m at harvest size, width/length, outer pitch, inner pitch, cup,
/// ruffle, head closure, curl, shader variant). Proportions from the Models/Vegetable scan and garden photos.
fn crop_form(name: &str) -> Option<[f32; 10]> {
    Some(match name {
        "Lettuce" => [16.0, 0.15, 1.15, 1.25, 0.35, 0.35, 0.45, 0.2, 0.5, 0.0],
        "Cabbage" => [18.0, 0.24, 1.2, 1.3, 0.25, 0.55, 0.1, 1.0, 0.35, 1.0],
        "Kale" => [10.0, 0.34, 0.5, 0.7, 0.2, 0.1, 1.0, 0.0, 0.9, 2.0],
        "Spinach" => [12.0, 0.13, 0.75, 1.15, 0.45, 0.2, 0.15, 0.0, 0.3, 3.0],
        "Carrot" => [9.0, 0.26, 0.55, 0.5, 0.15, 0.0, 0.0, 0.0, 0.6, 4.0],
        "Beetroot" => [10.0, 0.22, 0.6, 0.65, 0.25, 0.12, 0.25, 0.0, 0.5, 5.0],
        "Onion" | "Garlic" => [7.0, 0.38, 0.07, 0.4, 0.06, 0.7, 0.0, 0.0, 1.1, 6.0],
        "Potato" => [10.0, 0.26, 0.8, 0.85, 0.3, 0.05, 0.12, 0.0, 0.5, 7.0],
        "Basil" => [14.0, 0.08, 0.6, 0.9, 0.4, 0.35, 0.05, 0.0, 0.2, 8.0],
        "Mint" => [14.0, 0.07, 0.65, 0.8, 0.4, 0.15, 0.1, 0.0, 0.2, 8.0],
        "Strawberry" => [9.0, 0.13, 1.0, 1.0, 0.4, 0.1, 0.0, 0.0, 0.3, 9.0],
        // flowers' leaves (their heads are `flower_form` instances)
        "Marigold" | "Cosmos" => [12.0, 0.17, 0.5, 1.0, 0.4, 0.0, 0.0, 0.0, 0.4, 4.0],
        "Sunflower" => [10.0, 0.26, 0.9, 1.1, 0.4, 0.2, 0.2, 0.0, 0.6, 7.0],
        "Sweet pea" | "Petunia" | "Zinnia" => [14.0, 0.12, 0.6, 1.0, 0.5, 0.2, 0.05, 0.0, 0.3, 8.0],
        "Lavender" => [22.0, 0.2, 0.12, 0.45, 0.1, 0.3, 0.0, 0.0, 0.5, 12.0],
        "Hosta" => [11.0, 0.24, 0.85, 1.05, 0.5, 0.35, 0.1, 0.0, 0.6, 13.0],
        "Peony" | "Echinacea" | "Delphinium" => [14.0, 0.22, 0.8, 1.0, 0.4, 0.2, 0.1, 0.0, 0.5, 7.0],
        "Tulip" | "Daffodil" | "Crocus" | "Allium" => [4.0, 0.2, 0.19, 0.5, 0.2, 0.5, 0.0, 0.0, 0.6, 6.0],
        "Hybrid tea rose" | "Climbing rose" | "1960s rose 'Mary Hale'" => [16.0, 0.28, 0.75, 1.0, 0.5, 0.15, 0.05, 0.0, 0.4, 14.0],
        _ => return None,
    })
}
/// Flower heads of a species: (heads a plant, petals, head radius m, petal pitch from upright, petal width/length,
/// cup, curl, stem as a share of the species' height). One petal of width ≤ 0.2 is an upright spike (lavender,
/// delphinium). Each head is its own crop instance: a stem, then the petals around its top.
fn flower_form(name: &str) -> Option<[f32; 8]> {
    Some(match name {
        "Marigold" => [6.0, 14.0, 0.032, 1.15, 0.55, 0.2, 0.0, 0.6],
        "Sunflower" => [1.0, 22.0, 0.12, 1.4, 0.35, 0.05, 0.15, 1.0],
        "Cosmos" => [6.0, 8.0, 0.045, 1.35, 0.55, 0.05, 0.1, 0.7],
        "Sweet pea" => [5.0, 5.0, 0.02, 0.9, 0.9, 0.4, 0.0, 0.85],
        "Zinnia" => [5.0, 16.0, 0.04, 1.3, 0.45, 0.1, 0.05, 0.65],
        "Petunia" => [9.0, 5.0, 0.038, 0.95, 1.1, 0.35, 0.3, 0.5],
        "Lavender" => [14.0, 1.0, 0.1, 0.0, 0.16, 0.0, 0.0, 0.6],
        "Peony" => [3.0, 18.0, 0.06, 0.65, 0.85, 0.6, -0.3, 0.9],
        "Hosta" => [2.0, 1.0, 0.15, 0.1, 0.18, 0.0, 0.0, 1.0],
        "Echinacea" => [5.0, 13.0, 0.05, 1.75, 0.3, 0.1, 0.3, 0.7],
        "Delphinium" => [3.0, 1.0, 0.35, 0.0, 0.2, 0.0, 0.0, 0.75],
        "Tulip" => [1.0, 6.0, 0.045, 0.32, 0.75, 0.55, -0.2, 0.95],
        "Daffodil" => [1.0, 6.0, 0.036, 1.25, 0.6, 0.2, 0.0, 0.95],
        "Crocus" => [1.0, 6.0, 0.025, 0.4, 0.55, 0.45, -0.1, 0.9],
        "Allium" => [1.0, 18.0, 0.05, 1.0, 0.35, 0.0, 0.0, 1.0],
        "Hybrid tea rose" | "Climbing rose" | "1960s rose 'Mary Hale'" => [5.0, 16.0, 0.04, 0.6, 0.9, 0.6, -0.5, 0.85],
        _ => return None,
    })
}
/// Most leaves (or petals and stem) an instance can have, per draw group: smooth-edged, and cut per pixel (carrot
/// fronds, toothed herbs and strawberry, weeds). Index ranges past an instance's own count collapse in the shader.
pub const CROP_LEAVES: [u32; 2] = [24, 14];
/// Within this distance a plant gets the fine leaf grid (none on the Low tier).
const CROP_NEAR: f32 = 7.0;
/// Crop instances sorted into draw groups [near smooth, near cut, far smooth, far cut]; returns the group sizes.
pub fn crops(w: &World, cam: Vec3, quality: u32, out: &mut Vec<CropI>) -> [u32; 4] {
    let near = if quality == 0 { 0.0 } else { CROP_NEAR };
    out.clear();
    let mut keyed: Vec<(usize, CropI)> = Vec::new();
    for p in &w.x.garden.plants {
        let s = &SPECIES[p.sp as usize];
        let Some(f) = crop_form(s.name) else { continue };
        let g = if s.kind == Kind::Fruit { p.bio / s.max_bio } else { p.bio / (0.7 * s.max_bio) }.clamp(0.05, 1.0);
        let pos = Vec3::new(p.x, plant_base_y(w, p), p.z);
        let lod = (pos.distance(cam) > near) as usize;
        let n = (f[0] * (0.35 + 0.65 * g)).round().max(3.0);
        let stress = if p.stage == 7 { 1.0 } else { (p.water_stress * 0.6 + p.disease * 0.7 + p.n_stress * 0.35).min(1.0) };
        let head = f[7] * ((g - 0.45) / 0.55).clamp(0.0, 1.0);
        let inst = CropI {
            a: [pos.x, pos.y, pos.z, 0.0],
            b: [n, f[1] * (0.3 + 0.7 * g.powf(0.7)), f[2], lod as f32],
            c: [f[3], f[4], f[5], f[6]],
            d: [head, f[9], stress, hsh(p.x, p.z)],
            e: [f[8], 0.0, 0.0, 0.0],
        };
        let cut = matches!(f[9] as u32, 4 | 8 | 9 | 10);
        keyed.push((lod * 2 + cut as usize, inst));
        // flower heads: closed buds as the plant comes to flower, open while it flowers
        if let (Some(ff), true) = (flower_form(s.name), (3..=5).contains(&p.stage)) {
            let open = if p.stage == 3 { 0.0 } else { 1.0 };
            let rgb = s.color.map(|c| (c.clamp(0.0, 1.0) * 255.0) as u32);
            let packed = ((rgb[0] << 16) | (rgb[1] << 8) | rgb[2]) as f32;
            let reach = f[1] * (0.3 + 0.7 * g.powf(0.7)) * 0.6;
            for k in 0..ff[0] as u32 {
                let hs = hsh(p.x + k as f32 * 1.7, p.z - k as f32);
                let (ox, oz) = if ff[0] > 1.0 { ((hs - 0.5) * 2.0 * reach, (hsh(p.z, k as f32) - 0.5) * 2.0 * reach) } else { (0.0, 0.0) };
                let stem = (s.height * ff[7] * g.powf(0.6) * (0.8 + 0.35 * hs)).max(0.05);
                let hp = pos + Vec3::new(ox, 0.0, oz);
                keyed.push((lod * 2, CropI {
                    a: [hp.x, hp.y, hp.z, packed],
                    b: [0.0, ff[2] * (0.5 + 0.5 * open), ff[4], lod as f32],
                    c: [ff[3], ff[3], ff[5], 0.0],
                    d: [1.0 - open, if ff[1] <= 1.0 { 15.0 } else { 11.0 }, stress, hs], // 15: a spike, no centre
                    e: [ff[6], ff[1], stem, 0.0],
                }));
            }
        }
    }
    // weeds: low toothed rosettes, more and bigger the longer a bed is left
    for b in &w.x.garden.beds {
        if b.inside || b.weeds < 0.15 {
            continue;
        }
        let y = if b.x0 >= 79.0 && b.x1 <= 89.5 && b.z0 >= 4.0 { 0.26 } else { 0.0 };
        for k in 0..((b.area() * b.weeds * 4.0) as usize).min(60) {
            let (px, pz) = (b.x0 + hsh(k as f32, b.x0) * (b.x1 - b.x0), b.z0 + hsh(b.z0, k as f32) * (b.z1 - b.z0));
            let lod = (Vec3::new(px, y, pz).distance(cam) > near) as usize;
            let s = 0.6 + 0.8 * b.weeds * hsh(px, k as f32);
            let inst = CropI { a: [px, y, pz, 0.0], b: [7.0, 0.11 * s, 0.38, lod as f32], c: [1.35, 0.6, 0.05, 0.3], d: [0.0, 10.0, 0.0, hsh(pz, px)], e: [0.2, 0.0, 0.0, 0.0] };
            keyed.push((lod * 2 + 1, inst));
        }
    }
    keyed.sort_by_key(|k| k.0);
    let mut n = [0u32; 4];
    for (k, i) in keyed {
        n[k] += 1;
        out.push(i);
    }
    n
}
/// Soil level under a plant: the raised beds' soil, greenhouse staging, or the ground.
fn plant_base_y(w: &World, p: &crate::garden::Plant) -> f32 {
    if w.x.garden.beds.get(p.bed as usize).is_some_and(|b| b.inside) {
        0.8
    } else if p.bed < 4 {
        0.26
    } else {
        0.0
    }
}

/// Slowly-changing props, rebuilt twice a second. Returns how many vertices are opaque: the rest (the greenhouse
/// roof vents' glass) are drawn see-through by the glass pass.
pub fn world_props(w: &World, out: &mut Vec<V>) -> usize {
    let x = &w.x;
    compost_heaps(w, out);
    // ---- plants ---- (leafy crops are drawn by the crop pass; here their fruit and everything else)
    for p in &x.garden.plants {
        let s = &SPECIES[p.sp as usize];
        let crop = crop_form(s.name).is_some();
        let g = (p.bio / s.max_bio).clamp(0.0, 1.0);
        let base = Vec3::new(p.x, plant_base_y(w, p), p.z);
        let dead = p.stage == 7;
        let leaf = if dead { [0.35, 0.27, 0.15] } else { let y = (p.water_stress * 0.5 + p.disease * 0.5).min(1.0); [0.16 + 0.3 * y, 0.38 - 0.1 * y, 0.1] };
        let lc = m(leaf, M_HEDGE);
        let h = (s.height * g.powf(0.6)).max(0.03);
        let r = (0.05 + h * 0.35).min(0.45);
        let seed = p.x * 7.0 + p.z * 3.0;
        match s.kind {
            Kind::Veg | Kind::Herb if crop => {}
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
                if !crop {
                    blob(out, base + Vec3::Y * h * 0.5, Vec3::new(r * 0.8, h * 0.5, r * 0.8), lc);
                }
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
            Kind::Annual | Kind::Perennial | Kind::Bulb | Kind::Rose if crop => {}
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
    // mulch in the beds (their weeds are crop-pass rosettes, props.rs `crops`)
    for b in &x.garden.beds {
        if b.inside {
            continue;
        }
        if b.mulch > 0.2 {
            push_aabb(out, Vec3::new(b.x0 + 0.05, 0.262, b.z0 + 0.05), Vec3::new(b.x1 - 0.05, 0.275, b.z1 - 0.05), m([0.3, 0.2, 0.12], M_WOOD));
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
        // one continuous shaggy strip over the clipped hedge: its top follows each 0.5 m segment's growth smoothly,
        // bulging out a little; leafy roughness from a small jitter and the hedge shader (no per-segment blobs)
        let leaf = m([0.15, 0.3, 0.11], M_HEDGE);
        let n = hg.grow.len();
        let at = |k: usize, y01: f32, side: f32| {
            let g = hg.grow[k.min(n - 1)];
            let x = hg.x0 + k as f32 * 0.5;
            let top = hg.top[k.min(n - 1)] + g * 0.3;
            let jit = (hsh(x, y01 + side) - 0.5) * 0.05 * (g * 4.0).min(1.0);
            let half = 0.5 + g * 0.18 * (y01 * 1.5).min(1.0) + jit;
            Vec3::new(x, top * y01 + jit, hg.z + side * half)
        };
        for k in 0..n {
            if hg.grow[k] <= 0.05 && hg.grow[(k + 1).min(n - 1)] <= 0.05 {
                continue;
            }
            // top, then each face from knee height up
            for (a, b, c, d, nr) in [
                (at(k, 1.0, -1.0), at(k + 1, 1.0, -1.0), at(k + 1, 1.0, 1.0), at(k, 1.0, 1.0), Vec3::Y),
                (at(k, 0.45, -1.0), at(k + 1, 0.45, -1.0), at(k + 1, 1.0, -1.0), at(k, 1.0, -1.0), Vec3::NEG_Z),
                (at(k + 1, 0.45, 1.0), at(k, 0.45, 1.0), at(k, 1.0, 1.0), at(k + 1, 1.0, 1.0), Vec3::Z),
            ] {
                for q in [a, b, c, a, c, d] {
                    out.push(V { p: q.to_array(), n: nr.to_array(), c: leaf });
                }
            }
        }
        for k in 0..n {
            let x0 = hg.x0 + k as f32 * 0.5;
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
        // only the opened part is a mesh; the ground (and its snow) is drawn round it
        let r = d.open_rect();
        let snowy = w.env.snow_at(d.x0 + 1.0, d.z0 + 1.0) > 1.0;
        for iz in 0..n {
            for ix in 0..n {
                let inr = |ix: usize, iz: usize| {
                    let (cx, cz) = (d.x0 + (ix as f32 + 0.5) * cs, d.z0 + (iz as f32 + 0.5) * cs);
                    cx > r[0] && cx < r[2] && cz > r[1] && cz < r[3]
                };
                let inside = inr(ix, iz);
                if !inside && !inr(ix + 1, iz) && !inr(ix, iz + 1) {
                    continue; // a cell just outside still owns the wall down to its deeper neighbour
                }
                let y = -dep(ix, iz);
                let sod = d.sod[(iz * step) * DN + ix * step];
                let col_at = |depth: f32, sod: bool| if !sod && snowy { m([0.9, 0.92, 0.95], M_RENDER) } else if !sod { m([0.2, 0.3, 0.12], M_RENDER) } else { col_at(depth, sod) };
                let p0 = Vec3::new(d.x0 + ix as f32 * cs, y + 0.003, d.z0 + iz as f32 * cs);
                if inside {
                    push_aabb(out, p0, p0 + Vec3::new(cs, 0.0005, cs), col_at(-y, sod));
                }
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
        push_aabb(out, t - Vec3::new(0.6, 0.0, 0.8), t + Vec3::new(0.6, 0.025, 0.8), m([0.1, 0.25, 0.6], M_PAINT));
        let vol = d.spoil.max(0.0);
        if vol > 0.001 {
            let r = (vol * 3.0 / std::f32::consts::PI).powf(1.0 / 3.0).clamp(0.08, 0.6);
            push_cyl(out, t + Vec3::Y * 0.025, t + Vec3::Y * (r * 0.9), r * 1.3, 0.02, 12, m([0.3, 0.21, 0.12], M_RENDER));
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
    greenhouse_vents(x.garden.gh.vents, out)
}

/// The greenhouse roof vents (three 1 m bays a slope, hinged at the ridge): aluminium frames, opened 0.45 rad when
/// the vents are open. Their glass goes last in `out`; returns where it starts.
fn greenhouse_vents(open: bool, out: &mut Vec<V>) -> usize {
    let (_, _, z0, z1) = GH;
    let zc = (z0 + z1) * 0.5;
    let alpha = ((GH_RIDGE - GH_EAVE) / (zc - z0)).atan();
    let len = 0.14 * ((zc - z0).powi(2) + (GH_RIDGE - GH_EAVE).powi(2)).sqrt();
    let ang = alpha - if open { 0.45 } else { 0.0 };
    let alu = m([0.8, 0.81, 0.82], M_METAL);
    let mut panes = vec![];
    for &vx in &GH_VENTS {
        for side in [-1.0f32, 1.0] {
            let h = |x: f32| Vec3::new(x, GH_RIDGE + 0.01, zc);
            let lo = |x: f32| h(x) + Vec3::new(0.0, -ang.sin() * len, side * ang.cos() * len);
            let (a, b, c, d) = (h(vx + 0.03), h(vx + 0.97), lo(vx + 0.97), lo(vx + 0.03));
            for (p, q) in [(a, b), (b, c), (c, d), (d, a)] {
                push_cyl(out, p, q, 0.018, 0.018, 4, alu);
            }
            panes.push((a, b, c, d));
        }
    }
    let split = out.len();
    let pane = m([0.72, 0.8, 0.8], M_GLASS);
    for (a, b, c, d) in panes {
        let n = (b - a).cross(d - a).normalize().to_array();
        for q in [a, b, c, a, c, d] {
            out.push(V { p: q.to_array(), n, c: pane });
        }
    }
    split
}

/// Heaps in the three compost bays (mesh.rs `compost_bays`): fresh material, rotting, finished, sized and coloured
/// from the heap's greens, browns and finished compost.
fn compost_heaps(w: &World, out: &mut Vec<V>) {
    let c = &w.x.garden.compost;
    let fresh = c.greens + c.browns;
    let green = if fresh > 0.0 { c.greens / fresh } else { 0.5 };
    let bays = [
        ((fresh * 0.6 / 90.0).clamp(0.1, 0.95), [0.36 - 0.1 * green, 0.29 + 0.05 * green, 0.15 - 0.03 * green]),
        ((fresh * 0.4 / 90.0).clamp(0.08, 0.9), [0.22, 0.15, 0.09]),
        ((c.done / 60.0).clamp(0.05, 0.9), [0.1, 0.07, 0.045]),
    ];
    let bay = 4.0 / 3.0;
    for (k, (h, col)) in bays.iter().enumerate() {
        let (x0, x1, z0, z1) = (95.0 + bay * k as f32 + 0.015, 95.0 + bay * (k + 1) as f32 - 0.015, 11.02, 13.99);
        // a mound on an 8 × 8 grid: flat-topped dome with lumps, piled toward the back
        let y = |u: f32, v: f32| {
            let dome = ((1.0 - u * u) * (1.0 - v * v)).max(0.0).powf(0.6) * (0.85 + 0.15 * (v + 1.0) * 0.5);
            *h * dome * (0.8 + 0.4 * hsh((u * 3.0).round() + k as f32, (v * 3.0).round()))
        };
        let at = |i: usize, j: usize| {
            let (u, v) = (i as f32 / 4.0 - 1.0, j as f32 / 4.0 - 1.0);
            Vec3::new(x0 + (u + 1.0) * 0.5 * (x1 - x0), y(u, v), z0 + (v + 1.0) * 0.5 * (z1 - z0))
        };
        let nrm = |i: usize, j: usize| {
            let (a, b) = (at(i.saturating_sub(1), j), at((i + 1).min(8), j));
            let (c, d) = (at(i, j.saturating_sub(1)), at(i, (j + 1).min(8)));
            (d - c).cross(b - a).normalize_or(Vec3::Y).to_array()
        };
        let cc = m(*col, M_SOIL);
        for j in 0..8 {
            for i in 0..8 {
                for (a, b) in [(i, j), (i + 1, j), (i + 1, j + 1), (i, j), (i + 1, j + 1), (i, j + 1)] {
                    out.push(V { p: at(a, b).to_array(), n: nrm(a, b), c: cc });
                }
            }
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

/// The rig's joint angles from the dog's smoothed animation state (life::DogAnim).
pub fn dog_pose(d: &crate::life::Dog) -> DogU {
    use std::f32::consts::PI;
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
        * glam::Mat4::from_rotation_x(roll);
    let (q0, q1) = (rig_f(10), rig_f(11));
    DogU {
        m: m.to_cols_array_2d(),
        piv,
        q: [[q0.x, q0.y, q0.z, 0.0], [q1.x, q1.y, q1.z, 0.0]],
        tint: [1.0, 1.0, 1.0, d.dirt.clamp(0.0, 1.0)], // the scan's own coat; w = dirt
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
        w.x.life.dog = Some(crate::life::Dog::new("Rex"));
        let mut v = vec![];
        world_props(&w, &mut v);
        live_props(&w, &mut v);
        mower(&mut v, &w);
        assert!(v.len() > 1000 && v.len() < 400_000, "{} verts", v.len());
        // the kitchen garden goes to the crop pass: groups add up, in order, and each plant fits its group's leaf budget
        let mut ci = vec![];
        let g = crops(&w, Vec3::new(84.5, 1.6, 9.0), 1, &mut ci);
        assert_eq!(g.iter().sum::<u32>() as usize, ci.len());
        assert!(g[0] > 10 && g[1] > 10 && g[2] + g[3] > 10, "near smooth, near cut and far plants: {g:?}");
        let mut at = 0;
        for (k, &n) in g.iter().enumerate() {
            for c in &ci[at..at + n as usize] {
                assert_eq!(c.b[3], (k >= 2) as u32 as f32, "lod flag matches its group");
                // a leaf rosette, or a flower head (no leaves: its petals and stem)
                let parts = if c.b[0] == 0.0 { c.e[1] + 1.0 } else { c.b[0] };
                assert!(parts >= 2.0 && parts <= CROP_LEAVES[k & 1] as f32, "{parts} parts in group {k}");
            }
            at += n as usize;
        }
        assert!(ci.iter().filter(|c| c.b[0] == 0.0).count() > 20, "the borders are in flower");
        let low = crops(&w, Vec3::new(84.5, 1.6, 9.0), 0, &mut ci);
        assert_eq!(low[0] + low[1], 0, "the Low tier draws every plant coarse");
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
        let mut d = crate::life::Dog::new("Rex");
        d.has_ball = true;
        let p = dog_pose(&d);
        assert!(p.m[3][0] == d.x && p.tint[..3].iter().all(|&t| (t - 1.0).abs() < 1e-6), "the scan's own coat");
        let mut b = vec![];
        dog(&mut b, &d);
        let ball = Vec3::from(b[0].p);
        assert!((ball.x - d.x - 0.55).abs() < 0.15 && ball.y > 0.4 && ball.y < 0.75, "ball in the mouth: {ball:?}");
    }
}
