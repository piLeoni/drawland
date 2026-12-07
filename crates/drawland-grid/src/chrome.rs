//! The interface round a screen's map, the same in `drawland term` (a
//! terminal), `drawland serve` and draw.land's `/pixel` and `/terminal`
//! (pages): what its bar, menus, column and status line hold ([`model`]),
//! laid out and drawn by [`crate::ui`], and what a page is sent of it
//! ([`page`]). The state it shows ([`Ui`]) is the host's.

use crate::ui::{bitmap_font, Button, Chrome, Line, Menu, Model, Palette, Pixels, OWN_COLOURS, THEMES};
use drawland_core::paint::ScreenKind;

pub const REPO: &str = "https://github.com/piLeoni/drawland";
pub const DOCS: &str = "https://draw.land/docs";
pub const EDITOR: &str = "https://draw.land/studio";
pub const SITE: &str = "https://draw.land/";

/// The places a screen's search shows.
pub const SEARCH_LIMIT: usize = 5;

/// A place a search found: its name, where it is, and its box (south,
/// north, west, east, degrees), which the map is fitted to ([`fit`]).
#[derive(Clone, Debug, PartialEq)]
pub struct Match {
    pub name: String,
    pub lat: f64,
    pub lng: f64,
    pub bbox: [f64; 4],
}

impl Match {
    /// Its action: `go:lat,lng,south,north,west,east`.
    pub fn action(&self) -> String {
        let [s, n, w, e] = self.bbox;
        format!("go:{},{},{s},{n},{w},{e}", self.lat, self.lng)
    }

    /// A match from its action's argument.
    pub fn from_action(arg: &str) -> Option<Match> {
        let v: Vec<f64> = arg.split(',').map(|x| x.parse().ok()).collect::<Option<_>>()?;
        let [lat, lng, s, n, w, e] = v[..] else { return None };
        Some(Match { name: String::new(), lat, lng, bbox: [s, n, w, e] })
    }
}

/// The scale (mm a unit) that shows `bbox` (south, north, west, east) on a
/// screen `units` across and down, with room round it: no nearer than a
/// metre a unit, a building found shown with its street.
pub fn fit(bbox: [f64; 4], lat: f64, units: (f64, f64)) -> f64 {
    let [s, n, w, e] = bbox;
    let across = (e - w).abs() * 111_320.0 * lat.to_radians().cos();
    let down = (n - s).abs() * 110_574.0;
    (1.25 * 1000.0 * (across / units.0.max(1.0)).max(down / units.1.max(1.0))).max(1000.0)
}

/// What the interface shows and how: the host keeps it, actions change it.
#[derive(Clone, Debug, PartialEq)]
pub struct Ui {
    /// The menu dropped down, by id.
    pub open: Option<String>,
    /// The column on the right is open.
    pub column: bool,
    /// One of [`THEMES`] (the page's, the map in its colours unless the
    /// style keeps its own), or on text [`OWN_COLOURS`].
    pub theme: String,
    /// The style drawn, by name.
    pub style: String,
    /// A page's size: a text cell's font px, a bitmap pixel's device px.
    pub size: Option<u32>,
    /// The sizes the page's window allows (empty: all): those that leave
    /// room for the map and the column beside it.
    pub sizes: Vec<u32>,
    /// The map's names shown (on a globe they run on past its rim).
    pub names: bool,
    /// The rows the column is scrolled by.
    pub scroll: usize,
    /// The search: what is typed, whether it is being typed (keys go to it),
    /// the places it found, and a word on it (looking, nothing found).
    pub query: String,
    pub typing: bool,
    pub found: Vec<Match>,
    pub note: Option<String>,
}

impl Ui {
    /// The size the page is at: the one asked for, or the largest the window
    /// allows under it (the smallest allowed when none is under it).
    pub fn size_in(&self, bitmap: bool) -> u32 {
        let want = self.size.unwrap_or(if bitmap { 1 } else { 14 });
        if self.sizes.is_empty() || self.sizes.contains(&want) {
            return want;
        }
        self.sizes.iter().copied().filter(|&s| s <= want).max().or_else(|| self.sizes.iter().copied().min()).unwrap_or(want)
    }

