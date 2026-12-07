// Green Screen, plain ASCII: the map in plain ASCII on a green phosphor screen, as an
// old terminal would draw it. Water a tilde every cell (so the land, blank,
// stands out of it), buildings in hashes, roads in `- | / \ +`, names in
// capitals for places. No Braille, no box drawing: it reads on any
// terminal, in any font.
// Built into `drawland term` as `ascii`.
title("Green Screen")

// ---------------------------------------------------------------------------
// 1. PARAMETERS & STYLE PALETTE
// ---------------------------------------------------------------------------

output({
  lat: 41.8818,
  lng: -87.6298, // the Loop, Chicago
  scale: "8m", // the ground one character spans (a row, twice that)
  projection: "webmercator",
  screen: { kind: "text", width: "120ch", height: "44ch" },
})

const INK = {
  screen: "#0a0f0a",
  dim: "#1f7a2e",
  mid: "#2fbf47",
  bright: "#41ff41",
}

const MAJOR = ["motorway", "trunk", "primary", "secondary"]
const MINOR = ["tertiary", "minor", "service"]

// ---------------------------------------------------------------------------
// 2. FEATURES & GEOMETRY
// ---------------------------------------------------------------------------

const water = areas.polygons(features.tiles("water"))
const parks = areas.difference(areas.polygons(features.tiles("parks", "grass")), water)
// The land as an atlas draws it: woods, sand, marsh and glaciers from the
// vector tiles (from about a region across the screen), the heights from
// the terrain tiles, which reach the globe.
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
// Far out, the roads by class: fewer the farther (the zoom counts
// characters), or the network covers the land.
const motorways = lines.of(features.where(roads, { class: "motorway" }))
const trunks = lines.of(features.where(roads, { class: "trunk" }))
const arterials = lines.of(features.where(roads, { class: ["primary", "secondary"] }))
const rail = lines.of(features.tiles("rail"))

// ---------------------------------------------------------------------------
// 3. PAINT, bottom first
// ---------------------------------------------------------------------------

paint({ id: "land", from: page.frame, fill: { background: INK.screen } })
// The heights only far out (the zoom counts characters: a region across
// the screen): near, a town high up would be all one colour. Woods,
// sand, marsh and ice over them.
paint({ id: "hills", from: hills, maxzoom: 7, fill: { chars: ["n   ", "  n "], color: INK.dim } })
paint({ id: "highlands", from: highlands, maxzoom: 7, fill: { chars: ["^ ", "  ^ "], color: INK.dim } })
paint({ id: "mountains", from: mountains, maxzoom: 7, fill: { chars: ["^ ", " ^"], color: INK.mid } })
paint({ id: "sand", from: sand, fill: { chars: [".   ", "  . "], color: INK.dim } })
paint({ id: "marsh", from: marsh, fill: { chars: ["_  ", "  _"], color: INK.dim } })
paint({ id: "woods", from: woods, fill: { chars: ["T  ", "  T "], color: INK.mid } })
paint({ id: "glaciers", from: ice, fill: { chars: ["*   ", "  * "], color: INK.mid } })
paint({ id: "water", from: water, fill: { chars: "~", color: INK.dim, background: INK.screen } })
paint({ id: "parks", from: parks, minzoom: 7, fill: { chars: ",", color: INK.dim } })
paint({ id: "buildings", from: buildings, fill: { chars: "#", color: INK.dim } })
paint({ id: "streets", from: minor, minzoom: 9, line: { style: "ascii", color: INK.mid } })
paint({ id: "rail", from: rail, minzoom: 6, line: { char: "=", color: INK.mid } })
paint({ id: "roads", from: major, minzoom: 8, line: { style: "ascii", color: INK.bright } })
paint({ id: "arterials_far", from: arterials, minzoom: 5, maxzoom: 8, line: { style: "ascii", color: INK.bright } })
paint({ id: "trunks_far", from: trunks, minzoom: 3, maxzoom: 8, line: { style: "ascii", color: INK.bright } })
paint({ id: "motorways_far", from: motorways, maxzoom: 8, line: { style: "ascii", color: INK.bright } })

// The names in a hierarchy (Mapbox expressions; the zoom counts
// characters): from far the capitals and oceans, then cities in capitals
// with a `*`, towns with a `+`, their quarters in the dim green, streets
// only near.
paint({
  id: "street_names",
  from: features.tiles("road_names"),
  minzoom: 11,
  filter: ["!=", ["get", "class"], "ferry"],
  text: { color: INK.dim, spacing: 50 },
})
paint({
  id: "water_names",
  from: features.tiles("water_name:*"),
  filter: ["any", ["match", ["get", "class"], ["ocean", "sea"], true, false], [">=", ["zoom"], 6]],
  text: { color: INK.mid, upper: ["==", ["get", "class"], "ocean"] },
})
paint({
  id: "places",
  from: features.tiles("place:city,town,village,suburb,quarter,neighbourhood,island"),
  filter: ["case",
    ["==", ["get", "capital"], 2], true,
    ["==", ["get", "class"], "city"], [">=", ["zoom"], 1],
    ["==", ["get", "class"], "town"], [">=", ["zoom"], 5],
    ["match", ["get", "class"], ["village", "suburb", "island"], true, false], [">=", ["zoom"], 8],
    [">=", ["zoom"], 11]],
  text: {
    upper: ["match", ["get", "class"], ["city", "town"], true, false],
    marker: ["match", ["get", "class"], "city", "*", "town", "+", null],
    color: ["match", ["get", "class"], ["city", "town"], INK.bright, INK.mid],
    padding: 2,
  },
  halo: [1, 0],
})
