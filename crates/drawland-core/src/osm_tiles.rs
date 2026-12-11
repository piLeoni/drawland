//! `features.osm` read from the vector tiles when they hold what it asks.
//!
//! Overpass is slow and, from a browser, often fails; the tiles are fast and
//! already fetched. Each tag of a selection that has a tile equivalent here
//! is read from the tiles, and each feature kept there also carries the OSM
//! tag it answers (`natural=peak`), so `features.where` and label rules
//! written for OSM still find it. The tags left over go to Overpass.
//!
//! The tiles carry few tags (a class, a name, a height or a rank), so a
//! selection whose features are later read by a tag the tiles lack
//! (`features.where(…, { "building:levels": … })`) stays on Overpass whole:
//! see [`settle`]. `slowOverpass: true` asks for Overpass anyway.

use crate::grammar::{Grammar, Name, Op, Section, Select, TileSelect};
use crate::select::{Selector, TagMatch};

/// OSM `key=value`, the tile rule holding the same features, and the tags
/// the tile layer gives them besides its class and name. A value of `*` is
/// `key: true` (any value), tagged `yes` on the feature.
const TABLE: &[(&str, &str, &str)] = &[
    ("natural", "peak", "mountain_peak:peak"),
    ("natural", "volcano", "mountain_peak:volcano"),
    ("natural", "saddle", "mountain_peak:saddle"),
    ("natural", "water", "water:!ocean,!swimming_pool"),
    ("place", "city", "place:city"),
    ("place", "town", "place:town"),
    ("place", "village", "place:village"),
    ("place", "hamlet", "place:hamlet"),
    ("place", "suburb", "place:suburb"),
    ("place", "quarter", "place:quarter"),
    ("place", "neighbourhood", "place:neighbourhood"),
    ("place", "isolated_dwelling", "place:isolated_dwelling"),
    ("waterway", "river", "waterway:river"),
    ("waterway", "stream", "waterway:stream"),
    ("waterway", "canal", "waterway:canal"),
    ("building", "*", "building:*"),
];

/// The attributes of each layer of the OpenMapTiles schema that the tiles
/// keep, besides those of every layer ([`EVERY_LAYER`]).
const LAYER_TAGS: &[(&str, &[&str])] = &[
    ("mountain_peak", &["ele", "ele_ft", "rank", "customary_ft"]),
    ("place", &["rank", "capital", "iso_a2"]),
    ("waterway", &["brunnel", "intermittent"]),
    ("water", &["brunnel", "intermittent"]),
    ("building", &["render_height", "render_min_height", "colour", "hide_3d"]),
];

/// What every tile feature carries: its layer, class and names.
const EVERY_LAYER: &[&str] =
    &[crate::tiles::LAYER_TAG, "class", "subclass", "name", "name:latin", "name:en", "name_en", "name_int"];

/// One tag of the selection and the tile rule answering it.
#[derive(Debug, Clone, PartialEq)]
pub struct OsmRule {
    pub key: String,
    pub value: String,
    pub item: String,
    pub filter: terramask::Filter,
}

impl OsmRule {
    fn layer(&self) -> &str {
        self.item.split(':').next().unwrap_or_default()
    }
}

/// A selection read from the tiles: as written, its tile rules, and the
/// tags left for Overpass.
#[derive(Debug, Clone, PartialEq)]
pub struct OsmAsTiles {
    pub selector: Selector,
    pub rules: Vec<OsmRule>,
    /// What the tiles do not hold, from Overpass.
    pub rest: Option<Selector>,
}

impl OsmAsTiles {
    /// The tile rules, as `tiles_select` items.
    pub fn items(&self) -> Vec<String> {
        self.rules.iter().map(|r| r.item.clone()).collect()
    }

    /// Whether a feature read from the tiles can carry `key`, as one from
    /// OSM would: the OSM tag it answers, or one its layer keeps.
    fn carries(&self, key: &str) -> bool {
        EVERY_LAYER.contains(&key)
            || self.rules.iter().any(|r| {
                r.key == key || LAYER_TAGS.iter().any(|(l, tags)| *l == r.layer() && tags.contains(&key))
            })
    }
}

fn rule_for(key: &str, value: &str) -> Option<&'static str> {
    TABLE.iter().find(|(k, v, _)| *k == key && *v == value).map(|(_, _, r)| *r)
}

