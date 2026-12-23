//! The field guide on screen: as a window with a list beside the open page,
//! and on phones as a list that opens one page at a time.

use super::*;
use crate::gfx::Portrait;
use crate::guide::{self, Who, CHAPTERS, PAGES, PRIZES};

const LEFT: f32 = 114.0;

fn chapter_of(page: usize) -> usize {
    CHAPTERS.iter().position(|c| c.1.contains(&page)).unwrap_or(0)
}

impl App {
    /// Open the guide, at the newest page if there is one, or close it.
    pub fn toggle_book(&mut self) {
        let open = !self.book;
        if self.ride.is_some() {
            self.leave_ride();
        }
        self.bare = false;
        self.close_card();
        self.page = None;
        self.book = open;
        if open {
            self.spread = self.fresh.is_some();
            self.folio = self.fresh.take().unwrap_or(self.folio);
        }
    }
    pub fn leaf_through(&mut self, step: usize) {
        self.folio = (self.folio + PAGES.len() + step) % PAGES.len();
    }
    /// Write down what is being looked at, if it is new.
    pub(super) fn sighted(&mut self, who: Subject) {
        let Some((page, rare)) = guide::page_of(who, &self.sim, &self.scene) else { return };
        if let Some((pearls, words)) = self.found.sight(page, rare) {
            self.pearls += pearls;
            self.fresh = Some(page);
            self.folio = page;
            self.changed = true;
            self.cues.push(Cue::Chime);
            self.note = Some((words, 7.0));
        }
    }
    /// Bring one of these round to the front and open its card.
    fn show_me(&mut self, page: usize) {
        use std::f32::consts::{FRAC_PI_4, PI, TAU};
        let all = guide::here(page, &self.sim, &self.scene);
        if all.is_empty() {
            return;
        }
        let who = all[(self.clock * 7.0) as usize % all.len()].0;
        let Some((p, _)) = self.scene.around(who, &self.sim) else { return };
        self.close_card();
        self.zoom_out_fully();
        self.turning = (FRAC_PI_4 - p.z.atan2(p.x) - self.scene.eye.yaw + PI).rem_euclid(TAU) - PI;
        self.watch = Some(Watch { who, right: false, tall: 130.0, aged: false });
        self.scene.greet(p);
        self.sighted(who);
    }

    /// The picture on a page. The graphics card draws the plant or animal
    /// itself, over the backing put down here.
    fn plate(&mut self, cv: &mut Canvas, x: f32, y: f32, w: f32, h: f32) {
        let page = self.folio;
        let known = self.found.has(page);
        cv.card(x, y, w, h, 6.0, rgb(if known { 0xeaf0ee } else { 0xf1f4f4 }), INK, 0.0, 0.0);
        let looks = guide::looks(page, self.found.has_rare(page));
        let coat = looks.get((self.clock / 2.6) as usize % looks.len().max(1)).copied();
        self.portrait = Some(Portrait { page, coat, known, rect: [x, y, w, h], time: self.clock });
    }
    /// The words on a page. Gives where they end.
    fn entry(&mut self, cv: &mut Canvas, x: f32, y: f32, w: f32) -> f32 {
        let (i, n) = (self.folio, (w / 4.05) as usize);
        let p = &PAGES[i];
        let known = self.found.has(i);
        let (title, sub) = if known { (p.name, p.latin) } else { ("Not found yet", CHAPTERS[chapter_of(i)].0) };
        cv.text(title, x, y, (w / (title.len() as f32 * 0.56)).min(11.4), TEXT, Align::Left);
        cv.text(sub, x, y + 13.5, 8.2, SOFT, Align::Left);
        let mut at = y + 27.0;
        let mut say = |s: &str, c: Colour| {
            for l in wrap(s, n) {
                cv.text(&l, x, at, 8.0, c, Align::Left);
                at += 9.6;
            }
            at += 2.4;
        };
        let here = guide::here(i, &self.sim, &self.scene);
        if known {
            say(p.home, MOSS);
            say(p.note, TEXT);
        } else {
            say(p.clue, TEXT);
            say(
                &match (here.len(), matches!(p.who, Who::Animal(_))) {
                    (0, true) => "None here just now. More may hatch.".into(),
                    (0, false) => "None here just now. Another tank may grow it.".into(),
                    (1, _) => "There is one in your globe now.".into(),
                    (n, _) => format!("There are {n} in your globe now."),
                },
                SOFT,
            );
        }
        if let Some(form) = guide::rare_form(i).filter(|_| known) {
            if self.found.has_rare(i) {
                say(&format!("Rare form found: {form}."), LEAF);
            } else if here.iter().any(|h| h.1) {
                say(&format!("Rare form: {form}. One is here now!"), SAND);
            } else {
                say(&format!("Rare form: {form}. None here now."), SOFT);
            }
        }
        at
    }
    /// One line of the list.
    fn index_line(&mut self, cv: &mut Canvas, i: usize, x: f32, y: f32, w: f32, h: f32, on: bool) -> bool {
        let hot = self.over(x, y, w, h);
        if on || hot || self.compact {
            cv.card(x, y, w, h, 5.0, if on { INK } else if hot { TRACK } else { rgb(0xf5f7f7) }, INK, 0.0, 0.0);
        }
        let known = self.found.has(i);
        let (mx, my) = (x + 8.0, y + h / 2.0);
        cv.dot(mx, my, 2.6, if self.found.has_rare(i) { SAND } else if known { MOSS } else { rgb(0xc3ced2) });
        if !known {
            cv.dot(mx, my, 1.7, if on { INK } else { CARD });
        }
        let name = if known { PAGES[i].name } else { "Not found yet" };
        let c = if on { CARD } else if known { TEXT } else { SOFT };
        let size = ((w - 18.0) / (name.len() as f32 * 0.51)).min(8.3);
        cv.text(name, x + 14.5, my - size * 0.35, size, c, Align::Left);
        hot && self.ptr.pressed
    }
    fn tally(&self) -> String {
        format!("{} of {} found", self.found.count(), PAGES.len())
    }

