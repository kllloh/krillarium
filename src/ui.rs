//! Panel, readings and messages. Immediate mode: each call draws a widget and
//! reports what the pointer did to it.

use crate::audio::{Cue, Mix};
use crate::canvas::*;
use crate::gfx::{Eye, Frame, Look, Portrait, Spark};
use crate::guide::Found;
use crate::land::{Brush, Shape};
use crate::pov::{self, Ride};
use crate::scene::{Flourish, Scene, RS, VIEW_H, VIEW_W, Removal};
use crate::genes::{Genes, Kind};
use crate::shop::{Item, Trinket, GEAR, MAX_TRINKETS, STOCK};
use crate::temper::{Nature, Treat};
use crate::sim::{Mood, Sample, Sim};
use crate::stats::{self, Subject};

#[path = "pocket.rs"]
pub mod pocket;
#[path = "book.rs"]
mod book;
use pocket::Page;

pub const PANEL_W: f32 = 172.0;
/// Real seconds per day at normal speed.
pub const DAY_SECONDS: f64 = 30.0;
const SPEEDS: [(&str, f32); 4] = [("||", 0.0), ("1x", 1.0), ("2x", 2.0), ("8x", 8.0)];

#[derive(Default, Clone, Copy)]
pub struct Pointer {
    pub x: f32,
    pub y: f32,
    pub down: bool,
    pub pressed: bool,
    /// Wheel movement: above zero zooms in.
    pub wheel: f32,
}

/// A press on the globe that may turn out to be a tap or a drag.
struct Grab {
    from: (f32, f32),
    cam: (f32, f32),
    moved: bool,
    /// Where the pointer was last, for turning the globe.
    last: f32,
}

/// The animal or plant whose card is open.
struct Watch {
    who: Subject,
    /// The card sits on the side away from what it describes.
    right: bool,
    tall: f32,
    /// It had reached old age when last seen.
    aged: bool,
}
/// Something bought, or picked up, and waiting for a spot.
#[derive(Clone, Copy)]
struct Placing {
    item: Item,
    /// The trinket being moved, if it is not new.
    moving: Option<usize>,
}
/// The tools for changing the landscape.
#[derive(Clone, Copy, PartialEq)]
pub enum Tool {
    Ground(Brush),
    Remove,
}
/// A brush held down on the ground.
struct Stroke {
    /// Height of the plane it works on.
    plane: f32,
    last: f32,
    settled: f32,
}
const BRUSHES: [(&str, f32); 3] = [("Small", 0.14), ("Medium", 0.22), ("Large", 0.33)];
const BUILD_W: f32 = 302.0;
/// What a new player starts with.
const PURSE: f64 = 25.0;
const SHOP_W: f32 = 316.0;
const SHOP_H: f32 = 290.0;

const TREAT_HINTS: [&str; 4] = [
    "Give a berry, for 2 pearls. It lifts the spirits.",
    "Give honey, for 4 pearls. It is pure joy.",
    "Give camomile, for 3 pearls. It soothes, and brings on a nap.",
    "Give ginger, for 3 pearls. It makes them race about.",
];
const CARD_W: f32 = 126.0;
const CARD_Y: f32 = 84.0;

/// Said when there is nothing to say.
const QUIET: &str = "All is in balance.";
const MAX_ZOOM: i32 = 6;
const CENTRE: (f32, f32) = (VIEW_W / 2.0, VIEW_H / 2.0);

/// The pages of the shop.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tab {
    Decor,
    Supplies,
    Animals,
}

pub struct App {
    pub sim: Sim,
    pub scene: Scene,
    pub speed: f32,
    pub resume: f32,
    seed: u64,
    ptr: Pointer,
    dragging: Option<usize>,
    note: Option<(String, f32)>,
    hint: Option<&'static str>,
    confirm: f32,
    clock: f32,
    /// Set when something worth saving at once has happened.
    pub changed: bool,
    /// Sounds to play this frame.
    pub cues: Vec<Cue>,
    pub sound: bool,
    /// Nothing is shown but the globe.
    pub bare: bool,
    /// Seeing through an animal's eyes.
    pub ride: Option<Ride>,
    hop: usize,
    /// How much room the panel takes from the globe, easing from 1 to 0.
    side: f32,
    /// Where the pointer was last seen, and when it last moved.
    seen: (f32, f32),
    woke: f32,
    /// How far the picture is stretched to fill the window, before any zoom.
    fit: f32,
    zoom: f32,
    zoom_to: i32,
    /// Picture point at the middle of the view.
    cam: (f32, f32),
    /// While zooming: this offset from the middle stays on this picture point.
    anchor: Option<((f32, f32), (f32, f32))>,
    grab: Option<Grab>,
    wheel_rest: f32,
    watch: Option<Watch>,
    /// How far the globe has moved over to make room for the card.
    aside: f32,
    /// How much further the globe has to turn, in radians, and how fast the
    /// pointer is turning it.
    turning: f32,
    flick: f32,
    pub pearls: f64,
    pub shop: bool,
    pub tab: Tab,
    /// The field guide: what is in it, whether it is open, at which page, and
    /// on phones whether that page or the list is showing.
    pub found: Found,
    pub book: bool,
    pub folio: usize,
    pub spread: bool,
    /// A page filled in since the guide was last opened.
    fresh: Option<usize>,
    /// The picture to draw over the open page.
    pub portrait: Option<Portrait>,
    /// A treat in hand, to give or to drop.
    pub treat: Option<Treat>,
    /// Each kind's average traits when last reported on.
    told: Option<[Genes; 9]>,
    placing: Option<Placing>,
    /// The tool in hand, while building.
    pub tool: Option<Tool>,
    brush: usize,
    stroke: Option<Stroke>,
    /// The landscape before each of the last few changes.
    undo: Vec<Shape>,
    /// Use the layout for small and touch screens; see `pocket`.
    pub compact: bool,
    /// What is drawn over the globe there, and takes presses meant for it.
    covers: Vec<[f32; 4]>,
    /// The open sheet, and the page of the shop.
    pub page: Option<Page>,
    leaf: usize,
    /// Room an open sheet takes from the globe, and that easing into place.
    taken: f32,
    lift: f32,
    /// Left edge and width of the sliders.
    dock: (f32, f32),
    /// Whether the picture fills the whole screen, where that can be asked.
    pub full: Option<bool>,
    /// The button for that was pressed.
    pub want_full: bool,
    /// The middle of the globe's part of the window.
    mid: (f32, f32),
}

impl App {
    pub fn new(seed: u64) -> Self {
        App {
            sim: Sim::new(seed),
            scene: Scene::new(seed),
            speed: 1.0,
            resume: 1.0,
            seed,
            ptr: Pointer::default(),
            dragging: None,
            note: Some(("The seal is set. Click any animal or plant to see how it is.".into(), 9.0)),
            hint: None,
            confirm: 0.0,
            clock: 0.0,
            changed: false,
            cues: vec![],
            sound: true,
            bare: false,
            ride: None,
            hop: 0,
            side: 1.0,
            seen: (0.0, 0.0),
            woke: 0.0,
            fit: 1.0,
            zoom: 1.0,
            zoom_to: 1,
            cam: CENTRE,
            anchor: None,
            grab: None,
            wheel_rest: 0.0,
            watch: None,
            aside: 0.0,
            turning: 0.0,
            flick: 0.0,
            pearls: PURSE,
            shop: false,
            tab: Tab::Decor,
            found: Found::default(),
            book: false,
            folio: 0,
            spread: false,
            fresh: None,
            portrait: None,
            treat: None,
            told: None,
            placing: None,
            tool: None,
            brush: 1,
            stroke: None,
            undo: vec![],
            compact: false,
            covers: vec![],
            page: None,
            leaf: 0,
            taken: 0.0,
            lift: 0.0,
            dock: (0.0, 0.0),
            full: None,
            want_full: false,
            mid: (0.0, 0.0),
        }
    }

    /// The whole tank as text: the landscape's seed, then the ecosystem.
    pub fn to_text(&mut self) -> String {
        let gear: String = self.sim.gear.iter().map(|g| if *g { '1' } else { '0' }).collect();
        let mut s = format!("seed {}\nsound {}\nshop {:.3} {gear}\nside {:.3}\n", self.seed, self.sound as u8, self.pearls, (self.scene.eye.yaw + self.turning).rem_euclid(std::f32::consts::TAU));
        s += &format!("guide {} {}\n", self.found.pages, self.found.rare);
        for t in &self.scene.land.trinkets {
            s += &format!("decor {} {} {} {}\n", t.item as u8, t.at.x, t.at.y, t.turn);
        }
        s += &self.scene.land.shape.to_text();
        s += &self.scene.burrows.to_text();
        if let Some(n) = &self.scene.land.nest {
            s += &format!("nest {} {:.2}\n", n.angle, self.scene.dug);
        }
        s + &self.sim.to_text()
    }
    pub fn from_text(text: &str) -> Option<Self> {
        let (first, rest) = text.split_once('\n')?;
        let seed = first.strip_prefix("seed ")?.parse().ok()?;
        // Saves from before there was sound go straight on to the ecosystem.
        let (sound, rest) = match rest.strip_prefix("sound ") {
            Some(r) => r.split_once('\n').map(|(on, r)| (on != "0", r))?,
            None => (true, rest),
        };
        let mut app = App { sound, ..App::new(seed) };
        // Saves from before there were pearls start with the usual purse.
        let mut rest = rest;
        let mut nest = None;
        let mut gear = [false; 4];
        while let Some((line, more)) = rest.split_once('\n') {
            let words: Vec<&str> = line.split(' ').collect();
            match words[..] {
                ["shop", pearls, owned] if owned.len() == 4 => {
                    app.pearls = pearls.parse().ok().filter(|p| (0.0..1e6).contains(p))?;
                    gear.iter_mut().zip(owned.chars()).for_each(|(g, c)| *g = c == '1');
                }
                ["guide", pages, rare] => app.found = Found::read(pages, rare)?,
                ["side", yaw] => app.turn_to(yaw.parse().ok().filter(|y: &f32| y.abs() < 10.0)?),
                ["decor", item, x, y, turn] => {
                    let item = *Item::ALL.get(item.parse::<usize>().ok()?)?;
                    let n: Vec<f32> = [x, y, turn].iter().map(|v| v.parse().ok().filter(|v: &f32| v.abs() < 10.0)).collect::<Option<_>>()?;
                    let at = macroquad::math::vec2(n[0], n[1]);
                    if at.length() > 1.0 || app.scene.land.trinkets.len() >= MAX_TRINKETS {
                        return None;
                    }
                    app.scene.land.trinkets.push(Trinket { item, at, turn: n[2] });
                }
                ["ground", hex] => app.scene.land.shape.read_ground(hex)?,
                [name @ ("burrows" | "furrows"), ref runs @ ..] => app.scene.burrows.read(name, runs)?,
                ["nest", angle, dug] => {
                    let n: Vec<f32> = [angle, dug].iter().map(|v| v.parse().ok().filter(|v: &f32| (0.0..30.0).contains(v))).collect::<Option<_>>()?;
                    (nest, app.scene.dug) = (Some(n[0]), n[1].max(1.0));
                }
                ["gone", bits] => app.scene.land.shape.gone = bits.parse().ok()?,
                ["dug", x, y] => {
                    let at = macroquad::math::vec2(x.parse().ok()?, y.parse().ok()?);
                    if !(at.length() <= 1.0) {
                        return None;
                    }
                    app.scene.land.shape.dig(at);
                }
                _ => break,
            }
            rest = more;
        }
        app.scene.land.settle_nest(nest);
        app.scene.land.resettle();
        app.sim = Sim::from_text(rest)?;
        app.sim.gear = gear;
        app.say("Welcome back. The tank waited for you.");
        Some(app)
    }

    pub fn set_speed(&mut self, s: f32) {
        self.speed = s;
        if s > 0.0 {
            self.resume = s;
        }
    }
    pub fn toggle_pause(&mut self) {
        self.set_speed(if self.speed > 0.0 { 0.0 } else { self.resume });
    }

    /// Phones without full screen can still open the page without a browser.
    pub fn no_full_screen(&mut self) {
        self.note = Some(("Your browser has no full screen. Tap Share, then Add to Home Screen, and open it from there.".into(), 9.0));
    }
    fn say(&mut self, s: impl Into<String>) {
        self.note = Some((s.into(), 5.0));
    }

    pub fn update(&mut self, dt: f32) {
        self.clock += dt;
        self.confirm -= dt;
        self.wheel_rest -= dt;
        self.ease_zoom(dt);
        let step = self.turning * (1.0 - (-dt * 5.0).exp());
        self.turning -= step;
        self.turn_to(self.scene.eye.yaw + step);
        self.flick *= (-dt * 12.0).exp();
        self.lift += (self.taken - self.lift) * (dt * 9.0).min(1.0);
        self.aside += (self.watch.is_some() as u8 as f32 - self.aside) * (dt * 7.0).min(1.0);
        if let Some(n) = &mut self.note {
            n.1 -= dt;
            if n.1 <= 0.0 {
                self.note = None;
            }
        }
        self.follow(dt);
        if self.speed > 0.0 {
            let before = self.sim.day;
            self.sim.advance(dt as f64 * self.speed as f64 / DAY_SECONDS);
            self.pearls = (self.pearls + self.sim.earnings() * (self.sim.day - before)).min(99_999.0);
            self.report();
            // Creatures hurry a little in time-lapse, but stay watchable.
            self.scene.animate(&mut self.sim, dt * self.speed.sqrt().min(1.8), self.speed);
        }
    }

    /// Say so when a kind has clearly changed since it was last mentioned.
    fn report(&mut self) {
        let many = |s: &Sim, k: Kind| match k {
            Kind::Krill => s.krill.len(),
            Kind::Beetle | Kind::Firefly | Kind::Ant | Kind::Spider | Kind::Perch => s.bugs.iter().filter(|b| b.kind.kind() == k).count(),
            _ => 99,
        };
        let sim = &self.sim;
        let Some(told) = &mut self.told else {
            let mut now = [Genes::default(); 9];
            for k in Kind::ALL {
                now[k as usize] = sim.strain(k).unwrap_or_default();
            }
            self.told = Some(now);
            return;
        };
        if self.note.is_some() {
            return;
        }
        for k in Kind::ALL {
            let Some(now) = sim.strain(k).filter(|_| many(sim, k) >= 6) else { continue };
            let was = &mut told[k as usize];
            if let Some(news) = k.news(*was, now) {
                *was = now;
                self.note = Some((news, 8.0));
                self.cues.push(Cue::Chime);
                return;
            }
            // A trait that fades can be news again when it returns.
            was.tough = was.tough.min(now.tough);
            was.lean = was.lean.min(now.lean);
        }
    }
    /// Buy a few animals. False if they cannot come in.
    fn restock(&mut self, i: usize) -> bool {
        let (kind, n, name, price, _) = STOCK[i];
        if !self.sim.stock(kind, n) {
            self.say(format!("There is no room for more {}.", kind.name().to_lowercase()));
            return false;
        }
        self.pearls -= price;
        self.scene.arrive(&mut self.sim);
        if kind == Kind::Ant {
            self.show_nest();
        }
        // Newcomers shift the average; that is not evolution.
        self.told = None;
        self.changed = true;
        self.cues.extend([Cue::Splash, Cue::Chime]);
        self.say(format!("{name} let in. As much dead matter went out, so the seal holds."));
        true
    }

    /// Points on screen for each point of the picture.
    fn scale(&self) -> f32 {
        self.zoom * self.fit
    }
    fn ease_zoom(&mut self, dt: f32) {
        let side = if self.bare { 0.0 } else { 1.0 };
        self.side += (side - self.side) * (dt * 9.0).min(1.0);
        if (self.side - side).abs() < 0.002 {
            self.side = side;
        }
        let goal = self.zoom_to as f32;
        self.zoom += (goal - self.zoom) * (dt * 12.0).min(1.0);
        if (self.zoom - goal).abs() < 0.002 {
            self.zoom = goal;
        }
        if let Some((off, pic)) = self.anchor {
            self.cam = (pic.0 - off.0 / self.scale(), pic.1 - off.1 / self.scale());
            if self.zoom == goal {
                self.anchor = None;
            }
        }
    }

