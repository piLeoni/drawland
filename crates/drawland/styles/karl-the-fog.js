title("Karl the Fog")
output({
  width: "24in",
  height: "6in",
  scale: "1:10000",   // terrain 3.79 × 0.947 mi
  bearing: -3,
  projection: "webmercator",
  lat: 37.7687541,
  lng: -122.483286,
  padding: "0.1in",
})

// Karl the Fog is City Grain under a sky: City Grain, read from drawland's
// repository on GitHub, drawn whole in a view, and the clouds drawn over it.
// Any style published as a file works the same way, yours or someone else's:
// give `view` its address (a GitHub raw file, a gist). A view that leaves out
// its rectangle, place and scale takes the page's, so the city follows the
// page wherever it is moved, and every change to City Grain reaches it.
const CITY_GRAIN = "https://raw.githubusercontent.com/piLeoni/drawland/main/crates/drawland/styles/city-grain.js"
const city = view({ id: "city" }, CITY_GRAIN)

// ═══════════════════════════════════════════════════════════════════════════
// CLOUDS
// ═══════════════════════════════════════════════════════════════════════════
// Cumulus over the city, seen from above (penfill `clouds`): puffs heaped on
// a body that rises and falls, stippled where it turns from the sun. The sky
// is fixed to the ground (`anchor: "ground"`): move the card a little and the
// same clouds slide by; take it elsewhere and there is another sky. What
// they cover clears the city under them; the same footprint, moved down-sun,
// is their shadow, stippled over the city.

/** The pen's nib (mm), City Grain's: every length below is `pen(k)` = k × PEN. */
const PEN = 0.2
/** @param {number} k @returns {number} */
const pen = (k) => PEN * k
/** @type {Stroke} */
const STROKE = { style: "solid", width: pen(1), cap: "round" }

/** @type {FillStyle} */
const CLOUDS = {
  pattern: "clouds",
  spacing: pen(25),        // a puff: 5 mm
  cell: pen(220),          // the masses and the clear gaps between them
  coverage: 0.38,
  light_angle: 225,        // the sun, from the top left
  light_elevation: 30,
  seed: 4,
  anchor: "ground",        // one sky over the world: these clouds over this bay, others elsewhere
}
/** How far the shadow falls from its cloud, mm: the clouds' height above the ground. */
const SHADOW_DROP = pen(40)
/** @type {FillStyle} */
const FILL_SHADOW = { pattern: "stipple", spacing: pen(2.6), mark: pen(0.6) }

const sky = page.frame
const cloudCover = fills.cover({ in: sky, ...CLOUDS })
const sun = (CLOUDS.light_angle * Math.PI) / 180
const cast = areas.move(cloudCover, [-Math.cos(sun) * SHADOW_DROP, -Math.sin(sun) * SHADOW_DROP])
const cloudShadow = areas.difference(areas.intersect(cast, sky), cloudCover)

draw({ id: "cloud_shadow", from: fills.fill({ in: cloudShadow, ...FILL_SHADOW }), stroke: STROKE })
draw({ id: "clouds", from: fills.fill({ in: sky, ...CLOUDS }), stroke: STROKE })
compose.mask({ name: "mask_under_clouds", from: cloudCover, occludes: [city] })
