//! The styles: the ones built in (`styles/`, the draw.land gallery's, one
//! copy for the command line, the packages and the web page), and the
//! screen styles beside a profile, found on the disk: what `drawland term`
//! and `drawland serve` offer in their style menus.

use drawland_core::paint::ScreenKind;
use drawland_grid::chrome::{screen_kind, Style};
use std::path::{Path, PathBuf};

/// The built-in styles by name (`drawland city-grain`, `view({ … }, "city-grain")`):
/// the draw.land gallery's, in `styles/`.
pub const BUILT_IN: [(&str, &str); 24] = [
    ("afghan-rug", include_str!("../styles/afghan-rug.js")),
    ("beton-brut", include_str!("../styles/beton-brut.js")),
    ("bit-part", include_str!("../styles/bit-part.js")),
    ("character-actor", include_str!("../styles/character-actor.js")),
    ("city-grain", include_str!("../styles/city-grain.js")),
    ("cookie-cutter", include_str!("../styles/cookie-cutter.js")),
    ("day-job", include_str!("../styles/day-job.js")),
    ("dead-reckoning", include_str!("../styles/dead-reckoning.js")),
    ("green-screen", include_str!("../styles/green-screen.js")),
    ("karl-the-fog", include_str!("../styles/karl-the-fog.js")),
    ("lead-line", include_str!("../styles/lead-line.js")),
    ("lights-out", include_str!("../styles/lights-out.js")),
    ("looking-glass", include_str!("../styles/looking-glass.js")),
    ("napkin-sketch", include_str!("../styles/napkin-sketch.js")),
    ("red-pencil", include_str!("../styles/red-pencil.js")),
    ("rush-hour", include_str!("../styles/rush-hour.js")),
    ("salt-and-stone", include_str!("../styles/salt-and-stone.js")),
    ("schoolroom-atlas", include_str!("../styles/schoolroom-atlas.js")),
    ("shaky-ground", include_str!("../styles/shaky-ground.js")),
    ("sixteen-candles", include_str!("../styles/sixteen-candles.js")),
    ("sixty-five-north", include_str!("../styles/sixty-five-north.js")),
    ("square-one", include_str!("../styles/square-one.js")),
    ("tree-line", include_str!("../styles/tree-line.js")),
    ("true-north", include_str!("../styles/true-north.js")),
];

/// The built-in style called `name`.
pub fn built_in(name: &str) -> Option<&'static str> {
    BUILT_IN.iter().find(|(n, _)| *n == name).map(|(_, s)| *s)
}

/// The title a style gives itself (`title("City grain")`).
pub fn title_of(source: &str) -> Option<&str> {
    let rest = &source[source.find("title(\"")? + 7..];
    Some(&rest[..rest.find('"')?])
}

/// A screen style and the file it is read from.
#[derive(Clone, Debug)]
pub struct Found {
    pub style: Style,
    pub path: PathBuf,
}