    /// The coarsest size the window allows ([`Ui::sizes`]): the largest
    /// pixel or font, the fewest units to paint.
    pub fn coarsest(&self) -> Option<u32> {
        self.sizes.iter().copied().max()
    }

    pub fn new(style: &str, kind: ScreenKind) -> Ui {
        Ui {
            open: None,
            column: false,
            theme: if kind == ScreenKind::Bitmap { "paper" } else { OWN_COLOURS }.into(),
            style: style.into(),
            size: None,
            sizes: Vec::new(),
            names: true,
            scroll: 0,
            query: String::new(),
            typing: false,
            found: Vec::new(),
            note: None,
        }
    }

    /// Apply a pressed action that is the interface's own (menus, the
    /// column, theme, style, size); `false` for the host's (zoom, edit,
    /// links) or none at all.
    pub fn act(&mut self, action: &str) -> bool {
        let (verb, arg) = action.split_once(':').unwrap_or((action, ""));
        let menu_was_open = self.open.take();
        match verb {
            "open" => self.open = (menu_was_open.as_deref() != Some(arg)).then(|| arg.to_string()),
            "column" => self.column = !self.column,
            "theme" => self.theme = arg.into(),
            "style" => self.style = arg.into(),
            "size" => self.size = arg.parse().ok(),
            "names" => self.names = arg != "off",
            // The search field pressed (or `/`): keys type in it, the column open.
            "search" => {
                self.typing = true;
                self.column = true;
            }
            // Relative, rows: held to what the column has when it is laid out.
            "scroll" => self.scroll = self.scroll.saturating_add_signed(arg.parse().unwrap_or(0)),
            "none" => {
                self.open = menu_was_open;
                return true;
            }
            _ => return false,
        }
        true
    }

    /// The search as a page tells it (`/chrome`'s `query`, `typing=1`, the
    /// places found as `/search` answered them, `[[name, lat, lng, south,
    /// north, west, east], …]`, and `note`), each read by `get`.
    pub fn search_from(&mut self, get: impl Fn(&str) -> Option<String>) {
        self.query = get("query").unwrap_or_default();
        self.typing = get("typing").as_deref() == Some("1");
        self.note = get("note").filter(|n| !n.is_empty());
        let found: Vec<(String, f64, f64, f64, f64, f64, f64)> = get("found").and_then(|f| serde_json::from_str(&f).ok()).unwrap_or_default();
        self.found = found.into_iter().map(|(name, lat, lng, s, n, w, e)| Match { name, lat, lng, bbox: [s, n, w, e] }).collect();
    }

    /// A key's action, `None` for keys the interface leaves to the host.
    pub fn key(&self, key: char) -> Option<String> {
        Some(match key {
            's' => "open:style".into(),
            't' => "open:theme".into(),
            'f' => "open:size".into(),
            'p' | '\\' => "column".into(),
            'n' => format!("names:{}", if self.names { "off" } else { "on" }),
            '/' => "search".into(),
            _ => return None,
        })
    }
}

/// A screen style the interface offers: its name, the file it is read from
/// (shown in the column), its screen.
#[derive(Clone, Debug)]
pub struct Style {
    pub name: String,
    pub file: String,
    pub kind: ScreenKind,
}

/// The screen a script's text asks for, by a look at its `screen: { kind }`
/// without running it.
pub fn screen_kind(text: &str) -> Option<ScreenKind> {
    // Each `screen:` in turn: a comment's ("a 1-bit screen: the map") says nothing.
    text.match_indices("screen:").find_map(|(at, _)| {
        let rest = &text[at..text.len().min(at + 200)];
        let rest = &rest[..rest.find('}').unwrap_or(rest.len())];
        if rest.contains("\"text\"") || rest.contains("'text'") {
            Some(ScreenKind::Text)
        } else if rest.contains("\"bitmap\"") || rest.contains("'bitmap'") {
            Some(ScreenKind::Bitmap)
        } else {
            None
        }
    })
}

