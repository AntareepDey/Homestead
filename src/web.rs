//! wasm-bindgen surface: the game worker (web/worker.ts) drives `Game` once per animation frame on an OffscreenCanvas.
use crate::mesh::*;
use crate::render::*;
use crate::sim::*;
use glam::Vec3;
use serde::Deserialize;
use serde_json::json;
use wasm_bindgen::prelude::*;

#[derive(Deserialize)]
struct Opts {
    seed: u64,
    mode: u8,
    preset: usize,
    lat: Option<f32>,
    lon: Option<f32>,
    city: String,
    start_min: f64,
    /// Realistic mode: if it's dark there now, move in an hour after the next sunrise.
    #[serde(default)]
    morning: bool,
}

#[wasm_bindgen]
pub struct Game {
    w: World,
    gpu: Gpu,
    fov: f32,
    time: f32,
    ff_from: f64,
    photo: bool,
    parts: Vec<Part>,
    rng: u64,
    prev_vp: glam::Mat4,
    nz_view: Option<NozzleView>,
    props: Vec<V>,
    props_t: f32,
    /// camera viewfinder: (vertical fov °, exposure stops, focus m, aperture strength)
    cam: Option<[f32; 4]>,
    bob: bool,
    cb: bool,
    bob_phase: f32,
    last_pos: Vec3,
}

/// Water particles: spray droplets, mist puffs, rain splashes.
struct Part {
    p: Vec3,
    v: Vec3,
    life: f32,
    max: f32,
    mist: bool,
}

fn day_month(day: i64) -> String {
    let (_, m, d) = civil(day);
    format!("{d} {}", MONTHS[m as usize - 1])
}

impl Game {
    /// Particles for the newer systems: sprinkler arcs, the hose stream, fire and sparks, smoker smoke, cuttings.
    fn effects(&mut self, bl: &mut Vec<V>, dt: f32, eye: Vec3, right: Vec3, up: Vec3, wind: f32) {
        let w = &self.w;
        let tod = w.game_min.rem_euclid(1440.0);
        let mut emit: Vec<(Vec3, Vec3, f32, bool)> = vec![];
        let rnd = |k: u64| (hash(k ^ (self.time * 1000.0) as u64) >> 40) as f32 / 16_777_216.0;
        for (n, it) in w.x.garden.placed.iter().enumerate() {
            let c = Vec3::new(it.x, 0.1, it.z);
            match it.id.as_str() {
                "sprinkler" if it.on && tod >= it.timer.0 as f64 * 60.0 && tod < it.timer.0 as f64 * 60.0 + it.timer.1 as f64 => {
                    let sweep = (self.time * 0.6 + n as f32).sin() * 1.2; // oscillating arm
                    for k in 0..6 {
                        let a = (k as f32 / 5.0 - 0.5) * 2.4 + it.rot;
                        let v = Vec3::new(a.cos() * 1.2, 4.5, a.sin() * 1.2) + Vec3::new(sweep.cos(), 0.0, sweep.sin()) * 2.0;
                        emit.push((c, v, 1.4, false));
                    }
                }
                "firering" if w.game_min < w.x.life.fire_lit_until => {
                    for k in 0..3 {
                        emit.push((c + Vec3::new(rnd(k) - 0.5, 0.1, rnd(k + 7) - 0.5) * 0.4, Vec3::new(rnd(k + 3) - 0.5, 2.0 + rnd(k + 9) * 2.0, rnd(k + 5) - 0.5), 0.8, true));
                    }
                    for k in 0..6 {
                        let f = (self.time * 9.0 + k as f32 * 1.7).sin() * 0.5 + 0.5;
                        push_billboard(bl, c + Vec3::new((k as f32 * 1.3).cos() * 0.15, 0.25 + f * 0.25, (k as f32 * 1.3).sin() * 0.15), 0.18 + f * 0.1, right, up, [1.0, 0.45 + 0.3 * f, 0.08, 0.55]);
                    }
                }
                "smoker" | "grill" | "kettle" if w.x.life.cook.kind != 0 && !w.x.life.cook.done => {
                    emit.push((c + Vec3::new(-0.45 * it.rot.cos(), 1.8, -0.45 * it.rot.sin()), Vec3::new(wind * 0.02, 0.5, 0.0), 3.0, false));
                }
                _ => {}
            }
        }
        if w.tool == crate::game::T_HOSE && self.parts.len() < 2500 && self.cam.is_none() {
            let (look, _, _) = w.cam_basis();
            let tip = w.hand_pos() + look * 0.3;
            for _ in 0..3 {
                emit.push((tip, look * 7.0 + Vec3::Y * 0.5, 1.5, false));
            }
        }
        for (p, v, life, spark) in emit {
            if self.parts.len() < 3000 {
                let j = self.rvec() * 0.15;
                let max = life * (0.6 + self.rnd() * 0.6);
                self.parts.push(Part { p, v: v + j, life: 0.0, max, mist: spark });
            }
        }
        let _ = (dt, eye);
    }
}

/// Shadow cascade around `centre`, snapped to shadow-map texels so edges do not shimmer.
fn cascade(centre: Vec3, l: Vec3, r: f32) -> glam::Mat4 {
    use glam::camera::rh::{proj::directx::orthographic, view::look_to_mat4};
    let up = if l.y.abs() > 0.99 { Vec3::Z } else { Vec3::Y };
    let v0 = look_to_mat4(Vec3::ZERO, -l, up);
    let mut ls = v0.transform_point3(centre);
    let texel = 2.0 * r / SHADOW_RES as f32;
    ls.x = (ls.x / texel).floor() * texel;
    ls.y = (ls.y / texel).floor() * texel;
    let c = v0.inverse().transform_point3(ls);
    orthographic(-r, r, -r, r, 1.0, 801.0) * look_to_mat4(c + l * 400.0, -l, up)
}

#[wasm_bindgen]
impl Game {
    /// New game from JSON options, or load from save bytes.
    /// `progress(fraction, label)` is called between the slow start-up steps (loading screen).
    pub async fn create(canvas: web_sys::OffscreenCanvas, save: Option<Vec<u8>>, opts: String, progress: js_sys::Function) -> Result<Game, JsValue> {
        let step = |f: f64, s: &str| {
            let _ = progress.call2(&JsValue::NULL, &f.into(), &s.into());
        };
        step(0.3, "Growing the lawn");
        let w = match save {
            Some(b) if !b.is_empty() => World::load(&b).map_err(|e| JsValue::from_str(&e))?,
            _ => {
                let o: Opts = serde_json::from_str(&opts).map_err(|e| JsValue::from_str(&e.to_string()))?;
                let preset = o.preset.min(CLIMATES.len() - 1);
                let lat = o.lat.unwrap_or(CLIMATES[preset].lat);
                let start_min = if o.morning { crate::sim::arrival(lat, o.start_min) } else { o.start_min };
                World::new(NewGame { seed: o.seed, mode: o.mode, preset, lat, lon: o.lon.unwrap_or(0.0), city: o.city, start_min })
            }
        };
        step(0.55, "Building the house and the GPU pipelines");
        let gpu = Gpu::new(canvas).await.map_err(|e| JsValue::from_str(&e))?;
        step(0.9, "Settling in");
        Ok(Game { w, gpu, fov: 75.0, time: 0.0, ff_from: 0.0, photo: false, parts: Vec::new(), rng: 0x9E37, prev_vp: glam::Mat4::IDENTITY, nz_view: None, props: vec![], props_t: 9.0, cam: None, bob: true, cb: false, bob_phase: 0.0, last_pos: Vec3::ZERO })
    }

    fn rnd(&mut self) -> f32 {
        self.rng = hash(self.rng.wrapping_add(1));
        (self.rng >> 40) as f32 / 16_777_216.0
    }
    fn rvec(&mut self) -> Vec3 {
        Vec3::new(self.rnd() - 0.5, self.rnd() - 0.5, self.rnd() - 0.5) * 2.0
    }

