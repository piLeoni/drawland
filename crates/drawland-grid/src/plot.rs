//! A screen drawn for the pen: an SVG a plotter can follow, one group (a
//! pen) for each colour. A bitmap's pixels become strokes along their rows,
//! as wide as the pen and a pixel the pen's width, so a row of pixels is one
//! line and a block of them is hatched solid; text's characters are written
//! in a single-line font (Hershey's futural), its box drawing as lines
//! through the cell, its Braille as dots, its blocks hatched. A screen's
//! backgrounds are left to the paper.

use crate::{Bitmap, Picture, Text};
use drawland_core::paint::Rgb;
use std::collections::BTreeMap;
use std::fmt::Write;

/// The size a pixel, or a character's width, is drawn at on paper, mm: a
/// fine pen's width. A character is twice as tall as it is wide.
pub const PIXEL_MM: f64 = 0.35;
pub const CHARACTER_MM: f64 = 2.5;

/// The picture as an SVG for the pen, a pixel or a character's width
/// `unit_mm` across.
pub fn svg(picture: &Picture, title: &str, unit_mm: f64) -> String {
    match picture {
        Picture::Bitmap(b) => bitmap(b, title, unit_mm),
        Picture::Text(t) => text(t, title, unit_mm),
    }
}

/// Strokes by colour, each a list of polylines in mm.
type Pens = BTreeMap<String, Vec<Vec<(f64, f64)>>>;

fn document(title: &str, w: f64, h: f64, pens: &Pens, width: f64) -> String {
    let mut out = String::new();
    let _ = write!(
        out,
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w:.3}mm\" height=\"{h:.3}mm\" viewBox=\"0 0 {w:.3} {h:.3}\">\n<title>{}</title>\n",
        title.replace('&', "&amp;").replace('<', "&lt;")
    );
    for (colour, lines) in pens {
        let _ = writeln!(out, "<g id=\"pen-{}\" fill=\"none\" stroke=\"{colour}\" stroke-width=\"{width:.3}\" stroke-linecap=\"round\" stroke-linejoin=\"round\">", colour.trim_start_matches('#'));
        for line in lines {
            let mut d = String::new();
            for (k, (x, y)) in line.iter().enumerate() {
                let _ = write!(d, "{}{x:.3} {y:.3}", if k == 0 { "M" } else { " L" });
            }
            if line.len() == 1 {
                // A dot: a stroke of no length, drawn by the pen's round cap.
                d.push_str(" h0");
            }
            let _ = writeln!(out, "<path d=\"{d}\"/>");
        }
        out.push_str("</g>\n");
    }
    out.push_str("</svg>\n");
    out
}

/// Each row's runs of a colour: a stroke from the first pixel's centre to the last's.
fn bitmap(b: &Bitmap, title: &str, p: f64) -> String {
    let mut pens: Pens = BTreeMap::new();
    // On a palette the paper (its first colour) is not drawn; on 1 bit, white.
    let paper = b.palette.map(|pl| pl.colours()[0]);
    let ink = |x: usize, y: usize| -> Option<Rgb> {
        match paper {
            Some(paper) => Some(b.colour(x, y)).filter(|c| *c != paper),
            None => b.black(x, y).then_some(Rgb(0, 0, 0)),
        }
    };
    for y in 0..b.height {
        let mut x = 0;
        while x < b.width {
            let Some(c) = ink(x, y) else {
                x += 1;
                continue;
            };
            let start = x;
            while x < b.width && ink(x, y) == Some(c) {
                x += 1;
            }
            let cy = (y as f64 + 0.5) * p;
            let line = if x - start == 1 { vec![((start as f64 + 0.5) * p, cy)] } else { vec![((start as f64 + 0.5) * p, cy), ((x as f64 - 0.5) * p, cy)] };
            pens.entry(c.hex()).or_default().push(line);
        }
    }
    document(title, b.width as f64 * p, b.height as f64 * p, &pens, p)
}

/// The sides a box-drawing character leaves its cell by: N 1, E 2, S 4, W 8.
fn box_sides(c: char) -> Option<u8> {
    Some(match c {
        '─' | '━' | '═' => 2 | 8,
        '│' | '┃' | '║' => 1 | 4,
        '└' | '┗' | '╚' | '╰' => 1 | 2,
        '┌' | '┏' | '╔' | '╭' => 2 | 4,
        '┘' | '┛' | '╝' | '╯' => 1 | 8,
        '┐' | '┓' | '╗' | '╮' => 4 | 8,
        '├' | '┣' | '╠' => 1 | 2 | 4,
        '┤' | '┫' | '╣' => 1 | 4 | 8,
        '┬' | '┳' | '╦' => 2 | 4 | 8,
        '┴' | '┻' | '╩' => 1 | 2 | 8,
        '┼' | '╋' | '╬' => 15,
        _ => return None,
    })
}

/// The quarters a block character fills: top-left 1, top-right 2,
/// bottom-left 4, bottom-right 8.
fn quarters(c: char) -> Option<u8> {
    Some(match c {
        '▘' => 1,
        '▝' => 2,
        '▖' => 4,
        '▗' => 8,
        '▀' => 1 | 2,
        '▄' => 4 | 8,
        '▌' => 1 | 4,
        '▐' => 2 | 8,
        '▚' => 1 | 8,
        '▞' => 2 | 4,
        '▛' => 1 | 2 | 4,
        '▜' => 1 | 2 | 8,
        '▙' => 1 | 4 | 8,
        '▟' => 2 | 4 | 8,
        '█' => 15,
        _ => return None,
    })
}

