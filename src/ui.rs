//! Panel, readings and messages. Immediate mode: each call draws a widget and
//! reports what the pointer did to it.

use crate::audio::{Cue, Mix};
use crate::canvas::*;
use crate::gfx::Frame;
use crate::scene::{Flourish, Scene, RS, VIEW_H, VIEW_W};
use crate::sim::{Mood, Sim};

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
}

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
        let mid = (room / 2.0, cv.h / 2.0);
        let off = (ptr.x - mid.0, ptr.y - mid.1);
        let on_globe = ptr.x < room && !self.over(room - 134.0, cv.h - 26.0, 134.0, 26.0);
        if ptr.wheel != 0.0 && ptr.x < room && self.wheel_rest <= 0.0 {
            self.zoom_by(if ptr.wheel > 0.0 { 1 } else { -1 }, off);
            self.wheel_rest = 0.12;
        }
        if ptr.pressed && on_globe {
            self.grab = Some(Grab { from: (ptr.x, ptr.y), cam: self.cam, moved: false });
        }
        if let Some(g) = &mut self.grab {
            let d = (ptr.x - g.from.0, ptr.y - g.from.1);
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
        let (lx, ly) = (slack(VIEW_W, mid.0), slack(VIEW_H, mid.1));
        self.cam.0 = self.cam.0.clamp(CENTRE.0 - lx, CENTRE.0 + lx);
        self.cam.1 = self.cam.1.clamp(CENTRE.1 - ly, CENTRE.1 + ly);

        self.header(cv);
        self.stage_buttons(cv, room);
        self.panel(cv, room);
        self.messages(cv);

        // The sun crosses behind the globe by day, the moon by night.
        let angle = (self.sim.day.fract() as f32 - 0.25) * std::f32::consts::TAU;
        let up = if angle.sin() >= 0.0 { 1.0 } else { -1.0 };
        let mut f = self.scene.frame(&self.sim);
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
        cv.dot(17.0, 67.0, 5.0, INK);
        cv.dot(17.0, 67.0, 3.6, c);
        cv.text_over(word, 25.0, 63.5, 10.0, c);
    }

    /// Zoom and sound, in the empty corner below the globe.
    fn stage_buttons(&mut self, cv: &mut Canvas, room: f32) {
        let (x, y) = (room - 130.0, cv.h - 23.0);
        if self.button(cv, x, y, 17.0, "\u{2212}", false, Some("Zoom out. The mouse wheel works too.")) {
            self.zoom_by(-1, (0.0, 0.0));
        }
        if self.button(cv, x + 20.0, y, 36.0, &format!("{}%", self.zoom_to * 100), false, Some("Drag to look around. Press to see it all.")) {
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
        let lines = wrap(&text, 25);
        let h = lines.len() as f32 * 11.0 + 11.0;
        let y = cv.h - h - 8.0;
        let w = lines.iter().map(|l| l.len()).max().unwrap_or(0) as f32 * 4.55 + 20.0;
        cv.card(8.0, y, w.max(60.0), h, 9.0, [CARD[0], CARD[1], CARD[2], 0.94], INK, 1.6, 0.22);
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
                    cv.line(ray(a, 3.5), ray(a, 4.3), 0.55, c);
                }
            }
            1 => {
                cv.dot(x, y, 4.2, c);
                cv.dot(x, y, 3.0, CARD);
                cv.line((x, y), (x, y - 1.9), 0.55, c);
                cv.line((x, y), (x + 1.5, y + 0.6), 0.55, c);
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
                    cv.dot(x + dx, y + dy, r - 0.8, CARD);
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
                    cv.line((x + a.0, y + a.1), (x + b.0, y + b.1), 0.65, c);
                }
                cv.line((x - 3.6, y - 0.8), (x + 3.6, y - 0.8), 0.5, c);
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
        cv.line((x + 2.4, ty), (x + w - 2.4, ty), 2.9, INK);
        cv.line((x + 2.4, ty), (x + w - 2.4, ty), 1.9, WELL);
        cv.line((x + 2.4, ty), (k, ty), 1.9, tone);
        let r = if lit { 5.4 } else { 4.8 };
        cv.dot(k, ty, r, INK);
        cv.dot(k, ty, r - 1.1, FOAM);
        cv.dot(k, ty, r - 2.6, tone);
    }

    #[allow(clippy::too_many_arguments)]
    fn button(&mut self, cv: &mut Canvas, x: f32, y: f32, w: f32, label: &str, on: bool, hint: Option<&'static str>) -> bool {
        let hot = self.over(x, y, w, 15.0) && self.dragging.is_none();
        if hot && hint.is_some() {
            self.hint = hint;
        }
        let sunk = if hot && self.ptr.down { 0.8 } else { 0.0 };
        cv.card(x, y + 1.2, w, 15.0, 5.5, INK, INK, 0.0, 0.0);
        let fill = if on { SAND } else if hot { rgb(0x37a3a5) } else { TEAL };
        cv.card(x, y + sunk, w, 15.0, 5.5, fill, INK, 1.2, 0.34);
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
        let (bx, bw, by) = (x + 48.0, 62.0, y + 3.0);
        let at = |v: f64| bx + 2.0 + v.clamp(0.0, 1.0) as f32 * (bw - 4.0);
        cv.line((bx + 2.0, by), (bx + bw - 2.0, by), 3.0, INK);
        cv.line((bx + 2.0, by), (bx + bw - 2.0, by), 2.1, WELL);
        cv.line((at(good.0), by), (at(good.1), by), 2.1, rgb(0x24566a));
        cv.line((at(0.0), by), (at(v), by), 2.1, if fine { rgb(0x5fd0bd) } else { CORAL });
        cv.line((at(0.0), by - 0.8), (at(v), by - 0.8), 0.5, [1.0, 1.0, 1.0, 0.35]);
    }

    fn panel(&mut self, cv: &mut Canvas, left: f32) {
        cv.card(left + 3.0, 5.0, PANEL_W - 8.0, cv.h - 10.0, 13.0, CARD, INK, 2.0, 0.16);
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
        self.slider(cv, 2, y + 40.0, "Heater", format!("{:.0}C", c.thermostat()), "Room temperature drifts by season. Use this to correct it.");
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
        if self.button(cv, x + half + 4.0, y, half, if sure { "Sure?" } else { "New tank" }, sure, Some("Seal a fresh tank. This one is lost.")) {
            if sure || self.sim.silent() {
                let (speed, seed, sound) = (self.resume, self.seed + 1, self.sound);
                *self = App { sound, ..App::new(seed) };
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
        self.gauge(cv, y + 11.0, "Warmth", format!("{:.0}C", s.temp), (s.temp - 5.0) / 35.0, (11.0 / 35.0, 21.0 / 35.0));
        self.gauge(cv, y + 22.0, "Soil", pct(moist), moist, (0.35, 0.82));
        self.gauge(cv, y + 33.0, "Nutrient", format!("{:.1}", s.nutrients), s.nutrients / 15.0, (0.06, 99.0));
        self.gauge(cv, y + 44.0, "Algae", format!("{:.1}", s.algae), s.algae / 50.0, (0.016, 0.6));
        self.gauge(cv, y + 55.0, "Plants", format!("{:.0}", s.plants()), s.plants() / 80.0, (0.15, 99.0));
        self.gauge(cv, y + 66.0, "Krill", format!("{}", s.krill.len()), s.krill.len() as f64 / 80.0, (0.06, 99.0));
        self.gauge(cv, y + 77.0, "Bugs", format!("{}", s.bugs.len()), s.bugs.len() as f64 / 40.0, (0.0, 99.0));
        y += 89.0;

        // The last hundred days or so: krill, algae and plants.
        let gh = 33.0;
        cv.card(x, y, w, gh + 4.0, 5.0, WELL, INK, 1.2, 0.0);
        let n = s.history.len().min(300);
        let recent = &s.history[s.history.len() - n..];
        // Few enough points to stay smooth, always ending on the latest.
        let points = n.min(64);
        if points > 1 {
            let step = (n - 1) as f32 / (points - 1) as f32;
            for (what, top, c) in [(0, 80.0, MOSS), (1, 50.0, LEAF), (2, 80.0, CORAL)] {
                let spot = |i: usize| {
                    let h = &recent[(i as f32 * step).round() as usize];
                    let v = [h.plants, h.algae, h.krill][what];
                    let across = (n as f32 / 60.0).min(1.0) * (w - 8.0);
                    (x + 4.0 + i as f32 / (points - 1) as f32 * across, y + gh - (v / top).min(1.0) * (gh - 4.0))
                };
                for i in 1..points {
                    cv.line(spot(i - 1), spot(i), 0.85, c);
                }
                let (ex, ey) = spot(points - 1);
                cv.dot(ex, ey, 1.8, c);
            }
        }
        let ly = y + gh + 8.0;
        for (i, (name, c)) in [("Krill", CORAL), ("Algae", LEAF), ("Plants", MOSS)].into_iter().enumerate() {
            let lx = x + 8.0 + i as f32 * 48.0;
            cv.dot(lx, ly + 2.9, 2.2, c);
            cv.text(name, lx + 5.0, ly, 8.0, c, Align::Left);
        }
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
        click(&mut app, &mut cv, x, y);
        assert!(app.cues.contains(&Cue::Glass));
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
