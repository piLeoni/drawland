//! The bitmap screen: every pixel black or white (1 bit), or one of a
//! palette's colours (up to 16), painted a layer at a time, each layer's
//! halo cleared out of the ones under it first. Written as PNG (1 bit a
//! pixel, or indexed) or PBM, or shown in a terminal in Braille.

use crate::font::font;
use crate::pattern::{tone_at, Pattern};
use crate::place::{letter_at, Placed};
use crate::raster::{area_mask, line_runs, Mask, ToDots};
use crate::text::Text;
use drawland_core::grammar_run::{PaintShape, Painted};
use drawland_core::paint::{FillPaint, Ink, LinePaint, Look, Marker, Palette, Rgb};

#[derive(Clone, Debug, PartialEq)]
pub struct Bitmap {
    pub width: usize,
    pub height: usize,
    /// Each pixel's colour: on 1 bit 0 white and 1 black, else an index
    /// into `palette`.
    pixels: Vec<u8>,
    /// Written white on black (1 bit).
    pub invert: bool,
    /// The colours, when it has more than black and white.
    pub palette: Option<Palette>,
}

impl Bitmap {
    pub fn new(width: usize, height: usize, invert: bool) -> Bitmap {
        Bitmap { width, height, pixels: vec![0; width * height], invert, palette: None }
    }

    /// A bitmap of `palette`'s colours, all paper.
    pub fn with_palette(width: usize, height: usize, palette: Option<Palette>, invert: bool) -> Bitmap {
        Bitmap { palette, ..Bitmap::new(width, height, invert) }
    }

    /// Whether the pixel shows black (after `invert`): on a palette, whether
    /// its colour is the darker half.
    pub fn black(&self, x: usize, y: usize) -> bool {
        let i = self.pixels[y * self.width + x];
        match &self.palette {
            None => (i == 1) != self.invert,
            Some(p) => {
                let Rgb(r, g, b) = p.colours()[i as usize];
                (r as u32 * 299 + g as u32 * 587 + b as u32 * 114) < 128_000
            }
        }
    }

    /// The pixel's colour, as shown.
    pub fn colour(&self, x: usize, y: usize) -> Rgb {
        match &self.palette {
            Some(p) => p.colours()[self.pixels[y * self.width + x] as usize],
            None if self.black(x, y) => Rgb(0, 0, 0),
            None => Rgb(255, 255, 255),
        }
    }

    /// The pixel at `(x, y)` made black or white (before `invert`): on a
    /// palette, its colour nearest black or white.
    pub fn put(&mut self, x: usize, y: usize, black: bool) {
        if x < self.width && y < self.height {
            self.pixels[y * self.width + x] = match &self.palette {
                None => black as u8,
                Some(p) => p.nearest(if black { Rgb(0, 0, 0) } else { Rgb(255, 255, 255) }),
            };
        }
    }

    /// The pixels from `(x0, y0)` up to `(x1, y1)`, a bitmap of their own.
    pub fn crop(&self, x0: usize, y0: usize, x1: usize, y1: usize) -> Bitmap {
        let (w, h) = (x1.saturating_sub(x0), y1.saturating_sub(y0));
        let mut out = Bitmap::with_palette(w, h, self.palette, self.invert);
        for y in 0..h {
            let from = (y0 + y) * self.width + x0;
            out.pixels[y * w..(y + 1) * w].copy_from_slice(&self.pixels[from..from + w]);
        }
        out
    }

    /// A 1-bit bitmap in a theme's two colours (white the lighter, black
    /// the darker, as shown after `invert`: a day stays light and a night
    /// dark on any theme); one in a palette as it is.
    pub fn themed(&self, theme: &crate::ui::Palette) -> Bitmap {
        if self.palette.is_some() {
            return self.clone();
        }
        let (dark, light) = theme.dark_light();
        let two = Palette::new(&[light, dark]).ok();
        let mut out = Bitmap::with_palette(self.width, self.height, two, false);
        for y in 0..self.height {
            for x in 0..self.width {
                out.pixels[y * self.width + x] = self.black(x, y) as u8;
            }
        }
        out
    }

    /// The pixel at `(x, y)` left paper: white on 1 bit, the palette's first colour.
    pub fn clear(&mut self, x: usize, y: usize) {
        if x < self.width && y < self.height {
            self.pixels[y * self.width + x] = 0;
        }
    }

    /// The pixel at `(x, y)` laid in `ink`.
    #[cfg(test)]
    pub(crate) fn paint_ink(&mut self, x: usize, y: usize, ink: Ink) {
        if x < self.width && y < self.height {
            self.set(x, y, ink);
        }
    }

    fn set(&mut self, x: usize, y: usize, ink: Ink) {
        self.pixels[y * self.width + x] = match &self.palette {
            // On 1 bit a colour is black or white, by its lightness.
            None => (ink == Ink::Black || matches!(ink, Ink::Colour(c) if (c.0 as u32 + c.1 as u32 + c.2 as u32) < 384)) as u8,
            Some(p) => p.index(ink),
        };
    }

