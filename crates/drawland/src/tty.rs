//! `drawland term`: a screen profile's map in the terminal, the interface
//! round it drawn in the terminal's own characters ([`crate::chrome`]): a
//! bar on top with the styles and themes, a column that opens on the right,
//! a status line. Keys and the mouse move it: arrows (or h j k l) and a drag
//! move, + − and the wheel zoom, a click presses what is under it. `e`
//! opens the style in `$EDITOR` and draws it again when it is closed.
//!
//! The screen is the terminal's size (a bitmap shown in Braille, two pixels
//! across and four down a cell). As `drawland serve` does, the map is a
//! scene, the graph run once for an area wider than the screen on a thread
//! of its own; a move or a zoom paints from it in a frame's time, names held
//! where they were, and a new scene is asked for when the view leaves it
//! (meanwhile the sea past its edge is terra incognita). Far out, the
//! globe is painted on that thread too, the last one shown till the next
//! comes. The wheel zooms in upward, as a web map's does.

use drawland_grid::chrome::{self, Host, Now, Ui};
use crate::styles::Found;
use crate::{Drawer, Place, Profile};
use drawland_core::frame::Frame;
use drawland_core::grammar::Grammar;
use drawland_core::paint::{Screen, ScreenKind, CELL_DOTS};
use drawland_grid::ui::{Chrome, Palette};
use drawland_grid::{Picture, Text};
use drawland_grid::{Recall, Scene, View};
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::Instant;

/// The styles `drawland term` opens without a profile, night first: text
/// and 1-bit (a bitmap shown in Braille).
const TERM_STYLES: [&str; 6] = ["character-actor", "day-job", "green-screen", "bit-part", "lights-out", "sixteen-candles"];

/// Whether `name` is one of the screen styles `drawland term` opens.
pub(crate) fn is_term_style(name: &str) -> bool {
    TERM_STYLES.contains(&name)
}

/// The built-in styles written into `<cache>/term` (afresh each time, so an
/// edit made with `e` lasts till the next start), and the night's path.
pub(crate) fn built_in(cache: &Path) -> Result<PathBuf, String> {
    let dir = cache.join("term");
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    // A style no longer built in goes, or it would still be offered.
    for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
        let name = entry.file_name();
        if name.to_str().is_some_and(|n| n.strip_suffix(".js").is_some_and(|n| !TERM_STYLES.contains(&n))) {
            let _ = std::fs::remove_file(entry.path());
        }
    }
    for name in TERM_STYLES {
        let text = crate::styles::built_in(name).expect("a built-in style");
        let path = dir.join(format!("{name}.js"));
        if std::fs::read_to_string(&path).ok().as_deref() != Some(text) {
            std::fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))?;
        }
    }
    Ok(dir.join(format!("{}.js", TERM_STYLES[0])))
}

/// What the map's thread is asked: a scene round `view`, or its globe.
struct Job {
    id: u64,
    generation: u64,
    profile: Profile,
    grammar: Grammar,
    view: View,
    globe: bool,
    names: bool,
}

/// What it gives back.
enum Done {
    Scene { id: u64, generation: u64, scene: Result<Scene, String> },
    Globe { id: u64, generation: u64, view: View, names: bool, picture: Result<Picture, String> },
}

/// The map's thread: the newest job asked, then the next; a globe's names
/// kept from one to the next.
fn worker(drawer: &Drawer, jobs: mpsc::Receiver<Job>, done: mpsc::Sender<Done>) {
    let mut recall = Recall::default();
    while let Ok(mut job) = jobs.recv() {
        while let Ok(newer) = jobs.try_recv() {
            job = newer;
        }
        let out = if job.globe {
            let ask = crate::serve::Ask { view: job.view, names: job.names };
            let picture = crate::serve::globe(drawer, &job.profile, &job.grammar, &ask, &mut recall);
            Done::Globe { id: job.id, generation: job.generation, view: job.view, names: job.names, picture }
        } else {
            Done::Scene { id: job.id, generation: job.generation, scene: crate::serve::build(drawer, &job.profile, &job.grammar, &job.view) }
        };
        if done.send(out).is_err() {
            break;
        }
    }
}

