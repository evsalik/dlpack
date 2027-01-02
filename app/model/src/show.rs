//! The view of a model: the tabs, the rows of the open tab with their marks, and the foot line. What the page did
//! in `PANELS`, `sync`, `explain`, `room` and `legend`.

use crate::flow::say::kinds;
use crate::model::Model;
use crate::pack::{Group, Mod, Opt, Pack, Rec, Setting, Topic};
use crate::picks::Picks;
use crate::rules::number;
use crate::setup::Skin;
use crate::val::Val;
use crate::view::{
    ChoiceView, Control, Foot, GraphicsPart, GroupTab, GroupsBar, Hint, LegendKey, LinkView, Mark, Note,
    NoteKind, OptionView, Panel, PartTab, PartsBar, RowKey, RowView, RowsPanel, SizeView, SwitchView,
    TabView, View, What,
};
use dlpack_words::{fill, t, tc, tf};

/// The rows of the part "Detail" of Graphics.
const DETAIL: [&str; 5] = ["textures", "filter", "shader", "cpu", "farz"];
const OLD: &str = "partly outdated";
/// What the foot says of a value that is Deadlock's own.
const STOCK: &str = "Deadlock's own value.";
const BEHIND: &str = "Deadlock has updated a few of these files since. It still works.";
const NEW: &str = " New in the pack.";
const LATE: &str = " Still downloading.";
/// A typed number outside these is not taken.
pub(crate) const FOV: (f64, f64) = (1.6, 3.0);
pub(crate) const SIZE: (f64, f64) = (480.0, 16384.0);

pub(crate) fn limits((from, to): (f64, f64)) -> String {
    tf!("{from} to {to} only", from = Val::Num(from), to = Val::Num(to))
}

/// A choice's label in the language that is set. [`Pack::label`] stays English: the program compares it.
pub(crate) fn said(label: &str) -> String {
    match label.strip_prefix("Yours: ") {
        Some(own) => tf!("Yours: {label}", label = own),
        None => t(label).to_string(),
    }
}

/// "On" and "Off" stand small inside a sentence.
fn low(word: &str) -> String {
    if word == "On" || word == "Off" {
        said(word).to_lowercase()
    } else {
        said(word)
    }
}

/// What the row recommends, as it stands in a sentence: "bilinear" keeps its capital, a range gets its words.
pub(crate) fn rec_said(p: &Pack, id: &str) -> String {
    match p.by(id).map(|d| &d.rec) {
        Some(Rec::Range(from, to)) => fill(
            tc("range", "{from} to {to}"),
            &[
                ("from", Val::Num(*from).to_string()),
                ("to", Val::Num(*to).to_string()),
            ],
        ),
        _ => low(&p.rec_label(id)),
    }
}

fn capital(text: &str) -> String {
    let mut letters = text.chars();
    match letters.next() {
        Some(first) => first.to_uppercase().chain(letters).collect(),
        None => String::new(),
    }
}

/// A figure in whole per cent; one that would then read as nothing keeps its decimal.
fn whole(fps: &str) -> String {
    let (about, figure) = fps.strip_prefix('~').map_or(("", fps), |f| ("~", f));
    let n = figure.strip_suffix('%').and_then(|n| n.parse::<f64>().ok());
    match n.map(crate::flow::say::js_round) {
        Some(n) if n != 0.0 => format!("{about}{}{n}%", if n > 0.0 { "+" } else { "" }),
        _ => fps.to_string(),
    }
}

/// The figure with a real minus sign and the language's comma, and whether it is an estimate.
fn figure(fps: &str) -> (bool, String) {
    let mut f = fps.replacen('-', "\u{2212}", 1);
    if dlpack_words::lang() == dlpack_words::Lang::Ru {
        f = f.replace('.', ",");
    }
    match f.strip_prefix('~') {
        Some(estimate) => (true, estimate.to_string()),
        None => (false, f),
    }
}

/// "+2% FPS", "about −1% FPS". `none`: what the row says when the figure was measured as nothing, only where one
/// expects FPS from it.
pub(crate) fn gain(fps: Option<&str>, none: Option<&str>) -> Option<String> {
    mod_gain(fps.map(whole).as_deref(), none)
}

/// The same of a mod: its figure as the pack has it.
fn mod_gain(fps: Option<&str>, none: Option<&str>) -> Option<String> {
    match fps {
        Some("0") => none.map(str::to_string),
        fps => fps.filter(|f| !f.is_empty()).map(|f| match figure(f) {
            (true, f) => tf!("about {fps} FPS", fps = f),
            (false, f) => format!("{f} FPS"),
        }),
    }
}

/// The figure as a plate that is not picked has it: "−4%".
fn short(fps: Option<&str>) -> Option<String> {
    fps.filter(|f| !f.is_empty() && *f != "0")
        .map(|f| match figure(&whole(f)) {
            (true, f) => tf!("about {fps}", fps = f),
            (false, f) => f,
        })
}

/// "4 lowest" is the choice "4" with the small word "lowest".
fn words(label: &str) -> (String, Option<String>) {
    for note in ["lowest", "highest"] {
        if let Some(name) = label.strip_suffix(note).and_then(|l| l.strip_suffix(' ')) {
            return (name.to_string(), Some(note.to_string()));
        }
    }
    (label.to_string(), None)
}

fn note(kind: NoteKind, text: impl Into<String>) -> Note {
    Note {
        kind,
        text: text.into(),
        hint: None,
    }
}

