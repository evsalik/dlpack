//! The drawer of a row with a proven stretch: what opens it, what its knob and box do, and what it shows. And the
//! choice of its own that a number of one's own has in the row.

use crate::exact::{Exact, own_number};
use crate::model::Model;
use crate::pack::{Rec, Setting};
use crate::show::said;
use crate::val::Val;
use crate::view::{Best, Control, EntryView, Hint, Marks, OptionView, RowKey, StopView, TuneView};
use dlpack_words::{t, tf};

/// The voices' row had these four values only, from a pack without the finer files: it then has no box.
const VOICES: usize = 4;
/// How far along the track the numbers go when one more stop stands behind them.
const SPAN: f64 = 0.72;

/// A text as a typed number, with a comma for a point, as the field of view reads it. What is no number is NaN.
fn typed_number(text: &str) -> f64 {
    crate::act::leading_number(&text.replacen(',', ".", 1))
}

impl Model {
    /// The picked choice was pressed: opens the row's drawer, or shuts it. Another one shuts at the same time.
    pub(crate) fn tune(&mut self, id: String) {
        if self.ui.tuned.as_ref() == Some(&id) {
            self.ui.tuned = None;
        } else if self.tunable(&id) {
            self.ui.tuned = Some(id);
        }
        self.ui.refused = None;
    }

    /// The row is on the screen, counts for something and its picked choice has a place on a stretch.
    fn tunable(&self, id: &str) -> bool {
        let key = RowKey::Setting(id.to_string());
        self.rows_panel().is_some_and(|p| {
            p.rows.iter().any(|r| {
                let drawer = matches!(&r.control, Control::Choice(c) if c.tune.is_some());
                r.key == key && r.shown && !r.waits && drawer
            })
        })
    }

    /// An open drawer shuts when its row is gone, no longer counts or stands on a choice without a place.
    pub(crate) fn tuned_after(&mut self) {
        if self.ui.tuned.as_ref().is_some_and(|id| !self.tunable(id)) {
            self.ui.tuned = None;
        }
    }

    /// The knob is put on a place: the named choice there, or the number.
    pub(crate) fn exact(&mut self, id: &str, place: usize) {
        let pick = self.pack.by(id).and_then(|d| d.exact.as_ref()?.pick(place));
        if let Some(v) = pick.filter(|_| self.pack.usable(&self.s, id)) {
            self.ui.refused = None;
            self.pack.put(&mut self.s, id, v);
        }
    }

    /// A box is left: it takes the number, rounded to the nearest step. Outside the stretch it is refused; an
    /// emptied or untouched box just keeps its number.
    pub(crate) fn typed(&mut self, id: &str, text: &str) {
        let Some(d) = self.pack.by(id).filter(|_| self.pack.usable(&self.s, id)) else {
            return;
        };
        let text = text.trim();
        let now = self.pack.value(&self.s, id);
        let shown = match &d.exact {
            Some(exact) => now.as_ref().map(|v| Model::box_text(exact, v)),
            None => Some(self.pack.label(&self.s, id)),
        };
        if text.is_empty() || shown.as_deref() == Some(text) {
            return;
        }
        let n = typed_number(text);
        if let Some(exact) = &d.exact {
            if n >= exact.from && n <= exact.to {
                self.exact(id, exact.nearest(n));
            } else {
                self.ui.refused = Some(id.to_string());
            }
        } else if let Some((min, max)) = Model::voices(d) {
            if n >= min && n <= max {
                let steps = d.opts.iter().filter_map(|o| Some((o.id.num()?, &o.id)));
                let nearest = steps.min_by(|a, b| (a.0 - n).abs().total_cmp(&(b.0 - n).abs()));
                if let Some(v) = nearest.map(|x| x.1.clone()) {
                    self.s.set(id, v);
                }
                self.ui.refused = None;
            } else {
                self.ui.refused = Some(id.to_string());
            }
        }
    }

    /// The ends of the voices' box. None for any other row, and for the voices without finer steps.
    fn voices(d: &Setting) -> Option<(f64, f64)> {
        if d.id != "voice" || d.opts.len() <= VOICES {
            return None;
        }
        let numbers = d.opts.iter().filter_map(|o| o.id.num());
        numbers.fold(None, |ends, n| {
            let (min, max) = ends.unwrap_or((n, n));
            Some((f64::min(min, n), f64::max(max, n)))
        })
    }

    pub(crate) fn entry(&self, d: &Setting) -> Option<EntryView> {
        let (min, max) = Model::voices(d)?;
        let refused = self.ui.refused.as_deref() == Some(d.id.as_str());
        Some(EntryView {
            refused: refused.then(|| tf!("{from} to {to} only", from = Val::Num(min), to = Val::Num(max))),
            min,
            max,
        })
    }

    fn box_text(exact: &Exact, v: &Val) -> String {
        let number = own_number(v).or_else(|| exact.named(&v.to_string()));
        number.map_or_else(|| t("Own").to_string(), |n| exact.show(n))
    }

