// ---------- grass: GPU culling + per-blade bake (compute), Bezier blades (vertex) ----------
// The compute pass does all per-blade work once per frame (clumping, wind, trampling, colour);
// the vertex shader only evaluates the curve, like Ghost of Tsushima's grass.
struct BladeData { a: vec4<f32>, b: vec4<f32>, c: vec4<f32> }; // a: base.x, base.z, height, facing + 10*lod; b: lean.xy, packed colour, width; c: fog (rg, b+extinction as half2), sun visibility, ao
@group(1) @binding(3) var<storage, read> blades: array<BladeData>;
@group(1) @binding(13) var<storage, read_write> blades_out: array<BladeData>;
@group(1) @binding(14) var<storage, read_write> args: array<atomic<u32>, 12>;
@group(0) @binding(20) var trample_tex: texture_2d<f32>; // (real time flattened, direction)

const CULL_W: u32 = 800u;   // 80 m window of 10 cm cells around the camera
const MAX_D: f32 = 38.0;

// Blade count, width and tip tint are continuous in distance: the near-field ring used to switch from 16 thin
// blades to 3 wide ones in one step, which read as a hard circle around the player. Coverage (count x width)
// now blends smoothly between the old per-LOD values, and the last blade of a cell narrows to nothing instead
// of popping. The LOD bucket only picks the segment count, inside the blend where blades are already sparse.
fn grass_r0() -> f32 { let q = u.grass.w; return select(select(7.0, 5.5, q < 1.5), 4.5, q < 0.5); }
fn near_t(d: f32) -> f32 { let r0 = grass_r0(); return smoothstep(r0 * 0.7, r0 * 1.2, d); } // blend over ~3 m; wider costs more dense blades
/// (blades per cell as a real number, coverage = blades x relative width)
fn grass_density(d: f32) -> vec2<f32> {
  let q = u.grass.w;
  let n0 = select(select(16.0, 12.0, q < 1.5), 8.0, q < 0.5);
  let n1 = select(3.0, 2.0, q < 1.5);
  let n2 = select(1.0, 2.0, q > 1.5);
  let t1 = near_t(d); let t2 = smoothstep(12.0, 18.0, d); let t3 = smoothstep(21.0, 27.0, d) * select(0.0, 1.0, q > 1.5);
  let c2 = n2 * select(3.0, 4.2, n2 < 1.5);
  var n = mix(mix(n0, n1, t1), n2, t2); var c = mix(mix(n0, n1 * 1.7, t1), c2, t2);
  n = mix(n, 1.0, t3); c = mix(c, 4.2, t3);
  return vec2(n, c);
}
fn bake_blade(cx: i32, cz: i32, b: u32, lod: u32, nc: vec2<f32>, t: vec4<u32>) -> BladeData {
  let ux = u32(cx); let uz = u32(cz);
  let seed = vec2(hashu(ux, uz, b * 16u + 1u) * 97.0, hashu(ux, uz, b * 16u + 2u) * 89.0); // decorrelated seed
  let jit = vec2(hashu(ux, uz, b * 16u + 3u), hashu(ux, uz, b * 16u + 4u));
  let base = (vec2(f32(cx), f32(cz)) + jit) / 10.0;
  // clumps: neighbouring blades share facing, lean and tint
  let vc = voronoi(base * 2.4);
  let fa = fract(mix(hash2(seed + 5.0), vc.y, 0.5)) * 6.2832;
  let h = f32(t.r) / 1000.0 * (0.65 + 0.7 * hashu(ux, uz, b * 16u + 5u)) * (0.85 + 0.3 * vc.y);
  let wide = nc.y / nc.x * sat(nc.x - f32(b)); // the cell's last blade fades out by narrowing
  let w0 = (0.003 + 0.0026 * hash2(seed + 9.0)) * wide;
  // lean: mower stripes, clump, randomness, wind gusts, flutter, trampling
  let ss = f32(t.b & 31u) / 31.0;
  var lean = stripe_dir(t.b >> 6u) * ss * 0.55 + (hash22(vec2(vc.y, 1.0)) - 0.5) * 0.45 + (jit - 0.5) * 0.3;
  let tm = u.cam.w; let wv = u.env.z / 40.0;
  let gust = smoothstep(0.35, 0.8, fbm2(base * 0.11 - wind_dir() * tm * (0.3 + wv * 0.7)));
  lean += wind_dir() * (0.12 + gust * 1.1) * wv;
  lean += vec2(-sin(fa), cos(fa)) * sin(tm * (2.5 + hash2(seed) * 2.0) + hash2(seed + 1.0) * 6.28) * 0.07 * (0.25 + wv);
  let dp = base - u.player.xz;
  let dd = length(dp);
  if dd < u.player.w { lean += dp / max(dd, 1e-3) * (1.0 - dd / u.player.w) * 1.6; }
  // trampled grass lies down along the walking direction, then springs back with a small overshoot
  let tr = textureLoad(trample_tex, vec2(cx, cz), 0).xy;
  let age = u.frame.w - tr.x;
  if age >= 0.0 && age < 40.0 {
    let f = exp(-age / 7.0) * (1.0 - 0.3 * sin(age * 2.2) * exp(-age / 2.5));
    lean += vec2(cos(tr.y), sin(tr.y)) * f * 1.7 + (jit - 0.5) * f * 0.6;
  }
  // colour (display-referred; linearised in the vertex shader)
  // a real lawn (Models/Grass renders): olive to yellow-green blades, clumps of each, a few dry straw blades even when
  // healthy, more as it suffers
  let hp = f32(t.g) / 255.0;
  // each blade takes the lawn photo's colour at its root (Grass004; the ground under it samples the same), display-referred
  let photo = pow(textureSampleLevel(ground_tex, ground_samp, base * 0.45, 0, 1.0).rgb, vec3(1.0 / 2.2));
  let green = photo * vec3(0.94, 1.04, 0.88) * (0.85 + 0.3 * hash2(seed + 13.0)) * (0.9 + 0.2 * vc.y);
  var c = mix(vec3(0.45, 0.38, 0.2), green, hp * (1.0 - 0.8 * u.env.y));
  if hash2(seed + 17.0) < 0.04 + 0.2 * (1.0 - hp) { c = mix(vec3(0.58, 0.52, 0.3), vec3(0.47, 0.42, 0.24), hash2(seed + 19.0)); }
  if (t.a & 15u) == 1u { c = mix(c, vec3(0.32, 0.33, 0.14), 0.4); }
  c *= (0.8 + 0.35 * vc.y) * (0.85 + 0.3 * vec3(hash2(seed + 7.0), hash2(seed + 8.0), 0.5));
  var flower = 0.0;
  if (t.a & 15u) == 1u { let f = hash2(seed + 9.0); flower = select(select(select(0.0, 3.0, f < 0.11), 2.0, f < 0.09), 1.0, f < 0.06); }
  // weeds (bits 4-5): dandelion rosettes with yellow heads, clover (low, rounded, darker, white heads), moss/crabgrass
  let weed = (t.a >> 4u) & 3u;
  var hh0 = h;
  if weed == 1u { c = vec3(0.1, 0.24, 0.05); hh0 = min(h, 0.06) + 0.05 * hash2(seed + 3.0); if hash2(seed + 11.0) < 0.35 { flower = 1.0; hh0 = 0.12 + 0.08 * hash2(seed + 4.0); } }
  if weed == 2u { c = vec3(0.09, 0.22, 0.07); hh0 = min(h, 0.05); if hash2(seed + 12.0) < 0.15 { flower = 2.0; } }
  if weed == 3u { c = mix(c, vec3(0.3, 0.36, 0.1), 0.6); hh0 = min(h, 0.025); }
  // a dull mower blade leaves grey-white torn tips
  if (t.b & 32u) != 0u { c = mix(c, vec3(0.5, 0.5, 0.42), 0.35); }
  var hh = hh0;
  if t.r > 110u && hash2(seed + 21.0) < 0.05 { flower = 3.5; hh = h * 1.35; } // seed heads in long grass
  let packed = pack4x8unorm(vec4(min(c * 2.0, vec3(1.0)), (flower + 0.5) / 4.0));
  // lighting terms evaluated once per blade (not per vertex): shadow at mid height, ground AO, fog
  let mid = vec3(base.x + lean.x * hh * 0.4, hh * 0.55, base.y + lean.y * hh * 0.4);
  let vis = shadow_fast(mid, vec3(0.0, 1.0, 0.0));
  let ao = sv(base).g;
  let fg = fog_parts(mid);
  // half floats keep the full HDR range of the fog in-scatter (8-bit clipped per channel and banded)
  let f0 = pack2x16float(fg.rg);
  let f1 = pack2x16float(vec2(fg.b, fg.a));
  return BladeData(vec4(base.x, base.y, hh, fa + f32(lod) * 10.0), vec4(lean, bitcast<f32>(packed), w0), vec4(bitcast<f32>(f0), bitcast<f32>(f1), vis, ao));
}

