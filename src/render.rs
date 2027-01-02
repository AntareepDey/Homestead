//! Frame graph (per frame):
//! grass cull (compute) → sky-view LUT → SH ambient (compute) → [sun-visibility map] → 2 shadow cascades
//! → main pass (jittered, HDR + G-buffer + indirect light) → GTAO (half res) → reflections composite
//! (SSR + analytic fallback, AO on indirect light) → TAAU to output resolution (history ping-pong)
//! → bloom down chain → eye adaptation (compute) → bloom up chain → light shafts → AgX final + RCAS.
use crate::mesh::*;
use crate::sim::*;
use glam::Vec3;
use wgpu::util::DeviceExt;

const HDR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
pub const SHADOW_RES: u32 = 2048;
const BLOOM_MIPS: u32 = 6;
const CULL_W: u32 = 800;
const GRASS_BASE: [u64; 3] = [0, 128_000, 288_000]; // must match cs_grass in grass.wgsl
const GRASS_CAP: [u64; 3] = [128_000, 160_000, 192_000];
const GRASS_VERTS: [u32; 3] = [15, 9, 5];
pub const SUN_I: f32 = 20.0;
/// Profiled passes, in order (see `Gpu::draw`).
pub const PROF_NAMES: [&str; 15] = ["cull", "lut", "sh", "sunvis", "shadow0", "shadow1", "main", "ao", "composite", "taa", "bloom_down0", "exposure", "bloom_up0", "god", "final"];
const PROF_SLOTS: usize = 15;
/// Nozzle view: one row of texels across the spray fan.
pub const NZ_W: u32 = 64;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Uniforms {
    pub vp: [[f32; 4]; 4],
    pub ivp: [[f32; 4]; 4],
    pub light_vp0: [[f32; 4]; 4],
    pub light_vp1: [[f32; 4]; 4],
    pub cam: [f32; 4],
    pub light: [f32; 4],
    pub light_rad: [f32; 4],
    pub sun: [f32; 4],
    pub fog: [f32; 4],
    pub env: [f32; 4],
    pub grass: [f32; 4],
    pub player: [f32; 4],
    pub screen: [f32; 4],
    pub misc: [f32; 4],
    pub frame: [f32; 4],
    pub fx: [f32; 4],
    pub wind: [f32; 4],
    pub season: [f32; 4],
    pub dig: [f32; 4],
}
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct PostU {
    pub sun_uv: [f32; 4],
    pub params: [f32; 4],
    pub sizes: [f32; 4],
    pub expo: [f32; 4],
    pub taa: [f32; 4],
    pub ivp: [[f32; 4]; 4],
    pub prev_vp: [[f32; 4]; 4],
    pub dof: [f32; 4],
}

/// Sun transmittance through the atmosphere (same model as the shaders), for direct light colour.
pub fn sun_transmittance(sun: Vec3) -> Vec3 {
    const RG: f32 = 6_360_000.0;
    const RT: f32 = 6_460_000.0;
    if sun.y < -0.12 {
        return Vec3::ZERO;
    }
    let ro = Vec3::new(0.0, RG + 2.0, 0.0);
    let b = ro.dot(sun);
    let dg = b * b - (ro.length_squared() - RG * RG);
    if dg > 0.0 && -b - dg.sqrt() > 0.0 {
        return Vec3::ZERO;
    }
    let t = -b + (b * b - (ro.length_squared() - RT * RT)).sqrt();
    let n = 48;
    let dt = t / n as f32;
    let mut od = Vec3::ZERO;
    for i in 0..n {
        let h = (ro + sun * (i as f32 + 0.5) * dt).length() - RG;
        let r = (-h / 8000.0).exp();
        let m = (-h / 1200.0).exp();
        let o = (1.0 - (h - 25000.0).abs() / 15000.0).max(0.0);
        od += (Vec3::new(5.802e-6, 13.558e-6, 33.1e-6) * r + Vec3::splat(4.44e-6 * m) + Vec3::new(0.65e-6, 1.881e-6, 0.085e-6) * o) * dt;
    }
    Vec3::new((-od.x).exp(), (-od.y).exp(), (-od.z).exp())
}

/// Tileable 64³ cloud noise: r = Perlin-Worley base shape, g = Worley fbm detail.
fn cloud_noise() -> Vec<u8> {
    const N: i32 = 64;
    let h3 = |x: i32, y: i32, z: i32, s: u64| (hash(s ^ hash((x as u64) ^ hash((y as u64) ^ hash(z as u64)))) >> 40) as f32 / 16_777_216.0;
    let value = |p: Vec3, per: i32, s: u64| {
        let i = p.floor();
        let f = p - i;
        let f = f * f * (Vec3::splat(3.0) - 2.0 * f);
        let w = |a: i32| a.rem_euclid(per);
        let (x, y, z) = (i.x as i32, i.y as i32, i.z as i32);
        let c = |dx: i32, dy: i32, dz: i32| h3(w(x + dx), w(y + dy), w(z + dz), s);
        let l = |a: f32, b: f32, t: f32| a + (b - a) * t;
        l(l(l(c(0, 0, 0), c(1, 0, 0), f.x), l(c(0, 1, 0), c(1, 1, 0), f.x), f.y), l(l(c(0, 0, 1), c(1, 0, 1), f.x), l(c(0, 1, 1), c(1, 1, 1), f.x), f.y), f.z)
    };
    let worley = |p: Vec3, per: i32, s: u64| {
        let i = p.floor();
        let mut d = 9.0f32;
        for dz in -1..=1 {
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let c = i + Vec3::new(dx as f32, dy as f32, dz as f32);
                    let (x, y, z) = ((c.x as i32).rem_euclid(per), (c.y as i32).rem_euclid(per), (c.z as i32).rem_euclid(per));
                    let fp = c + Vec3::new(h3(x, y, z, s), h3(x, y, z, s + 1), h3(x, y, z, s + 2));
                    d = d.min((fp - p).length());
                }
            }
        }
        d.min(1.0)
    };
    let mut out = vec![0u8; (N * N * N * 4) as usize];
    for z in 0..N {
        for y in 0..N {
            for x in 0..N {
                let p = Vec3::new(x as f32, y as f32, z as f32) / N as f32;
                let perlin = 0.5 * value(p * 4.0, 4, 1) + 0.25 * value(p * 8.0, 8, 2) + 0.125 * value(p * 16.0, 16, 3) + 0.0625 * value(p * 32.0, 32, 4);
                let w4 = 1.0 - worley(p * 4.0, 4, 10);
                let w8 = 1.0 - worley(p * 8.0, 8, 20);
                let w16 = 1.0 - worley(p * 16.0, 16, 30);
                let base = (perlin * 1.07 + (w4 * 0.625 + w8 * 0.25 + w16 * 0.125) * 0.55 - 0.32).clamp(0.0, 1.0);
                let detail = w8 * 0.5 + w16 * 0.35 + (1.0 - worley(p * 32.0, 32, 40)) * 0.15;
                let i = ((z * N * N + y * N + x) * 4) as usize;
                out[i] = (base * 255.0) as u8;
                out[i + 1] = (detail * 255.0) as u8;
                out[i + 2] = (perlin * 255.0) as u8;
                out[i + 3] = 255;
            }
        }
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn tex2d(device: &wgpu::Device, w: u32, h: u32, format: wgpu::TextureFormat, usage: wgpu::TextureUsages, mips: u32, samples: u32, layers: u32) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d { width: w.max(1), height: h.max(1), depth_or_array_layers: layers },
        mip_level_count: mips,
        sample_count: samples,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}
#[allow(clippy::too_many_arguments)]
fn write_rect(q: &wgpu::Queue, t: &wgpu::Texture, x: usize, y: usize, w: usize, h: usize, bpp: usize, data: &[u8]) {
    q.write_texture(
        wgpu::TexelCopyTextureInfo { texture: t, mip_level: 0, origin: wgpu::Origin3d { x: x as u32, y: y as u32, z: 0 }, aspect: wgpu::TextureAspect::All },
        data,
        wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some((w * bpp) as u32), rows_per_image: None },
        wgpu::Extent3d { width: w as u32, height: h as u32, depth_or_array_layers: 1 },
    );
}
fn tv(t: &wgpu::Texture) -> wgpu::TextureView {
    t.create_view(&Default::default())
}

struct Targets {
    iw: u32,
    ih: u32,
    color: wgpu::TextureView,
    gbuf: wgpu::TextureView,
    amb: wgpu::TextureView,
    depth: wgpu::TextureView,
    ao: wgpu::TextureView,
    hdr2: wgpu::TextureView,
    hist: [wgpu::TextureView; 2],
    bloom: Vec<wgpu::TextureView>,
    god: wgpu::TextureView,
    g_comp: wgpu::BindGroup,
    g_ao: wgpu::BindGroup,
    g_taa: [wgpu::BindGroup; 2],
    g_down0: [wgpu::BindGroup; 2],
    g_down: Vec<wgpu::BindGroup>,
    g_up: Vec<wgpu::BindGroup>,
    g_exp: wgpu::BindGroup,
    g_god: wgpu::BindGroup,
    g_final: [wgpu::BindGroup; 2],
}

/// The house (tools/housebake): one quantized mesh, LOD0 indices grouped by washable wall (each group binds its
/// surface's grime), LOD1 for the shadow cascades, and two tiling-material texture arrays.
struct HouseGpu {
    vb: wgpu::Buffer,
    ib: wgpu::Buffer,
    groups: Vec<(Option<usize>, std::ops::Range<u32>)>,
    lod1: std::ops::Range<u32>,
    g: wgpu::BindGroup,
}
/// Bounding sphere of the house for culling (game space, matches the bake's placement).
const HOUSE_C: Vec3 = Vec3::new(29.6, 5.0, 12.85);
const HOUSE_R: f32 = 17.5;
/// Quantization box of house.bin positions (tools/housebake QMIN/QEXT, scene.wgsl HOUSE_MIN/HOUSE_EXT).
const HOUSE_MIN: Vec3 = Vec3::new(18.0, -0.5, -1.0);
const HOUSE_EXT: Vec3 = Vec3::new(24.0, 13.0, 28.0);

/// The car (tools/carbake): one quantized mesh with LOD0 (cabin included), its glass (drawn blended, last) and
/// LOD1 (exterior shell: distance and shadows), plus the five material texture arrays.
struct CarGpu {
    vb: wgpu::Buffer,
    ib: wgpu::Buffer,
    lod0: std::ops::Range<u32>,
    glass: std::ops::Range<u32>,
    lod1: std::ops::Range<u32>,
    g: wgpu::BindGroup,
}
const CAR_C: Vec3 = Vec3::new(13.06, 0.65, 7.275);
const CAR_R: f32 = 2.5;
/// LOD0 inside this camera distance (m); beyond it the shell and opaque glass
const CAR_LOD_DIST: f32 = 11.0;

/// RGBA8 image (`layers` square layers stacked vertically) plus its box-filtered mip chain, layer-major.
fn mip_chain(data: &[u8], size: u32, layers: u32) -> Vec<u8> {
    let mut all = Vec::with_capacity(data.len() * 4 / 3 + 64);
    for layer in data.chunks_exact((size * size * 4) as usize).take(layers as usize) {
        all.extend_from_slice(layer);
        let (mut lvl, mut w) = (layer.to_vec(), size as usize);
        while w > 1 {
            let h = w / 2;
            let mut next = vec![0u8; h * h * 4];
            for y in 0..h {
                for x in 0..h {
                    for c in 0..4 {
                        let at = |dx: usize, dy: usize| lvl[((y * 2 + dy) * w + x * 2 + dx) * 4 + c] as u32;
                        next[(y * h + x) * 4 + c] = ((at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1) + 2) / 4) as u8;
                    }
                }
            }
            all.extend(&next);
            (lvl, w) = (next, h);
        }
    }
    all
}

struct DogGpu {
    vb: wgpu::Buffer,
    ib: wgpu::Buffer,
    lods: [std::ops::Range<u32>; 2], // index ranges: near, far + shadow
    g: wgpu::BindGroup,
}

struct Layouts {
    comp: wgpu::BindGroupLayout,
    aol: wgpu::BindGroupLayout,
    taa: wgpu::BindGroupLayout,
    post: wgpu::BindGroupLayout,
    fin: wgpu::BindGroupLayout,
    exp: wgpu::BindGroupLayout,
}

