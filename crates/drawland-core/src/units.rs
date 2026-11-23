//! Lengths as the profile writes them (`"6in"`, `"0.5mm"`, `152.4`) and map
//! scales (`"1:10000"`, `"3m"`).
//!
//! A length is in the output's unit: a millimetre on paper, a pixel on a
//! bitmap screen, a character on a text one ([`crate::paint`]).

use serde::de::{self, Deserializer, Visitor};
use serde::{Deserialize, Serialize, Serializer};
use std::fmt;

/// A screen's unit written after a number: `"3px"` a bitmap's pixels,
/// `"1ch"` a text screen's characters (a cell's width; a row is `2ch`).
/// The number alone; which unit, `"px"` or `"ch"`.
pub fn screen_length(text: &str) -> Option<(f64, &'static str)> {
    let s = text.trim();
    let (number, unit) = if let Some(n) = s.strip_suffix("px") {
        (n, "px")
    } else if let Some(n) = s.strip_suffix("ch") {
        (n, "ch")
    } else {
        return None;
    };
    let n: f64 = number.trim_end().parse().ok()?;
    n.is_finite().then_some((n, unit))
}

/// A paper length's unit, when `text` is one (`"0.3mm"`, `"1in"`): written
/// on a screen, it is the wrong medium.
fn paper_unit(text: &str) -> Option<&'static str> {
    let s = text.trim();
    ["mm", "cm", "in"].into_iter().find(|u| s.strip_suffix(u).is_some_and(|n| n.trim_end().parse::<f64>().is_ok()))
}

/// The lengths written with a screen's unit in `value` (a look, a halo)
/// made numbers, every unit written (`px`, `ch`, or a paper unit) added to
/// `units`: whether they fit the screen is the graph's check.
pub fn screen_units(value: &mut serde_json::Value, units: &mut Vec<&'static str>) {
    match value {
        serde_json::Value::String(s) => {
            if let Some((n, unit)) = screen_length(s) {
                // A whole count stays whole: most screen lengths are.
                *value = if n.fract() == 0.0 && n.abs() < 1e15 { serde_json::json!(n as i64) } else { serde_json::json!(n) };
                units.push(unit);
            } else if let Some(unit) = paper_unit(s) {
                units.push(unit);
            }
        }
        serde_json::Value::Array(a) => a.iter_mut().for_each(|v| screen_units(v, units)),
        serde_json::Value::Object(m) => m.values_mut().for_each(|v| screen_units(v, units)),
        _ => {}
    }
    units.sort_unstable();
    units.dedup();
}

/// A length in millimetres. Deserializes from a bare number (mm) or a string
/// with an optional unit: `mm`, `cm`, `in`, `m`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Mm(pub f64);

pub fn parse_length_mm(text: &str) -> Result<f64, String> {
    let s = text.trim();
    let split = s
        .find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-' || c == '+' || c == 'e' || c == 'E'))
        .unwrap_or(s.len());
    let (number, unit) = s.split_at(split);
    let value: f64 = number
        .trim()
        .parse()
        .map_err(|_| format!("invalid length {text:?}"))?;
    let factor = match unit.trim().to_ascii_lowercase().as_str() {
        "" | "mm" | "millimeter" | "millimeters" | "millimetre" | "millimetres" => 1.0,
        "cm" => 10.0,
        "m" => 1000.0,
        "in" | "inch" | "inches" | "\"" => 25.4,
        "px" | "ch" => return Err(format!("{text:?} counts a screen's {}: this length is on paper, in mm (a screen is output({{ screen: … }}), painted with paint)", if unit.trim() == "px" { "pixels" } else { "characters" })),
        other => return Err(format!("unknown unit {other:?} in {text:?}")),
    };
    // Nanometre rounding so "6in" is exactly 152.4, not 152.39999999999998.
    Ok((value * factor * 1e6).round() / 1e6)
}

impl<'de> Deserialize<'de> for Mm {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl Visitor<'_> for V {
            type Value = Mm;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("a length: a number of mm or a string like \"0.5mm\" or \"6in\"")
            }
            fn visit_f64<E: de::Error>(self, v: f64) -> Result<Mm, E> {
                Ok(Mm(v))
            }
            fn visit_i64<E: de::Error>(self, v: i64) -> Result<Mm, E> {
                Ok(Mm(v as f64))
            }
            fn visit_u64<E: de::Error>(self, v: u64) -> Result<Mm, E> {
                Ok(Mm(v as f64))
            }
            fn visit_str<E: de::Error>(self, v: &str) -> Result<Mm, E> {
                parse_length_mm(v).map(Mm).map_err(E::custom)
            }
        }
        d.deserialize_any(V)
    }
}