@compute @workgroup_size(64) fn cs_grass(@builtin(global_invocation_id) id: vec3<u32>) {
  let i = id.x;
  if i >= CULL_W * CULL_W { return; }
  let cx = i32(u.grass.x) + i32(i % CULL_W);
  let cz = i32(u.grass.y) + i32(i / CULL_W);
  if cx < 0 || cz < 0 || cx >= 1350 || cz >= 600 { return; }
  let t = textureLoad(turf, vec2(cx, cz), 0);
  if (t.a & 15u) > 1u || t.r < 8u { return; }
  let c = (vec2(f32(cx), f32(cz)) + 0.5) / 10.0;
  let d = distance(c, u.cam.xz);
  if d > MAX_D { return; }
  let h = f32(t.r) / 1000.0;
  if d > 1.2 {
    let pc = u.vp * vec4(c.x, h * 0.5, c.y, 1.0);
    let r = 0.12 + h;
    if pc.w < -r { return; }
    let m = r * 2.0 / max(pc.w, 0.05) + 0.04;
    if abs(pc.x) > pc.w * (1.0 + m) + r || abs(pc.y) > pc.w * (1.0 + m) + r { return; }
  }
  var caps = array<u32, 3>(128000u, 160000u, 192000u); // must match GRASS_CAP / GRASS_BASE in render.rs
  var base = array<u32, 3>(0u, 128000u, 288000u);
  let nc = grass_density(d);
  let n = u32(ceil(nc.x - 0.02));
  var lod = 2u;
  if d < grass_r0() * 1.2 { lod = 0u; } else if d < 18.0 { lod = 1u; }
  for (var b = 0u; b < n; b++) {
    let slot = atomicAdd(&args[lod * 4u + 1u], 1u);
    if slot >= caps[lod] { atomicSub(&args[lod * 4u + 1u], 1u); return; }
    blades_out[base[lod] + slot] = bake_blade(cx, cz, b, lod, nc, t);
  }
}

