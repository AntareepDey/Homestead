// ---------- scene bindings ----------
@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var turf: texture_2d<u32>;
@group(0) @binding(2) var samp: sampler;
@group(0) @binding(3) var<storage, read> boxes: array<GBox>;
@group(0) @binding(4) var sunvis: texture_2d<f32>;
@group(0) @binding(5) var shadow_map: texture_depth_2d_array;
@group(0) @binding(6) var shadow_samp: sampler_comparison;
@group(0) @binding(7) var sky_lut: texture_2d<f32>;
@group(0) @binding(8) var<storage, read> sh: array<vec4<f32>, 4>;
@group(0) @binding(9) var noise3: texture_3d<f32>;
@group(0) @binding(10) var samp_rep: sampler;
struct Cascade { vp: mat4x4<f32> };
@group(0) @binding(11) var<uniform> cascade: Cascade;
@group(0) @binding(27) var ground_tex: texture_2d_array<f32>; // layer 0 lawn, 1 gravel; height in alpha (tools/groundbake)
@group(0) @binding(28) var ground_samp: sampler;
/// A ground texture layer at `s` tiles per metre, with derivatives taken outside any branch.
fn gtex(p: vec2<f32>, layer: i32, s: f32, dpx: vec2<f32>, dpy: vec2<f32>) -> vec4<f32> {
  return textureSampleGrad(ground_tex, ground_samp, p * s, layer, dpx * s, dpy * s);
}
@group(0) @binding(12) var<storage, read_write> sh_out: array<vec4<f32>, 4>;
@group(0) @binding(21) var car_grime: texture_2d<f32>;
@group(0) @binding(22) var car_aux: texture_2d<f32>;
@group(0) @binding(23) var snow_tex: texture_2d<f32>;   // cm / 64 per 10 cm cell
@group(0) @binding(24) var leaf_tex: texture_2d<f32>;   // litter density / 1.5
@group(0) @binding(26) var car_water: texture_2d<f32>;  // the car's film (r = sqrt mm) and dew

fn wind_dir() -> vec2<f32> { return u.wind.xy; }
/// Snow depth in cm at a ground position (lot grid; the lot-wide mean outside it).
fn snow_cm(p: vec2<f32>) -> f32 {
  if p.x < 0.0 || p.y < 0.0 || p.x >= 135.0 || p.y >= 60.0 { return u.fx.w; }
  return textureSampleLevel(snow_tex, samp, p / vec2(135.0, 60.0), 0.0).r * 64.0;
}
fn leaves_at(p: vec2<f32>) -> f32 {
  if p.x < 0.0 || p.y < 0.0 || p.x >= 135.0 || p.y >= 60.0 { return 0.0; }
  return textureSampleLevel(leaf_tex, samp, p / vec2(135.0, 60.0), 0.0).r * 1.5;
}
/// Rime frost: forms overnight, melts first where the sun reaches (slower over the buried old path).
fn frost_at(vis: f32, old_path: bool) -> f32 {
  let melt = sat(u.fx.y * select(1.0, 0.45, old_path));
  return u.fx.x * (1.0 - vis * melt) * (1.0 - sat(u.fx.y - 1.2));
}
fn frosty(c: vec3<f32>, f: f32, wp: vec3<f32>) -> vec3<f32> {
  let sparkle = step(0.97, hash3(floor(wp * 90.0)));
  return mix(c, vec3(0.78, 0.82, 0.88) + sparkle * 0.5, f * 0.8);
}

const SV_MIN = vec2(-15.0, -15.0);
const SV_SIZE = vec2(165.0, 90.0);
const SV_RES = vec2(825.0, 450.0);
const LUT_RES = vec2(128.0, 72.0);
const CLOUD_BOT: f32 = 1500.0;
const CLOUD_TOP: f32 = 3200.0;

struct FOut { @location(0) c: vec4<f32>, @location(1) g: vec4<f32>, @location(2) a: vec4<f32> };
/// colour, normal, reflection weight, roughness, indirect light (for AO in the composite)
fn fout(c: vec3<f32>, n: vec3<f32>, refl: f32, rough: f32, amb: vec3<f32>) -> FOut {
  return FOut(vec4(c, 1.0), vec4(oct_enc(n), refl, rough), vec4(amb, 1.0));
}
/// Per-pixel noise that changes every frame (golden-ratio sequence) so TAA integrates it away.
fn tnoise(px: vec2<f32>) -> f32 { return fract(hash2(px) + u.frame.x * 0.6180339); }

// ---------- analytic scene (boxes) for far shadows, AO and reflection fallback ----------
fn hit_box(ro: vec3<f32>, rd: vec3<f32>, b: GBox) -> vec2<f32> {
  let r = select(rd, vec3(1e-6), abs(rd) < vec3(1e-6));
  let t1 = (b.mn.xyz - ro) / r; let t2 = (b.mx.xyz - ro) / r;
  return vec2(max(max(min(t1.x, t2.x), min(t1.y, t2.y)), min(t1.z, t2.z)), min(min(max(t1.x, t2.x), max(t1.y, t2.y)), max(t1.z, t2.z)));
}
fn hit_ell(ro: vec3<f32>, rd: vec3<f32>, b: GBox) -> vec2<f32> {
  let c = (b.mn.xyz + b.mx.xyz) * 0.5; let h = (b.mx.xyz - b.mn.xyz) * 0.5;
  let o = (ro - c) / h; let d = rd / h;
  let a = dot(d, d); let bb = dot(o, d); let cc = dot(o, o) - 1.0;
  let disc = bb * bb - a * cc;
  if disc < 0.0 { return vec2(1.0, -1.0); }
  let sq = sqrt(disc);
  return vec2((-bb - sq) / a, (-bb + sq) / a);
}
fn is_leafy(m: f32) -> bool { return abs(m - 4.0) < 0.5 || abs(m - 7.0) < 0.5; }
fn hit_any(ro: vec3<f32>, rd: vec3<f32>, b: GBox) -> vec2<f32> {
  if abs(b.mn.w - 4.0) < 0.5 { return hit_ell(ro, rd, b); }
  return hit_box(ro, rd, b);
}
fn leaf_gap(q: vec3<f32>) -> f32 { return smoothstep(0.55, 0.72, vnoise(q.xz * 1.6 + vec2(q.y * 0.7))); }
fn analytic_vis(p: vec3<f32>, l: vec3<f32>, seed: vec2<f32>) -> f32 {
  if l.y <= 0.0 { return 0.0; }
  let j = (hash22(seed) - 0.5) * 0.03;
  let rd = normalize(l + vec3(j.x, 0.0, j.y));
  var vis = 1.0;
  let nb = u32(u.env.w);
  for (var i = 0u; i < nb; i++) {
    let b = boxes[i];
    if abs(b.mn.w - 3.0) < 0.5 { continue; } // glass lets the sun through
    let h = hit_any(p, rd, b);
    if h.x < h.y && h.y > 0.0 {
      if is_leafy(b.mn.w) { vis *= mix(0.1, 1.0, leaf_gap(p + rd * max(h.x, 0.0))); } else { return 0.0; }
    }
  }
  return vis;
}
fn sd_box(p: vec3<f32>, b: GBox) -> f32 {
  let c = (b.mn.xyz + b.mx.xyz) * 0.5; let h = (b.mx.xyz - b.mn.xyz) * 0.5;
  let q = abs(p - c) - h;
  return length(max(q, vec3(0.0))) + min(max(q.x, max(q.y, q.z)), 0.0);
}
fn ground_ao(p: vec3<f32>) -> f32 {
  var ao = 1.0;
  let nb = u32(u.env.w);
  for (var i = 0u; i < nb; i++) {
    let b = boxes[i];
    var d = max(sd_box(p, b), 0.0);
    if abs(b.mn.w - 4.0) < 0.5 { let h = (b.mx.xyz - b.mn.xyz) * 0.5; d = max((length((p - (b.mn.xyz + b.mx.xyz) * 0.5) / h) - 1.0) * min(h.x, min(h.y, h.z)), 0.0); }
    let tall = sat((b.mx.y - p.y) / 2.5) * select(1.0, 0.3, is_leafy(b.mn.w) && b.mn.y > 1.0);
    ao *= 1.0 - 0.55 * tall * exp(-d * 1.6);
  }
  return ao;
}
fn sv(p: vec2<f32>) -> vec2<f32> {
  let uv = (p - SV_MIN) / SV_SIZE;
  if any(uv < vec2(0.0)) || any(uv > vec2(1.0)) { return vec2(1.0); }
  return textureSampleLevel(sunvis, samp, uv, 0.0).rg;
}

// ---------- full-screen helpers ----------
struct FsOut { @builtin(position) pos: vec4<f32>, @location(0) ndc: vec2<f32> };
@vertex fn vs_full(@builtin(vertex_index) i: u32) -> FsOut {
  let p = vec2(f32((i << 1u) & 2u), f32(i & 2u)) * 2.0 - 1.0;
  return FsOut(vec4(p, 1.0, 1.0), p);
}

// ---------- atmosphere: sky-view LUT (Hillaire), SH ambient ----------
fn lut_dir(uv: vec2<f32>) -> vec3<f32> {
  let s = (uv.y - 0.5) * 2.0;
  let lat = sign(s) * s * s * PI * 0.5;
  let az = uv.x * PI + atan2(u.sun.z, u.sun.x);
  return vec3(cos(lat) * cos(az), sin(lat), cos(lat) * sin(az));
}
@fragment fn fs_lut(in: FsOut) -> @location(0) vec4<f32> {
  let uv = in.pos.xy / LUT_RES;
  let rd = lut_dir(vec2(uv.x, 1.0 - uv.y));
  let ro = vec3(0.0, R_GROUND + 2.0, 0.0);
  return vec4(atmo_scatter(ro, rd, normalize(u.sun.xyz)), 1.0);
}
fn sky_uv(rd: vec3<f32>) -> vec2<f32> {
  let lat = asin(clamp(rd.y, -1.0, 1.0));
  var d = atan2(rd.z, rd.x) - atan2(u.sun.z, u.sun.x);
  d = abs(atan2(sin(d), cos(d))) / PI;
  let v = 0.5 + 0.5 * sign(lat) * sqrt(abs(lat) / (PI * 0.5));
  return vec2(d, 1.0 - v);
}
fn sky_rad(rd: vec3<f32>) -> vec3<f32> {
  let clear = textureSampleLevel(sky_lut, samp, sky_uv(rd), 0.0).rgb * u.light_rad.w + vec3(0.0006, 0.0009, 0.0018) * u.misc.z;
  // overcast: a luminance-matched grey dome, brighter overhead
  let oc = smoothstep(0.45, 0.95, u.sun.w);
  let eh = luma(u.light_rad.rgb) * max(u.light.y, 0.03);
  let grey = vec3(0.86, 0.89, 0.93) * eh * 0.1 * (0.5 + 0.5 * sat(rd.y * 2.0 + 0.2));
  return mix(clear, grey, oc * 0.92);
}
// same as sky_rad, usable from the SH compute pass (night term added separately there)
fn sky_rad_c(rd: vec3<f32>) -> vec3<f32> {
  let clear = textureSampleLevel(sky_lut, samp, sky_uv(rd), 0.0).rgb * u.light_rad.w;
  let oc = smoothstep(0.45, 0.95, u.sun.w);
  let eh = luma(u.light_rad.rgb) * max(u.light.y, 0.03);
  return mix(clear, vec3(0.86, 0.89, 0.93) * eh * 0.1 * (0.5 + 0.5 * sat(rd.y * 2.0 + 0.2)), oc * 0.92);
}
@compute @workgroup_size(1) fn cs_sh() {
  var c = array<vec3<f32>, 4>(vec3(0.0), vec3(0.0), vec3(0.0), vec3(0.0));
  let n = 256;
  var upper = vec3(0.0);
  for (var i = 0; i < n; i++) {
    let y = 1.0 - (f32(i) + 0.5) / f32(n);
    let r = sqrt(1.0 - y * y); let a = f32(i) * 2.39996;
    let d = vec3(r * cos(a), y, r * sin(a));
    upper += sky_rad_c(d) * y;
  }
  let sky_irr = upper * 2.0 * PI / f32(n);
  let ground = 0.18 / PI * (u.light_rad.rgb * max(u.light.y, 0.0) + sky_irr);
  for (var i = 0; i < n; i++) {
    let y = 1.0 - 2.0 * (f32(i) + 0.5) / f32(n);
    let r = sqrt(1.0 - y * y); let a = f32(i) * 2.39996;
    let d = vec3(r * cos(a), y, r * sin(a));
    var L = ground;
    if y > 0.0 { L = sky_rad_c(d); }
    L += vec3(0.0006, 0.0009, 0.0018) * u.misc.z; // moonlit night sky
    c[0] += L * 0.282095; c[1] += L * 0.488603 * d.y; c[2] += L * 0.488603 * d.z; c[3] += L * 0.488603 * d.x;
  }
  let k = 4.0 * PI / f32(n);
  // real skylight is less saturated than single-scattering Rayleigh (haze, multiple scattering)
  for (var j = 0; j < 4; j++) { let cc = c[j] * k; sh_out[j] = vec4(mix(vec3(dot(cc, vec3(0.2126, 0.7152, 0.0722))), cc, 0.72), 0.0); }
}
/// Diffuse irradiance / PI from the L1 SH of the sky + ground (multiply by albedo).
fn sh_irr(n: vec3<f32>) -> vec3<f32> {
  return max(vec3(0.0), sh[0].rgb * 0.282095 + 0.325735 * (sh[1].rgb * n.y + sh[2].rgb * n.z + sh[3].rgb * n.x));
}

// ---------- clouds ----------
fn cloud_density(p: vec3<f32>, detail: bool) -> f32 {
  let h = (p.y - CLOUD_BOT) / (CLOUD_TOP - CLOUD_BOT);
  if h < 0.0 || h > 1.0 { return 0.0; }
  let drift = vec3(wind_dir().x, 0.0, wind_dir().y) * u.wind.w * (6.0 + u.env.z * 0.5) * 0.66;
  let q = (p + drift) * 0.00013;
  let n = textureSampleLevel(noise3, samp_rep, vec3(q.x, h * 0.35, q.z), 0.0);
  let cover = u.sun.w;
  let base = n.r * 0.8 + n.b * 0.2;
  let grad = sat(h * 6.0) * sat((1.0 - h) * 2.2) * (0.6 + 0.4 * (1.0 - h));
  var d = sat((base * grad - (0.72 - cover * 0.72)) / (0.3 + cover * 0.2));
  if cover > 0.7 { d = max(d, (cover - 0.7) * 2.5 * grad * (0.6 + 0.4 * base)); }
  if detail && d > 0.0 {
    let dn = textureSampleLevel(noise3, samp_rep, (p + drift * 1.4) * 0.0012, 0.0).g;
    d = sat(d - (1.0 - dn) * 0.35 * (1.0 - d));
  }
  return d * 0.04;
}
fn cloud_shadow(p: vec3<f32>) -> f32 {
  if u.light.y < 0.03 { return 1.0; }
  let l = u.light.xyz;
  let t0 = (CLOUD_BOT + 300.0 - p.y) / l.y;
  let t1 = (CLOUD_BOT + 900.0 - p.y) / l.y;
  let od = (cloud_density(p + l * t0, false) + cloud_density(p + l * t1, false)) * 500.0;
  return mix(1.0, exp(-od), 0.92);
}
fn clouds(ro: vec3<f32>, rd: vec3<f32>, bg: vec3<f32>, seed: vec2<f32>) -> vec3<f32> {
  if rd.y < 0.015 || u.sun.w < 0.02 { return bg; }
  let t0 = (CLOUD_BOT - ro.y) / rd.y;
  let t1 = min((CLOUD_TOP - ro.y) / rd.y, 60000.0);
  if t1 <= t0 { return bg; }
  let steps = select(select(24, 14, u.grass.w < 1.5), 10, u.grass.w < 0.5); // TAA integrates the per-frame jitter
  let dt = (t1 - t0) / f32(steps);
  var t = t0 + dt * tnoise(seed);
  var T = 1.0; var S = vec3(0.0);
  let l = u.light.xyz;
  let c = dot(rd, l);
  let phase = mix(phase_hg(c, 0.65), phase_hg(c, -0.25), 0.3) + 0.04;
  let amb = sh_irr(vec3(0.0, 1.0, 0.0)) * PI;
  for (var i = 0; i < steps; i++) {
    let p = ro + rd * t;
    let d = cloud_density(p, true);
    if d > 0.0005 {
      var od = 0.0;
      let ls = array<f32, 3>(90.0, 300.0, 800.0);
      for (var k = 0; k < 3; k++) { od += cloud_density(p + l * ls[k], false) * ls[k] * 0.8; }
      let beer = exp(-od) ;
      let powder = 1.0 - exp(-od * 2.0 - d * 40.0);
      let h = (p.y - CLOUD_BOT) / (CLOUD_TOP - CLOUD_BOT);
      let lit = (u.light_rad.rgb * phase * beer * mix(1.0, powder, 0.6) * 2.0 + amb * (0.35 + 0.65 * h) * 0.9) * (1.0 - 0.75 * u.misc.z);
      let st = exp(-d * dt);
      S += T * lit * (1.0 - st);
      T *= st;
      if T < 0.02 { break; }
    }
    t += dt;
  }
  let haze = 1.0 - exp(-t0 * 0.000035);
  return mix(bg * T + S, bg, haze);
}