/// A screen profile's graph and screen, and the place it opens on
/// `(lng, lat)`: the command line's, else the profile's.
pub(crate) fn open(drawer: &Drawer, profile: &Profile, place: &Place, command: &str) -> Result<(Grammar, Screen, (f64, f64)), String> {
    let grammar = drawer.graph(profile, place, &())?;
    let Some(screen) = grammar.output.screen else {
        return Err(format!("drawland {command} shows a screen: give the profile's output one, output({{ screen: {{ kind: \"text\", width, height }} }})"));
    };
    let at = match (place.lat, place.lng, &place.address, grammar.output.lat, grammar.output.lng, &grammar.output.address) {
        (Some(lat), Some(lng), ..) => (lng, lat),
        (_, _, Some(a), ..) => {
            let (lat, lng) = drawer.geocode(a)?;
            (lng, lat)
        }
        (_, _, None, Some(lat), Some(lng), _) => (lng, lat),
        (_, _, None, _, _, Some(a)) => {
            let (lat, lng) = drawer.geocode(a)?;
            (lng, lat)
        }
        _ => return Err("no place: give --address or --lat and --lng".into()),
    };
    Ok((grammar, screen, at))
}

/// Across, how many of a screen's units a terminal cell holds.
fn units_a_cell(kind: ScreenKind) -> f64 {
    match kind {
        ScreenKind::Text => 1.0,
        ScreenKind::Bitmap => CELL_DOTS.0 as f64,
    }
}

/// The style drawn: its profile, graph and screen.
struct Drawn {
    profile: Profile,
    grammar: Grammar,
    screen: Screen,
}

impl Drawn {
    fn read(drawer: &Drawer, path: &Path, place: &Place) -> Result<(Drawn, (f64, f64)), String> {
        let profile = Profile::read(path)?;
        let (grammar, screen, at) = open(drawer, &profile, place, "term")?;
        Ok((Drawn { profile, grammar, screen }, at))
    }
}

