// Terminal day: the night's map (`night.js`) in daylight, on paper:
// ink-blue waves on a pale sea, the land green, buildings in warm grey blocks, roads in
// ochre, names dark. Built into `drawland term` beside the night;
// `drawland configs/terminal-day.js -o -` prints it.
title("Terminal day")

// ---------------------------------------------------------------------------
// 1. PARAMETERS & STYLE PALETTE
// ---------------------------------------------------------------------------

output({
  lat: 40.7549,
  lng: -73.984, // Midtown Manhattan
  scale: "8m", // the ground one character spans (a row, twice that)
  projection: "webmercator",
  screen: { kind: "text", width: "120ch", height: "44ch" },
})

const INK = {
  land: "#d3e3b8",
  sea: "#d4e3ee",
  wave: "#4f7fae",
  canal: "#3f78b5",
  park: "#dfead2",
  hill: "#e3dfb5",
  highland: "#d8c99c",
  mountain: "#cbb68a",
  ridge: "#a08a5c",
  peak: "#7a5a2e",
  wood: "#c4dba9",
  sand: "#b39556",
  sandGround: "#efe3b8",
  marsh: "#4f8f9a",
  ice: "#f4f8fb",
  leaf: "#5a8f45",
  building: "#c9c1b2",
  street: "#8c8a84",
  road: "#b8741a",
  rail: "#8a5cb8",
  // A street's name: under the places'.
  streetName: "#6e6c66",
  // A quarter's name: the place's colour, quieter.
  quarter: "#7a5a3a",
  place: "#a8361a",
  waterName: "#2b5f96",
}

/** @type {string[]} */
const WAVES = ["~     ", "   ~  "]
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
// Parks on land only: a marine reserve (the Pelagos Sanctuary, a triangle
// from Provence to Liguria to Corsica) is a park in the tiles, not on the sea.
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
const paths = lines.of(features.tiles("paths"))
const rail = lines.of(features.tiles("rail"))

// ---------------------------------------------------------------------------
// 3. PAINT, bottom first
// ---------------------------------------------------------------------------

paint({ id: "land", from: page.frame, fill: { background: INK.land } })
// The heights only far out (the zoom counts characters: a region across
// the screen): near, a town high up would be all one colour. Woods,
// sand, marsh and ice over them.
paint({ id: "hills", from: hills, maxzoom: 7, fill: { background: INK.hill } })
paint({ id: "highlands", from: highlands, maxzoom: 7, fill: { chars: ["^   ", "  ^ "], color: INK.ridge, background: INK.highland } })
paint({ id: "mountains", from: mountains, maxzoom: 7, fill: { chars: ["^ ", " ^"], color: INK.peak, background: INK.mountain } })
paint({ id: "sand", from: sand, fill: { chars: [".   ", "  . "], color: INK.sand, background: INK.sandGround } })
paint({ id: "marsh", from: marsh, fill: { chars: ["_  ", "  _"], color: INK.marsh } })
paint({ id: "woods", from: woods, fill: { chars: ["♣ ", "  ♣ "], color: INK.leaf, background: INK.wood } })
paint({ id: "glaciers", from: ice, fill: { chars: " ", background: INK.ice } })
paint({ id: "water", from: water, fill: { chars: WAVES, color: INK.wave, background: INK.sea } })
paint({ id: "canals", from: canals, minzoom: 6, line: { color: INK.canal } })
paint({ id: "streams", from: streams, minzoom: 8, line: { color: INK.canal } })
paint({ id: "parks", from: parks, minzoom: 7, fill: { chars: "\"", color: INK.leaf, background: INK.park } })
paint({ id: "buildings", from: buildings, fill: { blocks: true, color: INK.building } })
paint({ id: "paths", from: paths, minzoom: 10, line: { color: INK.street } })
paint({ id: "streets", from: minor, minzoom: 9, line: { color: INK.street } })
paint({ id: "rail", from: rail, minzoom: 6, line: { style: "double", color: INK.rail } })
paint({ id: "roads", from: major, minzoom: 8, line: { style: "box", color: INK.road } })
paint({ id: "arterials_far", from: arterials, minzoom: 5, maxzoom: 8, line: { style: "box", color: INK.road } })
paint({ id: "trunks_far", from: trunks, minzoom: 3, maxzoom: 8, line: { style: "box", color: INK.road } })
paint({ id: "motorways_far", from: motorways, maxzoom: 8, line: { style: "box", color: INK.road } })

// Names: places first (a mark, the name beside it), then water, then streets.
// The names in a hierarchy, by the zoom and what is named (Mapbox
// expressions; the zoom counts characters, a character being some eight
// pixels, so three below a pixel map's): from far the oceans and the
// capitals, nearer the cities in capitals with a ◆, their quarters in
// quieter letters as they come in.
paint({
  id: "street_names",
  from: features.tiles("road_names"),
  minzoom: 11,
  filter: ["!=", ["get", "class"], "ferry"],
  text: { color: INK.streetName, spacing: 50 },
})
paint({
  id: "water_names",
  from: features.tiles("water_name:*"),
  filter: ["any", ["match", ["get", "class"], ["ocean", "sea"], true, false], [">=", ["zoom"], 6]],
  text: { color: INK.waterName, upper: ["==", ["get", "class"], "ocean"] },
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
    marker: ["match", ["get", "class"], "city", "◆", "town", "◇", "village", "·", null],
    color: ["match", ["get", "class"], ["city", "town", "village"], INK.place, INK.quarter],
    padding: 2,
  },
  halo: [1, 0],
})