/// Pointing at the small words of a row that is partly outdated explains that, whichever word it is.
fn explained(mut notes: Vec<Note>) -> Vec<Note> {
    if notes.iter().any(|n| n.kind == NoteKind::Outdated) {
        notes
            .iter_mut()
            .for_each(|n| n.hint = Some(t(BEHIND).to_string()));
    }
    notes
}

/// Whether `v` is Deadlock's own value of the row.
fn is_stock(d: &Setting, v: &Val) -> bool {
    d.stock.as_ref().is_some_and(|s| s.same(v))
}

fn says_own(tip: &str) -> bool {
    let tip = tip.to_lowercase();
    tip.contains("game's own") || tip.contains("valve's own")
}

/// What the foot may say of one thing: the row's own line for the list of rooms, then its choices.
struct Told {
    group: Option<Group>,
    /// On Graphics: the part its row is in.
    part: Option<GraphicsPart>,
    hints: Vec<Hint>,
}

impl Model {
    /// The part of Graphics the row of this setting is in.
    pub(crate) fn part_of(&self, id: &str) -> GraphicsPart {
        if self.pack.by(id).is_some_and(Setting::hides) {
            GraphicsPart::More
        } else if DETAIL.contains(&id) || self.pack.by(id).is_some_and(|d| d.detail) {
            GraphicsPart::Detail
        } else {
            GraphicsPart::Main
        }
    }

    /// Something this player's pack did not have when it was last installed: its row says "New". `id` is a row's
    /// id or a mod's name.
    pub fn is_new(&self, id: &str) -> bool {
        let Some(was) = &self.was else { return false };
        match self.pack.by(id) {
            Some(d) if d.hides() => false,
            Some(Setting { see: Some(see), .. }) => !was.see.contains_key(see),
            None => !was.mods.contains_key(id),
            Some(d) => match d.mod_name.as_deref().filter(|name| !name.is_empty()) {
                Some(name) => !was.mods.contains_key(name),
                None => d.only.is_none() && id != "preset" && !was.knows(id),
            },
        }
    }

    /// The choice of a row that is in the game now, as text. None where nothing of it is in the game.
    pub fn in_game(&self, id: &str) -> Option<String> {
        let was = self.was.as_ref()?;
        if self.pack.by(id).is_none() || self.is_new(id) || !self.pack.usable(was, id) {
            return None;
        }
        Some(
            self.pack
                .value(was, id)
                .map_or("undefined".to_string(), |v| v.to_string()),
        )
    }

    /// What the player reads for the own mod the picks know as `key`.
    pub(crate) fn skin_shown<'a>(&'a self, key: &'a str) -> &'a str {
        let known = self.pack.skins.iter().find(|k| k.name == key);
        known.map_or(key, Skin::shown)
    }

    /// The names of these own mods as they are shown. Those of a setup without names are counted by kind.
    pub(crate) fn skin_names(&self, keys: &[&String]) -> Vec<String> {
        let titled = |key: &&String| {
            self.pack
                .skins
                .iter()
                .any(|k| &k.name == *key && !k.title.is_empty())
        };
        let (named, plain): (Vec<&String>, Vec<&String>) = keys.iter().copied().partition(titled);
        let mut out: Vec<String> = named.iter().map(|k| self.skin_shown(k).to_string()).collect();
        out.extend(kinds(&plain));
        out
    }

    /// The own mods that are switched off.
    pub fn skins_off(&self, s: &Picks) -> Vec<String> {
        let off: Vec<&String> = s
            .skins
            .iter()
            .filter(|(_, on)| !**on)
            .map(|(name, _)| name)
            .collect();
        self.skin_names(&off)
    }

    /// The own mods that are switched other than recommended: those off, counted like `skins_off`, and those on.
    pub fn skins_changed(&self, s: &Picks) -> (Vec<String>, Vec<String>) {
        let (mut off, mut on) = (Vec::new(), Vec::new());
        for (name, &kept) in &s.skins {
            let recommended = self.pack.skins.iter().find(|k| &k.name == name);
            if recommended.is_none_or(|k| k.recommended) != kept {
                if kept { &mut on } else { &mut off }.push(name);
            }
        }
        (self.skin_names(&off), self.skin_names(&on))
    }

    /// What differs from the recommended setup on a tab, a line each: "Lighting: Game default", "HUD++ off".
    pub fn mine(&self, topic: Topic) -> Vec<String> {
        let (p, s) = (&self.pack, &self.s);
        let mut out = Vec::new();
        for id in p.changes(s) {
            if let Some(d) = p.by(&id).filter(|d| d.topic == topic) {
                out.push(format!("{}: {}", t(&d.name), said(&p.label(s, &id))));
            }
        }
        out.extend(
            p.off(s)
                .into_iter()
                .filter(|m| m.tab == topic)
                .map(|m| tf!("{name} off", name = t(&m.name))),
        );
        out.extend(
            p.added(s)
                .into_iter()
                .filter(|m| m.tab == topic)
                .map(|m| tf!("{name} on", name = t(&m.name))),
        );
        if topic == Topic::Yours {
            let (off, on) = self.skins_changed(s);
            out.extend(off.into_iter().map(|k| tf!("{name} off", name = k)));
            out.extend(on.into_iter().map(|k| tf!("{name} on", name = k)));
        }
        out
    }

    /// Every change from the recommended setup, tab by tab.
    pub fn all_mine(&self) -> Vec<String> {
        Topic::ALL.into_iter().flat_map(|t| self.mine(t)).collect()
    }

