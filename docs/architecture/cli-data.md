# CLI and map data

## Purpose

The `drawland` crate (`crates/drawland`) is the host in this repository: geocoding, HTTP fetch, disk cache, then `grammar_run`. `Drawer::draw(profile, place, progress)` is the whole of it; the `drawland` binary (`drawland-cli`, a `main` over `drawland::cli::run`), the Python package and the Node package (`bindings/`) all call it. Another host (the draw.land web page) does its own fetching and hands the core the same bytes.

## Entry

`crates/drawland/src/cli.rs` (`cli::run(args)`, clap). `drawland <profile>` draws, with no verb: drawing is what the program is for (`postcard` names the built-in profile). `drawland` alone prints the help. The other two are subcommands, `serve` and `term` (a name that is also a subcommand is read as the subcommand; `./serve.js` reaches a file of that name). Until 0.4 drawing was `drawland map` and the terminal `drawland view`; 0.5 dropped both names.

- Profile: `.js` (evaluate script) or `.json` (saved graph)
- Place: `--address` (Nominatim) or `--lat` / `--lng`
- `--cache` (default `drawland::default_cache()`: `~/Library/Caches/drawland` on macOS, `$XDG_CACHE_HOME` or `~/.cache/drawland` on Linux, `%LOCALAPPDATA%\drawland\cache` on Windows, so no folder is left where it is run; the same default in Python and Node), `--offline`, `--refresh`
- `--dump-graph` — print JSON and exit
- SVG export: `--decimals <0..6>`, `--per-layer`, `--slices <whole|slices|both>` (`sheets::export_svg_files`)
- Sheets (`sheets.rs`): `output.slices` cuts the card into `columns × rows` sheets, each inset by `padding` on the card's outside edges and by `gutter / 2` on each side of every cut. With `slices.overlap`, the sheets stay one size and each runs `overlap` mm over its neighbour, n sheets of `(size + (n−1)·overlap) / n`, so neighbours carry the same strip of drawing. That lets a poster be printed in tiles: with no gutter the drawing runs to every cut, so with `overlap` at least twice the printer's unprintable edge, that edge trimmed off one sheet and laid on the next, the drawing runs on without a gap. The whole SVG crops once to the union of the sheets' inner rectangles (`Layout::overlaps`), so the shared strips are not drawn twice; each sheet's SVG has its own full copy.

- A screen profile (`output.screen`) is painted instead (`Drawer::make`): `-o` names the file by extension (`.png`, `.pbm`, `.txt`, `.ans`, `.html`), `-o -` prints it; default `map.png` / `map.ans`. Subcommand `term` moves round one in the terminal (`tty.rs`; with no profile, the built-in screen styles (`character-actor`, `day-job`, `green-screen`, `bit-part`, `lights-out`, `sixteen-candles`, from `crates/drawland/styles/`), written into `<cache>/term` each start; `term` and `serve` also take one of them by name). A profile argument that is no file and names a built-in style (`styles.rs`, `BUILT_IN`: every script in `crates/drawland/styles/`, `include_str!`) draws that style; `drawland styles` lists them; a view's style by name is read beside the profile, else built in, and a URL downloaded (`styles_from`, `Http::style`: `<cache>/styles/<sha1>.js`, kept until `--refresh`, `--offline` the cache only); a profile argument that is a URL is drawn the same way; `serve` shows one in a web page on this machine (`serve.rs`, `serve.html`). See [screens.md](screens.md).

`generate.sh` wraps common invocations.

## Library API (`crates/drawland/src/lib.rs`)