// ---------- shadows (2 cascades, PCSS-style soft filtering) ----------
fn cascade_vis(lvp: mat4x4<f32>, layer: i32, p: vec3<f32>, radius: f32, seed: vec2<f32>) -> f32 {
  let c = lvp * vec4(p, 1.0);
  let uv = c.xy * vec2(0.5, -0.5) + 0.5;
  if any(uv < vec2(0.02)) || any(uv > vec2(0.98)) || c.z > 1.0 || c.z < 0.0 { return -1.0; }
  let texel = 1.0 / 2048.0;
  let ang = tnoise(seed) * 6.2832;
  // blocker search: average depth of occluders near the receiver
  var bsum = 0.0; var bn = 0.0;
  for (var i = 0; i < 6; i++) {
    let th = f32(i) * 2.39996 + ang; let r = sqrt((f32(i) + 0.5) / 6.0) * 10.0 * texel;
    let o = uv + vec2(cos(th), sin(th)) * r;
    let d = textureLoad(shadow_map, vec2<i32>(clamp(o, vec2(0.0), vec2(0.9999)) * 2048.0), layer, 0);
    if d < c.z - 0.00025 { bsum += d; bn += 1.0; }
  }
  var dz = 0.0;
  if bn > 0.5 { dz = (c.z - bsum / bn) * 800.0; }  // metres between blocker and receiver
  let pen = (0.03 + dz * 0.012) / (2.0 * radius);  // penumbra in shadow-map uv
  let rr = clamp(pen, 1.5 * texel, 24.0 * texel);
  var s = 0.0;
  for (var i = 0; i < 8; i++) {
    let th = f32(i) * 2.39996 + ang; let r = sqrt((f32(i) + 0.5) / 8.0) * rr;
    s += textureSampleCompareLevel(shadow_map, shadow_samp, uv + vec2(cos(th), sin(th)) * r, layer, c.z - 0.00012);
  }
  return s / 8.0;
}
/// Cheap 4-tap filtered shadow for dense foliage (grass blades).
fn shadow_fast(p: vec3<f32>, n: vec3<f32>) -> f32 {
  if u.light.y <= 0.0 { return 0.0; }
  let c = u.light_vp0 * vec4(p + n * 0.03, 1.0);
  let uv = c.xy * vec2(0.5, -0.5) + 0.5;
  if any(uv < vec2(0.02)) || any(uv > vec2(0.98)) || c.z > 1.0 { return sv(p.xz).r * cloud_shadow(p); }
  let t = 1.2 / 2048.0;
  var s = 0.0;
  for (var i = 0; i < 4; i++) {
    let o = vec2(select(-t, t, (i & 1) == 1), select(-t, t, i > 1));
    s += textureSampleCompareLevel(shadow_map, shadow_samp, uv + o, 0, c.z - 0.00012);
  }
  return s * 0.25 * cloud_shadow(p);
}
fn shadow(p: vec3<f32>, n: vec3<f32>, seed: vec2<f32>) -> f32 {
  if u.light.y <= 0.0 { return 0.0; }
  let d = distance(p, u.cam.xyz);
  if d > 14.0 { return shadow_fast(p + n * (0.02 + d * 0.002), n); } // far: 4-tap filter is indistinguishable
  let q0 = p + n * (0.02 + d * 0.0015);
  var v = cascade_vis(u.light_vp0, 0, q0, u.misc.x, seed);
  if v < 0.0 { v = cascade_vis(u.light_vp1, 1, p + n * (0.08 + d * 0.003), u.misc.y, seed); }
  if v < 0.0 { v = sv(p.xz).r; }
  return v * cloud_shadow(p);
}

// ---------- lighting ----------
fn fogged(c: vec3<f32>, wp: vec3<f32>) -> vec3<f32> {
  let dv = wp - u.cam.xyz;
  let d = length(dv);
  let rd = dv / max(d, 1e-4);
  let a = u.fog.x; let b = u.fog.y;
  let dy = dv.y;
  var integ = a * exp(-b * u.cam.y) * d;
  if abs(dy) > 0.01 { integ *= (1.0 - exp(-b * dy)) / (b * dy); }
  let ext = exp(-integ - d * 0.000012);
  let skyc = sky_rad(normalize(vec3(rd.x, max(rd.y, 0.03), rd.z)));
  let sun_in = u.light_rad.rgb * phase_hg(dot(rd, u.light.xyz), 0.72) * 0.6;
  return c * ext + (skyc + sun_in) * (1.0 - ext);
}
struct Mat { alb: vec3<f32>, rough: f32, f0: vec3<f32>, ao: f32 };
struct Lit { c: vec3<f32>, ind: vec3<f32>, w: f32 };
/// Full PBR lighting. Smooth surfaces leave their environment reflection to the SSR composite.
fn shade(m: Mat, n: vec3<f32>, wp: vec3<f32>, vis: f32) -> Lit {
  let v = normalize(u.cam.xyz - wp);
  let l = u.light.xyz;
  let direct = brdf_direct(m.alb, m.f0, m.rough, n, v, l) * u.light_rad.rgb * vis;
  let nv = max(dot(n, v), 1e-4);
  let eb = env_brdf(m.f0, m.rough, nv);
  var ind = m.alb * (1.0 - eb) * sh_irr(n) * m.ao;
  var w = 0.0;
  if m.rough < 0.6 { w = luma(eb) * mix(m.ao, 1.0, 0.5); }
  else { ind += eb * sky_rad(reflect(-v, n)) * mix(0.25, 0.6, sat(n.y)) * m.ao; }
  return Lit(direct + ind, ind, w);
}
fn tbn_bump(n: vec3<f32>, t: vec3<f32>, b: vec3<f32>, g: vec2<f32>) -> vec3<f32> { return normalize(n - t * g.x - b * g.y); }

// ---------- one-bounce analytic reflection (SSR fallback) ----------
fn ground_alb(p: vec2<f32>) -> vec3<f32> {
  if p.x >= 0.0 && p.x < 135.0 && p.y >= 0.0 && p.y < 60.0 {
    let t = textureLoad(turf, vec2<i32>(p * 10.0), 0);
    if (t.a & 15u) <= 1u { return srgb(vec3(0.17, 0.3, 0.09)); }
    if (t.a & 15u) == 4u { return srgb(vec3(0.55, 0.54, 0.5)); }
    return srgb(vec3(0.3, 0.25, 0.18));
  }
  if p.x < -2.0 && p.x > -9.0 { return srgb(vec3(0.12)); }
  return srgb(vec3(0.17, 0.28, 0.1));
}
fn trace(ro: vec3<f32>, rd: vec3<f32>) -> vec3<f32> {
  var tb = 1e9; var bi = -1;
  let nb = u32(u.env.w);
  for (var i = 0u; i < nb; i++) {
    let h = hit_any(ro, rd, boxes[i]);
    if h.x < h.y && h.x > 0.0 && h.x < tb { tb = h.x; bi = i32(i); }
  }
  if bi >= 0 {
    let b = boxes[bi];
    let p = ro + rd * tb;
    let c = (b.mn.xyz + b.mx.xyz) * 0.5; let hs = (b.mx.xyz - b.mn.xyz) * 0.5;
    let dd = (p - c) / hs; let ad = abs(dd);
    var n = select(select(vec3(0.0, 0.0, sign(dd.z)), vec3(0.0, sign(dd.y), 0.0), ad.y > ad.z), vec3(sign(dd.x), 0.0, 0.0), ad.x > ad.y && ad.x > ad.z);
    if abs(b.mn.w - 4.0) < 0.5 { n = normalize(dd / hs); }
    var alb = srgb(b.col.rgb);
    if abs(b.mn.w - 9.0) < 0.5 && abs(n.y) < 0.5 && house_window(p, n) { alb = vec3(0.02, 0.025, 0.03); }
    let vis = select(1.0, sv(p.xz).r, p.y < 1.5) * sat(dot(n, u.light.xyz));
    return fogged(alb * (u.light_rad.rgb * vis / PI + sh_irr(n)), p);
  }
  if rd.y < 0.0 {
    let p = ro + rd * (-ro.y / rd.y);
    let s = sv(p.xz);
    return fogged(ground_alb(p.xz) * (u.light_rad.rgb * s.r * max(u.light.y, 0.0) / PI + sh_irr(vec3(0.0, 1.0, 0.0)) * s.g), p);
  }
  // reflections see a cloud-tinted sky (a full cloud march per reflected ray would be noisy and slow)
  let sk = sky_rad(rd);
  return mix(sk, vec3(luma(sk)) * 1.1, u.sun.w * 0.6);
}

// ---------- windows with interior mapping (fake rooms behind the glass) ----------
fn house_window(p: vec3<f32>, n: vec3<f32>) -> bool {
  let a = select(p.x, p.z, abs(n.x) > 0.5);
  let f = fract(a / 4.0);
  return f > 0.3 && f < 0.75 && ((p.y > 1.2 && p.y < 2.4) || (p.y > 3.4 && p.y < 4.6));
}
/// A room behind the glass: `p0` entry point (x across from the room centre, y above the floor, z = 0 at the
/// glass), `d0` view ray (x across, y up, z inward). Returns the lit colour and the light level at the hit.
struct Room { c: vec3<f32>, light: vec3<f32> };
fn room(p0: vec3<f32>, d0: vec3<f32>, rw: f32, depth: f32, seed: f32) -> Room {
  let ch = 2.6;
  let d = normalize(vec3(d0.x, d0.y, max(d0.z, 0.05)));
  let tx = (select(-rw * 0.5, rw * 0.5, d.x > 0.0) - p0.x) / d.x;
  let ty = (select(0.0, ch, d.y > 0.0) - p0.y) / d.y;
  let tz = (depth - p0.z) / d.z;
  let t = min(tx, min(ty, tz));
  let h = p0 + d * t;
  let pal = array<vec3<f32>, 4>(vec3(0.85, 0.8, 0.68), vec3(0.62, 0.7, 0.72), vec3(0.75, 0.72, 0.6), vec3(0.8, 0.66, 0.6));
  var c = pal[u32(seed * 3.99)];
  if t == ty {
    if d.y < 0.0 { c = mix(vec3(0.35, 0.22, 0.12), vec3(0.45, 0.3, 0.17), step(0.5, fract(h.x * 5.0 + floor(h.z * 0.8) * 0.37))); }
    else { c = vec3(0.92); }
  } else if t == tz {
    // furniture and a picture on the back wall
    if h.y < 0.85 && abs(h.x) < rw * 0.35 { c = mix(vec3(0.25, 0.2, 0.18), vec3(0.3, 0.33, 0.4), seed); }
    if abs(h.x - (seed - 0.5)) < 0.45 && abs(h.y - 1.6) < 0.3 { c = vec3(0.3, 0.4, 0.5) * (0.6 + 0.4 * vnoise(h.xy * 9.0)); }
  } else if h.z > depth - 0.6 && h.y < 1.9 && seed > 0.5 {
    c = vec3(0.35, 0.25, 0.18); // wardrobe / shelf
  }
  let day = sh_irr(vec3(0.0, 0.0, -1.0)) * PI * 0.35 * (1.0 - h.z / depth * 0.65);
  let lit = step(seed, u.misc.w);
  let lamp = vec3(1.0, 0.72, 0.42) * 1.6 / (1.0 + dot(h - vec3(0.0, ch - 0.3, depth * 0.5), h - vec3(0.0, ch - 0.3, depth * 0.5)) * 0.3) * lit;
  return Room(srgb(c) * (day + lamp), day * 1.4 + lamp * 0.6 + 0.02);
}
/// `w`: position in the window (0..1 across, 0..1 up), `d`: view ray into the room (x across, y up, z inward).
fn interior(w: vec2<f32>, d0: vec3<f32>, size: vec2<f32>, seed: f32) -> vec3<f32> {
  let r = room(vec3((w.x - 0.5) * size.x, 0.9 + w.y * size.y, 0.0), d0, size.x + 2.6, 3.2 + seed * 2.0, seed);
  var col = r.c;
  // curtains drawn at the sides
  let cx = abs(w.x - 0.5);
  if cx > 0.36 - seed * 0.08 { col = srgb(mix(vec3(0.7, 0.62, 0.5), vec3(0.45, 0.5, 0.6), seed)) * (0.75 + 0.25 * sin(w.x * 70.0)) * r.light; }
  return col;
}
fn window_glass(wuv: vec2<f32>, size: vec2<f32>, n: vec3<f32>, tang: vec3<f32>, wp: vec3<f32>, seed: f32) -> vec3<f32> {
  let v = normalize(wp - u.cam.xyz);
  let dl = vec3(dot(v, tang), v.y, max(dot(v, -n), 0.02));
  // the glass sits 12 cm into the wall: rays that hit the reveal first see the plastered jamb
  let depth = 0.12;
  let g = wuv * size + dl.xy * (depth / dl.z);
  if g.x < 0.0 || g.x > size.x || g.y < 0.0 || g.y > size.y {
    let side = select(0.75, 0.55, g.y > size.y || g.y < 0.0);
    return srgb(vec3(0.85, 0.83, 0.76)) * (sh_irr(n) * side + u.light_rad.rgb * 0.02 * sat(dot(-tang * sign(dl.x), u.light.xyz)));
  }
  return interior(g / size, dl, size, seed) * 0.85;
}

// ---------- ground ----------
struct GOut { @builtin(position) pos: vec4<f32>, @location(0) w: vec3<f32> };
@vertex fn vs_ground(@builtin(vertex_index) i: u32) -> GOut {
  var c = array<vec2<f32>, 6>(vec2(-2500.0, -2500.0), vec2(2500.0, -2500.0), vec2(2500.0, 2500.0), vec2(-2500.0, -2500.0), vec2(2500.0, 2500.0), vec2(-2500.0, 2500.0));
  let w = vec3(c[i].x + 67.0, 0.0, c[i].y + 30.0);
  return GOut(u.vp * vec4(w, 1.0), w);
}
fn stripe_dir(d: u32) -> vec2<f32> {
  if d == 0u { return vec2(1.0, 0.0); }
  if d == 1u { return vec2(-1.0, 0.0); }
  if d == 2u { return vec2(0.0, 1.0); }
  return vec2(0.0, -1.0);
}
fn turf_col(t: vec4<u32>, p: vec2<f32>) -> vec3<f32> {
  let hp = f32(t.g) / 255.0;
  var c = mix(vec3(0.42, 0.37, 0.2), vec3(0.13, 0.25, 0.06), hp * (1.0 - 0.8 * u.env.y));
  if (t.a & 15u) == 1u { c = mix(c, vec3(0.3, 0.32, 0.14), 0.45); }
  c *= 0.82 + 0.36 * fbm2(p * 0.45);
  return srgb(c);
}
fn snowy(c: vec3<f32>, up: f32) -> vec3<f32> { return mix(c, vec3(0.8, 0.83, 0.88), sat(u.env.x / 4.0) * up); }
fn ripple_n(wp: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
  if u.fog.z < 0.05 { return n; }
  let q = wp.xz * 6.0;
  let cell = floor(q);
  let f = fract(q) - 0.5 - (hash22(cell) - 0.5) * 0.5;
  let ph = fract(u.cam.w * 1.1 + hash2(cell));
  let on = step(hash2(cell + floor(u.cam.w * 1.1 + hash2(cell))), sat(u.fog.z / 6.0) * 0.7 + 0.1);
  let r = length(f) - ph * 0.45;
  let near = sat(1.0 - distance(wp, u.cam.xyz) / 9.0);
  return normalize(n + vec3(f.x, 0.0, f.y) * sin(r * 70.0) * exp(-abs(r) * 40.0) * (1.0 - ph) * 0.35 * on * near);
}
/// Field patchwork beyond the lot: pasture, wheat, ploughed earth.
fn field(p: vec2<f32>) -> vec3<f32> {
  let v = voronoi(p / 90.0);
  let kind = v.y;
  let d = fbm2(p * 0.05);
  if kind < 0.45 { return srgb(vec3(0.16, 0.27, 0.09) * (0.8 + 0.4 * d)); }
  if kind < 0.7 { return srgb(mix(vec3(0.55, 0.47, 0.25), vec3(0.62, 0.55, 0.3), d) * (0.85 + 0.15 * sin((p.x + p.y * kind) * 1.7))); }
  return srgb(vec3(0.3, 0.22, 0.15) * (0.75 + 0.3 * sin(dot(p, vec2(kind, 1.0 - kind)) * 3.0) + 0.2 * d));
}
@fragment fn fs_ground(in: GOut) -> FOut {
  if in.w.x > u.dig.x && in.w.x < u.dig.z && in.w.z > u.dig.y && in.w.z < u.dig.w { discard; } // the excavation is drawn as its own mesh
  let p = in.w.xz;
  let dpx = dpdx(p); let dpy = dpdy(p); // for the ground textures, sampled inside the per-kind branches
  let dist = distance(in.w, u.cam.xyz);
  var m = Mat(field(p), 0.95, vec3(0.04), 1.0);
  var n = vec3(0.0, 1.0, 0.0);
  var hard = false;
  let e = 0.012;
  if p.x >= 0.0 && p.x < 135.0 && p.y >= 0.0 && p.y < 60.0 {
    let t = textureLoad(turf, vec2<i32>(p * 10.0), 0);
    switch (t.a & 15u) {
      case 0u, 1u: {
        let soil = srgb(vec3(0.2, 0.15, 0.1) * (0.7 + 0.5 * vnoise(p * 9.0)));
        let thatch = srgb(vec3(0.32, 0.27, 0.15)) * (0.7 + 0.6 * vnoise(p * vec2(80.0, 9.0)));
        let cover = sat(f32(t.r) / 25.0);
        // the lawn photo (Grass004) at two scales so it never visibly repeats, then the lawn's health on top
        let lawn = mix(gtex(p, 0, 0.45, dpx, dpy).rgb, gtex(p + 0.37, 0, 0.13, dpx, dpy).rgb, 0.35) * vec3(0.92, 1.04, 0.86);
        let hp = f32(t.g) / 255.0 * (1.0 - 0.8 * u.env.y);
        var turf = mix(srgb(vec3(0.42, 0.37, 0.2)) * (0.6 + 1.2 * luma(lawn)), lawn, hp);
        if (t.a & 15u) == 1u { turf = mix(turf, srgb(vec3(0.3, 0.32, 0.14)), 0.35); } // meadow: yellower, coarser
        turf *= 0.82 + 0.36 * fbm2(p * 0.45);
        m.alb = mix(mix(soil, thatch, 0.35), turf, mix(0.3, 1.0, cover) * sat(dist / 3.0 + 0.6));
        m.ao = mix(0.45, 0.8, sat(1.0 - f32(t.r) / 200.0));
      }
      case 2u: {
        let h = fbm(p * 6.0);
        n = tbn_bump(n, vec3(1.0, 0.0, 0.0), vec3(0.0, 0.0, 1.0), vec2(fbm(p * 6.0 + vec2(e * 6.0, 0.0)) - h, fbm(p * 6.0 + vec2(0.0, e * 6.0)) - h) * 6.0);
        m.alb = srgb(vec3(0.19, 0.13, 0.08) * (0.7 + 0.6 * h));
      }
      case 3u: {
        // gravel with moss creeping in (Poly Haven aerial_grass_rock), two scales, bumped by its height
        let ga = gtex(p, 1, 0.33, dpx, dpy);
        let gr = mix(ga.rgb, gtex(p + 0.61, 1, 0.09, dpx, dpy).rgb, 0.3);
        m.alb = mix(gr, vec3(luma(gr)) * vec3(1.02, 1.0, 0.96), 0.55); // stone grey, moss only in the hollows
        let hx = gtex(p + vec2(0.01, 0.0), 1, 0.33, dpx, dpy).a - ga.a;
        let hz = gtex(p + vec2(0.0, 0.01), 1, 0.33, dpx, dpy).a - ga.a;
        n = tbn_bump(n, vec3(1.0, 0.0, 0.0), vec3(0.0, 0.0, 1.0), -vec2(hx, hz) * 6.0 * sat(1.0 - dist / 20.0));
        m.ao = 0.55 + 0.45 * ga.a;
      }
      case 4u: { m.alb = srgb(vec3(0.55, 0.54, 0.5) * (0.88 + 0.15 * fbm(p * 4.0))); m.rough = 0.8; hard = true; }
      default: { m.alb = srgb(vec3(0.25)); }
    }
  } else if p.x < -2.0 && p.x > -9.0 {
    // asphalt with aggregate, worn markings and cracks
    let agg = vnoise(p * 60.0);
    m.alb = srgb(vec3(0.1, 0.1, 0.11) * (0.75 + 0.5 * agg) * (0.9 + 0.2 * fbm(p * 0.5)));
    if abs(p.x + 5.5) < 0.06 && fract(p.y / 6.0) < 0.5 { m.alb = mix(m.alb, srgb(vec3(0.8, 0.78, 0.7)), 0.85 * step(0.25, fbm(p * 8.0))); }
    if abs(p.x + 8.7) < 0.05 || abs(p.x + 2.3) < 0.05 { m.alb = srgb(vec3(0.75)); }
    let crack = smoothstep(0.02, 0.0, abs(fbm(p * 1.3) - 0.5)) * step(0.6, vnoise(p * 0.3));
    m.alb *= 1.0 - crack * 0.6;
    m.rough = mix(0.92, 0.8, agg);
    n = tbn_bump(n, vec3(1.0, 0.0, 0.0), vec3(0.0, 0.0, 1.0), (vec2(vnoise(p * 60.0 + vec2(0.5, 0.0)), vnoise(p * 60.0 + vec2(0.0, 0.5))) - agg) * 0.6 * sat(1.0 - dist / 12.0));
    hard = true;
  } else if p.x < 0.0 && p.x >= -2.0 {
    let j = max(step(fract(p.y / 1.5), 0.012), step(abs(p.x + 1.0), 0.008));
    m.alb = srgb(vec3(0.58, 0.57, 0.54) * (0.9 + 0.12 * fbm(p * 3.0)) * (1.0 - 0.4 * j));
    m.rough = 0.8; hard = true;
  } else if p.x < -9.0 && p.x > -10.0 {
    m.alb = srgb(vec3(0.3, 0.27, 0.2));
  } else {
    let a = sat(dist / 300.0);
    m.alb = mix(srgb(vec3(0.15, 0.27, 0.09) * (0.75 + 0.5 * fbm(p * 0.3))), m.alb, a);
  }
  let s = sv(p);
  m.ao *= s.g;
  // autumn leaf litter: overlapping leaves in browns, oranges and yellows
  let lit = leaves_at(p);
  if lit > 0.05 {
    let vl = voronoi(p * 9.0 + vec2(lit * 3.0));
    let leaf = smoothstep(0.42, 0.3, vl.x) * smoothstep(0.0, 0.5, lit + vl.y * 0.3 - 0.2);
    let lc = mix(mix(vec3(0.45, 0.2, 0.06), vec3(0.62, 0.42, 0.1), vl.y), vec3(0.35, 0.25, 0.12), step(0.7, vl.y));
    m.alb = mix(m.alb, srgb(lc * (0.75 + 0.4 * hash2(floor(p * 9.0)))), leaf * sat(lit * 1.5));
  }
  var oldpath = false;
  if p.x >= 0.0 && p.x < 135.0 && p.y >= 0.0 && p.y < 60.0 { oldpath = (textureLoad(turf, vec2<i32>(p * 10.0), 0).a & 64u) != 0u; }
  let fr = frost_at(s.r, oldpath);
  if fr > 0.01 { m.alb = frosty(m.alb, fr, in.w); m.rough = mix(m.rough, 0.5, fr); }
  m.alb = mix(m.alb, vec3(0.8, 0.83, 0.88), sat(snow_cm(p) / 3.0));
  var refl = 0.0;
  if hard && u.fog.w > 0.01 {
    let thr = 0.75 - u.frame.y * 0.35;
    let puddle = smoothstep(thr, thr + 0.07, fbm(p * 0.35)) * smoothstep(0.02, 0.2, u.frame.y);
    m.alb *= 1.0 - 0.5 * u.fog.w;
    m.rough = mix(m.rough, 0.04, max(puddle, u.fog.w * 0.6));
    n = normalize(mix(n, vec3(0.0, 1.0, 0.0), puddle));
    n = ripple_n(in.w, n);
  } else if !hard { m.alb *= 1.0 - 0.25 * u.fog.w; }
  let vis = shadow(in.w, n, in.pos.xy);
  let r = shade(m, n, in.w, vis);
  return fout(fogged(r.c, in.w), n, r.w * select(0.0, 1.0, hard), m.rough, r.ind);
}