    /// The new things on a tab (or in one kind of mod) that have not been on the screen yet, by name.
    pub fn news(&self, topic: Topic, group: Option<Group>) -> Vec<String> {
        let p = &self.pack;
        let rows = p
            .settings
            .iter()
            .filter(|d| d.topic == topic && (group.is_none() || d.group == group) && self.is_new(&d.id))
            .map(|d| d.name.clone());
        let mods = p
            .mods
            .iter()
            .filter(|m| {
                m.tab == topic
                    && group.is_none_or(|g| m.group == g)
                    && p.as_choice(&m.name).is_none()
                    && p.listed(&self.s, m)
                    && self.is_new(&m.name)
            })
            .map(|m| m.name.clone());
        rows.chain(mods)
            .filter(|name| !self.ui.met.contains(name))
            .collect()
    }

    /// A mod that is still being downloaded: the first start says so, or the engine did with `Action::Pending`.
    fn awaited(&self, name: &str) -> bool {
        self.coming(name) || self.ui.pending.iter().any(|p| p == name)
    }

    /// The mod behind a row: its own, or the one of the three rows that are no mod's choice.
    fn row_mod(&self, d: &Setting) -> String {
        match d.mod_name.as_deref().filter(|name| !name.is_empty()) {
            Some(name) => name.to_string(),
            None => self.pack.row_mod.get(&d.id).cloned().unwrap_or_default(),
        }
    }

    /// The one line on what a row's mod does.
    fn tell_of(&self, d: &Setting) -> String {
        let tip = d
            .mod_name
            .as_deref()
            .and_then(|name| self.pack.mod_named(name))
            .map(|m| m.tip.as_str());
        tip.filter(|t| !t.is_empty()).unwrap_or(&d.about).to_string()
    }

    /// What the foot says of a row. `switch`: the row's switch is pointed at, which never names the
    /// recommendation (its note does).
    fn row_hint(&self, d: &Setting, switch: bool, in_group: bool) -> Hint {
        let (p, s) = (&self.pack, &self.s);
        if d.hides() {
            let told = |o: &Opt| format!(" {}: {}", said(&o.label), t(&o.tip));
            let v = p.value(s, &d.id);
            let now = d
                .opts
                .iter()
                .find(|o| v.as_ref().is_some_and(|v| o.id.same(v)))
                .map(told)
                .or_else(|| self.own_line(d).map(|line| format!(" {line}")));
            let now = match p.mark(s, &d.id) {
                Some(mark) => Some(format!(" {}", crate::risk::foot(mark))),
                None => now,
            };
            return Hint {
                text: t(&d.about).to_string(),
                now: now.unwrap_or_default(),
                may: d.opts.iter().map(told).collect(),
            };
        }
        let best = match d.rec {
            Rec::None => String::new(),
            _ => match p.rec_label(&d.id).as_str() {
                "On" => t(" Recommended on.").to_string(),
                "Off" => t(" Recommended off.").to_string(),
                _ => tf!(" Recommended {label}.", label = rec_said(p, &d.id)),
            },
        };
        let told_above = self.ui.telling && in_group;
        let text = if d.id == "fov" {
            tf!(
                "{fov} is about {degrees}° wide. {about}",
                fov = p.label(s, "fov"),
                degrees = Pack::degrees(s.fov()),
                about = t(&d.about)
            )
        } else if d.id == "snow" && p.snow_stays(s) && p.usable(s, &d.id) {
            t("With Project Sol the snow stays on the ground.").to_string()
        } else if let Some(more) = d.more.as_ref().filter(|m| !m.is_empty()) {
            t(more).to_string()
        } else if d.explained || (told_above && self.tell_of(d) == d.about) {
            String::new()
        } else {
            t(&d.about).to_string()
        };
        let marked = p.mark(s, &d.id).map(crate::risk::foot);
        let text = self.at_knob(d).or(marked).unwrap_or(text);
        let needs = d.needs.as_deref().filter(|_| !p.usable(s, &d.id));
        let now = if let Some(needs) = needs {
            tf!(
                " It is part of {name}, which is off.",
                name = p.by(needs).map_or("", |n| t(&n.name))
            )
        } else if self.awaited(&self.row_mod(d)) {
            t(LATE).to_string()
        } else if self.is_new(&d.id) {
            t(NEW).to_string()
        } else if p.changed(s, &d.id) && !switch {
            best.clone()
        } else {
            String::new()
        };
        Hint {
            text,
            now,
            may: vec![best],
        }
    }

    /// The largest screen, as "2560×1440", where a picture of this size fits none of them. None where one can
    /// show it, and while the screens are not known.
    fn too_large(&self, width: f64, height: f64) -> Option<String> {
        let screens = &self.ui.screens;
        let shows = |&(w, h): &(u32, u32)| f64::from(w) >= width && f64::from(h) >= height;
        if screens.iter().any(shows) {
            return None;
        }
        let points = |&&(w, h): &&(u32, u32)| u64::from(w) * u64::from(h);
        let (width, height) = screens.iter().max_by_key(points)?;
        Some(format!("{width}×{height}"))
    }

    /// What stands beside the boxes of a custom size that no screen can show. Not beside a refusal.
    fn larger(&self) -> Option<String> {
        if self.ui.refused.as_deref() == Some("res") || !self.s.is("res", "custom") {
            return None;
        }
        let side = |key| {
            let n = number(&self.s.get(key).map_or(String::new(), Val::to_string));
            (SIZE.0..=SIZE.1).contains(&n).then_some(n)
        };
        let screen = self.too_large(side("cw")?, side("ch")?)?;
        Some(tf!("Larger than your screen, {size}", size = screen))
    }

