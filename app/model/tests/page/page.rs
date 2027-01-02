//! Drives the model like a person drove the page, and reads what is on the screen. The checks only talk to the
//! model through this file. Two halves:
//!
//! * rows, tabs and the foot line (thread M1), written against `View::tabs` and `View::rows`;
//! * heading, big button, title bar, links, text panels, installs and updates (thread M2), written against
//!   `View::main` and `flow::Act`. This half also plays the window: it tells the time, brings timers back when they
//!   are due and answers with the number the question had.

#[path = "../parity/as_page.rs"]
mod as_page;
use as_page::{about, as_page, shown};

use crate::pc::{self, Who};
use dlpack_model::action::Place;
use dlpack_model::flow::{self, Act, Block, Copied, Folder, GainView, Link, LinkPiece, Piece, Trend, text};
use dlpack_model::view::{
    Best, ChoiceView, Control, GroupTab, GroupsBar, Mark, Marks, Note, NoteKind, OptionView, RowKey, RowView,
    RowsPanel, SwitchView, TabView,
};
use dlpack_model::{Action, Effect, Group, Model, Pack, Panel, Picks, Side, State, Val, View};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

/// The voices' knob, as the tests read it off the drawer or the plates.
#[derive(Debug, PartialEq)]
pub struct SliderView {
    pub steps: usize,
    pub at: usize,
    pub text: String,
    pub marks: Marks,
    pub entry: Option<EntryView>,
}

#[derive(Debug, PartialEq)]
pub struct EntryView {
    pub refused: Option<String>,
    pub min: f64,
    pub max: f64,
}

/// The field of view's knob and box.
#[derive(Debug, PartialEq)]
pub struct FovView {
    pub value: f64,
    pub min: f64,
    pub max: f64,
    pub step: f64,
    pub share: f64,
    pub text: String,
    pub described: Option<String>,
    pub marks: Marks,
}

/// The model, and what a window keeps beside it: the time, the timers, and the numbers of the questions it asked.
pub struct Page {
    pub model: Model,
    /// Every effect since the start, oldest first.
    pub effects: Vec<Effect>,
    /// How many of them [`Page::asked`] has handed out.
    told: usize,
    /// The time, ms.
    now: u64,
    /// What the model wants back later, and when.
    timers: Vec<(u64, Act)>,
    /// The engine has said what the app is, and whether there are mods on this PC.
    introduced: bool,
    begun: bool,
    /// The number of the install, undo or removal that was asked for last.
    run: u64,
    /// The numbers of the questions about going back, oldest first.
    looks: Vec<u64>,
    /// What was put into the clipboard last.
    copied: Copied,
    /// The setup with the pack that was downloaded last, until the model takes it into use.
    arrived: Option<Value>,
}

// ---------------------------------------------------------------------------------------------- the rows: M1

impl Page {
    /// The window on this player's PC, as it is once everything was read.
    pub fn open(who: Who) -> Page {
        Page::with(pc::setup(who))
    }

    /// The same from the engine's JSON, see [`pc::setup`].
    pub fn with(setup: Value) -> Page {
        let mut page = Page::empty();
        page.load(setup);
        page
    }

    /// The window before anything was read.
    pub fn empty() -> Page {
        Page {
            model: Model::new(),
            effects: Vec::new(),
            told: 0,
            now: 0,
            timers: Vec::new(),
            introduced: false,
            begun: false,
            run: 0,
            looks: Vec::new(),
            copied: Copied::Details,
            arrived: None,
        }
    }

    pub fn load(&mut self, setup: Value) -> &mut Page {
        self.introduce(&setup);
        self.act(Action::Load {
            setup: Box::new(pc::typed(&setup)),
            picks: None,
        })
    }

    /// The setup is read after the app restarted into this version: `picks` were picked before.
    pub fn load_after_restart(&mut self, setup: Value, picks: Picks) -> &mut Page {
        self.introduce(&setup);
        self.act(Action::Load {
            setup: Box::new(pc::typed(&setup)),
            picks: Some(Box::new(picks)),
        })
    }

    /// The engine's word about the app itself comes before the first setup.
    fn introduce(&mut self, setup: &Value) {
        self.begun = true;
        self.flow(Act::Year(2026));
        if !self.introduced {
            self.about(json!({"version": setup["version"], "appNews": [], "updatedFrom": ""}));
        }
    }

    pub fn act(&mut self, action: Action) -> &mut Page {
        // every click and key says first that somebody uses the window
        if !matches!(action, Action::Load { .. } | Action::Pending(_) | Action::Flow(_)) {
            self.flow(Act::Touched);
        }
        self.apply(action)
    }

