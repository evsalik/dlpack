//! Everything that can happen to the window's model: a click, a typed number, news from the engine.

use crate::pack::Group;
use crate::setup::Setup;
use crate::val::Val;
use crate::view::Panel;
use serde::{Deserialize, Serialize};

/// One of the two boxes of the custom picture size.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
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

/// As JSON an action is `{"pick": {"id": "light", "value": "sol"}}`, `{"mod": "HUD++"}`, `"what"`: a test or a script can
/// write them down.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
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
    /// A part of the Graphics tab.
    Part(crate::view::GraphicsPart),
    /// "What they do": every mod's line under its name, or away again.
    What,

    // ---- rows ----
    /// A choice of a row. `id` is the row's, `value` the choice's.
    Pick { id: String, value: Val },
    /// A row that is a switch (`Setting::toggle`).
    Flip(String),
    /// A mod's switch, by its name.
    Mod(String),
    /// One of the player's own mods, by the name shown.
    Skin(String),
    /// A setting of the player's own ("fps": keep the own frame limit, "scale": the own render scale).
    Own(String),
    /// A slider with steps (the voice volume): the step it is dragged to, from 0.
    Slide { id: String, step: usize },
    /// The field of view while its slider is dragged.
    Fov(f64),
    /// The field of view as typed, when the box is left or Enter is pressed. Outside 1.6 to 3 it is refused.
    FovTyped(String),
    /// A box of the custom size while it is typed in: its number, of a whole size ("1440x1080") its own.
    Size { side: Side, text: String },
    /// That box is left or Enter is pressed. A whole size then fills both boxes. What is none, or outside 480 to
    /// 16384, is refused, and the box gets the game's size back. A tab and Escape act before a box says that it was
    /// left: they read it themselves.
    SizeDone(Side),

    // ---- the states ----
    /// Anything about where an install stands: see [`crate::flow::Act`].
    Flow(crate::flow::Act),

    // ---- added later ----
    /// Something is typed into the box of the field of view: a refusal that stands there goes.
    FovTyping,
    /// The eye of a row: opens its picture, or shuts it. Another open picture shuts at the same time.
    Peek(crate::view::RowKey),
    /// Which choices have a picture on this PC.
    Pictures(Pictures),
    /// The names of the places of the rows whose picture shows the game in more than one, by folder.
    PlaceNames(std::collections::BTreeMap<String, Vec<String>>),
    /// Where the line of a picture starts, in percent from the left, for the folders that don't start in the
    /// middle.
    LineStarts(std::collections::BTreeMap<String, u8>),
    /// A place was picked on the open picture: its number among the names on it, from 0.
    Place(crate::view::RowKey, usize),
    /// How the player's own mods are shown, once their files are read.
    OwnNames(Vec<crate::setup::OwnName>),
    /// A click on the name of an own mod: it becomes a box to type in.
    Rename(String),
    /// What stands in that box, after everything typed.
    Typing(String),
    /// Keeps what is typed and shuts the box: before the window closes.
    KeepTyped,
    /// That box is left or Enter is pressed. "" gives the name that was found.
    Renamed { key: String, text: String },
    /// Escape in that box: what was typed is dropped.
    RenameLeft,
    /// A click (or Enter) on the picked choice of a row with a drawer, by the row's id: opens it or shuts it.
    Tune(String),
    /// The knob of that row is put on a place of its track: see [`crate::view::TuneView`].
    Exact { id: String, place: usize },
    /// Its number box, or that of the hero voices ("voice"), is left or Enter is pressed. What is typed there
    /// sends `FovTyping`, which takes a refusal away.
    ExactTyped { id: String, text: String },
}

/// The pictures that are on this PC, as the list of pictures names them: the folder (a row's id such as "light" or
/// "see-far", "fov", or "mod-hud" for a mod, see [`crate::folder_of`]) and the choices in it that have a picture
/// ("off" and "on" for a switch or a mod). Only rows whose pictures are all there belong in it.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Default)]
pub struct Pictures(pub std::collections::BTreeMap<String, Vec<String>>);

