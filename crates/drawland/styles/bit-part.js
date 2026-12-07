// Bit Part, a 1-bit screen: the map in black and white pixels, every pixel one or the other
// (800 × 480). Buildings solid black, like Nolli's plan of Rome, so the
// streets are the white between them; water in waves, parks stippled;
// main roads white between black edges; names in a pixel
// font, each with a pixel of clear screen round its letters. The night is
// `lights-out`.
// `drawland bit-part -o map.png`.
title("Bit Part")

// ---------------------------------------------------------------------------
// 1. PARAMETERS & STYLE PALETTE
// ---------------------------------------------------------------------------

output({
  lat: 45.4375,
  lng: 12.3358,
  scale: "3m", // the ground one pixel spans
  projection: "webmercator",
  screen: { kind: "bitmap", width: "800px", height: "480px" },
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

paint({ id: "water", from: water, fill: { pattern: "waves" } })
// Parks only from a town across: farther, a region's woods and fields were
// seconds of every scene.
paint({ id: "parks", from: parks, minzoom: 10, fill: { pattern: "stipple" } })
// The shore and the rivers over the parks: a stipple lays its paper too, and
// where a shore's pixels fall on the land's side it broke the line.
paint({ id: "shore", from: lines.rings(water) })
paint({ id: "canals", from: canals, halo: 1 })
paint({ id: "buildings", from: buildings, fill: { pattern: "solid" } })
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