/// The tile rules for `selector`, with what the tiles do not hold left for
/// Overpass; `None` when the tiles hold none of it, or it asks for Overpass.
pub fn redirect(selector: &Selector) -> Option<OsmAsTiles> {
    if !selector.except.is_empty() || selector.underground || selector.slow_overpass {
        return None;
    }
    let mut rules = Vec::new();
    let mut rest: Select = Vec::new();
    for (key, m) in &selector.any {
        let values: Vec<&str> = match m {
            TagMatch::Present(true) => vec!["*"],
            TagMatch::Present(false) => return None,
            TagMatch::Values(vs) => vs.iter().map(String::as_str).collect(),
        };
        let mut left: Vec<String> = Vec::new();
        for value in values {
            let Some(item) = rule_for(key, value) else {
                left.push(value.to_string());
                continue;
            };
            let filter = terramask::Filter::parse(&[item]).ok()?;
            let value = if value == "*" { "yes" } else { value };
            rules.push(OsmRule { key: key.clone(), value: value.into(), item: item.into(), filter });
        }
        match (m, left.is_empty()) {
            (_, true) => {}
            (TagMatch::Present(_), false) => rest.push((key.clone(), m.clone())),
            (TagMatch::Values(_), false) => rest.push((key.clone(), TagMatch::Values(left))),
        }
    }
    if rules.is_empty() {
        return None;
    }
    let rest = (!rest.is_empty()).then(|| Selector { any: rest, ..selector.clone() });
    Some(OsmAsTiles { selector: selector.clone(), rules, rest })
}

/// The tags read from the features of `name`, by every def, label rule and
/// paint entry they reach (through `features.where`, which keeps them);
/// `Err` when a module reads them, whose tags cannot be listed.
fn tags_read(g: &Grammar, name: &Name, out: &mut Vec<String>) -> Result<(), String> {
    for def in g.all_defs() {
        if !def.op.refs().contains(name) {
            continue;
        }
        match &def.op {
            Op::Where(w) => {
                out.extend(w.tags.iter().map(|(k, _)| k.clone()));
                tags_read(g, &def.reference(), out)?;
            }
            Op::Labels(l) => {
                out.extend(l.style.rules.iter().flat_map(|r| r.tags.iter().map(|(k, _)| k.clone())));
                // The text is read from the first key present: the tiles' own
                // name stands in for `name`, not for `name:de`.
                out.extend(l.style.keys.first().cloned());
            }
            Op::Module(m) => return Err(format!("modules.{} reads it", m.name)),
            _ => {}
        }
    }
    for p in g.paint.iter().filter(|p| p.from.module.is_none() && &p.from.name == name) {
        if let Some((json, _)) = &p.shown.filter {
            gets(json, out);
        }
    }
    Ok(())
}

/// The keys an expression reads with `["get", key]`.
fn gets(v: &serde_json::Value, out: &mut Vec<String>) {
    if let serde_json::Value::Array(a) = v {
        if let [serde_json::Value::String(op), serde_json::Value::String(k), ..] = a.as_slice() {
            if op == "get" || op == "has" {
                out.push(k.clone());
            }
        }
        a.iter().for_each(|x| gets(x, out));
    }
}

/// Why the features of `name`, read from the tiles, would not be what
/// Overpass gives: a tag read later that the tiles lack. `None`: they will do.
fn lacks(g: &Grammar, name: &Name, osm: &OsmAsTiles) -> Option<String> {
    let mut read = Vec::new();
    if let Err(why) = tags_read(g, name, &mut read) {
        return Some(why);
    }
    let missing: Vec<String> = read.into_iter().filter(|k| !osm.carries(k)).fold(Vec::new(), |mut v, k| {
        if !v.contains(&k) {
            v.push(k);
        }
        v
    });
    (!missing.is_empty()).then(|| format!("the script reads {}, which the tiles lack", missing.join(", ")))
}

/// Every `features.osm` read from the tiles whose features the script then
/// reads by a tag the tiles lack, put back on Overpass whole.
pub fn settle(g: &mut Grammar) {
    let back: Vec<Name> = g
        .all_defs()
        .filter_map(|d| match &d.op {
            Op::TileSelect(TileSelect { osm: Some(osm), .. }) => lacks(g, &d.reference(), osm).map(|_| d.reference()),
            _ => None,
        })
        .collect();
    for (section, defs) in g.sections.iter_mut() {
        if *section != Section::Features {
            continue;
        }
        for d in defs.iter_mut() {
            if !back.contains(&d.reference()) {
                continue;
            }
            if let Op::TileSelect(TileSelect { osm: Some(osm), .. }) = &d.op {
                d.op = Op::Select(osm.selector.clone());
            }
        }
    }
}

/// What goes to Overpass, which is slow: each `features.osm` or the part of
/// one the tiles do not hold, its tags written `key=value`, and why.
/// Modules reading OSM of their own are not listed.
pub fn overpass(g: &Grammar) -> Vec<(String, String)> {
    g.all_defs()
        .filter_map(|d| match &d.op {
            Op::Select(sel) if sel.slow_overpass => Some((describe(&sel.any), "slowOverpass asks for it".into())),
            Op::Select(sel) => Some(match redirect(sel) {
                Some(osm) => (
                    describe(&sel.any),
                    lacks(g, &d.reference(), &osm).unwrap_or_else(|| "not in the vector tiles".into()),
                ),
                None => (describe(&sel.any), "not in the vector tiles".into()),
            }),
            Op::TileSelect(TileSelect { osm: Some(OsmAsTiles { rest: Some(rest), .. }), .. }) => {
                Some((describe(&rest.any), "not in the vector tiles".into()))
            }
            _ => None,
        })
        .collect()
}

