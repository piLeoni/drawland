//! `drawland serve`: a screen profile's map in a web page on this machine,
//! moved as smoothly as a frame can be painted, with the interface round it
//! drawn in the screen's own medium ([`crate::chrome`]).
//!
//! The graph is run once for an area wider than the screen (a
//! [`drawland_grid::Scene`]); each frame (`/frame?style&lng&lat&scale&w&h`)
//! is that scene's geometry moved, zoomed and painted, which takes
//! milliseconds. A frame that nears the scene's edge, or zooms half a step
//! from its scale, asks for a new scene, built on this (the main) thread
//! while frames go on being painted from the old one; its vector tiles are
//! as deep as the view's detail ([`View::tile_zoom`]), so a scene far out is
//! as quick as one near. A frame moves the map by whole cells and says
//! (`X-Shift`) how far that leaves it off the view (under half a cell: the
//! page draws it where it is). A globe's frame says `X-Globe`: the page never
//! moves it, a globe turns.
//! A bitmap frame is a PBM (1 bit a pixel), a text frame each row's runs of
//! one colour as JSON.
//!
//! The interface (`/chrome?…`) is laid out here from the page's state and
//! sent apart from the map, so the map moves under it: on text, runs of
//! cells; on a bitmap, its pixels and where it covers the map; each with the
//! zones a press acts on. The styles are the screen profiles of the same
//! kind beside the one served; `/source?style` reads one and a POST there
//! writes it and draws it again, for the editor page (`/edit?style`).

use drawland_grid::chrome::{self, sizes_for, Host, Now, Ui};
use crate::tty::open;
use crate::{Drawer, Place, Profile};
use drawland_core::grammar::Grammar;
use drawland_core::paint::{Screen, ScreenKind};

use drawland_grid::{Picture, Recall, Scene, View};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{mpsc, Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

const PAGE: &str = include_str!("serve.html");
const EDIT: &str = include_str!("edit.html");


/// One style served: its profile and graph, and the scene frames are
/// painted from.
struct Style {
    name: String,
    path: PathBuf,
    inner: Mutex<Inner>,
    ready: Condvar,
}

struct Inner {
    profile: Profile,
    grammar: Grammar,
    screen: Screen,
    scene: Option<Arc<Scene>>,
    /// Far out, the last globe painted and the view it shows.
    globe: Option<(Ask, Arc<Picture>)>,
    /// Where the names were on each page's last frame (by its `who`), so
    /// they hold still as its map zooms.
    recall: HashMap<String, Recall>,
    error: Option<String>,
    building: bool,
    /// Counts the profile's readings: a scene built from an older one is
    /// dropped.
    generation: u64,
}

type Styles = Arc<Vec<Style>>;

/// A view asked for, and whether its names are shown.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Ask {
    pub(crate) view: View,
    pub(crate) names: bool,
}

