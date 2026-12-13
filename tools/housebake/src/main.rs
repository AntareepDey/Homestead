//! Offline: the American_House_00 3ds Max OBJ (78k tris, mm, Y up, 4K tiling PBR textures) -> a game-ready house.
//!   unzip Models/House/Textures.zip into a scratch dir, then:
//!   cd tools/housebake && cargo run --release -- ../../Models/House/American_House_00.obj <texture dir> ../.. [preview dir]
//! Writes (paths relative to the repo root):
//!   web/assets/house.bin          header + 20 B quantized vertices + LOD0 (full) and LOD1 (shadow) indices
//!   web/assets/house_albedo.jpg   6 tiling layers stacked vertically (TEX x 6 TEX), sRGB colour
//!   web/assets/house_normal.jpg   same layout: R,G = tangent-space normal (OpenGL, +Y up), B = roughness
//! The game places the model with the same transform (`to_game`) and decodes positions with the same box
//! (QMIN/QEXT, mirrored in shaders/scene.wgsl HOUSE_MIN/HOUSE_EXT). Curtains are dropped: the glass is drawn
//! opaque with interior mapping, so nothing behind it is ever seen.
use glam::{Vec2, Vec3};
use std::collections::HashMap;

/// Model -> game placement: the front (+z) faces the street (-x); the garage doors (model x -7.78..-1.9)
/// centre on the driveway (z 4..12), and the garage front wall (model z 9.6) stands at x = 20.
const X0: f32 = 29.6;
const Z0: f32 = 12.85;
/// Quantization box in game space (u16 per axis: 0.4 mm steps). Must match scene.wgsl.
const QMIN: Vec3 = Vec3::new(18.0, -0.5, -1.0);
const QEXT: Vec3 = Vec3::new(24.0, 13.0, 28.0);
const TEX: u32 = 1024;
const LOD1_TRIS: usize = 22_000; // shadow LOD: the cascades' texels are ~2-8 cm, so trims and railings can go

fn to_game(p: Vec3) -> Vec3 {
    Vec3::new(X0 - p.z, p.y, p.x + Z0)
}
fn rot(n: Vec3) -> Vec3 {
    Vec3::new(-n.z, n.y, n.x)
}

/// House material ids (vertex attribute; scene.wgsl `house_mat`). Curtains -> None (dropped).
fn mat_id(name: &str) -> Option<u16> {
    Some(match name {
        "Stone" => 0,
        "White_Paint" => 1,
        "Aluminium_White" => 2, // standing-seam porch roofs: light metal
        "Roof" => 3,
        "Glass_Main" => 4,
        "Glass_Frosted" => 5,
        "Siding_Facade_Additional" => 6,
        "Wood" => 7,
        "Aluminium_Black" => 8, // flashing, gutters, caps: dark metal
        "Siding_Facade_Main" => 9,
        "Concrete" => 10,
        "Plastic_Black" => 11, // window frames
        _ => return None,
    })
}

struct Obj {
    mats: Vec<String>,
    tris: Vec<[(Vec3, Vec2, Vec3); 3]>,
    tmat: Vec<u16>,
}

fn load_obj(path: &str) -> Obj {
    let text = std::fs::read_to_string(path).unwrap();
    let (mut p, mut t, mut n) = (vec![], vec![], vec![]);
    let mut o = Obj { mats: vec![], tris: vec![], tmat: vec![] };
    let mut cur = 0u16;
    for line in text.lines() {
        let mut it = line.split_whitespace();
        let f = |it: &mut std::str::SplitWhitespace| it.next().unwrap().parse::<f32>().unwrap();
        match it.next() {
            Some("v") => p.push(Vec3::new(f(&mut it), f(&mut it), f(&mut it)) * 0.001), // mm -> m
            Some("vt") => t.push(Vec2::new(f(&mut it), f(&mut it))),
            Some("vn") => n.push(Vec3::new(f(&mut it), f(&mut it), f(&mut it))),
            Some("usemtl") => {
                let m = it.next().unwrap().to_string();
                cur = o.mats.iter().position(|x| *x == m).unwrap_or_else(|| {
                    o.mats.push(m);
                    o.mats.len() - 1
                }) as u16;
            }
            Some("f") => {
                let c: Vec<(Vec3, Vec2, Vec3)> = it
                    .map(|s| {
                        let mut k = s.split('/').map(|x| x.parse::<i64>().ok());
                        let ix = |i: Option<Option<i64>>, len: usize| i.flatten().map(|i| if i < 0 { (len as i64 + i) as usize } else { i as usize - 1 });
                        let (pi, ti, ni) = (ix(k.next(), p.len()).unwrap(), ix(k.next(), t.len()), ix(k.next(), n.len()));
                        (p[pi], ti.map(|i| t[i]).unwrap_or_default(), ni.map(|i| n[i]).unwrap_or(Vec3::ZERO))
                    })
                    .collect();
                for k in 1..c.len() - 1 {
                    o.tris.push([c[0], c[k], c[k + 1]]);
                    o.tmat.push(cur);
                }
            }
            _ => {}
        }
    }
    o
}

