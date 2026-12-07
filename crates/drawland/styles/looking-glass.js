// Looking glass: Japan as seen from its middle, near Tokyo, in a projection written in the
// script. Distance from the centre is drawn on a log scale, true to its
// direction: Honshu's middle is magnified, and the archipelago curls away round
// it, Hokkaido and Kyushu folded into the rim. The parallels and meridians,
// traced through the same projection, show how it bends.
//
// The projection is the output's `warp.remap`: for each point of the page as
// web Mercator would draw it, `page.toWorld` reads the ground under it, and
// the function says where that ground goes. Write any projection there.

title("Looking glass")
output({
  width: "297mm",
  height: "210mm",
  scale: "1:14000000",
  projection: "webmercator",
  lat: 36.2,
  lng: 138.6,
  tileZoom: 7,
  padding: 0,
  warp: {
    grid: 64,
    remap: (p) => {
      const rad = Math.PI / 180
      const c = world.center
      const g = page.toWorld(p)
      // Great-circle distance (km) and direction from the centre.
      const [f1, f2, dl] = [c.lat * rad, g.lat * rad, (g.lng - c.lng) * rad]
      const h = Math.sin((f2 - f1) / 2) ** 2 + Math.cos(f1) * Math.cos(f2) * Math.sin(dl / 2) ** 2
      const d = 2 * 6371.0088 * Math.asin(Math.min(1, Math.sqrt(h)))
      const [cx, cy] = page.center
      if (d < 1e-9) return [cx, cy]
      const az = Math.atan2(Math.sin(dl) * Math.cos(f2), Math.cos(f1) * Math.sin(f2) - Math.sin(f1) * Math.cos(f2) * Math.cos(dl))
      // FAR from the centre is drawn at the page's half-height, so all of
      // Japan fits; inside NEAR the ground keeps close to its true shape,
      // several times the scale the rim is drawn at.
      const FAR = 1300
      const NEAR = 120
      const r = ((page.height / 2 - 6) * Math.log(1 + d / NEAR)) / Math.log(1 + FAR / NEAR)
      return [cx + r * Math.sin(az), cy - r * Math.cos(az)]
    },
  },
})

const INK = "#1f2a36"
const BLUE = "#4f6f93"
const PEN = 0.18

// The sea and the lakes, the coast drawn round them.
const sea = areas.intersect(engine.ocean(), page.frame)
const lakes = areas.polygons(features.tiles("water:lake,reservoir"))
const water = areas.union(sea, lakes)
draw({ id: "coast", from: lines.rings(water), stroke: { color: INK, width: PEN } })
draw({ id: "sea", from: fills.fill({ in: sea, pattern: "lines", spacing: "1.2mm", angle: 0 }), stroke: { color: BLUE, width: PEN } })

// Rivers and the main roads on the land.
const rivers = lines.clip(lines.of(features.tiles("waterway:river")), water, { invert: true })
draw({ id: "rivers", from: rivers, stroke: { color: BLUE, width: PEN } })
const roads = lines.clip(lines.of(features.tiles("transportation:motorway,trunk")), water, { invert: true })
draw({ id: "roads", from: roads, stroke: { color: INK, width: PEN } })

// The cities, as rings: magnified near Tokyo, pinpricks at the rim.
const cities = areas.around(features.tiles("place:city"), "0.7mm")
draw({ id: "cities", from: lines.rings(cities), stroke: { color: INK, width: PEN } })
compose.mask({ name: "cities_cover", from: cities, occludes: ["roads", "rivers"] })

// Every 2° of latitude and longitude, traced through the projection.
/** @param {(t: number) => LatLng} along */
const groundLine = (along) => {
  const points = Array.from({ length: 129 }, (_, i) => world.toPage(along(i / 128)))
  return lines.clip(lines.shape({ at: [0, 0], points, closed: false }), page.frame)
}
const STEP = 2
const [S, N, W, E] = [20, 50, 120, 160]
/** @type {Lines[]} */
const grid = []
for (let lat = S; lat <= N; lat += STEP) grid.push(groundLine((t) => ({ lat, lng: W + (E - W) * t })))
for (let lng = W; lng <= E; lng += STEP) grid.push(groundLine((t) => ({ lat: S + (N - S) * t, lng })))
draw({ id: "degrees", from: lines.join(...grid), stroke: { color: BLUE, width: PEN, style: "dash", dash: "0.6mm", gap: "0.6mm" } })
