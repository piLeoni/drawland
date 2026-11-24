// 1-bit chart: the map as a sea chart in black and white pixels (800 ×
// 480). The sea in waves and the land white, the coast a rule
// round it; buildings drawn as their outlines, so the town reads as a fine
// grid; roads in black, names with a white halo.
// `drawland serve configs/1-bit.js` offers it beside 1-bit.
title("1-bit chart")

// ---------------------------------------------------------------------------
// 1. PARAMETERS & STYLE PALETTE
// ---------------------------------------------------------------------------

output({
  lat: -33.853,
  lng: 151.22, // Sydney Harbour
  scale: "5m", // the ground one pixel spans
  projection: "webmercator",
  screen: { kind: "bitmap", width: "800px", height: "480px" },
})

const MAJOR = ["motorway", "trunk", "primary", "secondary"]
const MINOR = ["tertiary", "minor", "service"]

// ---------------------------------------------------------------------------
// 2. FEATURES & GEOMETRY
// ---------------------------------------------------------------------------

const water = areas.polygons(features.tiles("water"))
const canals = lines.of(features.tiles("waterway:canal,river"))
// Rivers from a region across, streams only near: far out the tiles
// hold thousands of them, and they hid the land.
const streams = lines.of(features.tiles("waterway:stream"))
const parks = areas.difference(areas.polygons(features.tiles("parks", "grass")), water)
// The land as an atlas draws it: woods, sand, marsh and glaciers from the
// vector tiles (from about a region across the screen, their zoom 7), the
// heights from the terrain tiles, which reach the globe.
const woods = areas.difference(areas.polygons(features.tiles("forest")), water)
const sand = areas.difference(areas.polygons(features.tiles("sand")), water)
const marsh = areas.difference(areas.polygons(features.tiles("wetland")), water)
const ice = areas.polygons(features.tiles("glacier"))
const hills = areas.band({ elevMin: 600, elevMax: 1500 })
const highlands = areas.band({ elevMin: 1500, elevMax: 3000 })
const mountains = areas.band({ elevMin: 3000 })

const buildings = areas.polygons(features.tiles("buildings"))
const roads = features.tiles("roads")
const major = lines.of(features.where(roads, { class: MAJOR }))
const minor = lines.of(features.where(roads, { class: MINOR }))
const rail = lines.of(features.tiles("rail"))

// ---------------------------------------------------------------------------
// 3. PAINT, bottom first
// ---------------------------------------------------------------------------

// The heights first, only far out: near, a town high up would be all one
// grey. They darken as they climb.
paint({ id: "hills", from: hills, maxzoom: 10, fill: { tone: 0.12 } })
paint({ id: "highlands", from: highlands, maxzoom: 10, fill: { tone: 0.22 } })
paint({ id: "mountains", from: mountains, maxzoom: 10, fill: { tone: 0.34 } })
paint({ id: "water", from: water, fill: { pattern: "waves" } })
paint({ id: "shore", from: lines.rings(water) })
paint({ id: "canals", from: canals, minzoom: 9, line: { width: 2 }, halo: 1 })
paint({ id: "streams", from: streams, minzoom: 11, line: { width: 2 }, halo: 1 })
paint({ id: "parks", from: parks, minzoom: 10, fill: { pattern: "sparse" } })
// Sand dotted, marsh dashed, woods in small trees, over the heights;
// glaciers white within a line.
paint({ id: "sand", from: sand, fill: { pattern: "sparse", opaque: false } })
paint({ id: "marsh", from: marsh, fill: { pattern: "marsh", opaque: false } })
paint({ id: "woods", from: woods, fill: { pattern: "trees", opaque: false } })
paint({ id: "glaciers", from: ice, fill: { pattern: "solid", ink: "white" } })
paint({ id: "glacier_edges", from: lines.rings(ice) })
paint({ id: "buildings", from: lines.rings(buildings) })
paint({ id: "streets", from: minor, line: { dash: [1, 1] } })
paint({ id: "rail", from: rail, line: { dash: [4, 2] }, halo: 1 })
paint({ id: "roads", from: major, line: { width: 2 }, halo: 1 })

paint({ id: "water_names", from: features.tiles("water_name:*"), text: { font: "spleen-6x12" }, halo: 1 })
paint({
  id: "places",
  from: features.tiles("place:city,town,village,suburb,quarter,neighbourhood,island"),
  text: { font: "spleen-8x16", upper: true, marker: 4, padding: 2 },
  halo: 2,
})
