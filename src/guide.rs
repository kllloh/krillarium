//! The field guide: a page for everything that lives in the globe, which
//! fills in as each is found. What is found is kept as bits, one for each
//! page, so pages may be added at the end but never moved.

use crate::coats::{self, Coat, Marks};
use crate::genes::Kind;
use crate::scene::Scene;
use crate::sim::Sim;
use crate::species::{self, Form};
use crate::stats::Subject;
use macroquad::math::vec2;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Who {
    Animal(Kind),
    Plant(Form),
    Shroom(usize),
    Moss,
}

pub struct Page {
    pub who: Who,
    pub name: &'static str,
    pub latin: &'static str,
    /// Where it lives in the wild.
    pub home: &'static str,
    pub note: &'static str,
    /// A clue, until it is found.
    pub clue: &'static str,
}

/// Pearls for a new page, a rare form and a whole chapter.
pub const PRIZES: [f64; 3] = [5.0, 25.0, 30.0];

pub const CHAPTERS: [(&str, std::ops::Range<usize>); 6] = [("Animals", 0..8), ("Canopy", 8..12), ("Middle", 12..18), ("Ground", 18..29), ("Pond", 29..34), ("Hunters", 34..36)];

const fn beast(kind: Kind, name: &'static str, latin: &'static str, home: &'static str, note: &'static str, clue: &'static str) -> Page {
    Page { who: Who::Animal(kind), name, latin, home, note, clue }
}
const fn plant(form: Form, home: &'static str, note: &'static str, clue: &'static str) -> Page {
    let (name, latin) = form.names();
    Page { who: Who::Plant(form), name, latin, home, note, clue }
}
const fn cap(n: usize, home: &'static str, note: &'static str, clue: &'static str) -> Page {
    let (name, latin) = species::SHROOMS[n];
    Page { who: Who::Shroom(n), name, latin, home, note, clue }
}

