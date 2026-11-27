//! Geometry helpers over `geo`: unions, line clipping, buffers, and the line
//! tools `geo` does not have (merge, substring, dashes).

use geo::algorithm::buffer::{Buffer, BufferStyle, LineCap, LineJoin};
use geo::orient::{Direction, Orient};
use geo::{
    polygon, BooleanOps, BoundingRect, Coord, Geometry, LineString, MultiLineString, MultiPolygon, Polygon, Validation,
};
use std::collections::{HashMap, HashSet};

pub type Lines = Vec<LineString<f64>>;

pub fn empty() -> MultiPolygon<f64> {
    MultiPolygon::new(vec![])
}

/// Polygon parts of any geometry (lines and points ignored).
pub fn polygons(g: &Geometry<f64>) -> Vec<Polygon<f64>> {
    match g {
        Geometry::Polygon(p) => vec![p.clone()],
        Geometry::MultiPolygon(mp) => mp.0.clone(),
        Geometry::GeometryCollection(gc) => gc.0.iter().flat_map(polygons).collect(),
        Geometry::Rect(r) => vec![r.to_polygon()],
        Geometry::Triangle(t) => vec![t.to_polygon()],
        _ => vec![],
    }
}

/// Point parts of any geometry (lines and polygons ignored).
pub fn points_of(g: &Geometry<f64>) -> Vec<Coord<f64>> {
    match g {
        Geometry::Point(p) => vec![p.0],
        Geometry::MultiPoint(mp) => mp.0.iter().map(|p| p.0).collect(),
        Geometry::GeometryCollection(gc) => gc.0.iter().flat_map(points_of).collect(),
        _ => vec![],
    }
}

/// A round polygon of `radius` mm around `at`.
pub fn disc(at: Coord<f64>, radius: f64) -> MultiPolygon<f64> {
    if radius <= 0.0 {
        return empty();
    }
    const SIDES: usize = 24;
    let ring: Vec<Coord<f64>> = (0..=SIDES)
        .map(|i| {
            let t = std::f64::consts::TAU * (i % SIDES) as f64 / SIDES as f64;
            Coord { x: at.x + radius * t.cos(), y: at.y + radius * t.sin() }
        })
        .collect();
    MultiPolygon::new(vec![Polygon::new(LineString::new(ring), vec![])])
}

/// Line parts of any geometry: linestrings as they are, polygon rings as
/// closed lines.
pub fn lines_of(g: &Geometry<f64>) -> Lines {
    match g {
        Geometry::LineString(l) => vec![l.clone()],
        Geometry::MultiLineString(ml) => ml.0.clone(),
        Geometry::Line(l) => vec![LineString::from(vec![l.start, l.end])],
        Geometry::Polygon(_) | Geometry::MultiPolygon(_) | Geometry::Rect(_) | Geometry::Triangle(_) => {
            rings(&MultiPolygon::new(polygons(g)))
        }
        Geometry::GeometryCollection(gc) => gc.0.iter().flat_map(lines_of).collect(),
        _ => vec![],
    }
}

/// Repair a polygon that is not valid (self-touching or self-crossing rings)
/// by re-resolving it with the even-odd rule, as `make_valid` would.
pub fn make_valid(p: &Polygon<f64>) -> MultiPolygon<f64> {
    if p.exterior().0.len() < 4 {
        return empty();
    }
    if p.is_valid() {
        return MultiPolygon::new(vec![p.orient(Direction::Default)]);
    }
    p.union(&empty())
}

/// Union of any number of polygons.
pub fn union_all<'a>(polys: impl IntoIterator<Item = &'a Polygon<f64>>) -> MultiPolygon<f64> {
    let oriented: Vec<Polygon<f64>> = polys
        .into_iter()
        .filter(|p| p.exterior().0.len() >= 4)
        .map(|p| p.orient(Direction::Default))
        .collect();
    if oriented.is_empty() {
        return empty();
    }
    solid(geo::unary_union(&oriented))
}

