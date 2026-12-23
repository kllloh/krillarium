//! The layout for phones, and for tablets held upright. The globe keeps the
//! screen; a bar of large buttons opens one sheet at a time, and the globe
//! moves over so that it can still be seen.

use super::*;

/// Every sheet is this wide, which fits the narrowest phone.
const WIDE: f32 = 188.0;
/// Height of a button that a finger can hit.
pub const TALL: f32 = 20.0;
const BAR: f32 = 34.0;
const SIDE_BAR: f32 = 50.0;

/// The sheets that open from the bar.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Page {
    /// The controls.
    Care,
    /// Eggs, readings and the graph.
    Life,
}

/// Pixels per point for a window this size, and whether it needs this layout.
/// A tablet on its side gets it too, since fingers need the larger buttons.
pub fn fit(w: f32, h: f32, touch: bool) -> (f32, bool) {
    let upright = h > w * 0.95;
    if upright && w < if touch { 1100.0 } else { 620.0 } {
        // Narrow and stubby windows still have to fit a whole sheet.
        return ((w / (w / 2.1).clamp(196.0, 380.0)).min(h / 300.0), true);
    }
    if touch && w < 1500.0 {
        return ((h / 212.0).min(w / 360.0).min(2.1), true);
    }
    (0.0, false)
}

impl App {
    fn upright(cv: &Canvas) -> bool {
        cv.h > cv.w
    }
    /// The part of the window that belongs to the globe.
    pub(super) fn stage(&self, cv: &Canvas) -> [f32; 4] {
        if !self.compact {
            return [0.0, 0.0, cv.w - self.panel_width(), cv.h];
        }
        let s = self.side;
        if Self::upright(cv) {
            let top = 38.0 * s;
            [0.0, top, cv.w, (cv.h - s * (BAR + 4.0 + self.lift) - top).max(40.0)]
        } else {
            let left = SIDE_BAR * s;
            [left, 0.0, cv.w - left - s * if self.lift > 0.0 { (self.lift / 100.0).min(1.0) * (WIDE + 8.0) } else { 0.0 }, cv.h]
        }
    }
    /// Is the pointer on something drawn over the globe?
    pub(super) fn covered(&self) -> bool {
        self.covers.iter().any(|r| self.over(r[0], r[1], r[2], r[3]))
    }
    /// A sheet that takes presses meant for the globe.
    pub(super) fn cover(&mut self, cv: &mut Canvas, x: f32, y: f32, w: f32, h: f32) {
        cv.sheet(x, y, w, h, 0.975);
        self.covers.push([x - 2.0, y - 2.0, w + 4.0, h + 4.0]);
    }
    /// Where a sheet of this height goes: above the bar, or on the right.
    fn place(cv: &Canvas, tall: f32) -> (f32, f32) {
        if Self::upright(cv) { ((cv.w - WIDE) / 2.0, cv.h - BAR - 6.0 - tall) } else { (cv.w - WIDE - 6.0, ((cv.h - tall) / 2.0).max(4.0)) }
    }
    /// Draw a sheet and make room for it. Gives the inside's corner and width.
    fn sheet(&mut self, cv: &mut Canvas, tall: f32) -> (f32, f32, f32) {
        let (x, y) = Self::place(cv, tall);
        self.cover(cv, x, y, WIDE, tall);
        self.taken = if Self::upright(cv) { tall + 4.0 } else { 100.0 };
        (x + 11.0, y + 9.0, WIDE - 22.0)
    }

    /// Everything but the globe. Returns the ring round what a card is about.
    pub(super) fn pocket(&mut self, cv: &mut Canvas) -> Option<Spark> {
        self.covers.clear();
        self.taken = 0.0;
        if self.bare {
            self.show_button(cv);
            return None;
        }
        self.status(cv);
        self.bar_of_buttons(cv);
        let mut ring = None;
        if self.shop {
            self.pocket_shop(cv);
        } else if self.book {
            self.pocket_book(cv, Self::spread_out(cv));
        } else if self.watch.is_some() {
            ring = self.pocket_card(cv);
        } else if self.tool.is_some() {
            self.pocket_tools(cv);
        } else {
            match self.page {
                Some(Page::Care) => self.care(cv),
                Some(Page::Life) => self.life(cv),
                None => (),
            }
        }
        if !self.shop && !self.book {
            self.pocket_words(cv);
        }
        ring
    }