    /// A PNG: 1 bit a pixel, greyscale; with a palette, indexed.
    pub fn png(&self) -> Result<Vec<u8>, String> {
        if let Some(p) = &self.palette {
            let mut out = Vec::new();
            {
                let mut enc = png::Encoder::new(&mut out, self.width as u32, self.height as u32);
                enc.set_color(png::ColorType::Indexed);
                enc.set_depth(png::BitDepth::Eight);
                enc.set_palette(p.colours().iter().flat_map(|c| [c.0, c.1, c.2]).collect::<Vec<u8>>());
                let mut writer = enc.write_header().map_err(|e| format!("png: {e}"))?;
                writer.write_image_data(&self.pixels).map_err(|e| format!("png: {e}"))?;
            }
            return Ok(out);
        }
        let mut out = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut out, self.width as u32, self.height as u32);
            enc.set_color(png::ColorType::Grayscale);
            enc.set_depth(png::BitDepth::One);
            let mut writer = enc.write_header().map_err(|e| format!("png: {e}"))?;
            let stride = self.width.div_ceil(8);
            let mut data = vec![0u8; stride * self.height];
            for y in 0..self.height {
                for x in 0..self.width {
                    // Greyscale: a set bit is white.
                    if !self.black(x, y) {
                        data[y * stride + x / 8] |= 0x80 >> (x % 8);
                    }
                }
            }
            writer.write_image_data(&data).map_err(|e| format!("png: {e}"))?;
        }
        Ok(out)
    }

    /// A binary PBM (P4): a set bit is black.
    pub fn pbm(&self) -> Vec<u8> {
        let mut out = format!("P4\n{} {}\n", self.width, self.height).into_bytes();
        let stride = self.width.div_ceil(8);
        let mut row = vec![0u8; stride];
        for y in 0..self.height {
            row.iter_mut().for_each(|b| *b = 0);
            for x in 0..self.width {
                if self.black(x, y) {
                    row[x / 8] |= 0x80 >> (x % 8);
                }
            }
            out.extend_from_slice(&row);
        }
        out
    }

    /// The bitmap in Braille, a cell for every 2 × 4 pixels: how a terminal
    /// shows it.
    pub fn braille(&self) -> Text {
        let (cw, ch) = (self.width.div_ceil(2), self.height.div_ceil(4));
        let mut text = Text::new(cw, ch);
        for y in 0..self.height {
            for x in 0..self.width {
                if self.black(x, y) {
                    text.dot(x as i64, y as i64, None);
                }
            }
        }
        text
    }
}

/// The ink a layer lays and the ink its halo clears to: a colour's is the
/// paper.
fn other(ink: Ink) -> Ink {
    match ink {
        Ink::Black => Ink::White,
        Ink::White => Ink::Black,
        Ink::Colour(_) => Ink::White,
    }
}

/// The layers painted on a `w` × `h` bitmap whose top-left pixel is
/// `origin` in the world's pixels (where the patterns are read), in
/// `palette`'s colours when it has one.
pub fn paint(layers: &[Painted], placed: &Placed, w: usize, h: usize, invert: bool, palette: Option<Palette>, origin: (i64, i64)) -> Bitmap {
    let to = ToDots { per_dot: 1.0 };
    let mut bmp = Bitmap::with_palette(w, h, palette, invert);
    for (i, layer) in layers.iter().enumerate() {
        match (&layer.look, &layer.shape) {
            (Look::Fill(f), PaintShape::Area(a)) => {
                let mask = area_mask(a, to, w, h);
                clear_halo(&mut bmp, &mask, layer, f.ink);
                fill(&mut bmp, &mask, f, origin);
            }
            (Look::Line(l), PaintShape::Lines(lines)) => {
                let mask = line_mask(lines, l, to, w, h);
                clear_halo(&mut bmp, &mask, layer, l.ink);
                lay(&mut bmp, &mask, l.ink);
            }
            (Look::Text(t), PaintShape::Names(_)) => {
                let Some(f) = font(&t.font) else { continue };
                let mut mask = Mask::new(w, h);
                for run in placed.runs.iter().filter(|r| r.layer == i) {
                    for (k, &c) in run.text.iter().enumerate() {
                        let (bx, by) = letter_at(run, k, (f.width as i64, f.height as i64), false);
                        for gy in 0..f.height {
                            for gx in 0..f.width {
                                if f.ink(c, gx, gy) {
                                    let (x, y) = if run.down {
                                        (bx + (f.height - 1 - gy) as i64, by + gx as i64)
                                    } else {
                                        (bx + gx as i64, by + gy as i64)
                                    };
                                    mask.set(x, y);
                                }
                            }
                        }
                    }
                }
                for mark in placed.marks.iter().filter(|m| m.layer == i) {
                    let d = match mark.marker {
                        Marker::Dot(d) => d as i64,
                        Marker::Char(_) => 1,
                    };
                    let r = d as f64 / 2.0;
                    for y in 0..d {
                        for x in 0..d {
                            let (dx, dy) = (x as f64 + 0.5 - r, y as f64 + 0.5 - r);
                            if dx * dx + dy * dy <= r * r + 0.25 {
                                mask.set(mark.x + x, mark.y + y);
                            }
                        }
                    }
                }
                clear_halo(&mut bmp, &mask, layer, t.ink);
                lay(&mut bmp, &mask, t.ink);
            }
            _ => {}
        }
    }
    bmp
}