/// Each cell's character for the pen, in its colour: a letter in Hershey's
/// futural, its cap height three fifths of the cell.
fn text(t: &Text, title: &str, cw: f64) -> String {
    let ch = 2.0 * cw;
    let pen = (cw / 8.0).max(0.2);
    let font = drawland_core::text::font("futural").expect("futural is built in");
    // Futural's capitals run from -12 to 9, y down.
    let s = 0.6 * ch / 21.0;
    let mut pens: Pens = BTreeMap::new();
    for y in 0..t.height {
        for x in 0..t.width {
            let cell = t.cell(x, y);
            let c = cell.char();
            if c == ' ' || c == '\u{2800}' {
                continue;
            }
            let colour = cell.fg.unwrap_or(Rgb(0, 0, 0)).hex();
            let lines = pens.entry(colour).or_default();
            let (x0, y0) = (x as f64 * cw, y as f64 * ch);
            let (mx, my) = (x0 + cw / 2.0, y0 + ch / 2.0);
            if let Some(sides) = box_sides(c) {
                for (bit, (ex, ey)) in [(1, (mx, y0)), (2, (x0 + cw, my)), (4, (mx, y0 + ch)), (8, (x0, my))] {
                    if sides & bit != 0 {
                        lines.push(vec![(mx, my), (ex, ey)]);
                    }
                }
            } else if ('\u{2800}'..='\u{28ff}').contains(&c) {
                // Braille: 2 dots across, 4 down.
                let bits = c as u32 - 0x2800;
                const AT: [(u32, usize, usize); 8] = [(0x01, 0, 0), (0x02, 0, 1), (0x04, 0, 2), (0x40, 0, 3), (0x08, 1, 0), (0x10, 1, 1), (0x20, 1, 2), (0x80, 1, 3)];
                for (bit, dx, dy) in AT {
                    if bits & bit != 0 {
                        lines.push(vec![(x0 + (dx as f64 + 0.5) * cw / 2.0, y0 + (dy as f64 + 0.5) * ch / 4.0)]);
                    }
                }
            } else if let Some(q) = quarters(c) {
                // Hatched along the rows, a pen's width apart.
                for (bit, qx, qy) in [(1, 0.0, 0.0), (2, 0.5, 0.0), (4, 0.0, 0.5), (8, 0.5, 0.5)] {
                    if q & bit == 0 {
                        continue;
                    }
                    let (left, right) = (x0 + qx * cw + pen / 2.0, x0 + (qx + 0.5) * cw - pen / 2.0);
                    let mut yy = y0 + qy * ch + pen / 2.0;
                    while yy < y0 + (qy + 0.5) * ch {
                        lines.push(vec![(left, yy), (right.max(left), yy)]);
                        yy += pen;
                    }
                }
            } else {
                let g = font.glyph(c);
                let gx = mx - g.advance() * s / 2.0;
                for stroke in &g.strokes {
                    lines.push(stroke.iter().map(|&(sx, sy)| (gx + sx * s, my + (sy + 1.5) * s)).collect());
                }
            }
        }
    }
    document(title, t.width as f64 * cw, t.height as f64 * ch, &pens, pen)
}

#[cfg(test)]
mod tests {
    use super::*;
    use drawland_core::paint::{Ink, Palette};

    #[test]
    fn pixels_are_rows_of_strokes_a_pen_a_colour() {
        let mut b = Bitmap::new(4, 2, false);
        for x in 0..3 {
            b.put(x, 0, true);
        }
        b.put(3, 1, true);
        let svg = bitmap(&b, "t", 0.5);
        // A run of three pixels is one stroke; a lone pixel a dot.
        assert!(svg.contains("M0.250 0.250 L1.250 0.250"), "{svg}");
        assert!(svg.contains("M1.750 0.750 h0"), "{svg}");
        assert!(svg.contains("width=\"2.000mm\""));
        // A palette's colours are pens of their own; its paper is not drawn.
        let p = Palette::new(&[Rgb(255, 255, 255), Rgb(0, 0, 0), Rgb(0, 0, 170)]).unwrap();
        let mut c = Bitmap::with_palette(2, 1, Some(p), false);
        c.put(0, 0, true);
        c.paint_ink(1, 0, Ink::Colour(Rgb(0, 0, 170)));
        let svg = bitmap(&c, "t", 1.0);
        assert!(svg.contains("pen-000000") && svg.contains("pen-0000aa") && !svg.contains("pen-ffffff"), "{svg}");
    }

    #[test]
    fn characters_are_written_with_a_single_line() {
        let mut t = Text::new(3, 1);
        t.put(0, 0, crate::text::Cell::of('A', Some(Rgb(255, 0, 0)), None));
        t.put(1, 0, crate::text::Cell::of('─', None, None));
        let svg = text(&t, "t", 2.0);
        assert!(svg.contains("pen-ff0000") && svg.contains("pen-000000"), "{svg}");
        // The box line runs across its cell, through the middle.
        assert!(svg.contains("M3.000 2.000 L4.000 2.000") && svg.contains("M3.000 2.000 L2.000 2.000"), "{svg}");
    }
}