#[derive(Clone, Copy)]
struct Vtx {
    p: Vec3,
    n: Vec3,
    uv: Vec2,
    m: u16,
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let o = load_obj(&a[1]);
    let tex_dir = std::path::Path::new(&a[2]);
    let root = std::path::Path::new(&a[3]);
    println!("input tris {}", o.tris.len());

    // game space, material ids, winding agreeing with the authored normals (front faces CCW for back-face culling)
    let mut corners: Vec<Vtx> = vec![];
    let (mut flipped, mut dropped) = (0, 0);
    for (t, &mi) in o.tris.iter().zip(&o.tmat) {
        let Some(m) = mat_id(&o.mats[mi as usize]) else {
            dropped += 1;
            continue;
        };
        let mut v = t.map(|(p, uv, n)| Vtx { p: to_game(p), n: rot(n).normalize_or_zero(), uv, m });
        let g = (v[1].p - v[0].p).cross(v[2].p - v[0].p);
        if g.length_squared() < 1e-14 {
            dropped += 1;
            continue;
        }
        let gn = g.normalize();
        for c in v.iter_mut() {
            if c.n == Vec3::ZERO {
                c.n = gn;
            }
        }
        if gn.dot(v[0].n + v[1].n + v[2].n) < 0.0 {
            v.swap(1, 2);
            flipped += 1;
        }
        corners.extend(v);
    }
    println!("kept tris {} (dropped {dropped} curtain/degenerate, re-wound {flipped})", corners.len() / 3);

    // weld identical corners (position, quantized normal, uv, material) into an indexed mesh
    let q8 = |x: f32| (x.clamp(-1.0, 1.0) * 127.0).round() as i8;
    let mut map: HashMap<(u32, u32, u32, [i8; 3], u32, u32, u16), u32> = HashMap::new();
    let mut verts: Vec<Vtx> = vec![];
    let idx: Vec<u32> = corners
        .iter()
        .map(|v| {
            let k = (v.p.x.to_bits(), v.p.y.to_bits(), v.p.z.to_bits(), [q8(v.n.x), q8(v.n.y), q8(v.n.z)], v.uv.x.to_bits(), v.uv.y.to_bits(), v.m);
            *map.entry(k).or_insert_with(|| {
                verts.push(*v);
                verts.len() as u32 - 1
            })
        })
        .collect();
    // drop faces no camera can see (inner wall skins, partitions, floor slabs): the glass is opaque in game
    let vis = visible_tris(&verts, &idx);
    let idx: Vec<u32> = idx.chunks_exact(3).zip(&vis).filter(|(_, v)| **v).flat_map(|(t, _)| t.iter().copied()).collect();
    let mut used = vec![u32::MAX; verts.len()];
    let mut kept: Vec<Vtx> = vec![];
    let idx: Vec<u32> = idx
        .iter()
        .map(|&i| {
            if used[i as usize] == u32::MAX {
                used[i as usize] = kept.len() as u32;
                kept.push(verts[i as usize]);
            }
            used[i as usize]
        })
        .collect();
    let verts = kept;
    let (mn, mx) = verts.iter().fold((Vec3::MAX, Vec3::MIN), |(a, b), v| (a.min(v.p), b.max(v.p)));
    println!("visible tris {}  verts {}  bbox {mn:?} .. {mx:?}", idx.len() / 3, verts.len());
    assert!(mn.cmpge(QMIN).all() && mx.cmple(QMIN + QEXT).all(), "house outside the quantization box");

