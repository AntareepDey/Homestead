// ---------- shared types, noise, BRDF, encoding ----------
struct U {
  vp: mat4x4<f32>,
  ivp: mat4x4<f32>,
  light_vp0: mat4x4<f32>,
  light_vp1: mat4x4<f32>,
  cam: vec4<f32>,      // xyz camera, w time (s)
  light: vec4<f32>,    // xyz toward the active light (sun, or moon at night), w 1 = sun
  light_rad: vec4<f32>,// rgb radiance of the active light at ground level, w sky scale (sun illuminance)
  sun: vec4<f32>,      // xyz true sun direction (sky), w cloud cover 0-1
  fog: vec4<f32>,      // x density, y height falloff, z rain mm/h, w ground wetness
  env: vec4<f32>,      // x snow cm, y dormancy 0-1, z wind km/h, w box count
  grass: vec4<f32>,    // xy grass cull origin (cells), z game minutes since epoch, w quality 0-2
  player: vec4<f32>,   // xyz feet, w trample radius
  screen: vec4<f32>,   // internal w, h, 1/w, 1/h
  misc: vec4<f32>,     // x cascade0 radius, y cascade1 radius, z night 0-1, w lights-on 0-1
  frame: vec4<f32>,    // x frame index (temporal noise), y puddle level, z unused, w real seconds
  fx: vec4<f32>,       // x frost 0-1, y frost melt progress, z missed-spot overlay, w mean snow cm
  wind: vec4<f32>,     // xy direction the wind blows toward (x east, y = world z), z speed km/h, w game seconds (clouds)
  season: vec4<f32>,   // x autumn colour, y leaves on trees 0-1, z blossom, w plant damage
  dig: vec4<f32>,      // open dig site rectangle x0, z0, x1, z1 (x1 < x0: none)
};
struct GBox { mn: vec4<f32>, mx: vec4<f32>, col: vec4<f32> }; // mn.w = material

const PI: f32 = 3.14159265;
const NEAR: f32 = 0.05;
const FAR: f32 = 3000.0;

// PCG integer hash: no visible patterns at large coordinates (unlike fract(sin) hashes)
fn pcg(v: u32) -> u32 { let s = v * 747796405u + 2891336453u; let w = ((s >> ((s >> 28u) + 4u)) ^ s) * 277803737u; return (w >> 22u) ^ w; }
fn hashu(a: u32, b: u32, c: u32) -> f32 { return f32(pcg(a ^ pcg(b ^ pcg(c)))) / 4294967295.0; }
fn hash2(p: vec2<f32>) -> f32 { return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453); }
fn hash3(p: vec3<f32>) -> f32 { return fract(sin(dot(p, vec3(127.1, 311.7, 74.7))) * 43758.5453); }
fn hash22(p: vec2<f32>) -> vec2<f32> { return vec2(hash2(p), hash2(p + vec2(17.31, 9.17))); }
fn vnoise(p: vec2<f32>) -> f32 {
  let i = floor(p); let f = fract(p); let s = f * f * (3.0 - 2.0 * f);
  return mix(mix(hash2(i), hash2(i + vec2(1.0, 0.0)), s.x), mix(hash2(i + vec2(0.0, 1.0)), hash2(i + vec2(1.0, 1.0)), s.x), s.y);
}
fn fbm(p: vec2<f32>) -> f32 {
  var a = 0.5; var q = p; var s = 0.0;
  for (var i = 0; i < 4; i++) { s += a * vnoise(q); q = q * 2.03 + vec2(1.7, 9.2); a *= 0.5; }
  return s;
}
fn fbm2(p: vec2<f32>) -> f32 { return 0.65 * vnoise(p) + 0.35 * vnoise(p * 2.1 + 3.7); }
// cellular noise: distance to nearest feature point
fn voronoi(p: vec2<f32>) -> vec2<f32> {
  let i = floor(p); let f = fract(p);
  var d1 = 8.0; var id = 0.0;
  for (var y = -1; y <= 1; y++) {
    for (var x = -1; x <= 1; x++) {
      let g = vec2(f32(x), f32(y));
      let o = hash22(i + g);
      let r = g + o - f;
      let d = dot(r, r);
      if d < d1 { d1 = d; id = hash2(i + g); }
    }
  }
  return vec2(sqrt(d1), id);
}
fn srgb(c: vec3<f32>) -> vec3<f32> { return pow(max(c, vec3(0.0)), vec3(2.2)); }
fn luma(c: vec3<f32>) -> f32 { return dot(c, vec3(0.2126, 0.7152, 0.0722)); }
fn sat(x: f32) -> f32 { return clamp(x, 0.0, 1.0); }

