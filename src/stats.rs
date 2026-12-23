//! What the card says about one animal or plant. Every reading comes from the
//! same numbers the ecosystem runs on.

use crate::coats;
use crate::genes::{Genes, Kind};
use crate::scene::Scene;
use crate::shop::Item;
use crate::species;
use crate::temper::{Nature, Temper};
use crate::sim::{ramp, BugKind, Plant, Sim, BUG_LAYS, KRILL_LAYS};
use macroquad::math::Vec2;

/// One living thing the player can look at. Animals are known by their
/// lifespan, which is theirs alone and never changes.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Subject {
    Krill(f64),
    Bug(f64),
    Fern(usize),
    Weed(usize),
    Shroom(usize),
    Flower(usize),
    Moss(Vec2),
    /// Not living, but it can be moved or returned.
    Decor(usize),
}

#[derive(Clone)]
pub struct Row {
    pub name: &'static str,
    pub value: String,
    pub fill: f64,
    pub fine: bool,
}
fn row(name: &'static str, value: String, fill: f64, fine: bool) -> Row {
    Row { name, value, fill, fine }
}
fn share(name: &'static str, v: f64, least: f64) -> Row {
    row(name, format!("{:.0}%", v * 100.0), v, v >= least)
}

pub struct Card {
    /// An animal's own name, or the kind of plant.
    pub title: String,
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    pub kind: &'static str,
    pub sub: String,
    pub rows: Vec<Row>,
    pub line: &'static str,
    pub happy: bool,
}

const MEN: [&str; 24] = [
    "Gaius", "Lucius", "Marcus", "Quintus", "Titus", "Aulus", "Decimus", "Servius", "Publius", "Cassius", "Julius", "Horatius",
    "Virgil", "Ovidius", "Claudius", "Aurelius", "Valerius", "Cornelius", "Flavius", "Antonius", "Tiberius", "Octavius", "Fabius", "Septimus",
];
const MEN_LAST: [&str; 20] = [
    "Felix", "Maximus", "Rufus", "Magnus", "Cicero", "Cato", "Corvus", "Severus", "Pulcher", "Crispus",
    "Balbus", "Varro", "Piso", "Lepidus", "Naso", "Drusus", "Brutus", "Scipio", "Paulus", "Justus",
];
const WOMEN: [&str; 24] = [
    "Livia", "Julia", "Claudia", "Octavia", "Cornelia", "Flavia", "Antonia", "Aurelia", "Valeria", "Cassia", "Fabia", "Lucia",
    "Marcia", "Tullia", "Aemilia", "Horatia", "Sabina", "Drusilla", "Portia", "Calpurnia", "Lavinia", "Junia", "Servilia", "Camilla",
];
const WOMEN_LAST: [&str; 20] = [
    "Felix", "Maxima", "Rufa", "Magna", "Serena", "Pia", "Bella", "Severa", "Pulchra", "Crispina",
    "Prisca", "Faustina", "Marcella", "Lepida", "Paulina", "Drusa", "Vera", "Stella", "Augusta", "Justa",
];

