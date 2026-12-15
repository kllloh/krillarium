//! Collects the panel's shapes and words, then draws them smoothly at the
//! screen's own resolution. Positions are in points: the window is always at
//! least 640 by 360 of them, however many pixels that takes.

use crate::gfx::Shape;
use macroquad::prelude as mq;

pub type Colour = [f32; 4];
pub const fn rgb(hex: u32) -> Colour {
    [(hex >> 16 & 255) as f32 / 255.0, (hex >> 8 & 255) as f32 / 255.0, (hex & 255) as f32 / 255.0, 1.0]
}
pub const INK: Colour = rgb(0x0c1526);
pub const CARD: Colour = rgb(0x17394a);
pub const WELL: Colour = rgb(0x0e2734);
pub const TEAL: Colour = rgb(0x2b8d93);
pub const AQUA: Colour = rgb(0x8ad8cf);
pub const FOAM: Colour = rgb(0xf3fbf3);
pub const MOSS: Colour = rgb(0x4fb06a);
pub const LEAF: Colour = rgb(0xa9dc5f);
pub const SAND: Colour = rgb(0xffcf70);
pub const CORAL: Colour = rgb(0xff8a74);
pub const ROSE: Colour = rgb(0xe9647a);
pub const VIOLET: Colour = rgb(0xb7a2f2);
pub const SKY: Colour = rgb(0x6fc3f2);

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
    /// Outlined, for reading over the picture.
    over: bool,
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
    /// A round-ended line; a dot if both ends are the same.
    pub fn line(&mut self, a: (f32, f32), b: (f32, f32), r: f32, c: Colour) {
        self.shapes.push(Shape { rect: [a.0, a.1, b.0, b.1], fill: c, line: c, shape: [r, 0.0, 1.0, 0.0] });
    }
    pub fn dot(&mut self, x: f32, y: f32, r: f32, c: Colour) {
        self.line((x, y), (x, y), r, c);
    }
    /// `y` is the top of the capital letters.
    pub fn text(&mut self, s: &str, x: f32, y: f32, size: f32, colour: Colour, align: Align) {
        self.words.push(Words { text: s.into(), x, y, size, colour, align, over: false });
    }
    pub fn text_over(&mut self, s: &str, x: f32, y: f32, size: f32, colour: Colour) {
        self.words.push(Words { text: s.into(), x, y, size, colour, align: Align::Left, over: true });
    }

    /// Shapes in real pixels, ready for the graphics card.
    pub fn shapes(&self, k: f32) -> Vec<Shape> {
        self.shapes
            .iter()
            .map(|s| Shape { rect: s.rect.map(|v| v * k), shape: [s.shape[0] * k, s.shape[1] * k, s.shape[2], s.shape[3]], ..*s })
            .collect()
    }
    /// Draw the words. `dpi` is how many real pixels make one of the window's.
    pub fn write(&self, font: &mq::Font, k: f32, dpi: f32) {
        for t in &self.words {
            let size = (t.size * k).round().max(4.0) as u16;
            let wide = if t.align == Align::Left { 0.0 } else { mq::measure_text(&t.text, Some(font), size, 1.0).width };
            let x = t.x * k - wide * if t.align == Align::Mid { 0.5 } else { 1.0 };
            let y = t.y * k + size as f32 * 0.70;
            let put = |dx: f32, dy: f32, c: Colour| {
                let params = mq::TextParams { font: Some(font), font_size: size, font_scale: 1.0 / dpi, color: mq::Color::new(c[0], c[1], c[2], c[3]), ..Default::default() };
                mq::draw_text_ex(&t.text, (x + dx).round() / dpi, (y + dy).round() / dpi, params);
            };
            if t.over {
                let r = (t.size * k * 0.055).max(1.0);
                for i in 0..12 {
                    let (s, c) = (i as f32 * 0.5236).sin_cos();
                    put(c * r, s * r + r * 0.35, INK);
                }
            }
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
