//! A screen that moves: the graph painted once for an area wider than the
//! screen (a [`Scene`]), then any [`View`] of it, moved or zoomed, painted
//! from that geometry alone, in the time a frame has. Only the rasterising
//! and the names' places are done again; the graph is not run. A view that
//! leaves the scene, or zooms far from its scale, asks for a new one
//! ([`Scene::covers`]); until it comes, the old one is painted, stretched.
//!
//! Scenes are web Mercator, north up: a page there is the Mercator plane
//! scaled at its centre, so a view of it is the same geometry moved and
//! scaled.

use crate::place::{Hints, Placed};
use crate::Picture;
use drawland_core::grammar_run::{Layer, PaintShape, Painted};
use drawland_core::labels::{Named, Shape};
use drawland_core::output::Output;
use drawland_core::paint::Screen;
use drawland_core::profile::ProjectionMode;
use geo::{BoundingRect, Coord, LineString, MapCoords, MultiPolygon, Polygon, Rect};
use std::collections::HashMap;

const R: f64 = 6_378_137.0;

/// `(lon, lat)` in degrees to web Mercator metres.
pub fn mercator(lon: f64, lat: f64) -> (f64, f64) {
    let lat = lat.clamp(-85.05, 85.05);
    (R * lon.to_radians(), R * (std::f64::consts::FRAC_PI_4 + lat.to_radians() / 2.0).tan().ln())
}

/// Web Mercator metres to `(lon, lat)` in degrees.
pub fn geographic((x, y): (f64, f64)) -> (f64, f64) {
    ((x / R).to_degrees(), (2.0 * (y / R).exp().atan() - std::f64::consts::FRAC_PI_2).to_degrees())
}

/// What a screen shows: where its centre is, how near, how big.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    /// The centre, web Mercator metres.
    pub center: (f64, f64),
    /// Mercator metres a unit (a pixel, or a character across).
    pub per_unit: f64,
    /// The screen: its kind and size.
    pub screen: Screen,
}

impl View {
    /// The view at `(lon, lat)` where a unit spans `scale` mm of ground
    /// (the output's scale, true at the centre's latitude).
    pub fn at(lon: f64, lat: f64, scale: f64, screen: Screen) -> View {
        let lat = lat.clamp(-85.05, 85.05);
        View { center: mercator(lon, lat), per_unit: scale / 1000.0 / lat.to_radians().cos(), screen }
    }

    /// The zoom and scale a frame of this view is drawn at, for the
    /// layers' expressions.
    pub fn frame(&self) -> drawland_core::expr::Frame {
        let (_, lat) = geographic(self.center);
        drawland_core::expr::Frame::new(self.per_unit * lat.to_radians().cos(), lat)
    }

    /// An output's view, when it is web Mercator, north up and unbent.
    pub fn of(output: &Output, screen: Screen) -> Option<View> {
        let plain = output.projection == ProjectionMode::Webmercator && output.bearing.rem_euclid(360.0) == 0.0;
        plain.then(|| View::at(output.center.0, output.center.1, output.scale, screen))
    }

    /// The screen's top-left dot in the world's dots: where patterns and
    /// tiled characters are read, so they stay on the ground as it moves.
    pub fn origin(&self) -> (i64, i64) {
        let per_dot = self.per_unit * self.screen.dot();
        let (w, h) = self.screen.dots();
        ((self.center.0 / per_dot).round() as i64 - w as i64 / 2, (-self.center.1 / per_dot).round() as i64 - h as i64 / 2)
    }

    /// The vector tiles' zoom whose detail is the view's: a tile's pixel
    /// (a 512-pixel tile) no wider than a dot. A web map picks its tiles so,
    /// which keeps a scene a few dozen tiles at any scale; deeper than the
    /// tile source goes, the source's deepest is read.
    pub fn tile_zoom(&self) -> u8 {
        let world = 2.0 * std::f64::consts::PI * R;
        (world / (512.0 * self.per_unit * self.screen.dot())).log2().ceil().clamp(0.0, 22.0) as u8
    }
}

