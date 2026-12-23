//! What pearls can buy: decorations to place in the globe, and better gear.

use crate::genes::Kind;
use macroquad::math::Vec2;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Item {
    Shells,
    Starfish,
    Rocks,
    Driftwood,
    Chest,
    Castle,
    Amphora,
    Anchor,
    Stones,
    DivingBell,
    Moai,
    Pyramid,
    Temple,
    Lighthouse,
    Shipwreck,
    Armillary,
}

pub struct Info {
    pub name: &'static str,
    pub price: f64,
    pub blurb: &'static str,
    /// Room it needs, and its height, in globe radii.
    pub foot: f32,
    pub tall: f32,
    /// Creatures have to go round or over it.
    pub solid: bool,
}

impl Item {
    pub const ALL: [Item; 16] = [
        Item::Shells,
        Item::Starfish,
        Item::Rocks,
        Item::Driftwood,
        Item::Chest,
        Item::Castle,
        Item::Amphora,
        Item::Anchor,
        Item::Stones,
        Item::DivingBell,
        Item::Moai,
        Item::Pyramid,
        Item::Temple,
        Item::Lighthouse,
        Item::Shipwreck,
        Item::Armillary,
    ];

    pub fn info(self) -> Info {
        let info = |name, price, blurb, foot, tall, solid| Info { name, price, blurb, foot, tall, solid };
        match self {
            Item::Shells => info("Shells", 8.0, "A scallop, a spire and one lost pearl.", 0.075, 0.05, false),
            Item::Starfish => info("Starfish", 12.0, "Two bright friends who never move.", 0.075, 0.03, false),
            Item::Rocks => info("Rocks", 18.0, "A tidy heap of smooth stones.", 0.10, 0.09, true),
            Item::Driftwood => info("Driftwood", 30.0, "An old arch to swim beneath.", 0.13, 0.13, false),
            Item::Chest => info("Treasure chest", 50.0, "It sends up bubbles under water.", 0.10, 0.10, true),
            Item::Castle => info("Castle", 90.0, "Beetles and fireflies sleep in it.", 0.15, 0.24, true),
            Item::Amphora => info("Amphorae", 22.0, "Two wine jars, long since emptied.", 0.085, 0.07, false),
            Item::Anchor => info("Anchor", 28.0, "Lost from a ship of the line.", 0.09, 0.14, false),
            Item::Stones => info("Standing stones", 45.0, "Nobody knows who raised them.", 0.14, 0.12, true),
            Item::DivingBell => info("Diving bell", 55.0, "Dr Halley's own design.", 0.085, 0.15, true),
            Item::Moai => info("Easter Island head", 60.0, "It watches, and does not blink.", 0.075, 0.20, true),
            Item::Pyramid => info("Pyramid", 70.0, "Built one small block at a time.", 0.125, 0.13, true),
            Item::Temple => info("Roman temple", 85.0, "The krill feel quite at home.", 0.135, 0.16, true),
            Item::Lighthouse => info("Lighthouse", 100.0, "Its lamp burns all night.", 0.09, 0.24, true),
            Item::Shipwreck => info("Shipwreck", 120.0, "She went down with all sails.", 0.16, 0.16, true),
            Item::Armillary => info("Armillary sphere", 130.0, "Brass rings that map the sky.", 0.075, 0.18, true),
        }
    }
}

/// Upgrades, in the order that `Sim::gear` keeps them.
pub const GEAR: [(&str, f64, &str); 4] = [
    ("Power pump", 40.0, "Moves 60% more oxygen into the pond."),
    ("Thermostat", 60.0, "Keeps the night as warm as the day."),
    ("Soft lamp", 50.0, "Strong light no longer scorches plants."),
    ("Compost", 45.0, "Litter feeds the plants 50% faster."),
];

/// Animals for sale: kind, how many come, price and what they are like.
pub const STOCK: [(Kind, usize, &str, f64, &str); 6] = [
    (Kind::Krill, 5, "5 krill", 10.0, "Wild krill to restock the pond."),
    (Kind::Beetle, 3, "3 beetles", 8.0, "They tidy up fallen litter."),
    (Kind::Firefly, 3, "3 fireflies", 8.0, "They need ferns, and glow at night."),
    (Kind::Ant, 6, "6 ants", 8.0, "They compost litter in their nest."),
    (Kind::Spider, 1, "1 spider", 14.0, "It hunts beetles and ants."),
    (Kind::Perch, 1, "1 perch", 18.0, "A small fish that hunts krill."),
];

/// One decoration standing in the globe.
#[derive(Clone, Copy)]
pub struct Trinket {
    pub item: Item,
    pub at: Vec2,
    pub turn: f32,
}
pub const MAX_TRINKETS: usize = 24;
