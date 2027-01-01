//! The picture behind a row's eye: which rows have one, and what its two halves show. Left is always what is in
//! the game now, right the choice.

use crate::model::Model;
use crate::pack::{Rec, Setting};
use crate::show::said;
use crate::val::Val;
use crate::view::{Places, RowKey, Sides};
use dlpack_words::{t, tf};

/// What the plain game has in a row, where that is one of the row's choices. A fact about the game, not about any
/// pack. A row that is not named here and is no switch starts from its last choice.
const PLAIN: [(&str, &str); 11] = [
    ("light", "game"),
    ("solc", "today"),
    ("snow", "falling"),
    ("heroicons", "game"),
    ("thick", "off"),
    ("farz", "default"),
    // the game's best
    ("preset", "qual"),
    ("textures", "0"),
    ("filter", "a16"),
    ("shader", "high"),
    ("flash", "off"),
];

/// The folder a mod's pictures are in: "mod-" and its name in small letters, every run of other signs one "-".
pub fn folder_of(name: &str) -> String {
    let mut out = String::from("mod");
    let mut gap = true;
    for c in name.to_lowercase().chars() {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            if gap {
                out.push('-');
            }
            out.push(c);
            gap = false;
        } else {
            gap = true;
        }
    }
    out
}

/// The folder of a row's pictures. None for a row that never has any. A row the pack added for a mod with choices
/// ("opt:<mod name>") keeps them where a switch of that mod would.
pub fn picture_folder(key: &RowKey) -> Option<String> {
    match key {
        RowKey::Setting(id) => Some(id.strip_prefix("opt:").map_or_else(|| id.clone(), folder_of)),
        RowKey::Mod(name) => Some(folder_of(name)),
        _ => None,
    }
}

/// The folder of a row's place: the first is the row's own, the next "<row>--2". No row and no mod has "--" in
/// its folder.
fn place_folder(folder: &str, place: usize) -> String {
    match place {
        0 => folder.to_string(),
        n => format!("{folder}--{}", n + 1),
    }
}

impl Model {
    /// The choices of a row that have a picture on this PC.
    fn pictured(&self, key: &RowKey) -> &[String] {
        picture_folder(key).map_or(&[], |folder| self.in_folder(&folder))
    }

    fn in_folder(&self, folder: &str) -> &[String] {
        self.ui.pictures.0.get(folder).map_or(&[], Vec::as_slice)
    }

    /// What the left side can always fall back on in this row. None for a row that never has places.
    fn first_choice(&self, key: &RowKey) -> Option<String> {
        match key {
            RowKey::Setting(id) if id != "fov" => self.pack.by(id).map(Model::plain),
            RowKey::Mod(_) => Some("off".to_string()),
            _ => None,
        }
    }

    /// The places of a row that can be shown, each with its name and folder: those that have the plain game's
    /// value and one more choice, the same rule as for the eye. None at all if that is fewer than two.
    fn places_of(&self, key: &RowKey) -> Vec<(usize, String, String)> {
        let (Some(folder), Some(plain)) = (picture_folder(key), self.first_choice(key)) else {
            return Vec::new();
        };
        let Some(names) = self.ui.place_names.get(&folder) else {
            return Vec::new();
        };
        let places = names.iter().enumerate().filter_map(|(n, name)| {
            let folder = place_folder(&folder, n);
            let have = self.in_folder(&folder);
            (have.len() > 1 && have.contains(&plain)).then(|| (n, name.clone(), folder))
        });
        let places: Vec<_> = places.collect();
        if places.len() > 1 { places } else { Vec::new() }
    }

