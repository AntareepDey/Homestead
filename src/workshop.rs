//! The shared workbench and part-graph framework (doc: The garage workshop). Every repairable object is data:
//! parts with a condition, wear rates and the operations that act on them; symptoms come from part states.
//! A new repairable thing is a new row in `TEMPLATES`, not a new minigame.
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Part {
    pub name: String,
    pub cond: f32, // 1 new … 0 failed
}
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Machine {
    pub id: String,
    pub name: String,
    pub parts: Vec<Part>,
    pub hours: f32,
    pub fuel_age: f32, // days since the tank was filled (petrol engines)
    pub stabiliser: bool,
    pub winterised: bool,
}

/// (part, wear per running hour, operations that apply, replacement price)
type PartRow = (&'static str, f32, &'static [Op], f32);
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Op {
    Clean,
    Replace,
    Sharpen,
    Refill,
    Adjust,
}
pub const OP_NAMES: [&str; 5] = ["Clean", "Replace", "Sharpen", "Top up", "Adjust"];
fn op_index(o: Op) -> usize {
    o as usize
}

/// Machine templates: id, name, parts.
pub const TEMPLATES: &[(&str, &str, &[PartRow])] = &[
    ("mower_e", "Electric rotary mower", &[("Blade", 0.02, &[Op::Sharpen, Op::Replace], 18.0), ("Battery", 0.004, &[Op::Replace], 95.0), ("Deck (clippings)", 0.08, &[Op::Clean], 0.0)]),
    ("mower_reel", "Push reel mower", &[("Reel blades", 0.015, &[Op::Sharpen, Op::Adjust], 40.0), ("Bottom bar", 0.01, &[Op::Adjust, Op::Replace], 25.0)]),
    (
        "mower_p",
        "Self-propelled petrol mower",
        &[
            ("Spark plug", 0.01, &[Op::Clean, Op::Replace], 6.0),
            ("Air filter", 0.03, &[Op::Clean, Op::Replace], 9.0),
            ("Engine oil", 0.02, &[Op::Refill], 8.0),
            ("Carburettor", 0.006, &[Op::Clean, Op::Adjust], 35.0),
            ("Pull cord", 0.005, &[Op::Replace], 7.0),
            ("Blade", 0.02, &[Op::Sharpen, Op::Replace], 18.0),
        ],
    ),
    (
        "rider",
        "Ride-on lawn tractor",
        &[
            ("Spark plug", 0.008, &[Op::Clean, Op::Replace], 8.0),
            ("Air filter", 0.02, &[Op::Clean, Op::Replace], 14.0),
            ("Engine oil", 0.015, &[Op::Refill], 15.0),
            ("Drive belt", 0.004, &[Op::Adjust, Op::Replace], 30.0),
            ("Blades", 0.015, &[Op::Sharpen, Op::Replace], 40.0),
            ("Battery", 0.003, &[Op::Replace], 60.0),
        ],
    ),
    ("robot", "Robot mower", &[("Blades", 0.03, &[Op::Replace], 12.0), ("Wheels", 0.004, &[Op::Clean], 0.0), ("Battery", 0.002, &[Op::Replace], 120.0)]),
    (
        "washer",
        "Pressure washer",
        &[("Pump", 0.002, &[Op::Replace], 85.0), ("Inlet filter", 0.02, &[Op::Clean, Op::Replace], 6.0), ("High-pressure hose", 0.003, &[Op::Replace], 45.0), ("Nozzles", 0.01, &[Op::Clean], 0.0)],
    ),
    ("trimmer", "String trimmer", &[("Line", 0.25, &[Op::Refill], 5.0), ("Spark plug", 0.012, &[Op::Clean, Op::Replace], 6.0), ("Air filter", 0.03, &[Op::Clean], 6.0)]),
    ("chainsaw", "Chainsaw", &[("Chain", 0.06, &[Op::Sharpen, Op::Replace], 28.0), ("Bar oil", 0.3, &[Op::Refill], 6.0), ("Spark plug", 0.012, &[Op::Clean, Op::Replace], 6.0), ("Air filter", 0.04, &[Op::Clean], 7.0)]),
    ("hedge", "Hedge trimmer", &[("Blades", 0.03, &[Op::Sharpen, Op::Clean], 30.0)]),
    ("blower", "Leaf blower", &[("Battery", 0.004, &[Op::Replace], 70.0)]),
    ("porch", "Porch light", &[("Bulb", 0.0, &[Op::Replace], 4.0), ("Photocell", 0.0, &[Op::Clean, Op::Replace], 15.0)]),
    ("flood", "Garage floodlight", &[("Bulb", 0.0, &[Op::Replace], 9.0), ("Motion sensor", 0.0, &[Op::Adjust, Op::Replace], 20.0)]),
    ("car", "Porsche Cayman GT4", &[("Engine oil", 0.0005, &[Op::Refill], 70.0), ("Tyres", 0.0002, &[Op::Replace], 1400.0), ("Wiper blades", 0.0004, &[Op::Replace], 30.0), ("Battery", 0.0001, &[Op::Replace], 180.0)]),
];

