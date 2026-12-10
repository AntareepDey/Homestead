//! Offline: the 700k-triangle retriever scan -> a game-ready dog.
//!   unzip Models/Dog/*.zip into a scratch dir, then:
//!   python3 -I tools/dogbake/extract.py '125_Retriver Dog Low Poly.blend' tris.f32   (Blender 5 .blend -> raw triangles)
//!   cd tools/dogbake && cargo run --release -- tris.f32 material_0_baseColor.jpeg ../.. [preview_dir]
//! Writes (paths relative to the repo root):
//!   src/assets/dog_rig.bin   the header only (pivots, bbox, counts): compiled into the wasm for the CPU-side pose
//!   web/assets/dog.bin       header + 16 B quantized vertices + LOD0 and LOD1 u16 indices (fetched at runtime)
//!   web/assets/dog_albedo.jpg, dog_normal.jpg   colour, and an object-space normal map baked from the full scan
//! The supplied material_0_normal is flat (every texel ~(127,127,254)) and the emissive is black, so neither is used.
use glam::{Vec2, Vec3};
use std::collections::HashMap;

const LOD0_TRIS: usize = 40_000; // near: enough for the face and ear silhouettes
const LOD1_TRIS: usize = 7_000; // far and shadow (seams stop it around 15k, which is fine)
const TEX: u32 = 2048; // the atlas is hundreds of tiny islands: the eyes are a few texels even at full size
const HEIGHT: f32 = 0.74; // ground to top of head, m (a golden retriever)

#[derive(Clone, Copy, Default)]
struct Vtx {
    p: Vec3,
    uv: Vec2,
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let raw = std::fs::read(&a[1]).unwrap();
    let f: Vec<f32> = raw.chunks_exact(4).map(|b| f32::from_le_bytes(b.try_into().unwrap())).collect();
    // Blender Z-up -> game Y-up; glTF-style UV (v down)
    let corners: Vec<Vtx> = f.chunks_exact(5).map(|c| Vtx { p: Vec3::new(c[0], c[2], -c[1]), uv: Vec2::new(c[3], 1.0 - c[4]) }).collect();
    println!("input tris {}", corners.len() / 3);

    // weld identical (pos, uv) corners into an indexed mesh
    let mut map: HashMap<[u32; 5], u32> = HashMap::new();
    let mut verts: Vec<Vtx> = vec![];
    let idx: Vec<u32> = corners
        .iter()
        .map(|v| {
            let k = [v.p.x.to_bits(), v.p.y.to_bits(), v.p.z.to_bits(), v.uv.x.to_bits(), v.uv.y.to_bits()];
            *map.entry(k).or_insert_with(|| {
                verts.push(*v);
                verts.len() as u32 - 1
            })
        })
        .collect();
    println!("welded verts {}", verts.len());

    // orient: long horizontal axis = body, head -> +X, ground at y=0, scaled to HEIGHT
    let (mn, mx) = bbox(&verts);
    let swap = (mx.z - mn.z) > (mx.x - mn.x);
    for v in &mut verts {
        if swap {
            v.p = Vec3::new(v.p.z, v.p.y, -v.p.x);
        }
    }
    let (mn, mx) = bbox(&verts);
    let len = mx.x - mn.x;
    // the raised tail is the tallest point: that end is the back, so turn it to -X
    let top = |lo: f32, hi: f32| verts.iter().filter(|v| v.p.x >= lo && v.p.x <= hi).map(|v| v.p.y).fold(f32::MIN, f32::max);
    let flip = top(mx.x - len * 0.25, mx.x) > top(mn.x, mn.x + len * 0.25);
    let s = HEIGHT / (mx.y - mn.y);
    let c = (mn + mx) * 0.5;
    for v in &mut verts {
        let mut q = v.p - Vec3::new(c.x, mn.y, c.z);
        if flip {
            q = Vec3::new(-q.x, q.y, -q.z);
        }
        v.p = q * s;
    }
    println!("bbox {:?} (swap {swap}, flip {flip})", bbox(&verts));
    let hi_n = smooth_normals(&verts, &idx); // the scan's own surface, for the normal-map bake
    let rig = Rig::fit(&verts);