pub fn run(drawer: &Drawer, path: &Path, place: &Place, port: u16) -> Result<(), String> {
    let profile = Profile::read(path)?;
    let (grammar, screen, (lng, lat)) = open(drawer, &profile, place, "serve")?;
    let kind = screen.kind;
    let mut list = vec![Style {
        name: name_of(path),
        path: path.to_path_buf(),
        inner: Mutex::new(Inner { profile, grammar: grammar.clone(), screen, scene: None, globe: None, recall: HashMap::new(), error: None, building: false, generation: 0 }),
        ready: Condvar::new(),
    }];
    for s in crate::styles::beside(path, Some(kind)).into_iter().skip(1) {
        let read = Profile::read(&s.path).and_then(|p| {
            let (g, sc, _) = open(drawer, &p, &Place::at(lat, lng), "serve")?;
            Ok((p, g, sc))
        });
        match read {
            Ok((profile, grammar, screen)) if screen.kind == kind => list.push(Style {
                name: s.style.name,
                path: s.path,
                inner: Mutex::new(Inner { profile, grammar, screen, scene: None, globe: None, recall: HashMap::new(), error: None, building: false, generation: 0 }),
                ready: Condvar::new(),
            }),
            Ok(_) => {}
            Err(e) => eprintln!("  {}: {e}", s.path.display()),
        }
    }
    let styles: Styles = Arc::new(list);

    let title = grammar.title.clone().unwrap_or_else(|| "draw.land".into());
    let kind_name = match kind {
        ScreenKind::Bitmap => "bitmap",
        ScreenKind::Text => "text",
    };
    let start = serde_json::json!({
        "title": title, "kind": kind_name, "lat": lat, "lng": lng,
        "scale": grammar.output.scale.0, "width": screen.width, "height": screen.height, "invert": screen.invert,
        "style": styles[0].name,
    });
    let page = PAGE.replace("/*START*/null", &start.to_string()).replace("<title>draw.land</title>", &format!("<title>{}</title>", escape(&title)));
    let listener = TcpListener::bind(("127.0.0.1", port)).map_err(|e| format!("port {port}: {e}"))?;
    let names: Vec<&str> = styles.iter().map(|s| s.name.as_str()).collect();
    eprintln!("{title}: http://localhost:{port}/  ({kind_name}: {}; Ctrl-C stops)", names.join(", "));

    let (want, wanted) = mpsc::channel::<(usize, Ask)>();
    {
        let styles = styles.clone();
        let settings = drawer.settings();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let (styles, want, page, settings) = (styles.clone(), want.clone(), page.clone(), settings.clone());
                std::thread::spawn(move || serve(stream, &styles, &want, &page, &settings));
            }
        });
    }
    // Scenes are built here, the newest view asked for first.
    let mut pending: Vec<Option<Ask>> = vec![None; styles.len()];
    // Where each style's names were on its last globe: the next is placed
    // from there, so they turn with it.
    let mut globe_recall: Vec<Recall> = vec![Recall::default(); styles.len()];
    while let Ok((i, ask)) = wanted.recv() {
        pending[i] = Some(ask);
        while let Ok((i, newer)) = wanted.try_recv() {
            pending[i] = Some(newer);
        }
        for i in 0..styles.len() {
            let Some(ask) = pending[i].take() else { continue };
            let view = ask.view;
            let style = &styles[i];
            let far = drawland_grid::globe::far_view(&view);
            let (grammar, profile, generation) = {
                let mut inner = style.inner.lock().unwrap();
                let done = if far { inner.globe.as_ref().is_some_and(|(a, _)| *a == ask) } else { inner.scene.as_ref().is_some_and(|s| s.covers(&view)) };
                if done {
                    inner.building = false;
                    continue;
                }
                inner.building = true;
                (inner.grammar.clone(), inner.profile.clone(), inner.generation)
            };
            let t = Instant::now();
            if far {
                let painted = globe(drawer, &profile, &grammar, &ask, &mut globe_recall[i]);
                let mut inner = style.inner.lock().unwrap();
                if inner.generation == generation {
                    match painted {
                        Ok(p) => {
                            eprintln!("  {}: globe in {} ms", style.name, t.elapsed().as_millis());
                            inner.globe = Some((ask, Arc::new(p)));
                            inner.error = None;
                        }
                        Err(e) => {
                            eprintln!("  {}: {e}", style.name);
                            inner.error = Some(e);
                        }
                    }
                }
                inner.building = false;
                style.ready.notify_all();
                continue;
            }
            let built = build(drawer, &profile, &grammar, &view);
            let mut inner = style.inner.lock().unwrap();
            if inner.generation == generation {
                match built {
                    Ok(scene) => {
                        eprintln!("  {}: scene {} × {} in {} ms", style.name, scene.view().screen.width, scene.view().screen.height, t.elapsed().as_millis());
                        inner.scene = Some(Arc::new(scene));
                        inner.error = None;
                    }
                    Err(e) => {
                        eprintln!("  {}: {e}", style.name);
                        inner.error = Some(e);
                    }
                }
            }
            inner.building = false;
            style.ready.notify_all();
        }
    }
    Ok(())
}