#[rustfmt::skip]
pub const PAGES: [Page; 36] = [
    beast(Kind::Krill, "Krill", "Nyctiphanes australis", "Cool seas around Tasmania and the south-east.", "Seabirds, penguins and fish all feast on its swarms. In the wild it lives in the sea, not in ponds.", "It darts about among the pondweed, all legs and feelers."),
    beast(Kind::Beetle, "Green Christmas beetle", "Anoplognathus viridiaeneus", "Gum forests of the east coast.", "Also called the king beetle. Adults chew gum leaves in the weeks around Christmas.", "A shiny green back among the ferns."),
    beast(Kind::Beetle, "Copper Christmas beetle", "Anoplognathus porosus", "Woodland and gardens of the south-east.", "Its grubs spend their lives in the soil, eating roots, and the adults fly to lights on warm nights.", "Something on the bank gleams like an old penny."),
    beast(Kind::Beetle, "Golden stag beetle", "Lamprima aurata", "The south-east, and Tasmania.", "Males have long jaws for wrestling rivals. They may be gold, green or blue.", "Look for a beetle with antlers."),
    beast(Kind::Beetle, "Rhinoceros beetle", "Xylotrupes australicus", "Queensland and northern New South Wales.", "Males shove each other off branches with their horns, and hiss when they are picked up.", "Look for a beetle with a horn on its nose."),
    beast(Kind::Beetle, "Transverse ladybird", "Coccinella transversalis", "Almost everywhere in Australia.", "Grubs and adults both hunt aphids, which makes them good friends to a gardener.", "Red, round and spotted."),
    beast(Kind::Firefly, "Blue Mountains firefly", "Atyphella lychnus", "Damp gullies near Sydney.", "It flashes just after dusk, for a few weeks from late spring.", "Wait for dark, and watch for a small light."),
    beast(Kind::Ant, "Banded sugar ant", "Camponotus consobrinus", "Woodland and gardens of the south-east.", "It comes out mostly at night for nectar, and for the sweet dew that sap-sucking bugs leave.", "Someone is carrying the fallen leaves away."),
    plant(Form::TreeFern, "Wet gullies from Queensland to Tasmania.", "It may grow only a few centimetres in a year. Mosses and small ferns make their home on its trunk.", "A crown of fronds on top of a furry trunk."),
    plant(Form::Wattle, "Open forest of the south-east.", "Australia's floral emblem. Wattle Day is on the first of September.", "A tree full of yellow pompoms."),
    plant(Form::GrassTree, "Heath and forest of the south-east.", "It grows very slowly. A fire often makes it send up its tall spike of flowers.", "A tree with a skirt of grass and a spear on top."),
    plant(Form::Gum, "The high country, up to where trees stop.", "Wind and snow twist the old ones, and their bark peels in ribbons of cream and grey.", "A pale trunk with drooping blue-green leaves."),
    plant(Form::Fern, "Creek banks and damp gullies of the east.", "Its fronds are laid out like the bones of a fish, and it often grows in great patches.", "Low green fronds, like the bones of a fish."),
    plant(Form::Cunjevoi, "Rainforests of Queensland and New South Wales.", "It has sweet-smelling flowers and bright red berries, but every part is poisonous.", "Big glossy leaves shaped like hearts."),
    plant(Form::KoalaFern, "Sandy country near the Queensland border.", "It is not a fern at all, but a sedge. Florists prize its soft, curling stems.", "Tall and feathery. Its name mentions a sleepy animal."),
    plant(Form::Heath, "Heath and forest of the south-east.", "The pink form is Victoria's floral emblem. Honeyeaters drink from its narrow bells.", "Rows of pink bells up a tall stem."),
    plant(Form::Pitcher, "One small corner of the south-west, near Albany.", "Insects fall into its lidded jugs and drown. It has no close relatives anywhere.", "Small jugs with lids, waiting for a visitor."),
    plant(Form::KangarooPaw, "Sandy plains of southern Western Australia.", "Its furry flowers dab pollen on the heads of the birds that come to drink.", "Red, furry and shaped like a paw."),
    plant(Form::Sunray, "Hills and high plains of the south-east.", "Its petals are really papery leaves, and they keep their shape when dried.", "A white paper daisy."),
    plant(Form::Bluebell, "Grassland across southern Australia.", "In dry times it dies back to a thick root, and it returns with the rain.", "A small blue star on a thin stem."),
    plant(Form::DesertPea, "The dry inland.", "South Australia's floral emblem. Its hard seeds can wait years for rain.", "Red petals with a black eye."),
    plant(Form::Violet, "Shady, damp places in the east.", "It creeps along the ground on runners. The flowers can be eaten, and look fine on a cake.", "A shy purple and white flower."),
    plant(Form::BillyButtons, "Inland plains of the east.", "Each yellow ball is hundreds of tiny flowers, packed tightly together.", "A yellow ball on a stick."),
    plant(Form::MullaMulla, "Dry country across the inland.", "Long, soft hairs give its pink spikes their fluffy look.", "A fluffy pink bottlebrush."),
    plant(Form::Pigface, "Dunes and cliffs of the south coast.", "Its fruit and its salty leaves have long been food for Aboriginal people.", "A bright pink flower that sits very low."),
    Page { who: Who::Moss, name: "Cushion moss", latin: "Leucobryum candidum", home: "Damp forest floors of the east.", note: "Empty cells in its leaves soak up water. As they dry, it turns almost white.", clue: "Soft green pillows, underfoot." },
    cap(0, "Leaf litter in the forests of the east.", "Its sticky red cap is smaller than a fingernail. It feeds on fallen twigs.", "A small ruby cap in the leaves."),
    cap(1, "Rotting logs in wet southern forests.", "It also grows in New Zealand and Chile. All of these lands were once joined.", "Tiny umbrellas, blue as the sky."),
    cap(2, "The foot of old trees in the south.", "It glows a soft green in the dark. It looks good to eat, but it is poisonous.", "A pale cap. They say it glows."),
    plant(Form::Reed, "Slow water all over Australia.", "Aboriginal people bake its starchy roots, and make strong string from the fibres.", "Brown velvet spikes at the water's edge."),
    plant(Form::Lily, "Billabongs of the north.", "Its flowers open by day, and stand well clear of the water.", "Round pads, floating on the pond."),
    plant(Form::Ribbon, "Rivers and lakes of the east and south.", "Its flowers reach the surface on long stalks that coil back down like springs.", "Long green ribbons, waving under water."),
    plant(Form::Milfoil, "Still water, mostly inland.", "Strong light turns its stems red. Small animals hide among its feathers.", "An underwater plant made of feathers."),
    plant(Form::Stem, "Rivers and lakes of the south and east.", "Many pondweeds float their upper leaves. This one keeps all of them under water.", "Leafy stems, right down in the pond."),
    beast(Kind::Spider, "Peacock spider", "Maratus volans", "Heath and dry forest in the south and east.", "The male lifts a bright fan and waves his legs to win a mate. The real one is no bigger than a grain of rice.", "Eight legs, and big eyes that watch the ants."),
    beast(Kind::Perch, "Southern pygmy perch", "Nannoperca australis", "Weedy creeks and swamps of the south-east.", "It snaps up small water creatures, and is seldom longer than a finger. Males turn red in the breeding season.", "The krill keep well away from its mouth."),
];