/// The tags of `selection` written `key=value`, for a note.
pub fn describe(selection: &Select) -> String {
    selection
        .iter()
        .map(|(k, m)| match m {
            TagMatch::Present(true) => format!("{k}=*"),
            TagMatch::Present(false) => format!("!{k}"),
            TagMatch::Values(vs) => format!("{k}={}", vs.join("|")),
        })
        .collect::<Vec<_>>()
        .join(", ")
}

#[cfg(test)]
mod tests {
    use crate::grammar::{from_yaml, Grammar, Op};

    fn graph(features: &str, rest: &str) -> Grammar {
        from_yaml(&format!("output: {{ width: 100mm, height: 50mm }}\n$features:\n{features}{rest}")).expect("profile loads")
    }

    fn op<'a>(g: &'a Grammar, name: &str) -> &'a Op {
        &g.all_defs().find(|d| d.name == name).expect("def").op
    }

    #[test]
    fn what_the_tiles_hold_is_read_from_them() {
        let g = graph("  p: { osm_select: { natural: peak } }\n", "");
        assert!(matches!(op(&g, "p"), Op::TileSelect(t) if t.items == ["mountain_peak:peak"]));
        assert!(g.osm_keys().is_empty(), "no Overpass");
        assert!(g.overpass_selections().is_empty());
        // Written back as it was written.
        assert_eq!(crate::grammar::op_to_json(op(&g, "p")), serde_json::json!({ "osm_select": { "natural": "peak" } }));
    }

    #[test]
    fn what_they_do_not_goes_to_overpass() {
        let g = graph("  t: { osm_select: { natural: tree } }\n", "");
        assert!(matches!(op(&g, "t"), Op::Select(_)));
        assert_eq!(g.osm_keys(), ["natural"]);
        assert_eq!(g.overpass_selections(), [("natural=tree".to_string(), "not in the vector tiles".to_string())]);
    }

    #[test]
    fn a_mixed_selection_is_split() {
        let g = graph("  m: { osm_select: { natural: [peak, tree] } }\n", "");
        let Op::TileSelect(t) = op(&g, "m") else { panic!("read from the tiles") };
        assert_eq!(t.items, ["mountain_peak:peak"]);
        assert_eq!(g.osm_keys(), ["natural"], "the trees from Overpass");
        assert_eq!(g.overpass_selections()[0].0, "natural=tree");
    }

    #[test]
    fn slow_overpass_asks_for_it() {
        let g = graph("  p: { osm_select: { natural: peak, slowOverpass: true } }\n", "");
        assert!(matches!(op(&g, "p"), Op::Select(s) if s.slow_overpass));
        assert_eq!(g.overpass_selections()[0].1, "slowOverpass asks for it");
        assert_eq!(
            crate::grammar::op_to_json(op(&g, "p")),
            serde_json::json!({ "osm_select": { "natural": "peak", "slowOverpass": true } })
        );
    }

    #[test]
    fn a_tag_read_later_that_the_tiles_carry_keeps_them() {
        let g = graph(
            "  p: { osm_select: { natural: peak } }\n  high: { tools_where: { of: $features.p, tags: { ele: { min: 300 } } } }\n  named: { tools_where: { of: $features.high, tags: { name: true, natural: peak } } }\n",
            "",
        );
        assert!(matches!(op(&g, "p"), Op::TileSelect(_)));
    }

    #[test]
    fn a_tag_read_later_that_the_tiles_lack_sends_it_back_to_overpass() {
        let g = graph(
            "  p: { osm_select: { natural: peak } }\n  high: { tools_where: { of: $features.p, tags: { ele: { min: 300 } } } }\n  big: { tools_where: { of: $features.high, tags: { prominence: { min: 100 } } } }\n",
            "",
        );
        assert!(matches!(op(&g, "p"), Op::Select(_)));
        assert_eq!(g.overpass_selections()[0].1, "the script reads prominence, which the tiles lack");
    }

    #[test]
    fn a_label_rule_counts_as_a_read() {
        let labels = |rule: &str| {
            graph(
                "  p: { osm_select: { natural: peak } }\n",
                &format!("$lines:\n  n: {{ tools_labels: {{ from: $features.p, rules: [{{ tags: {{ {rule}: true }}, size: 2mm }}] }} }}\n"),
            )
        };
        assert!(matches!(op(&labels("natural"), "p"), Op::TileSelect(_)));
        assert!(matches!(op(&labels("wikidata"), "p"), Op::Select(_)));
    }
}