fn name_of(path: &Path) -> String {
    path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "style".into())
}

/// The scene for `view`: the graph run at its centre and scale on a screen
/// [`drawland_grid::scene::WIDE`] times its size, its tiles at the view's zoom.
pub(crate) fn build(drawer: &Drawer, profile: &Profile, grammar: &Grammar, view: &View) -> Result<Scene, String> {
    let (grammar, (lng, lat)) = drawland_grid::scene::grammar(grammar, view)?;
    drawer.scene_graph(&grammar, &Place::at(lat, lng), profile.dir(), &())
}

/// The view far out: the graph painted on a globe round its centre, the
/// view's own size, past the rim cleared. Each is a run of the graph, on
/// tiles a few levels deep.
pub(crate) fn globe(drawer: &Drawer, profile: &Profile, grammar: &Grammar, ask: &Ask, recall: &mut Recall) -> Result<Picture, String> {
    let (grammar, (lng, lat), radius) = drawland_grid::globe::grammar(grammar, &ask.view)?;
    Ok(drawer.paint_globe(&grammar, &Place::at(lat, lng), profile.dir(), &(), radius, ask.names, recall)?.picture)
}

/// A request: its method, target (`/frame?…`) and body.
struct Request {
    post: bool,
    target: String,
    body: Vec<u8>,
}

/// One connection's requests, kept alive.
fn serve(stream: TcpStream, styles: &Styles, want: &mpsc::Sender<(usize, Ask)>, page: &str, settings: &crate::Settings) {
    let Ok(mut out) = stream.try_clone() else { return };
    let mut reader = BufReader::new(stream);
    while let Some(req) = request(&mut reader) {
        let (path, query) = req.target.split_once('?').unwrap_or((&req.target, ""));
        let q = Query(query);
        let failed = |e: String| Reply::status("422 Unprocessable Content", "text/plain; charset=utf-8", e.into_bytes());
        let reply = match path {
            "/" => Reply::ok("text/html; charset=utf-8", page.as_bytes().to_vec()),
            "/frame" => frame(styles, want, &q).unwrap_or_else(failed),
            "/chrome" => chrome(styles, &q).unwrap_or_else(failed),
            "/edit" => Reply::ok("text/html; charset=utf-8", EDIT.as_bytes().to_vec()),
            "/source" if req.post => save(styles, &q, &req.body).unwrap_or_else(failed),
            "/source" => source(styles, &q).unwrap_or_else(failed),
            "/reload" => reload(styles, &q).unwrap_or_else(failed),
            "/search" => search(&q, settings).unwrap_or_else(failed),
            _ => Reply::status("404 Not Found", "text/plain", b"not here".to_vec()),
        };
        if reply.send(&mut out).is_err() {
            return;
        }
    }
}

/// A query string's values, percent-decoded.
struct Query<'a>(&'a str);

impl Query<'_> {
    fn get(&self, key: &str) -> Option<String> {
        self.0.split('&').find_map(|kv| kv.strip_prefix(key).and_then(|v| v.strip_prefix('='))).map(decode)
    }

    fn number(&self, key: &str) -> Result<f64, String> {
        self.get(key).ok_or_else(|| format!("{key} is missing"))?.parse::<f64>().ok().filter(|v| v.is_finite()).ok_or_else(|| format!("{key} is not a number"))
    }

    /// The style asked for, by name; the first when none is.
    fn style<'s>(&self, styles: &'s Styles) -> Result<(usize, &'s Style), String> {
        match self.get("style") {
            None => Ok((0, &styles[0])),
            Some(name) => styles.iter().enumerate().find(|(_, s)| s.name == name).ok_or_else(|| format!("no style {name:?}")),
        }
    }
}