    /// Which place the two sides are read from: the one asked for if this row's picture is open, or the first
    /// that has both, or the row's own folder.
    fn folder_shown(&self, key: &RowKey, left: &str, right: Option<&str>) -> String {
        let asked = if self.ui.peek.as_ref() == Some(key) {
            self.ui.place
        } else {
            0
        };
        let places = self.places_of(key);
        let fits = |folder: &str| {
            let have = self.in_folder(folder);
            let has = |v: &str| have.iter().any(|h| h == v);
            has(left) && right.is_none_or(has)
        };
        let both = || places.iter().filter(|place| fits(&place.2));
        both()
            .find(|place| place.0 == asked)
            .or_else(|| both().next())
            .map_or_else(
                || picture_folder(key).unwrap_or_default(),
                |place| place.2.clone(),
            )
    }

    /// The names on the open picture. None: another row, or one place only.
    pub fn places(&self, key: &RowKey) -> Option<Places> {
        if self.ui.peek.as_ref() != Some(key) {
            return None;
        }
        let shown = self.sides(key)?.folder;
        let places = self.places_of(key);
        let open = places.iter().position(|place| place.2 == shown)?;
        let (names, folders) = places.into_iter().map(|place| (said(&place.1), place.2)).unzip();
        Some(Places { names, folders, open })
    }

    /// A name on the open picture was pressed: its number among those on it.
    pub(crate) fn place(&mut self, key: &RowKey, pressed: usize) {
        if self.ui.peek.as_ref() == Some(key)
            && let Some(place) = self.places_of(key).get(pressed)
        {
            self.ui.place = place.0;
        }
    }

    /// What the plain game has in this row: off for a switch.
    fn plain(d: &Setting) -> String {
        if d.toggle {
            return "off".to_string();
        }
        // the game's own stands last among a row of values
        if d.see.is_some() && !d.detail {
            // a switch with lines of the player's own: the game's own is what "on" shows again
            return "on".to_string();
        }
        match PLAIN.iter().find(|p| p.0 == d.id) {
            Some(p) => p.1.to_string(),
            // a mod that can be left out: the game's own is "off", wherever it stands
            None if d.id.starts_with("opt:") && d.opts.iter().any(|o| o.id.is("off")) => "off".to_string(),
            None => d.opts.last().map_or(String::new(), |o| o.id.to_string()),
        }
    }

    /// Whether the row has an eye, and whether its picture is open. None: no eye, because the pictures for it are
    /// not on this PC.
    pub fn eye(&self, key: &RowKey) -> Option<bool> {
        let have = self.pictured(key);
        let has = |v: &str| have.iter().any(|h| h == v);
        let there = match key {
            RowKey::Setting(id) if id == "fov" => !have.is_empty(),
            RowKey::Setting(id) => self
                .pack
                .by(id)
                .is_some_and(|d| has(&Model::plain(d)) && have.len() > 1),
            RowKey::Mod(_) => has("off") && have.len() > 1,
            _ => false,
        };
        there.then(|| self.ui.peek.as_ref() == Some(key))
    }

    /// What the picture of a row shows. None for a row without an eye.
    pub fn sides(&self, key: &RowKey) -> Option<Sides> {
        let mut sides = self.sides_of_the_first(key)?;
        let right = sides.right.as_ref().map(ToString::to_string);
        sides.folder = self.folder_shown(key, &sides.left.to_string(), right.as_deref());
        sides.line = right.and_then(|_| self.ui.line_starts.get(&sides.folder).copied());
        Some(sides)
    }