// octahedral normal encoding for the G-buffer
fn oct_wrap(v: vec2<f32>) -> vec2<f32> { return (1.0 - abs(v.yx)) * select(vec2(-1.0), vec2(1.0), v >= vec2(0.0)); }
fn oct_enc(n: vec3<f32>) -> vec2<f32> {
  var p = n.xy / (abs(n.x) + abs(n.y) + abs(n.z));
  if n.z < 0.0 { p = oct_wrap(p); }
  return p;
}
fn oct_dec(e: vec2<f32>) -> vec3<f32> {
  var n = vec3(e, 1.0 - abs(e.x) - abs(e.y));
  if n.z < 0.0 { n = vec3(oct_wrap(n.xy), n.z); }
  return normalize(n);
}

// ---------- physically based shading (GGX / Smith / Schlick, as in UE4) ----------
fn d_ggx(nh: f32, a: f32) -> f32 { let a2 = a * a; let d = nh * nh * (a2 - 1.0) + 1.0; return a2 / (PI * d * d); }
fn v_smith(nv: f32, nl: f32, a: f32) -> f32 {
  let a2 = a * a;
  let gv = nl * sqrt(nv * nv * (1.0 - a2) + a2);
  let gl = nv * sqrt(nl * nl * (1.0 - a2) + a2);
  return 0.5 / max(gv + gl, 1e-5);
}
fn f_schlick(f0: vec3<f32>, vh: f32) -> vec3<f32> { return f0 + (1.0 - f0) * pow(1.0 - vh, 5.0); }
fn fresnel(c: f32, f0: f32) -> f32 { return f0 + (1.0 - f0) * pow(1.0 - sat(c), 5.0); }
// Karis' analytic fit of the split-sum environment BRDF
fn env_brdf(f0: vec3<f32>, rough: f32, nv: f32) -> vec3<f32> {
  let c0 = vec4(-1.0, -0.0275, -0.572, 0.022);
  let c1 = vec4(1.0, 0.0425, 1.04, -0.04);
  let r = rough * c0 + c1;
  let a004 = min(r.x * r.x, exp2(-9.28 * nv)) * r.x + r.y;
  let ab = vec2(-1.04, 1.04) * a004 + r.zw;
  return f0 * ab.x + ab.y;
}
/// Direct light: returns (diffuse + specular) * N.L, to be multiplied by radiance and visibility.
fn brdf_direct(alb: vec3<f32>, f0: vec3<f32>, rough: f32, n: vec3<f32>, v: vec3<f32>, l: vec3<f32>) -> vec3<f32> {
  let h = normalize(l + v);
  let nl = sat(dot(n, l)); let nv = max(dot(n, v), 1e-4); let nh = sat(dot(n, h)); let vh = sat(dot(v, h));
  let a = max(rough * rough, 0.002);
  let f = f_schlick(f0, vh);
  let spec = d_ggx(nh, a) * v_smith(nv, nl, a) * f;
  return ((1.0 - f) * alb / PI + spec) * nl;
}

// ---------- AgX tone mapping (Blender default view transform) ----------
fn agx(col: vec3<f32>) -> vec3<f32> {
  let inset = mat3x3<f32>(vec3(0.842479, 0.0423282, 0.0423757), vec3(0.0784336, 0.878469, 0.0784336), vec3(0.0792237, 0.0791661, 0.879143));
  let outset = mat3x3<f32>(vec3(1.196879, -0.0528969, -0.0529716), vec3(-0.0980209, 1.151903, -0.0980435), vec3(-0.0990297, -0.0989612, 1.151074));
  var v = inset * max(col, vec3(1e-10));
  v = clamp(log2(v), vec3(-12.47393), vec3(4.026069));
  v = (v + 12.47393) / 16.49999;
  let x2 = v * v; let x4 = x2 * x2;
  v = 15.5 * x4 * x2 - 40.14 * x4 * v + 31.96 * x4 - 6.868 * x2 * v + 0.4298 * x2 + 0.1191 * v - 0.00232;
  // gentle "punchy" look: a touch more saturation and contrast
  let l = luma(v);
  v = mix(vec3(l), v, 1.12);
  v = pow(max(v, vec3(0.0)), vec3(1.08));
  return clamp(outset * v, vec3(0.0), vec3(1.0));
}

