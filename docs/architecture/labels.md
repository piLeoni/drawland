# Labels and text

## Purpose

Place names along lines or at points; render as Hershey strokes or Google font outlines; optional hatch areas per rule.

## Key files

| File | Role |
|------|------|
| `labels.rs` | `module_labels` — rules, collision, placement, outputs |
| `text.rs` | Stroke + Google layout, `glyph_silhouette` |
| `stroke_font.rs` | Hershey `.jhf`, EMS SVG fonts, catalog URLs, fallback layout |
| `google_fonts.rs` | Font bytes keyed for the job |
| `grammar_run.rs` | `Value::Labels` — lines + area coverage |

## Module contract

`modules.labels({ from: [feature sets], in?: area, rules: [...] })` in `library.js`.

By default, label placement (`labels::place`) checks glyph quads against the drawable sheet area (`sheets::drawable_area`: every sheet inset by `output.padding` on the card's outside edges and by `slices.gutter / 2` at the cuts) rather than the raw card edge, so `output.padding` never slices placed labels in half. When `in: area` is passed, labels are further restricted to that area (e.g. a custom inset or rounded frame).

Rules match tags (`tiles:layer`, road `class`, etc.), set sizes (`size`, `minSize`), fonts, buffering along lines (`buffer`, `keepCenterline`). `minRank` (the module's or a rule's, 0 to 1) leaves out names below that rank before any is placed: a style naming fewer as it zooms out (small parks, hamlets) without picking them by class. An area's rank is `0.25 + √(its share of the page)` (its largest polygon: a park cut by tile edges counts its largest piece).

**Order of placement.** Names are placed one by one, each kept off the ones before, so the order decides which survive. Places (`is_place`: the tiles' `place` layer, or OSM's `place` tag) go first, every one before any road, park or POI, as a web map's place layers sit over its road names; then everything by `rank`, then by extent. A place's `rank` (`pin_rank`, which also sets its size between `minSize` and `size`) is a band by class (city 0.75–1, town 0.6–0.8, suburb and village 0.45–0.6, quarter 0.35–0.5, neighbourhood 0.3–0.45…) with OpenMapTiles' `rank` ordering inside it as `1 / (1 + (rank − 1) / 8)`, plus a capital's bonus. OpenMapTiles numbers a city's quarters on past 50 by local importance; the old `(18 − rank) / 15` flattened every one to the floor, with the footpaths, so a city's streets (and a lagoon's ferry lines) outnamed its districts. Ferries rank 0.1, under the streets.

Outputs used by profiles:

- `labels.lines` — ink strokes
- `labels.area` — union of label footprints (for masks / fills), counters closed: an outline font's letter shapes; a single-stroke font's strokes a nib wide (`STROKE_NIB`, 0.15 mm each side), so `areas.grow(labels.area, d)` is `d` of clear paper round the ink whatever the font (before, single-stroke labels covered nothing unless `buffer` was set, and every style buffered `labels.lines` itself); a rule's own `.area` keeps the counters open, to fill the letters
- `labels.dots` — the dots of places set with a `marker`, apart from the letters (`Placed::dots`, `tools_label_area: { of, dots: true }`), so a pen can draw them on their own; also per rule (`labels.<id>.dots`)
- Per-rule accessors when referenced by id (see d.ts)

## Google fonts

The host downloads CSS + font files (here: `crates/drawland/src/fonts.rs`). Core parses TTF with `ttf_parser`.

Outline glyphs: filled silhouette uses **non-zero** winding across all contours (`text::glyph_silhouette`); ink uses silhouette rings, not raw overlapping contours. The tests in `text.rs` hold the cases.

## Hershey / stroke fonts

`"futural"` or `{ origin: "drawland", id, url? }` — single-stroke Hershey or EMS SVG fonts (`stroke_font.rs`). Catalog ids (`ems-readability`, `ems-swiss`) download at run time; `url` overrides the fetch target. `{ origin: "stroke", url }` loads any SVG/JHF URL. Missing glyphs fall back to `futural`, then whole-word `deunicode` transliteration (Arabic/CJK/Hangul → Latin letters; Greek/Cyrillic are drawn natively in `futural`). Bytes keyed by URL in `Inputs.stroke_fonts` (web: `strokeFontKeys` / `addStrokeFont`; CLI: `stroke_fonts::fetch`).

## Projection

Label geometry is in output mm after the same projection as other features.

## Avoid

`modules.labels({ avoid })` (`Labels::avoid`, `labels::place_avoiding`): an area the letters (grown by `padding`) keep off, while a place's point and dot may sit on it — a station on a transit line gets its name beside the line, never across it. Point labels try the eight spots round the dot, then the same eight a step farther out, so a long name beside a sloping line still finds room.

## Graticule (`graticule.rs`)

`tools_graticule` (lines: `part: grid | labels`) and `tools_graticule_area` (area: `part: keys | labels`) draw an atlas plate round the bounds of an `in` area. Meridians and parallels every `step` arc-minutes are sampled in lon/lat over the ground under the plate and projected; that ground is found by `Projector::locate`, a Newton inverse that works for every projection and bearing. A side's keys and labels come from where its own family (meridians on top and bottom, parallels on the sides) crosses it. Keys are inked by the parity of the arc-minutes, so opposite sides agree and they stay put as the plate moves. Labels sit `band + gap` outside the edge: level on top and bottom, turned on the sides. A label is skipped near a corner, or where it would touch the one before. Label areas keep counters open, so they can be filled solid.