fn template(id: &str) -> Option<&'static (&'static str, &'static str, &'static [PartRow])> {
    TEMPLATES.iter().find(|t| t.0 == id)
}
impl Machine {
    pub fn new(id: &str) -> Option<Self> {
        let t = template(id)?;
        Some(Machine { id: id.into(), name: t.1.into(), parts: t.2.iter().map(|p| Part { name: p.0.into(), cond: 1.0 }).collect(), hours: 0.0, fuel_age: 0.0, stabiliser: false, winterised: false })
    }
    /// A second-hand unit: worn parts and one hidden fault.
    pub fn used(id: &str, seed: u64) -> Option<Self> {
        let mut m = Self::new(id)?;
        for (k, p) in m.parts.iter_mut().enumerate() {
            p.cond = 0.45 + ((seed >> (k * 5)) % 40) as f32 / 100.0;
        }
        let bad = (seed as usize / 7) % m.parts.len();
        m.parts[bad].cond = 0.12;
        m.hours = 120.0 + (seed % 300) as f32;
        Some(m)
    }
    pub fn part(&self, name: &str) -> f32 {
        self.parts.iter().find(|p| p.name == name).map_or(1.0, |p| p.cond)
    }
    pub fn part_mut(&mut self, name: &str) -> Option<&mut Part> {
        self.parts.iter_mut().find(|p| p.name == name)
    }
    /// Wear from running for `hours`.
    pub fn run(&mut self, hours: f32) {
        self.hours += hours;
        let t = template(&self.id).map_or(&[][..], |t| t.2);
        for (p, row) in self.parts.iter_mut().zip(t) {
            p.cond = (p.cond - row.1 * hours).max(0.0);
        }
    }
    pub fn age_day(&mut self) {
        self.fuel_age += 1.0;
    }
    /// What the machine does wrong, read from its parts (the player learns to read these).
    pub fn symptoms(&self) -> Vec<String> {
        let mut s = vec![];
        let p = |n: &str| self.part(n);
        if p("Spark plug") < 0.3 {
            s.push("Hard starting; misfires".into());
        }
        if p("Air filter") < 0.3 {
            s.push("Black smoke and loss of power: running rich".into());
        }
        if p("Engine oil") < 0.25 {
            s.push("Blue smoke: burning oil — oil is low".into());
        }
        if p("Carburettor") < 0.3 || (self.fuel_age > 30.0 && !self.stabiliser && self.parts.iter().any(|x| x.name == "Spark plug")) {
            s.push("Surging; stalls at idle (stale fuel or a gummed carburettor)".into());
        }
        if p("Blade") < 0.4 || p("Blades") < 0.4 || p("Reel blades") < 0.4 {
            s.push("Tears the grass: grey-white torn tips".into());
        }
        if p("Pump") < 0.15 {
            s.push("No pressure: the pump is cracked".into());
        }
        if p("Inlet filter") < 0.3 {
            s.push("Pulsing pressure: inlet filter clogged".into());
        }
        if p("Line") < 0.15 {
            s.push("Out of trimmer line".into());
        }
        if p("Chain") < 0.35 {
            s.push("Makes dust, not chips: blunt chain".into());
        }
        if p("Bar oil") < 0.2 {
            s.push("Bar smoking: no bar oil".into());
        }
        if p("Battery") < 0.25 {
            s.push("Battery barely holds a charge".into());
        }
        if p("Bulb") < 0.05 {
            s.push("Bulb dead".into());
        }
        if p("Drive belt") < 0.3 {
            s.push("Slips going uphill: drive belt worn".into());
        }
        if p("Tyres") < 0.25 {
            s.push("Tyres near the wear bars".into());
        }
        s
    }
    /// Will a petrol engine start on this pull?
    pub fn starts(&self, roll: f32) -> bool {
        let plug = self.part("Spark plug");
        let fuel = if self.fuel_age > 30.0 && !self.stabiliser { 0.5 } else { 1.0 };
        let carb = self.part("Carburettor");
        roll < (0.25 + plug * 0.75) * fuel * (0.4 + 0.6 * carb) * if self.winterised { 0.2 } else { 1.0 }
    }
    /// Operation at the bench on part `k`. Returns the cost (if a part was bought) or an error.
    pub fn operate(&mut self, k: usize, op: Op) -> Result<f32, String> {
        let t = template(&self.id).ok_or("unknown machine")?;
        let row = t.2.get(k).ok_or("no such part")?;
        if !row.2.contains(&op) {
            return Err(format!("You can't {} the {}", OP_NAMES[op_index(op)].to_lowercase(), row.0.to_lowercase()));
        }
        let p = &mut self.parts[k];
        let cost = match op {
            Op::Replace => {
                p.cond = 1.0;
                row.3
            }
            Op::Clean | Op::Adjust => {
                p.cond = (p.cond + 0.45).min(0.95);
                0.0
            }
            Op::Sharpen => {
                p.cond = (p.cond + 0.6).min(0.97);
                0.0
            }
            Op::Refill => {
                p.cond = 1.0;
                row.3
            }
        };
        if row.0 == "Carburettor" && op == Op::Clean {
            self.fuel_age = 0.0; // fresh fuel after cleaning out the varnish
        }
        Ok(cost)
    }
    pub fn ops(&self, k: usize) -> Vec<Op> {
        template(&self.id).and_then(|t| t.2.get(k)).map_or(vec![], |r| r.2.to_vec())
    }
    pub fn price(&self, k: usize) -> f32 {
        template(&self.id).and_then(|t| t.2.get(k)).map_or(0.0, |r| r.3)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn symptoms_follow_parts_and_bench_fixes_them() {
        let mut m = Machine::new("mower_p").unwrap();
        assert!(m.symptoms().is_empty());
        m.run(40.0);
        m.fuel_age = 45.0;
        let s = m.symptoms().join(" ");
        assert!(s.contains("smoke") && s.contains("stale fuel"), "{s}");
        let filt = m.parts.iter().position(|p| p.name == "Air filter").unwrap();
        assert!(m.operate(filt, Op::Sharpen).is_err());
        m.operate(filt, Op::Replace).unwrap();
        m.stabiliser = true;
        assert!(!m.symptoms().join(" ").contains("rich"));
        let used = Machine::used("chainsaw", 12345).unwrap();
        assert!(used.parts.iter().any(|p| p.cond < 0.2), "a used tool hides a fault");
    }
}
