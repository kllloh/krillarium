//! The openings that ants make in the soil: one sheet wrapped round the glass,
//! where the bank is seen cut through, and one lying over the ground. Each is
//! a picture of how open the soil is, which the land's shader fills with earth,
//! air or water.

use macroquad::math::{Vec2, Vec3};
use std::f32::consts::TAU;

pub const GLASS_W: usize = 1024;
pub const GLASS_H: usize = 128;
/// Heights that the glass sheet covers, in globe radii.
pub const LOWEST: f32 = -0.72;
pub const DEPTH: f32 = 1.04;
pub const TOP: usize = 256;
/// Anything above this is open.
const OPEN: u8 = 127;
/// Seconds between steps of slow collapse. It takes about nine days.
const CRUMBLE: f32 = 2.2;

pub struct Burrows {
    pub glass: Vec<u8>,
    pub top: Vec<u8>,
    /// Goes up whenever a picture changes.
    pub rev: u32,
    since: f32,
}

impl Default for Burrows {
    fn default() -> Self {
        Burrows { glass: vec![0; GLASS_W * GLASS_H], top: vec![0; TOP * TOP], rev: 1, since: 0.0 }
    }
}

/// Open a round hole, soft at its edge. `x` and `y` and the radii are in cells.
fn carve(sheet: &mut [u8], w: usize, h: usize, wrap: bool, (x, y): (f32, f32), (rx, ry): (f32, f32)) -> bool {
    let mut changed = false;
    let (nx, ny) = ((rx * 1.4).ceil() as i32, (ry * 1.4).ceil() as i32);
    for j in -ny..=ny {
        for i in -nx..=nx {
            let (cx, cy) = (x.floor() as i32 + i, y.floor() as i32 + j);
            let col = if wrap { cx.rem_euclid(w as i32) } else { cx };
            if cy < 0 || cy >= h as i32 || col < 0 || col >= w as i32 {
                continue;
            }
            let d = ((cx as f32 + 0.5 - x) / rx).hypot((cy as f32 + 0.5 - y) / ry);
            let v = ((1.4 - d) / 0.8 * 255.0).clamp(0.0, 255.0) as u8;
            let cell = &mut sheet[cy as usize * w + col as usize];
            if v > cell.saturating_add(6) {
                *cell = v;
                changed = true;
            }
        }
    }
    changed
}

impl Burrows {
    /// Open the soil at a place on the glass.
    pub fn dig_glass(&mut self, p: Vec3, r: f32) {
        let x = (p.z.atan2(p.x) / TAU).rem_euclid(1.0) * GLASS_W as f32;
        let y = (p.y - LOWEST) / DEPTH * GLASS_H as f32;
        let around = p.x.hypot(p.z).max(0.3) * TAU;
        let size = (r / around * GLASS_W as f32, r / DEPTH * GLASS_H as f32);
        self.rev += carve(&mut self.glass, GLASS_W, GLASS_H, true, (x, y), size) as u32;
    }
    /// Wear a trail into the ground where ants walk.
    pub fn dig_top(&mut self, q: Vec2, r: f32) {
        let at = |v: f32| (v * 0.5 + 0.5) * TOP as f32;
        let size = r * 0.5 * TOP as f32;
        self.rev += carve(&mut self.top, TOP, TOP, false, (at(q.x), at(q.y)), (size, size)) as u32;
    }
    /// Old tunnels slowly close.
    pub fn crumble(&mut self, dt: f32) {
        self.since += dt;
        if self.since > CRUMBLE {
            self.since = 0.0;
            self.glass.iter_mut().chain(&mut self.top).for_each(|v| *v = v.saturating_sub(1));
            self.rev += 1;
        }
    }
    /// Is this place on the glass inside a tunnel?
    #[cfg(test)]
    pub fn open_at(&self, p: Vec3) -> bool {
        let x = ((p.z.atan2(p.x) / TAU).rem_euclid(1.0) * GLASS_W as f32) as usize % GLASS_W;
        let y = ((p.y - LOWEST) / DEPTH * GLASS_H as f32).clamp(0.0, GLASS_H as f32 - 1.0) as usize;
        self.glass[y * GLASS_W + x] > OPEN
    }

    /// The lengths of closed and open runs, turn about, for each sheet.
    pub fn to_text(&self) -> String {
        let mut s = String::new();
        for (name, sheet) in [("burrows", &self.glass), ("furrows", &self.top)] {
            if sheet.iter().all(|v| *v <= OPEN) {
                continue;
            }
            s += name;
            let (mut open, mut n) = (false, 0);
            for v in sheet {
                if (*v > OPEN) != open {
                    s += &format!(" {n}");
                    (open, n) = (!open, 0);
                }
                n += 1;
            }
            s += "\n";
        }
        s
    }
    /// Read back one line of `to_text`.
    pub fn read(&mut self, name: &str, runs: &[&str]) -> Option<()> {
        let (sheet, w, h) = match name {
            "burrows" => (&mut self.glass, GLASS_W, GLASS_H),
            _ => (&mut self.top, TOP, TOP),
        };
        let mut solid = vec![false; w * h];
        let (mut at, mut open) = (0usize, false);
        for r in runs.iter().map(|r| r.parse::<usize>().ok()).chain([None]) {
            // The last open run goes unsaid when it reaches the end.
            let end = match r {
                Some(n) => at.checked_add(n).filter(|e| *e <= w * h)?,
                None if open => w * h,
                None => break,
            };
            if open {
                solid[at..end].fill(true);
            }
            (at, open) = (end, !open);
        }
        for (i, cell) in sheet.iter_mut().enumerate() {
            // Give the edges back their softness.
            let (x, y) = (i % w, i / w);
            let near = [(x + 1) % w + y * w, (x + w - 1) % w + y * w, x + (y + 1).min(h - 1) * w, x + y.saturating_sub(1) * w];
            let n = near.iter().filter(|j| solid[**j]).count();
            *cell = if solid[i] { 165 + 15 * n as u8 } else { 24 * n as u8 };
        }
        self.rev += 1;
        Some(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use macroquad::math::{vec2, vec3};

    #[test]
    fn tunnels_are_dug_saved_and_close_again() {
        let mut b = Burrows::default();
        assert!(b.to_text().is_empty());
        let at = |i: usize| vec3((i as f32 * 0.02 + 3.0).cos() * 0.9, -0.3 + i as f32 * 0.002, (i as f32 * 0.02 + 3.0).sin() * 0.9);
        for i in 0..40 {
            b.dig_glass(at(i), 0.018);
            b.dig_top(vec2(i as f32 * 0.01, -0.3), 0.012);
        }
        assert!((0..40).all(|i| b.open_at(at(i))) && !b.open_at(vec3(0.9, 0.2, 0.0)));
        let text = b.to_text();
        assert!(text.len() < 2000, "{}", text.len());
        let mut back = Burrows::default();
        for l in text.lines() {
            let words: Vec<&str> = l.split(' ').collect();
            back.read(words[0], &words[1..]).unwrap();
        }
        assert_eq!(back.to_text(), text);
        assert!(back.read("burrows", &["999999999"]).is_none());
        (0..300).for_each(|_| b.crumble(3.0));
        assert!(b.to_text().is_empty());
    }
}
