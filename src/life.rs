//! Homeowner life (doc: The dog, The fridge, Outdoor lighting, Evenings and weekends, Weekend projects, Lawn rivalry).
//! Every system feeds back into the chores: the dog marks the lawn, the smoker needs tending between jobs, felled
//! trees become firewood that must season, projects cure around the forecast.
use glam::Vec2;
use serde::{Deserialize, Serialize};

/// One dog model (the Models/Dog scan), so one breed: the player only names him.
pub const BREED: &str = "Golden Retriever";
const ENERGY_TRAIT: f32 = 0.65;
const DIG_TRAIT: f32 = 0.35;
const ROAM: f32 = 0.45;
pub const DOG_STATES: [&str; 9] = ["following you", "exploring", "sniffing", "napping in the shade", "bringing the ball", "barking", "digging", "drinking", "pawing at the lawn"];

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Dog {
    pub name: String,
    pub x: f32,
    pub z: f32,
    pub yaw: f32,
    pub state: u8,
    pub target: (f32, f32),
    pub state_t: f32,
    pub hunger: f32,  // 0 fed … 1 starving
    pub thirst: f32,
    pub energy: f32,  // 1 rested
    pub bond: f32,    // play and care raise it; it follows you more
    pub dirt: f32,
    pub walked_day: i64,
    pub hair_in_car: f32,
    pub stride: f32,  // animation phase
    pub has_ball: bool,
    pub ball: Option<(f32, f32)>,
    #[serde(skip)]
    pub anim_t: f32, // animation clock: tail, breathing, digging
    #[serde(skip)]
    pub anim: DogAnim,
}

/// Smoothed animation state, eased toward per-behaviour targets every frame so poses blend instead of snapping.
/// Read by props::dog_pose.
#[derive(Clone, Debug, Default)]
pub struct DogAnim {
    pub speed: f32,    // ground speed, m/s
    pub nap: f32,      // 0 standing … 1 lying down
    pub pitch: f32,    // head, + up
    pub droop: f32,    // tail, + down
    pub look: f32,     // head turn
    pub wag: f32,      // tail wag amplitude
    pub wag_ph: f32,   // tail wag phase
    pub dig: f32,      // front paws scraping
    pub paw: f32,      // one paw pawing at the lawn
    pub pant: f32,     // hot or after a run
    pub yaw_rate: f32, // rad/s: the head leads turns and the body leans into them
}
pub const LEG_LEN: f32 = 0.41; // shoulder to paw on the baked mesh, m
/// Leg swing amplitude at a speed; the stride rate follows from it so planted paws don't skate.
pub fn swing_amp(speed: f32) -> f32 {
    0.3 + 0.12 * ((speed - 1.5) / 3.0).clamp(0.0, 1.0)
}
impl Dog {
    fn animate(&mut self, dt: f32, speed: f32, dyaw: f32, hot: bool) {
        use std::f32::consts::PI;
        let a = &mut self.anim;
        let ease = |x: &mut f32, to: f32, rate: f32| *x += (to - *x) * (1.0 - (-rate * dt).exp());
        let t = self.anim_t;
        ease(&mut a.speed, speed, 8.0);
        ease(&mut a.yaw_rate, dyaw / dt.max(1e-3), 6.0);
        // one stride covers what the planted paws sweep (2 L sin A per half cycle); capped near 4 Hz for the run
        let w = (a.speed * PI / (2.0 * LEG_LEN * swing_amp(a.speed).sin())).min(2.0 * PI * 4.0);
        self.stride += w * dt;
        let st = self.state;
        let standing = a.speed < 0.3;
        ease(&mut a.nap, (st == 3) as u8 as f32, 1.6);
        let pitch = match st {
            2 => -0.5,
            3 => -0.3,
            5 => 0.25 + (t * 12.0).sin().max(0.0) * 0.12,
            6 => -0.45,
            7 => -0.65,
            8 => -0.3,
            _ => 0.05,
        };
        ease(&mut a.pitch, pitch, 5.0);
        ease(&mut a.droop, match st { 3 => 0.6, 2 => 0.15, 5 => -0.1, _ => 0.0 }, 3.0);
        let idle_look = if standing && st != 3 { (t * 0.6).sin() * 0.3 + (t * 1.7).sin() * 0.06 } else { 0.0 };
        ease(&mut a.look, idle_look - (a.yaw_rate * 0.3).clamp(-0.5, 0.5), 4.0);
        let happy = matches!(st, 0 | 4);
        ease(&mut a.wag, if st == 3 { 0.0 } else if happy { 0.55 } else { 0.25 } * (0.6 + self.bond * 0.6), 3.0);
        a.wag_ph += dt * if happy { 13.0 } else { 6.0 };
        ease(&mut a.dig, (st == 6) as u8 as f32, 6.0);
        ease(&mut a.paw, (st == 8) as u8 as f32, 6.0);
        ease(&mut a.pant, (hot || a.speed > 3.0) as u8 as f32, 0.5);
    }
}

