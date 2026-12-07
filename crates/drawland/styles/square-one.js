// A city map's reference grid: columns A, B, C… across, rows 1, 2, 3… down,
// each square a round distance on the ground (400 m at 1:15 000), as many as
// the paper holds; your places, given by latitude and longitude in PLACES,
// numbered on the map, and an index beside it saying which square each is in.
// Move it anywhere: the grid follows, and the index lists the places on the
// map (put your own in PLACES; the ones there are Barcelona's).
//
// The grid, the numbers and the index are all worked out in the script from
// `page` (the paper) and `world` (the ground under it): `world.scale` sizes
// the squares, `world.toPage` finds where each place is drawn, and plain
// arithmetic names its square.
title("Square One")

output({
  width: "297mm",
  height: "210mm",
  scale: "1:15000",
  bearing: 0,
  projection: "webmercator",
  // The page's centre: the map's window sits left of it, the index right.
  lat: 41.3925,
  lng: 2.1780, // the Eixample, Barcelona: a grid on the ground too
  tileZoom: 14,
  padding: 0,   // the map keeps to MAP; the grid's labels and the index sit round it
})

const INK = "#22252b"
const PEN = 0.18

// ── The map's rectangle, and the grid on it ────────────────────────────
// A square is the first round distance at least 25 mm on the paper (400 m at
// 1:15 000); as many columns and rows as fit left of the index.
const ROUND = [10, 20, 25, 50, 100, 200, 250, 400, 500, 1000, 2000, 2500, 5000, 10000, 20000, 25000, 50000, 100000]
const CELL_M = ROUND.find((m) => (m * 1000) / world.scale >= 25) ?? 100000
const cell = (CELL_M * 1000) / world.scale   // mm on the paper
const INDEX_W = 80
const COLS = Math.max(1, Math.floor((page.width - 14 - INDEX_W) / cell))
const ROWS = Math.max(1, Math.floor((page.height - 24) / cell))
const M = { x0: 14, y0: 14, w: COLS * cell, h: ROWS * cell }
/** Page mm of a point on the map's rectangle. @param {number} x @param {number} y @returns {[number, number]} */
const P = (x, y) => [M.x0 + x, M.y0 + y]
const MAP = areas.shape({ at: [M.x0 + M.w / 2, M.y0 + M.h / 2], rect: [M.w, M.h] })

// ── The city: water, then the streets and paths ────────────────────────
const water = areas.intersect(areas.union(engine.ocean(), areas.polygons(features.tiles("water"))), MAP)
draw({ id: "water", from: fills.fill({ in: water, pattern: "lines", spacing: "0.9mm", angle: 0 }), stroke: { color: "#6f97b8", width: PEN } })
draw({ id: "shore", from: lines.rings(water), stroke: { color: "#4f7899", width: PEN } })
draw({ id: "streets", from: lines.clip(lines.of(features.tiles("roads")), MAP), stroke: { color: "#8d8577", width: PEN } })
draw({ id: "paths", from: lines.clip(lines.of(features.tiles("paths")), MAP), stroke: { style: "dotted", gap: "0.5mm", color: "#8d8577", width: PEN } })

// The grid: dashed lines between the cells, letters above, numbers left.
const LETTERS = "ABCDEFGHIJKLMNOPQRSTUVWXYZ"
const gridLines = []
const gridLabels = []
for (let i = 1; i < COLS; i++) gridLines.push(lines.shape({ at: P(i * cell, 0), points: [[0, 0], [0, M.h]], closed: false }))
for (let j = 1; j < ROWS; j++) gridLines.push(lines.shape({ at: P(0, j * cell), points: [[0, 0], [M.w, 0]], closed: false }))
for (let i = 0; i < COLS; i++) gridLabels.push(lines.text({ at: P((i + 0.5) * cell, -5), text: LETTERS[i], size: "3mm" }))
for (let j = 0; j < ROWS; j++) gridLabels.push(lines.text({ at: P(-6, (j + 0.5) * cell), text: String(j + 1), size: "3mm" }))
draw({ id: "grid", from: lines.join(...gridLines), stroke: { style: "dash", dash: "2mm", gap: "1mm", color: INK, width: PEN } })
draw({ id: "grid_labels", from: lines.join(...gridLabels), stroke: { color: INK, width: PEN } })
draw({ id: "frame", from: lines.rings(MAP), stroke: { color: INK, width: PEN } })