pub fn run(drawer: &Drawer, path: &Path, place: &Place) -> Result<(), String> {
    let (mut drawn, (mut lng, mut lat)) = Drawn::read(drawer, path, place)?;
    let found = crate::styles::beside(path, None);
    let styles: Vec<chrome::Style> = found.iter().map(|f| f.style.clone()).collect();
    let name = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let mut ui = Ui::new(&name, drawn.screen.kind);
    // The style drawn now, by name: the one the menu chose once it is read.
    let mut current = name.clone();
    let mut term = terminal::Raw::enter()?;
    let start = Instant::now();
    std::thread::scope(|scope| -> Result<(), String> {
        let (ask, jobs) = mpsc::channel::<Job>();
        let (give, done) = mpsc::channel::<Done>();
        scope.spawn(move || worker(drawer, jobs, give));

        // The scene painted from, the last globe, and what was asked last.
        let mut scene: Option<Scene> = None;
        let mut globe: Option<(View, bool, Picture)> = None;
        // The job on its way: its id, whether a globe, its view and names.
        let mut asked: Option<(u64, bool, View, bool)> = None;
        let mut next_id = 0u64;
        // A new style, or the same edited: what was built for the old goes.
        let mut generation = 0u64;
        // Where the names were, so they hold still as the map moves.
        let mut recall = Recall::default();
        let mut error: Option<String> = None;
        let mut ms = None;
        // Where a drag last was, in cells.
        let mut drag: Option<(i64, i64)> = None;
        loop {
            // What the map's thread finished.
            for d in done.try_iter() {
                let (id, gen) = match &d {
                    Done::Scene { id, generation, .. } | Done::Globe { id, generation, .. } => (*id, *generation),
                };
                if asked.is_some_and(|a| a.0 == id) {
                    asked = None;
                }
                if gen != generation {
                    continue;
                }
                match d {
                    Done::Scene { scene: Ok(s), .. } => {
                        scene = Some(s);
                        error = None;
                    }
                    Done::Globe { view, names, picture: Ok(p), .. } => {
                        globe = Some((view, names, p));
                        error = None;
                    }
                    Done::Scene { scene: Err(e), .. } | Done::Globe { picture: Err(e), .. } => error = Some(e),
                }
            }
            let (cols, rows) = terminal::size();
            // The map is left of the column while it is open, so a globe is
            // round in what is seen of it.
            let map_cols = if ui.column {
                let n = Now { lat, lng, scale: drawn.grammar.output.scale.0, kind: drawn.screen.kind, size: (cols, rows), ms: None, loading: false, error: None };
                Chrome::lay(&chrome::model(&ui, &styles, &n, Host::Terminal), cols as usize, rows as usize).free as u32
            } else {
                cols
            };
            let mut s = drawn.screen;
            (s.width, s.height) = match s.kind {
                ScreenKind::Text => (map_cols, rows),
                ScreenKind::Bitmap => (map_cols * CELL_DOTS.0, rows * CELL_DOTS.1),
            };
            drawn.grammar.output.screen = Some(s);
            drawn.grammar.output.fit_screen()?;
            let view = View::at(lng, lat, drawn.grammar.output.scale.0, s);

            // The map now: a globe far out (the last painted till this one
            // comes), else a frame of the scene (a new one asked for when
            // the view leaves it).
            let t = Instant::now();
            let far = drawland_grid::globe::far_view(&view);
            let mut send = |globe_job: bool, asked: &mut Option<(u64, bool, View, bool)>| {
                next_id += 1;
                let _ = ask.send(Job { id: next_id, generation, profile: drawn.profile.clone(), grammar: drawn.grammar.clone(), view, globe: globe_job, names: ui.names });
                *asked = Some((next_id, globe_job, view, ui.names));
            };
            let picture: Option<Picture> = if far {
                let here = globe.as_ref().is_some_and(|(v, n, _)| *v == view && *n == ui.names);
                if !here && !asked.is_some_and(|a| a.1 && a.2 == view && a.3 == ui.names) {
                    send(true, &mut asked);
                }
                globe.as_ref().map(|(_, _, p)| p.clone())
            } else {
                if !scene.as_ref().is_some_and(|sc| sc.covers(&view)) && !asked.is_some_and(|a| !a.1 && a.2 == view) {
                    send(false, &mut asked);
                }
                scene.as_ref().map(|sc| sc.render_recalling(&view, &mut recall, start.elapsed().as_secs_f64(), ui.names).0)
            };
            if picture.is_some() {
                ms = Some(t.elapsed().as_millis() as u64);
            }

            let palette = Palette::named(&ui.theme);
            let model = {
                let n = Now { lat, lng, scale: drawn.grammar.output.scale.0, kind: s.kind, size: (s.width, s.height), ms, loading: asked.is_some(), error: error.as_deref() };
                chrome::model(&ui, &styles, &n, Host::Terminal)
            };
            let mut text = match &picture {
                Some(Picture::Text(t)) => t.placed_in(cols as usize, rows as usize),
                Some(Picture::Bitmap(b)) => b.braille().placed_in(cols as usize, rows as usize),
                None => Text::new(cols as usize, rows as usize),
            };
            // The theme colours the map too, unless the style keeps its own.
            if s.theme(Some(&ui.theme)).is_some_and(Palette::recolours) {
                text.tint(&palette);
            }
            let laid = Chrome::lay(&model, text.width, text.height);
            text.overlay(&laid, &palette);
            term.frame(&text.ansi());
            // The column holds its scroll to what it has.
            ui.scroll = laid.scroll;

        // What the keys and the mouse ask: at once while a scene or a
        // globe is on its way (the sea past the scene's edge runs), else
        // waiting for them.
        let (mut across, mut down, mut zoom) = (0.0f64, 0.0f64, 0.0f64);
        // The wheel's notches this frame (up in, down out).
        let mut notches = 0i32;
        let mut again = false;
        for event in term.events_within(if asked.is_some() { 100 } else { -1 }) {
            use terminal::Event::*;
            let mut action: Option<String> = None;
            // A search being typed takes the keys: Enter looks it up, the
            // places found listed to choose from; Esc stops typing.
            if ui.typing {
                match event {
                    Key(c) => {
                        ui.query.push(c);
                        continue;
                    }
                    Backspace => {
                        ui.query.pop();
                        continue;
                    }
                    Escape => {
                        ui.typing = false;
                        continue;
                    }
                    Enter => {
                        ui.typing = false;
                        (ui.found, ui.note) = match drawer.search(ui.query.trim(), chrome::SEARCH_LIMIT) {
                            Ok(found) if found.is_empty() => (found, Some("nothing found".into())),
                            Ok(found) => (found, None),
                            Err(e) => (Vec::new(), Some(e)),
                        };
                        continue;
                    }
                    _ => {}
                }
            }
            match event {
                Quit => return Ok(()),
                Key('q') if ui.open.is_none() => return Ok(()),
                Escape if ui.open.is_some() => {
                    ui.open = None;
                }
                Escape => return Ok(()),
                Key('r') => again = true,
                Key('+' | '=') => zoom += 1.0,
                Key('-' | '_') => zoom -= 1.0,
                Key('e') => action = Some("edit".into()),
                Key('h') => across -= cols as f64 / 4.0,
                Key('l') => across += cols as f64 / 4.0,
                Key('k') => down -= rows as f64 / 4.0,
                Key('j') => down += rows as f64 / 4.0,
                Key(c) => action = ui.key(c),
                Enter | Backspace => {}
                Arrow(dx, dy) => {
                    across += dx as f64 * cols as f64 / 4.0;
                    down += dy as f64 * rows as f64 / 4.0;
                }
                Press(x, y) => match laid.hit(x as usize, y as usize) {
                    Some(a) => action = Some(a.to_string()),
                    None if laid.cell(x as usize, y as usize).is_none() => {
                        ui.open = None;
                        drag = Some((x, y));
                    }
                    None => {}
                },
                Drag(x, y) => {
                    if let Some((x0, y0)) = drag {
                        across -= (x - x0) as f64;
                        down -= (y - y0) as f64;
                        drag = Some((x, y));
                    }
                }
                Release => drag = None,
                // Over the column the wheel scrolls it; over the map, zooms.
                Wheel(n, x) if ui.column && x as usize >= laid.free => action = Some(format!("scroll:{}", -n * 3)),
                // Up zooms in, as a web map does.
                Wheel(n, _) => notches += n,
            }
            let Some(action) = action else { continue };
            if ui.act(&action) {
                if ui.style != current {
                    if let Some(style) = found.iter().find(|f| f.style.name == ui.style) {
                        switch(drawer, &mut drawn, style, (lng, lat), &mut error);
                        current = ui.style.clone();
                        again = true;
                    }
                }
                continue;
            }
            let (verb, arg) = action.split_once(':').unwrap_or((&action, ""));
            match verb {
                "zoom" => zoom += arg.parse::<f64>().unwrap_or(0.0),
                // A place chosen: the map on it, fitted to its box, the search
                // done with.
                "go" => {
                    (ui.query, ui.found, ui.note) = (String::new(), Vec::new(), None);
                    if let Some(m) = chrome::Match::from_action(arg) {
                        (lng, lat) = (m.lng, m.lat.clamp(-85.0, 85.0));
                        let units = (drawn.grammar.output.width.0, drawn.grammar.output.height.0);
                        drawn.grammar.output.scale.0 = drawland_grid::globe::clamp(chrome::fit(m.bbox, m.lat, units), units);
                    }
                }
                "reload" => {
                    reload(drawer, &mut drawn, &found, &current, path, (lng, lat), &mut error);
                    again = true;
                }
                "edit" => {
                    let file = found.iter().find(|f| f.style.name == ui.style).map(|f| f.path.clone()).unwrap_or_else(|| path.to_path_buf());
                    term.suspend();
                    let editor = std::env::var("VISUAL").or_else(|_| std::env::var("EDITOR")).unwrap_or_else(|_| "vi".into());
                    let ran = std::process::Command::new("sh").arg("-c").arg(format!("{editor} \"$1\"")).arg("sh").arg(&file).status();
                    term = terminal::Raw::enter()?;
                    if let Err(e) = ran {
                        error = Some(format!("{editor}: {e}"));
                    }
                    reload(drawer, &mut drawn, &found, &current, path, (lng, lat), &mut error);
                    again = true;
                }
                "link" => {
                    let opener = if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
                    let _ = std::process::Command::new(opener).arg(arg).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn();
                }
                _ => {}
            }
        }

        if across != 0.0 || down != 0.0 {
            let frame = Frame::new(&drawn.grammar.output, (lng, lat));
            let (w, h) = (drawn.grammar.output.width.0, drawn.grammar.output.height.0);
            let (mx, my) = (w / map_cols.max(1) as f64, h / rows as f64);
            if let Some((x, y)) = frame.to_world(w / 2.0 + across * mx, h / 2.0 + down * my) {
                (lng, lat) = (((x + 540.0) % 360.0) - 180.0, y.clamp(-85.0, 85.0));
            }
        }
        // A notch a level (a quarter doubling, as the web page's screens),
        // at most two a frame: a flick of the wheel, or a trackpad's run of
        // them, steps in, not off to space.
        zoom += (notches.clamp(-2, 2)) as f64 * 0.25;
        if zoom != 0.0 {
            let s = drawn.grammar.output.scale.0 * 2f64.powf(-zoom);
            // From ten centimetres a unit to the whole globe on the screen.
            let units = (drawn.grammar.output.width.0, drawn.grammar.output.height.0);
            drawn.grammar.output.scale.0 = drawland_grid::globe::clamp(s, units);
        }
            if again {
                generation += 1;
                scene = None;
                globe = None;
                asked = None;
            }
        }
    })
}

