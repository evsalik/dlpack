//! The share code of a setup: what the code's crate has to know of the rows, and a setup it can read and set.

use crate::model::Model;
use crate::pack::Pack;
use crate::picks::Picks;
use crate::show::FOV;
use crate::val::Val;
use dlpack_setup_code as code;

/// A setup together with the rows that give its picks their meaning.
#[derive(Debug, Clone, PartialEq)]
pub struct Shared<'a> {
    pub pack: &'a Pack,
    pub s: Picks,
}

impl code::Setup for Shared<'_> {
    fn value(&self, row: &str) -> String {
        self.pack.code_value(&self.s, row)
    }

    fn put(&mut self, row: &str, value: &str) {
        let Some(d) = self.pack.by(row) else { return };
        // one of the row's choices, or a value of the player's own: a number where the row counts in numbers
        let value = match (d.opts.iter().find(|o| o.id.to_string() == value), &d.start) {
            (Some(o), _) => o.id.clone(),
            (None, Val::Num(_)) => Val::Num(crate::rules::number(value)),
            (None, Val::Text(_)) => Val::text(value),
        };
        self.pack.put(&mut self.s, row, value);
    }

    fn usable(&self, row: &str) -> bool {
        self.pack.usable(&self.s, row)
    }

    fn is_on(&self, name: &str) -> bool {
        self.s.has(name)
    }

    fn switch(&mut self, name: &str, on: bool) {
        self.s.mods.insert(name.to_string(), on);
    }

    fn fov(&self) -> f64 {
        self.s.fov()
    }

    fn set_fov(&mut self, fov: f64) {
        self.s.set("fov", fov);
    }

    fn place(&self, row: &str) -> Option<usize> {
        self.pack.code_place(&self.s, row)
    }

    fn put_place(&mut self, row: &str, place: usize) -> bool {
        self.pack.put_place(&mut self.s, row, place)
    }
}

impl Pack {
    /// What a code says in a row: its pick, and for a number of one's own the named choice closest to it.
    pub(crate) fn code_value(&self, s: &Picks, row: &str) -> String {
        let closest = self.own_at(s, row).and_then(|(exact, n)| {
            let recommended = &self.by(row)?.rec;
            exact.closest(n, recommended)
        });
        match closest {
            Some(id) => id.to_string(),
            None => self
                .value(s, row)
                .map_or("undefined".to_string(), |v| v.to_string()),
        }
    }

    /// The place of a number of one's own, which a code carries beside that choice.
    pub(crate) fn code_place(&self, s: &Picks, row: &str) -> Option<usize> {
        self.own_at(s, row)
            .and_then(|(exact, n)| exact.place(n).map(|p| exact.coded(p)))
    }

    /// Sets a row to a place of its track, one with a number. False where it has no such place.
    pub(crate) fn put_place(&self, s: &mut Picks, row: &str, place: usize) -> bool {
        let exact = self.by(row).and_then(|d| d.exact.as_ref());
        let pick = exact.and_then(|e| e.pick(e.decoded(place)?));
        pick.map(|v| self.put(s, row, v)).is_some()
    }

    /// The rows and mods as a share code names them.
    pub fn for_code(&self) -> code::Pack {
        code::Pack {
            version: self.pack.clone(),
            rows: self
                .settings
                .iter()
                .map(|d| code::Row {
                    id: d.id.clone(),
                    name: d.name.clone(),
                    choices: d.opts.iter().map(|o| o.id.to_string()).collect(),
                    only: d.only.is_some(),
                })
                .collect(),
            mods: self
                .mods
                .iter()
                .map(|m| code::Mod {
                    name: m.name.clone(),
                    is_row: self.as_choice(&m.name).is_some(),
                    by_shape: !m.at.is_empty(),
                })
                .collect(),
        }
    }
}

impl Model {
    /// What is picked, as a text for a chat ("Copy setup").
    pub fn share_code(&self) -> String {
        let setup = Shared {
            pack: &self.pack,
            s: self.s.clone(),
        };
        code::write(&self.pack.for_code(), &setup, FOV)
    }

    /// What would be picked with the setup of a code, and what of the code this pack does not have. The model
    /// stays as it is ("Paste setup" shows the difference first).
    pub fn with_code(&self, code: &code::Code) -> code::Used<Shared<'_>> {
        let setup = Shared {
            pack: &self.pack,
            s: self.s.clone(),
        };
        code::apply(&self.pack.for_code(), &setup, code, FOV)
    }
}
