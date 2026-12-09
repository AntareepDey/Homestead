//! Weather: hourly state from Open-Meteo (Realistic) or a Richardson-style generator (Set),
//! with the manual event calendar, per-event toggles and challenge presets layered on top.
use crate::sim::{day_of_year, hash, sun_dir};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Copy, Default, Debug, PartialEq)]
pub struct Hour {
    pub t: f32,      // air temperature °C
    pub rain: f32,   // precipitation mm/h (snow when t < 0.5)
    pub rh: f32,     // relative humidity 0-1
    pub cloud: f32,  // 0-1
    pub wind: f32,   // km/h
    pub gust: f32,   // km/h
    pub et0: f32,    // reference evapotranspiration mm/h
    pub wdir: f32,   // wind direction, degrees the wind comes FROM (meteorological)
    pub soil_t: f32, // soil temperature at the surface °C
    pub code: f32,   // WMO weather code (95 thunderstorm, 96/99 hail, 71-77 snow ...)
}
impl Hour {
    pub fn snowing(&self) -> bool {
        self.rain > 0.05 && self.t < 0.5
    }
    pub fn hail(&self) -> bool {
        self.code >= 95.5
    }
    /// Unit vector the wind blows toward, in world x (east) / z (south).
    pub fn wind_vec(&self) -> (f32, f32) {
        let to = (self.wdir + 180.0).to_radians();
        (to.sin(), -to.cos())
    }
}
/// Hour layout before save version 2.
#[derive(Serialize, Deserialize, Clone, Copy, Default)]
pub struct HourV1 {
    pub t: f32,
    pub rain: f32,
    pub rh: f32,
    pub cloud: f32,
    pub wind: f32,
    pub gust: f32,
    pub et0: f32,
}

pub struct Climate {
    pub name: &'static str,
    pub lat: f32,
    mean: f32,
    amp: f32,
    diurnal: f32,
    p01: f32,
    p11: f32,
    wet_mm: f32,
    pub heat: f32,
    season_s: f32,
    season_peak: f32,
    prevailing: f32,
    pub coastal: bool,
}
pub const CLIMATES: [Climate; 5] = [
    Climate { name: "Temperate oceanic", lat: 51., mean: 10.5, amp: 7., diurnal: 8., p01: 0.35, p11: 0.65, wet_mm: 6., heat: 28., season_s: 0.15, season_peak: 330., prevailing: 240., coastal: false },
    Climate { name: "Humid continental", lat: 42., mean: 9., amp: 14., diurnal: 10., p01: 0.3, p11: 0.55, wet_mm: 8., heat: 32., season_s: 0.1, season_peak: 170., prevailing: 270., coastal: false },
    Climate { name: "Mediterranean", lat: 38., mean: 17., amp: 8., diurnal: 11., p01: 0.18, p11: 0.5, wet_mm: 9., heat: 35., season_s: 0.85, season_peak: 15., prevailing: 315., coastal: false },
    Climate { name: "Semi-arid", lat: 35., mean: 16., amp: 10., diurnal: 15., p01: 0.08, p11: 0.35, wet_mm: 7., heat: 37., season_s: 0.3, season_peak: 200., prevailing: 250., coastal: false },
    Climate { name: "Subtropical", lat: 27., mean: 22., amp: 6., diurnal: 8., p01: 0.3, p11: 0.6, wet_mm: 14., heat: 34., season_s: 0.4, season_peak: 200., prevailing: 120., coastal: true },
];

// ---------- events ----------
pub const EV_HEAT: u8 = 0;
pub const EV_DROUGHT: u8 = 1;
pub const EV_STORM: u8 = 2;
pub const EV_HURRICANE: u8 = 3;
pub const EV_RAIN: u8 = 4;
pub const EV_SNOW: u8 = 5;
pub const EV_FROST: u8 = 6;
pub const EV_HAIL: u8 = 7;
pub const EVENT_NAMES: [&str; 8] = ["Heatwave", "Drought", "Storm", "Hurricane", "Heavy rain", "Snowstorm", "Frost", "Hail"];

