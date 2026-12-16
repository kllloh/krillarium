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
    pub const ALL: [Item; 6] = [Item::Shells, Item::Starfish, Item::Rocks, Item::Driftwood, Item::Chest, Item::Castle];

    pub fn info(self) -> Info {
        let info = |name, price, blurb, foot, tall, solid| Info { name, price, blurb, foot, tall, solid };
        match self {
            Item::Shells => info("Shells", 8.0, "A scallop, a spire and one lost pearl.", 0.075, 0.05, false),
            Item::Starfish => info("Starfish", 12.0, "Two bright friends who never move.", 0.075, 0.03, false),
            Item::Rocks => info("Rocks", 18.0, "A tidy heap of smooth stones.", 0.10, 0.09, true),
            Item::Driftwood => info("Driftwood", 30.0, "An old arch to swim beneath.", 0.13, 0.13, false),
            Item::Chest => info("Treasure chest", 50.0, "It sends up bubbles under water.", 0.10, 0.10, true),
            Item::Castle => info("Castle", 90.0, "Its windows glow after dark.", 0.15, 0.24, true),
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
pub const STOCK: [(Kind, usize, &str, f64, &str); 4] = [
    (Kind::Krill, 5, "5 krill", 10.0, "Wild krill to restock the pond."),
    (Kind::Beetle, 3, "3 beetles", 8.0, "They tidy up fallen litter."),
    (Kind::Firefly, 3, "3 fireflies", 8.0, "They need ferns, and glow at night."),
    (Kind::Worm, 3, "3 worms", 8.0, "They loosen and feed the soil."),
];

/// One decoration standing in the globe.
#[derive(Clone, Copy)]
pub struct Trinket {
    pub item: Item,
    pub at: Vec2,
    pub turn: f32,
}
pub const MAX_TRINKETS: usize = 24;
