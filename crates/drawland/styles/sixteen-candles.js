// Sixteen Candles, 16 colours: the 1-bit map in an EGA screen's sixteen colours (800 × 480),
// every pixel one of them, as a PC drew maps in 1985: the sea blue with
// darker waves, parks green and stippled, buildings grey blocks, the main
// roads yellow between black edges, railways red. Written as an indexed
// PNG; `/pixel` and `drawland term` move it.
// `drawland sixteen-candles -o map.png`.
title("Sixteen Candles")

// ---------------------------------------------------------------------------
// 1. PARAMETERS & STYLE PALETTE
// ---------------------------------------------------------------------------

// EGA's sixteen by name, the paper first and the ink second.
const EGA = {
  white: "#ffffff", black: "#000000", blue: "#0000aa", green: "#00aa00",
  cyan: "#00aaaa", red: "#aa0000", magenta: "#aa00aa", brown: "#aa5500",
  grey: "#aaaaaa", darkGrey: "#555555", lightBlue: "#5555ff", lightGreen: "#55ff55",
  lightCyan: "#55ffff", lightRed: "#ff5555", lightMagenta: "#ff55ff", yellow: "#ffff55",
}

output({
  lat: 45.4375,
  lng: 12.3358,
  scale: "3m", // the ground one pixel spans
  projection: "webmercator",
  // EGA's sixteen, in the order of `EGA` above (written out, so the
  // output stays a literal the editor's card can move).
  screen: {
    kind: "bitmap", width: "800px", height: "480px",
    palette: [
      "#ffffff", "#000000", "#0000aa", "#00aa00", "#00aaaa", "#aa0000", "#aa00aa", "#aa5500",
      "#aaaaaa", "#555555", "#5555ff", "#55ff55", "#55ffff", "#ff5555", "#ff55ff", "#ffff55",
    ],
  },
})

const MAJOR = ["motorway", "trunk", "primary", "secondary"]
const MINOR = ["tertiary", "minor", "service"]
// The streets named: the main ones and the next class down.
const NAMED = [...MAJOR, "tertiary"]

// ---------------------------------------------------------------------------
// 2. FEATURES & GEOMETRY
// ---------------------------------------------------------------------------

const water = areas.polygons(features.tiles("water"))
const canals = lines.of(features.tiles("waterway:canal,river,stream"))
// Parks on land only: a marine reserve (the Pelagos Sanctuary, a triangle
// from Provence to Liguria to Corsica) is a park in the tiles, not on the sea.
const parks = areas.difference(areas.polygons(features.tiles("parks", "grass", "forest")), water)
const buildings = areas.polygons(features.tiles("buildings"))
const roads = features.tiles("roads")
const major = lines.of(features.where(roads, { class: MAJOR }))
// Far out, the roads by class: fewer the farther, each a single line.
const motorways = lines.of(features.where(roads, { class: "motorway" }))
const trunks = lines.of(features.where(roads, { class: "trunk" }))
const arterials = lines.of(features.where(roads, { class: ["primary", "secondary"] }))
const minor = lines.of(features.where(roads, { class: MINOR }))
const rail = lines.of(features.tiles("rail"))
const streetNames = features.where(features.tiles("road_names"), { class: NAMED })

// ---------------------------------------------------------------------------
// 3. PAINT, bottom first
// ---------------------------------------------------------------------------

paint({ id: "sea", from: water, fill: { pattern: "solid", ink: EGA.lightBlue } })
paint({ id: "waves", from: water, fill: { pattern: "waves", ink: EGA.blue, opaque: false } })
paint({ id: "shore", from: lines.rings(water), line: { ink: EGA.blue } })
paint({ id: "canals", from: canals, line: { ink: EGA.blue }, halo: 1 })
paint({ id: "grass", from: parks, fill: { pattern: "solid", ink: EGA.lightGreen } })
// Parks only from a town across: farther, a region's woods and fields were
// seconds of every scene.
paint({ id: "parks", from: parks, minzoom: 10, fill: { pattern: "stipple", ink: EGA.green, opaque: false } })
paint({ id: "buildings", from: buildings, fill: { pattern: "solid", ink: EGA.darkGrey } })
// Streets only from a town's width, railways from a region's.
paint({ id: "streets", from: minor, minzoom: 12, halo: 1 })
paint({ id: "rail", from: rail, minzoom: 9, line: { dash: [4, 2], ink: EGA.red }, halo: 1 })
// Near, the main roads yellow between black edges; far, single lines by class.
paint({ id: "road_edges", from: major, minzoom: 11, line: { width: 5 }, halo: 1 })
paint({ id: "roads", from: major, minzoom: 11, line: { width: 3, ink: EGA.yellow } })
paint({ id: "arterials_far", from: arterials, minzoom: 8, maxzoom: 11, line: { ink: EGA.brown }, halo: 1 })
paint({ id: "trunks_far", from: trunks, minzoom: 6, maxzoom: 11, line: { ink: EGA.lightRed }, halo: 1 })
paint({ id: "motorways_far", from: motorways, maxzoom: 11, line: { ink: EGA.red }, halo: 1 })

// The names in a hierarchy, by the zoom and what is named (Mapbox
// expressions, as a web map's style writes them): from far, the oceans
// largest, then the seas, the capitals small with a dot; nearer, a city's
// name grows past its quarters', which come in only near, smallest.
paint({ id: "street_names", from: streetNames, minzoom: 14, filter: ["!=", ["get", "class"], "ferry"], text: { font: "spleen-5x8", spacing: 220 }, halo: 1 })
paint({
  id: "water_names",
  from: features.tiles("water_name:*"),
  filter: ["any", ["match", ["get", "class"], ["ocean", "sea"], true, false], [">=", ["zoom"], 9]],
  text: {
    font: ["match", ["get", "class"],
      "ocean", ["step", ["zoom"], "spleen-8x16", 6, "spleen-6x12"],
      "sea", "spleen-6x12",
      ["step", ["zoom"], "spleen-5x8", 14, "spleen-6x12"]],
  },
  halo: 1,
})
paint({
  id: "places",
  from: features.tiles("place:city,town,village,suburb,quarter,neighbourhood,island"),
  // Capitals from the globe on, cities from a continent's width, then
  // towns, villages and suburbs, quarters last.
  filter: ["case",
    ["==", ["get", "capital"], 2], true,
    ["==", ["get", "class"], "city"], [">=", ["zoom"], 4],
    ["==", ["get", "class"], "town"], [">=", ["zoom"], 8],
    ["match", ["get", "class"], ["village", "suburb", "island"], true, false], [">=", ["zoom"], 11],
    [">=", ["zoom"], 14]],
  text: {
    // A country's capital a step ahead of its cities.
    font: ["match", ["get", "class"],
      "city", ["case",
        ["==", ["get", "capital"], 2], ["step", ["zoom"], "spleen-6x12", 6, "spleen-8x16", 10, "spleen-12x24"],
        ["step", ["zoom"], "spleen-5x8", 6, "spleen-6x12", 9, "spleen-8x16", 12, "spleen-12x24"]],
      "town", ["step", ["zoom"], "spleen-5x8", 11, "spleen-6x12", 13, "spleen-8x16"],
      ["suburb", "village", "island"], ["step", ["zoom"], "spleen-5x8", 14, "spleen-6x12", 16, "spleen-8x16"],
      ["step", ["zoom"], "spleen-5x8", 16, "spleen-6x12"]],
    upper: ["match", ["get", "class"], ["city", "town", "suburb"], true, false],
    marker: ["match", ["get", "class"], "city", 5, "town", 4, "village", 3, null],
    padding: 2,
  },
  halo: 2,
})