/// A player-scheduled event (Settings → Weather → Manual), or part of a challenge preset.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct ManualEvent {
    pub kind: u8,
    pub start_day: i64, // absolute day number
    pub days: f32,
    pub intensity: f32, // 0-1
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Overrides {
    pub events: Vec<ManualEvent>,
    /// per-event switches: false = that event type never happens
    pub enabled: [bool; 8],
}
impl Default for Overrides {
    fn default() -> Self {
        Overrides { events: vec![], enabled: [true; 8] }
    }
}

/// Challenge presets from the doc, relative to `today`.
pub fn challenge(name: &str, today: i64) -> Option<Vec<ManualEvent>> {
    let e = |kind, d: i64, days, intensity| ManualEvent { kind, start_day: today + d, days, intensity };
    Some(match name {
        "Summer of drought" => vec![e(EV_DROUGHT, 0, 35.0, 1.0), e(EV_HEAT, 8, 5.0, 0.8), e(EV_HEAT, 22, 6.0, 1.0)],
        "The big freeze" => vec![e(EV_SNOW, 1, 3.0, 0.9), e(EV_FROST, 0, 14.0, 1.0), e(EV_SNOW, 8, 2.0, 0.6)],
        "Wet spring" => vec![e(EV_RAIN, 0, 2.0, 0.8), e(EV_RAIN, 5, 3.0, 1.0), e(EV_RAIN, 11, 2.0, 0.7), e(EV_HAIL, 14, 0.2, 0.7)],
        "Storm season" => vec![e(EV_STORM, 1, 1.0, 0.7), e(EV_STORM, 5, 1.5, 0.9), e(EV_HURRICANE, 10, 2.0, 1.0), e(EV_STORM, 15, 1.0, 0.6)],
        _ => return None,
    })
}
pub const CHALLENGES: [&str; 4] = ["Summer of drought", "The big freeze", "Wet spring", "Storm season"];

#[derive(Serialize, Deserialize, Clone)]
pub struct Weather {
    pub start_hour: i64, // always a multiple of 24
    /// base hourly data: generated, or real where Open-Meteo data arrived
    pub hours: Vec<Hour>,
    pub preset: usize,
    gen_wet: bool,
    gen_resid: f32,
    gen_rng: u64,
    pub ov: Overrides,
    /// true once manual events were layered over real data (save is "modified")
    pub modified: bool,
}

/// Weather layout before save version 2.
#[derive(Serialize, Deserialize, Clone)]
pub struct WeatherV1 {
    pub start_hour: i64,
    pub hours: Vec<HourV1>,
    pub preset: usize,
    gen_wet: bool,
    gen_resid: f32,
    gen_rng: u64,
}
impl From<WeatherV1> for Weather {
    fn from(o: WeatherV1) -> Self {
        let hours = o
            .hours
            .iter()
            .map(|h| Hour { t: h.t, rain: h.rain, rh: h.rh, cloud: h.cloud, wind: h.wind, gust: h.gust, et0: h.et0, wdir: CLIMATES[o.preset].prevailing, soil_t: h.t, code: code_for(h.t, h.rain, h.cloud, false, false) })
            .collect();
        Weather { start_hour: o.start_hour, hours, preset: o.preset, gen_wet: o.gen_wet, gen_resid: o.gen_resid, gen_rng: o.gen_rng, ov: Overrides::default(), modified: false }
    }
}

/// WMO code from the state, for generated hours.
pub fn code_for(t: f32, rain: f32, cloud: f32, storm: bool, hail: bool) -> f32 {
    if hail {
        96.0
    } else if storm && rain > 0.0 {
        95.0
    } else if rain > 0.05 && t < 0.5 {
        if rain > 2.0 { 75.0 } else { 73.0 }
    } else if rain > 4.0 {
        65.0
    } else if rain > 0.5 {
        61.0
    } else if rain > 0.05 {
        51.0
    } else if cloud > 0.85 {
        3.0
    } else if cloud > 0.5 {
        2.0
    } else if cloud > 0.2 {
        1.0
    } else {
        0.0
    }
}