    /// The day and its mood, and the pearls with Hide.
    fn status(&mut self, cv: &mut Canvas) {
        let upright = Self::upright(cv);
        // On its side, the shop needs the room at the top.
        let shut = self.shop || self.book;
        if upright || !shut {
            self.day_card(cv);
        }
        let wide = if self.full.is_some() { 97.0 } else { 78.0 };
        let (x, y) = if upright { (cv.w - 6.0 - wide, 6.0) } else { (6.0, 178.0) };
        if shut && !upright {
            self.cover(cv, x, y, 42.0, 29.0);
        } else {
            self.cover(cv, x, y, wide, 29.0);
            if let Some(full) = self.full {
                self.full_button(cv, x + 73.0, y + 4.5, full);
            }
            if self.button(cv, x + if self.full.is_some() { 41.0 } else { 43.0 }, y + 4.5, 30.0, "Hide", false, None) {
                self.toggle_bare();
            }
        }
        let n = format!("{:.0}", self.pearls.floor());
        Self::pearl(cv, x + 10.0, y + 14.4, 3.8);
        cv.text(&n, x + 16.5, y + 10.8, (23.0 / (n.len() as f32 * 0.6)).min(10.4), TEXT, Align::Left);
    }
    /// Four corners, pointing out to fill the screen or in to leave it.
    fn full_button(&mut self, cv: &mut Canvas, x: f32, y: f32, full: bool) {
        if self.button(cv, x, y, 20.0, "", full, None) {
            self.want_full = true;
        }
        let (mx, my) = (x + 10.0, y + TALL / 2.0);
        let c = if full { CARD } else { TEXT };
        let (elbow, end) = if full { (2.0, 5.0) } else { (5.0, 2.0) };
        for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            let corner = (mx + sx * elbow, my + sy * elbow);
            cv.line(corner, (mx + sx * end, corner.1), 0.65, c);
            cv.line(corner, (corner.0, my + sy * end), 0.65, c);
        }
    }
    fn day_card(&mut self, cv: &mut Canvas) {
        let wide = if self.full.is_some() && Self::upright(cv) { 83.0 } else { 98.0 };
        self.cover(cv, 6.0, 6.0, wide, 29.0);
        let (word, c) = self.temper_of_tank();
        let hour = (self.sim.day.fract() * 24.0) as i32;
        let day = format!("Day {}, {hour:02}:00", self.sim.day as i32 + 1);
        cv.text(&day, 14.0, 11.5, ((wide - 14.0) / (day.len() as f32 * 0.52)).min(9.4), TEXT, Align::Left);
        cv.dot(16.4, 26.4, 2.4, c);
        cv.text(&format!("{word}, {}", self.sim.calendar().0.to_lowercase()), 22.0, 23.2, 8.0, SOFT, Align::Left);
    }

    /// Along the bottom of an upright screen, or down the left of a wide one.
    fn bar_of_buttons(&mut self, cv: &mut Canvas) {
        let upright = Self::upright(cv);
        let (x, y) = if upright { ((cv.w - WIDE) / 2.0, cv.h - BAR) } else { (6.0, 38.0) };
        if upright {
            self.cover(cv, x, y, WIDE, 28.0);
        } else {
            self.cover(cv, x, y, 42.0, 137.0);
        }
        let holding = self.placing.is_some() || self.treat.is_some();
        let names = ["Care", "Life", if holding { "Cancel" } else { "Shop" }, "Build", "Guide", "POV"];
        let open = [self.page == Some(Page::Care), self.page == Some(Page::Life), self.shop || holding, self.tool.is_some(), self.book, false];
        let clear = !self.shop && !self.book && self.tool.is_none() && self.watch.is_none();
        for (i, name) in names.into_iter().enumerate() {
            let on = open[i] && (clear || i > 1);
            let (bx, by) = if upright { (x + 3.0 + i as f32 * 30.5, y + 4.0) } else { (x + 4.0, y + 3.5 + i as f32 * 22.0) };
            let wide = if upright { 29.5 } else { 34.0 };
            let hit = self.button(cv, bx, by, wide, name, on, None);
            if i == 4 && self.fresh.is_some() {
                cv.dot(bx + wide - 2.0, by + 2.0, 2.4, LEAF);
            }
            if !hit {
                continue;
            }
            self.ptr.pressed = false;
            self.close_card();
            let page = self.page.take();
            match i {
                0 | 1 if !on => self.page = Some([Page::Care, Page::Life][i]),
                2 if !on => {
                    self.shop = true;
                    self.leaf = 0;
                    if self.sim.krill.is_empty() {
                        self.tab = Tab::Animals;
                    }
                }
                3 if !on => self.tool = Some(Tool::Ground(Brush::Raise)),
                4 if !on => self.toggle_book(),
                5 => {
                    self.page = page;
                    self.toggle_ride();
                }
                _ => (),
            }
        }
    }

    fn care(&mut self, cv: &mut Canvas) {
        let (x, y, w) = self.sheet(cv, 188.0);
        self.dock = (x, w);
        for (i, (label, s)) in SPEEDS.iter().enumerate() {
            if self.button(cv, x + i as f32 * 30.5, y, 28.0, label, self.speed == *s, None) {
                self.set_speed(*s);
            }
        }
        if self.button(cv, x + 124.0, y, w - 124.0, if self.sound { "Sound" } else { "Muted" }, self.sound, None) {
            self.sound = !self.sound;
        }
        self.sliders(cv, y + 27.0, 20.6);
        self.tend(cv, x, y + 151.0, w);
    }
    fn life(&mut self, cv: &mut Canvas) {
        let (x, y, w) = self.sheet(cv, 188.0);
        self.eggs(cv, x, y, w, TALL + 3.0);
        // Two columns of readings.
        let half = (w - 10.0) / 2.0;
        for (i, (name, value, _, fine)) in self.readings().into_iter().enumerate() {
            let (lx, ly) = (x + (i % 2) as f32 * (half + 10.0), y + 51.0 + (i / 2) as f32 * 11.0);
            cv.text(name, lx, ly, 8.4, if fine { SOFT } else { CORAL }, Align::Left);
            cv.text(&value, lx + half, ly, 8.4, if fine { TEXT } else { CORAL }, Align::Right);
        }
        self.graph(cv, x, y + 98.0, w, 46.0);
    }

    /// The card for an animal or plant, its readings in two columns.
    fn pocket_card(&mut self, cv: &mut Canvas) -> Option<Spark> {
        let ((p, size), c) = self.described()?;
        let who = self.watch.as_ref()?.who;
        let pet = if let Subject::Krill(id) | Subject::Bug(id) = who { Some(id) } else { None };
        let decor = if let Subject::Decor(i) = who { Some(i) } else { None };
        let lines = wrap(c.line, 40);
        let rows = c.rows.len().div_ceil(2) as f32 * 10.8;
        let tall = 40.0 + rows + lines.len() as f32 * 10.0 + if pet.or(decor.map(|_| 0.0)).is_some() { 30.0 } else { 6.0 };
        let (x, y, w) = self.sheet(cv, tall);
        cv.text(&c.title, x, y + 1.0, 12.0, TEXT, Align::Left);
        cv.text(&c.sub, x, y + 15.0, 8.2, SOFT, Align::Left);
        if self.button(cv, x + w - 18.0, y - 2.0, 20.0, "\u{00d7}", false, None) {
            self.watch = None;
            return None;
        }
        let half = (w - 12.0) / 2.0;
        let top = y + 29.0;
        for (i, r) in c.rows.iter().enumerate() {
            let (lx, ly) = (x + (i % 2) as f32 * (half + 12.0), top + (i / 2) as f32 * 10.8);
            cv.text(r.name, lx, ly, 8.2, if r.fine { SOFT } else { CORAL }, Align::Left);
            // Latin names are long.
            cv.text(&r.value, lx + half, ly, (52.0 / (r.value.len() as f32 * 0.47)).min(8.2), if r.fine { TEXT } else { CORAL }, Align::Right);
        }
        for (i, t) in lines.iter().enumerate() {
            cv.text(t, x, top + rows + 3.0 + i as f32 * 10.0, 8.2, if c.happy { TEXT } else { CORAL }, Align::Left);
        }
        let by = y + tall - 9.0 - TALL - 6.0;
        if let Some(id) = pet {
            if self.button(cv, x, by, 66.0, "See its view", false, None) {
                self.ride(id);
                return None;
            }
            for (i, t) in Treat::ALL.into_iter().enumerate() {
                let bx = x + 70.0 + i as f32 * 24.4;
                if self.button(cv, bx, by, 22.4, "", false, Some(TREAT_HINTS[i])) {
                    self.give(id, t);
                }
                Self::treat_icon(cv, t, bx + 11.2, by + TALL / 2.0 - 0.2, 0.72);
            }
        }
        if let Some(i) = decor {
            if self.button(cv, x, by, half, "Move", false, None) {
                self.placing = Some(Placing { item: self.scene.land.trinkets[i].item, moving: Some(i) });
                self.watch = None;
                return None;
            }
            if self.button(cv, x + half + 12.0, by, half, "Remove", false, None) {
                self.give_back(i);
                return None;
            }
        }
        Some(self.ring_round(p, size))
    }

    /// The building tools, in two rows.
    fn pocket_tools(&mut self, cv: &mut Canvas) {
        let (x, y, w) = self.sheet(cv, 59.0);
        let each = (w - 9.0) / 4.0;
        for (i, (name, tool)) in [("Raise", Tool::Ground(Brush::Raise)), ("Lower", Tool::Ground(Brush::Lower)), ("Smooth", Tool::Ground(Brush::Smooth)), ("Remove", Tool::Remove)].into_iter().enumerate() {
            if self.button(cv, x + i as f32 * (each + 3.0), y - 2.0, each, name, self.tool == Some(tool), None) {
                self.tool = Some(tool);
            }
        }
        for (i, name) in [BRUSHES[self.brush].0, "Undo", "Reset", "Done"].into_iter().enumerate() {
            if self.button(cv, x + i as f32 * (each + 3.0), y + 21.5, each, name, false, None) {
                match i {
                    0 => self.brush = (self.brush + 1) % BRUSHES.len(),
                    1 => self.take_back(),
                    2 => self.reset_land(),
                    _ => self.tool = None,
                }
            }
        }
    }

    /// The most room a window can have.
    fn spread_out(cv: &Canvas) -> [f32; 4] {
        if Self::upright(cv) { [(cv.w - WIDE.max((cv.w - 12.0).min(364.0))) / 2.0, 40.0, WIDE.max((cv.w - 12.0).min(364.0)), cv.h - BAR - 46.0] } else { [54.0, 6.0, cv.w - 60.0, cv.h - 12.0] }
    }
    /// The shop as a list, a page at a time.
    fn pocket_shop(&mut self, cv: &mut Canvas) {
        let [x, y, w, h] = Self::spread_out(cv);
        self.cover(cv, x, y, w, h);
        let tabs = [(Tab::Decor, "Curios", 45.0), (Tab::Supplies, "Supplies", 52.0), (Tab::Animals, "Animals", 49.0)];
        let mut tx = x + 8.0;
        for (tab, label, bw) in tabs {
            if self.button(cv, tx, y + 7.0, bw, label, self.tab == tab, None) {
                (self.tab, self.leaf) = (tab, 0);
                self.ptr.pressed = false;
            }
            tx += bw + 3.0;
        }
        if self.button(cv, x + w - 25.0, y + 7.0, 18.0, "\u{00d7}", false, None) {
            self.shop = false;
            return;
        }
        let cols = if w > 340.0 { 2 } else { 1 };
        let rows = (((h - 62.0) / 44.0) as usize).max(1);
        let tile = (w - 16.0 - (cols - 1) as f32 * 6.0) / cols as f32;
        let count = match self.tab {
            Tab::Decor => Item::ALL.len(),
            Tab::Supplies => Treat::ALL.len() + GEAR.len(),
            Tab::Animals => STOCK.len(),
        };
        let shelves = count.div_ceil(rows * cols);
        // The last page for animals is how each kind has changed.
        let pages = shelves + (self.tab == Tab::Animals) as usize;
        self.leaf = self.leaf.min(pages - 1);
        if self.leaf < shelves {
            for (n, i) in (self.leaf * rows * cols..count).take(rows * cols).enumerate() {
                let (tx, ty) = (x + 8.0 + (n % cols) as f32 * (tile + 6.0), y + 32.0 + (n / cols) as f32 * 44.0);
                self.goods(cv, i, tx, ty, tile);
            }
        } else {
            for (i, k) in Kind::ALL.into_iter().enumerate() {
                let ty = y + 36.0 + i as f32 * 16.0;
                cv.dot(x + 13.0, ty + 3.6, 2.4, [CORAL, SKY, SAND, ROSE, SOFT, MOSS, LEAF][i]);
                cv.text(k.name(), x + 20.0, ty, 8.6, TEXT, Align::Left);
                let words = self.sim.strain(k).map_or("None left".into(), |g| format!("{:.0}C, {}", k.best() + g.warm, if g.age < 0.5 { "wild".into() } else { format!("gen {:.0}", g.age) }));
                cv.text(&words, x + w - 12.0, ty, 8.2, SOFT, Align::Right);
            }
        }
        if pages > 1 {
            let by = y + h - TALL - 7.0;
            if self.button(cv, x + 8.0, by, 40.0, "\u{2039}", false, None) {
                self.leaf = (self.leaf + pages - 1) % pages;
            }
            if self.button(cv, x + w - 48.0, by, 40.0, "\u{203a}", false, None) {
                self.leaf = (self.leaf + 1) % pages;
            }
            cv.text(&format!("{} of {pages}", self.leaf + 1), x + w / 2.0, by + 7.0, 8.6, SOFT, Align::Mid);
        }
    }
    /// One thing on the shelf, and what happens when it is bought.
    fn goods(&mut self, cv: &mut Canvas, i: usize, x: f32, y: f32, w: f32) {
        match self.tab {
            Tab::Decor => {
                let item = Item::ALL[i];
                let info = item.info();
                if self.tile(cv, if i < 6 { i } else { i + 8 }, x, y, w, info.name, info.price, info.blurb, false) {
                    self.pick_out(item);
                }
            }
            Tab::Supplies if i < 4 => {
                let t = Treat::ALL[i];
                if self.tile(cv, 24 + i, x, y, w, t.name(), t.price(), &capital(t.blurb().split_once(": ").map_or("", |b| b.1)), false) {
                    self.treat = Some(t);
                    self.shop = false;
                }
            }
            Tab::Supplies => {
                let (name, price, blurb) = GEAR[i - 4];
                if self.tile(cv, 2 + i, x, y, w, name, price, blurb, self.sim.gear[i - 4]) {
                    self.fit_gear(i - 4);
                }
            }
            Tab::Animals => {
                let (_, _, name, price, blurb) = STOCK[i];
                if self.tile(cv, 10 + i, x, y, w, name, price, blurb, false) && self.restock(i) {
                    self.shop = false;
                }
            }
        }
    }

    /// Messages, under the status. Nothing is said when all is well.
    fn pocket_words(&mut self, cv: &mut Canvas) {
        let (text, c) = self.words();
        if text == QUIET {
            return;
        }
        let text = text.replace("Click", "Tap").replace("click", "tap").replace("Hold on the ground", "Press and hold the ground");
        let upright = Self::upright(cv);
        // Beside the bar, and clear of any sheet.
        let room = if upright || self.taken == 0.0 { 38.0 } else { (cv.w - WIDE - 6.0 - 54.0 - 24.0) / 4.4 };
        let lines = wrap(&text, room.min(38.0) as usize);
        let w = lines.iter().map(|l| l.len()).max().unwrap_or(0) as f32 * 4.3 + 18.0;
        let x = if upright { (cv.w - w) / 2.0 } else { 54.0 };
        let y = 40.0;
        cv.sheet(x, y, w, lines.len() as f32 * 10.5 + 9.0, 0.95);
        for (i, l) in lines.iter().enumerate() {
            cv.text(l, x + 9.0, y + 6.5 + i as f32 * 10.5, 8.4, c, Align::Left);
        }
    }

    /// The bar while seeing through an animal's eyes.
    pub(super) fn pocket_ride(&mut self, cv: &mut Canvas, title: &str, sub: &str) {
        self.covers.clear();
        self.taken = 0.0;
        self.status(cv);
        let (x, y) = ((cv.w - WIDE) / 2.0, cv.h - 56.0);
        self.cover(cv, x, y, WIDE, 50.0);
        cv.text(title, x + 11.0, y + 7.0, 10.4, TEXT, Align::Left);
        cv.text(sub, x + WIDE - 11.0, y + 8.2, (90.0 / (sub.len() as f32 * 0.485)).min(8.0), SOFT, Align::Right);
        for (i, (label, bx, w)) in [("\u{2039}", 8.0, 40.0), ("\u{203a}", 51.0, 40.0), ("Leave", 94.0, 86.0)].into_iter().enumerate() {
            if self.button(cv, x + bx, y + 24.0, w, label, i == 2, None) {
                match i {
                    0 => self.ride_next(-1),
                    1 => self.ride_next(1),
                    _ => self.leave_ride(),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn screen(css: (f32, f32)) -> (App, Canvas) {
        let (k, small) = fit(css.0, css.1, true);
        assert!(small);
        let mut app = App::new(4);
        app.sim.advance(6.0);
        app.compact = true;
        app.full = Some(false);
        let mut cv = Canvas::new(css.0 / k, css.1 / k);
        settle(&mut app, &mut cv);
        (app, cv)
    }
    fn settle(app: &mut App, cv: &mut Canvas) {
        for _ in 0..60 {
            app.update(1.0 / 60.0);
            cv.clear(cv.w, cv.h);
            app.draw(cv, Pointer { x: -9.0, y: -9.0, ..Default::default() }, 2.0);
        }
    }
    /// Tap the middle of the button with this label.
    fn tap(app: &mut App, cv: &mut Canvas, label: &str) {
        settle(app, cv);
        let (x, y) = cv.find(label).unwrap_or_else(|| panic!("no {label} on screen"));
        click(app, cv, x, y);
    }
    fn click(app: &mut App, cv: &mut Canvas, x: f32, y: f32) {
        app.draw(cv, Pointer { x, y, down: true, pressed: true, wheel: 0.0 }, 2.0);
        app.draw(cv, Pointer { x, y, ..Default::default() }, 2.0);
        settle(app, cv);
    }

    const PHONES: [(f32, f32); 8] = [(390.0, 844.0), (360.0, 640.0), (320.0, 568.0), (844.0, 390.0), (640.0, 360.0), (768.0, 1024.0), (412.0, 780.0), (1024.0, 768.0)];

    #[test]
    fn a_mouse_keeps_the_full_layout() {
        for (w, h) in [(1280.0, 720.0), (853.0, 480.0), (640.0, 360.0), (1920.0, 1080.0), (900.0, 1000.0)] {
            assert!(!fit(w, h, false).1, "{w} by {h}");
        }
        assert!(fit(420.0, 800.0, false).1 && fit(1180.0, 820.0, true).1 && !fit(1920.0, 1080.0, true).1);
    }

    #[test]
    fn everything_fits_on_every_phone() {
        for css in PHONES {
            let (mut app, mut cv) = screen(css);
            let (k, _) = fit(css.0, css.1, true);
            assert!(TALL * k > 32.0, "{css:?}: buttons are {:.0} pixels high", TALL * k);
            for step in ["Care", "Life", "Shop", "Supplies", "Animals", "\u{00d7}", "Build", "Remove", "Done"] {
                tap(&mut app, &mut cv, step);
                let spill = cv.outside();
                assert!(spill.is_none(), "{css:?} after {step}: {spill:?}");
            }
            assert!(app.tool.is_none() && !app.shop);
            // Every page of the guide, found or not.
            tap(&mut app, &mut cv, "Guide");
            for step in ["Canopy", "Middle", "Ground", "Pond", "Animals"] {
                tap(&mut app, &mut cv, step);
                assert!(cv.outside().is_none(), "{css:?} after {step}: {:?}", cv.outside());
            }
            app.spread = true;
            for pages in [0, (1 << 34) - 1] {
                app.found.pages = pages;
                for folio in 0..34 {
                    app.folio = folio;
                    cv.clear(cv.w, cv.h);
                    app.draw(&mut cv, Pointer { x: -9.0, y: -9.0, ..Default::default() }, 2.0);
                    assert!(cv.outside().is_none(), "{css:?}, page {folio}: {:?}", cv.outside());
                    // The words stop above the button.
                    if let Some((_, y)) = cv.find("Show me one") {
                        assert!(cv.lowest_above(y) < y - TALL / 2.0, "{css:?}, page {folio}");
                    }
                }
            }
            tap(&mut app, &mut cv, "Guide");
            assert!(!app.book);
            for title in ["Krill", "Ant", "Fern", "Mushroom"] {
                if app.inspect_any(title) {
                    settle(&mut app, &mut cv);
                    let spill = cv.outside();
                    assert!(spill.is_none(), "{css:?}, {title}: {spill:?}");
                    // The globe has kept some of the screen.
                    let [_, _, w, h] = app.stage(&cv);
                    assert!(w.min(h) > 85.0, "{css:?}, {title}: {w} by {h}");
                }
            }
        }
    }

    #[test]
    fn a_phone_can_do_everything() {
        for css in [(390.0, 844.0), (844.0, 390.0)] {
            let (mut app, mut cv) = screen(css);
            tap(&mut app, &mut cv, "Care");
            assert!(app.page == Some(Page::Care));
            tap(&mut app, &mut cv, "8x");
            assert_eq!(app.speed, 8.0);
            tap(&mut app, &mut cv, "||");
            // A slider follows the finger, and the globe does not turn.
            let (x, y) = cv.find("Light").unwrap();
            let yaw = app.scene.eye.yaw;
            app.draw(&mut cv, Pointer { x: x + 60.0, y: y + 10.0, down: true, pressed: true, wheel: 0.0 }, 2.0);
            app.draw(&mut cv, Pointer { x: x + 200.0, y: y + 10.0, down: true, ..Default::default() }, 2.0);
            app.draw(&mut cv, Pointer { x: x + 200.0, y: y + 10.0, ..Default::default() }, 2.0);
            assert!(app.sim.ctl.light > 0.99 && app.scene.eye.yaw == yaw);
            tap(&mut app, &mut cv, "Care");
            assert!(app.page.is_none());
            // Buy something and set it down.
            app.pearls = 200.0;
            tap(&mut app, &mut cv, "Shop");
            tap(&mut app, &mut cv, "Starfish");
            assert!(app.placing.is_some() && !app.shop);
            let [sx, sy, w, h] = app.stage(&cv);
            for i in 0..40 {
                let (x, y) = (sx + w * 0.5 + (i % 5) as f32 * 8.0 - 16.0, sy + h * (0.45 + (i / 5) as f32 * 0.05));
                app.draw(&mut cv, Pointer { x, y, down: true, pressed: true, wheel: 0.0 }, 2.0);
                app.draw(&mut cv, Pointer { x, y, ..Default::default() }, 2.0);
                if app.placing.is_none() {
                    break;
                }
            }
            assert_eq!(app.scene.land.trinkets.len(), 1, "{css:?}");
            settle(&mut app, &mut cv);
            app.close_card();
            // Look through an animal's eyes, and come back.
            tap(&mut app, &mut cv, "POV");
            assert!(app.ride.is_some() && cv.outside().is_none());
            tap(&mut app, &mut cv, "Leave");
            assert!(app.ride.is_none());
            // Full screen is asked for once per press.
            let (x, y) = cv.find("Hide").unwrap();
            click(&mut app, &mut cv, x + 27.0, y);
            assert!(app.want_full && !app.bare);
            tap(&mut app, &mut cv, "Hide");
            assert!(app.bare);
            tap(&mut app, &mut cv, "Show");
            assert!(!app.bare);
            // A drag on the glass still turns it.
            let yaw = app.scene.eye.yaw;
            let (x, y) = app.middle();
            app.draw(&mut cv, Pointer { x, y, down: true, pressed: true, wheel: 0.0 }, 2.0);
            app.draw(&mut cv, Pointer { x: x + 30.0, y, down: true, ..Default::default() }, 2.0);
            app.draw(&mut cv, Pointer { x: x + 30.0, y, ..Default::default() }, 2.0);
            assert!(app.scene.eye.yaw != yaw);
        }
    }
}