// ---------- washable surfaces ----------
struct S { o: vec4<f32>, uu: vec4<f32>, vv: vec4<f32>, n: vec4<f32>, size: vec4<f32> };
@group(1) @binding(15) var<uniform> s: S;
@group(1) @binding(16) var grime: texture_2d<f32>;
@group(1) @binding(17) var aux: texture_2d<f32>;
@group(1) @binding(25) var water: texture_2d<f32>; // r sqrt(film mm), g sediment concentration, b pore saturation
struct SOut { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32>, @location(1) w: vec3<f32> };
@vertex fn vs_surf(@builtin(vertex_index) i: u32) -> SOut {
  var c = array<vec2<f32>, 6>(vec2(0.0, 0.0), vec2(1.0, 0.0), vec2(1.0, 1.0), vec2(0.0, 0.0), vec2(1.0, 1.0), vec2(0.0, 1.0));
  let w = s.o.xyz + s.uu.xyz * c[i].x + s.vv.xyz * c[i].y;
  return SOut(u.vp * vec4(w, 1.0), c[i], w);
}
fn line(x: f32, period: f32, width: f32) -> f32 { return step(abs(fract(x / period + 0.5) - 0.5) * period, width); }
fn lined(x: f32, period: f32) -> f32 { return abs(fract(x / period + 0.5) - 0.5) * period; }
fn seg7(p: vec2<f32>, m: u32) -> bool {
  let t = 0.14;
  let segs = array<bool, 7>(p.y > 1.0 - t, p.x > 1.0 - t && p.y > 0.5, p.x > 1.0 - t && p.y < 0.5, p.y < t, p.x < t && p.y < 0.5, p.x < t && p.y > 0.5, abs(p.y - 0.5) < t * 0.5);
  var on = false;
  for (var k = 0u; k < 7u; k++) { if ((m >> k) & 1u) == 1u && segs[k] { on = true; } }
  return on;
}
fn aux_at(uv: vec2<f32>) -> vec4<f32> {
  let f = uv * s.size.zw - 0.5;
  let i = vec2<i32>(floor(f)); let t = fract(f);
  let mx = vec2<i32>(s.size.zw) - 1;
  let a = textureLoad(aux, clamp(i, vec2(0), mx), 0);
  let b = textureLoad(aux, clamp(i + vec2(1, 0), vec2(0), mx), 0);
  let c = textureLoad(aux, clamp(i + vec2(0, 1), vec2(0), mx), 0);
  let d = textureLoad(aux, clamp(i + vec2(1, 1), vec2(0), mx), 0);
  return mix(mix(a, b, t.x), mix(c, d, t.x), t.y);
}
/// Base material height (for bump) at metres `m` on surface material `mat`.
fn surf_height(m: vec2<f32>, mat: u32) -> f32 {
  if mat == 0u { return vnoise(vec2(m.x * 70.0, m.y * 3.0)) * 0.4 + vnoise(m * 40.0) * 0.6 - smoothstep(0.012, 0.0, lined(m.x, 4.0)) * 2.0; }
  if mat == 1u { let row = floor(m.y / 0.6); return fbm(m * 7.0) - smoothstep(0.012, 0.0, min(lined(m.x + row * 0.3, 0.6), lined(m.y, 0.6))) * 2.5; }
  if mat == 2u { return -smoothstep(0.015, 0.0, lined(m.y, 0.575)) * 2.0; }
  if mat == 3u {
    if m.y < 0.8 { let row = floor(m.y / 0.075); return vnoise(m * 50.0) * 0.4 - smoothstep(0.006, 0.0, min(lined(m.y, 0.075), lined(m.x + row * 0.115, 0.23))) * 1.6; }
    return fbm(m * 25.0) * 0.6;
  }
  if mat == 7u || mat == 8u {
    let q = select(m, m.yx, mat == 7u && s.size.y > 2.2); // the shed's shiplap runs across
    return vnoise(vec2(q.x * 3.0, q.y * 60.0)) * 0.5 - smoothstep(0.01, 0.0, lined(select(q.x, q.y, mat == 8u), select(0.15, 0.145, mat == 8u))) * 2.0;
  }
  if mat == 6u || mat == 9u { return 0.0; }
  if mat == 10u { return vnoise(vec2(m.x * 2.0, m.y * 80.0)) * 0.4 - smoothstep(0.004, 0.0, lined(m.x, 0.09)) * 1.5; }
  return fbm(m * 25.0) * 0.6;
}
/// Chemical film colour while it dwells: detergent foam, degreaser, biocide, efflorescence cleaner, sealer gloss.
fn chem_film(c: vec3<f32>, kind: f32, age: f32, m: vec2<f32>, rough: ptr<function, f32>) -> vec3<f32> {
  if kind < 0.5 || age < 0.0 { return c; }
  let k = u32(kind + 0.5);
  if k == 5u { *rough = mix(*rough, 0.12, sat(1.0 - age / 600.0)); return c * 0.92; } // sealer cures glossy
  let dwell = sat(1.0 - age / 15.0);
  if dwell <= 0.0 { return c; }
  if k == 1u { // foam: bubbly, slides down walls
    let b = smoothstep(0.35, 0.6, vnoise(m * 60.0) * 0.6 + vnoise(m * 14.0) * 0.6);
    *rough = mix(*rough, 0.35, dwell);
    return mix(c, vec3(0.96, 0.97, 0.98), dwell * (0.45 + 0.4 * b));
  }
  let tint = array<vec3<f32>, 3>(vec3(0.9, 0.8, 0.45), vec3(0.6, 0.85, 0.55), vec3(0.75, 0.82, 0.95));
  *rough = mix(*rough, 0.15, dwell * 0.7);
  return mix(c, c * tint[min(k - 2u, 2u)], dwell * 0.6);
}
/// Paint atlas lookup for the car (same mapping as wash::car_uv): metres in the atlas.
fn car_uv(p: vec3<f32>, n: vec3<f32>) -> vec2<f32> {
  let x0 = vec2(10.8, 15.32); let z0 = vec2(6.35, 8.2); let H = 1.3;
  let uu = clamp(p.x - x0.x, 0.0, x0.y - x0.x - 0.001);
  let y = clamp(p.y, 0.0, H - 0.001);
  if n.y > 0.6 { return vec2(uu, 2.0 * H + clamp(p.z - z0.x, 0.0, z0.y - z0.x - 0.001)); }
  if n.z > 0.0 || (abs(n.z) < 0.3 && p.z > (z0.x + z0.y) * 0.5) { return vec2(uu, H + y); }
  return vec2(uu, y);
}
@fragment fn fs_surf(in: SOut) -> FOut {
  let g = textureSample(grime, samp, in.uv);
  let a = aux_at(in.uv);
  let m = in.uv * s.size.xy;
  let mat = u32(s.n.w);
  let N0 = s.n.xyz;
  let T = normalize(s.uu.xyz); let B = normalize(s.vv.xyz);
  var c = vec3(0.6);
  var painted = false;
  var rough = 0.85;
  var glass = false;
  var wuv = vec2(0.0); var wseed = 0.0;
  if mat == 0u {
    c = vec3(0.58, 0.57, 0.54) * (0.9 + 0.1 * vnoise(vec2(m.x * 70.0, m.y * 2.0)) + 0.06 * fbm(m * 3.0));
  } else if mat == 1u {
    let row = floor(m.y / 0.6);
    let cell = floor(vec2(m.x / 0.6 + row * 0.5, row));
    c = vec3(0.62, 0.58, 0.5) * (0.78 + 0.32 * hash2(cell)) * (0.9 + 0.12 * fbm(m * 9.0));
    c = mix(c, vec3(0.32, 0.3, 0.26), max(line(m.x + row * 0.3, 0.6, 0.006), line(m.y, 0.6, 0.006)));
    let q = (m - vec2(0.5, 6.2)) / vec2(0.22, 0.38);
    if q.x >= 0.0 && q.x < 4.4 && q.y >= 0.0 && q.y < 1.0 {
      let masks = array<u32, 4>(6u, 111u, 125u, 91u);
      if seg7(vec2(fract(q.x / 1.1) * 1.1, q.y), masks[min(u32(floor(q.x / 1.1)), 3u)]) { c *= 0.6; }
    }
  } else if mat == 2u {
    painted = true; rough = 0.45;
    c = vec3(0.86, 0.86, 0.84) * (1.0 - 0.2 * line(m.x, 3.0, 0.01));
  } else if mat == 3u {
    painted = m.y >= 0.8;
    if m.y < 0.8 {
      let row = floor(m.y / 0.075);
      let b = floor(vec2((m.x + row * 0.115) / 0.23, row));
      c = vec3(0.5, 0.24, 0.17) * (0.75 + 0.4 * hash2(b));
      c = mix(c, vec3(0.65, 0.63, 0.58), max(line(m.y, 0.075, 0.005), line(m.x + row * 0.115, 0.23, 0.005)));
    } else {
      c = vec3(0.88, 0.84, 0.74) * (0.94 + 0.08 * fbm(m * 6.0));
      rough = 0.9;
    }
    let wx = array<f32, 4>(2.5, 6.0, 12.0, 15.5);
    for (var k = 0; k < 4; k++) {
      for (var j = 0; j < 2; j++) {
        let r = m - vec2(wx[k], select(3.4, 1.2, j == 0));
        if r.x > 0.0 && r.x < 2.0 && r.y > 0.0 && r.y < 1.2 {
          let frame = min(min(r.x, 2.0 - r.x), min(r.y, 1.2 - r.y));
          if frame < 0.06 || abs(r.x - 1.0) < 0.03 || abs(r.y - 0.75) < 0.025 { c = vec3(0.95, 0.95, 0.93); rough = 0.4; painted = true; }
          else { glass = true; wuv = r / vec2(2.0, 1.2); wseed = hash2(vec2(f32(k), f32(j)) + 3.0); }
        }
      }
    }
    if m.x > 9.0 && m.x < 10.0 && m.y < 2.1 {
      c = vec3(0.3, 0.12, 0.06) * (0.85 + 0.2 * vnoise(vec2(m.x * 4.0, m.y * 40.0)));
      if abs(m.x - 9.85) < 0.03 && abs(m.y - 1.0) < 0.06 { c = vec3(0.8, 0.65, 0.3); rough = 0.25; }
      rough = 0.5; painted = true;
    }
  } else if mat == 5u { // rear/side walls: render with sash windows on a 4 m grid, ground and first floor
    painted = true;
    c = vec3(0.88, 0.85, 0.76) * (0.94 + 0.08 * fbm(m * 6.0));
    let k = floor(m.x / 4.0);
    let r = vec2(m.x - (k * 4.0 + 1.2), select(m.y - 3.4, m.y - 1.2, m.y < 3.0));
    if r.x > 0.0 && r.x < 1.8 && r.y > 0.0 && r.y < 1.2 && m.x < s.size.x - 1.0 {
      let frame = min(min(r.x, 1.8 - r.x), min(r.y, 1.2 - r.y));
      if frame < 0.06 || abs(r.x - 0.9) < 0.03 { c = vec3(0.95, 0.95, 0.93); rough = 0.4; }
      else { glass = true; wuv = r / vec2(1.8, 1.2); wseed = hash2(vec2(k, floor(m.y / 2.2)) + N0.xz * 7.0); }
    }
  } else if mat == 6u { // greenhouse glazing in aluminium glazing bars
    let bx = lined(m.x, 0.6); let by = lined(m.y, 1.5);
    if min(bx, by) < 0.02 || m.y < 0.5 { c = select(vec3(0.75, 0.76, 0.78), vec3(0.62, 0.6, 0.56), m.y < 0.5); rough = 0.35; painted = true; }
    else { glass = true; wuv = vec2(fract(m.x / 0.6), fract(m.y / 1.5)); wseed = -1.0; }
  } else if mat == 7u { // softwood: vertical close-board on the fence, horizontal shiplap on the (taller) shed
    let across = select(m.x, m.y, s.size.y > 2.2);
    let along = select(m.y, m.x, s.size.y > 2.2);
    let board = floor(across / 0.15);
    c = vec3(0.45, 0.33, 0.2) * (0.75 + 0.35 * hash2(vec2(board, 1.0))) * (0.85 + 0.25 * vnoise(vec2(across * 6.0, along * 50.0)));
    c *= 1.0 - 0.5 * line(across, 0.15, 0.006);
    rough = 0.85;
  } else if mat == 8u { // softwood decking boards with grooves and gaps
    let board = floor(m.y / 0.145);
    c = vec3(0.55, 0.4, 0.26) * (0.75 + 0.35 * hash2(vec2(board, 3.0))) * (0.85 + 0.25 * vnoise(vec2(m.x * 2.0 + board * 7.0, m.y * 120.0)));
    c *= 1.0 - 0.75 * line(m.y, 0.145, 0.004);
    rough = 0.8;
  } else if mat == 10u { // round teak table top; the quad is clipped to the disc
    let r = length(m - s.size.xy * 0.5);
    if r > s.size.x * 0.5 { discard; }
    c = vec3(0.5, 0.33, 0.18) * (0.8 + 0.3 * vnoise(vec2(m.x * 3.0, m.y * 90.0))) * (1.0 - 0.6 * line(m.x, 0.09, 0.003));
    rough = 0.6;
  } else {
    painted = true;
    c = vec3(0.85, 0.83, 0.72) * (0.94 + 0.08 * fbm(m * 6.0));
    let r = m - vec2(3.2, 0.8);
    if r.x > 0.0 && r.x < 0.12 && r.y > 0.0 && r.y < 1.1 && line(r.y, 0.1, 0.004) > 0.5 { c = vec3(0.25); }
    let marks = array<vec3<f32>, 5>(vec3(0.22, 0.0, 0.8), vec3(0.35, 0.0, 0.8), vec3(0.48, 0.8, 0.1), vec3(0.62, 0.0, 0.8), vec3(0.82, 0.0, 0.8));
    for (var k = 0; k < 5; k++) { if r.x > 0.14 && r.x < 0.9 && abs(r.y - marks[k].x) < 0.006 { c = vec3(marks[k].y * 0.6, 0.15, marks[k].z * 0.5); } }
  }
  // bump from the procedural height, softened by grime build-up
  let e = 0.004;
  let h0 = surf_height(m, mat);
  let fade = sat(1.0 - distance(in.w, u.cam.xyz) / 14.0);
  let gr = vec2(surf_height(m + vec2(e, 0.0), mat) - h0, surf_height(m + vec2(0.0, e), mat) - h0) / e * 0.0025 * (1.0 - g.g * 0.6) * fade;
  var n = tbn_bump(N0, T, B, gr);
  // grime layers: dirt dulls, algae darkens and softens, stains, efflorescence
  c = mix(c, vec3(0.34, 0.29, 0.21), g.r * 0.75);
  c = mix(c, vec3(0.08, 0.13, 0.04), g.g * 0.85);
  c = mix(c, vec3(0.05, 0.045, 0.04), g.b * 0.85);
  c = mix(c, vec3(0.93, 0.93, 0.88), g.a * 0.6);
  rough = mix(rough, 0.95, max(g.r, g.g) * 0.7);
  c = mix(c, select(c * 0.7 + vec3(0.15), vec3(0.5, 0.5, 0.52), painted), sat(a.r * 1.5));
  let now = u.grass.z;
  c = chem_film(c, a.a, now - a.b, m, &rough);
  // water: a film shines and darkens; water soaked into porous material darkens it matte and fades in blotches
  // as it dries (sun and thin spots first); carried dirt tints the film brown
  let wd = textureSampleLevel(water, samp, in.uv, 0.0);
  let film = wd.r * wd.r; // mm
  let darken = array<f32, 11>(0.5, 0.42, 0.0, 0.35, 0.3, 0.3, 0.0, 0.38, 0.42, 0.0, 0.35);
  let soaked = sqrt(wd.b) * (0.85 + 0.3 * vnoise(m * 9.0)); // even lightly damp concrete reads clearly darker
  c *= 1.0 - darken[min(mat, 10u)] * sat(soaked);
  c = mix(c, vec3(0.3, 0.24, 0.16), sat(wd.g) * sat(film * 4.0) * 0.6);
  let spray_wet = smoothstep(0.004, 0.06, film);
  if u.fx.z > 0.5 { // missed-spot overlay (inspect while holding the washer): grime as a heat map
    let gsum = sat(g.r + g.g + g.b + g.a * 0.5);
    let lo = select(vec3(0.1, 0.8, 0.2), vec3(0.15, 0.45, 0.95), u.fx.z > 1.5); // colour-blind-safe: blue → orange
    let hi = select(vec3(1.0, 0.1, 0.05), vec3(1.0, 0.6, 0.05), u.fx.z > 1.5);
    c = mix(c, mix(lo, hi, smoothstep(0.05, 0.4, gsum)), 0.65);
  }
  let floor_ = N0.y > 0.5;
  let wet = max(select(0.0, u.fog.w, floor_ || N0.y > -0.5) * (1.0 - 0.6 * f32(darken[min(mat, 10u)] > 0.0) * (1.0 - wd.b)), spray_wet);
  if floor_ {
    let fr = frost_at(sv(in.w.xz).r, false);
    if fr > 0.01 && wet < 0.5 { c = frosty(c, fr, in.w); rough = mix(rough, 0.5, fr); }
    c = mix(c, vec3(0.8, 0.83, 0.88), sat(snow_cm(in.w.xz) / 2.0));
  }
  var m2 = Mat(srgb(select(snowy(c, max(N0.y, 0.0)), c, floor_)), rough, vec3(0.04), 1.0);
  if floor_ { m2.ao = sv(in.w.xz).g; } else { m2.ao = mix(0.55, 1.0, sat(in.w.y / 1.5)); }
  if wet > 0.01 {
    let thr = 0.75 - u.frame.y * 0.35;
    let puddle = select(0.0, max(smoothstep(thr, thr + 0.07, fbm(in.w.xz * 0.35)) * smoothstep(0.02, 0.2, u.frame.y), smoothstep(0.35, 1.2, film)), floor_);
    m2.alb *= 1.0 - 0.45 * wet;
    m2.rough = mix(m2.rough, 0.06, max(puddle, wet * 0.75));
    n = normalize(mix(n, N0, max(puddle, wet * 0.5)));
    if floor_ { n = ripple_n(in.w, n); }
  }
  let vis = shadow(in.w, N0, in.pos.xy);
  var col: vec3<f32>; var w: f32; var ind = vec3(0.0);
  if glass {
    let v = normalize(u.cam.xyz - in.w);
    let f = fresnel(dot(N0, v), 0.04);
    var behind: vec3<f32>;
    if wseed < 0.0 { // greenhouse: staging and plants behind glass dulled by its own grime layer
      let q = in.w.xz * 1.7 + in.w.y;
      let plant = smoothstep(0.45, 0.7, fbm(q * 1.3)) * sat(1.6 - in.w.y);
      behind = mix(srgb(vec3(0.42, 0.4, 0.36)), srgb(vec3(0.16, 0.32, 0.08) * (0.6 + 0.6 * vnoise(q * 6.0))), plant) * (sh_irr(N0) * 1.4 + u.light_rad.rgb * 0.06 * vis);
      let dirt = sat(g.r * 0.8 + g.g * 0.9 + g.a * 0.5);
      behind = mix(behind, srgb(mix(vec3(0.6, 0.62, 0.6), vec3(0.3, 0.33, 0.2), g.g)) * sh_irr(N0) * PI * 0.5, 0.15 + dirt * 0.75);
    } else { behind = window_glass(wuv, vec2(1.8, 1.2), N0, T, in.w, wseed); }
    col = behind * (1.0 - f) + u.light_rad.rgb * d_ggx(sat(dot(N0, normalize(u.light.xyz + v))), 0.02) * 0.04 * vis;
    w = f; m2.rough = 0.02; n = N0;
  } else {
    let r = shade(m2, n, in.w, vis);
    col = r.c; w = r.w; ind = r.ind;
  }
  return fout(fogged(col, in.w), n, w, m2.rough, ind);
}