    // LOD0: seams kept (collapsing across the AI atlas's hundreds of islands smears the texture), head prioritised
    let pos_bytes: Vec<u8> = verts.iter().flat_map(|v| v.p.to_array()).flat_map(|x| x.to_le_bytes()).collect();
    let adapter = meshopt::VertexDataAdapter::new(&pos_bytes, 12, 0).unwrap();
    let uvs: Vec<f32> = verts.iter().flat_map(|v| [v.uv.x, v.uv.y]).collect();
    let locks: Vec<meshopt::SimplifyVertex> = verts.iter().map(|v| if rig.bone(v.p).0 == 6 { meshopt::SimplifyVertex::Priority } else { meshopt::SimplifyVertex::None }).collect();
    let mut err = 0.0;
    let ib0 = meshopt::simplify_with_attributes_and_locks(&idx, &adapter, &uvs, &[0.5, 0.5], 8, &locks, LOD0_TRIS * 3, 0.05, meshopt::SimplifyOptions::Prune, Some(&mut err));
    println!("LOD0 tris {} (error {err:.4})", ib0.len() / 3);
    let ib1 = meshopt::simplify_with_attributes_and_locks(&ib0, &adapter, &uvs, &[0.5, 0.5], 8, &locks, LOD1_TRIS * 3, 0.05, meshopt::SimplifyOptions::Prune, Some(&mut err));
    println!("LOD1 tris {} (error {err:.4})", ib1.len() / 3);
    let ib0 = meshopt::optimize_vertex_cache(&ib0, verts.len());
    let ib1 = meshopt::optimize_vertex_cache(&ib1, verts.len());
    // one vertex buffer for both: LOD1 only references LOD0's vertices
    // (vertices in first-use order of LOD0, like meshopt's vertex-fetch optimisation)
    let mut remap = vec![u32::MAX; verts.len()];
    let mut lo: Vec<Vtx> = vec![];
    for &i in &ib0 {
        if remap[i as usize] == u32::MAX {
            remap[i as usize] = lo.len() as u32;
            lo.push(verts[i as usize]);
        }
    }
    let nv = lo.len();
    let ib0: Vec<u32> = ib0.iter().map(|&i| remap[i as usize]).collect();
    let ib1: Vec<u32> = ib1.iter().map(|&i| remap[i as usize]).collect();
    assert!(ib1.iter().all(|&i| i != u32::MAX));
    println!("verts {nv}");
    assert!(nv < 65536, "u16 indices: lower LOD0_TRIS");
    let normals = smooth_normals(&lo, &ib0);
    let bones: Vec<(u8, f32)> = lo.iter().map(|v| rig.bone(v.p)).collect();