fn clear_halo(bmp: &mut Bitmap, ink: &Mask, layer: &Painted, laid: Ink) {
    if layer.halo.is_none() {
        return;
    }
    let halo = ink.grown(layer.halo.0, layer.halo.1, true);
    lay(bmp, &halo, other(laid));
}

fn lay(bmp: &mut Bitmap, mask: &Mask, ink: Ink) {
    for (x, y) in mask.dots() {
        bmp.set(x, y, ink);
    }
}

fn fill(bmp: &mut Bitmap, area: &Mask, f: &FillPaint, origin: (i64, i64)) {
    let pattern = f.pattern.as_deref().and_then(Pattern::named);
    for (x, y) in area.dots() {
        let (wx, wy) = (origin.0 + x as i64, origin.1 + y as i64);
        let on = match (pattern, f.tone) {
            (Some(p), _) => p.at(wx, wy),
            (None, Some(t)) => tone_at(t, wx, wy),
            // Characters, blocks or a background alone: on pixels, solid.
            (None, None) => true,
        };
        if on {
            bmp.set(x, y, f.ink);
        } else if f.opaque {
            bmp.set(x, y, other(f.ink));
        }
    }
}

/// The pixels lines cover: a line a pixel wide stepped dot to dot, widened
/// by a round brush, cut into dashes counted from each line's own start
/// (so a dashed line moved under the screen keeps its dashes in place).
pub fn line_mask(lines: &[geo::LineString<f64>], l: &LinePaint, to: ToDots, w: usize, h: usize) -> Mask {
    let mut mask = Mask::new(w, h);
    let width = l.width as i64;
    let lo = -(width - 1) / 2;
    let hi = width / 2;
    let r = width as f64 / 2.0;
    let brush: Vec<(i64, i64)> = (lo..=hi)
        .flat_map(|dy| (lo..=hi).map(move |dx| (dx, dy)))
        .filter(|&(dx, dy)| {
            if width <= 2 {
                return true;
            }
            let (fx, fy) = (dx as f64 + 0.5 - (width % 2) as f64 * 0.5, dy as f64 + 0.5 - (width % 2) as f64 * 0.5);
            fx * fx + fy * fy <= r * r + 0.5
        })
        .collect();
    for line in lines {
        for (phase, run) in line_runs(line, to, w, h) {
            for (k, &(x, y)) in run.iter().enumerate() {
                if let Some([on, off]) = l.dash {
                    if (phase + k as i64).rem_euclid((on + off) as i64) >= on as i64 {
                        continue;
                    }
                }
                for &(dx, dy) in &brush {
                    mask.set(x + dx, y + dy);
                }
            }
        }
    }
    mask
}

#[cfg(test)]
mod palette_tests {
    #[test]
    fn a_theme_lays_its_lighter_colour_for_white_and_its_darker_for_black() {
        // Ember is dark (its paper near black, its ink amber): a day's white
        // ground stays the light one.
        let ember = crate::ui::Palette::named("ember");
        let mut b = Bitmap::new(2, 1, false);
        b.put(1, 0, true);
        let t = b.themed(&ember);
        assert_eq!((t.colour(0, 0), t.colour(1, 0)), (ember.ink, ember.paper));
        let mut inverted = Bitmap::new(2, 1, true);
        inverted.put(1, 0, true);
        let t = inverted.themed(&ember);
        assert_eq!((t.colour(0, 0), t.colour(1, 0)), (ember.paper, ember.ink), "an inverted bitmap: its black ground the dark one");
        // On paper, light already: as it is.
        let paper = crate::ui::Palette::named("paper");
        assert_eq!(b.themed(&paper).colour(0, 0), paper.paper);
    }

    use super::*;

    #[test]
    fn a_palette_bitmap_keeps_each_pixels_colour_and_writes_an_indexed_png() {
        let ega = Palette::new(&[Rgb(255, 255, 255), Rgb(0, 0, 0), Rgb(0, 0, 170), Rgb(85, 255, 85)]).unwrap();
        // White is the paper, black the ink, a colour its nearest.
        assert_eq!((ega.index(Ink::White), ega.index(Ink::Black), ega.index(Ink::Colour(Rgb(10, 10, 160)))), (0, 1, 2));
        let mut b = Bitmap::with_palette(4, 2, Some(ega), false);
        b.set(0, 0, Ink::Colour(Rgb(80, 250, 90)));
        b.set(1, 0, Ink::Black);
        assert_eq!((b.colour(0, 0), b.colour(1, 0), b.colour(2, 0)), (Rgb(85, 255, 85), Rgb(0, 0, 0), Rgb(255, 255, 255)));
        // Light green reads as white in Braille or a PBM, black as black.
        assert!(!b.black(0, 0) && b.black(1, 0));
        let png = b.png().unwrap();
        // Colour type 3: indexed.
        assert_eq!(png[25], 3);
        assert!(Palette::new(&[Rgb(0, 0, 0)]).is_err());
    }
}
