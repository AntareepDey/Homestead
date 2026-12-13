//! Offline: the Models/Car Porsche 718 Cayman GT4 (Blender 2.93 OBJ, 1.47M tris, metres, Y up, nose -z) -> a game-ready car.
//!   mkdir /tmp/cb && cd /tmp/cb && unrar x ../path/to/Models/Car/porsche+texture.rar && mkdir tex &&
//!   find "porsche texture" -type f -exec mv {} tex/ \; && mv tex/446-*.png tex/plate.png
//!   cd tools/carbake && cargo run --release -- ../../Models/Car/10-Car.obj /tmp/cb/tex ../.. [preview dir]
//! (CARBAKE_VIS_CACHE=<file> caches the ~80 s visibility pass between runs.)
//! The OBJ ships without its .mtl: material colours, roughness and texture scales were read from the .blend's
//! Principled BSDF nodes with mats.py and are written down in `MATS` / scene.wgsl `car_mat`.
//! Writes (relative to the repo root):
//!   web/assets/car.bin          header + 20 B quantized vertices + LOD0 opaque, LOD0 glass and LOD1 (shadow) indices
//!   web/assets/car_albedo.jpg   5 layers stacked vertically (TEX x 5 TEX): tyre, brake disc, carbon, leather, plate
//!   web/assets/car_normal.jpg   same layout: R,G = tangent-space normal (OpenGL, +Y up), B = roughness
use glam::{Vec2, Vec3};
use std::collections::HashMap;

/// Where the car stands: centred on the old box (wash.rs CAR_X/CAR_Z), nose to +x, tyres on y = 0.
const GX: f32 = 13.06;
const GZ: f32 = 7.275;
/// Quantization box in game space (u16 per axis, < 0.1 mm steps). Must match scene.wgsl CAR_MIN/CAR_EXT.
const QMIN: Vec3 = Vec3::new(10.5, -0.05, 6.0);
const QEXT: Vec3 = Vec3::new(5.2, 1.4, 2.6);
const TEX: u32 = 1024;
const LOD0_TRIS: usize = 130_000;
const PAINT_TRIS: usize = 50_000;
const PAINT_ERR: f32 = 0.0015;
const LOD0_ERR: f32 = 0.004; // metres; the triangle budget binds first
const LOD1_TRIS: usize = 20_000; // beyond ~9 m and for the shadow cascades (texels 2-8 cm)

/// Material ids (vertex attribute, low byte; bit 8 = seen from outside with the glass opaque, i.e. not cabin
/// interior). Mirrors scene.wgsl `car_mat`. Values from the .blend's Principled nodes.
fn mat_id(name: &str) -> u16 {
    match name {
        "Body_color" => 0,     // clearcoat paint, drawn Guards Red in game (the .blend has light blue 0.371 0.701 0.922)
        "GT4SEATBADGE" => 1,   // body colour, rough 0.5
        "glass" => 2,          // 50/50 glossy + transparent
        "taillights" => 3,     // transparent red lens
        "blinkers" => 4,       // orange, rough 0.02
        "headlight_black" => 5, // black gloss
        "headlight_steel" => 6, // metal 0.52, rough 0.15
        "chrome" => 7,         // metal 0.675, rough 0.5
        "mirrors" => 8,        // mirror
        "tyre" => 10,          // black rubber, sidewall lettering as bump (layer 0)
        "BRAKE_Disk" => 11,    // brushed disc (layer 1)
        "caliper" => 12,       // red
        "carbon_fiber" => 13,  // weave (layer 2), uv x50
        "leather" => 14,       // black leather (layer 3), uv x15
        "plate" => 15,         // licence plate (layer 4)
        "screen" => 16,        // dark gloss
        _ => 9,                // wipers_mateblack and unassigned: matte black plastic
    }
}
fn transparent(m: u16) -> bool {
    m & 255 == 2 || m & 255 == 3
}
fn textured(m: u16) -> bool {
    (10..=15).contains(&m) && m != 12
}

struct Obj {
    mats: Vec<String>,
    tris: Vec<[(Vec3, Vec2, Vec3); 3]>,
    tmat: Vec<u16>,
}