    // header: u32 nv, ni0, ni1, 0; 10 pivots (vec4: 4 hips, tail root, neck, 4 knees/hocks); bbox min; bbox size
    let (mn, mx) = bbox(&lo);
    let ext = mx - mn;
    let mut out: Vec<u8> = vec![];
    for n in [nv, ib0.len(), ib1.len(), 0] {
        out.extend((n as u32).to_le_bytes());
    }
    for p in rig.piv.iter().chain([&mn, &ext]) {
        for x in [p.x, p.y, p.z, 0.0] {
            out.extend(x.to_le_bytes());
        }
    }
    let hdr = out.len();
    // vertices: u16 pos xyz (bbox-relative) + u16 rig (bone << 12 | weight * 4095), snorm8 normal + pad, unorm16 uv
    let q16 = |x: f32| (x.clamp(0.0, 1.0) * 65535.0).round() as u16;
    let q8 = |x: f32| (x.clamp(-1.0, 1.0) * 127.0).round() as i8 as u8;
    for (i, v) in lo.iter().enumerate() {
        let t = (v.p - mn) / ext;
        let (bone, w) = bones[i];
        let rig = ((bone as u16) << 12) | (w * 4095.0).round() as u16;
        for h in [q16(t.x), q16(t.y), q16(t.z), rig] {
            out.extend(h.to_le_bytes());
        }
        out.extend([q8(normals[i].x), q8(normals[i].y), q8(normals[i].z), 0]);
        assert!((0.0..=1.0).contains(&v.uv.x) && (0.0..=1.0).contains(&v.uv.y), "uv outside the atlas");
        out.extend(q16(v.uv.x).to_le_bytes());
        out.extend(q16(v.uv.y).to_le_bytes());
    }
    for ib in [&ib0, &ib1] {
        for &i in ib.iter() {
            out.extend((i as u16).to_le_bytes());
        }
        if ib.len() % 2 == 1 {
            out.extend([0, 0]);
        }
    }
    let root = std::path::Path::new(&a[3]);
    std::fs::create_dir_all(root.join("web/assets")).unwrap();
    std::fs::write(root.join("src/assets/dog_rig.bin"), &out[..hdr]).unwrap();
    std::fs::write(root.join("web/assets/dog.bin"), &out).unwrap();

    let albedo = image::open(&a[2]).unwrap().resize_exact(TEX, TEX, image::imageops::FilterType::Lanczos3).to_rgb8();
    let nmap = bake_normals(&verts, &hi_n, &idx, TEX);
    jpeg(&root.join("web/assets/dog_albedo.jpg"), &albedo, 90);
    jpeg(&root.join("web/assets/dog_normal.jpg"), &nmap, 90);
    // how much the normal map loses to JPEG
    let back = image::open(root.join("web/assets/dog_normal.jpg")).unwrap().to_rgb8();
    let (mut e, mut n) = (0.0f64, 0);
    for (p, q) in nmap.pixels().zip(back.pixels()).step_by(97) {
        let d = |p: &image::Rgb<u8>| Vec3::new(p[0] as f32, p[1] as f32, p[2] as f32) / 127.5 - 1.0;
        e += d(p).normalize_or_zero().dot(d(q).normalize_or_zero()).clamp(-1.0, 1.0).acos().to_degrees() as f64;
        n += 1;
    }
    println!("wrote {} B mesh; normal map jpeg mean error {:.2} deg", out.len(), e / n as f64);

    if let Some(pd) = a.get(4) {
        for (lod, ib) in [("lod0", &ib0), ("lod1", &ib1)] {
            let tris: Vec<[(Vec3, Vec3, Vec2, f32, f32); 3]> = ib.chunks_exact(3).map(|t| [0, 1, 2].map(|k| { let i = t[k] as usize; (lo[i].p, normals[i], lo[i].uv, bones[i].0 as f32, bones[i].1) })).collect();
            preview(&format!("{pd}/{lod}_side.png"), &tris, Some((&albedo, &back)), Vec3::Z, 1.0, Vec3::ZERO);
            preview(&format!("{pd}/{lod}_face.png"), &tris, Some((&albedo, &back)), Vec3::new(0.7, 0.15, 0.7).normalize(), 3.0, Vec3::new(0.42, 0.6, 0.0));
            if lod == "lod0" {
                preview(&format!("{pd}/rig.png"), &tris, None, Vec3::Z, 1.0, Vec3::ZERO);
                preview(&format!("{pd}/three_q.png"), &tris, Some((&albedo, &back)), Vec3::new(0.6, 0.35, 0.75).normalize(), 1.0, Vec3::ZERO);
            }
        }
    }
}

fn bbox(v: &[Vtx]) -> (Vec3, Vec3) {
    v.iter().fold((Vec3::MAX, Vec3::MIN), |(a, b), v| (a.min(v.p), b.max(v.p)))
}