// ---------- meshes: buildings, cars, trunks, distant trees, tools ----------
struct MIn { @location(0) p: vec3<f32>, @location(1) n: vec3<f32>, @location(2) c: vec4<f32> };
struct MOut { @builtin(position) pos: vec4<f32>, @location(0) w: vec3<f32>, @location(1) n: vec3<f32>, @location(2) c: vec4<f32> };
/// Wind displacement shared by trunks, branches and leaves so they move as one tree:
/// a slow gust front travelling downwind plus a faster sway, growing with height.
fn tree_wind(p: vec3<f32>) -> vec3<f32> {
  let w = u.env.z / 40.0;
  let t = u.cam.w;
  let k = smoothstep(1.2, 11.0, p.y);
  let front = dot(p.xz, wind_dir()) * 0.04 - t * (0.35 + w * 0.4);
  let gust = 0.55 + 0.45 * sin(front * 6.2832) * vnoise(vec2(front, 3.1));
  let sway = sin(t * 1.1 + p.x * 0.07 + p.z * 0.05) * 0.35;
  let d = (gust * (0.25 + w) + sway * (0.15 + w * 0.5)) * k * k * 0.45;
  return p + vec3(wind_dir().x * d, -abs(d) * 0.08, wind_dir().y * d);
}
fn sway_mesh(p: vec3<f32>, mat: f32) -> vec3<f32> {
  if abs(mat - 4.0) < 0.5 || abs(mat - 8.0) < 0.5 { return tree_wind(p); }
  return p;
}
@vertex fn vs_mesh(v: MIn) -> MOut {
  let p = sway_mesh(v.p, v.c.a - 1.0);
  return MOut(u.vp * vec4(p, 1.0), p, v.n, v.c);
}
fn face_uv(wp: vec3<f32>, n: vec3<f32>) -> vec2<f32> {
  if abs(n.y) > 0.6 { return wp.xz; }
  if abs(n.x) > abs(n.z) { return vec2(wp.z, wp.y); }
  return vec2(wp.x, wp.y);
}
@fragment fn fs_mesh(in: MOut) -> FOut { return shade_mesh(in); }
fn shade_mesh(in: MOut) -> FOut {
  var n = normalize(in.n);
  let mat = in.c.a - 1.0;
  let wp = in.w;
  let uv = face_uv(wp, n);
  let tang = select(select(vec3(1.0, 0.0, 0.0), vec3(0.0, 0.0, 1.0), abs(n.x) > abs(n.z)), vec3(1.0, 0.0, 0.0), abs(n.y) > 0.6);
  let bit = normalize(cross(n, tang));
  var c = in.c.rgb;
  var rough = 0.85; var f0 = vec3(0.04); var ao = mix(0.6, 1.0, sat(wp.y / 1.2));
  var glass = false; var wuv = vec2(0.0); var wseed = 0.0; var wsize = vec2(1.8, 1.2);
  if abs(mat - 1.0) < 0.5 { // clay roof tiles with moss
    let slope = wp.y / 0.18;
    let row = floor(slope);
    let col_i = floor(uv.x / 0.3 + row * 0.5);
    let fy = fract(slope);
    c *= (0.78 + 0.4 * hash2(vec2(col_i, row))) * (1.0 - 0.35 * smoothstep(0.85, 1.0, fy));
    let moss = smoothstep(0.55, 0.75, fbm(uv * 0.8 + wp.y)) * sat(n.y * 2.0);
    c = mix(c, vec3(0.22, 0.3, 0.1), moss * 0.7);
    n = normalize(n + bit * (smoothstep(0.8, 1.0, fy) - 0.3) * 0.25);
    rough = 0.7;
  } else if abs(mat - 2.0) < 0.5 { // weathered timber
    c *= (0.8 + 0.35 * vnoise(vec2(uv.x * 0.6, uv.y * 40.0))) * (1.0 - 0.45 * line(uv.y, 0.15, 0.006));
    rough = 0.8;
  } else if abs(mat - 3.0) < 0.5 { // glass: greenhouse, lights
    rough = 0.03; glass = true;
    let fr = frost_at(0.0, false) * sat(n.y + 0.6); // panes rime over on cold clear nights
    if fr > 0.3 { glass = false; c = frosty(vec3(0.3), fr, wp); rough = 0.6; }
  } else if abs(mat - 4.0) < 0.5 { // distant tree crowns: leafy, ragged outline (dithered for TAA)
    let rim = 1.0 - abs(dot(normalize(in.n), normalize(u.cam.xyz - wp)));
    let holes = fbm(wp.xy * 1.3 + wp.zy * 0.9) + (1.0 - u.season.y) * 0.6;
    c = mix(c, vec3(0.45, 0.28, 0.08), sat(u.season.x * 0.8));
    if rim > 0.45 && holes < (rim - 0.45) * 1.6 + 0.25 * tnoise(in.pos.xy) { discard; }
    let lf = fbm(uv * 2.5 + wp.y);
    c *= 0.55 + 0.9 * lf;
    n = normalize(n + (vec3(vnoise(wp.xy * 2.0), vnoise(wp.yz * 2.0), vnoise(wp.zx * 2.0)) - 0.5) * 1.4);
    ao = 0.6 + 0.4 * lf; rough = 0.8;
  } else if abs(mat - 5.0) < 0.5 { // gloss paint (bins), clearcoat handled by the reflection pass
    rough = 0.18;
  } else if abs(mat - 6.0) < 0.5 { rough = 0.92;
  } else if abs(mat - 7.0) < 0.5 { // hedge foliage: dense small leaves (two projections of leaf-sized noise)
    let q = wp * 11.0;
    let lf = vnoise(q.xy + q.z * 0.7) * 0.5 + vnoise(q.zy * 1.6 + 3.0) * 0.3 + vnoise(q.xz * 2.3 + 7.0) * 0.2;
    c *= 0.55 + 0.8 * lf;
    c = mix(c, c * vec3(1.25, 1.2, 0.7), smoothstep(0.62, 0.8, lf) * 0.5); // the odd sunlit, yellower leaf
    n = normalize(n + vec3(vnoise(q.xy * 1.3) - 0.5, vnoise(q.yz * 1.3) - 0.5, vnoise(q.zx * 1.3) - 0.5) * 1.2);
    rough = 0.7; ao = 0.4 + 0.55 * lf;
  } else if abs(mat - 8.0) < 0.5 { // bark: smooth grey-brown, soft streaks along the limb, fine grain, lichen
    // streak noise projected from the two horizontal axes by the normal (no wrap seam)
    let ax = abs(n.x); let az = abs(n.z); let wsum = max(ax + az, 1e-3);
    let streak = (vnoise(vec2(wp.z * 14.0, wp.y * 0.8)) * ax + vnoise(vec2(wp.x * 14.0 + 3.1, wp.y * 0.8)) * az) / wsum;
    let fine = vnoise(vec2((wp.x + wp.z) * 60.0, wp.y * 12.0));
    c = vec3(0.42, 0.38, 0.33) * (0.8 + 0.24 * streak + 0.08 * fine);
    c = mix(c, vec3(0.4, 0.45, 0.3), smoothstep(0.72, 0.86, fbm(wp.xz * 4.0 + wp.y * 1.1)) * 0.35); // lichen
    ao = 0.82 + 0.18 * streak; rough = 0.9;
  } else if abs(mat - 18.0) < 0.5 { // tilled bed soil: crumbs and clods, a few stones, dark and damp-looking
    let q = wp.xz * 11.0;
    let clod = vnoise(q) * 0.55 + vnoise(q * 2.7 + 5.0) * 0.3 + vnoise(q * 7.3) * 0.15;
    let stone = smoothstep(0.9, 0.94, vnoise(wp.xz * 38.0));
    c *= 0.62 + 0.75 * clod;
    c = mix(c, vec3(0.36, 0.32, 0.28), stone * 0.45);
    let e = 0.03;
    let gx = vnoise((wp.xz + vec2(e, 0.0)) * 11.0) - vnoise(q);
    let gz = vnoise((wp.xz + vec2(0.0, e)) * 11.0) - vnoise(q);
    n = normalize(n - vec3(gx, 0.0, gz) * 0.8);
    ao = 0.55 + 0.45 * clod; rough = 0.95;
  } else if abs(mat - 13.0) < 0.5 { rough = 0.2; // lamp lenses, lit at night
  } else if abs(mat - 14.0) < 0.5 { rough = 0.7; // dog fur: albedo comes from the dog's texture (fs_dog)
  } else if abs(mat - 10.0) < 0.5 { rough = 0.45;
  } else if abs(mat - 11.0) < 0.5 { rough = 0.35; if luma(c) < 0.6 { f0 = c; c = c * 0.05; }
  } else if abs(mat - 12.0) < 0.5 { // brick
    let row = floor(uv.y / 0.075);
    c *= 0.75 + 0.45 * hash2(floor(vec2((uv.x + row * 0.115) / 0.23, row)));
    let mortar = max(line(uv.y, 0.075, 0.005), line(uv.x + row * 0.115, 0.23, 0.005));
    c = mix(c, vec3(0.6, 0.58, 0.54), mortar);
    rough = 0.9;
  } else { // render walls (mat 0) and the house (mat 9)
    let h = fbm(uv * 18.0);
    n = tbn_bump(n, tang, bit, vec2(fbm(uv * 18.0 + vec2(0.02, 0.0)) - h, fbm(uv * 18.0 + vec2(0.0, 0.02)) - h) * 0.8);
    c *= 0.93 + 0.1 * h;
    // rain streaks under sills
    let streak = smoothstep(0.6, 0.9, vnoise(vec2(uv.x * 3.0, uv.y * 0.3))) * sat(1.0 - fract(uv.y / 2.2) * 1.5);
    c *= 1.0 - streak * 0.12;
    rough = 0.9;
    if abs(mat - 9.0) < 0.5 && abs(n.y) < 0.6 && house_window(wp, normalize(in.n)) {
      let a = select(wp.x, wp.z, abs(in.n.x) > 0.5);
      let k = floor(a / 4.0);
      let wx = a - (k * 4.0 + 1.2);
      let wy = select(wp.y - 3.4, wp.y - 1.2, wp.y < 3.0);
      let frame = min(min(wx, 1.8 - wx), min(wy, 1.2 - wy));
      if frame < 0.06 || abs(wx - 0.9) < 0.03 { c = vec3(0.95, 0.95, 0.93); rough = 0.4; }
      else { glass = true; wuv = vec2(wx / 1.8, wy / 1.2); wseed = hash2(vec2(k, floor(wp.y / 2.2)) + in.n.xz * 7.0); n = normalize(in.n); }
    }
  }
  let vis = shadow(wp, normalize(in.n), in.pos.xy);
  var col: vec3<f32>; var w: f32; var ind = vec3(0.0);
  let v = normalize(u.cam.xyz - wp);
  if glass {
    let f = fresnel(dot(n, v), 0.04);
    var behind = srgb(c) * sh_irr(n) * 0.4;
    if wseed > 0.0 || abs(mat - 9.0) < 0.5 { behind = window_glass(wuv, wsize, n, cross(vec3(0.0, 1.0, 0.0), n), wp, wseed); }
    col = behind * (1.0 - f) + u.light_rad.rgb * d_ggx(sat(dot(n, normalize(u.light.xyz + v))), 0.01) * f * vis * 0.25;
    w = max(f, 0.06); rough = 0.02;
  } else {
    let r = shade(Mat(srgb(snowy(c, max(n.y, 0.0))), rough, f0, ao), n, wp, vis);
    col = r.c; w = r.w; ind = r.ind;
    if abs(mat - 5.0) < 0.5 { w = fresnel(dot(n, v), 0.05); } // clearcoat
  }
  return fout(fogged(col, wp), n, w, rough, ind);
}

