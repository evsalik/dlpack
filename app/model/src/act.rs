//! What each action does to the model: the page's click, input and change handlers of the rows, `toggle`'s and
//! `build`'s part for the rows, `full` and `take`.

use crate::action::{Action, Effect, Side};
use crate::model::Model;
use crate::pack::Pack;
use crate::picks::Picks;
use crate::rules::{number, two_decimals};
use crate::show::{FOV, SIZE};
use crate::val::Val;
use crate::view::Panel;

/// The number a text begins with, as the page's `parseFloat` read it: "2.5 or so" is 2.5, "wide" is no number.
fn leading_number(text: &str) -> f64 {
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
        s
    }

    /// Starts from the setup as read: `s` is it in full, `was` what the game has of the pack.
    pub fn take(&mut self, x: Picks) {
        self.s = self.full(&x);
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

    /// Opens a panel or none, as far as the rows go (the page's `build`): what was new on the screen is noted,
    /// a refusal goes, "Fine-tune" is open on Graphics exactly when something behind it differs from what is
    /// recommended, and Mods opens the first time where something new is.
    pub fn open(&mut self, to: Option<Panel>) {
        self.meet();
        self.ui.open = to;
        self.ui.refused = None;
        self.ui.typing = None;
        self.ui.peek = None;
        match to {
            Some(Panel::Graphics) => {
                let (p, s) = (&self.pack, &self.s);
                self.ui.fine = p
                    .settings
                    .iter()
                    .any(|d| self.is_fine(&d.id) && p.changed(s, &d.id));
            }
            Some(Panel::Mods) if !self.ui.led => {
                self.ui.led = true;
                if let Some(new) = self.pack.mods.iter().find(|m| self.is_new(&m.name)) {
                    self.ui.group = new.group;
                }
            }
            _ => {}
        }
    }
}

pub(crate) fn apply(model: &mut Model, action: Action) -> Vec<Effect> {
    let mut fx = Vec::new();
    match action {
        Action::Load { setup, .. } => {
            let about = &model.flow.world.about.version;
            let version = if about.is_empty() {
                &model.pack.version
            } else {
                about
            };
            let version = version.strip_suffix(" · Practice").unwrap_or(version).to_string();
            let (pack, found) = Pack::read(&setup, &version);
            model.pack = pack;
            let x = found.unwrap_or_else(|| model.pack.empty());
            model.take(x);
        }
        Action::Pending(names) => model.ui.pending = names,
        Action::Toggle(panel) => {
            let to = if model.ui.open == Some(panel) {
                None
            } else {
                Some(panel)
            };
            model.open(to);
        }
        Action::Group(group) => {
            model.meet();
            model.ui.group = group;
        }
        Action::Fine => {
            model.ui.fine = true;
            fx.push(Effect::FocusRow("textures".to_string()));
        }
        Action::What => model.ui.telling = !model.ui.telling,
        Action::GroupAll => {
            let to = !model.group_on();
            let names: Vec<String> = model.in_group().iter().map(|m| m.name.clone()).collect();
            for name in names {
                model.s.mods.insert(name.clone(), to);
                model.s.touched.insert(name, true);
            }
        }
        Action::Pick { id, value } => {
            // a row that waits for another switch takes no click
            let Some(d) = model.pack.by(&id).filter(|_| model.pack.usable(&model.s, &id)) else {
                return fx;
            };
            if model.ui.refused.as_deref() == Some(id.as_str()) {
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
            model.s.skins.insert(name, !on);
        }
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
        Action::FovTyped(text) => {
            let v = leading_number(&text.replacen(',', ".", 1));
            let ok = v >= FOV.0 && v <= FOV.1;
            // an emptied box just gets its number back
            model.ui.refused = (!ok && !text.trim().is_empty()).then(|| "fov".to_string());
            if ok {
                model.s.set("fov", v);
            }
        }
        Action::Size { side, text } => {
            model.ui.refused = None;
            let digits: String = text.chars().filter(char::is_ascii_digit).take(5).collect();
            model.s.set(side.key(), digits);
            model.ui.typing = Some((side, text));
        }
        Action::SizeDone(side) => {
            let key = side.key();
            let held = model.s.get(key).map_or(String::new(), Val::to_string);
            let typed = match model.ui.typing.take() {
                Some((of, text)) if of == side => text,
                _ => held.clone(),
            };
            let n = number(&held);
            let ok = n >= SIZE.0 && n <= SIZE.1;
            model.ui.refused = (!ok && !typed.trim().is_empty()).then(|| "res".to_string());
            if !ok {
                let (at, or) = if side == Side::Width {
                    (0, "1920")
                } else {
                    (1, "1080")
                };
                let now = sizes(&model.s.now)
                    .get(at)
                    .copied()
                    .filter(|n| !n.is_empty())
                    .unwrap_or(or)
                    .to_string();
                model.s.set(key, now);
            }
        }
        Action::Peek(key) => {
            model.ui.peek = if model.ui.peek.as_ref() == Some(&key) {
                None
            } else {
                Some(key)
            }
        }
        Action::Pictures(pictures) => model.ui.pictures = pictures,
        Action::Flow(_) => {}
    }
    fx
}
