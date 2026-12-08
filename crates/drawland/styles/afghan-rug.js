// Afghan rug: Afghanistan, a cut-out on an atlas plate, for 0.6 mm pens on a 24 × 18 in sheet.
// The country fills the sheet inside a carpet border after the borders of
// Afghan and Turkmen rugs: a zigzag guard, a band of stepped lozenges with
// rams'-horn hooks, octagonal gul medallions at the corners, a guard of dots,
// with madder red for the hearts of the motifs; the paper round it carries only a locator globe and the title. The relief is
// stippled (sand on the plains, umber in the mountains), the steepest shadowed
// slopes carry dark hand-drawn contours, the rivers are blue, and the land is
// named as a topographic map names it: ranges, deserts and rivers.
//
// Burin's lengths are its pixels: 0.15 mm on the paper. A 0.6 mm pen is 4 px.
//
// By GeneticsOfDesign (https://www.instagram.com/geneticsofdesign/), who
// plotted it: https://www.instagram.com/p/DgochAMhMEh/
//
//   drawland afghan-rug -o afghanistan.svg

title("Afghan Rug")
output({
  width: "24in",
  height: "18in",
  scale: "1:2600000",
  projection: "webmercator",
  lat: 34.05,
  lng: 67.69,
  padding: "8mm",
  tileZoom: 9,
})

// ── 1. PARAMETERS ───────────────────────────────────────────────────────

const DATA = {
  countries: "https://raw.githubusercontent.com/nvkelso/natural-earth-vector/master/geojson/ne_10m_admin_0_countries.geojson",
  world: "https://raw.githubusercontent.com/nvkelso/natural-earth-vector/master/geojson/ne_110m_admin_0_countries.geojson",
  places: "https://raw.githubusercontent.com/nvkelso/natural-earth-vector/master/geojson/ne_10m_populated_places_simple.geojson",
  rivers: "https://raw.githubusercontent.com/nvkelso/natural-earth-vector/master/geojson/ne_10m_rivers_lake_centerlines.geojson",
}
// The rivers that are the border: the Amu Darya, the Panj and the Pamir in the
// north, the Hari Rud in the west (Natural Earth's names, double space and all).
const BORDER_RIVERS = ["Amu  Darya", "Panj", "Pamir", "Harirud"]

// Five pens, one width: sand, umber, a dark brown for the ridges and every
// word, blue for the water, and madder red for the small precious things: the
// carpet border's hearts, the cities' dots, Afghanistan on the globe and the
// scale bar's alternate segments.
const INK = { sand: "#c09a62", umber: "#7a4a2a", dark: "#33211a", water: "#1f5fa8", red: "#9b2226" }
/** @param {string} color @returns {Stroke} */
const pen = (color) => ({ style: "solid", width: "0.6mm", cap: "round", color })
const PEN_PX = 4

const DOTS = { light: 15, dark: 6.5 }
const DOT_HEIGHT = 0.35
const RIDGE_FLOOR = 0.6
const RIDGE_SPACE = { light: 11, dark: 8 }
// A second, lighter tier of ridges in umber, on the slopes in mid shadow,
// only above MID_ABOVE metres (on the plains it is noise).
const MID_FLOOR = 0.3
const MID_ABOVE = 1500
const MID_SPACE = { light: 13, dark: 10 }
// Finer shading: how much of the small-scale relief the stipple follows
// (burin's input_blur, px; lower is sharper) and the share of the broad shading.
const DETAIL = { blur: 1.0, broad: 0.3 }
// The sand deserts drift in dunes instead of an even stipple.
const DUNES = { spacing: 1.5 } // mm
// Glaciers and snowfields are left as bare paper, the white of the peaks.
const HIGH = 2400
const INSET = "1.8mm"
// Draw the cut (the outline a knife or laser follows) as its own layer.
const CUT = false

