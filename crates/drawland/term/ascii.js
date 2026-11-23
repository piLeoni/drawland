// Terminal ASCII: the map in plain ASCII on a green phosphor screen, as an
// old terminal would draw it. Water a tilde every cell (so the land, blank,
// stands out of it), buildings in hashes, roads in `- | / \ +`, names in
// capitals for places. No Braille, no box drawing: it reads on any
// terminal, in any font.
// Built into `drawland term` as `ascii`.
title("Terminal ASCII")

// ---------------------------------------------------------------------------
// 1. PARAMETERS & STYLE PALETTE
// ---------------------------------------------------------------------------

output({
  lat: 45.4375,
  lng: 12.3358,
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
const parks = areas.difference(areas.polygons(features.tiles("parks", "grass", "forest")), water)
const buildings = areas.polygons(features.tiles("buildings"))
const roads = features.tiles("roads")
const major = lines.of(features.where(roads, { class: MAJOR }))
const minor = lines.of(features.where(roads, { class: MINOR }))
const rail = lines.of(features.tiles("rail"))

// ---------------------------------------------------------------------------
// 3. PAINT, bottom first
// ---------------------------------------------------------------------------

paint({ id: "land", from: page.frame, fill: { background: INK.screen } })
paint({ id: "water", from: water, fill: { chars: "~", color: INK.dim, background: INK.screen } })
paint({ id: "parks", from: parks, fill: { chars: ",", color: INK.dim } })
paint({ id: "buildings", from: buildings, fill: { chars: "#", color: INK.dim } })
paint({ id: "streets", from: minor, line: { style: "ascii", color: INK.mid } })
paint({ id: "rail", from: rail, line: { char: "=", color: INK.mid } })
paint({ id: "roads", from: major, line: { style: "ascii", color: INK.bright } })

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
