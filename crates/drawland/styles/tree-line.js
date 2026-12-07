// Isolines coloured by height: a contour every 20 m at 1:25 000 (the interval
// follows the scale), coloured from the lowest on this map to the highest.
// The index contours (every fifth) are drawn solid and labelled along the
// line, with clear paper round each height; the others are dashed.
//
// The script never reads a height. `features.contours` makes the contours
// as features whose heights are tags: `ele`, `index` on every 5th, and `t`,
// 0 at the lowest contour on the map and 1 at the highest. Picking by `t`
// fits the ramp to any place: the Alps and the Fens both get all of it.
title("Tree Line")

output({
  width: "210mm",
  height: "148mm",
  scale: "1:25000",
  bearing: 0,
  projection: "webmercator",
  lat: 46.6187,
  lng: 12.3022,
  tileZoom: 13,
  padding: 0,   // the map keeps to MAP below; the caption sits under it
})

/** The map's rectangle: 6 mm round, room for the caption below. */
const MAP = areas.shape({ at: [page.width / 2, (page.height - 4) / 2], rect: [page.width - 12, page.height - 16] })
/** Round intervals, in metres. */
const NICE = [1, 2, 5, 10, 20, 25, 50, 100, 200, 250, 500, 1000]
/** The contour interval: about 1 m for every 1 250 of the scale (20 m at 1:25 000). */
const STEP = NICE.find((m) => m >= world.scale / 1250) ?? 1000
const iso = features.contours({ step: STEP })

// Heights along the index contours, set in the line.
const named = modules.labels({
  from: features.where(iso, { index: true }),
  keys: ["ele"],
  in: MAP,
  size: "1.6mm",
  minSize: "1.6mm",
  padding: "0.4mm",
  spacing: "60mm",
})
// Clear paper round every height: the contours stop 1 mm short of the figures.
const gaps = areas.grow(named.area, 1)
/** Contour lines inside the map, broken where a height is written. @param {Features} f */
const contourLines = (f) => lines.clip(lines.clip(lines.of(f), MAP), gaps, { invert: true })

// Low to high: valley green, pasture, ochre scree, rock brown, snow grey-violet.
const RAMP = ["#3f7f5a", "#8fae5d", "#d3b25e", "#a8673f", "#6d5a7a"]
const BINS = 12
for (let i = 0; i < BINS; i++) {
  const band = features.where(iso, { t: { min: i / BINS, max: i === BINS - 1 ? 1.01 : (i + 1) / BINS } })
  const color = ink.ramp(RAMP, i / (BINS - 1))
  // One pen width throughout: the index contours solid, the rest dashed.
  draw({ id: `iso_${i}`, from: contourLines(features.where(band, { index: false })), stroke: { style: "dash", dash: "1.2mm", gap: "0.6mm", color, width: 0.18 } })
  draw({ id: `iso_${i}_index`, from: contourLines(features.where(band, { index: true })), stroke: { color, width: 0.18 } })
}
draw({ id: "heights", from: named.lines, stroke: { color: "#4a3b33", width: 0.18 } })

// The page's collar: the place and the contour interval.
/** A centre as `46.6187° N  12.3022° E`. @param {LatLng} c */
const where = (c) => `${Math.abs(c.lat).toFixed(4)}° ${c.lat < 0 ? "S" : "N"}  ${Math.abs(c.lng).toFixed(4)}° ${c.lng < 0 ? "W" : "E"}`

draw({
  id: "caption",
  from: lines.text({ at: [page.width / 2, page.height - 5], text: `${where(world.center)}  ·  1:${world.scale}  ·  contours every ${STEP} m`, size: "1.8mm" }),
  stroke: { color: "#4a3b33", width: 0.18 },
})