/** @type {LabelFont} */ const SERIF = "hershey-serif-med"
/** @type {LabelFont} */ const ITALIC = "ems-readability-italic"
/** @type {LabelFont} */ const SANS = "futural"
/** @type {LabelFont} */ const CITY = "ems-readability"
const spaced = (s) => s.split("").join(" ")

// The carpet border: its outer and inner edges, in mm from the sheet's edge.
const RUG = { outer: 15, inner: 27 }
const W = page.width
const H = page.height
/** The rectangle `d` mm in from the sheet's edge. @param {number} d */
const inRect = (d) => areas.shape({ at: [W / 2, H / 2], rect: [W - 2 * d, H - 2 * d] })
const plate = inRect(RUG.inner)

// The land's names, set by hand: [text, lat, lng, size mm, degrees, ink, font].
/** @type {[string, number, number, number, number, "dark" | "water", LabelFont][]} */
const TERRAIN = [
  ["H I N D U   K U S H", 35.6, 69.75, 6.5, -24, "dark", ITALIC],
  ["K O H - I - B A B A", 34.68, 66.75, 4.8, -8, "dark", ITALIC],
  ["P A M I R", 37.08, 73.35, 3.6, -10, "dark", ITALIC],
  ["R E G I S T A N", 30.85, 65.1, 5.5, 0, "dark", ITALIC],
  ["D A S H T - I - M A R G O", 30.2, 62.95, 4.8, 0, "dark", ITALIC],
  ["Amu Darya", 36.92, 67.4, 4.2, -4, "water", ITALIC],
  ["Helmand", 31.55, 64.15, 5, 42, "water", ITALIC],
  ["Hari Rud", 34.47, 63.05, 5, -2, "water", ITALIC],
]
const CITIES = ["Herat", "Kandahar", "Mazar-i-Sharif", "Kondoz", "Bamian"]
// Jalalabad is set by hand, its name under its dot: beside it there is no room
// between the KABUL label and the eastern border.
const JALALABAD = { lat: 34.4415, lng: 70.4361 }
// Kabul is set by hand too, its name left of its dot and drawn twice, a
// third of a millimetre apart, for weight.
const KABUL = { lat: 34.5186, lng: 69.1813, size: 7, width: 32 }
// The weight of a line drawn twice: the second pass this far from the first.
const BOLD = 0.3

// ── 2. GEOMETRY ─────────────────────────────────────────────────────────

const afg = areas.polygons(features.where(features.geojson(DATA.countries), { ADM0_A3: "AFG" }))
const inset = areas.grow(afg, `-${INSET}`)
const land = areas.grow(inset, "-1.2mm")
const lakes = areas.intersect(areas.polygons(features.tiles("lakes")), land)
const rivers = lines.clip(lines.of(features.tiles("rivers")), land)
// The border rivers, where they run along the outside of the border line.
const borderRivers = lines.clip(
  lines.clip(lines.of(features.where(features.geojson(DATA.rivers), { name: BORDER_RIVERS })), areas.grow(afg, 5)),
  areas.grow(inset, 0.8),
  { invert: true },
)
const high = areas.band({ elevMin: HIGH }, { blur: 14 })
const sand = areas.intersect(areas.polygons(features.tiles("sand")), land)
const ice = areas.intersect(areas.grow(areas.polygons(features.tiles("glacier")), 0.4), land)

const stipple = burin.terrain((b) => {
  b.batch({ draw: "dots", style: { space_light: DOTS.light, space_dark: DOTS.dark, input_height: DOT_HEIGHT, input_flat: 0.15, input_blur: DETAIL.blur, input_broad: DETAIL.broad, batch_stroke: PEN_PX } })
}, { in: land, water: lakes })
const ridges = burin.terrain((b) => {
  b.batch({ angle: 0, style: { space_light: RIDGE_SPACE.light, space_dark: RIDGE_SPACE.dark, batch_floor: RIDGE_FLOOR, batch_stroke: PEN_PX, dash_period: 26, engine_min: 20 } })
}, { in: land, water: lakes })
// The mid tier, kept a pen's width and more away from the dark ridges.
const midAll = burin.terrain((b) => {
  b.batch({ angle: 0, style: { space_light: MID_SPACE.light, space_dark: MID_SPACE.dark, batch_floor: MID_FLOOR, batch_stroke: PEN_PX, dash_period: 24, engine_min: 20, batch_seed: 7 } })
}, { in: land, water: lakes })
const midRidges = lines.clip(lines.clip(midAll, areas.band({ elevMin: MID_ABOVE }, { blur: 14 })), areas.buffer(ridges, 1.0), { invert: true })

