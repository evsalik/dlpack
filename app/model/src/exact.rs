//! The manifest's `exact`: the rows with a proven stretch of numbers, on which a value of one's own can be picked.
//! Such a pick is the text "=7500" under the row's usual key; a value that is a named choice's is that choice.

use crate::pack::{Pack, Rec, Setting};
use crate::picks::Picks;
use crate::val::Val;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// As many places as two digits of a share code can name.
const PLACES: usize = 100;

/// The stretch of one row.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Exact {
    pub from: f64,
    pub to: f64,
    pub step: f64,
    /// Behind the number as it is shown (" ms"), "" for none.
    pub unit: String,
    /// The number each named choice stands for, by the choice's id, the smallest first.
    pub at: Vec<(String, f64)>,
    /// A choice with no number: one more stop at the right end.
    pub last: Option<String>,
    /// Measured values that have no name: the number as shown, and the percent against the recommended value.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub gains: Vec<(f64, f64)>,
    /// A share code counts the places from this number on, those below it behind the end.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code_from: Option<f64>,
    /// The sentence for a value below the recommended one, `{ms}` for the distance.
    pub less: Option<String>,
    /// The same above it.
    pub more: Option<String>,
}

/// The number of a pick of one's own, "=7500". None for anything else.
pub fn own_number(v: &Val) -> Option<f64> {
    let n: f64 = v.as_str()?.strip_prefix('=')?.parse().ok()?;
    n.is_finite().then_some(n)
}

fn whole(n: f64) -> bool {
    (n - n.round()).abs() < 1e-6
}

impl Exact {
    /// The places with a number. The place of `last` is this very count.
    pub fn places(&self) -> usize {
        ((self.to - self.from) / self.step).round() as usize + 1
    }

    /// The highest place there is.
    pub fn end(&self) -> usize {
        self.places() - usize::from(self.last.is_none())
    }

    /// The decimals a number of this stretch is written with.
    fn decimals(&self) -> usize {
        (0..4)
            .find(|&d| {
                let ten = 10f64.powi(d as i32);
                whole(self.from * ten) && whole(self.step * ten)
            })
            .unwrap_or(4)
    }

    /// The number at a place.
    pub fn number(&self, place: usize) -> f64 {
        let ten = 10f64.powi(self.decimals() as i32);
        ((self.from + place as f64 * self.step) * ten).round() / ten
    }

    /// The place of a number that is on a step of the stretch.
    pub fn place(&self, n: f64) -> Option<usize> {
        let k = (n - self.from) / self.step;
        (whole(k) && k.round() >= 0.0 && (k.round() as usize) < self.places()).then(|| k.round() as usize)
    }

    /// The place nearest to a number inside the stretch.
    pub fn nearest(&self, n: f64) -> usize {
        (((n - self.from) / self.step).round().max(0.0) as usize).min(self.places() - 1)
    }

    /// The number as it is shown, with the unit: always with the same decimals, "2.0".
    pub fn show(&self, n: f64) -> String {
        format!("{n:.*}{}", self.decimals(), self.unit)
    }

    /// The number a named choice stands for.
    pub fn named(&self, choice: &str) -> Option<f64> {
        self.at.iter().find(|(id, _)| id == choice).map(|x| x.1)
    }

    /// The pick for a place: the named choice where there is one, else "=n".
    pub fn pick(&self, place: usize) -> Option<Val> {
        if place >= self.places() {
            return self
                .last
                .as_deref()
                .filter(|_| place == self.places())
                .map(Val::text);
        }
        let n = self.number(place);
        let named = self.at.iter().find(|x| self.place(x.1) == Some(place));
        Some(named.map_or_else(|| Val::Text(format!("={}", Val::Num(n))), |(id, _)| Val::text(id)))
    }

    /// Where a pick stands on the track. None for one that has no place there ("Yours: 4500").
    pub fn at_place(&self, v: &Val) -> Option<usize> {
        if let Some(n) = own_number(v) {
            return self.place(n);
        }
        let id = v.to_string();
        if self.last.as_ref() == Some(&id) {
            return Some(self.places());
        }
        self.named(&id).and_then(|n| self.place(n))
    }

