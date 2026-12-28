//! The rules between the rows: what is recommended, what counts as a change, what a pick sets.

use crate::pack::{Group, Mod, PRESETS, Pack, Rec, Setting, Topic};
use crate::picks::Picks;
use crate::val::Val;

/// A word as a number, the way the page's JavaScript read one: "" is 0, anything that is no number is NaN.
pub(crate) fn number(word: &str) -> f64 {
    let word = word.trim();
    if word.is_empty() {
        0.0
    } else {
        word.parse().unwrap_or(f64::NAN)
    }
}

/// A number with at most two decimals, a half rounded up, as the page wrote the field of view.
pub(crate) fn two_decimals(n: f64) -> String {
    // only a half that is exact in binary (2.125) can fall either way
    let text = if (n * 8.0).fract() == 0.0 && (n * 8.0).rem_euclid(2.0) == 1.0 {
        format!("{:.2}", n.signum() * (n.abs() * 100.0 + 0.5).floor() / 100.0)
    } else {
        format!("{n:.2}")
    };
    Val::Num(text.parse().unwrap_or(n)).to_string()
}

impl Pack {
    pub fn by(&self, id: &str) -> Option<&Setting> {
        self.settings.iter().rfind(|d| d.id == id)
    }

    pub fn by_mut(&mut self, id: &str) -> Option<&mut Setting> {
        self.settings.iter_mut().rfind(|d| d.id == id)
    }

    pub fn mod_named(&self, name: &str) -> Option<&Mod> {
        self.mods.iter().find(|m| m.name == name)
    }

    /// The row that stands for this mod, when it is a choice instead of a switch.
    pub fn as_choice(&self, name: &str) -> Option<&Setting> {
        self.settings
            .iter()
            .rfind(|d| !name.is_empty() && d.mod_name.as_deref() == Some(name))
    }

    /// What a first install starts with, on a PC where nothing could be read.
    pub fn empty(&self) -> Picks {
        self.empty_at(
            "1920×1080",
            &Val::text("keep"),
            &Val::text("1920"),
            &Val::text("1080"),
        )
    }

    /// The same for a game that runs at `now`, with this resolution picked.
    pub fn empty_at(&self, now: &str, res: &Val, cw: &Val, ch: &Val) -> Picks {
        let mut s = Picks {
            fresh: true,
            now: now.to_string(),
            ..Picks::default()
        };
        for d in &self.settings {
            if let Some(see) = &d.see {
                s.see.insert(see.clone(), d.start.to_string());
            } else if d.generic {
                if let Some(name) = d.mod_name.as_ref().filter(|_| !d.start.is("off")) {
                    s.options.insert(name.clone(), d.start.to_string());
                }
            } else {
                s.values.insert(d.id.clone(), d.start.clone());
            }
        }
        s.set("res", res.clone());
        s.set("cw", cw.clone());
        s.set("ch", ch.clone());
        let mut mods: Vec<(String, bool)> = self
            .mods
            .iter()
            .map(|m| (m.name.clone(), m.start && self.fits(&s, m)))
            .collect();
        for d in self.settings.iter().filter(|d| d.generic) {
            if let Some(name) = &d.mod_name {
                mods.push((name.clone(), !d.start.is("off")));
            }
        }
        s.mods = mods.into_iter().collect();
        s
    }

    /// Whether the picture the game will run at has one of the mod's shapes. 1360×1024 and 1776×1332 are not
    /// quite 4:3.
    pub fn fits(&self, s: &Picks, m: &Mod) -> bool {
        if m.at.is_empty() {
            return true;
        }
        let size = self.label(s, "res");
        let mut sides = size.split('×');
        let (w, h) = (
            sides.next().map_or(f64::NAN, number),
            sides.next().map_or(f64::NAN, number),
        );
        m.at.iter().any(|shape| {
            let mut parts = shape.split(':');
            let (a, b) = (
                parts.next().map_or(f64::NAN, number),
                parts.next().map_or(f64::NAN, number),
            );
            (w / h - a / b).abs() < 0.02
        })
    }