/// A Roman name for an animal. It comes from the animal's lifespan, so it
/// lasts for life and needs no saving.
pub fn name(lifespan: f64) -> String {
    let mut n = lifespan.to_bits();
    n = (n ^ (n >> 31)).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    n = (n ^ (n >> 29)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    n ^= n >> 32;
    let (first, last) = if n & 1 == 0 { (MEN, MEN_LAST) } else { (WOMEN, WOMEN_LAST) };
    format!("{} {}", first[(n >> 1) as usize % 24], last[(n >> 24) as usize % 20])
}

/// Such as "Spotted red beetle, growing".
fn looks(kind: Kind, id: f64, stage: &str) -> String {
    let s = coats::coat(kind, id).map_or(String::new(), |c| format!("{} {}", c.words(), c.species.0));
    let s = format!("{s}, {stage}");
    s[..1].to_uppercase() + &s[1..]
}

fn species_of(kind: Kind, id: f64) -> Vec<Row> {
    coats::coat(kind, id).map(|c| row("Kind", c.species.1.into(), 0.0, true)).into_iter().collect()
}

/// What every animal has.
struct Body {
    health: f64,
    fed: f64,
    size: f64,
    age: f64,
    lifespan: f64,
    rest: f64,
    /// How near it is to the size at which it lays.
    ripe: f64,
    asleep: bool,
    /// When it rises and goes to bed, and the time now.
    hours: (f64, f64),
    now: f64,
    temper: Temper,
}
impl Body {
    /// What its spirits are like, when they are worth a mention.
    fn feeling(&self) -> Option<(&'static str, bool)> {
        let nature = Nature::of(self.lifespan);
        let t = &self.temper;
        match () {
            _ if self.asleep => None,
            _ if t.buzz > 0.35 => Some(("Full of ginger, and racing about.", true)),
            _ if t.buzz < -0.35 => Some(("Soothed by camomile, and ready for a nap.", true)),
            _ if t.mood > 0.80 => Some((nature.bliss(), true)),
            _ if t.mood < 0.37 => Some(("In low spirits. A treat would cheer it up.", false)),
            _ => None,
        }
    }
    fn old(&self) -> bool {
        self.age > self.lifespan * 0.85
    }
    fn small(&self) -> bool {
        self.ripe < 0.45 && self.age > 8.0
    }
    fn stage(&self, young: &str) -> String {
        if self.old() { "elder" } else if self.small() { "small for its age" } else if self.ripe < 0.45 { young } else if self.ripe < 1.0 { "growing" } else { "adult" }.into()
    }
    /// When it next wakes or goes to bed, and how far off that is.
    fn next(&self) -> Row {
        let (rise, bed) = self.hours;
        let (name, from, to) = if self.asleep { ("Wakes", bed, rise) } else { ("Sleeps", rise, bed) };
        let through = (self.now - from).rem_euclid(24.0) / (to - from).rem_euclid(24.0).max(0.1);
        row(name, format!("{:02}:{:02}", to as i32, (to.fract() * 6.0) as i32 * 10), through.min(1.0), true)
    }
    fn rows(&self) -> Vec<Row> {
        let eggs = match () {
            _ if self.ripe < 1.0 => "Growing".into(),
            _ if self.rest > 0.0 => format!("{:.0} days", self.rest.ceil()),
            _ => "Ready".into(),
        };
        let days = self.age as i32;
        let nature = Nature::of(self.lifespan);
        vec![
            row("Mood", self.temper.word(nature).into(), self.temper.mood, self.temper.mood > 0.37),
            row("Nature", nature.word().into(), 0.0, true),
            row("Loves", nature.loves().name().into(), 0.0, true),
            share("Health", self.health.max(0.0), 0.5),
            share("Fed", self.fed, 0.34),
            share("Size", self.size.min(1.0), 0.0),
            row("Age", format!("{days} day{}", if days == 1 { "" } else { "s" }), self.age / self.lifespan, !self.old()),
            row("Eggs", eggs, self.ripe.min(1.0) * (1.0 - self.rest.max(0.0) / 10.0), true),
            self.next(),
        ]
    }
}

/// What it has inherited.
fn heritage(kind: Kind, g: &Genes) -> Vec<Row> {
    let [tough, lean] = kind.traits();
    let likes = kind.best() + g.warm;
    vec![
        row("Likes", format!("{likes:.0}C"), (likes - 10.0) / 25.0, true),
        share(tough, g.tough, 0.0),
        share(lean, g.lean, 0.0),
        row("Line", if g.age < 0.5 { "Wild".into() } else { format!("Gen {:.0}", g.age) }, g.age / 25.0, true),
    ]
}

/// True if an animal is about to reach the end of a full life.
pub fn aged(sim: &Sim, s: Subject) -> bool {
    match s {
        Subject::Krill(id) => sim.krill.iter().any(|k| k.lifespan == id && k.age > id - 0.5),
        Subject::Bug(id) => sim.bugs.iter().any(|b| b.lifespan == id && b.age > id - 0.5),
        _ => false,
    }
}

pub fn card(sim: &Sim, scene: &Scene, s: Subject) -> Option<Card> {
    let size = scene.stature(s) as f64;
    Some(match s {
        Subject::Krill(id) => {
            let k = sim.krill.iter().find(|k| k.lifespan == id)?;
            let body = Body {
                health: k.health,
                fed: ramp(k.mass / k.peak, 0.4, 1.0),
                size: k.mass / 0.55,
                age: k.age,
                lifespan: k.lifespan,
                rest: k.rest,
                ripe: k.mass / KRILL_LAYS,
                asleep: k.sleep > 0.5,
                hours: sim.hours_of(false, id),
                now: sim.day.fract() * 24.0,
                temper: k.temper,
            };
            let trouble = match () {
                _ if sim.krill_harm(&k.genes).0 > 0.05 => Some("Gasping. The pond needs more oxygen."),
                _ if sim.temp - k.genes.warm > 27.5 => Some("Too hot. Lower the heater."),
                _ if sim.temp - k.genes.warm < 11.5 => Some("Too cold. Raise the heater."),
                _ if body.fed < 0.34 => Some("Starving. It needs more algae to graze."),
                _ if k.health < 0.6 => Some("Poorly, but on the mend."),
                _ => None,
            };
            let calm = match () {
                _ if body.asleep => "Asleep near the bottom until morning.",
                _ if k.sleep < -0.1 => "Startled awake!",
                _ if body.old() => "Slowing down after a long life.",
                _ if body.small() => "Food has been scarce, but it is eating now.",
                _ if body.ripe < 0.45 => "Newly hatched and eating all it can.",
                _ if body.ripe < 1.0 => "Grazing on algae and growing.",
                _ if k.rest > 0.0 => "Full grown, resting between broods.",
                _ => "Ready to lay eggs.",
            };
            Card { title: name(id), kind: "Krill", sub: looks(Kind::Krill, id, &body.stage("hatchling")), rows: [species_of(Kind::Krill, id), body.rows(), heritage(Kind::Krill, &k.genes)].concat(), line: trouble.unwrap_or(body.feeling().map_or(calm, |f| f.0)), happy: trouble.is_none() && body.feeling().is_none_or(|f| f.1) }
        }
        Subject::Bug(id) => {
            let b = sim.bugs.iter().find(|b| b.lifespan == id)?;
            let beetle = b.kind == BugKind::Beetle;
            let ant = b.kind == BugKind::Ant;
            let fish = b.kind == BugKind::Perch;
            let kin = b.kind.kind();
            let body = Body {
                health: b.health,
                fed: ramp(b.mass / b.kind.scale(), 0.03, 0.18),
                size: b.mass / (0.42 * b.kind.scale()),
                age: b.age,
                lifespan: b.lifespan,
                rest: b.rest,
                ripe: b.mass / (BUG_LAYS * b.kind.scale()),
                asleep: b.sleep > 0.5,
                hours: sim.hours_of(b.kind == BugKind::Firefly, id),
                now: sim.day.fract() * 24.0,
                temper: b.temper,
            };
            let [cold, hot, wet, dry] = sim.bug_harm(b.kind, &b.genes);
            let trouble = match () {
                _ if cold > 0.05 => Some("Too cold. Raise the heater."),
                _ if hot > 0.05 => Some("Too hot. Lower the heater."),
                _ if wet > 0.05 => Some("The soil is flooding. Ease off the mist."),
                _ if dry > 0.05 && fish => Some("Gasping. The pond needs more oxygen."),
                _ if dry > 0.05 => Some("The soil is too dry. Add mist."),
                _ if body.fed < 0.28 && b.age > 2.0 => Some(if fish { "Hungry. Too few krill to hunt." } else if b.kind.hunts() { "Hungry. Too few beetles and ants to hunt." } else if beetle || ant { "Hungry. It needs fallen litter." } else { "Hungry. It needs more ferns." }),
                _ if b.health < 0.6 => Some("Poorly, but on the mend."),
                _ => None,
            };
            let calm = match () {
                _ if fish && body.asleep => "Asleep near the bottom until morning.",
                _ if ant && body.asleep => "Asleep in the nest until morning.",
                _ if scene.at_home(b) => if beetle { "Asleep in the castle until morning." } else { "Asleep in the castle until dusk." },
                _ if body.asleep => if beetle || b.kind.hunts() { "Asleep by a fern until morning." } else { "Asleep on a fern until dusk." },
                _ if b.sleep < -0.1 => "Startled awake!",
                _ if b.sleep > 0.02 => "Yawning, and off to bed.",
                _ if ant && sim.moisture() > 0.80 => "The nest is filling with water.",
                _ if body.old() => "Slowing down after a long life.",
                _ if b.chase.quarry != 0.0 => if fish { "Stalking a krill." } else { "Creeping up on its next meal." },
                _ if b.kind == BugKind::Spider && scene.dance(b) > 0.4 && coats::coat(kin, id).is_some_and(|c| c.build == 1) => "Dancing, with his fan held high.",
                _ if b.kind.hunts() && b.mass < 0.45 * b.kind.scale() => "Watching for something to hunt.",
                _ if b.kind.hunts() => "Well fed, and leaving the others alone.",
                _ if ant && b.errand.load && b.errand.below => "Taking a piece of leaf down to be composted.",
                _ if ant && b.errand.load => "Carrying a piece of leaf home.",
                _ if ant && b.errand.below => "Busy in the nest, turning litter into nutrients.",
                _ if ant => "Out looking for fallen leaves.",
                _ if !beetle && scene.darkness() > 0.5 => "Glowing to find company.",
                _ if beetle => "Clearing up fallen litter.",
                _ => "Sipping from the ferns.",
            };
            let kind = ["Beetle", "Firefly", "Ant", "Spider", "Perch"][b.kind as usize];
            // What the whole nest gives back each day.
            let nest = ant.then(|| row("Compost", format!("+{:.2}", sim.ant_yield()), (sim.ant_yield() / 0.5).min(1.0), true));
            Card { title: name(id), kind, sub: looks(kin, id, &body.stage("young")), rows: species_of(kin, id).into_iter().chain(body.rows()).chain(nest).chain(heritage(kin, &b.genes)).collect(), line: trouble.unwrap_or(body.feeling().map_or(calm, |f| f.0)), happy: trouble.is_none() && body.feeling().is_none_or(|f| f.1) }
        }
        Subject::Fern(_) | Subject::Weed(_) | Subject::Moss(_) => {
            let (kind, what, (title, sub), name) = match s {
                Subject::Fern(i) => (Plant::Fern, "Fern", species::bank(scene.land.ferns[i].0, scene.land.ferns[i].1).0.names(), "Size"),
                Subject::Weed(i) => {
                    let q = scene.land.weeds[i].0;
                    (Plant::Weed, "Waterweed", species::pond(q, scene.land.base(q)).names(), "Size")
                }
                _ => (Plant::Moss, "Moss", ("Cushion moss", "Leucobryum candidum"), "Cover"),
            };
            let g = sim.growth(kind);
            let night = sim.light_now < 0.02;
            let net = g.gain - g.burn - g.shed;
            let third = if kind == Plant::Weed { share("Warmth", g.warm, 0.4) } else { share("Water", g.water, 0.6) };
            let rows = vec![
                share(name, size.min(1.0), 0.0),
                share("Health", 1.0 - g.stress, 0.7),
                if night { row("Light", "Night".into(), 0.0, true) } else { share("Light", g.light, 0.4) },
                third,
                share("Food", g.food, 0.35),
                row("Growth", format!("{:+.0}%", net * 100.0), net / 0.25, net > 0.0 || night),
            ];
            let genes = &sim.plant_genes[kind as usize];
            let level = match s {
                Subject::Fern(i) if scene.land.ferns[i].1 > species::TREE => Some("Canopy"),
                Subject::Fern(_) => Some("Middle"),
                Subject::Moss(_) => Some("Ground"),
                _ => None,
            };
            let level = level.map(|l| row("Level", l.into(), 0.0, true)).into_iter().collect();
            let rows = [level, rows, heritage([Kind::Weed, Kind::Moss, Kind::Fern][kind as usize], genes)].concat();
            let trouble = match () {
                _ if g.water < 0.6 && sim.moisture() < 0.5 => Some("Drying out. Add mist."),
                _ if g.water < 0.6 => Some("Its roots are drowning. Ease off the mist."),
                _ if sim.ctl.light > 0.85 && !sim.gear[2] && kind != Plant::Weed => Some("The lamp is scorching it. Dim the light."),
                _ if g.warm < 0.4 => Some(if sim.temp > 21.0 + sim.plant_genes[kind as usize].warm { "Too hot to grow. Lower the heater." } else { "Too cold to grow. Raise the heater." }),
                _ if g.food < 0.35 => Some("Short of nutrients. Add minerals."),
                _ if sim.lamp() > 0.9 && g.light < 0.4 => {
                    Some(if kind == Plant::Weed && sim.algae > 18.0 { "Shaded by algae. Skim the pond." } else { "It wants more light." })
                }
                _ => None,
            };
            let calm = match () {
                _ if night => "Resting until the lamp comes on.",
                _ if net > 0.02 => "Growing, and giving off oxygen.",
                _ => "Holding steady.",
            };
            Card { title: title.into(), kind: what, sub: sub.into(), rows, line: trouble.unwrap_or(calm), happy: trouble.is_none() }
        }
        Subject::Shroom(i) => {
            let scarce = sim.litter < 1.5;
            Card {
                title: species::SHROOMS[i % 3].0.into(),
                kind: "Mushroom",
                sub: species::SHROOMS[i % 3].1.into(),
                rows: vec![
                    row("Level", "Ground".into(), 0.0, true),
                    share("Size", size, 0.0),
                    share("Litter", (sim.litter / 6.0).min(1.0), 0.25),
                    share("Damp", sim.moisture(), 0.3),
                ],
                line: if scarce { "Shrinking. Little litter is left to eat." } else { "Turning fallen leaves back into nutrients." },
                happy: !scarce,
            }
        }
        Subject::Decor(i) => {
            let info = scene.land.trinkets.get(i)?.item.info();
            let lodgers = scene.lodgers(i, sim);
            let rows = if scene.land.trinkets[i].item == Item::Castle { vec![row("Asleep", format!("{lodgers}"), lodgers as f64 / 12.0, true)] } else { vec![] };
            Card { title: info.name.into(), kind: info.name, sub: "Curiosity".into(), rows, line: info.blurb, happy: true }
        }
        Subject::Flower(i) => Card {
            title: species::flower(scene.land.flowers[i].0).names().0.into(),
            kind: "Flower",
            sub: species::flower(scene.land.flowers[i].0).names().1.into(),
            rows: vec![
                row("Level", "Ground".into(), 0.0, true),
                share("Open", size, 0.0),
                share("Moss", (sim.moss / 20.0).min(1.0), 0.2),
                share("Damp", sim.moisture(), 0.3),
            ],
            line: if sim.moisture() < 0.3 { "Drooping. The soil is too dry." } else { "It opens wherever the moss grows thick." },
            happy: true,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_varied_and_last_through_a_save() {
        let mut sim = Sim::new(5);
        sim.advance(12.0);
        let all = |s: &Sim| -> Vec<String> { s.krill.iter().map(|k| k.lifespan).chain(s.bugs.iter().map(|b| b.lifespan)).map(name).collect() };
        let names = all(&sim);
        assert_eq!(names, all(&Sim::from_text(&sim.to_text()).unwrap()));
        let different: std::collections::HashSet<_> = names.iter().collect();
        println!("{names:?}");
        assert!(names.len() > 30 && different.len() * 10 > names.len() * 9, "{} of {}", different.len(), names.len());
        assert!(names.iter().all(|n| n.len() <= 20));
    }
}
