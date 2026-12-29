//! What is on the screen, as plain data: the window draws a [`View`] and knows nothing else. Tests compare views.
//!
//! Every text is the final text for the player. Positions of marks are shares from 0 to 1 along their slider.

use crate::pack::{Group, Topic};
use crate::val::Val;
use serde::{Deserialize, Serialize};

/// The panels below the heading.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(rename_all = "lowercase")]
pub enum Panel {
    Map,
    Graphics,
    Network,
    Sound,
    Mods,
    Yours,
    Full,
    Plan,
    Changes,
    Paste,
    About,
    News,
    Done,
    Ask,
    Went,
    /// The introduction of the first start: there while no other panel is, and never the open one of the model.
    Intro,
}

impl Panel {
    /// The six with rows of settings, in the order of the tabs.
    pub const TABS: [Panel; 6] = [
        Panel::Map,
        Panel::Graphics,
        Panel::Network,
        Panel::Sound,
        Panel::Mods,
        Panel::Yours,
    ];

    pub fn topic(self) -> Option<Topic> {
        match self {
            Panel::Map => Some(Topic::Map),
            Panel::Graphics => Some(Topic::Graphics),
            Panel::Network => Some(Topic::Network),
            Panel::Sound => Some(Topic::Sound),
            Panel::Mods => Some(Topic::Mods),
            Panel::Yours => Some(Topic::Yours),
            _ => None,
        }
    }

    pub fn of(topic: Topic) -> Panel {
        match topic {
            Topic::Map => Panel::Map,
            Topic::Graphics => Panel::Graphics,
            Topic::Network => Panel::Network,
            Topic::Sound => Panel::Sound,
            Topic::Mods => Panel::Mods,
            Topic::Yours => Panel::Yours,
        }
    }
}

/// The whole window.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Default)]
pub struct View {
    /// The state, the heading, the big button, the title bar.
    pub main: crate::flow::MainView,
    /// The tabs under the heading.
    pub tabs: Vec<TabView>,
    /// The open panel with rows of settings. None while no tab is open or a panel of text is.
    pub rows: Option<RowsPanel>,
    /// The introduction of the first start, while no panel is open.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub intro: Option<crate::flow::intro::IntroView>,
}

/// One tab.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct TabView {
    pub panel: Panel,
    pub label: String,
    pub open: bool,
    /// "Your mods" without any own mod.
    pub hidden: bool,
    /// White dot: something in here differs from what is recommended.
    pub mine: bool,
    /// Mustard dot: something new in here has not been on the screen yet.
    pub fresh: bool,
    /// The tooltip, a line each: "New: ..." first, then the changes.
    pub tip: Vec<String>,
}

/// A tab's rows and its foot line.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct RowsPanel {
    pub panel: Panel,
    /// The kinds of mod, only on the Mods tab.
    pub groups: Option<GroupsBar>,
    /// The parts of the tab, only on Graphics.
    pub parts: Option<PartsBar>,
    /// Every row of the tab in its order, also those that are not shown right now: a row that appears slides in.
    pub rows: Vec<RowView>,
    pub foot: Foot,
}

/// The line above the mods: the kinds and "What they do".
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct GroupsBar {
    pub tabs: Vec<GroupTab>,
    /// "What they do" is open.
    pub telling: bool,
    pub what: LinkView,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct GroupTab {
    pub group: Group,
    pub label: String,
    pub open: bool,
    /// Mustard dot.
    pub fresh: bool,
    pub tip: Vec<String>,
}

/// The parts of the Graphics tab. One of them is on the screen at a time.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum GraphicsPart {
    /// The picture size, the field of view and the preset.
    #[default]
    Main,
    /// What the preset sets and what stands with it.
    Detail,
    /// Switches for what the pack hides.
    More,
}

/// The line above the rows of Graphics.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct PartsBar {
    pub tabs: Vec<PartTab>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct PartTab {
    pub part: GraphicsPart,
    pub label: String,
    pub open: bool,
    /// White dot: something in here differs from what is recommended.
    pub mine: bool,
    /// Mustard dot: something new in here has not been on the screen yet.
    pub fresh: bool,
    /// The tooltip, a line each: "New: ..." first, then the changes.
    pub tip: Vec<String>,
}

/// A link, and what the foot line says when it is pointed at.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct LinkView {
    pub label: String,
    pub hint: Hint,
}