    /// Recommended on or off, None for neither.
    pub fn advice(&self, s: &Picks, m: &Mod) -> Option<bool> {
        if self.fits(s, m) { m.rec } else { None }
    }

    /// Whether the mod has a row: one for some shapes of the picture only at those, or while it is on.
    pub fn listed(&self, s: &Picks, m: &Mod) -> bool {
        m.at.is_empty() || s.has(&m.name) || self.fits(s, m)
    }

    /// The kinds of mod the Mods tab has. "Extras" only with something in it: an older pack has nothing for it.
    pub fn kinds(&self) -> impl Iterator<Item = Group> {
        let extras = self.has_extras();
        Group::ALL
            .into_iter()
            .filter(move |g| *g != Group::Extras || extras)
    }

    pub(crate) fn has_extras(&self) -> bool {
        let of_extras = |g: Option<Group>| g == Some(Group::Extras);
        self.mods
            .iter()
            .any(|m| m.tab == Topic::Mods && of_extras(Some(m.group)))
            || self
                .settings
                .iter()
                .any(|d| d.topic == Topic::Mods && of_extras(d.group))
    }

    /// A tab's name in the lists. "keys" only while the keybind stands there.
    pub fn title(&self, topic: Topic) -> &'static str {
        match topic {
            Topic::Sound if self.by("bind").is_none_or(|d| d.topic != Topic::Sound) => "Sound",
            _ => topic.title(),
        }
    }

    /// Before the first install a mod for some shapes goes with the resolution that is picked, until someone
    /// switches it by hand.
    pub fn follow(&self, s: &mut Picks) {
        if !s.fresh {
            return;
        }
        for m in &self.mods {
            if !m.at.is_empty() && !s.touched.get(&m.name).copied().unwrap_or(false) {
                let on = m.start && self.fits(s, m);
                s.mods.insert(m.name.clone(), on);
            }
        }
    }

    /// Whether `v` is what the row recommends. A row that recommends nothing is always good.
    pub fn good(d: &Setting, v: Option<&Val>) -> bool {
        match (&d.rec, v) {
            (Rec::None, _) => true,
            (_, None) => false,
            (Rec::Range(from, to), Some(v)) => v.num().is_some_and(|n| n >= *from && n <= *to),
            (Rec::Is(r), Some(v)) => r == v,
        }
    }

    /// "comp", "bal" or "qual" when all three of its rows stand as that preset sets them, else "mix".
    pub fn preset_of(&self, s: &Picks) -> &'static str {
        PRESETS
            .iter()
            .find(|(_, textures, filter, shader)| {
                s.get("textures") == Some(&Val::Num(*textures))
                    && s.is("filter", filter)
                    && s.is("shader", shader)
            })
            .map_or("mix", |p| p.0)
    }

    pub fn shown(&self, s: &Picks, id: &str) -> bool {
        match self.by(id).and_then(|d| d.only.as_ref()) {
            Some((row, word)) => s.is(row, word),
            None => true,
        }
    }

    pub fn usable(&self, s: &Picks, id: &str) -> bool {
        self.shown(s, id)
            && (self.by(id).is_none_or(|d| d.needs.as_deref() != Some("low")) || s.is("low", "on"))
    }

    /// Project Sol is picked, and the pack keeps snow under it.
    pub fn snow_stays(&self, s: &Picks) -> bool {
        self.sol_snow_stays && s.is("light", "sol")
    }

    /// What the row stands at. None where the setup says nothing.
    pub fn value(&self, s: &Picks, id: &str) -> Option<Val> {
        let d = self.by(id)?;
        if let Some(see) = &d.see {
            return Some(
                s.see
                    .get(see)
                    .filter(|v| !v.is_empty())
                    .map_or(d.start.clone(), |v| Val::text(v)),
            );
        }
        let name = d.mod_name.as_deref();
        if d.generic {
            let name = name.unwrap_or("");
            if !s.has(name) && d.opts.iter().any(|o| o.id.is("off")) {
                return Some(Val::text("off"));
            }
            return Some(
                s.options
                    .get(name)
                    .filter(|v| !v.is_empty())
                    .map_or(d.start.clone(), |v| Val::text(v)),
            );
        }
        if id == "preset" {
            return Some(Val::text(self.preset_of(s)));
        }
        // Project Sol's snow always lies on the ground, whatever was picked for the other lightings
        if id == "snow" && self.snow_stays(s) && s.is("snow", "off") {
            return Some(Val::text("ground"));
        }
        match name {
            None => s.get(id).cloned(),
            Some(name) if !s.has(name) => d.opts.first().map(|o| o.id.clone()),
            Some(_) if id == "thick" => Some(
                s.get(id)
                    .filter(|v| !v.is(""))
                    .cloned()
                    .unwrap_or_else(|| d.start.clone()),
            ),
            Some(_) => s.get(id).cloned(),
        }
    }

    /// Differs from what is recommended, in a row that counts right now.
    pub fn changed(&self, s: &Picks, id: &str) -> bool {
        self.usable(s, id)
            && self
                .by(id)
                .is_some_and(|d| !Pack::good(d, self.value(s, id).as_ref()))
    }

    /// The two map rows the pack puts in without marking them as recommended, each with its choice that leaves the
    /// mod out. Switching one off is still a change from the recommended setup. Project Sol in place of the Brighter
    /// lighting is not.
    fn switched_off(s: &Picks, d: &Setting) -> bool {
        d.rec == Rec::None
            && [("low", "off"), ("light", "game")]
                .iter()
                .any(|(id, off)| d.id == *id && s.is(id, off))
    }

    /// The changes a person made, in the order they matter, by row id. Textures, filtering and shader count as one
    /// when a preset covers them.
    pub fn changes(&self, s: &Picks) -> Vec<String> {
        let preset = self.preset_of(s);
        let mut out = Vec::new();
        for d in &self.settings {
            let counts = match d.id.as_str() {
                "textures" | "filter" | "shader" => preset == "mix" && self.changed(s, &d.id),
                "preset" => !["comp", "mix"].contains(&preset),
                _ => self.changed(s, &d.id) || Pack::switched_off(s, d),
            };
            if counts {
                out.push(d.id.clone());
            }
        }
        out
    }

    /// Switched off though recommended.
    pub fn off(&self, s: &Picks) -> Vec<&Mod> {
        let is = |m: &&Mod| {
            self.advice(s, m) == Some(true) && !s.has(&m.name) && self.as_choice(&m.name).is_none()
        };
        self.mods.iter().filter(is).collect()
    }

    /// A mod the pack marks neither way and leaves out of a first install. Its row says nothing about it, yet the
    /// recommended setup does not have it.
    fn optional(m: &Mod) -> bool {
        m.rec.is_none() && !m.start
    }

    /// Switched on though the recommended setup leaves it out.
    pub fn added(&self, s: &Picks) -> Vec<&Mod> {
        let is = |m: &&Mod| {
            (self.advice(s, m) == Some(false) || Pack::optional(m))
                && s.has(&m.name)
                && self.as_choice(&m.name).is_none()
        };
        self.mods.iter().filter(is).collect()
    }

    /// What the row stands at, in the words of its choice.
    pub fn label(&self, s: &Picks, id: &str) -> String {
        let Some(d) = self.by(id) else {
            return String::new();
        };
        if id == "fov" {
            return two_decimals(s.fov());
        }
        if id == "res" {
            return match s.word("res") {
                "keep" => s.now.clone(),
                "custom" => format!(
                    "{}×{}",
                    s.get("cw").map_or(String::new(), Val::to_string),
                    s.get("ch").map_or(String::new(), Val::to_string)
                ),
                size => size.replacen('x', "×", 1),
            };
        }
        let v = self.value(s, id);
        if id == "preset" && v.as_ref().is_some_and(|v| v.is("mix")) {
            return "Your own mix".to_string();
        }
        let Some(v) = v else {
            return "undefined".to_string();
        };
        if let Some((exact, n)) = self.own_at(s, id) {
            return exact.show(n);
        }
        d.opts
            .iter()
            .find(|o| o.id.same(&v))
            .map(|o| o.label.clone())
            .filter(|l| !l.is_empty())
            .unwrap_or(v.to_string())
    }

    /// What the row recommends, in the words of that choice: "Bilinear", "1.9 to 2.5".
    pub fn rec_label(&self, id: &str) -> String {
        match self.by(id).map(|d| (&d.rec, d)) {
            Some((Rec::Range(from, to), _)) => format!("{} to {}", Val::Num(*from), Val::Num(*to)),
            Some((Rec::Is(r), d)) => d
                .opts
                .iter()
                .find(|o| &o.id == r)
                .map_or(r.to_string(), |o| o.label.clone()),
            Some((Rec::None, d)) if ["low", "light"].contains(&id) => d
                .opts
                .iter()
                .find(|o| o.id == d.start)
                .map_or(d.start.to_string(), |o| o.label.clone()),
            _ => "undefined".to_string(),
        }
    }

    /// Sets a row to one of its choices.
    pub fn put(&self, s: &mut Picks, id: &str, v: Val) {
        let Some(d) = self.by(id) else { return };
        // a number of one's own is taken where the row's stretch has it
        let v = match &d.exact {
            Some(exact) if crate::exact::own_number(&v).is_some() => match exact.accept(&v) {
                Some(v) => v,
                None => return,
            },
            _ => v,
        };
        let name = d.mod_name.clone().unwrap_or_default();
        if let Some(see) = &d.see {
            s.see.insert(see.clone(), v.to_string());
        } else if d.generic {
            s.mods.insert(name.clone(), !v.is("off"));
            if !v.is("off") {
                s.options.insert(name, v.to_string());
            }
        } else if id == "preset" {
            if let Some((_, textures, filter, shader)) = PRESETS.iter().find(|p| v.is(p.0)) {
                s.set("textures", *textures);
                s.set("filter", *filter);
                s.set("shader", *shader);
            }
        } else if d.mod_name.is_some() {
            let on = d.opts.first().is_none_or(|o| o.id != v);
            s.mods.insert(name, on);
            if on {
                s.set(id, v);
            }
        } else {
            s.set(id, v);
        }
    }

    /// "Use everything recommended": every row and mod the pack recommends something for goes to that, and the optional
    /// mods go out.
    pub fn reset(&self, s: &mut Picks) {
        // the preset goes back with its three rows
        for d in self.settings.iter().filter(|d| d.id != "preset") {
            self.reset_row(s, d);
        }
        for m in &self.mods {
            if self.as_choice(&m.name).is_some() {
                continue;
            }
            if let Some(on) = self.advice(s, m).or(Pack::optional(m).then_some(false)) {
                s.mods.insert(m.name.clone(), on);
            }
        }
    }

    /// One row back to what is recommended, where it is not there.
    pub(crate) fn reset_row(&self, s: &mut Picks, d: &Setting) {
        if Pack::switched_off(s, d) {
            self.put(s, &d.id, d.start.clone());
            return;
        }
        if Pack::good(d, self.value(s, &d.id).as_ref()) {
            return;
        }
        let to = match &d.rec {
            Rec::Range(from, to) => Val::Num(to.min(from.max(d.start.num().unwrap_or(f64::NAN)))),
            Rec::Is(r) => r.clone(),
            Rec::None => return,
        };
        self.put(s, &d.id, to);
    }

    /// The field of view in degrees across. PROVISIONAL: 90° across at 4:3, widened by the game's r_aspectratio.
    pub fn degrees(v: f64) -> i64 {
        (2.0 * (v * 3.0 / 4.0).atan() * 180.0 / std::f64::consts::PI + 0.5).floor() as i64
    }

    /// What the settings give together, percent: the pack's own lines, the draw distance (two lines in the game),
    /// and every switch and choice with a figure. They multiply, as in the engine's gain.rs. `but`: rows to leave
    /// out. A number of one's own counts as the smaller of its two neighbours, which never promises too much.
    pub fn config_fps(&self, s: &Picks, but: &[&str]) -> f64 {
        let far = if s.is("farz", "6000") { self.far() } else { 1.0 };
        let own = (1.0 + self.estimate.base / 100.0) * far;
        let rows = self.settings.iter().filter(|d| !but.contains(&d.id.as_str()));
        100.0 * (rows.fold(own, |f, d| f * self.row_factor(s, d)) - 1.0)
    }

    /// What the two lines of the draw distance give, as a factor.
    fn far(&self) -> f64 {
        1.0 + (self.estimate.farz + self.estimate.ext) / 100.0
    }

    fn row_factor(&self, s: &Picks, d: &Setting) -> f64 {
        if self.own_at(s, &d.id).is_some() {
            let (low, high) = self.neighbours(s, d);
            let known = [low, high].into_iter().flatten();
            return known
                .map(|x| x.factor)
                .reduce(f64::min)
                .filter(|_| self.usable(s, &d.id))
                .unwrap_or(1.0);
        }
        1.0 + self.cost(s, d, self.value(s, &d.id)) / 100.0
    }

    /// The named choices on both sides of the number of one's own that the row stands at.
    pub(crate) fn neighbours(&self, s: &Picks, d: &Setting) -> (Option<Neighbour>, Option<Neighbour>) {
        let Some((exact, n)) = self.own_at(s, &d.id) else {
            return (None, None);
        };
        let of = |id: &str| {
            let v = Val::text(id);
            let far = d.id == "farz" && id == "6000";
            let figure = d.opts.iter().find(|o| o.id == v).and_then(|o| o.cost).is_some()
                || far && self.far() != 1.0
                || d.see.is_some() && id == "on" && d.cost != 0.0;
            let lines = if far { self.far() } else { 1.0 };
            Neighbour {
                id: id.to_string(),
                factor: lines * (1.0 + self.cost(s, d, Some(v)) / 100.0),
                figure,
            }
        };
        let (low, high) = exact.around(n);
        (low.map(of), high.map(of))
    }

    /// The figure of a row's choice `value`, percent. 0 without one.
    fn cost(&self, s: &Picks, d: &Setting, value: Option<Val>) -> f64 {
        if d.see.is_some() {
            // a row of more than two has a figure on each choice, a switch only the one for "on"
            let picked = value.as_ref().and_then(|v| d.opts.iter().find(|o| o.id.same(v)));
            if let Some(cost) = picked.and_then(|o| o.cost) {
                return cost;
            }
            let on = value.is_some_and(|v| v.is("on"));
            return if on { d.cost } else { 0.0 };
        }
        // there is no snow without the map it lies on
        let Some(value) = value.filter(|_| self.usable(s, &d.id)) else {
            return 0.0;
        };
        let picked = d.opts.iter().find(|o| o.id.to_string() == value.to_string());
        picked.and_then(|o| o.cost).unwrap_or(0.0)
    }
}

/// A named choice next to a number of one's own.
#[derive(Debug, Clone)]
pub(crate) struct Neighbour {
    pub id: String,
    /// What the row multiplies the FPS with when it stands on that choice.
    pub factor: f64,
    /// The pack gives a figure for it.
    pub figure: bool,
}
