// ---------- post: bloom (CoD dual filter), eye adaptation, light shafts, final grade ----------
struct P {
  sun_uv: vec4<f32>,  // xy sun position on screen, z visibility, w unused
  params: vec4<f32>,  // x dt, y time, z bloom strength, w exposure compensation
  sizes: vec4<f32>,   // internal w, h, output w, h
  expo: vec4<f32>,    // min, max exposure, key value, adaptation speed
  taa: vec4<f32>,     // xy jitter in input uv, z frame, w 1 = reset history
  ivp: mat4x4<f32>,   // unjittered inverse view-projection (this frame)
  prev_vp: mat4x4<f32>, // unjittered view-projection (last frame)
  dof: vec4<f32>,       // x focus distance m, y aperture strength (0 off), z near, w far
};
@group(0) @binding(0) var<uniform> pp: P;
@group(0) @binding(1) var ps: sampler;
@group(0) @binding(2) var tex_a: texture_2d<f32>;
@group(0) @binding(3) var tex_b: texture_2d<f32>;
@group(0) @binding(4) var tex_c: texture_2d<f32>;
@group(0) @binding(5) var<storage, read> expo: array<f32, 4>;
@group(0) @binding(6) var<storage, read_write> expo_rw: array<f32, 4>;
@group(0) @binding(7) var depth_t: texture_depth_2d;

struct POut { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32> };
@vertex fn vs_post(@builtin(vertex_index) i: u32) -> POut {
  let p = vec2(f32((i << 1u) & 2u), f32(i & 2u)) * 2.0 - 1.0;
  return POut(vec4(p, 0.0, 1.0), vec2(p.x * 0.5 + 0.5, 0.5 - p.y * 0.5));
}
fn tap(uv: vec2<f32>) -> vec3<f32> { return min(textureSampleLevel(tex_a, ps, uv, 0.0).rgb, vec3(500.0)); }
fn karis(c: vec3<f32>) -> f32 { return 1.0 / (1.0 + luma(c)); }
fn down13(uv: vec2<f32>, first: bool) -> vec3<f32> {
  let t = 1.0 / vec2<f32>(textureDimensions(tex_a));
  let a = tap(uv + t * vec2(-2.0, 2.0)); let b = tap(uv + t * vec2(0.0, 2.0)); let c = tap(uv + t * vec2(2.0, 2.0));
  let d = tap(uv + t * vec2(-2.0, 0.0)); let e = tap(uv); let f = tap(uv + t * vec2(2.0, 0.0));
  let g = tap(uv + t * vec2(-2.0, -2.0)); let h = tap(uv + t * vec2(0.0, -2.0)); let i = tap(uv + t * vec2(2.0, -2.0));
  let j = tap(uv + t * vec2(-1.0, 1.0)); let k = tap(uv + t * vec2(1.0, 1.0));
  let l = tap(uv + t * vec2(-1.0, -1.0)); let m = tap(uv + t * vec2(1.0, -1.0));
  if first {
    // Karis average on the first downsample kills fireflies from specular sparkles
    let g0 = (a + b + d + e) * 0.25; let g1 = (b + c + e + f) * 0.25; let g2 = (d + e + g + h) * 0.25; let g3 = (e + f + h + i) * 0.25; let g4 = (j + k + l + m) * 0.25;
    let w0 = karis(g0); let w1 = karis(g1); let w2 = karis(g2); let w3 = karis(g3); let w4 = karis(g4);
    return (g0 * w0 * 0.125 + g1 * w1 * 0.125 + g2 * w2 * 0.125 + g3 * w3 * 0.125 + g4 * w4 * 0.5) / (w0 * 0.125 + w1 * 0.125 + w2 * 0.125 + w3 * 0.125 + w4 * 0.5);
  }
  return e * 0.125 + (a + c + g + i) * 0.03125 + (b + d + f + h) * 0.0625 + (j + k + l + m) * 0.125;
}
@fragment fn fs_down_first(in: POut) -> @location(0) vec4<f32> { return vec4(down13(in.uv, true), 1.0); }
@fragment fn fs_down(in: POut) -> @location(0) vec4<f32> { return vec4(down13(in.uv, false), 1.0); }
@fragment fn fs_up(in: POut) -> @location(0) vec4<f32> {
  let t = 1.0 / vec2<f32>(textureDimensions(tex_a));
  var c = tap(in.uv) * 4.0;
  c += (tap(in.uv + vec2(-t.x, 0.0)) + tap(in.uv + vec2(t.x, 0.0)) + tap(in.uv + vec2(0.0, -t.y)) + tap(in.uv + vec2(0.0, t.y))) * 2.0;
  c += tap(in.uv + vec2(-t.x, -t.y)) + tap(in.uv + vec2(t.x, -t.y)) + tap(in.uv + vec2(-t.x, t.y)) + tap(in.uv + vec2(t.x, t.y));
  return vec4(c / 16.0, 1.0);
}
fn luma(c: vec3<f32>) -> f32 { return dot(c, vec3(0.2126, 0.7152, 0.0722)); }

