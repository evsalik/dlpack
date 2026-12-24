//! Everything that can happen to the window's model: a click, a typed number, news from the engine.

use crate::pack::Group;
use crate::setup::Setup;
use crate::val::Val;
use crate::view::Panel;

/// One of the two boxes of the custom picture size.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Width,
    Height,
}

impl Side {
    /// The key in [`crate::Picks::values`].
    pub fn key(self) -> &'static str {
        match self {
            Side::Width => "cw",
            Side::Height => "ch",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    // ---- from the engine ----
    /// The setup was read (at the start, after an install, after another folder was chosen). `picks`: what was
    /// picked before the app restarted into this version (picks.json), which then stands instead of the picks of
    /// the last start.
    Load {
        setup: Box<Setup>,
        picks: Option<Box<crate::Picks>>,
    },
    /// The mods that are still being downloaded: their rows carry a small ring.
    Pending(Vec<String>),

    // ---- tabs ----
    /// A click on a tab, or on a link that opens a panel: opens it, or shuts it when it is open.
    Toggle(Panel),
    /// A kind of mod on the Mods tab.
    Group(Group),
    /// "Fine-tune": the rows behind it are shown from now on.
    Fine,
    /// "What they do": every mod's line under its name, or away again.
    What,
    /// "All on" / "All off" for the kind of mod that is open.
    GroupAll,

    // ---- rows ----
    /// A choice of a row. `id` is the row's, `value` the choice's.
    Pick { id: String, value: Val },
    /// A row that is a switch (`Setting::toggle`).
    Flip(String),
    /// A mod's switch, by its name.
    Mod(String),
    /// One of the player's own mods, by the name shown.
    Skin(String),
    /// A setting of the player's own ("fps": keep the own frame limit).
    Own(String),
    /// A slider with steps (the voice volume): the step it is dragged to, from 0.
    Slide { id: String, step: usize },
    /// The field of view while its slider is dragged.
    Fov(f64),
    /// The field of view as typed, when the box is left or Enter is pressed. Outside 1.6 to 3 it is refused.
    FovTyped(String),
    /// A box of the custom size while it is typed in: digits only, five at most.
    Size { side: Side, text: String },
    /// That box is left or Enter is pressed. Outside 480 to 16384 it gets the game's size back.
    SizeDone(Side),

    // ---- the states ----
    /// Anything about where an install stands: see [`crate::flow::Act`].
    Flow(crate::flow::Act),
}

/// What the window or the engine has to do after an action. The model itself touches nothing.
#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    /// The picks changed: the engine keeps those that are not in the game yet (keep_picks, after 400 ms of quiet).
    Changed,
    /// Put the keyboard focus on the first choice of this row ("Fine-tune" leads to the mip bias).
    FocusRow(String),
    /// Put the cursor into the width box and select what is in it ("Custom" was picked).
    FocusSize,
}