impl Dog {
    pub fn new(name: &str) -> Self {
        Dog { name: name.into(), x: 15.0, z: 15.5, energy: 1.0, bond: 0.4, walked_day: -1, ..Default::default() }
    }
    /// Utility AI: score each behaviour from needs, time, weather and the player, pick the best, then move.
    /// Returns world effects: (urine spot, dig hole, bark, sniff hint).
    #[allow(clippy::too_many_arguments)]
    pub fn tick(&mut self, dt: f32, player: Vec2, hot: bool, storm_coming: bool, night: bool, story_spot: Option<Vec2>, rng: &mut impl FnMut() -> f32) -> DogFx {
        let (energy_trait, dig_trait, roam) = (ENERGY_TRAIT, DIG_TRAIT, ROAM);
        let mut fx = DogFx::default();
        // never inside a building: a dog found there (an old save, a bad throw) steps out to the nearest open ground
        if indoors(Vec2::new(self.x, self.z)) {
            (self.x, self.z) = outside(Vec2::new(self.x, self.z)).into();
        }
        self.hunger = (self.hunger + dt / 14_400.0).min(1.0);
        self.thirst = (self.thirst + dt / if hot { 3_600.0 } else { 9_000.0 }).min(1.0);
        self.energy = (self.energy - dt / 7_200.0 * energy_trait).max(0.0);
        self.state_t -= dt;
        let me = Vec2::new(self.x, self.z);
        if self.state_t <= 0.0 {
            // utility scores
            let follow = 0.3 + self.bond * 0.5 - if hot { 0.25 } else { 0.0 } - if me.distance(player) < 2.5 { 0.3 } else { 0.0 };
            let explore = 0.25 + roam * 0.4 * self.energy;
            let nap = (1.0 - self.energy) * 0.9 + if hot { 0.3 } else { 0.0 } + if night { 0.6 } else { 0.0 };
            let drink = self.thirst * 1.1;
            let bark = if storm_coming { 0.8 } else { 0.02 };
            let dig = dig_trait * (1.0 - self.bond) * 0.5 * self.energy;
            let ball = if self.has_ball { 0.9 } else { 0.0 };
            let paw = if story_spot.is_some() { 0.35 } else { 0.0 };
            let opts = [(0u8, follow), (1, explore), (3, nap), (7, drink), (5, bark), (6, dig), (4, ball), (8, paw)];
            let best = opts.iter().map(|&(s, v)| (s, v + rng() * 0.25)).max_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
            self.state = best.0;
            self.state_t = 6.0 + rng() * 14.0;
            self.target = match self.state {
                1 => {
                    // anywhere on the lot outside the buildings
                    let mut t = (20.0 + rng() * 110.0, 2.0 + rng() * 55.0);
                    for _ in 0..8 {
                        if !indoors(Vec2::new(t.0, t.1)) {
                            break;
                        }
                        t = (20.0 + rng() * 110.0, 2.0 + rng() * 55.0);
                    }
                    t
                }
                3 => (62.0 + rng() * 2.0, 45.0 + rng() * 2.0), // under the oak
                7 => (crate::game::BOWLS.x, crate::game::BOWLS.y), // water bowl by the rear bay
                6 => (79.5 + (rng() * 4.0).floor() * 3.0, 5.0 + rng() * 8.0),
                8 => story_spot.map_or((self.x, self.z), |s| (s.x, s.y)),
                _ => (self.x, self.z),
            };
            if self.state == 1 && rng() < 0.25 {
                fx.urine = Some(Vec2::new(self.target.0, self.target.1)); // marks on the way round
            }
        }
        let goal = match self.state {
            0 | 4 => player + (me - player).normalize_or(Vec2::X) * 1.6,
            _ => Vec2::new(self.target.0, self.target.1),
        };
        let to = goal - me;
        let speed = match self.state {
            0 | 4 => if to.length() > 6.0 { 4.5 } else { 1.8 },
            1 => 1.4,
            3 | 5 | 6 | 8 if to.length() < 0.5 => 0.0,
            _ => 1.6,
        };
        self.anim_t += dt;
        let yaw0 = self.yaw;
        let mut v = 0.0;
        if to.length() > 0.3 && speed > 0.0 {
            v = speed;
            let step = to.normalize() * (speed * dt).min(to.length());
            // ponytail: no path planning, a dog cornered in the house's L re-plans on its next state change
            let step = slide(me, step);
            self.x += step.x;
            self.z += step.y;
            let want = step.y.atan2(step.x);
            let dyaw = ((want - self.yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU)) - std::f32::consts::PI;
            self.yaw += dyaw * (6.0 * dt).min(1.0);
        } else {
            match self.state {
                3 => self.energy = (self.energy + dt / 900.0).min(1.0),
                7 => self.thirst = (self.thirst - dt / 20.0).max(0.0),
                5 => fx.bark = true,
                6 if rng() < dt * 0.05 => fx.dig = Some(me),
                8 => fx.sniff = true,
                4 if self.has_ball && me.distance(player) < 2.0 => {
                    self.has_ball = false;
                    fx.ball_back = true;
                }
                _ => {}
            }
        }
        if let Some(b) = self.ball {
            if me.distance(Vec2::new(b.0, b.1)) < 0.5 {
                self.ball = None;
                self.has_ball = true;
                self.state = 4;
                self.state_t = 20.0;
            } else if !self.has_ball {
                self.state = 4;
                self.target = b;
                let to = Vec2::new(b.0, b.1) - me;
                let st = slide(me, to.normalize_or_zero() * (5.0 * dt).min(to.length()));
                self.x += st.x;
                self.z += st.y;
                self.yaw = to.y.atan2(to.x);
                v = 5.0;
            }
        }
        let dyaw = ((self.yaw - yaw0 + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU)) - std::f32::consts::PI;
        self.animate(dt, v, dyaw, hot);
        self.x = self.x.clamp(0.5, 134.5);
        self.z = self.z.clamp(0.5, 58.5);
        fx
    }
    pub fn mood(&self) -> &'static str {
        if self.hunger > 0.7 { "hungry" } else if self.thirst > 0.7 { "thirsty" } else if self.dirt > 0.6 { "muddy" } else if self.bond > 0.7 { "devoted" } else { "content" }
    }
}
/// A step that keeps out of buildings: straight on, or sliding along the wall, or not at all.
fn slide(me: Vec2, step: Vec2) -> Vec2 {
    [step, step.perp(), -step.perp()].into_iter().find(|d| !indoors(me + *d)).unwrap_or(Vec2::ZERO)
}
/// The nearest open ground to `p` (itself if already outside).
pub(crate) fn outside(p: Vec2) -> Vec2 {
    (1..60)
        .flat_map(|r| (0..16).map(move |k| p + Vec2::from_angle(k as f32 * std::f32::consts::TAU / 16.0) * (r as f32 * 0.5)))
        .chain([p])
        .find(|q| !indoors(*q))
        .filter(|_| indoors(p))
        .unwrap_or(p)
}
/// Inside a building footprint (house, shed, greenhouse, compost): the dog keeps out.
pub(crate) fn indoors(p: Vec2) -> bool {
    crate::sim::kind_at(p.x, p.y) == crate::sim::BUILT
}
#[derive(Default, Debug)]
pub struct DogFx {
    pub urine: Option<Vec2>,
    pub dig: Option<Vec2>,
    pub bark: bool,
    pub sniff: bool,
    pub ball_back: bool,
}