/// `m` without its spikes: rings of no area, a way out and back along
/// itself, which a union can leave where two areas meet along one line
/// and cancel (the sea either side of the antimeridian on a globe). As a
/// hole a spike fills nothing, but its ring is a line a shore draws, a
/// seam across the sea; as an outside it is no area at all.
pub fn solid(m: MultiPolygon<f64>) -> MultiPolygon<f64> {
    let spike = |r: &LineString<f64>| {
        let length: f64 = r.0.windows(2).map(|w| (w[1].x - w[0].x).hypot(w[1].y - w[0].y)).sum();
        // Taken from its first point, so a spike far from the origin sums
        // to nothing, not to the rounding of large products.
        let o = r.0.first().copied().unwrap_or(Coord { x: 0.0, y: 0.0 });
        let twice_area: f64 = r.0.windows(2).map(|w| (w[0].x - o.x) * (w[1].y - o.y) - (w[1].x - o.x) * (w[0].y - o.y)).sum();
        twice_area.abs() <= SPIKE * length * length
    };
    if !m.0.iter().any(|p| spike(p.exterior()) || p.interiors().iter().any(spike)) {
        return m;
    }
    MultiPolygon::new(
        m.0.into_iter()
            .filter(|p| !spike(p.exterior()))
            .map(|p| {
                let (outside, holes) = p.into_inner();
                Polygon::new(outside, holes.into_iter().filter(|h| !spike(h)).collect())
            })
            .collect(),
    )
}

/// A ring whose twice its area is under this share of its length squared
/// is no area, a spike: as wide as a micrometre a metre long, or less. (A
/// spike a union leaves comes back a ten-millionth of a unit off its way
/// out, 1e-9 to 1e-7 of its length squared; a river a kilometre long and
/// ten metres wide is 1e-2.)
const SPIKE: f64 = 1e-6;

/// Polygons as they come, each oriented as [`union_all`] orients them, not
/// merged: overlapping, for [`difference_unmerged`] or a screen's fill.
pub fn gathered(polys: impl IntoIterator<Item = Polygon<f64>>) -> MultiPolygon<f64> {
    MultiPolygon::new(polys.into_iter().filter(|p| p.exterior().0.len() >= 4).map(|p| p.orient(Direction::Default)).collect())
}

/// `a` ([`gathered`], overlapping) merged and `b` cut from it, in one pass:
/// what `difference(&union_all(a), b)` gives.
pub fn difference_unmerged(a: &MultiPolygon<f64>, b: &MultiPolygon<f64>) -> MultiPolygon<f64> {
    if a.0.is_empty() {
        return empty();
    }
    if b.0.is_empty() {
        return union_all(&a.0);
    }
    let b = b.orient(Direction::Default);
    solid(geo::BooleanOps::difference_with_fill_rule(a, &b, geo::algorithm::bool_ops::FillRule::NonZero))
}

pub fn union_multi<'a>(parts: impl IntoIterator<Item = &'a MultiPolygon<f64>>) -> MultiPolygon<f64> {
    union_all(parts.into_iter().flat_map(|mp| mp.0.iter()))
}

pub fn difference(a: &MultiPolygon<f64>, b: &MultiPolygon<f64>) -> MultiPolygon<f64> {
    if a.0.is_empty() || b.0.is_empty() {
        return a.clone();
    }
    solid(a.difference(b))
}

pub fn intersection(a: &MultiPolygon<f64>, b: &MultiPolygon<f64>) -> MultiPolygon<f64> {
    if a.0.is_empty() || b.0.is_empty() {
        return empty();
    }
    solid(a.intersection(b))
}