// ---------- foliage: leaf cards with alpha-to-coverage ----------
struct LIn { @location(0) p: vec3<f32>, @location(1) n: vec3<f32>, @location(2) cn: vec3<f32>, @location(3) uv: vec2<f32>, @location(4) k: vec3<f32> };
struct LOut { @builtin(position) pos: vec4<f32>, @location(0) w: vec3<f32>, @location(1) n: vec3<f32>, @location(2) cn: vec3<f32>, @location(3) uv: vec2<f32>, @location(4) k: vec3<f32> };
fn leaf_wind(p: vec3<f32>, cn: vec3<f32>, k: vec3<f32>) -> vec3<f32> {
  let w = u.env.z / 40.0;
  let t = u.cam.w;
  let flutter = cn * sin(t * (7.0 + k.x * 5.0) + k.x * 40.0) * 0.025 * (0.3 + w) * k.y;
  return tree_wind(p) + flutter;
}
@vertex fn vs_leaf(v: LIn) -> LOut {
  let p = leaf_wind(v.p, v.cn, v.k);
  return LOut(u.vp * vec4(p, 1.0), p, v.n, v.cn, v.uv, v.k);
}
/// Procedural twig of leaves on a card: x = alpha, y = vein shade, z = per-leaf tint.
fn leaf_mask(uv: vec2<f32>, seed: f32, kind: f32) -> vec3<f32> {
  let p = vec2(uv.x - 0.5, 1.0 - uv.y);
  if kind > 3.5 { // flower: petals around a centre, on a short stem
    let q = (uv - vec2(0.5, 0.35)) * 2.0;
    let r = length(q); let a = atan2(q.y, q.x);
    let petal = 0.55 + 0.25 * cos(a * (5.0 + floor(seed * 3.0)));
    if r < petal { return vec3(sat((petal - r) / 0.08), select(1.0, 0.75, r < 0.15), seed); }
    if abs(uv.x - 0.5) < 0.02 && uv.y > 0.35 { return vec3(1.0, 0.5, -1.0); }
    return vec3(0.0);
  }
  if kind > 2.5 { // vegetable: one broad, ruffled leaf
    let q = (uv - vec2(0.5, 0.55)) * 2.0;
    let r = length(q * vec2(1.0, 0.8));
    let edge = 0.85 + 0.08 * sin(atan2(q.y, q.x) * 14.0);
    if r < edge { return vec3(sat((edge - r) / 0.06), 1.0 - 0.3 * smoothstep(0.04, 0.0, abs(q.x)), seed); }
    return vec3(0.0);
  }
  let count = select(select(5, 7, kind < 0.5), 7, kind > 1.5);
  var best = vec3(0.0);
  for (var i = 0; i < count; i++) {
    let t = (f32(i) + 0.5) / f32(count);
    let side = select(-1.0, 1.0, (i & 1) == 0);
    let hs = hash2(vec2(f32(i), seed * 13.0));
    let anchor = vec2(sin(t * 3.0 + seed * 6.0) * 0.08, t * 0.85);
    let ang = side * (0.6 + 0.5 * hs) + (seed - 0.5) * 0.6;
    let len = select(select(0.36, 0.34, kind < 0.5), 0.26, kind > 1.5) * (0.8 + 0.4 * hs) * (1.0 - t * 0.35);
    let dir = vec2(sin(ang), cos(ang));
    let q = p - anchor;
    let ly = dot(q, dir) / len;                 // 0 at stem, 1 at tip
    let lx = dot(q, vec2(dir.y, -dir.x)) / len; // across
    if ly <= 0.0 || ly >= 1.0 || abs(lx) > 0.43 { continue; } // outside this leaf's bounds: skip its shape
    var w = 0.36 * pow(max(sin(ly * PI), 0.0), 0.75);
    if kind < 0.5 { // oak: obovate (widest two-thirds out) with four or five pairs of deep rounded lobes
      w = 0.42 * pow(max(sin(PI * pow(sat(ly), 0.7)), 0.0), 0.6) * (0.62 + 0.38 * sqrt(abs(sin(ly * PI * 4.5 + hs))));
    }
    if ly > 0.0 && ly < 1.0 && abs(lx) < w {
      let edge = sat((w - abs(lx)) / 0.03);
      let vein = 1.0 - 0.35 * smoothstep(0.03, 0.0, abs(lx)) - 0.15 * smoothstep(0.02, 0.0, abs(fract(ly * 6.0 + abs(lx) * 4.0) - 0.5) * 0.1);
      best = max(best, vec3(edge, vein, hs));
    }
  }
  // twig
  let tw = abs(p.x - sin(p.y * 3.0 + seed * 6.0) * 0.08);
  if tw < 0.012 && p.y < 0.9 { best = vec3(1.0, 0.35, -1.0); }
  return best;
}
@fragment fn fs_leaf(in: LOut, @builtin(front_facing) ff: bool) -> FOut {
  let lm = leaf_mask(in.uv, in.k.x, in.k.z);
  if lm.x < 0.15 + 0.7 * tnoise(in.pos.xy) { discard; }
  // deciduous trees drop their leaves through autumn; flowers and vegetables die back in winter
  let deciduous = in.k.z < 1.5;
  if deciduous && hash2(vec2(in.k.x * 91.0, 3.0)) > u.season.y { discard; }
  if in.k.z > 2.5 && hash2(vec2(in.k.x * 57.0, 1.0)) > max(u.season.y, 0.25) { discard; }
  let v = normalize(u.cam.xyz - in.w);
  var cn = normalize(in.cn);
  if !ff { cn = -cn; }
  let n = normalize(mix(cn, normalize(in.n), 0.55));
  var base = vec3(0.22, 0.36, 0.08); // oak: the yellow-green of Models/Trees
  if in.k.z > 1.5 { base = vec3(0.1, 0.22, 0.05); }
  if in.k.z > 0.5 && in.k.z < 1.5 { base = vec3(0.2, 0.33, 0.09); }
  if in.k.z > 2.5 { base = vec3(0.3, 0.45, 0.12); }   // vegetables: pale broad leaves
  if in.k.z > 3.5 { base = select(vec3(0.18, 0.32, 0.08), mix(vec3(0.85, 0.15, 0.2), vec3(0.95, 0.75, 0.2), in.k.x), lm.y > 0.97); } // flowers
  var alb = srgb(base * (0.7 + 0.6 * lm.z) * lm.y);
  if lm.z < 0.0 { alb = srgb(vec3(0.25, 0.18, 0.1)); }
  alb = mix(alb, alb * vec3(1.4, 1.2, 0.5), sat(u.env.y)); // drought yellowing
  if deciduous {
    let pal = array<vec3<f32>, 4>(vec3(0.75, 0.45, 0.06), vec3(0.62, 0.18, 0.05), vec3(0.8, 0.65, 0.12), vec3(0.45, 0.28, 0.1));
    let ac = srgb(pal[u32(hash2(vec2(in.k.x * 31.0, 7.0)) * 3.99)] * lm.y);
    alb = mix(alb, ac, sat(u.season.x * (0.6 + 0.8 * hash2(vec2(in.k.x * 13.0, 2.0))) - 0.1));
    if in.k.z > 0.5 && hash2(vec2(in.k.x * 77.0, 5.0)) < u.season.z * 0.7 { alb = srgb(mix(vec3(0.96, 0.92, 0.94), vec3(0.95, 0.75, 0.82), hash2(vec2(in.k.x, 9.0)))); } // apple blossom
  }
  if in.k.z > 2.5 { alb = mix(alb, srgb(vec3(0.28, 0.2, 0.1)), sat(u.season.w)); } // scorched by runoff or frost
  let l = u.light.xyz;
  let vis = shadow_fast(in.w, n);
  let ao = mix(0.35, 1.0, sat(in.k.y));
  var c = brdf_direct(alb, vec3(0.04), 0.5, n, v, l) * u.light_rad.rgb * vis;
  // light transmitted through the leaf
  let trans = (pow(sat(dot(-v, l)), 4.0) * 0.8 + sat(dot(-cn, l)) * 0.35) * vis;
  c += alb * vec3(1.2, 1.35, 0.6) * u.light_rad.rgb * trans / PI;
  let ind = alb * sh_irr(n) * ao;
  c += ind;
  c = snowy(c, sat(n.y) * 0.5);
  if distance(in.w, u.cam.xyz) > 25.0 { c = fogged(c, in.w); } // nearer, the haze is under 1 %
  return FOut(vec4(c, 1.0), vec4(oct_enc(n), 0.0, 0.55), vec4(ind, 1.0));
}

// ---------- crops: leaf rosettes built in the vertex shader from the vertex index (no vertex buffer) ----------
// One instance per plant (props.rs `CropI`): a = position · b = leaves, leaf length m, width/length, lod ·
// c = outer/inner pitch (rad from upright), cup, ruffle · d = head closure, variant, stress, seed · e.x = curl.
// Leaf i sits at the golden angle; a leaf is a grid over (u across -1..1, v base..tip 0..1) swept along a
// constant-curvature midrib, cupped and ruffled toward its edge. Hearts stand up and, as a head closes, fold over.
struct CropIn { @location(0) a: vec4<f32>, @location(1) b: vec4<f32>, @location(2) c: vec4<f32>, @location(3) d: vec4<f32>, @location(4) e: vec4<f32> };
struct CropOut { @builtin(position) pos: vec4<f32>, @location(0) w: vec3<f32>, @location(1) n: vec3<f32>, @location(2) uvo: vec3<f32>, @location(3) @interpolate(flat) vsd: vec4<f32> };
struct CropV { p: vec3<f32>, n: vec3<f32>, uvo: vec3<f32>, leaf: f32, ok: bool };

