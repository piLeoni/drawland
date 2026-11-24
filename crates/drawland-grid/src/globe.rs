//! A moving screen zoomed far out becomes a globe, as draw.land's page
//! does: past [`FAR_KM`] of ground across the screen's shorter side, the
//! graph is drawn in the orthographic projection round the view's centre
//! (`drawland_core::ortho`), and what lies past the globe's rim is cleared
//! ([`crate::Picture::globe`]). Nearer, web Mercator and the moving
//! scene as before; at that width the two differ little in the middle.

use crate::place::Held;
use crate::{Picture, Recall, View};
use drawland_core::grammar::Grammar;
use drawland_core::grammar_run::{Layer, PaintShape, Painted};
use drawland_core::labels::{Named, Shape};
use drawland_core::ortho::RADIUS;
use drawland_core::output::Output;
use drawland_core::paint::Screen;
use drawland_core::profile::ProjectionMode;

/// Ground across the screen's shorter side, km, past which it is a globe.
pub const FAR_KM: f64 = 4000.0;

/// The ground a unit spans, mm (true at the centre), from a view.
pub fn scale_of(view: &View) -> f64 {
    let (_, lat) = crate::scene::geographic(view.center);
    view.per_unit * 1000.0 * lat.to_radians().cos()
}

/// Whether a screen `units` across and down, a unit spanning `scale` mm,
/// is drawn as a globe.
pub fn far(scale: f64, (w, h): (f64, f64)) -> bool {
    scale / 1e6 * w.min(h) > FAR_KM
}

/// Whether `view` is drawn as a globe.
pub fn far_view(view: &View) -> bool {
    far(scale_of(view), view.screen.size())
}

/// The graph's output made a globe round its centre.
pub fn make(grammar: &mut Grammar) {
    grammar.output.projection = ProjectionMode::Proj("+proj=ortho +lat_0={lat} +lon_0={lng}".into());
}

/// The share of the screen's shorter side the whole globe takes at the
/// farthest zoom: the rest is room round it.
pub const WHOLE: f64 = 0.85;

/// The nearest a screen zooms in: ten centimetres a unit.
pub const NEAREST: f64 = 100.0;

/// The farthest a screen `units` across and down zooms out, mm a unit: the
/// whole globe on it, with room round it, whatever its size.
pub fn farthest((w, h): (f64, f64)) -> f64 {
    2.0 * RADIUS * 1000.0 / (WHOLE * w.min(h).max(1.0))
}

/// `scale` held between [`NEAREST`] and [`farthest`].
pub fn clamp(scale: f64, units: (f64, f64)) -> f64 {
    scale.clamp(NEAREST, farthest(units).max(NEAREST))
}

/// The globe's radius in units, a unit spanning `scale` mm.
pub fn radius(scale: f64) -> f64 {
    RADIUS / (scale / 1000.0)
}

/// The graph for a globe of `view`: in the orthographic projection round
/// its centre, on the view's own screen, its tiles a few levels deep; and
/// the place `(lng, lat)` it is painted at, and the globe's radius in units.
pub fn grammar(grammar: &Grammar, view: &View) -> Result<(Grammar, (f64, f64), f64), String> {
    let center = crate::scene::geographic(view.center);
    let mut grammar = grammar.clone();
    make(&mut grammar);
    grammar.output.screen = Some(view.screen);
    let scale = scale_of(view);
    grammar.output.scale.0 = scale;
    grammar.output.tile_zoom = Some(view.tile_zoom());
    grammar.output.fit_screen()?;
    Ok((grammar, center, radius(scale)))
}

/// A globe painted from its graph's layers (`grammar_run::paint` of
/// [`grammar`]'s graph), its rim `radius` units round the screen's middle,
/// cut there, its names (with `names` on) running on past it, the stars
/// behind it as they stand at `unix` seconds. Each name is first tried
/// where it was on the Earth the frame before (`recall`, at `now` seconds
/// by the host's clock), so as the globe turns the names turn with it, and
/// those shown keep their place over ones coming in: they neither hop from
/// side to side nor blink in and out.
#[allow(clippy::too_many_arguments)]
pub fn paint(output: &Output, screen: &Screen, layers: Vec<Layer>, radius: f64, names: bool, recall: &mut Recall, now: f64, unix: f64) -> Picture {
    let mut layers = crate::resolved(output, layers);
    if !names {
        layers.retain(|l| !matches!(l.shape, PaintShape::Names(_)));
    }
    let origin = crate::origin(output, screen);
    let orbit = Orbit::new(output.center, radius, screen);
    let cell = screen.cell();
    let key = |l: &Painted, n: &Named| (l.id.clone(), n.text.clone());
    // Each name's place, on the Earth.
    let mut pins = std::collections::HashMap::new();
    for l in &layers {
        if let PaintShape::Names(ns) = &l.shape {
            for n in ns {
                if let Shape::Pin(c) = n.shape {
                    if let Some(g) = orbit.ground((c.x / cell.0, c.y / cell.1)) {
                        pins.insert(key(l, n), g);
                    }
                }
            }
        }
    }
    // A name on show that this frame's data lacks (its tiles read
    // otherwise) is put back from memory at its place, for a moment.
    let mut kept = Held::new();
    for (k, pin) in recall.globe_keepable(now) {
        if pins.contains_key(&k) {
            continue;
        }
        let Some(g) = orbit.grid(pin) else { continue };
        let Some(l) = layers.iter_mut().find(|l| l.id == k.0 && matches!(l.shape, PaintShape::Names(_))) else { continue };
        if let PaintShape::Names(ns) = &mut l.shape {
            ns.push(Named { text: k.1.clone(), rank: 1.0, extent: 1.0, shape: Shape::Pin(geo::Coord { x: g.0 * cell.0, y: g.1 * cell.1 }), feature: 0 });
        }
        pins.insert(k.clone(), pin);
        kept.insert(k);
    }
    let hints = recall.globe_hints(|ll| orbit.grid(ll));
    let held = recall.globe_held(now);
    let (mut picture, placed) = crate::render_hinted(screen, origin, &layers, &hints, &held);
    recall.keep_on_globe(&placed, &layers, |g| orbit.ground(g), now, &kept, &pins);
    // The names alone, placed where they are with the map: placing reads
    // the names and nothing under them.
    let names = names.then(|| {
        let names: Vec<_> = layers.iter().filter(|l| matches!(l.shape, PaintShape::Names(_))).cloned().collect();
        crate::render_hinted(screen, origin, &names, &hints, &held).0
    });
    picture.globe(radius, names.as_ref(), &crate::Sky { lng: output.center.0, lat: output.center.1, unix });
    picture
}