fn jpeg(path: &std::path::Path, img: &image::RgbImage, q: u8) {
    let mut f = std::io::BufWriter::new(std::fs::File::create(path).unwrap());
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut f, q).encode_image(img).unwrap();
}

/// Area-weighted normals shared across uv seams (by position).
fn smooth_normals(v: &[Vtx], ib: &[u32]) -> Vec<Vec3> {
    let key = |p: Vec3| [p.x.to_bits(), p.y.to_bits(), p.z.to_bits()];
    let mut acc: HashMap<[u32; 3], Vec3> = HashMap::new();
    for t in ib.chunks_exact(3) {
        let [a, b, c] = [0, 1, 2].map(|k| v[t[k] as usize].p);
        let n = (b - a).cross(c - a);
        for p in [a, b, c] {
            *acc.entry(key(p)).or_default() += n;
        }
    }
    v.iter().map(|x| acc.get(&key(x.p)).copied().unwrap_or(Vec3::Y).normalize_or(Vec3::Y)).collect()
}

/// Object-space normal map: rasterize the full-resolution scan in uv space (both meshes share the atlas, so the
/// game mesh's uvs land on the right texels). Shading then carries the scan's detail at a fraction of the triangles;
/// object space needs no tangents, the vertex shader rotates it with the bone.
fn bake_normals(v: &[Vtx], n: &[Vec3], ib: &[u32], res: u32) -> image::RgbImage {
    let r = res as usize;
    let mut acc = vec![Vec3::ZERO; r * r];
    let mut has = vec![false; r * r];
    for t in ib.chunks_exact(3) {
        let [a, b, c] = [0, 1, 2].map(|k| v[t[k] as usize].uv * res as f32);
        let [na, nb, nc] = [0, 1, 2].map(|k| n[t[k] as usize]);
        let area = (b - a).perp_dot(c - a);
        if area.abs() < 1e-12 {
            continue;
        }
        let (lo, hi) = (a.min(b).min(c).floor().max(Vec2::ZERO), a.max(b).max(c).ceil().min(Vec2::splat(res as f32 - 1.0)));
        for y in lo.y as usize..=hi.y as usize {
            for x in lo.x as usize..=hi.x as usize {
                let p = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                let w = [(c - b).perp_dot(p - b) / area, (a - c).perp_dot(p - c) / area, (b - a).perp_dot(p - a) / area];
                if w.iter().all(|&x| x >= -1e-4) {
                    acc[y * r + x] = (na * w[0] + nb * w[1] + nc * w[2]).normalize_or_zero();
                    has[y * r + x] = true;
                }
            }
        }
    }
    // dilate into the gaps between islands so bilinear filtering and mips don't pull in garbage
    for _ in 0..8 {
        let prev = has.clone();
        let src = acc.clone();
        for y in 0..r {
            for x in 0..r {
                if prev[y * r + x] {
                    continue;
                }
                let mut s = Vec3::ZERO;
                for (dx, dy) in [(-1i32, 0i32), (1, 0), (0, -1), (0, 1), (-1, -1), (1, 1), (-1, 1), (1, -1)] {
                    let (nx, ny) = (x as i32 + dx, y as i32 + dy);
                    if nx >= 0 && ny >= 0 && (nx as usize) < r && (ny as usize) < r && prev[ny as usize * r + nx as usize] {
                        s += src[ny as usize * r + nx as usize];
                    }
                }
                if s != Vec3::ZERO {
                    acc[y * r + x] = s.normalize();
                    has[y * r + x] = true;
                }
            }
        }
    }
    image::RgbImage::from_fn(res, res, |x, y| {
        let n = if has[y as usize * r + x as usize] { acc[y as usize * r + x as usize] } else { Vec3::Y };
        image::Rgb(n.to_array().map(|c| ((c * 0.5 + 0.5) * 255.0).round() as u8))
    })
}