    /// A pick of one's own as this stretch takes it. None where `v` is none or the stretch does not have it.
    pub fn accept(&self, v: &Val) -> Option<Val> {
        own_number(v)
            .and_then(|n| self.place(n))
            .and_then(|p| self.pick(p))
    }

    /// The named choice closest to a number; of two as close the recommended one.
    pub fn closest(&self, n: f64, recommended: &Rec) -> Option<&str> {
        let tie = |id: &str| u8::from(!matches!(recommended, Rec::Is(r) if r.is(id)));
        let off = |x: &(String, f64)| ((x.1 - n).abs(), tie(&x.0));
        let closest = self.at.iter().min_by(|a, b| {
            let (a, b) = (off(a), off(b));
            a.0.total_cmp(&b.0).then(a.1.cmp(&b.1))
        });
        closest.map(|x| x.0.as_str())
    }

    /// The named choices on both sides of a number. `last` is above every number.
    pub fn around(&self, n: f64) -> (Option<&str>, Option<&str>) {
        let below = self.at.iter().rfind(|x| x.1 < n).map(|x| x.0.as_str());
        let above = self.at.iter().find(|x| x.1 > n).map(|x| x.0.as_str());
        (below, above.or(self.last.as_deref()))
    }

    /// The place a share code names for a place of the track.
    pub fn coded(&self, place: usize) -> usize {
        match self.code_from.and_then(|n| self.place(n)) {
            Some(first) if place < first => self.places() - 1 - place,
            Some(first) => place - first,
            None => place,
        }
    }

    /// The place of the track that a share code names.
    pub fn decoded(&self, code: usize) -> Option<usize> {
        let places = self.places();
        let first = self.code_from.and_then(|n| self.place(n)).unwrap_or(0);
        (code < places).then(|| match code < places - first {
            true => code + first,
            false => places - 1 - code,
        })
    }

    /// The named choice that says what a number on neither side of which the row has a sentence of its own is
    /// like: of the two around it the one further from the recommended value, if that one has a number.
    pub(crate) fn like(&self, n: f64, recommended: &Rec) -> Option<&str> {
        let Rec::Is(r) = recommended else { return None };
        let best = self.named(&r.to_string()).unwrap_or(f64::INFINITY);
        let (below, above) = self.around(n);
        let side = match n < best {
            true => below.or(above),
            false => above.or(below),
        };
        // what a choice without a number says ("Everything is drawn") is not so for any number
        side.filter(|id| self.last.as_deref() != Some(id))
    }

    /// The sentence that explains a number of one's own: how it differs from the recommended one.
    pub fn sentence(&self, n: f64, recommended: &Rec) -> Option<String> {
        let Rec::Is(r) = recommended else { return None };
        let best = self.named(&r.to_string())?;
        let text = if n < best { &self.less } else { &self.more };
        let ten = 10f64.powi(self.decimals() as i32);
        let off = ((n - best).abs() * ten).round() / ten;
        text.as_ref()
            .map(|t| dlpack_words::t(t).replace("{ms}", &Val::Num(off).to_string()))
    }