    pub(super) fn book_window(&mut self, cv: &mut Canvas, x: f32, y: f32) {
        cv.sheet(x, y, SHOP_W, SHOP_H, 0.99);
        cv.text("Field guide", x + 13.0, y + 11.0, 15.0, TEXT, Align::Left);
        if self.button(cv, x + SHOP_W - 28.0, y + 8.5, 15.0, "\u{00d7}", false, Some("Close the guide. G opens it again.")) {
            self.book = false;
            return;
        }
        cv.text(&self.tally(), x + SHOP_W - 36.0, y + 13.0, 8.6, SOFT, Align::Right);
        let mut tx = x + 12.0;
        for (c, (name, range)) in CHAPTERS.into_iter().enumerate() {
            if self.button(cv, tx, y + 31.0, 47.0, name, chapter_of(self.folio) == c, None) {
                self.folio = range.start;
            }
            tx += 49.0;
        }
        let range = CHAPTERS[chapter_of(self.folio)].1.clone();
        let got = range.clone().filter(|i| self.found.has(*i)).count();
        for (n, i) in range.clone().enumerate() {
            if self.index_line(cv, i, x + 10.0, y + 53.0 + n as f32 * 17.5, LEFT, 16.0, self.folio == i) {
                self.folio = i;
            }
        }
        let all = got == range.len();
        let foot = if all { "Chapter complete".into() } else { format!("{got} of {}, +{:.0} pearls for all", range.len(), PRIZES[2]) };
        cv.text(&foot, x + 14.0, y + SHOP_H - 17.0, 7.8, if all { MOSS } else { SOFT }, Align::Left);
        let (px, pw) = (x + LEFT + 18.0, SHOP_W - LEFT - 30.0);
        self.plate(cv, px, y + 53.0, pw, 102.0);
        self.entry(cv, px, y + 163.0, pw);
        let page = self.folio;
        if self.found.has(page) && !guide::here(page, &self.sim, &self.scene).is_empty() && self.button(cv, px, y + SHOP_H - 25.0, pw, "Show me one", false, Some("Turn the globe to one of these.")) {
            self.show_me(page);
        }
    }

