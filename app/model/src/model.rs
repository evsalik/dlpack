//! The window's model: the pack's rows, what is picked, what is in the game, and which tab is open.

use crate::action::{Action, Effect};
use crate::flow::Flow;
use crate::pack::{Group, Pack};
use crate::picks::Picks;
use crate::view::{Panel, View};
use std::collections::BTreeSet;

/// What of the window's own state decides what is shown. None of it is kept between starts.
#[derive(Debug, Clone, PartialEq)]
pub struct Ui {
    /// The open panel.
    pub open: Option<Panel>,
    /// The kind of mod that is open on the Mods tab.
    pub group: Group,
    /// The part of Graphics that is open.
    pub part: crate::view::GraphicsPart,
    /// "What they do" is open.
    pub telling: bool,
    /// The row whose typed number was refused ("fov" or "res"), until something is typed there again.
    pub refused: Option<String>,
    /// The new things that have been on the screen, by name: their dot is gone.
    pub met: BTreeSet<String>,
    /// The mods that are still being downloaded.
    pub pending: Vec<String>,
    /// The Mods tab has been opened once: the first time it opens where something new is.
    pub led: bool,
    /// What stands in a box of the custom size while it is typed in, letters and all.
    pub typing: Option<(crate::action::Side, String)>,
    /// The row whose picture is open.
    pub peek: Option<crate::view::RowKey>,
    /// The row whose drawer is open, by its id: one at a time.
    pub tuned: Option<String>,
    /// The names of the places, by folder.
    pub place_names: std::collections::BTreeMap<String, Vec<String>>,
    /// Where the line of a picture starts, by folder, where that is not the middle.
    pub line_starts: std::collections::BTreeMap<String, u8>,
    /// The place the open picture was last asked to show: 0 is the first.
    pub place: usize,
    /// The engine has been asked which screens this PC has.
    pub screens_asked: bool,
    /// The largest picture of each screen, width and height. Empty while that is not known.
    pub screens: Vec<(u32, u32)>,
    /// The choices that have a picture on this PC.
    pub pictures: crate::action::Pictures,
    /// The own mods whose switch the player has clicked.
    pub flipped: BTreeSet<String>,
    /// The own mod whose name is a box right now.
    pub naming: Option<String>,
    /// What stands in that box, once something was typed.
    pub name_typed: Option<String>,
    /// The rows "Take me there" has just led to, and how often it has led somewhere.
    pub lit: Vec<crate::view::RowKey>,
    pub led_there: u64,
}

impl Default for Ui {
    fn default() -> Ui {
        Ui {
            open: None,
            group: Group::Fps,
            part: crate::view::GraphicsPart::default(),
            telling: false,
            refused: None,
            met: BTreeSet::new(),
            pending: Vec::new(),
            led: false,
            typing: None,
            peek: None,
            tuned: None,
            place_names: Default::default(),
            line_starts: Default::default(),
            place: 0,
            screens_asked: false,
            screens: Vec::new(),
            pictures: crate::action::Pictures::default(),
            naming: None,
            name_typed: None,
            flipped: BTreeSet::new(),
            lit: Vec::new(),
            led_there: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Model {
    /// The rows and mods, the pack's over the window's own.
    pub pack: Pack,
    /// The setup as picked.
    pub s: Picks,
    /// What is in the game now. None before the first install, and when the game loads none of the pack.
    pub was: Option<Picks>,
    /// The setup as it was read, without any picks made since.
    pub read: Picks,
    /// Picks from the last start are in `s`.
    pub last: bool,
    pub ui: Ui,
    /// The state the window is in, and what belongs to it.
    pub flow: Flow,
}

impl Default for Model {
    fn default() -> Model {
        Model::new()
    }
}

impl Model {
    /// The window before anything was read: the built-in rows and a first install's picks.
    pub fn new() -> Model {
        let pack = Pack::built_in();
        let s = pack.empty();
        Model {
            read: s.clone(),
            s,
            was: None,
            last: false,
            pack,
            ui: Ui::default(),
            flow: Flow::default(),
        }
    }

    /// Takes an action and says what has to happen outside the model.
    pub fn apply(&mut self, action: Action) -> Vec<Effect> {
        // Escape shuts an open drawer first, and the keyboard goes back to the row's choices
        if action == Action::Flow(crate::flow::Act::Escape)
            && let Some(id) = self.ui.tuned.take()
        {
            self.ui.refused = None;
            return vec![Effect::FocusRow(id)];
        }
        // Escape shuts an open picture first, before it does anything else in the window
        if self.ui.peek.is_some() && action == Action::Flow(crate::flow::Act::Escape) {
            self.ui.peek = None;
            return Vec::new();
        }
        if !crate::flow::allows(self, &action) {
            return Vec::new();
        }
        // another tab, a list or Install: what stands in an open name box is kept first
        let mut kept = Vec::new();
        use crate::flow::Act;
        let leaves = matches!(
            action,
            Action::Toggle(_) | Action::KeepTyped | Action::Flow(Act::Go | Act::Link(_))
        );
        if leaves && let (Some(key), Some(text)) = (self.ui.naming.clone(), self.ui.name_typed.take()) {
            crate::act::rename(self, &key, &text, &mut kept);
        }
        // and so is a size: these read what is picked
        if leaves || action == Action::Flow(Act::Check) {
            self.size_typed();
        }
        if matches!(action, Action::KeepTyped | Action::Flow(Act::Go)) {
            self.ui.naming = None;
        }
        // a picture is not remembered over another tab or another kind of mod
        if matches!(
            action,
            Action::Toggle(_) | Action::Group(_) | Action::Part(_) | Action::Load { .. }
        ) {
            self.ui.peek = None;
        }
        // a drawer shuts with its tab or part, and at Install
        if matches!(
            action,
            Action::Group(_) | Action::Part(_) | Action::Load { .. } | Action::Flow(Act::Go)
        ) {
            self.ui.tuned = None;
        }
        let mut effects = match action.clone() {
            Action::Flow(act) => crate::flow::apply(self, act),
            other => crate::act::apply(self, other),
        };
        // a mod for some picture shapes goes with the resolution, before anything is kept or shown
        self.pack.follow(&mut self.s);
        crate::flow::after(self, &action, &mut effects);
        self.pack.follow(&mut self.s);
        // asked when it first matters and not at the start, which must not get slower
        if self.ui.open == Some(Panel::Graphics) && !self.ui.screens_asked {
            self.ui.screens_asked = true;
            effects.push(Effect::Screens);
        }
        // a pack without extras has taken the place of one with them
        if self.ui.group == Group::Extras && !self.pack.has_extras() {
            self.ui.group = Group::Fps;
        }
        self.peek_after();
        self.tuned_after();
        // the name is kept before anything that follows from the action
        kept.append(&mut effects);
        kept
    }

    /// What is on the screen now.
    pub fn view(&self) -> View {
        crate::show::view(self)
    }
}