    // LOD0: vertex cache, then overdraw (outer walls before the inner faces behind them), then fetch order
    let pos_bytes: Vec<u8> = verts.iter().flat_map(|v| v.p.to_array()).flat_map(|x| x.to_le_bytes()).collect();
    let adapter = meshopt::VertexDataAdapter::new(&pos_bytes, 12, 0).unwrap();
    let mut ib0 = meshopt::optimize_vertex_cache(&idx, verts.len());
    meshopt::optimize_overdraw_in_place(&mut ib0, &adapter, 1.05);
    // LOD1 (shadows only): weld by position so material/uv seams don't block collapses, then simplify hard
    let mut pmap: HashMap<[u32; 3], u32> = HashMap::new();
    let rep: Vec<u32> = verts.iter().enumerate().map(|(i, v)| *pmap.entry([v.p.x.to_bits(), v.p.y.to_bits(), v.p.z.to_bits()]).or_insert(i as u32)).collect();
    let pidx: Vec<u32> = ib0.iter().map(|&i| rep[i as usize]).collect();
    let mut err = 0.0;
    let ib1 = meshopt::simplify_sloppy(&pidx, &adapter, LOD1_TRIS * 3, 0.006, Some(&mut err));
    println!("LOD1 tris {} (error {:.3} m)", ib1.len() / 3, err * (mx - mn).max_element());
    let ib1 = meshopt::optimize_vertex_cache(&ib1, verts.len());
    // one vertex buffer in LOD0 first-use order (LOD1 only uses LOD0's vertices)
    let mut remap = vec![u32::MAX; verts.len()];
    let mut lo: Vec<Vtx> = vec![];
    for &i in &ib0 {
        if remap[i as usize] == u32::MAX {
            remap[i as usize] = lo.len() as u32;
            lo.push(verts[i as usize]);
        }
    }
    let ib0: Vec<u32> = ib0.iter().map(|&i| remap[i as usize]).collect();
    let ib1: Vec<u32> = ib1.iter().map(|&i| remap[i as usize]).collect();
    assert!(ib1.iter().all(|&i| i != u32::MAX));
    let nv = lo.len();
    let wide = nv > 65535;
    println!("verts {nv}  LOD0 tris {}  indices {}", ib0.len() / 3, if wide { "u32" } else { "u16" });

    // header: u32 nv, ni0, ni1, index bytes (2|4)
    // vertex (20 B): u16 x,y,z in QMIN..QMIN+QEXT, u16 material | snorm8 normal xyz, pad | f32 u, v (tiling, unbounded)
    let mut out: Vec<u8> = vec![];
    for n in [nv, ib0.len(), ib1.len(), if wide { 4 } else { 2 }] {
        out.extend((n as u32).to_le_bytes());
    }
    let q16 = |x: f32| (x.clamp(0.0, 1.0) * 65535.0).round() as u16;
    for v in &lo {
        let t = (v.p - QMIN) / QEXT;
        for h in [q16(t.x), q16(t.y), q16(t.z), v.m] {
            out.extend(h.to_le_bytes());
        }
        out.extend([q8(v.n.x) as u8, q8(v.n.y) as u8, q8(v.n.z) as u8, 0]);
        out.extend(v.uv.x.to_le_bytes());
        out.extend(v.uv.y.to_le_bytes());
    }
    for ib in [&ib0, &ib1] {
        for &i in ib.iter() {
            if wide {
                out.extend(i.to_le_bytes());
            } else {
                out.extend((i as u16).to_le_bytes());
            }
        }
        if !wide && ib.len() % 2 == 1 {
            out.extend([0, 0]);
        }
    }
    std::fs::create_dir_all(root.join("web/assets")).unwrap();
    std::fs::write(root.join("web/assets/house.bin"), &out).unwrap();
    println!("wrote house.bin {} B", out.len());