// ── THE CARPET BORDER ───────────────────────────────────────────────────
// Across the band, from the outside in: the outer rule (drawn twice), a
// zigzag guard, the main band of stepped lozenges, a guard of dots, the inner
// rule. Motifs are built in band coordinates (along, across) and placed by
// each side's own mapping, so they turn with the side.
const ZIG = { at: RUG.outer + 2.3, amp: 1.0, period: 3 }
const LOZ = { at: RUG.outer + 6.9, r: 3.0, step: 1.0, core: 1.6, hook: 0.9, pitch: 11.5 }
// A dot is one ring of the pen, this radius: the 0.6 mm line closes it.
const DOT = { at: RUG.inner - 1.2, r: 0.25, step: 3 }
const CORNER = RUG.inner - RUG.outer
/** A point as page mm. @typedef {[number, number]} Pt */
/** @type {{ len: number, at: (along: number, across: number) => Pt }[]} */
const rugSides = [
  { len: W - 2 * RUG.inner, at: (a, c) => [RUG.inner + a, c] },
  { len: W - 2 * RUG.inner, at: (a, c) => [RUG.inner + a, H - c] },
  { len: H - 2 * RUG.inner, at: (a, c) => [c, RUG.inner + a] },
  { len: H - 2 * RUG.inner, at: (a, c) => [W - c, RUG.inner + a] },
]
/**
 * A stepped diamond of radius r and step s, round (0, 0), as [along, across]
 * points: the staircase edges of a woven lozenge.
 * @param {number} r @param {number} s @returns {Pt[]}
 */