fn load_obj(path: &str) -> Obj {
    let text = std::fs::read_to_string(path).unwrap();
    let (mut p, mut t, mut n) = (Vec::with_capacity(1 << 21), Vec::with_capacity(1 << 21), Vec::with_capacity(1 << 21));
    let mut o = Obj { mats: vec![], tris: Vec::with_capacity(1 << 21), tmat: Vec::with_capacity(1 << 21) };
    let mut cur = u16::MAX;
    let intern = |o: &mut Obj, m: &str| -> u16 {
        o.mats.iter().position(|x| x == m).unwrap_or_else(|| {
            o.mats.push(m.to_string());
            o.mats.len() - 1
        }) as u16
    };
    let null = intern(&mut o, "(null)");
    for line in text.lines() {
        let mut it = line.split_whitespace();
        let f = |it: &mut std::str::SplitWhitespace| it.next().unwrap().parse::<f32>().unwrap();
        match it.next() {
            Some("v") => p.push(Vec3::new(f(&mut it), f(&mut it), f(&mut it))),
            Some("vt") => t.push(Vec2::new(f(&mut it), f(&mut it))),
            Some("vn") => n.push(Vec3::new(f(&mut it), f(&mut it), f(&mut it))),
            Some("o") => cur = null, // a new object starts without a material until usemtl
            Some("usemtl") => cur = intern(&mut o, it.next().unwrap()),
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
                    o.tmat.push(if cur == u16::MAX { null } else { cur });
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

/// Octahedral normal encoding into two snorm16 (≈0.003° steps: smooth clearcoat highlights, no banding).
fn oct(n: Vec3) -> [i16; 2] {
    let n = n / (n.x.abs() + n.y.abs() + n.z.abs());
    let (mut x, mut y) = (n.x, n.y);
    if n.z < 0.0 {
        let (ox, oy) = (x, y);
        x = (1.0 - oy.abs()) * ox.signum();
        y = (1.0 - ox.abs()) * oy.signum();
    }
    [(x.clamp(-1.0, 1.0) * 32767.0).round() as i16, (y.clamp(-1.0, 1.0) * 32767.0).round() as i16]
}
fn unoct(e: [i16; 2]) -> Vec3 {
    let (x, y) = (e[0] as f32 / 32767.0, e[1] as f32 / 32767.0);
    let z = 1.0 - x.abs() - y.abs();
    let t = (-z).max(0.0);
    Vec3::new(x - t * x.signum(), y - t * y.signum(), z).normalize()
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let o = load_obj(&a[1]);
    let tex_dir = std::path::Path::new(&a[2]);
    let root = std::path::Path::new(&a[3]);
    println!("input tris {}  materials {:?}", o.tris.len(), o.mats);

    // model frame: centre of the whole car in plan, ground at the tyres' contact patch
    let (mut mn, mut mx) = (Vec3::MAX, Vec3::MIN);
    for t in &o.tris {
        for c in t {
            mn = mn.min(c.0);
            mx = mx.max(c.0);
        }
    }
    let (xc, zc, y0) = ((mn.x + mx.x) * 0.5, (mn.z + mx.z) * 0.5, mn.y);
    println!("model bbox {mn:?} .. {mx:?}");
    let to_game = |p: Vec3| Vec3::new(GX - (p.z - zc), p.y - y0, GZ + (p.x - xc));
    let rot = |n: Vec3| Vec3::new(-n.z, n.y, n.x);

    let mut corners: Vec<Vtx> = Vec::with_capacity(o.tris.len() * 3);
    let (mut flipped, mut dropped) = (0, 0);
    let mut scale: HashMap<u16, f32> = HashMap::new();
    scale.insert(13, 50.0); // the .blend's Mapping nodes
    scale.insert(14, 15.0);
    for (t, &mi) in o.tris.iter().zip(&o.tmat) {
        let m = mat_id(&o.mats[mi as usize]);
        let s = scale.get(&m).copied().unwrap_or(1.0);
        let mut v = t.map(|(p, uv, n)| Vtx { p: to_game(p), n: rot(n).normalize_or_zero(), uv: if textured(m) { uv * s } else { Vec2::ZERO }, m });
        let g = (v[1].p - v[0].p).cross(v[2].p - v[0].p);
        if g.length_squared() < 1e-16 {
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
    drop(o);
    println!("kept tris {} (dropped {dropped} degenerate, re-wound {flipped})", corners.len() / 3);

    // weld identical corners (position, quantized normal, uv, material)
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
    drop(map);
    drop(corners);
    println!("welded verts {}", verts.len());

    // visibility: what a player walking round the driveway can see, through the glass and with it opaque
    // cached between runs while tuning (set CARBAKE_VIS_CACHE to a scratch file)
    let cache = std::env::var("CARBAKE_VIS_CACHE").ok();
    let cached = cache.as_ref().and_then(|p| std::fs::read(p).ok()).filter(|b| b.len() == idx.len() / 3);
    let (vis, ext) = match cached {
        Some(b) => (b.iter().map(|x| x & 1 != 0).collect::<Vec<_>>(), b.iter().map(|x| x & 2 != 0).collect::<Vec<_>>()),
        None => {
            let r = visible_tris(&verts, &idx);
            if let Some(p) = &cache {
                std::fs::write(p, r.0.iter().zip(&r.1).map(|(a, b)| *a as u8 | (*b as u8) << 1).collect::<Vec<u8>>()).unwrap();
            }
            r
        }
    };
    let mut tri_ext = vec![];
    let idx: Vec<u32> = idx
        .chunks_exact(3)
        .zip(vis.iter().zip(&ext))
        .filter(|(_, (v, _))| **v)
        .flat_map(|(t, (_, e))| {
            tri_ext.push(*e);
            t.iter().copied()
        })
        .collect();
    // a vertex is exterior if any visible-from-outside triangle uses it (bit 8 of the material)
    let mut vext = vec![false; verts.len()];
    for (t, &e) in idx.chunks_exact(3).zip(&tri_ext) {
        if e {
            for &i in t {
                vext[i as usize] = true;
            }
        }
    }
    for (v, e) in verts.iter_mut().zip(&vext) {
        if *e {
            v.m |= 256;
        }
    }
    let (mut verts, idx) = compact(&verts, &idx);
    println!("visible tris {}  verts {}  (exterior tris {})", idx.len() / 3, verts.len(), tri_ext.iter().filter(|e| **e).count());
    let idx = grille_sheets(&mut verts, idx);

    // LOD0: attribute-aware simplification to an absolute error budget, glass and opaque separately
    let pos_bytes: Vec<u8> = verts.iter().flat_map(|v| v.p.to_array()).flat_map(|x| x.to_le_bytes()).collect();
    let adapter = meshopt::VertexDataAdapter::new(&pos_bytes, 12, 0).unwrap();
    let attrs: Vec<f32> = verts.iter().flat_map(|v| [v.n.x, v.n.y, v.n.z, v.uv.x * 0.02, v.uv.y * 0.02]).collect();
    let weights = [0.004f32, 0.004, 0.004, 0.01, 0.01];
    let locks = vec![false; verts.len()];
    let split = |glass: bool| -> Vec<u32> { idx.chunks_exact(3).filter(|t| transparent(verts[t[0] as usize].m) == glass).flatten().copied().collect() };
    let (op, gl) = (split(false), split(true));
    let simp_w = |ib: &[u32], target: usize, max_err: f32, weights: &[f32]| -> Vec<u32> {
        let mut err = 0.0;
        let opt = meshopt::SimplifyOptions::ErrorAbsolute | meshopt::SimplifyOptions::Prune;
        let out = meshopt::simplify_with_attributes_and_locks(ib, &adapter, &attrs, weights, 5, &locks, target * 3, max_err, opt, Some(&mut err));
        println!("  simplify {} -> {} tris (error {:.2} mm)", ib.len() / 3, out.len() / 3, err * 1000.0);
        out
    };
    let simp = |ib: &[u32], target: usize, max_err: f32| simp_w(ib, target, max_err, &weights);
    // the clearcoat shows every ripple in its highlights: paint gets its own, tighter budget with normals weighted up
    let (paint, other): (Vec<&[u32]>, Vec<&[u32]>) = op.chunks_exact(3).partition(|t| verts[t[0] as usize].m & 255 <= 1);
    let mut op = simp_w(&paint.concat(), PAINT_TRIS, PAINT_ERR, &[0.01, 0.01, 0.01, 0.0, 0.0]);
    op.extend(simp(&other.concat(), LOD0_TRIS.saturating_sub(op.len() / 3).max(40_000), LOD0_ERR));
    let gl = simp(&gl, LOD0_TRIS / 30, LOD0_ERR);
    let mut op = meshopt::optimize_vertex_cache(&op, verts.len());
    meshopt::optimize_overdraw_in_place(&mut op, &adapter, 1.05);
    let gl = meshopt::optimize_vertex_cache(&gl, verts.len());
    // LOD1 (distance and shadows): the exterior shell from LOD0 (cabin and glass dropped), simplified further
    let shell: Vec<u32> = op.chunks_exact(3).filter(|t| t.iter().all(|&i| verts[i as usize].m & 256 != 0)).flatten().copied().collect();
    let ib1 = simp(&shell, LOD1_TRIS, 0.03);
    let ib1 = meshopt::optimize_vertex_cache(&ib1, verts.len());

    // one vertex buffer in first-use order: opaque, glass, then any LOD1-only vertices
    let mut remap = vec![u32::MAX; verts.len()];
    let mut lo: Vec<Vtx> = vec![];
    for &i in op.iter().chain(&gl).chain(&ib1) {
        if remap[i as usize] == u32::MAX {
            remap[i as usize] = lo.len() as u32;
            lo.push(verts[i as usize]);
        }
    }
    let r = |ib: &[u32]| -> Vec<u32> { ib.iter().map(|&i| remap[i as usize]).collect() };
    let (op, gl, ib1) = (r(&op), r(&gl), r(&ib1));
    let (bmn, bmx) = lo.iter().fold((Vec3::MAX, Vec3::MIN), |(a, b), v| (a.min(v.p), b.max(v.p)));
    println!("game bbox {bmn:?} .. {bmx:?}");
    assert!(bmn.cmpge(QMIN).all() && bmx.cmple(QMIN + QEXT).all(), "car outside the quantization box");
    let nv = lo.len();
    println!("verts {nv}  LOD0 opaque {} + glass {} tris, LOD1 {}", op.len() / 3, gl.len() / 3, ib1.len() / 3);
    let mut by_mat = [0usize; 18];
    for t in op.chunks_exact(3).chain(gl.chunks_exact(3)) {
        by_mat[(lo[t[0] as usize].m & 255) as usize] += 1;
    }
    println!("tris by material {by_mat:?}");

    // header: u32 nv, n opaque, n glass, n lod1 (indices, u32)
    // vertex (20 B): u16 x,y,z in QMIN..QMIN+QEXT, u16 material | snorm16 x2 octahedral normal | f32 u, v
    let mut out: Vec<u8> = vec![];
    for n in [nv, op.len(), gl.len(), ib1.len()] {
        out.extend((n as u32).to_le_bytes());
    }
    let q16 = |x: f32| (x.clamp(0.0, 1.0) * 65535.0).round() as u16;
    let mut nerr = 0.0f32;
    for v in &lo {
        let t = (v.p - QMIN) / QEXT;
        for h in [q16(t.x), q16(t.y), q16(t.z), v.m] {
            out.extend(h.to_le_bytes());
        }
        let e = oct(v.n);
        nerr = nerr.max(unoct(e).dot(v.n).clamp(-1.0, 1.0).acos().to_degrees());
        out.extend(e[0].to_le_bytes());
        out.extend(e[1].to_le_bytes());
        out.extend(v.uv.x.to_le_bytes());
        out.extend(v.uv.y.to_le_bytes());
    }
    println!("max normal encode error {nerr:.4} deg");
    for ib in [&op, &gl, &ib1] {
        for &i in ib.iter() {
            out.extend(i.to_le_bytes());
        }
    }
    std::fs::create_dir_all(root.join("web/assets")).unwrap();
    std::fs::write(root.join("web/assets/car.bin"), &out).unwrap();
    println!("wrote car.bin {} B", out.len());

    // ---------- textures ----------
    let (alb, nrm) = bake_layers(tex_dir);
    jpeg(&root.join("web/assets/car_albedo.jpg"), &alb, 90);
    jpeg(&root.join("web/assets/car_normal.jpg"), &nrm, 92);

    if let Some(pd) = a.get(4) {
        let all: Vec<u32> = op.iter().chain(&gl).copied().collect();
        for (name, view, zoom, at) in [
            ("front_q", Vec3::new(0.8, 0.35, -0.5), 1.0, Vec3::new(GX, 0.6, GZ)),
            ("rear_q", Vec3::new(-0.75, 0.4, 0.55), 1.0, Vec3::new(GX, 0.6, GZ)),
            ("side", Vec3::new(0.0, 0.1, 1.0), 1.0, Vec3::new(GX, 0.6, GZ)),
            ("top", Vec3::new(0.05, 1.0, 0.0), 1.0, Vec3::new(GX, 0.6, GZ)),
            ("grille", Vec3::new(1.0, 0.25, -0.35), 5.0, Vec3::new(GX + 2.15, 0.3, GZ - 0.5)),
            ("wheel", Vec3::new(0.3, 0.15, -1.0), 4.0, Vec3::new(GX + 1.25, 0.35, GZ - 0.8)),
        ] {
            preview(&format!("{pd}/{name}.png"), &lo, &all, &alb, &nrm, view.normalize(), zoom, at);
        }
        let m6: Vec<u32> = op.chunks_exact(3).filter(|t| lo[t[0] as usize].m & 255 == 6).flatten().copied().collect();
        preview(&format!("{pd}/m6_front.png"), &lo, &m6, &alb, &nrm, Vec3::new(0.8, 0.35, -0.5).normalize(), 1.0, Vec3::new(GX, 0.6, GZ));
        preview(&format!("{pd}/m6_rear.png"), &lo, &m6, &alb, &nrm, Vec3::new(-0.75, 0.4, 0.55).normalize(), 1.0, Vec3::new(GX, 0.6, GZ));
        let nog: Vec<u32> = op.clone();
        preview(&format!("{pd}/cabin.png"), &lo, &nog, &alb, &nrm, Vec3::new(0.1, 0.9, 0.4).normalize(), 2.5, Vec3::new(GX - 0.2, 0.7, GZ));
        preview(&format!("{pd}/lod1.png"), &lo, &ib1, &alb, &nrm, Vec3::new(0.8, 0.35, -0.5).normalize(), 1.0, Vec3::new(GX, 0.6, GZ));
    }
}

/// The three honeycomb intake meshes are ~156k triangles of 5 mm cells that no simplifier can thin out. Each is
/// replaced by a smooth sheet through its outer face (a 1 cm height field over the component's best-fit plane);
/// scene.wgsl draws the honeycomb on it (material 17, uv = metres in the plane).
fn grille_sheets(verts: &mut Vec<Vtx>, idx: Vec<u32>) -> Vec<u32> {
    let mut pmap: HashMap<[u32; 3], u32> = HashMap::new();
    let rep: Vec<u32> = verts.iter().enumerate().map(|(i, v)| *pmap.entry([v.p.x.to_bits(), v.p.y.to_bits(), v.p.z.to_bits()]).or_insert(i as u32)).collect();
    let mut par: Vec<u32> = (0..verts.len() as u32).collect();
    fn find(p: &mut [u32], mut x: u32) -> u32 {
        while p[x as usize] != x {
            p[x as usize] = p[p[x as usize] as usize];
            x = p[x as usize];
        }
        x
    }
    let steel = |t: &[u32]| verts[t[0] as usize].m & 255 == 6;
    for t in idx.chunks_exact(3).filter(|t| steel(t)) {
        let a = find(&mut par, rep[t[0] as usize]);
        for &i in &t[1..] {
            let b = find(&mut par, rep[i as usize]);
            par[b as usize] = a;
        }
    }
    let mut count: HashMap<u32, usize> = HashMap::new();
    for t in idx.chunks_exact(3).filter(|t| steel(t)) {
        *count.entry(find(&mut par, rep[t[0] as usize])).or_default() += 1;
    }
    let big: Vec<u32> = count.iter().filter(|(_, n)| **n > 20_000).map(|(r, _)| *r).collect();
    let mut out: Vec<u32> = vec![];
    let mut parts: HashMap<u32, Vec<[u32; 3]>> = HashMap::new();
    for t in idx.chunks_exact(3) {
        if steel(t) {
            let r = find(&mut par, rep[t[0] as usize]);
            if big.contains(&r) {
                parts.entry(r).or_default().push([t[0], t[1], t[2]]);
                continue;
            }
        }
        out.extend(t);
    }
    let centre = Vec3::new(GX, 0.6, GZ);
    for (_, tris) in parts {
        let pts: Vec<Vec3> = tris.iter().flatten().map(|&i| verts[i as usize].p).collect();
        let c = pts.iter().sum::<Vec3>() / pts.len() as f32;
        let mut cov = glam::Mat3::ZERO;
        for p in &pts {
            let d = *p - c;
            cov += glam::Mat3::from_cols(d * d.x, d * d.y, d * d.z);
        }
        let power = |m: glam::Mat3, seed: Vec3| (0..64).fold(seed, |v, _| (m * v).normalize());
        let e1 = power(cov, Vec3::new(0.3, 0.5, 0.8));
        let l1 = e1.dot(cov * e1);
        let e2 = power(cov - glam::Mat3::from_cols(e1 * e1.x, e1 * e1.y, e1 * e1.z) * l1, Vec3::new(0.7, -0.2, 0.4));
        let mut n = e1.cross(e2).normalize();
        if n.dot(c - centre) < 0.0 {
            n = -n;
        }
        let e2 = n.cross(e1);
        let (mut umin, mut umax, mut vmin, mut vmax) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
        for p in &pts {
            let d = *p - c;
            umin = umin.min(d.dot(e1));
            umax = umax.max(d.dot(e1));
            vmin = vmin.min(d.dot(e2));
            vmax = vmax.max(d.dot(e2));
        }
        let cell = 0.01;
        let (nu, nv) = (((umax - umin) / cell).ceil() as usize + 1, ((vmax - vmin) / cell).ceil() as usize + 1);
        let mut depth = vec![f32::MIN; nu * nv];
        let mark = |p: Vec3, depth: &mut Vec<f32>| {
            let d = p - c;
            let (i, j) = (((d.dot(e1) - umin) / cell) as usize, ((d.dot(e2) - vmin) / cell) as usize);
            let k = j.min(nv - 1) * nu + i.min(nu - 1);
            depth[k] = depth[k].max(d.dot(n));
        };
        for t in &tris {
            let p = t.map(|i| verts[i as usize].p);
            for w in [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0], [0.34, 0.33, 0.33], [0.5, 0.5, 0.0], [0.0, 0.5, 0.5], [0.5, 0.0, 0.5]] {
                mark(p[0] * w[0] + p[1] * w[1] + p[2] * w[2], &mut depth);
            }
        }
        // close the cells between strands: dilate then erode the coverage once
        let cov0: Vec<bool> = depth.iter().map(|d| *d > f32::MIN).collect();
        let at = |m: &[bool], i: isize, j: isize| i >= 0 && j >= 0 && (i as usize) < nu && (j as usize) < nv && m[j as usize * nu + i as usize];
        let dil: Vec<bool> = (0..nu * nv).map(|k| { let (i, j) = ((k % nu) as isize, (k / nu) as isize); (-1..=1).any(|a| (-1..=1).any(|b| at(&cov0, i + a, j + b))) }).collect();
        let cov1: Vec<bool> = (0..nu * nv).map(|k| { let (i, j) = ((k % nu) as isize, (k / nu) as isize); (-1..=1).all(|a| (-1..=1).all(|b| at(&dil, i + a, j + b) || !(i + a >= 0 && j + b >= 0 && ((i + a) as usize) < nu && ((j + b) as usize) < nv))) && dil[k] }).collect();
        // fill missing depths from covered neighbours (a few relaxation sweeps)
        for _ in 0..6 {
            for k in 0..nu * nv {
                if cov1[k] && depth[k] == f32::MIN {
                    let (i, j) = ((k % nu) as isize, (k / nu) as isize);
                    let (mut s, mut w) = (0.0, 0.0);
                    for (a, b) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                        if at(&cov0, i + a, j + b) || (i + a >= 0 && j + b >= 0 && ((i + a) as usize) < nu && ((j + b) as usize) < nv && depth[((j + b) as usize) * nu + (i + a) as usize] > f32::MIN) {
                            let d = depth[((j + b) as usize) * nu + (i + a) as usize];
                            if d > f32::MIN {
                                s += d;
                                w += 1.0;
                            }
                        }
                    }
                    if w > 0.0 {
                        depth[k] = s / w;
                    }
                }
            }
        }
        // corner vertices: average depth of the covered cells round each grid corner
        let base = verts.len() as u32;
        let mut corner = vec![u32::MAX; (nu + 1) * (nv + 1)];
        let m = (verts[tris[0][0] as usize].m & !255) | 17;
        for j in 0..=nv {
            for i in 0..=nu {
                let (mut s, mut w) = (0.0, 0.0);
                for (a, b) in [(i as isize - 1, j as isize - 1), (i as isize, j as isize - 1), (i as isize - 1, j as isize), (i as isize, j as isize)] {
                    if at(&cov1, a, b) && depth[b as usize * nu + a as usize] > f32::MIN {
                        s += depth[b as usize * nu + a as usize];
                        w += 1.0;
                    }
                }
                if w > 0.0 {
                    let (u, v) = (umin + i as f32 * cell, vmin + j as f32 * cell);
                    corner[j * (nu + 1) + i] = verts.len() as u32;
                    verts.push(Vtx { p: c + e1 * u + e2 * v + n * (s / w), n: Vec3::ZERO, uv: Vec2::new(u, v), m });
                }
            }
        }
        let mut tri_n = 0;
        for j in 0..nv {
            for i in 0..nu {
                if !cov1[j * nu + i] {
                    continue;
                }
                let q = [corner[j * (nu + 1) + i], corner[j * (nu + 1) + i + 1], corner[(j + 1) * (nu + 1) + i + 1], corner[(j + 1) * (nu + 1) + i]];
                if q.iter().any(|&x| x == u32::MAX) {
                    continue;
                }
                out.extend([q[0], q[1], q[2], q[0], q[2], q[3]]);
                tri_n += 2;
            }
        }
        // smooth normals from the sheet itself
        let new = &out[out.len() - tri_n * 3..];
        let mut acc = vec![Vec3::ZERO; verts.len() - base as usize];
        for t in new.chunks_exact(3) {
            let p = [0, 1, 2].map(|k| verts[t[k] as usize].p);
            let g = (p[1] - p[0]).cross(p[2] - p[0]);
            for &k in t {
                acc[(k - base) as usize] += g;
            }
        }
        for (k, a) in acc.iter().enumerate() {
            verts[base as usize + k].n = a.normalize_or(n);
        }
        println!("grille {} tris -> sheet {}x{} cm, {tri_n} tris, normal {n:.2}", tris.len(), nu, nv);
    }
    out
}

fn compact(verts: &[Vtx], idx: &[u32]) -> (Vec<Vtx>, Vec<u32>) {
    let mut used = vec![u32::MAX; verts.len()];
    let mut kept: Vec<Vtx> = vec![];
    let idx = idx
        .iter()
        .map(|&i| {
            if used[i as usize] == u32::MAX {
                used[i as usize] = kept.len() as u32;
                kept.push(verts[i as usize]);
            }
            used[i as usize]
        })
        .collect();
    (kept, idx)
}

fn load(dir: &std::path::Path, n: &str) -> image::DynamicImage {
    image::open(dir.join(n)).unwrap_or_else(|e| panic!("{n}: {e}"))
}
fn down(img: &image::DynamicImage) -> image::DynamicImage {
    img.resize_exact(TEX, TEX, image::imageops::FilterType::Lanczos3)
}
/// Tangent-space normal (OpenGL) from a tiling height field (row 0 = top, +y = up = -row), strength k.
fn height_normals(h: &[f32], k: f32) -> Vec<Vec3> {
    let t = TEX as i32;
    let hf = |x: i32, y: i32| h[(y.rem_euclid(t) * t + x.rem_euclid(t)) as usize];
    (0..TEX * TEX)
        .map(|i| {
            let (x, y) = ((i % TEX) as i32, (i / TEX) as i32);
            let dx = (hf(x + 1, y) - hf(x - 1, y)) * 0.5;
            let drow = (hf(x, y + 1) - hf(x, y - 1)) * 0.5;
            Vec3::new(-dx * k, drow * k, 1.0).normalize()
        })
        .collect()
}
fn luma16(img: &image::DynamicImage) -> Vec<f32> {
    img.to_luma32f().pixels().map(|p| p[0]).collect()
}

/// Five layers: 0 tyre (sidewall lettering as bump, mirrored like the .blend's Mapping rotation), 1 brake disc,
/// 2 carbon weave, 3 leather, 4 licence plate. Albedo is sRGB; normal RG + roughness B.
fn bake_layers(dir: &std::path::Path) -> (image::RgbImage, image::RgbImage) {
    let n = 5;
    let mut alb = image::RgbImage::new(TEX, TEX * n);
    let mut nrm = image::RgbImage::new(TEX, TEX * n);
    let put = |alb: &mut image::RgbImage, nrm: &mut image::RgbImage, li: u32, a: &dyn Fn(usize) -> [u8; 3], nv: &[Vec3], r: &dyn Fn(usize) -> f32| {
        for y in 0..TEX {
            for x in 0..TEX {
                let i = (y * TEX + x) as usize;
                alb.put_pixel(x, li * TEX + y, image::Rgb(a(i)));
                let q = nv[i];
                nrm.put_pixel(x, li * TEX + y, image::Rgb([((q.x * 0.5 + 0.5) * 255.0).round() as u8, ((q.y * 0.5 + 0.5) * 255.0).round() as u8, (r(i).clamp(0.0, 1.0) * 255.0).round() as u8]));
            }
        }
    };
    // 0 tyre: the sidewall art is a height map (Bump strength 0.3); rubber albedo is black in the .blend
    let side = image::imageops::flip_horizontal(&down(&load(dir, "sidewall.png")).to_luma8());
    let h: Vec<f32> = side.pixels().map(|p| p[0] as f32 / 255.0).collect();
    let nv = height_normals(&h, 3.0);
    put(&mut alb, &mut nrm, 0, &|i| { let k = (14.0 + 10.0 * h[i]) as u8; [k, k, k] }, &nv, &|i| 0.6 + 0.1 * h[i]);
    println!("layer 0 tyre");
    // 1 brake disc: concentric machining marks as tint and bump (metal 0.7, rough 0.5)
    let disc = luma16(&down(&load(dir, "brake_di.png")));
    let nv = height_normals(&disc, 0.6);
    put(&mut alb, &mut nrm, 1, &|i| { let k = (120.0 + 70.0 * disc[i]) as u8; [k, k, k] }, &nv, &|i| 0.42 + 0.16 * disc[i]);
    println!("layer 1 brake disc");
    // 2 carbon: base colour = mix(anisotropy angle, level, 0.707) as in the .blend; 16-bit normal map
    let ang = luma16(&down(&load(dir, "carbon_fiber_vtwill_weave_anisotropyangle.png")));
    let lev = luma16(&down(&load(dir, "carbon_fiber_vtwill_weave_anisotropylevel.png")));
    let cn = load(dir, "carbon_fiber_vtwill_weave_normal.png").resize_exact(TEX, TEX, image::imageops::FilterType::Triangle).to_rgb32f();
    let nv: Vec<Vec3> = cn.pixels().map(|p| Vec3::new(p[0] * 2.0 - 1.0, p[1] * 2.0 - 1.0, p[2] * 2.0 - 1.0).normalize_or(Vec3::Z)).collect();
    let srgb8 = |l: f32| (255.0 * if l <= 0.0031308 { l * 12.92 } else { 1.055 * l.powf(1.0 / 2.4) - 0.055 }).round().clamp(0.0, 255.0) as u8;
    put(&mut alb, &mut nrm, 2, &|i| { let k = srgb8((ang[i] * 0.293 + lev[i] * 0.707) * 0.25); [k, k, k] }, &nv, &|_| 0.22);
    println!("layer 2 carbon");
    // 3 leather: black base (0.011 linear), roughness map; normal from the displacement (the .exr is DWAA)
    let disp = luma16(&down(&load(dir, "brown_leather_disp_2k.png")));
    let rough = luma16(&down(&load(dir, "brown_leather_rough_2k.jpg")));
    let nv = height_normals(&disp, 8.0);
    put(&mut alb, &mut nrm, 3, &|i| { let k = srgb8(0.011 * (0.8 + 0.4 * disp[i])); [k, k, k] }, &nv, &|i| rough[i]);
    println!("layer 3 leather");
    // 4 plate: RGBA art over a black backing
    let pl = load(dir, "plate.png").resize_exact(TEX, TEX, image::imageops::FilterType::Lanczos3).to_rgba8();
    let flat = vec![Vec3::Z; (TEX * TEX) as usize];
    put(&mut alb, &mut nrm, 4, &|i| { let p = pl.as_raw(); let a = p[i * 4 + 3] as f32 / 255.0; [0, 1, 2].map(|c| (p[i * 4 + c] as f32 * a + 12.0 * (1.0 - a)) as u8) }, &flat, &|_| 0.45);
    println!("layer 4 plate");
    (alb, nrm)
}

fn jpeg(path: &std::path::Path, img: &image::RgbImage, q: u8) {
    let mut f = std::io::BufWriter::new(std::fs::File::create(path).unwrap());
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut f, q).encode_image(img).unwrap();
}

/// Preview colour per material (sRGB) and texture layer; mirrors scene.wgsl car_mat.
fn tint(m: u16) -> ([f32; 3], i32) {
    match m & 255 {
        0 | 1 => ([0.6, 0.035, 0.03], -1),
        17 => ([0.25, 0.25, 0.27], -1),
        2 => ([0.15, 0.2, 0.25], -1),
        3 => ([0.8, 0.1, 0.05], -1),
        4 => ([1.0, 0.45, 0.05], -1),
        5 | 16 => ([0.03, 0.03, 0.03], -1),
        6 => ([0.6, 0.6, 0.62], -1),
        7 | 8 => ([0.8, 0.8, 0.8], -1),
        10 => ([1.0; 3], 0),
        11 => ([1.0; 3], 1),
        12 => ([0.8, 0.05, 0.1], -1),
        13 => ([1.0; 3], 2),
        14 => ([1.0; 3], 3),
        15 => ([1.0; 3], 4),
        _ => ([0.09, 0.09, 0.09], -1),
    }
}

/// Software rasterizer to check the bake without a GPU: orthographic, z-buffered, back-face culled, textured.
#[allow(clippy::too_many_arguments)]
fn preview(path: &str, v: &[Vtx], ib: &[u32], alb: &image::RgbImage, nrm: &image::RgbImage, view: Vec3, zoom: f32, at: Vec3) {
    let (w, h) = (1200usize, 800usize);
    let r = Vec3::Y.cross(view).normalize();
    let u = view.cross(r);
    let k = 220.0 * zoom;
    let proj = |p: Vec3| Vec3::new(w as f32 * 0.5 + (p - at).dot(r) * k, h as f32 * 0.5 - (p - at).dot(u) * k, p.dot(view));
    let mut img = image::RgbImage::from_pixel(w as u32, h as u32, image::Rgb([150, 180, 215]));
    let mut z = vec![f32::MIN; w * h];
    let light = Vec3::new(0.4, 0.8, 0.45).normalize();
    let fetch = |t: &image::RgbImage, layer: i32, uv: Vec2| {
        let fx = uv.x.rem_euclid(1.0);
        let fy = (1.0 - uv.y).rem_euclid(1.0);
        *t.get_pixel(((fx * TEX as f32) as u32).min(TEX - 1), layer as u32 * TEX + ((fy * TEX as f32) as u32).min(TEX - 1))
    };
    for t in ib.chunks_exact(3) {
        let tv = [0, 1, 2].map(|i| v[t[i] as usize]);
        let s = tv.map(|q| proj(q.p));
        let area = (s[1].x - s[0].x) * (s[2].y - s[0].y) - (s[2].x - s[0].x) * (s[1].y - s[0].y);
        if area >= 0.0 {
            continue;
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
                let hl = n.dot((light + view).normalize()).max(0.0).powf(60.0) * 0.6;
                let l = 0.3 + 0.7 * n.dot(light).max(0.0);
                img.put_pixel(x as u32, y as u32, image::Rgb(base.map(|c| ((c * l + hl) * 255.0).min(255.0) as u8)));
            }
        }
    }
    img.save(path).unwrap();
}

/// Which triangles a player outside the car can see. Returns (visible through the glass, visible with the glass
/// opaque = exterior). Views: orthographic from the upper hemisphere and horizon, plus 6-face cube maps from
/// eye points round the car (dog height to a raised camera). Tiny triangles pass on a centroid depth test.
fn visible_tris(v: &[Vtx], ib: &[u32]) -> (Vec<bool>, Vec<bool>) {
    use rayon::prelude::*;
    let tris: Vec<[Vec3; 3]> = ib.chunks_exact(3).map(|t| [v[t[0] as usize].p, v[t[1] as usize].p, v[t[2] as usize].p]).collect();
    let glass: Vec<bool> = ib.chunks_exact(3).map(|t| transparent(v[t[0] as usize].m)).collect();
    let c = Vec3::new(GX, 0.65, GZ);
    enum Cam {
        Ortho { r: Vec3, u: Vec3, f: Vec3, k: f32 },
        Persp { eye: Vec3, r: Vec3, u: Vec3, f: Vec3 },
    }
    let mut cams: Vec<(Cam, usize)> = vec![];
    let n_dir = 240;
    for i in 0..n_dir {
        let y = 1.0 - 2.0 * (i as f32 + 0.5) / n_dir as f32;
        if y < -0.08 {
            continue;
        }
        let r0 = (1.0 - y * y).sqrt();
        let th = i as f32 * 2.399_963;
        let f = -Vec3::new(r0 * th.cos(), y, r0 * th.sin());
        let up = if f.y.abs() > 0.95 { Vec3::Z } else { Vec3::Y };
        let r = f.cross(up).normalize();
        let u = r.cross(f);
        cams.push((Cam::Ortho { r, u, f, k: 2048.0 / 5.2 }, 2048));
    }
    let mut eyes = vec![];
    let (bx0, bx1, bz0, bz1) = (GX - 2.4, GX + 2.4, GZ - 1.05, GZ + 1.05);
    let mut x = GX - 7.0;
    while x <= GX + 7.0 {
        let mut z = GZ - 6.0;
        while z <= GZ + 6.0 {
            let dx = (bx0 - x).max(x - bx1).max(0.0);
            let dz = (bz0 - z).max(z - bz1).max(0.0);
            let d = (dx * dx + dz * dz).sqrt();
            if d > 0.2 {
                for hgt in [0.45f32, 1.0, 1.6, 2.3] {
                    if d < 3.0 || hgt == 1.6 {
                        eyes.push(Vec3::new(x, hgt, z));
                    }
                }
            }
            z += 0.8;
        }
        x += 0.8;
    }
    for &eye in &eyes {
        for f in [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z, Vec3::Y, Vec3::NEG_Y] {
            let up = if f.y.abs() > 0.5 { Vec3::Z } else { Vec3::Y };
            let r = f.cross(up).normalize();
            let u = r.cross(f);
            cams.push((Cam::Persp { eye, r, u, f }, 320));
        }
    }
    println!("visibility: {} views ({} eye points), {} tris", cams.len(), eyes.len(), tris.len());
    let t0 = std::time::Instant::now();
    let nt = tris.len();
    let (vis, ext) = cams
        .par_iter()
        .fold(
            || (vec![false; nt], vec![false; nt]),
            |(mut vis, mut ext), (cam, res)| {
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
                            let s = res as f32 * 0.5 / 1.05;
                            Some(Vec3::new(res as f32 * 0.5 + q.dot(*r) / d * s, res as f32 * 0.5 - q.dot(*u) / d * s, -d))
                        }
                    }
                };
                // A: opaque only; B: A plus the glass (glass as an occluder)
                let mut za = vec![f32::MIN; res * res];
                let mut ia = vec![u32::MAX; res * res];
                let mut small: Vec<(u32, Vec3)> = vec![];
                let mut glass_scr: Vec<(u32, [Vec3; 3])> = vec![];
                let raster = |s: &[Vec3; 3], area: f32, ti: u32, zb: &mut [f32], id: &mut [u32]| {
                    let (x0, x1) = (s.iter().map(|p| p.x).fold(f32::MAX, f32::min).max(0.0) as usize, (s.iter().map(|p| p.x).fold(f32::MIN, f32::max).min(res as f32 - 1.0)).max(-1.0) as isize);
                    let (y0, y1) = (s.iter().map(|p| p.y).fold(f32::MAX, f32::min).max(0.0) as usize, (s.iter().map(|p| p.y).fold(f32::MIN, f32::max).min(res as f32 - 1.0)).max(-1.0) as isize);
                    if x1 < 0 || y1 < 0 {
                        return;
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
                                id[y * res + x] = ti;
                            }
                        }
                    }
                };
                for (ti, t) in tris.iter().enumerate() {
                    let s = match (proj(t[0]), proj(t[1]), proj(t[2])) {
                        (Some(a), Some(b), Some(c)) => [a, b, c],
                        _ => continue,
                    };
                    let area = (s[1].x - s[0].x) * (s[2].y - s[0].y) - (s[2].x - s[0].x) * (s[1].y - s[0].y);
                    if area >= 0.0 {
                        continue;
                    }
                    if glass[ti] {
                        glass_scr.push((ti as u32, s));
                        continue;
                    }
                    let ext_ = s[0].max(s[1]).max(s[2]) - s[0].min(s[1]).min(s[2]);
                    if ext_.x <= 2.0 && ext_.y <= 2.0 {
                        small.push((ti as u32, (s[0] + s[1] + s[2]) / 3.0));
                    }
                    raster(&s, area, ti as u32, &mut za, &mut ia);
                }
                let mut zb = za.clone();
                let mut ib_ = ia.clone();
                for (ti, s) in &glass_scr {
                    let area = (s[1].x - s[0].x) * (s[2].y - s[0].y) - (s[2].x - s[0].x) * (s[1].y - s[0].y);
                    raster(s, area, *ti, &mut zb, &mut ib_);
                }
                for &i in &ia {
                    if i != u32::MAX {
                        vis[i as usize] = true;
                    }
                }
                for &i in &ib_ {
                    if i != u32::MAX {
                        vis[i as usize] = true;
                        ext[i as usize] = true;
                    }
                }
                for &(ti, c) in &small {
                    let (x, y) = (c.x.floor(), c.y.floor());
                    if x < 0.0 || y < 0.0 || x >= res as f32 || y >= res as f32 {
                        continue;
                    }
                    let p = y as usize * res + x as usize;
                    if c.z >= za[p] - 0.004 {
                        vis[ti as usize] = true;
                    }
                    if c.z >= zb[p] - 0.004 {
                        ext[ti as usize] = true;
                    }
                }
                (vis, ext)
            },
        )
        .reduce(
            || (vec![false; nt], vec![false; nt]),
            |(mut a, mut b), (c, d)| {
                for (x, y) in a.iter_mut().zip(c) {
                    *x |= y;
                }
                for (x, y) in b.iter_mut().zip(d) {
                    *x |= y;
                }
                (a, b)
            },
        );
    println!("visibility done in {:.1} s", t0.elapsed().as_secs_f32());
    (vis, ext)
}