/// Procedural rig fitted from the shape. Bones: 0 body, 1-4 upper legs (FL FR BL BR), 5 tail, 6 head, 7-10 lower legs.
struct Rig {
    piv: [Vec3; 10], // 4 shoulders/hips, tail root, neck, 4 wrists/hocks
    leg_x: [f32; 2], // front, hind leg column centre
}
const LEG_R: [f32; 2] = [0.1, 0.14]; // half-width in x of the front / hind leg zone (the hind thigh is broad)
impl Rig {
    fn fit(v: &[Vtx]) -> Rig {
        // feet: the lowest 15% splits into 4 clusters, front/back at the middle of their x range, sides by z sign
        let low: Vec<Vec3> = v.iter().map(|v| v.p).filter(|p| p.y < HEIGHT * 0.15).collect();
        let (lx0, lx1) = low.iter().fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p.x), b.max(p.x)));
        let mid = (lx0 + lx1) * 0.5;
        let mut piv = [Vec3::ZERO; 10];
        for (k, (front, left)) in [(true, true), (true, false), (false, true), (false, false)].iter().enumerate() {
            let pts: Vec<Vec3> = low.iter().copied().filter(|p| (p.x > mid) == *front && (p.z > 0.0) == *left).collect();
            let c = pts.iter().fold(Vec3::ZERO, |a, p| a + *p) / pts.len().max(1) as f32;
            // shoulder / hip over the foot; the front wrist is low, the hind hock higher and a little behind the paw
            piv[k] = Vec3::new(c.x, HEIGHT * if *front { 0.56 } else { 0.58 }, c.z);
            piv[6 + k] = if *front { Vec3::new(c.x, HEIGHT * 0.16, c.z) } else { Vec3::new(c.x - 0.03, HEIGHT * 0.22, c.z) };
        }
        let leg_x = [(piv[0].x + piv[1].x) * 0.5, (piv[2].x + piv[3].x) * 0.5];
        // tail root at the top of the rump (the hind legs slant back, so it sits right over the hind feet); neck above the front legs
        piv[4] = Vec3::new(leg_x[1] - 0.02, HEIGHT * 0.68, 0.0);
        piv[5] = Vec3::new(leg_x[0] + 0.06, HEIGHT * 0.62, 0.0);
        println!("rig: {piv:?}");
        Rig { piv, leg_x }
    }
    /// (bone, weight): weight ramps in over a blend zone so joints bend instead of tearing.
    fn bone(&self, p: Vec3) -> (u8, f32) {
        let ss = |e0: f32, e1: f32, x: f32| {
            let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        };
        let (tail, neck) = (self.piv[4], self.piv[5]);
        if p.x < tail.x + 0.03 && p.y > tail.y - 0.06 {
            return (5, ss(tail.x + 0.03, tail.x - 0.1, p.x) * ss(tail.y - 0.06, tail.y + 0.02, p.y));
        }
        if p.x > neck.x && p.y > HEIGHT * 0.5 {
            return (6, ss(neck.x, neck.x + 0.12, p.x) * ss(HEIGHT * 0.5, HEIGHT * 0.62, p.y));
        }
        for (i, (&cx, &r)) in self.leg_x.iter().zip(&LEG_R).enumerate() {
            let hip = self.piv[i * 2];
            if (p.x - cx).abs() < r && p.y < hip.y {
                let k = i * 2 + if p.z > 0.0 { 0 } else { 1 };
                let knee = self.piv[6 + k];
                if p.y < knee.y + 0.03 {
                    // below the wrist/hock: fully on the leg, plus the lower joint fading in across it
                    return (7 + k as u8, ss(knee.y + 0.03, knee.y - 0.04, p.y));
                }
                // full weight from mid-thigh down, fading to the body at the joint; soft at the zone's front/back edge
                return (1 + k as u8, ss(hip.y - 0.04, hip.y - 0.2, p.y) * ss(r, r * 0.6, (p.x - cx).abs()));
            }
        }
        (0, 0.0)
    }
}