pub const DRINKS: [(&str, &str, bool); 7] = [
    // (inventory id, name, alcoholic)
    ("beer", "a beer", true),
    ("na_beer", "an alcohol-free beer", false),
    ("soda", "a soda", false),
    ("iced_tea", "an iced tea", false),
    ("lemonade", "a lemonade", false),
    ("coffee", "a coffee", false),
    ("water", "a glass of water", false),
];

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Light {
    pub id: String,     // machine id in the workshop (bulb, sensor parts)
    pub name: String,
    pub x: f32,
    pub z: f32,
    pub h: f32,
    pub hours: f32,     // burn hours on the current bulb
    pub life: f32,      // rated hours
    pub led: bool,
    pub broken: bool,
    pub timer_drift: f32, // minutes the timer is out
}
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Cook {
    pub kind: u8, // 0 none, 1 grill, 2 smoker brisket
    pub start: f64,
    pub fire: f32,  // fuel in the firebox 0-1
    pub temp: f32,  // pit °C
    pub meat: f32,  // internal °C
    pub vents: f32, // 0-1
    pub done: bool,
    pub ruined: bool,
}
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Woodpile {
    pub logs: Vec<(f32, bool)>, // (days seasoning, covered and off the ground)
    pub rounds: u32,            // unsplit rounds
}
/// Felling: notch direction and back cut; the hinge decides where it lands.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Felling {
    pub tree: usize,
    pub notch: Option<f32>, // direction (radians) the notch faces
    pub back_cut: f32,      // 0-1 progress
    pub fallen: Option<f32>,
    pub limbed: f32,
    pub rounds: u32,
}
/// A staged build project (doc: Build projects): each stage is time at the site with the right tool and materials,
/// and concrete stages must cure dry and frost-free.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Project {
    pub kind: String,
    pub x: f32,
    pub z: f32,
    pub stage: usize,
    pub progress: f32,
    pub cure_until: f64, // game minute
    pub ruined: bool,
}
pub const PROJECTS: &[(&str, &str, &[(&str, &str, &[(&str, f32)], f32, f32)])] = &[
    // (kind, name, stages: (stage name, tool needed, materials, work seconds, cure days))
    ("deck", "Back deck extension", &[("Mark out and dig post holes", "auger", &[], 40.0, 0.0), ("Set posts in concrete", "spade", &[("concrete", 6.0), ("posts", 2.0)], 30.0, 1.5), ("Frame the joists", "hands", &[("lumber", 2.0)], 50.0, 0.0), ("Lay deck boards", "hands", &[("lumber", 3.0)], 60.0, 0.0)]),
    ("pergola", "Pergola over the patio", &[("Dig post holes", "auger", &[], 30.0, 0.0), ("Set posts", "spade", &[("concrete", 4.0), ("posts", 1.0)], 25.0, 1.5), ("Beams and rafters", "hands", &[("lumber", 3.0)], 60.0, 0.0)]),
    ("fence", "New fence line", &[("Dig post holes", "auger", &[], 40.0, 0.0), ("Set posts", "spade", &[("concrete", 6.0), ("posts", 3.0)], 35.0, 1.0), ("Rails and boards", "hands", &[("lumber", 4.0)], 60.0, 0.0)]),
    ("pad", "Concrete workshop pad", &[("Forms and gravel base", "spade", &[("lumber", 1.0)], 40.0, 0.0), ("Mesh and pour", "spade", &[("concrete", 20.0)], 50.0, 0.0), ("Screed, float, edge and broom", "hands", &[], 30.0, 2.0)]),
    ("glasshouse", "Rebuild the 1920s glasshouse", &[("Clear and expose the old footings", "spade", &[], 60.0, 0.0), ("New sill walls", "spade", &[("concrete", 10.0)], 50.0, 2.0), ("Timber frame", "hands", &[("lumber", 6.0)], 70.0, 0.0), ("Glaze it", "hands", &[("glass_pane", 12.0)], 60.0, 0.0)]),
];
/// Refinishing jobs: (id, name, surface index, material, needs dry days to cure).
pub const REFINISH: &[(&str, &str, usize, &str, f32)] = &[("seal", "Driveway sealcoat", 0, "sealcoat", 1.5), ("stain_fence", "Fence stain", 14, "stain", 1.0), ("paint_door", "Garage door repaint", 2, "paint", 1.0)];
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Refinish {
    pub id: String,
    pub stage: u8, // 0 washed, 1 prepped (cracks filled / sanded), 2 applied, 3 cured
    pub until: f64,
    pub lap_marks: bool,
}