const stepped = (r, s) => {
  /** @type {Pt[]} */
  const q = [] // the quarter from the top point to the right point
  const n = Math.round(r / s)
  for (let k = 0; k < n; k++) q.push([k * s + s / 2, -r + k * s], [k * s + s / 2, -r + (k + 1) * s])
  /** @type {Pt[]} */
  const quarter = [[-s / 2, -r], ...q.slice(0, -1)]
  /** @type {Pt[]} */
  const right = [...quarter, [r, -s / 2], [r, s / 2]]
  /** @type {Pt[]} */
  const half = [...right, ...right.slice(0, -2).reverse().map(([a, c]) => /** @type {Pt} */ ([a, -c]))]
  return [...half, ...half.slice(1, -1).reverse().map(([a, c]) => /** @type {Pt} */ ([-a, c]))]
}
/** Points of a motif placed on a side at `along`. @param {{ at: (along: number, across: number) => Pt }} side @param {number} along @param {Pt[]} pts */
const place = (side, along, pts) => pts.map(([a, c]) => side.at(along + a, LOZ.at + c))
/** @type {Lines[]} */
const zigzags = [], hooks = [], dots = []
/** @type {Area[]} */
const lozenges = [], cores = []
for (const side of rugSides) {
  const nz = Math.round(side.len / ZIG.period), pz = side.len / nz
  const pts = Array.from({ length: 2 * nz + 1 }, (_, i) => side.at(i * pz / 2, ZIG.at + (i % 2 ? ZIG.amp : -ZIG.amp)))
  zigzags.push(lines.shape({ at: [0, 0], points: pts, closed: false }))
  const nl = Math.round(side.len / LOZ.pitch), pl = side.len / nl
  for (let i = 0; i < nl; i++) {
    const a = (i + 0.5) * pl
    lozenges.push(areas.shape({ at: [0, 0], points: place(side, a, stepped(LOZ.r, LOZ.step)) }))
    cores.push(areas.shape({ at: [0, 0], points: place(side, a, stepped(LOZ.core, LOZ.core / 2)) }))
    // Rams'-horn hooks off the two points along the band, curling opposite ways.
    const h = LOZ.hook
    for (const d of [-1, 1]) {
      const tip = d * LOZ.r
      hooks.push(lines.shape({ at: [0, 0], points: place(side, a, [[tip, 0], [tip + d * h, 0], [tip + d * h, -d * h], [tip + d * 2 * h, -d * h], [tip + d * 2 * h, 0]]), closed: false }))
    }
  }
  const nd = Math.round(side.len / DOT.step), pd = side.len / nd
  for (let i = 0; i <= nd; i++) dots.push(lines.shape({ at: side.at(i * pd, DOT.at), circle: DOT.r }))
}
// The corners: an octagonal gul medallion, an eight-pointed star in red at
// its heart, and a sand dot at the star's centre.
/** @type {Area[]} */
const cornerSquares = [], guls = [], gulInner = [], stars = []
for (const [x, y] of [[RUG.outer, RUG.outer], [W - RUG.inner, RUG.outer], [RUG.outer, H - RUG.inner], [W - RUG.inner, H - RUG.inner]]) {
  /** @type {Pt} */
  const c = [x + CORNER / 2, y + CORNER / 2]
  cornerSquares.push(areas.shape({ at: c, rect: [CORNER, CORNER] }))
  guls.push(areas.shape({ at: c, sides: 8, r: 5.4, rotate: 22.5 }))
  gulInner.push(areas.shape({ at: c, sides: 8, r: 4.5, rotate: 22.5 }))
  const star = areas.union(areas.shape({ at: c, rect: [5.4, 5.4] }), areas.shape({ at: c, rect: [5.4, 5.4], rotate: 45 }))
  const core = areas.shape({ at: c, circle: 0.9 })
  stars.push(areas.difference(star, areas.grow(core, 0.5)))
  // The dot at the heart: two rings of the pen.
  dots.push(lines.shape({ at: c, circle: 0.7 }), lines.shape({ at: c, circle: 0.3 }))
}

// The land's names.
const terrainSpecs = TERRAIN.map(([text, lat, lng, size, rotate, ink, font]) => ({ ink, spec: /** @type {TextSpec} */ ({ at: { lat, lng }, text, size: `${size}mm`, rotate, font }) }))

// Jalalabad, by hand.
const jalAt = world.toPage(JALALABAD)
const jalDot = areas.shape({ at: jalAt, circle: 1.2 })
/** @type {TextSpec} */
const jalSpec = { at: [jalAt[0], jalAt[1] + 6.5], text: "Jalalabad", size: "4.2mm", font: CITY }
const jalArea = areas.union(jalDot, areas.text(jalSpec))

// Kabul, by hand: a filled dot, and KABUL to its left in two passes.
const kabAt = world.toPage(KABUL)
const kabDot = areas.shape({ at: kabAt, circle: 2 })
const kabX = kabAt[0] - 4 - KABUL.width / 2
/** @param {number} dx @returns {TextSpec} */
const kabSpec = (dx) => ({ at: [kabX + dx, kabAt[1]], text: "KABUL", size: `${KABUL.size}mm`, font: CITY })
const kabArea = areas.union(kabDot, areas.text(kabSpec(0)), areas.text(kabSpec(BOLD)))

// The places: Kabul, and the larger cities.
const places = features.geojson(DATA.places)
const terrainArea = areas.union(...terrainSpecs.map((t) => areas.text(t.spec)))
const named = modules.labels({
  from: [
    features.where(places, { adm0_a3: "AFG", name: CITIES }),
  ],
  in: areas.grow(inset, -2),
  avoid: areas.grow(areas.union(terrainArea, jalArea, kabArea), 2),
  font: CITY,
  size: "4.2mm",
  minSize: "4.2mm",
  padding: "3mm",
  marker: "1.2mm",
})

