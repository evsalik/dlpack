//! What each action does to the model: the page's click, input and change handlers of the rows, `toggle`'s and
//! `build`'s part for the rows, `full` and `take`.

use crate::action::{Action, Effect, Side};
use crate::model::Model;
use crate::pack::Pack;
use crate::picks::Picks;
use crate::rules::{number, two_decimals};
use crate::show::SIZE;
use crate::val::Val;
use crate::view::Panel;

/// The number a text begins with, as the page's `parseFloat` read it: "2.5 or so" is 2.5, "wide" is no number.
pub(crate) fn leading_number(text: &str) -> f64 {
    let text = text.trim_start();
    let bytes = text.as_bytes();
    let digits = |from: usize| bytes[from..].iter().take_while(|b| b.is_ascii_digit()).count();
    let mut end = usize::from(bytes.first().is_some_and(|b| *b == b'+' || *b == b'-'));
    let whole = digits(end);
    end += whole;
    let mut part = 0;
    if bytes.get(end) == Some(&b'.') {
        part = digits(end + 1);
        if whole + part > 0 {
            end += 1 + part;
        }
    }
    if whole + part == 0 {
        return f64::NAN;
    }
    if matches!(bytes.get(end), Some(b'e' | b'E')) {
        let sign = usize::from(matches!(bytes.get(end + 1), Some(b'+' | b'-')));
        let power = digits(end + 1 + sign);
        if power > 0 {
            end += 1 + sign + power;
        }
    }
    text[..end].parse().unwrap_or(f64::NAN)
}

/// The numbers in a text such as "1920×1080", one for each run of digits; "" where the text begins with none.
fn sizes(text: &str) -> Vec<&str> {
    text.split(|c: char| !c.is_ascii_digit())
        .enumerate()
        .filter(|(n, part)| *n == 0 || !part.is_empty())
        .map(|x| x.1)
        .collect()
}

/// What stands between the two numbers of a size: the letter x, Latin or Cyrillic, and the signs for "by".
const BY: [char; 6] = ['x', 'X', '*', '×', 'х', 'Х'];

/// All the digits of a text as one number. One longer than any number is larger than every limit.
fn whole(text: &str) -> Option<u32> {
    let digits: String = text.chars().filter(char::is_ascii_digit).collect();
    (!digits.is_empty()).then(|| digits.parse().unwrap_or(u32::MAX))
}

/// What a text typed into the box of `side` says: the width and the height, as far as it has them. None where it says
/// no size at all, or more than one.
fn typed_size(text: &str, side: Side) -> Option<[Option<u32>; 2]> {
    let signed = text.contains(BY);
    let parts: Vec<&str> = if signed {
        text.split(BY).map(str::trim).collect()
    } else {
        text.split(|c: char| !c.is_ascii_digit()).collect()
    };
    let has = |(n, part): (usize, &&str)| Some((n, whole(part)?));
    let numbers: Vec<(usize, u32)> = parts.iter().enumerate().filter_map(has).collect();
    let own = |number| match side {
        Side::Width => [Some(number), None],
        Side::Height => [None, Some(number)],
    };
    match numbers[..] {
        [(_, width), (_, height)] if signed => Some([Some(width), Some(height)]),
        // without a sign, short runs are the thousands of one number: "1 920"
        [(a, width), (b, height)] if parts[a].len().min(parts[b].len()) >= 3 => {
            Some([Some(width), Some(height)])
        }
        [(at, number)] if signed => {
            // alone beside the sign it is a width before it and a height behind it. The x in "px" is no sign
            let digit = |c: char| c.is_ascii_digit();
            let empty = |n: Option<usize>| n.and_then(|n| parts.get(n)).is_some_and(|part| part.is_empty());
            if parts[at].ends_with(digit) && empty(Some(at + 1)) {
                Some([Some(number), None])
            } else if parts[at].starts_with(digit) && empty(at.checked_sub(1)) {
                Some([None, Some(number)])
            } else {
                Some(own(number))
            }
        }
        _ if signed => None,
        _ => whole(text).map(own),
    }
}

/// What a box of the custom size shows when it has no number of its own: the size of the game at `now`, or
/// 1920×1080 where that is not known.
fn size_now(now: &str, side: Side) -> String {
    let (at, or) = if side == Side::Width {
        (0, "1920")
    } else {
        (1, "1080")
    };
    sizes(now)
        .get(at)
        .copied()
        .filter(|n| !n.is_empty())
        .unwrap_or(or)
        .to_string()
}

