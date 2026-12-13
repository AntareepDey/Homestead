//! Story (doc: Story layer: the house remembers). About 30 finds in three eras. Every find is also the physical
//! cause of something real (a patch, a stain, a lump) and surfaces through an ordinary chore. Finds go on the memory
//! board, the neighbour adds context, a pity timer makes sure nothing is missed, and three restoration goals close it.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Trigger {
    Wash(usize, f32, f32, f32, f32), // surface, region u0 v0 u1 v1 (m) cleaned below 15% grime
    Dig(u8),                         // dug up story slot
    Parch,                           // drought parch marks
    Frost,                           // frost lingers over the old path
    Prune(&'static str),             // pruning this tree
    Shed,                            // clearing the shed
    Greenhouse,                      // the potting bench in a clean greenhouse
    DeckBoard,                       // lifting a rotten deck board while refinishing
    Neighbour(usize),                // talking to the neighbour after this many finds
    Restore(u8),                     // restoration goal done (1 tomato, 2 roses, 3 glasshouse)
    Ending,
}
pub struct Find {
    pub era: u8,
    pub title: &'static str,
    pub text: &'static str,
    pub trigger: Trigger,
    pub neighbour: &'static str, // what Ruth says when you show her
    pub links: &'static [usize],
}
pub const ERAS: [&str; 3] = ["1920s–1940s · Hale & Sons market garden", "1950s–1980s · the Hales build the house", "1990s–2010s · Eleanor, the last owner"];

/// Story slots buried in the soil: (slot, x, z, depth cm). Each makes a real yellow patch (shallow soil dries first).
pub const SLOTS: [(u8, f32, f32, u8); 12] = [
    (1, 52.0, 26.0, 20),
    (2, 90.0, 22.0, 25),
    (3, 58.0, 27.5, 15),
    (4, 70.0, 28.0, 30),
    (5, 50.6, 38.9, 40),
    (6, 104.0, 46.0, 12),
    (7, 25.0, 40.0, 15),
    (8, 71.0, 41.0, 10),
    (9, 40.0, 45.0, 8),
    (10, 88.0, 33.0, 20),
    (11, 30.0, 52.0, 25),
    (12, 66.0, 22.0, 12),
];

