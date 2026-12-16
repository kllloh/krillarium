//! Panel, readings and messages. Immediate mode: each call draws a widget and
//! reports what the pointer did to it.

use crate::audio::{Cue, Mix};
use crate::canvas::*;
use crate::gfx::{Eye, Frame, Look, Spark};
use crate::land::{Brush, Shape};
use crate::scene::{Flourish, Scene, RS, VIEW_H, VIEW_W, Removal};
use crate::genes::{Genes, Kind};
use crate::shop::{Item, Trinket, GEAR, MAX_TRINKETS, STOCK};
use crate::sim::{Mood, Sample, Sim};
use crate::stats::{self, Subject};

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

const CARD_W: f32 = 126.0;
const CARD_Y: f32 = 84.0;

const MAX_ZOOM: i32 = 6;
const CENTRE: (f32, f32) = (VIEW_W / 2.0, VIEW_H / 2.0);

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
    /// The shop is showing its animals.
    pub living: bool,
    /// Each kind's average traits when last reported on.
    told: Option<[Genes; 7]>,
    placing: Option<Placing>,
    /// The tool in hand, while building.
    pub tool: Option<Tool>,
    brush: usize,
    stroke: Option<Stroke>,
    /// The landscape before each of the last few changes.
    undo: Vec<Shape>,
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
            living: false,
            told: None,
            placing: None,
            tool: None,
            brush: 1,
            stroke: None,
            undo: vec![],
        }
    }

    /// The whole tank as text: the landscape's seed, then the ecosystem.
    pub fn to_text(&mut self) -> String {
        let gear: String = self.sim.gear.iter().map(|g| if *g { '1' } else { '0' }).collect();
        let mut s = format!("seed {}\nsound {}\nshop {:.3} {gear}\nside {:.3}\n", self.seed, self.sound as u8, self.pearls, (self.scene.eye.yaw + self.turning).rem_euclid(std::f32::consts::TAU));
        for t in &self.scene.land.trinkets {
            s += &format!("decor {} {} {} {}\n", t.item as u8, t.at.x, t.at.y, t.turn);
        }
        s += &self.scene.land.shape.to_text();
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
        let mut gear = [false; 4];
        while let Some((line, more)) = rest.split_once('\n') {
            let words: Vec<&str> = line.split(' ').collect();
            match words[..] {
                ["shop", pearls, owned] if owned.len() == 4 => {
                    app.pearls = pearls.parse().ok().filter(|p| (0.0..1e6).contains(p))?;
                    gear.iter_mut().zip(owned.chars()).for_each(|(g, c)| *g = c == '1');
                }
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
        self.aside += (self.watch.is_some() as u8 as f32 - self.aside) * (dt * 7.0).min(1.0);
        if let Some(n) = &mut self.note {
            n.1 -= dt;
            if n.1 <= 0.0 {
                self.note = None;
            }
        }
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
            Kind::Beetle | Kind::Firefly | Kind::Worm => s.bugs.iter().filter(|b| b.kind.kind() == k).count(),
            _ => 99,
        };
        let sim = &self.sim;
        let Some(told) = &mut self.told else {
            let mut now = [Genes::default(); 7];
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
        // Newcomers shift the average; that is not evolution.
        self.told = None;
        self.changed = true;
        self.cues.extend([Cue::Splash, Cue::Chime]);
        self.say(format!("{name} let in. As much dead matter went out, so the seal holds."));
        true
    }

    fn ease_zoom(&mut self, dt: f32) {
        let goal = self.zoom_to as f32;
        self.zoom += (goal - self.zoom) * (dt * 12.0).min(1.0);
        if (self.zoom - goal).abs() < 0.002 {
            self.zoom = goal;
        }
        if let Some((off, pic)) = self.anchor {
            self.cam = (pic.0 - off.0 / self.zoom, pic.1 - off.1 / self.zoom);
            if self.zoom == goal {
                self.anchor = None;
            }
        }
    }

    /// Zoom one step in or out, keeping the point at `off` (measured from the
    /// middle of the view) where it is.
    pub fn zoom_by(&mut self, step: i32, off: (f32, f32)) {
        let to = (self.zoom_to + step).clamp(1, MAX_ZOOM);
        if to != self.zoom_to {
            self.zoom_to = to;
            self.anchor = Some((off, (self.cam.0 + off.0 / self.zoom, self.cam.1 + off.1 / self.zoom)));
        }
    }
    pub fn zoom_out_fully(&mut self) {
        self.zoom_by(-MAX_ZOOM, (0.0, 0.0));
    }
    /// Move the view, in screen pixels.
    pub fn pan(&mut self, dx: f32, dy: f32) {
        self.cam = (self.cam.0 + dx / self.zoom, self.cam.1 + dy / self.zoom);
    }
    fn turn_to(&mut self, yaw: f32) {
        self.scene.eye = Eye::at(yaw.rem_euclid(std::f32::consts::TAU));
    }
    /// Turn the globe smoothly. Above 0 brings its right side to the front.
    pub fn turn(&mut self, by: f32) {
        self.turning = (self.turning + by).clamp(-6.0, 6.0);
    }
    /// Arrow keys turn the whole globe, or look about when it is zoomed in.
    pub fn arrows(&mut self, dx: f32, dy: f32) {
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
        self.placing = None;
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
        let Some((what, p, r)) = self.scene.removable(x, y, self.zoom, &self.sim) else {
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
    /// Put one of everything in the globe, for pictures and tests.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn furnish(&mut self) {
        for item in [Item::Castle, Item::Chest, Item::Driftwood, Item::Rocks, Item::Shells, Item::Starfish] {
            let spots = (0..60 * 60).map(|i| (300.0 - (i % 60) as f32 * 5.0, 285.0 - (i / 60) as f32 * 5.0));
            for (x, y) in spots {
                let open = |q| self.scene.land.fits(item, q, None) && self.scene.land.field(q) > 0.60;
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
        self.watch = self.scene.pick(x, y, self.zoom, &self.sim).map(|who| Watch { who, right: false, tall: 130.0, aged: false });
        let Some(w) = &mut self.watch else { return false };
        if let Some((p, _)) = self.scene.around(w.who, &self.sim) {
            // Seen whole, the globe moves aside instead.
            w.right = self.zoom_to > 1 && (self.scene.picture(p).x - self.cam.0) * self.zoom < -60.0;
            self.scene.greet(p);
        }
        true
    }
    /// Search the picture for a kind of thing and open its card.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn inspect_any(&mut self, title: &str) -> bool {
        let spots = (0..110 * 120).map(|i| ((i % 110) as f32 * 3.0, (i / 110) as f32 * 3.0));
        for (x, y) in spots {
            let found = self.scene.pick(x, y, self.zoom, &self.sim).and_then(|s| stats::card(&self.sim, &self.scene, s));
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

    /// How loud each ambient layer should be right now.
    pub fn mix(&self) -> Mix {
        if !self.sound {
            return Mix::default();
        }
        let s = &self.sim;
        let [spring, summer, autumn, winter] = s.seasons().map(|v| v as f32);
        let night = self.scene.darkness();
        let insects = (s.bugs.iter().filter(|b| b.kind.kind() != Kind::Worm).count() as f32 / 12.0).min(1.0);
        let pond = (s.pond as f32 / 80.0).min(1.2);
        let hush = if s.krill.is_empty() { 0.5 } else { 1.0 };
        let chord = |w: f32| w * 0.42 * hush;
        [
            chord(spring),
            chord(summer),
            chord(autumn),
            chord(winter),
            0.30 * pond,
            0.50 * s.ctl.pump as f32,
            0.45 * s.ctl.mist as f32,
            0.30 * night * insects,
            0.45 * (1.0 - night) * (spring + 0.4 * summer),
            0.5 * winter + 0.15 * autumn,
        ]
    }

    fn over(&self, x: f32, y: f32, w: f32, h: f32) -> bool {
        let p = self.ptr;
        p.x >= x && p.y >= y && p.x < x + w && p.y < y + h
    }

    /// Handle the pointer, lay out the panel, and say what the picture shows.
    pub fn draw(&mut self, cv: &mut Canvas, ptr: Pointer, pixels_per_point: f32) -> Frame {
        self.ptr = ptr;
        self.hint = None;
        if !ptr.down {
            self.changed |= self.dragging.is_some();
            self.dragging = None;
        }
        let room = cv.w - PANEL_W;
        let space = room / 2.0 - RS;
        let want = (CARD_W + 10.0 - space).clamp(0.0, (space - 6.0).max(0.0));
        let toward = if self.watch.as_ref().is_some_and(|w| w.right) { -1.0 } else { 1.0 };
        let mid = (room / 2.0 + want * self.aside * toward, cv.h / 2.0);
        let off = (ptr.x - mid.0, ptr.y - mid.1);
        let on_card = self.watch.as_ref().is_some_and(|w| self.over(card_x(w.right, room), CARD_Y, CARD_W, w.tall));
        let (sx, sy) = ((room - SHOP_W) / 2.0, ((cv.h - SHOP_H) / 2.0 - 25.0).max(8.0));
        let on_purse = self.over(room - 104.0, 6.0, 104.0, 40.0);
        let on_tools = self.tool.is_some() && self.over(room - BUILD_W - 8.0, cv.h - 46.0, BUILD_W + 8.0, 22.0);
        if self.shop && ptr.pressed && ptr.x < room && !on_purse && !self.over(sx, sy, SHOP_W, SHOP_H) {
            self.shop = false;
            self.ptr.pressed = false;
        }
        let ptr = self.ptr;
        let on_globe = ptr.x < room && !on_card && !self.shop && !on_purse && !on_tools && !self.over(room - 174.0, cv.h - 26.0, 174.0, 26.0);
        if ptr.wheel != 0.0 && ptr.x < room && !self.shop && self.wheel_rest <= 0.0 {
            self.zoom_by(if ptr.wheel > 0.0 { 1 } else { -1 }, off);
            self.wheel_rest = 0.12;
        }
        let aim = (self.cam.0 + off.0 / self.zoom, self.cam.1 + off.1 / self.zoom);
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
        if let Some(g) = &mut self.grab {
            let d = (ptr.x - g.from.0, ptr.y - g.from.1);
            g.moved |= d.0.abs().max(d.1.abs()) > 4.0;
            if ptr.down && g.moved && self.zoom > 1.0 {
                self.cam = (g.cam.0 - d.0 / self.zoom, g.cam.1 - d.1 / self.zoom);
                self.anchor = None;
            }
            let mut slide = 0.0;
            if ptr.down && g.moved && self.zoom_to == 1 {
                slide = (g.last - ptr.x) / (RS * self.zoom) * 1.2;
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
                    let at = (self.cam.0 + off.0 / self.zoom, self.cam.1 + off.1 / self.zoom);
                    // Something living opens its card. Anywhere else is the glass.
                    if self.placing.is_some() {
                        self.set_down(at.0, at.1);
                    } else if self.tool == Some(Tool::Remove) {
                        self.remove_at(at.0, at.1);
                    } else if self.tool.is_some() {
                        // Outside the ground there is nothing to shape.
                    } else if self.inspect(at.0, at.1) {
                        self.cues.push(Cue::Plip);
                    } else if self.scene.tap(at.0, at.1, &mut self.sim) {
                        self.cues.extend([Cue::Glass, Cue::Plip]);
                    }
                }
                self.grab = None;
            }
        }
        // Keep the globe in view. At the widest view this centres it.
        let slack = |view: f32, half: f32| (view / 2.0 - half / self.zoom).max(0.0);
        let (lx, ly) = (slack(VIEW_W, room / 2.0), slack(VIEW_H, mid.1));
        self.cam.0 = self.cam.0.clamp(CENTRE.0 - lx, CENTRE.0 + lx);
        self.cam.1 = self.cam.1.clamp(CENTRE.1 - ly, CENTRE.1 + ly);

        self.purse(cv, room);
        self.stage_buttons(cv, room);
        if self.tool.is_some() {
            self.toolbar(cv, room);
        }
        self.panel(cv, room);
        // Words always sit on top, so whatever the shop covers is left out.
        let mut ring = None;
        if self.shop {
            self.shop_window(cv, sx, sy);
        } else {
            self.header(cv);
            ring = self.card(cv, room);
        }
        if let (Some(p), true) = (self.placing, on_globe) {
            let at = (self.cam.0 + off.0 / self.zoom, self.cam.1 + off.1 / self.zoom);
            if let Some(q) = self.scene.ground(at.0, at.1) {
                // It snaps to the nearest place with room.
                let room = self.scene.land.nearest(p.item, q, p.moving);
                let (ok, q) = (room.is_some(), room.unwrap_or(q));
                let spot = macroquad::math::vec3(q.x, self.scene.land.base(q), q.y);
                let c = if ok { [0.65, 1.0, 0.45, 1.0] } else { [1.0, 0.40, 0.34, 1.0] };
                ring = Some(Spark::new(Look::Ring, spot + self.scene.eye.view * (1.05 - spot.dot(self.scene.eye.view)), p.item.info().foot * 1.1, c, 0.0, 0.62, 1.0));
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
                    ring = q.map(|(q, h)| Spark::new(Look::Ring, front(macroquad::math::vec3(q.x, h, q.y)), BRUSHES[self.brush].1, [1.0, 0.93, 0.62, 0.95], 0.0, 0.5, 1.0));
                }
                Some(Tool::Remove) => {
                    let found = self.scene.removable(aim.0, aim.1, self.zoom, &self.sim);
                    ring = found.map(|(_, p, r)| Spark::new(Look::Ring, front(p), r * 1.15, [1.0, 0.45, 0.38, 1.0], 0.0, 1.0, 1.0));
                }
                None => (),
            }
        }
        self.messages(cv);

        // The sun crosses behind the globe by day, the moon by night.
        let angle = (self.sim.day.fract() as f32 - 0.25) * std::f32::consts::TAU;
        let up = if angle.sin() >= 0.0 { 1.0 } else { -1.0 };
        let mut f = self.scene.frame(&self.sim);
        f.sparks[3].extend(ring);
        f.sun = (-angle.cos() * up * 1.32, angle.sin() * up * 1.20 - 0.42, up.max(0.0));
        f.half = (cv.w / 2.0 / self.zoom / RS, cv.h / 2.0 / self.zoom / RS);
        let x = self.cam.0 + (cv.w / 2.0 - mid.0) / self.zoom;
        f.centre = ((x - CENTRE.0) / RS, (160.0 - self.cam.1) / RS);
        f.pixel = 1.0 / (RS * self.zoom * pixels_per_point);
        f
    }

    fn header(&mut self, cv: &mut Canvas) {
        cv.text_over("Krillarium", 12.0, 12.0, 25.0, FOAM);
        let (word, c) = match self.sim.mood() {
            Mood::Thriving => ("Thriving", LEAF),
            Mood::Stable => ("Stable", AQUA),
            Mood::Strained => ("Strained", SAND),
            Mood::Failing => ("Failing", CORAL),
            Mood::Silent => ("Silent", ROSE),
        };
        let hour = (self.sim.day.fract() * 24.0) as i32;
        let (season, n) = self.sim.calendar();
        cv.text_over(&format!("Day {}, {hour:02}:00", self.sim.day as i32 + 1), 13.0, 37.0, 10.0, FOAM);
        let tone = [LEAF, SAND, CORAL, SKY][["Spring", "Summer", "Autumn", "Winter"].iter().position(|s| *s == season).unwrap_or(0)];
        cv.text_over(&format!("{season} {n}/12"), 13.0, 50.0, 10.0, tone);
        cv.dot(17.0, 67.0, 4.3, INK);
        cv.dot(17.0, 67.0, 3.6, c);
        cv.text_over(word, 25.0, 63.5, 10.0, c);
    }

    /// The open card. Returns the ring around what it describes.
    fn card(&mut self, cv: &mut Canvas, room: f32) -> Option<Spark> {
        let w = self.watch.as_mut()?;
        let found = self.scene.around(w.who, &self.sim).zip(stats::card(&self.sim, &self.scene, w.who));
        let Some(((p, size), c)) = found else {
            let what = match w.who {
                Subject::Krill(id) | Subject::Bug(id) => {
                    format!("{} {}", stats::name(id), if w.aged { "died of old age, and will feed the next ones." } else { "did not survive." })
                }
                _ => "It has died back.".into(),
            };
            self.watch = None;
            self.say(what);
            return None;
        };
        w.aged = stats::aged(&self.sim, w.who);
        let lines = wrap(c.line, 25);
        let (x, y) = (card_x(w.right, room), CARD_Y);
        let decor = if let Subject::Decor(i) = w.who { Some(i) } else { None };
        let tall = 48.0 + c.rows.len() as f32 * 11.5 + lines.len() as f32 * 10.5 + if decor.is_some() { 22.0 } else { 0.0 };
        w.tall = tall;
        cv.card(x, y, CARD_W, tall, 10.0, [CARD[0], CARD[1], CARD[2], 0.95], INK, 1.0, 0.18);
        let (l, r) = (x + 11.0, x + CARD_W - 11.0);
        // Long names are written a little smaller to clear the cross.
        let letters = (86.0 / (c.title.len() as f32 * 0.54)).min(12.5);
        cv.text(&c.title, l, y + 10.0 + (12.5 - letters) * 0.35, letters, FOAM, Align::Left);
        cv.text(&c.sub, l, y + 23.5, 8.2, AQUA, Align::Left);
        let close = self.button(cv, r - 12.0, y + 7.0, 15.0, "\u{00d7}", false, Some("Close this card. Escape works too."));
        let mut at = y + 38.0;
        for row in &c.rows {
            cv.text(row.name, l, at, 8.2, if row.fine { AQUA } else { CORAL }, Align::Left);
            cv.text(&row.value, r, at, 8.2, if row.fine { FOAM } else { CORAL }, Align::Right);
            bar(cv, l + 34.0, at + 2.9, 32.0, None, row.fill, row.fine);
            at += 11.5;
        }
        for (i, t) in lines.iter().enumerate() {
            cv.text(t, l, at + 3.0 + i as f32 * 10.5, 8.2, if c.happy { FOAM } else { CORAL }, Align::Left);
        }
        if close {
            self.watch = None;
            return None;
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
        // Drawn on the near side so that nothing covers it.
        let beat = 1.0 + 0.05 * (self.clock * 4.0).sin();
        Some(Spark::new(Look::Ring, p + self.scene.eye.view * (1.05 - p.dot(self.scene.eye.view)), size * 1.15 * beat, [1.0, 0.93, 0.62, 0.95], 0.0, 1.0, 1.0))
    }

    fn pearl(cv: &mut Canvas, x: f32, y: f32, r: f32) {
        cv.dot(x, y, r + 0.7, INK);
        cv.dot(x, y, r, rgb(0xf1dfe6));
        cv.dot(x - r * 0.22, y - r * 0.22, r * 0.62, rgb(0xfff6f4));
        cv.dot(x - r * 0.36, y - r * 0.38, r * 0.22, [1.0; 4]);
    }

    /// Pearls in hand, and the way into the shop.
    fn purse(&mut self, cv: &mut Canvas, room: f32) {
        let (x, y) = (room - 46.0, 10.0);
        let placing = self.placing.is_some();
        let label = if placing { "Cancel" } else if self.shop { "Close" } else { "Shop" };
        if self.button(cv, x, y, 38.0, label, self.shop || placing, Some("Spend pearls on animals, decorations and better gear.")) {
            self.shop = !self.shop && !placing;
            // An empty pond is the likeliest reason to come.
            self.living = self.living || self.sim.krill.is_empty();
            self.placing = None;
            self.watch = None;
            self.tool = None;
        }
        let building = self.tool.is_some();
        if self.button(cv, x, y + 18.5, 38.0, if building { "Done" } else { "Build" }, building, Some("Shape the land, or remove stones, plants and decorations.")) {
            self.tool = if building { None } else { Some(Tool::Ground(Brush::Raise)) };
            self.shop = false;
            self.placing = None;
            self.watch = None;
        }
        // The shop shows its own count.
        if !self.shop {
            let n = format!("{:.0}", self.pearls.floor());
            let left = x - 8.0 - n.len() as f32 * 6.0;
            cv.text_over(&n, left, y + 4.2, 10.5, FOAM);
            Self::pearl(cv, left - 7.5, y + 7.8, 4.4);
            let rate = self.sim.earnings();
            cv.text_over(&format!("+{rate:.0} a day"), x - 44.0, y + 19.0, 8.0, if rate > 0.0 { AQUA } else { CORAL });
        }
    }

    /// The building tools, along the bottom.
    fn toolbar(&mut self, cv: &mut Canvas, room: f32) {
        let (mut x, y) = (room - 6.0 - BUILD_W, cv.h - 42.0);
        let tools = [
            ("Raise", 36.0, Tool::Ground(Brush::Raise), "Hold on the ground to raise it. Make hills, or islands in the pond."),
            ("Lower", 38.0, Tool::Ground(Brush::Lower), "Hold on the ground to lower it. Below the waterline it floods."),
            ("Smooth", 42.0, Tool::Ground(Brush::Smooth), "Hold on the ground to soften slopes and edges."),
            ("Remove", 44.0, Tool::Remove, "Click a decoration, stone or plant to take it away."),
        ];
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
            match self.undo.pop() {
                Some(shape) => {
                    self.scene.land.shape = shape;
                    self.scene.land.resettle();
                }
                None => self.say("Nothing to undo."),
            }
        }
        if self.button(cv, x + 84.0, y, 38.0, "Reset", false, Some("Put the land, stones and plants back as they first were.")) && self.scene.land.shape != Shape::default() {
            self.keep_for_undo();
            self.scene.land.shape = Shape::default();
            self.scene.land.resettle();
            self.say("The land is as it first was. Undo brings your changes back.");
        }
    }

    fn picture_of(cv: &mut Canvas, n: usize, x: f32, y: f32) {
        match n {
            0 => {
                for i in -3..=3 {
                    let a = i as f32 * 0.36;
                    cv.line((x, y + 6.0), (x + a.sin() * 9.5, y + 6.0 - a.cos() * 11.0), 1.5, if i % 2 == 0 { CORAL } else { rgb(0xffd9c4) });
                }
            }
            1 => {
                for i in 0..5 {
                    let a = i as f32 * 1.2566 + 0.3;
                    cv.line((x, y), (x + a.sin() * 7.5, y - a.cos() * 7.5), 2.2, rgb(0xff8a4c));
                }
                cv.dot(x, y, 1.2, FOAM);
            }
            2 => {
                cv.dot(x - 2.5, y + 0.5, 6.0, rgb(0x8c9fb4));
                cv.dot(x + 5.0, y + 3.0, 4.0, rgb(0xb79aa6));
                cv.dot(x - 0.5, y + 5.0, 2.8, rgb(0xc7b08e));
            }
            3 => {
                let c = rgb(0xb98d66);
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
            10 => {
                // A krill, head to the right.
                let p = [(-8.5, 5.0), (-5.0, 1.0), (0.0, -1.5), (5.0, -1.0)];
                for (i, w) in p.windows(2).enumerate() {
                    cv.line((x + w[0].0, y + w[0].1), (x + w[1].0, y + w[1].1), 1.6 + i as f32 * 0.7, CORAL);
                }
                for i in 0..4 {
                    let lx = x - 3.0 + i as f32 * 2.5;
                    cv.line((lx, y + 1.5), (lx - 1.5, y + 5.0), 0.6, rgb(0xffb59c));
                }
                cv.line((x + 6.0, y - 2.0), (x + 9.5, y - 7.0), 0.5, rgb(0xffb59c));
                cv.dot(x + 6.0, y - 2.0, 1.5, FOAM);
                cv.dot(x + 6.4, y - 2.0, 0.8, INK);
            }
            11 | 12 => {
                let fly = n == 12;
                for i in -1..=1 {
                    let lx = x + i as f32 * 3.2;
                    cv.line((lx - 1.0, y - 6.0), (lx + 1.0, y + 6.5), 0.6, INK);
                }
                if fly {
                    cv.dot(x - 5.0, y, 5.2, [1.0, 0.95, 0.4, 0.35]);
                    cv.line((x - 5.5, y), (x - 3.0, y), 2.6, rgb(0xfff07a));
                }
                cv.line((x - 2.0, y), (x + 2.5, y), if fly { 2.9 } else { 4.6 }, if fly { rgb(0x5a4150) } else { TEAL });
                cv.line((x - 5.0, y), (x + 4.0, y), 0.4, INK);
                cv.dot(x + 6.5, y, 2.5, if fly { CORAL } else { INK });
            }
            13 => {
                let spot = |i: i32| (x - 8.5 + i as f32 * 1.7, y + (i as f32 * 0.95).sin() * 3.4);
                for i in 0..10 {
                    cv.line(spot(i), spot(i + 1), if i == 6 { 2.6 } else { 2.1 }, if i == 6 { rgb(0xf6bfa8) } else { rgb(0xe08a82) });
                }
                let (hx, hy) = spot(10);
                cv.dot(hx + 0.4, hy - 1.2, 1.0, FOAM);
                cv.dot(hx + 0.7, hy - 1.2, 0.5, INK);
            }
            _ => {
                let wall = rgb(0xf2d19e);
                for (dx, top, w) in [(-7.5, -1.0, 4.5), (3.0, -1.0, 4.5), (-3.0, -4.0, 6.0)] {
                    cv.card(x + dx, y + top, w, 8.0 - top, 0.6, wall, INK, 0.5, 0.0);
                    for i in 0..4 {
                        let t = i as f32 / 4.0;
                        let mid = x + dx + w / 2.0;
                        let half = w * 0.55 * (1.0 - t);
                        cv.line((mid - half, y + top - 0.6 - t * 5.0), (mid + half, y + top - 0.6 - t * 5.0), 0.8, if w > 5.0 { CORAL } else { TEAL });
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
        let fill = if owned { rgb(0x1d4a4c) } else if hot { rgb(0x2a6c7c) } else { rgb(0x1f4f60) };
        cv.card(x, y, w, 41.0, 6.0, fill, if hot && !owned { AQUA } else { INK }, 0.8, 0.14);
        cv.dot(x + 16.0, y + 20.5, 12.5, WELL);
        if n < 6 || n >= 10 {
            Self::picture_of(cv, n, x + 16.0, y + 20.5);
        } else {
            let (id, c) = [(3, AQUA), (2, CORAL), (0, SAND), (4, LEAF)][n - 6];
            Self::icon(cv, id, x + 16.0, y + 20.5, c);
        }
        cv.text(name, x + 33.0, y + 6.0, 9.0, FOAM, Align::Left);
        if owned {
            cv.text("Owned", x + w - 7.0, y + 6.5, 8.0, LEAF, Align::Right);
        } else {
            let t = format!("{price:.0}");
            cv.text(&t, x + w - 7.0, y + 6.0, 9.0, if rich { FOAM } else { CORAL }, Align::Right);
            Self::pearl(cv, x + w - 12.0 - t.len() as f32 * 5.0, y + 9.2, 2.9);
        }
        for (i, l) in wrap(blurb, 29).iter().enumerate() {
            cv.text(l, x + 33.0, y + 18.5 + i as f32 * 9.0, 7.4, AQUA, Align::Left);
        }
        if !hot || owned || !self.ptr.pressed {
            return false;
        }
        if !rich {
            self.say(format!("That needs {:.0} more pearls. A thriving tank earns them fastest.", (price - self.pearls).ceil()));
        }
        rich
    }

    fn shop_window(&mut self, cv: &mut Canvas, x: f32, y: f32) {
        cv.card(x, y, SHOP_W, SHOP_H, 13.0, [CARD[0], CARD[1], CARD[2], 0.97], INK, 1.2, 0.16);
        cv.text("Shop", x + 13.0, y + 11.0, 15.0, FOAM, Align::Left);
        for (i, (label, hint)) in [("Supplies", "Decorations and upgrades."), ("Animals", "Restock the globe, and see how each kind has adapted.")].into_iter().enumerate() {
            if self.button(cv, x + 62.0 + i as f32 * 59.0, y + 9.5, 55.0, label, self.living == (i == 1), Some(hint)) {
                self.living = i == 1;
                return;
            }
        }
        let n = format!("{:.0}", self.pearls.floor());
        cv.text(&n, x + SHOP_W - 13.0, y + 12.0, 12.0, FOAM, Align::Right);
        Self::pearl(cv, x + SHOP_W - 21.0 - n.len() as f32 * 6.6, y + 16.2, 4.6);
        let w = (SHOP_W - 30.0) / 2.0;
        let spot = |i: usize, top: f32| (x + 12.0 + (i % 2) as f32 * (w + 6.0), top + (i / 2) as f32 * 45.0);
        if self.living {
            return self.living_page(cv, x, y, w);
        }
        cv.text("Decorations", x + 14.0, y + 31.0, 8.6, SAND, Align::Left);
        for (i, item) in Item::ALL.into_iter().enumerate() {
            let info = item.info();
            let (tx, ty) = spot(i, y + 42.0);
            if self.tile(cv, i, tx, ty, w, info.name, info.price, info.blurb, false) {
                if self.scene.land.trinkets.len() >= MAX_TRINKETS {
                    self.say("The globe is full. Return something first.");
                } else {
                    self.placing = Some(Placing { item, moving: None });
                    self.shop = false;
                }
            }
        }
        cv.text("Upgrades", x + 14.0, y + 180.0, 8.6, SAND, Align::Left);
        for (i, (name, price, blurb)) in GEAR.into_iter().enumerate() {
            let (tx, ty) = spot(i, y + 191.0);
            if self.tile(cv, 6 + i, tx, ty, w, name, price, blurb, self.sim.gear[i]) {
                self.pearls -= price;
                self.sim.gear[i] = true;
                self.changed = true;
                self.cues.push(Cue::Chime);
                self.say(format!("{name} fitted."));
            }
        }
    }

    /// Animals for sale, and how far every kind has come from the wild.
    fn living_page(&mut self, cv: &mut Canvas, x: f32, y: f32, w: f32) {
        cv.text("Wild animals", x + 14.0, y + 31.0, 8.6, SAND, Align::Left);
        for (i, (_, _, name, price, blurb)) in STOCK.into_iter().enumerate() {
            let (tx, ty) = (x + 12.0 + (i % 2) as f32 * (w + 6.0), y + 42.0 + (i / 2) as f32 * 45.0);
            if self.tile(cv, 10 + i, tx, ty, w, name, price, blurb, false) {
                self.restock(i);
            }
        }
        cv.text("Swapped for dead matter of the same weight", x + SHOP_W - 14.0, y + 31.5, 7.4, AQUA, Align::Right);

        let top = y + 137.0;
        cv.text("How each kind has evolved", x + 14.0, top, 8.6, SAND, Align::Left);
        let cols = [x + 14.0, x + 102.0, x + 154.0, x + 214.0, x + SHOP_W - 14.0];
        for (i, k) in Kind::ALL.into_iter().enumerate() {
            let ty = top + 14.0 + i as f32 * 15.0;
            let c = [CORAL, SKY, SAND, ROSE, AQUA, MOSS, LEAF][i];
            if self.over(x, ty - 3.5, SHOP_W, 15.0) {
                self.hint = Some(k.explain());
            }
            cv.dot(cols[0] + 3.0, ty + 4.0, 2.6, c);
            cv.text(k.name(), cols[0] + 10.0, ty, 8.6, FOAM, Align::Left);
            let Some(g) = self.sim.strain(k) else {
                cv.text("None left", cols[1], ty, 8.2, CORAL, Align::Left);
                continue;
            };
            let warm = if g.warm > 1.0 { SAND } else if g.warm < -1.0 { SKY } else { AQUA };
            cv.text(&format!("Likes {:.0}C", k.best() + g.warm), cols[1], ty, 8.2, warm, Align::Left);
            for (j, (name, v)) in k.traits().into_iter().zip([g.tough, g.lean]).enumerate() {
                cv.text(&format!("{name} {:.0}%", v * 100.0), cols[2 + j], ty, 8.2, if v >= 0.2 { LEAF } else { AQUA }, Align::Left);
            }
            cv.text(&if g.age < 0.5 { "Wild".into() } else { format!("Gen {:.0}", g.age) }, cols[4], ty, 8.2, FOAM, Align::Right);
        }
        for (i, l) in wrap("Young differ a little from their parents, and those that suit the tank have more young. Change it slowly and life will follow.", 66).iter().enumerate() {
            cv.text(l, x + 14.0, top + 121.0 + i as f32 * 10.0, 7.6, AQUA, Align::Left);
        }
    }

    /// Zoom and sound, in the empty corner below the globe.
    fn stage_buttons(&mut self, cv: &mut Canvas, room: f32) {
        let (x, y) = (room - 130.0, cv.h - 23.0);
        for (dx, way, hint) in [(-40.0, -1.0f32, "Turn the globe. You can drag it too."), (-20.0, 1.0, "Turn the globe. You can drag it too.")] {
            if self.button(cv, x + dx, y, 17.0, "", false, Some(hint)) {
                self.turn(way * std::f32::consts::FRAC_PI_4);
            }
            // Three quarters of a ring, with an arrowhead at its end.
            let (mx, my) = (x + dx + 8.5, y + 7.6);
            let at = |a: f32, r: f32| (mx + way * a.sin() * r, my - a.cos() * r);
            for i in 0..9 {
                let a = |i: i32| -2.6 + i as f32 * 0.42;
                cv.line(at(a(i), 3.7), at(a(i + 1), 3.7), 0.65, FOAM);
            }
            let (tip, end) = (at(1.75, 3.9), 1.18);
            cv.line(tip, at(end, 1.9), 0.65, FOAM);
            cv.line(tip, at(end, 5.9), 0.65, FOAM);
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
    }

    /// A speech bubble in the empty corner below the globe's left side.
    fn messages(&mut self, cv: &mut Canvas) {
        let silent = self.sim.silent();
        let (text, c) = if let Some(h) = self.hint {
            (h.to_string(), AQUA)
        } else if let (Some(p), None) = (self.placing, &self.note) {
            (format!("Click a spot for the {}. It can go on land or under water.", p.item.info().name.to_lowercase()), AQUA)
        } else if let (Some(tool), None) = (self.tool, &self.note) {
            let text = match tool {
                Tool::Ground(Brush::Raise) => "Hold on the ground to raise it.",
                Tool::Ground(Brush::Lower) => "Hold on the ground to lower it.",
                Tool::Ground(Brush::Smooth) => "Hold on the ground to smooth it.",
                Tool::Remove => "Click a decoration, stone or plant to remove it.",
            };
            (text.into(), AQUA)
        } else if silent {
            ("The pond has fallen silent. Buy krill in the Shop, or press New tank.".into(), CORAL)
        } else if let Some((n, _)) = &self.note {
            (n.clone(), FOAM)
        } else {
            let tips = self.sim.advice();
            match tips.get((self.clock / 5.0) as usize % tips.len().max(1)) {
                Some(t) => (t.to_string(), CORAL),
                None => ("All is in balance.".into(), AQUA),
            }
        };
        let lines = wrap(&text, 25);
        let h = lines.len() as f32 * 11.0 + 11.0;
        let y = cv.h - h - 8.0;
        let w = lines.iter().map(|l| l.len()).max().unwrap_or(0) as f32 * 4.55 + 20.0;
        cv.card(8.0, y, w.max(60.0), h, 9.0, [CARD[0], CARD[1], CARD[2], 0.94], INK, 0.9, 0.22);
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
        let (x, w) = (cv.w - PANEL_W + 14.0, PANEL_W - 28.0);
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
        let tone = [SAND, VIOLET, CORAL, AQUA, SKY, LEAF][id];
        Self::icon(cv, id, x + 4.5, y + 3.6, tone);
        cv.text(name, x + 13.0, y, 9.0, if lit { FOAM } else { AQUA }, Align::Left);
        cv.text(&value, x + w, y, 9.0, FOAM, Align::Right);
        let ty = y + 13.0;
        let k = x + 3.0 + v as f32 * (w - 6.0);
        cv.line((x + 2.4, ty), (x + w - 2.4, ty), 2.4, INK);
        cv.line((x + 2.4, ty), (x + w - 2.4, ty), 1.9, WELL);
        cv.line((x + 2.4, ty), (k, ty), 1.9, tone);
        let r = if lit { 5.0 } else { 4.4 };
        cv.dot(k, ty, r, INK);
        cv.dot(k, ty, r - 0.6, FOAM);
        cv.dot(k, ty, r - 1.7, tone);
    }

    #[allow(clippy::too_many_arguments)]
    fn button(&mut self, cv: &mut Canvas, x: f32, y: f32, w: f32, label: &str, on: bool, hint: Option<&'static str>) -> bool {
        let hot = self.over(x, y, w, 15.0) && self.dragging.is_none();
        if hot && hint.is_some() {
            self.hint = hint;
        }
        let sunk = if hot && self.ptr.down { 0.8 } else { 0.0 };
        cv.card(x, y + 0.9, w, 15.0, 5.5, INK, INK, 0.0, 0.0);
        let fill = if on { SAND } else if hot { rgb(0x37a3a5) } else { TEAL };
        cv.card(x, y + sunk, w, 15.0, 5.5, fill, INK, 0.7, 0.34);
        cv.text(label, x + w / 2.0, y + 4.6 + sunk, 8.8, if on { INK } else { FOAM }, Align::Mid);
        let hit = hot && self.ptr.pressed;
        self.changed |= hit;
        hit
    }

    /// A reading, with its comfortable range lit along the track.
    fn gauge(&self, cv: &mut Canvas, y: f32, name: &str, value: String, v: f64, good: (f64, f64)) {
        let (x, w) = (cv.w - PANEL_W + 14.0, PANEL_W - 28.0);
        let fine = v >= good.0 - 0.005 && v <= good.1 + 0.005;
        cv.text(name, x, y, 8.4, if fine { AQUA } else { CORAL }, Align::Left);
        cv.text(&value, x + w, y, 8.4, if fine { FOAM } else { CORAL }, Align::Right);
        bar(cv, x + 48.0, y + 3.0, 62.0, Some(good), v, fine);
    }

    fn panel(&mut self, cv: &mut Canvas, left: f32) {
        cv.card(left + 3.0, 5.0, PANEL_W - 8.0, cv.h - 10.0, 13.0, CARD, INK, 1.1, 0.16);
        let x = left + 14.0;
        let w = PANEL_W - 28.0;
        // Spread out a little when there is height to spare.
        let mut y = 13.0 + ((cv.h - 360.0) / 2.0).clamp(0.0, 60.0);

        for (i, (label, s)) in SPEEDS.iter().enumerate() {
            if self.button(cv, x + i as f32 * 37.0, y, 33.0, label, self.speed == *s, Some("Pause or speed up time.")) {
                self.set_speed(*s);
            }
        }
        y += 22.0;

        let c = self.sim.ctl;
        let pct = |v: f64| format!("{:.0}%", v * 100.0);
        self.slider(cv, 0, y, "Light", pct(c.light), "Feeds plants and algae. Too much scorches moss.");
        self.slider(cv, 1, y + 20.0, "Day length", format!("{:.0} h", c.hours()), "Hours of lamp each day. Plants use oxygen at night.");
        self.slider(cv, 2, y + 40.0, "Heater", format!("{:.0}C", c.thermostat()), "How warm it is inside the glass. The lamp adds a little by day.");
        self.slider(cv, 3, y + 60.0, "Air pump", pct(c.pump), "Mixes oxygen from the air into the pond.");
        self.slider(cv, 4, y + 80.0, "Mist", pct(c.mist), "Lifts pond water onto the soil. The pond drops as it rises.");
        self.slider(cv, 5, y + 100.0, "Minerals", pct(c.minerals), "Releases nutrients from stone. Feeds plants, and blooms.");
        y += 123.0;

        let half = (w - 4.0) / 2.0;
        if self.button(cv, x, y, half, "Skim algae", false, Some("Scoop out a third of the algae and bury it on land.")) {
            let ok = self.sim.skim();
            if ok {
                self.cues.push(Cue::Splash);
            }
            if ok {
                self.scene.flourish(Flourish::Skim, &self.sim);
            }
            self.say(if ok { "Algae skimmed and buried." } else { "The water is already clear." });
        }
        if self.button(cv, x + half + 4.0, y, half, "Prune", false, Some("Trim all plants. Clippings rot and free nutrients.")) {
            let ok = self.sim.prune();
            if ok {
                self.scene.flourish(Flourish::Prune, &self.sim);
            }
            self.say(if ok { "Plants trimmed back." } else { "There is little left to trim." });
        }
        y += 19.0;
        let eggs = (self.sim.cysts / 0.06 + 1e-6) as i32;
        if self.button(cv, x, y, half, &format!("Hatch {eggs}"), false, Some("Wake up to 8 dormant krill eggs. Krill lay more as they breed.")) {
            let born = self.sim.hatch();
            if born > 0 {
                self.cues.push(Cue::Chime);
                self.scene.flourish(Flourish::Hatch, &self.sim);
            }
            match born {
                0 => self.say("No eggs are ready."),
                1 => self.say("1 krill hatched."),
                n => self.say(format!("{n} krill hatched.")),
            }
        }
        let sure = self.confirm > 0.0;
        if self.button(cv, x + half + 4.0, y, half, if sure { "Sure?" } else { "New tank" }, sure, Some("Seal a fresh tank. Your pearls and upgrades stay, and decorations are refunded.")) {
            if sure || self.sim.silent() && self.pearls < STOCK[0].3 {
                let (speed, seed, sound) = (self.resume, self.seed + 1, self.sound);
                let refund: f64 = self.scene.land.trinkets.iter().map(|t| t.item.info().price).sum();
                let (pearls, gear) = (self.pearls + refund, self.sim.gear);
                *self = App { sound, pearls, ..App::new(seed) };
                self.sim.gear = gear;
                self.set_speed(speed);
                self.changed = true;
                return;
            }
            self.confirm = 3.0;
        }
        y += 23.0;

        let s = &self.sim;
        let moist = s.moisture();
        self.gauge(cv, y, "Oxygen", pct(s.oxygen()), s.oxygen(), (0.4, 99.0));
        // The lit range is what the krill now living here like.
        let mid = (s.comfort() - 5.0) / 35.0;
        self.gauge(cv, y + 11.0, "Warmth", format!("{:.0}C", s.temp), (s.temp - 5.0) / 35.0, (mid - 5.0 / 35.0, mid + 5.0 / 35.0));
        self.gauge(cv, y + 22.0, "Soil", pct(moist), moist, (0.35, 0.82));
        self.gauge(cv, y + 33.0, "Nutrient", format!("{:.1}", s.nutrients), s.nutrients / 15.0, (0.06, 99.0));
        self.gauge(cv, y + 44.0, "Algae", format!("{:.1}", s.algae), s.algae / 50.0, (0.016, 0.6));
        self.gauge(cv, y + 55.0, "Plants", format!("{:.0}", s.plants()), s.plants() / 80.0, (0.15, 99.0));
        self.gauge(cv, y + 66.0, "Krill", format!("{}", s.krill.len()), s.krill.len() as f64 / 80.0, (0.06, 99.0));
        self.gauge(cv, y + 77.0, "Bugs", format!("{}", s.bugs.len()), s.bugs.len() as f64 / 75.0, (0.0, 99.0));
        y += 89.0;

        // The last hundred days or so of every living thing.
        let gh = 32.0;
        cv.card(x, y, w, gh + 4.0, 5.0, WELL, INK, 0.7, 0.0);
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
            ("Worms", ROSE, 30.0, |h| h.bugs.map(|b| b[2])),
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

fn card_x(right: bool, room: f32) -> f32 {
    if right { room - CARD_W - 8.0 } else { 8.0 }
}

/// A level from 0 to 1 along a track, with its comfortable range lit.
fn bar(cv: &mut Canvas, x: f32, y: f32, w: f32, good: Option<(f64, f64)>, v: f64, fine: bool) {
    let at = |v: f64| x + 2.0 + v.clamp(0.0, 1.0) as f32 * (w - 4.0);
    cv.line((at(0.0), y), (at(1.0), y), 2.6, INK);
    cv.line((at(0.0), y), (at(1.0), y), 2.1, WELL);
    if let Some(g) = good {
        cv.line((at(g.0), y), (at(g.1), y), 2.1, rgb(0x24566a));
    }
    if good.is_some() || v > 0.005 {
        cv.line((at(0.0), y), (at(v), y), 2.1, if fine { rgb(0x5fd0bd) } else { CORAL });
        cv.line((at(0.0), y - 0.8), (at(v), y - 0.8), 0.5, [1.0, 1.0, 1.0, 0.35]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        click(&mut app, &mut cv, left + 34.0, 165.0);
        assert!(app.sim.algae < algae);
        // New tank needs a second press.
        app.sim.advance(3.0);
        click(&mut app, &mut cv, left + 124.0, 184.0);
        assert!(app.sim.day > 3.0);
        click(&mut app, &mut cv, left + 124.0, 184.0);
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
        let under = |a: &App| (a.cam.0 + (x - 234.0) / a.zoom, a.cam.1 + (y - 180.0) / a.zoom);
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
        assert!((app.cam.0 - cam.0 - 10.0).abs() < 0.1 && app.cues.is_empty());
        // Zooming right out centres the globe again.
        app.zoom_out_fully();
        (0..120).for_each(|_| app.update(1.0 / 60.0));
        app.draw(&mut cv, Pointer::default(), 3.0);
        assert!(app.zoom == 1.0 && app.cam == CENTRE);
        // Bare glass rings; living things open a card instead.
        let bare = (0..4000).map(|i| ((i % 80) as f32 * 4.0, (i / 80) as f32 * 6.0)).find(|p| {
            let on = (p.0 - CENTRE.0).hypot(p.1 - 160.0) < 120.0;
            on && app.scene.pick(p.0, p.1, 1.0, &app.sim).is_none()
        });
        let (px, py) = bare.unwrap();
        click(&mut app, &mut cv, px - CENTRE.0 + 234.0, py - CENTRE.1 + 180.0);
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
        click(&mut app, &mut cv, x + 60.0, y + 210.0);
        assert!(!app.sim.gear[0] && app.pearls == 39.0);
        app.pearls = 50.0;
        click(&mut app, &mut cv, x + 60.0, y + 210.0);
        assert!(app.sim.gear[0] && app.pearls == 10.0);
        click(&mut app, &mut cv, x + 60.0, y + 210.0);
        assert_eq!(app.pearls, 10.0);

        // Shells: choose, then find them a place.
        click(&mut app, &mut cv, x + 60.0, y + 60.0);
        assert!(!app.shop && app.placing.is_some() && app.pearls == 10.0);
        let spots = (0..3600).map(|i| (300.0 - (i % 60) as f32 * 5.0, 285.0 - (i / 60) as f32 * 5.0));
        let spot = spots.into_iter().find(|p| app.scene.ground(p.0, p.1).is_some_and(|q| app.scene.land.fits(Item::Shells, q, None))).unwrap();
        app.aside = 0.0;
        click(&mut app, &mut cv, spot.0 - CENTRE.0 + 234.0, spot.1 - CENTRE.1 + 180.0);
        assert!(app.scene.land.trinkets.len() == 1 && app.pearls == 2.0 && app.placing.is_none());

        // It is all there after a save, and older saves get a purse.
        app.furnish();
        let text = app.to_text();
        let mut back = App::from_text(&text).unwrap();
        assert_eq!(back.to_text(), text);
        assert!(back.scene.land.trinkets.len() >= 6 && back.sim.gear == [true, false, false, false]);
        let old: String = text.lines().filter(|l| !l.starts_with("shop") && !l.starts_with("decor")).map(|l| format!("{l}\n")).collect();
        assert_eq!(App::from_text(&old).unwrap().pearls, PURSE);
        assert!(App::from_text(&text.replace("decor 0", "decor 9")).is_none());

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
            click(&mut app, &mut cv, 468.0 - 130.0 - 12.0, 360.0 - 15.0);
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
        assert!(app.shop && app.living);
        let (x, y) = ((468.0 - SHOP_W) / 2.0, 10.0);
        for (dx, dy) in [(60.0, 60.0), (210.0, 60.0), (60.0, 105.0), (210.0, 105.0)] {
            click(&mut app, &mut cv, x + dx, y + dy);
        }
        assert_eq!((app.sim.krill.len(), app.sim.bugs.len(), app.pearls), (5, 9, 1.0));
        assert!(app.sim.krill.iter().all(|k| k.placed) && app.sim.bugs.iter().all(|b| b.placed) && app.changed);
        for (a, b) in before.iter().zip(app.sim.totals()) {
            assert!((a - b).abs() < 1e-9);
        }
        click(&mut app, &mut cv, x + 60.0, y + 60.0);
        assert_eq!(app.sim.krill.len(), 5, "no pearls left");
        // And back to the other page.
        click(&mut app, &mut cv, x + 90.0, y + 16.0);
        assert!(app.shop && !app.living);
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
        let (x, y) = (p.x - CENTRE.0 + 234.0, p.y - CENTRE.1 + 180.0);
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
        click(&mut app, &mut cv, bar + 240.0, 360.0 - 35.0);
        assert_eq!(app.scene.land.base(q), was);

        // Remove a stone, a plant and a decoration.
        app.furnish();
        click(&mut app, &mut cv, bar + 145.0, 360.0 - 35.0);
        assert!(app.tool == Some(Tool::Remove));
        let mut kinds = [0; 3];
        for _ in 0..60 {
            let hit = (0..70 * 70).map(|i| (4.0 + (i % 70) as f32 * 4.5, 4.0 + (i / 70) as f32 * 4.5)).find_map(|(x, y)| {
                let (what, ..) = app.scene.removable(x, y, 1.0, &app.sim)?;
                let k = match what {
                    Removal::Decor(_) => 0,
                    Removal::Stone(_) => 1,
                    Removal::Plant(_) => 2,
                };
                (kinds[k] < 3 && y < 280.0).then_some((x, y, k))
            });
            let Some((x, y, k)) = hit else { break };
            let (pearls, things) = (app.pearls, (app.scene.land.trinkets.len(), app.scene.land.stones.len(), app.scene.land.shape.cleared.len()));
            click(&mut app, &mut cv, x - CENTRE.0 + 234.0, y - CENTRE.1 + 180.0);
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
        for seed in 0..12 {
            let mut app = App::new(seed);
            (0..60).for_each(|_| app.update(1.0 / 60.0));
            app.furnish();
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
                    assert!(c.rows.iter().all(|r| r.fill.is_finite() && r.value.len() < 10), "{s:?}");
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