/// Draw `style` from now on, at the same place and the same ground a cell.
fn switch(drawer: &Drawer, drawn: &mut Drawn, style: &Found, (lng, lat): (f64, f64), error: &mut Option<String>) {
    match Drawn::read(drawer, &style.path, &Place::at(lat, lng)) {
        Ok((mut next, _)) => {
            let k = units_a_cell(drawn.screen.kind) / units_a_cell(next.screen.kind);
            next.grammar.output.scale.0 = drawn.grammar.output.scale.0 * k;
            *drawn = next;
            *error = None;
        }
        Err(e) => *error = Some(format!("{}: {e}", style.style.name)),
    }
}

/// The style drawn read again from its file (after an edit), the place and
/// scale kept.
fn reload(drawer: &Drawer, drawn: &mut Drawn, styles: &[Found], name: &str, first: &Path, (lng, lat): (f64, f64), error: &mut Option<String>) {
    let path = styles.iter().find(|s| s.style.name == name).map(|s| s.path.clone()).unwrap_or_else(|| first.to_path_buf());
    let scale = drawn.grammar.output.scale.0;
    match Drawn::read(drawer, &path, &Place::at(lat, lng)) {
        Ok((mut next, _)) => {
            next.grammar.output.scale.0 = scale;
            *drawn = next;
            *error = None;
        }
        Err(e) => *error = Some(e),
    }
}

