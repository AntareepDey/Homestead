//! The coach: a guided first day, then one-time tips the first time the player meets a tool, a surface, a kind of
//! grime or a kind of weather. A card is plain data in the HUD (main.ts draws it); what has been taught is saved in
//! Ext, so a tip never repeats. `[K]` in a body is a key cap.
use crate::game::*;
use crate::sim::*;
use glam::{Vec2, Vec3Swizzles};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct Coach {
    /// Tips switched off in Settings.
    pub off: bool,
    /// Guided first day: 0 = not running, else the current step (1-based).
    pub guided: u8,
    /// Keys of the tips already shown.
    pub seen: Vec<String>,
    /// Chemical last put on with the soap tip, and when (game minute): drives the dwell timer.
    pub soap: Option<(u8, f64)>,
    /// Day the evening-before frost letter was sent (once a season).
    pub frost_mail: i64,
    #[serde(skip)]
    pub card: Option<Card>,
    #[serde(skip)]
    tick: f32,
    /// Grime under the middle of the fan, and the material being sprayed (set by World::spray).
    #[serde(skip)]
    pub spray_g: Option<[f32; 4]>,
    #[serde(skip)]
    pub spray_mat: Option<u32>,
    /// A surface the jet is damaging right now.
    #[serde(skip)]
    pub hurt: Option<usize>,
    /// Per grime channel: seconds of spraying at a pressure that can't shift it. Then: seconds with the surface
    /// still barely clean.
    #[serde(skip)]
    pub stuck: [f32; 4],
    #[serde(skip)]
    pub low_clean: f32,
    /// Things only the UI sees (an app opened, the watch held), reported through `coach_note`.
    #[serde(skip)]
    pub notes: Vec<String>,
    #[serde(skip)]
    spawn: Option<Vec2>,
    /// One-off moments the sim flags as they happen (a probe hit, a hole filled): kept until the tip has shown.
    #[serde(skip)]
    pub flags: Vec<&'static str>,
}

#[derive(Clone, Serialize)]
pub struct Card {
    pub key: String,
    pub title: String,
    pub body: String,
    /// Guided step (1-based), 0 for a tip.
    pub step: u8,
    pub steps: u8,
    #[serde(skip)]
    until: f32,
}

/// The guided first day: (title, body). Each step ends when `guided_done` sees it happen.
pub const STEPS: [(&str, &str); 8] = [
    ("Welcome home", "Walk with [W] [A] [S] [D]. Click the view, then move the mouse to look around. Hold [Shift] to hurry."),
    ("You've got post", "The ✉ at the top right is unread mail. Press [P] for your phone and open Mail."),
    ("Look around the lot", "Walk up to things and hold [F] to inspect them: how dirty, how long, what's wrong. Try the driveway, the red car and the front lawn."),
    ("Your jobs", "What you spot goes on your to-do list: open [P] › Chores. Curb appeal is how the neighbours rate the place from the road."),
    ("Pick a tool", "Hold [Tab] for the tool wheel, point at the pressure washer 💦 and let go. Or just press [2]."),
    ("First wash: the driveway", "Big flat floors want the surface cleaner: press [R] until the bar at the bottom says Surface cleaner, then hold the mouse button and walk it up and down in rows, twice over each. Get the driveway to 10% clean."),
    ("Check the weather", "Hold [Q] to look at your watch: the time, the weather and any warnings. Rain, frost and heat change what's worth doing today."),
    ("Call it a day", "The lot keeps living while you sleep. Go to the front door and use [P] › Clock › Go to bed."),
];

impl Coach {
    pub fn has(&self, key: &str) -> bool {
        self.seen.iter().any(|k| k == key)
    }
    fn note(&self, n: &str) -> bool {
        self.notes.iter().any(|k| k == n)
    }
    /// The sim saw a teachable moment (see `flags`).
    pub fn flag(&mut self, k: &'static str) {
        if !self.flags.contains(&k) && !self.has(k) {
            self.flags.push(k);
        }
    }
    fn flagged(&self, k: &str) -> bool {
        self.flags.iter().any(|f| *f == k)
    }
}

/// Tips that may interrupt the guided day, and the step from which they may: harm happening right now, once the
/// player knows the keys to act on it (the washer from step 5; the frost before the tutorial sends you to bed).
/// Every other tip waits until the guided day is over: the basics come first.
const URGENT: [(&str, u8); 2] = [("damage", 5), ("frost", 7)];

/// Reading time for a card: a base plus ~3 words a second.
fn read_secs(body: &str) -> f32 {
    6.0 + body.split_whitespace().count() as f32 / 3.0
}

impl World {
    /// Once a frame: advance the guided day, expire tips, and put up the next tip the player has just earned.
    pub fn coach_tick(&mut self, dt: f32) {
        let c = &mut self.x.coach;
        c.tick -= dt;
        if c.tick > 0.0 {
            return;
        }
        c.tick = 0.25;
        if c.guided > 0 && c.spawn.is_none() {
            c.spawn = Some(self.pos.xz());
        }
        // guided day: move on once the step is seen done
        let mut tip = None;
        let g = c.guided;
        if g > 0 && self.guided_done(g) {
            self.x.coach.guided = if g as usize >= STEPS.len() {
                tip = Some(("done".to_string(), "You're all set".to_string(), "From here on a tip pops up the first time you meet a new tool, surface or kind of weather. The full handbook is in [P] › Guide.".to_string()));
                0
            } else {
                g + 1
            };
        }
        let rt = self.rt;
        if let Some(k) = self.x.coach.card.as_mut().filter(|k| k.step == 0 && self.ff.is_some()) {
            k.until = k.until.max(rt + 4.0); // a card doesn't run out while you sleep
        }
        if self.x.coach.card.as_ref().is_some_and(|k| k.step == 0 && rt > k.until) {
            self.x.coach.card = None;
        }
        let showing_tip = self.x.coach.card.as_ref().is_some_and(|k| k.step == 0);
        if tip.is_none() && !showing_tip && !self.x.coach.off && self.ff.is_none() {
            tip = self.next_tip();
        }
        let c = &mut self.x.coach;
        c.notes.clear();
        if let Some((key, title, body)) = tip {
            c.flags.retain(|f| *f != key);
            c.seen.push(key.clone());
            let until = rt + read_secs(&body);
            c.card = Some(Card { key, title, body, step: 0, steps: 0, until });
        } else if !c.card.as_ref().is_some_and(|k| k.step == 0) {
            c.card = (c.guided > 0).then(|| {
                let (title, body) = STEPS[c.guided as usize - 1];
                Card { key: format!("step{}", c.guided), title: title.into(), body: body.into(), step: c.guided, steps: STEPS.len() as u8, until: f32::MAX }
            });
        }
    }

    fn guided_done(&self, step: u8) -> bool {
        let c = &self.x.coach;
        match step {
            1 => c.spawn.is_some_and(|s| s.distance(self.pos.xz()) > 4.0),
            2 => self.env.mail.iter().all(|m| m.read),
            3 => [SI_DRIVEWAY, SI_CAR, SEEN_FRONT].iter().filter(|&&k| self.seen[k]).count() >= 2,
            4 => c.note("Chores"),
            5 => self.tool == T_WASHER,
            6 => self.clean_cache[SI_DRIVEWAY] >= 10.0 || self.clean_cache[SI_CAR] >= 40.0,
            7 => c.note("watch"),
            _ => self.ff.is_some(),
        }
    }