    // ---------- textures: 6 tiling layers ----------
    let t = |n: &str| tex_dir.join(n);
    let gl = normal_convention(&t("roof_normal_4k.jpg"), &t("roof_displacement_4k.jpg"), &t("sandstone_normal_4k.jpg"), &t("sandstone_bump_4k.jpg"));
    let layers: [Layer; 6] = [
        Layer { diff: Some("sandstone_diff_4k.jpg"), ao: Some("sandstone_ao_4k.jpg"), normal: Some("sandstone_normal_4k.jpg"), rough: Rough::Const(0.88), height: None },
        Layer { diff: Some("roof_diff_4k.png"), ao: None, normal: Some("roof_normal_4k.jpg"), rough: Rough::FromSpec("roof_specular_4k.jpg"), height: None },
        Layer { diff: Some("wood_diff_4k.png"), ao: None, normal: Some("wood_normal_4k.png"), rough: Rough::Map("wood_roughness_4k.png"), height: None },
        Layer { diff: Some("metal_diff_4k.png"), ao: None, normal: Some("metal_normal_4k.png"), rough: Rough::Map("metal_roughness_4k.png"), height: None },
        Layer { diff: Some("concrete_diff_4k.jpg"), ao: Some("concrete_ao_4k.jpg"), normal: Some("concrete_normal_4k.jpg"), rough: Rough::Map("concrete_roughness_4k.jpg"), height: None },
        Layer { diff: None, ao: None, normal: None, rough: Rough::Const(0.62), height: Some("siding_displacement_512.jpg") }, // painted lap boards
    ];
    let mut alb = image::RgbImage::new(TEX, TEX * layers.len() as u32);
    let mut nrm = image::RgbImage::new(TEX, TEX * layers.len() as u32);
    for (li, l) in layers.iter().enumerate() {
        let (ca, cn) = l.bake(tex_dir, gl);
        image::imageops::replace(&mut alb, &ca, 0, li as i64 * TEX as i64);
        image::imageops::replace(&mut nrm, &cn, 0, li as i64 * TEX as i64);
        println!("layer {li} baked");
    }
    jpeg(&root.join("web/assets/house_albedo.jpg"), &alb, 88);
    jpeg(&root.join("web/assets/house_normal.jpg"), &nrm, 92);
    let back = image::open(root.join("web/assets/house_normal.jpg")).unwrap().to_rgb8();
    let (mut e, mut n) = (0.0f64, 0);
    for (p, q) in nrm.pixels().zip(back.pixels()).step_by(97) {
        let d = |p: &image::Rgb<u8>| {
            let (x, y) = (p[0] as f32 / 127.5 - 1.0, p[1] as f32 / 127.5 - 1.0);
            Vec3::new(x, y, (1.0 - x * x - y * y).max(0.0).sqrt())
        };
        e += d(p).normalize_or_zero().dot(d(q).normalize_or_zero()).clamp(-1.0, 1.0).acos().to_degrees() as f64;
        n += 1;
    }
    println!("normal atlas jpeg mean error {:.2} deg", e / n as f64);

    if let Some(pd) = a.get(4) {
        let albr = image::open(root.join("web/assets/house_albedo.jpg")).unwrap().to_rgb8();
        for (name, view, zoom, at) in [
            ("front_q", Vec3::new(-0.75, 0.35, -0.55), 1.0, Vec3::new(29.0, 4.0, 12.5)),
            ("back_q", Vec3::new(0.7, 0.4, 0.6), 1.0, Vec3::new(29.0, 4.0, 12.5)),
            ("porch", Vec3::new(-0.8, 0.2, 0.3), 3.0, Vec3::new(22.0, 2.0, 20.0)),
            ("garage", Vec3::new(-0.9, 0.15, -0.3), 3.0, Vec3::new(20.0, 1.6, 8.0)),
        ] {
            preview(&format!("{pd}/{name}.png"), &lo, &ib0, &albr, &back, view.normalize(), zoom, at);
        }
        preview(&format!("{pd}/lod1.png"), &lo, &ib1, &albr, &back, Vec3::new(-0.75, 0.35, -0.55).normalize(), 1.0, Vec3::new(29.0, 4.0, 12.5));
    }
}

