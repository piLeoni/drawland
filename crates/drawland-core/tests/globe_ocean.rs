//! The world's ocean on a globe seen from the Pacific, the antimeridian in
//! sight: the sea on both sides of it is drawn.

use drawland_core::ortho::Ortho;
use geo::{Contains, Coord, Geometry, LineString, Point, Polygon};

/// OpenFreeMap's ocean at zoom 3 as the tiles give it once joined: one
/// polygon from −180° to 180°, the continents as holes (simplified).
fn world_ocean() -> Polygon<f64> {
    let d: serde_json::Value = serde_json::from_str(include_str!("data/world-ocean-z3.json")).unwrap();
    let ring = |r: &serde_json::Value| LineString::from(r.as_array().unwrap().iter().map(|p| (p[0].as_f64().unwrap(), p[1].as_f64().unwrap())).collect::<Vec<_>>());
    Polygon::new(ring(&d["exterior"]), d["holes"].as_array().unwrap().iter().map(ring).collect())
}

#[test]
fn seen_from_the_pacific_the_sea_past_the_antimeridian_is_drawn() {
    // Its ring runs down 180° and, far round it, up −180°: one line on the
    // sphere. Cut at the horizon, that made a piece whose outside ran along
    // itself, and the union of the pieces (as `areas.polygons` takes them)
    // dropped it: the sea east of 180° went white.
    let (lon0, lat0) = (-168.48978, -0.86525);
    let o = Ortho::new(lon0, lat0);
    let ocean = world_ocean();
    let Geometry::MultiPolygon(m) = o.visible(&Geometry::Polygon(ocean.clone())) else { panic!() };
    let flat = |r: &LineString<f64>| LineString::from(r.0.iter().map(|c| o.forward(c.x, c.y)).collect::<Vec<_>>());
    let pieces: Vec<Polygon<f64>> = m.0.iter().map(|p| Polygon::new(flat(p.exterior()), p.interiors().iter().map(flat).collect())).collect();
    let joined = drawland_core::geom::union_all(&pieces);
    let (sl, cl) = (lat0.to_radians().sin(), lat0.to_radians().cos());
    let (mut sea, mut drawn, mut east, mut east_drawn) = (0, 0, 0, 0);
    for lat in (-75..=75).step_by(3) {
        for d in (-87..=87).step_by(3) {
            let lng = lon0 + d as f64;
            let lng = if lng < -180.0 { lng + 360.0 } else { lng };
            let (l, p) = ((lng - lon0).to_radians(), (lat as f64).to_radians());
            if sl * p.sin() + cl * p.cos() * l.cos() < 0.1 || !ocean.contains(&Point::new(lng, lat as f64)) {
                continue;
            }
            let (x, y) = o.forward(lng, lat as f64);
            let here = joined.contains(&Coord { x, y });
            sea += 1;
            drawn += here as usize;
            if lng < 0.0 {
                east += 1;
                east_drawn += here as usize;
            }
        }
    }
    assert!(east > 500, "the sea east of 180° is in sight: {east}");
    assert!(east_drawn * 100 >= east * 99, "east of 180°: {east_drawn} of {east} drawn");
    assert!(drawn * 100 >= sea * 99, "{drawn} of {sea} drawn");
}
