//! The screen styles beside a profile, found on the disk: what `drawland
//! term` and `drawland serve` offer in their style menus.

use drawland_core::paint::ScreenKind;
use drawland_grid::chrome::{screen_kind, Style};
use std::path::{Path, PathBuf};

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

    #[test]
    fn the_screen_styles_in_configs_are_found_own_first() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../configs");
        let all = beside(&root.join("terminal.js"), None);
        assert_eq!(all.first().map(|s| s.style.name.as_str()), Some("terminal"));
        assert!(all.iter().any(|s| s.style.name == "1-bit"));
        let bitmaps = beside(&root.join("1-bit.js"), Some(ScreenKind::Bitmap));
        assert!(bitmaps.iter().all(|s| s.style.kind == ScreenKind::Bitmap) && !bitmaps.is_empty());
    }

    /// A scene keeps the layers shown at its zooms and what they read: the
    /// heights the 1-bit style paints only far out ask for no elevation near.
    #[test]
    fn a_scene_near_leaves_out_the_heights_painted_far() {
        let source = include_str!("../term/day.js");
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