/// Which page an animal belongs on.
fn beast_page(kind: Kind, coat: &Coat) -> usize {
    match (kind, coat.name) {
        (Kind::Krill, _) => 0,
        (Kind::Firefly, _) => 6,
        (Kind::Ant, _) => 7,
        (Kind::Spider, _) => 34,
        (Kind::Perch, _) => 35,
        (_, "copper") => 2,
        (_, "cobalt" | "gold") => 3,
        (_, "plum") => 4,
        (_, "red") => 5,
        _ => 1,
    }
}
/// Each animal has one form that is seldom seen.
const RARE: [&str; 10] = ["a spotted blue krill", "a striped green one", "a banded copper one", "a striped gold one", "a two-tone one", "a giant ladybird", "a striped slate one", "a honey-coloured soldier", "a striped black dancer", "a banded gold one with red fins"];
/// What the rare form on a page is, if it has one.
pub fn rare_form(page: usize) -> Option<&'static str> {
    match page {
        0..=7 => Some(RARE[page]),
        34 | 35 => Some(RARE[page - 26]),
        _ => None,
    }
}
fn rare(page: usize, c: &Coat) -> bool {
    match page {
        0 => c.name == "blue" && c.marks == Marks::Spotted,
        1 | 6 => c.marks == Marks::Striped && (page == 1 || c.name == "slate"),
        2 => c.marks == Marks::Banded,
        3 => c.name == "gold" && c.marks == Marks::Striped,
        4 => c.marks == Marks::TwoTone,
        5 => c.size > 1.10,
        34 => c.name == "black" && c.marks == Marks::Striped && c.build == 1,
        35 => c.name == "gold" && c.marks == Marks::Banded && c.build == 1,
        _ => c.name == "honey" && c.build == 1,
    }
}

/// The page for something in the globe, and whether it is a rare form.
pub fn page_of(s: Subject, sim: &Sim, scene: &Scene) -> Option<(usize, bool)> {
    let l = &scene.land;
    let animal = |kind, id| {
        let c = coats::coat(kind, id)?;
        let page = beast_page(kind, &c);
        Some((page, rare(page, &c)))
    };
    let plain = |who| PAGES.iter().position(|p| p.who == who).map(|p| (p, false));
    match s {
        Subject::Krill(id) => animal(Kind::Krill, id),
        Subject::Bug(id) => animal(sim.bugs.iter().find(|b| b.lifespan == id)?.kind.kind(), id),
        Subject::Fern(i) => plain(Who::Plant(species::bank(l.ferns[i].0, l.ferns[i].1).0)),
        Subject::Weed(i) => plain(Who::Plant(species::pond(l.weeds[i].0, l.base(l.weeds[i].0)))),
        Subject::Flower(i) => plain(Who::Plant(species::flower(l.flowers[i].0))),
        Subject::Shroom(i) => plain(Who::Shroom(i % 3)),
        Subject::Moss(_) => plain(Who::Moss),
        Subject::Decor(_) => None,
    }
}