fn decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'+' => out.push(b' '),
            b'%' if i + 2 < b.len() => {
                match u8::from_str_radix(std::str::from_utf8(&b[i + 1..i + 3]).unwrap_or(""), 16) {
                    Ok(v) => {
                        out.push(v);
                        i += 2;
                    }
                    Err(_) => out.push(b'%'),
                }
            }
            c => out.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The view the query asks for, painted from the scene there is; a new
/// scene asked for when this one will not hold it much longer.
fn frame(styles: &Styles, want: &mpsc::Sender<(usize, Ask)>, q: &Query) -> Result<Reply, String> {
    let (i, style) = q.style(styles)?;
    let mut inner = style.inner.lock().unwrap();
    let mut s = inner.screen;
    s.width = (q.number("w")? as u32).clamp(1, 4096);
    s.height = (q.number("h")? as u32).clamp(1, 4096);
    let view = View::at(q.number("lng")?, q.number("lat")?, drawland_grid::globe::clamp(q.number("scale")?, s.size()), s);
    // The page's theme, unless the style keeps its own colours.
    let asked = q.get("theme");
    let theme = s.theme(asked.as_deref());
    if drawland_grid::globe::far_view(&view) {
        let ask = Ask { view, names: names_shown(q) };
        return globe_frame(style, i, want, ask, theme, inner);
    }
    if !inner.scene.as_ref().is_some_and(|sc| sc.covers(&view)) && !inner.building {
        let _ = want.send((i, Ask { view, names: true }));
        inner.building = true;
    }
    // The first scene is waited for; after that, the old one is painted.
    let deadline = Instant::now() + Duration::from_secs(120);
    while inner.scene.is_none() {
        if let Some(e) = inner.error.take() {
            return Err(e);
        }
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err("no scene yet".into());
        }
        inner = style.ready.wait_timeout(inner, left).unwrap().0;
    }
    let scene = inner.scene.clone().unwrap();
    let building = inner.building;
    let who = q.get("who").unwrap_or_default();
    let mut recall = inner.recall.remove(&who).unwrap_or_default();
    drop(inner);
    // The time, for terra incognita's rings to run.
    static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    let seconds = START.get_or_init(Instant::now).elapsed().as_secs_f64();
    let (picture, (dx, dy)) = scene.render_recalling(&view, &mut recall, seconds, names_shown(q));
    let mut inner = style.inner.lock().unwrap();
    // Pages come and go: a few dozen remembered.
    if inner.recall.len() >= 64 {
        inner.recall.clear();
    }
    inner.recall.insert(who, recall);
    let (body, kind) = chrome::frame(&picture, theme);
    let mut reply = Reply::ok(kind, body);
    reply.headers = format!("X-Scene: {}\r\nX-Shift: {dx:.4},{dy:.4}\r\n", if building { "building" } else { "ready" });
    Ok(reply)
}

/// A frame far out: the globe painted for this view, or until it comes the
/// last one (`X-Scene: building`, and the page asks again).
fn globe_frame(style: &Style, i: usize, want: &mpsc::Sender<(usize, Ask)>, ask: Ask, theme: Option<&str>, mut inner: std::sync::MutexGuard<Inner>) -> Result<Reply, String> {
    let have = inner.globe.as_ref().is_some_and(|(a, _)| *a == ask);
    if !have && !inner.building {
        let _ = want.send((i, ask));
        inner.building = true;
    }
    // A globe takes a tenth of a second or so: the one for this view is
    // waited for a little, then the last one is sent while it comes.
    let start = Instant::now();
    let soon = start + Duration::from_secs(2);
    let deadline = start + Duration::from_secs(120);
    loop {
        if let Some(e) = inner.error.take() {
            return Err(e);
        }
        let exact = inner.globe.as_ref().is_some_and(|(a, _)| *a == ask);
        let now = Instant::now();
        if exact || (inner.globe.is_some() && now >= soon) {
            break;
        }
        if now >= deadline {
            return Err("no globe yet".into());
        }
        let until = if inner.globe.is_some() { soon } else { deadline };
        inner = style.ready.wait_timeout(inner, until.saturating_duration_since(now)).unwrap().0;
        if !inner.building && !inner.globe.as_ref().is_some_and(|(a, _)| *a == ask) {
            let _ = want.send((i, ask));
            inner.building = true;
        }
    }
    let (shown, picture) = inner.globe.clone().unwrap();
    let ready = shown == ask;
    drop(inner);
    let (body, kind) = chrome::frame(&picture, theme);
    let mut reply = Reply::ok(kind, body);
    reply.headers = format!("X-Scene: {}\r\nX-Shift: 0,0\r\nX-Globe: 1\r\n", if ready { "ready" } else { "building" });
    Ok(reply)
}

