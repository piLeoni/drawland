//! The command line, as a function of its arguments, so the binary,
//! `pip install drawland` and `npm install drawland` run the same one.
//! `drawland <profile>` draws a map; `drawland serve` shows a screen
//! profile in a web page; `drawland term` moves round one in the terminal.
//! `drawland` alone prints the help.

use crate::{Drawer, ExportOptions, Made, Place, Profile, Settings, SliceExport, Term};
use clap::{Args, CommandFactory, Parser, Subcommand, ValueEnum};
use drawland_core::progress::{Event, Level, Progress};
use std::ffi::OsString;
use std::io::IsTerminal;
use std::path::{Path, PathBuf};

#[derive(Parser)]
#[command(
    name = "drawland",
    version,
    about = "draw.land: maps drawn for pen plotters, and painted on screens",
    args_conflicts_with_subcommands = true,
    after_help = "Examples:\n  drawland postcard                    the built-in example, to map.svg\n  drawland city-grain -o city.svg      a built-in style (drawland styles lists them)\n  drawland city.js -o city.svg         a profile of yours\n  drawland term                        the map in this terminal"
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
    #[command(flatten)]
    draw: Draw,
}

/// Draw the map a profile describes: an SVG for paper, or a picture for a
/// screen.
#[derive(Args)]
struct Draw {
    /// A script (.js, .ts), a saved graph (.json), or a built-in style by
    /// name: `postcard`, or one of the draw.land gallery's (`city-grain`,
    /// `karl-the-fog`, `bit-part`…; `drawland styles` lists them).
    ///
    /// A view a script draws in a style by name
    /// (`view({ … }, "city-grain")`) reads `city-grain.js` (or `.ts`)
    /// beside the profile, else the built-in style of that name.
    profile: Option<PathBuf>,
    /// Print the graph the profile builds, as JSON, and stop.
    #[arg(long)]
    dump_graph: bool,
    /// Street address, looked up with Nominatim. Overrides the profile.
    #[arg(long, conflicts_with_all = ["lat", "lng"])]
    address: Option<String>,
    #[arg(long, requires = "lng", allow_hyphen_values = true)]
    lat: Option<f64>,
    #[arg(long, requires = "lat", allow_hyphen_values = true)]
    lng: Option<f64>,
    /// The file written: `.svg` for paper; for a screen (`output.screen`)
    /// `.png` or `.pbm` (a bitmap), `.txt`, `.ans` or `.html` (text, or a
    /// bitmap in Braille), or `.svg` for the pen (its pixels as strokes,
    /// its characters in a single-line font, a pen a colour). `-` prints it (a screen in colour, paper as
    /// SVG). Unset: `map.svg`, or `map.png` / `map.ans` for a screen.
    #[arg(long = "output", short)]
    out: Option<PathBuf>,
    /// Coordinate decimal places in SVG output (0..6); default is full (4).
    #[arg(long, value_parser = clap::value_parser!(u8).range(0..=6))]
    decimals: Option<u8>,
    /// Write one SVG file per top-level layer (`<stem>-<layer>.svg`).
    #[arg(long)]
    per_layer: bool,
    /// Which files to write when the output is cut into slices.
    #[arg(long, value_enum, default_value_t = SlicesArg::Both)]
    slices: SlicesArg,
    /// Response cache: Overpass replies and Nominatim lookups.
    /// Where downloads are kept (default: the system's cache folder,
    /// `~/Library/Caches/drawland` on macOS, `~/.cache/drawland` on Linux).
    #[arg(long)]
    cache: Option<PathBuf>,
    /// Use only cached responses; never touch the network for OSM data.
    #[arg(long)]
    offline: bool,
    /// Download again even when the reply is cached.
    #[arg(long, conflicts_with = "offline")]
    refresh: bool,
}

#[derive(Clone, Copy, Debug, Default, ValueEnum)]
enum SlicesArg {
    Whole,
    Slices,
    #[default]
    Both,
}

