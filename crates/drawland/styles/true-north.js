// True North: the Arctic from above, in polar stereographic. The web map
// cannot reach the pole, and this page does not need it to: the projection is
// centred on the pole (`lat_0=90`) whatever the card's place, which only says
// what sits in the middle of the page and which meridian points up. Drag the
// card east or west to turn the Arctic under it; north or south to slide
// along that meridian. The parallels are circles round the pole, the
// meridians its spokes.

title("True North")
output({
  width: "297mm",
  height: "210mm",
  scale: "1:30000000",
  projection: "+proj=stere +lat_0=90 +lon_0={lng} +lat_ts=90",
  lat: 78,
  lng: 20,
  tileZoom: 4,
  padding: 0,
})

const INK = "#1f2a36"
const BLUE = "#4f6f93"
const PEN = 0.18

// The sea, hatched, and its coast; the lakes inland.
const sea = areas.intersect(engine.ocean(), page.frame)
const lakes = areas.polygons(features.tiles("water:lake,reservoir"))
draw({ id: "sea", from: fills.fill({ in: sea, pattern: "lines", spacing: "0.9mm", angle: 0 }), stroke: { color: BLUE, width: PEN } })
draw({ id: "coast", from: lines.rings(areas.union(sea, lakes)), stroke: { color: INK, width: PEN } })

// The graticule, traced through the projection: parallels every 10°, the
// Arctic Circle dashed, meridians every 30° from 40°N to the pole.
/** @param {(t: number) => LatLng} along */
const groundLine = (along) => {
  const points = Array.from({ length: 361 }, (_, i) => world.toPage(along(i / 360)))
  return lines.clip(lines.shape({ at: [0, 0], points, closed: false }), page.frame)
}
/** @type {Lines[]} */
const grid = []
for (let lat = 40; lat < 90; lat += 10) grid.push(groundLine((t) => ({ lat, lng: -180 + 360 * t })))
for (let lng = -180; lng < 180; lng += 30) grid.push(groundLine((t) => ({ lat: 40 + 50 * t, lng })))
draw({ id: "degrees", from: lines.join(...grid), stroke: { color: INK, width: PEN } })
const circle = groundLine((t) => ({ lat: 66.5634, lng: -180 + 360 * t }))
draw({ id: "arctic_circle", from: circle, stroke: { color: INK, width: PEN, style: "dash", dash: "1.2mm", gap: "0.8mm" } })

// The pole, a small cross.
const [px, py] = world.toPage({ lat: 90, lng: 0 })
draw({
  id: "pole",
  from: lines.join(
    lines.shape({ at: [px, py], points: [[-1.5, 0], [1.5, 0]], closed: false }),
    lines.shape({ at: [px, py], points: [[0, -1.5], [0, 1.5]], closed: false }),
  ),
  stroke: { color: INK, width: PEN },
})