/// Which host draws the interface.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Host {
    /// `drawland term`: the terminal is the screen; it quits.
    Terminal,
    /// `drawland serve`: a page; its sizes and its window or screen fit.
    Page,
    /// draw.land's `/pixel` and `/terminal`: a page as `drawland serve`'s,
    /// its bar only draw.land (back to the site), its styles not files (no
    /// `reload`); a bitmap at the coarsest pixel its window allows
    /// ([`Ui::coarsest`]), with no size to choose.
    Site,
}

impl Host {
    /// A page, in a browser: its sizes fit its window.
    pub fn page(self) -> bool {
        self != Host::Terminal
    }
}

/// What the status line and the column say of the map now.
pub struct Now<'a> {
    pub lat: f64,
    pub lng: f64,
    /// Ground a unit spans, mm.
    pub scale: f64,
    pub kind: ScreenKind,
    /// Units across and down.
    pub size: (u32, u32),
    /// The last frame's time, ms, and whether a wider scene is coming.
    pub ms: Option<u64>,
    pub loading: bool,
    /// The last error, shown in the status line.
    pub error: Option<&'a str>,
}

/// The ground a unit spans, from the scale (mm a unit).
pub fn ground(scale: f64, kind: ScreenKind) -> String {
    let unit = match kind {
        ScreenKind::Bitmap => "pixel",
        ScreenKind::Text => "character",
    };
    match scale / 1000.0 {
        m if m >= 1000.0 => format!("{:.1} km a {unit}", m / 1000.0),
        m if m >= 10.0 => format!("{m:.0} m a {unit}"),
        m => format!("{m:.1} m a {unit}"),
    }
}

pub const TEXT_SIZES: &[u32] = &[10, 12, 14, 16, 20, 24];
pub const PIXEL_SIZES: &[u32] = &[1, 2, 3, 4, 6, 8];