    /// The foot's line on keeping the size the game has now.
    fn keep_hint(&self) -> String {
        let text = match self.s.hz {
            0 => t("As you play now.").to_string(),
            hz => tf!("As you play now, at {hz} Hz.", hz = hz),
        };
        let now = self.s.now.split_once('×');
        let screen = now.and_then(|(w, h)| self.too_large(w.parse().ok()?, h.parse().ok()?));
        match screen {
            Some(screen) => format!(
                "{text} {}",
                tf!("Larger than your screen, {size}.", size = screen)
            ),
            None => text,
        }
    }

    fn option_hint(&self, d: &Setting, o: &Opt, recommended: bool, here: Option<&str>) -> Hint {
        let keep = d.id == "res" && o.id.is("keep");
        let text = if keep {
            self.keep_hint()
        } else if d.hides() {
            capital(t(&o.tip))
        } else {
            t(&o.tip).to_string()
        };
        let text = self.pack.mark_of(&d.id, &o.id).map_or(text, crate::risk::foot);
        // a tip that says it itself is not said twice
        let own = if is_stock(d, &o.id) && !says_own(&o.tip) {
            format!(" {}", t(STOCK))
        } else {
            String::new()
        };
        let now = if recommended {
            t(" Recommended.")
        } else if !keep && here == Some(o.id.to_string().as_str()) {
            t(" In your game now.")
        } else {
            ""
        };
        let may = if recommended {
            Vec::new()
        } else {
            vec![format!("{own}{}", t(" In your game now."))]
        };
        Hint {
            text,
            now: format!("{own}{now}"),
            may,
        }
    }

    /// What always stands under an explained row. A row only the pack knows says what is picked, too.
    fn explains(&self, d: &Setting, value: Option<&Val>) -> String {
        let picked = d.see.as_ref().and_then(|_| {
            let o = d.opts.iter().find(|o| value.is_some_and(|v| o.id.same(v)))?;
            // a value of the player's own is in its label already
            let name = if o.id.is("yours") {
                String::new()
            } else {
                format!("{}: ", said(&o.label))
            };
            Some(format!("\n{name}{}", t(&o.tip)))
        });
        let own = || self.own_line(d).map(|line| format!("\n{line}"));
        t(&d.about).to_string() + &picked.or_else(own).unwrap_or_default()
    }

    fn options(&self, d: &Setting, v: &str, here: Option<&str>) -> Vec<OptionView> {
        let s = &self.s;
        let is_now = |size: &str| d.id == "res" && size.replacen('x', "×", 1) == s.now;
        d.opts
            .iter()
            // no size twice
            .filter(|o| !is_now(&o.id.to_string()))
            // Project Sol is never offered without snow on the ground
            .filter(|o| !(d.id == "snow" && self.pack.snow_stays(s) && o.id.is("off")))
            .map(|o| {
                let value = o.id.to_string();
                let recommended = d.rec != Rec::None && Pack::good(d, Some(&o.id));
                let (label, small) = words(&o.label);
                // the size the game runs at has no choice of its own: "keep yours" stands for it
                let keep = d.id == "res" && o.id.is("keep");
                let stands_for = |x: &str| x == value || keep && is_now(x);
                let picked = stands_for(v);
                let in_game = here.is_some_and(stands_for);
                let stock = is_stock(d, &o.id);
                let described: Vec<&str> = [
                    (recommended, t("recommended")),
                    (in_game, t("in your game now")),
                    (stock, t("Deadlock's own value")),
                ]
                .iter()
                .filter(|x| x.0)
                .map(|x| x.1)
                .collect();
                OptionView {
                    value: o.id.clone(),
                    label: if d.id == "res" && o.id.is("keep") {
                        s.now.clone()
                    } else {
                        said(&label)
                    },
                    note: small.map(|word| t(&word).to_string()),
                    gain: match picked {
                        true => gain(o.fps.as_deref(), None),
                        false => short(o.fps.as_deref()),
                    },
                    picked,
                    recommended,
                    stock,
                    in_game: in_game && !picked,
                    described: described.join(", "),
                    hint: self.option_hint(d, o, recommended, here),
                }
            })
            .collect()
    }