impl From<SlicesArg> for SliceExport {
    fn from(v: SlicesArg) -> Self {
        match v {
            SlicesArg::Whole => SliceExport::Whole,
            SlicesArg::Slices => SliceExport::Slices,
            SlicesArg::Both => SliceExport::Both,
        }
    }
}

const POSTCARD_NAME: &str = "postcard";

#[derive(Subcommand)]
enum Command {
    /// A screen profile's map in a web page on this machine.
    ///
    /// Its interface is drawn in the screen's own cells or pixels: drag,
    /// arrows and the wheel move it; the styles beside it of the same kind
    /// are in its menu, each editable in the page. One kind a port: run one
    /// for each.
    Serve {
        /// A profile whose output is a screen (`output({ screen: … })`), or a
        /// built-in screen style by name (`bit-part`).
        profile: PathBuf,
        #[arg(long, default_value_t = 8700)]
        port: u16,
        /// Street address, looked up with Nominatim. Overrides the profile.
        #[arg(long, conflicts_with_all = ["lat", "lng"])]
        address: Option<String>,
        #[arg(long, requires = "lng", allow_hyphen_values = true)]
        lat: Option<f64>,
        #[arg(long, requires = "lat", allow_hyphen_values = true)]
        lng: Option<f64>,
        /// Where downloads are kept (default: the system's cache folder).
        #[arg(long)]
        cache: Option<PathBuf>,
        #[arg(long)]
        offline: bool,
    },
    /// The built-in styles: the draw.land gallery's, each drawn by
    /// `drawland <name>` and named by views (`view({ … }, "city-grain")`).
    Styles,
    /// The map in this terminal, drawn in characters.
    ///
    /// Arrows (or h j k l) and a drag move, + - and the wheel zoom, / searches
    /// for a place, s picks a style, t a theme, n turns the names on and off,
    /// p opens the panel, e edits the style in $EDITOR, q quits. Without a
    /// profile, the built-in screen styles (Character Actor by night, Day Job,
    /// Green Screen, Bit Part, Lights Out, Sixteen Candles), written into the
    /// cache folder.
    Term {
        /// A profile whose output is a screen (`output({ screen: … })`), or a
        /// built-in screen style by name (`bit-part`); the screen styles
        /// beside it are in its menu.
        profile: Option<PathBuf>,
        /// Street address, looked up with Nominatim. Overrides the profile.
        #[arg(long, conflicts_with_all = ["lat", "lng"])]
        address: Option<String>,
        #[arg(long, requires = "lng", allow_hyphen_values = true)]
        lat: Option<f64>,
        #[arg(long, requires = "lat", allow_hyphen_values = true)]
        lng: Option<f64>,
        /// Where downloads are kept (default: the system's cache folder).
        #[arg(long)]
        cache: Option<PathBuf>,
        #[arg(long)]
        offline: bool,
    },
}

/// The profile named on the command line: a file, the built-in postcard, a
/// built-in style by name (`city-grain`), or a style by URL (downloaded and
/// cached by `drawer`).
fn profile_at(path: &Path, drawer: &Drawer) -> Result<Profile, String> {
    if let Some(url) = path.to_str().filter(|p| p.starts_with("https://") || p.starts_with("http://")) {
        let source = drawer.style(url)?;
        let ts = url.split(['?', '#']).next().is_some_and(|p| p.ends_with(".ts") || p.ends_with(".mts"));
        return Ok(if ts { Profile::typescript(&source, Path::new(".")) } else { Profile::script(&source, Path::new(".")) });
    }
    if !path.exists() {
        if path == Path::new(POSTCARD_NAME) {
            return Ok(Profile::postcard());
        }
        if let Some(source) = path.to_str().and_then(crate::styles::built_in) {
            return Ok(Profile::script(source, Path::new(".")));
        }
        if path.extension().is_none() && path.parent().is_none_or(|p| p.as_os_str().is_empty()) {
            return Err("no such file, and no built-in style of that name (`drawland styles` lists them)".into());
        }
    }
    Profile::read(path)
}