    fn apply(&mut self, action: Action) -> &mut Page {
        let mut effects = self.model.apply(Action::Flow(Act::Clock(self.now)));
        effects.extend(self.model.apply(action));
        for effect in effects {
            self.effects.push(effect.clone());
            match effect {
                Effect::After { ms, act } => self.timers.push((self.now + u64::from(ms), *act)),
                Effect::AwaitGame { run, seen } => {
                    self.run = run;
                    if seen {
                        // an install has just found the game running: no need to ask
                        self.flow(Act::GameRuns { run });
                    }
                }
                Effect::Install { run, .. } | Effect::Undo { run } | Effect::Remove { run, .. } => {
                    self.run = run
                }
                Effect::GoingBack { look } => self.looks.push(look),
                Effect::UsePack(update) => {
                    let setup = boxed(self.arrived.take());
                    self.flow(Act::Update {
                        update: *update,
                        setup,
                    });
                }
                Effect::Copy { what, .. } | Effect::Details { what, .. } => self.copied = what,
                _ => {}
            }
        }
        self
    }

    fn flow(&mut self, act: Act) -> &mut Page {
        self.apply(Action::Flow(act))
    }

    pub fn view(&self) -> View {
        self.model.view()
    }

    pub fn pack(&self) -> &Pack {
        &self.model.pack
    }

    /// The setup as picked.
    pub fn s(&self) -> &Picks {
        &self.model.s
    }

    /// The pick of a row as text: "4", "brighter", "off" for a mod that is a row of choices and not installed.
    pub fn val(&self, id: &str) -> String {
        self.pack()
            .value(self.s(), id)
            .map_or("undefined".into(), |v| v.to_string())
    }

    /// How many of the recommended things are different: the number the line under the heading shows for rows and mods.
    pub fn changes(&self) -> usize {
        let (p, s) = (self.pack(), self.s());
        p.changes(s).len() + p.off(s).len() + p.added(s).len()
    }

    // ---- clicks ----

    /// A click on a tab, which opens it or shuts it.
    pub fn click_tab(&mut self, panel: Panel) -> &mut Page {
        self.act(Action::Toggle(panel))
    }

    /// Opens a tab unless it is open already.
    pub fn tab(&mut self, panel: Panel) -> &mut Page {
        if panel == Panel::Full && self.open_panel() == Some(Panel::Plan) {
            // the tab is lit for the changes already: the switch leads to the whole list
            self.act(Action::Flow(Act::Link(Link::Only)));
        } else if self.open_panel() != Some(panel) {
            self.click_tab(panel);
        }
        self
    }

    /// The rows of the open tab that can be seen; on Graphics those of every part, one after the other.
    pub fn every_shown(&mut self) -> Vec<RowView> {
        let Some(parts) = self.panel().parts else {
            return self.panel().rows.into_iter().filter(|r| r.shown).collect();
        };
        let mut all = Vec::new();
        for tab in &parts.tabs {
            self.act(Action::Part(tab.part));
            all.extend(self.panel().rows.into_iter().filter(|r| r.shown));
        }
        let was = parts.tabs.iter().find(|t| t.open).expect("an open part");
        self.act(Action::Part(was.part));
        all
    }

    /// The Mods tab at one kind of mod.
    pub fn mods(&mut self, group: Group) -> &mut Page {
        self.tab(Panel::Mods).act(Action::Group(group))
    }

    pub fn pick(&mut self, id: &str, value: impl Into<Val>) -> &mut Page {
        self.act(Action::Pick {
            id: id.into(),
            value: value.into(),
        })
    }

    pub fn flip(&mut self, id: &str) -> &mut Page {
        self.act(Action::Flip(id.into()))
    }

    pub fn switch(&mut self, mod_name: &str) -> &mut Page {
        self.act(Action::Mod(mod_name.into()))
    }

    pub fn skin(&mut self, name: &str) -> &mut Page {
        self.act(Action::Skin(name.into()))
    }

    pub fn own(&mut self, id: &str) -> &mut Page {
        self.act(Action::Own(id.into()))
    }

    /// Types into the box of the field of view and presses Enter.
    pub fn type_fov(&mut self, text: &str) -> &mut Page {
        self.act(Action::FovTyped(text.into()))
    }

    /// Types into a box of the custom size, without leaving it.
    pub fn typing(&mut self, side: Side, text: &str) -> &mut Page {
        self.act(Action::Size {
            side,
            text: text.into(),
        })
    }

    /// Picks "Custom", types both numbers and presses Enter in each box.
    pub fn type_size(&mut self, width: &str, height: &str) -> &mut Page {
        self.pick("res", "custom");
        for (side, text) in [(Side::Width, width), (Side::Height, height)] {
            self.typing(side, text).act(Action::SizeDone(side));
        }
        self
    }

    // ---- what is on the screen ----

    pub fn open_panel(&self) -> Option<Panel> {
        self.model.ui.open
    }

    pub fn tab_view(&self, panel: Panel) -> TabView {
        let view = self.view();
        let found = view.tabs.iter().find(|t| t.panel == panel).cloned();
        found.unwrap_or_else(|| panic!("no tab {panel:?}"))
    }

    /// The tabs with a dot in the accent, by their labels.
    pub fn fresh_tabs(&self) -> Vec<String> {
        let view = self.view();
        view.tabs
            .iter()
            .filter(|t| t.fresh)
            .map(|t| t.label.clone())
            .collect()
    }