/// The interface for `ui`, the styles there are, and the map `now`.
pub fn model(ui: &Ui, styles: &[Style], now: &Now, host: Host) -> Model {
    let bitmap = now.kind == ScreenKind::Bitmap;
    let site = host == Host::Site;
    // A size to choose: on a page, but not a bitmap on the site.
    let sized = host.page() && !(site && bitmap);
    let mut menus = vec![Menu {
        id: "style".into(),
        title: "style".into(),
        key: Some('s'),
        label: format!("{} ▾", ui.style),
        short: format!("{}▾", ui.style),
        options: styles.iter().map(|s| Button::new(&s.name, format!("style:{}", s.name)).on(s.name == ui.style)).collect(),
        right: false,
    }];
    // The sizes on offer: those the window allows, and the size the page is
    // at, the largest of them under the one asked for.
    let all = if bitmap { PIXEL_SIZES } else { TEXT_SIZES };
    let sizes: Vec<u32> = all.iter().copied().filter(|s| ui.sizes.is_empty() || ui.sizes.contains(s)).collect();
    let sizes: &[u32] = if sizes.is_empty() { &all[..1] } else { &sizes };
    let size_label = |s: u32| if bitmap { format!("×{s}") } else { format!("{s}px") };
    if sized {
        let size = ui.size_in(bitmap);
        menus.push(Menu {
            id: "size".into(),
            title: if bitmap { "pixel" } else { "font" }.into(),
            key: Some('f'),
            label: format!("{} ▾", size_label(size)),
            short: format!("{}▾", size_label(size)),
            options: sizes.iter().map(|&s| Button::new(size_label(s), format!("size:{s}")).on(s == size)).collect(),
            right: false,
        });
    }
    // A theme colours the map too; on text `colour` leaves it the style's
    // (a 1-bit screen's own are paper's black and white).
    let own = (!bitmap).then_some(OWN_COLOURS);
    let themes: Vec<&str> = own.into_iter().chain(THEMES.iter().map(|(n, _)| *n)).collect();
    menus.push(Menu {
        id: "theme".into(),
        title: "theme".into(),
        key: Some('t'),
        label: format!("{} ▾", ui.theme),
        short: format!("{}▾", ui.theme),
        options: themes.iter().map(|t| Button::new(*t, format!("theme:{t}")).on(*t == ui.theme)).collect(),
        right: true,
    });

    let place = format!("{:.5}, {:.5}", now.lat, now.lng);
    let scale = ground(now.scale, now.kind);
    let status = match now.error {
        Some(e) => vec![e.to_string()],
        None => {
            let mut s = vec![place.clone(), scale.clone(), format!("{}×{}", now.size.0, now.size.1)];
            if let Some(ms) = now.ms {
                s.push(format!("{ms} ms"));
            }
            if now.loading {
                s.push("loading round it…".into());
            }
            s
        }
    };
    let mut keys: Vec<(String, String)> =
        [("/", "search"), ("s", "style"), ("t", "theme"), ("n", "names"), ("p", "panel"), ("e", "edit")].iter().map(|(k, d)| (k.to_string(), d.to_string())).collect();
    if host == Host::Terminal {
        keys.push(("q".into(), "quit".into()));
    }

    // Two cards: finding a place, and the map as it is shown.
    let column = ui.column.then(|| {
        let mut lines = vec![
            Line::Head("search".into()),
            // Blank rows round the field: on 1 bit its frame runs through them.
            Line::Blank,
            Line::Field { text: ui.query.clone(), hint: "/ a place".into(), action: "search".into(), typing: ui.typing },
        ];
        if ui.note.is_some() || !ui.found.is_empty() {
            lines.push(Line::Blank);
        }
        if let Some(note) = &ui.note {
            lines.push(Line::Dim(note.clone()));
        }
        for m in &ui.found {
            lines.push(Line::Pick(Button::new(&m.name, m.action())));
        }
        lines.push(Line::Head("map".into()));
        lines.push(Line::Text(place.clone()));
        lines.push(Line::Dim(scale.clone()));
        lines.push(Line::Blank);
        if let Some(s) = styles.iter().find(|s| s.name == ui.style && !s.file.is_empty()) {
            lines.push(Line::Dim(s.file.clone()));
        }
        let mut style = vec![Button::new("edit", "edit")];
        if !site {
            style.push(Button::new("reload", "reload"));
        }
        lines.push(Line::Choice("style".into(), style));
        lines.push(Line::Blank);
        lines.push(Line::Choice("names".into(), vec![Button::new("on", "names:on").on(ui.names), Button::new("off", "names:off").on(!ui.names)]));
        // The size is the bar's menu alone.
        lines
    });

    Model {
        // On the site the bar is draw.land alone, back to it; elsewhere the
        // site's bar, as the editor and the docs have it: the editor, the
        // docs, and this page lit.
        brand: if site { String::new() } else { "draw.land".into() },
        links: if site {
            vec![Button::new("draw.land", format!("link:{SITE}"))]
        } else {
            vec![
                Button::new("draw", format!("link:{EDITOR}")),
                Button::new("docs", format!("link:{DOCS}")),
                Button::new(if bitmap { "pixel" } else { "terminal" }, "none").on(true),
            ]
        },
        menus,
        right: vec![Button::new("GitHub ↗", format!("link:{REPO}"))],
        open: ui.open.clone(),
        column,
        // The column has its tab on the screen's edge.
        panel: true,
        scroll: ui.scroll,
        status,
        keys,
        // A bitmap page's bar is two rows, its words in the middle; a
        // terminal's row cannot be split.
        bar_rows: if bitmap && host.page() { 2 } else { 1 },
    }
}

/// A window this many CSS px wide or more is a desktop's: its sizes leave
/// room for the map beside the column. Narrower (a phone), the column is a
/// sheet over the map, and a size need only leave the sheet room.
const DESKTOP_PX: f64 = 760.0;
/// Cells across a desktop needs: the column's widest and the map beside it.
const DESKTOP_COLS: usize = 96;
/// Cells across a phone's sheet needs.
const PHONE_COLS: usize = 40;