pub const RADIO: [&str; 5] = ["Rock 98", "Country Gold", "Classic Hits", "Chill FM", "SportsTalk 1210"];

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Life {
    pub dog: Option<Dog>,
    pub drink_lock_until: f64, // game minute: no power tools, ladder, ride-on or car after a beer
    pub heat: f32,             // heat strain 0-1
    pub sitting_until: f64,
    pub lights: Vec<Light>,
    pub breaker_tripped: bool,
    pub cook: Cook,
    pub woodpile: Woodpile,
    pub fire_lit_until: f64,
    pub felling: Option<Felling>,
    pub projects: Vec<Project>,
    pub refinish: Vec<Refinish>,
    pub radio_on: bool,
    pub radio_ch: u8,
    pub weekend_score: f32,
}
impl Life {
    pub fn new() -> Self {
        let l = |id: &str, name: &str, x: f32, z: f32, h: f32, life: f32| Light { id: id.into(), name: name.into(), x, z, h, hours: 0.0, life, led: false, broken: false, timer_drift: 0.0 };
        Life {
            lights: vec![l("porch", "Porch light", 21.8, 21.0, 2.6, 1000.0), l("flood", "Garage floodlight", 19.9, 8.0, 2.7, 2000.0), l("porch", "Back door light", 39.0, 13.0, 2.7, 1000.0)],
            ..Default::default()
        }
    }
    /// Lights burn hours at night; bulbs fail at their rated life; storms break fittings; timers drift with the season.
    pub fn lights_hour(&mut self, night: bool, storm: bool, rng: &mut impl FnMut() -> f32) -> Vec<String> {
        let mut ev = vec![];
        for l in self.lights.iter_mut() {
            if night && !l.broken && !self.breaker_tripped {
                l.hours += 1.0;
                if l.hours > l.life * (0.8 + rng() * 0.4) {
                    l.broken = true;
                    ev.push(format!("The {} bulb has burned out", l.name.to_lowercase()));
                }
            }
            if storm && rng() < 0.02 {
                l.broken = true;
                ev.push(format!("The storm smashed the {}", l.name.to_lowercase()));
            }
            l.timer_drift += 0.02;
        }
        ev
    }
    /// The smoker: the fire burns down (faster in wind and cold), vents set the temperature, the brisket climbs and stalls.
    pub fn cook_tick(&mut self, minutes: f32, t_air: f32, wind: f32, rain: f32) {
        let c = &mut self.cook;
        if c.kind == 0 || c.done {
            return;
        }
        let burn = 0.006 * (1.0 + wind / 40.0) * (0.5 + c.vents);
        c.fire = (c.fire - burn * minutes / 10.0).max(0.0);
        let target = t_air + c.fire * (60.0 + 240.0 * c.vents) - rain * 3.0;
        c.temp += (target - c.temp) * (0.15 * minutes / 10.0).min(1.0);
        let stall = c.kind == 2 && (65.0..75.0).contains(&c.meat);
        let heat_in = (c.temp - c.meat) * if c.kind == 1 { 0.05 } else { 0.0028 } * if stall { 0.3 } else { 1.0 };
        c.meat += heat_in * minutes;
        let done_t = if c.kind == 1 { 57.0 } else { 95.0 };
        if c.meat >= done_t {
            c.done = true;
        }
        if c.temp > 180.0 && c.kind == 2 {
            c.ruined = true;
        }
    }
    pub fn season_wood(&mut self, days: f32) {
        for l in self.woodpile.logs.iter_mut() {
            l.0 += days * if l.1 { 1.0 } else { 0.4 };
        }
    }
    /// Seasoned logs available (6+ months covered and off the ground).
    pub fn dry_logs(&self) -> usize {
        self.woodpile.logs.iter().filter(|l| l.0 > 180.0).count()
    }
}