    /// The tabs with a white dot.
    pub fn mine_tabs(&self) -> Vec<String> {
        let view = self.view();
        view.tabs
            .iter()
            .filter(|t| t.mine)
            .map(|t| t.label.clone())
            .collect()
    }

    pub fn panel(&self) -> RowsPanel {
        self.view()
            .rows
            .unwrap_or_else(|| panic!("no tab with rows is open, but {:?}", self.open_panel()))
    }

    pub fn groups(&self) -> GroupsBar {
        self.panel().groups.expect("the kinds of mod")
    }

    pub fn group_tab(&self, group: Group) -> GroupTab {
        let found = self.groups().tabs.into_iter().find(|t| t.group == group);
        found.unwrap_or_else(|| panic!("no kind {group:?}"))
    }

    pub fn try_row(&self, key: &RowKey) -> Option<RowView> {
        self.panel().rows.into_iter().find(|r| &r.key == key)
    }

    pub fn row_at(&self, key: RowKey) -> RowView {
        self.try_row(&key).unwrap_or_else(|| {
            let all: Vec<RowKey> = self.panel().rows.into_iter().map(|r| r.key).collect();
            panic!("no row {key:?} among {all:?}")
        })
    }

    /// The row of a setting.
    pub fn row(&self, id: &str) -> RowView {
        self.row_at(RowKey::Setting(id.into()))
    }

    /// The row of a mod that is a switch.
    pub fn mod_row(&self, name: &str) -> RowView {
        self.row_at(RowKey::Mod(name.into()))
    }

    /// The names of the rows that can be seen, from the top down.
    pub fn seen(&self) -> Vec<String> {
        let rows = self.panel().rows;
        rows.into_iter().filter(|r| r.shown).map(|r| r.name).collect()
    }

    pub fn choices(&self, id: &str) -> ChoiceView {
        match self.row(id).control {
            Control::Choice(c) => c,
            other => panic!("{id} is no row of choices but {other:?}"),
        }
    }

    pub fn option(&self, id: &str, value: impl Into<Val>) -> OptionView {
        let value = value.into();
        let found = self
            .choices(id)
            .options
            .into_iter()
            .find(|o| o.value.same(&value));
        found.unwrap_or_else(|| panic!("{id} has no choice {value}"))
    }

    /// The voices as one knob: the drawer's track, or the four plates of a pack without finer steps.
    pub fn slider(&self, id: &str) -> SliderView {
        let c = self.choices(id);
        match c.tune {
            Some(t) => SliderView {
                steps: t.places,
                at: t.at,
                text: t.text,
                marks: t.marks,
                entry: Some(EntryView {
                    refused: t.refused,
                    min: t.min,
                    max: t.max,
                }),
            },
            // four plates say on themselves what a knob's marks said
            None => {
                let last = c.options.len() as f64 - 1.0;
                let share = |i: usize| i as f64 / last;
                let at = c.options.iter().position(|o| o.picked).unwrap_or(0);
                let best = c.options.iter().position(|o| o.recommended).map(|i| Best {
                    from: share(i),
                    to: None,
                    off: i == at,
                });
                SliderView {
                    steps: c.options.len(),
                    at,
                    text: c.options.get(at).map_or(String::new(), |o| o.label.clone()),
                    marks: Marks {
                        best,
                        ring: c.options.iter().position(|o| o.in_game).map(share),
                    },
                    entry: None,
                }
            }
        }
    }

    /// The field of view: the knob and the box of its drawer.
    pub fn fov(&self) -> FovView {
        let t = self.choices("fov").tune.expect("the drawer of the field of view");
        FovView {
            value: t.value.unwrap_or(f64::NAN),
            min: t.min,
            max: t.max,
            step: t.step,
            share: t.at as f64 / (t.places - 1) as f64,
            text: t.text,
            described: t
                .said
                .split_once(", recommended ")
                .map(|x| format!("recommended {}", x.1)),
            marks: t.marks,
        }
    }