/// The sizes ([`PIXEL_SIZES`] or [`TEXT_SIZES`]) a window `vw` × `vh` CSS
/// px at `dpr` device px to one allows: those whose screen is as many cells
/// across as its interface needs. The smallest is always allowed.
pub fn sizes_for(kind: ScreenKind, vw: f64, vh: f64, dpr: f64) -> Vec<u32> {
    let need = if vw >= DESKTOP_PX { DESKTOP_COLS } else { PHONE_COLS };
    let cols = |s: u32| -> usize {
        match kind {
            // The interface's font follows the screen's height.
            ScreenKind::Bitmap => {
                let (w, h) = ((vw * dpr / s as f64) as usize, (vh * dpr / s as f64) as usize);
                w / bitmap_font(h.max(1)).width
            }
            // A monospace character is about six tenths of its font size across.
            ScreenKind::Text => (vw / (0.6 * s as f64)) as usize,
        }
    };
    let all = if kind == ScreenKind::Bitmap { PIXEL_SIZES } else { TEXT_SIZES };
    let mut out: Vec<u32> = all.iter().copied().filter(|&s| cols(s) >= need).collect();
    if out.is_empty() {
        out.push(all[0]);
    }
    out
}

/// The interface as a page is sent it, on a grid `w` × `h` units: on
/// text, each row's runs `[text, fg, bg]` (or `[n]` cells of map); on a
/// bitmap, two planes a bit a pixel in base64, where it covers the map and
/// its ink there; with the zones a press acts on, the columns left to the
/// map (`free`), the column's scroll and the size the page is at.
pub fn page(ui: &Ui, model: &Model, kind: ScreenKind, w: usize, h: usize) -> serde_json::Value {
    let zones = |c: &Chrome| -> serde_json::Value { c.zones.iter().map(|z| serde_json::json!([z.x, z.y, z.w, z.h, z.action])).collect() };
    match kind {
        ScreenKind::Text => {
            let laid = Chrome::lay(model, w, h);
            let palette = Palette::named(&ui.theme);
            let rows: Vec<serde_json::Value> = laid
                .runs()
                .into_iter()
                .enumerate()
                .map(|(y, runs)| {
                    runs.into_iter()
                        .map(|(text, role)| match role {
                            None => serde_json::json!([text.chars().count()]),
                            Some(r) => {
                                let (fg, bg) = palette.at(r, y, laid.height);
                                serde_json::json!([text, fg.hex(), bg.hex()])
                            }
                        })
                        .collect()
                })
                .collect();
            serde_json::json!({ "cols": w, "rows": h, "cell": [1, 1], "free": laid.free, "scroll": laid.scroll, "size": ui.size_in(false), "runs": rows, "zones": zones(&laid) })
        }
        ScreenKind::Bitmap => {
            let font = bitmap_font(h);
            let (cols, rows) = ((w / font.width).max(1), (h / font.height).max(1));
            let laid = Chrome::lay(model, cols, rows);
            let pixels = Pixels::new(&laid, font);
            let palette = Palette::named(&ui.theme);
            // Two planes a bit a pixel, rows padded to a byte: where the
            // interface covers the map, and its ink there.
            let stride = w.div_ceil(8);
            let (mut cover, mut ink) = (vec![0u8; stride * h], vec![0u8; stride * h]);
            for y in 0..h {
                for x in 0..w {
                    if let Some(black) = pixels.at(x, y) {
                        cover[y * stride + x / 8] |= 0x80 >> (x % 8);
                        if black {
                            ink[y * stride + x / 8] |= 0x80 >> (x % 8);
                        }
                    }
                }
            }
            serde_json::json!({
                "cols": cols, "rows": rows, "cell": [font.width, font.height], "w": w, "h": h,
                // Pixels across left of the column.
                "free": if laid.free < cols { laid.free * font.width } else { w },
                "scroll": laid.scroll,
                "size": ui.size_in(true),
                "cover": base64(&cover), "ink": base64(&ink), "zones": zones(&laid),
                // The theme's colours, a pixel off and on.
                "colours": [palette.paper.hex(), palette.ink.hex()],
            })
        }
    }
}