// auto exposure: log-average luminance of a small bloom mip, centre-weighted, smoothed over time
var<workgroup> red: array<vec2<f32>, 64>;
@compute @workgroup_size(64) fn cs_exposure(@builtin(local_invocation_index) li: u32) {
  let dim = vec2<i32>(textureDimensions(tex_a));
  var s = 0.0; var wsum = 0.0;
  for (var i = i32(li); i < dim.x * dim.y; i += 64) {
    let x = i % dim.x; let y = i / dim.x;
    let uv = (vec2(f32(x), f32(y)) + 0.5) / vec2<f32>(dim);
    let w = 1.0 - 0.6 * length(uv - 0.5);
    s += log(max(luma(textureLoad(tex_a, vec2(x, y), 0).rgb), 1e-4)) * w;
    wsum += w;
  }
  red[li] = vec2(s, wsum);
  workgroupBarrier();
  for (var st = 32u; st > 0u; st >>= 1u) {
    if li < st { red[li] += red[li + st]; }
    workgroupBarrier();
  }
  if li != 0u { return; }
  let avg = exp(red[0].x / max(red[0].y, 1e-4));
  let target_e = clamp(pp.expo.z / avg, pp.expo.x, pp.expo.y);
  var cur = expo_rw[0];
  if cur <= 0.0 || cur != cur { cur = target_e; }
  // adapt faster to brightening than darkening, like the eye
  let speed = select(pp.expo.w * 0.6, pp.expo.w * 1.6, target_e < cur);
  expo_rw[0] = mix(cur, target_e, 1.0 - exp(-pp.params.x * speed));
  expo_rw[1] = avg;
}

// light shafts: radial blur of bright sky toward the sun
@fragment fn fs_god(in: POut) -> @location(0) vec4<f32> {
  if pp.sun_uv.z <= 0.0 { return vec4(0.0); }
  let n = 24;
  let delta = (pp.sun_uv.xy - in.uv) / f32(n) * 0.95;
  var uv = in.uv + delta * fract(sin(dot(in.pos.xy, vec2(12.9898, 78.233))) * 43758.5453);
  var acc = 0.0; var decay = 1.0;
  for (var i = 0; i < n; i++) {
    acc += textureSampleLevel(tex_a, ps, uv, 0.0).a * decay;
    decay *= 0.94;
    uv += delta;
  }
  let fall = 1.0 - smoothstep(0.0, 0.9, length((in.uv - pp.sun_uv.xy) * vec2(pp.sizes.z / pp.sizes.w, 1.0)));
  return vec4(vec3(acc / f32(n)) * fall * pp.sun_uv.z, 1.0);
}