/// Ground texture array (set_ground): side and mip count.
const GROUND_N: u32 = 1024;
const GROUND_MIPS: u32 = 11;
/// Crop leaf grids (quads across, along): near, far. Must match `crop_vert` in scene.wgsl.
const CROP_GRIDS: [(u32, u32); 2] = [(5, 9), (3, 4)];
pub struct Gpu {
    _instance: wgpu::Instance, // Chromium aborts mapAsync once the instance is gone
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    pub quality: u32,
    /// Dev: bit mask of passes to skip (profiling). 1 grass, 2 shadows, 4 leaves, 8 static meshes, 16 ao, 32 composite, 64 bloom, 128 taa, 256 cull, 512 sky, 1024 house, 2048 car
    pub skip: u32,
    frame: u64,
    /// GPU timestamp profiler (when the adapter exposes timestamp-query)
    prof: Option<(wgpu::QuerySet, wgpu::Buffer, wgpu::Buffer)>,
    prof_busy: std::rc::Rc<std::cell::Cell<bool>>,
    pub prof_ms: std::rc::Rc<std::cell::RefCell<Vec<f64>>>,
    prof_on: bool,
    ubuf: wgpu::Buffer,
    pbuf: wgpu::Buffer,
    cascade_bufs: [wgpu::Buffer; 2],
    turf: wgpu::Texture,
    trample: wgpu::Texture,
    c1_mat: [[f32; 4]; 4],
    reset: u32,
    sunvis: wgpu::TextureView,
    sky_lut: wgpu::TextureView,
    shadow_layers: [wgpu::TextureView; 2],
    args: wgpu::Buffer,
    expo: wgpu::Buffer,
    surfs: Vec<(wgpu::Texture, wgpu::Texture, wgpu::Texture, wgpu::BindGroup)>,
    snow_tex: wgpu::Texture,
    leaf_tex: wgpu::Texture,
    nz_ubuf: wgpu::Buffer,
    g_nz: wgpu::BindGroup,
    nz_color: wgpu::Texture,
    nz_depth: wgpu::TextureView,
    nz_read: wgpu::Buffer,
    nz_busy: std::rc::Rc<std::cell::Cell<bool>>,
    /// Nozzle-view samples (NZ_W texels of [id+cos, u, v, t]) once the readback lands.
    pub nz_out: std::rc::Rc<std::cell::RefCell<Option<Vec<[f32; 4]>>>>,
    p_nz_surf: wgpu::RenderPipeline,
    p_nz_mesh: wgpu::RenderPipeline,
    p_nz_ground: wgpu::RenderPipeline,
    static_vb: wgpu::Buffer,
    static_ib: wgpu::Buffer,
    static_lot: u32,
    /// static geometry sorted into spatial tiles, frustum-culled per view and per shadow cascade
    static_chunks: Vec<Chunk>,
    hist_fmt: wgpu::TextureFormat,
    leaf_vb: wgpu::Buffer,
    leaf_ib: wgpu::Buffer,
    chunks: Vec<Chunk>,
    dyn_vb: wgpu::Buffer,
    /// slowly changing props (plants, placed items, hedge growth…): uploaded only when rebuilt
    props_vb: wgpu::Buffer,
    props_n: u32,
    /// props vertices [0, props_opaque) are opaque; the rest is glass (the greenhouse roof vents)
    pub props_opaque: u32,
    /// instanced crop plants (props.rs `crops`): group sizes [near many-leaved, near few, far many, far few]
    /// greenhouse glazing (mesh.rs `greenhouse`), blended over everything opaque
    glass_vb: wgpu::Buffer,
    glass_n: u32,
    p_glass: wgpu::RenderPipeline,
    crop_vb: wgpu::Buffer,
    crop_ib: wgpu::Buffer,
    ground: wgpu::Texture,
    crop_n: [u32; 4],
    p_crop: wgpu::RenderPipeline,
    p_crop_cut: wgpu::RenderPipeline,
    p_sh_crop: wgpu::RenderPipeline,
    /// the dog: static quantized mesh (once its assets have been fetched), posed per frame by a uniform (scene.wgsl vs_dog)
    dog: Option<DogGpu>,
    bgl_dog: wgpu::BindGroupLayout,
    dog_ub: wgpu::Buffer,
    /// this frame: (lod, fur shells) or None
    dog_draw: Option<(usize, u32)>,
    p_dog: wgpu::RenderPipeline,
    p_dog_fur: wgpu::RenderPipeline,
    p_sh_dog: wgpu::RenderPipeline,
    /// the house model, once the worker has fetched its assets
    house: Option<HouseGpu>,
    bgl_house: wgpu::BindGroupLayout,
    p_house: wgpu::RenderPipeline,
    p_sh_house: wgpu::RenderPipeline,
    p_nz_house: wgpu::RenderPipeline,
    /// surface bind group for house faces that are not on a washable wall (S.size = 0: no grime)
    g_nosurf: wgpu::BindGroup,
    /// the car model, once the worker has fetched its assets
    car: Option<CarGpu>,
    p_car: wgpu::RenderPipeline,
    p_car_glass: wgpu::RenderPipeline,
    p_sh_car: wgpu::RenderPipeline,
    p_nz_car: wgpu::RenderPipeline,
    sampler: wgpu::Sampler,
    g_scene: wgpu::BindGroup,
    g_atmo: wgpu::BindGroup,
    g_shc: wgpu::BindGroup,
    g_sv: wgpu::BindGroup,
    g_cull0: wgpu::BindGroup,
    g_cull1: wgpu::BindGroup,
    g_sg: [wgpu::BindGroup; 2],
    g_grass: [wgpu::BindGroup; 3],
    layouts: Layouts,
    p_cull: wgpu::ComputePipeline,
    p_sh: wgpu::ComputePipeline,
    p_exp: wgpu::ComputePipeline,
    p_lut: wgpu::RenderPipeline,
    p_sunvis: wgpu::RenderPipeline,
    p_sh_mesh: wgpu::RenderPipeline,
    p_sh_leaf: wgpu::RenderPipeline,
    #[allow(dead_code)] // grass shadow casting is off by default (see draw)
    p_sh_grass: wgpu::RenderPipeline,
    p_ground: wgpu::RenderPipeline,
    p_surf: wgpu::RenderPipeline,
    p_mesh: wgpu::RenderPipeline,
    p_leaf: wgpu::RenderPipeline,
    p_grass: wgpu::RenderPipeline,
    p_sky: wgpu::RenderPipeline,
    p_blend: wgpu::RenderPipeline,
    p_comp: wgpu::RenderPipeline,
    p_down_first: wgpu::RenderPipeline,
    p_down: wgpu::RenderPipeline,
    p_up: wgpu::RenderPipeline,
    p_god: wgpu::RenderPipeline,
    p_final: wgpu::RenderPipeline,
    p_ao: wgpu::RenderPipeline,
    p_taa: wgpu::RenderPipeline,
    t: Targets,
    /// Photo mode: RGBA pixels land here once the GPU readback completes.
    pub photo: std::rc::Rc<std::cell::RefCell<Option<Vec<u8>>>>,
}

use wgpu::{BindGroupLayoutEntry as E, BindingType as B, ShaderStages as St};
fn ent(binding: u32, visibility: St, ty: B) -> E {
    E { binding, visibility, ty, count: None }
}
fn ub() -> B {
    B::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }
}
fn sb(read_only: bool) -> B {
    B::Buffer { ty: wgpu::BufferBindingType::Storage { read_only }, has_dynamic_offset: false, min_binding_size: None }
}
fn tx(st: wgpu::TextureSampleType, dim: wgpu::TextureViewDimension, ms: bool) -> B {
    B::Texture { sample_type: st, view_dimension: dim, multisampled: ms }
}
fn txf() -> B {
    tx(wgpu::TextureSampleType::Float { filterable: true }, wgpu::TextureViewDimension::D2, false)
}
fn bge(binding: u32, resource: wgpu::BindingResource<'_>) -> wgpu::BindGroupEntry<'_> {
    wgpu::BindGroupEntry { binding, resource }
}

/// Foliage chunks overlapping a view: frustum (perspective) or cascade box (orthographic), as merged vertex ranges.
/// Identical vertices stored once: (unique vertices, one index per original vertex, in order).
fn dedup<T: bytemuck::Pod>(v: &[T]) -> (Vec<T>, Vec<u32>) {
    let sz = std::mem::size_of::<T>();
    let bytes: &[u8] = bytemuck::cast_slice(v);
    let mut seen: std::collections::HashMap<&[u8], u32> = std::collections::HashMap::with_capacity(v.len() / 2);
    let (mut out, mut idx) = (Vec::with_capacity(v.len() / 2), Vec::with_capacity(v.len()));
    for (k, x) in v.iter().enumerate() {
        let id = *seen.entry(&bytes[k * sz..(k + 1) * sz]).or_insert_with(|| {
            out.push(*x);
            out.len() as u32 - 1
        });
        idx.push(id);
    }
    (out, idx)
}
fn visible_ranges(chunks: &[Chunk], m: glam::Mat4, ortho_r: Option<f32>) -> Vec<(u32, u32)> {
    let rows = [m.row(0), m.row(1), m.row(2), m.row(3)];
    let planes = [rows[3] + rows[0], rows[3] - rows[0], rows[3] + rows[1], rows[3] - rows[1], rows[2], rows[3] - rows[2]];
    let mut out: Vec<(u32, u32)> = Vec::new();
    for ch in chunks {
        let vis = match ortho_r {
            Some(r) => {
                let p = m * ch.c.extend(1.0);
                let k = 1.0 + ch.r / r;
                p.x.abs() < k && p.y.abs() < k
            }
            None => planes.iter().all(|pl| {
                let n = pl.truncate();
                (n.dot(ch.c) + pl.w) / n.length() > -ch.r
            }),
        };
        if vis {
            match out.last_mut() {
                Some(l) if l.0 + l.1 == ch.start => l.1 += ch.count,
                _ => out.push((ch.start, ch.count)),
            }
        }
    }
    out
}

/// Sort static triangles into spatial tiles (12 m on the lot, 60 m for the horizon scenery) so whole tiles can be
/// frustum-culled. Lot triangles stay before `split`, so shadow passes can still skip the horizon.
fn tile_static(geo: Vec<V>, split: usize) -> (Vec<V>, Vec<Chunk>) {
    let mut tris: Vec<(u64, [V; 3])> = geo
        .chunks_exact(3)
        .enumerate()
        .map(|(k, t)| {
            let c = (Vec3::from(t[0].p) + Vec3::from(t[1].p) + Vec3::from(t[2].p)) / 3.0;
            let far = k * 3 >= split;
            let sz = if far { 60.0 } else { 12.0 };
            let (tx, tz) = (((c.x + 2000.0) / sz) as u64, ((c.z + 2000.0) / sz) as u64);
            ((far as u64) << 40 | tx << 20 | tz, [t[0], t[1], t[2]])
        })
        .collect();
    tris.sort_by_key(|t| t.0);
    let mut out = Vec::with_capacity(geo.len());
    let mut chunks: Vec<Chunk> = vec![];
    let mut i = 0;
    while i < tris.len() {
        let key = tris[i].0;
        let start = out.len() as u32;
        let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
        while i < tris.len() && tris[i].0 == key {
            for v in &tris[i].1 {
                lo = lo.min(Vec3::from(v.p));
                hi = hi.max(Vec3::from(v.p));
                out.push(*v);
            }
            i += 1;
        }
        chunks.push(Chunk { start, count: out.len() as u32 - start, c: (lo + hi) * 0.5, r: (hi - lo).length() * 0.5 + 1.2 }); // margin: crowns and trunks sway in the wind
    }
    (out, chunks)
}

struct Pd<'a> {
    m: &'a wgpu::ShaderModule,
    vs: &'a str,
    fs: Option<&'a str>,
    layout: &'a wgpu::PipelineLayout,
    vb: Option<wgpu::VertexBufferLayout<'a>>,
    strip: bool,
    targets: Vec<Option<wgpu::ColorTargetState>>,
    depth: Option<(bool, wgpu::CompareFunction, bool)>,
    samples: u32,
    a2c: bool,
}

