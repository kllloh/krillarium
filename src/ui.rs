//! Panel, readings and messages. Immediate mode: each call draws a widget and
//! reports what the pointer did to it.

use crate::audio::{Cue, Mix};
use crate::canvas::*;
use crate::scene::{paint_weather, Scene, VIEW_H, VIEW_W};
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
    /// Wheel movement: above zero zooms in.
    pub wheel: f32,
}

/// A press on the globe that may turn out to be a tap or a drag.
struct Grab {
    from: (i32, i32),
    cam: (f32, f32),
    moved: bool,
}

const MAX_ZOOM: i32 = 6;
const CENTRE: (f32, f32) = (VIEW_W as f32 / 2.0, VIEW_H as f32 / 2.0);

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
            cues: vec![],
            sound: true,
            zoom: 1.0,
            zoom_to: 1,
            cam: CENTRE,
            anchor: None,
            grab: None,
            wheel_rest: 0.0,
        }
    }

    /// The whole tank as text: the landscape's seed, then the ecosystem.
    pub fn to_text(&mut self) -> String {
        format!("seed {}\nsound {}\n{}", self.seed, self.sound as u8, self.sim.to_text())
    }
    pub fn from_text(text: &str) -> Option<Self> {
        let (first, rest) = text.split_once('\n')?;
        let seed = first.strip_prefix("seed ")?.parse().ok()?;
        // Saves from before there was sound go straight on to the ecosystem.
        let (sound, rest) = match rest.strip_prefix("sound ") {
            Some(r) => r.split_once('\n').map(|(on, r)| (on != "0", r))?,
            None => (true, rest),
        };
        let sim = Sim::from_text(rest)?;
        let mut app = App { sim, sound, ..App::new(seed) };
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

    fn ease_zoom(&mut self, dt: f32) {
        let goal = self.zoom_to as f32;
        self.zoom += (goal - self.zoom) * (dt * 12.0).min(1.0);
        // Settle on a whole number so that pixels end up square and even.
        if (self.zoom - goal).abs() < 0.02 {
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
    /// Two fingers are down, so this is not a tap or a drag.
    pub fn forget_press(&mut self) {
        self.grab = None;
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
        let insects = (s.bugs.len() as f32 / 12.0).min(1.0);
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
            0.40 * night * insects * (0.3 + 0.7 * summer + 0.3 * autumn),
            0.45 * (1.0 - night) * (spring + 0.4 * summer),
            0.5 * winter + 0.15 * autumn,
        ]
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

        // A pale disc behind the tank follows the time of day.
        let hour = self.sim.day.fract() as f32;
        let angle = (hour - 0.25) * std::f32::consts::TAU;
        let (mx, my) = (room / 2 - (angle.cos() * room as f32 * 0.44) as i32, cv.h / 2 - (angle.sin() * cv.h as f32 * 0.29) as i32);
        cv.disc(mx, my, 30, NIGHT);

        paint_weather(cv, room, self.scene.time, self.sim.seasons());

        let mid = (room as f32 / 2.0, cv.h as f32 / 2.0);
        let off = (ptr.x as f32 - mid.0, ptr.y as f32 - mid.1);
        let on_globe = ptr.x < room && !self.over(room - 130, cv.h - 22, 130, 22);
        if ptr.wheel != 0.0 && ptr.x < room && self.wheel_rest <= 0.0 {
            self.zoom_by(if ptr.wheel > 0.0 { 1 } else { -1 }, off);
            self.wheel_rest = 0.12;
        }
        if ptr.pressed && on_globe {
            self.grab = Some(Grab { from: (ptr.x, ptr.y), cam: self.cam, moved: false });
        }
        if let Some(g) = &mut self.grab {
            let d = ((ptr.x - g.from.0) as f32, (ptr.y - g.from.1) as f32);
            g.moved |= d.0.abs().max(d.1.abs()) > 4.0;
            if ptr.down && g.moved && self.zoom > 1.0 {
                self.cam = (g.cam.0 - d.0 / self.zoom, g.cam.1 - d.1 / self.zoom);
                self.anchor = None;
            }
            if !ptr.down {
                if !g.moved {
                    let at = (self.cam.0 + off.0 / self.zoom, self.cam.1 + off.1 / self.zoom);
                    if self.scene.tap(at.0, at.1, &mut self.sim) {
                        self.cues.extend([Cue::Glass, Cue::Plip]);
                    }
                }
                self.grab = None;
            }
        }
        // Keep the globe in view. At the widest view this centres it.
        let slack = |view: f32, half: f32| (view / 2.0 - half / self.zoom).max(0.0);
        let (lx, ly) = (slack(VIEW_W as f32, mid.0), slack(VIEW_H as f32, mid.1));
        self.cam.0 = self.cam.0.clamp(CENTRE.0 - lx, CENTRE.0 + lx);
        self.cam.1 = self.cam.1.clamp(CENTRE.1 - ly, CENTRE.1 + ly);

        self.scene.paint(&self.sim);
        self.scene.show(cv, room, mid, self.cam, self.zoom);
        self.header(cv);
        self.stage_buttons(cv, room);
        self.panel(cv, room);
        self.messages(cv);
    }

    fn header(&mut self, cv: &mut Canvas) {
        cv.text_over("KRILLARIUM", 10, 9, FOAM, 2);
        let (word, c) = match self.sim.mood() {
            Mood::Thriving => ("Thriving", LEAF),
            Mood::Stable => ("Stable", AQUA),
            Mood::Strained => ("Strained", SAND),
            Mood::Failing => ("Failing", CORAL),
            Mood::Silent => ("Silent", ROSE),
        };
        let hour = (self.sim.day.fract() * 24.0) as i32;
        let (season, n) = self.sim.calendar();
        cv.text_over(&format!("Day {}  {hour:02}:00", self.sim.day as i32 + 1), 10, 30, AQUA, 1);
        cv.text_over(&format!("{season} {n}/12"), 10, 42, FOAM, 1);
        cv.rect(9, 54, 7, 7, INK);
        cv.rect(10, 55, 5, 5, c);
        cv.text_over(word, 19, 54, c, 1);
    }

    /// Zoom and sound, in the empty corner below the globe.
    fn stage_buttons(&mut self, cv: &mut Canvas, room: i32) {
        let (x, y) = (room - 126, cv.h - 20);
        if self.button(cv, x, y, 16, "-", false, Some("Zoom out. The mouse wheel works too.")) {
            self.zoom_by(-1, (0.0, 0.0));
        }
        if self.button(cv, x + 18, y, 34, &format!("{}%", self.zoom_to * 100), false, Some("Drag to look around. Press to see it all.")) {
            self.zoom_out_fully();
        }
        if self.button(cv, x + 54, y, 16, "+", false, Some("Zoom in. The mouse wheel works too.")) {
            self.zoom_by(1, (0.0, 0.0));
        }
        let label = if self.sound { "Sound" } else { "Muted" };
        if self.button(cv, x + 76, y, 44, label, self.sound, Some("Turn the ambient sound on or off.")) {
            self.sound = !self.sound;
        }
    }

    fn messages(&mut self, cv: &mut Canvas) {
        // The empty corner below the globe's left side.
        let y = cv.h - 72;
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
                None => ("All is in balance.".into(), AQUA),
            }
        };
        // Lines may grow longer further down, where the globe curves away.
        let mut width = 14;
        let mut rest = text;
        let mut row = 0;
        while !rest.is_empty() && row < 6 {
            let first = wrap(&rest, width).remove(0);
            cv.text_over(&first, 10, y + row * 11, c, 1);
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
            if ok {
                self.cues.push(Cue::Splash);
            }
            self.say(if ok { "Algae skimmed and buried." } else { "The water is already clear." });
        }
        if self.button(cv, x + half + 4, y, half, "Prune", false, Some("Trim all plants. Clippings rot and free nutrients.")) {
            let ok = self.sim.prune();
            self.say(if ok { "Plants trimmed back." } else { "There is little left to trim." });
        }
        y += 18;
        let eggs = (self.sim.cysts / 0.06 + 1e-6) as i32;
        if self.button(cv, x, y, half, &format!("Hatch {eggs}"), false, Some("Wake up to 8 dormant krill eggs. Krill lay more as they breed.")) {
            let born = self.sim.hatch();
            if born > 0 {
                self.cues.push(Cue::Chime);
            }
            match born {
                0 => self.say("No eggs are ready."),
                1 => self.say("1 krill hatched."),
                n => self.say(format!("{n} krill hatched.")),
            }
        }
        let sure = self.confirm > 0.0;
        if self.button(cv, x + half + 4, y, half, if sure { "Sure?" } else { "New tank" }, sure, Some("Seal a fresh tank. This one is lost.")) {
            if sure || self.sim.silent() {
                let (speed, seed, sound) = (self.resume, self.seed + 1, self.sound);
                *self = App { sound, ..App::new(seed) };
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
        self.gauge(cv, y + 77, "Bugs", format!("{}", s.bugs.len()), s.bugs.len() as f64 / 40.0, (0.0, 99.0));
        y += 91;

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
        app.draw(cv, Pointer { x, y, down: true, pressed: true, wheel: 0.0 });
        app.draw(cv, Pointer { x, y, down: false, pressed: false, wheel: 0.0 });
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
        let mut cv = Canvas::new(640, 360);
        let (x, y) = (300, 210);
        let under = |a: &App| (a.cam.0 + (x as f32 - 236.0) / a.zoom, a.cam.1 + (y as f32 - 180.0) / a.zoom);
        let before = under(&app);
        for _ in 0..3 {
            app.draw(&mut cv, Pointer { x, y, wheel: 1.0, ..Default::default() });
            (0..60).for_each(|_| app.update(1.0 / 60.0));
        }
        app.draw(&mut cv, Pointer { x, y, ..Default::default() });
        assert_eq!(app.zoom, 4.0);
        let after = under(&app);
        assert!((before.0 - after.0).abs() < 0.6 && (before.1 - after.1).abs() < 0.6, "{before:?} {after:?}");
        // Dragging moves the view and is not a tap.
        app.cues.clear();
        let cam = app.cam;
        app.draw(&mut cv, Pointer { x, y, down: true, pressed: true, wheel: 0.0 });
        app.draw(&mut cv, Pointer { x: x - 40, y, down: true, ..Default::default() });
        app.draw(&mut cv, Pointer { x: x - 40, y, ..Default::default() });
        assert!((app.cam.0 - cam.0 - 10.0).abs() < 0.1 && app.cues.is_empty());
        // Zooming right out centres the globe again.
        app.zoom_out_fully();
        (0..90).for_each(|_| app.update(1.0 / 60.0));
        app.draw(&mut cv, Pointer::default());
        assert!(app.zoom == 1.0 && app.cam == CENTRE);
        click(&mut app, &mut cv, x, y);
        assert!(app.cues.contains(&Cue::Glass));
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