pub const FINDS: &[Find] = &[
    Find { era: 1, title: "A height chart", text: "On the garage wall under the carport: faint pencil lines and dates. 'Mary 1961', 'Mary 1963', 'Peter 1964'… a family measured its children here.", trigger: Trigger::Wash(4, 3.2, 0.8, 4.2, 2.0), neighbour: "Mary and her little brother Peter. Mary would stand on tiptoe to cheat.", links: &[1, 5] },
    Find { era: 1, title: "Initials in the patio", text: "Pressed into the concrete when it was poured: 'M.H. + J.H. 1962'.", trigger: Trigger::Wash(1, 0.3, 6.0, 1.4, 6.6), neighbour: "Mary Hale and her Jack. They poured that patio the summer they married, with her father watching.", links: &[0, 4] },
    Find { era: 0, title: "A seed box", text: "A rusted metal seed box 20 cm down, still rattling. The patch above it browned every summer.", trigger: Trigger::Dig(1), neighbour: "Hale & Sons. Before any houses, this whole slope was their nursery.", links: &[11, 3] },
    Find { era: 0, title: "A plough share", text: "A worn iron plough share, deep in the old field soil.", trigger: Trigger::Dig(2), neighbour: "They ploughed with a horse called Duke until the war took him. My mother told me.", links: &[2] },
    Find { era: 0, title: "Green glass shards", text: "Thick old green glass along a buried brick footing. Panes from a long glasshouse.", trigger: Trigger::Dig(3), neighbour: "The long glass house. You could see it glow from the lane at dusk.", links: &[17, 27] },
    Find { era: 0, title: "A ledger page", text: "In a tobacco tin: a 1931 ledger page. 'Hale's Pride tomato — 400 plants — Covent Garden'.", trigger: Trigger::Dig(4), neighbour: "Hale's Pride! They sold it all over. I thought it was lost.", links: &[21, 25] },
    Find { era: 1, title: "A time capsule", text: "Under the old apple tree, a biscuit tin sealed with wax: 'Mary Hale, aged 14, 1969. Open in 2000.' Photos, a bee badge, a letter to the future.", trigger: Trigger::Dig(5), neighbour: "She buried it the summer of the moon landing. She'd be so pleased someone found it.", links: &[0, 7] },
    Find { era: 1, title: "A beehive base", text: "Square stones and rotted timber in the orchard: the footing of a beehive.", trigger: Trigger::Dig(6), neighbour: "Mary's bees. The orchard fruited like nothing else while she kept them.", links: &[6] },
    Find { era: 1, title: "A tin toy truck", text: "A little tin lorry, red paint mostly gone.", trigger: Trigger::Dig(7), neighbour: "Peter's. He cried for a week when it went missing.", links: &[0] },
    Find { era: 1, title: "A dog tag", text: "'BISCUIT — 1978' on a brass disc, where the soil is salty and hard.", trigger: Trigger::Dig(8), neighbour: "Jack's spaniel. That corner was always his.", links: &[1] },
    Find { era: 2, title: "A wedding ring", text: "The metal detector finds a thin gold band, worn smooth. Engraved inside: 'E & R 1971'.", trigger: Trigger::Dig(9), neighbour: "Eleanor's. She lost it the year Robert died and searched the lawn for weeks.", links: &[13, 14] },
    Find { era: 0, title: "A brass plant label", text: "'Hale's Pride 1931', stamped in brass, by the old glasshouse footings.", trigger: Trigger::Dig(12), neighbour: "Tom Hale labelled everything. Proud man.", links: &[2, 5] },
    Find { era: 0, title: "A 1940s beer bottle", text: "An embossed brown bottle from the local brewery, 1940s.", trigger: Trigger::Dig(11), neighbour: "The land girls during the war — they worked these fields and had their tea down by the hedge.", links: &[] },
    Find { era: 2, title: "A notebook page in a jar", text: "A jam jar, lid rusted shut. Inside, a page in neat handwriting: sowing dates, rainfall, 'Roses pruned — Mary's bed, as always.'", trigger: Trigger::Dig(10), neighbour: "Eleanor wrote everything down. Every day, for twenty years.", links: &[10, 20] },
    Find { era: 1, title: "A date stone", text: "One stone in the plinth under the bay window is carved: 'J.H. 1956'.", trigger: Trigger::Wash(3, 13.0, 0.1, 14.0, 0.7), neighbour: "Jack's father built the house the year I was born.", links: &[1] },
    Find { era: 0, title: "A faded sign", text: "Painted letters ghost through on the shed boards: 'HALE & SONS — NURSERYMEN'.", trigger: Trigger::Wash(8, 1.0, 1.4, 5.0, 2.4), neighbour: "That shed is older than the house. It was their packing shed.", links: &[2, 5] },
    Find { era: 2, title: "Names on the glass", text: "Scratched into a corner pane of the greenhouse: 'Eleanor & Robert — our first tomato 1993'.", trigger: Trigger::Wash(10, 0.2, 0.5, 1.2, 1.2), neighbour: "They put that greenhouse up on the old one's edge, you know.", links: &[10, 21] },
    Find { era: 0, title: "Parch marks", text: "The drought draws lines in the lawn: a long rectangle where the grass browns first. Buried walls hold less water — it's the footprint of the 1920s glasshouse.", trigger: Trigger::Parch, neighbour: "That's it — that's where the glass house stood.", links: &[4, 27] },
    Find { era: 0, title: "Frost lines", text: "On a white morning the frost lingers in a straight band across the lawn: the old path, colder over its stones.", trigger: Trigger::Frost, neighbour: "The path the barrows ran down to the lane.", links: &[17] },
    Find { era: 1, title: "A swing rope", text: "Pruning the oak: a rope, grown deep into the bark of a low limb.", trigger: Trigger::Prune("Oak"), neighbour: "Jack hung that swing for Mary's children. The tree swallowed it.", links: &[6] },
    Find { era: 2, title: "Notebook pages", text: "Clearing the shed, a loose board comes away: a bundle of notebook pages. The entries stop mid-spring, 2017.", trigger: Trigger::Shed, neighbour: "That spring was when it started. Her eyes.", links: &[13, 28] },
    Find { era: 0, title: "Dated seed packets", text: "On the potting bench, in a cocoa tin: paper seed packets, 'Hale's Pride — saved 2016'. They might still grow.", trigger: Trigger::Greenhouse, neighbour: "She kept the Hale tomato going all those years. Do grow it.", links: &[5, 25] },
    Find { era: 2, title: "A garden plan", text: "Under a rotten deck board, wrapped in plastic: Eleanor's drawing of the garden, with the rose bed and the old glasshouse marked 'one day'.", trigger: Trigger::DeckBoard, neighbour: "Her 'one day' list. She never got to it.", links: &[24, 27] },
    Find { era: 1, title: "A photo of the rose bed", text: "Ruth gives you a photo: Mary in 1965 beside a bed of coral roses, 'Mary Hale' — a rose bred for her. She has cuttings.", trigger: Trigger::Neighbour(4), neighbour: "Plant them where they were. By the old apple.", links: &[1, 26] },
    Find { era: 2, title: "Ruth's story", text: "Over the fence, Ruth tells you about Eleanor: widowed in 2009, she kept the garden alone. In 2017 the notes stopped.", trigger: Trigger::Neighbour(9), neighbour: "Find the last page. She told me she'd hidden it where the tomatoes grow.", links: &[20, 28] },
    Find { era: 0, title: "Hale's Pride, grown again", text: "You harvest Hale's Pride tomatoes from seed saved for ninety years.", trigger: Trigger::Restore(1), neighbour: "Oh — that taste. That's my childhood.", links: &[5, 21] },
    Find { era: 1, title: "Mary's roses bloom", text: "The 1960s rose bed blooms again, coral against the old apple.", trigger: Trigger::Restore(2), neighbour: "Mary would have cried. So am I, a little.", links: &[23] },
    Find { era: 0, title: "The glasshouse rebuilt", text: "Glass stands on the old footings again, glowing at dusk from the lane.", trigger: Trigger::Restore(3), neighbour: "You can see it from my window. Just like before.", links: &[4, 17] },
    Find { era: 2, title: "The last page", text: "Inside the rebuilt glasshouse sill, where Eleanor said: one page, written in big careful letters. 'My eyes are going and I can't see my garden any more. I walk it by touch. Whoever comes next — bring back Mary's roses and the glass house. Grow the Hale tomato. Then it will all still be here.'", trigger: Trigger::Ending, neighbour: "So that's what happened. She didn't stop caring. She just couldn't see it.", links: &[20, 24, 25, 26, 27] },
    Find { era: 2, title: "Ruth's letter", text: "A letter from Ruth: 'You finished Eleanor's garden. Come for tea on Sunday — and bring tomatoes.'", trigger: Trigger::Neighbour(29), neighbour: "Thank you, dear.", links: &[28] },
];

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Story {
    pub found: Vec<(u8, i64)>, // (find id, day)
    pub shown: Vec<u8>,        // finds shown to Ruth
    pub last_find_day: i64,
    pub hint_slot: u8,         // pity timer: the slot the world nudges you toward (0 none)
    pub goals: [bool; 3],
    pub ended: bool,
    pub shed_cleared: f32,     // seconds spent clearing the shed
}
impl Story {
    pub fn has(&self, id: usize) -> bool {
        self.found.iter().any(|f| f.0 as usize == id)
    }
    pub fn add(&mut self, id: usize, day: i64) -> Option<&'static Find> {
        if self.has(id) {
            return None;
        }
        self.found.push((id as u8, day));
        self.last_find_day = day;
        self.hint_slot = 0;
        FINDS.get(id)
    }
    pub fn find_for_slot(slot: u8) -> Option<usize> {
        FINDS.iter().position(|f| f.trigger == Trigger::Dig(slot))
    }
    /// Pity timer: after two weeks with nothing, nudge toward the nearest undiscovered slot (the dog paws there,
    /// the patch above it shows sooner).
    pub fn pity(&mut self, day: i64) -> Option<u8> {
        if self.hint_slot == 0 && day - self.last_find_day > 14 {
            self.hint_slot = SLOTS.iter().map(|s| s.0).find(|&s| Self::find_for_slot(s).is_some_and(|f| !self.has(f)) && s != 9).unwrap_or(0);
        }
        (self.hint_slot != 0).then_some(self.hint_slot)
    }
    /// Talking to Ruth: she comments on the newest find you haven't shown her, and gives what she has to give.
    pub fn talk(&mut self, day: i64) -> (String, Vec<usize>) {
        let mut out = vec![];
        let next = self.found.iter().map(|f| f.0).find(|id| !self.shown.contains(id));
        let line = match next {
            Some(id) => {
                self.shown.push(id);
                format!("You show Ruth the {}. “{}”", FINDS[id as usize].title.to_lowercase(), FINDS[id as usize].neighbour)
            }
            None if self.found.is_empty() => "Ruth waves from her porch. “The garden has stories, dear. You'll find them doing the work.”".into(),
            None => "Ruth leans on the fence. “Anything new turned up?”".into(),
        };
        let n = self.found.len();
        for (i, f) in FINDS.iter().enumerate() {
            if let Trigger::Neighbour(k) = f.trigger {
                let need = if k == 29 { self.has(28) } else { n >= k };
                if need && !self.has(i) {
                    self.add(i, day);
                    out.push(i);
                }
            }
        }
        (line, out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn thirty_finds_each_with_a_cause() {
        assert_eq!(FINDS.len(), 30);
        for s in SLOTS {
            assert!(Story::find_for_slot(s.0).is_some(), "slot {} has a find", s.0);
        }
        let mut st = Story::default();
        for k in 0..4 {
            st.add(k, k as i64);
        }
        let (_, got) = st.talk(5);
        assert!(got.iter().any(|&g| FINDS[g].title.contains("rose bed")), "Ruth gives the rose photo after four finds");
        assert_eq!(st.pity(30), Some(3), "slots 1 and 2 are already dug up");
    }
}