    /// input: see `Input::from_slice` (15 floats)
    pub fn frame(&mut self, dt: f32, input: &[f32], width: u32, height: u32) {
        let dt = dt.min(0.1);
        let was_ff = self.w.ff.is_some();
        // nozzle-view readback from a frame or two ago → what the spray fan hits
        if let (Some(px), Some(v)) = (self.gpu.nz_out.borrow_mut().take(), self.nz_view) {
            let half = (v.fan_deg.max(1.0) * 0.5).to_radians();
            let samples = px
                .iter()
                .enumerate()
                .map(|(x, p)| {
                    let ndc = (x as f32 + 0.5) / NZ_W as f32 * 2.0 - 1.0;
                    let ang = (ndc * half.tan()).atan() / (2.0 * half);
                    let si = p[0].floor() as i32;
                    NozzleSample { si: if p[0] <= -2.5 { -3 } else { si.max(-2) }, u: p[1], v: p[2], t: p[3], cos: if si >= 0 { p[0] - si as f32 } else { 1.0 }, ang }
                })
                .collect();
            self.w.set_nozzle_samples(samples);
        }
        let sprays = self.w.update(&Input::from_slice(input), dt);
        let nozzle = self.w.spray_view.map(|v| {
            use glam::camera::rh::{proj::directx::perspective, view::look_to_mat4};
            let (fan, thick) = (v.fan_deg.max(1.0).to_radians(), v.thick_deg.max(0.5).to_radians());
            let m = perspective(thick, (fan * 0.5).tan() / (thick * 0.5).tan(), 0.02, 8.0) * look_to_mat4(v.origin, v.dir, v.up);
            self.nz_view = Some(v);
            (m, v.origin)
        });
        if !was_ff && self.w.ff.is_some() {
            self.ff_from = self.w.game_min;
        }
        self.time += dt;
        self.gpu.resize(width, height);
        self.gpu.upload(&mut self.w);

        let hr = self.w.hour();
        let (mut eye, look) = (self.w.eye(), self.w.look_dir());
        // head bob while walking (accessibility: can be switched off)
        let moved = (self.w.pos - self.last_pos).length();
        self.last_pos = self.w.pos;
        if self.bob && self.cam.is_none() && moved > 1e-4 && moved < 1.0 {
            self.bob_phase += moved * 6.5;
            let (_, rgt, _) = self.w.cam_basis();
            eye += Vec3::Y * (self.bob_phase.sin().abs() * 0.03 - 0.015) + rgt * (self.bob_phase * 0.5).sin() * 0.012;
        }
        let (_, right, up) = self.w.cam_basis();
        let aspect = width.max(1) as f32 / height.max(1) as f32;
        let fov = self.cam.map_or(self.fov, |c| c[0]);
        let proj = glam::camera::rh::proj::directx::perspective(fov.to_radians(), aspect, 0.05, 3000.0);
        let vp = proj * glam::camera::rh::view::look_to_mat4(eye, look, Vec3::Y);
        // TAA: sub-pixel jitter from the Halton(2,3) sequence, applied as a clip-space translation
        let (iw, ih) = self.gpu.internal_size();
        let fi = self.gpu.frame_index() + 1;
        let halton = |mut i: u64, b: u64| {
            let (mut f, mut r) = (1.0f32, 0.0f32);
            while i > 0 {
                f /= b as f32;
                r += f * (i % b) as f32;
                i /= b;
            }
            r
        };
        let (jx, jy) = (halton(fi % 8 + 1, 2) - 0.5, halton(fi % 8 + 1, 3) - 0.5);
        let (ox, oy) = (jx * 2.0 / iw as f32, jy * 2.0 / ih as f32);
        let vp_j = glam::Mat4::from_translation(Vec3::new(ox, oy, 0.0)) * vp;

        // active light: the sun by day, the moon at night
        let sun = sun_dir(self.w.lat, self.w.game_min);
        let night = ((-sun.y - 0.02) * 8.0).clamp(0.0, 1.0);
        let (light, rad, is_sun) = if sun.y > -0.03 {
            (Vec3::new(sun.x, sun.y.max(0.015), sun.z).normalize(), sun_transmittance(sun) * SUN_I * ((sun.y + 0.03) / 0.05).clamp(0.0, 1.0), 1.0)
        } else {
            let m = Vec3::new(-sun.x * 0.6, 0.55 + (-sun.y) * 0.4, -sun.z * 0.6 + 0.3).normalize();
            (m, Vec3::new(0.09, 0.11, 0.16) * night, 0.0)
        };
        let cloud = hr.cloud;
        let snowing = hr.snowing();
        let hail = hr.hail() && hr.rain > 0.05;
        let hour = (self.w.game_min.rem_euclid(1440.0) / 60.0) as f32;
        let mist = if (4.0..9.0).contains(&hour) && hr.rh > 0.75 { (1.0 - (hour - 6.0).abs() / 3.0) * (hr.rh - 0.75) * 4.0 } else { 0.0 };
        let fog_d = 0.0007 + cloud * 0.0008 + hr.rain.min(5.0) * 0.0015 + if snowing { 0.006 } else { 0.0 } + mist * 0.012;
        let lights_on = if self.w.power() { (((-sun.y) + 0.06) * 6.0).clamp(0.0, 0.75) } else { 0.0 };
        let (wx, wz) = hr.wind_vec();
        let doy = day_of_year(self.w.day());
        let (autumn, leaves, blossom) = foliage_season(doy, self.w.lat < 0.0);
        let (r0, r1) = (20.0, 90.0);
        let flat = Vec3::new(look.x, 0.0, look.z).normalize_or(Vec3::X);
        let c0 = cascade(eye + flat * r0 * 0.6, light, r0);
        let c1 = cascade(eye + flat * r1 * 0.6, light, r1);
        let u = Uniforms {
            vp: vp_j.to_cols_array_2d(),
            ivp: vp_j.inverse().to_cols_array_2d(),
            light_vp0: c0.to_cols_array_2d(),
            light_vp1: c1.to_cols_array_2d(),
            cam: [eye.x, eye.y, eye.z, self.time],
            light: [light.x, light.y, light.z, is_sun],
            light_rad: [rad.x, rad.y, rad.z, SUN_I],
            sun: [sun.x, sun.y, sun.z, cloud],
            fog: [fog_d, 0.012, hr.rain, self.w.wet],
            env: [self.w.snow, (self.w.dormant_days / 7.0).min(1.0), hr.wind, BOXES.len() as f32],
            grass: [(eye.x * 10.0).floor() - 400.0, (eye.z * 10.0).floor() - 400.0, self.w.now_rel(), self.gpu.quality as f32],
            player: [self.w.pos.x, self.w.pos.y, self.w.pos.z, if self.w.tool == 2 { 0.6 } else { 0.45 }],
            screen: [iw as f32, ih as f32, 1.0 / iw as f32, 1.0 / ih as f32],
            misc: [r0, r1, night, lights_on],
            frame: [(fi % 1024) as f32, self.w.puddle, 0.0, self.w.rt],
            fx: [self.w.env.frost, self.w.env.frost_melt, if self.w.overlay { if self.cb { 2.0 } else { 1.0 } } else { 0.0 }, self.w.snow],
            wind: [wx, wz, hr.wind, (((self.w.game_min - self.w.epoch) * 60.0) % 1.0e6) as f32],
            season: [autumn, leaves, blossom, self.w.plant_damage],
            dig: self.w.dig.as_ref().map_or([1.0, 1.0, 0.0, 0.0], |d| d.open_rect()),
        };
        let sp = vp * (eye + sun * 1000.0).extend(1.0);
        let (sun_uv, sun_on) = if sp.w > 0.0 { (glam::Vec2::new(sp.x / sp.w * 0.5 + 0.5, 0.5 - sp.y / sp.w * 0.5), ((sun.y + 0.02) * 6.0).clamp(0.0, 1.0) * (1.0 - cloud * 0.7)) } else { (glam::Vec2::ZERO, 0.0) };
        let post = PostU {
            sun_uv: [sun_uv.x, sun_uv.y, sun_on, 0.0],
            params: [dt, self.time, 0.045, self.cam.map_or(1.0, |c| 2f32.powf(c[1]))],
            sizes: [iw as f32, ih as f32, width as f32, height as f32],
            expo: [0.04, 9.0, 0.17, 1.4],
            taa: [ox * 0.5, -oy * 0.5, fi as f32, 0.0],
            ivp: vp.inverse().to_cols_array_2d(),
            prev_vp: self.prev_vp.to_cols_array_2d(),
            dof: self.cam.map_or([0.0, 0.0, 0.05, 3000.0], |c| [c[2], c[3], 0.05, 3000.0]),
        };
        self.prev_vp = vp;

        // tools in hand, the hose, storm debris
        let (mut op, mut bl) = (vec![], vec![]);
        let fwd = Vec3::new(self.w.yaw.cos(), 0.0, self.w.yaw.sin());
        let m = |c: [f32; 3], mat: f32| [c[0], c[1], c[2], mat + 1.0];
        let rod = |op: &mut Vec<V>, a: Vec3, b: Vec3, r: f32, c: [f32; 4]| push_cyl(op, a, b, r, r, 6, c);
        if self.w.ff.is_none() && self.cam.is_none() {
            let hand = self.w.hand_pos();
            match self.w.tool {
                1 if self.w.attach == 1 => {
                    // surface cleaner: a round hood pushed along the ground on a T-handle
                    let c = self.w.pos + fwd * 0.9;
                    push_cyl(&mut op, c + Vec3::Y * 0.02, c + Vec3::Y * 0.14, 0.24, 0.22, 20, m([0.85, 0.7, 0.1], M_TRIM));
                    rod(&mut op, c + Vec3::Y * 0.14, hand, 0.012, m([0.6, 0.6, 0.62], M_METAL));
                    rod(&mut op, hand - right * 0.18, hand + right * 0.18, 0.014, m([0.1, 0.1, 0.1], M_RUBBER));
                }
                1 => {
                    let tip = self.w.nozzle_pos();
                    let grip = hand;
                    rod(&mut op, grip, tip, if self.w.attach == 2 { 0.011 } else { 0.009 }, m([0.6, 0.6, 0.62], M_METAL));
                    push_box(&mut op, grip, [look * 0.07, right * 0.022, up * 0.05], m([0.95, 0.75, 0.08], M_TRIM));
                    if self.w.nozzle == NZ_TURBO {
                        let d = (tip - grip).normalize_or_zero();
                        push_cyl(&mut op, tip - d * 0.12, tip, 0.022, 0.03, 10, m([0.15, 0.15, 0.15], M_RUBBER));
                    } else {
                        push_box(&mut op, tip, [look * 0.018, right * 0.012, up * 0.012], m(NOZZLES[self.w.nozzle].3, M_TRIM));
                    }
                    push_box(&mut op, grip - up * 0.04, [look * 0.045, right * 0.035, up * 0.028], m([0.78, 0.58, 0.45], M_RENDER));
                }
                2 => crate::props::mower(&mut op, &self.w),
                3 => {
                    // snow shovel: wide scoop at the end of a long shaft
                    let blade = self.w.pos + fwd * 0.75 + Vec3::Y * 0.02;
                    rod(&mut op, blade + Vec3::Y * 0.1, hand, 0.016, m([0.45, 0.3, 0.15], M_WOOD));
                    push_box(&mut op, blade, [fwd * 0.17, right * 0.26, Vec3::Y * 0.012], m([0.1, 0.25, 0.6], M_PAINT));
                    push_box(&mut op, blade + fwd * -0.16 + Vec3::Y * 0.08, [fwd * 0.012, right * 0.26, Vec3::Y * 0.08], m([0.1, 0.25, 0.6], M_PAINT));
                    // the load: a mound of snow on the blade, heaped against the back plate
                    let f = (self.w.x.shovel_load / 0.045).clamp(0.0, 1.0);
                    if f > 0.02 {
                        // three overlapping domes across the blade, heaped toward the back plate
                        let hgt = 0.04 + 0.16 * f;
                        let c = blade + fwd * (-0.16 + 0.12 * f.sqrt()) + Vec3::Y * 0.012;
                        for (k, s) in [-0.15f32, 0.0, 0.15].into_iter().enumerate() {
                            let h = hgt * if k == 1 { 1.0 } else { 0.75 };
                            push_cyl(&mut op, c + right * s, c + right * s + Vec3::Y * h, 0.1 + 0.06 * f, 0.03, 10, m([0.93, 0.95, 0.98], M_RENDER));
                        }
                    }
                }
                4 => {
                    // push spreader: hopper on two wheels
                    let c = self.w.pos + fwd * 0.8 + Vec3::Y * 0.35;
                    push_cyl(&mut op, c - Vec3::Y * 0.15, c + Vec3::Y * 0.15, 0.08, 0.22, 14, m([0.2, 0.5, 0.25], M_PAINT));
                    for s in [-0.2f32, 0.2] {
                        push_cyl(&mut op, c - Vec3::Y * 0.2 + right * s - right * 0.03, c - Vec3::Y * 0.2 + right * s + right * 0.03, 0.13, 0.13, 12, m([0.08, 0.08, 0.08], M_RUBBER));
                        rod(&mut op, c + right * s * 0.8, hand + right * s * 0.8, 0.01, m([0.6, 0.6, 0.62], M_METAL));
                    }
                }
                5 => {
                    // leaf rake: fan of tines
                    let head = self.w.pos + fwd * 1.3 + Vec3::Y * 0.03;
                    rod(&mut op, head + Vec3::Y * 0.02, hand, 0.013, m([0.5, 0.35, 0.18], M_WOOD));
                    for k in 0..11 {
                        let a = (k as f32 / 10.0 - 0.5) * 1.1;
                        let d = (fwd * a.cos() + right * a.sin()).normalize();
                        rod(&mut op, head - fwd * 0.05, head - fwd * 0.05 + d * 0.32, 0.004, m([0.15, 0.4, 0.15], M_PAINT));
                    }
                }
                _ => crate::props::tool_in_hand(&mut op, &self.w, hand, look, right, up),
            }
            if self.w.tool == 1 {
                let hc = m(if self.w.hose.kinked { [0.9, 0.3, 0.1] } else { [0.85, 0.65, 0.05] }, M_RUBBER);
                for pair in self.w.hose.p.windows(2) {
                    if pair[0].distance(eye) < 40.0 {
                        rod(&mut op, pair[0] + Vec3::Y * 0.012, pair[1] + Vec3::Y * 0.012, 0.012, hc);
                    }
                }
            }
        }
        // the butterfly: two pairs of wings on a dark body, beating in flight, opening and closing slowly at rest
        let fly = &self.w.x.life.fly;
        if fly.here() && fly.p.distance(eye) < 40.0 {
            let h = Vec3::new(fly.v.x, 0.0, fly.v.z).normalize_or(Vec3::new((fly.t * 0.3).cos(), 0.0, (fly.t * 0.3).sin()));
            let side = h.cross(Vec3::Y);
            let resting = fly.v.length_squared() < 1e-4;
            let flap = if resting { 0.55 + 0.45 * (fly.t * 1.6).sin() } else { (fly.t * 52.0).sin() * 1.1 + 0.2 };
            let body = fly.p;
            crate::props::blob(&mut op, body, Vec3::new(0.006, 0.006, 0.006) + h.abs() * 0.012, m([0.08, 0.06, 0.05], M_RUBBER));
            for sg in [1.0f32, -1.0] {
                // rotate the wing plane about the body axis: up at +flap, level at 0
                let out = (side * sg * flap.cos() + Vec3::Y * flap.sin()).normalize();
                let (fore, hind) = (m([0.93, 0.42, 0.08], M_TRIM), m([0.75, 0.3, 0.06], M_TRIM));
                for (a, b, c, d, col) in [
                    (body + h * 0.004, body + h * 0.02, body + h * 0.03 + out * 0.045, body + out * 0.05, fore),
                    (body - h * 0.002, body + out * 0.038, body - h * 0.03 + out * 0.03, body - h * 0.018, hind),
                ] {
                    let n = (b - a).cross(d - a).normalize_or(Vec3::Y);
                    for (q, nn) in [(a, n), (b, n), (c, n), (a, n), (c, n), (d, n), (a, -n), (c, -n), (b, -n), (a, -n), (d, -n), (c, -n)] {
                        op.push(V { p: q.to_array(), n: nn.to_array(), c: col });
                    }
                }
                // a dark tip on the forewing
                let tip = body + h * 0.028 + out * 0.045;
                crate::props::blob(&mut op, tip, Vec3::splat(0.006), m([0.1, 0.07, 0.05], M_RUBBER));
            }
        }
        let mut debris: Vec<&crate::env::Debris> = self.w.env.debris.iter().collect();
        debris.extend(self.w.env.held.as_ref());
        for d in debris {
            let (a, b) = debris_mesh_pos(d);
            match d.kind {
                2 => {
                    let dir = (b - a).normalize_or(Vec3::X);
                    push_box(&mut op, (a + b) * 0.5 + Vec3::Y * 0.01, [dir * d.len * 0.5, dir.cross(Vec3::Y) * 0.13, Vec3::Y * 0.01], m([0.55, 0.25, 0.15], M_ROOF));
                }
                3 => push_cyl(&mut op, a + Vec3::Y * 0.25, b + Vec3::Y * 0.12, 0.25, 0.1, 10, m([0.35, 0.27, 0.2], M_BARK)),
                k => push_cyl(&mut op, a + Vec3::Y * 0.03, b + Vec3::Y * 0.02, if k == 1 { 0.04 } else { 0.012 }, 0.008, 5, m([0.3, 0.22, 0.15], M_BARK)),
            }
        }
        // spray: water sheet, jets, splash droplets and mist
        let soap = self.w.nozzle == NZ_SOAP || self.w.chem == CH_DETERGENT;
        for (i, s) in sprays.iter().enumerate() {
            push_line(&mut bl, s.from, s.to, eye, if soap { 0.01 } else { 0.0025 }, if soap { [0.95, 0.95, 0.95, 0.3] } else { [0.85, 0.9, 1.0, 0.35] });
            if let Some(n) = sprays.get(i + 1) {
                let nrm = (s.to - s.from).cross(n.to - s.from).normalize_or_zero().to_array();
                for q in [s.from, s.to, n.to] {
                    bl.push(V { p: q.to_array(), n: nrm, c: [0.85, 0.9, 1.0, 0.1] });
                }
            }
            if i % 3 == 0 && self.parts.len() < 2500 {
                let d = (s.to - s.from).normalize_or_zero();
                for _ in 0..1 {
                    let v = (-d * 0.4 + Vec3::Y * 0.7 + self.rvec() * 0.8) * (1.5 + self.rnd() * 2.5);
                    let max = 0.4 + self.rnd() * 0.5;
                    self.parts.push(Part { p: s.to, v, life: 0.0, max, mist: false });
                }
                let v = self.rvec() * 0.4 + Vec3::Y * 0.25;
                let max = 0.8 + self.rnd() * 0.8;
                if self.rnd() > 0.5 { continue; }
                let p = s.to + self.rvec() * 0.05;
                self.parts.push(Part { p, v, life: 0.0, max, mist: true });
            }
        }
        if hr.rain > 0.1 && !snowing && self.parts.len() < 3000 {
            for _ in 0..((hr.rain * 3.0) as usize).min(30) {
                let p = eye + Vec3::new((self.rnd() - 0.5) * 16.0, 0.0, (self.rnd() - 0.5) * 16.0);
                let p = Vec3::new(p.x, 0.02, p.z);
                for _ in 0..3 {
                    let v = self.rvec() * 0.6 + Vec3::Y * 1.3;
                    self.parts.push(Part { p, v, life: 0.0, max: 0.25, mist: false });
                }
            }
        }
        self.parts.retain_mut(|q| {
            q.life += dt;
            if q.mist {
                q.v *= 1.0 - 2.0 * dt;
                q.v.y += 0.1 * dt;
            } else {
                q.v.y -= 9.8 * dt;
                q.v *= 1.0 - 0.6 * dt; // air drag
            }
            q.p += q.v * dt;
            if !q.mist && q.p.y < 0.0 && q.v.y < -0.8 {
                // splash back up with most energy lost
                q.p.y = 0.0;
                q.v = Vec3::new(q.v.x * 0.5, -q.v.y * 0.3, q.v.z * 0.5);
            }
            q.life < q.max && q.p.y > -0.02
        });
        for q in &self.parts {
            let fade = 1.0 - q.life / q.max;
            if q.mist {
                push_billboard(&mut bl, q.p, 0.08 + q.life * 0.4, right, up, [0.92, 0.94, 0.97, 0.05 * fade]);
            } else {
                push_line(&mut bl, q.p, q.p - q.v * 0.012, eye, 0.002, [0.85, 0.9, 1.0, 0.5 * fade]);
            }
        }
        if hr.rain > 0.05 {
            let n = ((hr.rain * 500.0) as i64).clamp(100, 2200);
            let wind = Vec3::new(wx, 0.0, wz) * hr.wind / 3.6 * 0.6; // m/s drift
            const BOX: f32 = 28.0;
            const H: f32 = 14.0;
            for k in 0..n {
                let (a, b, c, d) = (rand01(1, k, 0), rand01(2, k, 0), rand01(3, k, 0), rand01(4, k, 0));
                // the drop lattice is fixed in the world (wraps around the player) so you walk through the rain
                let wx = (a * BOX - eye.x).rem_euclid(BOX) - BOX * 0.5 + eye.x;
                let wz = (b * BOX - eye.z).rem_euclid(BOX) - BOX * 0.5 + eye.z;
                if hail {
                    // hailstones: small white pellets falling fast, bouncing off the ground
                    let v = 14.0 + d * 8.0;
                    let y = eye.y + 10.0 - (c * H + self.time * v).rem_euclid(H);
                    let p = Vec3::new(wx, y.abs(), wz);
                    let dist = p.distance(eye);
                    if k % 3 == 0 && dist < 14.0 {
                        push_billboard(&mut bl, p, 0.005 + d * 0.006, right, up, [0.95, 0.97, 1.0, 0.9 * (1.0 - dist / 14.0)]);
                    }
                } else if snowing {
                    let fall = 0.8 + d * 0.6;
                    let y = eye.y + 10.0 - (c * H + self.time * fall).rem_euclid(H);
                    let flutter = Vec3::new((self.time * (1.3 + d) + k as f32).sin(), 0.0, (self.time * (1.1 + c) + k as f32 * 0.7).cos()) * 0.35;
                    let p = Vec3::new(wx, y, wz) + flutter + wind * 0.3 * (self.time % 10.0);
                    let dist = p.distance(eye);
                    if dist < 18.0 {
                        push_billboard(&mut bl, p, 0.012 + d * 0.012, right, up, [1.0, 1.0, 1.0, 0.95 * (1.0 - dist / 18.0)]);
                    }
                } else {
                    // terminal velocity ~4-9 m/s depending on drop size; streak = motion blur over ~2 frames
                    let v = 4.5 + d * 4.5;
                    let y = eye.y + 10.0 - (c * H + self.time * v).rem_euclid(H);
                    let p = Vec3::new(wx, y, wz);
                    let dist = p.distance(eye);
                    if dist > 16.0 || y < 0.0 {
                        continue;
                    }
                    let vel = Vec3::new(wind.x, -v, wind.z);
                    let len = 0.035 + v * 0.028;
                    push_streak(&mut bl, p, p + vel.normalize() * len, eye, 0.0012 + d * 0.0012, [0.8, 0.85, 0.9, 0.42 * (1.0 - dist / 16.0)]);
                }
            }
        }
        // the living lot: slowly-changing props are rebuilt twice a second, animated ones every frame
        self.props_t += dt;
        let fresh = self.props_t > 0.5;
        if fresh {
            self.props_t = 0.0;
            self.props.clear();
            let opaque = crate::props::world_props(&self.w, &mut self.props);
            self.gpu.props_opaque = opaque as u32;
            let mut crops = Vec::new();
            let groups = crate::props::crops(&self.w, eye, self.gpu.quality, &mut crops);
            self.gpu.set_crops(&crops, groups);
        }
        crate::props::live_props(&self.w, &mut op);
        let dog = self.w.x.life.dog.as_ref().map(|d| (crate::props::dog_pose(d), eye.distance(Vec3::new(d.x, 0.4, d.z))));
        self.gpu.set_dog(dog.as_ref().map(|(u, dist)| (u, *dist)));
        self.effects(&mut bl, dt, eye, right, up, hr.wind);
        self.gpu.draw(&u, &post, [c0.to_cols_array_2d(), c1.to_cols_array_2d()], &op, &bl, std::mem::take(&mut self.photo), nozzle, fresh.then_some(self.props.as_slice()));
    }