    /// A row of [`Setting`] as it stands in its tab. `kind`: how the page drew it there.
    fn setting_row(&self, d: &Setting, kind: Kind, told: &mut Vec<Told>) -> RowView {
        let (p, s, ui) = (&self.pack, &self.s, &self.ui);
        let id = d.id.as_str();
        let group = d.group.filter(|_| d.topic == Topic::Mods);
        let shown = if d.topic == Topic::Mods {
            group.is_none_or(|g| g == ui.group)
        } else {
            p.shown(s, id) && (d.topic != Topic::Graphics || self.part_of(id) == ui.part)
        };
        let can = p.usable(s, id);
        let value = p.value(s, id);
        let v = value.as_ref().map_or("undefined".to_string(), Val::to_string);
        let here = self.in_game(id);
        let here = here.as_deref();
        let switch = kind == Kind::Switch;

        let mut notes = Vec::new();
        if self.is_new(id) {
            notes.push(note(NoteKind::New, t("New")));
        }
        if !can && let Some(needs) = d.needs.as_deref().and_then(|n| p.by(n)) {
            // some names are said shorter here: beside a row's own name there is not much room
            let name = tc("needs", &needs.name);
            notes.push(note(NoteKind::Needs, tf!("needs {name}", name = name)));
        }
        if switch {
            if p.changed(s, id) {
                let best = match p.rec_label(id).as_str() {
                    "On" => t("recommended on").to_string(),
                    "Off" => t("recommended off").to_string(),
                    _ => tf!("recommended {label}", label = rec_said(p, id)),
                };
                notes.push(note(NoteKind::Recommended, best));
            } else if d.old && v == "on" {
                notes.push(note(NoteKind::Outdated, t(OLD)));
            }
        }

        // a row of choices marks the choice itself, a switch or a slider has only its row to say it on
        if kind == Kind::Switch && value.as_ref().is_some_and(|v| is_stock(d, v)) {
            notes.push(Note {
                hint: Some(t(STOCK).to_string()),
                ..note(NoteKind::Stock, t("stock"))
            });
        }
        let what = match kind {
            Kind::Choice if d.explained => Some(What {
                text: self.explains(d, value.as_ref()),
                always: true,
            }),
            // under its name like every mod's, when its row stands among them
            Kind::Choice | Kind::Switch if d.topic == Topic::Mods && !d.explained => Some(What {
                text: t(&self.tell_of(d)).to_string(),
                always: false,
            })
            .filter(|w| !w.text.is_empty()),
            Kind::Choice if d.explained => Some(What {
                text: self.explains(d, value.as_ref()),
                always: true,
            }),
            _ => None,
        };

        let control = match kind {
            Kind::Switch => Control::Switch(SwitchView {
                on: v == "on",
                gain: gain(d.fps.as_deref(), (!d.hides()).then_some(t("no FPS gain"))),
            }),
            Kind::Choice => Control::Choice(ChoiceView {
                options: self.options(d, &v, here),
                size: None,
                tune: self.tune_view(d, &v, here).map(Box::new),
            }),
            Kind::Size => Control::Choice(ChoiceView {
                options: self.options(d, &v, here),
                tune: None,
                size: Some(SizeView {
                    shown: s.is("res", "custom"),
                    width: s.get("cw").map_or(String::new(), Val::to_string),
                    height: s.get("ch").map_or(String::new(), Val::to_string),
                    refused: (ui.refused.as_deref() == Some("res")).then(|| limits(SIZE)),
                    larger: self.larger(),
                }),
            }),
            Kind::Fov => Control::Choice(self.fov_choices(d, here)),
            Kind::Slider => Control::Choice(self.voice_choices(d, here, self.options(d, &v, here))),
        };

        let mut control = control;
        if let Control::Choice(c) = &mut control {
            let own = self.own_options(d, &v, here, &mut c.options);
            if let Some(tune) = c.tune.as_mut().filter(|_| own) {
                let hint = self.row_hint(d, switch, group.is_some());
                tune.crowded = c.options.iter().find(|o| o.picked).and_then(|o| {
                    let text = format!("{} {}.", hint.text, o.gain.as_ref()?);
                    Some(Hint {
                        text: text.trim_start().to_string(),
                        ..hint
                    })
                });
            }
        }

        // the foot's room is measured with the row itself pointed at, never its switch
        let mut hints = vec![self.row_hint(d, false, group.is_some())];
        if let Control::Choice(c) = &control {
            hints.extend(c.options.iter().map(|o| o.hint.clone()));
        }
        told.push(Told {
            group,
            part: (d.topic == Topic::Graphics).then(|| self.part_of(id)),
            hints,
        });

        RowView {
            key: RowKey::Setting(d.id.clone()),
            shown,
            group,
            half: switch && group == Some(Group::Fix),
            waits: shown && !can,
            coming: self.awaited(&self.row_mod(d)),
            name: t(&d.name).to_string(),
            notes: explained(notes),
            what,
            control,
            hint: self.row_hint(d, switch, group.is_some()),
            eye: self.eye(&RowKey::Setting(d.id.clone())),
            sides: self.sides(&RowKey::Setting(d.id.clone())),
            places: self.places(&RowKey::Setting(d.id.clone())),
            rename: None,
            lit: false,
        }
    }

    /// A mod that is a switch, on the tab `topic`.
    fn mod_row(&self, m: &Mod, topic: Topic, told: &mut Vec<Told>) -> RowView {
        let (s, ui) = (&self.s, &self.ui);
        let listed = topic == Topic::Mods;
        let on = s.has(&m.name);
        let best = self.pack.advice(s, m);
        let mut notes = Vec::new();
        if self.is_new(&m.name) {
            notes.push(note(NoteKind::New, t("New")));
        }
        match (on, best) {
            (true, Some(false)) => notes.push(note(NoteKind::Recommended, t("recommended off"))),
            (true, _) if m.old => notes.push(note(NoteKind::Outdated, t(OLD))),
            (false, Some(true)) => notes.push(note(NoteKind::Recommended, t("recommended on"))),
            _ => {}
        }
        let coming = self.awaited(&m.name);
        let text = match (m.about.is_empty(), ui.telling && listed) {
            (false, _) => t(&m.about).to_string(),
            (true, true) => String::new(),
            (true, false) => t(&m.tip).to_string(),
        };
        let now = if coming {
            LATE
        } else if self.is_new(&m.name) {
            NEW
        } else {
            ""
        };
        let hint = Hint {
            text,
            now: t(now).to_string(),
            may: Vec::new(),
        };
        let group = listed.then_some(m.group);
        told.push(Told {
            group,
            part: (topic == Topic::Graphics).then_some(GraphicsPart::Main),
            hints: vec![hint.clone()],
        });
        RowView {
            key: RowKey::Mod(m.name.clone()),
            shown: group.is_none_or(|g| g == ui.group)
                && (topic != Topic::Graphics || ui.part == GraphicsPart::Main)
                && self.pack.listed(s, m),
            group,
            half: listed && matches!(m.group, Group::Fix | Group::Qol),
            waits: false,
            coming,
            name: t(&m.name).to_string(),
            notes: explained(notes),
            what: Some(What {
                text: t(&m.tip).to_string(),
                always: false,
            })
            .filter(|w| listed && !w.text.is_empty()),
            control: Control::Switch(SwitchView {
                on,
                gain: mod_gain(Some(&m.fps), (m.group == Group::Fps).then_some(t("no FPS gain"))),
            }),
            hint,
            eye: self.eye(&RowKey::Mod(m.name.clone())),
            sides: self.sides(&RowKey::Mod(m.name.clone())),
            places: self.places(&RowKey::Mod(m.name.clone())),
            rename: None,
            lit: false,
        }
    }

