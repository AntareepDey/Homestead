//! Loops (doc: Economy, curb appeal and neglect): difficulty presets with separate toggles, money (salary, bills,
//! shop with next-morning delivery, second-hand market), fines and letters, and the lawn rival next door.
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Rules {
    pub preset: u8, // 0 Zen, 1 Homeowner, 2 Hardcore
    pub money: bool,
    pub appeal: bool,
    pub neglect: bool,
    pub fines: bool,
    pub auto_return: bool,
}
impl Default for Rules {
    fn default() -> Self {
        Rules::preset(1)
    }
}
pub const PRESETS: [&str; 3] = ["Zen", "Homeowner", "Hardcore"];
impl Rules {
    pub fn preset(p: u8) -> Self {
        match p {
            0 => Rules { preset: 0, money: false, appeal: true, neglect: true, fines: false, auto_return: true },
            2 => Rules { preset: 2, money: true, appeal: true, neglect: true, fines: true, auto_return: false },
            _ => Rules { preset: 1, money: true, appeal: true, neglect: true, fines: true, auto_return: false },
        }
    }
    /// Neglect speed: Zen decays at half speed, Hardcore at full speed with slow recovery.
    pub fn decay(&self) -> f32 {
        if !self.neglect { 0.0 } else if self.preset == 0 { 0.5 } else { 1.0 }
    }
    pub fn price_mult(&self) -> f32 {
        if self.preset == 2 { 1.25 } else { 1.0 }
    }
    pub fn salary(&self) -> f32 {
        match self.preset {
            2 => 380.0,
            _ => 620.0,
        }
    }
}