/// Everything in the globe just now that belongs on a page.
pub fn here(page: usize, sim: &Sim, scene: &Scene) -> Vec<(Subject, bool)> {
    let l = &scene.land;
    let mut all: Vec<Subject> = match PAGES[page].who {
        Who::Animal(Kind::Krill) => sim.krill.iter().map(|k| Subject::Krill(k.lifespan)).collect(),
        Who::Animal(_) => sim.bugs.iter().map(|b| Subject::Bug(b.lifespan)).collect(),
        Who::Shroom(_) => (0..l.shrooms.len()).map(Subject::Shroom).collect(),
        Who::Plant(_) => (0..l.ferns.len()).map(Subject::Fern).chain((0..l.weeds.len()).map(Subject::Weed)).chain((0..l.flowers.len()).map(Subject::Flower)).collect(),
        Who::Moss => {
            // Where it grows thickest, which is where it starts.
            let spots = (0..900).map(|i| vec2((i % 30) as f32 / 15.0 - 0.97, (i / 30) as f32 / 15.0 - 0.97));
            spots.filter(|q| q.length() < 0.9 && l.grows(*q, 0.03) && !l.covered(*q)).min_by(|a, b| l.patch(*a).total_cmp(&l.patch(*b))).map(Subject::Moss).into_iter().collect()
        }
    };
    all.retain(|s| scene.around(*s, sim).is_some());
    all.into_iter().filter_map(|s| page_of(s, sim, scene).filter(|p| p.0 == page).map(|p| (s, p.1))).collect()
}

/// A few ordinary looks for an animal's portrait, and its rare one if found.
pub fn looks(page: usize, with_rare: bool) -> Vec<Coat> {
    let Who::Animal(kind) = PAGES[page].who else { return vec![] };
    let mut out: Vec<Coat> = vec![];
    let coats = || (0..2000).filter_map(|i| coats::coat(kind, 50.0 + i as f64 * 0.137)).filter(|c| beast_page(kind, c) == page);
    for c in coats().take(120) {
        // Of the spiders, only males have the fan that everyone comes to see.
        let best = kind != Kind::Spider || c.build == 1;
        if best && out.len() < 6 && !rare(page, &c) && out.iter().all(|o| (o.name, o.marks) != (c.name, c.marks)) {
            out.push(c);
        }
    }
    if with_rare {
        out.splice(0..0, coats().find(|c| rare(page, c)));
    }
    out
}

