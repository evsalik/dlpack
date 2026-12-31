//! The manifest's `risky`: values that are highly not recommended. The window marks them with a warning word and asks
//! before one newly goes into the game.

use crate::exact::own_number;
use crate::model::Model;
use crate::pack::Pack;
use crate::picks::Picks;
use crate::val::Val;
use dlpack_words::{t, tf};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// One mark. Of `below`, `above` and `is` a pack gives one.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Default)]
#[serde(default)]
pub struct Risk {
    /// A row's id, or a mod's name.
    pub id: String,
    /// Numbers under this one are marked.
    pub below: Option<f64>,
    /// Numbers over this one.
    pub above: Option<f64>,
    /// These choices ("on", "off").
    pub is: Vec<String>,
    /// The warning word.
    pub word: String,
    /// What is seen in the game.
    pub tip: String,
}

/// The marks of a pack. One the window can't read is left out.
pub(crate) fn read(x: &Value) -> Vec<Risk> {
    let all = x.as_array().into_iter().flatten();
    all.filter_map(|r| Risk::deserialize(r).ok())
        .filter(|r| !r.id.is_empty() && !r.word.is_empty())
        .collect()
}

impl Pack {
    /// The number a value of a row stands for.
    fn number_of(&self, id: &str, v: &Val) -> Option<f64> {
        let exact = self.by(id)?.exact.as_ref()?;
        own_number(v).or_else(|| exact.named(&v.to_string()))
    }

    /// The mark on the value `v` of a row or mod. Of several that fit, the most drastic one.
    pub(crate) fn mark_of(&self, id: &str, v: &Val) -> Option<&Risk> {
        let see = self.by(id).and_then(|d| d.see.as_deref());
        let number = self.number_of(id, v);
        let fits = self
            .risky
            .iter()
            .filter(|r| r.id == id || see == Some(r.id.as_str()));
        let fits = fits.filter(|r| {
            number.is_some_and(|n| r.below.is_some_and(|x| n < x) || r.above.is_some_and(|x| n > x))
                || r.is.iter().any(|x| v.to_string() == *x)
        });
        // the lowest "below", the highest "above"; of choices the first
        let depth = |r: &Risk| r.below.map(|x| -x).or(r.above).unwrap_or(0.0);
        fits.reduce(|a, b| if depth(b) > depth(a) { b } else { a })
    }

    /// What `s` has in a row or for a mod. None for a row that is not usable.
    pub(crate) fn held_in(&self, s: &Picks, id: &str) -> Option<Val> {
        if self.by(id).is_some() {
            return self.value(s, id).filter(|_| self.usable(s, id));
        }
        self.mod_named(id)?;
        Some(Val::text(if s.has(id) { "on" } else { "off" }))
    }

    pub(crate) fn mark(&self, s: &Picks, id: &str) -> Option<&Risk> {
        self.mark_of(id, &self.held_in(s, id)?)
    }

    /// Whether someone who has `have` needs no question for `now`: it is the same, or `now` is a step from it back
    /// towards what is recommended.
    pub(crate) fn covers(&self, id: &str, have: &Val, now: &Val) -> bool {
        if have.same(now) {
            return true;
        }
        let Some(mark) = self.mark_of(id, now) else {
            return true;
        };
        let (Some(a), Some(b)) = (self.number_of(id, have), self.number_of(id, now)) else {
            return false;
        };
        mark.below.is_some() && a <= b || mark.above.is_some() && a >= b
    }
}

/// The foot line of a marked value, from the pack's own words.
pub(crate) fn foot(mark: &Risk) -> String {
    let mut tip = t(&mark.tip).chars();
    let tip = match tip.next() {
        Some(first) => first.to_lowercase().collect::<String>() + tip.as_str(),
        None => String::new(),
    };
    tf!(
        "{word}: {tip} Highly not recommended.",
        word = t(&mark.word),
        tip = tip
    )
}

impl Model {
    /// The warning word of what `s` has in a row or for a mod.
    pub(crate) fn warning(&self, s: &Picks, id: &str) -> Option<String> {
        self.pack.mark(s, id).map(|r| t(&r.word).to_string())
    }
}