/// Shop catalogue: (id, name, category, price, unit). Tools unlock tiers; consumables stack in the inventory.
pub const CATALOGUE: &[(&str, &str, &str, f32, &str)] = &[
    // tools and machines
    ("mower_p", "Self-propelled petrol mower", "Tools", 420.0, ""),
    ("rider", "Ride-on lawn tractor", "Tools", 2400.0, ""),
    ("robot", "Robot mower + boundary wire", "Tools", 1100.0, ""),
    ("trimmer", "String trimmer / edger", "Tools", 140.0, ""),
    ("blower", "Battery leaf blower", "Tools", 120.0, ""),
    ("hedge", "Electric hedge trimmer", "Tools", 110.0, ""),
    ("chainsaw", "Chainsaw", "Tools", 260.0, ""),
    ("aerator", "Hollow-tine aerator", "Tools", 75.0, ""),
    ("scarifier", "Electric scarifier", "Tools", 160.0, ""),
    ("gas_washer", "Gas pressure washer 3,100 PSI", "Tools", 540.0, ""),
    ("hot_washer", "Hot-water pressure washer", "Tools", 1600.0, ""),
    ("surface_cleaner", "Surface cleaner attachment", "Tools", 90.0, ""),
    ("lance", "Extension lance", "Tools", 60.0, ""),
    ("auto_vents", "Automatic greenhouse vent openers", "Tools", 65.0, ""),
    ("gh_heater", "Greenhouse heater", "Tools", 130.0, ""),
    ("ladder", "Extension ladder", "Tools", 150.0, ""),
    ("camera", "Mirrorless camera", "Tools", 650.0, ""),
    ("radio", "Portable radio", "Tools", 45.0, ""),
    ("auger", "Post-hole auger", "Tools", 70.0, ""),
    ("maul", "Splitting maul", "Tools", 45.0, ""),
    // lawn
    ("fert", "Lawn fertiliser (10 kg)", "Lawn", 28.0, "bag"),
    ("grass_seed", "Grass seed (2 kg)", "Lawn", 22.0, "bag"),
    ("turf", "Turf roll (1 m²)", "Lawn", 6.0, "roll"),
    ("lime", "Garden lime (20 kg)", "Lawn", 12.0, "bag"),
    ("sulfur", "Soil sulfur (5 kg)", "Lawn", 15.0, "bag"),
    ("nematodes", "Grub nematodes", "Lawn", 30.0, "pack"),
    ("fungicide", "Lawn fungicide", "Lawn", 24.0, "bottle"),
    ("herbicide", "Spot weedkiller", "Lawn", 12.0, "bottle"),
    ("test_strips", "Soil test strips (10)", "Lawn", 9.0, "pack"),
    ("lab_test", "Soil lab test", "Lawn", 25.0, "test"),
    ("topsoil", "Topsoil (bulk bag 0.5 m³)", "Lawn", 55.0, "bag"),
    ("grit", "Rock salt grit (25 kg)", "Lawn", 8.0, "bag"),
    ("trimmer_line", "Trimmer line", "Lawn", 7.0, "spool"),
    // garden
    ("mulch", "Bark mulch (60 L)", "Garden", 7.0, "bag"),
    ("compost_bag", "Multipurpose compost", "Garden", 6.0, "bag"),
    ("netting", "Fruit netting", "Garden", 12.0, "roll"),
    ("bed_fence", "Rabbit fence for a bed", "Garden", 25.0, "kit"),
    ("slug_pellets", "Wildlife-safe slug pellets", "Garden", 6.0, "tub"),
    ("shade_paint", "Greenhouse shade paint", "Garden", 14.0, "tin"),
    ("glass_pane", "Greenhouse pane", "Garden", 18.0, "pane"),
    // house and projects
    ("lumber", "Treated lumber (10 lengths)", "Build", 60.0, "pack"),
    ("concrete", "Concrete mix (25 kg)", "Build", 7.0, "bag"),
    ("posts", "Fence posts (4)", "Build", 40.0, "pack"),
    ("stain", "Deck and fence stain (5 L)", "Build", 38.0, "tin"),
    ("sealcoat", "Driveway sealcoat (20 L)", "Build", 45.0, "tub"),
    ("paint", "Exterior paint (2.5 L)", "Build", 32.0, "tin"),
    ("crack_filler", "Concrete crack filler", "Build", 10.0, "tube"),
    ("led_bulb", "LED bulb", "Build", 6.0, "bulb"),
    ("stabiliser", "Fuel stabiliser", "Build", 9.0, "bottle"),
    ("fuel", "Petrol (5 L can)", "Build", 9.0, "can"),
    ("bar_oil", "Chain bar oil", "Build", 8.0, "bottle"),
    // kitchen and evenings
    ("groceries", "Weekly groceries", "Home", 65.0, "order"),
    ("beer", "Beer (6)", "Home", 9.0, "pack"),
    ("na_beer", "Alcohol-free beer (6)", "Home", 8.0, "pack"),
    ("soda", "Soda (6)", "Home", 5.0, "pack"),
    ("iced_tea", "Iced tea (6)", "Home", 5.0, "pack"),
    ("lemonade", "Lemonade (6)", "Home", 5.0, "pack"),
    ("coffee", "Coffee beans", "Home", 8.0, "bag"),
    ("charcoal", "Charcoal (10 kg)", "Home", 14.0, "bag"),
    ("brisket", "Brisket (5 kg)", "Home", 55.0, "cut"),
    ("steaks", "Steaks (2)", "Home", 18.0, "pack"),
    ("burgers", "Burgers (6)", "Home", 9.0, "pack"),
    ("dog_food", "Dog food (12 kg)", "Home", 38.0, "bag"),
    ("dog_toy", "Tennis balls", "Home", 6.0, "pack"),
];
pub fn item(id: &str) -> Option<&'static (&'static str, &'static str, &'static str, f32, &'static str)> {
    CATALOGUE.iter().find(|c| c.0 == id)
}
/// Tools you start with (doc: tier 1 kit).
pub const START_TOOLS: &[&str] = &["washer_e", "mower_reel", "mower_e", "shovel", "spreader", "rake", "hose", "spade", "soil_kit", "shears", "saw"];

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Order {
    pub id: String,
    pub qty: u32,
    pub due_day: i64,
    pub used: Option<u64>, // second-hand listing seed
}
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Listing {
    pub id: String,
    pub price: f32,
    pub seed: u64,
    pub until_day: i64,
}
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Rival {
    pub score: f32, // his curb appeal
    pub relation: f32, // 0-1
    pub wins: u32,     // months you beat him
    pub last_month: i64,
    pub sign: bool,    // the Yard of the Month sign is on YOUR lawn
}
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Economy {
    pub balance: f32,
    pub ledger: Vec<(i64, String, f32)>, // (day, what, amount)
    pub inv: Vec<(String, f32)>,         // consumables and owned tools
    pub orders: Vec<Order>,
    pub market: Vec<Listing>,
    pub water_l: f32,  // metered this quarter
    pub power_kwh: f32,
    pub fuel_l: f32,
    pub warnings: u32, // council reminders before fines
    pub last_salary_day: i64,
    pub rival: Rival,
}
impl Economy {
    pub fn new(seed: u64) -> Self {
        let mut e = Economy { balance: 1500.0, rival: Rival { score: 82.0, relation: 0.3, ..Default::default() }, ..Default::default() };
        for t in START_TOOLS {
            e.add(t, 1.0);
        }
        for (id, n) in [("fert", 1.0), ("grass_seed", 1.0), ("grit", 2.0), ("test_strips", 10.0), ("fuel", 1.0), ("trimmer_line", 1.0), ("coffee", 1.0), ("soda", 6.0), ("beer", 6.0), ("dog_food", 1.0), ("led_bulb", 2.0), ("topsoil", 0.0)] {
            e.add(id, n);
        }
        let _ = seed;
        e
    }
    pub fn count(&self, id: &str) -> f32 {
        self.inv.iter().find(|i| i.0 == id).map_or(0.0, |i| i.1)
    }
    pub fn has(&self, id: &str) -> bool {
        self.count(id) > 0.0
    }
    pub fn add(&mut self, id: &str, n: f32) {
        match self.inv.iter_mut().find(|i| i.0 == id) {
            Some(i) => i.1 += n,
            None => self.inv.push((id.to_string(), n)),
        }
    }
    /// Use up `n` of a consumable; false if there isn't enough.
    pub fn take(&mut self, id: &str, n: f32) -> bool {
        match self.inv.iter_mut().find(|i| i.0 == id && i.1 >= n - 1e-4) {
            Some(i) => {
                i.1 -= n;
                true
            }
            None => false,
        }
    }
    pub fn pay(&mut self, rules: &Rules, day: i64, what: &str, amount: f32) -> bool {
        if !rules.money {
            return true;
        }
        if self.balance < amount && amount > 0.0 {
            return false;
        }
        self.balance -= amount;
        self.ledger.push((day, what.to_string(), -amount));
        if self.ledger.len() > 200 {
            self.ledger.remove(0);
        }
        true
    }
    pub fn earn(&mut self, day: i64, what: &str, amount: f32) {
        self.balance += amount;
        self.ledger.push((day, what.to_string(), amount));
    }
    /// Order from the catalogue: paid now, delivered to the driveway next morning.
    pub fn order(&mut self, rules: &Rules, day: i64, id: &str, qty: u32) -> Result<(), String> {
        let it = item(id).ok_or("unknown item")?;
        let total = it.3 * qty as f32 * rules.price_mult() + if rules.money { 4.95 } else { 0.0 };
        if !self.pay(rules, day, &format!("{} × {}", it.1, qty), total) {
            return Err(format!("Not enough money: {:.2} needed", total));
        }
        self.orders.push(Order { id: id.into(), qty, due_day: day + 1, used: None });
        Ok(())
    }
    pub fn buy_used(&mut self, rules: &Rules, day: i64, k: usize) -> Result<Listing, String> {
        let l = self.market.get(k).cloned().ok_or("listing gone")?;
        if !self.pay(rules, day, &format!("Used {}", item(&l.id).map_or("tool", |i| i.1)), l.price) {
            return Err("Not enough money".into());
        }
        self.market.remove(k);
        self.orders.push(Order { id: l.id.clone(), qty: 1, due_day: day + 1, used: Some(l.seed) });
        Ok(l)
    }
    /// Morning: arriving deliveries (returned so the world can put boxes on the driveway).
    pub fn deliveries(&mut self, day: i64) -> Vec<Order> {
        let (due, keep): (Vec<_>, Vec<_>) = self.orders.drain(..).partition(|o| o.due_day <= day);
        self.orders = keep;
        due
    }
    /// Weekly and monthly money: salary on Fridays, quarterly utility bills, monthly property tax, market refresh.
    pub fn daily(&mut self, rules: &Rules, day: i64, weekday: u32, month_day: u32, seed: u64) -> Vec<String> {
        let mut ev = vec![];
        if !rules.money {
            return ev;
        }
        if weekday == 4 && self.last_salary_day != day {
            self.last_salary_day = day;
            self.earn(day, "Salary", rules.salary());
            ev.push(format!("Payday: +£{:.0}", rules.salary()));
        }
        if month_day == 1 {
            let tax = if rules.preset == 2 { 180.0 } else { 140.0 };
            self.pay(rules, day, "Property tax", tax);
            if day % 91 < 31 {
                let water = self.water_l / 1000.0 * 3.2;
                let power = self.power_kwh * 0.28;
                self.pay(rules, day, &format!("Water ({:.1} m³)", self.water_l / 1000.0), water);
                self.pay(rules, day, &format!("Electricity ({:.0} kWh)", self.power_kwh), power + 25.0);
                self.water_l = 0.0;
                self.power_kwh = 0.0;
                ev.push(format!("Quarterly bills: water £{water:.0}, electricity £{:.0}", power + 25.0));
            }
        }
        // the second-hand marketplace turns over
        self.market.retain(|l| l.until_day >= day);
        if self.market.len() < 4 {
            let pool = ["mower_p", "trimmer", "chainsaw", "blower", "hedge", "rider", "gas_washer", "aerator", "scarifier"];
            let s = crate::sim::hash(seed ^ day as u64);
            let id = pool[(s % pool.len() as u64) as usize];
            let base = item(id).map_or(100.0, |i| i.3);
            self.market.push(Listing { id: id.into(), price: (base * (0.35 + (s >> 20) as f32 % 30.0 / 100.0)).round(), seed: s, until_day: day + 5 });
        }
        ev
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn money_loop_and_delivery() {
        let rules = Rules::default();
        let mut e = Economy::new(1);
        let b0 = e.balance;
        e.order(&rules, 10, "fert", 2).unwrap();
        assert!(e.balance < b0 - 55.0);
        assert!(e.deliveries(10).is_empty());
        let d = e.deliveries(11);
        assert_eq!(d.len(), 1);
        e.daily(&rules, 12, 4, 5, 3);
        assert!(e.balance > b0, "Friday salary");
        let zen = Rules::preset(0);
        let b = e.balance;
        e.order(&zen, 13, "rider", 1).unwrap();
        assert_eq!(e.balance, b, "Zen: everything is free");
        assert!(e.order(&rules, 13, "rider", 10).is_err(), "can't afford ten ride-ons");
    }
}