// ── 3. THE CARTOUCHE: globe, title and scale, in the south-east ──────────

const GLOBE = { x: 425, y: 248, d: 118 }
const globeId = view({
  id: "globe",
  at: [GLOBE.x, GLOBE.y],
  size: [GLOBE.d, GLOBE.d],
  lat: 28,
  lng: 66,
  scale: Math.round(12742e6 / (GLOBE.d - 4)),
  projection: "+proj=ortho +lat_0={lat} +lon_0={lng}",
  tileZoom: 1,
}, () => {
  const world = features.geojson(DATA.world)
  const home = areas.polygons(features.where(world, { ADM0_A3: "AFG" }))
  const rim = areas.shape({ at: ["50%", "50%"], circle: (GLOBE.d - 4) / 2 })
  const meridian = (lng) => Array.from({ length: 181 }, (_, i) => [lng, i - 90])
  const parallel = (lat) => Array.from({ length: 361 }, (_, i) => [i - 180, lat])
  const net = features.geojson({
    type: "MultiLineString",
    coordinates: [...[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11].map((i) => meridian(i * 30 - 180)), ...[-60, -30, 0, 30, 60].map(parallel)],
  })
  draw({ id: "globe_net", from: lines.clip(lines.of(net), rim), stroke: pen(INK.sand) })
  draw({ id: "globe_land", from: lines.clip(lines.rings(areas.polygons(world)), rim), stroke: pen(INK.umber) })
  draw({ id: "globe_home", from: lines.join(fills.fill({ in: home, pattern: "concentric", spacing: "0.45mm" }), lines.rings(home)), stroke: pen(INK.red) })
  draw({ id: "globe_rim", from: lines.rings(rim), stroke: pen(INK.dark) })
})

const TITLE = { x: GLOBE.x + GLOBE.d / 2, y: GLOBE.y + GLOBE.d + 16 }
const titleWords = lines.text({ at: [TITLE.x, TITLE.y], text: spaced("AFGHANISTAN"), size: "10mm", font: SERIF })
// Bold by drawing the title twice, a third of a millimetre apart.
const title2 = lines.text({ at: [TITLE.x + 0.35, TITLE.y], text: spaced("AFGHANISTAN"), size: "10mm", font: SERIF })
const rule = lines.shape({ at: [TITLE.x, TITLE.y + 10], points: [[-55, 0], [55, 0]], closed: false })

// Scale bar: 0–200 km, divided every 50 km, under the title.
const KM = 1e6 / world.scale
const BAR = { x: TITLE.x - 100 * KM, y: TITLE.y + 19 }
// An atlas scale bar: a thin box in four 50 km segments, alternate ones in red.
const BAR_H = 1.8
const barBox = areas.shape({ at: [BAR.x + 100 * KM, BAR.y], rect: [200 * KM, BAR_H] })
const barRed = [0, 100].map((km) => areas.shape({ at: [BAR.x + (km + 25) * KM, BAR.y], rect: [50 * KM, BAR_H] }))
const bar = lines.join(
  lines.rings(barBox),
  ...[50, 100, 150].map((km) => lines.shape({ at: [BAR.x + km * KM, BAR.y], points: [[0, -BAR_H / 2], [0, BAR_H / 2]], closed: false })),
  ...[0, 100, 200].map((km) => lines.text({ at: [BAR.x + km * KM, BAR.y + 6], text: km === 200 ? "200 km" : `${km}`, size: "3.5mm", font: SANS })),
)

// ── 4. DRAW ─────────────────────────────────────────────────────────────