    /// The drawer of a row that stands at `v`, with `here` in the game. None for a row without a stretch, and
    /// while what is picked has no place on it.
    pub(crate) fn tune_view(&self, d: &Setting, v: &str, here: Option<&str>) -> Option<TuneView> {
        let exact = d.exact.as_ref()?;
        if !self.pack.usable(&self.s, &d.id) {
            return None;
        }
        let picked = self.pack.value(&self.s, &d.id)?;
        let at = exact.at_place(&picked)?;
        let places = exact.places();
        let last = exact.last.as_deref();
        let mut view = TuneView {
            open: self.ui.tuned.as_ref() == Some(&d.id),
            places,
            last: last.is_some(),
            span: if last.is_some() { SPAN } else { 1.0 },
            at,
            stops: Vec::new(),
            text: Model::box_text(exact, &picked),
            refused: (self.ui.refused.as_deref() == Some(d.id.as_str())).then(|| {
                tf!(
                    "{from} to {to}{unit} only",
                    from = Val::Num(exact.from),
                    to = Val::Num(exact.to),
                    unit = exact.unit
                )
            }),
            marks: Marks::default(),
            said: String::new(),
            value: own_number(&picked).or_else(|| exact.named(v)),
            min: exact.from,
            max: exact.to,
            step: exact.step,
            last_label: None,
            crowded: None,
        };
        let label = |id: &str| {
            let option = d.opts.iter().find(|o| o.id.to_string() == id);
            option.map_or_else(|| id.to_string(), |o| said(&o.label))
        };
        let stop = |view: &TuneView, place: usize, label: String, named: bool| StopView {
            place,
            share: view.share_of(place),
            label,
            named,
            tick: place < places,
            on: place == at,
        };
        let mut stops = Vec::new();
        for (id, n) in &exact.at {
            let Some(place) = exact.place(*n) else { continue };
            // without a unit a name alone would hide its number: "Pack 1.6"
            let (name, number) = (label(id), exact.show(*n));
            let text = if exact.unit.is_empty() && name != number {
                format!("{name} {number}")
            } else {
                name
            };
            stops.push(stop(&view, place, text, true));
        }
        for end in [0, places - 1] {
            if stops.iter().all(|s| s.place != end) {
                stops.push(stop(&view, end, exact.show(exact.number(end)), false));
            }
        }
        if let Some(id) = last {
            view.last_label = Some(label(id));
            stops.push(stop(&view, places, label(id), true));
        }
        stops.sort_by_key(|s| s.place);
        view.stops = stops;

        // the marks stand only where the value has a place
        let place = |id: &str| exact.at_place(&Val::text(id));
        let best = match &d.rec {
            Rec::Is(r) => exact.at_place(r),
            _ => None,
        };
        view.marks = Marks {
            best: best.map(|p| Best {
                from: view.share_of(p),
                to: None,
                off: p == at,
            }),
            ring: here.filter(|h| *h != v).and_then(place).map(|p| view.share_of(p)),
        };
        let spoken = view.last_label.clone().filter(|_| at == places);
        let spoken = spoken.unwrap_or_else(|| view.text.clone());
        let recommended = match d.rec {
            Rec::None => String::new(),
            _ => tf!(", recommended {label}", label = said(&self.pack.rec_label(&d.id))),
        };
        view.said = format!("{}, {spoken}{recommended}", t(&d.name));
        Some(view)
    }

    /// The sentence of the number of one's own that a row stands at, "24 ms: More in reserve than Normal. ...".
    pub(crate) fn own_line(&self, d: &Setting) -> Option<String> {
        let (exact, n) = self.pack.own_at(&self.s, &d.id)?;
        let sentence = exact.sentence(n, &d.rec)?;
        Some(format!("{}: {sentence}", exact.show(n)))
    }

    /// Puts a choice of its own into the row for every number of one's own that is picked or in the game, in the
    /// order of the numbers, the last stop behind them. Only the picked choice then keeps its figure. True when
    /// there is such a number.
    pub(crate) fn own_options(
        &self,
        d: &Setting,
        v: &str,
        here: Option<&str>,
        options: &mut Vec<OptionView>,
    ) -> bool {
        let Some(exact) = &d.exact else { return false };
        let number = |x: &str| own_number(&Val::text(x)).filter(|n| exact.place(*n).is_some());
        let mut own: Vec<(f64, &str)> = [Some(v), here]
            .into_iter()
            .flatten()
            .filter_map(|x| Some((number(x)?, x)))
            .collect();
        own.sort_by(|a, b| a.0.total_cmp(&b.0));
        own.dedup_by(|a, b| a.1 == b.1);
        for &(n, value) in &own {
            let (picked, in_game) = (value == v, here == Some(value));
            let larger = |o: &OptionView| {
                let id = o.value.to_string();
                let other = own_number(&o.value).or_else(|| exact.named(&id));
                other.is_some_and(|x| x > n) || exact.last.as_ref() == Some(&id)
            };
            let behind = || {
                let placed = |o: &OptionView| exact.at_place(&o.value).is_some();
                options.iter().rposition(placed).map_or(0, |at| at + 1)
            };
            let at = options.iter().position(larger).unwrap_or_else(behind);
            let now = if in_game && !picked {
                t(" In your game now.")
            } else {
                ""
            };
            options.insert(
                at,
                OptionView {
                    value: Val::text(value),
                    label: exact.show(n),
                    note: None,
                    gain: picked.then(|| self.pack.own_gain(&self.s, d)).flatten(),
                    picked,
                    recommended: false,
                    in_game: in_game && !picked,
                    stock: false,
                    described: if in_game { t("in your game now") } else { "" }.to_string(),
                    hint: Hint {
                        text: exact.sentence(n, &d.rec).unwrap_or_default(),
                        now: now.to_string(),
                        may: vec![t(" In your game now.").to_string()],
                    },
                },
            );
        }
        if !own.is_empty() {
            options
                .iter_mut()
                .filter(|o| !o.picked)
                .for_each(|o| o.gain = None);
        }
        !own.is_empty()
    }
}