/// What a moving screen keeps from frame to frame, so that only what moved
/// moves: kept by whoever paints them ([`Scene::render_recalling`]).
///
/// - Where the names were on the ground, web Mercator metres, by layer and
///   text: each is put there again first.
/// - Where patterns are read from: on the ground while the map pans, on the
///   screen while it zooms. A pattern cannot grow with the map (a `~` is a
///   `~`), and read from the world's own origin a zoom step turns all of it
///   over; held to the screen, the sea stays still and the coast moves.
#[derive(Clone, Debug, Default)]
pub struct Recall {
    names: HashMap<(String, String), Seen>,
    /// Where the names were on a globe: `(lng, lat)`, the same keys. A
    /// globe turns rather than moves, so its names are kept on the Earth.
    places: HashMap<(String, String), Seen>,
    anchor: Option<Anchor>,
    /// The scale of the last frame, and where the world's origin was on
    /// its screen (units).
    phase: Option<(f64, (f64, f64))>,
}

/// How long a name's coming and going is held, seconds: one gone may not
/// come back sooner, one shown is kept that long when its data drops out
/// (a globe's frame read other tiles). Names come and go no faster: they
/// do not blink.
pub const HOLD: f64 = 1.0;

/// What a name did lately: where it was (each piece of a road's), since
/// when it is on show, since when it is gone, and since when it is kept
/// from memory with no data under it.
#[derive(Clone, Debug)]
struct Seen {
    at: Vec<(f64, f64)>,
    /// Its place's point (a globe's names: `(lng, lat)`), to put it back
    /// from memory.
    pin: Option<(f64, f64)>,
    gone: Option<f64>,
    kept: Option<f64>,
}

/// The names on show, at their places in a picture's grid units.
fn hints_of(seen: &HashMap<(String, String), Seen>, grid: impl Fn((f64, f64)) -> Option<(f64, f64)>) -> Hints {
    seen.iter().filter(|(_, s)| s.gone.is_none()).map(|(k, s)| (k.clone(), s.at.iter().filter_map(|&p| grid(p)).collect())).collect()
}

/// The names gone less than [`HOLD`] ago: not placed again yet.
fn held_of(seen: &HashMap<(String, String), Seen>, now: f64) -> crate::place::Held {
    seen.iter().filter(|(_, s)| s.gone.is_some_and(|t| now - t < HOLD)).map(|(k, _)| k.clone()).collect()
}

/// Where the names are now, and what came and went: one placed is on show
/// (`kept` since `now` when it is in `kept`, placed from memory); one on
/// show and not placed is gone from `now`; one gone [`HOLD`] ago is
/// forgotten.
fn keep_in(
    seen: &mut HashMap<(String, String), Seen>,
    placed: &Placed,
    layers: &[Painted],
    ground: impl Fn((f64, f64)) -> Option<(f64, f64)>,
    now: f64,
    kept: &crate::place::Held,
    pins: &HashMap<(String, String), (f64, f64)>,
) {
    let mut here: HashMap<(String, String), Vec<(f64, f64)>> = HashMap::new();
    for run in &placed.runs {
        let id = layers.get(run.layer).map_or(String::new(), |l| l.id.clone());
        let at = here.entry((id, run.text.iter().collect())).or_default();
        if let Some(g) = ground(run.at) {
            at.push(g);
        }
    }
    seen.retain(|k, s| {
        if here.contains_key(k) {
            return true;
        }
        match s.gone {
            None => {
                s.gone = Some(now);
                s.kept = None;
                true
            }
            Some(t) => now - t < HOLD,
        }
    });
    for (k, at) in here {
        let from_memory = kept.contains(&k);
        let pin = pins.get(&k).copied();
        let s = seen.entry(k).or_insert(Seen { at: Vec::new(), pin: None, gone: None, kept: None });
        if !at.is_empty() {
            s.at = at;
        }
        if pin.is_some() {
            s.pin = pin;
        }
        s.gone = None;
        s.kept = if from_memory { s.kept.or(Some(now)) } else { None };
    }
}

/// The ground point (web Mercator metres) patterns are read from, at the
/// scale it was set for, and the origin it gave.
#[derive(Clone, Copy, Debug)]
struct Anchor {
    at: (f64, f64),
    per_unit: f64,
    origin: (i64, i64),
}

impl Recall {
    /// Where the world's origin (at `ground` on this screen, units) is to
    /// sit, give or take whole cells: where it was, at the last frame's
    /// scale; at another scale, where it is.
    fn phase(&mut self, view: &View, ground: (f64, f64)) -> (f64, f64) {
        match self.phase {
            Some((per_unit, phase)) if (per_unit / view.per_unit - 1.0).abs() < 1e-9 => phase,
            _ => {
                self.phase = Some((view.per_unit, ground));
                ground
            }
        }
    }