impl Model {
    /// A setup with every key: what `x` leaves out is something this player's pack did not have yet, and starts
    /// as on a first install.
    pub fn full(&self, x: &Picks) -> Picks {
        let first = self.pack.empty();
        let or = |id: &str| x.get(id).or(first.get(id)).cloned().unwrap_or_else(|| "".into());
        let now = if x.now.is_empty() { &first.now } else { &x.now };
        let mut s = self.pack.empty_at(now, &or("res"), &or("cw"), &or("ch"));
        s.fresh = x.fresh;
        s.now = now.clone();
        s.hz = x.hz;
        s.dropped = x.dropped.clone();
        s.values.extend(x.values.clone());
        s.mods.extend(x.mods.clone());
        s.see.extend(x.see.clone());
        s.options.extend(x.options.clone());
        s.skins = x.skins.clone();
        s.own = x.own.clone();
        s.touched = x.touched.clone();
        // a game that runs at a size of the list has none of its own to give the boxes: never leave one empty
        for side in [Side::Width, Side::Height] {
            let n = number(&s.get(side.key()).map_or(String::new(), Val::to_string));
            if !(SIZE.0..=SIZE.1).contains(&n) {
                s.set(side.key(), size_now(now, side));
            }
        }
        s
    }

    /// Picks from an app before this one (the page's `seeing`): a switch it did not know stands as it is in the
    /// game, its row for the map extents is gone, and whether the pack is switched off is the game's word when
    /// the picks have none.
    pub fn seeing(&self, x: &Picks) -> Picks {
        let mut x = x.clone();
        x.rename(&self.pack.renamed);
        x.values.remove("ext");
        if x.dropped.is_none() {
            x.dropped = self.read.dropped.clone();
        }
        let mut see = self.read.see.clone();
        see.extend(std::mem::take(&mut x.see));
        x.see = see;
        self.pack.settle_own(&mut x, Some(&self.read));
        x
    }

    /// Starts from the setup as read: `s` is it in full, `was` what the game has of the pack.
    pub fn take(&mut self, mut x: Picks) {
        self.s = self.full(&x);
        // what was read holds the boxes' numbers too, so filling them is no change of the player's
        for side in [Side::Width, Side::Height] {
            if let Some(v) = self.s.get(side.key()) {
                x.set(side.key(), v.clone());
            }
        }
        // while the game loads none of the pack, nothing of it is in the game
        self.was = if x.fresh || x.dropped().is_some() {
            None
        } else {
            Some(x.clone())
        };
        self.read = x;
        self.last = false;
        self.pack.follow(&mut self.s);
    }

    /// Reads what is typed into a box of the custom size as a whole: both numbers of a size or none of them. Whatever
    /// ends the typing comes here before it does anything else. A tab acts before the box says that it was left, and
    /// Escape shuts the panel around it.
    pub(crate) fn size_typed(&mut self) {
        let Some((side, text)) = self.ui.typing.take() else {
            return;
        };
        let fits = |n: u32| (SIZE.0..=SIZE.1).contains(&f64::from(n));
        let size = typed_size(&text, side)
            .filter(|size| size[side as usize].is_some() && size.iter().flatten().all(|n| fits(*n)));
        self.ui.refused = (size.is_none() && !text.trim().is_empty()).then(|| "res".to_string());
        let Some(size) = size else {
            let now = size_now(&self.s.now, side);
            self.s.set(side.key(), now);
            return;
        };
        for (side, number) in [Side::Width, Side::Height].into_iter().zip(size) {
            if let Some(number) = number {
                self.s.set(side.key(), number.to_string());
            }
        }
    }

    /// Opens a panel or none, as far as the rows go (the page's `build`): what was new on the screen is noted,
    /// a refusal goes, and Mods opens the first time where something new is.
    pub fn open(&mut self, to: Option<Panel>) {
        self.size_typed();
        self.meet();
        if self.ui.open != to {
            self.ui.tuned = None;
        }
        self.ui.open = to;
        self.ui.refused = None;
        self.ui.peek = None;
        self.ui.naming = None;
        match to {
            Some(Panel::Mods) if !self.ui.led => {
                self.ui.led = true;
                let new = self.pack.mods.iter().find(|m| {
                    m.tab == crate::pack::Topic::Mods && self.pack.listed(&self.s, m) && self.is_new(&m.name)
                });
                if let Some(new) = new {
                    self.ui.group = new.group;
                }
            }
            _ => {}
        }
    }
}

/// The open name box is left with `text` in it. Nothing for a box that is not open any more.
pub(crate) fn rename(model: &mut Model, key: &str, text: &str, fx: &mut Vec<Effect>) {
    if model.ui.naming.as_deref() != Some(key) {
        return;
    }
    model.ui.naming = None;
    let joined = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let text: String = joined.chars().take(NAME).collect();
    if let Some(k) = model.pack.skins.iter_mut().find(|k| k.name == key)
        && text != k.shown()
    {
        if !text.is_empty() {
            (k.title, k.source) = (text.clone(), "typed".into());
        }
        fx.push(Effect::KeepName {
            file: k.file.clone(),
            text,
        });
    }
}

/// The longest name a player can give an own mod.
const NAME: usize = 60;