    /// The first tip the player has earned and not yet seen, most urgent first.
    fn next_tip(&self) -> Option<(String, String, String)> {
        let c = &self.x.coach;
        let h = self.hour();
        let warn = self.weather.warnings(self.game_min, self.dry_days);
        let warned = |w: &str| warn.iter().any(|x| x.starts_with(w));
        let hod = (self.game_min / 60.0).rem_euclid(24.0);
        let owned_washer = self.tool_owned(T_WASHER);
        let p = self.pos.xz();
        let outdoors_work = matches!(self.tool, T_WASHER | T_MOWER | T_HOSE | T_TRIM | T_SALT);
        let t = self.tool;
        let pr = self.prompt.as_str();
        let g = c.spray_g.unwrap_or([0.0; 4]);
        let any_clean = (0..SURFS.len()).any(|si| washable(si) && self.clean_cache[si] >= 80.0);
        let gh = &self.x.garden.gh;
        let bed_weeds = self.x.garden.bed_at(p + glam::Vec2::new(self.yaw.cos(), self.yaw.sin())).is_some_and(|b| self.x.garden.beds[b].weeds > 0.5);
        let lawn_sick = self.inspect_txt.contains("stressed");
        let in_kitchen = (77.0..92.0).contains(&p.x) && (2.0..16.0).contains(&p.y);
        let mail_from = |who: &str| self.env.mail.iter().any(|m| m.from.starts_with(who));
        let rows: &[(&str, bool, &str, &str)] = &[
            // ---- urgent: something is going wrong right now ----
            ("damage", c.hurt.is_some(), "Easy, you're damaging it",
                "Every material takes only so much pressure: car paint marks first, then wood, then stone and concrete. Step back or switch to a wider tip (wheel): white 40° for paint and wood. Hold [F] to see the damage."),
            ("broken", self.env.washer_broken, "The washer pump cracked",
                "Water left in the pump froze and split it. Fix it at the workbench behind the garage ([E]): Pressure washer › Pump › Replace. Next time drain it before a frost."),
            ("tap_frozen", self.env.tap_frozen, "The tap is frozen",
                "The outdoor tap by the garage is frozen solid: no washing or hosing. Pour a kettle of warm water over it ([E] at the tap), never boiling, or wait for a thaw. It freezes again after a few hours below −1 °C."),
            ("frost", warned("Frost"), "Frost tonight",
                "Water left in the pressure washer freezes and cracks the pump. Take the washer ([2]) to the garage and press [E] to drain it. Tender crops outdoors die below 0 °C: grow them on the greenhouse benches. A greenhouse heater (Shop › Tools) keeps those above freezing; switch it on in [P] › Garden."),
            ("power", !self.power(), "Power cut",
                "Electric tools are dead until the power's back: the electric washer, mower, trimmer and blower. A gas washer or petrol mower still works, and so do hand tools."),
            ("hurricane", warned("Hurricane"), "Hurricane coming",
                "Expect a power cut of about two days, fallen limbs and debris everywhere, and cracked greenhouse glass. Finish electric jobs now; a gas washer keeps working."),
            ("storm", warned("Storm"), "Storm warning",
                "Gales bring down twigs and branches and clog the gutters. After it passes: [E] picks debris up, drop it at the compost bays. Fallen trees need a chainsaw (Shop)."),
            ("hail", warned("Hail"), "Hail",
                "Hail cracks greenhouse panes. Replacement panes are in the Shop (Garden tab)."),
            ("snow", warned("Snow") || warned("Blizzard") || self.env.snow_at(10.0, 21.7) > 3.0, "Snow",
                "Clear the front path and the driveway with the snow shovel ([4]), then spread grit (spreader [5], wheel → Grit) so what's left doesn't freeze to ice. Leave the path snowed in for two days and the council writes."),
            ("heat", warned("Heatwave"), "Heatwave ahead",
                "Water beds and the lawn at dawn, not at midday. Raise the mower deck: longer grass survives drought. Wash early: detergent dries on hot concrete in about 4 minutes and leaves a white residue."),
            ("ban", self.dry_days >= 21.0, "Hosepipe ban",
                "No washing paths or cars and no watering with the hose until it rains properly. A neighbour may report you. Watering cans and the sprinkler on a timer at dawn are the careful way through."),
            ("rain_heavy", warned("Heavy rain"), "Heavy rain coming",
                "Don't mow or wash in it: wet grass tears and clogs the mower, and rain rinses chemicals off before they work. A good day for the workbench, the greenhouse or the shed."),
            ("raining", h.rain > 0.5 && outdoors_work, "Working in the rain",
                "Rain rinses chemicals off and keeps surfaces wet, so you can't see what's still dirty. The exception is biocide: put it on and let the rain do the rinsing."),
            ("debris", self.env.debris.iter().any(|d| Vec2::new(d.p[0], d.p[2]).distance(p) < 15.0), "Storm debris",
                "[E] picks a piece up, [E] again drops it. Drop it at the compost bays at the far end of the garden to get rid of it. A fallen tree needs a chainsaw (Shop)."),
            ("night", self.sun_down() && !(6.0..19.0).contains(&hod) && c.guided == 0, "After dark",
                "Grime is hard to judge by lamplight and wet surfaces won't dry. Sleep at the front door ([P] › Clock › Go to bed) and pick it up in the morning."),
            // ---- the pressure washer: tips, attachments, chemicals, surfaces ----
            ("washer", t == T_WASHER, "The pressure washer",
                "The bar at the bottom is your setup. The wheel changes the tip: red 0° is the harshest, yellow 15°, green 25°, white 40° the gentlest, black is soap. [R] swaps the attachment, [G] the chemical. Hold [F] on a surface to see its grime. Recipes for every surface: [P] › Guide."),
            ("surface_cleaner", t == T_WASHER && self.attach == 1, "Surface cleaner",
                "Two spinning jets under a hood: even, streak-free, strong enough for algae and oil, and gentle on floors. It only works on flat ground (driveway, patio). Walk it in overlapping rows, and go over each row twice."),
            ("lance", t == T_WASHER && self.attach == 2, "Extension lance",
                "2.4 m of lance to reach high: aim up at the gutters along the roof edge to flush them out. It sways, so hold your aim steady."),
            ("soap", t == T_WASHER && self.nozzle == NZ_SOAP, "The black soap tip",
                "It sprays the chemical chosen with [G] at low pressure: it doesn't clean by itself. Coat the area, wait for the timer at the top, then switch back to a cleaning tip and rinse."),
            ("red", t == T_WASHER && self.nozzle == 0, "0° red tip",
                "A pencil-thin jet at full pressure: it strips car paint and furs wood in seconds and etches concrete up close. Only for stubborn spots on concrete, from half a metre or more."),
            ("turbo", t == T_WASHER && self.nozzle == NZ_TURBO, "Rotary turbo tip",
                "A 0° jet spun in a cone: as strong as red and wider, but it leaves swirl marks if you linger. Concrete and stone only."),
            ("unit", t == T_WASHER && p.distance(GARAGE) < 4.0, "Washer units",
                "[V] at the garage swaps units: electric 1,800 PSI (gentle), gas 3,100 PSI (faster but harsher: stand half as far again back) or hot-water (melts oil and algae). [E] here drains the pump for winter."),
            ("mat_concrete", c.spray_mat == Some(S_CONCRETE), "Washing concrete (driveway)",
                "Tool: surface cleaner ([R]) for the open area, the wand with the yellow 15° tip for edges. Dirt comes straight off. Algae (green) and oil want Detergent first: [G], black soap tip, wait ~3 min, rinse. White bloom needs Efflorescence cleaner. Finish with Sealer."),
            ("mat_stone", c.spray_mat == Some(S_STONE), "Washing stone (patio)",
                "As for the driveway: surface cleaner plus Detergent. The patio sits in shade, so algae comes back fast: Biocide through the soap tip kills it over 2 to 5 days; leave it on and let the rain rinse it. Keep the red tip half a metre off."),
            ("mat_car", c.spray_mat == Some(S_CAR), "Washing the car",
                "Paint is the softest surface you'll wash: wand, white 40° tip, at least 60 cm away (green: 90 cm). Never red or yellow. Soap it with Detergent (black tip), wait ~3 min, then rinse from the roof down. The surface cleaner won't work on it."),
            ("mat_wood", matches!(c.spray_mat, Some(S_CLAD | S_DECK)), "Washing wood (fence, shed)",
                "Softwood furs and splinters under a hard jet: white 40° from 30 cm or green from 60 cm. Green algae: Detergent and rinse, or Biocide and give it a few days."),
            ("mat_teak", c.spray_mat == Some(S_TEAK), "Washing the teak table",
                "Teak is soft: the white tip, or green from 50 cm. Detergent through the black tip lifts the grey weathering; rinse gently."),
            ("percent", c.low_clean > 12.0, "What '% clean' means",
                "A patch only counts as clean when all four kinds of grime are gone: dirt, algae, oil and mineral. Washing the grey dirt off isn't enough if algae is left. The label at the top says what's still there; hold [F] for the numbers."),
            ("mineral", g[3] > 0.1 && t == T_WASHER, "White bloom: efflorescence",
                "Salts drawn out of the concrete. No amount of pressure moves it on its own. [G] → Efflorescence cleaner, black soap tip, wait ~3 min, then rinse hard: the surface cleaner, or the yellow tip up close. Rinse within 20 minutes or the acid etches."),
            ("stain", c.stuck[2] > 2.0, "Oil stain: not shifting",
                "Oil needs more than water at this pressure. [G] → Degreaser, black soap tip on the stain, wait ~2 min, rinse. Detergent works too, more slowly; hot water melts it."),
            ("organic", c.stuck[1] > 2.0, "Green algae: not shifting",
                "Algae grips harder than dirt. Spray Detergent first (black soap tip), wait ~3 min, then rinse; or get closer with a narrower tip; on floors the surface cleaner has the power. In shade, Biocide kills it at the roots over a few days."),
            ("dirt_far", c.stuck[0] > 2.0, "Too far away",
                "The jet loses its punch fast with distance: at twice the distance it hits about four times softer. Step closer, or look down at the ground nearer your feet."),
            ("dwell", c.soap.is_some_and(|(_, at)| self.game_min - at < 1.0), "Chemical on",
                "Give it time: the timer at the top shows when it's ready. Then switch to a cleaning tip (wheel) and rinse. Don't let Detergent dry on: it leaves a white residue."),
            ("sealer", any_clean, "Clean! Now seal it",
                "[G] → Sealer, black soap tip, over the clean, dry surface. Grime builds back four times slower for four months."),
            // ---- the other tools ----
            ("not_owned", !self.tool_owned(t), "Not yours yet",
                "Greyed-out tools need buying: [P] › Shop. Orders arrive the next morning as boxes on the driveway."),
            ("mower", t == T_MOWER, "The mower",
                "Hold [F] on the grass to read its height, then set the deck with the wheel: take off no more than a third (94 mm grass → deck no lower than 64 mm). Hold the mouse button and walk in straight rows. [G] bags the clippings or mulches them back in."),
            ("cold_lawn", t == T_MOWER && h.t < 5.0, "The lawn's asleep",
                "Below about 5 °C grass stops growing. Mowing now only stresses it, so leave it until it warms up."),
            ("mow_wet", t == T_MOWER && (self.wet > 0.3 || self.env.frost > 0.3), "Wet grass",
                "Wet or frosted grass tears and clumps instead of cutting. Wait until it's dry."),
            ("shovel", t == T_SHOVEL, "The snow shovel",
                "Hold the mouse button and push forward along the path: the blade fills (about 45 L), then ploughs. Let go to throw the load where you're looking, so aim at the lawn, not the path. Wet snow near 0 °C weighs three times as much as powder. Grit what's left (spreader [5], Grit) so it doesn't freeze to ice."),
            ("spreader", t == T_SALT, "The spreader",
                "The wheel picks what's loaded: grit, fertiliser, grass seed, lime, sulfur or nematodes. Walk straight lines: overlaps burn, gaps stay pale. Test the soil first (soil kit) before lime or sulfur."),
            ("rake", t == T_RAKE, "The rake",
                "Pulls leaves and thatch into the bag. When it's full, [E] at the compost bays at the far end of the garden."),
            ("hose", t == T_HOSE, "The hose",
                "Hold the mouse button to water where you look; aim higher to throw it further. The wheel sets jet, shower or mist. Hold [F] on a bed to see if it's dry. Water at dawn: evening water sits on the lawn all night and breeds fungus."),
            ("trimmer", t == T_TRIM, "The string trimmer",
                "The wheel switches trimming and edging. It tidies what the mower can't reach, and crisp lawn edges are what the neighbours notice."),
            ("blower", t == T_BLOW, "The leaf blower",
                "Blow leaves into piles, then rake the piles into the bag."),
            ("soil_kit", t == T_KIT, "The soil kit",
                "Every yellow patch has one cause. The wheel picks the test: probe (buried rubble, slabs), moisture meter (leaks, dry spots), penetrometer (compaction), test strip (food, pH), lab test (full report by post), turf pull (grubs), metal detector. [P] › Lawn says which to try."),
            ("spade", t == T_SPADE, "The spade",
                "Dig where the soil kit found something: hold the mouse button on the spot. The first stroke cuts and lifts the turf, then each stroke lifts a spit: quick in topsoil, slow in clay, hopeless in frozen ground. [E] lifts out what you hit, the wheel switches to backfill, and you fill the hole level."),
            ("aerator", t == T_AERATE, "Lawn care",
                "The wheel picks aerate (compacted soil), scarify (thatch and moss) or top-dress (level and feed). Spring or autumn, on a damp lawn, not a wet one."),
            ("seeds", t == T_SEEDS, "Seeds and trowel",
                "The wheel picks the packet; click on a bed or a greenhouse bench to sow, a hand's width apart. Each crop has its months (Shop › Seeds lists them). Tender ones like tomatoes die in frost: sow them on the greenhouse benches."),
            ("hedge", t == T_HEDGE, "Hedge trimming",
                "Look level to cut the side, look up for the top; the wheel sets the cut height. Cutting into old bare wood leaves holes for a season."),
            ("saw", t == T_SAW, "The saw",
                "The wheel sets flush, collar or long-stub. Cut just outside the collar (the swelling where a branch meets the trunk): it heals. Flush cuts and stubs rot."),
            // ---- mistakes the game already spots ----
            ("scalp", pr.starts_with("Scalping"), "Scalping",
                "Cutting more than a third of the blade at once browns the lawn. Raise the deck (wheel up), cut, and lower it a notch next time."),
            ("bag_full", pr.starts_with("Grass bag full") || pr.starts_with("Leaf bag full"), "Bag full",
                "Empty it at the compost bays at the far end of the garden ([E]). Clippings count as greens and leaves as browns: about two parts browns to one green makes good compost."),
            ("kink", pr.starts_with("Hose kinked"), "Kinked hose",
                "A kink cuts the pressure to a third. Walk back along the hose to pull it straight."),
            ("hose_len", pr.starts_with("Hose at full length"), "End of the hose",
                "The hose runs 25 m from the tap by the garage. Work closer, or come at it from another side."),
            // ---- around the lot ----
            ("boxes", !self.x.boxes.is_empty() && p.distance(DROP) < 25.0, "A delivery",
                "Your order's on the driveway. Walk up to the boxes and press [E] to unpack."),
            ("leaves", self.env.leaves.iter().step_by(211).any(|l| *l > 0.6), "Autumn leaves",
                "Leaves left lying smother the grass. Rake them up ([6]) or mow with the bag on, then empty the bag at the compost bays."),
            ("gutters", self.env.gutter_clog > 0.6, "Blocked gutters",
                "Gutters full of leaves overflow and stain the walls. Washer ([2]), [R] to the extension lance, and spray up into the gutters along the roof edge."),
            ("weeds", bed_weeds && (c.has("kitchen") || !in_kitchen), "Weeds",
                "Weeds steal the water and food your crops need. Put the tool away ([H] for empty hands), face the bed and press [E] to pull them. Mulch or compost on the bed ([P] › Garden) keeps them down."),
        ];
        let extra: &[(&str, bool, &str, &str)] = &[
            ("harvest", pr.contains("E: harvest"), "Ready to pick",
                "[E] harvests it into your basket. Sell produce at the roadside stand by the driveway, or cook with it."),
            ("bench", p.distance(BENCH) < 2.5, "The workbench",
                "Every machine is a set of parts, and worn parts cause the symptoms: won't start, ragged cut, weak pressure. [E] to open, pick the part and the job: clean, replace, sharpen, top up or adjust."),
            ("patch", lawn_sick, "A sick patch",
                "Yellow or bare patches always have a cause: something buried, a leak, compaction, hunger, grubs or the dog. [P] › Lawn says what to test; the soil kit ([0]) does the testing."),
            ("gh_hot", gh.t > 30.0 && !gh.vents, "The greenhouse is cooking",
                "Over 30 °C inside. Open the vents ([E] at the door) or buy automatic vent openers. Heat plus damp brings mildew."),
            ("council", mail_from("Parish Council"), "The council",
                "Neighbours report long grass, dirty drives and snowed-in paths. First comes a reminder, then a fine. Your Chores list shows what they're looking at."),
            ("lab", mail_from("County Soil Lab"), "Soil results",
                "Low N: fertiliser. Low pH (acid): garden lime. High pH: sulfur. All go on with the spreader."),
            ("pump_drain", owned_washer && pr.starts_with("E: service the washer"), "Servicing the washer",
                "[E] here drains the pump before a frost (and primes it again). A gas washer is refuelled here too."),
        ];
        // ---- the rest of the lot: mowing, tool care, the kitchen garden, the greenhouse, the lawn and digging ----
        let g = &self.x.garden;
        let live = |inside: bool| g.plants.iter().filter(move |pl| pl.stage < 7 && g.beds.get(pl.bed as usize).is_some_and(|b| b.inside == inside));
        let dry_bed = |inside: bool| live(inside).any(|pl| g.beds[pl.bed as usize].moist < 0.25);
        let in_gh = (62.0..76.0).contains(&p.x) && (3.0..13.0).contains(&p.y);
        let engines = || self.x.machines.iter().filter(|m| m.parts.iter().any(|x| x.name == "Spark plug"));
        let month = civil(self.day()).1;
        let autumn_month = if self.lat < 0.0 { 5 } else { 11 };
        let blade = self.x.machines.iter().find(|m| m.id == MOWER_IDS[self.x.mower as usize % MOWER_IDS.len()]).map_or(1.0, |m| m.parts.iter().filter(|x| x.name.contains("lade")).map(|x| x.cond).fold(1.0, f32::min));
        let here_soil = crate::soil::cell(p.x, p.y).filter(|_| self.turf.cell(p.x, p.y).is_some_and(|c| crate::soil::is_lawn(self.turf.kind[c])));
        let dog_paws = self.x.life.dog.as_ref().is_some_and(|d| d.state == 8 && Vec2::new(d.x, d.z).distance(p) < 20.0);
        let more: &[(&str, bool, &str, &str)] = &[
            // tool care: something's broken or wearing out
            ("bulb", self.x.life.lights.iter().any(|l| l.broken), "A light's gone out",
                "You need the ladder (Shop › Tools) and an LED bulb (Shop › Build). First switch the outdoor circuit OFF at the breaker panel under the carport ([E]), or you'll get a shock. Then [E] at the light, and switch the circuit back on."),
            ("no_start", pr.starts_with("It coughs"), "Won't start",
                "A petrol engine fails on a worn spark plug or stale fuel. Keep pulling, or fix it at the workbench behind the garage ([E]): Spark plug › Clean, and Fuel › Fresh fuel."),
            ("battery", pr.starts_with("Battery flat"), "Flat battery",
                "It charges again overnight. If it keeps running out early, the battery is worn: workbench › the mower › Battery › Replace."),
            ("line", pr.starts_with("Out of trimmer line"), "Out of line",
                "Workbench behind the garage ([E]) › String trimmer › Line › Top up. Spare spools are in the Shop (Lawn)."),
            ("blunt", t == T_MOWER && self.x.mow_load > 0.05 && blade < 0.4, "The blade's blunt",
                "A blunt blade tears the grass instead of cutting it, and the torn tips go grey. Workbench ([E], behind the garage) › the mower › Blade › Sharpen. Twigs and debris chip it, so pick them up ([E]) before you mow."),
            ("worn", self.x.machines.iter().any(|m| m.id != "car" && !m.symptoms().is_empty()), "Something needs mending",
                "One of your machines is wearing out. The workbench behind the garage ([E]) lists each machine's symptoms and the condition of every part. Fix the lowest one: clean, sharpen, top up, adjust or replace. Worn parts cost less to fix than to replace."),
            ("stale_fuel", engines().any(|m| m.fuel_age > 30.0 && !m.stabiliser && !m.winterised), "Stale petrol",
                "Petrol goes stale after about a month, and then engines won't start. Workbench › the machine › Fuel › Fresh fuel. A splash of stabiliser keeps it fresh for months."),
            ("winterise", month == autumn_month && engines().any(|m| !m.winterised), "Before winter",
                "Petrol engines left standing all winter gum up. Workbench › the machine › Fuel › Winterise drains the tank and fogs the engine. In spring, Fresh fuel brings it back."),
            // mowing
            ("reel", t == T_MOWER && self.x.mower == 0, "The push reel mower",
                "No engine: quiet, with the neatest cut and stripes, but it jams on twigs and chokes on grass over 90 mm. [R] at the garage or the shed swaps to the electric mower."),
            ("tall", pr.starts_with("Grass too long"), "Too long to mow",
                "Raise the deck to the top notch (wheel up) and cut in two or three passes a few days apart. Or knock it down with the string trimmer first."),
            // the kitchen garden
            ("kitchen", in_kitchen, "The kitchen garden",
                "Four beds left by the last owner. Hold [F] on a bed to see its soil moisture, weeds and crops. Water dry beds (hose [7]), pull weeds ([E] with empty hands) and pick what's ripe ([E]). [P] › Garden lists every bed."),
            ("bed_dry", dry_bed(false) && h.rain < 0.1, "The beds are dry",
                "Crops stop growing in dry soil, then wilt. Take the hose ([7]) and water the beds until [F] shows the soil over 40%. In summer, do it at dawn. Mulch ([P] › Garden) keeps the water in."),
            ("pests", g.plants.iter().any(|pl| pl.stage < 7 && pl.pest > 0.15), "Something's eating your crops",
                "[P] › Garden says what's on each bed. Slugs, aphids and caterpillars: empty hands, [E] on the plant picks them off (slug pellets from the Shop clear a whole bed of slugs). Birds: net the bed. Rabbits: fence it. Both are in [P] › Garden, and the Shop sells them."),
            ("basket", !g.produce.is_empty(), "A full basket",
                "Sell your produce at the roadside stand at the end of the driveway ([E]). Better quality fetches more: water, weeds and pests all show in the price."),
            ("compost_use", p.distance(COMPOST) < 4.0 && g.compost.done >= 10.0, "Finished compost",
                "The dark, crumbly stuff at the bottom is ready. Spread it on a bed from [P] › Garden (Compost): it feeds the crops and keeps the weeds down."),
            ("tender", c.flagged("tender"), "That one's tender",
                "Frost kills it outdoors. Plant it on the greenhouse benches, or outside only once the frosts are over (late spring)."),
            ("window", c.flagged("window"), "Out of season",
                "Seeds sown outside their months mostly sulk or fail. Shop › Seeds lists each crop's sowing months. The greenhouse benches stretch the season at both ends."),
            // the greenhouse
            ("gh_enter", in_gh, "The greenhouse",
                "The benches are beds for tender crops: tomatoes, peppers, cucumbers. Rain never reaches them, so water them with the hose. [E] at the door opens the vents on warm days. A heater (Shop › Tools) keeps the frost off in winter."),
            ("gh_dry", dry_bed(true), "The benches are dry",
                "Nothing rains in the greenhouse. Take the hose ([7]) inside and water the benches."),
            ("gh_cold", gh.t < 2.0 && !gh.heater && live(true).next().is_some(), "Freezing in the greenhouse",
                "Tender plants on the benches die in frost. A greenhouse heater (Shop › Tools), switched on in [P] › Garden, keeps them above freezing."),
            ("mildew", gh.mildew > 0.3, "Mildew risk",
                "Warm, damp, still air in the greenhouse breeds mildew. Open the vents ([E] at the door) on warm days, and don't water late in the day."),
            ("panes", gh.broken_panes > 0, "Cracked panes",
                "Cold gets in through the gaps. New panes are in the Shop (Garden). They arrive as boxes on the driveway, and unpacking them ([E]) fits them."),
            // the lawn: finding what's wrong, digging it out
            ("lawn_weeds", here_soil.is_some_and(|i| matches!(self.soil.weed[i], 1..=3) && self.soil.weed_d[i] > 0.3), "Weeds in the lawn",
                "A few? Empty hands ([H]) and [E] pulls them out, root and all; crabgrass has to come out before it seeds. A lawn full of dandelions and clover: spreader ([5]), wheel to Lawn weedkiller (Shop › Lawn), which spares the grass. Moss wants scarifying instead; a well-fed lawn keeps them all out."),
            ("fungus", here_soil.is_some_and(|i| self.soil.fungus[i] > 0.5), "Lawn fungus",
                "Rings of dark grass, brown blotches or toadstools: a fungus in the soil. Spreader ([5]), wheel to Lawn fungicide (Shop › Lawn). Water at dawn, never at dusk, and feed a hungry lawn: fungus loves both."),
            // the dog, the woodpile, cooking, projects
            ("dog", self.x.life.dog.as_ref().is_some_and(|d| Vec2::new(d.x, d.z).distance(p) < 6.0), "Your dog",
                "He roams the lot and keeps you company. [B] throws his ball. His bowls are by the back porch ([E] fills them; food from the Shop). A muddy dog gets a bath from the hose. [P] › Dog shows how he's doing."),
            ("dog_hungry", self.x.life.dog.as_ref().is_some_and(|d| d.hunger > 0.7 || d.thirst > 0.8), "He's hungry",
                "Fill his bowls: [E] at the bowls by the back porch. Out of food? Dog food is in the Shop (Home)."),
            ("dog_spots", self.x.life.dog.is_some() && here_soil.is_some_and(|i| self.soil.urine[i] > 0.3), "Yellow spots with green rings",
                "Dog wee: too much nitrogen in one spot burns the grass, and a ring round it grows lush. Water the spot well. A gravel potty area (Build) near the house gives him somewhere else to go."),
            ("rounds", self.x.life.woodpile.rounds > 0, "Logs to split",
                "Cut wood lands at the woodpile by the compost bays as rounds. [E] there splits and stacks them. Green wood needs 6 to 12 months to season before it burns well in the fire ring."),
            ("cook", self.x.garden.placed.iter().any(|it| matches!(it.id.as_str(), "grill" | "kettle" | "smoker") && Vec2::new(it.x, it.z).distance(p) < 3.0), "Cooking outside",
                "[E] puts food on (burgers or steaks for the grill, brisket for the smoker; from the Shop) and [E] again checks it. A brisket smokes for 10 to 14 hours: come back every hour or so to add fuel."),
            ("project", !self.x.life.projects.is_empty(), "A project on the go",
                "Work it a stage at a time: [E] at the site. Each stage needs its materials on site (Shop › Build) and some need a tool (the auger digs post holes). Concrete has to cure for a day or two: plan round the rain."),
            ("frost_clue", self.env.frost > 0.5 && (0.05..0.3).contains(&sun_dir(self.lat, self.game_min).y), "Frost that won't melt",
                "As the sun clears the frost, look at the lawn: where it lingers in lines or patches, something hard is buried shallow (an old path, stone, a find). Take the soil kit ([0]) there and probe."),
            ("dog_paw", dog_paws, "Your dog's pawing at the lawn",
                "Dogs smell what's buried. Take the soil kit ([0]) to the spot and push the probe in (mouse button)."),
            ("probe_hit", c.flagged("probe_hit"), "Something's down there",
                "Take the spade (hold [Tab]) and dig right on the spot: the first strokes lift the turf, then keep going down. [E] lifts out what you hit."),
            ("hole", self.dig.is_some(), "An open hole",
                "You can only have one hole at a time. When you've lifted out what's down there, turn the wheel to switch the spade to backfill, and fill the hole back to level."),
            ("reseed", c.flagged("filled"), "Reseed the patch",
                "Bare soil won't green up by itself. Spreader ([5]), wheel to Grass seed, one pass over the patch. It knits in over 2 to 3 weeks; water it if it's dry. Turf rolls (Shop › Lawn) in the shed go down by themselves the next time you fill a hole."),
            ("find", !self.x.story.found.is_empty(), "A piece of the past",
                "Finds go on the memory board ([P] › Memories). Show them to Ruth over the west fence ([E]): she knows who lived here, and her stories hint at where to look next."),
            ("strip", c.flagged("strip"), "Reading a test strip",
                "Low N: lawn fertiliser. Low pH (acid, under 6): garden lime. High pH (over 7.5): sulfur. All go on with the spreader ([5]), in straight lines that don't overlap."),
            ("metal_det", self.x.eco.has("metal_detector") && t == T_KIT, "The metal detector",
                "Soil kit, wheel to Metal detector. Sweep the lawn slowly: it beeps faster as you get close. Then probe and dig."),
            ("black_ice", c.flagged("black_ice"), "Black ice",
                "Below freezing, the rinse water doesn't run off: it freezes on the concrete. Grit it (spreader [5], wheel to Grit), and save washing for a day above freezing."),
            ("wash_cold", t == T_WASHER && pr.starts_with("Below freezing"), "Washing in a frost",
                "It's below freezing: whatever you rinse ices over as a slippery sheet. Grit it afterwards (spreader [5], Grit), or wait for a milder day."),
            ("ruth", p.distance(RUTH) < 7.0, "Ruth, next door",
                "Your neighbour over the west fence has lived here all her life. Press [E] to talk: bring her what you find and she remembers who it belonged to."),
            ("porch", p.distance(PORCH) < 3.0, "The back porch",
                "[E] sits you down on the steps: time slips by faster while you rest. [E] again to get up. The back door's just there: [E] at the fridge for a drink."),
            ("fridge", p.distance(FRIDGE) < 3.0, "The fridge",
                "[E] at the back door opens the fridge. Water or a soft drink cools you down in a heatwave. A beer means no power tools, ladders or ride-on until the next morning."),
            ("fruit", self.x.garden.trees.iter().any(|t| t.sp < 255 && !t.dead && t.fruit > 0.5 && Vec2::new(t.x, t.z).distance(p) < 5.0), "Fruit's ready",
                "Walk up to the tree and press [E] to pick it. Windfalls rot on the grass and bring wasps; sell the good fruit at the roadside stand by the gate."),
            ("deadhead", self.x.garden.plant_near(p + glam::Vec2::new(self.yaw.cos(), self.yaw.sin()), 0.6).is_some_and(|i| self.x.garden.plants[i].stage == 5), "Faded flowers",
                "Empty hands ([H]) and [E] on a faded flower to deadhead it: the plant puts its energy into new buds instead of seed."),
            ("camera", self.x.eco.has("camera"), "The camera",
                "[K] raises it: wheel zooms, [Space] or click takes the shot. Photos go in [P] › Photos. Before-and-after shots of a job are oddly satisfying."),
            ("build", self.x.build.is_some(), "Placing something",
                "A ghost shows where it goes. Wheel to turn it, click to place, [Esc] to cancel. It needs flat, open ground."),
            ("tap_thaw", self.env.tap_frozen && p.distance(glam::Vec2::new(TAP3.x, TAP3.z)) < 3.0, "A frozen tap",
                "[E] pours a kettle of warm (not boiling) water over it, and it runs again. Left on in a hard frost, it'll freeze again in a few hours."),
        ];
        let allowed = |k: &str| c.guided == 0 || URGENT.iter().any(|&(u, step)| u == k && c.guided >= step);
        rows.iter().chain(extra.iter()).chain(more.iter()).find(|r| r.1 && !c.has(r.0) && allowed(r.0)).map(|r| (r.0.to_string(), r.2.to_string(), r.3.to_string()))
    }