struct Blade { p: vec3<f32>, n: vec3<f32>, col: vec3<f32>, s: f32, xs: f32 };
fn blade_vertex(bd: BladeData, vi: u32) -> Blade {
  let lod = u32(bd.a.w / 10.0);
  let fa = bd.a.w - f32(lod) * 10.0;
  let segs = select(select(2u, 4u, lod == 1u), 7u, lod == 0u);
  let h = bd.a.z; let lean = bd.b.xy;
  let L = min(length(lean), 1.3);
  let level = min(vi / 2u, segs);
  let tip = vi >= 2u * segs;
  let s = select(f32(level) / f32(segs), 1.0, tip);
  let xs = select(select(-1.0, 1.0, (vi & 1u) == 1u), 0.0, tip);
  // blades twist slightly along their length
  let tw = (hash2(bd.a.xy * 53.0) - 0.5) * 1.3;
  let side = vec3(cos(fa + tw * s), 0.0, sin(fa + tw * s));
  let p1 = vec3(lean.x * h * 0.15, h * 0.62, lean.y * h * 0.15);
  let p2 = vec3(lean.x * h * 0.85, h * max(1.0 - 0.42 * L * L, 0.2), lean.y * h * 0.85);
  let pos = 2.0 * (1.0 - s) * s * p1 + s * s * p2;
  let tng = normalize(2.0 * (1.0 - s) * p1 + 2.0 * s * (p2 - p1) + vec3(0.0, 1e-4, 0.0));
  // width: narrow sheath at the base, near-parallel sides, long taper to a sharp tip
  let width = bd.b.w * pow(max(1.0 - s * s * s, 0.0), 0.7) * (0.7 + 0.3 * smoothstep(0.0, 0.12, s));
  var o: Blade;
  // lying snow buries the sward: blades stand in it up to its depth (a 36 cm blizzard hides the lawn)
  o.p = vec3(bd.a.x, -u.env.x * 0.009, bd.a.y) + pos + side * xs * width;
  var nrm = normalize(cross(tng, side));
  if dot(nrm.xz, u.cam.xz - bd.a.xy) < 0.0 { nrm = -nrm; }
  // V-shaped cross-section: the two halves face slightly outward
  o.n = normalize(nrm * 0.9 + side * xs * 0.44 + vec3(0.0, 0.15, 0.0));
  let pk = unpack4x8unorm(bitcast<u32>(bd.b.z));
  var c = pk.rgb * 0.5;
  let tipv = hash2(bd.a.xy * 37.0);
  // far LODs are a few pixels wide: no tip tint there or it reads as yellow speckle
  c = mix(c * vec3(0.9, 0.95, 0.8), c * vec3(1.15, 1.08, 0.75), smoothstep(0.55, 1.0, s) * (0.3 + 0.4 * tipv) * (1.0 - 0.75 * near_t(distance(bd.a.xy, u.cam.xz))));
  let flower = pk.a * 4.0;
  if flower > 0.75 && s > 0.9 {
    if flower > 3.25 { c = vec3(0.6, 0.52, 0.32); }                 // seed head
    else if flower < 1.5 { c = vec3(0.9, 0.78, 0.1); }              // buttercup
    else if flower < 2.5 { c = vec3(0.9, 0.9, 0.92); }              // daisy
    else { c = vec3(0.5, 0.25, 0.7); }                              // clover
  }
  o.col = srgb(snowy(c, s));
  o.s = s;
  o.xs = xs;
  return o;
}
fn fog_parts(wp: vec3<f32>) -> vec4<f32> {
  let dv = wp - u.cam.xyz;
  let d = length(dv);
  let rd = dv / max(d, 1e-4);
  var integ = u.fog.x * exp(-u.fog.y * u.cam.y) * d;
  if abs(dv.y) > 0.01 { integ *= (1.0 - exp(-u.fog.y * dv.y)) / (u.fog.y * dv.y); }
  let ext = exp(-integ - d * 0.000012);
  let ins = sky_rad(normalize(vec3(rd.x, max(rd.y, 0.03), rd.z))) + u.light_rad.rgb * phase_hg(dot(rd, u.light.xyz), 0.72) * 0.6;
  return vec4(ins * (1.0 - ext), ext);
}