/// What the window or the engine has to do after an action. The model itself touches nothing.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum Effect {
    /// The picks changed: the engine keeps those that are not in the game yet (keep_picks, after 400 ms of quiet).
    Changed,
    /// Put the keyboard focus on the first choice of this row ("Take me there" leads to it).
    FocusRow(String),
    /// Put the cursor into the width box and select what is in it ("Custom" was picked).
    FocusSize,
    /// Keep the name the player typed for the mod in `file` ("pak23"). "": the found one again.
    KeepName { file: String, text: String },
    /// Another language was picked in the versions panel: keep it, "en" or "ru".
    Language(String),

    // ---- for the states (flow.rs) ----
    /// The picks that are not in the game yet have changed: keep them for the next start, None: there are none
    /// any more. The value is what the page gave `HOST.keep`: only the keys that differ from the setup as read.
    /// The engine adds `files` (the file of every own mod named in them) and writes after 400 ms of quiet, and at
    /// once before it closes, installs or reads another folder, as host.js did.
    Keep(Option<serde_json::Value>),
    /// Get the first mods (the `fetch` command). News comes back as `Act::Fetched`.
    Fetch,
    /// Look for updates. `asked`: the player pressed for it, so the newest lists are read, not GitHub's copies.
    /// News comes back as `Act::Update`.
    Check { asked: bool },
    /// Restart into the downloaded app version, with what is picked right now.
    Restart(Box<crate::Picks>),
    /// The news of this version has been on the screen (the `seen` command).
    Seen,
    /// Wait until Deadlock is closed. `seen`: an install, an undo or a removal has just found it running, so there
    /// is no need to ask. `Act::GameRuns` comes if there is something to wait for, `Act::GameClosed` at the end.
    AwaitGame { run: u64, seen: bool },
    /// Call that wait off.
    StopWaiting { run: u64 },
    /// Install these picks, written as the engine takes them. `Act::Step` and `Act::Installed` come back with the
    /// same `run`.
    Install { run: u64, picks: Box<crate::Picks> },
    /// Undo the last install or removal. `Act::Step` and `Act::WentBack` come back.
    Undo { run: u64 },
    /// Take the pack out of the game. `own`: the player's own mods stay.
    Remove { run: u64, own: bool },
    /// Ask what can be undone, removed and cleaned up. `Act::Back` comes back with the same `look`.
    GoingBack { look: u64 },
    /// Delete these old backups. `Act::Cleaned` comes back.
    Clean(Vec<String>),
    /// Take the pack that was downloaded into use and read the setup again. `Act::Update` comes back, with the
    /// same news and the setup. These are done one after the other, and an install waits for them: a pack that
    /// came in meanwhile is the one that is installed.
    UsePack(Box<crate::flow::Update>),
    /// Start Steam's own check of the game's files. `Act::SteamChecked` comes back.
    SteamCheck,
    /// Close the app, once the picks are kept (the engine waits for that for a second at most).
    Close,
    /// Show a folder or a file in Windows.
    Open(Place),
    /// Let the player choose the game's folder. `Act::Folder` comes back.
    ChooseFolder,
    /// Put the app into the Start menu, or take it out. `Act::StartMenu` comes back.
    SetStartMenu(bool),
    /// Put this text into the clipboard. `Act::Copied` comes back.
    Copy { what: crate::flow::Copied, text: String },
    /// Put what somebody who helps needs to know into the clipboard: `said` is what the window says, the engine
    /// adds the rest (the `details` command). `Act::Copied` comes back.
    Details { what: crate::flow::Copied, said: String },
    /// Read the clipboard. `Act::Paste` comes back.
    ReadClipboard,
    /// Ask which screens this PC has: once, when Graphics opens for the first time, so that the start is not
    /// any slower. `Act::Screens` comes back.
    Screens,
    /// Hand this action to the model again after so many ms.
    After { ms: u32, act: Box<crate::flow::Act> },
    /// Something comes into view with a movement of its own. Nothing depends on it.
    Cue(Cue),
    /// Where the keyboard focus goes, for somebody who walks through the window with keys.
    Focus(Focus),
}

/// What `Effect::Open` shows.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Place {
    Backup,
    Log,
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Cue {
    /// The heading has other words: it rises 4 px into place.
    Heading,
    /// A pack arrived while the window is open: the heading comes up in the accent and cools down.
    Arrived,
    /// The first start of a new version: its number rolls over in the title bar, in the accent.
    Version,
    /// The line under the heading has other words.
    Sub,
    /// A list in a panel has changed in place ("Use everything recommended", "Put mine back").
    Swapped,
    /// The finished screen is there: its figure counts up, its bars run out one after another.
    Finished,
    /// "Take me there" has led to another tab: what lies under the pointer now is not what the player pointed at.
    Led,
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Focus {
    /// The big button.
    Go,
    /// A tab, or the title for the versions.
    Tab(Panel),
    /// A link in a text.
    Link(crate::flow::Link),
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn an_action_can_be_written_down() {
        let pick = Action::Pick {
            id: "light".to_string(),
            value: "sol".into(),
        };
        assert_eq!(
            serde_json::to_value(&pick).unwrap(),
            json!({"pick": {"id": "light", "value": "sol"}})
        );
        let read = |v| serde_json::from_value::<Action>(v).unwrap();
        assert_eq!(read(json!({"mod": "HUD++"})), Action::Mod("HUD++".to_string()));
        assert_eq!(read(json!("what")), Action::What);
        assert_eq!(
            read(json!({"toggle": "graphics"})),
            Action::Toggle(Panel::Graphics)
        );
        assert_eq!(
            read(json!({"size": {"side": "width", "text": "1280"}})),
            Action::Size {
                side: Side::Width,
                text: "1280".to_string()
            }
        );
        assert_eq!(
            read(json!({"pick": {"id": "textures", "value": 2}})),
            Action::Pick {
                id: "textures".to_string(),
                value: 2.into()
            }
        );
    }
}
