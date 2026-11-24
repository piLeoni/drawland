// 1-bit night: the day's plan with the lights out, drawn as the day is and
// written inverted (`invert`): the ground black, buildings in a fine grain
// of lit windows, streets and shores in white lines, the sea in white
// waves, main roads dark between light edges, names white. The day is
// `1-bit.js`.
// `drawland configs/1-bit-night.js -o map.png`.
title("1-bit night")

// ---------------------------------------------------------------------------
// 1. PARAMETERS & STYLE PALETTE
// ---------------------------------------------------------------------------

output({
  lat: 22.2988,
  lng: 114.1722, // Tsim Sha Tsui, Hong Kong
  scale: "3m", // the ground one pixel spans
  projection: "webmercator",
  screen: { kind: "bitmap", width: "800px", height: "480px", invert: true },
})

const MAJOR = ["motorway", "trunk", "primary", "secondary"]
const MINOR = ["tertiary", "minor", "service"]
// The streets named: the main ones and the next class down.
const NAMED = [...MAJOR, "tertiary"]

// ---------------------------------------------------------------------------
// 2. FEATURES & GEOMETRY
// ---------------------------------------------------------------------------

const water = areas.polygons(features.tiles("water"))
const canals = lines.of(features.tiles("waterway:canal,river"))
// Rivers from a region across, streams only near: far out the tiles
// hold thousands of them, and they hid the land.
const streams = lines.of(features.tiles("waterway:stream"))
// Parks on land only: a marine reserve (the Pelagos Sanctuary, a triangle
// from Provence to Liguria to Corsica) is a park in the tiles, not on the sea.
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

// The heights first, only far out: near, a town high up would be all one
// grey. They darken as they climb.
paint({ id: "hills", from: hills, maxzoom: 10, fill: { tone: 0.12 } })
paint({ id: "highlands", from: highlands, maxzoom: 10, fill: { tone: 0.22 } })
paint({ id: "mountains", from: mountains, maxzoom: 10, fill: { tone: 0.34 } })
paint({ id: "water", from: water, fill: { pattern: "waves" } })
paint({ id: "shore", from: lines.rings(water) })
paint({ id: "canals", from: canals, minzoom: 9, halo: 1 })
paint({ id: "streams", from: streams, minzoom: 11, halo: 1 })
paint({ id: "parks", from: parks, minzoom: 10, fill: { pattern: "stipple" } })
// Sand dotted, marsh dashed, woods in small trees, over the heights;
// glaciers white within a line.
paint({ id: "sand", from: sand, fill: { pattern: "sparse", opaque: false } })
paint({ id: "marsh", from: marsh, fill: { pattern: "marsh", opaque: false } })
paint({ id: "woods", from: woods, fill: { pattern: "trees", opaque: false } })
paint({ id: "glaciers", from: ice, fill: { pattern: "solid", ink: "white" } })
paint({ id: "glacier_edges", from: lines.rings(ice) })
// Inverted, a dot of ink is a lit window.
paint({ id: "buildings", from: buildings, fill: { pattern: "dots" } })
// Streets only from a town's width, railways from a region's.
paint({ id: "streets", from: minor, minzoom: 12, halo: 1 })
paint({ id: "rail", from: rail, minzoom: 9, line: { dash: [4, 2] }, halo: 1 })
// Near (from zoom 11, about a town across the screen) the main roads are
// cased: a line two pixels wider under each, the road over it. Farther out
// a cased road is wider than the ground it stands for and the network turns
// to a tangle, so each is a single line, and only the larger classes as the
// map widens: motorways from the start, trunks from zoom 6, the rest from 8.
paint({ id: "road_edges", from: major, minzoom: 11, line: { width: 5 }, halo: 1 })
paint({ id: "roads", from: major, minzoom: 11, line: { width: 3, ink: "white" } })
paint({ id: "arterials_far", from: arterials, minzoom: 8, maxzoom: 11, halo: 1 })
paint({ id: "trunks_far", from: trunks, minzoom: 6, maxzoom: 11, halo: 1 })
paint({ id: "motorways_far", from: motorways, maxzoom: 11, halo: 1 })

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