    fn skin_row(&self, k: &Skin, told: &mut Vec<Told>) -> RowView {
        let on = self.s.skins.get(&k.name).copied().unwrap_or(false);
        let moves = t("Moves to the backup.");
        let off = if k.why.is_empty() {
            moves.to_string()
        } else {
            tf!("{why} Moves to the backup.", why = t(&k.why))
        };
        let kept = if k.hud {
            t("If the game crashes after an update, try without it.")
        } else {
            t("Stays as it is.")
        };
        // room for all it can say, so that the window keeps its height when the switch is flipped
        told.push(Told {
            group: None,
            part: None,
            hints: [kept, off.as_str(), moves]
                .map(|text| Hint {
                    text: text.to_string(),
                    ..Hint::default()
                })
                .into(),
        });
        let text = if on {
            kept.to_string()
        } else if !self.ui.flipped.contains(&k.name) {
            // the reason is told until the player has had their hand on the switch
            off
        } else {
            moves.to_string()
        };
        RowView {
            what: Some(k.about.clone())
                .filter(|a| !a.is_empty())
                .map(|text| What { text, always: true }),
            hint: Hint {
                text,
                ..Hint::default()
            },
            rename: Some(self.ui.naming.as_ref() == Some(&k.name)),
            lit: false,
            ..plain_row(
                RowKey::Skin(k.name.clone()),
                k.shown(),
                Control::Switch(SwitchView { on, gain: None }),
            )
        }
    }

    /// The rows the pack puts into a tab: its mods that are a choice, then its mods that are a switch.
    fn pack_rows(&self, topic: Topic, rows: &mut Vec<RowView>, told: &mut Vec<Told>) {
        let p = &self.pack;
        for d in p
            .settings
            .iter()
            .filter(|d| d.topic == topic && d.mod_name.as_ref().is_some_and(|m| !m.is_empty()))
        {
            // a row id that stands twice is drawn as the later one both times, as the page's lookup did
            let d = p.by(&d.id).unwrap_or(d);
            rows.push(self.setting_row(d, Kind::Choice, told));
        }
        // beside the pack's rows of choices, where its minimap row is
        if topic == Topic::Mods
            && let Some(d) = p.by("heroicons")
        {
            rows.push(self.setting_row(d, Kind::Choice, told));
        }
        for m in p
            .mods
            .iter()
            .filter(|m| m.tab == topic && p.as_choice(&m.name).is_none())
        {
            rows.push(self.mod_row(m, topic, told));
        }
    }