/// Text cells as a page is sent them: each row a list of `[text, fg, bg]`
/// runs of one colour.
pub fn text_runs(t: &crate::Text) -> String {
    let colour = |c: Option<drawland_core::paint::Rgb>| c.map(|c| serde_json::Value::String(c.hex())).unwrap_or(serde_json::Value::Null);
    let rows: Vec<serde_json::Value> = (0..t.height)
        .map(|y| {
            let mut runs = Vec::new();
            let mut x = 0;
            while x < t.width {
                let c = *t.cell(x, y);
                let mut run = String::new();
                while x < t.width && t.cell(x, y).fg == c.fg && t.cell(x, y).bg == c.bg {
                    run.push(t.cell(x, y).char());
                    x += 1;
                }
                runs.push(serde_json::json!([run, colour(c.fg), colour(c.bg)]));
            }
            serde_json::Value::Array(runs)
        })
        .collect();
    serde_json::Value::Array(rows).to_string()
}

/// A frame as a page reads it, and its type: a 1-bit bitmap as PBM, one of
/// a palette's colours (or a theme's two) as an indexed PNG, text as its
/// runs ([`text_runs`]). `theme`: the page's, as the screen takes it
/// ([`drawland_core::paint::Screen::theme`]); see [`crate::Picture::themed`].
pub fn frame(picture: &crate::Picture, theme: Option<&str>) -> (Vec<u8>, &'static str) {
    let themed = theme.map(|t| picture.themed(t));
    match themed.as_ref().unwrap_or(picture) {
        crate::Picture::Bitmap(b) if b.palette.is_some() => (b.png().unwrap_or_default(), "image/png"),
        crate::Picture::Bitmap(b) => (b.pbm(), "image/x-portable-bitmap"),
        crate::Picture::Text(t) => (text_runs(t).into_bytes(), "application/json"),
    }
}