    /// Choices and words are those of the first place, so they never change with the place.
    fn sides_of_the_first(&self, key: &RowKey) -> Option<Sides> {
        self.eye(key)?;
        let have = self.pictured(key);
        let has = |v: &str| have.iter().any(|h| h == v);
        let now = |here: Option<&str>, v: &str, label: String| match here {
            Some(h) if h == v => tf!("Now: {label}", label = label),
            _ => label,
        };
        let (p, s) = (&self.pack, &self.s);
        match key {
            RowKey::Mod(name) => {
                let here = self
                    .was
                    .as_ref()
                    .filter(|_| !self.is_new(name))
                    .map(|w| if w.has(name) { "on" } else { "off" });
                Some(Sides {
                    left: "off".into(),
                    right: Some("on".into()),
                    left_words: now(here, "off", t("Off").to_string()),
                    right_words: now(here, "on", t("On").to_string()),
                    folder: String::new(),
                    line: None,
                })
            }
            RowKey::Setting(id) if id == "fov" => {
                let label = p.label(s, "fov");
                let here = self.in_game("fov");
                // the one in the game, written the same way
                let here = here.map(|h| crate::rules::two_decimals(crate::rules::number(&h)));
                Some(Sides {
                    left: Val::Num(s.fov()),
                    right: None,
                    left_words: now(here.as_deref(), &label, label.clone()),
                    right_words: String::new(),
                    folder: String::new(),
                    line: None,
                })
            }
            RowKey::Setting(id) => {
                let d = p.by(id)?;
                let here = self.in_game(id);
                let here = here.as_deref();
                let typed = |v: &str| {
                    d.opts
                        .iter()
                        .find(|o| o.id.to_string() == v)
                        .map_or(Val::text(v), |o| o.id.clone())
                };
                let label = |v: &str| {
                    let label = d
                        .opts
                        .iter()
                        .find(|o| o.id.to_string() == v)
                        .map(|o| o.label.clone());
                    said(&label.filter(|l| !l.is_empty()).unwrap_or(v.to_string()))
                };
                let pick = p.value(s, id).map_or(String::new(), |v| v.to_string());
                if d.toggle {
                    return Some(Sides {
                        left: typed("off"),
                        right: Some(typed("on")),
                        left_words: now(here, "off", label("off")),
                        right_words: now(here, "on", label("on")),
                        folder: String::new(),
                        line: None,
                    });
                }
                let plain = Model::plain(d);
                let left = here.filter(|h| has(h)).map_or(plain.clone(), str::to_string);
                let left_words = now(here, &left, label(&left));
                // a number of one's own has no picture: the sides stay the named choices
                if !has(&pick) && crate::exact::own_number(&Val::text(&pick)).is_none() {
                    // never another choice's picture for a pick: the left one alone
                    return Some(Sides {
                        left: typed(&left),
                        right: None,
                        left_words,
                        right_words: tf!("No picture of {name}", name = said(&p.label(s, id))),
                        folder: String::new(),
                        line: None,
                    });
                }
                let rec = match &d.rec {
                    Rec::Is(r) => r.to_string(),
                    _ => String::new(),
                };
                let last = d.opts.last().map_or(String::new(), |o| o.id.to_string());
                let known = d.opts.iter().map(|o| o.id.to_string());
                let right = [pick, rec, d.start.to_string(), plain, last]
                    .into_iter()
                    .chain(known)
                    .find(|v| *v != left && has(v));
                Some(Sides {
                    left: typed(&left),
                    right_words: right.as_ref().map_or(String::new(), |r| now(here, r, label(r))),
                    right: right.map(|r| typed(&r)),
                    left_words,
                    folder: String::new(),
                    line: None,
                })
            }
            _ => None,
        }
    }

    /// The eye was pressed: opens the row's picture, or shuts it. A row that waits for another switch, or has no
    /// eye, takes no press.
    pub(crate) fn peek(&mut self, key: RowKey) {
        if self.ui.peek.as_ref() == Some(&key) {
            self.ui.peek = None;
        } else if self.peekable(&key) {
            self.ui.peek = Some(key);
            self.ui.place = 0;
        }
    }

    /// The row is on the screen with an eye and counts for something.
    fn peekable(&self, key: &RowKey) -> bool {
        self.eye(key).is_some()
            && self
                .rows_panel()
                .is_some_and(|p| p.rows.iter().any(|r| r.key == *key && r.shown && !r.waits))
    }

    /// An open picture shuts when its row is gone or no longer counts: another tab or kind of mod, an install,
    /// the switch it needs turned off.
    pub(crate) fn peek_after(&mut self) {
        if self.ui.peek.as_ref().is_some_and(|key| !self.peekable(key)) {
            self.ui.peek = None;
        }
    }
}