struct GrOut {
  @builtin(position) pos: vec4<f32>,
  @location(0) w: vec3<f32>,
  @location(1) n: vec3<f32>,
  @location(2) col: vec3<f32>,
  @location(3) a: vec3<f32>,   // sun visibility, ambient occlusion, height along blade
  @location(4) fog: vec4<f32>,
  @location(5) xs: f32,
};
@vertex fn vs_grass(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> GrOut {
  let bd = blades[ii];
  let b = blade_vertex(bd, vi);
  let ao = mix(0.22, 1.0, pow(b.s, 0.7)) * bd.c.w;
  let vis = bd.c.z * mix(0.75, 1.0, b.s); // lower blade parts sit in the turf's own shade
  let fb = unpack2x16float(bitcast<u32>(bd.c.y));
  let fog = vec4(unpack2x16float(bitcast<u32>(bd.c.x)), fb.x, fb.y);
  return GrOut(u.vp * vec4(b.p, 1.0), b.p, b.n, b.col, vec3(vis, ao, b.s), fog, b.xs);
}
@fragment fn fs_grass(in: GrOut) -> FOut {
  let v = normalize(u.cam.xyz - in.w);
  var n = normalize(in.n);
  if dot(n, v) < 0.0 { n = -n; }
  let l = u.light.xyz;
  let vis = in.a.x;
  // lighter midrib, darker translucent edges
  var col = in.col * (1.0 + 0.18 * smoothstep(0.3, 0.0, abs(in.xs)) - 0.12 * smoothstep(0.7, 1.0, abs(in.xs)));
  // autumn litter lies in the sward, not under it: the lower blade reads as leaves, the tips poke through
  let lit = leaves_at(in.w.xz);
  if lit > 0.05 {
    let vl = voronoi(in.w.xz * 9.0 + vec2(lit * 3.0));
    let lc = mix(mix(vec3(0.45, 0.2, 0.06), vec3(0.62, 0.42, 0.1), vl.y), vec3(0.35, 0.25, 0.12), step(0.7, vl.y));
    let depth = sat(lit * 1.2) * 0.92;
    let under = smoothstep(depth, depth - 0.25, in.a.z) * mix(0.65, 1.0, smoothstep(0.6, 0.3, vl.x));
    col = mix(col, srgb(lc * (0.75 + 0.4 * hash2(floor(in.w.xz * 9.0)))), under);
  }
  var c = brdf_direct(col, vec3(0.035), 0.42, n, v, l) * u.light_rad.rgb * vis; // waxy cuticle: a soft sheen
  // translucency: backlit blades glow
  let back = (pow(sat(dot(-v, l)), 4.0) * 0.7 + 0.1) * sat(-dot(n, l) + 0.3) * in.a.z;
  c += col * vec3(1.15, 1.3, 0.55) * u.light_rad.rgb * back * vis / PI;
  let ind = col * sh_irr(n) * in.a.y;
  c += ind;
  c *= 1.0 - 0.2 * u.fog.w;
  return fout(c * in.fog.a + in.fog.rgb, n, 0.0, 0.6, ind * in.fog.a);
}
@vertex fn vs_grass_shadow(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> @builtin(position) vec4<f32> {
  return cascade.vp * vec4(blade_vertex(blades[ii], vi).p, 1.0);
}