/// Software rasterizer for checking the bake without a GPU: orthographic, z-buffered; textured with the baked
/// normal map lighting, or rig colours. `zoom`/`at` frame close-ups.
fn preview(path: &str, tris: &[[(Vec3, Vec3, Vec2, f32, f32); 3]], tex: Option<(&image::RgbImage, &image::RgbImage)>, view: Vec3, zoom: f32, at: Vec3) {
    let (w, h) = (640usize, 480usize);
    let r = Vec3::Y.cross(view).normalize();
    let u = view.cross(r);
    let k = 520.0 * zoom;
    let c0 = if at == Vec3::ZERO { Vec3::new(0.0, 0.25, 0.0) } else { at };
    let proj = |p: Vec3| Vec3::new(w as f32 * 0.5 + (p - c0).dot(r) * k, h as f32 * 0.5 - (p - c0).dot(u) * k, p.dot(view));
    let mut img = image::RgbImage::from_pixel(w as u32, h as u32, image::Rgb([40, 44, 52]));
    let mut z = vec![f32::MIN; w * h];
    let light = Vec3::new(0.4, 0.8, 0.45).normalize();
    let pal = [[200, 200, 200], [230, 60, 60], [60, 200, 60], [60, 90, 230], [230, 200, 40], [200, 60, 220], [40, 220, 220], [150, 30, 30], [30, 110, 30], [30, 50, 140], [140, 120, 20]];
    let fetch = |t: &image::RgbImage, uv: Vec2| *t.get_pixel(((uv.x * t.width() as f32) as u32).min(t.width() - 1), ((uv.y * t.height() as f32) as u32).min(t.height() - 1));
    for t in tris {
        let s = t.map(|v| proj(v.0));
        let (x0, x1) = (s.iter().map(|p| p.x).fold(f32::MAX, f32::min).max(0.0) as usize, (s.iter().map(|p| p.x).fold(f32::MIN, f32::max).max(0.0) as usize).min(w - 1));
        let (y0, y1) = (s.iter().map(|p| p.y).fold(f32::MAX, f32::min).max(0.0) as usize, (s.iter().map(|p| p.y).fold(f32::MIN, f32::max).max(0.0) as usize).min(h - 1));
        let area = (s[1].x - s[0].x) * (s[2].y - s[0].y) - (s[2].x - s[0].x) * (s[1].y - s[0].y);
        if area.abs() < 1e-9 {
            continue;
        }
        for y in y0..=y1 {
            for x in x0..=x1 {
                let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                let e = |a: Vec3, b: Vec3| (b.x - a.x) * (py - a.y) - (px - a.x) * (b.y - a.y);
                let b = [e(s[1], s[2]) / area, e(s[2], s[0]) / area, e(s[0], s[1]) / area];
                if b.iter().any(|&v| v < 0.0) {
                    continue;
                }
                let d = b[0] * s[0].z + b[1] * s[1].z + b[2] * s[2].z;
                if d <= z[y * w + x] {
                    continue;
                }
                z[y * w + x] = d;
                let uv = t[0].2 * b[0] + t[1].2 * b[1] + t[2].2 * b[2];
                let c = match tex {
                    Some((alb, nm)) => {
                        let q = fetch(nm, uv);
                        let n = (Vec3::new(q[0] as f32, q[1] as f32, q[2] as f32) / 127.5 - 1.0).normalize_or_zero();
                        let l = 0.3 + 0.7 * n.dot(light).max(0.0);
                        fetch(alb, uv).0.map(|c| (c as f32 * l) as u8)
                    }
                    None => {
                        let l = 0.3 + 0.7 * (t[0].4 + t[1].4 + t[2].4) / 3.0;
                        pal[t[0].3 as usize].map(|c: u8| (c as f32 * l) as u8)
                    }
                };
                img.put_pixel(x as u32, y as u32, image::Rgb(c));
            }
        }
    }
    img.save(path).unwrap();
}