impl Gpu {
    pub async fn new(canvas: web_sys::OffscreenCanvas) -> Result<Self, String> {
        let (w, h) = (canvas.width().max(1), canvas.height().max(1));
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor { backends: wgpu::Backends::BROWSER_WEBGPU, ..wgpu::InstanceDescriptor::new_without_display_handle() });
        let surface = instance.create_surface(wgpu::SurfaceTarget::OffscreenCanvas(canvas)).map_err(|e| e.to_string())?;
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions { power_preference: wgpu::PowerPreference::HighPerformance, compatible_surface: Some(&surface), ..Default::default() })
            .await
            .map_err(|e| e.to_string())?;
        let ts = adapter.features().contains(wgpu::Features::TIMESTAMP_QUERY);
        let rg11 = adapter.features().contains(wgpu::Features::RG11B10UFLOAT_RENDERABLE);
        let hist_fmt = if rg11 { wgpu::TextureFormat::Rg11b10Ufloat } else { HDR };
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor { required_features: (if ts { wgpu::Features::TIMESTAMP_QUERY } else { wgpu::Features::empty() }) | (if rg11 { wgpu::Features::RG11B10UFLOAT_RENDERABLE } else { wgpu::Features::empty() }), ..Default::default() })
            .await
            .map_err(|e| e.to_string())?;
        let prof = ts.then(|| {
            let n = PROF_SLOTS as u64 * 2;
            (
                device.create_query_set(&wgpu::QuerySetDescriptor { label: Some("prof"), ty: wgpu::QueryType::Timestamp, count: n as u32 }),
                device.create_buffer(&wgpu::BufferDescriptor { label: None, size: n * 8, usage: wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC, mapped_at_creation: false }),
                device.create_buffer(&wgpu::BufferDescriptor { label: None, size: n * 8, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false }),
            )
        });
        device.on_uncaptured_error(std::sync::Arc::new(|e: wgpu::Error| web_sys::console::error_1(&format!("GPU error: {e}").into())));
        let caps = surface.get_capabilities(&adapter);
        let format = caps.formats.iter().copied().find(|f| f.remove_srgb_suffix() == *f).unwrap_or(caps.formats[0]);
        let mut config = surface.get_default_config(&adapter, w, h).ok_or("surface not supported")?;
        config.format = format;
        surface.configure(&device, &config);

        let scene_src = [include_str!("shaders/common.wgsl"), include_str!("shaders/scene.wgsl"), include_str!("shaders/grass.wgsl")].concat();
        let sm = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("scene"), source: wgpu::ShaderSource::Wgsl(scene_src.into()) });
        let pm = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("post"), source: wgpu::ShaderSource::Wgsl(include_str!("shaders/post.wgsl").into()) });

        let (vf, v, f, c) = (St::VERTEX | St::FRAGMENT, St::VERTEX, St::FRAGMENT, St::COMPUTE);
        use wgpu::TextureSampleType as Ts;
        use wgpu::TextureViewDimension as Td;
        let mk_bgl = |entries: &[E]| device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: None, entries });
        let samp_f = || B::Sampler(wgpu::SamplerBindingType::Filtering);
        let bgl_scene = mk_bgl(&[
            ent(0, vf, ub()),
            ent(1, vf, tx(Ts::Uint, Td::D2, false)),
            ent(2, vf, samp_f()),
            ent(3, vf, sb(true)),
            ent(4, vf, txf()),
            ent(5, vf, tx(Ts::Depth, Td::D2Array, false)),
            ent(6, vf, B::Sampler(wgpu::SamplerBindingType::Comparison)),
            ent(7, vf, txf()),
            ent(8, vf, sb(true)),
            ent(9, vf, tx(Ts::Float { filterable: true }, Td::D3, false)),
            ent(10, vf, samp_f()),
            ent(21, f, txf()),
            ent(22, f, tx(Ts::Float { filterable: false }, Td::D2, false)),
            ent(23, f, txf()),
            ent(24, f, txf()),
            ent(26, f, txf()),
            ent(27, vf, tx(Ts::Float { filterable: true }, Td::D2Array, false)), // ground textures (lawn, gravel)
            ent(28, vf, samp_f()),
        ]);
        let bgl_sg = mk_bgl(&[ent(0, vf, ub()), ent(1, v, tx(Ts::Uint, Td::D2, false)), ent(11, v, ub())]);
        let bgl_ginst = mk_bgl(&[ent(3, v, sb(true))]);
        let bgl_cull0 = mk_bgl(&[
            ent(0, c, ub()),
            ent(1, c, tx(Ts::Uint, Td::D2, false)),
            ent(2, c, samp_f()),
            ent(4, c, txf()),
            ent(5, c, tx(Ts::Depth, Td::D2Array, false)),
            ent(6, c, B::Sampler(wgpu::SamplerBindingType::Comparison)),
            ent(7, c, txf()),
            ent(9, c, tx(Ts::Float { filterable: true }, Td::D3, false)),
            ent(10, c, samp_f()),
            ent(20, c, tx(Ts::Float { filterable: false }, Td::D2, false)),
            ent(27, c, tx(Ts::Float { filterable: true }, Td::D2Array, false)),
            ent(28, c, samp_f()),
        ]);
        let bgl_cull1 = mk_bgl(&[ent(13, c, sb(false)), ent(14, c, sb(false))]);
        let bgl_atmo = mk_bgl(&[ent(0, f, ub())]);
        let bgl_shc = mk_bgl(&[ent(0, c, ub()), ent(2, c, samp_f()), ent(7, c, txf()), ent(12, c, sb(false))]);
        let bgl_sv = mk_bgl(&[ent(0, f, ub()), ent(3, f, sb(true))]);
        let bgl_dog = mk_bgl(&[ent(30, vf, ub()), ent(31, f, txf()), ent(32, f, txf())]);
        let bgl_surf = mk_bgl(&[ent(15, vf, ub()), ent(16, f, txf()), ent(17, f, tx(Ts::Float { filterable: false }, Td::D2, false)), ent(25, f, txf())]);
        let bgl_house = mk_bgl(&[ent(33, f, tx(Ts::Float { filterable: true }, Td::D2Array, false)), ent(34, f, tx(Ts::Float { filterable: true }, Td::D2Array, false)), ent(35, f, samp_f())]);
        let layouts = Layouts {
            comp: mk_bgl(&[ent(6, f, txf()), ent(7, f, tx(Ts::Float { filterable: false }, Td::D2, false)), ent(8, f, tx(Ts::Depth, Td::D2, false)), ent(18, f, tx(Ts::Float { filterable: false }, Td::D2, false)), ent(19, f, txf())]),
            aol: mk_bgl(&[ent(7, f, tx(Ts::Float { filterable: false }, Td::D2, false)), ent(8, f, tx(Ts::Depth, Td::D2, false))]),
            taa: mk_bgl(&[ent(0, f, ub()), ent(1, f, samp_f()), ent(2, f, tx(Ts::Float { filterable: false }, Td::D2, false)), ent(3, f, txf()), ent(7, f, tx(Ts::Depth, Td::D2, false))]),
            post: mk_bgl(&[ent(0, f, ub()), ent(1, f, samp_f()), ent(2, f, txf())]),
            fin: mk_bgl(&[ent(0, f, ub()), ent(1, f, samp_f()), ent(2, f, txf()), ent(3, f, txf()), ent(4, f, txf()), ent(5, f, sb(true)), ent(7, f, tx(Ts::Depth, Td::D2, false))]),
            exp: mk_bgl(&[ent(0, c, ub()), ent(2, c, tx(Ts::Float { filterable: false }, Td::D2, false)), ent(6, c, sb(false))]),
        };
        let lay = |g: &[&wgpu::BindGroupLayout]| {
            let v: Vec<Option<&wgpu::BindGroupLayout>> = g.iter().map(|x| Some(*x)).collect();
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &v, immediate_size: 0 })
        };

        let v_mesh = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<V>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x4],
        };
        let v_leaf = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<FV>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x3, 3 => Float32x2, 4 => Float32x3],
        };
        let rp_c = |d: Pd, cull: Option<wgpu::Face>| {
            let vbs = [d.vb];
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(d.vs),
                layout: Some(d.layout),
                vertex: wgpu::VertexState { module: d.m, entry_point: Some(d.vs), compilation_options: Default::default(), buffers: if vbs[0].is_some() { &vbs } else { &[] } },
                primitive: wgpu::PrimitiveState { topology: if d.strip { wgpu::PrimitiveTopology::TriangleStrip } else { wgpu::PrimitiveTopology::TriangleList }, cull_mode: cull, ..Default::default() },
                depth_stencil: d.depth.map(|(write, cmp, bias)| wgpu::DepthStencilState {
                    format: DEPTH,
                    depth_write_enabled: Some(write),
                    depth_compare: Some(cmp),
                    stencil: Default::default(),
                    bias: if bias { wgpu::DepthBiasState { constant: 2, slope_scale: 2.0, clamp: 0.0 } } else { Default::default() },
                }),
                multisample: wgpu::MultisampleState { count: d.samples, mask: !0, alpha_to_coverage_enabled: d.a2c },
                fragment: d.fs.map(|fs| wgpu::FragmentState { module: d.m, entry_point: Some(fs), compilation_options: Default::default(), targets: &d.targets }),
                multiview_mask: None,
                cache: None,
            })
        };
        let rp = |d: Pd| rp_c(d, None);
        let cp = |m: &wgpu::ShaderModule, e: &str, layout: &wgpu::PipelineLayout| {
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor { label: Some(e), layout: Some(layout), module: m, entry_point: Some(e), compilation_options: Default::default(), cache: None })
        };
        let ct = |fmt: wgpu::TextureFormat, blend: Option<wgpu::BlendState>| Some(wgpu::ColorTargetState { format: fmt, blend, write_mask: wgpu::ColorWrites::ALL });
        let main_t = || vec![ct(HDR, None), ct(HDR, None), ct(HDR, None)];
        const MSAA: u32 = 1;
        use wgpu::CompareFunction::{Less, LessEqual};
        let l_scene = lay(&[&bgl_scene]);
        let l_surf = lay(&[&bgl_scene, &bgl_surf]);
        let l_grass = lay(&[&bgl_scene, &bgl_ginst]);
        let l_comp = lay(&[&bgl_scene, &layouts.comp]);
        let l_sg = lay(&[&bgl_sg]);
        let l_sg_grass = lay(&[&bgl_sg, &bgl_ginst]);
        let l_post = lay(&[&layouts.post]);
        let l_final = lay(&[&layouts.fin]);
        let l_atmo = lay(&[&bgl_atmo]);
        let l_sv = lay(&[&bgl_sv]);

        let msd = Some((true, Less, false));
        let full = |m, fs, layout, fmt| rp(Pd { m, vs: if std::ptr::eq(m, &pm) { "vs_post" } else { "vs_full" }, fs: Some(fs), layout, vb: None, strip: false, targets: vec![ct(fmt, None)], depth: None, samples: 1, a2c: false });
        let p_ground = rp(Pd { m: &sm, vs: "vs_ground", fs: Some("fs_ground"), layout: &l_scene, vb: None, strip: false, targets: main_t(), depth: msd, samples: MSAA, a2c: false });
        let p_surf = rp(Pd { m: &sm, vs: "vs_surf", fs: Some("fs_surf"), layout: &l_surf, vb: None, strip: false, targets: main_t(), depth: msd, samples: MSAA, a2c: false });
        let p_mesh = rp(Pd { m: &sm, vs: "vs_mesh", fs: Some("fs_mesh"), layout: &l_scene, vb: Some(v_mesh.clone()), strip: false, targets: main_t(), depth: msd, samples: MSAA, a2c: false });
        let p_leaf = rp(Pd { m: &sm, vs: "vs_leaf", fs: Some("fs_leaf"), layout: &l_scene, vb: Some(v_leaf.clone()), strip: false, targets: main_t(), depth: msd, samples: MSAA, a2c: false });
        let p_grass = rp(Pd { m: &sm, vs: "vs_grass", fs: Some("fs_grass"), layout: &l_grass, vb: None, strip: true, targets: main_t(), depth: msd, samples: MSAA, a2c: false });
        let p_sky = rp(Pd { m: &sm, vs: "vs_sky", fs: Some("fs_sky"), layout: &l_scene, vb: None, strip: false, targets: main_t(), depth: Some((false, LessEqual, false)), samples: MSAA, a2c: false });
        let p_blend = rp(Pd {
            m: &sm,
            vs: "vs_mesh",
            fs: Some("fs_blend"),
            layout: &l_scene,
            vb: Some(v_mesh.clone()),
            strip: false,
            targets: vec![
                ct(HDR, Some(wgpu::BlendState::ALPHA_BLENDING)),
                Some(wgpu::ColorTargetState { format: HDR, blend: None, write_mask: wgpu::ColorWrites::empty() }),
                Some(wgpu::ColorTargetState { format: HDR, blend: None, write_mask: wgpu::ColorWrites::empty() }),
            ],
            depth: Some((false, Less, false)),
            samples: MSAA,
            a2c: false,
        });
        let sh_d = Some((true, Less, true));
        let v_dog = wgpu::VertexBufferLayout {
            array_stride: 16,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &wgpu::vertex_attr_array![0 => Uint16x4, 1 => Snorm8x4, 2 => Unorm16x2],
        };
        let p_dog = rp(Pd { m: &sm, vs: "vs_dog", fs: Some("fs_dog"), layout: &lay(&[&bgl_scene, &bgl_dog]), vb: Some(v_dog.clone()), strip: false, targets: main_t(), depth: msd, samples: MSAA, a2c: false });
        let p_dog_fur = rp(Pd { m: &sm, vs: "vs_dog_fur", fs: Some("fs_dog_fur"), layout: &lay(&[&bgl_scene, &bgl_dog]), vb: Some(v_dog.clone()), strip: false, targets: main_t(), depth: msd, samples: MSAA, a2c: false });
        let p_sh_dog = rp(Pd { m: &sm, vs: "vs_shadow_dog", fs: None, layout: &lay(&[&bgl_sg, &bgl_dog]), vb: Some(v_dog), strip: false, targets: vec![], depth: sh_d, samples: 1, a2c: false });
        let v_house = wgpu::VertexBufferLayout {
            array_stride: 20,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &wgpu::vertex_attr_array![0 => Uint16x4, 1 => Snorm8x4, 2 => Float32x2],
        };
        let back = Some(wgpu::Face::Back);
        let p_house = rp_c(Pd { m: &sm, vs: "vs_house", fs: Some("fs_house"), layout: &lay(&[&bgl_scene, &bgl_surf, &bgl_house]), vb: Some(v_house.clone()), strip: false, targets: main_t(), depth: msd, samples: MSAA, a2c: false }, back);
        let v_house_pos = wgpu::VertexBufferLayout { array_stride: 20, step_mode: wgpu::VertexStepMode::Vertex, attributes: &wgpu::vertex_attr_array![0 => Uint16x4] };
        let p_sh_house = rp(Pd { m: &sm, vs: "vs_shadow_house", fs: None, layout: &l_sg, vb: Some(v_house_pos.clone()), strip: false, targets: vec![], depth: sh_d, samples: 1, a2c: false });
        // car: u16 position + material | octahedral snorm16 normal | f32 uv (20 B); textures share the house layout
        let v_car = wgpu::VertexBufferLayout { array_stride: 20, step_mode: wgpu::VertexStepMode::Vertex, attributes: &wgpu::vertex_attr_array![0 => Uint16x4, 1 => Snorm16x2, 2 => Float32x2] };
        let l_car = lay(&[&bgl_scene, &bgl_surf, &bgl_house]);
        let p_car = rp_c(Pd { m: &sm, vs: "vs_car", fs: Some("fs_car"), layout: &l_car, vb: Some(v_car.clone()), strip: false, targets: main_t(), depth: msd, samples: MSAA, a2c: false }, back);
        // glass: premultiplied over the cabin; writes depth and G-buffer so the composite reflects off the pane
        let premul = wgpu::BlendState {
            color: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha, operation: wgpu::BlendOperation::Add },
            alpha: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha, operation: wgpu::BlendOperation::Add },
        };
        let p_car_glass = rp_c(Pd { m: &sm, vs: "vs_car", fs: Some("fs_car_glass"), layout: &l_car, vb: Some(v_car.clone()), strip: false, targets: vec![ct(HDR, Some(premul)), ct(HDR, None), ct(HDR, None)], depth: msd, samples: MSAA, a2c: false }, back);
        // see-through glazing: premultiplied over the scene, no depth or G-buffer writes (it reflects the sky itself)
        let masked = || Some(wgpu::ColorTargetState { format: HDR, blend: None, write_mask: wgpu::ColorWrites::empty() });
        let p_glass = rp(Pd { m: &sm, vs: "vs_mesh", fs: Some("fs_glass"), layout: &l_scene, vb: Some(v_mesh.clone()), strip: false, targets: vec![ct(HDR, Some(premul)), masked(), masked()], depth: Some((false, Less, false)), samples: MSAA, a2c: false });
        let p_sh_car = rp(Pd { m: &sm, vs: "vs_shadow_car", fs: None, layout: &l_sg, vb: Some(v_house_pos), strip: false, targets: vec![], depth: sh_d, samples: 1, a2c: false });
        let p_sh_mesh = rp(Pd { m: &sm, vs: "vs_shadow_mesh", fs: None, layout: &l_sg, vb: Some(v_mesh.clone()), strip: false, targets: vec![], depth: sh_d, samples: 1, a2c: false });
        let p_sh_leaf = rp(Pd { m: &sm, vs: "vs_shadow_leaf", fs: Some("fs_shadow_leaf"), layout: &l_sg, vb: Some(v_leaf.clone()), strip: false, targets: vec![], depth: sh_d, samples: 1, a2c: false });
        // crops: no vertex buffer, the leaves come from the vertex index; one 80 B instance per plant
        let v_crop = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<crate::props::CropI>() as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4, 4 => Float32x4],
        };
        let p_crop = rp(Pd { m: &sm, vs: "vs_crop", fs: Some("fs_crop"), layout: &l_scene, vb: Some(v_crop.clone()), strip: false, targets: main_t(), depth: msd, samples: MSAA, a2c: false });
        let p_crop_cut = rp(Pd { m: &sm, vs: "vs_crop", fs: Some("fs_crop_cut"), layout: &l_scene, vb: Some(v_crop.clone()), strip: false, targets: main_t(), depth: msd, samples: MSAA, a2c: false });
        let p_sh_crop = rp(Pd { m: &sm, vs: "vs_shadow_crop", fs: Some("fs_shadow_crop"), layout: &l_sg, vb: Some(v_crop), strip: false, targets: vec![], depth: sh_d, samples: 1, a2c: false });
        let p_sh_grass = rp(Pd { m: &sm, vs: "vs_grass_shadow", fs: None, layout: &l_sg_grass, vb: None, strip: true, targets: vec![], depth: sh_d, samples: 1, a2c: false });
        let p_lut = full(&sm, "fs_lut", &l_atmo, HDR);
        let p_sunvis = full(&sm, "fs_sunvis", &l_sv, wgpu::TextureFormat::Rgba8Unorm);
        let p_comp = full(&sm, "fs_composite", &l_comp, HDR);
        let p_down_first = full(&pm, "fs_down_first", &l_post, hist_fmt);
        let p_down = full(&pm, "fs_down", &l_post, hist_fmt);
        let add = wgpu::BlendState { color: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add }, alpha: wgpu::BlendComponent::REPLACE };
        let p_up = rp(Pd { m: &pm, vs: "vs_post", fs: Some("fs_up"), layout: &l_post, vb: None, strip: false, targets: vec![ct(hist_fmt, Some(add))], depth: None, samples: 1, a2c: false });
        let p_god = full(&pm, "fs_god", &l_post, HDR);
        let p_final = full(&pm, "fs_final", &l_final, format);
        let l_ao = lay(&[&bgl_scene, &layouts.aol]);
        let l_taa = lay(&[&layouts.taa]);
        let p_ao = full(&sm, "fs_ao", &l_ao, wgpu::TextureFormat::R8Unorm);
        let p_taa = full(&pm, "fs_taa", &l_taa, hist_fmt);
        let nz_t = || vec![ct(wgpu::TextureFormat::Rgba32Float, None)];
        let p_nz_surf = rp(Pd { m: &sm, vs: "vs_surf", fs: Some("fs_nz_surf"), layout: &l_surf, vb: None, strip: false, targets: nz_t(), depth: msd, samples: 1, a2c: false });
        let p_nz_mesh = rp(Pd { m: &sm, vs: "vs_mesh", fs: Some("fs_nz_mesh"), layout: &l_scene, vb: Some(v_mesh.clone()), strip: false, targets: nz_t(), depth: msd, samples: 1, a2c: false });
        let p_nz_house = rp_c(Pd { m: &sm, vs: "vs_house", fs: Some("fs_nz_house"), layout: &l_surf, vb: Some(v_house), strip: false, targets: nz_t(), depth: msd, samples: 1, a2c: false }, back);
        let p_nz_car = rp_c(Pd { m: &sm, vs: "vs_car", fs: Some("fs_nz_car"), layout: &l_scene, vb: Some(v_car), strip: false, targets: nz_t(), depth: msd, samples: 1, a2c: false }, back);
        let p_nz_ground = rp(Pd { m: &sm, vs: "vs_ground", fs: Some("fs_nz_ground"), layout: &l_scene, vb: None, strip: false, targets: nz_t(), depth: msd, samples: 1, a2c: false });
        let p_cull = cp(&sm, "cs_grass", &lay(&[&bgl_cull0, &bgl_cull1]));
        let p_sh = cp(&sm, "cs_sh", &lay(&[&bgl_shc]));
        let p_exp = cp(&pm, "cs_exposure", &lay(&[&layouts.exp]));

        let ubuf = device.create_buffer(&wgpu::BufferDescriptor { label: None, size: std::mem::size_of::<Uniforms>() as u64, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let pbuf = device.create_buffer(&wgpu::BufferDescriptor { label: None, size: std::mem::size_of::<PostU>() as u64, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let cascade_bufs = [0, 1].map(|_| device.create_buffer(&wgpu::BufferDescriptor { label: None, size: 64, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false }));
        let tb = wgpu::TextureUsages::TEXTURE_BINDING;
        let ra = wgpu::TextureUsages::RENDER_ATTACHMENT;
        let turf = tex2d(&device, TW as u32, TH as u32, wgpu::TextureFormat::Rgba8Uint, tb | wgpu::TextureUsages::COPY_DST, 1, 1, 1);
        let trample = tex2d(&device, TW as u32, TH as u32, wgpu::TextureFormat::Rg32Float, tb | wgpu::TextureUsages::COPY_DST, 1, 1, 1);
        {
            let init: Vec<[f32; 2]> = vec![[-1e6, 0.0]; TW * TH];
            write_rect(&queue, &trample, 0, 0, TW, TH, 8, bytemuck::cast_slice(&init));
        }
        let sunvis = tv(&tex2d(&device, 825, 450, wgpu::TextureFormat::Rgba8Unorm, tb | ra, 1, 1, 1));
        let sky_lut = tv(&tex2d(&device, 128, 72, HDR, tb | ra, 1, 1, 1)); // must match LUT_RES in scene.wgsl
        let shadow_tex = tex2d(&device, SHADOW_RES, SHADOW_RES, DEPTH, tb | ra, 1, 1, 2);
        let shadow_layers = [0, 1].map(|l| shadow_tex.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2), base_array_layer: l, array_layer_count: Some(1), ..Default::default() }));
        let shadow_arr = shadow_tex.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() });
        let noise = device.create_texture_with_data(
            &queue,
            &wgpu::TextureDescriptor {
                label: Some("cloud noise"),
                size: wgpu::Extent3d { width: 64, height: 64, depth_or_array_layers: 64 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D3,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: tb | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
                texture_binding_view_dimension: None,
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            &cloud_noise(),
        );
        let sh_buf = device.create_buffer(&wgpu::BufferDescriptor { label: None, size: 64, usage: wgpu::BufferUsages::STORAGE, mapped_at_creation: false });
        let expo = device.create_buffer(&wgpu::BufferDescriptor { label: None, size: 16, usage: wgpu::BufferUsages::STORAGE, mapped_at_creation: false });
        let gboxes: Vec<[f32; 12]> = BOXES.iter().map(|b| [b.min.x, b.min.y, b.min.z, b.mat as f32, b.max.x, b.max.y, b.max.z, 0.0, b.col[0], b.col[1], b.col[2], 1.0]).collect();
        let box_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: None, contents: bytemuck::cast_slice(&gboxes), usage: wgpu::BufferUsages::STORAGE });
        let grass_buf = device.create_buffer(&wgpu::BufferDescriptor { label: Some("blades"), size: (GRASS_BASE[2] + GRASS_CAP[2]) * 48, usage: wgpu::BufferUsages::STORAGE, mapped_at_creation: false });
        let args = device.create_buffer(&wgpu::BufferDescriptor { label: Some("grass args"), size: 48, usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::INDIRECT | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });

        let sampler = device.create_sampler(&wgpu::SamplerDescriptor { mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default() });
        let samp_rep = device.create_sampler(&wgpu::SamplerDescriptor {
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            address_mode_w: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        // the ground textures: trilinear and anisotropic, a placeholder colour until the JPEGs arrive (set_ground)
        let ground = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("ground"),
            size: wgpu::Extent3d { width: GROUND_N, height: GROUND_N, depth_or_array_layers: 2 },
            mip_level_count: GROUND_MIPS,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: Some(wgpu::TextureViewDimension::D2Array),
        });
        // until set_ground: a mid lawn green and a grey gravel, so nothing renders black if the JPEGs are late
        for (li, px) in [[92u8, 112, 48, 128], [128, 124, 112, 128]].iter().enumerate() {
            let mut n = GROUND_N;
            for mip in 0..GROUND_MIPS {
                let data: Vec<u8> = px.iter().copied().cycle().take((n * n * 4) as usize).collect();
                queue.write_texture(
                    wgpu::TexelCopyTextureInfo { texture: &ground, mip_level: mip, origin: wgpu::Origin3d { x: 0, y: 0, z: li as u32 }, aspect: wgpu::TextureAspect::All },
                    &data,
                    wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(4 * n), rows_per_image: Some(n) },
                    wgpu::Extent3d { width: n, height: n, depth_or_array_layers: 1 },
                );
                n = (n / 2).max(1);
            }
        }
        let ground_v = ground.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() });
        let ground_samp = device.create_sampler(&wgpu::SamplerDescriptor {
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: 8,
            ..Default::default()
        });
        let shadow_samp = device.create_sampler(&wgpu::SamplerDescriptor { mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, compare: Some(wgpu::CompareFunction::LessEqual), ..Default::default() });
        let turf_v = tv(&turf);
        let noise_v = tv(&noise);
        let mk_bg = |layout: &wgpu::BindGroupLayout, entries: &[wgpu::BindGroupEntry]| device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout, entries });
        use wgpu::BindingResource as R;
        let surfs: Vec<_> = SURFS
            .iter()
            .enumerate()
            .map(|(si, d)| {
                let (nu, nv) = ((d.w * d.density) as u32, (d.h * d.density) as u32);
                let g = tex2d(&device, nu, nv, wgpu::TextureFormat::Rgba8Unorm, tb | wgpu::TextureUsages::COPY_DST, 1, 1, 1);
                let a = tex2d(&device, nu, nv, wgpu::TextureFormat::Rgba32Float, tb | wgpu::TextureUsages::COPY_DST, 1, 1, 1);
                let wt = tex2d(&device, (nu as usize).div_ceil(WCELL) as u32, (nv as usize).div_ceil(WCELL) as u32, wgpu::TextureFormat::Rgba8Unorm, tb | wgpu::TextureUsages::COPY_DST, 1, 1, 1);
                let o = |v: Vec3, w: f32| [v.x, v.y, v.z, w];
                let params: [[f32; 4]; 5] = [o(d.o, si as f32), o(d.u * d.w, 0.0), o(d.v * d.h, 0.0), o(d.n, d.mat as f32), [d.w, d.h, nu as f32, nv as f32]];
                let pb = device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: None, contents: bytemuck::cast_slice(&params), usage: wgpu::BufferUsages::UNIFORM });
                let bg = mk_bg(&bgl_surf, &[bge(15, pb.as_entire_binding()), bge(16, R::TextureView(&tv(&g))), bge(17, R::TextureView(&tv(&a))), bge(25, R::TextureView(&tv(&wt)))]);
                (g, a, wt, bg)
            })
            .collect();
        let no_s = device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("no surface"), contents: &[0u8; 80], usage: wgpu::BufferUsages::UNIFORM });
        let g_nosurf = mk_bg(&bgl_surf, &[bge(15, no_s.as_entire_binding()), bge(16, R::TextureView(&tv(&surfs[0].0))), bge(17, R::TextureView(&tv(&surfs[0].1))), bge(25, R::TextureView(&tv(&surfs[0].2)))]);
        let snow_tex = tex2d(&device, TW as u32, TH as u32, wgpu::TextureFormat::R8Unorm, tb | wgpu::TextureUsages::COPY_DST, 1, 1, 1);
        let leaf_tex = tex2d(&device, TW as u32, TH as u32, wgpu::TextureFormat::R8Unorm, tb | wgpu::TextureUsages::COPY_DST, 1, 1, 1);
        let (car_g, car_a, car_w) = (tv(&surfs[SI_CAR].0), tv(&surfs[SI_CAR].1), tv(&surfs[SI_CAR].2));
        let (snow_v, leaf_v) = (tv(&snow_tex), tv(&leaf_tex));
        let nz_ubuf = device.create_buffer(&wgpu::BufferDescriptor { label: None, size: std::mem::size_of::<Uniforms>() as u64, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let mk_scene = |ub: &wgpu::Buffer| mk_bg(
            &bgl_scene,
            &[
                bge(0, ub.as_entire_binding()),
                bge(1, R::TextureView(&turf_v)),
                bge(2, R::Sampler(&sampler)),
                bge(3, box_buf.as_entire_binding()),
                bge(4, R::TextureView(&sunvis)),
                bge(5, R::TextureView(&shadow_arr)),
                bge(6, R::Sampler(&shadow_samp)),
                bge(7, R::TextureView(&sky_lut)),
                bge(8, sh_buf.as_entire_binding()),
                bge(9, R::TextureView(&noise_v)),
                bge(10, R::Sampler(&samp_rep)),
                bge(21, R::TextureView(&car_g)),
                bge(22, R::TextureView(&car_a)),
                bge(23, R::TextureView(&snow_v)),
                bge(24, R::TextureView(&leaf_v)),
                bge(26, R::TextureView(&car_w)),
                bge(27, R::TextureView(&ground_v)),
                bge(28, R::Sampler(&ground_samp)),
            ],
        );
        let (g_scene, g_nz) = (mk_scene(&ubuf), mk_scene(&nz_ubuf));
        let nz_color = tex2d(&device, NZ_W, 1, wgpu::TextureFormat::Rgba32Float, ra | wgpu::TextureUsages::COPY_SRC, 1, 1, 1);
        let nz_depth = tv(&tex2d(&device, NZ_W, 1, DEPTH, ra, 1, 1, 1));
        let nz_read = device.create_buffer(&wgpu::BufferDescriptor { label: Some("nozzle"), size: NZ_W as u64 * 16, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
        let g_atmo = mk_bg(&bgl_atmo, &[bge(0, ubuf.as_entire_binding())]);
        let g_shc = mk_bg(&bgl_shc, &[bge(0, ubuf.as_entire_binding()), bge(2, R::Sampler(&sampler)), bge(7, R::TextureView(&sky_lut)), bge(12, sh_buf.as_entire_binding())]);
        let g_sv = mk_bg(&bgl_sv, &[bge(0, ubuf.as_entire_binding()), bge(3, box_buf.as_entire_binding())]);
        let g_cull0 = mk_bg(
            &bgl_cull0,
            &[
                bge(0, ubuf.as_entire_binding()),
                bge(1, R::TextureView(&turf_v)),
                bge(2, R::Sampler(&sampler)),
                bge(4, R::TextureView(&sunvis)),
                bge(5, R::TextureView(&shadow_arr)),
                bge(6, R::Sampler(&shadow_samp)),
                bge(7, R::TextureView(&sky_lut)),
                bge(9, R::TextureView(&noise_v)),
                bge(10, R::Sampler(&samp_rep)),
                bge(20, R::TextureView(&tv(&trample))),
                bge(27, R::TextureView(&ground_v)),
                bge(28, R::Sampler(&ground_samp)),
            ],
        );
        let g_cull1 = mk_bg(&bgl_cull1, &[bge(13, grass_buf.as_entire_binding()), bge(14, args.as_entire_binding())]);
        let g_sg = [0, 1].map(|i| mk_bg(&bgl_sg, &[bge(0, ubuf.as_entire_binding()), bge(1, R::TextureView(&turf_v)), bge(11, cascade_bufs[i].as_entire_binding())]));
        let g_grass = [0, 1, 2].map(|l| mk_bg(&bgl_ginst, &[bge(3, R::Buffer(wgpu::BufferBinding { buffer: &grass_buf, offset: GRASS_BASE[l] * 48, size: std::num::NonZeroU64::new(GRASS_CAP[l] * 48) }))]));
        let (geo, split, leaves, chunks, glass) = build();
        let (geo, static_chunks) = tile_static(geo, split);
        // shared corners stored once and indexed, in the original order (so vertex ranges are index ranges): the
        // GPU's post-transform cache then runs the vertex shader (wind sway included) once per corner, not per triangle
        let (geo_u, geo_i) = dedup(&geo);
        let (leaves_u, leaves_i) = dedup(&leaves);
        let static_vb = device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("static"), contents: bytemuck::cast_slice(&geo_u), usage: wgpu::BufferUsages::VERTEX });
        let static_ib = device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("static idx"), contents: bytemuck::cast_slice(&geo_i), usage: wgpu::BufferUsages::INDEX });
        let leaf_vb = device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("leaves"), contents: bytemuck::cast_slice(&leaves_u), usage: wgpu::BufferUsages::VERTEX });
        let leaf_ib = device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("leaves idx"), contents: bytemuck::cast_slice(&leaves_i), usage: wgpu::BufferUsages::INDEX });
        let glass_vb = device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("glass"), contents: bytemuck::cast_slice(&glass), usage: wgpu::BufferUsages::VERTEX });
        let glass_n = glass.len() as u32;
        let dyn_vb = device.create_buffer(&wgpu::BufferDescriptor { label: None, size: 1 << 20, usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });

        let props_vb = device.create_buffer(&wgpu::BufferDescriptor { label: Some("props"), size: 1 << 20, usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let crop_vb = device.create_buffer(&wgpu::BufferDescriptor { label: Some("crops"), size: 80 * 1024, usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        // the leaf grids as indexed quads (each grid point shaded once): near grids, then far grids
        let mut idx: Vec<u16> = Vec::new();
        for (gx, gy) in CROP_GRIDS {
            let per = ((gx + 1) * (gy + 1)) as u16;
            for leaf in 0..crate::props::CROP_LEAVES[0] as u16 {
                for j in 0..gy as u16 {
                    for i in 0..gx as u16 {
                        let at = |i: u16, j: u16| leaf * per + j * (gx as u16 + 1) + i;
                        idx.extend([at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j), at(i + 1, j + 1), at(i, j + 1)]);
                    }
                }
            }
        }
        let crop_ib = device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("crop grid"), contents: bytemuck::cast_slice(&idx), usage: wgpu::BufferUsages::INDEX });
        let dog_ub = device.create_buffer(&wgpu::BufferDescriptor { label: Some("dog pose"), size: std::mem::size_of::<crate::props::DogU>() as u64, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let quality = 1;
        let t = Self::targets(&device, &config, quality, &layouts, &pbuf, &expo, &sampler, hist_fmt);
        Ok(Gpu {
            _instance: instance,
            surface,
            device,
            queue,
            config,
            quality,
            skip: 0,
            frame: 0,
            prof,
            prof_busy: Default::default(),
            prof_ms: Default::default(),
            prof_on: false,
            ubuf,
            pbuf,
            cascade_bufs,
            turf,
            trample,
            c1_mat: [[0.0; 4]; 4],
            reset: 2,
            sunvis,
            sky_lut,
            shadow_layers,
            args,
            expo,
            surfs,
            snow_tex,
            leaf_tex,
            nz_ubuf,
            g_nz,
            nz_color,
            nz_depth,
            nz_read,
            nz_busy: Default::default(),
            nz_out: Default::default(),
            p_nz_surf,
            p_nz_mesh,
            p_nz_ground,
            static_lot: split as u32,
            static_chunks,
            hist_fmt,
            static_vb,
            static_ib,
            chunks,
            leaf_vb,
            leaf_ib,
            dyn_vb,
            props_vb,
            props_n: 0,
            props_opaque: 0,
            glass_vb,
            glass_n,
            p_glass,
            crop_vb,
            crop_ib,
            ground,
            crop_n: [0; 4],
            p_crop,
            p_crop_cut,
            p_sh_crop,
            dog: None,
            bgl_dog,
            dog_ub,
            dog_draw: None,
            p_dog,
            p_dog_fur,
            p_sh_dog,
            house: None,
            bgl_house,
            p_house,
            p_sh_house,
            p_nz_house,
            g_nosurf,
            car: None,
            p_car,
            p_car_glass,
            p_sh_car,
            p_nz_car,
            sampler,
            g_scene,
            g_atmo,
            g_shc,
            g_sv,
            g_cull0,
            g_cull1,
            g_sg,
            g_grass,
            layouts,
            p_cull,
            p_sh,
            p_exp,
            p_lut,
            p_sunvis,
            p_sh_mesh,
            p_sh_leaf,
            p_sh_grass,
            p_ground,
            p_surf,
            p_mesh,
            p_leaf,
            p_grass,
            p_sky,
            p_blend,
            p_comp,
            p_down_first,
            p_down,
            p_up,
            p_god,
            p_final,
            p_ao,
            p_taa,
            t,
            photo: Default::default(),
        })
    }

    pub fn internal_size(&self) -> (u32, u32) {
        (self.t.iw, self.t.ih)
    }
    pub fn frame_index(&self) -> u64 {
        self.frame
    }
    /// Internal render size: TAAU reconstructs the output (screen) resolution from this.
    #[allow(clippy::too_many_arguments)]
    fn targets(device: &wgpu::Device, config: &wgpu::SurfaceConfiguration, quality: u32, l: &Layouts, pbuf: &wgpu::Buffer, expo: &wgpu::Buffer, sampler: &wgpu::Sampler, hf: wgpu::TextureFormat) -> Targets {
        let (ow, oh) = (config.width.max(64), config.height.max(64));
        let q = quality.min(3) as usize;
        // render scale per tier (TAAU reconstructs the output); Ultra renders at full output resolution
        let s = [0.5f32, 0.6, 0.8, 1.0][q].min(([0.55e6f32, 0.8e6, 1.45e6, 8.3e6][q] / (ow * oh) as f32).sqrt()).max(0.34);
        let (iw, ih) = (((ow as f32 * s) as u32).max(64), ((oh as f32 * s) as u32).max(64));
        let tb = wgpu::TextureUsages::TEXTURE_BINDING;
        let ra = wgpu::TextureUsages::RENDER_ATTACHMENT;
        let color = tv(&tex2d(device, iw, ih, HDR, ra | tb, 1, 1, 1));
        let gbuf = tv(&tex2d(device, iw, ih, HDR, ra | tb, 1, 1, 1));
        let amb = tv(&tex2d(device, iw, ih, HDR, ra | tb, 1, 1, 1));
        let depth = tv(&tex2d(device, iw, ih, DEPTH, ra | tb, 1, 1, 1));
        let ao = tv(&tex2d(device, iw / 2, ih / 2, wgpu::TextureFormat::R8Unorm, ra | tb, 1, 1, 1));
        let hdr2 = tv(&tex2d(device, iw, ih, HDR, ra | tb, 1, 1, 1));
        let hist = [0, 1].map(|_| tv(&tex2d(device, ow, oh, hf, ra | tb, 1, 1, 1)));
        let bloom_tex = tex2d(device, ow / 2, oh / 2, hf, ra | tb, BLOOM_MIPS, 1, 1);
        let bloom: Vec<_> = (0..BLOOM_MIPS).map(|m| bloom_tex.create_view(&wgpu::TextureViewDescriptor { base_mip_level: m, mip_level_count: Some(1), ..Default::default() })).collect();
        let god = tv(&tex2d(device, iw / 2, ih / 2, HDR, ra | tb, 1, 1, 1));
        use wgpu::BindingResource as R;
        let mk = |layout: &wgpu::BindGroupLayout, entries: &[wgpu::BindGroupEntry]| device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout, entries });
        let g_comp = mk(&l.comp, &[bge(6, R::TextureView(&color)), bge(7, R::TextureView(&gbuf)), bge(8, R::TextureView(&depth)), bge(18, R::TextureView(&amb)), bge(19, R::TextureView(&ao))]);
        let g_ao = mk(&l.aol, &[bge(7, R::TextureView(&gbuf)), bge(8, R::TextureView(&depth))]);
        // history ping-pong: frame parity p writes hist[p] and reads hist[1 - p]
        let g_taa = [0usize, 1].map(|p| mk(&l.taa, &[bge(0, pbuf.as_entire_binding()), bge(1, R::Sampler(sampler)), bge(2, R::TextureView(&hdr2)), bge(3, R::TextureView(&hist[1 - p])), bge(7, R::TextureView(&depth))]));
        let post = |src: &wgpu::TextureView| mk(&l.post, &[bge(0, pbuf.as_entire_binding()), bge(1, R::Sampler(sampler)), bge(2, R::TextureView(src))]);
        let g_down0 = [post(&hist[0]), post(&hist[1])];
        let g_down = (0..BLOOM_MIPS as usize).map(|m| post(if m == 0 { &hist[0] } else { &bloom[m - 1] })).collect();
        let g_up = (0..BLOOM_MIPS as usize - 1).map(|m| post(&bloom[m + 1])).collect();
        let g_god = post(&hdr2);
        let g_exp = mk(&l.exp, &[bge(0, pbuf.as_entire_binding()), bge(2, R::TextureView(&bloom[BLOOM_MIPS as usize - 1])), bge(6, expo.as_entire_binding())]);
        let g_final = [0usize, 1].map(|p| {
            mk(&l.fin, &[bge(0, pbuf.as_entire_binding()), bge(1, R::Sampler(sampler)), bge(2, R::TextureView(&hist[p])), bge(3, R::TextureView(&bloom[0])), bge(4, R::TextureView(&god)), bge(5, expo.as_entire_binding()), bge(7, R::TextureView(&depth))])
        });
        Targets { iw, ih, color, gbuf, amb, depth, ao, hdr2, hist, bloom, god, g_comp, g_ao, g_taa, g_down0, g_down, g_up, g_exp, g_god, g_final }
    }
    fn rebuild_targets(&mut self) {
        self.t = Self::targets(&self.device, &self.config, self.quality, &self.layouts, &self.pbuf, &self.expo, &self.sampler, self.hist_fmt);
        self.reset = 2;
    }

    pub fn resize(&mut self, w: u32, h: u32) {
        let (w, h) = (w.max(1), h.max(1));
        if (w, h) != (self.config.width, self.config.height) {
            self.config.width = w;
            self.config.height = h;
            self.surface.configure(&self.device, &self.config);
            self.rebuild_targets();
        }
    }
    pub fn set_quality(&mut self, q: u32) {
        if q.min(3) != self.quality {
            self.quality = q.min(3);
            self.rebuild_targets();
        }
    }

    /// Only dirty rectangles go to the GPU.
    pub fn upload(&self, world: &mut World) {
        if let Some([x0, z0, x1, z1]) = world.turf.dirty.take() {
            let mut d = Vec::with_capacity((x1 - x0) * (z1 - z0) * 4);
            for z in z0..z1 {
                for x in x0..x1 {
                    d.extend_from_slice(&world.turf.rgba(z * TW + x));
                }
            }
            write_rect(&self.queue, &self.turf, x0, z0, x1 - x0, z1 - z0, 4, &d);
        }
        if let Some([x0, z0, x1, z1]) = world.trample_dirty.take() {
            let mut d: Vec<[f32; 2]> = Vec::with_capacity((x1 - x0) * (z1 - z0));
            for z in z0..z1 {
                d.extend_from_slice(&world.trample[z * TW + x0..z * TW + x1]);
            }
            write_rect(&self.queue, &self.trample, x0, z0, x1 - x0, z1 - z0, 8, bytemuck::cast_slice(&d));
        }
        let grid = |t: &wgpu::Texture, src: &[f32], rect: Option<[usize; 4]>, scale: f32| {
            let Some([x0, z0, x1, z1]) = rect else { return };
            let mut d = Vec::with_capacity((x1 - x0) * (z1 - z0));
            for z in z0..z1 {
                d.extend(src[z * TW + x0..z * TW + x1].iter().map(|v| (v * scale).clamp(0.0, 255.0) as u8));
            }
            write_rect(&self.queue, t, x0, z0, x1 - x0, z1 - z0, 1, &d);
        };
        grid(&self.snow_tex, &world.env.snow, world.env.snow_dirty.take(), 255.0 / 64.0);
        grid(&self.leaf_tex, &world.env.leaves, world.env.leaves_dirty.take(), 255.0 / 1.5);
        for (s, (g, a, wt, _)) in world.surfaces.iter_mut().zip(&self.surfs) {
            if s.water.dirty {
                s.water.dirty = false;
                // r film (mm / 1, sqrt-encoded so thin films keep precision), g suspended dirt, b pore saturation
                let w = &s.water;
                let d: Vec<u8> = (0..w.depth.len()).flat_map(|i| [((w.depth[i]).min(1.0).sqrt() * 255.0) as u8, ((w.sed[i] / w.depth[i].max(0.05)).min(1.0) * 255.0) as u8, (w.damp[i].min(1.0) * 255.0) as u8, 0]).collect();
                write_rect(&self.queue, wt, 0, 0, s.water.w, s.water.h, 4, &d);
            }
            let Some([u0, v0, u1, v1]) = s.dirty.take() else { continue };
            let (mut dg, mut da) = (vec![], vec![]);
            for v in v0..v1 {
                for u in u0..u1 {
                    let i = v * s.nu + u;
                    dg.extend(s.g[i].map(|x| (x * 255.0) as u8));
                    da.extend_from_slice(bytemuck::cast_slice(&[s.dmg[i], s.wet_t[i], s.chem_t[i], s.chem_k[i] as f32]));
                }
            }
            write_rect(&self.queue, g, u0, v0, u1 - u0, v1 - v0, 4, &dg);
            write_rect(&self.queue, a, u0, v0, u1 - u0, v1 - v0, 16, &da);
        }
    }

    fn tw(&self, slot: usize) -> Option<wgpu::RenderPassTimestampWrites<'_>> {
        let (qs, _, _) = self.prof.as_ref().filter(|_| self.prof_on)?;
        Some(wgpu::RenderPassTimestampWrites { query_set: qs, beginning_of_pass_write_index: Some(slot as u32 * 2), end_of_pass_write_index: Some(slot as u32 * 2 + 1) })
    }
    fn cw(&self, slot: usize) -> Option<wgpu::ComputePassTimestampWrites<'_>> {
        let (qs, _, _) = self.prof.as_ref().filter(|_| self.prof_on)?;
        Some(wgpu::ComputePassTimestampWrites { query_set: qs, beginning_of_pass_write_index: Some(slot as u32 * 2), end_of_pass_write_index: Some(slot as u32 * 2 + 1) })
    }
    fn pass_t<'a>(enc: &'a mut wgpu::CommandEncoder, view: &'a wgpu::TextureView, clear: Option<wgpu::Color>, timestamp_writes: Option<wgpu::RenderPassTimestampWrites<'a>>) -> wgpu::RenderPass<'a> {
        enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            timestamp_writes,
            label: None,
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: clear.map_or(wgpu::LoadOp::Load, wgpu::LoadOp::Clear), store: wgpu::StoreOp::Store },
            })],
            ..Default::default()
        })
    }
    fn full(enc: &mut wgpu::CommandEncoder, view: &wgpu::TextureView, p: &wgpu::RenderPipeline, groups: &[&wgpu::BindGroup]) {
        Self::full_t(enc, view, p, groups, None);
    }
    fn full_t(enc: &mut wgpu::CommandEncoder, view: &wgpu::TextureView, p: &wgpu::RenderPipeline, groups: &[&wgpu::BindGroup], ts: Option<wgpu::RenderPassTimestampWrites<'_>>) {
        let mut rp = Self::pass_t(enc, view, Some(wgpu::Color::BLACK), ts);
        rp.set_pipeline(p);
        for (i, g) in groups.iter().enumerate() {
            rp.set_bind_group(i as u32, *g, &[]);
        }
        rp.draw(0..3, 0..1);
    }

    /// The dog's assets, fetched by the worker: dog.bin (see props::DOG_HDR) and square RGBA8 albedo + normal map.
    pub fn set_dog_assets(&mut self, bin: &[u8], albedo: &[u8], normal: &[u8], size: u32) {
        let (nv, ni0, ni1) = crate::props::dog_counts(bin);
        let body = &bin[crate::props::DOG_HDR..];
        let n0 = (ni0 as u32).next_multiple_of(2); // each index list is padded to 4 B
        let vb = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("dog"), contents: &body[..nv * 16], usage: wgpu::BufferUsages::VERTEX });
        let ib = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("dog idx"), contents: &body[nv * 16..], usage: wgpu::BufferUsages::INDEX });
        let tex = |data: &[u8], label| {
            // box-filtered mip chain so the coat doesn't shimmer at a distance
            let mips = size.ilog2() + 1;
            let all = mip_chain(data, size, 1);
            let t = self.device.create_texture_with_data(
                &self.queue,
                &wgpu::TextureDescriptor { label: Some(label), size: wgpu::Extent3d { width: size, height: size, depth_or_array_layers: 1 }, mip_level_count: mips, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: wgpu::TextureFormat::Rgba8Unorm, usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST, view_formats: &[], texture_binding_view_dimension: None },
                wgpu::util::TextureDataOrder::LayerMajor,
                &all,
            );
            tv(&t)
        };
        let (ta, tn) = (tex(albedo, "dog albedo"), tex(normal, "dog normal"));
        let g = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("dog"),
            layout: &self.bgl_dog,
            entries: &[bge(30, self.dog_ub.as_entire_binding()), bge(31, wgpu::BindingResource::TextureView(&ta)), bge(32, wgpu::BindingResource::TextureView(&tn))],
        });
        self.dog = Some(DogGpu { vb, ib, lods: [0..ni0 as u32, n0..n0 + ni1 as u32], g });
    }
    /// The house's assets, fetched by the worker: house.bin (tools/housebake) and the two texture atlases
    /// (`size`-square RGBA8 layers stacked vertically: albedo, and normal xy + roughness).
    pub fn set_house_assets(&mut self, bin: &[u8], albedo: &[u8], normal: &[u8], size: u32) {
        let rd = |o: usize| u32::from_le_bytes(bin[o..o + 4].try_into().unwrap()) as usize;
        let (nv, ni0, ni1, isz) = (rd(0), rd(4), rd(8), rd(12));
        let verts = &bin[16..16 + nv * 20];
        let ib = &bin[16 + nv * 20..];
        let read = |k: usize| if isz == 4 { u32::from_le_bytes(ib[k * 4..k * 4 + 4].try_into().unwrap()) } else { u16::from_le_bytes(ib[k * 2..k * 2 + 2].try_into().unwrap()) as u32 };
        let lod1_at = if isz == 2 { ni0.next_multiple_of(2) } else { ni0 }; // u16 lists are padded to 4 B
        let pos = |i: u32| {
            let q = &verts[i as usize * 20..];
            let u = |k: usize| u16::from_le_bytes([q[k * 2], q[k * 2 + 1]]) as f32 / 65535.0;
            HOUSE_MIN + Vec3::new(u(0), u(1), u(2)) * HOUSE_EXT
        };
        // LOD0 grouped by the washable wall each face lies on (None: trim, roofs, porches, interior)
        let mut buckets: Vec<Vec<u32>> = vec![vec![]; 1 + crate::wash::HOUSE_SURFS.len()];
        for t in (0..ni0).step_by(3) {
            let [a, b, c] = [read(t), read(t + 1), read(t + 2)];
            let [pa, pb, pc] = [pos(a), pos(b), pos(c)];
            let n = (pb - pa).cross(pc - pa).normalize_or_zero();
            let k = crate::wash::house_surf((pa + pb + pc) / 3.0, n).map_or(0, |si| 1 + crate::wash::HOUSE_SURFS.iter().position(|h| h.0 == si).unwrap());
            buckets[k].extend([a, b, c]);
        }
        let mut all: Vec<u32> = Vec::with_capacity(ni0 + ni1);
        let mut groups = vec![];
        for (k, b) in buckets.iter().enumerate().filter(|(_, b)| !b.is_empty()) {
            let s = all.len() as u32;
            all.extend(b);
            groups.push((k.checked_sub(1).map(|j| crate::wash::HOUSE_SURFS[j].0), s..all.len() as u32));
        }
        let lod1 = all.len() as u32..(all.len() + ni1) as u32;
        all.extend((lod1_at..lod1_at + ni1).map(read));
        let vb = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("house"), contents: verts, usage: wgpu::BufferUsages::VERTEX });
        let ib = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("house idx"), contents: bytemuck::cast_slice(&all), usage: wgpu::BufferUsages::INDEX });
        let g = self.model_textures(albedo, normal, size, "house");
        self.house = Some(HouseGpu { vb, ib, groups, lod1, g });
    }
    /// Bind group of a baked model's two texture arrays (`size`-square RGBA8 layers stacked vertically: sRGB albedo,
    /// and normal xy + roughness), with full mip chains and a trilinear anisotropic repeat sampler.
    fn model_textures(&self, albedo: &[u8], normal: &[u8], size: u32, label: &str) -> wgpu::BindGroup {
        let layers = (albedo.len() / (size * size * 4) as usize) as u32;
        let tex = |data: &[u8]| {
            let t = self.device.create_texture_with_data(
                &self.queue,
                &wgpu::TextureDescriptor { label: Some(label), size: wgpu::Extent3d { width: size, height: size, depth_or_array_layers: layers }, mip_level_count: size.ilog2() + 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: wgpu::TextureFormat::Rgba8Unorm, usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST, view_formats: &[], texture_binding_view_dimension: None },
                wgpu::util::TextureDataOrder::LayerMajor,
                &mip_chain(data, size, layers),
            );
            t.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() })
        };
        let (ta, tn) = (tex(albedo), tex(normal));
        // trilinear + anisotropic: siding, shingles and tyre walls are seen at grazing angles
        let samp = self.device.create_sampler(&wgpu::SamplerDescriptor {
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: 8,
            ..Default::default()
        });
        self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(label),
            layout: &self.bgl_house,
            entries: &[bge(33, wgpu::BindingResource::TextureView(&ta)), bge(34, wgpu::BindingResource::TextureView(&tn)), bge(35, wgpu::BindingResource::Sampler(&samp))],
        })
    }
    /// The car's assets, fetched by the worker: car.bin (tools/carbake: header nv, n opaque, n glass, n lod1;
    /// 20 B vertices; u32 indices) and its texture arrays.
    pub fn set_car_assets(&mut self, bin: &[u8], albedo: &[u8], normal: &[u8], size: u32) {
        let rd = |o: usize| u32::from_le_bytes(bin[o..o + 4].try_into().unwrap());
        let (nv, n0, ng, n1) = (rd(0), rd(4), rd(8), rd(12));
        let verts = &bin[16..16 + nv as usize * 20];
        let ib = &bin[16 + nv as usize * 20..][..(n0 + ng + n1) as usize * 4];
        let vb = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("car"), contents: verts, usage: wgpu::BufferUsages::VERTEX });
        let ib = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("car idx"), contents: ib, usage: wgpu::BufferUsages::INDEX });
        let g = self.model_textures(albedo, normal, size, "car");
        self.car = Some(CarGpu { vb, ib, lod0: 0..n0, glass: n0..n0 + ng, lod1: n0 + ng..n0 + ng + n1, g });
    }
    /// Draw the car: `glass` false = the opaque body (LOD by camera distance), true = the panes (blended, last).
    fn draw_car(&self, p: &mut wgpu::RenderPass<'_>, pipe: &wgpu::RenderPipeline, cam: Vec3, glass: bool) {
        let Some(c) = &self.car else { return };
        let far = cam.distance(CAR_C) > CAR_LOD_DIST;
        p.set_pipeline(pipe);
        p.set_bind_group(1, &self.g_nosurf, &[]);
        p.set_bind_group(2, &c.g, &[]);
        p.set_vertex_buffer(0, c.vb.slice(..));
        p.set_index_buffer(c.ib.slice(..), wgpu::IndexFormat::Uint32);
        let inst = far as u32; // vs_car passes the far flag to the shaders through the instance index
        p.draw_indexed(if glass { c.glass.clone() } else if far { c.lod1.clone() } else { c.lod0.clone() }, 0, inst..inst + 1);
    }
    /// Draw the house's LOD0 groups, each with its wall's surface bind group (main and nozzle passes).
    fn draw_house(&self, p: &mut wgpu::RenderPass<'_>, pipe: &wgpu::RenderPipeline, textures: bool) {
        let Some(h) = &self.house else { return };
        p.set_pipeline(pipe);
        if textures {
            p.set_bind_group(2, &h.g, &[]);
        }
        p.set_vertex_buffer(0, h.vb.slice(..));
        p.set_index_buffer(h.ib.slice(..), wgpu::IndexFormat::Uint32);
        for (si, r) in &h.groups {
            p.set_bind_group(1, si.map_or(&self.g_nosurf, |s| &self.surfs[s].3), &[]);
            p.draw_indexed(r.clone(), 0, 0..1);
        }
    }
    /// The dog's pose for the next frame and its distance from the camera, or None when there is no dog.
    /// Near: full mesh with fur shells fading in; far: the light LOD. Shadows always use the light LOD.
    pub fn set_dog(&mut self, d: Option<(&crate::props::DogU, f32)>) {
        self.dog_draw = d.filter(|_| self.dog.is_some()).map(|(d, dist)| {
            const SHELLS: u32 = 6;
            let fur = if self.quality >= 1 { 0.014 * (1.0 - ((dist - 3.0) / 4.0).clamp(0.0, 1.0)) } else { 0.0 };
            let mut d = *d;
            d.fur = [fur, SHELLS as f32, 0.0, 0.0];
            self.queue.write_buffer(&self.dog_ub, 0, bytemuck::bytes_of(&d));
            (if dist < 12.0 { 0 } else { 1 }, if fur > 0.0 { SHELLS } else { 0 })
        });
    }
    fn draw_dog(&self, p: &mut wgpu::RenderPass<'_>, pipe: &wgpu::RenderPipeline, lod: usize, instances: u32) {
        let Some(g) = &self.dog else { return };
        p.set_pipeline(pipe);
        p.set_bind_group(1, &g.g, &[]);
        p.set_vertex_buffer(0, g.vb.slice(..));
        p.set_index_buffer(g.ib.slice(..), wgpu::IndexFormat::Uint16);
        p.draw_indexed(g.lods[lod].clone(), 0, 0..instances);
    }

    /// Fill the ground texture layers (RGBA, `size`², height in alpha) with a box-filtered mip chain.
    pub fn set_ground(&mut self, layers: &[&[u8]], size: u32) {
        if size != GROUND_N {
            return;
        }
        for (li, data) in layers.iter().enumerate() {
            let mut lvl = data.to_vec();
            let mut n = size;
            for mip in 0..GROUND_MIPS {
                self.queue.write_texture(
                    wgpu::TexelCopyTextureInfo { texture: &self.ground, mip_level: mip, origin: wgpu::Origin3d { x: 0, y: 0, z: li as u32 }, aspect: wgpu::TextureAspect::All },
                    &lvl,
                    wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(4 * n), rows_per_image: Some(n) },
                    wgpu::Extent3d { width: n, height: n, depth_or_array_layers: 1 },
                );
                if n == 1 {
                    break;
                }
                let h = n / 2;
                lvl = (0..(h * h * 4) as usize).map(|i| {
                    let (c, p) = (i % 4, i / 4);
                    let (x, y) = ((p % h as usize) * 2, (p / h as usize) * 2);
                    let at = |dx: usize, dy: usize| lvl[((y + dy) * n as usize + x + dx) * 4 + c] as u32;
                    ((at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1) + 2) / 4) as u8
                }).collect();
                n = h;
            }
        }
    }
    /// New crop instances (props.rs `crops`), grouped as its return value says.
    pub fn set_crops(&mut self, inst: &[crate::props::CropI], groups: [u32; 4]) {
        let bytes: &[u8] = bytemuck::cast_slice(inst);
        if bytes.len() as u64 > self.crop_vb.size() {
            self.crop_vb = self.device.create_buffer(&wgpu::BufferDescriptor { label: Some("crops"), size: (bytes.len() as u64 * 2).next_power_of_two(), usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        }
        self.queue.write_buffer(&self.crop_vb, 0, bytes);
        self.crop_n = groups;
    }
    /// Crop draws: each group's instances with its leaf grid (near 5×7 quads a leaf, far 3×3) times its leaf count.
    fn draw_crops(&self, p: &mut wgpu::RenderPass<'_>, shadow: bool) {
        let total: u32 = self.crop_n.iter().sum();
        if total == 0 || self.skip & 4096 != 0 {
            return;
        }
        p.set_vertex_buffer(0, self.crop_vb.slice(..));
        p.set_index_buffer(self.crop_ib.slice(..), wgpu::IndexFormat::Uint16);
        let idx_per_leaf = |far: bool| { let (gx, gy) = CROP_GRIDS[far as usize]; gx * gy * 6 };
        let far_at = crate::props::CROP_LEAVES[0] * idx_per_leaf(false); // far grids follow the near ones
        let range = |far: bool, leaves: u32| { let a = if far { far_at } else { 0 }; a..a + leaves * idx_per_leaf(far) };
        if shadow {
            // one coarse draw for every plant: the shader forces the far grid
            p.set_pipeline(&self.p_sh_crop);
            return p.draw_indexed(range(true, crate::props::CROP_LEAVES[0]), 0, 0..total);
        }
        // groups: [near smooth, near cut, far smooth, far cut]; only cut leaves use the discarding shader
        let mut first = 0;
        for (g, &n) in self.crop_n.iter().enumerate() {
            if n > 0 {
                p.set_pipeline(if g & 1 == 1 { &self.p_crop_cut } else { &self.p_crop });
                p.draw_indexed(range(g >= 2, crate::props::CROP_LEAVES[g & 1]), 0, first..first + n);
            }
            first += n;
        }
    }
    pub fn draw(&mut self, u: &Uniforms, post: &PostU, cascades: [[[f32; 4]; 4]; 2], opaque: &[V], blend: &[V], photo: bool, nozzle: Option<(glam::Mat4, Vec3)>, props: Option<&[V]>) {
        self.frame += 1;
        let parity = (self.frame & 1) as usize;
        // far cascade refreshes every 4th frame (staggered); the shaders must see the matrix it was rendered with
        let render_c1 = self.frame % 4 == 1 || self.c1_mat == [[0.0; 4]; 4];
        if render_c1 {
            self.c1_mat = cascades[1];
        }
        let mut u = *u;
        u.light_vp1 = self.c1_mat;
        let mut post = *post;
        if self.reset > 0 {
            post.taa[3] = 1.0;
            self.reset -= 1;
        }
        self.queue.write_buffer(&self.ubuf, 0, bytemuck::bytes_of(&u));
        self.queue.write_buffer(&self.pbuf, 0, bytemuck::bytes_of(&post));
        self.queue.write_buffer(&self.cascade_bufs[0], 0, bytemuck::cast_slice(&cascades[0]));
        if render_c1 {
            self.queue.write_buffer(&self.cascade_bufs[1], 0, bytemuck::cast_slice(&cascades[1]));
        }
        self.queue.write_buffer(&self.args, 0, bytemuck::cast_slice(&[GRASS_VERTS[0], 0, 0, 0, GRASS_VERTS[1], 0, 0, 0, GRASS_VERTS[2], 0, 0, 0u32]));
        if let Some(pv) = props {
            let bytes: &[u8] = bytemuck::cast_slice(pv);
            if bytes.len() as u64 > self.props_vb.size() {
                self.props_vb = self.device.create_buffer(&wgpu::BufferDescriptor { label: Some("props"), size: (bytes.len() as u64 * 2).next_power_of_two(), usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
            }
            self.queue.write_buffer(&self.props_vb, 0, bytes);
            self.props_n = pv.len() as u32;
        }
        let all: Vec<V> = opaque.iter().chain(blend).copied().collect();
        let bytes: &[u8] = bytemuck::cast_slice(&all);
        if bytes.len() as u64 > self.dyn_vb.size() {
            self.dyn_vb = self.device.create_buffer(&wgpu::BufferDescriptor { label: None, size: (bytes.len() as u64 * 2).next_power_of_two(), usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        }
        self.queue.write_buffer(&self.dyn_vb, 0, bytes);
        let (no, nb) = (opaque.len() as u32, blend.len() as u32);
        let mut enc = self.device.create_command_encoder(&Default::default());

        let sk = self.skip;
        self.prof_on = self.prof.is_some() && self.frame % 32 == 1 && !self.prof_busy.get(); // the frame where LUT, SH and the far cascade also run
        // 1. grass culling, LOD selection and per-blade bake
        if sk & 256 == 0 {
            let mut c = enc.begin_compute_pass(&wgpu::ComputePassDescriptor { label: None, timestamp_writes: self.cw(0) });
            c.set_pipeline(&self.p_cull);
            c.set_bind_group(0, &self.g_cull0, &[]);
            c.set_bind_group(1, &self.g_cull1, &[]);
            c.dispatch_workgroups((CULL_W * CULL_W).div_ceil(64), 1, 1);
        }
        // 2. sky-view LUT + 3. SH ambient: the sun moves slowly, refresh every 4th frame
        if self.frame % 8 == 1 || self.frame < 4 {
            Self::full_t(&mut enc, &self.sky_lut, &self.p_lut, &[&self.g_atmo], self.tw(1));
            let mut c = enc.begin_compute_pass(&wgpu::ComputePassDescriptor { label: None, timestamp_writes: self.cw(2) });
            c.set_pipeline(&self.p_sh);
            c.set_bind_group(0, &self.g_shc, &[]);
            c.dispatch_workgroups(1, 1, 1);
        }
        // 4. far-field sun visibility + box AO
        {
            // refreshed in 16 bands, one per frame: no periodic spike
            let band = (self.frame % 16) as u32;
            let h = 450u32.div_ceil(16);
            let mut p = Self::pass_t(&mut enc, &self.sunvis, if self.frame == 1 { Some(wgpu::Color::WHITE) } else { None }, self.tw(3));
            p.set_pipeline(&self.p_sunvis);
            p.set_bind_group(0, &self.g_sv, &[]);
            if self.frame > 1 {
                p.set_scissor_rect(0, band * h, 825, h.min(450 - band * h));
            }
            p.draw(0..3, 0..1);
        }
        // 5. shadow cascades (near: every frame with grass; far: every other frame)
        for ci in 0..2 {
            if (ci == 1 && !render_c1) || sk & 2 != 0 {
                continue;
            }
            let mut p = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("shadow"),
                timestamp_writes: self.tw(4 + ci),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.shadow_layers[ci],
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            p.set_bind_group(0, &self.g_sg[ci], &[]);
            p.set_pipeline(&self.p_sh_mesh);
            p.set_vertex_buffer(0, self.static_vb.slice(..));
            p.set_index_buffer(self.static_ib.slice(..), wgpu::IndexFormat::Uint32);
            let cm = glam::Mat4::from_cols_array_2d(if ci == 0 { &cascades[0] } else { &self.c1_mat });
            let lot = &self.static_chunks[..self.static_chunks.partition_point(|c| c.start < self.static_lot)]; // lot tiles sort first
            for (s0, n) in visible_ranges(lot, cm, Some(if ci == 0 { u.misc[0] } else { u.misc[1] })) {
                p.draw_indexed(s0..s0 + n, 0, 0..1); // only tiles inside this cascade; horizon scenery is outside both
            }
            if no > 0 {
                p.set_vertex_buffer(0, self.dyn_vb.slice(..));
                p.draw(0..no, 0..1);
            }
            if self.props_n > 0 && ci == 0 {
                p.set_vertex_buffer(0, self.props_vb.slice(..));
                p.draw(0..self.props_opaque.min(self.props_n), 0..1);
            }
            if self.dog_draw.is_some() && ci == 0 {
                self.draw_dog(&mut p, &self.p_sh_dog, 1, 1);
            }
            if ci == 0 {
                self.draw_crops(&mut p, true);
            }
            if let Some(h) = self.house.as_ref().filter(|_| sk & 1024 == 0 && !visible_ranges(&[Chunk { start: 0, count: 1, c: HOUSE_C, r: HOUSE_R }], cm, Some(if ci == 0 { u.misc[0] } else { u.misc[1] })).is_empty()) {
                p.set_pipeline(&self.p_sh_house);
                p.set_vertex_buffer(0, h.vb.slice(..));
                p.set_index_buffer(h.ib.slice(..), wgpu::IndexFormat::Uint32);
                p.draw_indexed(h.lod1.clone(), 0, 0..1);
            }
            if let Some(c) = self.car.as_ref().filter(|_| sk & 2048 == 0 && !visible_ranges(&[Chunk { start: 0, count: 1, c: CAR_C, r: CAR_R }], cm, Some(if ci == 0 { u.misc[0] } else { u.misc[1] })).is_empty()) {
                p.set_pipeline(&self.p_sh_car);
                p.set_vertex_buffer(0, c.vb.slice(..));
                p.set_index_buffer(c.ib.slice(..), wgpu::IndexFormat::Uint32);
                p.draw_indexed(c.lod1.clone(), 0, 0..1);
            }
            p.set_pipeline(&self.p_sh_leaf);
            p.set_vertex_buffer(0, self.leaf_vb.slice(..));
            p.set_index_buffer(self.leaf_ib.slice(..), wgpu::IndexFormat::Uint32);
            let cm = glam::Mat4::from_cols_array_2d(if ci == 0 { &cascades[0] } else { &self.c1_mat });
            for (s0, n) in visible_ranges(&self.chunks, cm, Some(if ci == 0 { u.misc[0] } else { u.misc[1] })) {
                p.draw_indexed(s0..s0 + n, 0, 0..1);
            }
            // grass does not cast into the shadow map: blade-on-blade shadow is sub-texel; root-to-tip AO carries it
        }
        // 6. main pass (jittered): HDR colour + G-buffer + indirect light
        {
            let t = &self.t;
            let att = |v| Some(wgpu::RenderPassColorAttachment { view: v, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store } });
            let mut p = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("main"),
                timestamp_writes: self.tw(6),
                color_attachments: &[att(&t.color), att(&t.gbuf), att(&t.amb)],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view: &t.depth, depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }), stencil_ops: None }),
                ..Default::default()
            });
            p.set_bind_group(0, &self.g_scene, &[]);
            p.set_pipeline(&self.p_mesh);
            if sk & 8 == 0 {
                p.set_vertex_buffer(0, self.static_vb.slice(..));
                p.set_index_buffer(self.static_ib.slice(..), wgpu::IndexFormat::Uint32);
                for (s0, n) in visible_ranges(&self.static_chunks, glam::Mat4::from_cols_array_2d(&u.vp), None) {
                    p.draw_indexed(s0..s0 + n, 0, 0..1);
                }
            }
            if no > 0 {
                p.set_vertex_buffer(0, self.dyn_vb.slice(..));
                p.draw(0..no, 0..1);
            }
            if self.props_n > 0 {
                p.set_vertex_buffer(0, self.props_vb.slice(..));
                p.draw(0..self.props_opaque.min(self.props_n), 0..1);
            }
            if sk & 1024 == 0 && !visible_ranges(&[Chunk { start: 0, count: 1, c: HOUSE_C, r: HOUSE_R }], glam::Mat4::from_cols_array_2d(&u.vp), None).is_empty() {
                self.draw_house(&mut p, &self.p_house, true);
            }
            let cam = Vec3::new(u.cam[0], u.cam[1], u.cam[2]);
            let car_vis = sk & 2048 == 0 && !visible_ranges(&[Chunk { start: 0, count: 1, c: CAR_C, r: CAR_R }], glam::Mat4::from_cols_array_2d(&u.vp), None).is_empty();
            if car_vis {
                self.draw_car(&mut p, &self.p_car, cam, false);
            }
            if let Some((lod, shells)) = self.dog_draw {
                self.draw_dog(&mut p, &self.p_dog, lod, 1);
                if shells > 0 {
                    self.draw_dog(&mut p, &self.p_dog_fur, 0, shells);
                }
            }
            p.set_pipeline(&self.p_surf);
            for (_, _, _, bg) in self.surfs.iter().enumerate().filter(|(si, _)| *si != SI_CAR && !crate::wash::is_house_surf(*si) && !(10..=13).contains(si)).map(|(_, x)| x) {
                p.set_bind_group(1, bg, &[]);
                p.draw(0..6, 0..1);
            }
            self.draw_crops(&mut p, false);
            if sk & 4 == 0 {
                p.set_pipeline(&self.p_leaf);
                p.set_vertex_buffer(0, self.leaf_vb.slice(..));
                p.set_index_buffer(self.leaf_ib.slice(..), wgpu::IndexFormat::Uint32);
                for (s0, n) in visible_ranges(&self.chunks, glam::Mat4::from_cols_array_2d(&u.vp), None) {
                    p.draw_indexed(s0..s0 + n, 0, 0..1);
                }
            }
            if sk & 1 == 0 {
                p.set_pipeline(&self.p_grass);
                for l in 0..3 {
                    p.set_bind_group(1, &self.g_grass[l], &[]);
                    p.draw_indirect(&self.args, l as u64 * 16);
                }
            }
            p.set_pipeline(&self.p_ground);
            p.draw(0..6, 0..1);
            if sk & 512 == 0 {
                p.set_pipeline(&self.p_sky);
                p.draw(0..3, 0..1);
            }
            if self.glass_n > 0 {
                p.set_pipeline(&self.p_glass);
                p.set_vertex_buffer(0, self.glass_vb.slice(..));
                p.draw(0..self.glass_n, 0..1);
                if self.props_n > self.props_opaque {
                    p.set_vertex_buffer(0, self.props_vb.slice(..));
                    p.draw(self.props_opaque..self.props_n, 0..1);
                }
            }
            if car_vis {
                self.draw_car(&mut p, &self.p_car_glass, cam, true); // over everything seen through both panes
            }
            if nb > 0 {
                p.set_pipeline(&self.p_blend);
                p.set_vertex_buffer(0, self.dyn_vb.slice(..));
                p.draw(no..no + nb, 0..1);
            }
        }
        // 6b. nozzle view: one row across the spray fan; the sim stamps what it sees (a frame or two late)
        let nz_go = nozzle.filter(|_| !self.nz_busy.get());
        if let Some((m, eye)) = nz_go {
            let mut nu = u;
            nu.vp = m.to_cols_array_2d();
            nu.cam = [eye.x, eye.y, eye.z, u.cam[3]];
            self.queue.write_buffer(&self.nz_ubuf, 0, bytemuck::bytes_of(&nu));
            let mut p = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("nozzle"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &tv(&self.nz_color),
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color { r: -3.0, g: 0.0, b: 0.0, a: 99.0 }), store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view: &self.nz_depth, depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }), stencil_ops: None }),
                ..Default::default()
            });
            p.set_bind_group(0, &self.g_nz, &[]);
            p.set_pipeline(&self.p_nz_mesh);
            p.set_vertex_buffer(0, self.static_vb.slice(..));
            p.set_index_buffer(self.static_ib.slice(..), wgpu::IndexFormat::Uint32);
            p.draw_indexed(0..self.static_lot, 0, 0..1);
            p.set_pipeline(&self.p_nz_surf);
            for (_, _, _, bg) in self.surfs.iter().enumerate().filter(|(si, _)| *si != SI_CAR && !crate::wash::is_house_surf(*si) && !(10..=13).contains(si)).map(|(_, x)| x) {
                p.set_bind_group(1, bg, &[]);
                p.draw(0..6, 0..1);
            }
            self.draw_house(&mut p, &self.p_nz_house, false);
            if let Some(c) = &self.car {
                // exterior shell and glass are what the jet reaches
                p.set_pipeline(&self.p_nz_car);
                p.set_vertex_buffer(0, c.vb.slice(..));
                p.set_index_buffer(c.ib.slice(..), wgpu::IndexFormat::Uint32);
                p.draw_indexed(c.lod1.clone(), 0, 0..1);
                p.draw_indexed(c.glass.clone(), 0, 0..1);
            }
            p.set_pipeline(&self.p_nz_ground);
            p.draw(0..6, 0..1);
            drop(p);
            enc.copy_texture_to_buffer(
                self.nz_color.as_image_copy(),
                wgpu::TexelCopyBufferInfo { buffer: &self.nz_read, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(NZ_W * 16), rows_per_image: None } },
                wgpu::Extent3d { width: NZ_W, height: 1, depth_or_array_layers: 1 },
            );
        }
        // 7. ambient occlusion (half res), 8. reflections composite, 9. TAAU to output resolution
        if sk & 16 == 0 {
            Self::full_t(&mut enc, &self.t.ao, &self.p_ao, &[&self.g_scene, &self.t.g_ao], self.tw(7));
        }
        if sk & 32 == 0 {
            Self::full_t(&mut enc, &self.t.hdr2, &self.p_comp, &[&self.g_scene, &self.t.g_comp], self.tw(8));
        }
        if sk & 128 == 0 {
            Self::full_t(&mut enc, &self.t.hist[parity], &self.p_taa, &[&self.t.g_taa[parity]], self.tw(9));
        }
        // 10. bloom down chain, 11. eye adaptation, 12. bloom up chain, 13. light shafts
        for m in 0..BLOOM_MIPS as usize {
            if sk & 64 != 0 {
                break;
            }
            let g = if m == 0 { &self.t.g_down0[parity] } else { &self.t.g_down[m] };
            Self::full_t(&mut enc, &self.t.bloom[m], if m == 0 { &self.p_down_first } else { &self.p_down }, &[g], if m == 0 { self.tw(10) } else { None });
        }
        {
            let mut c = enc.begin_compute_pass(&wgpu::ComputePassDescriptor { label: None, timestamp_writes: self.cw(11) });
            c.set_pipeline(&self.p_exp);
            c.set_bind_group(0, &self.t.g_exp, &[]);
            c.dispatch_workgroups(1, 1, 1);
        }
        for m in (0..BLOOM_MIPS as usize - 1).rev() {
            if sk & 64 != 0 {
                break;
            }
            let mut p = Self::pass_t(&mut enc, &self.t.bloom[m], None, if m == 0 { self.tw(12) } else { None });
            p.set_pipeline(&self.p_up);
            p.set_bind_group(0, &self.t.g_up[m], &[]);
            p.draw(0..3, 0..1);
        }
        Self::full_t(&mut enc, &self.t.god, &self.p_god, &[&self.t.g_god], self.tw(13));
        // 12. final grade to the screen (and the photo target)
        let frame = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(t) | wgpu::CurrentSurfaceTexture::Suboptimal(t) => Some(t),
            _ => {
                self.surface.configure(&self.device, &self.config);
                None
            }
        };
        if let Some(f) = &frame {
            Self::full_t(&mut enc, &f.texture.create_view(&Default::default()), &self.p_final, &[&self.t.g_final[parity]], self.tw(14));
        }
        let readback = photo.then(|| {
            let (w, h) = (self.config.width, self.config.height);
            let t = tex2d(&self.device, w, h, self.config.format, wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC, 1, 1, 1);
            Self::full(&mut enc, &tv(&t), &self.p_final, &[&self.t.g_final[parity]]);
            let row = (w * 4).div_ceil(256) * 256;
            let buf = self.device.create_buffer(&wgpu::BufferDescriptor { label: None, size: (row * h) as u64, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
            enc.copy_texture_to_buffer(
                t.as_image_copy(),
                wgpu::TexelCopyBufferInfo { buffer: &buf, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None } },
                wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            );
            (buf, row, w, h)
        });
        let prof_read = if self.prof_on {
            let (qs, rb, mb) = self.prof.as_ref().unwrap();
            enc.resolve_query_set(qs, 0..PROF_SLOTS as u32 * 2, rb, 0);
            enc.copy_buffer_to_buffer(rb, 0, mb, 0, PROF_SLOTS as u64 * 16);
            true
        } else {
            false
        };
        self.queue.submit(Some(enc.finish()));
        if prof_read {
            let (_, _, mb) = self.prof.as_ref().unwrap();
            let (m2, out, busy) = (mb.clone(), self.prof_ms.clone(), self.prof_busy.clone());
            busy.set(true);
            mb.slice(..).map_async(wgpu::MapMode::Read, move |r| {
                if r.is_ok() {
                    if let Ok(d) = m2.slice(..).get_mapped_range() {
                        let t: &[u64] = bytemuck::cast_slice(&d);
                        *out.borrow_mut() = (0..PROF_SLOTS).map(|i| if t[2 * i + 1] > t[2 * i] { (t[2 * i + 1] - t[2 * i]) as f64 / 1e6 } else { 0.0 }).collect();
                    }
                    m2.unmap();
                }
                busy.set(false);
            });
        }
        if nz_go.is_some() {
            let (b2, out, busy) = (self.nz_read.clone(), self.nz_out.clone(), self.nz_busy.clone());
            busy.set(true);
            self.nz_read.slice(..).map_async(wgpu::MapMode::Read, move |r| {
                if r.is_ok() {
                    if let Ok(d) = b2.slice(..).get_mapped_range() {
                        *out.borrow_mut() = Some(bytemuck::cast_slice::<u8, [f32; 4]>(&d).to_vec());
                    }
                    b2.unmap();
                }
                busy.set(false);
            });
        }
        if let Some(f) = frame {
            self.queue.present(f);
        }
        if let Some((buf, row, w, h)) = readback {
            let (cell, b2, bgra) = (self.photo.clone(), buf.clone(), self.config.format.remove_srgb_suffix() == wgpu::TextureFormat::Bgra8Unorm);
            buf.slice(..).map_async(wgpu::MapMode::Read, move |r| {
                if r.is_err() {
                    return;
                }
                let Ok(data) = b2.slice(..).get_mapped_range() else { return };
                let mut out = Vec::with_capacity((w * h * 4) as usize);
                for y in 0..h as usize {
                    for px in data[y * row as usize..][..w as usize * 4].chunks_exact(4) {
                        out.extend_from_slice(&if bgra { [px[2], px[1], px[0], 255] } else { [px[0], px[1], px[2], 255] });
                    }
                }
                drop(data);
                b2.unmap();
                *cell.borrow_mut() = Some(out);
            });
        }
    }
}