    /// The screen's top-left dot in the pattern's dots, `world` the one the
    /// world's own origin gives: at the last frame's scale, from the same
    /// ground point; at another, where the last frame's was on the screen.
    pub fn origin(&mut self, view: &View, world: (i64, i64)) -> (i64, i64) {
        let per_dot = view.per_unit * view.screen.dot();
        let at = match self.anchor {
            Some(a) if (a.per_unit / view.per_unit - 1.0).abs() < 1e-9 => a.at,
            Some(a) => ((world.0 - a.origin.0) as f64 * per_dot, (a.origin.1 - world.1) as f64 * per_dot),
            None => (0.0, 0.0),
        };
        let origin = (world.0 - (at.0 / per_dot).round() as i64, world.1 + (at.1 / per_dot).round() as i64);
        self.anchor = Some(Anchor { at, per_unit: view.per_unit, origin });
        origin
    }

    /// Where the names on show were, in grid units of a picture (`grid`
    /// from web Mercator metres to its grid units).
    pub fn hints(&self, grid: impl Fn((f64, f64)) -> (f64, f64)) -> Hints {
        hints_of(&self.names, |m| Some(grid(m)))
    }

    /// The names gone less than [`HOLD`] before `now` (seconds): held back.
    pub fn held(&self, now: f64) -> crate::place::Held {
        held_of(&self.names, now)
    }

    /// Where the names are now (`ground` from grid units to web Mercator
    /// metres), and which came and went, at `now`. `layers` are the
    /// picture's.
    pub fn keep(&mut self, placed: &Placed, layers: &[Painted], ground: impl Fn((f64, f64)) -> (f64, f64), now: f64) {
        keep_in(&mut self.names, placed, layers, |g| Some(ground(g)), now, &Default::default(), &HashMap::new());
    }

    /// Where the names on show on a globe were, in grid units of the
    /// picture being placed (`grid` from `(lng, lat)`, `None` round the
    /// back).
    pub fn globe_hints(&self, grid: impl Fn((f64, f64)) -> Option<(f64, f64)>) -> Hints {
        hints_of(&self.places, grid)
    }

    /// The globe's names gone less than [`HOLD`] before `now`: held back.
    pub fn globe_held(&self, now: f64) -> crate::place::Held {
        held_of(&self.places, now)
    }

    /// The globe's names on show, each with its place's point (`(lng,
    /// lat)`), that may be kept from memory at `now` when this frame's data
    /// lacks them: not kept so for [`HOLD`] already.
    pub fn globe_keepable(&self, now: f64) -> Vec<((String, String), (f64, f64))> {
        self.places
            .iter()
            .filter(|(_, s)| s.gone.is_none() && s.kept.is_none_or(|t| now - t < HOLD))
            .filter_map(|(k, s)| s.pin.map(|p| (k.clone(), p)))
            .collect()
    }

    /// The names a globe showed last, by layer id and text.
    pub fn globe_names(&self) -> impl Iterator<Item = &(String, String)> {
        self.places.iter().filter(|(_, s)| s.gone.is_none()).map(|(k, _)| k)
    }

    /// Where the names are now on a globe (`ground` from grid units to
    /// `(lng, lat)`), and which came and went, at `now`; `kept` those
    /// placed from memory, `pins` each name's place's point. `layers` are
    /// the picture's.
    pub fn keep_on_globe(
        &mut self,
        placed: &Placed,
        layers: &[Painted],
        ground: impl Fn((f64, f64)) -> Option<(f64, f64)>,
        now: f64,
        kept: &crate::place::Held,
        pins: &HashMap<(String, String), (f64, f64)>,
    ) {
        keep_in(&mut self.places, placed, layers, ground, now, kept, pins);
    }

    /// A picture of `view` painted from its own layers ([`crate::render`]),
    /// each name first tried where it was, at `now` (seconds).
    pub fn render(&mut self, view: &View, layers: &[Painted], now: f64) -> Picture {
        let origin = self.origin(view, view.origin());
        let (w, h) = view.screen.size();
        let (cw, ch) = view.screen.cell();
        let (x0, y0) = (view.center.0 - w / 2.0 * view.per_unit, view.center.1 + h / 2.0 * view.per_unit);
        let grid = |(mx, my): (f64, f64)| ((mx - x0) / view.per_unit / cw, (y0 - my) / view.per_unit / ch);
        let (picture, placed) = crate::render_hinted(&view.screen, origin, layers, &self.hints(grid), &self.held(now));
        self.keep(&placed, layers, |(gx, gy)| (x0 + gx * cw * view.per_unit, y0 - gy * ch * view.per_unit), now);
        picture
    }
}