// ── Your places: name, latitude, longitude ─────────────────────────────
// Only those on the map are numbered and listed.
/** @type {{ name: string, lat: number, lng: number }[]} */
const PLACES = [
  { name: "Sagrada Família", lat: 41.4036, lng: 2.1744 },
  { name: "Casa Milà", lat: 41.3954, lng: 2.1619 },
  { name: "Casa Batlló", lat: 41.3916, lng: 2.1649 },
  { name: "Arc de Triomf", lat: 41.3910, lng: 2.1806 },
  { name: "Palau de la Música", lat: 41.3875, lng: 2.1753 },
  { name: "Plaça de Catalunya", lat: 41.3870, lng: 2.1701 },
  { name: "Cathedral", lat: 41.3840, lng: 2.1762 },
]
/** @type {{ at: [number, number], n: number }[]} */
const marks = []
/** @type {{ n: number, name: string, ref: string }[]} */
const index = []
for (const p of PLACES) {
  const [x, y] = world.toPage(p)
  // Which square: the column's letter and the row's number, from the corner.
  const col = Math.floor((x - M.x0) / cell)
  const row = Math.floor((y - M.y0) / cell)
  if (col < 0 || col >= COLS || row < 0 || row >= ROWS) continue
  const n = marks.length + 1
  marks.push({ at: [x, y], n })
  index.push({ n, name: p.name, ref: `${LETTERS[col % 26]}${row + 1}` })
}
if (marks.length) {
  const halo = areas.union(...marks.map((m) => areas.shape({ at: m.at, circle: 2.8 })))
  compose.mask({ name: "halos", from: halo, occludes: ["water", "shore", "streets", "paths", "grid"] })
  draw({ id: "landmarks", from: lines.join(...marks.flatMap((m) => [lines.shape({ at: m.at, circle: 2.2 }), lines.text({ at: m.at, text: String(m.n), size: "1.8mm" })])), stroke: { color: "#b23a2e", width: PEN } })
}

// ── The index, right of the map ────────────────────────────────────────
const IX = M.x0 + M.w + 12
const indexLines = [lines.text({ at: [IX + 30, M.y0 + 2], text: "INDEX", size: "3mm" })]
if (!index.length) indexLines.push(lines.text({ at: [IX + 30, M.y0 + 12], text: "no places here: add yours to PLACES", size: "1.6mm" }))
index.forEach((e, i) => {
  const y = M.y0 + 12 + i * 7
  // Text is set centred on its point: one line per entry.
  indexLines.push(lines.text({ at: [IX + 30, y], text: `${e.n}  ${e.name}  ${e.ref}`, size: "1.9mm" }))
})
draw({ id: "index", from: lines.join(...indexLines), stroke: { color: INK, width: PEN } })

// The scale, and where the map is: the middle of the map's rectangle.
const c = page.toWorld([M.x0 + M.w / 2, M.y0 + M.h / 2])
const squares = CELL_M >= 1000 ? `${CELL_M / 1000} km` : `${CELL_M} m`
const foot = [
  lines.text({ at: [IX + 30, M.y0 + M.h - 10], text: `1:${world.scale}  ·  squares of ${squares}`, size: "2.2mm" }),
  lines.text({ at: [IX + 30, M.y0 + M.h - 4], text: `${Math.abs(c.lat).toFixed(4)}° ${c.lat < 0 ? "S" : "N"}  ${Math.abs(c.lng).toFixed(4)}° ${c.lng < 0 ? "W" : "E"}`, size: "1.6mm" }),
]
draw({ id: "foot", from: lines.join(...foot), stroke: { color: INK, width: PEN } })
