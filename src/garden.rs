//! Gardening (doc: Gardening): plants on the soil model from seed to harvest, beds, the greenhouse microclimate,
//! compost, hedges as growing volumes the trimmer carves, trees as limb lists, and build-mode placeables.
use glam::Vec2;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Veg,
    Fruit, // fruiting veg / berries
    Herb,
    Annual,
    Perennial,
    Bulb,
    Rose,
    Tree,
}
/// One species = one row (doc: data-driven, ~40 species).
pub struct Species {
    pub name: &'static str,
    pub family: &'static str,
    pub kind: Kind,
    pub base_t: f32,       // °C for growing degree days
    pub gdd: [f32; 5],     // to germinate, seedling, vegetative, flowering, fruit ripe
    pub frost: f32,        // kills below this °C
    pub water: f32,        // relative need
    pub rue: f32,          // g biomass per unit light
    pub max_bio: f32,      // g
    pub harvest: (&'static str, f32), // produce and its value per kg
    pub perennial: bool,
    pub acid: bool,
    pub bolts: bool,
    pub color: [f32; 3],   // flower / fruit colour
    pub height: f32,       // m at maturity
    pub sow: (u16, u16),   // day-of-year window outdoors
    pub seed_price: f32,
}
macro_rules! sp {
    ($n:expr, $f:expr, $k:ident, $b:expr, $g:expr, $fr:expr, $w:expr, $rue:expr, $mb:expr, $h:expr, $per:expr, $acid:expr, $bolt:expr, $c:expr, $ht:expr, $sow:expr, $pr:expr) => {
        Species { name: $n, family: $f, kind: Kind::$k, base_t: $b, gdd: $g, frost: $fr, water: $w, rue: $rue, max_bio: $mb, harvest: $h, perennial: $per, acid: $acid, bolts: $bolt, color: $c, height: $ht, sow: $sow, seed_price: $pr }
    };
}
pub const SPECIES: &[Species] = &[
    sp!("Tomato", "Nightshade", Fruit, 10.0, [60.0, 150.0, 450.0, 700.0, 1000.0], 1.0, 1.2, 2.2, 900.0, ("tomatoes", 4.0), false, false, false, [0.85, 0.1, 0.05], 1.5, (90, 150), 2.5),
    sp!("Heritage tomato 'Hale's Pride'", "Nightshade", Fruit, 10.0, [60.0, 160.0, 480.0, 760.0, 1100.0], 1.0, 1.2, 2.0, 850.0, ("heritage tomatoes", 9.0), false, false, false, [0.75, 0.3, 0.1], 1.6, (90, 150), 0.0),
    sp!("Pepper", "Nightshade", Fruit, 12.0, [80.0, 200.0, 500.0, 800.0, 1150.0], 2.0, 1.0, 1.8, 500.0, ("peppers", 6.0), false, false, false, [0.9, 0.15, 0.05], 0.7, (90, 140), 2.5),
    sp!("Cucumber", "Cucurbit", Fruit, 12.0, [50.0, 120.0, 350.0, 520.0, 700.0], 2.0, 1.4, 2.4, 800.0, ("cucumbers", 3.0), false, false, false, [0.2, 0.5, 0.15], 1.8, (120, 170), 2.0),
    sp!("Courgette", "Cucurbit", Fruit, 10.0, [50.0, 110.0, 300.0, 450.0, 600.0], 1.0, 1.4, 2.6, 1200.0, ("courgettes", 2.5), false, false, false, [0.95, 0.75, 0.1], 0.8, (120, 170), 2.0),
    sp!("Pumpkin", "Cucurbit", Fruit, 10.0, [60.0, 140.0, 450.0, 700.0, 1300.0], 1.0, 1.4, 2.6, 2000.0, ("pumpkins", 2.0), false, false, false, [0.95, 0.5, 0.08], 0.6, (130, 160), 2.0),
    sp!("Lettuce", "Daisy", Veg, 4.0, [40.0, 100.0, 450.0, 9000.0, 9000.0], -3.0, 1.1, 1.6, 300.0, ("lettuces", 5.0), false, false, true, [0.4, 0.75, 0.25], 0.25, (60, 240), 1.5),
    sp!("Spinach", "Amaranth", Veg, 4.0, [40.0, 90.0, 380.0, 9000.0, 9000.0], -6.0, 1.1, 1.6, 250.0, ("spinach", 6.0), false, false, true, [0.15, 0.45, 0.12], 0.25, (60, 260), 1.5),
    sp!("Kale", "Brassica", Veg, 4.0, [50.0, 120.0, 600.0, 9000.0, 9000.0], -10.0, 1.0, 1.8, 600.0, ("kale", 5.0), false, false, false, [0.2, 0.35, 0.25], 0.6, (90, 200), 1.5),
    sp!("Carrot", "Umbellifer", Veg, 5.0, [90.0, 200.0, 900.0, 9000.0, 9000.0], -5.0, 0.9, 1.5, 250.0, ("carrots", 2.5), false, false, false, [0.95, 0.5, 0.1], 0.35, (75, 190), 1.5),
    sp!("Beetroot", "Amaranth", Veg, 5.0, [70.0, 170.0, 800.0, 9000.0, 9000.0], -4.0, 1.0, 1.6, 300.0, ("beetroot", 2.5), false, false, false, [0.5, 0.05, 0.15], 0.35, (90, 200), 1.5),
    sp!("Potato", "Nightshade", Veg, 7.0, [100.0, 220.0, 900.0, 1300.0, 1500.0], 0.0, 1.1, 2.0, 1200.0, ("potatoes", 1.5), false, false, false, [0.9, 0.9, 0.85], 0.6, (75, 140), 3.0),
    sp!("Onion", "Allium", Veg, 5.0, [120.0, 260.0, 1100.0, 9000.0, 9000.0], -8.0, 0.8, 1.4, 250.0, ("onions", 2.0), false, false, false, [0.75, 0.6, 0.3], 0.4, (60, 120), 1.5),
    sp!("Garlic", "Allium", Veg, 0.0, [150.0, 350.0, 1400.0, 9000.0, 9000.0], -15.0, 0.7, 1.2, 150.0, ("garlic", 9.0), false, false, false, [0.9, 0.9, 0.85], 0.5, (270, 330), 3.0),
    sp!("Runner beans", "Legume", Fruit, 10.0, [60.0, 140.0, 450.0, 650.0, 850.0], 1.0, 1.2, 2.0, 700.0, ("beans", 6.0), false, false, false, [0.9, 0.2, 0.1], 2.0, (130, 170), 2.0),
    sp!("Peas", "Legume", Fruit, 4.0, [80.0, 170.0, 450.0, 650.0, 800.0], -4.0, 1.1, 1.8, 400.0, ("peas", 6.0), false, false, false, [0.9, 0.9, 0.95], 1.2, (60, 150), 2.0),
    sp!("Strawberry", "Rose family", Fruit, 5.0, [60.0, 150.0, 500.0, 750.0, 950.0], -15.0, 1.1, 1.4, 250.0, ("strawberries", 10.0), true, false, false, [0.9, 0.08, 0.1], 0.25, (90, 250), 3.0),
    sp!("Raspberry", "Rose family", Fruit, 5.0, [60.0, 200.0, 700.0, 1000.0, 1300.0], -20.0, 1.1, 1.8, 900.0, ("raspberries", 14.0), true, false, false, [0.75, 0.05, 0.25], 1.6, (60, 300), 6.0),
    sp!("Blueberry", "Heather", Fruit, 6.0, [60.0, 220.0, 800.0, 1100.0, 1450.0], -25.0, 1.2, 1.5, 700.0, ("blueberries", 16.0), true, true, false, [0.2, 0.25, 0.6], 1.2, (60, 300), 8.0),
    sp!("Basil", "Mint", Herb, 12.0, [50.0, 120.0, 400.0, 9000.0, 9000.0], 4.0, 1.1, 1.6, 150.0, ("basil", 20.0), false, false, false, [0.2, 0.55, 0.2], 0.4, (120, 180), 1.5),
    sp!("Mint", "Mint", Herb, 3.0, [50.0, 120.0, 300.0, 9000.0, 9000.0], -20.0, 1.2, 2.0, 400.0, ("mint", 15.0), true, false, false, [0.25, 0.55, 0.3], 0.5, (75, 240), 1.5),
    sp!("Apple tree", "Rose family", Tree, 5.0, [0.0, 200.0, 600.0, 900.0, 2200.0], -30.0, 1.0, 3.0, 40000.0, ("apples", 2.0), true, false, false, [0.75, 0.15, 0.1], 4.0, (300, 90), 28.0),
    sp!("Pear tree", "Rose family", Tree, 5.0, [0.0, 200.0, 600.0, 900.0, 2300.0], -30.0, 1.0, 3.0, 40000.0, ("pears", 2.5), true, false, false, [0.75, 0.75, 0.2], 4.5, (300, 90), 30.0),
    sp!("Plum tree", "Rose family", Tree, 5.0, [0.0, 200.0, 600.0, 850.0, 1900.0], -28.0, 1.0, 3.0, 35000.0, ("plums", 3.5), true, false, false, [0.45, 0.1, 0.35], 4.0, (300, 90), 30.0),
    sp!("Marigold", "Daisy", Annual, 8.0, [50.0, 120.0, 350.0, 600.0, 9000.0], 0.0, 0.8, 1.6, 120.0, ("", 0.0), false, false, false, [0.95, 0.55, 0.05], 0.35, (100, 170), 1.5),
    sp!("Sunflower", "Daisy", Annual, 8.0, [60.0, 150.0, 700.0, 1100.0, 9000.0], 0.0, 1.2, 2.4, 900.0, ("", 0.0), false, false, false, [0.98, 0.8, 0.05], 2.2, (110, 160), 2.0),
    sp!("Cosmos", "Daisy", Annual, 8.0, [50.0, 140.0, 500.0, 750.0, 9000.0], 0.0, 0.8, 1.8, 200.0, ("", 0.0), false, false, false, [0.95, 0.45, 0.7], 1.0, (110, 170), 1.5),
    sp!("Sweet pea", "Legume", Annual, 5.0, [60.0, 150.0, 500.0, 750.0, 9000.0], -3.0, 1.1, 1.8, 250.0, ("", 0.0), false, false, false, [0.75, 0.5, 0.85], 1.6, (60, 130), 2.0),
    sp!("Zinnia", "Daisy", Annual, 10.0, [50.0, 130.0, 450.0, 700.0, 9000.0], 1.0, 0.9, 1.7, 180.0, ("", 0.0), false, false, false, [0.9, 0.2, 0.3], 0.6, (120, 170), 1.5),
    sp!("Petunia", "Nightshade", Annual, 10.0, [60.0, 140.0, 400.0, 600.0, 9000.0], 1.0, 1.0, 1.4, 100.0, ("", 0.0), false, false, false, [0.6, 0.2, 0.7], 0.3, (120, 170), 1.5),
    sp!("Lavender", "Mint", Perennial, 5.0, [80.0, 200.0, 600.0, 900.0, 9000.0], -15.0, 0.6, 1.4, 400.0, ("", 0.0), true, false, false, [0.55, 0.45, 0.85], 0.6, (90, 250), 5.0),
    sp!("Peony", "Peony", Perennial, 4.0, [80.0, 200.0, 500.0, 700.0, 9000.0], -25.0, 1.0, 1.6, 600.0, ("", 0.0), true, false, false, [0.95, 0.6, 0.7], 0.8, (60, 300), 9.0),
    sp!("Hosta", "Asparagus", Perennial, 5.0, [60.0, 150.0, 500.0, 800.0, 9000.0], -30.0, 1.2, 1.4, 500.0, ("", 0.0), true, false, false, [0.8, 0.75, 0.9], 0.5, (60, 300), 6.0),
    sp!("Echinacea", "Daisy", Perennial, 5.0, [70.0, 180.0, 600.0, 900.0, 9000.0], -25.0, 0.7, 1.6, 400.0, ("", 0.0), true, false, false, [0.85, 0.35, 0.55], 0.8, (60, 300), 5.0),
    sp!("Delphinium", "Buttercup", Perennial, 4.0, [80.0, 200.0, 700.0, 1000.0, 9000.0], -25.0, 1.0, 1.8, 600.0, ("", 0.0), true, false, false, [0.3, 0.4, 0.9], 1.5, (60, 300), 6.0),
    sp!("Tulip", "Lily", Bulb, 3.0, [0.0, 150.0, 300.0, 450.0, 9000.0], -30.0, 0.8, 1.2, 80.0, ("", 0.0), true, false, false, [0.9, 0.1, 0.2], 0.4, (270, 340), 0.6),
    sp!("Daffodil", "Amaryllis", Bulb, 2.0, [0.0, 120.0, 250.0, 380.0, 9000.0], -30.0, 0.8, 1.2, 80.0, ("", 0.0), true, false, false, [0.98, 0.85, 0.1], 0.35, (250, 330), 0.5),
    sp!("Crocus", "Iris", Bulb, 1.0, [0.0, 80.0, 150.0, 230.0, 9000.0], -30.0, 0.7, 1.0, 30.0, ("", 0.0), true, false, false, [0.6, 0.35, 0.85], 0.1, (250, 330), 0.3),
    sp!("Allium", "Allium", Bulb, 4.0, [0.0, 180.0, 400.0, 600.0, 9000.0], -25.0, 0.6, 1.2, 100.0, ("", 0.0), true, false, false, [0.65, 0.4, 0.85], 0.9, (250, 320), 0.8),
    sp!("Hybrid tea rose", "Rose family", Rose, 5.0, [0.0, 200.0, 600.0, 850.0, 9000.0], -20.0, 1.0, 1.6, 900.0, ("", 0.0), true, false, false, [0.85, 0.1, 0.15], 1.1, (300, 100), 14.0),
    sp!("Climbing rose", "Rose family", Rose, 5.0, [0.0, 200.0, 650.0, 900.0, 9000.0], -20.0, 1.0, 1.8, 1500.0, ("", 0.0), true, false, false, [0.95, 0.75, 0.8], 2.5, (300, 100), 18.0),
    sp!("1960s rose 'Mary Hale'", "Rose family", Rose, 5.0, [0.0, 200.0, 600.0, 850.0, 9000.0], -20.0, 1.0, 1.6, 900.0, ("", 0.0), true, false, false, [0.95, 0.55, 0.45], 1.1, (300, 100), 0.0),
    // appended, so saved species indices never shift
    sp!("Cabbage", "Brassica", Veg, 4.0, [50.0, 120.0, 700.0, 9000.0, 9000.0], -8.0, 1.1, 1.7, 1200.0, ("cabbages", 2.0), false, false, false, [0.45, 0.6, 0.35], 0.35, (80, 200), 1.5),
];
pub const HERITAGE_TOMATO: usize = 1;
pub const HERITAGE_ROSE: usize = 41;
pub fn species_by_name(n: &str) -> Option<usize> {
    SPECIES.iter().position(|s| s.name == n)
}
pub const STAGES: [&str; 8] = ["seed", "germinating", "seedling", "vegetative", "flowering", "fruiting", "senescent", "dead"];

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Plant {
    pub sp: u8,
    pub bed: u16,
    pub x: f32,
    pub z: f32,
    pub stage: u8,
    pub gdd: f32,
    pub bio: f32,
    pub water_stress: f32,
    pub n_stress: f32,
    pub pest: f32,
    pub pest_kind: u8, // 0 none, 1 aphids, 2 slugs, 3 caterpillars, 4 birds, 5 rabbits/deer
    pub disease: f32,
    pub fruit: f32, // kg ripe or ripening
    pub ripe: f32,  // 0-1
    pub age: f32,   // days
    pub health: f32,
    pub deadheaded: f32, // flowering extension from deadheading
    pub pruned_year: i64,
    pub bitter: bool,
}
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Bed {
    pub name: String,
    pub x0: f32,
    pub z0: f32,
    pub x1: f32,
    pub z1: f32,
    pub inside: bool,
    pub moist: f32,
    pub n: f32,
    pub om: f32,
    pub weeds: f32,
    pub mulch: f32,
    pub net: bool,
    pub fence: bool,
    pub history: Vec<(i64, String)>, // (year, family) for crop rotation
    pub disease_load: f32,
    pub ph: f32,
}
impl Bed {
    pub fn contains(&self, p: Vec2) -> bool {
        p.x >= self.x0 && p.y >= self.z0 && p.x <= self.x1 && p.y <= self.z1
    }
    pub fn area(&self) -> f32 {
        (self.x1 - self.x0) * (self.z1 - self.z0)
    }
}
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Greenhouse {
    pub t: f32,
    pub rh: f32,
    pub vents: bool,
    pub auto_vents: bool,
    pub heater: bool,
    pub shade_paint: bool,
    pub mildew: f32,
    pub broken_panes: u32,
}
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Compost {
    pub greens: f32, // kg
    pub browns: f32,
    pub moist: f32,
    pub heat: f32,
    pub done: f32, // finished compost, kg
    pub turned_day: i64,
}
/// A hedge as segments along its line: how far the growth stands out from the clipped shape, and bare wood.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Hedge {
    pub x0: f32,
    pub x1: f32,
    pub z: f32,
    pub base_h: f32,
    pub grow: Vec<f32>, // m of soft growth beyond the clipped line, per 0.5 m segment (top and outer face)
    pub top: Vec<f32>,  // clipped top height per segment
    pub bare: Vec<f32>, // 0-1: cut into old wood (brown for a season)
}
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Tree {
    pub name: String,
    pub x: f32,
    pub z: f32,
    pub sp: u8,             // species row (fruit trees) or 255 (oak)
    pub limbs: Vec<f32>,    // overgrowth per limb (water sprouts, crossing branches) 0-1
    pub rot: f32,           // from bad cuts
    pub fruit: f32,         // kg on the tree
    pub pruned_year: i64,
    pub dead: bool,
    pub felled: bool,
}