impl Serialize for Mm {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_f64(self.0)
    }
}

/// A length across and one down, in mm: one length for both (`5mm`) or a
/// pair, across first (`[5mm, 3mm]`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct MmXY {
    pub x: f64,
    pub y: f64,
}

impl MmXY {
    pub fn is_zero(&self) -> bool {
        self.x == 0.0 && self.y == 0.0
    }
}

impl<'de> Deserialize<'de> for MmXY {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Form {
            One(Mm),
            Two([Mm; 2]),
        }
        Ok(match Form::deserialize(d).map_err(|_| de::Error::custom("a length, or two: [across, down]"))? {
            Form::One(Mm(v)) => MmXY { x: v, y: v },
            Form::Two([Mm(x), Mm(y)]) => MmXY { x, y },
        })
    }
}

impl Serialize for MmXY {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        if self.x == self.y {
            s.serialize_f64(self.x)
        } else {
            [self.x, self.y].serialize(s)
        }
    }
}

/// Map scale: the ground one unit of the output spans, in mm. On paper that
/// is the denominator (`"1:10000"` is `10000.0`: a millimetre spans ten
/// metres); on a screen it is written as a length (`"3m"`: a pixel, or a
/// character, spans three metres, `3000.0`). Either form reads the same way
/// on either output.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Scale(pub f64);

impl Default for Scale {
    fn default() -> Self {
        Scale(10000.0)
    }
}

impl Serialize for Scale {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&format!("1:{}", self.0))
    }
}

pub fn parse_scale(text: &str) -> Result<f64, String> {
    let s = text.trim();
    if !s.contains(':') && s.ends_with(|c: char| c.is_ascii_alphabetic()) {
        let ground = parse_length_mm(s).map_err(|_| format!("invalid scale {text:?} (use 1:10000, or the ground one unit spans: 3m)"))?;
        if ground <= 0.0 {
            return Err(format!("invalid scale {text:?}"));
        }
        return Ok(ground);
    }
    let denominator = s.split_once(':').map(|(_, d)| d).unwrap_or(s);
    let value: f64 = denominator
        .trim()
        .replace('_', "")
        .parse()
        .map_err(|_| format!("invalid scale {text:?} (use 1:10000)"))?;
    if value <= 0.0 {
        return Err(format!("invalid scale {text:?}"));
    }
    Ok(value)
}

impl<'de> Deserialize<'de> for Scale {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl Visitor<'_> for V {
            type Value = Scale;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("a scale like \"1:10000\", its denominator, or the ground a unit spans (\"3m\")")
            }
            fn visit_f64<E: de::Error>(self, v: f64) -> Result<Scale, E> {
                Ok(Scale(v))
            }
            fn visit_i64<E: de::Error>(self, v: i64) -> Result<Scale, E> {
                Ok(Scale(v as f64))
            }
            fn visit_u64<E: de::Error>(self, v: u64) -> Result<Scale, E> {
                Ok(Scale(v as f64))
            }
            fn visit_str<E: de::Error>(self, v: &str) -> Result<Scale, E> {
                parse_scale(v).map(Scale).map_err(E::custom)
            }
        }
        d.deserialize_any(V)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lengths() {
        assert_eq!(parse_length_mm("6in").unwrap(), 152.4);
        assert_eq!(parse_length_mm("4 in").unwrap(), 101.6);
        assert_eq!(parse_length_mm("0.75mm").unwrap(), 0.75);
        assert_eq!(parse_length_mm("152.4").unwrap(), 152.4);
        assert_eq!(parse_length_mm("3cm").unwrap(), 30.0);
        assert!(parse_length_mm("3furlongs").is_err());
    }

    #[test]
    fn one_length_or_two() {
        let one: MmXY = serde_saphyr::from_str("0.25in").unwrap();
        assert_eq!(one, MmXY { x: 6.35, y: 6.35 });
        let two: MmXY = serde_saphyr::from_str("[5mm, 3]").unwrap();
        assert_eq!(two, MmXY { x: 5.0, y: 3.0 });
        assert!(serde_saphyr::from_str::<MmXY>("[1, 2, 3]").is_err());
    }

    #[test]
    fn scales() {
        assert_eq!(parse_scale("1:10000").unwrap(), 10000.0);
        assert_eq!(parse_scale("25000").unwrap(), 25000.0);
        assert!(parse_scale("1:0").is_err());
        // The ground a unit spans: a pixel three metres wide.
        assert_eq!(parse_scale("3m").unwrap(), 3000.0);
        assert_eq!(parse_scale("50cm").unwrap(), 500.0);
        assert!(parse_scale("0m").is_err());
        assert!(parse_scale("3 parsecs").is_err());
    }
}