    /// What the foot line shows while nothing is pointed at: "Recommended", "Recommended, In your game now", "".
    pub fn legend(&self) -> String {
        let keys = self.panel().foot.legend;
        keys.iter()
            .map(|k| k.text.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    }

    pub fn legend_marks(&self) -> Vec<Vec<Mark>> {
        self.panel().foot.legend.into_iter().map(|k| k.marks).collect()
    }

    /// Whether the foot keeps room for this line on the tab that is open.
    pub fn has_room_for(&self, line: &str) -> bool {
        self.panel().foot.room.iter().any(|l| l.trim() == line)
    }
}

/// Whose figures these are, for a pack that doesn't say: the line under a total.
pub const SOURCE: &str = "From CompLock's tests and our estimate for the settings, not measured on this PC";

/// What the full list says behind "FPS": the total, "+52%", and the line under it.
pub fn against(total: &str) -> String {
    format!("About {total} compared with no pack | {SOURCE}")
}

pub fn switch(row: &RowView) -> SwitchView {
    match &row.control {
        Control::Switch(s) => s.clone(),
        other => panic!("{} is no switch but {other:?}", row.name),
    }
}

/// Whether the switch of the row is on.
pub fn on(row: &RowView) -> bool {
    switch(row).on
}

/// The small words behind the name, "" for none, with a comma between two. "stock" is not one of them:
/// the old page had no such mark, and tests/stock.rs holds it.
pub fn words(row: &RowView) -> String {
    row.notes
        .iter()
        .filter(|n| n.kind != NoteKind::Stock)
        .map(|n| n.text.as_str())
        .collect::<Vec<_>>()
        .join(", ")
}

pub fn note(row: &RowView, kind: NoteKind) -> Option<Note> {
    row.notes.iter().find(|n| n.kind == kind).cloned()
}

/// The foot line while the row is pointed at.
pub fn hint(row: &RowView) -> String {
    row.hint.line()
}

// ------------------------------------------------------------------- the states, the panels of text: M2

/// The engine's JSON as the type of the model.
fn read<T: DeserializeOwned>(answer: Value) -> T {
    serde_json::from_value(answer.clone()).unwrap_or_else(|e| panic!("{e}: {answer}"))
}

fn boxed<T: DeserializeOwned>(answer: Option<Value>) -> Option<Box<T>> {
    answer.map(|a| Box::new(read(a)))
}

/// The links among these pieces, from left to right.
fn links(pieces: &[Piece]) -> Vec<LinkPiece> {
    let inside = |p: &Piece| match p {
        Piece::Link(l) => vec![l.clone()],
        Piece::One(l) | Piece::Line(l) => links(l),
        Piece::Chip(c) => links(&c.pieces),
        _ => Vec::new(),
    };
    pieces.iter().flat_map(inside).collect()
}

fn labels(links: Vec<LinkPiece>) -> Vec<String> {
    links.into_iter().map(|l| l.label).collect()
}

/// The words of a label's text without its links, with " | " between lines and between pairs that stand side by side.
fn words_of(pieces: &[Piece]) -> String {
    fn walk(pieces: &[Piece], out: &mut Vec<String>) {
        for p in pieces {
            match p {
                Piece::Link(_) => {}
                Piece::One(l) => walk(l, out),
                Piece::Chip(c) => {
                    out.push(text::plain(&c.pieces));
                    out.push(String::new());
                }
                Piece::Line(l) => {
                    out.push(String::new());
                    walk(l, out);
                    out.push(String::new());
                }
                Piece::Day(t) => out.extend([t.clone(), String::new()]),
                Piece::Break => out.push(String::new()),
                other => {
                    let words = text::plain(std::slice::from_ref(other));
                    match out.last_mut() {
                        Some(line) => line.push_str(&words),
                        None => out.push(words),
                    }
                }
            }
        }
    }
    let mut lines = Vec::new();
    walk(pieces, &mut lines);
    let lines: Vec<&str> = lines.iter().map(|l| l.trim()).filter(|l| !l.is_empty()).collect();
    lines.join(" | ")
}

fn line(label: &str, words: String) -> String {
    match (label, words.as_str()) {
        ("", _) => words,
        (_, "") => label.to_string(),
        _ => format!("{label}: {words}"),
    }
}

/// What the engine or Windows says to the window. The JSON is what the shell sends today.
#[derive(Debug, Clone)]
pub enum Hear {
    /// The search for updates (`Update` in update.rs), at this time of day: {"state": "current"}, "12:41".
    Update(Value, &'static str),
    /// The first download (`Fetch` in fetch.rs): {"state": "getting", "share": 0.5, "pending": [...], "size": 1}.
    /// With "view" and "ready" comes the setup that can be read then.
    Fetch(Value, Option<Value>),
    /// A step of an install, an undo or a removal: {"name", "share", "left"}.
    Step(Value),
    /// The install ended (`Reply` in run.rs), and the setup read afterwards.
    Installed(Value, Option<Value>),
    /// The undo or the removal ended, and the setup read afterwards.
    WentBack(Value, Option<Value>),
    /// What can be undone, removed and cleaned up (`GoingBack` in back.rs), None when it could not be read.
    GoingBack(Option<Value>),
    /// The old backups are deleted (`Cleaned` in back.rs).
    Cleaned(Value),
    /// Whether Deadlock runs: the answer to the question before every install, undo and removal, and later the news
    /// that it was closed.
    Game(bool),
    /// Steam's check was started, or why it was not.
    Steam(Result<(), &'static str>),
    /// The folder window: a game was found there (with its setup), nothing was picked, or why it is not the game's.
    Folder(Result<Option<Value>, &'static str>),
    /// Whether the app is in the Start menu ("in", "out"), None where the app has no say in it.
    StartMenu(Option<&'static str>),
    /// Windows did not allow the change of the Start menu.
    StartMenuDenied,
    /// The text is in the clipboard now, or Windows did not allow it.
    Copied(bool),
}

/// What the window asked the engine for.
#[derive(Debug, Clone, PartialEq)]
pub enum Ask {
    Install(Box<Picks>),
    Undo,
    /// true: the player's own mods stay.
    Remove(bool),
    Clean(Vec<String>),
    /// Look for updates.
    Check,
    /// Go on with the first download.
    Fetch,
    /// Start the downloaded app with these picks.
    Restart(Box<Picks>),
    /// Picks that are not in the game yet, for the next start. None: there are none any more.
    Keep(Option<Value>),
    /// "backup" or "log".
    Open(&'static str),
    GoingBack,
    SteamCheck,
    ChooseFolder,
    StartMenu(bool),
    /// Does Deadlock run, and say when it is closed.
    WaitForGame,
    StopWaiting,
    /// Put the text into the clipboard.
    Copy(String),
    /// "Copy details": the engine adds what a helper needs to these words of the window.
    Details(String),
    /// Read the clipboard.
    Paste,
    /// The changelog of this version was shown.
    Seen,
    Close,
}

/// The figure on the finished screen.
#[derive(Debug, Clone, PartialEq)]
pub struct Figure {
    /// "+49%", "−3%", or the words in its place.
    pub number: String,
    /// The words under it: "FPS from this install", "Slowest moments +8%".
    pub words: Vec<String>,
    pub bars: Vec<Bar>,
    /// "and 3 more", "" when all are listed.
    pub more: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Bar {
    pub name: String,
    /// "new", "on", "off", "updated", "from 1.8 to 2.4", "changed", or "".
    pub word: String,
    /// "+7.9%", "about +15%", or "" for something without a figure.
    pub gain: String,
}

impl Page {
    pub fn state(&self) -> State {
        self.view().main.state
    }

    pub fn heading(&self) -> String {
        self.view().main.heading
    }

    /// The line under the heading as it is read, links included: "The install then starts by itself. Install later".
    pub fn sub(&self) -> String {
        text::plain(&self.view().main.sub).trim().to_string()
    }

    pub fn sub_links(&self) -> Vec<String> {
        labels(links(&self.view().main.sub))
    }

    /// The word or the share on the big button: "Install", "42%". "" without a button.
    pub fn button(&self) -> String {
        let button = self.view().main.button;
        if button.hidden {
            String::new()
        } else {
            button.label
        }
    }

    /// How far the big button is filled, 0 to 1. None when it is a plain button.
    pub fn filled(&self) -> Option<f64> {
        self.view().main.button.share
    }

    /// Something is waited for: the button is grey and nobody knows how long it takes, or the last mods come in.
    pub fn waiting(&self) -> bool {
        self.view().main.waits
    }

    /// The FPS of what is picked, at the right of the line under the heading: "about +49% FPS". None: not there.
    pub fn total(&self) -> Option<String> {
        Some(text::plain(&self.view().main.total)).filter(|t| !t.is_empty())
    }

    /// What the title bar shows about updates: nothing while it is hidden or once the line has faded.
    fn bar_pieces(&self) -> Vec<Piece> {
        let title = self.view().main.title;
        if title.hidden || title.bye {
            Vec::new()
        } else {
            title.line
        }
    }

    /// The title bar's line about updates, "" for nothing.
    pub fn bar(&self) -> String {
        text::plain(&self.bar_pieces())
    }

    pub fn bar_links(&self) -> Vec<String> {
        labels(links(&self.bar_pieces()))
    }

    /// Whether the row of tabs is there.
    pub fn tabs_shown(&self) -> bool {
        self.view().main.tabs
    }

    /// What stands in the open panel of text. Nothing without one.
    /// The blocks of the open panel as the page had them (`parity/as_page.rs`): these are the page's checks.
    fn blocks(&self) -> Vec<Block> {
        let mut main = json!({ "panel": shown(&self.model).view().main.panel });
        as_page(&mut main, &|name| about(&self.model, name));
        match main.pointer("/panel/blocks") {
            Some(blocks) => serde_json::from_value(blocks.clone()).expect("blocks"),
            None => Vec::new(),
        }
    }

    /// An open panel of text as lines, "label: text" where a line has a label. Links are not among the words.
    pub fn lines(&self) -> Vec<String> {
        let mut out = Vec::new();
        for block in self.blocks() {
            match block {
                Block::Lead { text, .. } | Block::Item(text) => out.push(text),
                Block::Say(say) => out.push(line(&say.name, words_of(&say.body))),
                Block::News(news) => {
                    out.push(format!("{} {}", news.name, news.version));
                    out.extend(news.lines);
                }
                Block::Facts { parts, .. } => out.extend(parts.iter().map(|p| words_of(p))),
                Block::Gain(gain) => out.extend(gain_lines(&gain)),
                Block::Switch(row) => out.push(format!("{} {}", row.label, row.note)),
                Block::Mine(_) | Block::Risk(_) => unreachable!("not in the page's form"),
                Block::Log { rows, .. } => {
                    let name = |r: &flow::Say| format!("{} {}", r.name, r.mark.as_deref().unwrap_or(""));
                    out.extend(rows.iter().map(|r| line(name(r).trim(), words_of(&r.body))));
                }
            }
        }
        out.retain(|l| !l.is_empty());
        out
    }

    /// The text behind a label of the open panel: `says("To the backup")` is "Abrams skin". None: no such label.
    /// Several lines or pairs behind one label are joined by " | ". Links are left out, see [`Page::panel_links`].
    pub fn says(&self, label: &str) -> Option<String> {
        self.blocks().iter().find_map(|block| match block {
            Block::Say(say) if say.name == label => Some(words_of(&say.body)),
            _ => None,
        })
    }

    fn panel_link_pieces(&self) -> Vec<LinkPiece> {
        let of = |block: Block| match block {
            Block::Lead { link, .. } => link.into_iter().collect(),
            Block::Say(say) => links(&say.body),
            Block::Facts { parts, .. } => parts.iter().flat_map(|p| links(p)).collect(),
            Block::Log { rows, more, .. } => rows
                .iter()
                .flat_map(|r| links(&r.body))
                .chain(more)
                .collect::<Vec<_>>(),
            _ => Vec::new(),
        };
        self.blocks().into_iter().flat_map(of).collect()
    }

    pub fn panel_links(&self) -> Vec<String> {
        labels(self.panel_link_pieces())
    }

    fn gain(&self) -> Option<GainView> {
        self.blocks().into_iter().find_map(|block| match block {
            Block::Gain(gain) => Some(gain),
            _ => None,
        })
    }

    pub fn figure(&self) -> Option<Figure> {
        let gain = self.gain()?;
        let bar = |b: &flow::BarView| Bar {
            name: b.name.clone(),
            word: b.word.clone().unwrap_or_default(),
            gain: b.figure.clone().unwrap_or_default(),
        };
        Some(Figure {
            number: big(&gain),
            words: words_of(&gain.words)
                .split(" | ")
                .filter(|w| !w.is_empty())
                .map(str::to_string)
                .collect(),
            bars: gain.bars.iter().map(bar).collect(),
            more: gain.more.unwrap_or_default(),
        })
    }

    /// The small line on the finished screen: what the pack gives in all, "" where it says nothing.
    pub fn in_all(&self) -> String {
        let facts = self.blocks().into_iter().find_map(|block| match block {
            Block::Facts { parts, end: false } => Some(parts),
            _ => None,
        });
        let all: Vec<String> = facts.unwrap_or_default().iter().map(|p| words_of(p)).collect();
        all.into_iter()
            .find(|text| text.contains("compared with no pack") || text.contains("without the pack"))
            .unwrap_or_default()
    }

    /// A click on the big button.
    pub fn go(&mut self) -> &mut Page {
        self.flow(Act::Touched).flow(Act::Go)
    }

    /// A click on the link with these words, under the heading, in the panel or in the title bar. Panics without one.
    pub fn press(&mut self, words: &str) -> &mut Page {
        let mut all = links(&self.view().main.sub);
        all.extend(self.panel_link_pieces());
        all.extend(links(&self.bar_pieces()));
        let Some(link) = all.iter().find(|l| l.label == words) else {
            panic!(
                "no link {words:?} among {:?}, state {:?}",
                labels(all),
                self.state()
            );
        };
        let act = link.act;
        self.flow(Act::Touched).flow(Act::Link(act))
    }

    /// A click on the round arrow.
    pub fn press_arrow(&mut self) -> &mut Page {
        self.flow(Act::Touched).flow(Act::Check)
    }

    /// The title "Deadlock Pack", which opens and shuts the panel about versions.
    pub fn press_title(&mut self) -> &mut Page {
        self.click_tab(Panel::About)
    }

    pub fn escape(&mut self) -> &mut Page {
        self.flow(Act::Touched).flow(Act::Escape)
    }

    /// Text comes from the clipboard, by Ctrl+V or after "Paste setup". None: Windows does not let the app read it.
    pub fn paste(&mut self, text: Option<&str>) -> &mut Page {
        self.flow(Act::Paste(text.map(str::to_string)))
    }

    pub fn hear(&mut self, news: Hear) -> &mut Page {
        let run = self.run;
        let act = match news {
            Hear::Update(mut update, at) => {
                assert_ne!(
                    update["state"], "pack",
                    "a new pack comes with its setup: arrives()"
                );
                update["at"] = json!(at);
                Act::Update {
                    update: read(update),
                    setup: None,
                }
            }
            Hear::Fetch(event, setup) => {
                if !self.begun {
                    self.begun = true;
                    self.flow(Act::Empty);
                }
                Act::Fetched {
                    event: read(event),
                    setup: boxed(setup),
                }
            }
            Hear::Step(step) => Act::Step {
                run,
                step: read(step),
            },
            Hear::Installed(mut reply, setup) => {
                // the window looks whether there still are mods
                if reply["refetch"] == true {
                    reply["lost"] = json!(true);
                }
                Act::Installed {
                    run,
                    reply: Box::new(read(reply)),
                    setup: boxed(setup),
                }
            }
            Hear::WentBack(reply, setup) => Act::WentBack {
                run,
                reply: Box::new(read(reply)),
                setup: boxed(setup),
            },
            Hear::GoingBack(back) => Act::Back {
                look: self.looks.last().copied().unwrap_or(0),
                back: boxed(back),
            },
            Hear::Cleaned(cleaned) => Act::Cleaned(read(cleaned)),
            Hear::Game(true) => Act::GameRuns { run },
            Hear::Game(false) => Act::GameClosed { run, closed: true },
            Hear::Steam(answer) => Act::SteamChecked(answer.err().unwrap_or("").to_string()),
            Hear::Folder(Ok(None)) => Act::Folder(Folder::None),
            Hear::Folder(Ok(Some(setup))) => Act::Folder(Folder::Read(Box::new(read(setup)))),
            Hear::Folder(Err(why)) => Act::Folder(Folder::Wrong(why.to_string())),
            Hear::StartMenu(state) => Act::StartMenu {
                state: state.map(str::to_string),
                refused: false,
            },
            Hear::StartMenuDenied => Act::StartMenu {
                state: self.model.flow.world.start_menu.clone(),
                refused: true,
            },
            Hear::Copied(ok) => Act::Copied {
                what: self.copied,
                ok,
            },
        };
        self.flow(act)
    }

    /// Time goes by, and every timer that runs out comes back to the model when it is due.
    pub fn wait(&mut self, ms: u64) -> &mut Page {
        let end = self.now + ms;
        while let Some(next) = (0..self.timers.len()).min_by_key(|i| self.timers[*i].0) {
            if self.timers[next].0 > end {
                break;
            }
            let (due, act) = self.timers.remove(next);
            self.now = due;
            self.flow(act);
        }
        self.now = end;
        self.flow(Act::Clock(end))
    }

    /// What the window asked the engine for since the last call, oldest first.
    pub fn asked(&mut self) -> Vec<Ask> {
        let new = self.effects[self.told..].to_vec();
        self.told = self.effects.len();
        let ask = |effect| {
            Some(match effect {
                Effect::Install { picks, .. } => Ask::Install(picks),
                Effect::Undo { .. } => Ask::Undo,
                Effect::Remove { own, .. } => Ask::Remove(own),
                Effect::Clean(names) => Ask::Clean(names),
                Effect::Check { .. } => Ask::Check,
                Effect::Fetch => Ask::Fetch,
                // only the versions panel of a window in two languages asks for it
                Effect::Language(_) => return None,
                Effect::Restart(picks) => Ask::Restart(picks),
                Effect::Keep(picks) => Ask::Keep(picks),
                Effect::Open(Place::Backup) => Ask::Open("backup"),
                Effect::Open(Place::Log) => Ask::Open("log"),
                Effect::GoingBack { .. } => Ask::GoingBack,
                Effect::SteamCheck => Ask::SteamCheck,
                Effect::ChooseFolder => Ask::ChooseFolder,
                Effect::SetStartMenu(on) => Ask::StartMenu(on),
                Effect::AwaitGame { .. } => Ask::WaitForGame,
                Effect::StopWaiting { .. } => Ask::StopWaiting,
                Effect::Copy { text, .. } => Ask::Copy(text),
                Effect::Details { said, .. } => Ask::Details(said),
                Effect::ReadClipboard => Ask::Paste,
                Effect::Seen => Ask::Seen,
                Effect::Close => Ask::Close,
                Effect::Changed
                | Effect::Screens
                | Effect::FocusRow(_)
                | Effect::FocusSize
                | Effect::After { .. }
                | Effect::Cue(_)
                | Effect::UsePack(_)
                | Effect::Focus(_)
                | Effect::KeepName { .. } => return None,
            })
        };
        new.into_iter().filter_map(ask).collect()
    }

    /// Presses Install with the game closed, and lets the engine report that it worked. `after`: the setup that is
    /// read then. The finished screen is up afterwards.
    pub fn install(&mut self, after: Value, reply: Value) -> &mut Page {
        self.go()
            .hear(Hear::Game(false))
            .hear(Hear::Installed(reply, Some(after)))
            .wait(1000)
    }

    // ---- rarer things, each used by one or two sets ----

    /// What the engine says about the app itself before the setup is read (`About` in desktop.rs):
    /// {"version", "appNews": [[version, lines, day], ...], "updatedFrom": "" or the version before an update}.
    pub fn about(&mut self, about: Value) -> &mut Page {
        self.introduced = true;
        self.flow(Act::About(read(about)))
    }

    /// The app's own version and changelog, [version, [line, line], day] each, newest first.
    pub fn about_app(&mut self, version: &str, news: Value) -> &mut Page {
        self.about(json!({"version": version, "appNews": news, "updatedFrom": ""}))
    }

    /// A newer pack was downloaded while the window is open: `setup` has it, what was picked stays. The title bar and
    /// the panel hear of it at this time of day. The model takes it into use at once, or a moment after the install,
    /// undo or removal that runs: the setup is then what is read at that time.
    pub fn arrives(&mut self, setup: Value, at: &'static str) -> &mut Page {
        let update = json!({"state": "pack", "what": "pack", "version": setup["pack"], "at": at});
        self.arrived = Some(setup);
        self.flow(Act::PackCame(read(update)))
    }

    /// The pack on this PC could not be read at the start, so there is no setup at all. `why` is the engine's.
    pub fn cannot_read(&mut self, why: &str) -> &mut Page {
        self.flow(Act::Unreadable(why.to_string()))
    }

    /// A key or a mouse button is pressed somewhere in the window, without any other effect: somebody uses it.
    pub fn touch(&mut self) -> &mut Page {
        self.flow(Act::Touched)
    }

    /// [`Hear::GoingBack`] as the answer to the nth [`Ask::GoingBack`] since the start, counted from 1. The engine
    /// compares files for it, so an earlier question can be answered after a later one.
    pub fn hear_look(&mut self, nth: usize, way: Option<Value>) -> &mut Page {
        let look = *self
            .looks
            .get(nth - 1)
            .unwrap_or_else(|| panic!("only {} questions", self.looks.len()));
        self.flow(Act::Back {
            look,
            back: boxed(way),
        })
    }

    /// The switch "Keep your own mods" in the question before a removal. None: the question has no such switch.
    pub fn keeps_own_mods(&self) -> Option<bool> {
        self.blocks().iter().find_map(|block| match block {
            Block::Switch(row) if row.act == Link::Own => Some(row.on),
            _ => None,
        })
    }

    /// A click on that switch.
    pub fn switch_own_mods(&mut self) -> &mut Page {
        assert!(self.keeps_own_mods().is_some(), "no switch for the own mods");
        self.flow(Act::Touched).flow(Act::Link(Link::Own))
    }

    /// The news with a version in the open panel, from the top down: "What's new" and the versions behind the title.
    pub fn entries(&self) -> Vec<Entry> {
        let of = |block: Block| match block {
            Block::News(n) => vec![Entry {
                name: n.name,
                version: n.version,
                new: n.new,
                lines: n.lines,
            }],
            Block::Log { rows, .. } => {
                let entry = |r: flow::Say| Entry {
                    lines: words_of(&r.body).split(" | ").map(str::to_string).collect(),
                    name: r.name,
                    version: r.mark.unwrap_or_default(),
                    new: false,
                };
                rows.into_iter().map(entry).collect()
            }
            _ => Vec::new(),
        };
        self.blocks().into_iter().flat_map(of).collect()
    }

    /// The foot line of an open panel of text, "" for none.
    pub fn text_foot(&self) -> String {
        self.view().main.hint
    }

    /// Whether the figure on the finished screen is something this install has added, shown in the accent. A loss, and a
    /// total that stayed as it was, are not.
    pub fn figure_adds(&self) -> bool {
        self.gain().expect("a figure").trend == Trend::More
    }

    /// How long each bar on the finished screen is, 0 to 1 of the room for it. None: a line without a bar.
    pub fn bar_lengths(&self) -> Vec<Option<f64>> {
        self.gain()
            .expect("a figure")
            .bars
            .iter()
            .map(|b| b.share)
            .collect()
    }

    /// The engine's JSON once everything that is picked now was installed: `setup` with these picks in it.
    pub fn installed(&self, setup: Value) -> Value {
        let mut s = self.s().clone();
        s.now = self.pack().label(&s, "res");
        let (width, height) = s.now.split_once('×').expect("a size");
        let (width, height) = (width.to_string(), height.to_string());
        s.set("cw", width);
        s.set("ch", height);
        s.set("res", "keep");
        s.fresh = false;
        s.dropped = None;
        s.skins.retain(|_, kept| *kept);
        let own = setup["skins"].as_array().cloned().unwrap_or_default().into_iter();
        let own: Vec<Value> = own
            .filter(|k| s.skins.contains_key(k["name"].as_str().unwrap_or_default()))
            .collect();
        let fields = json!({"now": s.now, "choices": s, "skins": own, "packInGame": setup["pack"],
            "newer": false, "whatsNew": []});
        pc::with(setup, fields)
    }
}

/// A piece of news with a version: a mod that changed, or a version of the app or the pack.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    /// "HUD++", "App", "Pack".
    pub name: String,
    /// "v4", "6.5.0-beta.9".
    pub version: String,
    /// Marked "New": the player's pack did not have this mod.
    pub new: bool,
    pub lines: Vec<String>,
}

/// The figure with its sign, or what stands in its place.
fn big(gain: &GainView) -> String {
    if gain.figure.is_empty() {
        words_of(&gain.beside)
    } else {
        format!("{}{}%", gain.sign, gain.figure)
    }
}

fn gain_lines(gain: &GainView) -> Vec<String> {
    let mut out = vec![big(gain), words_of(&gain.words)];
    for bar in &gain.bars {
        let parts = [Some(bar.name.clone()), bar.word.clone(), bar.figure.clone()];
        out.push(parts.into_iter().flatten().collect::<Vec<_>>().join(" "));
    }
    out.extend(gain.more.clone());
    out.push(gain.source.clone());
    out
}