struct Rng(u64);
impl Rng {
    fn f(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(1);
        (hash(self.0) >> 40) as f32 / 16_777_216.0
    }
    fn normal(&mut self) -> f32 {
        let (a, b) = (self.f().max(1e-7), self.f());
        (-2.0 * a.ln()).sqrt() * (std::f32::consts::TAU * b).cos()
    }
}

impl Weather {
    pub fn new(preset: usize, seed: u64, start_hour: i64) -> Self {
        Weather { start_hour: start_hour.div_euclid(24) * 24, hours: vec![], preset, gen_wet: false, gen_resid: 0., gen_rng: seed, ov: Overrides::default(), modified: false }
    }
    /// Richardson-style generator: Markov wet/dry day, seasonal temperature + AR(1), conditional wind/cloud.
    fn gen_day(&mut self, day: i64) {
        let c = &CLIMATES[self.preset];
        let mut r = Rng(self.gen_rng);
        let doy = day_of_year(day);
        let season = |peak: f32| (std::f32::consts::TAU * (doy - peak) / 365.0).cos();
        let p_wet = (if self.gen_wet { c.p11 } else { c.p01 }) * (1.0 + c.season_s * season(c.season_peak));
        self.gen_wet = r.f() < p_wet.clamp(0.0, 0.95);
        self.gen_resid = 0.7 * self.gen_resid + 2.2 * r.normal();
        let tmean = c.mean + c.amp * season(200.0) - if self.gen_wet { 1.5 } else { 0.0 } + self.gen_resid;
        let total = if self.gen_wet { -c.wet_mm * r.f().max(1e-4).ln() } else { 0.0 };
        let (rs, rl) = ((r.f() * 18.0) as usize, 3 + (r.f() * 6.0) as usize);
        let cloud = if self.gen_wet { 0.8 + 0.2 * r.f() } else { (0.3 + 0.3 * r.normal()).clamp(0.0, 1.0) };
        let storm = self.gen_wet && r.f() < 0.03;
        // hurricanes only in coastal / subtropical presets, late summer
        let hurricane = c.coastal && self.gen_wet && season(240.0) > 0.7 && r.f() < 0.01;
        // hail: convective summer afternoons
        let hail = self.gen_wet && tmean > 20.0 && r.f() < 0.06;
        let wind = (8.0 + 6.0 * r.f() + if self.gen_wet { 8.0 } else { 0.0 }) * if hurricane { 9.0 } else if storm { 3.5 } else { 1.0 };
        let wdir = (c.prevailing + 40.0 * r.normal()).rem_euclid(360.0);
        let lat = c.lat;
        for h in 0..24 {
            let t = tmean + 0.5 * c.diurnal * (std::f32::consts::TAU * (h as f32 - 15.0) / 24.0).cos();
            let mut rain = if h >= rs && h < rs + rl { total / rl as f32 } else { 0.0 };
            let hail_now = hail && (15..17).contains(&h);
            if hail_now {
                rain = rain.max(6.0);
            }
            if hurricane {
                rain = rain.max(12.0);
            }
            let el = sun_dir(lat, (day * 1440 + h as i64 * 60 + 30) as f64).y.max(0.0);
            self.hours.push(Hour {
                t,
                rain,
                rh: if self.gen_wet { 0.9 } else { (0.75 - 0.02 * (t - tmean)).clamp(0.3, 0.95) },
                cloud,
                wind,
                gust: wind * 1.6,
                et0: el * (0.05 + 0.02 * t.max(0.0)) * (1.0 - 0.6 * cloud),
                wdir,
                soil_t: tmean + 0.2 * c.diurnal * (std::f32::consts::TAU * (h as f32 - 17.0) / 24.0).cos(),
                code: code_for(t, rain, cloud, storm || hurricane, hail_now),
            });
        }
        self.gen_rng = r.0;
    }
    /// Keep the buffer covering [now - 3 days, until_hour).
    pub fn ensure(&mut self, now_hour: i64, until_hour: i64) {
        while self.start_hour + (self.hours.len() as i64) < until_hour {
            let day = (self.start_hour + self.hours.len() as i64) / 24;
            self.gen_day(day);
        }
        let old_days = ((now_hour - self.start_hour) / 24 - 3).max(0) as usize;
        if old_days > 0 {
            self.hours.drain(..old_days * 24);
            self.start_hour += old_days as i64 * 24;
        }
    }
    /// Base hour with manual events and per-event toggles applied.
    pub fn get(&self, i: usize) -> Hour {
        let mut h = self.hours[i.min(self.hours.len().saturating_sub(1))];
        let abs = self.start_hour + i as i64;
        let (day, hod) = (abs.div_euclid(24), abs.rem_euclid(24));
        let heat = CLIMATES[self.preset].heat;
        for e in &self.ov.events {
            let d = (abs - e.start_day * 24) as f32 / 24.0;
            if d < 0.0 || d >= e.days.max(0.04) || !self.ov.enabled[e.kind as usize] {
                continue;
            }
            let k = e.intensity.clamp(0.0, 1.0);
            match e.kind {
                EV_HEAT => {
                    h.t += 4.0 + 7.0 * k;
                    h.t = h.t.max(heat + 1.0 + 3.0 * k - if (6..18).contains(&hod) { 0.0 } else { 8.0 });
                    h.rain = 0.0;
                    h.cloud *= 0.3;
                    h.rh = (h.rh - 0.25).max(0.2);
                    h.et0 *= 2.0;
                }
                EV_DROUGHT => {
                    h.rain = 0.0;
                    h.cloud *= 0.5;
                    h.rh = (h.rh - 0.2).max(0.2);
                    h.t += 1.5 * k;
                    h.et0 *= 1.4;
                }
                EV_STORM => {
                    h.wind = h.wind.max(40.0 + 30.0 * k);
                    h.gust = h.gust.max(75.0 + 35.0 * k);
                    h.rain += 1.5 + 3.0 * k;
                    h.cloud = 1.0;
                }
                EV_HURRICANE => {
                    h.wind = h.wind.max(120.0 + 40.0 * k);
                    h.gust = h.gust.max(150.0 + 50.0 * k);
                    h.rain = h.rain.max(10.0 + 15.0 * k);
                    h.cloud = 1.0;
                }
                EV_RAIN => {
                    h.rain = h.rain.max(2.0 + 5.0 * k);
                    h.cloud = 1.0;
                    h.rh = 0.95;
                }
                EV_SNOW => {
                    h.t = h.t.min(-1.5 - 4.0 * k);
                    h.rain = h.rain.max(0.8 + 2.2 * k);
                    h.cloud = 1.0;
                    if k > 0.7 {
                        h.gust = h.gust.max(60.0 + 20.0 * k); // blizzard
                        h.wind = h.wind.max(35.0);
                    }
                }
                EV_FROST => {
                    if !(9..19).contains(&hod) {
                        h.t = h.t.min(-1.0 - 5.0 * k);
                        h.cloud *= 0.2;
                        h.rain = 0.0;
                    }
                }
                EV_HAIL => {
                    if (14..17).contains(&hod) || e.days < 0.5 {
                        h.code = 96.0;
                        h.rain = h.rain.max(6.0 + 6.0 * k);
                        h.gust = h.gust.max(45.0);
                        h.cloud = 1.0;
                    }
                }
                _ => {}
            }
            let _ = day;
            if e.kind != EV_HAIL {
                h.code = code_for(h.t, h.rain, h.cloud, e.kind == EV_STORM || e.kind == EV_HURRICANE, h.code >= 95.5);
            }
        }
        // per-event toggles also tame events that come from real data or the generator
        let en = self.ov.enabled;
        if !en[EV_HURRICANE as usize] {
            h.gust = h.gust.min(110.0);
            h.wind = h.wind.min(90.0);
        }
        if !en[EV_STORM as usize] {
            h.gust = h.gust.min(65.0);
            h.wind = h.wind.min(40.0);
        }
        if !en[EV_SNOW as usize] && h.rain > 0.0 && h.t < 0.5 {
            h.t = 1.0;
        }
        if !en[EV_FROST as usize] {
            h.t = h.t.max(0.5);
        }
        if !en[EV_HEAT as usize] {
            h.t = h.t.min(heat - 1.0);
        }
        if !en[EV_RAIN as usize] {
            h.rain = h.rain.min(1.6);
        }
        if !en[EV_HAIL as usize] && h.code >= 95.5 {
            h.code = 95.0;
        }
        h
    }
    pub fn at(&self, min: f64) -> Hour {
        let fh = min / 60.0 - self.start_hour as f64;
        let i = (fh.floor().max(0.0) as usize).min(self.hours.len().saturating_sub(1));
        let (a, b) = (self.get(i), self.get(i + 1));
        let f = (fh - fh.floor()).clamp(0.0, 1.0) as f32;
        let l = |x: f32, y: f32| x + (y - x) * f;
        // wind direction interpolates the short way round
        let dw = ((b.wdir - a.wdir + 540.0) % 360.0) - 180.0;
        Hour { t: l(a.t, b.t), rain: a.rain, rh: l(a.rh, b.rh), cloud: l(a.cloud, b.cloud), wind: l(a.wind, b.wind), gust: l(a.gust, b.gust), et0: l(a.et0, b.et0), wdir: (a.wdir + dw * f).rem_euclid(360.0), soil_t: l(a.soil_t, b.soil_t), code: a.code }
    }
    /// Real (Open-Meteo) data, 10 floats per hour in `Hour` field order. Overwrites generated hours.
    pub fn set_real(&mut self, start_hour: i64, data: &[f32]) {
        for (k, c) in data.chunks_exact(10).enumerate() {
            let idx = start_hour + k as i64 - self.start_hour;
            if idx < 0 || c[..7].iter().any(|v| v.is_nan()) {
                continue;
            }
            let nn = |v: f32, d: f32| if v.is_nan() { d } else { v };
            let h = Hour { t: c[0], rain: c[1], rh: c[2], cloud: c[3], wind: c[4], gust: c[5], et0: c[6], wdir: nn(c[7], CLIMATES[self.preset].prevailing), soil_t: nn(c[8], c[0]), code: nn(c[9], code_for(c[0], c[1], c[3], c[5] > 70.0, false)) };
            let idx = idx as usize;
            if idx < self.hours.len() {
                self.hours[idx] = h;
            } else if idx == self.hours.len() {
                self.hours.push(h);
            }
        }
        while self.hours.len() % 24 != 0 {
            let last = *self.hours.last().unwrap();
            self.hours.push(last);
        }
    }
    pub fn day_hours(&self, day: i64) -> Option<Vec<Hour>> {
        let i0 = day * 24 - self.start_hour;
        if i0 < 0 || i0 + 24 > self.hours.len() as i64 {
            return None;
        }
        Some((0..24).map(|k| self.get(i0 as usize + k)).collect())
    }
    /// (tmin, tmax, rain mm, max gust, snow mm water)
    pub fn day_summary(&self, day: i64) -> Option<(f32, f32, f32, f32, f32)> {
        let d = self.day_hours(day)?;
        let tmin = d.iter().map(|h| h.t).fold(f32::MAX, f32::min);
        let tmax = d.iter().map(|h| h.t).fold(f32::MIN, f32::max);
        let rain: f32 = d.iter().map(|h| h.rain).sum();
        let gust = d.iter().map(|h| h.gust).fold(0.0, f32::max);
        let snow: f32 = d.iter().filter(|h| h.t < 0.5).map(|h| h.rain).sum();
        Some((tmin, tmax, rain, gust, snow))
    }
    /// Which event types occur on `day` (detection used for warnings and the event log).
    pub fn day_events(&self, day: i64, dry_days: f32, prev_hot_days: u32) -> Vec<u8> {
        let Some(d) = self.day_hours(day) else { return vec![] };
        let heat = CLIMATES[self.preset].heat;
        let (tmin, tmax) = d.iter().fold((f32::MAX, f32::MIN), |a, h| (a.0.min(h.t), a.1.max(h.t)));
        let rain: f32 = d.iter().map(|h| h.rain).sum();
        let gust = d.iter().map(|h| h.gust).fold(0.0, f32::max);
        let wind = d.iter().map(|h| h.wind).fold(0.0, f32::max);
        let mut ev = vec![];
        if tmax > heat && prev_hot_days >= 2 {
            ev.push(EV_HEAT);
        }
        if dry_days >= 21.0 {
            ev.push(EV_DROUGHT);
        }
        if wind >= 119.0 {
            ev.push(EV_HURRICANE);
        } else if gust > 70.0 {
            ev.push(EV_STORM);
        }
        if rain > 40.0 {
            ev.push(EV_RAIN);
        }
        if d.iter().any(|h| h.snowing()) {
            ev.push(EV_SNOW);
        }
        if tmin < 0.0 {
            ev.push(EV_FROST);
        }
        if d.iter().any(|h| h.hail()) {
            ev.push(EV_HAIL);
        }
        ev
    }
    /// Warnings with the doc's lead times: heatwave 2 days, storm/rain/snow 1 day, hurricane 2-3 days,
    /// frost the evening before, hail about an hour.
    pub fn warnings(&self, now_min: f64, dry_days: f32) -> Vec<String> {
        let mut w = vec![];
        let heat = CLIMATES[self.preset].heat;
        let today = (now_min / 1440.0).floor() as i64;
        let next: Vec<_> = (0..5).filter_map(|d| self.day_summary(today + d).map(|s| (d, s))).collect();
        let when = |d: i64| match d { 0 => "today", 1 => "tomorrow", 2 => "in 2 days", _ => "in 3 days" };
        let hod = (now_min / 60.0).rem_euclid(24.0);
        if let Some((d, _)) = next.iter().take(2).find(|(_, s)| s.0 < 0.0) {
            if *d == 0 || hod >= 17.0 {
                w.push(format!("Frost {}: fleece tender plants, drain outdoor taps", if *d == 0 { "tonight" } else { "tomorrow night" }));
            }
        }
        if let Some((d, s)) = next.iter().take(2).find(|(_, s)| s.2 > 40.0) {
            w.push(format!("Heavy rain {} ({:.0} mm): expect waterlogging", when(*d), s.2));
        }
        let hurricane = (0..4).find(|d| self.day_hours(today + d).is_some_and(|h| h.iter().any(|x| x.wind >= 119.0)));
        if let Some(d) = hurricane {
            w.push(format!("Hurricane {} {}: board up, tie down, fuel the generator", if d >= 2 { "watch" } else { "WARNING" }, when(d)));
        } else if let Some((d, s)) = next.iter().take(2).find(|(_, s)| s.3 > 70.0) {
            w.push(format!("Storm warning {}: gusts {:.0} km/h, secure loose items", when(*d), s.3));
        }
        if let Some((d, s)) = next.iter().take(2).find(|(_, s)| s.4 > 0.5) {
            let blizzard = self.day_hours(today + d).is_some_and(|h| h.iter().any(|x| x.snowing() && x.gust > 56.0));
            w.push(format!("{} {} (~{:.0} cm)", if blizzard { "Blizzard" } else { "Snow" }, when(*d), s.4));
        }
        if next.windows(3).take(3).any(|x| x.iter().all(|(_, s)| s.1 > heat)) {
            w.push("Heatwave ahead: water at dawn, raise the mower, wash in the morning".into());
        }
        let now_i = (now_min / 60.0 - self.start_hour as f64).max(0.0) as usize;
        if (0..2).any(|k| now_i + k < self.hours.len() && self.get(now_i + k).hail()) {
            w.push("Hail within the hour: cover crops, move the car into the garage".into());
        }
        if dry_days >= 21.0 {
            w.push(format!("Drought: {dry_days:.0} days without real rain. Hosepipe ban in force."));
        }
        w
    }
}