    /// HUD state for the DOM, ~10 Hz.
    pub fn hud(&mut self) -> String {
        let w = &mut self.w;
        let h = w.hour();
        let sky = if h.rain > 0.1 && h.t < 0.5 { "Snow" } else if h.rain > 4.0 { "Heavy rain" } else if h.rain > 0.5 { "Rain" } else if h.rain > 0.05 { "Drizzle" } else if h.cloud > 0.7 { "Overcast" } else if h.cloud > 0.35 { "Partly cloudy" } else { "Clear" };
        let ff = w.ff.map(|(t, _)| ((w.game_min - self.ff_from) / (t - self.ff_from).max(1.0)).clamp(0.0, 1.0));
        let v = json!({
            "date": w.date_string(), "season": w.season(), "temp": h.t, "sky": sky, "wind": h.wind,
            "alerts": w.weather.warnings(w.game_min, w.dry_days),
            "tool": TOOLS[w.tool as usize], "tool_id": w.tool, "nozzle": NOZZLES[w.nozzle].0, "mow_h": w.mow_h, "battery": w.battery,
            "unit": UNITS[w.unit].name, "attach": ATTACH[w.attach], "chem": CHEMICALS[w.chem as usize], "fuel": w.fuel, "gas": UNITS[w.unit].gas,
            "spray_p": if w.spraying.is_some() { w.spray_p } else { 0.0 }, "spray_dist": w.spray_dist, "spray_mat": w.spraying.map(|s| SURFS[s].mat),
            "mail": w.env.mail.iter().filter(|m| !m.read).count(), "power": w.power(), "kinked": w.hose.kinked, "overlay": w.overlay,
            "hose": w.hose.p.first().zip(w.hose.p.last()).map_or(0.0, |(a, b)| a.distance(*b)), "inspect": w.inspect_txt, "prompt": w.prompt,
            "spraying": w.spraying.map(|s| json!([SURFS[s].name, w.clean_cache[s]])),
            "ff": ff, "briefing": std::mem::take(&mut w.briefing), "events": std::mem::take(&mut w.events),
            "hour": (w.game_min / 60.0).floor(), "game_min": w.game_min, "lat": w.lat, "lon": w.lon, "mode": w.mode,
            "pos": [w.pos.x, w.pos.z, w.yaw, w.pitch], "wet": w.wet, "busy": w.spraying.is_some() || w.last_mow.is_some(),
            "rain": h.rain, "tool_status": w.tool_status(), "owned": w.tool_owned(w.tool), "mower": w.x.mower, "mow_power": w.mower_def().power, "mow_load": w.x.mow_load,
            "mowing": w.tool == T_MOWER && w.last_mow.is_some(), "engine": w.x.engine_on, "sounds": std::mem::take(&mut w.x.sounds),
            "heat": w.x.life.heat, "money": w.x.eco.balance, "money_on": w.x.rules.money, "building": w.x.build, "sitting": w.x.sitting,
            "dog": w.x.life.dog.as_ref().map(|d| json!({"name": d.name, "state": crate::life::DOG_STATES[d.state as usize], "x": d.x, "z": d.z})),
            "radio": [w.x.life.radio_on as u8, w.x.life.radio_ch], "boxes": w.x.boxes.len(), "has_dog": w.x.life.dog.is_some(),
            "tools": (0..TOOLS.len()).map(|t| json!([TOOLS[t], w.tool_owned(t as u8)])).collect::<Vec<_>>(),
            "coach": w.x.coach.card, "dwell": w.dwell_text(),
            "spray_left": w.x.coach.spray_g.map(|g| ["dirt", "algae", "oil", "mineral"].iter().zip(g).filter(|(_, v)| *v > 0.1).map(|(n, _)| *n).collect::<Vec<_>>()),
            "camera_owned": w.x.eco.has("camera"), "fire": w.game_min < w.x.life.fire_lit_until, "riding": w.tool == T_MOWER && w.mower_def().ride,
        });
        v.to_string()
    }