/// The interface for the page's state (`open`, `column`, `theme`, `size`,
/// the window `vw` × `vh` CSS px at `dpr`) and its map now (`lat`, `lng`, `scale`, `w`, `h`, `ms`,
/// `loading`, `error`), on a grid `w` × `h` units.
fn chrome(styles: &Styles, q: &Query) -> Result<Reply, String> {
    let (_, style) = q.style(styles)?;
    let screen = style.inner.lock().unwrap().screen;
    let kind = screen.kind;
    let mut ui = Ui::new(&style.name, kind);
    ui.open = q.get("open").filter(|o| !o.is_empty());
    ui.column = q.get("column").as_deref() == Some("1");
    if let Some(t) = q.get("theme") {
        ui.theme = t;
    }
    ui.size = q.get("size").and_then(|s| s.parse().ok());
    // The window, CSS px, and its device pixels to one: which sizes leave
    // room for the map and the column beside it.
    if let (Ok(vw), Ok(vh)) = (q.number("vw"), q.number("vh")) {
        ui.sizes = sizes_for(kind, vw, vh, q.number("dpr").unwrap_or(1.0).max(0.5));
    }
    ui.names = names_shown(q);
    ui.scroll = q.number("scroll").unwrap_or(0.0).max(0.0) as usize;
    ui.search_from(|k| q.get(k));
    let (w, h) = ((q.number("w")? as usize).clamp(1, 4096), (q.number("h")? as usize).clamp(1, 4096));
    let error = q.get("error").filter(|e| !e.is_empty());
    let now = Now {
        lat: q.number("lat")?,
        lng: q.number("lng")?,
        scale: q.number("scale")?,
        kind,
        size: (w as u32, h as u32),
        ms: q.get("ms").and_then(|m| m.parse().ok()),
        loading: q.get("loading").as_deref() == Some("1"),
        error: error.as_deref(),
    };
    let list: Vec<chrome::Style> = styles
        .iter()
        .map(|s| chrome::Style { name: s.name.clone(), file: s.path.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default(), kind })
        .collect();
    let model = chrome::model(&ui, &list, &now, Host::Page);
    let body = chrome::page(&ui, &model, kind, w, h);
    Ok(Reply::ok("application/json", body.to_string().into_bytes()))
}

/// Places matching `q`, for the page's search: `[[name, lat, lng, south,
/// north, west, east], …]`.
fn search(q: &Query, settings: &crate::Settings) -> Result<Reply, String> {
    let text = q.get("q").unwrap_or_default();
    let found = Drawer::new(settings.clone()).search(&text, chrome::SEARCH_LIMIT)?;
    let rows: Vec<serde_json::Value> = found.iter().map(|m| serde_json::json!([m.name, m.lat, m.lng, m.bbox[0], m.bbox[1], m.bbox[2], m.bbox[3]])).collect();
    Ok(Reply::ok("application/json", serde_json::Value::Array(rows).to_string().into_bytes()))
}

/// Whether a page shows the map's names (`names=off` hides them).
fn names_shown(q: &Query) -> bool {
    q.get("names").as_deref() != Some("off")
}

