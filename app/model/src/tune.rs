//! The drawer of a row with a proven stretch: what opens it, what its knob and box do, and what it shows. And the
//! choice of its own that a number of one's own has in the row.

use crate::exact::{Exact, own_number};
use crate::model::Model;
use crate::pack::{Pack, Rec, Setting};
use crate::rules::{number, two_decimals};
use crate::show::{FOV, said};
use crate::val::Val;
use crate::view::{Best, ChoiceView, Control, Hint, Marks, OptionView, RowKey, StopView, TuneView};
use dlpack_words::{t, tf};

/// The voices' row had these four values only, from a pack without the finer files: it then has no box.
const VOICES: usize = 4;
/// The plates of the voices and of the field of view, and the steps of the latter's track.
const VOICE_PLATES: [f64; 3] = [25.0, 50.0, 100.0];
const FOV_PLATES: [f64; 3] = [1.78, 2.4, 3.0];
const FOV_STEP: f64 = 0.01;
const FOV_PLACES: usize = 141;
/// How far along the track the numbers go when one more stop stands behind them.
const SPAN: f64 = 0.72;

/// A text as a typed number, with a comma for a point, as the field of view reads it. What is no number is NaN.
fn typed_number(text: &str) -> f64 {
    crate::act::leading_number(&text.replacen(',', ".", 1))
}

/// A text that is one number with marks between its thousands, such as "6 000". None for any other text.
fn thousands(text: &str) -> Option<f64> {
    const MARKS: [char; 6] = [' ', '\u{a0}', '\u{202f}', ',', '.', '\''];
    let digits = |group: &str| group.bytes().all(|b| b.is_ascii_digit());
    let mut groups = text.trim().split(MARKS);
    let first = groups
        .next()
        .filter(|g| (1..=3).contains(&g.len()) && digits(g))?;
    let rest: Vec<&str> = groups.collect();
    let grouped = !rest.is_empty() && rest.iter().all(|g| g.len() == 3 && digits(g));
    let number = format!("{first}{}", rest.concat());
    number.parse().ok().filter(|_| grouped)
}