/// The screen styles beside `path` (its folder's `.js` and `.ts` files
/// whose output is a screen), `path`'s own first; of `kind` when given.
pub fn beside(path: &Path, kind: Option<ScreenKind>) -> Vec<Found> {
    let dir = path.parent().filter(|d| !d.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let mut found: Vec<Found> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "js" || e == "ts"))
        .filter_map(|p| {
            let text = std::fs::read_to_string(&p).ok()?;
            let kind = screen_kind(&text)?;
            let name = p.file_stem()?.to_string_lossy().into_owned();
            let file = p.file_name()?.to_string_lossy().into_owned();
            Some(Found { style: Style { name, file, kind }, path: p })
        })
        .filter(|s| kind.is_none_or(|k| k == s.style.kind))
        .collect();
    found.sort_by(|a, b| a.style.name.cmp(&b.style.name));
    let own = path.file_stem().map(|s| s.to_string_lossy().into_owned());
    if let Some(i) = found.iter().position(|s| Some(&s.style.name) == own.as_ref()) {
        let s = found.remove(i);
        found.insert(0, s);
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Where the built-in styles are published, read by address.
    const REPOSITORY: &str = "https://raw.githubusercontent.com/piLeoni/drawland/main/crates/drawland/styles/";

    /// Every built-in style runs, and the folder and the table agree.
    #[test]
    fn every_built_in_style_runs() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("styles");
        let mut on_disk: Vec<String> = std::fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .filter_map(|e| e.file_name().to_str()?.strip_suffix(".js").map(str::to_string))
            .collect();
        on_disk.sort();
        let listed: Vec<String> = BUILT_IN.iter().map(|(n, _)| n.to_string()).collect();
        assert_eq!(on_disk, listed, "styles/ and BUILT_IN list the same styles");
        // A style built on another by its address in this repository reads
        // it here, as committed beside it.
        let local = dir.clone();
        let fetch: crate::Fetch = std::rc::Rc::new(move |url: &str| {
            let name = url.strip_prefix(REPOSITORY).ok_or_else(|| format!("{url}: not fetched in tests"))?;
            std::fs::read_to_string(local.join(name)).map_err(|e| format!("{url}: {e}"))
        });
        let host = drawland_script::Host { styles: Some(crate::styles_from(&dir, Some(fetch))), ..Default::default() };
        for (name, source) in BUILT_IN {
            drawland_script::evaluate_in(source, &host).unwrap_or_else(|e| panic!("{name}: {e}"));
        }
    }

    /// A view's style by name: beside the profile first, then built in; a
    /// URL downloaded, a `.ts` one with its types taken out.
    #[test]
    fn a_style_by_name_is_found_beside_then_built_in_then_by_url() {
        let dir = std::env::temp_dir().join(format!("drawland-styles-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("city-grain.js"), "// mine").unwrap();
        let fetch: crate::Fetch = std::rc::Rc::new(|url: &str| Ok(format!("const x: number = 1 // {url}")));
        let styles = crate::styles_from(&dir, Some(fetch));
        assert_eq!(styles("city-grain").unwrap(), "// mine", "beside the profile wins");
        assert!(styles("karl-the-fog").unwrap().contains("Karl the Fog"), "then built in");
        assert!(styles("nope").unwrap_err().contains("drawland styles"));
        assert!(styles("https://example.com/a.js").unwrap().contains("x: number"), "a .js is read as it is");
        let ts = styles("https://example.com/a.ts?v=1").unwrap();
        assert!(!ts.contains(": number") && ts.contains("const x"), "a .ts has its types taken out: {ts}");
        assert!(crate::styles_in(&dir)("https://example.com/a.js").unwrap_err().contains("no styles by URL"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_screen_styles_in_styles_are_found_own_first() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("styles");
        let all = beside(&root.join("character-actor.js"), None);
        assert_eq!(all.first().map(|s| s.style.name.as_str()), Some("character-actor"));
        assert!(all.iter().any(|s| s.style.name == "bit-part"));
        assert!(all.iter().all(|s| s.style.name != "city-grain"), "paper styles are not screens");
        let bitmaps = beside(&root.join("bit-part.js"), Some(ScreenKind::Bitmap));
        assert!(bitmaps.iter().all(|s| s.style.kind == ScreenKind::Bitmap) && !bitmaps.is_empty());
    }

    /// A scene keeps the layers shown at its zooms and what they read: the
    /// heights the 1-bit style paints only far out ask for no elevation near.
    #[test]
    fn a_scene_near_leaves_out_the_heights_painted_far() {
        let source = include_str!("../styles/day-job.js");
        let grammar = drawland_script::evaluate(source).unwrap();
        assert!(grammar.draws_terrain(), "the style paints heights far out");
        let screen = grammar.output.screen.unwrap();
        let scene = |metres_a_pixel: f64| {
            let view = drawland_grid::View::at(-73.98, 40.75, metres_a_pixel * 1000.0, screen);
            drawland_grid::scene::grammar(&grammar, &view).unwrap().0
        };
        let near = scene(8.0);
        assert!(!near.draws_terrain(), "near: no heights painted, no elevation fetched");
        assert!(near.paint.iter().all(|p| !["hills", "highlands", "mountains"].contains(&p.id.as_str())));
        assert!(near.paint.iter().any(|p| p.id == "streets"), "what shows near stays");
        let far = scene(3000.0);
        assert!(far.draws_terrain(), "far: the heights are painted");
    }
}