pub(crate) fn apply(model: &mut Model, action: Action) -> Vec<Effect> {
    let mut fx = Vec::new();
    match action {
        Action::Load { setup, picks } => {
            // the app's version as the engine told it before the first setup; a setup names it too
            let about = &model.flow.world.about.version;
            let version = if about.is_empty() { &setup.version } else { about };
            let (pack, found) = Pack::read(&setup, version);
            model.pack = pack;
            let x = found.unwrap_or_else(|| model.pack.empty());
            model.take(x);
            // what was picked before the app restarted into this version stands instead of the game's
            if let Some(kept) = picks {
                model.s = model.full(&model.seeing(&kept));
            }
        }
        Action::Pending(names) => model.ui.pending = names,
        Action::Toggle(panel) => {
            // "Full list" is lit for the changes alone, too: a click on it shuts them
            let lit =
                model.ui.open == Some(panel) || panel == Panel::Full && model.ui.open == Some(Panel::Plan);
            let to = if lit { None } else { Some(panel) };
            model.open(to);
        }
        Action::Group(group) => {
            model.meet();
            model.ui.group = group;
        }
        Action::Part(part) => {
            model.meet();
            model.ui.part = part;
        }
        Action::What => model.ui.telling = !model.ui.telling,
        Action::Pick { id, value } => {
            // a row that waits for another switch takes no click
            let Some(d) = model.pack.by(&id).filter(|_| model.pack.usable(&model.s, &id)) else {
                return fx;
            };
            // the reason under a number box goes with any pick
            let boxed = |r: &str| r == id || model.pack.by(r).is_some_and(|d| d.exact.is_some());
            if model.ui.refused.as_deref().is_some_and(boxed) {
                model.ui.refused = None;
            }
            // the choices of a row with numbers are numbers, all others words
            let value = match d.start {
                Val::Num(_) => Val::Num(value.num().unwrap_or(f64::NAN)),
                Val::Text(_) => Val::Text(value.to_string()),
            };
            let custom = id == "res" && value.is("custom");
            model.pack.put(&mut model.s, &id, value);
            if custom {
                fx.push(Effect::FocusSize);
            }
        }
        Action::Flip(id) => {
            let on = model.pack.value(&model.s, &id).is_some_and(|v| v.is("on"));
            model
                .pack
                .put(&mut model.s, &id, Val::text(if on { "off" } else { "on" }));
        }
        Action::Mod(name) => {
            let on = model.s.has(&name);
            model.s.mods.insert(name.clone(), !on);
            model.s.touched.insert(name, true);
        }
        Action::Skin(name) => {
            let on = model.s.skins.get(&name).copied().unwrap_or(false);
            model.ui.flipped.insert(name.clone());
            model.s.skins.insert(name, !on);
        }
        Action::OwnNames(names) => {
            for n in names {
                if let Some(k) = model.pack.skins.iter_mut().find(|k| k.name == n.key) {
                    (k.title, k.about, k.source) = (n.title, n.about, n.source);
                }
            }
        }
        Action::Rename(key) => {
            if model.pack.skins.iter().any(|k| k.name == key) {
                model.ui.naming = Some(key);
                model.ui.name_typed = None;
            }
        }
        Action::Typing(text) => model.ui.name_typed = Some(text),
        Action::Renamed { key, text } => rename(model, &key, &text, &mut fx),
        Action::RenameLeft => model.ui.naming = None,
        Action::KeepTyped => {}
        Action::Own(key) => {
            let on = model.s.own.get(&key).copied().unwrap_or(false);
            model.s.own.insert(key, !on);
        }
        Action::Slide { id, step } => {
            model.ui.refused = None;
            if let Some(o) = model.pack.by(&id).and_then(|d| d.opts.get(step)) {
                model.s.set(&id, o.id.clone());
            }
        }
        Action::Fov(v) => {
            model.ui.refused = None;
            model.s.set("fov", number(&two_decimals(v)));
        }
        Action::FovTyping => model.ui.refused = None,
        Action::FovTyped(text) => model.fov_typed(&text),
        Action::Size { side, text } => {
            if model.ui.typing.as_ref().is_some_and(|(of, _)| *of != side) {
                model.size_typed();
            }
            model.ui.refused = None;
            // of a whole size only the box's own number follows: the other box waits until this one is left
            let own = typed_size(&text, side).and_then(|size| size[side as usize]);
            model
                .s
                .set(side.key(), own.map_or(String::new(), |n| n.to_string()));
            model.ui.typing = Some((side, text));
        }
        Action::SizeDone(side) => {
            if model.ui.typing.as_ref().is_some_and(|(of, _)| *of == side) {
                model.size_typed();
            }
        }
        Action::Peek(key) => model.peek(key),
        Action::Tune(id) => model.tune(id),
        Action::Exact { id, place } => model.exact(&id, place),
        Action::ExactTyped { id, text } => model.typed(&id, &text),
        Action::Pictures(pictures) => model.ui.pictures = pictures,
        Action::PlaceNames(names) => model.ui.place_names = names,
        Action::LineStarts(starts) => model.ui.line_starts = starts,
        Action::Place(key, place) => model.place(&key, place),
        Action::Flow(_) => {}
    }
    fx
}