/// Close the gaps, up to `reach` wide, between `of` and the edges of `frame`
/// (tile polygons that stop just short of the card border).
///
/// Only the parts of `of` within `reach` of an edge are stretched, each
/// straight out to that edge over its own span along it: water that is far
/// from an edge never reaches it, so the land between the coast and the far
/// side of the card stays land.
pub fn extend_to_frame_edges(of: &MultiPolygon<f64>, frame: &MultiPolygon<f64>, reach: f64) -> MultiPolygon<f64> {
    let Some(fb) = frame.bounding_rect() else {
        return of.clone();
    };
    if of.0.is_empty() || reach <= 0.0 {
        return of.clone();
    }
    let (x0, y0, x1, y1) = (fb.min().x, fb.min().y, fb.max().x, fb.max().y);
    let rect = |ax: f64, ay: f64, bx: f64, by: f64| -> Polygon<f64> {
        polygon![(x: ax, y: ay), (x: bx, y: ay), (x: bx, y: by), (x: ax, y: by)]
    };
    // Each edge's band, and for a piece of water in it, the cap from the edge
    // to where the water starts.
    type Cap = fn(geo::Rect<f64>, (f64, f64, f64, f64)) -> Option<[f64; 4]>;
    const EPS: f64 = 1e-6;
    let sides: [(Polygon<f64>, Cap); 4] = [
        (rect(x0, y0, x0 + reach, y1), |b, (x0, _, _, _)| (b.min().x > x0 + EPS).then(|| [x0, b.min().y, b.min().x, b.max().y])),
        (rect(x1 - reach, y0, x1, y1), |b, (_, _, x1, _)| (b.max().x < x1 - EPS).then(|| [b.max().x, b.min().y, x1, b.max().y])),
        (rect(x0, y0, x1, y0 + reach), |b, (_, y0, _, _)| (b.min().y > y0 + EPS).then(|| [b.min().x, y0, b.max().x, b.min().y])),
        (rect(x0, y1 - reach, x1, y1), |b, (_, _, _, y1)| (b.max().y < y1 - EPS).then(|| [b.min().x, b.max().y, b.max().x, y1])),
    ];
    let mut caps = Vec::new();
    for (band, cap) in sides {
        let near = intersection(of, &MultiPolygon::new(vec![band]));
        for piece in &near.0 {
            if let Some([ax, ay, bx, by]) = piece.bounding_rect().and_then(|b| cap(b, (x0, y0, x1, y1))) {
                caps.push(rect(ax, ay, bx, by));
            }
        }
    }
    if caps.is_empty() {
        return of.clone();
    }
    let capped = MultiPolygon::new(caps);
    let parts = [of, &capped];
    intersection(&union_multi(parts.iter().copied()), frame)
}

/// Exterior and interior rings as closed lines.
pub fn rings(mp: &MultiPolygon<f64>) -> Lines {
    mp.0.iter()
        .flat_map(|p| std::iter::once(p.exterior().clone()).chain(p.interiors().iter().cloned()))
        .filter(|l| l.0.len() >= 2)
        .collect()
}

pub fn exterior_rings(mp: &MultiPolygon<f64>) -> Lines {
    mp.0.iter().map(|p| p.exterior().clone()).filter(|l| l.0.len() >= 2).collect()
}

/// Every polygon without its holes, re-unioned (an island in a hole merges
/// back into the shell around it).
pub fn fill_holes(mp: &MultiPolygon<f64>) -> MultiPolygon<f64> {
    let shells: Vec<Polygon<f64>> = mp.0.iter().map(|p| Polygon::new(p.exterior().clone(), vec![])).collect();
    union_all(&shells)
}

/// Points [`clip_lines`] hands geo's clip at once. The sweep takes four to
/// ten times the lines' own memory, so a big fill in one call is GBs; each
/// batch sweeps the mask again, so batches are kept large. Counted in
/// points, since a wave or a hatch line can hold thousands.
pub const BATCH_POINTS: usize = 131_072;