/// The layers of a wide screen, each piece with its box, to be painted as
/// any view of it.
#[derive(Clone, Debug)]
pub struct Scene {
    view: View,
    /// As the graph gave them: resolved for each frame's zoom.
    layers: Vec<Layer>,
    /// Each layer's pieces' boxes (polygons, lines, names), in its units.
    boxes: Vec<Vec<Rect<f64>>>,
}

impl Scene {
    /// The layers painted for `view` (its screen the scene's whole area).
    pub fn new(view: View, layers: Vec<Layer>) -> Scene {
        let none = || Rect::new(Coord { x: f64::NAN, y: f64::NAN }, Coord { x: f64::NAN, y: f64::NAN });
        let boxes = layers
            .iter()
            .map(|l| match &l.shape {
                PaintShape::Area(a) => a.0.iter().map(|p| p.bounding_rect().unwrap_or_else(none)).collect(),
                PaintShape::Lines(ls) => ls.iter().map(|l| l.bounding_rect().unwrap_or_else(none)).collect(),
                PaintShape::Names(ns) => ns.iter().map(|n| shape_box(&n.shape).unwrap_or_else(none)).collect(),
            })
            .collect();
        Scene { view, layers, boxes }
    }

    pub fn view(&self) -> &View {
        &self.view
    }

    /// Whether `view` is well inside this scene: its scale within half a
    /// zoom step, and a quarter of a screen round it still held.
    pub fn covers(&self, view: &View) -> bool {
        let k = self.view.per_unit / view.per_unit;
        if !(std::f64::consts::FRAC_1_SQRT_2..=std::f64::consts::SQRT_2).contains(&k) {
            return false;
        }
        let (sw, sh) = self.view.screen.size();
        let (vw, vh) = view.screen.size();
        // The view's half size and its margin, in Mercator metres.
        let (hx, hy) = (0.75 * vw * view.per_unit, 0.75 * vh * view.per_unit);
        let (dx, dy) = ((view.center.0 - self.view.center.0).abs(), (view.center.1 - self.view.center.1).abs());
        dx + hx <= sw / 2.0 * self.view.per_unit && dy + hy <= sh / 2.0 * self.view.per_unit
    }

    /// `view` painted from this scene's geometry, and how far the picture
    /// is off the view, in units: the map is moved by whole cells (pixels on
    /// a bitmap, characters on text), so names, lines and patterns keep
    /// their places on it from one frame to the next, and a host shows the
    /// picture moved by this much to put it where the view is.
    pub fn render(&self, view: &View) -> (Picture, (f64, f64)) {
        self.render_recalling(view, &mut Recall::default(), 0.0, true)
    }

