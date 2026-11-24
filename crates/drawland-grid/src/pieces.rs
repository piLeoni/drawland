//! A screen cut into pieces as paper is into sheets (`output.slices`):
//! `columns × rows` of them, for a printer whose paper is narrower than the
//! map (a thermal printer's roll, a sheet of character paper) or a wall of
//! small screens. The lengths count the screen's units (pixels, or a
//! character across and two down a row); each piece's edges fall on whole
//! pixels or cells, so pieces may differ by one. `padding` round the
//! outside and `gutter` at the cuts are left paper, `overlap` repeats a strip
//! on both neighbours, as on paper ([`drawland_core::sheets`]).

use crate::Picture;
use drawland_core::paint::Screen;
use drawland_core::sheets::{Slices, sheets};
use drawland_core::units::MmXY;

/// `[x0, y0, x1, y1]` in pixels or cells.
type Cells = [usize; 4];

/// The margins (`padding`, `gutter`) left paper on `picture`, and its
/// pieces, named `r1c1`… row by row; none when it is not cut.
pub fn cut(picture: &mut Picture, screen: &Screen, padding: MmXY, slices: &Slices) -> Vec<(String, Picture)> {
    let (w, h) = (screen.width as usize, screen.height as usize);
    let (uw, uh) = screen.size();
    let (cw, ch) = screen.cell();
    let cells = |[x0, y0, x1, y1]: [f64; 4]| -> Cells {
        let at = |v: f64, unit: f64, max: usize| ((v / unit).round().max(0.0) as usize).min(max);
        [at(x0, cw, w), at(y0, ch, h), at(x1, cw, w), at(y1, ch, h)]
    };
    let all = sheets(uw, uh, padding, slices);
    let inner: Vec<Cells> = all.iter().map(|s| cells(s.inner)).collect();
    if !padding.is_zero() || !slices.gutter.is_zero() {
        let kept = |x: usize, y: usize| inner.iter().any(|[x0, y0, x1, y1]| x >= *x0 && x < *x1 && y >= *y0 && y < *y1);
        for y in 0..h {
            for x in 0..w {
                if !kept(x, y) {
                    clear(picture, x, y);
                }
            }
        }
    }
    if all.len() < 2 {
        return Vec::new();
    }
    all.iter()
        .map(|s| {
            let [x0, y0, x1, y1] = cells(s.at);
            let piece = match picture {
                Picture::Bitmap(b) => Picture::Bitmap(b.crop(x0, y0, x1, y1)),
                Picture::Text(t) => Picture::Text(t.crop(x0, y0, x1, y1)),
            };
            (s.name.clone(), piece)
        })
        .collect()
}

fn clear(picture: &mut Picture, x: usize, y: usize) {
    match picture {
        Picture::Bitmap(b) => b.clear(x, y),
        Picture::Text(t) => t.put(x, y, crate::text::Cell::BLANK),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Bitmap, Text};
    use drawland_core::paint::ScreenKind;

    fn screen(kind: ScreenKind, width: u32, height: u32) -> Screen {
        Screen { kind, width, height, invert: false, palette: None, themed: true }
    }

    #[test]
    fn a_bitmap_is_cut_into_pieces_with_a_gutter_between() {
        let mut b = Bitmap::new(10, 4, false);
        for y in 0..4 {
            for x in 0..10 {
                b.put(x, y, true);
            }
        }
        let mut p = Picture::Bitmap(b);
        let slices = Slices { columns: 2, rows: 1, gutter: MmXY { x: 2.0, y: 0.0 }, ..Default::default() };
        let pieces = cut(&mut p, &screen(ScreenKind::Bitmap, 10, 4), MmXY::default(), &slices);
        assert_eq!(pieces.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>(), ["r1c1", "r1c2"]);
        let Picture::Bitmap(left) = &pieces[0].1 else { panic!() };
        assert_eq!((left.width, left.height), (5, 4));
        // The gutter's pixels, one each side of the cut, are paper.
        assert!(left.black(3, 0) && !left.black(4, 0));
        let Picture::Bitmap(right) = &pieces[1].1 else { panic!() };
        assert!(!right.black(0, 0) && right.black(1, 0));
    }

    #[test]
    fn overlapping_pieces_share_a_strip_and_text_cuts_by_rows() {
        let mut t = Text::new(6, 4);
        for x in 0..6 {
            t.put(x, 0, crate::text::Cell::of(char::from(b'a' + x as u8), None, None));
        }
        let mut p = Picture::Text(t);
        // Two columns 2ch over each other: 4 each; two rows, a row 2ch.
        let slices = Slices { columns: 2, rows: 2, overlap: MmXY { x: 2.0, y: 0.0 }, ..Default::default() };
        let pieces = cut(&mut p, &screen(ScreenKind::Text, 6, 4), MmXY::default(), &slices);
        assert_eq!(pieces.len(), 4);
        let Picture::Text(a) = &pieces[0].1 else { panic!() };
        let Picture::Text(b) = &pieces[1].1 else { panic!() };
        assert_eq!((a.width, a.height), (4, 2));
        assert_eq!(a.txt().lines().next(), Some("abcd"));
        assert_eq!(b.txt().lines().next(), Some("cdef"));
    }
}
