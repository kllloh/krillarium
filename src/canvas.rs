//! Collects the panel's shapes and words, then draws them smoothly at the
//! screen's own resolution. Positions are in points: the window is always at
//! least 640 by 360 of them, however many pixels that takes.

use crate::gfx::Shape;
use macroquad::prelude as mq;

pub type Colour = [f32; 4];
pub const fn rgb(hex: u32) -> Colour {
    [(hex >> 16 & 255) as f32 / 255.0, (hex >> 8 & 255) as f32 / 255.0, (hex & 255) as f32 / 255.0, 1.0]
}
/// White cards, dark slate words and one calm green.
pub const INK: Colour = rgb(0x2a3a42);
pub const CARD: Colour = rgb(0xffffff);
pub const WELL: Colour = rgb(0xedf1f1);
pub const TRACK: Colour = rgb(0xdfe5e6);
/// Words, and quieter words.
pub const TEXT: Colour = rgb(0x1f2d34);
pub const SOFT: Colour = rgb(0x64737a);
pub const MOSS: Colour = rgb(0x2f8f6f);
pub const LEAF: Colour = rgb(0x7fa63a);
pub const SAND: Colour = rgb(0xd9962b);
pub const CORAL: Colour = rgb(0xd64f3c);
pub const ROSE: Colour = rgb(0xc2607f);
pub const SKY: Colour = rgb(0x3f8bb8);
pub const PEARL: Colour = rgb(0xffffff);

#[derive(Clone, Copy, PartialEq)]
pub enum Align {
    Left,
    Mid,
    Right,
}

struct Words {
    text: String,
    x: f32,
    y: f32,
    size: f32,
    colour: Colour,
    align: Align,
}

pub struct Canvas {
    pub w: f32,
    pub h: f32,
    shapes: Vec<Shape>,
    words: Vec<Words>,
}

impl Canvas {
    pub fn new(w: f32, h: f32) -> Self {
        Canvas { w, h, shapes: vec![], words: vec![] }
    }
    pub fn clear(&mut self, w: f32, h: f32) {
        (self.w, self.h) = (w, h);
        self.shapes.clear();
        self.words.clear();
    }

    /// A rounded box with a border. `sheen` lightens the top and darkens the foot.
    #[allow(clippy::too_many_arguments)]
    pub fn card(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, fill: Colour, line: Colour, border: f32, sheen: f32) {
        self.shapes.push(Shape { rect: [x, y, w, h], fill, line, shape: [r.min(w / 2.0).min(h / 2.0), border, 0.0, sheen] });
    }
    /// A white card, floating on a soft shadow.
    pub fn sheet(&mut self, x: f32, y: f32, w: f32, h: f32, a: f32) {
        for i in 0..4 {
            let g = i as f32 * 1.1;
            self.card(x - g, y + 1.2 - g, w + g * 2.0, h + g * 2.0, 8.0 + g, [0.08, 0.14, 0.18, 0.028], INK, 0.0, 0.0);
        }
        self.card(x, y, w, h, 8.0, [CARD[0], CARD[1], CARD[2], a], INK, 0.0, 0.0);
    }
    /// A round-ended line; a dot if both ends are the same.
    pub fn line(&mut self, a: (f32, f32), b: (f32, f32), r: f32, c: Colour) {
        self.shapes.push(Shape { rect: [a.0, a.1, b.0, b.1], fill: c, line: c, shape: [r, 0.0, 1.0, 0.0] });
    }
    pub fn dot(&mut self, x: f32, y: f32, r: f32, c: Colour) {
        self.line((x, y), (x, y), r, c);
    }
    /// `y` is the top of the capital letters.
    pub fn text(&mut self, s: &str, x: f32, y: f32, size: f32, colour: Colour, align: Align) {
        self.words.push(Words { text: s.into(), x, y, size, colour, align });
    }
    /// Shapes in real pixels, ready for the graphics card.
    pub fn shapes(&self, k: f32) -> Vec<Shape> {
        self.shapes
            .iter()
            .map(|s| Shape { rect: s.rect.map(|v| v * k), shape: [s.shape[0] * k, s.shape[1] * k, s.shape[2], s.shape[3]], ..*s })
            .collect()
    }
    /// The middle of the first word with this text.
    #[cfg(test)]
    pub fn find(&self, label: &str) -> Option<(f32, f32)> {
        let t = self.words.iter().find(|t| t.text == label)?;
        let half = t.text.chars().count() as f32 * t.size * 0.25;
        Some((t.x + match t.align { Align::Left => half, Align::Mid => 0.0, Align::Right => -half }, t.y + t.size * 0.35))
    }
    /// Foot of the last line that starts above this.
    #[cfg(test)]
    pub fn lowest_above(&self, y: f32) -> f32 {
        self.words.iter().filter(|t| t.y + t.size * 0.35 < y - 1.0).map(|t| t.y + t.size * 0.8).fold(0.0, f32::max)
    }
    /// Something that has spilled over the edge of the window.
    #[cfg(test)]
    pub fn outside(&self) -> Option<String> {
        let off = |x: f32, y: f32, w: f32, h: f32| x < 0.0 || y < 0.0 || x + w > self.w || y + h > self.h;
        let word = self.words.iter().find(|t| {
            let wide = t.text.chars().count() as f32 * t.size * 0.5;
            off(t.x - match t.align { Align::Left => 0.0, Align::Mid => wide / 2.0, Align::Right => wide }, t.y, wide, t.size * 0.7)
        });
        let card = || self.shapes.iter().find(|s| s.shape[2] == 0.0 && off(s.rect[0], s.rect[1], s.rect[2], s.rect[3]));
        word.map(|t| t.text.clone()).or_else(|| card().map(|s| format!("{:?}", s.rect)))
    }
    /// Draw the words. `dpi` is how many real pixels make one of the window's.
    pub fn write(&self, plain: &mq::Font, bold: &mq::Font, k: f32, dpi: f32) {
        for t in &self.words {
            let size = (t.size * 0.91 * k).round().max(4.0) as u16;
            // Small letters need the weight to stay dark enough to read.
            let font = if t.size >= 10.0 || size < 12 { bold } else { plain };
            let wide = if t.align == Align::Left { 0.0 } else { mq::measure_text(&t.text, Some(font), size, 1.0).width };
            let x = t.x * k - wide * if t.align == Align::Mid { 0.5 } else { 1.0 };
            let y = (t.y + t.size * 0.70) * k;
            let put = |dx: f32, dy: f32, c: Colour| {
                let params = mq::TextParams { font: Some(font), font_size: size, font_scale: 1.0 / dpi, color: mq::Color::new(c[0], c[1], c[2], c[3]), ..Default::default() };
                mq::draw_text_ex(&t.text, (x + dx).round() / dpi, (y + dy).round() / dpi, params);
            };
            put(0.0, 0.0, t.colour);
        }
    }
}

/// Break text into lines of at most `n` letters.
pub fn wrap(s: &str, n: usize) -> Vec<String> {
    let mut out = vec![String::new()];
    for word in s.split_whitespace() {
        let last = out.last_mut().unwrap();
        if !last.is_empty() && last.len() + 1 + word.len() > n {
            out.push(word.into());
        } else {
            if !last.is_empty() {
                last.push(' ');
            }
            last.push_str(word);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn wraps_between_words() {
        assert_eq!(super::wrap("one two three", 7), ["one two", "three"]);
        assert_eq!(super::wrap("", 7), [""]);
    }
}