    /// Phone apps: agenda, forecast, neighbour's eye, journal.
    pub fn phone(&mut self) -> String {
        self.w.refresh_chores();
        let w = &self.w;
        let hm = |t: f64| {
            let m = t.rem_euclid(1440.0) as u32;
            format!("{:02}:{:02}", m / 60, m % 60)
        };
        // next 12 hours for the weather app's strip
        let h0 = (w.game_min / 60.0).floor();
        let hourly: Vec<_> = (0..12)
            .map(|k| {
                let t = (h0 + k as f64) * 60.0;
                let h = w.weather.at(t + 1.0);
                json!({"h": hm(t), "t": h.t, "rain": h.rain, "cloud": h.cloud, "wind": h.wind, "snow": h.snowing(), "storm": h.code >= 95.0, "night": sun_dir(w.lat, t + 30.0).y < 0.0})
            })
            .collect();
        let now = w.hour();
        let eco_j = { let e = &w.x.eco; json!({"balance": e.balance, "on": w.x.rules.money, "ledger": e.ledger.iter().rev().take(30).collect::<Vec<_>>(),
                "orders": e.orders.iter().map(|o| json!([crate::economy::item(&o.id).map_or(o.id.clone(), |i| i.1.to_string()), o.qty, o.due_day])).collect::<Vec<_>>(),
                "market": e.market.iter().map(|l| json!([crate::economy::item(&l.id).map_or(l.id.clone(), |i| i.1.to_string()), l.price, l.until_day])).collect::<Vec<_>>(),
                "inv": e.inv.iter().filter(|i| i.1 > 0.0).collect::<Vec<_>>(), "rival": [e.rival.score, e.rival.relation, e.rival.wins as f32, e.rival.sign as u8 as f32]}) };
        let garden_j = { let g = &w.x.garden; json!({
                "beds": g.beds.iter().enumerate().map(|(k, b)| json!({"i": k, "name": b.name, "moist": b.moist, "weeds": b.weeds, "mulch": b.mulch, "n": b.n, "plants": g.plants.iter().filter(|p| p.bed as usize == k && p.stage < 7).map(|p| json!([crate::garden::SPECIES[p.sp as usize].name, crate::garden::STAGES[p.stage as usize], p.ripe, p.health, p.pest_kind])).collect::<Vec<_>>()})).collect::<Vec<_>>(),
                "gh": g.gh, "compost": g.compost, "produce": g.produce,
                "seeds": g.seeds.iter().map(|s| json!([crate::garden::SPECIES[s.0 as usize].name, s.1])).collect::<Vec<_>>(),
                "sprinklers": g.placed.iter().enumerate().filter(|(_, p)| p.id == "sprinkler").map(|(k, p)| json!([k, p.timer.0, p.timer.1, p.on])).collect::<Vec<_>>(),
                "robot": [w.x.eco.has("robot") as u8 as f64, w.x.robot_next], "trees": g.trees.iter().map(|t| json!([t.name, t.fruit, t.rot, t.dead && !t.felled])).collect::<Vec<_>>(),
            }) };
        let life_j = { let l = &w.x.life; json!({
                "dog": l.dog.as_ref().map(|d| json!({"name": d.name, "breed": crate::life::BREED, "state": crate::life::DOG_STATES[d.state as usize], "hunger": d.hunger, "thirst": d.thirst, "energy": d.energy, "bond": d.bond, "dirt": d.dirt, "mood": d.mood()})),
                "lights": l.lights.iter().map(|x| json!([x.name, x.broken, x.led])).collect::<Vec<_>>(), "breaker_off": w.x.breaker_off,
                "cook": l.cook, "logs": l.woodpile.logs.len(), "dry_logs": l.dry_logs(), "rounds": l.woodpile.rounds,
                "projects": l.projects.iter().map(|p| { let d = crate::life::PROJECTS.iter().find(|d| d.0 == p.kind); json!({"kind": p.kind, "name": d.map_or("", |d| d.1), "stage": p.stage, "stages": d.map_or(vec![], |d| d.2.iter().map(|s| json!([s.0, s.1, s.2.iter().map(|m| json!([crate::economy::item(m.0).map_or(m.0, |i| i.1), m.1])).collect::<Vec<_>>()])).collect::<Vec<_>>()), "cure": (p.cure_until - w.game_min).max(0.0) / 60.0}) }).collect::<Vec<_>>(),
                "drink_lock": w.game_min < l.drink_lock_until, "radio": [l.radio_on as u8, l.radio_ch],
            }) };
        let machines_j = w.x.machines.iter().map(|m| json!({"name": m.name, "hours": m.hours, "fuel_age": m.fuel_age, "symptoms": m.symptoms(), "parts": m.parts.iter().enumerate().map(|(k, p)| json!([p.name, p.cond, m.ops(k).iter().map(|o| *o as u8).collect::<Vec<_>>(), m.price(k)])).collect::<Vec<_>>()})).collect::<Vec<_>>();
        let story_j = { let st = &w.x.story; json!({
                "found": st.found.iter().map(|f| { let fd = &crate::story::FINDS[f.0 as usize]; json!({"i": f.0, "era": fd.era, "title": fd.title, "text": fd.text, "links": fd.links, "day": day_month(f.1)}) }).collect::<Vec<_>>(),
                "eras": crate::story::ERAS, "total": crate::story::FINDS.len(), "goals": st.goals, "ended": st.ended,
            }) };
        let lawn_j = { let s = &w.soil; let i = crate::soil::cell(w.pos.x, w.pos.z); json!({"here": i.map(|i| json!({"moist": s.moist[i], "n": s.n[i], "ph": s.ph[i], "comp": s.comp[i], "shade": s.shade[i], "weed": crate::soil::WEEDS[s.weed[i] as usize], "causes": s.diagnose(i, 0.0).iter().map(|c| crate::soil::CAUSE_NAMES[c.0 as usize]).collect::<Vec<_>>()})), "lab": s.lab.len()}) };
        let dow = ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"][((w.game_min / 1440.0).floor() as i64).rem_euclid(7) as usize]; // 1970-01-01 was a Thursday
        let today = (w.game_min / 1440.0).floor() as i64;
        let forecast: Vec<_> = (0..7)
            .filter_map(|d| {
                let (y, m, dd) = civil(today + d);
                let _ = y;
                w.weather.day_summary(today + d).map(|s| json!({"day": format!("{dd} {}", MONTHS[m as usize - 1]), "tmin": s.0, "tmax": s.1, "rain": s.2, "gust": s.3, "snow": s.4}))
            })
            .collect();
        let (score, mut items) = w.curb_appeal();
        items.sort_by(|a, b| a.1.total_cmp(&b.1));
        json!({
            "date": w.date_string(), "season": w.season(), "agenda": w.agenda(), "forecast": forecast,
            "curb": score, "items": items, "time": hm(w.game_min), "dow": dow,
            "now": json!({"t": now.t, "rain": now.rain, "cloud": now.cloud, "wind": now.wind, "rh": now.rh, "snow": now.snowing(), "storm": now.code >= 95.0, "night": sun_dir(w.lat, w.game_min).y < 0.0}),
            "hourly": hourly, "alerts": w.weather.warnings(w.game_min, w.dry_days),
            "eco": eco_j, "rules": w.x.rules, "tutorial": {"on": !w.x.coach.off, "guided": w.x.coach.guided, "seen": w.x.coach.seen}, "garden": garden_j, "life": life_j, "machines": machines_j, "story": story_j, "lawn": lawn_j,
            "chores": w.chores.iter().enumerate().map(|(i, c)| json!({"i": i, "text": c.text, "done": c.done.map(hm), "custom": c.custom})).collect::<Vec<_>>(), "journal": w.journal, "mode": w.mode, "clock": w.clock,
            "keep_running": w.keep_running, "log": w.log.iter().rev().take(40).collect::<Vec<_>>(),
            "mail": w.env.mail.iter().enumerate().rev().map(|(i, m)| json!({"i": i, "from": m.from, "subject": m.subject, "body": m.body, "read": m.read, "date": day_month(m.day)})).collect::<Vec<_>>(),
            "weather": json!({"enabled": w.weather.ov.enabled, "events": w.weather.ov.events.iter().map(|e| json!({"kind": e.kind, "name": EVENT_NAMES[e.kind as usize], "start_day": e.start_day, "days": e.days, "intensity": e.intensity, "date": day_month(e.start_day)})).collect::<Vec<_>>(), "names": EVENT_NAMES, "today": today, "modified": w.weather.modified}),
            "place": if w.city.is_empty() { CLIMATES[w.weather.preset].name.to_string() } else { w.city.clone() },
        })
        .to_string()
    }