/// A style's script, for the editor.
fn source(styles: &Styles, q: &Query) -> Result<Reply, String> {
    let (_, style) = q.style(styles)?;
    let text = std::fs::read_to_string(&style.path).map_err(|e| format!("{}: {e}", style.path.display()))?;
    let mut reply = Reply::ok("text/plain; charset=utf-8", text.into_bytes());
    reply.headers = format!("X-File: {}\r\n", style.path.display());
    Ok(reply)
}

/// A style's script written from the editor, and read again; its error
/// (the file kept as written) when it does not run.
fn save(styles: &Styles, q: &Query, body: &[u8]) -> Result<Reply, String> {
    let (_, style) = q.style(styles)?;
    let text = std::str::from_utf8(body).map_err(|_| "the script is not UTF-8".to_string())?;
    std::fs::write(&style.path, text).map_err(|e| format!("{}: {e}", style.path.display()))?;
    reload(styles, q)
}

/// A style read again from its file: its scenes dropped, painted anew.
fn reload(styles: &Styles, q: &Query) -> Result<Reply, String> {
    let (_, style) = q.style(styles)?;
    let profile = Profile::read(&style.path)?;
    // The graph alone: the place comes from the page, and an address in the
    // script is not looked up again.
    let drawer = Drawer::new(crate::Settings { offline: true, ..crate::Settings::default() });
    let grammar = drawer.graph(&profile, &Place::at(0.0, 0.0), &())?;
    let screen = grammar.output.screen.ok_or("the style has no screen: output({ screen: … })")?;
    let mut inner = style.inner.lock().unwrap();
    if screen.kind != inner.screen.kind {
        return Err("the style's screen changed kind: serve it on a port of its own".into());
    }
    inner.profile = profile;
    inner.grammar = grammar;
    inner.screen = screen;
    inner.scene = None;
    inner.error = None;
    inner.building = false;
    inner.generation += 1;
    Ok(Reply::ok("text/plain; charset=utf-8", b"ok".to_vec()))
}

/// The next request, its headers read past; `None` when the connection
/// closes.
fn request(reader: &mut BufReader<TcpStream>) -> Option<Request> {
    let mut line = String::new();
    if reader.read_line(&mut line).ok()? == 0 {
        return None;
    }
    let mut words = line.split_whitespace();
    let post = words.next()? == "POST";
    let target = words.next()?.to_string();
    let mut length = 0usize;
    loop {
        let mut header = String::new();
        if reader.read_line(&mut header).ok()? == 0 {
            return None;
        }
        if header.trim().is_empty() {
            break;
        }
        if let Some((k, v)) = header.split_once(':') {
            if k.trim().eq_ignore_ascii_case("content-length") {
                length = v.trim().parse().unwrap_or(0);
            }
        }
    }
    let mut body = vec![0; length.min(8 << 20)];
    reader.read_exact(&mut body).ok()?;
    Some(Request { post, target, body })
}

struct Reply {
    status: &'static str,
    kind: &'static str,
    body: Vec<u8>,
    /// More header lines, each ending `\r\n`.
    headers: String,
}

impl Reply {
    fn ok(kind: &'static str, body: Vec<u8>) -> Reply {
        Reply::status("200 OK", kind, body)
    }

    fn status(status: &'static str, kind: &'static str, body: Vec<u8>) -> Reply {
        Reply { status, kind, body, headers: String::new() }
    }

    fn send(self, stream: &mut TcpStream) -> std::io::Result<()> {
        let head = format!(
            "HTTP/1.1 {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nCache-Control: no-store\r\n{}\r\n",
            self.status,
            self.kind,
            self.body.len(),
            self.headers
        );
        stream.write_all(head.as_bytes())?;
        stream.write_all(&self.body)
    }
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percent_decoding() {
        assert_eq!(decode("a%20b+c%C3%A9%"), "a b cé%");
    }
}