/// What a row is, and what an [`crate::Action`] names it by.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(rename_all = "lowercase")]
pub enum RowKey {
    /// A row of [`crate::Setting`], by its id.
    Setting(String),
    /// A mod that is a switch, by its name.
    Mod(String),
    /// One of the player's own mods.
    Skin(String),
    /// A setting of the player's own ("fps", "scale").
    Own(String),
    /// The note that Project Sol is not updated for this Deadlock build.
    SolNote,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct RowView {
    pub key: RowKey,
    /// False: the row is not there right now (another kind of mod, another part of Graphics, Sol not picked).
    pub shown: bool,
    /// On the Mods tab: the kind it is listed with.
    pub group: Option<Group>,
    /// Half as wide: two of them stand side by side.
    pub half: bool,
    /// Dimmed and not to be clicked, because the switch it needs is off. It keeps its place. Never set on a row
    /// that is not shown.
    pub waits: bool,
    /// A small ring behind the name: the mod is still being downloaded.
    pub coming: bool,
    pub name: String,
    /// The small words behind the name.
    pub notes: Vec<Note>,
    /// The line under the name.
    pub what: Option<What>,
    pub control: Control,
    /// What the foot line says when the row is pointed at.
    pub hint: Hint,
    /// The eye behind the name, which shows a picture of the game under the row. None: no eye. Some(true): open.
    pub eye: Option<bool>,
    /// What the picture shows, on every row with an eye: the window reads it when the pointer comes to the eye,
    /// and still draws it while it shuts.
    pub sides: Option<Sides>,
    /// The places the open picture can show, when there is more than one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub places: Option<Places>,
    /// The name of an own mod can be typed over. True while it is a box.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rename: Option<bool>,
}

/// The two halves of a row's picture: left what is in the game now, right the choice.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Sides {
    pub left: Val,
    /// None: one picture over the whole width, without a line (the field of view, or a pick that has no picture).
    pub right: Option<Val>,
    /// The label in the lower left corner, "Now: Brighter".
    pub left_words: String,
    /// The label in the lower right corner; "No picture of ..." when the pick has none; "" for the field of view.
    pub right_words: String,
    /// The folder the two are read from: the row's own, or "<row>--2" for its second place.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub folder: String,
    /// Where the line starts, in percent from the left. None: in the middle, or there is no line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<u8>,
}