    /// The rows of a tab in their order.
    fn rows_of(&self, topic: Topic) -> (Vec<RowView>, Vec<Told>) {
        let (p, s, ui) = (&self.pack, &self.s, &self.ui);
        let (mut rows, mut told) = (Vec::new(), Vec::new());
        let add = |id: &str, kind: Kind, rows: &mut Vec<RowView>, told: &mut Vec<Told>| {
            if let Some(d) = p.by(id) {
                rows.push(self.setting_row(d, kind, told));
            }
        };
        match topic {
            Topic::Map => {
                add("light", Kind::Choice, &mut rows, &mut told);
                if p.sol_stale {
                    let text = t(
                        "Project Sol isn't updated for this Deadlock build yet. Online matches are untested.",
                    );
                    let row = plain_row(RowKey::SolNote, "", Control::Aside(text.to_string()));
                    rows.push(RowView {
                        shown: s.is("light", "sol"),
                        ..row
                    });
                }
                for (id, kind) in [("solc", Kind::Choice), ("low", Kind::Switch)] {
                    add(id, kind, &mut rows, &mut told);
                }
                add("snow", Kind::Choice, &mut rows, &mut told);
            }
            Topic::Graphics => {
                add("res", Kind::Size, &mut rows, &mut told);
                add("fov", Kind::Fov, &mut rows, &mut told);
                if let Some(on) = s.own.get("fps") {
                    let name = tf!(
                        "Keep your FPS limit of {limit}",
                        limit = p.fps_limit.as_deref().filter(|l| !l.is_empty()).unwrap_or("240")
                    );
                    let control = Control::Switch(SwitchView { on: *on, gain: None });
                    let hint = Hint {
                        text: t("The pack itself sets no limit.").to_string(),
                        ..Hint::default()
                    };
                    rows.push(RowView {
                        hint,
                        shown: ui.part == GraphicsPart::Main,
                        ..plain_row(RowKey::Own("fps".to_string()), &name, control)
                    });
                }
                if let (Some(on), Some(percent)) = (s.own.get("scale"), p.render_scale) {
                    let name = tf!("Keep your render scale of {percent}%", percent = percent);
                    let control = Control::Switch(SwitchView { on: *on, gain: None });
                    let hint = Hint {
                        text: t("Off draws every pixel: sharper, but slower on a weak graphics card.")
                            .to_string(),
                        ..Hint::default()
                    };
                    rows.push(RowView {
                        hint,
                        shown: ui.part == GraphicsPart::Main,
                        ..plain_row(RowKey::Own("scale".to_string()), &name, control)
                    });
                }
                add("preset", Kind::Choice, &mut rows, &mut told);
                for id in DETAIL {
                    add(id, Kind::Choice, &mut rows, &mut told);
                }
                for d in p.settings.iter().filter(|d| d.detail) {
                    rows.push(self.setting_row(d, Kind::Choice, &mut told));
                }
                for d in p.settings.iter().filter(|d| d.hides()) {
                    let d = p.by(&d.id).unwrap_or(d);
                    let kind = if d.toggle { Kind::Switch } else { Kind::Choice };
                    rows.push(self.setting_row(d, kind, &mut told));
                }
            }
            Topic::Network => {
                for d in p.settings.iter().filter(|d| d.topic == topic) {
                    add(&d.id, Kind::Choice, &mut rows, &mut told);
                }
            }
            Topic::Sound => {
                add("voice", Kind::Slider, &mut rows, &mut told);
                if p.by("bind").is_some_and(|d| d.topic == topic) {
                    add("bind", Kind::Switch, &mut rows, &mut told);
                }
            }
            Topic::Mods => {}
            Topic::Yours => rows.extend(p.skins.iter().map(|k| self.skin_row(k, &mut told))),
        }
        if topic != Topic::Yours {
            self.pack_rows(topic, &mut rows, &mut told);
        }
        if topic == Topic::Mods {
            // the rows that are no mod stand behind the mods of their kind
            for id in ["hide", "bind"] {
                if p.by(id).is_some_and(|d| d.topic == topic) {
                    add(id, Kind::Switch, &mut rows, &mut told);
                }
            }
        }
        for row in &mut rows {
            row.lit = ui.lit.contains(&row.key);
        }
        (rows, told)
    }

    fn groups_bar(&self) -> GroupsBar {
        let ui = &self.ui;
        let tabs = self
            .pack
            .kinds()
            .map(|group| {
                let tip: Vec<String> = self
                    .news(Topic::Mods, Some(group))
                    .iter()
                    .map(|n| tf!("New: {name}", name = t(n)))
                    .collect();
                GroupTab {
                    group,
                    label: t(group.title()).to_string(),
                    open: group == ui.group,
                    fresh: !tip.is_empty(),
                    tip,
                }
            })
            .collect();
        let link = |label: &str, hint: &str| LinkView {
            label: label.to_string(),
            hint: Hint {
                text: hint.to_string(),
                ..Hint::default()
            },
        };
        GroupsBar {
            tabs,
            telling: ui.telling,
            what: link(
                t("What they do"),
                if ui.telling {
                    t("Hides the explanations.")
                } else {
                    t("Explains every mod under its name.")
                },
            ),
        }
    }

    /// The line above the rows of Graphics: a part for the hidden things only where the pack has switches.
    fn parts_bar(&self) -> PartsBar {
        let (p, s) = (&self.pack, &self.s);
        let sees: Vec<&Setting> = p.settings.iter().filter(|d| d.hides()).collect();
        // the part's name says that they all cost something: none of them is free
        let free = |d: &&Setting| {
            d.fps
                .as_deref()
                .is_some_and(|f| !f.is_empty() && !f.contains('-'))
        };
        let more = if sees.iter().any(free) {
            t("Show more")
        } else {
            t("Show more (costs FPS)")
        };
        let mut parts = vec![
            (GraphicsPart::Main, t("Main")),
            (GraphicsPart::Detail, t("Detail")),
        ];
        if !sees.is_empty() {
            parts.push((GraphicsPart::More, more));
        }
        let news = self.news(Topic::Graphics, None);
        let tabs = parts
            .into_iter()
            .map(|(part, label)| {
                let here = p
                    .settings
                    .iter()
                    .filter(|d| d.topic == Topic::Graphics && self.part_of(&d.id) == part);
                let new: Vec<String> = here
                    .clone()
                    .filter(|d| news.contains(&d.name))
                    .map(|d| d.name.clone())
                    .collect();
                let mut mine: Vec<String> = here
                    // "Your own mix" is no pick of its own: the rows it is made of say it where they stand
                    .filter(|d| p.changed(s, &d.id) && !(d.id == "preset" && p.preset_of(s) == "mix"))
                    .map(|d| format!("{}: {}", t(&d.name), said(&p.label(s, &d.id))))
                    .collect();
                let mut new = new;
                // a mod that is a switch on this tab stands in Main
                if part == GraphicsPart::Main {
                    let on_tab = |m: &&Mod| m.tab == Topic::Graphics;
                    mine.extend(
                        p.off(s)
                            .into_iter()
                            .filter(on_tab)
                            .map(|m| tf!("{name} off", name = t(&m.name))),
                    );
                    mine.extend(
                        p.added(s)
                            .into_iter()
                            .filter(on_tab)
                            .map(|m| tf!("{name} on", name = t(&m.name))),
                    );
                    new.extend(
                        p.mods
                            .iter()
                            .filter(on_tab)
                            .filter(|m| news.contains(&m.name))
                            .map(|m| m.name.clone()),
                    );
                }
                PartTab {
                    part,
                    label: label.to_string(),
                    open: part == self.ui.part,
                    mine: !mine.is_empty(),
                    fresh: !new.is_empty(),
                    tip: new
                        .iter()
                        .map(|n| tf!("New: {name}", name = t(n)))
                        .chain(mine)
                        .collect(),
                }
            })
            .collect();
        PartsBar { tabs }
    }