    pub(super) fn pocket_book(&mut self, cv: &mut Canvas, [x, y, w, h]: [f32; 4]) {
        use super::pocket::TALL;
        self.cover(cv, x, y, w, h);
        if self.button(cv, x + w - 25.0, y + 7.0, 18.0, "\u{00d7}", false, None) {
            self.book = false;
            self.ptr.pressed = false;
            return;
        }
        if !self.spread {
            let (mut tx, mut ty) = (x + 8.0, y + 7.0);
            for (c, ((name, range), bw)) in CHAPTERS.into_iter().zip([45.0, 45.0, 42.0, 45.0, 36.0, 47.0]).enumerate() {
                if tx + bw > x + w - 28.0 {
                    (tx, ty) = (x + 8.0, ty + TALL + 3.0);
                }
                if self.button(cv, tx, ty, bw, name, chapter_of(self.folio) == c, None) {
                    self.folio = range.start;
                    self.ptr.pressed = false;
                }
                tx += bw + 3.0;
            }
            let top = ty + TALL + 6.0;
            let range = CHAPTERS[chapter_of(self.folio)].1.clone();
            let each = (w - 19.0) / 2.0;
            for (n, i) in range.enumerate() {
                let (lx, ly) = (x + 8.0 + (n % 2) as f32 * (each + 3.0), top + (n / 2) as f32 * 22.0);
                if self.index_line(cv, i, lx, ly, each, TALL, false) {
                    (self.folio, self.spread) = (i, true);
                    self.ptr.pressed = false;
                }
            }
            let range = &CHAPTERS[chapter_of(self.folio)].1;
            let got = range.clone().filter(|i| self.found.has(*i)).count();
            let foot = if got == range.len() { "Chapter complete".into() } else { format!("{got} of {}, +{:.0} pearls for all", range.len(), PRIZES[2]) };
            cv.text(&foot, x + 12.0, y + h - 14.0, 7.8, if got == range.len() { MOSS } else { SOFT }, Align::Left);
            cv.text(&format!("{} of {}", self.found.count(), PAGES.len()), x + w - 12.0, y + h - 14.0, 7.8, SOFT, Align::Right);
            return;
        }
        if self.button(cv, x + 8.0, y + 7.0, 40.0, "List", false, None) {
            self.spread = false;
            self.ptr.pressed = false;
        }
        for (bx, label, step) in [(51.0, "\u{2039}", PAGES.len() - 1), (84.0, "\u{203a}", 1)] {
            if self.button(cv, x + bx, y + 7.0, 30.0, label, false, None) {
                self.leaf_through(step);
            }
        }
        let page = self.folio;
        let there = self.found.has(page) && !guide::here(page, &self.sim, &self.scene).is_empty();
        let by = y + h - TALL - 7.0;
        let (bx, bw) = if h > w {
            // Whatever the words do not need goes to the picture.
            let tall = (h - 165.0 - 27.0).clamp(54.0, 190.0);
            self.plate(cv, x + 8.0, y + 32.0, w - 16.0, tall);
            self.entry(cv, x + 11.0, y + 39.0 + tall, w - 20.0);
            (x + 8.0, w - 16.0)
        } else {
            let wide = (w * 0.42).min(h);
            self.plate(cv, x + 8.0, y + 32.0, wide, h - 40.0);
            self.entry(cv, x + wide + 17.0, y + 35.0, w - wide - 26.0);
            (x + wide + 16.0, w - wide - 24.0)
        };
        if there && self.button(cv, bx, by, bw, "Show me one", false, None) {
            self.ptr.pressed = false;
            self.show_me(page);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_guide_fills_in_and_lasts() {
        let mut app = App::new(4);
        app.sim.advance(6.0);
        (0..60).for_each(|_| app.update(1.0 / 60.0));
        let before = app.pearls;
        assert!(app.inspect_any("Krill") && app.found.has(0));
        assert!(app.pearls >= before + PRIZES[0] && app.fresh.is_some());
        let pearls = app.pearls;
        assert!(app.inspect_any("Fern"));
        assert_eq!(app.found.count(), 2);
        assert!(app.pearls == pearls + PRIZES[0]);
        // The guide opens at the newest page.
        app.toggle_book();
        assert!(app.book && app.folio == app.found.pages.ilog2() as usize && app.fresh.is_none());
        assert_eq!(App::from_text(&app.to_text()).unwrap().found, app.found);
        // It is the player's own, so a new tank keeps it.
        let found = app.found;
        app.book = false;
        let mut cv = Canvas::new(640.0, 360.0);
        for _ in 0..2 {
            let x = 640.0 - PANEL_W + 136.0;
            app.draw(&mut cv, Pointer { x, y: 157.0, down: true, pressed: true, wheel: 0.0 }, 3.0);
            app.draw(&mut cv, Pointer { x, y: 157.0, ..Default::default() }, 3.0);
        }
        assert!(app.sim.day < 1.0 && app.found == found);
    }

    #[test]
    fn every_page_draws_and_can_show_itself() {
        let mut app = App::new(4);
        app.sim.advance(12.0);
        (0..60).for_each(|_| app.update(1.0 / 60.0));
        let mut cv = Canvas::new(640.0, 360.0);
        let mut shown = 0;
        for known in [false, true] {
            app.found.pages = if known { (1 << PAGES.len()) - 1 } else { 0 };
            for page in 0..PAGES.len() {
                (app.book, app.folio) = (true, page);
                cv.clear(640.0, 360.0);
                app.draw(&mut cv, Pointer { x: -9.0, y: -9.0, ..Default::default() }, 2.0);
                assert!(app.portrait.is_some() && cv.outside().is_none(), "{}: {:?}", PAGES[page].name, cv.outside());
                let Some((x, y)) = cv.find("Show me one") else { continue };
                assert!(known);
                app.draw(&mut cv, Pointer { x, y, down: true, pressed: true, wheel: 0.0 }, 2.0);
                assert!(!app.book && app.watch.is_some(), "{}", PAGES[page].name);
                app.close_card();
                shown += 1;
            }
        }
        assert!(shown > 20, "{shown}");
    }
}