    /// [`Scene::render`], each name first tried where it was on the ground
    /// in the frame before (`recall`), which then holds where they are now;
    /// with `names` off, no names at all.
    /// Past the scene's edge (zoomed out faster than a wider one is built)
    /// the view is terra incognita ([`crate::incognita`]), its rings where
    /// they are `seconds` in.
    pub fn render_recalling(&self, view: &View, recall: &mut Recall, seconds: f64, names: bool) -> (Picture, (f64, f64)) {
        let k = self.view.per_unit / view.per_unit;
        let (sw, sh) = self.view.screen.size();
        let (vw, vh) = view.screen.size();
        let exact = Coord {
            x: vw / 2.0 - sw / 2.0 * k + (self.view.center.0 - view.center.0) / view.per_unit,
            y: vh / 2.0 - sh / 2.0 * k - (self.view.center.1 - view.center.1) / view.per_unit,
        };
        let (cw, ch) = view.screen.cell();
        // Where the ground's lattice sits on the screen: the world's own
        // origin, in units. Panning, the map moves by whole cells from where
        // it was (the cells' phase on the ground held); at a new scale it is
        // drawn exactly where it is, so a zoom is centred on its point and
        // not half a cell off it, a different way each step.
        let ground = (vw / 2.0 - view.center.0 / view.per_unit, vh / 2.0 + view.center.1 / view.per_unit);
        let phase = recall.phase(view, ground);
        let off = |v: f64, phase: f64, c: f64| {
            let d = v - phase;
            d - (d / c).round() * c
        };
        let t = Coord { x: exact.x - off(ground.0, phase.0, cw), y: exact.y - off(ground.1, phase.1, ch) };
        // Patterns read where the moved map puts them: the origin follows
        // the same whole steps as the geometry.
        let dot = view.screen.dot();
        let per_dot = view.per_unit * dot;
        let (wd, hd) = view.screen.dots();
        let origin = (
            (exact.x / dot + view.center.0 / per_dot - t.x / dot).round() as i64 - wd as i64 / 2,
            (exact.y / dot - view.center.1 / per_dot - t.y / dot).round() as i64 - hd as i64 / 2,
        );
        let to = |c: Coord<f64>| Coord { x: c.x * k + t.x, y: c.y * k + t.y };
        // The view in the scene's units, a margin round it for halos and
        // names that start outside it.
        let margin = 32.0 / k;
        let (x0, y0) = ((-t.x) / k - margin, (-t.y) / k - margin);
        let (x1, y1) = ((vw - t.x) / k + margin, (vh - t.y) / k + margin);
        let seen = |r: &Rect<f64>| r.max().x >= x0 && r.min().x <= x1 && r.max().y >= y0 && r.min().y <= y1;
        let layers: Vec<Layer> = self
            .layers
            .iter()
            .zip(&self.boxes)
            .map(|(l, boxes)| {
                let shape = match &l.shape {
                    PaintShape::Area(a) => PaintShape::Area(MultiPolygon::new(
                        a.0.iter().zip(boxes).filter(|(_, b)| seen(b)).map(|(p, _)| p.map_coords(to)).collect::<Vec<Polygon<f64>>>(),
                    )),
                    PaintShape::Lines(ls) => {
                        PaintShape::Lines(ls.iter().zip(boxes).filter(|(_, b)| seen(b)).map(|(l, _)| l.map_coords(to)).collect::<Vec<LineString<f64>>>())
                    }
                    PaintShape::Names(ns) => PaintShape::Names(
                        ns.iter()
                            .zip(boxes)
                            .filter(|(_, b)| seen(b))
                            .map(|(n, _)| Named { shape: moved(&n.shape, &to), extent: n.extent * k, ..n.clone() })
                            .collect(),
                    ),
                };
                Layer { shape, ..l.clone_bare() }
            })
            .collect();
        let mut layers = drawland_core::grammar_run::resolve(layers, view.frame());
        // Names off: the map alone.
        if !names {
            layers.retain(|l| !matches!(l.shape, PaintShape::Names(_)));
        }
        // Grid units on this screen to web Mercator metres and back, through
        // the scene's units (`to` and its inverse).
        let (sx, sy) = (self.view.center.0 - sw / 2.0 * self.view.per_unit, self.view.center.1 + sh / 2.0 * self.view.per_unit);
        let ground = |(gx, gy): (f64, f64)| {
            let (ux, uy) = ((gx * cw - t.x) / k, (gy * ch - t.y) / k);
            (sx + ux * self.view.per_unit, sy - uy * self.view.per_unit)
        };
        let grid = |(mx, my): (f64, f64)| {
            let (ux, uy) = ((mx - sx) / self.view.per_unit, (sy - my) / self.view.per_unit);
            ((ux * k + t.x) / cw, (uy * k + t.y) / ch)
        };
        let origin = recall.origin(view, origin);
        let (mut picture, placed) = crate::render_hinted(&view.screen, origin, &layers, &recall.hints(grid), &recall.held(seconds));
        recall.keep(&placed, &layers, ground, seconds);
        // The scene's edge, a cell and a half in: its own shores and lines
        // along it are the edge of what was fetched, not of the land.
        let (mx, my) = (1.5 * cw, 1.5 * ch);
        let (x0, y0, x1, y1) = (t.x + mx, t.y + my, t.x + sw * k - mx, t.y + sh * k - my);
        crate::incognita::fill(&mut picture, &view.screen, origin, &crate::incognita::sea(&layers), |x, y| x < x0 || x > x1 || y < y0 || y > y1, seconds);
        (picture, (exact.x - t.x, exact.y - t.y))
    }
}

fn shape_box(shape: &Shape) -> Option<Rect<f64>> {
    match shape {
        Shape::Road(points) => LineString::new(points.clone()).bounding_rect(),
        Shape::Area(p) => p.bounding_rect(),
        Shape::Pin(c) => Some(Rect::new(*c, *c)),
    }
}