    /// Zoom one step in or out, keeping the point at `off` (measured from the
    /// middle of the view) where it is.
    pub fn zoom_by(&mut self, step: i32, off: (f32, f32)) {
        if let Some(r) = &mut self.ride {
            r.widen(0.85f32.powi(step.clamp(-1, 1)));
            return;
        }
        let to = (self.zoom_to + step).clamp(1, MAX_ZOOM);
        if to != self.zoom_to {
            self.zoom_to = to;
            self.anchor = Some((off, (self.cam.0 + off.0 / self.scale(), self.cam.1 + off.1 / self.scale())));
        }
    }
    pub fn zoom_out_fully(&mut self) {
        self.zoom_by(-MAX_ZOOM, (0.0, 0.0));
    }
    /// Move the view, in screen pixels.
    pub fn pan(&mut self, dx: f32, dy: f32) {
        self.cam = (self.cam.0 + dx / self.scale(), self.cam.1 + dy / self.scale());
    }
    fn turn_to(&mut self, yaw: f32) {
        self.scene.eye = Eye::at(yaw.rem_euclid(std::f32::consts::TAU));
    }
    /// Bring the ants' nest round to the front.
    fn show_nest(&mut self) {
        use std::f32::consts::{FRAC_PI_4, PI, TAU};
        if let Some(n) = self.scene.land.nest.as_ref().filter(|_| self.ride.is_none()) {
            let by = FRAC_PI_4 - n.angle - self.scene.eye.yaw;
            self.turning = (by + PI).rem_euclid(TAU) - PI;
        }
    }
    /// Turn the globe smoothly. Above 0 brings its right side to the front.
    pub fn turn(&mut self, by: f32) {
        if let Some(r) = &mut self.ride {
            r.look(by * 0.5, 0.0);
            return;
        }
        self.turning = (self.turning + by).clamp(-6.0, 6.0);
    }
    /// Arrow keys turn the whole globe, or look about when it is zoomed in.
    pub fn arrows(&mut self, dx: f32, dy: f32) {
        if let Some(r) = &mut self.ride {
            r.look(dx * 0.007, -dy * 0.005);
            return;
        }
        if self.zoom_to == 1 {
            self.turn(dx * 0.010);
        } else {
            self.pan(dx, dy);
        }
    }
    /// Two fingers are down, so this is not a tap or a drag.
    pub fn forget_press(&mut self) {
        self.grab = None;
        self.end_stroke();
    }
    /// Escape: put away whatever is open.
    pub fn close_card(&mut self) {
        self.watch = None;
        self.shop = false;
        self.book = false;
        self.placing = None;
        self.treat = None;
        self.end_stroke();
        self.tool = None;
    }
    fn keep_for_undo(&mut self) {
        self.undo.push(self.scene.land.shape.clone());
        if self.undo.len() > 30 {
            self.undo.remove(0);
        }
    }
    fn end_stroke(&mut self) {
        if self.stroke.take().is_some() {
            self.scene.land.resettle();
            self.changed = true;
            self.cues.push(Cue::Plip);
        }
    }
    /// Give one animal a treat, if there are pearls for it.
    fn give(&mut self, id: f64, t: Treat) {
        if self.too_dear(t.price()) {
            return;
        }
        let Some(liked) = self.scene.treat(id, t, &mut self.sim) else { return };
        self.pearls -= t.price();
        self.changed = true;
        self.cues.push(if liked { Cue::Chime } else { Cue::Plip });
        let (who, what) = (stats::name(id), t.name().to_lowercase());
        self.say(match () {
            _ if !liked => format!("{who} does not care for {what} at all."),
            _ if Nature::of(id).loves() == t => format!("{who} adores {what}!"),
            _ => format!("{who} enjoyed the {what}."),
        });
    }
    /// Drop a treat for whoever finds it first.
    pub fn drop_treat(&mut self, x: f32, y: f32, t: Treat) {
        if self.too_dear(t.price()) {
            return;
        }
        if self.scene.toss(x, y, t, &self.sim) {
            self.pearls -= t.price();
            self.changed = true;
            self.cues.push(Cue::Plip);
        }
    }
    fn too_dear(&mut self, price: f64) -> bool {
        if self.pearls < price {
            self.treat = None;
            self.say(format!("That needs {:.0} more pearls. A thriving tank earns them fastest.", (price - self.pearls).ceil()));
        }
        self.pearls < price
    }
    /// Wake the resting eggs of one kind.
    fn hatch(&mut self, kind: Kind) {
        let born = self.sim.hatch(kind);
        let name = kind.name().to_lowercase();
        if born > 0 {
            self.cues.push(Cue::Chime);
            if kind == Kind::Krill {
                self.scene.flourish(Flourish::Hatch, &self.sim);
            }
            self.scene.arrive(&mut self.sim);
            if kind == Kind::Ant {
                self.show_nest();
            }
        }
        self.say(match born {
            0 => format!("No {name} can hatch just now. More eggs are laid as they breed."),
            1 => format!("One of the {name} has hatched."),
            n => format!("{n} {name} hatched."),
        });
    }
    /// Work the ground under a picture point with the brush that is down.
    fn brush_at(&mut self, x: f32, y: f32) {
        let (Some(Tool::Ground(brush)), Some(s)) = (self.tool, &mut self.stroke) else { return };
        let dt = (self.clock - s.last).clamp(0.0, 0.05);
        s.last = self.clock;
        let q = self.scene.on_plane(x, y, s.plane);
        let done = self.scene.land.sculpt(brush, q, BRUSHES[self.brush].1, dt);
        // Rebuilding the models is the slow part, so not on every frame.
        if self.clock - s.settled > 0.10 {
            s.settled = self.clock;
            self.scene.land.resettle();
        }
        if let Err(why) = done {
            self.say(why);
        }
    }
    /// Take away whatever is at a picture point.
    fn remove_at(&mut self, x: f32, y: f32) {
        let Some((what, p, r)) = self.scene.removable(x, y, self.scale(), &self.sim) else {
            self.say("Nothing to remove there. Try a decoration, a stone or a plant.");
            return;
        };
        match what {
            Removal::Decor(i) => self.give_back(i),
            Removal::Stone(id) => {
                self.keep_for_undo();
                self.scene.land.shape.gone |= 1 << id;
                self.say("The stone is gone. Undo brings it back.");
            }
            Removal::Plant(q) => {
                self.keep_for_undo();
                self.scene.land.shape.dig(q);
                self.say("Dug up. If there is room, it takes root elsewhere.");
            }
        }
        self.scene.land.resettle();
        self.scene.dust(macroquad::math::vec2(p.x, p.z), r.min(0.15));
        self.changed = true;
        self.cues.push(Cue::Splash);
    }
    /// Take a decoration away for a full refund.
    fn give_back(&mut self, i: usize) {
        let t = self.scene.land.trinkets.remove(i);
        let info = t.item.info();
        self.pearls += info.price;
        self.scene.land.rearranged();
        self.scene.dust(t.at, info.foot);
        self.watch = None;
        self.changed = true;
        self.say(format!("Removed. You get {:.0} pearls back.", info.price));
    }
    /// Shape some ground, for pictures and tests.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn landscape(&mut self) {
        let pool = self.scene.land.pool;
        for (brush, q, size, n) in [(Brush::Raise, pool, 0.26, 32), (Brush::Lower, macroquad::math::vec2(-0.35, -0.30), 0.30, 30), (Brush::Raise, macroquad::math::vec2(-0.1, -0.62), 0.28, 14)] {
            for _ in 0..n {
                let _ = self.scene.land.sculpt(brush, q, size, 0.05);
            }
        }
        self.scene.land.shape.gone = 1;
        self.scene.land.resettle();
    }
    /// Try to set down what is being placed at a picture point.
    fn set_down(&mut self, x: f32, y: f32) {
        let Some(p) = self.placing else { return };
        let info = p.item.info();
        match self.scene.ground(x, y).and_then(|q| self.scene.land.nearest(p.item, q, p.moving)) {
            Some(q) => {
                if p.moving.is_none() {
                    self.pearls -= info.price;
                }
                self.scene.place(p.item, q, p.moving);
                self.placing = None;
                self.changed = true;
                self.cues.extend([Cue::Splash, Cue::Chime]);
                self.say(if p.moving.is_some() { "That looks good there." } else { "A fine addition. Click it to move or remove it." });
            }
            None => self.say("There is not enough room there."),
        }
    }
    /// Put some of everything in the globe, for pictures and tests: the sea's
    /// things, or else the ruins, on land and in the water by turns.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn furnish(&mut self, ruins: bool) {
        use Item::*;
        let sea = [Castle, Chest, Driftwood, Rocks, Shells, Starfish];
        let old = [Castle, Shipwreck, Moai, Temple, Lighthouse, DivingBell, Stones, Anchor, Pyramid, Amphora, Armillary];
        for (n, item) in if ruins { old.to_vec() } else { sea.to_vec() }.into_iter().enumerate() {
            let spots = (0..60 * 60).map(|i| (300.0 - (i % 60) as f32 * 5.0, 285.0 - (i / 60) as f32 * 5.0));
            for (x, y) in spots {
                let dry = ruins && n % 2 == 0;
                let open = |q| self.scene.land.fits(item, q, None) && if dry { self.scene.land.field(q) < 0.36 } else { self.scene.land.field(q) > 0.60 };
                if self.scene.ground(x, y).is_some_and(open) {
                    self.placing = Some(Placing { item, moving: None });
                    self.pearls += item.info().price;
                    self.set_down(x, y);
                    break;
                }
            }
        }
    }
    /// Open the card for whatever is at a picture point.
    fn inspect(&mut self, x: f32, y: f32) -> bool {
        self.watch = self.scene.pick(x, y, self.scale(), &self.sim).map(|who| Watch { who, right: false, tall: 130.0, aged: false });
        let scale = self.scale();
        let Some(w) = &mut self.watch else { return false };
        if let Some((p, _)) = self.scene.around(w.who, &self.sim) {
            // Seen whole, the globe moves aside instead.
            w.right = self.zoom_to > 1 && (self.scene.picture(p).x - self.cam.0) * scale < -60.0;
            self.scene.greet(p);
        }
        let who = w.who;
        self.sighted(who);
        true
    }
    /// Search the picture for a kind of thing and open its card.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn inspect_any(&mut self, title: &str) -> bool {
        let spots = (0..110 * 120).map(|i| ((i % 110) as f32 * 3.0, (i / 110) as f32 * 3.0));
        for (x, y) in spots {
            let found = self.scene.pick(x, y, self.scale(), &self.sim).and_then(|s| stats::card(&self.sim, &self.scene, s));
            if found.is_some_and(|c| c.kind.eq_ignore_ascii_case(title)) {
                return self.inspect(x, y);
            }
        }
        false
    }
    pub fn toggle_sound(&mut self) {
        self.sound = !self.sound;
        self.changed = true;
    }

    /// See through this animal's eyes.
    pub fn ride(&mut self, id: f64) {
        self.close_card();
        self.grab = None;
        self.ride = Ride::new(id, &self.scene, &self.sim);
        self.scene.rider = self.ride.as_ref().map(|r| r.id);
        self.woke = self.clock;
        self.sighted(if pov::rank(&self.sim, id) == Some(0) { Subject::Krill(id) } else { Subject::Bug(id) });
    }
    /// Move on to another kind of animal, starting with the krill.
    pub fn ride_next(&mut self, step: i32) {
        self.hop += 7;
        match pov::next(&self.sim, self.ride.as_ref().map(|r| r.id), step, self.hop) {
            Some(id) => self.ride(id),
            None => self.say("There is no animal to look through."),
        }
    }
    pub fn leave_ride(&mut self) {
        self.ride = None;
        self.scene.rider = None;
        self.grab = None;
    }
    pub fn toggle_ride(&mut self) {
        if self.ride.is_some() {
            self.leave_ride();
        } else if let Some(Subject::Krill(id) | Subject::Bug(id)) = self.watch.as_ref().map(|w| w.who) {
            self.ride(id);
        } else {
            self.ride_next(1);
        }
    }
    fn follow(&mut self, dt: f32) {
        let Some(r) = &mut self.ride else { return };
        let who = if pov::rank(&self.sim, r.id) == Some(0) { Subject::Krill(r.id) } else { Subject::Bug(r.id) };
        if r.follow(&self.scene, &self.sim, dt) {
            r.aged = stats::aged(&self.sim, who);
            return;
        }
        let (id, aged) = (r.id, r.aged);
        let what = self.farewell(id, aged);
        self.leave_ride();
        self.say(what);
    }

    /// What became of an animal that has gone.
    fn farewell(&self, id: f64, aged: bool) -> String {
        let end = match self.scene.caught.iter().find(|c| c.0 == id) {
            Some((_, crate::sim::BugKind::Perch)) => "was eaten by a pygmy perch.",
            Some(_) => "was caught by a peacock spider.",
            None if aged => "died of old age, and will feed the next ones.",
            None => "did not survive.",
        };
        format!("{} {end}", stats::name(id))
    }

    /// Everything on screen while seeing through an animal's eyes.
    fn draw_ride(&mut self, cv: &mut Canvas, pixels_per_point: f32) -> Option<Frame> {
        self.ride.as_ref()?;
        let room = cv.w - if self.bare || self.compact { 0.0 } else { PANEL_W };
        let stage = if self.compact { cv.w } else { cv.w - self.panel_width() };
        let (w, x, y) = (238.0, room - 243.0, cv.h - 37.0);
        let on_bar = if self.compact { self.covered() } else { !self.bare && self.over(x, y, w, 29.0) };
        let on_show = self.bare && self.over(cv.w - 50.0, cv.h - 27.0, 50.0, 27.0);
        let ptr = self.ptr;
        if ptr.pressed && ptr.x < room && !on_bar && !on_show {
            self.grab = Some(Grab { from: (ptr.x, ptr.y), cam: self.cam, moved: false, last: ptr.x });
        }
        if !ptr.down {
            self.grab = None;
        }
        let ride = self.ride.as_mut()?;
        if let Some(g) = &mut self.grab {
            // The view is dragged along, as when turning the globe.
            let per = 2.0 * ride.eye(0.0).2 / cv.h;
            ride.look((g.last - ptr.x) * per, (ptr.y - g.from.1) * per);
            (g.last, g.from.1) = (ptr.x, ptr.y);
        }
        if ptr.wheel != 0.0 && ptr.x < room && self.wheel_rest <= 0.0 {
            ride.widen(if ptr.wheel > 0.0 { 0.88 } else { 1.0 / 0.88 });
            self.wheel_rest = 0.05;
        }
        let (eye, pov, half) = ride.eye(self.scene.eye.yaw);
        let (id, asleep) = (ride.id, ride.asleep);

        if self.bare {
            self.show_button(cv);
        } else {
            if !self.compact {
                self.panel(cv, room);
                self.header(cv);
            }
            let who = if pov::rank(&self.sim, id) == Some(0) { Subject::Krill(id) } else { Subject::Bug(id) };
            let words = stats::card(&self.sim, &self.scene, who).map(|c| (c.title, c.sub));
            let words = words.map(|(title, sub)| (title, if asleep { format!("{}, asleep", sub.split(',').next().unwrap_or_default()) } else { sub }));
            if self.compact {
                let (title, sub) = words.unwrap_or_default();
                self.pocket_ride(cv, &title, &sub);
            } else {
            cv.sheet(x, y, w, 29.0, 0.975);
            if let Some((title, sub)) = words {
                let size = (96.0 / (title.len() as f32 * 0.54)).min(10.6);
                cv.text(&title, x + 11.0, y + 4.8, size, TEXT, Align::Left);
                cv.text(&sub, x + 11.0, y + 16.6, 8.2, SOFT, Align::Left);
            }
            let (bx, by) = (x + w - 124.0, y + 7.0);
            if self.button(cv, bx, by, 17.0, "\u{2039}", false, Some("See through another kind of animal.")) {
                self.ride_next(-1);
            }
            if self.button(cv, bx + 20.0, by, 17.0, "\u{203a}", false, Some("See through another kind of animal. N does it too.")) {
                self.ride_next(1);
            }
            if self.button(cv, bx + 40.0, by, 34.0, "Hide", false, Some("Hide everything but the view. H does it too.")) {
                self.toggle_bare();
            }
            if self.button(cv, bx + 77.0, by, 38.0, "Leave", true, Some("Back to the whole globe. Escape works too.")) {
                self.leave_ride();
            }
            self.messages(cv);
            }
        }
        let mut f = self.scene.frame(&self.sim);
        (f.eye, f.pov) = (eye, Some(pov));
        // These are laid out for someone outside the glass.
        f.sparks[0].clear();
        f.sparks[3].clear();
        f.sparks[2].retain(|s| !s.is(Look::Beam));
        f.sun = self.sun();
        f.half = (half * cv.w / cv.h, half);
        f.centre = ((cv.w - stage) / cv.h * half, 0.0);
        f.pixel = 2.0 * half / (cv.h * pixels_per_point);
        Some(f)
    }

    /// Where the sun or moon stands behind the globe, and 1 for the sun.
    fn sun(&self) -> (f32, f32, f32) {
        let angle = (self.sim.day.fract() as f32 - 0.25) * std::f32::consts::TAU;
        let up = if angle.sin() >= 0.0 { 1.0 } else { -1.0 };
        (-angle.cos() * up * 1.32, angle.sin() * up * 1.20 - 0.42, up.max(0.0))
    }

    /// Clear everything away but the globe, or bring it all back.
    pub fn toggle_bare(&mut self) {
        self.close_card();
        self.dragging = None;
        self.bare = !self.bare;
        self.woke = self.clock;
    }
    /// The middle of the globe's part of the window.
    pub fn middle(&self) -> (f32, f32) {
        self.mid
    }
    /// How wide the panel is just now, in points.
    fn panel_width(&self) -> f32 {
        PANEL_W * self.side
    }
    /// The one button left when everything else is hidden. It grows faint until
    /// the pointer moves.
    fn show_button(&mut self, cv: &mut Canvas) {
        let a = (1.0 - (self.clock - self.woke - 2.5) / 0.6).clamp(0.35, 1.0);
        let tall = self.button_height();
        let (x, y) = (cv.w - 46.0, cv.h - 8.0 - tall);
        let hot = self.over(x, y, 38.0, tall);
        let fade = |c: Colour, k: f32| [c[0], c[1], c[2], a * k];
        cv.card(x, y, 38.0, tall, 5.0, fade(CARD, if hot { 0.97 } else { 0.72 }), INK, 0.0, 0.0);
        cv.text("Show", x + 19.0, y + tall / 2.0 - 2.9, 8.6, fade(TEXT, 1.0), Align::Mid);
        if hot && self.ptr.pressed {
            self.toggle_bare();
        }
    }

    /// How loud each ambient layer should be right now.
    pub fn mix(&self) -> Mix {
        if !self.sound {
            return Mix::default();
        }
        let s = &self.sim;
        let [spring, summer, autumn, winter] = s.seasons().map(|v| v as f32);
        let night = self.scene.darkness();
        let insects = (s.bugs.iter().filter(|b| matches!(b.kind.kind(), Kind::Beetle | Kind::Firefly)).count() as f32 / 12.0).min(1.0);
        let pond = (s.pond as f32 / 80.0).min(1.2);
        let hush = if s.krill.is_empty() { 0.5 } else { 1.0 };
        let chord = |w: f32| w * 0.62 * hush;
        [
            chord(spring),
            chord(summer),
            chord(autumn),
            chord(winter),
            0.30 * pond,
            0.32 * s.ctl.pump as f32,
            0.26 * s.ctl.mist as f32,
            0.26 * night * insects,
            0.36 * (1.0 - night) * (spring + 0.4 * summer),
            0.32 * winter + 0.12 * autumn,
        ]
    }

    fn over(&self, x: f32, y: f32, w: f32, h: f32) -> bool {
        let p = self.ptr;
        p.x >= x && p.y >= y && p.x < x + w && p.y < y + h
    }

    /// Handle the pointer, lay out the panel, and say what the picture shows.
    pub fn draw(&mut self, cv: &mut Canvas, ptr: Pointer, pixels_per_point: f32) -> Frame {
        self.ptr = ptr;
        self.portrait = None;
        self.hint = None;
        if !ptr.down {
            self.changed |= self.dragging.is_some();
            self.dragging = None;
        }
        if self.seen != (ptr.x, ptr.y) || ptr.down {
            (self.seen, self.woke) = ((ptr.x, ptr.y), self.clock);
        }
        if let Some(f) = self.draw_ride(cv, pixels_per_point) {
            return f;
        }
        let room = cv.w - if self.bare || self.compact { 0.0 } else { PANEL_W };
        // The globe glides to the middle of the space it has.
        let [left, top, stage, high] = self.stage(cv);
        // Small screens spare nothing at the sides.
        let wide = if self.compact { RS * 2.06 } else { VIEW_W };
        self.fit = (high / VIEW_H).min(stage / wide);
        let space = stage / 2.0 - RS * self.fit;
        let want = if self.compact { 0.0 } else { (CARD_W + 10.0 - space).clamp(0.0, (space - 6.0).max(0.0)) };
        let toward = if self.watch.as_ref().is_some_and(|w| w.right) { -1.0 } else { 1.0 };
        let mid = (left + stage / 2.0 + want * self.aside * toward, top + high / 2.0);
        self.mid = mid;
        let off = (ptr.x - mid.0, ptr.y - mid.1);
        let on_card = !self.compact && self.watch.as_ref().is_some_and(|w| self.over(card_x(w.right, room), CARD_Y, CARD_W, w.tall));
        let (sx, sy) = ((room - SHOP_W) / 2.0, ((cv.h - SHOP_H) / 2.0 - 25.0).max(8.0));
        let on_purse = !self.bare && !self.compact && self.over(room - 112.0, 6.0, 112.0, 46.0);
        let on_tools = !self.compact && self.tool.is_some() && self.over(room - BUILD_W - 10.0, cv.h - 59.0, BUILD_W + 10.0, 24.0);
        let on_stage = if self.bare { self.over(cv.w - 50.0, cv.h - 32.0, 50.0, 32.0) } else if self.compact { self.covered() } else { self.over(room - 294.0, cv.h - 32.0, 294.0, 32.0) };
        // A click outside the shop closes it, unless it was meant for a button.
        if (self.shop || self.book) && ptr.pressed && ptr.x < room && !on_purse && !on_stage && (self.compact || !self.over(sx, sy, SHOP_W, SHOP_H)) {
            (self.shop, self.book) = (false, false);
            self.ptr.pressed = false;
        }
        let ptr = self.ptr;
        let on_globe = ptr.x < room && !on_card && !self.shop && !self.book && !on_purse && !on_tools && !on_stage;
        if ptr.wheel != 0.0 && ptr.x < room && !self.shop && !self.book && self.wheel_rest <= 0.0 {
            self.zoom_by(if ptr.wheel > 0.0 { 1 } else { -1 }, off);
            self.wheel_rest = 0.12;
        }
        let aim = (self.cam.0 + off.0 / self.scale(), self.cam.1 + off.1 / self.scale());
        if self.stroke.is_some() {
            if ptr.down {
                self.brush_at(aim.0, aim.1);
            } else {
                self.end_stroke();
            }
        }
        let digging = matches!(self.tool, Some(Tool::Ground(_))) && self.placing.is_none();
        // A brush needs ground under it. Anywhere else, a drag turns the globe.
        let start = if ptr.pressed && on_globe && digging { self.scene.ground(aim.0, aim.1) } else { None };
        if let Some(q) = start {
            self.keep_for_undo();
            self.stroke = Some(Stroke { plane: self.scene.land.base(q), last: self.clock - 0.03, settled: self.clock - 1.0 });
            (self.turning, self.flick) = (0.0, 0.0);
            self.brush_at(aim.0, aim.1);
        } else if ptr.pressed && on_globe {
            self.grab = Some(Grab { from: (ptr.x, ptr.y), cam: self.cam, moved: false, last: ptr.x });
            // A touch stops a spinning globe.
            (self.turning, self.flick) = (0.0, 0.0);
        }
        let scale = self.scale();
        if let Some(g) = &mut self.grab {
            let d = (ptr.x - g.from.0, ptr.y - g.from.1);
            g.moved |= d.0.abs().max(d.1.abs()) > 4.0;
            if ptr.down && g.moved && self.zoom > 1.0 {
                self.cam = (g.cam.0 - d.0 / scale, g.cam.1 - d.1 / scale);
                self.anchor = None;
            }
            let mut slide = 0.0;
            if ptr.down && g.moved && self.zoom_to == 1 {
                slide = (g.last - ptr.x) / (RS * scale) * 1.2;
                g.last = ptr.x;
                self.flick += slide;
            }
            let (moved, let_go) = (g.moved, !ptr.down);
            if slide != 0.0 {
                self.turn_to(self.scene.eye.yaw + slide);
            }
            if let_go {
                if moved && self.zoom_to == 1 {
                    // It glides on a little after a flick.
                    self.turn(self.flick * 1.6);
                    self.changed = true;
                }
                if !moved {
                    let at = (self.cam.0 + off.0 / self.scale(), self.cam.1 + off.1 / self.scale());
                    // Something living opens its card. Anywhere else is the glass.
                    if self.placing.is_some() {
                        self.set_down(at.0, at.1);
                    } else if self.tool == Some(Tool::Remove) {
                        self.remove_at(at.0, at.1);
                    } else if self.tool.is_some() {
                        // Outside the ground there is nothing to shape.
                    } else if let Some(t) = self.treat {
                        match self.scene.pick(at.0, at.1, scale, &self.sim) {
                            Some(Subject::Krill(id) | Subject::Bug(id)) => self.give(id, t),
                            _ => self.drop_treat(at.0, at.1, t),
                        }
                    } else if !self.bare && self.inspect(at.0, at.1) {
                        self.cues.push(Cue::Plip);
                    } else if self.scene.tap(at.0, at.1, &mut self.sim) {
                        self.cues.extend([Cue::Glass, Cue::Plip]);
                    }
                }
                self.grab = None;
            }
        }
        // Keep the globe in view. At the widest view this centres it.
        let slack = |view: f32, half: f32| (view / 2.0 - half / self.scale()).max(0.0);
        let (lx, ly) = (slack(wide, stage / 2.0), slack(VIEW_H, high / 2.0));
        self.cam.0 = self.cam.0.clamp(CENTRE.0 - lx, CENTRE.0 + lx);
        self.cam.1 = self.cam.1.clamp(CENTRE.1 - ly, CENTRE.1 + ly);

        // Words always sit on top, so whatever the shop covers is left out.
        let mut ring = None;
        if self.compact {
            ring = self.pocket(cv);
        } else if self.bare {
            self.show_button(cv);
        } else {
            self.purse(cv, room);
            self.stage_buttons(cv, room);
            if self.tool.is_some() {
                self.toolbar(cv, room);
            }
            self.panel(cv, room);
        }
        if self.compact {
            // All drawn already.
        } else if self.shop {
            self.shop_window(cv, sx, sy);
        } else if self.book {
            self.book_window(cv, sx, sy);
        } else if !self.bare {
            self.header(cv);
            ring = self.card(cv, room);
        }
        if let (Some(p), true) = (self.placing, on_globe) {
            let at = (self.cam.0 + off.0 / self.scale(), self.cam.1 + off.1 / self.scale());
            if let Some(q) = self.scene.ground(at.0, at.1) {
                // It snaps to the nearest place with room.
                let room = self.scene.land.nearest(p.item, q, p.moving);
                let (ok, q) = (room.is_some(), room.unwrap_or(q));
                let spot = macroquad::math::vec3(q.x, self.scene.land.base(q), q.y);
                let c = if ok { [0.25, 0.42, 0.15, 1.0] } else { [0.70, 0.18, 0.10, 1.0] };
                ring = Some(Spark::new(Look::Ring, spot + self.scene.eye.view * (1.05 - spot.dot(self.scene.eye.view)), p.item.info().foot * 1.1, c, 0.0, 0.62, 0.0));
            }
        }
        if self.placing.is_none() && (on_globe || self.stroke.is_some()) {
            let front = |p: macroquad::math::Vec3| p + self.scene.eye.view * (1.05 - p.dot(self.scene.eye.view));
            match self.tool {
                Some(Tool::Ground(_)) => {
                    let q = match &self.stroke {
                        Some(s) => Some((self.scene.on_plane(aim.0, aim.1, s.plane), s.plane)),
                        None => self.scene.ground(aim.0, aim.1).map(|q| (q, self.scene.land.base(q))),
                    };
                    ring = q.map(|(q, h)| Spark::new(Look::Ring, front(macroquad::math::vec3(q.x, h, q.y)), BRUSHES[self.brush].1, [1.0, 1.0, 1.0, 0.95], 0.0, 0.5, 0.0));
                }
                Some(Tool::Remove) => {
                    let found = self.scene.removable(aim.0, aim.1, self.scale(), &self.sim);
                    ring = found.map(|(_, p, r)| Spark::new(Look::Ring, front(p), r * 1.15, [0.70, 0.18, 0.10, 1.0], 0.0, 1.0, 0.0));
                }
                None => (),
            }
        }
        if !self.bare && !self.compact {
            self.messages(cv);
        }

        // The sun crosses behind the globe by day, the moon by night.
        let mut f = self.scene.frame(&self.sim);
        f.sparks[3].extend(ring);
        f.sun = self.sun();
        f.half = (cv.w / 2.0 / self.scale() / RS, cv.h / 2.0 / self.scale() / RS);
        let x = self.cam.0 + (cv.w / 2.0 - mid.0) / self.scale();
        let y = self.cam.1 + (cv.h / 2.0 - mid.1) / self.scale();
        f.centre = ((x - CENTRE.0) / RS, (160.0 - y) / RS);
        f.pixel = 1.0 / (RS * self.scale() * pixels_per_point);
        f
    }

    fn temper_of_tank(&self) -> (&'static str, Colour) {
        match self.sim.mood() {
            Mood::Thriving => ("Thriving", LEAF),
            Mood::Stable => ("Stable", SOFT),
            Mood::Strained => ("Strained", SAND),
            Mood::Failing => ("Failing", CORAL),
            Mood::Silent => ("Silent", ROSE),
        }
    }
    fn header(&mut self, cv: &mut Canvas) {
        cv.sheet(8.0, 8.0, CARD_W, 68.0, 0.975);
        cv.text("Krillarium", 18.0, 17.0, 15.0, TEXT, Align::Left);
        let (word, c) = self.temper_of_tank();
        let hour = (self.sim.day.fract() * 24.0) as i32;
        let (season, n) = self.sim.calendar();
        let spirits = self.sim.spirits();
        cv.text(&format!("Day {}, {hour:02}:00", self.sim.day as i32 + 1), 18.0, 37.0, 8.8, TEXT, Align::Left);
        cv.text(&format!("{season}, day {n} of 12"), 18.0, 48.5, 8.8, SOFT, Align::Left);
        cv.dot(20.5, 64.2, 2.6, c);
        cv.text(word, 27.0, 61.0, 8.8, TEXT, Align::Left);
        cv.text(&format!("Spirits {:.0}%", spirits * 100.0), CARD_W - 2.0, 61.0, 8.8, if spirits > 0.37 { SOFT } else { CORAL }, Align::Right);
    }

    /// Where the thing on the open card is, its size, and what the card says.
    /// If it has gone, closes the card and says why.
    fn described(&mut self) -> Option<((macroquad::math::Vec3, f32), stats::Card)> {
        let w = self.watch.as_mut()?;
        let found = self.scene.around(w.who, &self.sim).zip(stats::card(&self.sim, &self.scene, w.who));
        if found.is_none() {
            let what = match w.who {
                Subject::Krill(id) | Subject::Bug(id) => {
                    let aged = w.aged;
                    self.farewell(id, aged)
                }
                _ => "It has died back.".into(),
            };
            self.watch = None;
            self.say(what);
            return None;
        }
        w.aged = stats::aged(&self.sim, w.who);
        found
    }
    /// The open card. Returns the ring around what it describes.
    fn card(&mut self, cv: &mut Canvas, room: f32) -> Option<Spark> {
        let ((p, size), c) = self.described()?;
        let w = self.watch.as_mut()?;
        let lines = wrap(c.line, 25);
        let (x, y) = (card_x(w.right, room), CARD_Y);
        let decor = if let Subject::Decor(i) = w.who { Some(i) } else { None };
        let pet = if let Subject::Krill(id) | Subject::Bug(id) = w.who { Some(id) } else { None };
        let tall = 46.0 + c.rows.len() as f32 * 9.8 + lines.len() as f32 * 10.0 + if pet.is_some() { 40.0 } else if decor.is_some() { 22.0 } else { 0.0 };
        w.tall = tall;
        cv.sheet(x, y, CARD_W, tall, 0.95);
        let (l, r) = (x + 11.0, x + CARD_W - 11.0);
        // Long names are written a little smaller to clear the cross.
        let letters = (86.0 / (c.title.len() as f32 * 0.54)).min(12.5);
        cv.text(&c.title, l, y + 10.0 + (12.5 - letters) * 0.35, letters, TEXT, Align::Left);
        cv.text(&c.sub, l, y + 23.5, (104.0 / (c.sub.len() as f32 * 0.485)).min(8.2), SOFT, Align::Left);
        let close = self.button(cv, r - 12.0, y + 7.0, 15.0, "\u{00d7}", false, Some("Close this card. Escape works too."));
        let mut at = y + 38.0;
        for row in &c.rows {
            cv.text(row.name, l, at, 8.2, if row.fine { SOFT } else { CORAL }, Align::Left);
            cv.text(&row.value, r, at, 8.2, if row.fine { TEXT } else { CORAL }, Align::Right);
            if !matches!(row.name, "Nature" | "Loves" | "Level" | "Kind") {
                bar(cv, l + 34.0, at + 2.9, 32.0, None, row.fill, row.fine);
            }
            at += 9.8;
        }
        for (i, t) in lines.iter().enumerate() {
            cv.text(t, l, at + 3.0 + i as f32 * 10.0, 8.2, if c.happy { TEXT } else { CORAL }, Align::Left);
        }
        if close {
            self.watch = None;
            return None;
        }
        if let Some(id) = pet {
            if self.button(cv, l, y + tall - 39.0, CARD_W - 22.0, "See through its eyes", false, Some("See the globe as this animal does. V does it too.")) {
                self.ride(id);
                return None;
            }
            for (i, t) in Treat::ALL.into_iter().enumerate() {
                let (bx, by) = (l + i as f32 * 26.5, y + tall - 21.0);
                if self.button(cv, bx, by, 24.0, "", false, Some(TREAT_HINTS[i])) {
                    self.give(id, t);
                }
                Self::treat_icon(cv, t, bx + 12.0, by + 7.4, 0.62);
            }
        }
        if let Some(i) = decor {
            let item = self.scene.land.trinkets[i].item;
            let by = y + tall - 23.0;
            if self.button(cv, l, by, 50.0, "Move", false, Some("Pick it up and choose another spot.")) {
                self.placing = Some(Placing { item, moving: Some(i) });
                self.watch = None;
                return None;
            }
            if self.button(cv, l + 54.0, by, 50.0, "Remove", false, Some("Take it away for a full refund.")) {
                self.give_back(i);
                return None;
            }
        }
        Some(self.ring_round(p, size))
    }
    /// Drawn on the near side so that nothing covers it.
    fn ring_round(&self, p: macroquad::math::Vec3, size: f32) -> Spark {
        let beat = 1.0 + 0.05 * (self.clock * 4.0).sin();
        Spark::new(Look::Ring, p + self.scene.eye.view * (1.05 - p.dot(self.scene.eye.view)), size * 1.15 * beat, [1.0, 1.0, 1.0, 0.9], 0.0, 1.0, 0.0)
    }

    fn pearl(cv: &mut Canvas, x: f32, y: f32, r: f32) {
        cv.dot(x, y, r + 0.3, rgb(0xb9c4c9));
        cv.dot(x, y, r, rgb(0xdde4e7));
        cv.dot(x - r * 0.16, y - r * 0.16, r * 0.72, PEARL);
        cv.dot(x - r * 0.36, y - r * 0.38, r * 0.22, [1.0; 4]);
    }

    /// Pearls in hand, and the way into the shop.
    fn purse(&mut self, cv: &mut Canvas, room: f32) {
        let (x, y) = (room - 46.0, 8.0);
        let wide = if self.shop || self.book { 46.0 } else { 106.0 };
        cv.sheet(x + 42.0 - wide, y, wide, 41.5, 0.975);
        let y = y + 4.0;
        let placing = self.placing.is_some() || self.treat.is_some();
        let label = if self.treat.is_some() { "Done" } else if placing { "Cancel" } else if self.shop { "Close" } else { "Shop" };
        if self.button(cv, x, y, 38.0, label, self.shop || placing, Some("Spend pearls on animals, decorations and better gear.")) {
            self.shop = !self.shop && !placing;
            self.book = false;
            // An empty pond is the likeliest reason to come.
            if self.sim.krill.is_empty() {
                self.tab = Tab::Animals;
            }
            self.treat = None;
            self.placing = None;
            self.watch = None;
            self.tool = None;
        }
        let building = self.tool.is_some();
        if self.button(cv, x, y + 18.5, 38.0, if building { "Done" } else { "Build" }, building, Some("Shape the land, or remove stones, plants and decorations.")) {
            self.tool = if building { None } else { Some(Tool::Ground(Brush::Raise)) };
            self.treat = None;
            (self.shop, self.book) = (false, false);
            self.placing = None;
            self.watch = None;
        }
        // The shop shows its own count.
        if !self.shop && !self.book {
            let n = format!("{:.0}", self.pearls.floor());
            cv.text(&n, x - 43.0, y + 4.6, 11.0, TEXT, Align::Left);
            Self::pearl(cv, x - 51.0, y + 8.4, 4.0);
            let rate = self.sim.earnings();
            cv.text(&format!("+{rate:.0} a day"), x - 55.0, y + 22.6, 8.0, if rate > 0.0 { SOFT } else { CORAL }, Align::Left);
        }
    }

    /// The building tools, along the bottom.
    fn toolbar(&mut self, cv: &mut Canvas, room: f32) {
        let (mut x, y) = (room - 6.0 - BUILD_W, cv.h - 54.0);
        let tools = [
            ("Raise", 36.0, Tool::Ground(Brush::Raise), "Hold on the ground to raise it. Make hills, or islands in the pond."),
            ("Lower", 38.0, Tool::Ground(Brush::Lower), "Hold on the ground to lower it. Below the waterline it floods."),
            ("Smooth", 42.0, Tool::Ground(Brush::Smooth), "Hold on the ground to soften slopes and edges."),
            ("Remove", 44.0, Tool::Remove, "Click a decoration, stone or plant to take it away."),
        ];
        cv.sheet(x - 4.0, y - 4.0, BUILD_W + 4.0, 23.0, 0.975);
        for (name, w, tool, hint) in tools {
            if self.button(cv, x, y, w, name, self.tool == Some(tool), Some(hint)) {
                self.tool = Some(tool);
            }
            x += w + 3.0;
        }
        x += 4.0;
        if self.button(cv, x, y, 44.0, BRUSHES[self.brush].0, false, Some("Size of the brush. Press to change it.")) {
            self.brush = (self.brush + 1) % BRUSHES.len();
        }
        if self.button(cv, x + 47.0, y, 34.0, "Undo", false, Some("Take back the last change to the ground, stones or plants.")) {
            self.take_back();
        }
        if self.button(cv, x + 84.0, y, 38.0, "Reset", false, Some("Put the land, stones and plants back as they first were.")) {
            self.reset_land();
        }
    }
    fn take_back(&mut self) {
        match self.undo.pop() {
            Some(shape) => {
                self.scene.land.shape = shape;
                self.scene.land.resettle();
                self.changed = true;
            }
            None => self.say("Nothing to undo."),
        }
    }
    fn reset_land(&mut self) {
        if self.scene.land.shape != Shape::default() {
            self.keep_for_undo();
            self.scene.land.shape = Shape::default();
            self.scene.land.resettle();
            self.say("The land is as it first was. Undo brings your changes back.");
        }
    }

    /// A treat, drawn at the given size.
    fn treat_icon(cv: &mut Canvas, t: Treat, x: f32, y: f32, k: f32) {
        let c = {
            let h = t.colour();
            rgb(h)
        };
        let mut dot = |dx: f32, dy: f32, r: f32, c: Colour| cv.dot(x + dx * k, y + dy * k, r * k, c);
        match t {
            Treat::Berry => {
                for (dx, dy) in [(-3.4, 1.0), (3.4, 1.6), (0.0, 4.4)] {
                    dot(dx, dy, 4.3, INK);
                    dot(dx, dy, 3.6, c);
                    dot(dx - 1.1, dy - 1.2, 1.0, PEARL);
                }
                cv.line((x, y - 1.0 * k), (x + 2.5 * k, y - 7.0 * k), 0.8 * k, MOSS);
                cv.line((x + 2.5 * k, y - 7.0 * k), (x - 3.0 * k, y - 6.0 * k), 1.4 * k, MOSS);
            }
            Treat::Honey => {
                dot(0.0, 1.5, 7.2, INK);
                dot(0.0, 1.5, 6.4, c);
                dot(-2.4, -0.6, 1.5, rgb(0xf6dc94));
                cv.line((x - 5.0 * k, y - 5.2 * k), (x + 5.0 * k, y - 5.2 * k), 1.7 * k, INK);
                cv.line((x - 5.0 * k, y - 5.2 * k), (x + 5.0 * k, y - 5.2 * k), 1.1 * k, rgb(0xb98246));
            }
            Treat::Chamomile => {
                for i in 0..9 {
                    let a = i as f32 * 0.698;
                    let (s, co) = a.sin_cos();
                    cv.line((x + s * 3.0 * k, y - co * 3.0 * k), (x + s * 6.6 * k, y - co * 6.6 * k), 1.9 * k, INK);
                    cv.line((x + s * 3.0 * k, y - co * 3.0 * k), (x + s * 6.6 * k, y - co * 6.6 * k), 1.35 * k, PEARL);
                }
                cv.dot(x, y, 3.2 * k, INK);
                cv.dot(x, y, 2.6 * k, rgb(0xdd9a22));
            }
            Treat::Ginger => {
                for (w, c) in [(0.8, INK), (0.0, c)] {
                    cv.line((x - 6.0 * k, y + 2.5 * k), (x + 4.5 * k, y + 1.0 * k), (2.9 + w) * k, c);
                    cv.line((x - 1.5 * k, y + 1.0 * k), (x - 3.0 * k, y - 4.5 * k), (2.1 + w) * k, c);
                    cv.line((x + 4.0 * k, y + 1.0 * k), (x + 6.5 * k, y - 4.0 * k), (1.9 + w) * k, c);
                }
                for i in 0..3 {
                    let lx = x + (-4.0 + i as f32 * 3.2) * k;
                    cv.line((lx, y + 0.2 * k), (lx + 0.5 * k, y + 4.2 * k), 0.35 * k, INK);
                }
            }
        }
    }
    /// The larger decorations, and then the treats.
    fn curio_icon(cv: &mut Canvas, n: usize, x: f32, y: f32) {
        let (stone, marble, clay, brass, wood) = (rgb(0x8d8676), rgb(0xf0e8d4), rgb(0xb9714a), rgb(0xb8934e), rgb(0x7a5a3a));
        let mut seg = |a: (f32, f32), b: (f32, f32), r: f32, c: Colour| cv.line((x + a.0, y + a.1), (x + b.0, y + b.1), r, c);
        match n {
            14 => {
                // Amphora.
                seg((0.0, -1.5), (0.0, 2.0), 5.4, INK);
                seg((0.0, -1.5), (0.0, 2.0), 4.7, clay);
                seg((0.0, 4.0), (0.0, 8.0), 1.8, clay);
                seg((0.0, -9.0), (0.0, -5.0), 1.9, clay);
                seg((-2.6, -9.5), (2.6, -9.5), 0.9, INK);
                for s in [-1.0, 1.0] {
                    seg((s * 2.0, -8.0), (s * 5.0, -6.5), 0.6, INK);
                    seg((s * 5.0, -6.5), (s * 4.6, -3.0), 0.6, INK);
                }
                seg((-4.4, 0.0), (4.4, 0.0), 0.7, INK);
            }
            15 => {
                // Anchor.
                seg((0.0, -6.0), (0.0, 7.5), 1.2, INK);
                seg((-4.5, -4.0), (4.5, -4.0), 1.0, wood);
                for s in [-1.0, 1.0] {
                    seg((0.0, 8.0), (s * 5.0, 6.0), 1.1, INK);
                    seg((s * 5.0, 6.0), (s * 7.5, 1.5), 1.1, INK);
                    seg((s * 7.5, 1.5), (s * 4.8, 2.8), 0.7, INK);
                }
                seg((0.0, -8.4), (0.0, -8.4), 2.2, INK);
                seg((0.0, -8.4), (0.0, -8.4), 1.2, WELL);
            }
            16 => {
                // Standing stones.
                for dx in [-6.5, -0.5, 6.5] {
                    seg((dx, -3.0), (dx, 6.0), 2.1, INK);
                    seg((dx, -3.0), (dx, 6.0), 1.5, stone);
                }
                seg((-7.0, -5.5), (0.0, -5.5), 1.9, INK);
                seg((-7.0, -5.5), (0.0, -5.5), 1.3, stone);
            }
            17 => {
                // Diving bell.
                seg((0.0, -3.0), (0.0, 1.0), 6.2, INK);
                seg((0.0, -3.0), (0.0, 1.0), 5.5, brass);
                seg((-5.4, 4.4), (5.4, 4.4), 2.0, INK);
                seg((-5.4, 4.4), (5.4, 4.4), 1.3, brass);
                seg((0.0, -1.0), (0.0, -1.0), 2.5, INK);
                seg((0.0, -1.0), (0.0, -1.0), 1.7, rgb(0x9db8b4));
                seg((0.0, -10.4), (0.0, -9.6), 0.9, INK);
            }
            18 => {
                // Easter Island head.
                seg((0.0, -6.0), (0.5, 3.5), 4.6, INK);
                seg((0.0, -6.0), (0.5, 3.5), 3.9, stone);
                seg((-4.5, 8.0), (4.5, 8.0), 2.0, stone);
                seg((-3.4, -4.2), (3.4, -4.2), 1.0, INK);
                seg((0.0, -4.0), (0.4, 1.2), 1.0, INK);
                seg((-1.9, 4.0), (2.3, 4.0), 0.6, INK);
            }
            19 => {
                // Pyramid.
                for i in 0..8 {
                    let t = i as f32 / 7.0;
                    let half = 9.0 * (1.0 - t) + 0.4;
                    seg((-half, 6.5 - t * 13.0), (half, 6.5 - t * 13.0), 1.05, if i % 2 == 0 { rgb(0xc2a468) } else { rgb(0x9a7c48) });
                }
            }
            20 => {
                // Temple.
                for i in 0..4 {
                    let t = i as f32 / 4.0;
                    seg((-8.5 * (1.0 - t), -4.5 - t * 5.0), (8.5 * (1.0 - t), -4.5 - t * 5.0), 0.9, INK);
                }
                for i in 0..4 {
                    let dx = -6.6 + i as f32 * 4.4;
                    seg((dx, -2.0), (dx, 5.0), 1.5, INK);
                    seg((dx, -2.0), (dx, 5.0), 1.0, marble);
                }
                seg((-8.0, 7.0), (8.0, 7.0), 1.1, INK);
            }
            21 => {
                // Lighthouse.
                for (w, c) in [(0.6, INK), (0.0, marble)] {
                    seg((0.0, -4.0), (0.0, 7.0), 2.9 + w, c);
                }
                for dy in [-2.6, 1.6, 5.8] {
                    seg((-2.4, dy), (2.4, dy), 1.0, CORAL);
                }
                seg((0.0, -7.6), (0.0, -7.6), 1.9, rgb(0xe0b64a));
                seg((-1.6, -10.0), (1.6, -10.0), 0.9, CORAL);
                for s in [-1.0, 1.0] {
                    seg((s * 3.5, -7.6), (s * 8.0, -9.0), 0.45, SAND);
                    seg((s * 3.5, -7.2), (s * 8.0, -6.0), 0.45, SAND);
                }
            }
            22 => {
                // Shipwreck.
                seg((-7.5, 2.0), (-4.5, 5.6), 1.6, wood);
                seg((-4.5, 5.0), (5.0, 5.0), 2.6, wood);
                seg((5.0, 4.6), (8.6, 0.6), 1.7, wood);
                seg((-1.5, 3.0), (-3.5, -9.0), 0.8, INK);
                seg((4.0, 3.0), (3.5, -2.0), 0.8, INK);
                seg((-4.6, -6.0), (0.8, -5.2), 1.0, marble);
                seg((-4.2, -3.6), (1.4, -2.6), 1.2, marble);
                seg((-7.0, 8.2), (7.6, 8.2), 0.5, SKY);
            }
            23 => {
                // Armillary sphere.
                let mut ring = |rx: f32, ry: f32, tilt: f32| {
                    let at = |i: i32| {
                        let (s, c) = (i as f32 * 0.3927).sin_cos();
                        let (u, v) = (c * rx, s * ry);
                        (u * tilt.cos() - v * tilt.sin(), u * tilt.sin() + v * tilt.cos() - 2.0)
                    };
                    for i in 0..16 {
                        seg(at(i), at(i + 1), 0.6, SAND);
                    }
                };
                ring(7.0, 7.0, 0.0);
                ring(7.0, 2.2, 0.4);
                ring(2.2, 7.0, 0.4);
                seg((0.0, -2.0), (0.0, -2.0), 1.7, SKY);
                seg((0.0, 5.4), (0.0, 8.0), 0.9, INK);
                seg((-3.4, 8.6), (3.4, 8.6), 0.8, INK);
            }
            _ => Self::treat_icon(cv, Treat::ALL[(n - 24) % 4], x, y, 1.0),
        }
    }
    fn picture_of(cv: &mut Canvas, n: usize, x: f32, y: f32) {
        match n {
            0 => {
                for i in -3..=3 {
                    let a = i as f32 * 0.36;
                    cv.line((x, y + 6.0), (x + a.sin() * 9.5, y + 6.0 - a.cos() * 11.0), 1.5, if i % 2 == 0 { CORAL } else { rgb(0xe0b79a) });
                }
            }
            1 => {
                for i in 0..5 {
                    let a = i as f32 * 1.2566 + 0.3;
                    cv.line((x, y), (x + a.sin() * 7.5, y - a.cos() * 7.5), 2.2, rgb(0xc7764a));
                }
                cv.dot(x, y, 1.2, PEARL);
            }
            2 => {
                cv.dot(x - 2.5, y + 0.5, 6.0, rgb(0x8f9294));
                cv.dot(x + 5.0, y + 3.0, 4.0, rgb(0xa8958c));
                cv.dot(x - 0.5, y + 5.0, 2.8, rgb(0xc7b08e));
            }
            3 => {
                let c = rgb(0x8d6a44);
                let p = [(-8.5, 6.0), (-6.5, -2.0), (0.0, -5.5), (6.5, -2.0), (8.5, 6.0)];
                for w in p.windows(2) {
                    cv.line((x + w[0].0, y + w[0].1), (x + w[1].0, y + w[1].1), 1.9, c);
                }
                cv.line((x + 1.0, y - 5.0), (x + 5.5, y - 9.0), 1.0, c);
            }
            4 => {
                cv.card(x - 8.0, y - 7.0, 16.0, 8.0, 3.5, rgb(0x8a5034), INK, 0.6, 0.0);
                cv.card(x - 8.0, y - 1.0, 16.0, 9.0, 1.5, rgb(0xa8643c), INK, 0.6, 0.0);
                cv.line((x - 5.5, y - 1.0), (x + 5.5, y - 1.0), 1.6, SAND);
                cv.dot(x, y + 2.5, 1.5, SAND);
            }
            14..=27 => Self::curio_icon(cv, n, x, y),
            10 => {
                // A krill, head to the right.
                let p = [(-8.5, 5.0), (-5.0, 1.0), (0.0, -1.5), (5.0, -1.0)];
                for (i, w) in p.windows(2).enumerate() {
                    cv.line((x + w[0].0, y + w[0].1), (x + w[1].0, y + w[1].1), 1.6 + i as f32 * 0.7, CORAL);
                }
                for i in 0..4 {
                    let lx = x - 3.0 + i as f32 * 2.5;
                    cv.line((lx, y + 1.5), (lx - 1.5, y + 5.0), 0.6, rgb(0xc9694c));
                }
                cv.line((x + 6.0, y - 2.0), (x + 9.5, y - 7.0), 0.5, rgb(0xc9694c));
                cv.dot(x + 6.0, y - 2.4, 1.1, INK);
            }
            11 | 12 => {
                let fly = n == 12;
                for i in -1..=1 {
                    let lx = x + i as f32 * 3.2;
                    cv.line((lx - 1.0, y - 6.0), (lx + 1.0, y + 6.5), 0.6, INK);
                }
                if fly {
                    cv.dot(x - 5.0, y, 5.2, [0.95, 0.80, 0.25, 0.45]);
                    cv.line((x - 5.5, y), (x - 3.0, y), 2.6, rgb(0xe0b64a));
                }
                cv.line((x - 2.0, y), (x + 2.5, y), if fly { 2.9 } else { 4.6 }, if fly { rgb(0x5a4632) } else { MOSS });
                cv.line((x - 5.0, y), (x + 4.0, y), 0.4, INK);
                cv.dot(x + 6.5, y, 2.5, if fly { CORAL } else { INK });
            }
            28 => {
                // A spider from above, head to the right.
                let c = rgb(0x9c7f5e);
                for i in 0..4 {
                    let (lx, sweep) = (x + 3.5 - i as f32 * 2.0, [4.5, 1.5, -2.0, -4.5][i]);
                    for s in [-1.0, 1.0] {
                        cv.line((lx, y), (lx + sweep * 0.5, y + s * 5.0), 0.7, INK);
                        cv.line((lx + sweep * 0.5, y + s * 5.0), (lx + sweep, y + s * 8.0), 0.55, INK);
                    }
                }
                cv.line((x - 5.5, y), (x - 3.5, y), 3.4, rgb(0x2f7fd0));
                cv.line((x - 5.5, y), (x - 4.0, y), 1.1, CORAL);
                cv.line((x + 1.5, y), (x + 3.5, y), 3.0, c);
                for s in [-1.0, 1.0] {
                    cv.dot(x + 6.0, y + s * 1.5, 1.2, INK);
                }
            }
            29 => {
                // A perch, head to the right.
                let c = rgb(0xb0893f);
                cv.line((x - 6.0, y), (x - 9.5, y - 3.8), 1.0, c);
                cv.line((x - 6.0, y), (x - 9.5, y + 3.8), 1.0, c);
                cv.line((x - 9.0, y - 3.0), (x - 9.0, y + 3.0), 0.9, c);
                cv.line((x - 1.0, y - 4.6), (x + 3.0, y - 4.6), 1.1, c);
                for i in 0..6 {
                    let t = i as f32 / 5.0;
                    let r = 1.3 + 3.2 * (t * 2.7 + 0.15).sin().max(0.0);
                    cv.dot(x - 6.0 + t * 13.0, y, r, c);
                }
                for i in 0..3 {
                    cv.line((x - 3.0 + i as f32 * 2.6, y - 2.4), (x - 3.0 + i as f32 * 2.6, y + 1.6), 0.5, rgb(0x7a5c28));
                }
                cv.dot(x + 6.0, y - 0.9, 0.95, INK);
            }
            13 => {
                // An ant, head to the right.
                let c = rgb(0x94502f);
                for i in -1..=1 {
                    let lx = x + i as f32 * 2.0;
                    for s in [-1.0, 1.0] {
                        cv.line((lx, y), (lx + i as f32 * 2.6, y + s * 6.5), 0.55, INK);
                    }
                }
                for s in [-1.0, 1.0] {
                    cv.line((x + 6.5, y), (x + 10.0, y + s * 4.0), 0.45, INK);
                }
                cv.line((x - 7.0, y), (x - 5.0, y), 3.4, c);
                cv.line((x - 1.5, y), (x + 1.5, y), 1.7, c);
                cv.dot(x + 5.6, y, 2.6, c);
            }
            _ => {
                let wall = rgb(0xe9d3a4);
                for (dx, top, w) in [(-7.5, -1.0, 4.5), (3.0, -1.0, 4.5), (-3.0, -4.0, 6.0)] {
                    cv.card(x + dx, y + top, w, 8.0 - top, 0.6, wall, INK, 0.5, 0.0);
                    for i in 0..4 {
                        let t = i as f32 / 4.0;
                        let mid = x + dx + w / 2.0;
                        let half = w * 0.55 * (1.0 - t);
                        cv.line((mid - half, y + top - 0.6 - t * 5.0), (mid + half, y + top - 0.6 - t * 5.0), 0.8, if w > 5.0 { CORAL } else { SKY });
                    }
                }
                cv.line((x, y + 6.5), (x, y + 4.5), 1.3, rgb(0x4a3038));
            }
        }
    }

    /// One thing for sale. True if it was pressed and can be paid for.
    #[allow(clippy::too_many_arguments)]
    fn tile(&mut self, cv: &mut Canvas, n: usize, x: f32, y: f32, w: f32, name: &str, price: f64, blurb: &str, owned: bool) -> bool {
        let hot = self.over(x, y, w, 41.0) && self.dragging.is_none();
        let rich = self.pearls >= price;
        let fill = if owned { rgb(0xe2f0ea) } else if hot { TRACK } else { rgb(0xf5f7f7) };
        cv.card(x, y, w, 41.0, 6.0, fill, INK, 0.0, 0.0);
        cv.dot(x + 16.0, y + 20.5, 12.5, WELL);
        if !(6..10).contains(&n) {
            Self::picture_of(cv, n, x + 16.0, y + 20.5);
        } else {
            let (id, c) = [(3, SKY), (2, CORAL), (0, SAND), (4, LEAF)][n - 6];
            Self::icon(cv, id, x + 16.0, y + 20.5, c);
        }
        cv.text(name, x + 33.0, y + 6.0, 9.0, TEXT, Align::Left);
        if owned {
            cv.text("Owned", x + w - 7.0, y + 6.5, 8.0, LEAF, Align::Right);
        } else {
            let t = format!("{price:.0}");
            cv.text(&t, x + w - 7.0, y + 6.0, 9.0, if rich { TEXT } else { CORAL }, Align::Right);
            Self::pearl(cv, x + w - 12.0 - t.len() as f32 * 5.0, y + 9.2, 2.9);
        }
        for (i, l) in wrap(blurb, 29).iter().enumerate() {
            cv.text(l, x + 33.0, y + 18.5 + i as f32 * 9.0, 7.4, SOFT, Align::Left);
        }
        hot && !owned && self.ptr.pressed && !self.too_dear(price)
    }

    /// A small tile with its picture on top. The blurb shows as a hint.
    #[allow(clippy::too_many_arguments)]
    fn stall(&mut self, cv: &mut Canvas, n: usize, x: f32, y: f32, w: f32, name: &str, price: f64, blurb: &'static str) -> bool {
        let hot = self.over(x, y, w, 56.0) && self.dragging.is_none();
        let rich = self.pearls >= price;
        cv.card(x, y, w, 56.0, 6.0, if hot { TRACK } else { rgb(0xf5f7f7) }, INK, 0.0, 0.0);
        cv.dot(x + w / 2.0, y + 16.5, 13.0, WELL);
        Self::picture_of(cv, n, x + w / 2.0, y + 16.5);
        cv.text(name, x + w / 2.0, y + 33.0, 7.6, TEXT, Align::Mid);
        let t = format!("{price:.0}");
        cv.text(&t, x + w / 2.0 + 4.0, y + 44.0, 8.4, if rich { TEXT } else { CORAL }, Align::Mid);
        Self::pearl(cv, x + w / 2.0 - 3.0 - t.len() as f32 * 2.3, y + 47.0, 2.7);
        if hot {
            self.hint = Some(blurb);
        }
        hot && self.ptr.pressed && !self.too_dear(price)
    }

    fn shop_window(&mut self, cv: &mut Canvas, x: f32, y: f32) {
        cv.sheet(x, y, SHOP_W, SHOP_H, 0.98);
        cv.text("Shop", x + 13.0, y + 11.0, 15.0, TEXT, Align::Left);
        let mut tx = x + 56.0;
        for (tab, label, w, hint) in [
            (Tab::Decor, "Curios", 44.0, "Ruins, wrecks and shells for the globe."),
            (Tab::Supplies, "Supplies", 52.0, "Treats for the animals, and better gear."),
            (Tab::Animals, "Animals", 52.0, "Restock the globe, and see how each kind has adapted."),
        ] {
            if self.button(cv, tx, y + 9.5, w, label, self.tab == tab, Some(hint)) {
                self.tab = tab;
                return;
            }
            tx += w + 3.0;
        }
        let n = format!("{:.0}", self.pearls.floor());
        cv.text(&n, x + SHOP_W - 13.0, y + 12.0, 12.0, TEXT, Align::Right);
        Self::pearl(cv, x + SHOP_W - 21.0 - n.len() as f32 * 6.6, y + 16.2, 4.6);
        let w = (SHOP_W - 30.0) / 2.0;
        let spot = |i: usize, top: f32| (x + 12.0 + (i % 2) as f32 * (w + 6.0), top + (i / 2) as f32 * 45.0);
        match self.tab {
            Tab::Animals => return self.living_page(cv, x, y),
            Tab::Supplies => (),
            Tab::Decor => {
                let w = (SHOP_W - 24.0 - 12.0) / 4.0;
                for (i, item) in Item::ALL.into_iter().enumerate() {
                    let info = item.info();
                    let (tx, ty) = (x + 12.0 + (i % 4) as f32 * (w + 4.0), y + 36.0 + (i / 4) as f32 * 61.0);
                    if self.stall(cv, if i < 6 { i } else { i + 8 }, tx, ty, w, info.name, info.price, info.blurb) {
                        self.pick_out(item);
                    }
                }
                return;
            }
        }
        cv.text("Treats, by the mouthful", x + 14.0, y + 33.0, 8.6, SOFT, Align::Left);
        for (i, t) in Treat::ALL.into_iter().enumerate() {
            let (tx, ty) = spot(i, y + 44.0);
            if self.tile(cv, 24 + i, tx, ty, w, t.name(), t.price(), &capital(t.blurb().split_once(": ").map_or("", |b| b.1)), false) {
                self.treat = Some(t);
                self.shop = false;
            }
        }
        cv.text("Upgrades", x + 14.0, y + 143.0, 8.6, SOFT, Align::Left);
        for (i, (name, price, blurb)) in GEAR.into_iter().enumerate() {
            let (tx, ty) = spot(i, y + 154.0);
            if self.tile(cv, 6 + i, tx, ty, w, name, price, blurb, self.sim.gear[i]) {
                self.fit_gear(i);
            }
        }
        for (i, l) in wrap("Choose a treat, then click an animal to feed it, or any spot for several to share. Happy animals breed sooner, and a cheerful globe earns more pearls.", 70).iter().enumerate() {
            cv.text(l, x + 14.0, y + 251.0 + i as f32 * 10.5, 7.6, SOFT, Align::Left);
        }
    }

    /// Take a decoration off the shelf, to be set down and paid for.
    fn pick_out(&mut self, item: Item) {
        if self.scene.land.trinkets.len() >= MAX_TRINKETS {
            self.say("The globe is full. Return something first.");
        } else {
            self.placing = Some(Placing { item, moving: None });
            self.shop = false;
        }
    }
    fn fit_gear(&mut self, i: usize) {
        let (name, price, _) = GEAR[i];
        self.pearls -= price;
        self.sim.gear[i] = true;
        self.changed = true;
        self.cues.push(Cue::Chime);
        self.say(format!("{name} fitted."));
    }

    /// Animals for sale, and how far every kind has come from the wild.
    fn living_page(&mut self, cv: &mut Canvas, x: f32, y: f32) {
        cv.text("Wild animals", x + 14.0, y + 31.0, 8.6, SOFT, Align::Left);
        let w = (SHOP_W - 24.0 - 5.0 * 3.0) / 6.0;
        for (i, (_, _, name, price, blurb)) in STOCK.into_iter().enumerate() {
            if self.stall(cv, stock_icon(i), x + 12.0 + i as f32 * (w + 3.0), y + 43.0, w, name, price, blurb) {
                self.restock(i);
            }
        }
        cv.text("Swapped for dead matter of the same weight", x + SHOP_W - 14.0, y + 31.5, 7.4, SOFT, Align::Right);

        let top = y + 107.0;
        cv.text("How each kind has evolved", x + 14.0, top, 8.6, SOFT, Align::Left);
        let cols = [x + 14.0, x + 102.0, x + 154.0, x + 214.0, x + SHOP_W - 14.0];
        for (i, k) in Kind::ALL.into_iter().enumerate() {
            let ty = top + 14.0 + i as f32 * 15.0;
            let c = KIND_COLOURS[i];
            if self.over(x, ty - 3.5, SHOP_W, 15.0) {
                self.hint = Some(k.explain());
            }
            cv.dot(cols[0] + 3.0, ty + 4.0, 2.6, c);
            cv.text(k.name(), cols[0] + 10.0, ty, 8.6, TEXT, Align::Left);
            let Some(g) = self.sim.strain(k) else {
                cv.text("None left", cols[1], ty, 8.2, CORAL, Align::Left);
                continue;
            };
            let warm = if g.warm > 1.0 { SAND } else if g.warm < -1.0 { SKY } else { SOFT };
            cv.text(&format!("Likes {:.0}C", k.best() + g.warm), cols[1], ty, 8.2, warm, Align::Left);
            for (j, (name, v)) in k.traits().into_iter().zip([g.tough, g.lean]).enumerate() {
                cv.text(&format!("{name} {:.0}%", v * 100.0), cols[2 + j], ty, 8.2, if v >= 0.2 { LEAF } else { SOFT }, Align::Left);
            }
            cv.text(&if g.age < 0.5 { "Wild".into() } else { format!("Gen {:.0}", g.age) }, cols[4], ty, 8.2, TEXT, Align::Right);
        }
        for (i, l) in wrap("Young differ a little from their parents, and those that suit the tank have more young. Change it slowly and life will follow.", 66).iter().enumerate() {
            cv.text(l, x + 14.0, top + 153.0 + i as f32 * 10.0, 7.6, SOFT, Align::Left);
        }
    }

    /// Zoom and sound, in the empty corner below the globe.
    fn stage_buttons(&mut self, cv: &mut Canvas, room: f32) {
        let (x, y) = (room - 204.0, cv.h - 27.0);
        cv.sheet(x - 87.0, y - 4.0, 287.0, 23.0, 0.975);
        if self.button(cv, x - 83.0, y, 40.0, "Guide", self.book, Some("Your field guide to everything that lives here. G opens it too.")) {
            self.toggle_book();
        }
        if self.fresh.is_some() {
            cv.dot(x - 44.5, y + 1.5, 2.4, LEAF);
        }
        for (dx, way, hint) in [(-40.0, -1.0f32, "Turn the globe. You can drag it too."), (-20.0, 1.0, "Turn the globe. You can drag it too.")] {
            if self.button(cv, x + dx, y, 17.0, "", false, Some(hint)) {
                self.turn(way * std::f32::consts::FRAC_PI_4);
            }
            // Three quarters of a ring, with an arrowhead at its end.
            let (mx, my) = (x + dx + 8.5, y + 7.6);
            let at = |a: f32, r: f32| (mx + way * a.sin() * r, my - a.cos() * r);
            for i in 0..9 {
                let a = |i: i32| -2.6 + i as f32 * 0.42;
                cv.line(at(a(i), 3.7), at(a(i + 1), 3.7), 0.65, TEXT);
            }
            let (tip, end) = (at(1.75, 3.9), 1.18);
            cv.line(tip, at(end, 1.9), 0.65, TEXT);
            cv.line(tip, at(end, 5.9), 0.65, TEXT);
        }
        if self.button(cv, x, y, 17.0, "\u{2212}", false, Some("Zoom out. The mouse wheel works too.")) {
            self.zoom_by(-1, (0.0, 0.0));
        }
        if self.button(cv, x + 20.0, y, 36.0, &format!("{}%", self.zoom_to * 100), false, Some("Press to see the whole globe.")) {
            self.zoom_out_fully();
        }
        if self.button(cv, x + 59.0, y, 17.0, "+", false, Some("Zoom in. The mouse wheel works too.")) {
            self.zoom_by(1, (0.0, 0.0));
        }
        let label = if self.sound { "Sound" } else { "Muted" };
        if self.button(cv, x + 79.0, y, 44.0, label, self.sound, Some("Turn the ambient sound on or off.")) {
            self.sound = !self.sound;
        }
        if self.button(cv, x + 126.0, y, 33.0, "POV", false, Some("See the globe through an animal's eyes. V does it too.")) {
            self.toggle_ride();
        }
        if self.button(cv, x + 162.0, y, 34.0, "Hide", false, Some("Hide everything but the globe. H does it too.")) {
            self.toggle_bare();
        }
    }

    /// What there is to say just now, and its colour.
    fn words(&self) -> (String, Colour) {
        let silent = self.sim.silent();
        if let Some(h) = self.hint {
            (h.to_string(), SOFT)
        } else if let (Some(p), None) = (self.placing, &self.note) {
            (format!("Click a spot for the {}. It can go on land or under water.", p.item.info().name.to_lowercase()), SOFT)
        } else if let (Some(t), None) = (self.treat, &self.note) {
            (format!("{}: click an animal to feed it, or any spot for all to share.", t.name()), SOFT)
        } else if let (Some(tool), None) = (self.tool, &self.note) {
            let text = match tool {
                Tool::Ground(Brush::Raise) => "Hold on the ground to raise it.",
                Tool::Ground(Brush::Lower) => "Hold on the ground to lower it.",
                Tool::Ground(Brush::Smooth) => "Hold on the ground to smooth it.",
                Tool::Remove => "Click a decoration, stone or plant to remove it.",
            };
            (text.into(), SOFT)
        } else if silent {
            ("The pond has fallen silent. Buy krill in the Shop, or press New tank.".into(), CORAL)
        } else if let Some((n, _)) = &self.note {
            (n.clone(), TEXT)
        } else {
            let tips = self.sim.advice();
            match tips.get((self.clock / 5.0) as usize % tips.len().max(1)) {
                Some(t) => (t.to_string(), CORAL),
                None => (QUIET.into(), SOFT),
            }
        }
    }
    /// A speech bubble in the empty corner below the globe's left side.
    fn messages(&mut self, cv: &mut Canvas) {
        let (text, c) = self.words();
        let lines = wrap(&text, 25);
        let h = lines.len() as f32 * 11.0 + 11.0;
        let y = cv.h - h - 8.0;
        let w = lines.iter().map(|l| l.len()).max().unwrap_or(0) as f32 * 4.55 + 20.0;
        cv.sheet(8.0, y, w.max(60.0), h, 0.975);
        for (i, l) in lines.iter().enumerate() {
            cv.text(l, 17.0, y + 7.5 + i as f32 * 11.0, 8.6, c, Align::Left);
        }
    }

    /// A little drawing beside each control.
    fn icon(cv: &mut Canvas, id: usize, x: f32, y: f32, c: Colour) {
        let ray = |a: f32, r: f32| (x + a.cos() * r, y + a.sin() * r);
        match id {
            0 => {
                cv.dot(x, y, 2.3, c);
                for i in 0..8 {
                    let a = i as f32 * 0.785;
                    cv.line(ray(a, 3.5), ray(a, 4.3), 0.4, c);
                }
            }
            1 => {
                cv.dot(x, y, 4.2, c);
                cv.dot(x, y, 3.4, CARD);
                cv.line((x, y), (x, y - 1.9), 0.4, c);
                cv.line((x, y), (x + 1.5, y + 0.6), 0.4, c);
            }
            2 => {
                cv.line((x, y - 3.6), (x, y + 1.0), 1.3, c);
                cv.dot(x, y + 2.3, 2.3, c);
                cv.line((x + 3.1, y - 3.2), (x + 4.1, y - 3.2), 0.5, c);
                cv.line((x + 3.1, y - 1.0), (x + 4.1, y - 1.0), 0.5, c);
            }
            3 => {
                for (dx, dy, r) in [(-1.6, 1.4, 2.4), (2.3, -0.4, 1.7), (-0.8, -3.0, 1.2)] {
                    cv.dot(x + dx, y + dy, r, c);
                    cv.dot(x + dx, y + dy, r - 0.55, CARD);
                }
            }
            4 => {
                cv.dot(x, y + 1.3, 2.8, c);
                for i in 0..5 {
                    let t = i as f32 / 4.0;
                    cv.dot(x, y + 0.6 - t * 4.4, 2.3 * (1.0 - t) + 0.3, c);
                }
            }
            _ => {
                let p = [(-3.6, -0.8), (-1.8, -3.2), (1.8, -3.2), (3.6, -0.8), (0.0, 3.8)];
                for i in 0..5 {
                    let (a, b) = (p[i], p[(i + 1) % 5]);
                    cv.line((x + a.0, y + a.1), (x + b.0, y + b.1), 0.45, c);
                }
                cv.line((x - 3.6, y - 0.8), (x + 3.6, y - 0.8), 0.35, c);
            }
        }
    }

    fn slider(&mut self, cv: &mut Canvas, id: usize, y: f32, name: &str, value: String, hint: &'static str) {
        let (x, w) = self.dock;
        let mut v = [
            self.sim.ctl.light,
            self.sim.ctl.day_len,
            self.sim.ctl.heat,
            self.sim.ctl.pump,
            self.sim.ctl.mist,
            self.sim.ctl.minerals,
        ][id];
        let hot = self.over(x - 5.0, y - 1.0, w + 10.0, 20.0);
        if hot && self.ptr.pressed {
            self.dragging = Some(id);
        }
        let held = self.dragging == Some(id);
        if held {
            v = ((self.ptr.x - x - 3.0) as f64 / (w - 6.0) as f64).clamp(0.0, 1.0);
            let c = &mut self.sim.ctl;
            *[&mut c.light, &mut c.day_len, &mut c.heat, &mut c.pump, &mut c.mist, &mut c.minerals][id] = v;
        }
        if held || (hot && self.dragging.is_none()) {
            self.hint = Some(hint);
        }
        let lit = held || hot;
        Self::icon(cv, id, x + 4.5, y + 3.6, if lit { TEXT } else { SOFT });
        cv.text(name, x + 13.0, y, 9.0, if lit { TEXT } else { SOFT }, Align::Left);
        cv.text(&value, x + w, y, 9.0, TEXT, Align::Right);
        let ty = y + 13.0;
        let k = x + 3.0 + v as f32 * (w - 6.0);
        cv.line((x + 1.0, ty), (x + w - 1.0, ty), 1.0, TRACK);
        cv.line((x + 1.0, ty), (k, ty), 1.0, INK);
        cv.dot(k, ty, if lit { 4.2 } else { 3.5 }, INK);
    }

    #[allow(clippy::too_many_arguments)]
    fn button(&mut self, cv: &mut Canvas, x: f32, y: f32, w: f32, label: &str, on: bool, hint: Option<&'static str>) -> bool {
        let tall = self.button_height();
        let hot = self.over(x, y, w, tall) && self.dragging.is_none();
        if hot && hint.is_some() {
            self.hint = hint;
        }
        let fill = if on { INK } else if hot { TRACK } else { WELL };
        cv.card(x, y, w, tall, 5.0, fill, INK, 0.0, 0.0);
        cv.text(label, x + w / 2.0, y + tall / 2.0 - 2.9, 8.6, if on { CARD } else { TEXT }, Align::Mid);
        let hit = hot && self.ptr.pressed;
        self.changed |= hit;
        hit
    }

    fn button_height(&self) -> f32 {
        if self.compact { pocket::TALL } else { 15.0 }
    }

    /// A reading, with its comfortable range lit along the track.
    fn gauge(&self, cv: &mut Canvas, y: f32, name: &str, value: String, v: f64, good: (f64, f64), fine: bool) {
        let (x, w) = self.dock;
        cv.text(name, x, y, 8.4, if fine { SOFT } else { CORAL }, Align::Left);
        cv.text(&value, x + w, y, 8.4, if fine { TEXT } else { CORAL }, Align::Right);
        bar(cv, x + 48.0, y + 3.0, 62.0, Some(good), v, fine);
    }

    fn panel(&mut self, cv: &mut Canvas, left: f32) {
        cv.sheet(left + 3.0, 8.0, PANEL_W - 11.0, cv.h - 16.0, 1.0);
        let x = left + 14.0;
        let w = PANEL_W - 28.0;
        self.dock = (x, w);
        // Spread out a little when there is height to spare.
        let spare = (cv.h - 360.0).clamp(0.0, 110.0);
        let mut y = 13.0 + spare * 0.12;

        for (i, (label, s)) in SPEEDS.iter().enumerate() {
            if self.button(cv, x + i as f32 * 37.0, y, 33.0, label, self.speed == *s, Some("Pause or speed up time.")) {
                self.set_speed(*s);
            }
        }
        y += 22.0;

        self.sliders(cv, y, 18.6);
        y += 115.0;

        if self.tend(cv, x, y, w) {
            return;
        }
        y += 19.0;
        self.eggs(cv, x, y, w, 18.5);
        y += 41.0;
        for (i, (name, value, (v, good), fine)) in self.readings().into_iter().enumerate() {
            self.gauge(cv, y + i as f32 * 9.5, name, value, v, good, fine);
        }
        y += 85.5 + spare * 0.1;
        self.graph(cv, x, y, w, 27.0 + spare * 0.6);
    }

    fn sliders(&mut self, cv: &mut Canvas, y: f32, step: f32) {
        let c = self.sim.ctl;
        let pct = |v: f64| format!("{:.0}%", v * 100.0);
        self.slider(cv, 0, y, "Light", pct(c.light), "Feeds plants and algae. Too much scorches moss.");
        self.slider(cv, 1, y + step, "Day length", format!("{:.0} h", c.hours()), "Hours of lamp each day. Plants use oxygen at night.");
        self.slider(cv, 2, y + step * 2.0, "Heater", format!("{:.0}C", c.thermostat()), "How warm it is inside the glass. The lamp adds a little by day.");
        self.slider(cv, 3, y + step * 3.0, "Air pump", pct(c.pump), "Mixes oxygen from the air into the pond.");
        self.slider(cv, 4, y + step * 4.0, "Mist", pct(c.mist), "Lifts pond water onto the soil. The pond drops as it rises.");
        self.slider(cv, 5, y + step * 5.0, "Minerals", pct(c.minerals), "Releases nutrients from stone. Feeds plants, and blooms.");
    }

    /// Skim, prune and start again. True if a new tank was begun.
    fn tend(&mut self, cv: &mut Canvas, x: f32, y: f32, w: f32) -> bool {
        let third = (w - 8.0) / 3.0;
        if self.button(cv, x, y, third, "Skim", false, Some("Scoop out a third of the algae and bury it on land.")) {
            let ok = self.sim.skim();
            if ok {
                self.cues.push(Cue::Splash);
            }
            if ok {
                self.scene.flourish(Flourish::Skim, &self.sim);
            }
            self.say(if ok { "Algae skimmed and buried." } else { "The water is already clear." });
        }
        if self.button(cv, x + third + 4.0, y, third, "Prune", false, Some("Trim all plants. Clippings rot and free nutrients.")) {
            let ok = self.sim.prune();
            if ok {
                self.scene.flourish(Flourish::Prune, &self.sim);
            }
            self.say(if ok { "Plants trimmed back." } else { "There is little left to trim." });
        }
        let sure = self.confirm > 0.0;
        if self.button(cv, x + (third + 4.0) * 2.0, y, third, if sure { "Sure?" } else { "New tank" }, sure, Some("Seal a fresh tank. Your pearls and upgrades stay, and decorations are refunded.")) {
            if sure || self.sim.silent() && self.pearls < STOCK[0].3 {
                let (speed, seed, sound) = (self.resume, self.seed + 1, self.sound);
                let refund: f64 = self.scene.land.trinkets.iter().map(|t| t.item.info().price).sum();
                let (pearls, gear) = (self.pearls + refund, self.sim.gear);
                let (compact, page, lift) = (self.compact, self.page, self.lift);
                let (found, folio) = (self.found, self.folio);
                *self = App { found, folio, sound, pearls, compact, page, lift, taken: lift, ..App::new(seed) };
                self.sim.gear = gear;
                self.set_speed(speed);
                self.changed = true;
                return true;
            }
            self.confirm = 3.0;
        }
        false
    }

    fn eggs(&mut self, cv: &mut Canvas, x: f32, y: f32, w: f32, step: f32) {
        let each = (w - 6.0) / 3.0;
        for (i, (kind, name, hint)) in [
            (Kind::Krill, "Krill", "Wake up to 8 krill eggs resting in the sand. Krill lay more as they breed."),
            (Kind::Beetle, "Beetle", "Wake up to 4 beetle eggs resting in the leaf litter."),
            (Kind::Firefly, "Firefly", "Wake up to 4 firefly eggs resting in the moss."),
            (Kind::Ant, "Ant", "Wake up to 4 ant eggs resting in the nest."),
            (Kind::Spider, "Spider", "Wake resting spider eggs. Spiders hunt beetles and ants."),
            (Kind::Perch, "Perch", "Wake resting perch eggs. Perch are small fish that hunt krill."),
        ]
        .into_iter()
        .enumerate()
        {
            let (bx, by) = (x + (i % 3) as f32 * (each + 3.0), y + (i / 3) as f32 * step);
            let hit = self.button(cv, bx, by, each, "", false, Some(hint));
            // A small egg, then whose it is and how many there are.
            let mid = by + self.button_height() / 2.0;
            cv.dot(bx + 5.6, mid + 0.5, 2.4, rgb(0xd9b98a));
            cv.dot(bx + 5.6, mid - 0.7, 1.9, rgb(0xd9b98a));
            let label = format!("{name} {}", self.sim.eggs(kind));
            cv.text(&label, bx + 10.0, mid - 2.7, ((each - 12.0) / (label.len() as f32 * 0.52)).min(8.2), TEXT, Align::Left);
            if hit {
                self.hatch(kind);
            }
        }
    }

    /// Every gauge: its name, reading, level with the range that is good, and
    /// whether it is within that.
    #[allow(clippy::type_complexity)]
    fn readings(&self) -> Vec<(&'static str, String, (f64, (f64, f64)), bool)> {
        let s = &self.sim;
        let moist = s.moisture();
        let hunters = s.bugs.iter().filter(|b| b.kind.hunts()).count();
        let pct = |v: f64| format!("{:.0}%", v * 100.0);
        // The good range is what the krill now living here like.
        let mid = (s.comfort() - 5.0) / 35.0;
        [
            ("Oxygen", pct(s.oxygen()), s.oxygen(), (0.4, 99.0)),
            ("Warmth", format!("{:.0}C", s.temp), (s.temp - 5.0) / 35.0, (mid - 5.0 / 35.0, mid + 5.0 / 35.0)),
            ("Soil", pct(moist), moist, (0.35, 0.82)),
            ("Nutrient", format!("{:.1}", s.nutrients), s.nutrients / 15.0, (0.06, 99.0)),
            ("Algae", format!("{:.1}", s.algae), s.algae / 50.0, (0.016, 0.6)),
            ("Plants", format!("{:.0}", s.plants()), s.plants() / 80.0, (0.15, 99.0)),
            ("Krill", format!("{}", s.krill.len()), s.krill.len() as f64 / 80.0, (0.06, 99.0)),
            ("Insects", format!("{}", s.bugs.len() - hunters), (s.bugs.len() - hunters) as f64 / 112.0, (0.0, 99.0)),
            ("Hunters", format!("{hunters}"), hunters as f64 / 9.0, (0.0, 99.0)),
        ]
        .into_iter()
        .map(|(name, value, v, good)| (name, value, (v, good), v >= good.0 - 0.005 && v <= good.1 + 0.005))
        .collect()
    }

    fn graph(&mut self, cv: &mut Canvas, x: f32, y: f32, w: f32, gh: f32) {
        let s = &self.sim;
        // The last hundred days or so of every living thing.
        cv.card(x, y, w, gh + 4.0, 6.0, rgb(0xf5f7f7), INK, 0.0, 0.0);
        let n = s.history.len().min(300);
        let recent = &s.history[s.history.len() - n..];
        // Few enough points to stay smooth, always ending on the latest.
        let points = n.min(64);
        // Each line has its own scale, so that all of them can be read.
        type Reading = fn(&Sample) -> Option<f32>;
        let lines: [(&str, Colour, f32, Reading); 6] = [
            ("Plants", MOSS, 80.0, |h| Some(h.plants)),
            ("Algae", LEAF, 50.0, |h| Some(h.algae)),
            ("Beetles", SKY, 30.0, |h| h.bugs.map(|b| b[0])),
            ("Fireflies", SAND, 30.0, |h| h.bugs.map(|b| b[1])),
            ("Krill", CORAL, 80.0, |h| Some(h.krill)),
            ("Ants", ROSE, 60.0, |h| h.bugs.map(|b| b[2])),
        ];
        if points > 1 {
            let step = (n - 1) as f32 / (points - 1) as f32;
            let across = (n as f32 / 60.0).min(1.0) * (w - 8.0);
            for (_, c, top, get) in lines {
                let spot = |i: usize| {
                    let v = get(&recent[(i as f32 * step).round() as usize])?;
                    Some((x + 4.0 + i as f32 / (points - 1) as f32 * across, y + gh - (v / top).min(1.0) * (gh - 4.0)))
                };
                for i in 1..points {
                    if let (Some(a), Some(b)) = (spot(i - 1), spot(i)) {
                        cv.line(a, b, 0.5, c);
                    }
                }
                if let Some((ex, ey)) = spot(points - 1) {
                    cv.dot(ex, ey, 1.4, c);
                }
            }
        }
        let ly = y + gh + 7.0;
        for (i, dx, dy) in [(4, 0.0, 0.0), (1, 48.0, 0.0), (0, 96.0, 0.0), (2, 0.0, 10.0), (3, 48.0, 10.0), (5, 96.0, 10.0)] {
            let (name, c, ..) = lines[i];
            let lx = x + 6.0 + dx;
            cv.dot(lx, ly + dy + 2.8, 2.1, c);
            cv.text(name, lx + 5.0, ly + dy, 7.8, c, Align::Left);
        }
    }
}