fn agx_tm(col: vec3<f32>) -> vec3<f32> {
  let inset = mat3x3<f32>(vec3(0.842479, 0.0423282, 0.0423757), vec3(0.0784336, 0.878469, 0.0784336), vec3(0.0792237, 0.0791661, 0.879143));
  let outset = mat3x3<f32>(vec3(1.196879, -0.0528969, -0.0529716), vec3(-0.0980209, 1.151903, -0.0980435), vec3(-0.0990297, -0.0989612, 1.151074));
  var v = inset * max(col, vec3(1e-10));
  v = clamp(log2(v), vec3(-12.47393), vec3(4.026069));
  v = (v + 12.47393) / 16.49999;
  let x2 = v * v; let x4 = x2 * x2;
  v = 15.5 * x4 * x2 - 40.14 * x4 * v + 31.96 * x4 - 6.868 * x2 * v + 0.4298 * x2 + 0.1191 * v - 0.00232;
  let l = luma(v);
  v = mix(vec3(l), v, 1.15);
  v = pow(max(v, vec3(0.0)), vec3(1.06));
  return clamp(outset * v, vec3(0.0), vec3(1.0));
}
fn dof_coc(uv: vec2<f32>) -> f32 {
  let dims = vec2<f32>(textureDimensions(depth_t));
  let d = textureLoad(depth_t, clamp(vec2<i32>(uv * dims), vec2(0), vec2<i32>(dims) - 1), 0);
  let z = pp.dof.z * pp.dof.w / max(pp.dof.w - d * (pp.dof.w - pp.dof.z), 1e-4);
  return clamp(abs(z - pp.dof.x) / max(z, 0.1) * pp.dof.y, 0.0, 1.0);
}
@fragment fn fs_final(in: POut) -> @location(0) vec4<f32> {
  let uv = in.uv;
  // mild sharpening of the upscaled frame (contrast-adaptive, 4 taps)
  let t = 1.0 / pp.sizes.zw;
  let c0 = textureSampleLevel(tex_a, ps, uv, 0.0).rgb;
  let n4 = textureSampleLevel(tex_a, ps, uv + vec2(t.x, 0.0), 0.0).rgb + textureSampleLevel(tex_a, ps, uv - vec2(t.x, 0.0), 0.0).rgb
         + textureSampleLevel(tex_a, ps, uv + vec2(0.0, t.y), 0.0).rgb + textureSampleLevel(tex_a, ps, uv - vec2(0.0, t.y), 0.0).rgb;
  // RCAS-style: sharpen less where local contrast is already high (no halos)
  let lc = abs(luma(c0) - luma(n4 * 0.25));
  var c = max(c0 + (c0 - n4 * 0.25) * 0.5 / (1.0 + lc * 4.0), vec3(0.0));
  // camera depth of field: circle of confusion from linear depth around the focus distance, 16-tap disk gather
  if pp.dof.y > 0.0 {
    let coc = dof_coc(uv);
    if coc > 0.03 {
      var acc = c; var wsum = 1.0;
      let r = coc * 14.0 / pp.sizes.zw;
      for (var k = 0; k < 16; k++) {
        let a = f32(k) * 2.39996; let rr = sqrt((f32(k) + 0.5) / 16.0);
        let o = vec2(cos(a), sin(a)) * rr * r;
        let wgt = select(1.0, 0.25, dof_coc(uv + o) < coc * 0.5); // sharp foreground doesn't bleed into blur
        acc += textureSampleLevel(tex_a, ps, uv + o, 0.0).rgb * wgt;
        wsum += wgt;
      }
      c = acc / wsum;
    }
  }
  let bloom = textureSampleLevel(tex_b, ps, uv, 0.0).rgb;
  c = mix(c, bloom, pp.params.z);
  c += textureSampleLevel(tex_c, ps, uv, 0.0).rgb * vec3(1.0, 0.85, 0.65) * 0.06;
  let e = expo[0] * pp.params.w;
  var o = agx_tm(c * e);
  // lens: vignette and film grain
  let vig = 1.0 - 0.28 * pow(length((uv - 0.5) * vec2(1.0, 0.8)) * 1.3, 2.4);
  o *= vig;
  let grain = fract(sin(dot(in.pos.xy + pp.params.y * 61.0, vec2(12.9898, 78.233))) * 43758.5453) - 0.5;
  o += grain * 0.012;
  return vec4(o, 1.0);
}