/// The parts of `lines` inside `mask` (or outside, with `invert`).
pub fn clip_lines(lines: &[LineString<f64>], mask: &MultiPolygon<f64>, invert: bool) -> Lines {
    if lines.is_empty() {
        return vec![];
    }
    if mask.0.is_empty() {
        return if invert { lines.to_vec() } else { vec![] };
    }
    let Some(mb) = mask.bounding_rect() else {
        return if invert { lines.to_vec() } else { vec![] };
    };
    let (mx0, my0, mx1, my1) = (mb.min().x, mb.min().y, mb.max().x, mb.max().y);
    let overlaps_mask_bbox = |l: &LineString<f64>| -> bool {
        let (mut lx0, mut ly0, mut lx1, mut ly1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
        for c in &l.0 {
            lx0 = lx0.min(c.x);
            ly0 = ly0.min(c.y);
            lx1 = lx1.max(c.x);
            ly1 = ly1.max(c.y);
        }
        !(lx1 < mx0 || lx0 > mx1 || ly1 < my0 || ly0 > my1)
    };
    let mut out = Vec::new();
    let mut to_clip: Vec<LineString<f64>> = Vec::new();
    let mut points = 0;
    for l in lines {
        if l.0.len() < 2 {
            continue;
        }
        if !overlaps_mask_bbox(l) {
            if invert && line_length(l) > 0.0 {
                out.push(l.clone());
            }
            continue;
        }
        if !to_clip.is_empty() && points + l.0.len() > BATCH_POINTS {
            let batch = MultiLineString::new(std::mem::take(&mut to_clip));
            out.extend(mask.clip(&batch, invert).0.into_iter().filter(|l| l.0.len() >= 2 && line_length(l) > 0.0));
            points = 0;
        }
        points += l.0.len();
        to_clip.push(l.clone());
    }
    if !to_clip.is_empty() {
        let batch = MultiLineString::new(to_clip);
        out.extend(mask.clip(&batch, invert).0.into_iter().filter(|l| l.0.len() >= 2 && line_length(l) > 0.0));
    }
    out
}

/// Polygon buffer with round joins; negative shrinks.
pub fn buffer(mp: &MultiPolygon<f64>, distance: f64) -> MultiPolygon<f64> {
    if mp.0.is_empty() || distance == 0.0 {
        return mp.clone();
    }
    mp.buffer(distance)
}

/// A line buffered with flat ends and round joins (roads: keeps narrow gaps open).
pub fn buffer_line_flat(line: &LineString<f64>, radius: f64) -> MultiPolygon<f64> {
    // A closed line has no ends: buffered as a line, its first and last
    // points get a flat cap each and the strip is notched there. As a ring
    // instead: the loop grown, less the loop shrunk.
    if line.is_closed() && line.0.len() >= 4 {
        let style = |r: f64| BufferStyle::new(r).line_join(LineJoin::Round(round_angle()));
        let loop_ = Polygon::new(line.clone(), vec![]);
        let outer = loop_.buffer_with_style(style(radius));
        let inner = loop_.buffer_with_style(style(-radius));
        return outer.difference(&inner);
    }
    let style = BufferStyle::new(radius).line_cap(LineCap::Butt).line_join(LineJoin::Round(round_angle()));
    line.buffer_with_style(style)
}

/// A line buffered with round ends and round joins (`areas.buffer`: halos, masks).
pub fn buffer_line_round(line: &LineString<f64>, radius: f64) -> MultiPolygon<f64> {
    let style = BufferStyle::new(radius)
        .line_cap(LineCap::Round(round_angle()))
        .line_join(LineJoin::Round(round_angle()));
    line.buffer_with_style(style)
}

pub fn disk(center: Coord<f64>, radius: f64) -> MultiPolygon<f64> {
    geo::Point::from(center).buffer(radius)
}

fn round_angle() -> f64 {
    // Same as geo's default: roughly shapely's 16 segments per quarter circle.
    std::f64::consts::PI / 32.0
}

pub fn line_length(l: &LineString<f64>) -> f64 {
    l.0.windows(2).map(|w| ((w[1].x - w[0].x).powi(2) + (w[1].y - w[0].y).powi(2)).sqrt()).sum()
}

fn key(c: Coord<f64>) -> (u64, u64) {
    // +0.0 and -0.0 are the same point.
    ((c.x + 0.0).to_bits(), (c.y + 0.0).to_bits())
}

/// Join lines end to end where exactly two ends meet, like shapely's
/// `linemerge`. Direction may flip; closed loops come back closed.
pub fn linemerge(lines: &[LineString<f64>]) -> Lines {
    let edges: Vec<&[Coord<f64>]> = lines.iter().map(|l| l.0.as_slice()).filter(|c| c.len() >= 2).collect();
    let mut incident: HashMap<(u64, u64), Vec<(usize, bool)>> = HashMap::new();
    for (i, e) in edges.iter().enumerate() {
        incident.entry(key(e[0])).or_default().push((i, true));
        incident.entry(key(e[e.len() - 1])).or_default().push((i, false));
    }
    let mut used = vec![false; edges.len()];
    let mut out = Vec::new();

    let oriented = |i: usize, from_start: bool| -> Vec<Coord<f64>> {
        let mut v = edges[i].to_vec();
        if !from_start {
            v.reverse();
        }
        v
    };

    let walk = |start: usize, from_start: bool, used: &mut Vec<bool>| -> Vec<Coord<f64>> {
        used[start] = true;
        let mut path = oriented(start, from_start);
        let mut current = start;
        loop {
            let end = *path.last().unwrap();
            let inc = &incident[&key(end)];
            if inc.len() != 2 {
                break;
            }
            let Some(&(j, at_start)) = inc.iter().find(|&&(j, _)| j != current) else { break };
            if used[j] {
                break;
            }
            used[j] = true;
            let seg = oriented(j, at_start);
            path.extend_from_slice(&seg[1..]);
            current = j;
        }
        path
    };

    // Chains start at ends that are not simple pass-throughs.
    let mut starts: Vec<(usize, bool)> = Vec::new();
    for (i, e) in edges.iter().enumerate() {
        if incident[&key(e[0])].len() != 2 {
            starts.push((i, true));
        }
        if incident[&key(e[e.len() - 1])].len() != 2 {
            starts.push((i, false));
        }
    }
    for (i, from_start) in starts {
        if !used[i] {
            out.push(LineString::new(walk(i, from_start, &mut used)));
        }
    }
    // What is left are loops through degree-2 nodes only.
    for i in 0..edges.len() {
        if !used[i] {
            out.push(LineString::new(walk(i, true, &mut used)));
        }
    }
    out
}

/// Segments that appear more than once (shared walls) kept once, then
/// merged into lines.
pub fn dedupe_segments(lines: &[LineString<f64>]) -> Lines {
    let mut seen: HashSet<((u64, u64), (u64, u64))> = HashSet::new();
    let mut segs: Lines = Vec::new();
    for l in lines {
        for w in l.0.windows(2) {
            let (a, b) = (key(w[0]), key(w[1]));
            if a == b {
                continue;
            }
            let k = if a <= b { (a, b) } else { (b, a) };
            if seen.insert(k) {
                segs.push(LineString::new(vec![w[0], w[1]]));
            }
        }
    }
    linemerge(&segs)
}

/// The part of `line` between distances `start` and `end` along it.
pub fn substring(line: &LineString<f64>, start: f64, end: f64) -> Option<LineString<f64>> {
    if end <= start {
        return None;
    }
    let mut out: Vec<Coord<f64>> = Vec::new();
    let mut walked = 0.0;
    for w in line.0.windows(2) {
        let (a, b) = (w[0], w[1]);
        let len = ((b.x - a.x).powi(2) + (b.y - a.y).powi(2)).sqrt();
        if len == 0.0 {
            continue;
        }
        let (s0, s1) = (walked, walked + len);
        walked = s1;
        if s1 < start {
            continue;
        }
        if s0 > end {
            break;
        }
        let at = |d: f64| -> Coord<f64> {
            let t = ((d - s0) / len).clamp(0.0, 1.0);
            Coord { x: a.x + (b.x - a.x) * t, y: a.y + (b.y - a.y) * t }
        };
        if out.is_empty() {
            out.push(at(start.max(s0)));
        }
        if s1 <= end {
            out.push(b);
        } else {
            out.push(at(end));
            break;
        }
    }
    out.dedup();
    (out.len() >= 2).then(|| LineString::new(out))
}

/// `line` cut into `dash`-long pieces with `gap` between them.
pub fn dash_line(line: &LineString<f64>, dash: f64, gap: f64) -> Lines {
    let length = line_length(line);
    if length <= 0.0 {
        return vec![];
    }
    if dash <= 0.0 {
        return vec![line.clone()];
    }
    let period = dash + gap.max(0.0);
    let mut out = Vec::new();
    let mut t = 0.0;
    while t < length - 1e-9 {
        let t1 = (t + dash).min(length);
        if t1 - t > 1e-6 {
            if let Some(piece) = substring(line, t, t1) {
                if line_length(&piece) > 1e-6 {
                    out.push(piece);
                }
            }
        }
        t += period;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use geo::{line_string, polygon};

    #[test]
    fn a_union_leaves_no_spike_where_two_areas_cancel_along_a_line() {
        // A square with a hole that is a spike, out and back along a line
        // (as the sea either side of the antimeridian leaves on a globe):
        // gone, the square whole.
        let spike = LineString::from(vec![(402.0, 405.0), (403.0, 407.0), (404.0, 409.0), (403.0, 407.0), (402.0, 405.0)]);
        let square = Polygon::new(LineString::from(vec![(400.0, 400.0), (410.0, 400.0), (410.0, 410.0), (400.0, 410.0), (400.0, 400.0)]), vec![spike.clone()]);
        let m = solid(MultiPolygon::new(vec![square.clone(), Polygon::new(spike, vec![])]));
        assert_eq!(m.0.len(), 1, "a spike as an outside is no area");
        assert!(m.0[0].interiors().is_empty(), "nor as a hole");
        // Nor one that comes back a hair off its way out, as a union's do.
        let off = LineString::from(vec![(402.0, 405.0), (403.0, 407.0), (404.0, 409.0), (403.0, 407.0000001), (402.0, 405.0)]);
        let m = solid(MultiPolygon::new(vec![Polygon::new(square.exterior().clone(), vec![off])]));
        assert!(m.0[0].interiors().is_empty());
        // A real hole, however thin, stays: a hundredth wide, six long.
        let thin = LineString::from(vec![(402.0, 405.0), (408.0, 405.0), (408.0, 405.01), (402.0, 405.01), (402.0, 405.0)]);
        let with = Polygon::new(square.exterior().clone(), vec![thin]);
        assert_eq!(solid(MultiPolygon::new(vec![with])).0[0].interiors().len(), 1);
    }

    #[test]
    fn a_cut_from_overlapping_polygons_is_the_cut_from_their_union() {
        use geo::Area;
        // Two overlapping squares, one wound the other way: even-odd would
        // empty the overlap; and a third inside the first.
        let a = polygon![(x: 0.0, y: 0.0), (x: 4.0, y: 0.0), (x: 4.0, y: 2.0), (x: 0.0, y: 2.0)];
        let b = polygon![(x: 2.0, y: 0.0), (x: 2.0, y: 2.0), (x: 6.0, y: 2.0), (x: 6.0, y: 0.0)];
        let c = polygon![(x: 1.0, y: 0.5), (x: 2.0, y: 0.5), (x: 2.0, y: 1.5), (x: 1.0, y: 1.5)];
        let cut = MultiPolygon::new(vec![polygon![(x: 5.0, y: -1.0), (x: 7.0, y: -1.0), (x: 7.0, y: 3.0), (x: 5.0, y: 3.0)]]);
        let polys = vec![a, b, c];
        let one_pass = difference_unmerged(&gathered(polys.clone()), &cut);
        let two = difference(&union_all(&polys), &cut);
        assert!((one_pass.unsigned_area() - 10.0).abs() < 1e-9);
        assert!((one_pass.unsigned_area() - two.unsigned_area()).abs() < 1e-9);
        assert_eq!(one_pass.0.len(), 1);
        assert!((difference_unmerged(&gathered(polys), &empty()).unsigned_area() - 12.0).abs() < 1e-9, "nothing cut: merged all the same");
    }

    #[test]
    fn linemerge_joins_through_degree_two() {
        let a = line_string![(x: 0.0, y: 0.0), (x: 1.0, y: 0.0)];
        let b = line_string![(x: 2.0, y: 0.0), (x: 1.0, y: 0.0)];
        let c = line_string![(x: 2.0, y: 0.0), (x: 3.0, y: 0.0)];
        let merged = linemerge(&[a, b, c]);
        assert_eq!(merged.len(), 1);
        assert_eq!(merged[0].0.len(), 4);
    }

    #[test]
    fn linemerge_closes_loops() {
        let a = line_string![(x: 0.0, y: 0.0), (x: 1.0, y: 0.0), (x: 1.0, y: 1.0)];
        let b = line_string![(x: 1.0, y: 1.0), (x: 0.0, y: 1.0), (x: 0.0, y: 0.0)];
        let merged = linemerge(&[a, b]);
        assert_eq!(merged.len(), 1);
        assert_eq!(merged[0].0.first(), merged[0].0.last());
    }

    #[test]
    fn linemerge_stops_at_junctions() {
        let a = line_string![(x: 0.0, y: 0.0), (x: 1.0, y: 0.0)];
        let b = line_string![(x: 1.0, y: 0.0), (x: 2.0, y: 0.0)];
        let c = line_string![(x: 1.0, y: 0.0), (x: 1.0, y: 1.0)];
        assert_eq!(linemerge(&[a, b, c]).len(), 3);
    }

    #[test]
    fn dashes_have_the_requested_length() {
        let l = line_string![(x: 0.0, y: 0.0), (x: 10.0, y: 0.0)];
        let d = dash_line(&l, 0.45, 0.40);
        assert_eq!(d.len(), 12);
        assert!((line_length(&d[0]) - 0.45).abs() < 1e-9);
    }

    #[test]
    fn shared_walls_are_kept_once() {
        let a = line_string![(x: 0.0, y: 0.0), (x: 1.0, y: 0.0), (x: 1.0, y: 1.0), (x: 0.0, y: 1.0), (x: 0.0, y: 0.0)];
        let b = line_string![(x: 1.0, y: 0.0), (x: 2.0, y: 0.0), (x: 2.0, y: 1.0), (x: 1.0, y: 1.0), (x: 1.0, y: 0.0)];
        let total: f64 = dedupe_segments(&[a, b]).iter().map(line_length).sum();
        assert!((total - 7.0).abs() < 1e-9);
    }

    #[test]
    fn lines_on_the_boundary_count_as_covered() {
        let sq = MultiPolygon::new(vec![polygon![(x: 0.0, y: 0.0), (x: 2.0, y: 0.0), (x: 2.0, y: 2.0), (x: 0.0, y: 2.0)]]);
        let edge = vec![line_string![(x: -1.0, y: 0.0), (x: 3.0, y: 0.0)]];
        let outside: f64 = clip_lines(&edge, &sq, true).iter().map(line_length).sum();
        let inside: f64 = clip_lines(&edge, &sq, false).iter().map(line_length).sum();
        assert!((outside - 2.0).abs() < 1e-9, "difference keeps {outside}");
        assert!((inside - 2.0).abs() < 1e-9, "intersection keeps {inside}");
    }

    fn square(x0: f64, y0: f64, x1: f64, y1: f64) -> MultiPolygon<f64> {
        MultiPolygon::new(vec![polygon![(x: x0, y: y0), (x: x1, y: y0), (x: x1, y: y1), (x: x0, y: y1)]])
    }

    #[test]
    fn extend_to_frame_leaves_a_coast_far_from_the_other_edges_alone() {
        use geo::Area;
        // A west coast: the sea touches the west, north and south edges and
        // stops halfway across. Nothing east of the coast may turn to water.
        let frame = square(0.0, 0.0, 150.0, 100.0);
        let sea = MultiPolygon::new(vec![polygon![(x: 0.0, y: 0.0), (x: 60.0, y: 0.0), (x: 30.0, y: 100.0), (x: 0.0, y: 100.0)]]);
        let got = extend_to_frame_edges(&sea, &frame, 1.0);
        assert!((got.unsigned_area() - sea.unsigned_area()).abs() < 1e-6, "area {} vs {}", got.unsigned_area(), sea.unsigned_area());
        assert!(got.bounding_rect().unwrap().max().x <= 60.0 + 1e-9);
    }

    #[test]
    fn extend_to_frame_closes_a_thin_gap_at_the_edge_only() {
        use geo::Area;
        let frame = square(0.0, 0.0, 150.0, 100.0);
        // Stops 0.5 mm short of the west edge, 70 mm short of the east one.
        let sea = square(0.5, 20.0, 80.0, 60.0);
        let got = extend_to_frame_edges(&sea, &frame, 1.0);
        let b = got.bounding_rect().unwrap();
        assert!(b.min().x <= 1e-9, "reaches the west edge, got {:?}", b);
        assert!((b.max().x - 80.0).abs() < 1e-9, "east side untouched, got {:?}", b);
        assert!((b.min().y - 20.0).abs() < 1e-9 && (b.max().y - 60.0).abs() < 1e-9, "only over its own span, got {:?}", b);
        assert!((got.unsigned_area() - 80.0 * 40.0).abs() < 1e-6);
    }

    #[test]
    fn clip_and_invert() {
        let sq = MultiPolygon::new(vec![polygon![(x: 0.0, y: 0.0), (x: 2.0, y: 0.0), (x: 2.0, y: 2.0), (x: 0.0, y: 2.0)]]);
        let l = vec![line_string![(x: -1.0, y: 1.0), (x: 3.0, y: 1.0)]];
        let inside: f64 = clip_lines(&l, &sq, false).iter().map(line_length).sum();
        let outside: f64 = clip_lines(&l, &sq, true).iter().map(line_length).sum();
        assert!((inside - 2.0).abs() < 1e-9 && (outside - 2.0).abs() < 1e-9);
    }
}

#[cfg(test)]
mod flat_buffer {
    use super::*;
    use geo::Area;

    #[test]
    fn a_closed_line_buffers_as_a_ring_without_a_notch() {
        // A 10 mm square loop, 1 mm either side, round outside corners:
        // (10² + 4·10·1 + π) − 8², with no cap cut in it.
        let square = LineString::from(vec![(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0), (0.0, 0.0)]);
        let ring = buffer_line_flat(&square, 1.0);
        let area = ring.unsigned_area();
        let expected = 100.0 + 40.0 + std::f64::consts::PI - 64.0;
        assert!((area - expected).abs() < 0.05, "{area} vs {expected}");
        assert_eq!(ring.0.len(), 1);
        assert_eq!(ring.0[0].interiors().len(), 1, "a ring: one hole");
    }
}