- `Profile::read(path)` (`.js` script with its folder, or `.json` graph), `Profile::script(source, dir)`, `Profile::postcard()` (`POSTCARD`, `crates/drawland/postcard.js`).
- `Place { address, lat, lng }`, `Settings { cache, offline, refresh }`.
- `Drawer::graph` runs the script only (an address is geocoded first, and again if the script asks `world` about its output's address); `Drawer::draw` = graph + `draw_graph` (locate, `gather` per page and per view, `run_with`). Styles a view names are `<name>.js` in the profile's folder.
- `Map { title, svg, groups, slices }`, `Map::files(ExportOptions)` / `Map::save(out, …)` (`sheets::export_svg_files`).
- `Drawer::paint` / `paint_graph` → `Painting { title, picture }` (`drawland_grid::Picture`), `Painting::save(out)`; `Drawer::make` → `Made::Paper(Map)` or `Made::Screen(Painting)`, as the output says. `draw_graph` refuses a screen.
- Progress: any `Progress` (`&()` for none; `Term` paints the board on stderr).

## Bindings (`bindings/`)

- `bindings/python` (pyo3 abi3, maturin; module `drawland._drawland`, wrapper `python/drawland/`): `draw`, `graph`, `Map`, `POSTCARD`, `cli`, and `Graph` (`_Graph` over `drawland_graph::Graph`; values cross as `Arg`, kwargs as the trailing options object, `in_` → `in`; `__geo_interface__` and numpy accepted); errors are `drawland.Error`. `draw` runs with the GIL released; a `Graph` is drawn as `Profile::graph`.
- `bindings/node` (napi-rs 3; `native.js`/`native.d.ts` generated, `index.js`/`index.d.ts` the package's face, `cli.js` its bin): `draw` is an `AsyncTask` (a Promise), `graph` sync. `Graph` is `library.js` itself (exported as `LIBRARY`) run over a `NativeGraph` (values as marked JSON); `library.d.ts` is `drawland.d.ts` as a module (`make-types.mjs`), so `Graph` is typed without globals.
- Both are packaged by `.github/workflows/build.yml` for macOS arm64/x64, Linux x64/arm64 and Windows x64, with the sibling libraries from crates.io (`scripts/registry-deps.py`); `scripts/publish.sh` publishes crates.io, PyPI and npm from a run's artifacts.

## OSM / Overpass

`osm.rs` — parse Overpass JSON into `Feature`, tag matching via `select.rs`.

`osm_tiles.rs` — `features.osm` from the vector tiles when they hold it. A `osm_select` whose tags have a tile rule in its table (`natural=peak` → `mountain_peak:peak`, places, water, rivers, buildings) is parsed as a `tiles_select` carrying the selection (`TileSelect::osm`); each feature it keeps is given the OSM tag it answers, so `features.where` and label rules written for OSM read it. Tags with no tile rule stay a `rest` selector, read from Overpass and added to the same set. After the whole graph is built, `settle` puts a selection back on Overpass whole when what reads its features (a `tools_where` chain, a label rule or text key, a paint filter) asks for a tag the tile layer lacks, or a module reads it. `slowOverpass: true` (in `osm_select`) skips all of it. `Grammar::overpass_selections` lists what still goes to Overpass and why; the CLI logs each as a warning under `download`. `osm_keys` and `tile_selectors` read the ops as rewritten, so hosts need nothing else.

`osm_cache.rs` — request shaping: padded ground, cache keys, what a stored reply must cover. The same rules serve any host's cache.

HTTP: `crates/drawland/src/http.rs`. Policy constants (endpoints, timeouts) live in `output.rs`, for every host.

## Vector tiles

`tiles.rs` — terramask integration:

- Source: `TILES` URL (OpenFreeMap planet).
- Tile set from output bounds + zoom; building layers may force deeper zoom (`MAX_BUILDING_TILES` vs `MAX_FEATURE_TILES`). A `tileZoom` set by hand passes those caps but not `MAX_SET_TILES` (4096): a continent at zoom 14 is millions of tiles, which the web page died listing. Past it the zoom steps out all the same and `note` says what was asked and what is read; the count is estimated from the bounds' box (`about`) before any list is made, so millions are never listed to be counted.
- Features tagged with `tiles:layer` (`LAYER_TAG`).
- Ocean fetch may be skipped inland when Overpass shows no coastline (`filter_selectors`).

CLI downloads via terramask's fetcher; another host fetches the tiles and hands the bytes in.

## GeoJSON and JSON datasets

`features.json(url, { items, lat, lng })` compiles to `data_select: { json: { url, items, lat, lng } }` (`DataSource::Json`): plain JSON fetched and cached exactly like a GeoJSON URL (it is in `Grammar::datasets()`), then turned into points by `geojson::features_from_json` — dot-paths to the item array and each item's position, every other field a tag under its dotted path. First user: `configs/rush-hour.js` (MBTA vehicles).


`features.geojson(source)` compiles to `data_select`. A string source (URL or file path) is listed by `Grammar::datasets()`; the host reads each one and passes the text as `Inputs::data`, keyed as written. An inline object (`{ geojson: {…} }`) lives in the graph and needs no host.

- Core: `geojson.rs` turns GeoJSON into `Feature`s (`Element::Data`) in lon/lat: `properties` become tags (numbers written out, `null` dropped), and a point's third coordinate becomes the tag `geom:z` (a quake's depth). The runner projects them like the tiles; a missing dataset is a plan error.
- CLI: `read_datasets` in `main.rs`. URLs go through `Http::dataset` and are cached in `<cache>/data/<sha1>.geojson` for `DATA_MAX_AGE_S` (15 min, so live feeds stay current); `--refresh` re-downloads and `--offline` takes any age. Other sources are files relative to the profile.
- Web mercator clamps latitude to ±85.05°, so a world dataset (Antarctica) projects. World maps use a PROJ string (`+proj=moll`); proj4rs has no Equal Earth.

## Terrain tiles

Terrarium PNGs for elevation — terramask. Consumed by `terrain.rs` / burin.

## Google fonts

Fetch: `crates/drawland/src/fonts.rs` (`fetch_google`). Core: `google_fonts.rs`, `text.rs`.

## Stroke fonts (labels / `lines.text`)

`crates/drawland/src/fonts.rs` (`fetch_stroke`) fetches catalog or custom URLs from `stroke_font_keys_in_grammar`. Core: `stroke_font.rs`, `text.rs`.

## Cache layout

`<cache>/overpass/` for Overpass bodies; geocoding under the cache's root.

## No I/O in core

`drawland-core` accepts in-memory features, tile bytes, and font bytes. Any new data source should either feed those buffers or extend `tiles.rs` / `osm.rs`, not add HTTP to core.

## Views

A page with `views` (`view(...)` in a profile) is placeless unless the profile or command line gives a place. `map_v3` gathers the page's inputs and each view's (`gather`: Overpass, tiles, terrain, fonts, datasets for that view's output), each as its own `download <id>` row. The web app does the same in the worker (see [web.md](web.md)).