// ---------- temporal anti-aliasing + upscaling (TAAU), in the spirit of UE TSR / FSR 2 ----------
fn to_ycocg(c: vec3<f32>) -> vec3<f32> { return vec3(c.r * 0.25 + c.g * 0.5 + c.b * 0.25, c.r * 0.5 - c.b * 0.5, -c.r * 0.25 + c.g * 0.5 - c.b * 0.25); }
fn from_ycocg(c: vec3<f32>) -> vec3<f32> { return vec3(c.x + c.y - c.z, c.x + c.z, c.x - c.y - c.z); }
fn tm(c: vec3<f32>) -> vec3<f32> { return c / (1.0 + luma(c)); }
fn itm(c: vec3<f32>) -> vec3<f32> { return c / max(1.0 - luma(c), 1e-3); }
/// 5-tap Catmull-Rom (bilinear-optimised) history fetch: sharp, no blur accumulation.
fn catmull(uv: vec2<f32>) -> vec3<f32> {
  let size = vec2<f32>(textureDimensions(tex_b));
  let sp = uv * size;
  let t1 = floor(sp - 0.5) + 0.5;
  let f = sp - t1;
  let w0 = f * (-0.5 + f * (1.0 - 0.5 * f));
  let w1 = 1.0 + f * f * (-2.5 + 1.5 * f);
  let w2 = f * (0.5 + f * (2.0 - 1.5 * f));
  let w3 = f * f * (-0.5 + 0.5 * f);
  let w12 = w1 + w2;
  let t12 = (t1 + w2 / w12) / size;
  let t0 = (t1 - 1.0) / size; let t3 = (t1 + 2.0) / size;
  var r = textureSampleLevel(tex_b, ps, vec2(t12.x, t0.y), 0.0).rgb * w12.x * w0.y;
  r += textureSampleLevel(tex_b, ps, vec2(t0.x, t12.y), 0.0).rgb * w0.x * w12.y;
  r += textureSampleLevel(tex_b, ps, t12, 0.0).rgb * w12.x * w12.y;
  r += textureSampleLevel(tex_b, ps, vec2(t3.x, t12.y), 0.0).rgb * w3.x * w12.y;
  r += textureSampleLevel(tex_b, ps, vec2(t12.x, t3.y), 0.0).rgb * w12.x * w3.y;
  let ws = w12.x * w0.y + w0.x * w12.y + w12.x * w12.y + w3.x * w12.y + w12.x * w3.y;
  return max(r / ws, vec3(0.0));
}
@fragment fn fs_taa(in: POut) -> @location(0) vec4<f32> {
  let isz = pp.sizes.xy;
  let ouv = in.uv;
  let cuv = ouv + pp.taa.xy;                     // where this output pixel landed in the jittered input
  let ip = cuv * isz;
  let c0 = floor(ip);
  var sum = vec3(0.0); var wsum = 0.0; var m1 = vec3(0.0); var m2 = vec3(0.0);
  var dz = 1.0; var dmin = 9.0;
  let mx = vec2<i32>(isz) - 1;
  var offs = array<vec2<f32>, 5>(vec2(0.0, 0.0), vec2(1.0, 0.0), vec2(-1.0, 0.0), vec2(0.0, 1.0), vec2(0.0, -1.0));
  for (var k = 0; k < 5; k++) {
    {
      let tp = c0 + offs[k];
      let q = clamp(vec2<i32>(tp), vec2(0), mx);
      let col = tm(max(textureLoad(tex_a, q, 0).rgb, vec3(0.0)));
      let yc = to_ycocg(col);
      m1 += yc; m2 += yc * yc;
      let d = length(tp + 0.5 - ip);
      dmin = min(dmin, d);
      let w = exp(-2.3 * d * d);                // Blackman-Harris-like reconstruction kernel
      sum += col * w; wsum += w;
      dz = min(dz, textureLoad(depth_t, q, 0)); // closest depth: reproject edges with the foreground
    }
  }
  let cur = sum / wsum;
  let mean = m1 / 5.0;
  let sig = sqrt(max(m2 / 5.0 - mean * mean, vec3(0.0)));
  let lo = mean - sig * 1.25; let hi = mean + sig * 1.25;
  let ndc = vec2(ouv.x * 2.0 - 1.0, 1.0 - ouv.y * 2.0);
  let wh = pp.ivp * vec4(ndc, dz, 1.0);
  let pc = pp.prev_vp * vec4(wh.xyz / wh.w, 1.0);
  let puv = vec2(pc.x / pc.w * 0.5 + 0.5, 0.5 - pc.y / pc.w * 0.5);
  var alpha = 0.06 + 0.16 * exp(-dmin * dmin * 3.0);
  var hist = cur;
  if pp.taa.w < 0.5 && all(puv > vec2(0.0)) && all(puv < vec2(1.0)) && pc.w > 0.0 {
    // clip history toward the neighbourhood mean in YCoCg (variance clipping)
    let h = to_ycocg(tm(catmull(puv)));
    let cdir = h - mean;
    let ext = (hi - lo) * 0.5 + 1e-4;
    let k = max(abs(cdir.x) / ext.x, max(abs(cdir.y) / ext.y, abs(cdir.z) / ext.z));
    hist = from_ycocg(select(h, mean + cdir / k, k > 1.0));
    let vel = length((puv - ouv) * pp.sizes.zw);
    alpha = min(alpha + vel * 0.004, 0.5);
  } else {
    alpha = 1.0;
  }
  return vec4(itm(mix(hist, cur, alpha)), 1.0);
}