    /// The open tab's rows, None while no tab with rows is open.
    pub(crate) fn rows_panel(&self) -> Option<RowsPanel> {
        let panel = self.ui.open?;
        let topic = panel.topic()?;
        let (rows, told) = self.rows_of(topic);
        // every line the foot can show for what is listed: the open kind of mod, the open part of Graphics
        let room = told
            .iter()
            .filter(|t| {
                t.part.is_none_or(|x| x == self.ui.part) && t.group.is_none_or(|g| g == self.ui.group)
            })
            .flat_map(|t| &t.hints)
            .flat_map(|h| {
                std::iter::once(&h.now)
                    .chain(&h.may)
                    .map(|x| format!("{}{x}", h.text))
            })
            .collect();
        let mut legend = legend(&rows);
        let mut room: Vec<String> = room;
        if topic == Topic::Yours {
            legend.push(LegendKey {
                marks: Vec::new(),
                text: t("Click a name to write your own.").to_string(),
            });
            room.push(t("Enter keeps it. Leave it empty for the name that was found.").to_string());
        }
        Some(RowsPanel {
            panel,
            groups: (topic == Topic::Mods).then(|| self.groups_bar()),
            parts: (topic == Topic::Graphics).then(|| self.parts_bar()),
            foot: Foot { legend, room },
            rows,
        })
    }

    fn tabs(&self) -> Vec<TabView> {
        let network = self.pack.settings.iter().any(|d| d.topic == Topic::Network);
        let title = |topic: Topic| match topic {
            // the line has no room for the whole name beside "Network"
            Topic::Sound if network => t("Sound"),
            _ => t(self.pack.title(topic)),
        };
        let tab = |panel: Panel, label: &str, mine: Vec<String>, news: Vec<String>| TabView {
            panel,
            label: label.to_string(),
            // the changes alone are "Full list" with its switch on
            open: self.ui.open == Some(panel) || panel == Panel::Full && self.ui.open == Some(Panel::Plan),
            hidden: panel == Panel::Yours && self.s.skins.is_empty(),
            mine: !mine.is_empty(),
            fresh: !news.is_empty(),
            tip: news
                .iter()
                .map(|n| tf!("New: {name}", name = t(n)))
                .chain(mine.iter().cloned())
                .collect(),
        };
        // a pack from before 2.1.0 has nothing for it
        let there = |t: &Topic| *t != Topic::Network || network;
        let mut tabs: Vec<TabView> = Topic::ALL
            .into_iter()
            .filter(there)
            .map(|t| tab(Panel::of(t), title(t), self.mine(t), self.news(t, None)))
            .collect();
        tabs.push(tab(Panel::Full, t("Full list"), Vec::new(), Vec::new()));
        tabs
    }

    /// Notes what is new among the rows on the screen: its dot goes when the tab or the kind of mod is left.
    pub(crate) fn meet(&mut self) {
        let Some(panel) = self.rows_panel() else { return };
        for row in panel.rows.iter().filter(|r| r.shown) {
            let name = match &row.key {
                RowKey::Setting(id) if self.is_new(id) => self.pack.by(id).map(|d| d.name.clone()),
                RowKey::Mod(name) if self.is_new(name) => Some(name.clone()),
                _ => None,
            };
            self.ui.met.extend(name);
        }
    }
}

/// How a row of settings is drawn where it stands.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Choice,
    Switch,
    /// The resolution: choices and the two boxes.
    Size,
    Fov,
    Slider,
}

/// A row with nothing but a name and its control.
fn plain_row(key: RowKey, name: &str, control: Control) -> RowView {
    RowView {
        key,
        shown: true,
        group: None,
        half: false,
        waits: false,
        coming: false,
        name: name.to_string(),
        notes: Vec::new(),
        what: None,
        control,
        hint: Hint::default(),
        eye: None,
        sides: None,
        places: None,
        rename: None,
        lit: false,
    }
}

/// What the marks on the screen mean. Only the marks that are there.
fn legend(rows: &[RowView]) -> Vec<LegendKey> {
    let (mut bar, mut boxed, mut ball) = (false, false, false);
    for row in rows.iter().filter(|r| r.shown) {
        if let Control::Choice(c) = &row.control {
            bar |= c.options.iter().any(|o| o.recommended);
            boxed |= c.options.iter().any(|o| o.in_game);
            ball |= c.tune.as_ref().is_some_and(|t| t.open && t.marks.ring.is_some());
        }
    }
    let key = |marks: &[(bool, Mark)], text: &str| {
        let marks: Vec<Mark> = marks.iter().filter(|m| m.0).map(|m| m.1).collect();
        (!marks.is_empty()).then(|| LegendKey {
            marks,
            text: text.to_string(),
        })
    };
    [
        key(&[(bar, Mark::Bar)], t("Recommended")),
        key(&[(boxed, Mark::Box), (ball, Mark::Ball)], t("In your game now")),
    ]
    .into_iter()
    .flatten()
    .collect()
}

pub(crate) fn view(model: &Model) -> View {
    View {
        main: crate::flow::view(model),
        tabs: model.tabs(),
        rows: model.rows_panel(),
        intro: crate::flow::intro::view(model),
    }
}