/// What has been found so far. It belongs to the player, not to one tank.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Found {
    pub pages: u64,
    pub rare: u64,
}
impl Found {
    pub fn has(&self, page: usize) -> bool {
        self.pages >> page & 1 == 1
    }
    pub fn has_rare(&self, page: usize) -> bool {
        self.rare >> page & 1 == 1
    }
    pub fn count(&self) -> u32 {
        self.pages.count_ones()
    }
    pub fn read(pages: &str, rare: &str) -> Option<Found> {
        let f = Found { pages: pages.parse().ok()?, rare: rare.parse().ok()? };
        (f.pages < 1 << PAGES.len() && f.rare < 1 << PAGES.len()).then_some(f)
    }
    /// Note a sighting. Gives the pearls it earns and what to say, if it is new.
    pub fn sight(&mut self, page: usize, rare: bool) -> Option<(f64, String)> {
        let p = &PAGES[page];
        let (mut pearls, mut words) = (0.0, String::new());
        if !self.has(page) {
            self.pages |= 1 << page;
            pearls += PRIZES[0];
            words = format!("New in your field guide: {}.", p.name);
            let (name, range) = CHAPTERS.iter().find(|c| c.1.contains(&page))?;
            if range.clone().all(|i| self.has(i)) {
                pearls += PRIZES[2];
                words += &format!(" That fills the {} chapter!", name.to_lowercase());
            }
        }
        if rare && !self.has_rare(page) {
            self.rare |= 1 << page;
            pearls += PRIZES[1];
            let form = rare_form(page)?;
            words = if words.is_empty() { format!("A rare find: {form}!") } else { format!("{words} And a rare one: {form}!") };
        }
        (pearls > 0.0).then(|| (pearls, format!("{words} {pearls:.0} pearls.")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canvas::wrap;

    #[test]
    fn pages_are_in_order_and_fit() {
        let mut next = 0;
        for (name, range) in CHAPTERS {
            assert_eq!(range.start, next, "{name}");
            next = range.end;
        }
        assert_eq!(next, PAGES.len());
        for (i, p) in PAGES.iter().enumerate() {
            assert!(wrap(p.home, 42).len() <= 2 && wrap(p.note, 42).len() <= 3 && wrap(p.clue, 42).len() <= 2, "{}", p.name);
            assert!(PAGES[..i].iter().all(|q| q.name != p.name && q.who != p.who || matches!(p.who, Who::Animal(_))));
        }
    }

    #[test]
    fn everything_can_be_found_and_rare_things_are_rare() {
        // Between them, a few tanks grow every plant.
        let mut seen = std::collections::HashSet::new();
        for seed in 1..9 {
            let mut app = crate::ui::App::new(seed);
            app.sim.advance(14.0);
            (0..30).for_each(|_| app.update(0.05));
            let now: Vec<usize> = (0..PAGES.len()).filter(|p| !here(*p, &app.sim, &app.scene).is_empty()).collect();
            println!("tank {seed}: {} of {}", now.len(), PAGES.len());
            assert!(now.len() > 22, "{now:?}");
            seen.extend(now);
        }
        let missing: Vec<_> = (0..PAGES.len()).filter(|p| !seen.contains(p)).map(|p| PAGES[p].name).collect();
        assert!(missing.is_empty(), "{missing:?}");
        for kind in [Kind::Krill, Kind::Beetle, Kind::Firefly, Kind::Ant, Kind::Spider, Kind::Perch] {
            let all: Vec<Coat> = (0..20000).filter_map(|i| coats::coat(kind, 40.0 + i as f64 * 0.0137)).collect();
            for page in (0..PAGES.len()).filter(|p| PAGES[*p].who == Who::Animal(kind)) {
                let n = all.iter().filter(|c| beast_page(kind, c) == page && rare(page, c)).count() as f32 / all.len() as f32;
                println!("{}: {:.1}% of {kind:?}", rare_form(page).unwrap(), n * 100.0);
                assert!((0.01..0.06).contains(&n));
                assert!(looks(page, true).len() > looks(page, false).len() && !looks(page, false).is_empty());
            }
        }
    }

    #[test]
    fn finds_pay_once() {
        let mut f = Found::default();
        assert_eq!(f.sight(0, false).unwrap().0, PRIZES[0]);
        assert!(f.sight(0, false).is_none());
        assert_eq!(f.sight(0, true).unwrap().0, PRIZES[1]);
        assert!(f.sight(0, true).is_none());
        let last: Vec<f64> = (8..12).map(|p| f.sight(p, false).unwrap().0).collect();
        assert_eq!(last, [5.0, 5.0, 5.0, 35.0]);
        assert_eq!(Found::read(&f.pages.to_string(), &f.rare.to_string()), Some(f));
        assert!(Found::read(&u64::MAX.to_string(), "0").is_none() && Found::read("x", "0").is_none());
    }
}