fn moved(shape: &Shape, to: &impl Fn(Coord<f64>) -> Coord<f64>) -> Shape {
    match shape {
        Shape::Road(points) => Shape::Road(points.iter().map(|&c| to(c)).collect()),
        Shape::Area(p) => Shape::Area(p.map_coords(to)),
        Shape::Pin(c) => Shape::Pin(to(*c)),
    }
}

/// How many times the view's size a scene is, across and down: room to
/// move before the next is needed.
pub const WIDE: f64 = 3.0;

/// The graph for a scene round `view`: run at its centre and scale on a
/// screen [`WIDE`] times its size, its tiles as deep as the view's detail
/// (far out, a scene reads a few dozen shallow tiles, not a thousand deep
/// ones); and the place `(lng, lat)` it is run at.
pub fn grammar(grammar: &drawland_core::grammar::Grammar, view: &View) -> Result<(drawland_core::grammar::Grammar, (f64, f64)), String> {
    let (lng, lat) = geographic(view.center);
    let mut grammar = grammar.clone();
    let mut screen = view.screen;
    screen.width = ((screen.width as f64 * WIDE) as u32).min(8192);
    screen.height = ((screen.height as f64 * WIDE) as u32).min(8192);
    grammar.output.screen = Some(screen);
    grammar.output.scale.0 = view.per_unit * 1000.0 * lat.to_radians().cos();
    grammar.output.tile_zoom = Some(view.tile_zoom());
    grammar.output.fit_screen()?;
    if !grammar.output.warp.is_empty() {
        return Err("a screen that moves is web Mercator, north up, with no warp".into());
    }
    // The scene serves views within half a zoom step of its own (`covers`):
    // a layer shown at none of those zooms is left out, and with it what
    // only it reads (the heights painted far out fetch no elevation near).
    let zoom = view.frame().zoom;
    grammar.paint.retain(|p| (p.shown.minzoom.is_none_or(|z| z <= zoom + 0.5)) && p.shown.maxzoom.is_none_or(|z| z > zoom - 0.5));
    Ok((grammar.reached(), (lng, lat)))
}

/// A scene from its graph's layers (`grammar_run::paint` of [`grammar`]'s
/// graph, run at `output`).
pub fn from_layers(output: &drawland_core::output::Output, screen: drawland_core::paint::Screen, layers: Vec<drawland_core::grammar_run::Layer>) -> Result<Scene, String> {
    let view = View::of(output, screen).ok_or("a screen that moves is web Mercator, north up, with no warp")?;
    Ok(Scene::new(view, layers))
}

#[cfg(test)]
mod tests {
    use super::*;
    use drawland_core::paint::{FillPaint, Halo, Look, ScreenKind};

    /// What came and went: a name gone does not come back for [`HOLD`];
    /// one on show that the data drops is kept from memory for [`HOLD`],
    /// no longer.
    #[test]
    fn names_come_and_go_no_faster_than_the_hold() {
        use crate::place::{Held, Placed, Run};
        let layers = vec![Painted {
            id: "places".into(),
            look: Look::Text(drawland_core::paint::TextPaint::default()),
            halo: Halo(0, 0),
            shape: PaintShape::Names(vec![]),
        }];
        let run = |text: &str| Run { layer: 0, text: text.chars().collect(), x: 0, y: 0, down: false, at: (5.0, 5.0) };
        let shown = |names: &[&str]| Placed { runs: names.iter().map(|t| run(t)).collect(), marks: vec![] };
        let key = |t: &str| ("places".to_string(), t.to_string());
        let pins = HashMap::from([(key("Roma"), (12.5, 41.9))]);
        let mut r = Recall::default();
        let ground = |g: (f64, f64)| Some(g);
        r.keep_on_globe(&shown(&["Roma", "Bari"]), &layers, ground, 0.0, &Held::new(), &pins);
        assert!(r.globe_held(0.1).is_empty());
        // Bari goes at 0.2: held back until 1.2, free after.
        r.keep_on_globe(&shown(&["Roma"]), &layers, ground, 0.2, &Held::new(), &pins);
        assert!(r.globe_held(0.5).contains(&key("Bari")));
        assert!(r.globe_held(1.0).contains(&key("Bari")));
        assert!(!r.globe_held(1.3).contains(&key("Bari")));
        // Roma, on show, may be kept from memory at its place when the data
        // drops it; kept so from 0.3, no longer than until 1.3.
        assert_eq!(r.globe_keepable(0.3), vec![(key("Roma"), (12.5, 41.9))]);
        r.keep_on_globe(&shown(&["Roma"]), &layers, ground, 0.3, &Held::from([key("Roma")]), &pins);
        assert_eq!(r.globe_keepable(1.0).len(), 1);
        assert!(r.globe_keepable(1.4).is_empty(), "kept from memory a hold, no longer");
        // Its data back, it is on show as before, and keepable again later.
        r.keep_on_globe(&shown(&["Roma"]), &layers, ground, 1.5, &Held::new(), &pins);
        assert_eq!(r.globe_keepable(1.6).len(), 1);
        // Where it was, it is first tried again.
        assert_eq!(r.globe_hints(|g| Some(g)).get(&key("Roma")), Some(&vec![(5.0, 5.0)]));
    }