fn crop_env(v: f32) -> f32 { return 0.45 + 0.6 * sin(PI * clamp(v * 0.9 + 0.05, 0.0, 1.0)); }
/// Blade half-width (of the full width): obovate, widest past the middle, on a short petiole.
fn crop_blade(v: f32) -> f32 {
  let s = pow(max((v - 0.12) / 0.88, 0.0), 0.75);
  return max(2.0 * sqrt(max(s * (1.0 - s), 0.0)), 0.1 * (1.0 - smoothstep(0.2, 0.35, v)));
}
/// Leaves cut per pixel (fs_crop_cut): carrot fronds, toothed herbs and strawberry, weeds. The rest are drawn
/// with their outline in the geometry and no discard, so hidden leaf layers are rejected before shading.
fn crop_is_cut(var_: f32) -> bool { let k = u32(var_ + 0.5); return k == 4u || k == 8u || k == 9u || k == 10u; }
/// Outline of a cut leaf over its envelope, the margin frilled by `frill` and toothed.
fn crop_outline(v: f32, u0: f32, frill: f32, seed: f32) -> f32 {
  var o = crop_blade(v);
  o *= 1.0 - 0.07 * frill * (1.0 + sin(v * 55.0 + seed * 9.0 + sign(u0) * 1.7)) - 0.05 * frill * sin(v * 130.0 + seed * 3.0);
  return o / crop_env(v);
}
/// What every point of leaf `i` shares (computed once a vertex, not once per surface sample).
struct CropLeaf { o: f32, len: f32, closing: f32, a0: f32, k: f32, rad: vec3<f32>, lat: vec3<f32>, strap: f32, cut: bool, base: f32, i: f32 };
fn crop_leafk(i: f32, ci: CropIn) -> CropLeaf {
  var l: CropLeaf;
  l.i = i;
  l.o = 1.0 - i / max(ci.b.x - 1.0, 1.0);            // 1 outermost (oldest) … 0 the heart
  let phi = i * 2.39996 + ci.d.w * 6.2832;
  l.len = ci.b.y * (0.45 + 0.55 * l.o);
  l.closing = ci.d.x * pow(1.0 - l.o, 1.3);
  l.a0 = mix(mix(ci.c.y, ci.c.x, l.o * l.o), -0.25, l.closing);
  let k = ci.e.x * (0.3 + 0.7 * l.o) - ci.d.x * 1.6 * pow(1.0 - l.o, 1.5);
  l.k = select(k, 1e-3, abs(k) < 1e-3);
  l.rad = vec3(cos(phi), 0.0, sin(phi));
  l.lat = vec3(-l.rad.z, 0.0, l.rad.x);
  l.strap = step(ci.b.z, 0.2);
  l.cut = crop_is_cut(ci.d.y);
  l.base = (0.012 + 0.03 * l.o) * ci.b.y / 0.2;
  return l;
}
fn crop_leaf(l: CropLeaf, u0: f32, v: f32, ci: CropIn) -> vec3<f32> {
  let a = l.a0 + l.k * v;
  let ca = cos(a); let sa = sin(a);
  let r = l.len * (cos(l.a0) - ca) / l.k;
  let y = l.len * (sa - sin(l.a0)) / l.k;
  // the blade outline itself, or for cut leaves a loose envelope (fs_crop_cut cuts inside it); straps keep their width
  let wv = ci.b.z * l.len * 0.5 * mix(select(crop_blade(v), crop_env(v), l.cut), 1.0 - pow(sat(v), 6.0), l.strap);
  let up = vec3(0.0, sa, 0.0) - l.rad * ca;          // upper face of the midrib
  let cup = ci.c.z * u0 * u0 * wv * (1.0 + 2.0 * l.closing);
  let ruf = ci.c.w * wv * u0 * u0 * v * sin(u0 * 9.0 + v * 13.0 + l.i * 3.7) * (0.6 + 0.4 * sin(v * 23.0 + l.i));
  let sway = sin(u.cam.w * 2.1 + ci.d.w * 40.0 + l.i) * (0.004 + 0.012 * u.env.z / 40.0) * v * v * l.len / 0.15;
  return l.rad * (l.base + r) + vec3(0.0, y, 0.0) + l.lat * (u0 * wv + sway) + up * (cup + ruf);
}
/// A flower head instance (b.x = 0): petals 0..P-1 fanned around the top of a stem, then the stem (index P).
/// a.w = packed petal colour · b.y petal length · b.z petal width/length · c.x pitch · c.z cup · d.x bud (petals
/// held up) · e.x curl · e.y P · e.z stem height. Reuses the leaf surface (`crop_leaf`).
fn crop_flower(i: f32, u0: f32, v: f32, ci: CropIn) -> vec3<f32> {
  let h = ci.e.z;
  let sway = vec2(sin(u.cam.w * 1.7 + ci.d.w * 30.0), cos(u.cam.w * 1.3 + ci.d.w * 21.0)) * 0.02 * (0.3 + u.env.z / 40.0) * h;
  let lean = vec2(sin(ci.d.w * 40.0), cos(ci.d.w * 40.0)) * 0.08 * h;
  if i >= ci.e.y { // the stem
    let t = v * v;
    let w = 0.0035 + 0.002 * (1.0 - v);
    return vec3(u0 * w + (lean.x + sway.x) * t, v * h, (lean.y + sway.y) * t);
  }
  var l: CropLeaf;
  l.i = i; l.o = 1.0;
  l.len = ci.b.y * (0.9 + 0.2 * hash2(vec2(i, ci.d.w * 91.0)));
  let phi = i / ci.e.y * 2.0 * PI + ci.d.w * 6.2832;
  l.rad = vec3(cos(phi), 0.0, sin(phi));
  l.lat = vec3(-l.rad.z, 0.0, l.rad.x);
  l.closing = ci.d.x;
  l.a0 = mix(ci.c.x, 0.12, ci.d.x); // a bud holds its petals up
  l.k = select(ci.e.x, 1e-3, abs(ci.e.x) < 1e-3);
  l.strap = step(ci.b.z, 0.2); l.cut = false; l.base = 0.0;
  return vec3(lean.x + sway.x, h, lean.y + sway.y) + crop_leaf(l, u0, v, ci);
}
fn crop_vert(vid: u32, ci: CropIn, far: bool) -> CropV {
  var o: CropV;
  let g = select(vec2(5u, 9u), vec2(3u, 4u), far); // render.rs CROP_GRIDS; indexed, one invocation a grid point
  let per = (g.x + 1u) * (g.y + 1u);
  let leaf = vid / per;
  let flower = ci.b.x < 0.5;
  o.ok = f32(leaf) < select(ci.b.x, ci.e.y + 1.0, flower);
  if !o.ok { return o; }
  let q = vid % per;
  let u0 = f32(q % (g.x + 1u)) / f32(g.x) * 2.0 - 1.0;
  let v0 = f32(q / (g.x + 1u)) / f32(g.y);
  if flower {
    let fi = f32(leaf);
    let fp = crop_flower(fi, u0, v0, ci);
    let fu = crop_flower(fi, u0 + 0.02, v0, ci) - fp;
    let fv = crop_flower(fi, u0, v0 + 0.02, ci) - fp;
    o.p = ci.a.xyz + fp;
    o.n = normalize(cross(fu, fv) + vec3(0.0, 1e-6, 0.0));
    o.uvo = vec3(u0, v0, select(2.0, 3.0, fi >= ci.e.y)); // 2 petal, 3 stem (leaves use 0..1)
    o.leaf = hash2(vec2(fi, ci.d.w * 97.0));
    return o;
  }
  let i = ci.b.x - 1.0 - f32(leaf); // the heart first: it is in front from above, so the depth test culls what it hides
  let lk = crop_leafk(i, ci);
  let p = crop_leaf(lk, u0, v0, ci);
  let pu = crop_leaf(lk, u0 + 0.02, v0, ci) - p;
  let pv = crop_leaf(lk, u0, v0 + 0.02, ci) - p;
  o.p = ci.a.xyz + p;
  o.n = normalize(cross(pu, pv) + vec3(0.0, 1e-6, 0.0));
  o.uvo = vec3(u0, v0, 1.0 - i / max(ci.b.x - 1.0, 1.0));
  o.leaf = hash2(vec2(i, ci.d.w * 97.0));
  return o;
}
@vertex fn vs_crop(@builtin(vertex_index) vid: u32, ci: CropIn) -> CropOut {
  let c = crop_vert(vid, ci, ci.b.w > 0.5);
  if !c.ok { return CropOut(vec4(0.0, 0.0, -2.0, 1.0), vec3(0.0), vec3(0.0, 1.0, 0.0), vec3(0.0), vec4(0.0)); }
  return CropOut(u.vp * vec4(c.p, 1.0), c.p, c.n, c.uvo, vec4(ci.d.y, ci.d.z, c.leaf, select(ci.c.w, ci.a.w, ci.b.x < 0.5)));
}
/// Cut-outs inside the leaf envelope: the blade outline (straps excepted), carrot fronds divided into pinnae,
/// toothed margins on strawberry, mint and basil (strawberry split into three leaflets), dandelion-like weeds.
fn crop_cut(var_: u32, uv: vec2<f32>, frill: f32, seed: f32) -> bool {
  let au = abs(uv.x);
  if var_ == 6u { return false; }
  if var_ == 4u { return au > 0.08 && au > (0.2 + 0.8 * sin(PI * fract(uv.y * 7.0))) * (1.0 - uv.y * 0.5) * 0.8; }
  var o = crop_outline(uv.y, uv.x, frill, seed);
  if var_ == 8u || var_ == 9u { o *= 1.0 - 0.1 * abs(sin(uv.y * 34.0)); }
  if var_ == 10u { o *= 0.45 + 0.55 * smoothstep(0.15, 0.85, fract(uv.y * 5.0 + 0.2)); } // runcinate lobes
  if au > o { return true; }
  return var_ == 9u && uv.y > 0.42 && abs(au - 0.36 * o) < 0.05 * (uv.y - 0.42) * 3.0;
}
@fragment fn fs_crop(in: CropOut, @builtin(front_facing) ff: bool) -> FOut { return crop_shade(in, ff); }
@fragment fn fs_crop_cut(in: CropOut, @builtin(front_facing) ff: bool) -> FOut {
  if crop_cut(u32(in.vsd.x + 0.5), in.uvo.xy, in.vsd.w, in.vsd.z) { discard; }
  return crop_shade(in, ff);
}
/// Petals and stems of flower heads: the species' colour, darker and warmer where the petals meet (a disc or a
/// throat; not on spikes), faint veins, light through thin petals.
fn crop_flower_shade(in: CropOut, ff: bool) -> FOut {
  let uv = in.uvo.xy;
  let k = u32(in.vsd.w + 0.5);
  let petal = vec3(f32((k >> 16u) & 255u), f32((k >> 8u) & 255u), f32(k & 255u)) / 255.0;
  var c = vec3(0.22, 0.38, 0.12); // stem
  if in.uvo.z < 2.5 {
    c = petal * (0.86 + 0.2 * vnoise(uv * vec2(4.0, 12.0) + in.vsd.z * 9.0)) * (0.92 + 0.08 * cos(uv.x * 18.0));
    if u32(in.vsd.x + 0.5) == 11u { c = mix(mix(vec3(0.35, 0.22, 0.06), petal * 0.5, 0.3), c, smoothstep(0.06, 0.24, uv.y)); }
  }
  c = mix(c, vec3(0.42, 0.3, 0.14), sat(in.vsd.y * 1.5) * 0.7); // wilting
  var alb = mix(srgb(c), srgb(vec3(0.28, 0.2, 0.1)), sat(u.season.w));
  var n = normalize(in.n);
  if !ff { n = -n; }
  let v = normalize(u.cam.xyz - in.w);
  let l = u.light.xyz;
  let vis = shadow_fast(in.w, n);
  var col = brdf_direct(alb, vec3(0.04), 0.5, n, v, l) * u.light_rad.rgb * vis;
  col += alb * u.light_rad.rgb * (pow(sat(dot(-v, l)), 4.0) * 0.7 + sat(dot(-n, l)) * 0.4) * vis * 0.9 / PI;
  let ind = alb * sh_irr(n) * mix(0.6, 1.0, uv.y);
  col = snowy(col + ind, sat(n.y) * 0.5);
  if distance(in.w, u.cam.xyz) > 25.0 { col = fogged(col, in.w); }
  return FOut(vec4(col, 1.0), vec4(oct_enc(n), 0.0, 0.5), vec4(ind, 1.0));
}
fn crop_shade(in: CropOut, ff: bool) -> FOut {
  if in.uvo.z > 1.5 { return crop_flower_shade(in, ff); }
  let uv = in.uvo.xy; let o = in.uvo.z; let au = abs(uv.x);
  let var_ = u32(in.vsd.x + 0.5);
  let stress = in.vsd.y; let hs = in.vsd.z;
  // palette (sRGB): outer leaf, heart, veins
  var outer = vec3(0.33, 0.52, 0.16); var heart = vec3(0.72, 0.84, 0.36); var vein = vec3(0.78, 0.86, 0.55);
  var rough = 0.55; var f0 = 0.04;
  switch var_ {
    case 1u: { outer = vec3(0.25, 0.37, 0.31); heart = vec3(0.6, 0.72, 0.38); vein = vec3(0.66, 0.74, 0.58); rough = 0.58; } // cabbage: waxy bloom
    case 2u: { outer = vec3(0.15, 0.28, 0.21); heart = vec3(0.3, 0.45, 0.26); vein = vec3(0.45, 0.58, 0.42); rough = 0.42; }       // kale
    case 3u: { outer = vec3(0.11, 0.28, 0.07); heart = vec3(0.24, 0.44, 0.12); vein = vec3(0.35, 0.52, 0.2); rough = 0.32; }        // spinach: glossy
    case 4u: { outer = vec3(0.19, 0.4, 0.1); heart = vec3(0.3, 0.52, 0.16); vein = vec3(0.3, 0.5, 0.16); }                          // carrot fronds
    case 5u: { outer = vec3(0.17, 0.3, 0.11); heart = vec3(0.28, 0.42, 0.14); vein = vec3(0.6, 0.06, 0.13); rough = 0.45; }         // beetroot: red veins
    case 6u: { outer = vec3(0.33, 0.49, 0.35); heart = vec3(0.42, 0.58, 0.36); vein = vec3(0.4, 0.55, 0.38); rough = 0.35; f0 = 0.05; } // allium
    case 7u: { outer = vec3(0.19, 0.36, 0.12); heart = vec3(0.28, 0.46, 0.16); vein = vec3(0.35, 0.5, 0.22); }                      // potato
    case 8u: { outer = vec3(0.22, 0.45, 0.13); heart = vec3(0.35, 0.58, 0.18); vein = vec3(0.4, 0.6, 0.25); rough = 0.5; }          // herbs
    case 9u: { outer = vec3(0.15, 0.32, 0.08); heart = vec3(0.26, 0.45, 0.13); vein = vec3(0.32, 0.48, 0.2); rough = 0.5; }         // strawberry
    case 10u: { outer = vec3(0.17, 0.33, 0.08); heart = vec3(0.24, 0.42, 0.1); vein = vec3(0.3, 0.45, 0.15); rough = 0.6; }         // weeds
    case 12u: { outer = vec3(0.38, 0.45, 0.36); heart = vec3(0.45, 0.52, 0.42); vein = vec3(0.45, 0.52, 0.42); rough = 0.6; }       // lavender: grey-green
    case 13u: { outer = vec3(0.2, 0.34, 0.3); heart = vec3(0.3, 0.45, 0.34); vein = vec3(0.5, 0.6, 0.5); rough = 0.45; }           // hosta: blue-green
    case 14u: { outer = vec3(0.1, 0.22, 0.08); heart = vec3(0.18, 0.32, 0.1); vein = vec3(0.25, 0.38, 0.15); rough = 0.35; }       // rose: dark, glossy
    default: {}
  }
  var c = mix(outer, heart, pow(1.0 - o, 1.4));
  if var_ == 13u { c = mix(c, vec3(0.85, 0.86, 0.66), smoothstep(0.78, 0.92, au)); } // the hosta's cream margin
  // lettuce and cabbage outer leaves flush purple-grey toward the rim (as in the scan)
  if var_ <= 1u { c = mix(c, vec3(0.38, 0.26, 0.3), smoothstep(0.65, 1.0, au) * o * (0.35 + 0.4 * hs)); }
  // petiole: paler, or red on beetroot
  c = mix(c, select(vec3(0.7, 0.78, 0.55), vein, var_ == 5u), smoothstep(0.16, 0.0, uv.y) * select(0.0, 1.0, var_ <= 5u));
  // veins: midrib and curving secondaries; allium straps are plain
  let mid = smoothstep(0.07, 0.0, au) * step(uv.y, 0.96);
  let sec = smoothstep(0.045, 0.0, abs(fract(uv.y * 6.0 - au * 1.8 + hs) - 0.5) - 0.44) * smoothstep(0.1, 0.3, au) * (1.0 - au);
  c = mix(c, vein, (mid * 0.75 + sec * select(0.3, 0.08, var_ == 5u)) * select(0.0, 1.0, var_ != 4u && var_ != 6u));
  // blistered savoy cells on cabbage and kale, fine mottling on everything
  let blister = vnoise(uv * vec2(9.0, 14.0) + hs * 17.0);
  c *= 0.86 + 0.28 * blister;
  // drought, hunger and disease: yellowing, then browning from the margins in
  c = mix(c, vec3(0.62, 0.56, 0.22), sat(stress * 1.3) * 0.6);
  c = mix(c, vec3(0.32, 0.22, 0.11), sat(stress * 2.0 - 1.0) * smoothstep(0.55, 1.0, au + (1.0 - uv.y) * 0.25));
  var alb = srgb(c);
  alb = mix(alb, srgb(vec3(0.28, 0.2, 0.1)), sat(u.season.w)); // frost or runoff scorch
  var n = normalize(in.n);
  if !ff { n = -n; }
  if var_ == 1u || var_ == 2u { n = normalize(n + vec3(blister - 0.5, 0.0, fract(blister * 7.3) - 0.5) * 0.4); }
  let v = normalize(u.cam.xyz - in.w);
  let l = u.light.xyz;
  let vis = shadow_fast(in.w, n);
  let ao = mix(0.3, 1.0, sat(uv.y * 0.7 + o * 0.6));
  var col = brdf_direct(alb, vec3(f0), rough, n, v, l) * u.light_rad.rgb * vis;
  let thin = select(0.75, 0.25, var_ == 1u || var_ == 2u || var_ == 6u); // brassica and allium leaves are thick
  let trans = (pow(sat(dot(-v, l)), 4.0) * 0.7 + sat(dot(-n, l)) * 0.3) * vis * thin; // light through the leaf
  col += alb * vec3(1.15, 1.3, 0.55) * u.light_rad.rgb * trans / PI;
  let ind = alb * sh_irr(n) * ao;
  col += ind;
  col = snowy(col, sat(n.y) * 0.5);
  if distance(in.w, u.cam.xyz) > 25.0 { col = fogged(col, in.w); } // nearer, the haze is under 1 %: skip the sky lookup
  return FOut(vec4(col, 1.0), vec4(oct_enc(n), 0.0, rough), vec4(ind, 1.0));
}
struct CropSOut { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32>, @location(1) @interpolate(flat) k: vec3<f32> };
@vertex fn vs_shadow_crop(@builtin(vertex_index) vid: u32, ci: CropIn) -> CropSOut {
  let c = crop_vert(vid, ci, true);
  if !c.ok { return CropSOut(vec4(0.0, 0.0, -2.0, 1.0), vec2(0.0), vec3(0.0)); }
  return CropSOut(cascade.vp * vec4(c.p, 1.0), c.uvo.xy, vec3(ci.d.y, ci.c.w, c.leaf));
}
@fragment fn fs_shadow_crop(in: CropSOut) { if crop_is_cut(in.k.x) && crop_cut(u32(in.k.x + 0.5), in.uv, in.k.y, in.k.z) { discard; } }

// ---------- greenhouse glazing: see-through panes reflecting the sky (Fresnel), with a film of grime toward
// the bottom of each pane, duller after frost or runoff ----------
@fragment fn fs_glass(in: MOut) -> @location(0) vec4<f32> {
  let v = normalize(u.cam.xyz - in.w);
  var n = normalize(in.n);
  if dot(n, v) < 0.0 { n = -n; }
  let f = fresnel(max(dot(n, v), 0.0), 0.04);
  let r = reflect(-v, n);
  var refl = sky_rad(normalize(vec3(r.x, max(r.y, 0.02), r.z)));
  refl += min(u.light_rad.rgb * d_ggx(sat(dot(n, normalize(u.light.xyz + v))), 0.004) * 0.25, vec3(30000.0)) * shadow_fast(in.w, n); // f16-safe glint
  // grime collects low on each wall pane (panes run from the dwarf wall up); roofs stay cleaner
  let low = (1.0 - smoothstep(0.0, 0.6, in.w.y - 0.45)) * select(1.0, 0.3, abs(n.y) > 0.3);
  let dirt = 0.05 + 0.12 * low * smoothstep(0.3, 0.8, fbm(in.w.xz * 1.3 + in.w.y * 2.0)) + 0.12 * sat(u.season.w);
  let haze = srgb(vec3(0.62, 0.66, 0.6)) * (sh_irr(n) + u.light_rad.rgb * 0.05);
  return vec4(refl * f + haze * dirt, sat(f + dirt));
}

// ---------- sky ----------
@vertex fn vs_sky(@builtin(vertex_index) i: u32) -> FsOut {
  let p = vec2(f32((i << 1u) & 2u), f32(i & 2u)) * 2.0 - 1.0;
  return FsOut(vec4(p, 1.0, 1.0), p);
}
@fragment fn fs_sky(in: FsOut) -> FOut {
  let w = u.ivp * vec4(in.ndc, 1.0, 1.0);
  let rd = normalize(w.xyz / w.w - u.cam.xyz);
  var c = sky_rad(rd);
  let sd = dot(rd, normalize(u.sun.xyz));
  // sun disc with limb darkening
  if sd > 0.99998 && u.sun.y > -0.02 {
    let r = sqrt(max(0.0, 1.0 - (1.0 - sd) / (1.0 - 0.99998)));
    let tsun = atmo_transmittance(vec3(0.0, R_GROUND + 2.0, 0.0), normalize(u.sun.xyz));
    // capped under the f16 render target's 65504: past that it stores infinity, which tone-maps to black and
    // left a dark disc inside its bloom (an "eclipse"). 30000 still saturates to white after exposure.
    c += min(tsun * u.light_rad.w * 4000.0 * (0.4 + 0.6 * r), vec3(30000.0));
  }
  // stars and moon at night
  if u.misc.z > 0.0 && rd.y > 0.0 {
    let g = floor(rd * 300.0);
    let st = step(0.9985, hash3(g)) * hash3(g + 1.0);
    c += vec3(st) * 0.5 * u.misc.z * sat(rd.y * 5.0);
    if u.light.w < 0.5 {
      let md = dot(rd, u.light.xyz);
      if md > 0.99996 { c += vec3(0.6, 0.62, 0.66) * (0.7 + 0.3 * vnoise(rd.xy * 4000.0)) * 2.0; }
      c += vec3(0.02, 0.025, 0.04) * pow(sat(md), 200.0);
    }
  }
  c = clouds(u.cam.xyz, rd, c, in.pos.xy);
  return FOut(vec4(c, 1.0), vec4(oct_enc(vec3(0.0, 1.0, 0.0)), 0.0, 1.0), vec4(0.0));
}

// ---------- translucent: spray, mist, droplets, rain ----------
@fragment fn fs_blend(in: MOut) -> @location(0) vec4<f32> {
  let v = normalize(in.w - u.cam.xyz);
  let fwd = phase_hg(dot(v, u.light.xyz), 0.75) * 6.0;
  let vis = select(1.0, shadow(in.w, -v, in.pos.xy), u.light.y > 0.0);
  let c = in.c.rgb * (sh_irr(vec3(0.0, 1.0, 0.0)) * 1.3 + u.light_rad.rgb * (0.12 + fwd) * vis);
  return vec4(fogged(c, in.w), in.c.a);
}