/// A colour for each kind, in the order of `Kind::ALL`.
const KIND_COLOURS: [Colour; 9] = [CORAL, SKY, SAND, ROSE, INK, rgb(0xa08a3c), SOFT, MOSS, LEAF];
/// The picture for each animal on sale.
fn stock_icon(i: usize) -> usize {
    [10, 11, 12, 13, 28, 29][i]
}
fn capital(s: &str) -> String {
    s[..1].to_uppercase() + &s[1..]
}
fn card_x(right: bool, room: f32) -> f32 {
    if right { room - CARD_W - 8.0 } else { 8.0 }
}

/// A level from 0 to 1 along a track, with its comfortable range lit.
fn bar(cv: &mut Canvas, x: f32, y: f32, w: f32, good: Option<(f64, f64)>, v: f64, fine: bool) {
    let at = |v: f64| x + 2.0 + v.clamp(0.0, 1.0) as f32 * (w - 4.0);
    cv.line((at(0.0), y), (at(1.0), y), 1.1, TRACK);
    if let Some(g) = good {
        cv.line((at(g.0), y), (at(g.1), y), 1.1, rgb(0xbfd8ce));
    }
    if good.is_some() || v > 0.005 {
        cv.line((at(0.0), y), (at(v), y), 1.1, if fine { MOSS } else { CORAL });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Where a picture point is in a 640 by 360 window, with the globe whole.
    fn on_screen(a: &App, x: f32, y: f32) -> (f32, f32) {
        ((x - CENTRE.0) * a.fit + 234.0, (y - CENTRE.1) * a.fit + 180.0)
    }
    fn click(app: &mut App, cv: &mut Canvas, x: f32, y: f32) {
        app.draw(cv, Pointer { x, y, down: true, pressed: true, wheel: 0.0 }, 3.0);
        app.draw(cv, Pointer { x, y, down: false, pressed: false, wheel: 0.0 }, 3.0);
    }

    #[test]
    fn sliders_and_buttons_respond() {
        let mut app = App::new(1);
        let mut cv = Canvas::new(640.0, 360.0);
        let left = 640.0 - PANEL_W;
        click(&mut app, &mut cv, 625.0, 48.0);
        assert!(app.sim.ctl.light > 0.95, "{}", app.sim.ctl.light);
        click(&mut app, &mut cv, left + 17.0, 48.0 + 60.0);
        assert!(app.sim.ctl.pump < 0.05);
        click(&mut app, &mut cv, left + 24.0, 20.0);
        assert_eq!(app.speed, 0.0);
        app.toggle_pause();
        assert_eq!(app.speed, 1.0);
        let algae = app.sim.algae;
        click(&mut app, &mut cv, left + 34.0, 157.0);
        assert!(app.sim.algae < algae);
        // New tank needs a second press.
        app.sim.advance(3.0);
        click(&mut app, &mut cv, left + 136.0, 157.0);
        assert!(app.sim.day > 3.0);
        click(&mut app, &mut cv, left + 136.0, 157.0);
        assert!(app.sim.day < 1.0);
    }

    #[test]
    fn reopening_restores_the_same_tank() {
        let mut app = App::new(77);
        app.sim.advance(8.0);
        let back = App::from_text(&app.to_text()).unwrap();
        assert_eq!(back.seed, 77);
        app.toggle_sound();
        let quiet = App::from_text(&app.to_text()).unwrap();
        assert!(back.sound && !quiet.sound && quiet.mix() == Mix::default());
        assert!(App::from_text(&app.to_text().replace("sound 0\n", "")).unwrap().sound);
        assert_eq!(back.sim.krill.len(), app.sim.krill.len());
        assert!(App::from_text("seed x\n").is_none());
    }

    #[test]
    fn zoom_keeps_the_point_under_the_pointer() {
        let mut app = App::new(1);
        let mut cv = Canvas::new(640.0, 360.0);
        let (x, y) = (300.0, 210.0);
        let under = |a: &App| (a.cam.0 + (x - 234.0) / a.scale(), a.cam.1 + (y - 180.0) / a.scale());
        app.draw(&mut cv, Pointer::default(), 3.0);
        let before = under(&app);
        for _ in 0..3 {
            app.draw(&mut cv, Pointer { x, y, wheel: 1.0, ..Default::default() }, 3.0);
            (0..90).for_each(|_| app.update(1.0 / 60.0));
        }
        app.draw(&mut cv, Pointer { x, y, ..Default::default() }, 3.0);
        assert_eq!(app.zoom, 4.0);
        let after = under(&app);
        assert!((before.0 - after.0).abs() < 0.6 && (before.1 - after.1).abs() < 0.6, "{before:?} {after:?}");
        // Dragging moves the view and is not a tap.
        app.cues.clear();
        let cam = app.cam;
        app.draw(&mut cv, Pointer { x, y, down: true, pressed: true, wheel: 0.0 }, 3.0);
        app.draw(&mut cv, Pointer { x: x - 40.0, y, down: true, ..Default::default() }, 3.0);
        app.draw(&mut cv, Pointer { x: x - 40.0, y, ..Default::default() }, 3.0);
        assert!((app.cam.0 - cam.0 - 10.0 / app.fit).abs() < 0.1 && app.cues.is_empty());
        // Zooming right out centres the globe again.
        app.zoom_out_fully();
        (0..120).for_each(|_| app.update(1.0 / 60.0));
        app.draw(&mut cv, Pointer::default(), 3.0);
        assert!(app.zoom == 1.0 && app.cam == CENTRE);
        // Bare glass rings; living things open a card instead.
        let bare = (0..4000).map(|i| ((i % 80) as f32 * 4.0, (i / 80) as f32 * 6.0)).find(|p| {
            let on = (p.0 - CENTRE.0).hypot(p.1 - 160.0) < 120.0;
            on && app.scene.pick(p.0, p.1, app.fit, &app.sim).is_none()
        });
        let (px, py) = bare.unwrap();
        let (px, py) = on_screen(&app, px, py);
        click(&mut app, &mut cv, px, py);
        assert!(app.cues.contains(&Cue::Glass) && app.watch.is_none());
    }

    #[test]
    fn everything_living_has_a_card() {
        let mut app = App::new(4);
        let mut cv = Canvas::new(640.0, 360.0);
        let away = Pointer { x: -1.0, y: -1.0, ..Default::default() };
        app.sim.advance(8.0);
        app.update(0.1);
        for title in ["Krill", "Beetle", "Firefly", "Fern", "Waterweed", "Moss", "Flower", "Mushroom"] {
            assert!(app.inspect_any(title), "no {title} could be picked");
            let ring = app.card(&mut cv, 468.0).unwrap();
            assert!(ring.pos[3] > 0.02 && ring.pos[3] < 0.5, "{title}: {}", ring.pos[3]);
        }
        // Clicking the card itself does not reach the glass; the cross closes it.
        app.cues.clear();
        let x = card_x(app.watch.as_ref().unwrap().right, 640.0 - PANEL_W);
        click(&mut app, &mut cv, x + 40.0, CARD_Y + 60.0);
        assert!(app.watch.is_some() && app.cues.is_empty());
        click(&mut app, &mut cv, x + CARD_W - 16.0, CARD_Y + 14.0);
        assert!(app.watch.is_none());
        // A card follows its animal, and closes with a word when it dies.
        assert!(app.inspect_any("Krill"));
        let who = app.watch.as_ref().unwrap().who;
        for _ in 0..400 {
            app.sim.advance(0.25);
            app.update(0.05);
            app.draw(&mut cv, away, 3.0);
            match &app.watch {
                Some(w) => assert_eq!(w.who, who),
                None => break,
            }
        }
        assert!(app.watch.is_none() && app.note.is_some());
    }

    #[test]
    fn pearls_buy_things_that_last() {
        let mut app = App::new(4);
        let mut cv = Canvas::new(640.0, 360.0);
        // A thriving tank earns, a paused one does not.
        app.sim.advance(1.0);
        let (had, rate) = (app.pearls, app.sim.earnings());
        (0..300).for_each(|_| app.update(0.1));
        assert!((app.pearls - had - rate).abs() < rate * 0.3, "{had} {} {rate}", app.pearls);
        app.set_speed(0.0);
        let had = app.pearls;
        app.update(1.0);
        assert_eq!(app.pearls, had);

        // Too dear: nothing happens. Then buy a pump.
        app.pearls = 39.0;
        click(&mut app, &mut cv, 640.0 - PANEL_W - 30.0, 16.0);
        assert!(app.shop);
        let (x, y) = ((468.0 - SHOP_W) / 2.0, 10.0);
        click(&mut app, &mut cv, x + 120.0, y + 16.0);
        assert!(app.tab == Tab::Supplies);
        click(&mut app, &mut cv, x + 60.0, y + 175.0);
        assert!(!app.sim.gear[0] && app.pearls == 39.0);
        app.pearls = 50.0;
        click(&mut app, &mut cv, x + 60.0, y + 175.0);
        assert!(app.sim.gear[0] && app.pearls == 10.0);
        click(&mut app, &mut cv, x + 60.0, y + 175.0);
        assert_eq!(app.pearls, 10.0);

        // Shells: choose, then find them a place.
        click(&mut app, &mut cv, x + 70.0, y + 16.0);
        click(&mut app, &mut cv, x + 60.0, y + 60.0);
        assert!(!app.shop && app.placing.is_some() && app.pearls == 10.0);
        let spots = (0..3600).map(|i| (300.0 - (i % 60) as f32 * 5.0, 285.0 - (i / 60) as f32 * 5.0));
        let spot = spots.into_iter().find(|p| app.scene.ground(p.0, p.1).is_some_and(|q| app.scene.land.fits(Item::Shells, q, None))).unwrap();
        app.aside = 0.0;
        let spot = on_screen(&app, spot.0, spot.1);
        click(&mut app, &mut cv, spot.0, spot.1);
        assert!(app.scene.land.trinkets.len() == 1 && app.pearls == 2.0 && app.placing.is_none());

        // It is all there after a save, and older saves get a purse.
        app.furnish(false);
        let text = app.to_text();
        let mut back = App::from_text(&text).unwrap();
        assert_eq!(back.to_text(), text);
        assert!(back.scene.land.trinkets.len() >= 6 && back.sim.gear == [true, false, false, false]);
        let old: String = text.lines().filter(|l| !l.starts_with("shop") && !l.starts_with("decor")).map(|l| format!("{l}\n")).collect();
        assert_eq!(App::from_text(&old).unwrap().pearls, PURSE);
        assert!(App::from_text(&text.replace("decor 0", "decor 99")).is_none());

        // Returning something gives its price back.
        assert!(back.inspect_any("Castle"));
        let had = back.pearls;
        let n = back.scene.land.trinkets.len();
        back.draw(&mut cv, Pointer { x: -1.0, y: -1.0, ..Default::default() }, 3.0);
        let w = back.watch.as_ref().unwrap();
        let (bx, by) = (card_x(w.right, 468.0) + 90.0, CARD_Y + w.tall - 15.0);
        click(&mut back, &mut cv, bx, by);
        assert!(back.pearls == had + 90.0 && back.scene.land.trinkets.len() == n - 1);
    }

    #[test]
    fn the_globe_turns() {
        let mut app = App::new(2);
        let mut cv = Canvas::new(640.0, 360.0);
        let yaw = |a: &App| a.scene.eye.yaw;
        let at = |x: f32, down, pressed| Pointer { x, y: 180.0, down, pressed, wheel: 0.0 };
        // Dragging moves the front of the globe with the pointer.
        let front = app.scene.eye.view;
        app.draw(&mut cv, at(200.0, true, true), 3.0);
        for i in 1..=10 {
            app.draw(&mut cv, at(200.0 + i as f32 * 5.0, true, false), 3.0);
            app.update(1.0 / 60.0);
        }
        let x = front.dot(app.scene.eye.right) * RS;
        assert!((40.0..70.0).contains(&x), "{x}");
        // Letting go opens nothing, and it glides to a stop.
        let was = yaw(&app);
        app.draw(&mut cv, at(250.0, false, false), 3.0);
        assert!(app.watch.is_none());
        (0..200).for_each(|_| app.update(1.0 / 60.0));
        let rest = yaw(&app);
        assert!(rest < was && was - rest < 1.5, "{was} {rest}");
        app.update(0.1);
        assert!((yaw(&app) - rest).abs() < 1e-3);
        // It is still facing that way after a save.
        let text = app.to_text();
        let back = App::from_text(&text).unwrap();
        assert!((yaw(&back) - rest).abs() < 1e-3);
        assert!(App::from_text(&text.replace("side ", "side x")).is_none());
        // Eight presses of a button go all the way round, even when paused.
        app.set_speed(0.0);
        for _ in 0..8 {
            click(&mut app, &mut cv, 468.0 - 203.0 - 12.0, 360.0 - 15.0);
            (0..240).for_each(|_| app.update(1.0 / 60.0));
        }
        assert!((yaw(&app) - rest).abs() < 0.02, "{} {rest}", yaw(&app));
        // Saved in the middle of a turn, it opens where the turn would have ended.
        app.turn(0.8);
        app.update(1.0 / 60.0);
        let mid = app.to_text();
        (0..240).for_each(|_| app.update(1.0 / 60.0));
        assert!((yaw(&App::from_text(&mid).unwrap()) - yaw(&app)).abs() < 2e-3);
        // Zoomed in, a drag looks around instead.
        app.zoom_by(1, (0.0, 0.0));
        (0..120).for_each(|_| app.update(1.0 / 60.0));
        let (was, cam) = (yaw(&app), app.cam);
        app.draw(&mut cv, at(200.0, true, true), 3.0);
        app.draw(&mut cv, at(240.0, true, false), 3.0);
        assert!(yaw(&app) == was && app.cam != cam);
    }

    #[test]
    fn animals_can_be_bought() {
        let mut app = App::new(3);
        let mut cv = Canvas::new(640.0, 360.0);
        (0..30).for_each(|_| app.update(1.0 / 60.0));
        // Everything has died, and the seal is kept as they return.
        app.sim.krill.clear();
        app.sim.bugs.clear();
        app.sim.cysts = 0.0;
        assert!(app.sim.silent());
        app.pearls = 35.0;
        let before = app.sim.totals();
        click(&mut app, &mut cv, 640.0 - PANEL_W - 30.0, 16.0);
        assert!(app.shop && app.tab == Tab::Animals);
        let (x, y) = ((468.0 - SHOP_W) / 2.0, 10.0);
        for i in 0..4 {
            click(&mut app, &mut cv, x + 35.0 + i as f32 * 49.0, y + 60.0);
        }
        assert_eq!((app.sim.krill.len(), app.sim.bugs.len(), app.pearls), (5, 12, 1.0));
        assert!(app.sim.krill.iter().all(|k| k.placed) && app.sim.bugs.iter().all(|b| b.placed) && app.changed);
        for (a, b) in before.iter().zip(app.sim.totals()) {
            assert!((a - b).abs() < 1e-9);
        }
        click(&mut app, &mut cv, x + 35.0, y + 60.0);
        assert_eq!(app.sim.krill.len(), 5, "no pearls left");
        // And back to the other page.
        click(&mut app, &mut cv, x + 70.0, y + 16.0);
        assert!(app.shop && app.tab == Tab::Decor);
    }

    #[test]
    fn treats_and_eggs_work_from_the_panel() {
        let mut app = App::new(3);
        let mut cv = Canvas::new(640.0, 360.0);
        app.sim.advance(14.4);
        (0..60).for_each(|_| app.update(1.0 / 60.0));
        app.set_speed(0.0);
        // Every kind of egg has its own button.
        app.sim.bug_eggs = [0.3, 0.3, 0.3, 0.4, 0.6];
        for (kind, dx, dy) in [(Kind::Krill, 35.0, 177.0), (Kind::Beetle, 85.0, 177.0), (Kind::Firefly, 135.0, 177.0), (Kind::Ant, 35.0, 195.0), (Kind::Spider, 85.0, 195.0), (Kind::Perch, 135.0, 195.0)] {
            let (eggs, n) = (app.sim.eggs(kind), app.sim.krill.len() + app.sim.bugs.len());
            click(&mut app, &mut cv, 468.0 + dx, dy);
            assert!(eggs > app.sim.eggs(kind) && app.sim.krill.len() + app.sim.bugs.len() > n, "{kind:?} {eggs}");
        }
        assert!(app.sim.krill.iter().all(|k| k.placed) && app.sim.bugs.iter().all(|b| b.placed));
        // Give honey from a card. Nothing here is new to the guide.
        app.found = Found { pages: !0, rare: !0 };
        app.pearls = 30.0;
        assert!(app.inspect_any("Krill"));
        let Subject::Krill(id) = app.watch.as_ref().unwrap().who else { panic!() };
        app.draw(&mut cv, Pointer { x: -1.0, y: -1.0, ..Default::default() }, 3.0);
        let mood = |a: &App| a.sim.krill.iter().find(|k| k.lifespan == id).unwrap().temper.mood;
        let was = mood(&app);
        let w = app.watch.as_ref().unwrap();
        let (bx, by) = (card_x(w.right, 468.0) + 11.0 + 26.5 + 12.0, CARD_Y + w.tall - 14.0);
        click(&mut app, &mut cv, bx, by);
        assert!(app.pearls == 26.0 && mood(&app) > was + 0.2, "{} {was} {}", app.pearls, mood(&app));
        // Buy a berry and drop it in the pond.
        app.close_card();
        app.aside = 0.0;
        app.shop = true;
        app.tab = Tab::Supplies;
        click(&mut app, &mut cv, (468.0 - SHOP_W) / 2.0 + 60.0, 10.0 + 60.0);
        assert!(app.treat == Some(Treat::Berry) && !app.shop && app.pearls == 26.0);
        let pool = app.scene.land.pool;
        let p = app.scene.picture(macroquad::math::vec3(pool.x, app.scene.land.base(pool), pool.y));
        let (x, y) = on_screen(&app, p.x, p.y);
        click(&mut app, &mut cv, x, y);
        assert_eq!(app.pearls, 24.0);
        app.close_card();
        assert!(app.treat.is_none());
    }

    #[test]
    fn the_globe_can_be_seen_through_an_animal() {
        let mut app = App::new(3);
        let mut cv = Canvas::new(640.0, 360.0);
        (0..60).for_each(|_| app.update(1.0 / 60.0));
        click(&mut app, &mut cv, 468.0 - 204.0 + 142.0, 360.0 - 18.0);
        let first = app.ride.as_ref().expect("the button opens it").id;
        assert_eq!(app.scene.rider, Some(first));
        // Pressing the view looks about. It does not tap the glass.
        app.cues.clear();
        click(&mut app, &mut cv, 230.0, 150.0);
        assert!(app.cues.is_empty() && app.watch.is_none() && app.ride.is_some());
        let f = app.draw(&mut cv, Pointer { x: -1.0, y: -1.0, ..Default::default() }, 2.0);
        assert!(f.pov.is_some() && f.krill.len() + 1 == app.sim.krill.iter().filter(|k| k.placed).count());
        // Along to the next kind, then hide, show and leave.
        let bx = 468.0 - 5.0 - 124.0;
        click(&mut app, &mut cv, bx + 28.0, 360.0 - 22.0);
        assert!(app.ride.as_ref().is_some_and(|r| r.id != first));
        click(&mut app, &mut cv, bx + 57.0, 360.0 - 22.0);
        assert!(app.bare && app.ride.is_some());
        app.toggle_bare();
        assert!(app.ride.is_some());
        click(&mut app, &mut cv, bx + 96.0, 360.0 - 22.0);
        assert!(app.ride.is_none() && app.scene.rider.is_none());
        // It opens from a card too, and ends when the animal does.
        assert!(app.inspect_any("Krill"));
        app.toggle_ride();
        let id = app.ride.as_ref().unwrap().id;
        app.sim.krill.retain(|k| k.lifespan != id);
        app.update(1.0 / 60.0);
        assert!(app.ride.is_none() && app.note.is_some());
    }

    #[test]
    fn everything_can_be_hidden() {
        let mut app = App::new(3);
        let mut cv = Canvas::new(640.0, 360.0);
        (0..60).for_each(|_| app.update(1.0 / 60.0));
        assert!(app.inspect_any("Krill"));
        click(&mut app, &mut cv, 468.0 - 24.0, 360.0 - 18.0);
        assert!(app.bare && app.watch.is_none());
        (0..90).for_each(|_| app.update(1.0 / 60.0));
        assert_eq!(app.panel_width(), 0.0);
        // Nothing hidden can be pressed: not the panel, the shop or a card.
        let (light, speed) = (app.sim.ctl.light, app.speed);
        for (x, y) in [(625.0, 48.0), (500.0, 20.0), (438.0, 16.0), (320.0, 260.0)] {
            click(&mut app, &mut cv, x, y);
        }
        assert!(app.sim.ctl.light == light && app.speed == speed && !app.shop && app.watch.is_none() && app.bare);
        // The way back works even after the button has grown faint.
        (0..300).for_each(|_| app.update(1.0 / 60.0));
        click(&mut app, &mut cv, 640.0 - 27.0, 360.0 - 15.0);
        assert!(!app.bare);
        // One click is enough with the shop or the tools open.
        click(&mut app, &mut cv, 438.0, 16.0);
        assert!(app.shop);
        click(&mut app, &mut cv, 468.0 - 24.0, 360.0 - 18.0);
        assert!(app.bare && !app.shop);
        app.toggle_bare();
        click(&mut app, &mut cv, 438.0, 36.0);
        assert!(app.tool.is_some());
        click(&mut app, &mut cv, 468.0 - 24.0, 360.0 - 18.0);
        assert!(app.bare && app.tool.is_none());
    }

    #[test]
    fn evolution_is_reported_once() {
        let mut app = App::new(3);
        app.update(0.1);
        app.note = None;
        app.sim.krill.iter_mut().for_each(|k| k.genes.warm += 3.0);
        app.update(0.1);
        assert!(app.note.as_ref().unwrap().0.contains("adapted to warmth"), "{:?}", app.note);
        app.note = None;
        app.update(0.1);
        assert!(app.note.is_none(), "{:?}", app.note);
    }

    #[test]
    fn building_tools_work() {
        let mut app = App::new(6);
        let mut cv = Canvas::new(640.0, 360.0);
        (0..60).for_each(|_| app.update(1.0 / 60.0));
        click(&mut app, &mut cv, 468.0 - 30.0, 36.0);
        assert!(app.tool == Some(Tool::Ground(Brush::Raise)));
        // Hold the brush on the pond floor: it rises, and the view stays put.
        let pool = app.scene.land.pool;
        let p = app.scene.picture(macroquad::math::vec3(pool.x, app.scene.land.base(pool), pool.y));
        let (x, y) = on_screen(&app, p.x, p.y);
        let q = app.scene.ground(p.x, p.y).unwrap();
        let (was, yaw) = (app.scene.land.base(q), app.scene.eye.yaw);
        for i in 0..90 {
            app.draw(&mut cv, Pointer { x: x + i as f32 * 0.05, y, down: true, pressed: i == 0, wheel: 0.0 }, 3.0);
            app.update(1.0 / 60.0);
        }
        app.draw(&mut cv, Pointer { x, y, ..Default::default() }, 3.0);
        let now = app.scene.land.base(q);
        assert!(now > was + 0.2 && app.scene.eye.yaw == yaw && app.stroke.is_none() && app.changed, "{was} {now}");
        // It is saved, and creatures find their way off it.
        let text = app.to_text();
        let mut back = App::from_text(&text).unwrap();
        assert_eq!(back.to_text(), text);
        assert!((back.scene.land.base(q) - now).abs() < 0.01);
        assert!(App::from_text(&text.replace("ground ", "ground zz")).is_none());
        // One press of Undo puts it back.
        let bar = 468.0 - 6.0 - BUILD_W;
        click(&mut app, &mut cv, bar + 240.0, 360.0 - 46.0);
        assert_eq!(app.scene.land.base(q), was);

        // Remove a stone, a plant and a decoration.
        app.furnish(false);
        click(&mut app, &mut cv, bar + 145.0, 360.0 - 46.0);
        assert!(app.tool == Some(Tool::Remove));
        let mut kinds = [0; 3];
        for _ in 0..60 {
            let hit = (0..70 * 70).map(|i| (4.0 + (i % 70) as f32 * 4.5, 4.0 + (i / 70) as f32 * 4.5)).find_map(|(x, y)| {
                let (what, ..) = app.scene.removable(x, y, app.fit, &app.sim)?;
                let k = match what {
                    Removal::Decor(_) => 0,
                    Removal::Stone(_) => 1,
                    Removal::Plant(_) => 2,
                };
                (kinds[k] < 3 && y < 280.0).then_some((x, y, k))
            });
            let Some((x, y, k)) = hit else { break };
            let (pearls, things) = (app.pearls, (app.scene.land.trinkets.len(), app.scene.land.stones.len(), app.scene.land.shape.cleared.len()));
            let (x, y) = on_screen(&app, x, y);
            click(&mut app, &mut cv, x, y);
            let l = &app.scene.land;
            match k {
                0 => assert!(l.trinkets.len() == things.0 - 1 && app.pearls > pearls),
                1 => assert_eq!(l.stones.len(), things.1 - 1),
                _ => assert_eq!(l.shape.cleared.len(), things.2 + 1),
            }
            kinds[k] += 1;
        }
        assert!(kinds.iter().all(|k| *k > 0), "{kinds:?}");
        let text = app.to_text();
        assert_eq!(App::from_text(&text).unwrap().to_text(), text);
        // Done, and a click is an ordinary one again.
        click(&mut app, &mut cv, 468.0 - 30.0, 36.0);
        assert!(app.tool.is_none());
    }

    #[test]
    fn creatures_move_when_the_land_does() {
        for seed in 0..8 {
            let mut app = App::new(seed);
            app.sim.day = 5.4;
            (0..60).for_each(|_| app.update(1.0 / 60.0));
            app.landscape();
            (0..600).for_each(|_| app.update(1.0 / 60.0));
            let land = &app.scene.land;
            let level = 92.0 + 0.2 * app.sim.pond as f32;
            let buried = app.sim.krill.iter().filter(|k| land.h(k.pos[0], k.pos[1]) > k.pos[2] + 0.5).count();
            let drowned = app.sim.bugs.iter().filter(|b| b.kind == crate::sim::BugKind::Beetle && land.h(b.pos[0], b.pos[1]) < level - 1.0).count();
            let sunk = app.sim.bugs.iter().filter(|b| b.kind == crate::sim::BugKind::Firefly && land.h(b.pos[0], b.pos[1]) > b.pos[2] + 1.0).count();
            assert!(buried + drowned + sunk == 0, "{seed}: {buried} {drowned} {sunk}");
        }
    }

    #[test]
    fn creatures_cope_with_furniture() {
        for seed in 0..16 {
            let mut app = App::new(seed);
            (0..60).for_each(|_| app.update(1.0 / 60.0));
            app.furnish(seed >= 8);
            (0..1200).for_each(|_| app.update(1.0 / 60.0));
            let land = &app.scene.land;
            assert!(land.trinkets.len() >= 5, "{seed}: {}", land.trinkets.len());
            let stuck = app.sim.krill.iter().filter(|k| land.h(k.pos[0], k.pos[1]) > k.pos[2]).count();
            let boxed = app.sim.bugs.iter().filter(|b| land.block_at(b.pos[0], b.pos[1]).is_some() && land.h(b.pos[0], b.pos[1]) > b.pos[2] + 1.0).count();
            for item in Item::ALL {
                let q = macroquad::math::vec2(0.3, 0.3);
                assert!(land.nearest(item, q, None).is_some_and(|p| land.fits(item, p, None)), "{seed}: {item:?}");
            }
            assert!(stuck == 0 && boxed == 0, "{seed}: {stuck} {boxed}");
            // Nobody gets caught against the furniture.
            app.sim.day = 5.4;
            (0..240).for_each(|_| app.update(1.0 / 60.0));
            let from: Vec<_> = app.sim.krill.iter().map(|k| (k.lifespan, k.pos)).collect();
            let mut far = vec![0.0f32; from.len()];
            let mut near = vec![0; from.len()];
            for _ in 0..360 {
                app.update(1.0 / 60.0);
                for (i, (id, p)) in from.iter().enumerate() {
                    if let Some(k) = app.sim.krill.iter().find(|k| k.lifespan == *id) {
                        far[i] = far[i].max((k.pos[0] - p[0]).hypot(k.pos[1] - p[1]));
                        near[i] += app.scene.land.block_at(k.pos[0], k.pos[1]).is_some() as usize;
                    } else {
                        far[i] = 99.0;
                    }
                }
            }
            let least = far.iter().copied().fold(99.0, f32::min);
            let over = near.iter().sum::<usize>() as f32 / 360.0 / from.len() as f32;
            println!("{seed}: least reach {least:.1}, share over furniture {over:.2}, longest {}", near.iter().max().unwrap());
            assert!(least > 8.0 && over < 0.35, "{seed}: {least} {over}");
        }
    }

    #[test]
    fn cards_hold_up_in_a_neglected_tank() {
        for light in [0.0, 1.0] {
            let mut app = App::new(9);
            app.sim.ctl.light = light;
            app.sim.ctl.mist = light;
            for _ in 0..120 {
                app.sim.advance(0.5);
                app.update(0.05);
                let mut who: Vec<Subject> = app.sim.krill.iter().map(|k| Subject::Krill(k.lifespan)).collect();
                who.extend(app.sim.bugs.iter().map(|b| Subject::Bug(b.lifespan)));
                who.extend([Subject::Fern(0), Subject::Weed(0), Subject::Shroom(0), Subject::Flower(0), Subject::Moss(Default::default())]);
                for s in who {
                    let c = stats::card(&app.sim, &app.scene, s).unwrap();
                    assert!(c.rows.iter().all(|r| r.fill.is_finite() && r.value.len() < if r.name == "Kind" { 17 } else { 10 }), "{s:?}");
                    assert!(wrap(c.line, 25).len() <= 2, "{}", c.line);
                }
            }
        }
    }

    #[test]
    fn draws_at_any_size() {
        for (w, h) in [(640.0, 360.0), (700.0, 500.0), (900.0, 360.0), (1280.0, 720.0)] {
            let mut app = App::new(2);
            app.sim.advance(90.0);
            let mut cv = Canvas::new(w, h);
            app.update(0.1);
            let f = app.draw(&mut cv, Pointer::default(), 3.0);
            assert!(f.half.0 > 1.0 && f.half.1 > 1.0);
            let shapes = cv.shapes(3.0);
            assert!(shapes.len() < 1200, "{}", shapes.len());
            assert!(shapes.iter().all(|s| s.rect.iter().chain(&s.shape).all(|v| v.is_finite())));
        }
    }
}