#[cfg(unix)]
mod terminal {
    use std::io::{Read, Write};

    /// What came in from the keys and the mouse.
    #[derive(Debug, PartialEq)]
    pub enum Event {
        /// A character typed (`hjkl` too: they move the map unless a search
        /// is being typed).
        Key(char),
        /// An arrow: across and down, −1 to 1.
        Arrow(i32, i32),
        Enter,
        Backspace,
        Escape,
        Quit,
        /// The left button pressed, dragged, let go, at a cell (0-based).
        Press(i64, i64),
        Drag(i64, i64),
        Release,
        /// The wheel: up 1, down −1, at column `x`.
        Wheel(i32, i64),
    }

    /// The terminal in raw mode on its alternate screen, the mouse
    /// reported, given back as it was when dropped.
    pub struct Raw {
        saved: libc::termios,
        live: bool,
        /// stderr as it was: while the map is up it goes nowhere, or a
        /// line logged would scroll the screen.
        stderr: i32,
    }

    pub fn size() -> (u32, u32) {
        let mut ws: libc::winsize = unsafe { std::mem::zeroed() };
        let ok = unsafe { libc::ioctl(libc::STDOUT_FILENO, libc::TIOCGWINSZ, &mut ws) } == 0;
        if ok && ws.ws_col > 0 && ws.ws_row > 0 {
            (ws.ws_col as u32, ws.ws_row as u32)
        } else {
            (80, 24)
        }
    }