const clear = areas.union(areas.grow(named.area, 3.2), areas.grow(jalArea, 3.2), areas.grow(kabArea, 3.5), areas.grow(terrainArea, 2.2))
const mapIds = [
  draw({ id: "dots_low", from: lines.clip(stipple, areas.union(high, sand, ice), { invert: true }), stroke: pen(INK.sand) }),
  draw({ id: "dots_high", from: lines.clip(lines.clip(stipple, high), ice, { invert: true }), stroke: pen(INK.umber) }),
  draw({ id: "dunes", from: fills.fill({ in: sand, pattern: "dunes", spacing: DUNES.spacing }), stroke: pen(INK.sand) }),
  draw({ id: "ridges_mid", from: lines.clip(midRidges, ice, { invert: true }), stroke: pen(INK.umber) }),
  draw({ id: "ridges", from: lines.clip(ridges, ice, { invert: true }), stroke: pen(INK.dark) }),
  draw({ id: "rivers", from: lines.join(rivers, borderRivers), stroke: pen(INK.water) }),
  draw({ id: "lakes", from: lines.rings(lakes), stroke: pen(INK.water) }),
]
// The national border, drawn twice for weight: the heaviest line on the map after the frame.
draw({ id: "border", from: lines.join(lines.rings(inset), lines.rings(areas.grow(inset, -BOLD))), stroke: pen(INK.dark) })
terrainSpecs.forEach((t, i) => draw({ id: `terrain_${i}`, from: lines.text(t.spec), stroke: pen(INK[t.ink]) }))
// The cities' dots in red, solid; their names stay dark.
const cityDots = areas.union(named.dots, jalDot, kabDot)
draw({ id: "city_dots", from: lines.join(fills.fill({ in: cityDots, pattern: "concentric", spacing: "0.25mm" }), lines.rings(cityDots)), stroke: pen(INK.red) })
draw({ id: "names", from: lines.join(named.lines, lines.text(jalSpec), lines.text(kabSpec(0)), lines.text(kabSpec(BOLD))), stroke: pen(INK.dark) })

draw({ id: "title", from: lines.join(titleWords, title2, rule), stroke: pen(INK.dark) })
draw({ id: "scale_bar_red", from: lines.join(...barRed.map((b) => fills.fill({ in: b, pattern: "lines", spacing: "0.5mm", angle: 0 }))), stroke: pen(INK.red) })
draw({ id: "scale_bar", from: bar, stroke: pen(INK.dark) })
// The carpet border: rules and outlines in the dark pen, the zigzag in
// umber, the hearts of the lozenges and the corner stars in red, dots in sand.
draw({ id: "rug_rules", from: lines.join(lines.rings(plate), lines.rings(inRect(RUG.outer)), lines.rings(inRect(RUG.outer - 0.4)), ...cornerSquares.map((q) => lines.rings(q))), stroke: pen(INK.dark) })
draw({ id: "rug_zigzag", from: lines.join(...zigzags), stroke: pen(INK.umber) })
draw({ id: "rug_motifs", from: lines.join(...lozenges.map((l) => lines.rings(l)), ...hooks, ...guls.map((g) => lines.rings(g)), ...gulInner.map((g) => lines.rings(g))), stroke: pen(INK.dark) })
draw({ id: "rug_red", from: lines.join(fills.fill({ in: areas.union(...cores), pattern: "concentric", spacing: "0.5mm" }), fills.fill({ in: areas.union(...stars), pattern: "concentric", spacing: "0.45mm" }), lines.rings(areas.union(...stars))), stroke: pen(INK.red) })
draw({ id: "rug_dots", from: lines.join(...dots), stroke: pen(INK.sand) })
if (CUT) draw({ id: "cut", from: lines.rings(afg), stroke: pen("#d03030") })

// ── 5. MASKS & PLOTTER ORDER ────────────────────────────────────────────

compose.mask({ name: "clear", from: clear, occludes: mapIds })
compose.filter(["ridges", "ridges_mid"], { minLength: "1mm" })
compose.simplify(["ridges", "ridges_mid"], "0.05mm")
compose.linemerge(["ridges", "ridges_mid", "rivers", "border", "names", "title"])
compose.linesort()