// ---------- the dog: a baked scan, posed here from a few joint angles (props.rs `dog_pose`) ----------
struct DogU { m: mat4x4<f32>, piv: array<vec4<f32>, 10>, q: array<vec4<f32>, 2>, tint: vec4<f32>, misc: vec4<f32>, fur: vec4<f32> };
@group(1) @binding(30) var<uniform> dog: DogU;
@group(1) @binding(31) var dog_tex: texture_2d<f32>;
@group(1) @binding(32) var dog_nrm: texture_2d<f32>; // object-space normals baked from the full 700k-triangle scan
// 16 B vertex: u16 xyz (bbox-relative) + u16 rig (bone << 12 | weight), snorm8 normal, unorm16 uv
struct DIn { @location(0) q: vec4<u32>, @location(1) n: vec4<f32>, @location(2) uv: vec2<f32> };
struct DOut {
  @builtin(position) pos: vec4<f32>, @location(0) w: vec3<f32>, @location(1) n: vec3<f32>, @location(2) uv: vec2<f32>,
  @location(3) ly: f32, @location(4) rx: vec3<f32>, @location(5) ry: vec3<f32>, @location(6) h: f32,
};
fn rz(v: vec3<f32>, a: f32) -> vec3<f32> { let c = cos(a); let s = sin(a); return vec3(v.x * c - v.y * s, v.x * s + v.y * c, v.z); }
fn ry(v: vec3<f32>, a: f32) -> vec3<f32> { let c = cos(a); let s = sin(a); return vec3(v.x * c + v.z * s, v.y, v.z * c - v.x * s); }
struct Skin { p: vec3<f32>, n: vec3<f32>, rx: vec3<f32>, ry: vec3<f32> };
/// Rigid rotations about the joints, each scaled by the vertex weight so joints bend smoothly. The same rotation
/// is applied to the local x/y axes, so the fragment shader can turn the object-space normal map with the bone.
/// Bones: 0 body, 1-4 legs (swing about the side axis), 7-10 the same legs below the wrist/hock (that joint first,
/// then the whole leg), 5 tail (droop, then a wag that travels down the tail), 6 head (pitch, then turn).
fn dog_local(v: DIn) -> Skin {
  var o = Skin(dog.q[0].xyz + vec3<f32>(v.q.xyz) / 65535.0 * dog.q[1].xyz, v.n.xyz, vec3(1.0, 0.0, 0.0), vec3(0.0, 1.0, 0.0));
  let bone = v.q.w >> 12u;
  let w = f32(v.q.w & 4095u) / 4095.0;
  if bone >= 7u {
    let k = dog.piv[bone - 1u]; // wrist / hock (piv 6..9)
    let a = k.w * w;
    o = Skin(k.xyz + rz(o.p - k.xyz, a), rz(o.n, a), rz(o.rx, a), rz(o.ry, a));
  }
  if (bone >= 1u && bone <= 4u) || bone >= 7u {
    let h = dog.piv[(bone - 1u) % 6u];
    let a = h.w * select(w, 1.0, bone >= 7u);
    o = Skin(h.xyz + rz(o.p - h.xyz, a), rz(o.n, a), rz(o.rx, a), rz(o.ry, a));
  } else if bone == 5u {
    let t = dog.piv[4];
    let d = dog.misc.x * w;
    let a = t.w * w * sin(dog.misc.w - w * 2.2); // the tip lags the root: a wave, not a stiff stick
    o = Skin(t.xyz + ry(rz(o.p - t.xyz, d), a), ry(rz(o.n, d), a), ry(rz(o.rx, d), a), ry(rz(o.ry, d), a));
  } else if bone == 6u {
    let k = dog.piv[5];
    let a = k.w * w; let b = dog.misc.y * w;
    o = Skin(k.xyz + ry(rz(o.p - k.xyz, a), b), ry(rz(o.n, a), b), ry(rz(o.rx, a), b), ry(rz(o.ry, a), b));
  }
  o.p.y += dog.misc.z;
  return o;
}
fn dog_out(s: Skin, uv: vec2<f32>, h: f32) -> DOut {
  let n = normalize((dog.m * vec4(s.n, 0.0)).xyz);
  // fur shells: pushed out along the normal, combed down a little toward the tips
  let wp = (dog.m * vec4(s.p, 1.0)).xyz + (n * h - vec3(0.0, h * h * 0.5, 0.0)) * dog.fur.x;
  return DOut(u.vp * vec4(wp, 1.0), wp, n, uv, s.p.y, (dog.m * vec4(s.rx, 0.0)).xyz, (dog.m * vec4(s.ry, 0.0)).xyz, h);
}
@vertex fn vs_dog(v: DIn) -> DOut { return dog_out(dog_local(v), v.uv, 0.0); }
@vertex fn vs_dog_fur(v: DIn, @builtin(instance_index) i: u32) -> DOut { return dog_out(dog_local(v), v.uv, (f32(i) + 1.0) / dog.fur.y); }
fn dog_albedo(uv: vec2<f32>, ly: f32) -> vec3<f32> {
  var c = min(textureSample(dog_tex, samp, uv).rgb * dog.tint.rgb, vec3(1.0));
  return mix(c, vec3(0.2, 0.14, 0.08), dog.tint.w * 0.7 * smoothstep(0.4, 0.05, ly)); // mud climbs from the paws
}
fn dog_normal(in: DOut) -> vec3<f32> {
  let t = textureSample(dog_nrm, samp, in.uv).xyz * 2.0 - 1.0;
  let rx = normalize(in.rx); let ry = normalize(in.ry);
  return normalize(t.x * rx + t.y * ry + t.z * cross(rx, ry));
}
@fragment fn fs_dog(in: DOut) -> FOut {
  return shade_mesh(MOut(in.pos, in.w, dog_normal(in), vec4(dog_albedo(in.uv, in.ly), 15.0)));
}
/// One fur shell: strands are cells of a fine grid in atlas space; each strand thins toward its tip, so the outer
/// shells keep fewer, finer fragments. No fur on the eyes, nose, lips and tongue (dark or pink in the albedo).
@fragment fn fs_dog_fur(in: DOut) -> FOut {
  let alb = dog_albedo(in.uv, in.ly);
  let raw = textureSample(dog_tex, samp, in.uv).rgb;
  let furry = smoothstep(0.2, 0.34, luma(raw)) * (1.0 - smoothstep(-0.02, 0.06, raw.b - raw.g * 0.8));
  let g = in.uv * 2600.0; // strands well under a pixel at play distance: TAA resolves them into soft fuzz
  let r = hash2(floor(g));
  let f = fract(g) - 0.5 + (hash22(floor(g) + 3.1) - 0.5) * 0.3;
  if length(f) > 0.5 * (1.0 - in.h) * furry * (0.5 + r) || r < 0.12 { discard; }
  let c = alb * mix(0.85, 1.0, in.h); // roots barely darker: face-on the coat stays clean, the fuzz shows at the silhouette
  return shade_mesh(MOut(in.pos, in.w, dog_normal(in), vec4(c, 15.0)));
}
@vertex fn vs_shadow_dog(v: DIn) -> @builtin(position) vec4<f32> {
  return cascade.vp * dog.m * vec4(dog_local(v).p, 1.0);
}

// ---------- the house (tools/housebake: web/assets/house.bin + two tiling texture arrays) ----------
const HOUSE_MIN = vec3(18.0, -0.5, -1.0); // quantization box: tools/housebake QMIN/QEXT, render.rs HOUSE_MIN/EXT
const HOUSE_EXT = vec3(24.0, 13.0, 28.0);
@group(2) @binding(33) var house_alb: texture_2d_array<f32>; // sRGB colour per layer
@group(2) @binding(34) var house_nrm: texture_2d_array<f32>; // xy tangent normal (OpenGL), z roughness
@group(2) @binding(35) var house_samp: sampler;              // repeat, trilinear, anisotropic
struct HIn { @location(0) q: vec4<u32>, @location(1) n: vec4<f32>, @location(2) uv: vec2<f32> };
struct HOut { @builtin(position) pos: vec4<f32>, @location(0) w: vec3<f32>, @location(1) n: vec3<f32>, @location(2) uv: vec2<f32>, @location(3) @interpolate(flat) m: u32 };
fn house_pos(q: vec4<u32>) -> vec3<f32> { return HOUSE_MIN + vec3<f32>(q.xyz) / 65535.0 * HOUSE_EXT; }
@vertex fn vs_house(v: HIn) -> HOut {
  let p = house_pos(v.q);
  return HOut(u.vp * vec4(p, 1.0), p, v.n.xyz, v.uv, v.q.w);
}
@vertex fn vs_shadow_house(@location(0) q: vec4<u32>) -> @builtin(position) vec4<f32> { return cascade.vp * vec4(house_pos(q), 1.0); } // position-only fetch
/// Rooms behind the house's glass, on a world-space grid (3.8 m rooms, 3 m storeys from the 0.65 m floor):
/// the panes need no per-window data.
fn house_room(wp: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
  let v = normalize(wp - u.cam.xyz);
  let tang = normalize(cross(vec3(0.0, 1.0, 0.0), n));
  let a = dot(wp, tang);
  let rw = 3.8;
  let cell = floor(a / rw);
  let fl = floor((wp.y - 0.65) / 3.0);
  let seed = hash2(vec2(cell, fl) + n.xz * 7.0);
  let p0 = vec3(a - (cell + 0.5) * rw, clamp(wp.y - 0.65 - fl * 3.0, 0.05, 2.55), 0.0);
  return room(p0, vec3(dot(v, tang), v.y, dot(v, -n)), rw, 3.2 + seed * 2.0, seed).c * 0.85;
}
// house material ids (tools/housebake mat_id): 0 stone, 1 white trim, 2 light metal roofs, 3 shingles, 4 glass,
// 5 frosted glass, 6 board-and-batten, 7 wood, 8 dark metal, 9 lap siding, 10 concrete, 11 window frames
const HOUSE_LAYER = array<i32, 12>(0, -1, -1, 1, -1, -1, 5, 2, 3, 5, 4, -1);
const HOUSE_TINT = array<vec3<f32>, 12>(vec3(1.0), vec3(0.86, 0.86, 0.84), vec3(0.66, 0.68, 0.7), vec3(1.0), vec3(0.0), vec3(0.82, 0.84, 0.85), vec3(0.64, 0.66, 0.57), vec3(1.0), vec3(1.0), vec3(0.62, 0.65, 0.56), vec3(1.0), vec3(0.05, 0.05, 0.055));
const HOUSE_ROUGH = array<f32, 12>(-1.0, 0.62, 0.35, -1.0, 0.02, 0.3, -1.0, -1.0, -1.0, -1.0, -1.0, 0.62);
const HOUSE_POROUS = array<f32, 12>(0.42, 0.0, 0.0, 0.3, 0.0, 0.0, 0.1, 0.35, 0.0, 0.1, 0.5, 0.0); // darkening when soaked
@fragment fn fs_house(in: HOut) -> FOut {
  let m = min(in.m, 11u);
  // satin paint, varnish and frames stay above 0.6, so screen-space reflections run only on glass and metal roofs
  let li = HOUSE_LAYER[m];
  let wp = in.w;
  // texture fetches and derivatives up front (uniform control flow)
  let tuv = vec2(in.uv.x, 1.0 - in.uv.y); // OBJ v points up; image rows go down
  let ta = textureSample(house_alb, house_samp, tuv, max(li, 0));
  let tn = textureSample(house_nrm, house_samp, tuv, max(li, 0));
  let dp1 = dpdx(wp); let dp2 = dpdy(wp); let du1 = dpdx(in.uv); let du2 = dpdy(in.uv);
  // the washable wall this face lies on (S.size = 0 for the rest): grime, damage, chemicals and water
  let on_wall = s.size.x > 0.0;
  let q = wp - s.o.xyz;
  let wm = clamp(vec2(dot(q, s.uu.xyz) / max(s.size.x, 1e-3), dot(q, s.vv.xyz) / max(s.size.y, 1e-3)), vec2(0.0), max(s.size.xy - 0.001, vec2(0.0)));
  let suv = wm / max(s.size.xy, vec2(1e-3));
  var g = vec4(0.0); var a = vec4(0.0, -1e9, 0.0, 0.0); var wd = vec4(0.0);
  if on_wall { g = textureSampleLevel(grime, samp, suv, 0.0); a = aux_at(suv); wd = textureSampleLevel(water, samp, suv, 0.0); }

  let n0 = normalize(in.n);
  var n = n0;
  if li >= 0 { // normal map through the cotangent frame of the uv mapping
    let t2 = cross(dp2, n0); let t1 = cross(n0, dp1);
    let T = t2 * du1.x + t1 * du2.x;
    let B = t2 * du1.y + t1 * du2.y;
    let inv = inverseSqrt(max(max(dot(T, T), dot(B, B)), 1e-20));
    let xy = tn.xy * 2.0 - 1.0;
    n = normalize(T * inv * xy.x + B * inv * xy.y + n0 * sqrt(max(1.0 - dot(xy, xy), 0.0)));
  }
  var c = HOUSE_TINT[m];
  if li >= 0 { c = ta.rgb * HOUSE_TINT[m]; }
  var rough = select(HOUSE_ROUGH[m], tn.z, HOUSE_ROUGH[m] < 0.0);
  if m == 7u { rough = max(rough, 0.62); }
  var f0 = vec3(0.04);
  // the story's height chart under the grime on the garage side wall (wash.rs SURFS[4], story.rs Wash(4, ..))
  if on_wall && u32(s.n.w) == 4u && m != 4u {
    let r = wm - vec2(3.2, 0.8);
    if r.x > 0.0 && r.x < 0.12 && r.y > 0.0 && r.y < 1.1 && line(r.y, 0.1, 0.004) > 0.5 { c = vec3(0.25); }
    let marks = array<vec3<f32>, 5>(vec3(0.22, 0.0, 0.8), vec3(0.35, 0.0, 0.8), vec3(0.48, 0.8, 0.1), vec3(0.62, 0.0, 0.8), vec3(0.82, 0.0, 0.8));
    for (var k = 0; k < 5; k++) { if r.x > 0.14 && r.x < 0.9 && abs(r.y - marks[k].x) < 0.006 { c = vec3(marks[k].y * 0.6, 0.15, marks[k].z * 0.5); } }
  }
  let painted = m == 1u || m == 6u || m == 9u || m == 7u;
  // grime layers: dirt dulls, algae darkens and softens, stains, efflorescence; the jet strips paint to primer
  c = mix(c, vec3(0.34, 0.29, 0.21), g.r * 0.75);
  c = mix(c, vec3(0.08, 0.13, 0.04), g.g * 0.85);
  c = mix(c, vec3(0.05, 0.045, 0.04), g.b * 0.85);
  c = mix(c, vec3(0.93, 0.93, 0.88), g.a * 0.6);
  rough = mix(rough, 0.95, max(g.r, g.g) * 0.7);
  c = mix(c, select(c * 0.7 + vec3(0.15), vec3(0.5, 0.5, 0.52), painted), sat(a.r * 1.5));
  c = chem_film(c, a.a, u.grass.z - a.b, wm, &rough);
  let film = wd.r * wd.r; // mm
  c *= 1.0 - HOUSE_POROUS[m] * sat(sqrt(wd.b) * (0.85 + 0.3 * vnoise(wm * 9.0)));
  c = mix(c, vec3(0.3, 0.24, 0.16), sat(wd.g) * sat(film * 4.0) * 0.6);
  if on_wall && u.fx.z > 0.5 { // missed-spot overlay (inspect while holding the washer)
    let gsum = sat(g.r + g.g + g.b + g.a * 0.5);
    let lo = select(vec3(0.1, 0.8, 0.2), vec3(0.15, 0.45, 0.95), u.fx.z > 1.5);
    let hi = select(vec3(1.0, 0.1, 0.05), vec3(1.0, 0.6, 0.05), u.fx.z > 1.5);
    c = mix(c, mix(lo, hi, smoothstep(0.05, 0.4, gsum)), 0.65);
  }
  let vis = shadow(wp, n0, in.pos.xy);
  let v = normalize(u.cam.xyz - wp);
  if m == 4u { // glass: rooms behind it, dulled by the wall's grime
    let f = fresnel(dot(n0, v), 0.04);
    var behind = house_room(wp, n0);
    let dirt = sat(g.r * 0.8 + g.g * 0.9 + g.a * 0.5);
    behind = mix(behind, srgb(mix(vec3(0.6, 0.62, 0.6), vec3(0.3, 0.33, 0.2), g.g)) * sh_irr(n0) * PI * 0.5, dirt * 0.75);
    let wet = smoothstep(0.004, 0.06, film);
    let col = behind * (1.0 - f) + u.light_rad.rgb * d_ggx(sat(dot(n0, normalize(u.light.xyz + v))), 0.01) * f * vis * 0.25;
    return fout(fogged(col, wp), n0, max(f, 0.06 + wet * 0.2), 0.02, vec3(0.0));
  }
  if m == 2u { f0 = srgb(c); c *= 0.06; } // standing-seam metal
  // rain and spray water: darker and glossier; snow settles on what faces up
  let wet = max(u.fog.w * sat(n0.y * 1.5 + 0.25), smoothstep(0.004, 0.06, film));
  c *= 1.0 - 0.35 * wet * (0.4 + HOUSE_POROUS[m]);
  rough = mix(rough, 0.12, wet * 0.6);
  let ao = mix(0.6, 1.0, sat(wp.y / 1.2));
  let r = shade(Mat(srgb(snowy(c, max(n0.y, 0.0))), rough, f0, ao), n, wp, vis);
  var col = r.c;
  if m == 5u { col += vec3(1.0, 0.72, 0.42) * 2.2 * u.misc.w; } // frosted lantern glass glows at night
  return fout(fogged(col, wp), n, r.w, rough, r.ind);
}
/// Nozzle view: the house's washable walls report their surface and metres; the rest of it shadows the spray.
@fragment fn fs_nz_house(in: HOut) -> @location(0) vec4<f32> {
  let t = distance(in.w, u.cam.xyz);
  if s.size.x > 0.0 {
    let q = in.w - s.o.xyz;
    let m = clamp(vec2(dot(q, s.uu.xyz) / s.size.x, dot(q, s.vv.xyz) / s.size.y), vec2(0.0), s.size.xy - 0.001);
    return vec4(s.o.w + nz_cos(in.w, s.n.xyz), m, t);
  }
  return vec4(-1.0, 0.0, 0.0, t);
}

// ---------- the car (tools/carbake): Porsche 718 Cayman GT4, quantized mesh + texture arrays in group 2 ----------
const CAR_MIN = vec3(10.5, -0.05, 6.0); // quantization box: tools/carbake QMIN/QEXT
const CAR_EXT = vec3(5.2, 1.4, 2.6);
struct CIn { @location(0) q: vec4<u32>, @location(1) n: vec2<f32>, @location(2) uv: vec2<f32> };
fn car_pos(q: vec4<u32>) -> vec3<f32> { return CAR_MIN + vec3<f32>(q.xyz) / 65535.0 * CAR_EXT; }
/// m: material (low byte), bit 8 = exterior (seen with the glass opaque), bit 16 = far LOD (instance 1)
@vertex fn vs_car(v: CIn, @builtin(instance_index) inst: u32) -> HOut {
  let p = car_pos(v.q);
  return HOut(u.vp * vec4(p, 1.0), p, oct_dec(v.n), v.uv, v.q.w | (inst << 16u));
}
@vertex fn vs_shadow_car(@location(0) q: vec4<u32>) -> @builtin(position) vec4<f32> { return cascade.vp * vec4(car_pos(q), 1.0); }
/// The washable paint film on the car: grime, clearcoat damage, chemicals, water beads and dried spots,
/// all in the car atlas (wash.rs car_uv box mapping).
struct CarFilm { c: vec3<f32>, rough: f32, wet: f32, dirt: f32 };
fn car_film(c0: vec3<f32>, rough0: f32, wp: vec3<f32>, n: vec3<f32>, paint: bool) -> CarFilm {
  let cuv = car_uv(wp, n) / vec2(4.52, 2.0 * 1.3 + 1.85);
  let g = textureSampleLevel(car_grime, samp, cuv, 0.0);
  let ad = vec2<i32>(cuv * vec2<f32>(textureDimensions(car_aux)));
  let a = textureLoad(car_aux, clamp(ad, vec2(0), vec2<i32>(textureDimensions(car_aux)) - 1), 0);
  var c = c0; var rough = rough0;
  c = mix(c, vec3(0.42, 0.36, 0.27), g.r * 0.8);   // road film and dust
  c = mix(c, vec3(0.12, 0.15, 0.06), g.g * 0.6);   // green tree sap / algae
  c = mix(c, vec3(0.05, 0.04, 0.03), g.b * 0.7);   // bird lime, tar spots
  if paint { c = mix(c, c * 0.6 + vec3(0.25), sat(a.r * 2.0)); } // clearcoat stripped to primer by the jet
  rough = mix(rough, 0.8, max(g.r, sat(a.r * 2.0)));
  c = chem_film(c, a.a, u.grass.z - a.b, cuv * 40.0, &rough);
  // water beads on the wax: a film or morning dew breaks into droplets that sparkle
  let cw = textureSampleLevel(car_water, samp, cuv, 0.0);
  let cfilm = cw.r * cw.r;
  var wet = 0.0;
  if cfilm > 0.003 {
    let bead = step(0.55, vnoise(wp.xz * 140.0 + wp.y * 90.0));
    wet = smoothstep(0.003, 0.05, cfilm);
    c *= 1.0 - 0.15 * wet;
    rough = mix(rough, 0.03, wet * (0.4 + 0.6 * bead));
    c = mix(c, c * 0.7 + vec3(0.12), wet * bead * 0.35);
  }
  c = mix(c, vec3(0.75, 0.74, 0.7), g.a * 0.5); // dried water spots
  return CarFilm(c, rough, wet, sat(g.r * 0.8 + g.g * 0.9 + g.b * 0.5 + g.a * 0.4));
}
// car material ids (tools/carbake mat_id; colours, roughness and metalness from the .blend's Principled nodes):
// 0 paint (Guards Red), 1 seat badge, 2 glass, 3 tail-lamp lens, 4 indicator, 5 gloss black, 6 polished steel, 7 satin chrome,
// 8 mirror, 9 matte black plastic, 10 tyre, 11 brake disc, 12 caliper, 13 carbon, 14 leather, 15 plate, 16 screen,
// 17 honeycomb grille sheet (uv = metres in its plane)
// material tables at module scope: one constant array in the shader, not a per-invocation copy
const CAR_LAYER = array<i32, 18>(-1, -1, -1, -1, -1, -1, -1, -1, -1, -1, 0, 1, -1, 2, 3, 4, -1, -1);
const CAR_COL = array<vec3<f32>, 18>(vec3(0.6, 0.035, 0.03), vec3(0.6, 0.035, 0.03), vec3(0.0), vec3(0.0), vec3(1.0, 0.47, 0.12), vec3(0.01),
  vec3(0.74, 0.74, 0.75), vec3(0.84, 0.84, 0.84), vec3(0.9), vec3(0.13), vec3(1.0), vec3(1.0), vec3(0.9, 0.09, 0.18), vec3(1.0), vec3(1.0), vec3(1.0), vec3(0.2), vec3(0.6));