/// The number a box with these limits takes of a text. None where it is outside them. A comma or a point is
/// read as a point first: "2,400" is 2.4 where that fits.
fn within(text: &str, (from, to): (f64, f64)) -> Option<f64> {
    let fits = |n: &f64| *n >= from && *n <= to;
    let read = Some(typed_number(text)).filter(fits);
    read.or_else(|| thousands(text).filter(fits))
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
        if id == "fov" {
            if place < FOV_PLACES {
                self.ui.refused = None;
                let v = FOV.0 + place as f64 * FOV_STEP;
                self.s.set("fov", number(&two_decimals(v)));
            }
            return;
        }
        let Some(d) = self.pack.by(id).filter(|_| self.pack.usable(&self.s, id)) else {
            return;
        };
        let pick = match &d.exact {
            Some(exact) => exact.pick(place),
            None => Model::voices(d).and(Model::steps(d).get(place).map(|x| x.1.clone())),
        };
        if let Some(v) = pick {
            self.ui.refused = None;
            self.pack.put(&mut self.s, id, v);
        }
    }

    /// A box is left: it takes the number, rounded to the nearest step. Outside the stretch it is refused; an
    /// emptied or untouched box just keeps its number.
    pub(crate) fn typed(&mut self, id: &str, text: &str) {
        if id == "fov" {
            self.fov_typed(text);
            return;
        }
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
        if let Some(exact) = &d.exact {
            if let Some(n) = within(text, (exact.from, exact.to)) {
                self.exact(id, exact.nearest(n));
            } else {
                self.ui.refused = Some(id.to_string());
            }
        } else if let Some(ends) = Model::voices(d) {
            if let Some(n) = within(text, ends) {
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
        let numbers = Model::steps(d);
        Some((numbers.first()?.0, numbers.last()?.0))
    }

    /// The numbers of a row of numbers with their choices, from the left.
    fn steps(d: &Setting) -> Vec<(f64, &Val)> {
        let mut steps: Vec<(f64, &Val)> = d.opts.iter().filter_map(|o| Some((o.id.num()?, &o.id))).collect();
        steps.sort_by(|a, b| a.0.total_cmp(&b.0));
        steps
    }

    pub(crate) fn fov_typed(&mut self, text: &str) {
        let typed = within(text, FOV);
        // an emptied box just gets its number back
        self.ui.refused = (typed.is_none() && !text.trim().is_empty()).then(|| "fov".to_string());
        if let Some(v) = typed {
            self.s.set("fov", number(&two_decimals(v)));
        }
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

    /// The sentence of a number of one's own: how far off the recommended one it is, or what the named choice it is
    /// like says.
    fn sentence(d: &Setting, exact: &Exact, n: f64) -> Option<String> {
        exact.sentence(n, &d.rec).or_else(|| {
            let like = exact.like(n, &d.rec)?;
            let tip = &d.opts.iter().find(|o| o.id.is(like))?.tip;
            (!tip.is_empty()).then(|| t(tip).to_string())
        })
    }

    /// The sentence of the number of one's own that a row stands at, "24 ms: More in reserve than Normal. ...".
    pub(crate) fn own_line(&self, d: &Setting) -> Option<String> {
        let (exact, n) = self.pack.own_at(&self.s, &d.id)?;
        if let Some(mark) = self.pack.mark(&self.s, &d.id) {
            return Some(crate::risk::foot(mark));
        }
        let sentence = Model::sentence(d, exact, n)?;
        Some(format!("{}: {sentence}", exact.show(n)))
    }

    /// What the foot says while a row's drawer is open: the value at the knob.
    pub(crate) fn at_knob(&self, d: &Setting) -> Option<String> {
        if self.ui.tuned.as_ref() != Some(&d.id) || d.exact.is_none() {
            return None;
        }
        self.own_line(d).or_else(|| {
            let v = self.pack.value(&self.s, &d.id)?;
            let o = d.opts.iter().find(|o| o.id.same(&v))?;
            (!o.tip.is_empty()).then(|| format!("{}: {}", said(&o.label), t(&o.tip)))
        })
    }

    /// The plates of an amount. The row never has more of them than at rest: a picked value without one there, a
    /// number of one's own or a choice that is only the slider's end, takes the place of a name. True when one has.
    pub(crate) fn own_options(
        &self,
        d: &Setting,
        v: &str,
        here: Option<&str>,
        options: &mut Vec<OptionView>,
    ) -> bool {
        let Some(exact) = &d.exact else { return false };
        // a choice that is only the slider's end stands in the row while it is picked, and only with the slider
        let end = |o: &OptionView| {
            self.pack.usable(&self.s, &d.id) && d.opts.iter().any(|x| x.end && x.id == o.value)
        };
        options.retain(|o| o.picked || !end(o));
        let of = |o: &OptionView| own_number(&o.value).or_else(|| exact.named(&o.value.to_string()));
        let last = |o: &OptionView| exact.last.as_deref().is_some_and(|l| o.value.is(l));
        if let Some(at) = options.iter().position(|o| o.picked && end(o)) {
            let picked = options.remove(at);
            let n = of(&picked).unwrap_or(f64::INFINITY);
            seat(options, picked, n, &of, &last);
            return true;
        }
        let Some(n) = own_number(&Val::text(v)).filter(|n| exact.place(*n).is_some()) else {
            return false;
        };
        let own = OptionView {
            value: Val::text(v),
            label: exact.show(n),
            note: None,
            gain: crate::show::gain(self.pack.own_gain(&self.s, d).as_deref(), None),
            picked: true,
            recommended: false,
            in_game: false,
            stock: false,
            described: if here == Some(v) {
                t("in your game now")
            } else {
                ""
            }
            .to_string(),
            hint: Hint {
                text: Model::sentence(d, exact, n).unwrap_or_default(),
                now: String::new(),
                may: vec![t(" In your game now.").to_string()],
            },
        };
        seat(options, own, n, &of, &last);
        true
    }

    /// The field of view: three plates and the drawer. Its picks are numbers of any kind, as they always were.
    pub(crate) fn fov_choices(&self, d: &Setting, here: Option<&str>) -> ChoiceView {
        let v = self.s.fov();
        let here = here.map(number).filter(|h| h.is_finite());
        let plain = |n: f64| Val::Num(number(&two_decimals(n))).to_string();
        let degrees = |n: f64| {
            tf!(
                "{fov} is about {degrees}° wide. {about}",
                fov = two_decimals(n),
                degrees = Pack::degrees(n),
                about = t(&d.about)
            )
        };
        let plate = |n: f64| {
            let value = Val::Num(n);
            let picked = n == v;
            let recommended = d.rec != Rec::None && Pack::good(d, Some(&value));
            let in_game = here == Some(n);
            let described: Vec<&str> = [(recommended, t("recommended")), (in_game, t("in your game now"))]
                .iter()
                .filter(|x| x.0)
                .map(|x| x.1)
                .collect();
            let now = match (recommended, in_game) {
                (true, _) => t(" Recommended."),
                (false, true) => t(" In your game now."),
                _ => "",
            };
            OptionView {
                value,
                label: plain(n),
                note: None,
                gain: None,
                picked,
                recommended,
                stock: false,
                in_game: in_game && !picked,
                described: described.join(", "),
                hint: Hint {
                    text: degrees(n),
                    now: now.to_string(),
                    may: vec![t(" In your game now.").to_string()],
                },
            }
        };
        let mut options: Vec<OptionView> = FOV_PLATES.iter().map(|&n| plate(n)).collect();
        if !FOV_PLATES.contains(&v) && v.is_finite() {
            let of = |o: &OptionView| o.value.num();
            seat(&mut options, plate(v), v, &of, &|_| false);
        }
        let place = |n: f64| (((n - FOV.0) / FOV_STEP).round().max(0.0) as usize).min(FOV_PLACES - 1);
        let share = |n: f64| place(n) as f64 / (FOV_PLACES - 1) as f64;
        let at = place(v);
        let stops = std::iter::once((FOV.0, false))
            .chain(FOV_PLATES.iter().map(|&n| (n, true)))
            .map(|(n, named)| StopView {
                place: place(n),
                share: share(n),
                label: plain(n),
                named,
                tick: true,
                on: place(n) == at,
            })
            .collect();
        let best = match d.rec {
            Rec::Range(from, to) => Some(Best {
                from: share(from),
                to: Some(share(to)),
                off: false,
            }),
            _ => None,
        };
        let recommended = match d.rec {
            Rec::None => String::new(),
            _ => tf!(
                ", recommended {label}",
                label = crate::show::rec_said(&self.pack, "fov")
            ),
        };
        let text = two_decimals(v);
        let tune = TuneView {
            open: self.ui.tuned.as_deref() == Some("fov"),
            places: FOV_PLACES,
            last: false,
            span: 1.0,
            at,
            stops,
            refused: (self.ui.refused.as_deref() == Some("fov")).then(|| crate::show::limits(FOV)),
            marks: Marks {
                best,
                ring: here.filter(|h| *h != v).map(share),
            },
            said: format!("{}, {text}{recommended}", t(&d.name)),
            text,
            value: Some(v),
            min: FOV.0,
            max: FOV.1,
            step: FOV_STEP,
            last_label: None,
            crowded: None,
        };
        ChoiceView {
            options,
            size: None,
            tune: Some(Box::new(tune)),
        }
    }

    /// The voices: three plates and the drawer. With the four values of older packs every value is a plate and
    /// there is no drawer. `options`: a plate for every value of the row.
    pub(crate) fn voice_choices(
        &self,
        d: &Setting,
        here: Option<&str>,
        mut options: Vec<OptionView>,
    ) -> ChoiceView {
        let steps = Model::steps(d);
        let now = self.s.get("voice").and_then(Val::num);
        let at = now.and_then(|v| steps.iter().position(|x| x.0 == v));
        let (Some((min, max)), Some(at)) = (Model::voices(d), at) else {
            return ChoiceView {
                options,
                size: None,
                tune: None,
            };
        };
        let rest = |o: &OptionView| o.value.num().is_some_and(|n| VOICE_PLATES.contains(&n));
        let picked = options
            .iter()
            .position(|o| o.picked && !rest(o))
            .map(|i| options.remove(i));
        options.retain(rest);
        if let Some(picked) = picked {
            let of = |o: &OptionView| o.value.num();
            seat(&mut options, picked, steps[at].0, &of, &|_| false);
        }
        let places = steps.len();
        let share = |place: usize| place as f64 / (places - 1) as f64;
        let shown = |place: usize| {
            let o = d.opts.iter().find(|o| o.id == *steps[place].1);
            o.map_or_else(String::new, |o| said(&o.label))
        };
        let place_of = |v: &str| steps.iter().position(|x| x.1.to_string() == v);
        let stops = (0..places)
            .filter(|&p| p == 0 || p == places - 1 || VOICE_PLATES.contains(&steps[p].0))
            .map(|p| StopView {
                place: p,
                share: share(p),
                label: shown(p),
                named: VOICE_PLATES.contains(&steps[p].0),
                tick: true,
                on: p == at,
            })
            .collect();
        let best = match &d.rec {
            Rec::Is(r) => place_of(&r.to_string()),
            _ => None,
        };
        let recommended = match d.rec {
            Rec::None => String::new(),
            _ => tf!(
                ", recommended {label}",
                label = said(&self.pack.rec_label("voice"))
            ),
        };
        let text = shown(at);
        let tune = TuneView {
            open: self.ui.tuned.as_deref() == Some("voice"),
            places,
            last: false,
            span: 1.0,
            at,
            stops,
            refused: (self.ui.refused.as_deref() == Some("voice"))
                .then(|| tf!("{from} to {to} only", from = Val::Num(min), to = Val::Num(max))),
            marks: Marks {
                best: best.map(|p| Best {
                    from: share(p),
                    to: None,
                    off: p == at,
                }),
                ring: here.and_then(place_of).filter(|p| *p != at).map(share),
            },
            said: format!("{}, {text}{recommended}", t(&d.name)),
            text,
            value: Some(steps[at].0),
            min,
            max,
            step: steps[1].0 - steps[0].0,
            last_label: None,
            crowded: None,
        };
        ChoiceView {
            options,
            size: None,
            tune: Some(Box::new(tune)),
        }
    }
}

/// Puts the picked plate where its number belongs, in the place of the nearest name that is neither recommended,
/// nor Deadlock's own, nor the last choice without a number. `of`: the number of a plate. The other plates then say
/// no figure.
fn seat(
    options: &mut Vec<OptionView>,
    picked: OptionView,
    n: f64,
    of: &dyn Fn(&OptionView) -> Option<f64>,
    last: &dyn Fn(&OptionView) -> bool,
) {
    // from behind the end, the nearest is the largest
    let off = |x: f64| if n.is_finite() { (x - n).abs() } else { -x };
    let out = options
        .iter()
        .enumerate()
        .filter(|(_, o)| !o.recommended && !o.stock && !last(o))
        .filter_map(|(i, o)| Some((i, off(of(o)?))))
        .min_by(|a, b| a.1.total_cmp(&b.1));
    if let Some((at, _)) = out {
        options.remove(at);
    }
    let larger = |o: &OptionView| of(o).is_some_and(|x| x > n) || last(o);
    let behind = || {
        let placed = |o: &OptionView| of(o).is_some() || last(o);
        options.iter().rposition(placed).map_or(0, |at| at + 1)
    };
    let at = options.iter().position(larger).unwrap_or_else(behind);
    options.insert(at, picked);
    options
        .iter_mut()
        .filter(|o| !o.picked)
        .for_each(|o| o.gain = None);
}
