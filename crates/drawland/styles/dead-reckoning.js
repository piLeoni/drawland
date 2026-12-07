// A graticule drawn by the script: every parallel and meridian on the map at
// a round step (whole degrees on a region, minutes on a town), each written
// where it meets the edge, finer ticks along the bottom only, and the
// centre's coordinates in the title.
//
// Everything placed here is worked out in JavaScript from `page` (the paper)
// and `world` (the ground under it): no graticule module, no data. Move the
// output, turn it, change the projection: the lines follow.
title("Dead Reckoning")

output({
  width: "297mm",
  height: "210mm",
  scale: "1:2500000",
  bearing: 0,
  projection: "webmercator",
  lat: 37.6,
  lng: 14.1,
  tileZoom: 7,
  padding: 0,   // the margin is drawn by hand: labels sit in it
})

const PAD = 8
const INK = "#1f2a36"
const PEN = 0.18
/** An angle as an atlas writes it: `37°`, or `37°36'` off the whole degree. @param {number} v */
const dm = (v) => {
  const m = Math.round(Math.abs(v) * 60)
  const deg = `${v < 0 ? "-" : ""}${Math.floor(m / 60)}°`
  return m % 60 ? `${deg}${String(m % 60).padStart(2, "0")}'` : deg
}

// The map: the sea's edge, inside the margin.
const map = areas.shape({ at: page.center, rect: [page.width - 2 * PAD, page.height - 2 * PAD] })
const sea = areas.intersect(engine.ocean(), map)
draw({ id: "coast", from: lines.rings(sea), stroke: { color: INK, width: PEN } })

/**
 * A line along the ground, through every point `along` gives, sampled finely
 * so a parallel bends where the projection bends it.
 * @param {(t: number) => LatLng} along
 */
const groundLine = (along) => {
  const points = Array.from({ length: 65 }, (_, i) => world.toPage(along(i / 64)))
  return lines.clip(lines.shape({ at: [0, 0], points, closed: false }), map)
}

// The step: the first, in minutes of arc, that leaves at most 8 lines across
// the page's longer way; ticks a sixth (or a fifth) of it.
const { north, south, east, west } = world.bounds
const STEPS = [1, 2, 5, 10, 15, 30, 60, 120, 300, 600, 1200]
const span = Math.max(north - south, east - west) * 60
const STEP = (STEPS.find((m) => span / m <= 8) ?? 1200) / 60
const TICK = STEP / (STEP * 60 % 6 === 0 ? 6 : 5)
/** The multiples of `step` from `a` to `b`. @param {number} a @param {number} b @param {number} step */
const multiples = (a, b, step) => {
  const out = []
  for (let k = Math.ceil(a / step - 1e-9); k <= Math.floor(b / step + 1e-9); k++) out.push(k * step)
  return out
}
const parallels = multiples(south, north, STEP)
const meridians = multiples(west, east, STEP)

const grid = lines.join(
  ...parallels.map((lat) => groundLine((t) => ({ lat, lng: west - STEP + (east - west + 2 * STEP) * t }))),
  ...meridians.map((lng) => groundLine((t) => ({ lat: south - STEP + (north - south + 2 * STEP) * t, lng }))),
)
draw({ id: "degrees", from: grid, stroke: { color: "#5c7da0", width: PEN } })

// Each line's angle written just outside the map, where it meets the edge.
/** @type {Lines[]} */
const labels = []
for (const lat of parallels) {
  const [, y] = world.toPage({ lat, lng: page.toWorld([PAD, page.height / 2]).lng })
  if (y > PAD + 2 && y < page.height - PAD - 2) labels.push(lines.text({ at: [PAD / 2, y], text: dm(lat), size: "1.8mm", rotate: -90 }))
}
for (const lng of meridians) {
  const [x] = world.toPage({ lat: page.toWorld([page.width / 2, PAD]).lat, lng })
  if (x > PAD + 2 && x < page.width - PAD - 2) labels.push(lines.text({ at: [x, PAD / 2], text: dm(lng), size: "1.8mm" }))
}
draw({ id: "degree_labels", from: lines.join(...labels), stroke: { color: INK, width: PEN } })

// Finer ticks along the bottom edge only, longer on the lines.
const bottom = page.height - PAD
const ticks = []
for (const lng of multiples(west, east, TICK)) {
  const [x] = world.toPage({ lat: page.toWorld([page.width / 2, bottom]).lat, lng })
  if (x < PAD || x > page.width - PAD) continue
  const len = Math.abs(lng / STEP - Math.round(lng / STEP)) < 1e-6 ? 3 : 1.5
  ticks.push(lines.shape({ at: [x, bottom], points: [[0, 0], [0, -len]], closed: false }))
}
draw({ id: "ticks", from: lines.join(...ticks), stroke: { color: INK, width: PEN } })

// The frame, and the title with the centre's coordinates.
draw({ id: "frame", from: lines.rings(map), stroke: { color: INK, width: PEN } })
const c = world.center
draw({
  id: "title",
  from: lines.text({ at: [page.width / 2, page.height - PAD / 2 + 0.5], text: `${dm(Math.abs(c.lat))} ${c.lat < 0 ? "S" : "N"}  ${dm(Math.abs(c.lng))} ${c.lng < 0 ? "W" : "E"}  ·  1:${world.scale}  ·  lines every ${dm(STEP)}`, size: "2.2mm" }),
  stroke: { color: INK, width: PEN },
})