    fn sun_down(&self) -> bool {
        sun_dir(self.lat, self.game_min).y < -0.05
    }

    /// Dwell timer for the HUD: "Detergent: ready in 2:10", "Detergent: rinse now (dries in 4:30)".
    pub fn dwell_text(&self) -> Option<String> {
        let (ch, at) = self.x.coach.soap?;
        let age = self.game_min - at; // game minutes
        let real = |gm: f64| {
            let s = (gm / self.clock as f64 * 60.0).max(0.0) as u32;
            format!("{}:{:02}", s / 60, s % 60)
        };
        let name = CHEMICALS[ch as usize];
        let (ready, dries) = match ch {
            CH_DETERGENT => (5.0, if self.hour().t > 28.0 { 6.0 } else { 12.0 }),
            CH_DEGREASER => (3.0, if self.hour().t > 28.0 { 6.0 } else { 12.0 }),
            CH_EFFLOR => (5.0, 30.0),
            CH_BIOCIDE => return (age < 60.0).then(|| "Biocide on: it works over 2–5 days, no rinse needed".into()),
            _ => return (age < 3.0).then(|| "Sealer on: let it dry".into()),
        };
        if age < ready {
            Some(format!("{name}: ready to rinse in {}", real(ready - age)))
        } else if age < dries {
            Some(format!("{name}: rinse now ({} {} left)", if ch == CH_EFFLOR { "etches in" } else { "dries in" }, real(dries - age)))
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The guided day walks its steps in order, tips never repeat, and a skipped tutorial stays quiet.
    #[test]
    fn coach_runs_once_and_in_order() {
        let mut w = World::new(NewGame { seed: 7, mode: 1, preset: 0, lat: 51.5, lon: 0.0, city: String::new(), start_min: 29_000_000.0 });
        w.x.coach.guided = 1;
        let tick = |w: &mut World| {
            w.x.coach.tick = 0.0;
            w.coach_tick(0.3);
        };
        // the guided card shows at once: no tip gets in first
        let settle = |w: &mut World| {
            for _ in 0..100 {
                tick(w);
                if !w.x.coach.card.as_ref().is_some_and(|c| c.step == 0) {
                    break;
                }
                w.rt += 1000.0;
            }
        };
        settle(&mut w);
        assert_eq!(w.x.coach.card.as_ref().map(|c| c.step), Some(1));
        w.pos.x += 5.0;
        settle(&mut w);
        assert_eq!(w.x.coach.guided, 2, "walking 4 m finishes step 1");
        w.env.mail.iter_mut().for_each(|m| m.read = true);
        settle(&mut w);
        assert_eq!(w.x.coach.guided, 3);
        // mid-tutorial, normal tips wait: equipping the washer (and the weather, the night) shows nothing over the steps
        w.tool = T_WASHER;
        for _ in 0..8 {
            tick(&mut w);
            assert_eq!(w.x.coach.card.as_ref().map(|c| c.step), Some(3), "the guided card stays up");
        }
        assert!(w.x.coach.seen.is_empty(), "no tip at all during steps 1-3, whatever the weather: {:?}", w.x.coach.seen);
        // the guided day over, the waiting tips come
        w.x.coach.guided = 0;
        w.x.coach.card = None;
        tick(&mut w);
        assert!(w.x.coach.card.as_ref().is_some_and(|c| c.step == 0), "tips flow after the tutorial");
        while !w.x.coach.has("washer") {
            w.rt += 1000.0;
            tick(&mut w);
        }
        let n = w.x.coach.seen.len();
        w.rt += 1000.0;
        tick(&mut w);
        tick(&mut w);
        assert!(w.x.coach.seen.iter().filter(|k| *k == "washer").count() == 1, "a tip never repeats");
        assert!(w.x.coach.seen.len() >= n);
        // switched off: no new tips
        w.x.coach.off = true;
        w.x.coach.guided = 0;
        w.x.coach.card = None;
        w.tool = T_MOWER;
        tick(&mut w);
        assert!(w.x.coach.card.is_none() && !w.x.coach.has("mower"));
    }

    #[test]
    fn dwell_timer_counts_down_then_warns() {
        let mut w = World::new(NewGame { seed: 7, mode: 1, preset: 0, lat: 51.5, lon: 0.0, city: String::new(), start_min: 29_000_000.0 });
        w.x.coach.soap = Some((CH_DETERGENT, w.game_min));
        assert!(w.dwell_text().unwrap().contains("ready to rinse in 3:20"), "{:?}", w.dwell_text());
        w.game_min += 6.0;
        assert!(w.dwell_text().unwrap().contains("rinse now"));
        w.game_min += 20.0;
        assert!(w.dwell_text().is_none());
    }

    // ---------- situations: force each one, check its tip fires, then follow the tip and check the advice works ----------
    use crate::economy::Rules;
    use crate::weather::ManualEvent;
    use glam::Vec3;

    /// Set mode at a given day of 2025 (1 = 1 Jan), 09:00, tips only.
    fn world_on(doy: i64) -> World {
        let day0 = 20089; // 1 Jan 2025, days since 1970
        let mut w = World::new(NewGame { seed: 11, mode: 1, preset: 0, lat: 52.0, lon: 0.0, city: String::new(), start_min: ((day0 + doy - 1) * 1440 + 9 * 60) as f64 });
        w.x.rules = Rules::preset(1);
        w
    }
    /// Every tip the current state earns, dismissing each one as it comes.
    fn tips(w: &mut World) -> Vec<String> {
        let mut out = vec![];
        for _ in 0..100 {
            w.x.coach.tick = 0.0;
            w.coach_tick(0.3);
            match &w.x.coach.card {
                Some(c) if c.step == 0 => {
                    out.push(c.key.clone());
                    w.x.coach.card = None;
                }
                _ => break,
            }
        }
        out
    }
    fn event(w: &mut World, kind: u8, in_days: i64, days: f32) {
        let d = w.day();
        w.weather.ov.events = vec![ManualEvent { kind, start_day: d + in_days, days, intensity: 1.0 }];
        w.refresh_weather();
    }
    fn hours(w: &mut World, h: f64) {
        let t = w.game_min + h * 60.0;
        w.advance_to(t, 10.0);
    }
    fn frames(w: &mut World, tool: u8, n: usize, inp: Input) {
        w.tool = tool;
        for _ in 0..n {
            w.update(&inp, 1.0 / 30.0);
        }
    }
    fn at(w: &mut World, x: f32, z: f32, yaw: f32, pitch: f32) {
        w.pos = Vec3::new(x, 0.0, z);
        (w.yaw, w.pitch) = (yaw, pitch);
    }
    fn press(w: &mut World, tool: u8, inp: Input) {
        frames(w, tool, 1, inp);
        frames(w, tool, 1, Input::default());
    }
    const E: Input = Input { fwd: 0.0, strafe: 0.0, look: glam::Vec2::ZERO, use_: false, adjust: 0, inspect: false, sprint: false, crouch: false, tool: None, skip: false, interact: true, accessory: false, chemical: false, unit: false };

    #[test]
    fn frost_tip_and_draining_the_pump_saves_it() {
        for drain in [true, false] {
            let mut w = world_on(10);
            event(&mut w, 6, 0, 3.0);
            assert!(tips(&mut w).contains(&"frost".to_string()), "frost warning earns the frost tip");
            assert!(w.env.mail.iter().all(|m| !m.from.starts_with("Mrs Pritchard")), "letter comes with the 10-minute step");
            hours(&mut w, 0.5);
            assert!(w.env.mail.iter().any(|m| m.subject == "Frost tonight"), "the neighbour writes before the frost, not after");
            if drain {
                at(&mut w, GARAGE.x - 1.0, GARAGE.y, 0.0, 0.0);
                press(&mut w, T_WASHER, E);
                assert!(w.env.washer_drained, "E at the garage with the washer out drains the pump");
            }
            hours(&mut w, 30.0);
            assert_eq!(w.env.washer_broken, !drain, "drained: survives the frost; left full: cracks");
            if !drain {
                assert!(tips(&mut w).contains(&"broken".to_string()));
                // the tip's fix: workbench › Pressure washer › Pump › Replace
                let m = w.x.machines.iter().position(|m| m.id == "washer").unwrap();
                let r = w.bench_op(m, 0, 1);
                assert!(!w.env.washer_broken, "replacing the pump mends it ({r})");
            }
        }
    }

    #[test]
    fn storm_debris_and_gutters() {
        let mut w = world_on(300);
        event(&mut w, 2, 0, 1.0);
        assert!(tips(&mut w).contains(&"storm".to_string()));
        hours(&mut w, 30.0);
        assert!(!w.env.debris.is_empty(), "a storm leaves debris");
        // carry a piece to the compost bays, as the tip says
        let n0 = w.env.debris.len();
        let k = w.env.debris.iter().position(|d| d.kind != 3).unwrap();
        let d = w.env.debris[k].p;
        at(&mut w, d[0] - 1.0, d[2], 0.0, -0.4);
        assert!(tips(&mut w).contains(&"debris".to_string()));
        press(&mut w, 0, E);
        assert!(w.env.held.is_some(), "E picks debris up");
        at(&mut w, COMPOST.x - 1.0, COMPOST.y, 0.0, 0.0);
        press(&mut w, 0, E);
        assert_eq!(w.env.debris.len(), n0 - 1, "dropped at the compost bays, it's gone");
        // gutters: the extension lance aimed up at the eaves flushes them
        w.env.gutter_clog = 0.9;
        tips(&mut w);
        assert!(w.x.coach.has("gutters"), "the storm clogged them and the tip told you");
        w.attach = 2;
        at(&mut w, 17.0, 12.0, 0.0, 0.9);
        frames(&mut w, T_WASHER, 30 * 40, Input { use_: true, ..Default::default() });
        assert!(w.env.gutter_clog < 0.6, "lance clears the gutters ({})", w.env.gutter_clog);
        assert!(!w.todo_items().iter().any(|t| t.0 == "gutters"), "and the chore ticks itself off");
    }

    #[test]
    fn hurricane_power_cut() {
        let mut w = world_on(250);
        event(&mut w, 3, 0, 1.0);
        assert!(tips(&mut w).contains(&"hurricane".to_string()));
        hours(&mut w, 20.0);
        assert!(!w.power(), "a hurricane cuts the power");
        assert!(tips(&mut w).contains(&"power".to_string()));
        at(&mut w, 8.0, 10.0, 0.0, -0.5);
        frames(&mut w, T_WASHER, 5, Input { use_: true, ..Default::default() });
        assert!(w.prompt.starts_with("Power cut"), "the electric washer is dead, as the tip says: {}", w.prompt);
    }

    #[test]
    fn snow_then_shovel() {
        let mut w = world_on(20);
        event(&mut w, 5, 0, 2.0);
        hours(&mut w, 30.0);
        let s0 = w.env.snow_at(10.0, 21.7);
        assert!(s0 > 3.0, "snow on the path ({s0})");
        assert!(tips(&mut w).contains(&"snow".to_string()));
        assert!(w.todo_items().iter().any(|t| t.0 == "shovel"));
        at(&mut w, 6.0, 21.7, 0.0, -0.3);
        frames(&mut w, T_SHOVEL, 30 * 8, Input { use_: true, fwd: 1.0, ..Default::default() });
        assert!(w.env.snow_at(10.0, 21.7) < s0, "shovelling the path clears it");
    }

    /// The shovel fills, spills, and throws where you look; wet snow, frost and ice change how the other tools behave.
    #[test]
    fn winter_tools_behave_like_the_real_thing() {
        let mut w = world_on(20);
        event(&mut w, 6, 0, 3.0); // a hard frost
        hours(&mut w, 20.0);
        assert!(w.hour().t < 0.0, "below freezing ({})", w.hour().t);
        // shovel: a full blade, then ploughing; pulling it back lifts nothing; letting go throws it onto the lawn
        w.env.snow.iter_mut().for_each(|c| *c = 15.0);
        at(&mut w, 4.0, 18.6, 0.0, -0.3);
        frames(&mut w, T_SHOVEL, 60, Input { use_: true, fwd: 1.0, ..Default::default() });
        assert!(w.x.shovel_load > 0.044 && w.prompt.starts_with("Blade full"), "{} {}", w.x.shovel_load, w.prompt);
        assert!(w.env.snow_at(5.0, 18.6) < 1.0, "the path behind the blade is clear");
        let lawn = w.env.snow_at(5.2, 20.6);
        let px = w.pos.x;
        at(&mut w, px, 18.6, std::f32::consts::FRAC_PI_2, -0.6); // turn to face the front lawn
        frames(&mut w, T_SHOVEL, 2, Input::default());
        assert!(w.x.shovel_load == 0.0 && w.env.snow_at(w.pos.x, 21.2) > lawn + 5.0, "thrown onto the lawn you look at");
        let before = w.env.snow_at(6.0, 18.6);
        at(&mut w, 7.0, 18.6, 0.0, -0.3);
        frames(&mut w, T_SHOVEL, 30, Input { use_: true, fwd: -1.0, ..Default::default() });
        assert!(w.x.shovel_load == 0.0 && w.env.snow_at(6.0, 18.6) >= before, "dragging it backwards scoops nothing");
        // the mower won't cut through snow, and frosted grass browns in its tracks
        w.x.eco.add("mower_e", 1.0);
        w.x.mower = 1;
        at(&mut w, 60.0, 35.0, 0.0, -0.5);
        frames(&mut w, T_MOWER, 20, Input { use_: true, fwd: 1.0, ..Default::default() });
        assert!(w.prompt.starts_with("Snow on the lawn"), "{}", w.prompt);
        w.env.snow.iter_mut().for_each(|c| *c = 0.0);
        w.env.frost = 1.0;
        let hi = |w: &World| (0..w.turf.h.len()).filter(|&i| w.turf.h[i] > 60.0).count();
        let _ = hi(&w);
        w.x.deck_i = 9;
        frames(&mut w, T_MOWER, 60, Input { use_: true, fwd: 1.0, ..Default::default() });
        assert!(w.prompt.starts_with("Frosty grass"), "{}", w.prompt);
        // washing below freezing: a warning, then the rinse water on the driveway is black ice underfoot
        w.env.frost = 0.0;
        w.env.tap_frozen = false;
        w.env.washer_broken = false;
        at(&mut w, 8.0, 10.0, 0.0, -0.8);
        frames(&mut w, T_WASHER, 60, Input { use_: true, ..Default::default() });
        assert!(w.prompt.starts_with("Below freezing"), "{}", w.prompt);
        assert!(tips(&mut w).contains(&"wash_cold".to_string()));
        let aim = w.aim_ground(w.eye(), w.look_dir(), 9.0).unwrap();
        at(&mut w, aim.x, aim.y, 0.0, 0.0);
        w.x.slipped = 0.0;
        frames(&mut w, 0, 30 * 20, Input::default());
        assert!(w.x.slipped > 0.0, "slipped on the frozen rinse water");
        assert!(tips(&mut w).contains(&"black_ice".to_string()));
        // a crabgrass clump in the lawn comes out by hand
        let c = crate::soil::cell(30.0, 40.0).unwrap();
        (w.soil.weed[c], w.soil.weed_d[c]) = (3, 0.5);
        at(&mut w, 29.0, 40.0, 0.0, 0.0);
        press(&mut w, 0, E);
        assert!(w.soil.weed_d[c] < 0.5, "pulled by hand");
        // a frozen tap: E with a kettle thaws it
        w.env.tap_frozen = true;
        at(&mut w, TAP3.x - 1.0, TAP3.z, 0.0, 0.0);
        press(&mut w, 0, E);
        assert!(!w.env.tap_frozen, "the kettle thawed it");
    }

    #[test]
    fn weather_warnings_each_earn_their_tip() {
        for (kind, key, lead) in [(0u8, "heat", 1i64), (4, "rain_heavy", 0), (7, "hail", 0)] {
            let mut w = world_on(180);
            event(&mut w, kind, lead, 3.0);
            let mut got = tips(&mut w);
            for _ in 0..48 {
                if got.iter().any(|k| k == key) {
                    break;
                }
                hours(&mut w, 1.0);
                got.extend(tips(&mut w));
            }
            assert!(got.iter().any(|k| k == key), "{key}: {got:?} / {:?}", w.weather.warnings(w.game_min, w.dry_days));
        }
        let mut w = world_on(200);
        w.dry_days = 22.0;
        assert!(tips(&mut w).contains(&"ban".to_string()));
        at(&mut w, 8.0, 10.0, 0.0, -0.5);
        frames(&mut w, T_WASHER, 3, Input { use_: true, ..Default::default() });
        assert!(w.prompt.contains("Hosepipe ban"), "{}", w.prompt);
    }

    #[test]
    fn autumn_leaves_to_compost() {
        let mut w = world_on(310);
        w.env.leaves.iter_mut().for_each(|l| *l = 1.0);
        assert!(tips(&mut w).contains(&"leaves".to_string()));
        at(&mut w, 60.0, 35.0, 0.0, 0.0);
        frames(&mut w, T_RAKE, 60, Input { use_: true, fwd: 1.0, ..Default::default() });
        assert!(w.env.leaf_bag > 0.0);
        at(&mut w, COMPOST.x - 1.0, COMPOST.y, 0.0, 0.0);
        press(&mut w, T_RAKE, E);
        assert_eq!(w.env.leaf_bag, 0.0, "E at the compost bays empties the bag");
    }

    #[test]
    fn winter_lawn_night_and_tools() {
        let mut w = world_on(15);
        at(&mut w, 5.0, 25.0, 0.0, -0.3);
        w.tool = T_MOWER;
        let got = tips(&mut w);
        assert!(got.contains(&"mower".to_string()) && got.contains(&"cold_lawn".to_string()), "{got:?}");
        assert!(!w.todo_items().iter().any(|t| t.0.starts_with("mow:")), "no mow chore in winter");
        // night, outdoors
        let mut w = world_on(15);
        let t = (w.game_min / 1440.0).floor() * 1440.0 + 22.0 * 60.0;
        w.advance_to(t, 10.0);
        assert!(tips(&mut w).contains(&"night".to_string()));
        // every tool has a first-time tip
        let mut w = world_on(120);
        for id in ["trimmer", "blower", "aerator"] {
            w.x.eco.add(id, 1.0);
        }
        let keys = ["", "washer", "mower", "shovel", "spreader", "rake", "hose", "trimmer", "blower", "soil_kit", "spade", "aerator", "seeds", "hedge", "saw"];
        for (t, key) in keys.iter().enumerate().skip(1) {
            w.tool = t as u8;
            assert!(tips(&mut w).contains(&key.to_string()), "tool {t} → {key}");
        }
    }

    #[test]
    fn washer_advice_is_true() {
        // the chemistry the cards teach, checked against the wash model at the pressures the player really gets
        let mut w = world_on(120);
        let si = SI_DRIVEWAY;
        let p_green = 2.0 * 0.35 / (1.0 + (1.2f32 / D0).powi(2)); // green tip at 1.2 m, square-on
        let jet = |p: f32, soap: bool, chem: u8, now: f32| Jet { p, r: 0.05, soap, chem, hot: false, dt: 1.0, now, day: 0.0, temp: 10.0 };
        let probe = |w: &World, u: f32, v: f32| w.surfaces[si].g[texel(&w.surfaces[si], u, v)];
        // find an algae patch (organic over 0.2) near the driveway edge
        let (u, v) = (0..400).map(|k| (0.3 + (k % 40) as f32 * 0.5, 0.2 + (k / 40) as f32 * 0.05)).find(|&(u, v)| probe(&w, u, v)[1] > 0.2).expect("algae at the edge");
        let now = w.now_rel();
        stamp(&mut w.surfaces[si], si, u, v, &jet(p_green, false, CH_NONE, now));
        assert!(probe(&w, u, v)[1] > 0.2, "green tip alone can't shift algae (that's the 'not shifting' tip)");
        stamp(&mut w.surfaces[si], si, u, v, &jet(0.05, true, CH_DETERGENT, now));
        for _ in 0..5 {
            stamp(&mut w.surfaces[si], si, u, v, &jet(p_green, false, CH_NONE, now + 5.0));
        }
        assert!(probe(&w, u, v)[1] < 0.1, "detergent, 5 game minutes, then the green tip takes it off");
        // mineral: no pressure moves it, efflorescence cleaner does
        let (u, v) = (0..4000).map(|k| (0.3 + (k % 40) as f32 * 0.5, 0.5 + (k / 40) as f32 * 0.075)).find(|&(u, v)| probe(&w, u, v)[3] > 0.2).expect("a mineral spot");
        stamp(&mut w.surfaces[si], si, u, v, &jet(1.5, false, CH_NONE, now));
        assert!(probe(&w, u, v)[3] > 0.2, "pressure doesn't touch efflorescence");
        stamp(&mut w.surfaces[si], si, u, v, &jet(0.05, true, CH_EFFLOR, now));
        stamp(&mut w.surfaces[si], si, u, v, &jet(p_green, false, CH_NONE, now + 5.0));
        assert!(probe(&w, u, v)[3] > 0.2, "a soft rinse isn't enough even after the cleaner");
        stamp(&mut w.surfaces[si], si, u, v, &jet(0.05, true, CH_EFFLOR, now));
        let yellow_1m = 2.0 * 0.55 / (1.0 + (1.0f32 / D0).powi(2));
        for _ in 0..5 {
            stamp(&mut w.surfaces[si], si, u, v, &jet(yellow_1m, false, CH_NONE, now + 5.0));
        }
        assert!(probe(&w, u, v)[3] < 0.1, "efflorescence cleaner, wait, rinse hard (yellow up close or the surface cleaner)");
        // the safe distances on the cards: white 40° at 0.6 m doesn't mark paint, green at 0.9 m doesn't, red at 1 m does
        let p = |k: f32, d: f32| 2.0 * k / (1.0 + (d / D0).powi(2));
        let paint = damage_strength(SI_CAR, 0.5);
        assert!(p(0.2, 0.62) <= paint && p(0.35, 0.93) <= paint && p(1.0, 1.0) > paint);
        let wood = damage_strength(14, 1.0);
        assert!(p(0.2, 0.3) <= wood && p(0.35, 0.6) <= wood);
        assert!(p(1.0, 0.5) <= damage_strength(SI_DRIVEWAY, 1.0), "red from 50 cm is safe on concrete");
    }

    #[test]
    fn washer_tips_fire_in_play() {
        let mut w = world_on(120);
        // red tip close to the garden fence: the damage tip and the prompt
        w.nozzle = 0;
        at(&mut w, 60.0, 2.0, -std::f32::consts::FRAC_PI_2, -0.3);
        frames(&mut w, T_WASHER, 20, Input { use_: true, ..Default::default() });
        assert!(w.prompt.starts_with("Too close: you're furring the wood"), "{}", w.prompt);
        assert!(w.surfaces[14].dmg.iter().any(|d| *d > 0.0), "and it really is damaging it");
        assert!(tips(&mut w).contains(&"damage".to_string()));
        // the soap tip starts the dwell timer
        w.nozzle = NZ_SOAP;
        at(&mut w, 5.0, 10.5, 0.0, -0.6);
        frames(&mut w, T_WASHER, 10, Input { use_: true, ..Default::default() });
        assert!(w.dwell_text().is_some_and(|t| t.starts_with("Detergent: ready")), "{:?}", w.dwell_text());
        assert!(tips(&mut w).contains(&"soap".to_string()));
        // surface cleaner on concrete
        w.nozzle = 2;
        w.attach = 1;
        frames(&mut w, T_WASHER, 10, Input { use_: true, ..Default::default() });
        let got = tips(&mut w);
        assert!(got.contains(&"surface_cleaner".to_string()) && w.x.coach.has("mat_concrete"), "{got:?}");
    }

    #[test]
    fn around_the_lot() {
        let mut w = world_on(140);
        // a delivery: the tip, then E unpacks it
        let day = w.day();
        w.x.eco.order(&w.x.rules.clone(), day, "grit", 1).unwrap();
        hours(&mut w, 26.0);
        assert!(!w.x.boxes.is_empty(), "the order arrives as boxes");
        at(&mut w, DROP.x - 1.0, DROP.y, 0.0, 0.0);
        assert!(tips(&mut w).contains(&"boxes".to_string()));
        press(&mut w, 0, E);
        assert!(w.x.boxes.is_empty(), "E unpacks");
        // weeds: hands, face the bed, E
        let b = w.x.garden.beds.iter().position(|b| !b.inside).unwrap();
        w.x.garden.beds[b].weeds = 0.9;
        let c = (0..400).map(|k| Vec2::new(40.0 + (k % 20) as f32 * 3.0, (k / 20) as f32 * 3.0)).find(|p| w.x.garden.bed_at(*p) == Some(b)).expect("bed");
        at(&mut w, c.x - 1.0, c.y, 0.0, 0.0);
        w.tool = 0;
        assert!(tips(&mut w).contains(&"weeds".to_string()));
        press(&mut w, 0, E);
        assert!(w.x.garden.beds[b].weeds < 0.9, "E weeds the bed");
        // the greenhouse cooking with its vents shut
        w.x.garden.gh.t = 35.0;
        w.x.garden.gh.vents = false;
        assert!(tips(&mut w).contains(&"gh_hot".to_string()));
        // the workbench
        at(&mut w, BENCH.x - 1.0, BENCH.y, 0.0, 0.0);
        assert!(tips(&mut w).contains(&"bench".to_string()));
    }

    // ---------- round 2: the rest of the lot, played the way the tips say ----------
    /// The tip has shown, now or while the frames ran.
    fn earned(w: &mut World, key: &str) -> bool {
        tips(w);
        w.x.coach.has(key)
    }

    #[test]
    fn kitchen_garden_water_weeds_pests() {
        let mut w = world_on(150);
        // walking up to the beds: the intro, and F on a bed tells you what it needs
        at(&mut w, 78.0, 9.0, 0.0, -0.5);
        assert!(earned(&mut w, "kitchen"), "kitchen");
        let b = w.x.garden.beds.iter().position(|b| b.name == "Vegetable bed 1").unwrap();
        w.x.garden.beds[b].moist = 0.1;
        let t = w.bed_text(b, Vec2::new(79.35, 7.0));
        assert!(t.contains("dry: water it") && t.contains("Cabbage") && t.contains("Weeds"), "{t}");
        assert!(earned(&mut w, "bed_dry"), "bed_dry");
        // the hose on the bed waters it
        at(&mut w, 77.0, 7.0, 0.0, -0.55);
        frames(&mut w, T_HOSE, 30 * 20, Input { use_: true, ..Default::default() });
        assert!(w.x.bed_water.get(b).is_some_and(|v| *v > 5.0), "hosing lands on the bed ({:?})", w.x.bed_water.get(b));
        // weeds: empty hands, face the bed, E
        let before = w.x.garden.beds[b].weeds;
        at(&mut w, 78.6, 7.0, 0.0, 0.0);
        press(&mut w, 0, E);
        press(&mut w, 0, E);
        assert!(w.x.garden.beds[b].weeds < before, "E weeds");
        // caterpillars on a cabbage: the tip, then E picks them off
        let i = w.x.garden.plants.iter().position(|pl| pl.bed as usize == b && pl.stage < 7).unwrap();
        w.x.garden.plants[i].ripe = 0.0;
        (w.x.garden.plants[i].pest_kind, w.x.garden.plants[i].pest) = (3, 0.6);
        assert!(earned(&mut w, "pests"), "pests");
        let pp = Vec2::new(w.x.garden.plants[i].x, w.x.garden.plants[i].z);
        at(&mut w, pp.x - 1.0, pp.y, 0.0, 0.0);
        w.x.garden.beds[b].weeds = 0.0;
        press(&mut w, 0, E);
        press(&mut w, 0, E);
        assert_eq!(w.x.garden.plants[i].pest_kind, 0, "picked off by hand");
        // slugs with pellets: the whole bed at once
        w.x.eco.add("slug_pellets", 1.0);
        for pl in w.x.garden.plants.iter_mut().filter(|pl| pl.bed as usize == b) {
            (pl.pest_kind, pl.pest) = (2, 0.5);
        }
        press(&mut w, 0, E);
        assert!(w.x.garden.plants.iter().filter(|pl| pl.bed as usize == b).all(|pl| pl.pest_kind == 0), "pellets clear the bed");
        // a full basket: the tip says sell it at the stand, and E there does
        w.x.garden.produce.push(("cabbages".into(), 2.0, 0.8));
        assert!(earned(&mut w, "basket"), "basket");
        at(&mut w, STAND.x + 1.0, STAND.y, 0.0, 0.0);
        let m0 = w.x.eco.balance;
        press(&mut w, 0, E);
        assert!(w.x.garden.produce.is_empty() && w.x.eco.balance > m0, "sold at the stand");
    }

    #[test]
    fn greenhouse_and_sowing() {
        let mut w = world_on(10);
        // a tomato outdoors in January: tender and out of season
        w.x.garden.seeds = vec![(0, 3)];
        at(&mut w, 77.5, 9.0, 0.0, -0.75);
        frames(&mut w, T_SEEDS, 2, Input { use_: true, ..Default::default() });
        assert!(w.x.garden.plants.iter().any(|pl| pl.sp == 0), "sowed");
        assert!(earned(&mut w, "tender") && earned(&mut w, "window"));
        // inside the greenhouse: the intro; dry benches; a freezing night with plants on them
        at(&mut w, 68.0, 8.0, std::f32::consts::FRAC_PI_2, -0.6);
        assert!(earned(&mut w, "gh_enter"), "gh_enter");
        let bench = w.x.garden.beds.iter().position(|b| b.inside).unwrap();
        let c = Vec2::new(68.0, 11.6);
        w.x.garden.plant(0, bench, c, 0.0, 2025);
        w.x.garden.beds[bench].moist = 0.1;
        w.x.garden.gh.t = 0.5;
        assert!(earned(&mut w, "gh_dry") && earned(&mut w, "gh_cold"));
        assert!(w.bed_text(bench, c).contains("Greenhouse bench"));
    }

    #[test]
    fn find_it_dig_it_fill_it() {
        let mut w = world_on(150);
        // probe over story slot 1 (52, 26, 20 cm down)
        at(&mut w, 50.3, 26.0, 0.0, -0.75);
        frames(&mut w, T_KIT, 1, Input { use_: true, ..Default::default() });
        assert!(tips(&mut w).contains(&"probe_hit".to_string()), "the probe found it");
        // the spade, as the tip says: hold on the spot until it hits
        frames(&mut w, 0, 1, Input::default());
        frames(&mut w, T_SPADE, 30 * 20, Input { use_: true, ..Default::default() });
        assert!(w.dig.as_ref().is_some_and(|d| !d.found.is_empty()), "dug down to it");
        assert!(earned(&mut w, "hole"), "hole");
        press(&mut w, T_SPADE, E);
        assert!(!w.x.story.found.is_empty(), "E lifted it out");
        assert!(earned(&mut w, "find"), "find");
        // wheel to backfill, fill it level
        frames(&mut w, T_SPADE, 1, Input { adjust: 1, ..Default::default() });
        frames(&mut w, T_SPADE, 30 * 40, Input { use_: true, ..Default::default() });
        assert!(w.dig.is_none(), "filled and closed");
        frames(&mut w, T_SPADE, 30 * 3, Input { use_: true, ..Default::default() });
        assert!(w.dig.is_none(), "still holding the button doesn't start a new hole");
        assert!(earned(&mut w, "reseed"), "reseed");
        // and the reseed the tip asks for takes
        w.x.spread_mode = 2;
        at(&mut w, 51.0, 26.0, 0.0, -0.6);
        frames(&mut w, T_SALT, 30 * 3, Input { use_: true, fwd: 0.5, ..Default::default() });
        let i = crate::soil::cell(52.0, 26.0).unwrap();
        assert!(w.soil.sown[i] > 0.0, "grass seed sown on the patch");
        // a test strip reading earns its explanation
        frames(&mut w, 0, 1, Input::default());
        w.x.kit_mode = 3;
        frames(&mut w, T_KIT, 1, Input { use_: true, ..Default::default() });
        assert!(earned(&mut w, "strip"), "strip");
    }

    #[test]
    fn mending_tools_and_lights() {
        let mut w = world_on(150);
        // a worn blade shows as a symptom; the tip sends you to the bench, where sharpening cures it
        let m = w.x.machines.iter().position(|m| m.id == "mower_e").unwrap();
        w.x.machines[m].parts[0].cond = 0.2;
        assert!(earned(&mut w, "worn"), "worn");
        let r = w.bench_op(m, 0, 2);
        assert!(w.x.machines[m].symptoms().is_empty(), "sharpened ({r})");
        // a light out: panel off, ladder, E at the light
        w.x.life.lights[0].broken = true;
        assert!(earned(&mut w, "bulb"), "bulb");
        w.x.eco.add("ladder", 1.0);
        at(&mut w, PANEL.x - 1.0, PANEL.y, 0.0, 0.0);
        press(&mut w, 0, E);
        assert!(w.x.breaker_off);
        let (lx, lz) = (w.x.life.lights[0].x, w.x.life.lights[0].z);
        at(&mut w, lx, lz + 1.5, 0.0, 0.0);
        press(&mut w, 0, E);
        assert!(!w.x.life.lights[0].broken, "bulb changed");
        // a new mower owner meets the reel mower's limits
        w.x.mower = 0;
        w.tool = T_MOWER;
        assert!(earned(&mut w, "reel"), "reel");
    }

    /// No new-game state earns a tip it shouldn't: a fresh lot on a spring morning shows no 'going wrong' tips.
    #[test]
    fn a_fresh_lot_is_quiet() {
        let mut w = world_on(120);
        at(&mut w, 20.3, 19.6, 0.0, 0.0);
        let got = tips(&mut w);
        for k in ["worn", "bulb", "pests", "bed_dry", "gh_dry", "gh_cold", "mildew", "panes", "stale_fuel", "hole", "find", "basket"] {
            assert!(!got.iter().any(|g| g == k), "{k} at the start: {got:?}");
        }
        // two quiet winter days with the greenhouse shut: damp, but far too cold for mildew
        let mut w = world_on(15);
        hours(&mut w, 48.0);
        assert!(w.x.garden.gh.mildew < 0.1 && !tips(&mut w).contains(&"mildew".to_string()), "mildew in a freezing greenhouse ({})", w.x.garden.gh.mildew);
    }

    /// Fungicide, weedkiller, turf and bagged compost each do what the tips say.
    #[test]
    fn lawn_treatments_and_turf() {
        let mut w = world_on(150);
        // the fairy ring: the tip, then fungicide through the spreader clears it
        let ring = (0..w.soil.fungus.len()).find(|&i| w.soil.fungus[i] > 0.5).expect("fairy ring");
        let c = crate::soil::centre(ring);
        at(&mut w, c.x, c.y, 0.0, -0.6);
        assert!(earned(&mut w, "fungus"));
        w.x.eco.add("fungicide", 1.0);
        w.x.spread_mode = 6;
        at(&mut w, c.x - 1.4, c.y, 0.0, -0.6); // the spreader throws 1.4 m ahead
        frames(&mut w, T_SALT, 30 * 6, Input { use_: true, ..Default::default() });
        assert!(w.soil.fungus[ring] < 0.2, "fungicide ({})", w.soil.fungus[ring]);
        // dandelions: weedkiller takes them
        let i = crate::soil::cell(30.0, 40.0).unwrap();
        (w.soil.weed[i], w.soil.weed_d[i]) = (1, 0.8);
        at(&mut w, 30.0, 40.0, 0.0, -0.6);
        assert!(earned(&mut w, "lawn_weeds"));
        w.x.eco.add("herbicide", 1.0);
        w.x.spread_mode = 7;
        at(&mut w, 28.6, 40.0, 0.0, -0.6);
        frames(&mut w, T_SALT, 30 * 6, Input { use_: true, ..Default::default() });
        assert_eq!(w.soil.weed[i], 0, "weedkiller");
        // turf in the shed: a filled hole is green at once
        w.x.eco.add("turf", 2.0);
        at(&mut w, 30.0, 45.0, 0.0, -0.75);
        frames(&mut w, T_SPADE, 30 * 8, Input { use_: true, ..Default::default() });
        assert!(w.dig.is_some());
        frames(&mut w, T_SPADE, 1, Input { adjust: 1, ..Default::default() });
        frames(&mut w, T_SPADE, 30 * 30, Input { use_: true, ..Default::default() });
        assert!(w.dig.is_none() && w.x.eco.count("turf") < 0.5, "turf used");
        let t = w.turf.cell(31.7, 45.0).unwrap();
        assert!(w.turf.h[t] >= 40.0 && w.turf.health[t] > 0.7, "turfed: {} mm, {}", w.turf.h[t], w.turf.health[t]);
        // a buried object holds the frost: its cells carry the frost flag until it's dug out
        let slot = crate::soil::cell(52.0, 26.0).unwrap();
        let tc = w.turf.cell(52.0, 26.0).unwrap();
        assert!(w.soil.cause[slot] == crate::soil::C_OBJECT && w.turf.kind[tc] & crate::env::B_PATH != 0, "frost mark over the seed box");
    }
}