enum Rough {
    Const(f32),
    Map(&'static str),
    FromSpec(&'static str),
}
struct Layer {
    diff: Option<&'static str>,
    ao: Option<&'static str>,
    normal: Option<&'static str>,
    rough: Rough,
    height: Option<&'static str>,
}
fn load(dir: &std::path::Path, n: &str) -> image::DynamicImage {
    image::open(dir.join(n)).unwrap_or_else(|e| panic!("{n}: {e}"))
}
fn down(img: &image::DynamicImage) -> image::RgbImage {
    img.resize_exact(TEX, TEX, image::imageops::FilterType::Lanczos3).to_rgb8()
}
impl Layer {
    /// (albedo, normal-xy + roughness) at TEX x TEX, normals converted to OpenGL convention.
    fn bake(&self, dir: &std::path::Path, gl: bool) -> (image::RgbImage, image::RgbImage) {
        let mut alb = match self.diff {
            Some(d) => down(&load(dir, d)),
            None => image::RgbImage::from_pixel(TEX, TEX, image::Rgb([235, 235, 235])),
        };
        if let Some(ao) = self.ao {
            let ao = down(&load(dir, ao));
            for (p, q) in alb.pixels_mut().zip(ao.pixels()) {
                let k = 0.55 + 0.45 * q[0] as f32 / 255.0; // keep the crevices, not a second full AO pass
                *p = image::Rgb(p.0.map(|c| (c as f32 * k) as u8));
            }
        }
        let rough: Vec<f32> = match self.rough {
            Rough::Const(r) => vec![r; (TEX * TEX) as usize],
            Rough::Map(m) => down(&load(dir, m)).pixels().map(|p| p[0] as f32 / 255.0).collect(),
            Rough::FromSpec(m) => down(&load(dir, m)).pixels().map(|p| 0.95 - 0.55 * (p[0] as f32 / 255.0)).collect(),
        };
        let normals: Vec<Vec3> = if let Some(nm) = self.normal {
            down(&load(dir, nm))
                .pixels()
                .map(|p| {
                    let v = Vec3::new(p[0] as f32 / 127.5 - 1.0, p[1] as f32 / 127.5 - 1.0, p[2] as f32 / 127.5 - 1.0);
                    let v = if gl { v } else { Vec3::new(v.x, -v.y, v.z) };
                    v.normalize_or(Vec3::Z)
                })
                .collect()
        } else if let Some(h) = self.height {
            // painted boards: normal from the height tile (row 0 = top; OpenGL +y = up = -row)
            let img = load(dir, h).resize_exact(TEX, TEX, image::imageops::FilterType::CatmullRom).to_luma8();
            let hf = |x: i32, y: i32| img.get_pixel(x.rem_euclid(TEX as i32) as u32, y.rem_euclid(TEX as i32) as u32)[0] as f32 / 255.0;
            let k = 6.0;
            (0..TEX * TEX)
                .map(|i| {
                    let (x, y) = ((i % TEX) as i32, (i / TEX) as i32);
                    let dx = (hf(x + 1, y) - hf(x - 1, y)) * 0.5;
                    let drow = (hf(x, y + 1) - hf(x, y - 1)) * 0.5;
                    Vec3::new(-dx * k, drow * k, 1.0).normalize()
                })
                .collect()
        } else {
            vec![Vec3::Z; (TEX * TEX) as usize]
        };
        let nrm = image::RgbImage::from_fn(TEX, TEX, |x, y| {
            let i = (y * TEX + x) as usize;
            let n = normals[i];
            image::Rgb([((n.x * 0.5 + 0.5) * 255.0).round() as u8, ((n.y * 0.5 + 0.5) * 255.0).round() as u8, (rough[i].clamp(0.0, 1.0) * 255.0).round() as u8])
        });
        (alb, nrm)
    }
}

/// Is the supplied normal map OpenGL (+Y up)? For a height field h, an OpenGL map has
/// G - 0.5 ~ +dh/drow and R - 0.5 ~ -dh/dcol; DirectX flips G. Checked against the roof and sandstone heights.
fn normal_convention(rn: &std::path::Path, rh: &std::path::Path, sn: &std::path::Path, sh: &std::path::Path) -> bool {
    let mut votes = 0.0f64;
    for (n, h) in [(rn, rh), (sn, sh)] {
        let n = image::open(n).unwrap().resize_exact(512, 512, image::imageops::FilterType::Triangle).to_rgb8();
        let h = image::open(h).unwrap().resize_exact(512, 512, image::imageops::FilterType::Triangle).to_luma8();
        let (mut cg, mut cr) = (0.0f64, 0.0f64);
        for y in 1..511u32 {
            for x in 1..511u32 {
                let drow = h.get_pixel(x, y + 1)[0] as f64 - h.get_pixel(x, y - 1)[0] as f64;
                let dcol = h.get_pixel(x + 1, y)[0] as f64 - h.get_pixel(x - 1, y)[0] as f64;
                let p = n.get_pixel(x, y);
                cg += (p[1] as f64 - 127.5) * drow;
                cr += -(p[0] as f64 - 127.5) * dcol;
            }
        }
        println!("normal convention check: G·dh/drow {cg:.3e} (R check {cr:.3e}, should be > 0)");
        votes += cg.signum();
    }
    let gl = votes >= 0.0;
    println!("normal maps are {}", if gl { "OpenGL" } else { "DirectX (converted)" });
    gl
}

fn jpeg(path: &std::path::Path, img: &image::RgbImage, q: u8) {
    let mut f = std::io::BufWriter::new(std::fs::File::create(path).unwrap());
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut f, q).encode_image(img).unwrap();
}

/// Flat tint per material (sRGB) and texture layer for the preview; mirrors scene.wgsl house_mat.
fn tint(m: u16) -> ([f32; 3], i32) {
    match m {
        0 => ([1.0; 3], 0),
        1 => ([0.88, 0.88, 0.86], -1),
        2 => ([0.62, 0.64, 0.66], -1),
        3 => ([1.0; 3], 1),
        4 | 5 => ([0.1, 0.13, 0.16], -1),
        6 | 9 => ([0.62, 0.65, 0.56], 5),
        7 => ([1.0; 3], 2),
        8 => ([1.0; 3], 3),
        10 => ([1.0; 3], 4),
        _ => ([0.06, 0.06, 0.06], -1),
    }
}

/// Software rasterizer to check the bake without a GPU: orthographic, z-buffered, back-face culled,
/// textured and normal-mapped with a per-triangle tangent frame.
#[allow(clippy::too_many_arguments)]
fn preview(path: &str, v: &[Vtx], ib: &[u32], alb: &image::RgbImage, nrm: &image::RgbImage, view: Vec3, zoom: f32, at: Vec3) {
    let (w, h) = (1000usize, 700usize);
    let r = Vec3::Y.cross(view).normalize();
    let u = view.cross(r);
    let k = 30.0 * zoom;
    let proj = |p: Vec3| Vec3::new(w as f32 * 0.5 + (p - at).dot(r) * k, h as f32 * 0.5 - (p - at).dot(u) * k, p.dot(view));
    let mut img = image::RgbImage::from_pixel(w as u32, h as u32, image::Rgb([150, 180, 215]));
    let mut z = vec![f32::MIN; w * h];
    let light = Vec3::new(-0.5, 0.75, -0.45).normalize();
    let fetch = |t: &image::RgbImage, layer: i32, uv: Vec2| {
        let fx = uv.x.rem_euclid(1.0);
        let fy = (1.0 - uv.y).rem_euclid(1.0); // OBJ v is up; image rows go down
        *t.get_pixel(((fx * TEX as f32) as u32).min(TEX - 1), layer as u32 * TEX + ((fy * TEX as f32) as u32).min(TEX - 1))
    };
    let mut culled = 0usize;
    for t in ib.chunks_exact(3) {
        let tv = [0, 1, 2].map(|i| v[t[i] as usize]);
        let s = tv.map(|q| proj(q.p));
        let area = (s[1].x - s[0].x) * (s[2].y - s[0].y) - (s[2].x - s[0].x) * (s[1].y - s[0].y);
        if area >= 0.0 {
            culled += 1;
            continue; // screen y points down, so a world-CCW front face has negative area here
        }
        let (x0, x1) = (s.iter().map(|p| p.x).fold(f32::MAX, f32::min).max(0.0) as usize, (s.iter().map(|p| p.x).fold(f32::MIN, f32::max).max(0.0) as usize).min(w - 1));
        let (y0, y1) = (s.iter().map(|p| p.y).fold(f32::MAX, f32::min).max(0.0) as usize, (s.iter().map(|p| p.y).fold(f32::MIN, f32::max).max(0.0) as usize).min(h - 1));
        let (e1, e2) = (tv[1].p - tv[0].p, tv[2].p - tv[0].p);
        let (d1, d2) = (tv[1].uv - tv[0].uv, tv[2].uv - tv[0].uv);
        let det = d1.x * d2.y - d2.x * d1.y;
        let (tg, bt) = if det.abs() > 1e-12 { ((e1 * d2.y - e2 * d1.y) / det, (e2 * d1.x - e1 * d2.x) / det) } else { (Vec3::X, Vec3::Y) };
        let (tint, layer) = tint(tv[0].m);
        for y in y0..=y1 {
            for x in x0..=x1 {
                let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                let e = |a: Vec3, b: Vec3| (b.x - a.x) * (py - a.y) - (px - a.x) * (b.y - a.y);
                let b = [e(s[1], s[2]) / area, e(s[2], s[0]) / area, e(s[0], s[1]) / area];
                if b.iter().any(|&q| q < 0.0) {
                    continue;
                }
                let d = b[0] * s[0].z + b[1] * s[1].z + b[2] * s[2].z;
                if d <= z[y * w + x] {
                    continue;
                }
                z[y * w + x] = d;
                let uv = tv[0].uv * b[0] + tv[1].uv * b[1] + tv[2].uv * b[2];
                let n0 = (tv[0].n * b[0] + tv[1].n * b[1] + tv[2].n * b[2]).normalize_or_zero();
                let (base, n) = if layer >= 0 {
                    let a = fetch(alb, layer, uv);
                    let q = fetch(nrm, layer, uv);
                    let (tx, ty) = (q[0] as f32 / 127.5 - 1.0, q[1] as f32 / 127.5 - 1.0);
                    let tz = (1.0 - tx * tx - ty * ty).max(0.0).sqrt();
                    let nn = (tg.normalize_or_zero() * tx + bt.normalize_or_zero() * ty + n0 * tz).normalize_or(n0);
                    ([a[0] as f32 / 255.0 * tint[0], a[1] as f32 / 255.0 * tint[1], a[2] as f32 / 255.0 * tint[2]], nn)
                } else {
                    (tint, n0)
                };
                let l = 0.35 + 0.65 * n.dot(light).max(0.0);
                img.put_pixel(x as u32, y as u32, image::Rgb(base.map(|c| (c * l * 255.0).min(255.0) as u8)));
            }
        }
    }
    println!("{path}: {culled} back faces culled of {}", ib.len() / 3);
    img.save(path).unwrap();
}

/// Footprints the player can't stand in (the game's collision proxies, sim.rs BOXES): cameras inside them would
/// see the interior.
const SOLID: [(f32, f32, f32, f32); 7] = [
    (19.9, 3.9, 27.9, 12.7),  // garage
    (19.9, 11.9, 24.5, 17.7), // front bay
    (24.3, 6.9, 33.1, 24.4),  // main house
    (32.9, 19.6, 37.9, 24.4), // rear bay
    (32.9, 7.4, 39.1, 19.8),  // back porch
    (20.7, 17.5, 24.5, 24.2), // front porch and steps
    (26.1, 24.2, 27.8, 25.1), // south chimney
];

/// Which triangles any in-game camera can see (back faces culled, opaque everything): orthographic views from
/// the upper hemisphere and the horizon, plus 5-face cube maps from walkable eye points around the house.
/// Tiny triangles are also kept when their centroid passes the depth test, so trim details survive.
fn visible_tris(v: &[Vtx], ib: &[u32]) -> Vec<bool> {
    use rayon::prelude::*;
    let tris: Vec<[Vec3; 3]> = ib.chunks_exact(3).map(|t| [v[t[0] as usize].p, v[t[1] as usize].p, v[t[2] as usize].p]).collect();
    let c = Vec3::new(29.6, 5.0, 12.85);
    // camera: world -> (screen x, screen y, depth) or None (behind the near plane)
    enum Cam {
        Ortho { r: Vec3, u: Vec3, f: Vec3, k: f32 },
        Persp { eye: Vec3, r: Vec3, u: Vec3, f: Vec3 },
    }
    let mut cams: Vec<(Cam, usize)> = vec![];
    let n_dir = 220;
    for i in 0..n_dir {
        // Fibonacci sphere, keep everything from just below the horizon upward
        let y = 1.0 - 2.0 * (i as f32 + 0.5) / n_dir as f32;
        if y < -0.15 {
            continue;
        }
        let r0 = (1.0 - y * y).sqrt();
        let th = i as f32 * 2.399_963;
        let f = -Vec3::new(r0 * th.cos(), y, r0 * th.sin()); // looking toward the house
        let up = if f.y.abs() > 0.95 { Vec3::Z } else { Vec3::Y };
        let r = f.cross(up).normalize();
        let u = r.cross(f);
        cams.push((Cam::Ortho { r, u, f, k: 2048.0 / 36.0 }, 2048));
    }
    let mut eyes = vec![];
    let mut x = 14.0;
    while x <= 46.0 {
        let mut z = -3.0;
        while z <= 31.0 {
            let inside = SOLID.iter().any(|&(x0, z0, x1, z1)| x > x0 - 0.3 && x < x1 + 0.3 && z > z0 - 0.3 && z < z1 + 0.3);
            let near = x > 17.0 && x < 42.0 && z > -0.5 && z < 27.5;
            if !inside {
                for h in [1.0f32, 1.7, 3.2] {
                    if near || h == 1.7 {
                        eyes.push(Vec3::new(x, h, z));
                    }
                }
            }
            z += 1.5;
        }
        x += 1.5;
    }
    for &eye in &eyes {
        for f in [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z, Vec3::Y] {
            let up = if f.y.abs() > 0.5 { Vec3::Z } else { Vec3::Y };
            let r = f.cross(up).normalize();
            let u = r.cross(f);
            cams.push((Cam::Persp { eye, r, u, f }, 384));
        }
    }
    println!("visibility: {} views ({} eye points)", cams.len(), eyes.len());
    let masks: Vec<Vec<bool>> = cams
        .par_iter()
        .map(|(cam, res)| {
            let res = *res;
            let proj = |p: Vec3| -> Option<Vec3> {
                match cam {
                    Cam::Ortho { r, u, f, k } => {
                        let q = p - c;
                        Some(Vec3::new(res as f32 * 0.5 + q.dot(*r) * k, res as f32 * 0.5 - q.dot(*u) * k, -q.dot(*f)))
                    }
                    Cam::Persp { eye, r, u, f } => {
                        let q = p - *eye;
                        let d = q.dot(*f);
                        if d < 0.05 {
                            return None;
                        }
                        // 90 degree fov, slightly wider so cube faces overlap
                        let s = res as f32 * 0.5 / 1.05;
                        Some(Vec3::new(res as f32 * 0.5 + q.dot(*r) / d * s, res as f32 * 0.5 - q.dot(*u) / d * s, -d))
                    }
                }
            };
            let mut zb = vec![f32::MIN; res * res];
            let mut id = vec![u32::MAX; res * res];
            let mut scr: Vec<Option<[Vec3; 3]>> = Vec::with_capacity(tris.len());
            for (ti, t) in tris.iter().enumerate() {
                let s = match (proj(t[0]), proj(t[1]), proj(t[2])) {
                    (Some(a), Some(b), Some(c)) => [a, b, c],
                    _ => {
                        scr.push(None);
                        continue;
                    }
                };
                let area = (s[1].x - s[0].x) * (s[2].y - s[0].y) - (s[2].x - s[0].x) * (s[1].y - s[0].y);
                if area >= 0.0 {
                    scr.push(None); // back face (screen y points down)
                    continue;
                }
                scr.push(Some(s));
                let (x0, x1) = (s.iter().map(|p| p.x).fold(f32::MAX, f32::min).max(0.0) as usize, (s.iter().map(|p| p.x).fold(f32::MIN, f32::max).min(res as f32 - 1.0)).max(-1.0) as isize);
                let (y0, y1) = (s.iter().map(|p| p.y).fold(f32::MAX, f32::min).max(0.0) as usize, (s.iter().map(|p| p.y).fold(f32::MIN, f32::max).min(res as f32 - 1.0)).max(-1.0) as isize);
                if x1 < 0 || y1 < 0 {
                    continue;
                }
                for y in y0..=y1 as usize {
                    for x in x0..=x1 as usize {
                        let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                        let e = |a: Vec3, b: Vec3| (b.x - a.x) * (py - a.y) - (px - a.x) * (b.y - a.y);
                        let b = [e(s[1], s[2]) / area, e(s[2], s[0]) / area, e(s[0], s[1]) / area];
                        if b.iter().any(|&q| q < 0.0) {
                            continue;
                        }
                        let d = b[0] * s[0].z + b[1] * s[1].z + b[2] * s[2].z;
                        if d > zb[y * res + x] {
                            zb[y * res + x] = d;
                            id[y * res + x] = ti as u32;
                        }
                    }
                }
            }
            let mut m = vec![false; tris.len()];
            for &i in &id {
                if i != u32::MAX {
                    m[i as usize] = true;
                }
            }
            // sub-pixel triangles: centroid against the depth buffer (2 cm, or 1% of the distance in perspective)
            for (ti, s) in scr.iter().enumerate() {
                let Some(s) = s else { continue };
                let ext = s[0].max(s[1]).max(s[2]) - s[0].min(s[1]).min(s[2]);
                if ext.x > 2.0 || ext.y > 2.0 {
                    continue; // big enough to have been rasterized
                }
                let c = (s[0] + s[1] + s[2]) / 3.0;
                let (x, y) = (c.x.floor(), c.y.floor());
                if x < 0.0 || y < 0.0 || x >= res as f32 || y >= res as f32 {
                    continue;
                }
                if c.z >= zb[y as usize * res + x as usize] - 0.02 {
                    m[ti] = true;
                }
            }
            m
        })
        .collect();
    let mut vis = vec![false; tris.len()];
    for m in &masks {
        for (a, b) in vis.iter_mut().zip(m) {
            *a |= *b;
        }
    }
    vis
}