/// Build-mode placeables: (id, name, price, labour minutes, footprint w×d m).
pub const ITEMS: &[(&str, &str, f32, f32, (f32, f32))] = &[
    ("bed", "Raised bed (2.4 × 1.2 m)", 85.0, 90.0, (2.4, 1.2)),
    ("gravel", "Gravel path (2 m)", 40.0, 60.0, (2.0, 0.9)),
    ("stones", "Stepping stones (2 m)", 30.0, 30.0, (2.0, 0.6)),
    ("fence", "Fence panel (1.8 m)", 45.0, 45.0, (1.8, 0.1)),
    ("sprinkler", "Oscillating sprinkler", 25.0, 5.0, (0.3, 0.3)),
    ("drip", "Drip line (bed)", 20.0, 20.0, (2.4, 0.1)),
    ("pathlight", "Path light", 18.0, 15.0, (0.15, 0.15)),
    ("bench", "Garden bench", 140.0, 10.0, (1.5, 0.6)),
    ("butt", "Rain butt (200 L)", 55.0, 30.0, (0.6, 0.6)),
    ("pond", "Wildlife pond", 160.0, 240.0, (2.5, 1.8)),
    ("apple", "Apple sapling", 28.0, 40.0, (0.6, 0.6)),
    ("pear", "Pear sapling", 30.0, 40.0, (0.6, 0.6)),
    ("plum", "Plum sapling", 30.0, 40.0, (0.6, 0.6)),
    ("bin", "Compost bin", 45.0, 20.0, (1.0, 1.0)),
    ("potty", "Dog gravel potty area", 35.0, 60.0, (1.5, 1.5)),
    ("birdhouse", "Birdhouse", 0.0, 5.0, (0.3, 0.3)),
    ("firering", "Stone fire ring", 60.0, 120.0, (1.4, 1.4)),
    ("grill", "Gas grill", 320.0, 15.0, (1.3, 0.6)),
    ("kettle", "Charcoal kettle", 120.0, 10.0, (0.6, 0.6)),
    ("smoker", "Offset smoker", 450.0, 20.0, (1.6, 0.7)),
    ("picnic", "Picnic table", 0.0, 10.0, (1.8, 1.5)),
    ("strings", "String lights", 35.0, 30.0, (4.0, 0.1)),
    ("planter", "Planter", 0.0, 10.0, (0.8, 0.4)),
    ("doghouse", "Dog house", 0.0, 10.0, (1.0, 1.2)),
];
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Placed {
    pub id: String,
    pub x: f32,
    pub z: f32,
    pub rot: f32,
    pub on: bool,          // sprinklers, lights
    pub timer: (u8, u8),   // sprinkler start hour, minutes to run
    pub weather: f32,      // weathering (wood items)
    pub water: f32,        // rain butt litres
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Garden {
    pub beds: Vec<Bed>,
    pub plants: Vec<Plant>,
    pub gh: Greenhouse,
    pub compost: Compost,
    pub hedges: Vec<Hedge>,
    pub trees: Vec<Tree>,
    pub placed: Vec<Placed>,
    pub produce: Vec<(String, f32, f32)>, // (name, kg, quality 0-1)
    pub seeds: Vec<(u8, u32)>,            // species, packets/bulbs/plants
}

/// Daily weather the garden sees.
pub struct Day {
    pub tmin: f32,
    pub tmax: f32,
    pub rain: f32,
    pub et0: f32,
    pub rh: f32,
    pub sun: f32,       // 0-1 sunshine fraction
    pub daylen: f32,    // hours
    pub doy: f32,
    pub year: i64,
    pub hail: bool,
}

impl Garden {
    pub fn new() -> Self {
        let mut g = Garden::default();
        for i in 0..4 {
            g.beds.push(Bed { name: format!("Vegetable bed {}", i + 1), x0: 79.0 + 3.0 * i as f32, z0: 4.0, x1: 80.4 + 3.0 * i as f32, z1: 14.0, moist: 0.5, n: 0.5, om: 0.4, weeds: 0.7, ph: 6.6, ..Default::default() });
        }
        g.beds.push(Bed { name: "Greenhouse bench (north)".into(), x0: 62.5, z0: 10.8, x1: 75.5, z1: 12.4, inside: true, moist: 0.4, n: 0.5, om: 0.5, ph: 6.5, ..Default::default() });
        g.beds.push(Bed { name: "Greenhouse bench (south)".into(), x0: 62.5, z0: 3.6, x1: 75.5, z1: 5.2, inside: true, moist: 0.4, n: 0.5, om: 0.5, ph: 6.5, ..Default::default() });
        g.beds.push(Bed { name: "Front border".into(), x0: 18.6, z0: 12.2, x1: 19.95, z1: 17.6, moist: 0.5, n: 0.5, om: 0.4, weeds: 0.3, ph: 6.8, ..Default::default() });
        g.beds.push(Bed { name: "Porch border".into(), x0: 20.25, z0: 19.75, x1: 21.65, z1: 24.35, moist: 0.5, n: 0.5, om: 0.4, weeds: 0.3, ph: 6.8, ..Default::default() });
        g.beds.push(Bed { name: "Old rose bed".into(), x0: 44.0, z0: 30.0, x1: 50.0, z1: 32.0, moist: 0.5, n: 0.4, om: 0.3, weeds: 0.9, ph: 6.4, ..Default::default() });
        // the existing border flowers and a little veg left by the last owner
        for (k, sp) in ["Lavender", "Peony", "Echinacea", "Hosta", "Delphinium", "Lavender", "Peony", "Echinacea"].iter().enumerate() {
            let at = if k < 4 { Vec2::new(19.25, 12.8 + k as f32 * 1.4) } else { Vec2::new(20.95, 20.3 + (k - 4) as f32 * 1.3) };
            g.plant(species_by_name(sp).unwrap(), 6, at, 600.0, 2025);
        }
        // the kitchen garden the last owner left growing: two rows a bed, established but not yet ready
        let row = |g: &mut Garden, sp: &str, bed: usize, xs: &[f32], z0: f32, z1: f32, step: f32, gdd: f32, grown: f32| {
            let sp = species_by_name(sp).unwrap();
            let mut z = z0;
            while z <= z1 + 1e-3 {
                for (k, &x) in xs.iter().enumerate() {
                    g.plant(sp, bed, Vec2::new(x, z + (k as f32 * 0.5 - 0.25) * step * 0.3), gdd, 2025);
                    g.plants.last_mut().unwrap().bio = SPECIES[sp].max_bio * grown;
                }
                z += step;
            }
        };
        row(&mut g, "Cabbage", 0, &[79.35, 80.05], 4.55, 13.45, 0.6, 520.0, 0.5);
        row(&mut g, "Lettuce", 1, &[82.35, 83.05], 4.45, 8.65, 0.35, 330.0, 0.55);
        row(&mut g, "Beetroot", 1, &[82.35, 83.05], 9.3, 13.6, 0.3, 450.0, 0.5);
        row(&mut g, "Strawberry", 2, &[85.35, 86.05], 4.5, 8.5, 0.5, 500.0, 0.6);
        row(&mut g, "Onion", 2, &[85.45, 85.95], 9.2, 13.6, 0.22, 600.0, 0.55);
        // full borders in flower: front of the bay and either side of the porch path
        let flowers = |g: &mut Garden, bed: usize, xs: &[f32], z0: f32, z1: f32, mix: &[&str]| {
            let mut z = z0;
            let mut k = 0;
            while z <= z1 + 1e-3 {
                for &x in xs {
                    let sp = species_by_name(mix[k % mix.len()]).unwrap();
                    g.plant(sp, bed, Vec2::new(x, z), SPECIES[sp].gdd[3] + 60.0, 2025);
                    g.plants.last_mut().unwrap().bio = SPECIES[sp].max_bio * 0.75;
                    k += 1;
                }
                z += 0.55;
            }
        };
        flowers(&mut g, 6, &[18.85, 19.7], 12.5, 17.3, &["Tulip", "Marigold", "Lavender", "Zinnia", "Echinacea", "Cosmos"]);
        flowers(&mut g, 7, &[20.5, 21.4], 20.0, 24.1, &["Petunia", "Daffodil", "Zinnia", "Lavender", "Marigold", "Tulip"]);
        g.plant(species_by_name("Mint").unwrap(), 3, Vec2::new(88.7, 5.0), 400.0, 2025);
        row(&mut g, "Carrot", 3, &[88.45, 88.95], 6.2, 13.6, 0.22, 500.0, 0.55);
        g.hedges.push(Hedge { x0: 0.0, x1: 135.0, z: 59.5, base_h: 1.8, grow: vec![0.25; 270], top: vec![1.8; 270], bare: vec![0.0; 270] });
        let tree = |name: &str, x: f32, z: f32, sp: u8| Tree { name: name.into(), x, z, sp, limbs: vec![0.6; 6], pruned_year: -1, ..Default::default() };
        g.trees.push(tree("Oak", 63.0, 46.0, 255));
        g.trees.push(tree("Old apple", 50.0, 38.0, 21));
        for (k, (x, z)) in [(101.0, 42.0), (106.0, 42.0), (111.0, 42.0), (101.0, 50.0), (106.0, 50.0)].iter().enumerate() {
            g.trees.push(tree(&format!("Orchard {}", ["apple", "pear", "plum", "apple", "pear"][k]), *x, *z, [21u8, 22, 23, 21, 22][k]));
        }
        let mut dead = tree("Dead plum", 111.0, 50.0, 23);
        dead.dead = true;
        g.trees.push(dead);
        g.gh = Greenhouse { t: 12.0, rh: 0.6, ..Default::default() };
        g.compost = Compost { greens: 40.0, browns: 30.0, moist: 0.5, done: 20.0, ..Default::default() };
        g.seeds = vec![(0, 1), (6, 1), (9, 1), (24, 1)];
        g
    }
    pub fn plant(&mut self, sp: usize, bed: usize, p: Vec2, gdd: f32, year: i64) {
        let s = &SPECIES[sp];
        let stage = stage_for(s, gdd);
        self.plants.push(Plant {
            sp: sp as u8, bed: bed as u16, x: p.x, z: p.y, stage, gdd, bio: if gdd > 0.0 { s.max_bio * (gdd / s.gdd[3]).min(1.0) * 0.6 } else { 0.5 }, water_stress: 0.0, n_stress: 0.0, pest: 0.0, pest_kind: 0,
            disease: 0.0, fruit: 0.0, ripe: 0.0, age: 0.0, health: 1.0, deadheaded: 0.0, pruned_year: -1, bitter: false,
        });
        if let Some(b) = self.beds.get_mut(bed) {
            // crop rotation: the same family in this bed last year brings its soil-borne disease back
            if s.kind != Kind::Tree && b.history.iter().any(|h| h.1 == s.family && h.0 == year - 1) {
                b.disease_load = (b.disease_load + 0.35).min(1.0);
            }
            if !b.history.iter().any(|h| h.1 == s.family && h.0 == year) {
                b.history.push((year, s.family.to_string()));
            }
        }
    }
    pub fn bed_at(&self, p: Vec2) -> Option<usize> {
        self.beds.iter().position(|b| b.contains(p))
    }
    pub fn plant_near(&self, p: Vec2, r: f32) -> Option<usize> {
        self.plants.iter().enumerate().filter(|(_, pl)| Vec2::new(pl.x, pl.z).distance(p) < r).min_by(|a, b| Vec2::new(a.1.x, a.1.z).distance(p).total_cmp(&Vec2::new(b.1.x, b.1.z).distance(p))).map(|(i, _)| i)
    }

    /// Greenhouse microclimate for an hour: inside = outside + solar gain (cut by dirty glass and shade paint) − ventilation + heater.
    pub fn greenhouse_hour(&mut self, t_out: f32, rh_out: f32, sun_up: f32, cloud: f32, glass_clean: f32) {
        let gh = &mut self.gh;
        let gain = 18.0 * sun_up * (1.0 - 0.7 * cloud) * (0.4 + 0.6 * glass_clean) * if gh.shade_paint { 0.55 } else { 1.0 } * (1.0 - 0.03 * gh.broken_panes as f32);
        if gh.auto_vents {
            gh.vents = gh.t > 24.0;
        }
        let vent = if gh.vents { 0.6 } else { 0.08 } + 0.02 * gh.broken_panes as f32;
        let target = t_out + gain;
        gh.t += (target - gh.t) * 0.5 - (gh.t - t_out) * vent * 0.5;
        if gh.heater && gh.t < 6.0 {
            gh.t = 6.0;
        }
        gh.rh = (gh.rh + if gh.vents { (rh_out - gh.rh) * 0.5 } else { 0.04 }).clamp(0.2, 1.0);
        if gh.rh > 0.85 && !gh.vents && gh.t > 12.0 {
            // mildew wants warm, damp, still air: a cold shut greenhouse is damp but nothing grows
            gh.mildew = (gh.mildew + 0.01).min(1.0);
        } else {
            gh.mildew = (gh.mildew - 0.005).max(0.0);
        }
    }

    /// One day of growth for every plant, bed water and weeds, compost, hedges and trees.
    /// `bed_sun(bed)` is the light fraction a bed gets (shade, dirty greenhouse glass). Returns notable events.
    pub fn daily(&mut self, d: &Day, rng: &mut impl FnMut() -> f32, bed_sun: &dyn Fn(&Bed) -> f32, watered: &[f32]) -> Vec<String> {
        let mut ev = vec![];
        let gh_t = (self.gh.t, self.gh.t + 6.0);
        // beds: water balance and weeds
        for (k, b) in self.beds.iter_mut().enumerate() {
            let inflow = if b.inside { 0.0 } else { d.rain } + watered.get(k).copied().unwrap_or(0.0);
            let et = d.et0 * if b.inside { 1.3 } else { 1.0 } * (1.0 - b.mulch * 0.35);
            b.moist = (b.moist + (inflow - et) / 25.0).clamp(0.0, 1.2);
            if !b.inside && d.tmax > 8.0 {
                b.weeds = (b.weeds + 0.02 * (1.0 - b.mulch * 0.8)).min(1.0);
            }
            b.mulch = (b.mulch - 0.003).max(0.0);
            b.n = (b.n - 0.004).max(0.0);
        }
        let mut harvest_ready = 0;
        for p in self.plants.iter_mut() {
            if p.stage == 7 {
                continue;
            }
            let s = &SPECIES[p.sp as usize];
            let Some(b) = self.beds.get(p.bed as usize) else { continue };
            let (tmin, tmax) = if b.inside { gh_t } else { (d.tmin, d.tmax) };
            p.age += 1.0;
            // frost and heat
            if tmin < s.frost {
                p.health -= ((s.frost - tmin) * 0.35).min(1.0);
                if p.health <= 0.0 {
                    p.stage = 7;
                    ev.push(format!("Frost killed the {}", s.name.to_lowercase()));
                    continue;
                }
            }
            if b.inside && tmax > 38.0 {
                p.health -= 0.1; // scorched under unshaded glass
            }
            // bulbs and perennials rest in winter
            let dormant = (s.perennial || s.kind == Kind::Bulb) && d.tmax < s.base_t + 3.0;
            let gdd = (((tmin + tmax) * 0.5) - s.base_t).max(0.0);
            if !dormant {
                p.gdd += gdd;
            }
            let water = (b.moist / (0.35 * s.water)).min(1.0) * if b.moist > 1.05 { 0.6 } else { 1.0 };
            let nitro = (b.n / 0.35).min(1.0).max(if s.family == "Legume" { 0.8 } else { 0.0 });
            p.water_stress = 1.0 - water;
            p.n_stress = 1.0 - nitro;
            let mut light = bed_sun(b) * d.sun.max(0.25);
            if s.acid && b.ph > 6.0 {
                light *= (1.0 - (b.ph - 6.0) * 0.4).max(0.2); // blueberries yellow (lime-induced chlorosis) in neutral soil
            }
            let competition = 1.0 - b.weeds * 0.5;
            if !dormant && p.stage >= 2 {
                p.bio = (p.bio + s.rue * light * water.min(nitro.max(0.15)) * competition * p.health * 4.0).min(s.max_bio);
            }
            let new_stage = stage_for(s, p.gdd);
            if new_stage > p.stage && p.stage < 6 {
                p.stage = new_stage;
            }
            // long hot days bolt lettuce and spinach
            if s.bolts && d.daylen > 14.5 && tmax > 24.0 && p.stage >= 3 && rng() < 0.15 {
                p.stage = 6;
                p.bitter = true;
                ev.push(format!("The {} bolted in the heat", s.name.to_lowercase()));
            }
            // fruit set and ripening
            if p.stage >= 5 && s.harvest.1 > 0.0 && s.kind != Kind::Veg {
                p.fruit = (p.fruit + p.bio * 0.004 * water * p.health).min(p.bio * 0.6 / 1000.0 * 4.0 + 0.3);
                p.ripe = (p.ripe + 0.06).min(1.0);
                if p.ripe >= 1.0 {
                    harvest_ready += 1;
                }
            }
            if s.kind == Kind::Veg && p.stage >= 3 && p.bio > s.max_bio * 0.7 {
                p.ripe = 1.0;
            }
            // flowering lasts; deadheading extends it, then the plant sets seed and fades
            if matches!(s.kind, Kind::Annual | Kind::Perennial | Kind::Rose) && p.stage == 5 {
                p.deadheaded -= 1.0;
                if p.deadheaded < -25.0 {
                    p.stage = if s.perennial { 3 } else { 6 };
                    p.gdd = s.gdd[2];
                    p.deadheaded = 0.0;
                }
            }
            // pests and disease
            let r = rng();
            if p.pest_kind == 0 && r < 0.02 {
                p.pest_kind = if d.rain > 5.0 && p.stage <= 3 { 2 } else if tmax > 20.0 && s.family == "Brassica" { 3 } else if s.kind == Kind::Fruit && !b.net && p.ripe > 0.5 { 4 } else if !b.fence && rng() < 0.3 { 5 } else { 1 };
            }
            if p.pest_kind > 0 {
                p.pest = (p.pest + 0.05).min(1.0);
                p.bio *= 1.0 - p.pest * 0.03;
                if p.pest_kind == 4 {
                    p.fruit *= 0.85;
                }
            }
            let humid_warm = d.rh > 0.85 && tmax > 18.0;
            if (humid_warm && s.family == "Nightshade" && !b.inside) || (b.inside && self.gh.mildew > 0.5) {
                p.disease = (p.disease + 0.05 + b.disease_load * 0.05).min(1.0);
            }
            p.health = (p.health + 0.02 - p.disease * 0.06 - p.water_stress * 0.05).clamp(0.0, 1.0);
            if p.health <= 0.0 {
                p.stage = 7;
            }
            // annuals finish their life
            if !s.perennial && p.stage == 6 && rng() < 0.05 {
                p.stage = 7;
            }
        }
        if harvest_ready > 0 && d.doy as i32 % 3 == 0 {
            ev.push(format!("{harvest_ready} plants ready to harvest"));
        }
        // compost: balance carbon and nitrogen, keep it moist, turn it
        let c = &mut self.compost;
        let ratio = c.browns / c.greens.max(1.0);
        let balance = 1.0 - (ratio - 2.0).abs() / 3.0;
        let aer = if (d.doy as i64 - c.turned_day).abs() < 7 { 1.0 } else { 0.5 };
        c.moist = (c.moist + d.rain / 40.0 - 0.02).clamp(0.0, 1.0);
        let rate = 0.01 * balance.max(0.1) * aer * (1.0 - (c.moist - 0.55).abs()).max(0.2) * if d.tmax > 10.0 { 1.0 } else { 0.4 };
        c.heat = 20.0 + 45.0 * rate / 0.01 * aer;
        let made = (c.greens + c.browns) * rate;
        let gfrac = c.greens / (c.greens + c.browns).max(1.0);
        c.greens = (c.greens - made * gfrac).max(0.0);
        c.browns = (c.browns - made * (1.0 - gfrac)).max(0.0);
        c.done += made * 0.5;
        // hedges grow in the growing season
        let growing = d.tmax > 10.0 && d.doy > 90.0 && d.doy < 290.0;
        for h in self.hedges.iter_mut() {
            for k in 0..h.grow.len() {
                if growing {
                    h.grow[k] = (h.grow[k] + 0.006).min(0.9);
                    h.bare[k] = (h.bare[k] - 0.004).max(0.0);
                }
            }
        }
        for t in self.trees.iter_mut().filter(|t| !t.dead) {
            if growing {
                for l in t.limbs.iter_mut() {
                    *l = (*l + 0.002).min(1.0);
                }
            }
            if t.sp < 255 {
                let s = &SPECIES[t.sp as usize];
                let overgrown = t.limbs.iter().sum::<f32>() / t.limbs.len().max(1) as f32;
                if (200.0..270.0).contains(&d.doy) {
                    t.fruit = (t.fruit + 0.6 * (1.0 - overgrown * 0.6) * (1.0 - t.rot)).min(60.0);
                }
                let _ = s;
                if d.doy > 300.0 && t.fruit > 0.0 {
                    t.fruit *= 0.9; // windfalls rot on the ground
                }
            }
            t.rot = (t.rot + if t.rot > 0.0 { 0.001 } else { 0.0 }).min(1.0);
        }
        // hail cracks panes
        if d.hail {
            self.gh.broken_panes += 1 + (rng() * 3.0) as u32;
            ev.push("Hail cracked greenhouse panes".into());
        }
        self.plants.retain(|p| !(p.stage == 7 && p.age > 400.0));
        ev
    }

    /// Harvest a plant: graded produce into the basket. Returns (name, kg, quality).
    pub fn harvest(&mut self, i: usize) -> Option<(String, f32, f32)> {
        let p = self.plants.get_mut(i)?;
        let s = &SPECIES[p.sp as usize];
        if s.harvest.1 <= 0.0 || p.ripe < 0.95 {
            return None;
        }
        let kg = if s.kind == Kind::Veg { p.bio / 1000.0 } else { p.fruit };
        let q = (p.health * (1.0 - p.pest * 0.5) * (1.0 - p.disease * 0.6) * if p.bitter { 0.4 } else { 1.0 }).clamp(0.05, 1.0);
        if s.kind == Kind::Veg {
            p.stage = 7;
        } else {
            p.fruit = 0.0;
            p.ripe = 0.0;
        }
        let item = (s.harvest.0.to_string(), kg.max(0.05), q);
        match self.produce.iter_mut().find(|x| x.0 == item.0) {
            Some(e) => {
                e.2 = (e.2 * e.1 + q * item.1) / (e.1 + item.1);
                e.1 += item.1;
            }
            None => self.produce.push(item.clone()),
        }
        Some(item)
    }

    /// Hedge trimmer pass at `p`, cutting to height `cut_h`; cutting below the soft growth into old wood leaves it bare.
    pub fn trim_hedge(&mut self, p: Vec2, cut_h: f32, side: bool) -> Option<f32> {
        for h in self.hedges.iter_mut() {
            if (p.y - h.z).abs() > 1.6 || p.x < h.x0 || p.x > h.x1 {
                continue;
            }
            let k = (((p.x - h.x0) / 0.5) as usize).min(h.grow.len() - 1);
            let mut removed = 0.0;
            for kk in k.saturating_sub(1)..=(k + 1).min(h.grow.len() - 1) {
                removed += h.grow[kk];
                if side {
                    h.grow[kk] = 0.0;
                } else {
                    if cut_h < h.top[kk] - 0.15 {
                        h.bare[kk] = 1.0; // into old bare wood: a season to green up again
                    }
                    h.top[kk] = cut_h.clamp(0.8, h.base_h + 0.6);
                    h.grow[kk] = 0.0;
                }
            }
            return Some(removed);
        }
        None
    }
}
fn stage_for(s: &Species, gdd: f32) -> u8 {
    let mut st = 0;
    for (k, g) in s.gdd.iter().enumerate() {
        if gdd >= *g {
            st = k as u8 + 1;
        }
    }
    st.min(5)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tomato_grows_from_seed_to_harvest_in_a_season() {
        let mut g = Garden::new();
        g.plants.clear();
        g.plant(0, 0, Vec2::new(79.7, 6.0), 0.0, 2026);
        g.beds[0].weeds = 0.0;
        let mut seed = 1u64;
        let mut rng = || {
            seed = crate::sim::hash(seed);
            (seed >> 40) as f32 / 16_777_216.0 * 0.5 + 0.5 // fewer pests for the test
        };
        let mut harvested = None;
        for day in 120..290 {
            let warm = 12.0 + 10.0 * ((day as f32 - 110.0) / 180.0 * std::f32::consts::PI).sin();
            let d = Day { tmin: warm - 5.0, tmax: warm + 6.0, rain: if day % 5 == 0 { 8.0 } else { 0.0 }, et0: 3.0, rh: 0.6, sun: 0.7, daylen: 15.0, doy: day as f32, year: 2026, hail: false };
            g.beds[0].n = 0.6;
            g.daily(&d, &mut rng, &|_| 1.0, &[3.0]);
            if harvested.is_none() && g.plants[0].ripe >= 1.0 {
                harvested = g.harvest(0);
            }
        }
        let (name, kg, q) = harvested.expect("ripe tomatoes by autumn");
        assert_eq!(name, "tomatoes");
        assert!(kg > 0.3 && q > 0.2, "{kg} kg at quality {q}");
        assert_eq!(SPECIES.len(), 43);
    }
}