pub fn base64(bytes: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for c in bytes.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for k in 0..4 {
            if k <= c.len() {
                out.push(A[(n >> (18 - 6 * k) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_offers_the_sizes_that_leave_the_interface_room() {
        // A laptop's window: a pixel up to ×4 leaves the map room beside the
        // column, ×6 and ×8 would not; a font up to 20 px.
        let px = sizes_for(ScreenKind::Bitmap, 1235.0, 740.0, 2.0);
        assert_eq!(px.iter().max(), Some(&4), "{px:?}");
        let text = sizes_for(ScreenKind::Text, 1235.0, 740.0, 2.0);
        assert_eq!(text.iter().max(), Some(&20), "{text:?}");
        // A phone: the column is a sheet, which needs less across.
        let phone = sizes_for(ScreenKind::Text, 390.0, 844.0, 3.0);
        assert_eq!(phone.iter().max(), Some(&16), "{phone:?}");
        // However small the window, the smallest size is there.
        assert_eq!(sizes_for(ScreenKind::Bitmap, 100.0, 100.0, 1.0), vec![1]);
        // The page at a size too big for its window is at the largest under it.
        let mut ui = Ui::new("terminal", ScreenKind::Text);
        ui.size = Some(24);
        ui.sizes = text;
        assert_eq!(ui.size_in(false), 20);
    }

    fn row(c: &Chrome, y: usize) -> String {
        (0..c.width).map(|x| c.cell(x, y).map(|(ch, _)| ch).unwrap_or('.')).collect()
    }

    #[test]
    fn the_site_has_draw_land_alone_on_its_bar_and_a_bitmap_at_one_size() {
        // A laptop's window, ×4 the coarsest it allows.
        let mut ui = Ui::new("Bit Part", ScreenKind::Bitmap);
        ui.sizes = sizes_for(ScreenKind::Bitmap, 1235.0, 740.0, 2.0);
        ui.size = ui.coarsest();
        ui.column = true;
        let styles: Vec<Style> = ["Bit Part", "Lights Out"].iter().map(|n| Style { name: n.to_string(), file: String::new(), kind: ScreenKind::Bitmap }).collect();
        let now = Now { lat: 45.4375, lng: 12.3358, scale: 3000.0, kind: ScreenKind::Bitmap, size: (617, 370), ms: Some(4), loading: false, error: None };
        let m = model(&ui, &styles, &now, Host::Site);
        assert_eq!(ui.size_in(true), 4);
        assert!(m.menus.iter().all(|m| m.id != "size"), "no size to choose");
        let laid = Chrome::lay(&m, 102, 30);
        let bar: Vec<&str> = laid.zones.iter().filter(|z| z.y == 0).map(|z| z.action.as_str()).collect();
        assert_eq!(bar.first(), Some(&"link:https://draw.land/"), "draw.land first, back to the site: {bar:?}");
        assert!(!row(&laid, 0).contains("docs"), "{}", row(&laid, 0));
        // The column: the search, then the map in a few rows, no reload.
        let column: Vec<&str> = laid.zones.iter().filter(|z| z.y > 1).map(|z| z.action.as_str()).collect();
        for a in ["search", "edit", "names:off"] {
            assert!(column.contains(&a), "{a}: {column:?}");
        }
        assert!(!column.contains(&"reload") && !column.iter().any(|a| a.starts_with("zoom")), "{column:?}");
        // `drawland serve` keeps its bar, its sizes and its reload.
        let served = model(&ui, &styles, &now, Host::Page);
        assert!(served.menus.iter().any(|m| m.id == "size") && served.links.len() == 3);
    }

    #[test]
    fn a_search_types_in_its_field_and_a_place_found_fits_the_map() {
        let mut ui = Ui::new("terminal", ScreenKind::Text);
        assert_eq!(ui.key('/').as_deref(), Some("search"));
        assert!(ui.act("search"));
        assert!(ui.typing && ui.column, "typing, the column open");
        ui.query = "Venezia".into();
        let venice = Match { name: "Venezia, Veneto".into(), lat: 45.437, lng: 12.335, bbox: [45.40, 45.47, 12.30, 12.37] };
        ui.found = vec![venice.clone()];
        let now = Now { lat: 0.0, lng: 0.0, scale: 3000.0, kind: ScreenKind::Text, size: (100, 60), ms: None, loading: false, error: None };
        let c = Chrome::lay(&model(&ui, &[], &now, Host::Terminal), 100, 30);
        let y = (0..30).find(|&y| row(&c, y).contains("Venezia_")).expect("the field, a caret after the words");
        assert_eq!(c.hit(80, y + 2), Some(venice.action().as_str()), "a blank row, then the places: {}", row(&c, y + 2));
        assert_eq!(Match::from_action(venice.action().strip_prefix("go:").unwrap()).map(|m| m.bbox), Some(venice.bbox));
        // Venice's box, some 5.5 km across and 7.8 down, on 100 × 60 units:
        // 7.8 km / 60 with room round it, 160 m a unit.
        let s = fit(venice.bbox, venice.lat, (100.0, 60.0));
        assert!((150_000.0..175_000.0).contains(&s), "{s}");
        // A building found is shown with its street.
        assert_eq!(fit([45.0, 45.0001, 12.0, 12.0001], 45.0, (100.0, 60.0)), 1000.0);
    }

    #[test]
    fn base64_encodes() {
        assert_eq!(base64(b"Man"), "TWFu");
        assert_eq!(base64(b"Ma"), "TWE=");
        assert_eq!(base64(b"M"), "TQ==");
    }

    #[test]
    fn actions_open_and_close_menus_and_choose() {
        let mut ui = Ui::new("terminal", ScreenKind::Text);
        assert!(ui.act("open:style"));
        assert_eq!(ui.open.as_deref(), Some("style"));
        assert!(ui.act("open:style"), "pressed again, it closes");
        assert_eq!(ui.open, None);
        ui.act("open:theme");
        assert!(ui.act("theme:ember"));
        assert_eq!((ui.theme.as_str(), ui.open.as_ref()), ("ember", None), "choosing closes the menu");
        ui.act("open:theme");
        assert!(ui.act("none"), "a press on the menu keeps it");
        assert_eq!(ui.open.as_deref(), Some("theme"));
        assert!(!ui.act("zoom:1"), "zoom is the host's");
        assert_eq!(ui.open, None, "and closes the menu");
    }

    #[test]
    fn a_script_says_its_screen_without_running() {
        assert_eq!(screen_kind(r#"output({ screen: { kind: "text", width: 80 } })"#), Some(ScreenKind::Text));
        assert_eq!(screen_kind("output({ screen: { kind: 'bitmap' } })"), Some(ScreenKind::Bitmap));
        assert_eq!(screen_kind("output({ width: 100 })"), None);
    }

}