    /// One entry of the manifest for the row `d`. None where it is malformed or does not fit the row.
    fn read(x: &Value, d: &Setting) -> Option<Exact> {
        // only a row of words can hold "=n", and only a plain row of choices has a drawer
        let plain = !d.toggle && !d.generic && d.mod_name.is_none() && d.start.as_str().is_some();
        if !plain || ["res", "fov", "voice", "preset"].contains(&d.id.as_str()) {
            return None;
        }
        let number = |key| x.get(key).and_then(Value::as_f64).filter(|n| n.is_finite());
        let text = |key| x.get(key).and_then(Value::as_str).filter(|t| !t.is_empty());
        let choice = |id: &str| d.opts.iter().any(|o| o.id.to_string() == id);
        text("line")?;
        let (from, to, step) = (number("from")?, number("to")?, number("step")?);
        let steps = (to - from) / step;
        if from >= to || step <= 0.0 || !whole(steps) || steps.round() >= PLACES as f64 {
            return None;
        }
        let last = match x.get("last") {
            None | Some(Value::Null) => None,
            Some(v) => Some(v.as_str().filter(|id| choice(id))?.to_string()),
        };
        let mut exact = Exact {
            from,
            to,
            step,
            unit: text("unit").unwrap_or("").to_string(),
            at: Vec::new(),
            last,
            gains: Vec::new(),
            code_from: None,
            less: text("less").map(str::to_string),
            more: text("more").map(str::to_string),
        };
        for (id, n) in x.get("at")?.as_object()? {
            let n = n.as_f64()?;
            let place = exact.place(n)?;
            let taken = exact.at.iter().any(|x| exact.place(x.1) == Some(place));
            if !choice(id) || exact.last.as_ref() == Some(id) || taken {
                return None;
            }
            exact.at.push((id.clone(), n));
        }
        exact.at.sort_by(|a, b| a.1.total_cmp(&b.1));
        for (n, fps) in x.get("gains").and_then(Value::as_object).into_iter().flatten() {
            if let (Ok(n), Some(fps)) = (n.parse::<f64>(), fps.as_f64())
                && n >= exact.from
                && n <= exact.to
            {
                exact.gains.push((n, fps));
            }
        }
        exact.code_from = number("codeFrom").filter(|n| exact.place(*n).is_some());
        // what is recommended has to have its place
        let placed = match &d.rec {
            Rec::None => true,
            Rec::Is(r) => exact.at_place(r).is_some(),
            Rec::Range(..) => false,
        };
        (!exact.at.is_empty() && placed).then_some(exact)
    }
}

impl Pack {
    /// Puts the manifest's `exact` on its rows. An entry that is malformed or names no row counts for nothing.
    pub(crate) fn read_exact(&mut self, list: &Value) {
        for x in list.as_array().into_iter().flatten() {
            let Some(id) = x.get("id").and_then(Value::as_str) else {
                continue;
            };
            let named = |d: &Setting| d.id == id || d.see.as_deref() == Some(id);
            if let Some(at) = self.settings.iter().rposition(named) {
                self.settings[at].exact = Exact::read(x, &self.settings[at]);
            }
        }
    }

    /// The number of one's own that a row stands at, with the row's stretch.
    pub(crate) fn own_at<'a>(&'a self, s: &Picks, id: &str) -> Option<(&'a Exact, f64)> {
        let exact = self.by(id)?.exact.as_ref()?;
        let n = own_number(&self.value(s, id)?)?;
        exact.place(n).map(|_| (exact, n))
    }

    /// Picks that were held while the pack or the game changed. A number of one's own that no stretch takes any
    /// more gives way to what `game` has there (with such a pack "Yours: 7500"). And where `game` now has a
    /// number that a stretch takes, a held "as you have it" is that number.
    pub(crate) fn settle_own(&self, s: &mut Picks, game: Option<&Picks>) {
        for d in &self.settings {
            let held = |s: &Picks| match &d.see {
                Some(see) => s.see.get(see).map(|v| Val::text(v)),
                None => s.values.get(&d.id).cloned(),
            };
            let Some(v) = held(s) else { continue };
            let takes = |v: &Val| d.exact.as_ref().and_then(|e| e.accept(v));
            let there = game.and_then(held);
            let to = if own_number(&v).is_some() {
                takes(&v).or_else(|| {
                    let there = there.filter(|t| own_number(t).is_none() || takes(t).is_some());
                    there.or_else(|| Some(d.start.clone()))
                })
            } else if (v.is("keep") || v.is("yours")) && !d.opts.iter().any(|o| o.id == v) {
                there.and_then(|t| takes(&t))
            } else {
                None
            };
            let Some(to) = to.filter(|to| *to != v) else {
                continue;
            };
            match &d.see {
                Some(see) => {
                    s.see.insert(see.clone(), to.to_string());
                }
                None => s.set(&d.id, to),
            }
        }
    }
}