/// The places of a picture: the same setting seen somewhere else.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Places {
    /// Two or three, as they stand on the picture.
    pub names: Vec<String>,
    /// Where the pictures of each are.
    pub folders: Vec<String>,
    /// Which one is shown.
    pub open: usize,
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum NoteKind {
    /// "New", bold.
    New,
    /// "stock": the switch or slider stands on Deadlock's own value.
    Stock,
    /// "needs Low detail map".
    Needs,
    /// "recommended on", "recommended bilinear".
    Recommended,
    /// "partly outdated". Pointing at it explains it.
    Outdated,
    /// "1.6 to 3 only", after a typed number was refused.
    Limits,
    /// Anything else ("3 shared files").
    Plain,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Note {
    pub kind: NoteKind,
    pub text: String,
    /// What the foot line says when this note itself is pointed at.
    pub hint: Option<String>,
}

/// One line on what a mod does.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct What {
    pub text: String,
    /// True: it always stands there. False: only while "What they do" is open.
    pub always: bool,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Control {
    /// The whole row is the switch.
    Switch(SwitchView),
    /// Words on a sliding plate.
    Choice(ChoiceView),
    /// A slider with steps and its value beside it.
    Slider(SliderView),
    /// The field of view: a slider and a box to type in.
    Fov(FovView),
    /// A note between rows.
    Aside(String),
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct SwitchView {
    pub on: bool,
    /// "+1.4% FPS", "about +1% FPS".
    pub gain: Option<String>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct ChoiceView {
    pub options: Vec<OptionView>,
    /// The two boxes "W × H" of the picture size, only in that row.
    pub size: Option<SizeView>,
    /// The drawer of a row with a proven stretch, open or shut. It is there while the picked choice carries the
    /// arrow: a click on that choice is then `Action::Tune`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tune: Option<Box<TuneView>>,
}

/// The drawer under a row: a track, its labels and a number box.
///
/// The track is measured in places. 0 to `places - 1` are the numbers, one step apart, and they lie on 0 to `span`
/// of it. With `last` one more place, `places`, stands at its right end; between `span` and that the knob jumps to
/// the nearer one. A drag, a key or a click on a label is `Action::Exact { id, place }`.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct TuneView {
    pub open: bool,
    pub places: usize,
    pub last: bool,
    pub span: f64,
    /// The place the knob stands at.
    pub at: usize,
    /// Every named stop and both ends of the numbers, from left to right. They are the labels under the track.
    pub stops: Vec<StopView>,
    /// What stands in the number box: "7500", "24 ms", "Own" at the last stop.
    pub text: String,
    /// "6000 to 12000 only", after a typed number was refused: it stands instead of the labels.
    pub refused: Option<String>,
    /// The mustard dot (`best`, not drawn while `off`) and the ring for what is in the game.
    pub marks: Marks,
    /// For a screen reader, the slider: "Draw distance, 7500, recommended 6000".
    pub said: String,
    /// The number picked, None at the last stop.
    pub value: Option<f64>,
    /// The ends of the numbers, and their step.
    pub min: f64,
    pub max: f64,
    pub step: f64,
    /// The name of the last stop, "Game's own".
    pub last_label: Option<String>,
    /// For a row too narrow for the figure of the picked choice, which then leaves the row: the row's foot line
    /// with the figure in it. Only with a value of one's own in the row and a figure to say.
    pub crowded: Option<Hint>,
}

impl TuneView {
    /// The highest place there is. Home and End go to 0 and here.
    pub fn end(&self) -> usize {
        self.places - usize::from(!self.last)
    }

    /// Where a place lies on the track, 0 to 1.
    pub fn share_of(&self, place: usize) -> f64 {
        if place >= self.places {
            1.0
        } else {
            self.span * place as f64 / (self.places - 1) as f64
        }
    }

    /// The place the knob jumps to from a point of the track, 0 to 1.
    pub fn place_at(&self, share: f64) -> usize {
        if self.last && share > (self.span + 1.0) / 2.0 {
            return self.places;
        }
        ((share / self.span).clamp(0.0, 1.0) * (self.places - 1) as f64).round() as usize
    }
}

/// A label under the track.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct StopView {
    pub place: usize,
    pub share: f64,
    pub label: String,
    /// It stands for a named choice. Where labels are too close, an unnamed one goes first.
    pub named: bool,
    /// A tick on the track.
    pub tick: bool,
    /// The knob stands here: the label is in INK.
    pub on: bool,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct OptionView {
    pub value: Val,
    pub label: String,
    /// A small word behind the label: "lowest", "highest".
    pub note: Option<String>,
    pub gain: Option<String>,
    /// The plate is on it. None of a row's choices may be picked.
    pub picked: bool,
    /// The mustard line under it.
    pub recommended: bool,
    /// Deadlock's own value: the small mark "stock".
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub stock: bool,
    /// The outline: this is in the game now, and something else is picked.
    pub in_game: bool,
    /// For a screen reader: "recommended", "in your game now", or both with a comma.
    pub described: String,
    pub hint: Hint,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct SizeView {
    /// Only while "Custom" is picked.
    pub shown: bool,
    pub width: String,
    pub height: String,
    /// "480 to 16384 only", after a typed number was refused.
    pub refused: Option<String>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct SliderView {
    /// How many steps there are, and the one it stands on, from 0.
    pub steps: usize,
    pub at: usize,
    /// The value beside it, "75%".
    pub text: String,
    pub marks: Marks,
    /// The value beside it is a box to type in: only with a pack that has finer steps than the four.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entry: Option<EntryView>,
}

/// The number box of a slider with steps. What is typed goes in as `Action::ExactTyped`.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct EntryView {
    /// "25 to 100 only", after a typed number was refused.
    pub refused: Option<String>,
    pub min: f64,
    pub max: f64,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct FovView {
    pub value: f64,
    pub min: f64,
    pub max: f64,
    pub step: f64,
    /// Where the knob stands, 0 to 1.
    pub share: f64,
    /// What stands in the box while nobody types in it.
    pub text: String,
    /// For a screen reader: "recommended 1.9 to 2.5".
    pub described: Option<String>,
    pub marks: Marks,
}

/// The two marks of a slider.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Default)]
pub struct Marks {
    /// What is recommended.
    pub best: Option<Best>,
    /// The ring for "in your game now", 0 to 1. None when nothing is known of the game or it is what is picked.
    pub ring: Option<f64>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Best {
    /// Where the dot stands, or where the line begins, 0 to 1.
    pub from: f64,
    /// Where the line ends: a recommended range. None: a dot.
    pub to: Option<f64>,
    /// The dot is not drawn because the knob stands on it.
    pub off: bool,
}

/// What the foot line says about the thing pointed at. The line shows `text` and `now` together. `may` is what can
/// stand in the place of `now` after a click: the foot keeps room for the longest of them, so the window does not
/// change its height while the mouse goes down the list.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Default)]
pub struct Hint {
    pub text: String,
    pub now: String,
    pub may: Vec<String>,
}

impl Hint {
    /// The line as shown.
    pub fn line(&self) -> String {
        format!("{}{}", self.text, self.now).trim().to_string()
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Default)]
pub struct Foot {
    /// What the foot line shows while nothing is pointed at: the marks that are on the screen and their meaning.
    pub legend: Vec<LegendKey>,
    /// Every line the foot can show on this tab as it is listed now. The foot is as high as the highest of them.
    pub room: Vec<String>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct LegendKey {
    pub marks: Vec<Mark>,
    /// "Recommended", "In your game now".
    pub text: String,
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Mark {
    /// The line under a recommended choice, or along a recommended range.
    Bar,
    /// The recommended dot on a slider.
    Dot,
    /// The outline around the choice that is in the game.
    Box,
    /// The ring on a slider for what is in the game.
    Ball,
}