/// Where a tree falls: away from the notch, pushed by its lean and the wind; a poor hinge (back cut too deep or
/// level with the notch) lets it twist. Returns the fall direction.
pub fn fall_direction(notch: f32, lean: f32, lean_dir: f32, wind: f32, wind_dir: f32, hinge_ok: bool, twist: f32) -> f32 {
    let mut v = Vec2::from_angle(notch) * 1.0 + Vec2::from_angle(lean_dir) * lean * 0.6 + Vec2::from_angle(wind_dir) * (wind / 60.0) * 0.4;
    if !hinge_ok {
        v = Vec2::from_angle(v.to_angle() + twist * 1.2);
    }
    v.to_angle()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dog_brisket_and_felling() {
        let mut d = Dog::new("Rex");
        let mut s = 3u64;
        let mut rng = || {
            s = crate::sim::hash(s);
            (s >> 40) as f32 / 16_777_216.0
        };
        let mut marks = 0;
        assert!(!indoors(Vec2::new(d.x, d.z)), "a new dog starts outside the house");
        for i in 0..20_000 {
            // the owner walks between the front lawn and the back garden, so the dog has to get round the house
            let player = if (i / 3000) % 2 == 0 { Vec2::new(12.0, 16.0) } else { Vec2::new(44.0, 26.0) };
            let fx = d.tick(0.1, player, false, false, false, None, &mut rng);
            marks += fx.urine.is_some() as u32;
            assert!(!indoors(Vec2::new(d.x, d.z)), "the dog walked into a building at ({}, {})", d.x, d.z);
        }
        assert!(marks > 0, "the dog marks the lawn now and then");
        // a dog already inside (an old save) gets out at once; a ball on the roof never drags him in
        (d.x, d.z) = (28.0, 15.0);
        d.tick(0.1, Vec2::new(12.0, 16.0), false, false, false, None, &mut rng);
        assert!(!indoors(Vec2::new(d.x, d.z)), "stuck indoors at ({}, {})", d.x, d.z);
        d.ball = Some((28.0, 15.0));
        for _ in 0..600 {
            d.tick(0.1, Vec2::new(12.0, 16.0), false, false, false, None, &mut rng);
            assert!(!indoors(Vec2::new(d.x, d.z)), "chased the ball into the house at ({}, {})", d.x, d.z);
        }
        assert!(d.x > 0.0 && d.x < 135.0 && d.z > 0.0 && d.z < 60.0);
        let mut l = Life::new();
        l.cook = Cook { kind: 2, fire: 1.0, temp: 20.0, meat: 5.0, vents: 0.4, ..Default::default() };
        let mut mins = 0.0;
        while !l.cook.done && mins < 24.0 * 60.0 {
            if l.cook.fire < 0.4 {
                l.cook.fire = 1.0; // add splits every hour or so
            }
            l.cook_tick(10.0, 12.0, 8.0, 0.0);
            mins += 10.0;
        }
        assert!(l.cook.done && !l.cook.ruined && (8.0..16.0).contains(&(mins / 60.0)), "a 10-14 h brisket, took {:.1} h", mins / 60.0);
        let dir = fall_direction(0.0, 0.0, 0.0, 0.0, 0.0, true, 0.0);
        assert!(dir.abs() < 0.01, "falls toward the notch");
    }
}