    fn square(x: f64, y: f64, s: f64) -> Polygon<f64> {
        Polygon::new(LineString::from(vec![(x, y), (x + s, y), (x + s, y + s), (x, y + s), (x, y)]), vec![])
    }

    #[test]
    fn a_view_is_the_scene_moved_and_scaled() {
        let wide = Screen { kind: ScreenKind::Bitmap, width: 40, height: 40, invert: false, palette: None, themed: true };
        let small = Screen { width: 10, height: 10, ..wide };
        let at = View::at(12.0, 45.0, 3000.0, wide);
        // A black square 4 pixels wide at the scene's middle.
        let solid = Look::Fill(FillPaint { pattern: Some("solid".into()), ..FillPaint::default() });
        let layers = vec![Painted { id: "a".into(), look: solid, halo: Halo(0, 0), shape: PaintShape::Area(MultiPolygon::new(vec![square(18.0, 18.0, 4.0)])) }.into()];
        let scene = Scene::new(at, layers);
        let black = |v: &View| match scene.render(v).0 {
            Picture::Bitmap(b) => (0..10).flat_map(|y| (0..10).map(move |x| (x, y))).filter(|&(x, y)| b.black(x, y)).collect::<Vec<_>>(),
            _ => unreachable!(),
        };
        // Same centre, a smaller screen: the square in its middle.
        let same = View { screen: small, ..at };
        assert_eq!(black(&same), (3..7).flat_map(|y| (3..7).map(move |x| (x, y))).collect::<Vec<_>>());
        // Moved two pixels east: the square two pixels west.
        let east = View { center: (at.center.0 + 2.0 * at.per_unit, at.center.1), ..same };
        assert_eq!(black(&east).first(), Some(&(1, 3)));
        // Twice as near: twice as big, still centred.
        let near = View { per_unit: at.per_unit / 2.0, ..same };
        assert_eq!(black(&near).len(), 64);
        // Moving on from a frame, half a pixel east: the map moved by a
        // whole pixel (or none), the picture said to be half a pixel off.
        let mut recall = Recall::default();
        let (_, off) = scene.render_recalling(&same, &mut recall, 0.0, true);
        assert!(off.0.abs() < 1e-9 && off.1.abs() < 1e-9, "a first frame is exact");
        let half = View { center: (at.center.0 + 0.5 * at.per_unit, at.center.1), ..same };
        let (_, off) = scene.render_recalling(&half, &mut recall, 0.0, true);
        assert!((off.0.abs() - 0.5).abs() < 1e-9 && off.1.abs() < 1e-9);
        // At a new scale, exact again.
        let (_, off) = scene.render_recalling(&View { per_unit: half.per_unit / 1.09, ..half }, &mut recall, 0.0, true);
        assert!(off.0.abs() < 1e-9 && off.1.abs() < 1e-9);
        assert_eq!(at.tile_zoom(), 15);
        assert!(View { per_unit: at.per_unit * 64.0, ..at }.tile_zoom() == 9);
        assert!(scene.covers(&same) && !scene.covers(&near) && !scene.covers(&View { center: (at.center.0 + 40.0 * at.per_unit, at.center.1), ..same }));
    }

