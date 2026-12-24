//! What each action does to the model.

use crate::action::{Action, Effect};
use crate::model::Model;
use crate::picks::Picks;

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
        self.was = if x.fresh || x.dropped.is_some() {
            None
        } else {
            Some(x.clone())
        };
        self.read = x;
        self.last = false;
    }
}

pub(crate) fn apply(model: &mut Model, action: Action) -> Vec<Effect> {
    match action {
        Action::Load { setup, .. } => {
            let (pack, found) = crate::pack::Pack::read(&setup, &model.pack.version);
            model.pack = pack;
            let x = found.unwrap_or_else(|| model.pack.empty());
            model.take(x);
            Vec::new()
        }
        Action::Flow(_) => Vec::new(),
        _ => Vec::new(),
    }
}