/// A screen profile for `term` and `serve`: a file, or a built-in screen
/// style by name (`bit-part`), written into the cache beside the others so
/// its menu offers them.
fn screen_at(path: PathBuf, cache: &Path) -> Result<PathBuf, String> {
    if path.exists() || !path.to_str().is_some_and(crate::tty::is_term_style) {
        return Ok(path);
    }
    let first = crate::tty::built_in(cache)?;
    Ok(first.with_file_name(path.with_extension("js")))
}

/// Run the command line on `args` (the program's name first); the exit code.
pub fn run<I, T>(args: I) -> i32
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
{
    let cli = match Cli::try_parse_from(args) {
        Ok(c) => c,
        Err(e) => {
            let _ = e.print();
            return if e.use_stderr() { 2 } else { 0 };
        }
    };
    let done = |result: Result<(), String>, profile: &Path| match result {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("{}: {e}", profile.display());
            1
        }
    };
    match cli.command {
        Some(Command::Styles) => {
            for (name, source) in crate::styles::BUILT_IN {
                let title = crate::styles::title_of(source).unwrap_or_default();
                let kind = match drawland_grid::chrome::screen_kind(source) {
                    Some(drawland_core::paint::ScreenKind::Bitmap) => "screen, pixels",
                    Some(drawland_core::paint::ScreenKind::Text) => "screen, characters",
                    None => "paper",
                };
                println!("{name:<18} {title:<28} {kind}");
            }
            return 0;
        }
        Some(Command::Term { profile, address, lat, lng, cache, offline }) => {
            let cache = cache.unwrap_or_else(crate::default_cache);
            let profile = match profile {
                Some(p) => match screen_at(p, &cache) {
                    Ok(p) => p,
                    Err(e) => {
                        eprintln!("{e}");
                        return 1;
                    }
                },
                None => match crate::tty::built_in(&cache) {
                    Ok(p) => p,
                    Err(e) => {
                        eprintln!("{e}");
                        return 1;
                    }
                },
            };
            let drawer = Drawer::new(Settings { cache, offline, refresh: false });
            return done(crate::tty::run(&drawer, &profile, &Place { address, lat, lng }), &profile);
        }
        Some(Command::Serve { profile, port, address, lat, lng, cache, offline }) => {
            let cache = cache.unwrap_or_else(crate::default_cache);
            let profile = match screen_at(profile, &cache) {
                Ok(p) => p,
                Err(e) => {
                    eprintln!("{e}");
                    return 1;
                }
            };
            let drawer = Drawer::new(Settings { cache, offline, refresh: false });
            return done(crate::serve::run(&drawer, &profile, &Place { address, lat, lng }, port), &profile);
        }
        None => {}
    }
    let Draw { profile, dump_graph, address, lat, lng, out, decimals, per_layer, slices, cache, offline, refresh } = cli.draw;
    let cache = cache.unwrap_or_else(crate::default_cache);
    let Some(profile) = profile else {
        let _ = Cli::command().print_help();
        return 0;
    };
    let located = |e: String| format!("{}: {e}", profile.display());
    if dump_graph {
        // No network for a dump: an address comes from the cache or not at all.
        let drawer = Drawer::new(Settings { cache, offline: true, refresh: false });
        let place = Place { address: None, lat, lng };
        let graph = profile_at(&profile, &drawer).and_then(|p| drawer.graph(&p, &place, &()).map_err(located));
        return match graph {
            Ok(g) => {
                println!("{}", serde_json::to_string_pretty(&g.to_json()).unwrap_or_default());
                0
            }
            Err(e) => {
                eprintln!("{e}");
                1
            }
        };
    }
    let export = ExportOptions { decimals, per_layer, slices: slices.into() };
    let term = Term::new();
    let drawer = Drawer::new(Settings { cache, offline, refresh });
    let mut printed: Option<String> = None;
    let result = profile_at(&profile, &drawer)
        .and_then(|p| drawer.make(&p, &Place { address, lat, lng }, &term).map_err(located))
        .and_then(|made| match made {
            Made::Paper(map) => {
                if out.as_deref() == Some(Path::new("-")) {
                    printed = Some(map.svg);
                    return Ok(PathBuf::from("-"));
                }
                let out = out.clone().unwrap_or_else(|| PathBuf::from("map.svg"));
                let written = map.save(&out, export)?;
                let extra = written.len().saturating_sub(1);
                let note = if extra == 0 { out.display().to_string() } else { format!("{} + {extra} files", out.display()) };
                term.event(Event::Log { level: Level::Info, text: &format!("saved {note}") });
                Ok(out)
            }
            Made::Screen(painting) => {
                if out.as_deref() == Some(Path::new("-")) {
                    printed = Some(painting.picture.ansi());
                    return Ok(PathBuf::from("-"));
                }
                let out = out.clone().unwrap_or_else(|| {
                    let kind = match &painting.picture {
                        drawland_grid::Picture::Bitmap(_) => drawland_core::paint::ScreenKind::Bitmap,
                        drawland_grid::Picture::Text(_) => drawland_core::paint::ScreenKind::Text,
                    };
                    PathBuf::from(format!("map.{}", drawland_grid::Format::default_for(kind).extension()))
                });
                let written = painting.save(&out)?;
                let extra = written.len().saturating_sub(1);
                let note = if extra == 0 { out.display().to_string() } else { format!("{} + {extra} pieces", out.display()) };
                term.event(Event::Log { level: Level::Info, text: &format!("saved {note}") });
                Ok(out)
            }
        });
    if let Err(e) = &result {
        term.event(Event::Log { level: Level::Error, text: e });
    }
    term.finish();
    match result {
        Ok(out) => {
            if let Some(text) = printed {
                print!("{text}");
            } else if !std::io::stdout().is_terminal() {
                // The file's path for scripts; on a terminal the log says it.
                println!("{}", out.display());
            }
            0
        }
        Err(_) => 1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_profile_draws_and_the_extras_are_commands() {
        let cli = Cli::try_parse_from(["drawland", "city.js", "-o", "city.svg"]).unwrap();
        assert!(cli.command.is_none());
        assert_eq!(cli.draw.profile.as_deref(), Some(Path::new("city.js")));
        assert!(matches!(Cli::try_parse_from(["drawland", "styles"]).unwrap().command, Some(Command::Styles)));
        let cli = Cli::try_parse_from(["drawland", "term"]).unwrap();
        assert!(matches!(cli.command, Some(Command::Term { profile: None, .. })));
        let cli = Cli::try_parse_from(["drawland", "serve", "1-bit.js", "--port", "8701"]).unwrap();
        assert!(matches!(cli.command, Some(Command::Serve { port: 8701, .. })));
        // A built-in style by name draws; a name that is neither a file nor built in fails.
        let drawer = Drawer::new(Settings { cache: std::env::temp_dir().join("drawland-no-cache"), offline: true, refresh: false });
        assert!(profile_at(Path::new("city-grain"), &drawer).is_ok());
        assert!(profile_at(Path::new("no-such-style"), &drawer).is_err());
        let e = profile_at(Path::new("https://example.com/never-cached.js"), &drawer).err().unwrap_or_default();
        assert!(e.contains("--offline"), "a URL is downloaded, not read as a file: {e}");
        // Bare, nothing to draw: the help.
        assert!(Cli::try_parse_from(["drawland"]).unwrap().draw.profile.is_none());
    }

    #[test]
    fn the_built_in_styles_are_written_and_found() {
        let cache = std::env::temp_dir().join(format!("drawland-term-{}", std::process::id()));
        let night = crate::tty::built_in(&cache).unwrap();
        let names: Vec<String> = crate::styles::beside(&night, None).into_iter().map(|s| s.style.name).collect();
        assert_eq!(names, ["character-actor", "bit-part", "day-job", "green-screen", "lights-out", "sixteen-candles"]);
        let bit = screen_at(PathBuf::from("bit-part"), &cache).unwrap();
        assert_eq!(bit, night.with_file_name("bit-part.js"));
        assert!(bit.exists());
        assert_eq!(screen_at(PathBuf::from("mine.js"), &cache).unwrap(), PathBuf::from("mine.js"));
        let _ = std::fs::remove_dir_all(&cache);
    }
}
