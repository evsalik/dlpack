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
        self.pack
            .value(&self.s, row)
            .map_or("undefined".to_string(), |v| v.to_string())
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
}

impl Pack {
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