    impl Raw {
        pub fn enter() -> Result<Raw, String> {
            let mut saved: libc::termios = unsafe { std::mem::zeroed() };
            if unsafe { libc::tcgetattr(libc::STDIN_FILENO, &mut saved) } != 0 {
                return Err("drawland term needs a terminal".into());
            }
            let mut raw = saved;
            unsafe { libc::cfmakeraw(&mut raw) };
            raw.c_cc[libc::VMIN] = 1;
            raw.c_cc[libc::VTIME] = 0;
            unsafe { libc::tcsetattr(libc::STDIN_FILENO, libc::TCSANOW, &raw) };
            // The alternate screen, no cursor, the mouse's presses, drags
            // and wheel in SGR's form.
            print!("\x1b[?1049h\x1b[?25l\x1b[2J\x1b[?1000h\x1b[?1002h\x1b[?1006h");
            let _ = std::io::stdout().flush();
            // A resized terminal wakes the wait for keys (no restart after
            // the signal), so the map is drawn again at its new size at
            // once, not at the next key.
            unsafe {
                let mut on: libc::sigaction = std::mem::zeroed();
                on.sa_sigaction = resized as *const () as usize;
                on.sa_flags = 0;
                libc::sigemptyset(&mut on.sa_mask);
                libc::sigaction(libc::SIGWINCH, &on, std::ptr::null_mut());
            }
            let stderr = unsafe { libc::dup(libc::STDERR_FILENO) };
            let null = unsafe { libc::open(c"/dev/null".as_ptr(), libc::O_WRONLY) };
            if null >= 0 {
                unsafe { libc::dup2(null, libc::STDERR_FILENO) };
                unsafe { libc::close(null) };
            }
            Ok(Raw { saved, live: true, stderr })
        }

        /// The terminal given back for a while (to an editor).
        pub fn suspend(&mut self) {
            if self.live {
                leave(&self.saved, self.stderr);
                self.live = false;
            }
        }

        pub fn frame(&self, ansi: &str) {
            let mut out = String::from("\x1b[H");
            for (i, line) in ansi.lines().enumerate() {
                if i > 0 {
                    out.push_str("\r\n");
                }
                out.push_str(line);
                out.push_str("\x1b[0m");
            }
            print!("{out}");
            let _ = std::io::stdout().flush();
        }

        /// What came in: one thing waited for, then whatever else is already
        /// there, so a run of moves is painted once.
        /// The events in, waiting no more than `wait` ms for the first
        /// (−1: as long as it takes); none when none came.
        pub fn events_within(&self, wait: i32) -> Vec<Event> {
            let mut events = Vec::new();
            let mut wait = wait;
            while let Some(bytes) = read(wait) {
                wait = 0;
                parse(&bytes, &mut events);
            }
            events
        }
    }

    /// Bytes from the terminal as events.
    pub fn parse(bytes: &[u8], events: &mut Vec<Event>) {
        let mut i = 0;
        while i < bytes.len() {
            let b = bytes[i];
            if b == 0x1b && bytes.get(i + 1) == Some(&b'[') {
                // The mouse: ESC [ < button ; x ; y (M pressed | m let go).
                if bytes.get(i + 2) == Some(&b'<') {
                    let end = (i + 3..bytes.len()).find(|&j| bytes[j] == b'M' || bytes[j] == b'm');
                    if let Some(end) = end {
                        let fields: Vec<i64> = std::str::from_utf8(&bytes[i + 3..end]).unwrap_or("").split(';').filter_map(|f| f.parse().ok()).collect();
                        if let [button, x, y] = fields[..] {
                            let (x, y) = (x - 1, y - 1);
                            let event = match (button, bytes[end]) {
                                (64, _) => Some(Event::Wheel(1, x)),
                                (65, _) => Some(Event::Wheel(-1, x)),
                                (0, b'M') => Some(Event::Press(x, y)),
                                (32, b'M') => Some(Event::Drag(x, y)),
                                (0, b'm') => Some(Event::Release),
                                _ => None,
                            };
                            events.extend(event);
                        }
                        i = end + 1;
                        continue;
                    }
                }
                let arrow = match bytes.get(i + 2) {
                    Some(b'A') => Some((0, -1)),
                    Some(b'B') => Some((0, 1)),
                    Some(b'C') => Some((1, 0)),
                    Some(b'D') => Some((-1, 0)),
                    _ => None,
                };
                if let Some((dx, dy)) = arrow {
                    events.push(Event::Arrow(dx, dy));
                }
                i += 3;
                continue;
            }
            match b {
                0x1b => events.push(Event::Escape),
                3 => events.push(Event::Quit),
                b'\r' | b'\n' => events.push(Event::Enter),
                0x7f | 0x08 => events.push(Event::Backspace),
                b if b.is_ascii_graphic() || b == b' ' => events.push(Event::Key(b as char)),
                // A character past ASCII, typed in a search (`ü`, `ș`).
                b if b >= 0xc0 => {
                    let n = if b >= 0xf0 { 4 } else if b >= 0xe0 { 3 } else { 2 };
                    if let Some(c) = bytes.get(i..i + n).and_then(|c| std::str::from_utf8(c).ok()).and_then(|c| c.chars().next()) {
                        events.push(Event::Key(c));
                        i += n;
                        continue;
                    }
                }
                _ => {}
            }
            i += 1;
        }
    }