    /// Small JSON header stored in front of the save body.
    pub fn header(&self) -> String {
        json!({"v": SAVE_VERSION, "mode": self.w.mode, "date": self.w.date_string(),
               "place": if self.w.city.is_empty() { CLIMATES[self.w.weather.preset].name.to_string() } else { self.w.city.clone() }})
        .to_string()
    }
    pub fn save(&self, real_ms: f64) -> Vec<u8> {
        self.w.save(real_ms)
    }
    pub fn saved_real_ms(bytes: &[u8]) -> f64 {
        World::saved_real_ms(bytes)
    }
    pub fn catch_up(&mut self, real_elapsed_ms: f64) {
        self.w.catch_up(real_elapsed_ms);
        if self.w.ff.is_some() {
            self.ff_from = self.w.game_min;
        }
    }
    /// Returns an error message, or "" when the time-lapse started.
    pub fn sleep(&mut self, wake_hour: f64) -> String {
        match self.w.sleep(wake_hour) {
            Ok(()) => {
                self.ff_from = self.w.game_min;
                String::new()
            }
            Err(e) => e,
        }
    }
    // ---------- milestone 3, 5–9 actions from the UI ----------
    pub fn shop_order(&mut self, id: &str, qty: u32) -> String {
        let day = (self.w.game_min / 1440.0).floor() as i64;
        let rules = self.w.x.rules.clone();
        match self.w.x.eco.order(&rules, day, id, qty.max(1)) {
            Ok(()) => "Ordered: arrives on the driveway tomorrow morning".into(),
            Err(e) => e,
        }
    }
    pub fn shop_seeds(&mut self, sp: usize, qty: u32) -> String {
        let Some(s) = crate::garden::SPECIES.get(sp) else { return "Unknown seeds".into() };
        if s.seed_price <= 0.0 {
            return "Not for sale".into();
        }
        let day = (self.w.game_min / 1440.0).floor() as i64;
        let rules = self.w.x.rules.clone();
        if !self.w.x.eco.pay(&rules, day, &format!("Seeds: {}", s.name), s.seed_price * qty.max(1) as f32) {
            return "Not enough money".into();
        }
        self.w.x.eco.orders.push(crate::economy::Order { id: format!("seed:{sp}"), qty: qty.max(1), due_day: day + 1, used: None });
        format!("{} seeds ordered", s.name)
    }
    pub fn shop_catalogue(&self) -> String {
        json!({"items": crate::economy::CATALOGUE.iter().filter(|c| c.0 != "metal_detector").map(|c| json!([c.0, c.1, c.2, c.3 * self.w.x.rules.price_mult(), self.w.x.eco.count(c.0)])).collect::<Vec<_>>(),
               "seeds": crate::garden::SPECIES.iter().enumerate().filter(|(_, s)| s.seed_price > 0.0).map(|(k, s)| json!([k, s.name, s.seed_price, format!("{:?} · sow {}{}", s.kind, sow_months(s.sow), if s.frost >= 0.0 { " · tender" } else { "" })])).collect::<Vec<_>>()}).to_string()
    }
    pub fn buy_used(&mut self, k: usize) -> String {
        let day = (self.w.game_min / 1440.0).floor() as i64;
        let rules = self.w.x.rules.clone();
        match self.w.x.eco.buy_used(&rules, day, k) {
            Ok(_) => "Bought — it arrives tomorrow. Second-hand: check it over at the bench".into(),
            Err(e) => e,
        }
    }
    pub fn set_rules(&mut self, preset: i32, money: bool, appeal: bool, neglect: bool, fines: bool, auto_return: bool) {
        let mut r = if preset >= 0 { crate::economy::Rules::preset(preset as u8) } else { self.w.x.rules.clone() };
        if preset < 0 {
            (r.money, r.appeal, r.neglect, r.fines, r.auto_return) = (money, appeal, neglect, fines, auto_return);
        }
        self.w.x.rules = r;
    }
    pub fn build_select(&mut self, id: &str) {
        self.w.x.build = if id.is_empty() { None } else { Some(id.to_string()) };
    }
    pub fn start_project(&mut self, kind: &str) -> String {
        self.w.start_project(kind)
    }
    pub fn drink(&mut self, k: usize) -> String {
        self.w.drink(k)
    }
    pub fn bench_op(&mut self, m: usize, part: usize, op: usize) -> String {
        self.w.bench_op(m, part, op)
    }
    pub fn bench_misc(&mut self, m: usize, what: &str) -> String {
        let Some(mc) = self.w.x.machines.get_mut(m) else { return String::new() };
        match what {
            "stabiliser" => {
                if self.w.x.eco.take("stabiliser", 0.1) {
                    mc.stabiliser = true;
                    "Fuel stabiliser added".into()
                } else {
                    "No stabiliser — buy a bottle".into()
                }
            }
            "drain" => {
                mc.fuel_age = 0.0;
                mc.winterised = true;
                "Fuel drained, cylinder fogged: winterised".into()
            }
            "refuel" => {
                if self.w.x.eco.take("fuel", 0.2) {
                    mc.fuel_age = 0.0;
                    mc.winterised = false;
                    self.w.fuel = 1.0;
                    "Fresh fuel in".into()
                } else {
                    "No petrol — buy a can".into()
                }
            }
            _ => String::new(),
        }
    }
    /// Tutorial: `guided` starts the guided first day (a new game); tips stay on either way.
    pub fn coach_start(&mut self, guided: bool) {
        let c = &mut self.w.x.coach;
        c.off = false;
        c.guided = guided as u8;
        // a tip the world earned while the lot was loading goes back in the queue: the tutorial comes first
        if let Some(k) = c.card.take().filter(|k| k.step == 0 && guided) {
            c.seen.retain(|s| *s != k.key);
        }
    }
    /// Tips on/off (Settings). Off also ends the guided day.
    pub fn coach_set(&mut self, on: bool) {
        self.w.x.coach.off = !on;
        if !on {
            self.w.x.coach.guided = 0;
            self.w.x.coach.card = None;
        }
    }
    pub fn coach_skip(&mut self) {
        self.w.x.coach.guided = 0;
        self.w.x.coach.card = None;
    }
    /// Show every tip again from the start.
    pub fn coach_reset(&mut self) {
        self.w.x.coach.seen.clear();
        self.w.x.coach.off = false;
    }
    /// Something only the UI sees: "Chores" (app opened), "watch" (Q held), "Guide".
    pub fn coach_note(&mut self, what: &str) {
        self.w.x.coach.notes.push(what.into());
    }
    pub fn adopt_dog(&mut self, name: &str) {
        let n: String = name.trim().chars().take(20).collect();
        self.w.x.life.dog = Some(crate::game::new_dog(if n.is_empty() { "Biscuit" } else { &n }));
    }
    pub fn rename_dog(&mut self, name: &str) {
        let n: String = name.trim().chars().take(20).collect();
        if let (Some(d), false) = (self.w.x.life.dog.as_mut(), n.is_empty()) {
            d.name = n;
        }
    }
    pub fn throw_ball(&mut self) {
        let (look, _, _) = self.w.cam_basis();
        let dir = glam::Vec2::new(look.x, look.z).normalize_or_zero();
        let from = glam::Vec2::new(self.w.pos.x, self.w.pos.z);
        // a throw that would land on a building stops short of it, where the dog can reach it
        let land = (0..=24).rev().map(|k| from + dir * (k as f32 * 0.5)).find(|p| !crate::life::blocked(*p)).unwrap_or(from);
        if let Some(d) = self.w.x.life.dog.as_mut() {
            d.ball = Some((land.x.clamp(1.0, 134.0), land.y.clamp(1.0, 58.0)));
            d.bond = (d.bond + 0.03).min(1.0);
        }
    }
    pub fn set_radio(&mut self, on: bool, ch: u8) {
        self.w.x.life.radio_on = on;
        self.w.x.life.radio_ch = ch % crate::life::RADIO.len() as u8;
    }
    pub fn greenhouse(&mut self, what: &str, on: bool) {
        let gh = &mut self.w.x.garden.gh;
        match what {
            "vents" => gh.vents = on,
            "heater" if self.w.x.eco.has("gh_heater") => gh.heater = on,
            "auto" if self.w.x.eco.has("auto_vents") => gh.auto_vents = on,
            _ => {}
        }
    }
    pub fn sprinkler(&mut self, k: usize, hour: u8, minutes: u8, on: bool) {
        if let Some(p) = self.w.x.garden.placed.get_mut(k) {
            p.timer = (hour.min(23), minutes.min(240));
            p.on = on;
        }
    }
    pub fn robot_start(&mut self) {
        self.w.x.robot_next = self.w.game_min.max((self.w.game_min / 1440.0).floor() * 1440.0 + 20.0 * 60.0);
    }
    pub fn compost_spread(&mut self, bed: usize) -> String {
        // the heap's own compost first, then a bag of multipurpose from the shed
        let c = &mut self.w.x.garden.compost;
        let bag = c.done < 10.0;
        if bag && !self.w.x.eco.take("compost_bag", 1.0) {
            return "Not enough finished compost yet (or buy a bag of multipurpose compost)".into();
        }
        if !bag {
            c.done -= 10.0;
        }
        if let Some(b) = self.w.x.garden.beds.get_mut(bed) {
            b.om = (b.om + 0.1).min(1.0);
            b.n = (b.n + 0.15).min(1.0);
            b.mulch = (b.mulch + 0.5).min(1.0);
        }
        "Spread 10 kg of compost: more organic matter, fewer weeds".into()
    }
    pub fn mulch_bed(&mut self, bed: usize) -> String {
        if !self.w.x.eco.take("mulch", 1.0) {
            return "No bark mulch — order some".into();
        }
        if let Some(b) = self.w.x.garden.beds.get_mut(bed) {
            b.mulch = 1.0;
        }
        "Mulched".into()
    }
    pub fn protect_bed(&mut self, bed: usize, what: &str) -> String {
        let id = if what == "net" { "netting" } else { "bed_fence" };
        if !self.w.x.eco.take(id, 1.0) {
            return "Order netting or a rabbit fence first".into();
        }
        if let Some(b) = self.w.x.garden.beds.get_mut(bed) {
            if what == "net" { b.net = true } else { b.fence = true }
        }
        // the net keeps the birds off and the fence the rabbits out: what's already at the crop leaves
        let gone = if what == "net" { 4 } else { 5 };
        for p in self.w.x.garden.plants.iter_mut().filter(|p| p.bed as usize == bed && p.pest_kind == gone) {
            (p.pest, p.pest_kind) = (0.0, 0);
        }
        "Done".into()
    }
    pub fn refinish(&mut self, id: &str) -> String {
        let Some(def) = crate::life::REFINISH.iter().find(|r| r.0 == id) else { return String::new() };
        let clean = self.w.clean_cache[def.2];
        if clean < 85.0 {
            return format!("Wash it first: the {} is only {clean:.0}% clean", crate::wash::SURFS[def.2].name.to_lowercase());
        }
        if self.w.wet > 0.2 || self.w.hour().rain > 0.1 {
            return "It needs to be dry".into();
        }
        if !self.w.x.eco.take(def.3, 1.0) {
            return format!("Order {} first", crate::economy::item(def.3).map_or(def.3, |i| i.1));
        }
        let day = self.w.game_min as f32 / 1440.0;
        let s = &mut self.w.surfaces[def.2];
        for k in 0..s.seal.len() {
            s.seal[k] = day + 365.0;
            s.dmg[k] *= 0.3;
        }
        s.dirty = Some([0, 0, s.nu, s.nv]);
        format!("{} done: protected for a year (keep it dry for {:.0} day)", def.1, def.4)
    }
    /// Accessibility: head bob, colour-blind-safe overlay palette.
    pub fn set_access(&mut self, bob: bool, cb: bool) {
        self.bob = bob;
        self.cb = cb;
    }
    /// Camera viewfinder: vertical fov (°), exposure (stops), focus distance (m), aperture strength (0 = deep focus).
    pub fn set_camera(&mut self, on: bool, fov: f32, ev: f32, focus: f32, aperture: f32) {
        self.cam = on.then_some([fov.clamp(8.0, 100.0), ev.clamp(-3.0, 3.0), focus.max(0.3), aperture.clamp(0.0, 30.0)]);
        self.w.x.camera_mode = on;
    }
    /// Distance to whatever is under the crosshair (for tap-to-focus).
    pub fn focus_distance(&self) -> f32 {
        let (eye, look) = (self.w.eye(), self.w.look_dir());
        self.w.raycast(eye, look, 400.0).map_or(50.0, |h| h.0)
    }
    /// To-do app: custom items are added, ticked and removed by hand; game chores only cross themselves off.
    pub fn chore_add(&mut self, text: &str) {
        let t: String = text.trim().chars().take(80).collect();
        if !t.is_empty() {
            let now = self.w.game_min;
            self.w.chores.push(Chore { key: format!("custom:{now}"), text: t, added: now, done: None, custom: true });
        }
    }
    pub fn chore_toggle(&mut self, i: usize) {
        let now = self.w.game_min;
        if let Some(c) = self.w.chores.get_mut(i).filter(|c| c.custom) {
            c.done = if c.done.is_some() { None } else { Some(now) };
        }
    }
    pub fn chore_remove(&mut self, i: usize) {
        if self.w.chores.get(i).is_some_and(|c| c.custom || c.done.is_some()) {
            self.w.chores.remove(i);
        }
    }
    pub fn mail_read(&mut self, i: usize) {
        if let Some(m) = self.w.env.mail.get_mut(i) {
            m.read = true;
        }
    }
    /// Weather overrides (Settings → Weather): {enabled: [bool; 8], events: [{kind, start_day, days, intensity}]}
    /// or a challenge preset name. In Realistic mode any manual event marks the save "modified".
    pub fn set_weather_overrides(&mut self, json_or_preset: &str) -> String {
        #[derive(Deserialize)]
        struct Ov {
            enabled: [bool; 8],
            events: Vec<ManualEvent>,
        }
        let today = self.w.day();
        if let Some(ev) = challenge(json_or_preset, today) {
            self.w.weather.ov.events = ev;
        } else {
            match serde_json::from_str::<Ov>(json_or_preset) {
                Ok(o) => {
                    self.w.weather.ov.enabled = o.enabled;
                    self.w.weather.ov.events = o.events.into_iter().map(|mut e| {
                        e.kind = e.kind.min(7);
                        e.days = e.days.clamp(0.04, 60.0);
                        e.intensity = e.intensity.clamp(0.0, 1.0);
                        e
                    }).collect();
                }
                Err(e) => return e.to_string(),
            }
        }
        if self.w.mode == 0 && !self.w.weather.ov.events.is_empty() {
            self.w.weather.modified = true;
        }
        self.w.refresh_weather();
        String::new()
    }
    /// Open-Meteo hourly data, 10 floats per hour: t, precip, rh, cloud, wind, gust, et0, wind dir, soil t, weather code.
    pub fn set_weather(&mut self, start_hour: f64, data: &[f32]) {
        self.w.weather.set_real(start_hour as i64, data);
    }
    /// Photo mode: capture the next frame; poll `photo_take` for RGBA pixels at canvas size.
    pub fn photo(&mut self) {
        self.photo = true;
    }
    pub fn photo_take(&mut self) -> Option<Vec<u8>> {
        self.gpu.photo.borrow_mut().take()
    }
    /// Dev hook: place the camera and set the hour of day (photo setups, automated checks).
    pub fn dev_pose(&mut self, x: f32, z: f32, yaw: f32, pitch: f32, hour: f64) {
        self.w.pos = glam::Vec3::new(x, 0.0, z);
        (self.w.yaw, self.w.pitch) = (yaw, pitch);
        if hour >= 0.0 {
            let t = (self.w.game_min / 1440.0).floor() * 1440.0 + hour * 60.0;
            if t > self.w.game_min && t - self.w.game_min < 1440.0 {
                self.w.advance_to(t, 10.0); // run the steps so wetness/growth follow
            } else {
                self.w.game_min = t;
                self.w.next_step = (t / 10.0).floor() * 10.0 + 10.0;
                self.w.refresh_weather();
            }
        }
    }
    /// The dog's mesh and textures, fetched and decoded by the worker (square RGBA8 images).
    pub fn set_dog_assets(&mut self, bin: &[u8], albedo: &[u8], normal: &[u8], size: u32) {
        self.gpu.set_dog_assets(bin, albedo, normal, size);
    }
    /// The house's mesh and texture atlases (tools/housebake), fetched and decoded by the worker.
    pub fn set_house_assets(&mut self, bin: &[u8], albedo: &[u8], normal: &[u8], size: u32) {
        self.gpu.set_house_assets(bin, albedo, normal, size);
    }
    /// The car's mesh and texture arrays (tools/carbake), fetched and decoded by the worker.
    pub fn set_car_assets(&mut self, bin: &[u8], albedo: &[u8], normal: &[u8], size: u32) {
        self.gpu.set_car_assets(bin, albedo, normal, size);
    }
    /// Dev: put the butterfly at (x, z) (x < 0: leave it), and read where it is: [x, y, z, seconds left].
    pub fn dev_fly(&mut self, x: f32, z: f32) -> Vec<f32> {
        let f = &mut self.w.x.life.fly;
        if x >= 0.0 {
            f.p = Vec3::new(x, 1.0, z);
            f.life = f.life.max(120.0);
        }
        vec![f.p.x, f.p.y, f.p.z, f.life]
    }
    /// Dev: place and pose the dog (photos and checks). state indexes life::DOG_STATES.
    /// `to` (optional [x, z]) sends it walking there, for watching the gait.
    pub fn dev_dog(&mut self, x: f32, z: f32, yaw: f32, state: u8, to: Option<Vec<f32>>) {
        if let Some(d) = self.w.x.life.dog.as_mut() {
            let t = to.filter(|t| t.len() == 2).map_or((x, z), |t| (t[0], t[1]));
            (d.x, d.z, d.yaw, d.state, d.target, d.state_t) = (x, z, yaw, state, t, 1e9);
        }
    }
    /// Graphics quality tier: 0 low, 1 medium (iGPU default), 2 high.
    pub fn set_quality(&mut self, q: u32) {
        self.gpu.set_quality(q);
    }
    /// Ground textures (tools/groundbake): two square RGBA layers, lawn and gravel, height in alpha.
    pub fn set_ground_textures(&mut self, lawn: &[u8], gravel: &[u8], size: u32) {
        self.gpu.set_ground(&[lawn, gravel], size);
    }
    /// Dev: the sun's direction [x, y, z] (aim the camera at it in checks).
    pub fn dev_sun(&self) -> Vec<f32> {
        crate::sim::sun_dir(self.w.lat, self.w.game_min).to_array().to_vec()
    }
    /// Dev benchmark: run `hours` of the simulation in its normal 10-minute steps, back to back; returns ms taken.
    /// A fixed world (seed 7, a set-climate 10 May), so builds compare like for like.
    pub fn dev_bench(&mut self, hours: f64) -> f64 {
        let mut w = crate::sim::World::new(crate::sim::NewGame { seed: 7, mode: 1, preset: 0, lat: 52.0, lon: 0.0, city: String::new(), start_min: ((20089 + 129) * 1440 + 9 * 60) as f64 });
        let t0 = js_sys::Date::now();
        let t = w.game_min + hours * 60.0;
        w.advance_to(t, 10.0);
        js_sys::Date::now() - t0
    }
    /// Dev: skip render passes (bit mask, see Gpu::skip) for A/B profiling.
    pub fn dev_skip(&mut self, mask: u32) {
        self.gpu.skip = mask;
    }
    /// Dev: last GPU pass timings in ms (needs timestamp-query), as JSON {pass: ms}.
    pub fn gpu_times(&self) -> String {
        let t = self.gpu.prof_ms.borrow();
        let m: serde_json::Map<String, serde_json::Value> = PROF_NAMES.iter().zip(t.iter()).map(|(k, v)| (k.to_string(), json!((v * 100.0).round() / 100.0))).collect();
        serde_json::Value::Object(m).to_string()
    }
    /// Dev: water on a surface: [film mm summed, wet cells, mean pore saturation, active].
    pub fn dev_water(&self, si: usize) -> String {
        let w = &self.w.surfaces[si.min(SURFS.len() - 1)].water;
        let n = w.depth.len() as f32;
        json!([w.depth.iter().sum::<f32>(), w.depth.iter().filter(|&&d| d > 0.01).count(), w.damp.iter().sum::<f32>() / n, w.active]).to_string()
    }
    /// Dev: last nozzle-view samples [si, u, v, t, cos, ang].
    pub fn dev_nozzle(&self) -> String {
        json!(self.w.nozzle_samples.iter().map(|s| [s.si as f32, s.u, s.v, s.t, s.cos, s.ang]).collect::<Vec<_>>()).to_string()
    }
    pub fn set_fov(&mut self, deg: f32) {
        self.fov = deg.clamp(70.0, 110.0);
    }
    pub fn set_clock(&mut self, speed: f32, keep_running: bool) {
        if self.w.mode == 1 {
            self.w.clock = speed.clamp(1.0, 60.0);
            self.w.keep_running = keep_running;
        }
    }
}

/// A sowing window (days of the year) as months: "Apr–May".
fn sow_months(w: (u16, u16)) -> String {
    const M: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let m = |d: u16| M[((d.max(1) - 1) as f32 / 30.44) as usize % 12];
    format!("{}–{}", m(w.0), m(w.1))
}