    #[test]
    fn past_the_scene_is_the_sea_sounding() {
        // A scene of solid sea; seen four times farther out, the view past
        // its edge is the same sea, not paper, banded inverted (a band as
        // wide as the gap), and the bands run.
        let wide = Screen { kind: ScreenKind::Bitmap, width: 40, height: 40, invert: false, palette: None, themed: true };
        let at = View::at(12.0, 45.0, 3000.0, wide);
        let solid = Look::Fill(FillPaint { pattern: Some("solid".into()), ..FillPaint::default() });
        let all = square(0.0, 0.0, 40.0);
        let scene = Scene::new(at, vec![Painted { id: "water".into(), look: solid, halo: Halo(0, 0), shape: PaintShape::Area(MultiPolygon::new(vec![all])) }.into()]);
        let far = View { per_unit: at.per_unit * 4.0, ..at };
        let black = |t: f64| match scene.render_recalling(&far, &mut Recall::default(), t, true).0 {
            Picture::Bitmap(b) => (0..40).flat_map(|y| (0..40).map(move |x| (x, y))).filter(|&(x, y)| b.black(x, y)).collect::<Vec<_>>(),
            _ => unreachable!(),
        };
        let (now, later) = (black(0.0), black(0.3));
        assert!(now.len() > 400 && now.len() < 1300, "sea in bands, some of it inverted: {}", now.len());
        assert!(now != later, "the bands run");
    }

    #[test]
    fn patterns_hold_the_ground_as_it_pans_and_the_screen_as_it_zooms() {
        let screen = Screen { kind: ScreenKind::Text, width: 60, height: 20, invert: false, palette: None, themed: true };
        let at = View::at(12.0, 45.0, 3000.0, screen);
        let mut recall = Recall::default();
        let first = recall.origin(&at, at.origin());
        assert_eq!(first, at.origin(), "first, the world's own");
        // Three dots east: read three dots on.
        let east = View { center: (at.center.0 + 3.0 * at.per_unit * screen.dot(), at.center.1), ..at };
        assert_eq!(recall.origin(&east, east.origin()), (first.0 + 3, first.1));
        // Nearer: where it was on the screen, though the world's turns over.
        let near = View { per_unit: east.per_unit / 1.09, ..east };
        assert_ne!(near.origin(), (first.0 + 3, first.1));
        assert_eq!(recall.origin(&near, near.origin()), (first.0 + 3, first.1));
        // And from there on the ground again, at the new scale.
        let on = View { center: (near.center.0, near.center.1 - 2.0 * near.per_unit * screen.dot()), ..near };
        assert_eq!(recall.origin(&on, on.origin()), (first.0 + 3, first.1 + 2));
    }

    #[test]
    fn a_name_holds_its_ground_as_the_map_zooms() {
        let wide = Screen { kind: ScreenKind::Text, width: 180, height: 60, invert: false, palette: None, themed: true };
        let small = Screen { width: 60, height: 20, ..wide };
        let at = View::at(12.0, 45.0, 3000.0, wide);
        // A long road, a little crooked, from the screen's left to past its right.
        let pts: Vec<Coord<f64>> = (0..=21).map(|i| Coord { x: 72.0 + i as f64 * 5.0, y: 61.0 + if i % 2 == 0 { 0.0 } else { 0.3 } }).collect();
        let named = Named { text: "Calle Lunga".into(), rank: 0.5, extent: 1.0, shape: Shape::Road(pts), feature: 0 };
        let look = Look::Text(drawland_core::paint::TextPaint { spacing: 1000, ..Default::default() });
        let scene = Scene::new(at, vec![Painted { id: "n".into(), look, halo: Halo(0, 0), shape: PaintShape::Names(vec![named]) }.into()]);
        // Where the name starts on the screen, in columns from its middle.
        let start = |v: &View, recall: &mut Recall| match scene.render_recalling(v, recall, 0.0, true).0 {
            Picture::Text(t) => t.txt().lines().find_map(|l| l.find("Calle").map(|i| l[..i].chars().count() as f64 - 30.0)).unwrap(),
            _ => unreachable!(),
        };
        let (mut kept, mut fresh) = (Recall::default(), 0);
        let mut v = View { screen: small, ..at };
        let mut was = start(&v, &mut kept);
        for _ in 0..8 {
            let k = 2f64.powf(0.125);
            v.per_unit /= k;
            // The name's middle, five and a half letters on, moved with the ground.
            let want = (was + 5.5) * k - 5.5;
            let now = start(&v, &mut kept);
            assert!((now - want).abs() <= 1.0, "kept: {now} for {want}");
            fresh += ((start(&v, &mut Recall::default()) - want).abs() > 1.0) as usize;
            was = now;
        }
        assert!(fresh > 0, "unkept, the name hops");
    }
}
