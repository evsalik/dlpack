//! The manifest's `exact`: rows that can be set to a number on a proven stretch, beside their named choices. Such a
//! value is picked as "=7500", which keeps it apart from a choice called "6000".
use crate::ps::{CiMap, eq_ci, list, prop, str_of};
use serde_json::Value;

#[derive(Debug, Clone, PartialEq)]
pub struct Stretch {
    /// The line of gameinfo.gi that takes the number, or with `add` the named stop below it.
    pub line: String,
    pub from: f64,
    pub to: f64,
    pub step: f64,
    pub unit: String,
    /// The number each named choice stands for, the smallest first.
    pub at: Vec<(String, f64)>,
    /// A choice with no number, one stop past the others. "" without one.
    pub last: String,
    /// A second line and its base: it takes the base plus what the value is past the named stop.
    pub add: Option<(String, f64)>,
}

/// Numbers out of decimal steps are never quite themselves.
const NEAR: f64 = 1e-6;

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < NEAR
}

/// A number as it is written into the game: 7500, 2.4.
pub fn text(n: f64) -> String {
    format!("{}", (n * 1e6).round() / 1e6 + 0.0)
}

/// The manifest's entries, whatever their shape.
pub fn entries(manifest: &Value) -> Vec<&Value> {
    list(prop(manifest, "exact"))
}

/// The stretch of the row `id`. None where the pack names none, or one that makes no sense.
pub fn of(manifest: &Value, id: &str) -> Option<Stretch> {
    let entry = entries(manifest)
        .into_iter()
        .find(|e| eq_ci(&str_of(prop(e, "id")), id))?;
    Stretch::read(entry)
}

impl Stretch {
    fn read(entry: &Value) -> Option<Stretch> {
        let number = |v: &Value, key: &str| prop(v, key).and_then(Value::as_f64);
        let line = str_of(prop(entry, "line"));
        let (from, to, step) = (
            number(entry, "from")?,
            number(entry, "to")?,
            number(entry, "step")?,
        );
        if line.is_empty() || from >= to || step <= 0.0 {
            return None;
        }
        let mut at: Vec<(String, f64)> = prop(entry, "at")
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
            .filter_map(|(k, v)| Some((k.clone(), v.as_f64()?)))
            .collect();
        at.sort_by(|a, b| a.1.total_cmp(&b.1));
        let add = prop(entry, "add").and_then(|a| Some((str_of(prop(a, "line")), number(a, "base")?)));
        Some(Stretch {
            line,
            from,
            to,
            step,
            unit: str_of(prop(entry, "unit")),
            at,
            last: str_of(prop(entry, "last")),
            add: add.filter(|a| !a.0.is_empty()),
        })
    }

    /// Whether `n` is one of the places of the stretch.
    pub fn on_step(&self, n: f64) -> bool {
        let steps = ((n - self.from) / self.step).round();
        n >= self.from - NEAR && n <= self.to + NEAR && near(self.from + steps * self.step, n)
    }

    /// The number of a pick "=n" that is on the stretch.
    pub fn picked(&self, pick: &str) -> Option<f64> {
        let n: f64 = pick.strip_prefix('=')?.parse().ok()?;
        self.on_step(n).then_some(n)
    }

    /// The named choice that stands for `n`.
    pub fn named(&self, n: f64) -> Option<&str> {
        self.at.iter().find(|a| near(a.1, n)).map(|a| a.0.as_str())
    }

    /// The named stop at or below `n`, the first one where `n` is below them all.
    pub fn below(&self, n: f64) -> Option<(&str, f64)> {
        let stop = self.at.iter().rev().find(|a| a.1 <= n + NEAR);
        stop.or(self.at.first()).map(|a| (a.0.as_str(), a.1))
    }

    /// The named choice whose number is closest to `n`. A tie goes to `recommended`, else to the lower one.
    pub fn nearest(&self, n: f64, recommended: &str) -> Option<&str> {
        let far = |a: &(String, f64)| (a.1 - n).abs();
        let least = self.at.iter().map(far).min_by(f64::total_cmp)?;
        let mut tied = self.at.iter().filter(|a| near(far(a), least));
        let first = tied.next()?;
        let rec = std::iter::once(first)
            .chain(tied)
            .find(|a| eq_ci(&a.0, recommended));
        Some(&rec.unwrap_or(first).0)
    }

    /// The choices on both sides of `n`, for its figure. Past the largest number the other side is `last`.
    pub fn neighbours(&self, n: f64) -> Vec<&str> {
        let below = self.at.iter().rev().find(|a| a.1 <= n + NEAR);
        let above = self.at.iter().find(|a| a.1 >= n - NEAR);
        let above = above
            .map(|a| a.0.as_str())
            .or(Some(self.last.as_str()).filter(|l| !l.is_empty()));
        below.map(|a| a.0.as_str()).into_iter().chain(above).collect()
    }

    /// The number in the game, where the line that takes it says one. Not for a stretch with `add`.
    pub fn in_game(&self, lines: &CiMap<String>) -> Option<f64> {
        let n: f64 = lines.get(&self.line)?.trim().parse().ok()?;
        self.on_step(n).then_some(n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn small() -> Stretch {
        let manifest = json!({"exact": [{"id": "far", "line": "x", "from": 0.8, "to": 2.4, "step": 0.1,
            "at": {"max": 2.4, "pack": 0.8, "mid": 1.6}}]});
        of(&manifest, "far").unwrap()
    }

    #[test]
    fn places_and_stops() {
        let s = small();
        assert_eq!(s.picked("=1.3"), Some(1.3));
        for bad in ["1.3", "=1.35", "=0.7", "=2.5", "=nan", "=inf", "="] {
            assert_eq!(s.picked(bad), None, "{bad}");
        }
        assert_eq!(s.named(0.8 + 8.0 * 0.1), Some("mid"));
        assert_eq!(text(0.8 + 0.1 * 4.0), "1.2");
        assert_eq!(s.nearest(1.1, "pack"), Some("pack"));
        assert_eq!(s.nearest(1.2, "mid"), Some("mid"));
        assert_eq!(s.nearest(1.2, "max"), Some("pack"));
        assert_eq!(s.below(1.5), Some(("pack", 0.8)));
        assert_eq!(s.neighbours(2.0), ["mid", "max"]);
    }
}
