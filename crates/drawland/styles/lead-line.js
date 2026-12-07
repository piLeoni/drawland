// A sounding chart: the sea's depths, each beside a dot where it was read, as an old
// nautical chart writes them, between isobaths every 100 m (labelled every
// 500 m), and the coast. Monterey Bay, whose canyon runs deep close inshore.
//
// `features.soundings` reads the depth at loosely scattered points and
// `features.contours` traces the isobaths; both give back features whose
// depths are tags, so `modules.labels` writes them. The script never reads a
// depth itself.
title("Lead Line")

output({
  width: "210mm",
  height: "148mm",
  scale: "1:350000",
  bearing: 0,
  projection: "webmercator",
  lat: 36.76,
  lng: -122.02,
  tileZoom: 9,
  padding: 0,   // the chart keeps to CHART below; the title sits under it
})

const INK = "#1c2b44"
const BLUE = "#3d6e9e"
/** The chart's rectangle: 8 mm round, room for the title below. */
const CHART = areas.shape({ at: [page.width / 2, (page.height - 5) / 2], rect: [page.width - 16, page.height - 21] })

const sea = areas.intersect(engine.ocean(), CHART)
const land = areas.difference(CHART, sea)

/** Round intervals, in metres. */
const NICE = [1, 2, 5, 10, 20, 25, 50, 100, 200, 250, 500, 1000]
// Isobaths below the surface, every 100 m at 1:350 000 (the interval follows
// the scale); every 5th named.
const STEP = NICE.find((m) => m >= world.scale / 3500) ?? 1000
const isobaths = features.contours({ step: STEP, to: -STEP, blur: 6 })
const named = modules.labels({
  from: features.where(isobaths, { index: true }),
  keys: ["depth"],
  in: sea,
  size: "1.5mm",
  minSize: "1.5mm",
  padding: "0.4mm",
  spacing: "80mm",
})

// Soundings: read at loosely scattered points, as by hand; a dot where each
// was read, its depth beside it. They give way to the isobaths' names.
const depths = modules.labels({
  from: features.soundings({ every: "8mm", jitter: 0.6 }),
  keys: ["depth"],
  in: areas.grow(sea, -1.5),
  avoid: areas.grow(named.area, 0.6),
  size: "1.1mm",
  minSize: "1.1mm",
  padding: "0.6mm",
  marker: "0.22mm",
  // Repeats are the point: two soundings may read the same depth side by side.
  spacing: 0,
})

// The isobaths, dotted, broken under every number.
// Clear paper round every figure and dot: the isobaths stop short of them.
const gaps = areas.union(areas.grow(named.area, 0.9), areas.grow(depths.area, 0.6))
draw({
  id: "isobaths",
  from: lines.clip(lines.clip(lines.of(isobaths), sea), gaps, { invert: true }),
  stroke: { style: "dotted", gap: "0.6mm", color: BLUE, width: 0.18 },
})
draw({ id: "isobath_depths", from: named.lines, stroke: { color: BLUE, width: 0.18 } })
draw({ id: "soundings", from: depths.lines, stroke: { color: INK, width: 0.18 } })
// The dot where each depth was read: its outline, which the pen fills at this size.
draw({ id: "sounding_dots", from: lines.rings(depths.dots), stroke: { color: INK, width: 0.18 } })

// The coast, and the land in a light hatch.
draw({ id: "coast", from: lines.rings(sea), stroke: { color: INK, width: 0.18 } })
draw({ id: "land", from: fills.fill({ in: land, pattern: "lines", spacing: "1.1mm", angle: 45 }), stroke: { color: "#b9ad93", width: 0.18 } })
draw({ id: "frame", from: lines.rings(CHART), stroke: { color: INK, width: 0.18 } })

// The title: where the chart is, and its units.
/** A centre as `46.6187° N  12.3022° E`. @param {LatLng} c */
const where = (c) => `${Math.abs(c.lat).toFixed(4)}° ${c.lat < 0 ? "S" : "N"}  ${Math.abs(c.lng).toFixed(4)}° ${c.lng < 0 ? "W" : "E"}`

draw({
  id: "title",
  from: lines.text({ at: [page.width / 2, page.height - 6.5], text: `SOUNDINGS  ·  ${where(world.center)}  ·  depths in metres, isobaths every ${STEP} m`, size: "2mm" }),
  stroke: { color: INK, width: 0.18 },
})