const CAR_ROUGH = array<f32, 18>(0.28, 0.5, 0.0, 0.0, 0.08, 0.06, 0.15, 0.4, 0.03, 0.7, -1.0, -1.0, 0.29, -1.0, -1.0, -1.0, 0.08, 0.35);
const CAR_METAL = array<f32, 18>(0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 0.0, 0.0, 0.7, 0.34, 0.0, 0.0, 0.0, 0.0, 1.0);
@fragment fn fs_car(in: HOut) -> FOut {
  let m = min(in.m & 255u, 17u);
  let exterior = (in.m & 256u) != 0u;
  let li = CAR_LAYER[m];
  let wp = in.w;
  let tuv = vec2(in.uv.x, 1.0 - in.uv.y);
  let ta = textureSample(house_alb, house_samp, tuv, max(li, 0));
  let tn = textureSample(house_nrm, house_samp, tuv, max(li, 0));
  let dp1 = dpdx(wp); let dp2 = dpdy(wp); let du1 = dpdx(in.uv); let du2 = dpdy(in.uv);
  let n0 = normalize(in.n);
  var n = n0;
  if li >= 0 {
    let t2 = cross(dp2, n0); let t1 = cross(n0, dp1);
    let T = t2 * du1.x + t1 * du2.x;
    let B = t2 * du1.y + t1 * du2.y;
    let inv = inverseSqrt(max(max(dot(T, T), dot(B, B)), 1e-20));
    let xy = tn.xy * 2.0 - 1.0;
    n = normalize(T * inv * xy.x + B * inv * xy.y + n0 * sqrt(max(1.0 - dot(xy, xy), 0.0)));
  }
  var c = CAR_COL[m];
  if li >= 0 { c = ta.rgb; }
  var rough = select(CAR_ROUGH[m], tn.z, CAR_ROUGH[m] < 0.0);
  var mt = CAR_METAL[m];
  var ao = 1.0;
  if m == 17u { // 5.5 mm hexagonal honeycomb, filtered to its average once cells shrink under ~2 px
    let q = in.uv / 0.0055;
    let r = vec2(1.0, 1.732);
    let a = (q - r * floor(q / r)) - r * 0.5;
    let b = (q - r * 0.5) - r * floor((q - r * 0.5) / r) - r * 0.5;
    let h = select(b, a, dot(a, a) < dot(b, b));
    let e = 0.5 - max(abs(h.x) * 0.866 + abs(h.y) * 0.5, abs(h.y)) ; // distance to the cell wall (cells 1 across)
    let fw = length(abs(du1) + abs(du2)) / 0.0055; // fwidth(q) from the derivatives taken above
    let strand = mix(1.0 - smoothstep(0.08, 0.08 + fw, e), 0.45, sat(fw * 1.5 - 0.5));
    c = mix(vec3(0.012), c, strand); mt = strand; rough = mix(0.9, 0.35, strand); ao = mix(0.25, 1.0, strand);
  }
  // grime, chemicals and water live in the car atlas; only what the washer can reach outside gets dirty
  var wet = u.fog.w * sat(n0.y * 1.5 + 0.25) * select(0.0, 1.0, exterior);
  if exterior && m != 14u {
    let f = car_film(c, rough, wp, n0, m <= 1u);
    c = f.c; rough = f.rough; wet = max(wet, f.wet);
  }
  if !exterior { ao = 0.55; } // the cabin sits in the roof's shade
  rough = mix(rough, min(rough, 0.1), wet * 0.6);
  var f0 = mix(vec3(0.04), srgb(c), mt);
  let alb = srgb(snowy(c, select(0.0, max(n0.y, 0.0), exterior))) * (1.0 - mt);
  if m == 0u && wp.y > 0.3 && exterior { // frost rimes the paint on clear cold nights like the screen
    let fr = frost_at(0.0, false) * sat(n0.y + 0.4) * 0.6;
    rough = mix(rough, 0.7, fr);
  }
  let vis = shadow(wp, n0, in.pos.xy);
  let r = shade(Mat(alb, rough, f0, ao), n, wp, vis);
  var col = r.c;
  var w = r.w;
  let v = normalize(u.cam.xyz - wp);
  if m <= 1u { w = max(w, fresnel(dot(n, v), 0.05) * (1.0 - sat(rough * 1.5 - 0.3))); } // clearcoat over the base coat
  if m == 3u || m == 4u { col += select(vec3(1.0, 0.04, 0.0), vec3(1.0, 0.45, 0.05), m == 4u) * 0.4 * u.misc.w; } // parking lamps at night
  return fout(fogged(col, wp), n, w, rough, r.ind);
}
/// Glass and the tail-lamp lenses, drawn last and blended over the cabin (one tinted layer plus the reflection the
/// composite adds through the G-buffer). Far LOD has no cabin: the panes turn opaque and dark.
@fragment fn fs_car_glass(in: HOut) -> FOut {
  let m = in.m & 255u;
  let far = (in.m >> 16u) != 0u;
  let wp = in.w;
  let n = normalize(in.n);
  let v = normalize(u.cam.xyz - wp);
  let f = fresnel(dot(n, v), 0.04);
  let vis = shadow(wp, n, in.pos.xy);
  let tint = vec3(0.72, 0.76, 0.76); // light green-grey laminated glass, one pass for both panes
  var cover = 0.0; var c = vec3(0.0); var rough = 0.02;
  let fm = car_film(vec3(0.5), 0.02, wp, n, false);
  cover = fm.dirt * 0.75; c = fm.c; rough = fm.rough;
  if m == 3u { cover = max(cover, 0.7); c = mix(vec3(0.7, 0.03, 0.02), c, fm.dirt); rough = 0.05; } // red lens over the reflector
  let fr = frost_at(0.0, false) * sat(n.y + 0.6); // screens rime over on cold clear nights
  if fr > 0.3 { cover = max(cover, fr); c = frosty(vec3(0.3), fr, wp); rough = 0.6; }
  let lit = srgb(c) * (sh_irr(n) + u.light_rad.rgb * vis * sat(dot(n, u.light.xyz)) / PI);
  let spec = min(u.light_rad.rgb * d_ggx(sat(dot(n, normalize(u.light.xyz + v))), max(rough * rough, 0.0004)) * f * 0.25, vec3(30000.0)) * vis; // f16-safe glint
  // premultiplied: out = src + dst * (1 - a); dst is the cabin seen through tint * (1 - f)
  let trans = select(tint * (1.0 - f) * (1.0 - cover), vec3(0.0), far);
  let a = 1.0 - luma(trans);
  var src = lit * cover + spec;
  if far { src += srgb(vec3(0.025, 0.03, 0.035)) * sh_irr(n); }
  if m == 3u { src += vec3(1.0, 0.04, 0.0) * 0.6 * u.misc.w; }
  var o = fout(fogged(src, wp), n, f * (1.0 - cover * 0.8), rough, vec3(0.0));
  o.c.a = a;
  return o;
}
/// Nozzle view: exterior faces and glass are the car's washable film; the cabin and underside only occlude.
@fragment fn fs_nz_car(in: HOut) -> @location(0) vec4<f32> {
  let t = distance(in.w, u.cam.xyz);
  let m = in.m & 255u;
  if (in.m & 256u) != 0u || m == 2u || m == 3u {
    let n = normalize(in.n);
    return vec4(15.0 + nz_cos(in.w, n), car_uv(in.w, n), t); // 15 = wash.rs SI_CAR
  }
  return vec4(-1.0, 0.0, 0.0, t);
}

// ---------- shadow map generation ----------
@vertex fn vs_shadow_mesh(v: MIn) -> @builtin(position) vec4<f32> {
  return cascade.vp * vec4(sway_mesh(v.p, v.c.a - 1.0), 1.0);
}
struct SLOut { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32>, @location(1) k: vec3<f32> };
@vertex fn vs_shadow_leaf(v: LIn) -> SLOut {
  return SLOut(cascade.vp * vec4(leaf_wind(v.p, v.cn, v.k), 1.0), v.uv, v.k);
}
@fragment fn fs_shadow_leaf(in: SLOut) {
  // shadow texels are larger than single leaves: a cheap lobed blob with the card's average coverage
  let q = in.uv - vec2(0.5, 0.55);
  let r = length(q * vec2(1.0, 0.85));
  if r > 0.36 + 0.07 * sin(atan2(q.y, q.x) * 5.0 + in.k.x * 20.0) { discard; }
}

// ---------- ground sun-visibility + AO map (analytic, far field) ----------
@fragment fn fs_sunvis(in: FsOut) -> @location(0) vec4<f32> {
  let xz = SV_MIN + in.pos.xy / SV_RES * SV_SIZE;
  let p = vec3(xz.x, 0.05, xz.y);
  let vis = 0.5 * (analytic_vis(p, u.light.xyz, xz) + analytic_vis(p, u.light.xyz, xz + 7.3));
  return vec4(vis, ground_ao(p), 0.0, 1.0);
}

// ---------- reflections: screen-space ray march, analytic fallback ----------
@group(1) @binding(6) var hdr_in: texture_2d<f32>;
@group(1) @binding(7) var gbuf_in: texture_2d<f32>;
@group(1) @binding(8) var depth_in: texture_depth_2d;
@group(1) @binding(18) var amb_in: texture_2d<f32>;
@group(1) @binding(19) var ao_in: texture_2d<f32>;

// ---------- ground-truth-style ambient occlusion (horizon search in screen space, half resolution) ----------
fn world_at(px: vec2<i32>) -> vec3<f32> {
  let d = textureLoad(depth_in, px, 0);
  let uv = (vec2<f32>(px) + 0.5) * u.screen.zw;
  let wh = u.ivp * vec4(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, d, 1.0);
  return wh.xyz / wh.w;
}
@fragment fn fs_ao(in: FsOut) -> @location(0) vec4<f32> {
  let px = vec2<i32>(in.pos.xy * 2.0);
  let d = textureLoad(depth_in, px, 0);
  if d >= 1.0 { return vec4(1.0); }
  let p = world_at(px);
  let n = oct_dec(textureLoad(gbuf_in, px, 0).xy);
  let dist = distance(p, u.cam.xyz);
  let radius = 1.1;                                  // metres
  let rpx = radius / max(dist, 0.1) * u.screen.y * 0.9;
  if rpx < 2.0 { return vec4(1.0); }
  let rot = tnoise(in.pos.xy) * 3.14159;
  var occ = 0.0;
  for (var di = 0; di < 4; di++) {
    let a = rot + f32(di) * 0.785398;
    let dir = vec2(cos(a), sin(a));
    for (var si = 1; si <= 4; si++) {
      let r = rpx * (f32(si) - 0.5 + 0.5 * tnoise(in.pos.xy + f32(si) * 7.0)) / 4.0;
      let q = clamp(px + vec2<i32>(dir * r), vec2(0), vec2<i32>(u.screen.xy) - 1);
      let sp = world_at(q);
      let vv = sp - p;
      let l = length(vv);
      occ += sat(dot(n, vv / max(l, 1e-4)) - 0.08) * sat(1.0 - l / radius);
    }
  }
  return vec4(vec3(sat(1.0 - occ / 16.0 * 1.6)), 1.0);
}
fn lin_depth(z: f32) -> f32 { let a = FAR / (NEAR - FAR); let b = NEAR * FAR / (NEAR - FAR); return b / (z + a); }
@fragment fn fs_composite(in: FsOut) -> @location(0) vec4<f32> {
  let px = vec2<i32>(in.pos.xy);
  let base = textureLoad(hdr_in, px, 0);
  let gb = textureLoad(gbuf_in, px, 0);
  let d = textureLoad(depth_in, px, 0);
  let sky = d >= 1.0;
  var c = base.rgb;
  if !sky {
    // ambient occlusion darkens indirect light only, as in Unreal
    let ao = textureSampleLevel(ao_in, samp, in.pos.xy * u.screen.zw, 0.0).r;
    c -= textureLoad(amb_in, px, 0).rgb * (1.0 - ao);
  }
  let wgt = gb.z;
  if !sky && wgt > 0.003 {
    let uv = in.pos.xy * u.screen.zw;
    let ndc = vec2(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0);
    let wh = u.ivp * vec4(ndc, d, 1.0);
    let p = wh.xyz / wh.w;
    let n = oct_dec(gb.xy);
    let v = normalize(u.cam.xyz - p);
    let rough = gb.w;
    var r = reflect(-v, n);
    let j = vec3(tnoise(in.pos.xy), tnoise(in.pos.xy + 11.0), tnoise(in.pos.xy + 23.0)) - 0.5;
    if rough > 0.12 { r = normalize(r + (j + vec3(tnoise(in.pos.xy) - 0.5)) * rough * rough * 0.9); }
    if dot(r, n) < 0.0 { r = reflect(r, n); }
    var hit = false; var hc = vec3(0.0);
    if rough > 0.7 { hit = true; hc = trace(p + n * 0.03, r); } // very rough: analytic reflection only
    var t = 0.05 + tnoise(in.pos.xy + 5.0) * 0.06;
    var stp = 0.12;
    var prev_t = 0.0;
    for (var i = 0; i < select(28, 0, hit); i++) {
      let q = p + r * t;
      let cq = u.vp * vec4(q, 1.0);
      if cq.w <= NEAR { break; }
      let sq = cq.xy / cq.w;
      let suv = vec2(sq.x * 0.5 + 0.5, 0.5 - sq.y * 0.5);
      if any(suv < vec2(0.0)) || any(suv > vec2(1.0)) { break; }
      let sd = textureLoad(depth_in, vec2<i32>(suv * u.screen.xy), 0);
      let ls = lin_depth(sd);
      let diff = cq.w - ls;
      if diff > 0.0 && diff < 0.25 + t * 0.08 {
        // refine between the last miss and this hit
        var a = prev_t; var b = t;
        for (var k = 0; k < 5; k++) {
          let m = (a + b) * 0.5;
          let cm = u.vp * vec4(p + r * m, 1.0);
          let um = vec2(cm.x / cm.w * 0.5 + 0.5, 0.5 - cm.y / cm.w * 0.5);
          let dm = cm.w - lin_depth(textureLoad(depth_in, vec2<i32>(clamp(um, vec2(0.0), vec2(0.999)) * u.screen.xy), 0));
          if dm > 0.0 { b = m; } else { a = m; }
        }
        let cb = u.vp * vec4(p + r * b, 1.0);
        let ub = vec2(cb.x / cb.w * 0.5 + 0.5, 0.5 - cb.y / cb.w * 0.5);
        if textureLoad(depth_in, vec2<i32>(clamp(ub, vec2(0.0), vec2(0.999)) * u.screen.xy), 0) < 1.0 {
          hc = textureSampleLevel(hdr_in, samp, ub, 0.0).rgb;
          // fade at screen edges and for rays coming back toward the camera (unreliable in screen space)
          let edge = sat(min(min(ub.x, 1.0 - ub.x), min(ub.y, 1.0 - ub.y)) * 8.0) * (1.0 - smoothstep(0.0, 0.35, dot(r, v))) * (1.0 - smoothstep(0.45, 0.7, rough));
          hc = mix(trace(p + n * 0.03, r), hc, edge);
          hit = true;
        }
        break;
      }
      prev_t = t;
      t += stp;
      stp *= 1.22;
    }
    if !hit { hc = trace(p + n * 0.03, r); }
    c += hc * wgt;
  }
  // never let a NaN/Inf escape into bloom and exposure
  if any(c != c) || any(abs(c) > vec3(6.0e4)) { c = vec3(0.0); }
  c = max(c, vec3(0.0));
  // sky luminance mask for light shafts
  let shaft = select(0.0, min(luma(c), 60.0), sky);
  return vec4(c, shaft);
}

// ---------- nozzle view: what the spray fan hits (read back by the sim) ----------
// r = surface index + incidence cosine (fraction), or -1 occluder / -2 ground; g,b = surface metres; a = distance
fn nz_cos(w: vec3<f32>, n: vec3<f32>) -> f32 { return clamp(abs(dot(normalize(w - u.cam.xyz), n)), 0.3, 0.999); }
@fragment fn fs_nz_surf(in: SOut) -> @location(0) vec4<f32> {
  let m = in.uv * s.size.xy;
  if u32(s.n.w) == 10u && length(m - s.size.xy * 0.5) > s.size.x * 0.5 { discard; }
  return vec4(s.o.w + nz_cos(in.w, s.n.xyz), m, distance(in.w, u.cam.xyz));
}
@fragment fn fs_nz_mesh(in: MOut) -> @location(0) vec4<f32> { return vec4(-1.0, 0.0, 0.0, distance(in.w, u.cam.xyz)); } // occluders
@fragment fn fs_nz_ground(in: GOut) -> @location(0) vec4<f32> { return vec4(-2.0, 0.0, 0.0, distance(in.w, u.cam.xyz)); }
