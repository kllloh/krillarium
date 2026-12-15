//! Panel, readings and messages. Immediate mode: each call draws a widget and
//! reports what the pointer did to it.

use crate::canvas::*;
use crate::scene::{Scene, VIEW_H, VIEW_W};
use crate::sim::{Mood, Sim};

pub const PANEL_W: i32 = 168;
/// Real seconds per day at normal speed.
pub const DAY_SECONDS: f64 = 30.0;
const SPEEDS: [(&str, f32); 4] = [("||", 0.0), ("1x", 1.0), ("2x", 2.0), ("8x", 8.0)];

#[derive(Default, Clone, Copy)]
pub struct Pointer {
    pub x: i32,
    pub y: i32,
    pub down: bool,
    pub pressed: bool,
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
            note: Some(("The seal is set. Tap the glass to say hello.".into(), 9.0)),
            hint: None,
            confirm: 0.0,
            clock: 0.0,
            changed: false,
        }
    }

    /// The whole tank as text: the landscape's seed, then the ecosystem.
    pub fn to_text(&mut self) -> String {
        format!("seed {}\n{}", self.seed, self.sim.to_text())
    }
    pub fn from_text(text: &str) -> Option<Self> {
        let (first, rest) = text.split_once('\n')?;
        let seed = first.strip_prefix("seed ")?.parse().ok()?;
        let sim = Sim::from_text(rest)?;
        let mut app = App { sim, ..App::new(seed) };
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
        if let Some(n) = &mut self.note {
            n.1 -= dt;
            if n.1 <= 0.0 {
                self.note = None;
            }
        }
        if self.speed > 0.0 {
            self.sim.advance(dt as f64 * self.speed as f64 / DAY_SECONDS);
            // Creatures hurry a little in time-lapse, but stay watchable.
            self.scene.animate(&mut self.sim, dt * self.speed.sqrt().min(1.8), self.speed);
        }
    }

    fn over(&self, x: i32, y: i32, w: i32, h: i32) -> bool {
        let p = self.ptr;
        p.x >= x && p.y >= y && p.x < x + w && p.y < y + h
    }

    pub fn draw(&mut self, cv: &mut Canvas, ptr: Pointer) {
        self.ptr = ptr;
        self.hint = None;
        if !ptr.down {
            self.changed |= self.dragging.is_some();
            self.dragging = None;
        }
        cv.px.fill(INK);
        let room = cv.w - PANEL_W;
        let (sx, sy) = ((room - VIEW_W) / 2, (cv.h - VIEW_H) / 2);

        // A pale disc behind the tank follows the time of day.
        let hour = self.sim.day.fract() as f32;
        let angle = (hour - 0.25) * std::f32::consts::TAU;
        let (mx, my) = (room / 2 - (angle.cos() * room as f32 * 0.36) as i32, cv.h / 2 - (angle.sin() * cv.h as f32 * 0.40) as i32);
        cv.disc(mx, my, 34, NIGHT);

        self.scene.draw(&self.sim, cv, sx, sy);
        self.header(cv);
        self.panel(cv, room);
        self.messages(cv, sy);
        if ptr.pressed && ptr.x < room {
            self.scene.tap((ptr.x - sx) as f32, (ptr.y - sy) as f32, &mut self.sim);
        }
    }

    fn header(&mut self, cv: &mut Canvas) {
        cv.text_big("KRILLARIUM", 10, 9, FOAM, 2);
        let (word, c) = match self.sim.mood() {
            Mood::Thriving => ("Thriving", LEAF),
            Mood::Stable => ("Stable", AQUA),
            Mood::Strained => ("Strained", SAND),
            Mood::Failing => ("Failing", CORAL),
            Mood::Silent => ("Silent", ROSE),
        };
        let hour = (self.sim.day.fract() * 24.0) as i32;
        cv.text(&format!("Day {}  {hour:02}:00", self.sim.day as i32 + 1), 10, 30, AQUA);
        cv.rect(10, 43, 5, 5, c);
        cv.text(word, 19, 42, c);
    }

    fn messages(&mut self, cv: &mut Canvas, sy: i32) {
        // The empty corner under the tank's left edge.
        let y = (sy + VIEW_H - 66).min(cv.h - 66);
        let silent = self.sim.silent();
        let (text, c) = if let Some(h) = self.hint {
            (h.to_string(), AQUA)
        } else if silent {
            ("The pond has fallen silent. Press New tank to begin again.".into(), CORAL)
        } else if let Some((n, _)) = &self.note {
            (n.clone(), FOAM)
        } else {
            let tips = self.sim.advice();
            match tips.get((self.clock / 5.0) as usize % tips.len().max(1)) {
                Some(t) => (t.to_string(), CORAL),
                None => ("All is in balance.".into(), TEAL),
            }
        };
        // Lines may grow longer further down, where the tank edge falls away.
        let mut width = 14;
        let mut rest = text;
        let mut row = 0;
        while !rest.is_empty() && row < 6 {
            let first = wrap(&rest, width).remove(0);
            cv.text(&first, 10, y + row * 11, c);
            rest = rest[first.len()..].trim_start().to_string();
            width += 3;
            row += 1;
        }
    }

    fn slider(&mut self, cv: &mut Canvas, id: usize, y: i32, name: &str, value: String, hint: &'static str) {
        let (x, w) = (cv.w - PANEL_W + 10, PANEL_W - 20);
        let mut v = [
            self.sim.ctl.light,
            self.sim.ctl.day_len,
            self.sim.ctl.heat,
            self.sim.ctl.pump,
            self.sim.ctl.mist,
            self.sim.ctl.minerals,
        ][id];
        let hot = self.over(x - 5, y - 1, w + 10, 20);
        if hot && self.ptr.pressed {
            self.dragging = Some(id);
        }
        let held = self.dragging == Some(id);
        if held {
            v = ((self.ptr.x - x - 2) as f64 / (w - 5) as f64).clamp(0.0, 1.0);
            let c = &mut self.sim.ctl;
            *[&mut c.light, &mut c.day_len, &mut c.heat, &mut c.pump, &mut c.mist, &mut c.minerals][id] = v;
        }
        if held || (hot && self.dragging.is_none()) {
            self.hint = Some(hint);
        }
        let lit = held || hot;
        cv.text(name, x, y, if lit { FOAM } else { AQUA });
        cv.text_right(&value, x + w, y, FOAM);
        let k = (v * (w - 5) as f64) as i32;
        cv.rect(x, y + 12, w, 2, DEEP);
        cv.rect(x, y + 12, k + 2, 2, AQUA);
        cv.rect(x + k, y + 9, 5, 8, if lit { FOAM } else { AQUA });
        cv.rect(x + k + 1, y + 10, 3, 6, if held { FOAM } else { TEAL });
    }

    fn button(&mut self, cv: &mut Canvas, x: i32, y: i32, w: i32, label: &str, on: bool, hint: Option<&'static str>) -> bool {
        let hot = self.over(x, y, w, 15) && self.dragging.is_none();
        if hot && hint.is_some() {
            self.hint = hint;
        }
        cv.rect(x, y, w, 15, if on { TEAL } else if hot { DEEP } else { NIGHT });
        cv.frame(x, y, w, 15, if hot || on { AQUA } else { TEAL });
        cv.text_mid(label, x + w / 2, y + 4, if hot || on { FOAM } else { AQUA });
        let hit = hot && self.ptr.pressed;
        self.changed |= hit;
        hit
    }

    /// A reading with its comfortable range marked underneath.
    fn gauge(&self, cv: &mut Canvas, y: i32, name: &str, value: String, v: f64, good: (f64, f64)) {
        let (x, w) = (cv.w - PANEL_W + 10, PANEL_W - 20);
        let fine = v >= good.0 - 0.005 && v <= good.1 + 0.005;
        let c = if fine { AQUA } else { CORAL };
        cv.text(name, x, y, if fine { AQUA } else { CORAL });
        cv.text_right(&value, x + w, y, if fine { FOAM } else { CORAL });
        let (bx, bw) = (x + 52, 58);
        cv.rect(bx, y + 1, bw, 4, DEEP);
        cv.rect(bx, y + 1, (v.clamp(0.0, 1.0) * bw as f64) as i32, 4, c);
        let a = bx + (good.0 * bw as f64) as i32;
        let b = bx + (good.1.min(1.0) * bw as f64) as i32;
        cv.rect(a, y + 6, (b - a).max(1), 1, MOSS);
    }

    fn panel(&mut self, cv: &mut Canvas, left: i32) {
        cv.rect(left, 0, PANEL_W, cv.h, INK);
        cv.rect(left, 0, 1, cv.h, DEEP);
        let x = left + 10;
        let w = PANEL_W - 20;
        // Spread out a little when there is height to spare.
        let mut y = 8 + ((cv.h - 360) / 2).clamp(0, 60);

        for (i, (label, s)) in SPEEDS.iter().enumerate() {
            if self.button(cv, x + i as i32 * 38, y, 34, label, self.speed == *s, Some("Pause or speed up time.")) {
                self.set_speed(*s);
            }
        }
        y += 23;

        let c = self.sim.ctl;
        let pct = |v: f64| format!("{:.0}%", v * 100.0);
        self.slider(cv, 0, y, "Light", pct(c.light), "Feeds plants and algae. Too much scorches moss.");
        self.slider(cv, 1, y + 20, "Day length", format!("{:.0} h", c.hours()), "Hours of lamp each day. Plants use oxygen at night.");
        self.slider(cv, 2, y + 40, "Heater", format!("{:.0}C", c.thermostat()), "Room temperature drifts by season. Use this to correct it.");
        self.slider(cv, 3, y + 60, "Air pump", pct(c.pump), "Mixes oxygen from the air into the pond.");
        self.slider(cv, 4, y + 80, "Mist", pct(c.mist), "Lifts pond water onto the soil. The pond drops as it rises.");
        self.slider(cv, 5, y + 100, "Minerals", pct(c.minerals), "Releases nutrients from stone. Feeds plants, and blooms.");
        y += 124;

        let half = (w - 4) / 2;
        if self.button(cv, x, y, half, "Skim algae", false, Some("Scoop out a third of the algae and bury it on land.")) {
            let ok = self.sim.skim();
            self.say(if ok { "Algae skimmed and buried." } else { "The water is already clear." });
        }
        if self.button(cv, x + half + 4, y, half, "Prune", false, Some("Trim all plants. Clippings rot and free nutrients.")) {
            let ok = self.sim.prune();
            self.say(if ok { "Plants trimmed back." } else { "There is little left to trim." });
        }
        y += 18;
        let eggs = (self.sim.cysts / 0.06 + 1e-6) as i32;
        if self.button(cv, x, y, half, &format!("Hatch {eggs}"), false, Some("Wake up to 8 dormant krill eggs. Krill lay more as they breed.")) {
            match self.sim.hatch() {
                0 => self.say("No eggs are ready."),
                1 => self.say("1 krill hatched."),
                n => self.say(format!("{n} krill hatched.")),
            }
        }
        let sure = self.confirm > 0.0;
        if self.button(cv, x + half + 4, y, half, if sure { "Sure?" } else { "New tank" }, sure, Some("Seal a fresh tank. This one is lost.")) {
            if sure || self.sim.silent() {
                let (speed, seed) = (self.resume, self.seed + 1);
                *self = App::new(seed);
                self.set_speed(speed);
                self.changed = true;
                return;
            }
            self.confirm = 3.0;
        }
        y += 24;

        let s = &self.sim;
        let moist = s.moisture();
        self.gauge(cv, y, "Oxygen", pct(s.oxygen()), s.oxygen(), (0.4, 99.0));
        self.gauge(cv, y + 11, "Warmth", format!("{:.0}C", s.temp), (s.temp - 5.0) / 35.0, (11.0 / 35.0, 21.0 / 35.0));
        self.gauge(cv, y + 22, "Soil", pct(moist), moist, (0.35, 0.82));
        self.gauge(cv, y + 33, "Nutrient", format!("{:.1}", s.nutrients), s.nutrients / 15.0, (0.06, 99.0));
        self.gauge(cv, y + 44, "Algae", format!("{:.1}", s.algae), s.algae / 50.0, (0.016, 0.6));
        self.gauge(cv, y + 55, "Plants", format!("{:.0}", s.plants()), s.plants() / 80.0, (0.15, 99.0));
        self.gauge(cv, y + 66, "Krill", format!("{}", s.krill.len()), s.krill.len() as f64 / 80.0, (0.06, 99.0));
        y += 80;

        // The last hundred days or so: krill, algae and plants.
        let gh = 38;
        cv.rect(x, y + gh, w, 1, DEEP);
        let n = s.history.len().min(w as usize * 2);
        let recent = &s.history[s.history.len() - n..];
        for (i, h) in recent.iter().enumerate() {
            let gx = x + if n > w as usize { i as i32 / 2 } else { i as i32 };
            for (v, top, c) in [(h.plants, 80.0, MOSS), (h.algae, 50.0, LEAF), (h.krill, 80.0, CORAL)] {
                let gy = y + gh - 1 - ((v / top).min(1.0) * (gh - 2) as f32) as i32;
                cv.set(gx, gy, c);
            }
        }
        let ly = y + gh + 4;
        let a = cv.text("Krill", x, ly, CORAL);
        let b = cv.text("Algae", a + 12, ly, LEAF);
        cv.text("Plants", b + 12, ly, MOSS);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn click(app: &mut App, cv: &mut Canvas, x: i32, y: i32) {
        app.draw(cv, Pointer { x, y, down: true, pressed: true });
        app.draw(cv, Pointer { x, y, down: false, pressed: false });
    }

    #[test]
    fn sliders_and_buttons_respond() {
        let mut app = App::new(1);
        let mut cv = Canvas::new(640, 360);
        let left = 640 - PANEL_W;
        click(&mut app, &mut cv, 628, 43);
        assert!(app.sim.ctl.light > 0.95, "{}", app.sim.ctl.light);
        click(&mut app, &mut cv, left + 13, 43 + 60);
        assert!(app.sim.ctl.pump < 0.05);
        click(&mut app, &mut cv, left + 20, 15);
        assert_eq!(app.speed, 0.0);
        app.toggle_pause();
        assert_eq!(app.speed, 1.0);
        let algae = app.sim.algae;
        click(&mut app, &mut cv, left + 30, 160);
        assert!(app.sim.algae < algae);
        // New tank needs a second press.
        app.sim.advance(3.0);
        click(&mut app, &mut cv, left + 120, 178);
        assert!(app.sim.day > 3.0);
        click(&mut app, &mut cv, left + 120, 178);
        assert!(app.sim.day < 1.0);
    }

    #[test]
    fn reopening_restores_the_same_tank() {
        let mut app = App::new(77);
        app.sim.advance(8.0);
        let back = App::from_text(&app.to_text()).unwrap();
        assert_eq!(back.seed, 77);
        assert_eq!(back.sim.krill.len(), app.sim.krill.len());
        assert!(App::from_text("seed x\n").is_none());
    }

    #[test]
    fn draws_at_any_size() {
        for (w, h) in [(640, 360), (700, 500), (900, 360), (1280, 720)] {
            let mut app = App::new(2);
            let mut cv = Canvas::new(w, h);
            app.update(0.1);
            app.draw(&mut cv, Pointer::default());
            assert!(cv.px.iter().all(|&p| (p as usize) < PALETTE.len()));
        }
    }
}