/// A globe on a screen: the orthographic projection round `center`, the
/// Earth `radius` units round the screen's middle, as a globe is painted;
/// between the Earth (`(lng, lat)`) and the screen's grid (pixels, or
/// characters).
struct Orbit {
    lng0: f64,
    lat0: f64,
    radius: f64,
    middle: (f64, f64),
    cell: (f64, f64),
}

impl Orbit {
    fn new(center: (f64, f64), radius: f64, screen: &Screen) -> Orbit {
        let (w, h) = screen.size();
        Orbit { lng0: center.0.to_radians(), lat0: center.1.to_radians(), radius, middle: (w / 2.0, h / 2.0), cell: screen.cell() }
    }

    /// Where `(lng, lat)` shows, in grid units; `None` round the back.
    fn grid(&self, (lng, lat): (f64, f64)) -> Option<(f64, f64)> {
        let (l, p) = ((lng.to_radians() - self.lng0), lat.to_radians());
        let facing = self.lat0.sin() * p.sin() + self.lat0.cos() * p.cos() * l.cos();
        if facing <= 0.05 {
            return None;
        }
        let x = self.radius * p.cos() * l.sin();
        let y = self.radius * (self.lat0.cos() * p.sin() - self.lat0.sin() * p.cos() * l.cos());
        Some(((self.middle.0 + x) / self.cell.0, (self.middle.1 - y) / self.cell.1))
    }

    /// The ground under grid units `g`; `None` off the Earth.
    fn ground(&self, g: (f64, f64)) -> Option<(f64, f64)> {
        let (x, y) = (g.0 * self.cell.0 - self.middle.0, self.middle.1 - g.1 * self.cell.1);
        let rho = x.hypot(y);
        if rho >= self.radius {
            return None;
        }
        if rho < 1e-9 {
            return Some((self.lng0.to_degrees(), self.lat0.to_degrees()));
        }
        let c = (rho / self.radius).asin();
        let lat = (c.cos() * self.lat0.sin() + y * c.sin() * self.lat0.cos() / rho).asin();
        let lng = self.lng0 + (x * c.sin()).atan2(rho * self.lat0.cos() * c.cos() - y * self.lat0.sin() * c.sin());
        Some((lng.to_degrees(), lat.to_degrees()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use drawland_core::paint::ScreenKind;

    #[test]
    fn a_place_goes_to_the_screen_and_back() {
        let screen = Screen { kind: ScreenKind::Text, width: 120, height: 40, invert: false, palette: None, themed: true };
        let o = Orbit::new((12.0, 45.0), 30.0, &screen);
        // The centre is the middle of the screen; a cell is one unit across, two down.
        assert_eq!(o.grid((12.0, 45.0)), Some((60.0, 20.0)));
        for p in [(20.0, 50.0), (-5.0, 30.0), (40.0, 70.0)] {
            let g = o.grid(p).unwrap();
            let back = o.ground(g).unwrap();
            assert!((back.0 - p.0).abs() < 1e-6 && (back.1 - p.1).abs() < 1e-6, "{p:?} → {g:?} → {back:?}");
        }
        // East is right, north is up; round the back is nowhere.
        assert!(o.grid((15.0, 45.0)).unwrap().0 > 60.0 && o.grid((12.0, 50.0)).unwrap().1 < 20.0);
        assert_eq!(o.grid((-168.0, -45.0)), None);
    }

    #[test]
    fn far_out_is_a_globe() {
        let screen = Screen { kind: ScreenKind::Bitmap, width: 800, height: 480, invert: false, palette: None, themed: true };
        assert!(!far_view(&View::at(12.0, 45.0, 3000.0, screen)), "a city");
        assert!(far_view(&View::at(12.0, 45.0, 20_000_000.0, screen)), "20 km a pixel: 9600 km");
        // 100 km a pixel: the globe is 128 pixels round.
        assert!((radius(100_000_000.0) - 63.78).abs() < 0.01);
        // As far out as it goes, the whole globe is on any screen, and far.
        for size in [(128.0, 64.0), (800.0, 480.0), (120.0, 88.0), (4096.0, 4096.0)] {
            let s = farthest(size);
            assert!((2.0 * radius(s) - WHOLE * size.0.min(size.1)).abs() < 1e-6);
            assert!(far(s, size) && clamp(1e12, size) == s && clamp(1.0, size) == NEAREST);
        }
    }
}