    /// What is waiting on stdin, after up to `wait` ms (`-1`: until a key).
    fn read(wait: i32) -> Option<Vec<u8>> {
        let mut fds = libc::pollfd { fd: libc::STDIN_FILENO, events: libc::POLLIN, revents: 0 };
        if unsafe { libc::poll(&mut fds, 1, wait) } <= 0 {
            return None;
        }
        let mut buf = [0u8; 256];
        let n = std::io::stdin().read(&mut buf).ok()?;
        (n > 0).then(|| buf[..n].to_vec())
    }

    /// The terminal was resized: nothing to do but be woken.
    extern "C" fn resized(_: libc::c_int) {}

    fn leave(saved: &libc::termios, stderr: i32) {
        unsafe { libc::signal(libc::SIGWINCH, libc::SIG_DFL) };
        if stderr >= 0 {
            unsafe { libc::dup2(stderr, libc::STDERR_FILENO) };
            unsafe { libc::close(stderr) };
        }
        print!("\x1b[?1006l\x1b[?1002l\x1b[?1000l\x1b[0m\x1b[?25h\x1b[?1049l");
        let _ = std::io::stdout().flush();
        unsafe { libc::tcsetattr(libc::STDIN_FILENO, libc::TCSANOW, saved) };
    }

    impl Drop for Raw {
        fn drop(&mut self) {
            if self.live {
                leave(&self.saved, self.stderr);
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn keys_arrows_and_the_mouse_are_read() {
            let mut e = Vec::new();
            parse(b"\x1b[A+q\x1b[<0;5;3M\x1b[<32;7;3M\x1b[<0;7;3m\x1b[<65;1;1M", &mut e);
            assert_eq!(
                e,
                vec![Event::Arrow(0, -1), Event::Key('+'), Event::Key('q'), Event::Press(4, 2), Event::Drag(6, 2), Event::Release, Event::Wheel(-1, 0)]
            );
            // What a search is typed with.
            let mut e = Vec::new();
            parse("hü x\r\x7f".as_bytes(), &mut e);
            assert_eq!(e, vec![Event::Key('h'), Event::Key('ü'), Event::Key(' '), Event::Key('x'), Event::Enter, Event::Backspace]);
        }
    }
}

#[cfg(not(unix))]
mod terminal {
    #[derive(Debug, PartialEq)]
    pub enum Event {
        Key(char),
        Arrow(i32, i32),
        Enter,
        Backspace,
        Escape,
        Quit,
        Press(i64, i64),
        Drag(i64, i64),
        Release,
        Wheel(i32, i64),
    }

    pub struct Raw;

    pub fn size() -> (u32, u32) {
        (80, 24)
    }

    impl Raw {
        pub fn enter() -> Result<Raw, String> {
            Err("drawland term runs on macOS and Linux terminals for now".into())
        }
        pub fn suspend(&mut self) {}
        pub fn frame(&self, _: &str) {}
        pub fn events_within(&self, _wait: i32) -> Vec<Event> {
            vec![Event::Quit]
        }
    }
}