// ---------- atmosphere (Hillaire 2020 constants, metres) ----------
const R_GROUND: f32 = 6360000.0;
const R_TOP: f32 = 6460000.0;
const RAY_S = vec3(5.802e-6, 13.558e-6, 33.1e-6);
const MIE_S: f32 = 3.996e-6;
const MIE_E: f32 = 4.44e-6;
const OZONE = vec3(0.65e-6, 1.881e-6, 0.085e-6);
fn atmo_ext(h: f32) -> vec3<f32> {
  let r = exp(-h / 8000.0); let m = exp(-h / 1200.0);
  let o = max(0.0, 1.0 - abs(h - 25000.0) / 15000.0);
  return RAY_S * r + vec3(MIE_E * m) + OZONE * o;
}
fn ray_sphere_far(ro: vec3<f32>, rd: vec3<f32>, r: f32) -> f32 {
  let b = dot(ro, rd); let c = dot(ro, ro) - r * r;
  let d = b * b - c;
  if d < 0.0 { return -1.0; }
  return -b + sqrt(d);
}
fn ray_sphere_near(ro: vec3<f32>, rd: vec3<f32>, r: f32) -> f32 {
  let b = dot(ro, rd); let c = dot(ro, ro) - r * r;
  let d = b * b - c;
  if d < 0.0 { return -1.0; }
  return -b - sqrt(d);
}
fn atmo_transmittance(p: vec3<f32>, l: vec3<f32>) -> vec3<f32> {
  if ray_sphere_near(p, l, R_GROUND) > 0.0 { return vec3(0.0); }
  let t = ray_sphere_far(p, l, R_TOP);
  let dt = t / 6.0;
  var od = vec3(0.0);
  for (var i = 0; i < 6; i++) {
    let q = p + l * (f32(i) + 0.5) * dt;
    od += atmo_ext(length(q) - R_GROUND) * dt;
  }
  return exp(-od);
}
fn phase_ray(c: f32) -> f32 { return 3.0 / (16.0 * PI) * (1.0 + c * c); }
fn phase_hg(c: f32, g: f32) -> f32 { let g2 = g * g; return (1.0 - g2) / (4.0 * PI * pow(1.0 + g2 - 2.0 * g * c, 1.5)); }
/// In-scattered radiance for a unit-illuminance sun, single scattering plus a multiple-scattering term.
fn atmo_scatter(ro: vec3<f32>, rd: vec3<f32>, sun: vec3<f32>) -> vec3<f32> {
  var tmax = ray_sphere_far(ro, rd, R_TOP);
  let tg = ray_sphere_near(ro, rd, R_GROUND);
  if tg > 0.0 { tmax = tg; }
  tmax = min(tmax, 300000.0);
  let n = 20;
  var T = vec3(1.0); var L = vec3(0.0);
  let c = dot(rd, sun);
  let pr = phase_ray(c); let pm = phase_hg(c, 0.8);
  var t0 = 0.0;
  for (var i = 0; i < n; i++) {
    // quadratic step distribution: dense near the camera
    let t1 = tmax * pow((f32(i) + 1.0) / f32(n), 2.0);
    let dt = t1 - t0;
    let q = ro + rd * (t0 + dt * 0.5);
    t0 = t1;
    let h = length(q) - R_GROUND;
    let ext = atmo_ext(h);
    let sr = RAY_S * exp(-h / 8000.0); let sm = MIE_S * exp(-h / 1200.0);
    let ts = atmo_transmittance(q, sun);
    let ms = (sr + vec3(sm)) * 0.25 * sat(sun.y * 4.0 + 0.3) * vec3(0.6, 0.75, 1.0); // cheap multiple scattering
    let s = (sr * pr + vec3(sm * pm)) * ts + ms * 0.08;
    let st = exp(-ext * dt);
    L += T * s * (1.0 - st) / max(ext, vec3(1e-9));
    T *= st;
  }
  return L;
}
