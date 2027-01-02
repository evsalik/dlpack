//! The window itself: it owns the desk, draws the desk's view and hands in what the player does. No logic
//! is in here. The title bar and the tabs are drawn here, everything else by the screens (`screens.rs`).

use std::cell::Cell;
use std::collections::BTreeMap;
use std::io::Write;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use dlpack_engine::{Ask, Desk, Engine, marks};
use dlpack_kit::gpui::{
    self, App, ClipboardItem, ClipboardKind, Context, DisplayId, ElementId, KeyDownEvent, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, Render, ScrollDelta, ScrollEvent, Task, WeakEntity, Window,
    canvas, div, prelude::*, px, size,
};
use dlpack_kit::motion::LEAVE_PANEL_MS;
use dlpack_kit::{
    BASE, Dot, Key, Kit, MID, PANEL, Place, Tab, Tabs, Touch, Unheard, col, rings_watched, root, tall, z,
    zoom,
};
use dlpack_lists::{PasteAnywhere, clipboard_text};
use dlpack_model::action::{Cue, Focus};
use dlpack_model::flow::{Act, State};
use dlpack_model::view::{Panel, TabView};
use dlpack_model::{Action, GraphicsPart, Group, View};
use dlpack_pictures::Album;
use dlpack_text::{BAR_EDGE, BAR_WIDTH, THUMB, THUMB_HOVER, WHEEL_LINE};

use crate::args::{Args, Step};
use crate::pipe::{self, Heard, In, Out, Pace, Pipe, Said, Seen, Waiting};
use crate::screen::{Coming, Send};
use crate::screens::{Screens, open_panel};
use crate::scroll::{Scrolled, room};
use crate::timing::Timing;
use crate::title::{self, Title};
use crate::{WIDTH, open, picker, win};
use dlpack_shell::window::Moved;

const TITLE: f32 = title::HEIGHT;
const PAD: f32 = 28.0;
/// Between the head and the tabs.
const ABOVE_TABS: f32 = 14.0;
const TABS: f32 = 48.0;
const TABS_ID: &str = "tabs";
/// Under the tabs while no panel is open.
const UNDER_TABS: f32 = 8.0;
/// Between the head and a panel when no tabs are there.
const APART: f32 = 24.0;
/// Under the head when nothing else is there.
const UNDER_HEAD: f32 = 28.0;
/// The window is never lower than this, as in app 1.3.x.
const LEAST: f32 = 120.0;

pub struct Frame {
    /// None: one fixed view is drawn (`--view`).
    desk: Option<Desk>,
    /// A model that answers in the desk's place, for tests of what a key does.
    #[cfg(test)]
    pub(crate) played: Option<dlpack_model::Model>,
    view: Rc<View>,
    screens: Screens,
    title: Title,
    send: Send,
    /// What the screens are asked at the next picture.
    asks: Vec<Ask>,
    /// Wakes the desk when its next timer is due.
    due: Option<Task<()>>,
    stopped_clock: bool,
    views: Option<PathBuf>,
    /// `--timing`.
    timing: Option<Timing>,
    at: Option<(i32, i32)>,
    opened: bool,
    touched: bool,
    /// The panel of the last picture, and the side the one before it lay on if both have a tab.
    shown: Option<Panel>,
    side: Option<f32>,
    /// Windows' name for the window, once it is open.
    hwnd: win::Handle,
    edge: win::Edge,
    /// Where the player had the window before it was moved up to fit on the screen.
    home: Rc<Cell<Moved>>,
    /// The size last asked for, in the screen's pixels: asked once.
    asked: Option<(i32, i32)>,
    /// How far the panel is scrolled, on a screen too low for all of it.
    scroll: Scrolled,
    /// `--test`: the lines that come in from outside and the answers they wait for.
    pipe: Option<Pipe>,
    /// The stop in the panel whose focus ring the panel was last moved for.
    ringed: Option<Key>,
    /// What the last picture was, to see the height jump.
    before: Option<Before>,
    /// The panel of the last picture, and one that was shut, with the time it was.
    on_screen: Option<OnScreen>,
    pub(crate) leaving: Option<(OnScreen, f64)>,
}

/// What a picture was of. A height that is another one than the last picture's glides, if this is another
/// picture or nothing rolls that would account for it.
struct Before {
    /// The window's height by what is drawn, as far as its screen has room.
    height: f32,
    what: (Option<Panel>, State, Option<Group>, Option<GraphicsPart>),
    /// The monitor and its scale: on another one everything is at once where it belongs.
    place: (Option<DisplayId>, u32),
}

/// A panel as it was drawn: what it takes to draw it once more.
#[derive(Clone)]
pub(crate) struct OnScreen {
    panel: Panel,
    view: Rc<View>,
    /// Its place in the window and how high it is seen.
    top: f32,
    shown: f32,
    /// How far it was scrolled.
    at: f32,
}

impl Frame {
    /// With an engine, the reading of this PC starts at once. The window opens when it is read.
    pub fn new(args: Args, engine: Option<Arc<Engine>>, view: View, cx: &mut Context<Frame>) -> Frame {
        let desk = engine.map(|engine| {
            let (wake, woken) = async_channel::unbounded::<()>();
            cx.spawn(async move |frame, cx| {
                while woken.recv().await.is_ok() {
                    while woken.try_recv().is_ok() {}
                    if frame.update(cx, |frame, cx| frame.poll(cx)).is_err() {
                        break;
                    }
                }
            })
            .detach();
            // the kit's clock, so that a picture of one moment is one moment for both
            let kit = Kit::of(cx);
            Desk::with_clock(
                engine,
                move || {
                    let _ = wake.try_send(());
                },
                move || kit.now() as u64,
            )
        });
        if let Some(desk) = &desk {
            let pictures = desk.pictures();
            Album::install(cx, Arc::new(move |row, choice| pictures.read(row, choice)));
        }
        let pipe = args.test.then(|| {
            let heard = pipe::listen();
            cx.spawn(async move |frame, cx| {
                while let Ok(heard) = heard.recv().await {
                    if frame.update(cx, |frame, cx| frame.heard(heard, cx)).is_err() {
                        break;
                    }
                }
            })
            .detach();
            // what was said is written before the program is gone
            cx.on_app_quit(|frame, _| {
                if let Some(pipe) = &mut frame.pipe {
                    pipe.finish();
                }
                async {}
            })
            .detach();
            Pipe::new(Out::stdout())
        });
        let frame = cx.entity().downgrade();
        let mut frame = Frame {
            view: Rc::new(view),
            screens: Screens::all(cx),
            title: Title::default(),
            send: send(frame),
            asks: Vec::new(),
            due: None,
            stopped_clock: args.stopped_clock,
            views: args.views,
            timing: args.timing.as_deref().and_then(Timing::new),
            at: args.at,
            opened: false,
            touched: false,
            shown: None,
            side: None,
            hwnd: 0,
            edge: win::Edge::default(),
            home: Rc::default(),
            asked: None,
            scroll: Scrolled::default(),
            pipe,
            ringed: None,
            before: None,
            on_screen: None,
            leaving: None,
            desk,
            #[cfg(test)]
            played: None,
        };
        if !args.play.is_empty() {
            play(args.play, cx);
        }
        frame.after(cx);
        frame
    }

    /// The player did something, by a part of the window or a key.
    pub fn act(&mut self, action: Action, cx: &mut Context<Frame>) {
        if let Some(pipe) = &mut self.pipe {
            pipe.acts.push(serde_json::json!(action));
        }
        self.perform(action, cx);
    }

    fn perform(&mut self, action: Action, cx: &mut Context<Frame>) {
        #[cfg(test)]
        if let Some(model) = &mut self.played {
            // what the desk passes on to the window of these
            for effect in model.apply(action.clone()) {
                match effect {
                    dlpack_model::Effect::Cue(cue) => self.asks.push(Ask::Cue(cue)),
                    dlpack_model::Effect::Focus(focus) => self.asks.push(Ask::Focus(focus)),
                    dlpack_model::Effect::FocusRow(row) => self.asks.push(Ask::FocusRow(row)),
                    dlpack_model::Effect::FocusSize => self.asks.push(Ask::FocusSize),
                    _ => {}
                }
            }
            self.view = Rc::new(model.view());
            return self.after(cx);
        }
        match &mut self.desk {
            Some(desk) => desk.act(action),
            // a fixed view: the action is only shown, for whoever tries a screen out
            None => eprintln!("action {}", serde_json::to_string(&action).unwrap_or_default()),
        }
        self.after(cx);
    }

    /// Something came from the engine, or a timer of the desk is due.
    fn poll(&mut self, cx: &mut Context<Frame>) {
        if self.desk.as_mut().is_some_and(Desk::poll) {
            self.after(cx);
        } else {
            self.wait(cx);
        }
    }

    /// After anything that may have changed the model.
    fn after(&mut self, cx: &mut Context<Frame>) {
        // an answer to an ask may bring the next one
        while let Some(desk) = &mut self.desk {
            let asks = desk.asks();
            if asks.is_empty() {
                break;
            }
            for ask in asks {
                self.answer(ask, cx);
            }
        }
        if let Some(desk) = &self.desk {
            let view = Rc::new(desk.view());
            let (old, new) = (&self.view.main, &view.main);
            if marks::on() && (old.state, &old.heading) != (new.state, &new.heading) {
                marks::mark(&format!("screen: {:?}: {}", new.state, new.heading));
            }
            self.view = view;
        }
        if let Some(file) = &self.views {
            let line = serde_json::to_string(&*self.view).unwrap_or_default();
            let file = std::fs::OpenOptions::new().create(true).append(true).open(file);
            let _ = file.and_then(|mut file| writeln!(file, "{line}"));
        }
        // with a pipe: what no line asked for is said too, once it is drawn
        if let Some(pipe) = &mut self.pipe {
            pipe.news |= pipe.waiting.is_none();
        }
        if !self.opened && self.desk.as_ref().is_none_or(Desk::started) {
            self.opened = true;
            let (frame, at) = (cx.entity(), self.at);
            // not from in here: the window draws this frame as soon as it is there
            cx.defer(move |cx| open(frame, at, cx));
        }
        self.wait(cx);
        cx.notify();
    }

    /// Asks to be woken when the desk's next timer is due.
    fn wait(&mut self, cx: &mut Context<Frame>) {
        let next = self.desk.as_ref().and_then(Desk::next);
        // on a stopped clock only `adv` lets time pass
        self.due = next.filter(|_| !self.stopped_clock).map(|after| {
            cx.spawn(async move |frame, cx| {
                cx.background_executor().timer(after).await;
                let _ = frame.update(cx, |frame, cx| frame.poll(cx));
            })
        });
    }

    /// What only a window can do. What needs the window's parts waits for the next picture.
    fn answer(&mut self, ask: Ask, cx: &mut Context<Frame>) {
        let Some(desk) = &mut self.desk else { return };
        if let Some(pipe) = &mut self.pipe {
            pipe.asks.push(serde_json::json!(ask));
        }
        match ask {
            // whoever drives the window by the pipe answers with a line of its own
            Ask::PickFolder(_) if self.pipe.is_some() => {}
            Ask::Copy { what, text } => {
                cx.write_clipboard(ClipboardKind::Standard, ClipboardItem::new_string(text));
                desk.act(Action::Flow(Act::Copied { what, ok: true }));
            }
            Ask::ReadClipboard => {
                // always an answer, also an empty one: the panel then says that no setup is in the clipboard
                desk.act(Action::Flow(Act::Paste(Some(clipboard_text(cx)))));
            }
            Ask::PickFolder(from) => {
                let picked = picker::folder(self.hwnd, from, cx);
                cx.spawn(async move |frame, cx| {
                    let folder = picked.await;
                    let _ = frame.update(cx, |frame, cx| {
                        if let Some(desk) = &mut frame.desk {
                            desk.picked(folder);
                        }
                        frame.after(cx);
                    });
                })
                .detach();
            }
            Ask::Cue(Cue::Version) => self.title.updated(&desk.model().flow.world.about.updated_from),
            Ask::Close => cx.quit(),
            other => self.asks.push(other),
        }
    }

    /// The window's own X, or Windows closes it. The desk says when it may: `Ask::Close`.
    pub fn close(&mut self, cx: &mut Context<Frame>) {
        match &mut self.desk {
            Some(desk) => desk.close(),
            None => cx.quit(),
        }
        self.after(cx);
    }

    /// Draws this view from the next picture on.
    #[cfg(test)]
    pub(crate) fn shows(&mut self, view: View) {
        self.view = Rc::new(view);
    }

    /// The window is open: from now on it is fitted by Windows' own calls where there are any.
    pub fn opened(&mut self, hwnd: win::Handle) {
        self.hwnd = hwnd;
    }

    /// How high the window's inside can be on its screen, in px of the design.
    fn tallest(&self, window: &Window, cx: &App) -> f32 {
        let on_screen = match win::tallest(self.hwnd) {
            Some(pixels) => Some(pixels as f32 / window.scale_factor()),
            None => window
                .display(cx)
                .map(|display| f32::from(display.visible_bounds().size.height)),
        };
        on_screen.map_or(f32::MAX, |tall| (tall / zoom()).floor().max(LEAST))
    }

    /// The window follows what is drawn, `height` px of the design, as far as its screen has room.
    fn fit(&mut self, height: f32, window: &mut Window, cx: &mut Context<Frame>) {
        let height = height.min(self.tallest(window, cx));
        let wanted = inside(height, zoom());
        if self.hwnd == 0 {
            if window.viewport_size() != wanted {
                window.resize(wanted);
            }
            return;
        }
        let scale = window.scale_factor();
        let pixels = |v: gpui::Pixels| (f32::from(v) * scale).round() as i32;
        let (wide, tall) = (pixels(wanted.width), pixels(wanted.height));
        if self.asked.replace((wide, tall)) == Some((wide, tall)) {
            return;
        }
        // after this picture: Windows answers into the program before the call returns
        let (hwnd, home) = (self.hwnd, self.home.clone());
        cx.spawn(async move |_, _| win::fit(hwnd, wide, tall, &home))
            .detach();
    }

    /// The height to show for `goal`: after a jump it comes from where it was.
    fn glide(&mut self, goal: f32, open: Option<Panel>, view: &View, window: &Window, cx: &App) -> f32 {
        let (kit, key) = (Kit::of(cx), Key::from("frame-window"));
        let rows = view.rows.as_ref();
        let now = Before {
            height: goal,
            what: (
                open,
                view.main.state,
                rows.and_then(|rows| {
                    rows.groups
                        .as_ref()?
                        .tabs
                        .iter()
                        .find(|tab| tab.open)
                        .map(|tab| tab.group)
                }),
                rows.and_then(|rows| {
                    rows.parts
                        .as_ref()?
                        .tabs
                        .iter()
                        .find(|tab| tab.open)
                        .map(|tab| tab.part)
                }),
            ),
            place: (
                window.display(cx).map(|display| display.id()),
                window.scale_factor().to_bits(),
            ),
        };
        match self.before.replace(now) {
            Some(was) if !kit.keys() => {
                let now = self.before.as_ref().expect("just put there");
                let jumped = (was.height - goal).abs() > 1.0 && (was.what != now.what || !kit.rolling());
                if was.place != now.place {
                    kit.settle_stop(key);
                } else if jumped {
                    kit.settle_jump(key, was.height - goal);
                }
            }
            // the first picture, and everything after a key
            _ => kit.settle_stop(key),
        }
        (goal + kit.settle(key)).max(LEAST)
    }

    /// A panel that was shut with the pointer stays for a moment; another panel or a key ends that at once.
    fn leave(&mut self, open: Option<Panel>, tabs: bool, state: State, kit: &Kit) {
        let was = self.on_screen.take();
        if open.is_some() || !tabs || kit.keys() {
            self.leaving = None;
            return;
        }
        // not when the whole window is about something else now: the panel's place is not the same there
        if let Some(was) = was.filter(|was| was.view.main.state == state) {
            self.leaving = Some((was, kit.now()));
        }
        if let Some((gone, since)) = &self.leaving
            && (kit.now() - since >= LEAVE_PANEL_MS || gone.view.main.state != state)
        {
            self.leaving = None;
        }
    }

    /// The panel that leaves, `ms` after it was shut: it fades under the window's edge, hears nothing and
    /// takes nothing.
    fn gone(
        &mut self,
        gone: &OnScreen,
        ms: f64,
        height: f32,
        window: &mut Window,
        cx: &mut Context<Frame>,
    ) -> Unheard {
        let quiet: Send = Rc::new(|_, _, _| ());
        let drawn = self
            .screens
            .draw_panel(gone.panel, &gone.view, Coming::There, &quiet, window, cx);
        let whole = div()
            .absolute()
            .left(z(0.0))
            .top(z(-gone.at))
            .w(z(WIDTH))
            .h(z(drawn.height))
            .child(drawn.element);
        let place = div()
            .absolute()
            .left(z(0.0))
            .w(z(WIDTH))
            .h(tall(gone.shown.max(height - gone.top)))
            .bg(col(PANEL))
            .overflow_hidden()
            .opacity((1.0 - ms / LEAVE_PANEL_MS).clamp(0.0, 1.0) as f32)
            .child(whole)
            // over it, so that the pointer finds nothing to light or to press
            .child(div().absolute().left(z(0.0)).top(z(0.0)).size_full().occlude());
        Unheard::new(
            "frame-gone",
            place.debug_selector(|| "frame-gone".into()).at(gone.top),
        )
    }

    /// The window stands somewhere else, in the screen's pixels.
    pub fn moved(&mut self, x: i32, y: i32) {
        if let Some(desk) = &mut self.desk {
            desk.moved(x, y);
        }
    }

    /// The first key or mouse button: from now on the app does not restart by itself.
    fn touch(&mut self, cx: &mut Context<Frame>) {
        if !std::mem::replace(&mut self.touched, true) {
            self.act(Action::Flow(Act::Touched), cx);
        }
    }

    /// What is open in a panel shuts first, and then the key means nothing else.
    fn escape(&mut self, window: &mut Window, cx: &mut Context<Frame>) {
        let (view, frame) = (self.view.clone(), cx.entity().downgrade());
        // what the panel sends comes back here once this is done
        let send: Send = Rc::new(move |action, _, cx: &mut App| {
            let frame = frame.clone();
            cx.defer(move |cx| {
                let _ = frame.update(cx, |frame, cx| frame.act(action, cx));
            });
        });
        if self.screens.escape(&view, &send, window, cx) {
            cx.stop_propagation();
        }
    }

    /// A line came in on the pipe, or nobody writes any more.
    fn heard(&mut self, heard: Heard, cx: &mut Context<Frame>) {
        let Some(pipe) = &mut self.pipe else { return };
        match heard {
            Heard::Line(line) => pipe.hear(line),
            Heard::End => pipe.ended = true,
        }
        self.next_line(cx);
    }

    /// Does the pipe's next line, if the one before it has its answer. The answer waits for the picture.
    fn next_line(&mut self, cx: &mut Context<Frame>) {
        loop {
            let Some(pipe) = &mut self.pipe else { return };
            let Some((re, line)) = pipe.turn() else {
                if pipe.over() {
                    cx.quit();
                }
                return;
            };
            let word = match In::read(&line) {
                Ok(word) => word,
                Err(why) => {
                    pipe.say(pipe::error(re, &why));
                    continue;
                }
            };
            let mut waiting = Waiting::new(re, pipe.pictures);
            match &word {
                In::View => waiting.whole = true,
                In::Boxes => waiting.boxes = true,
                In::Spots => (waiting.boxes, waiting.spots) = (true, true),
                In::Rest => waiting.rest = true,
                In::Wait(ms) => waiting.until = Some(waiting.since + Duration::from_millis(*ms)),
                In::Quit => return cx.quit(),
                _ => {}
            }
            // from here on what changes belongs to this line
            pipe.waiting = Some(waiting);
            match word {
                In::Act(action) => self.perform(*action, cx),
                In::Picked(folder) => {
                    if let Some(desk) = &mut self.desk {
                        desk.picked(folder);
                    }
                    self.after(cx);
                }
                In::Close => self.close(cx),
                In::Clock(pace) => {
                    let kit = Kit::of(cx);
                    match pace {
                        Pace::Stopped => kit.stop(),
                        Pace::Running => kit.run(),
                    }
                    self.stopped_clock = pace == Pace::Stopped;
                    self.wait(cx);
                }
                In::Adv(ms) => {
                    Kit::of(cx).advance(ms);
                    self.poll(cx);
                }
                In::Painted | In::View | In::Boxes | In::Spots | In::Wait(_) | In::Rest | In::Quit => {}
            }
            cx.notify();
            let (asked, patience) = (
                waiting.until.map(|until| until - waiting.since),
                waiting.patience(),
            );
            cx.spawn(async move |frame, cx| {
                let executor = cx.background_executor().clone();
                if let Some(asked) = asked {
                    executor.timer(asked).await;
                    let _ = frame.update(cx, |_, cx| cx.notify());
                }
                executor.timer(patience - asked.unwrap_or_default()).await;
                // no picture came, as in a window that is minimised: the answer goes out without one
                let _ = frame.update(cx, |frame, cx| {
                    if frame
                        .pipe
                        .as_ref()
                        .and_then(|pipe| pipe.waiting)
                        .map(|waiting| waiting.re)
                        == Some(re)
                    {
                        frame.say(false, cx);
                        frame.next_line(cx);
                    }
                });
            })
            .detach();
            return;
        }
    }

    /// Whether anything is still on its way: a movement of the kit, the panel's scrolling, the window's size.
    fn moving(&self, cx: &App) -> bool {
        let kit = Kit::of(cx);
        let unsettled = self
            .pipe
            .as_ref()
            .and_then(|pipe| pipe.seen)
            .is_some_and(|seen| !seen.settled);
        kit.moving() || self.scroll.moving(kit.now()) || self.leaving.is_some() || unsettled
    }

    /// The picture with this number has been on the screen: what waited for it is said on the pipe.
    fn shown(&mut self, picture: u64, cx: &mut Context<Frame>) {
        // on a stopped clock a movement only goes on when it is moved by hand
        let moving = self.moving(cx) && !Kit::of(cx).stopped();
        let Some(pipe) = &mut self.pipe else { return };
        pipe.ready = true;
        match pipe.waiting {
            Some(waiting) if waiting.due(picture, moving, Instant::now()) => self.say(true, cx),
            // not yet: the next picture asks again
            Some(_) => cx.notify(),
            None if pipe.news => self.say(true, cx),
            None => {}
        }
        self.next_line(cx);
    }

    /// A line goes out on the pipe: the answer to the line that waits, or news.
    fn say(&mut self, drawn: bool, cx: &mut Context<Frame>) {
        let (kit, moving) = (Kit::of(cx), self.moving(cx));
        let Some(pipe) = &mut self.pipe else { return };
        let waiting = pipe.waiting.take();
        pipe.news = false;
        let main = &self.view.main;
        let desk = match &self.desk {
            Some(desk) => {
                let model = desk.model();
                let names: BTreeMap<_, _> = model
                    .pack
                    .skins
                    .iter()
                    .map(|k| (&k.name, (k.shown(), &k.source)))
                    .collect();
                serde_json::json!({ "main": main, "open": model.ui.open, "picks": model.s, "names": names })
            }
            None => serde_json::json!({ "main": main, "open": open_panel(&self.view), "picks": null }),
        };
        let said = Said {
            re: waiting.map(|waiting| waiting.re),
            desk,
            asks: &std::mem::take(&mut pipe.asks),
            seen: pipe.seen,
            now: kit.now(),
            stopped: kit.stopped(),
            moving,
            drawn,
            view: waiting
                .filter(|waiting| waiting.whole)
                .map(|_| serde_json::json!(&*self.view)),
            boxes: waiting
                .filter(|waiting| waiting.boxes)
                .map(|_| serde_json::json!(kit.text_boxes())),
            spots: waiting.filter(|waiting| waiting.spots).map(|_| {
                let (stops, focus) = kit.stops();
                serde_json::json!({ "spots": kit.spots(), "stops": stops, "focus": focus })
            }),
            acts: std::mem::take(&mut pipe.acts),
        };
        pipe.say(said.line());
    }

    fn run(&mut self, step: &Step, cx: &mut Context<Frame>) {
        match step {
            Step::Act(action) => self.perform((**action).clone(), cx),
            Step::Advance(ms) => {
                Kit::of(cx).advance(*ms);
                self.poll(cx);
                cx.notify();
            }
            Step::View(view) if self.desk.is_none() => {
                self.view = Rc::new((**view).clone());
                cx.notify();
            }
            Step::View(_) | Step::Wait(_) | Step::Quit => {}
        }
    }

    /// How the open panel comes in at this picture, by the page's rule: between two that have a tab (the Full
    /// list is the last of them) it slides from the newer one's side, otherwise its rows come from above.
    fn coming(&mut self, open: Option<Panel>, cx: &App) -> Coming {
        // "Only my changes" is the Full list still: the switch slides nothing in
        let open = open.map(|panel| if panel == Panel::Plan { Panel::Full } else { panel });
        if open != self.shown {
            let place = |panel: Option<Panel>| self.view.tabs.iter().position(|tab| Some(tab.panel) == panel);
            self.side = match (place(self.shown), place(open)) {
                (Some(was), Some(now)) => Some(if now > was { 1.0 } else { -1.0 }),
                _ => None,
            };
            self.shown = open;
        }
        // the kit's clock, and none of it after a key
        let since =
            Kit::of(cx).since_change(Key::from("frame-panel"), open.map_or(0, |panel| panel as u64 + 1));
        match (since, self.side) {
            (Some(ms), _) if open.is_none() || ms >= Coming::LASTS => Coming::There,
            (Some(ms), Some(side)) => Coming::Beside { ms, side },
            (Some(ms), None) => Coming::Below { ms },
            (None, _) => Coming::There,
        }
    }

    /// The keyboard goes to this panel's tab, or to the name in the title bar for the versions: where it was
    /// before the panel was opened. A panel that has neither leaves it where it is.
    fn focus_tab(&self, panel: Panel, window: &mut Window, cx: &mut App) {
        let shown = self.view.tabs.iter().filter(|tab| !tab.hidden);
        let key = match shown.map(|tab| tab.panel).position(|tab| tab == panel) {
            Some(nth) if self.view.main.tabs => Tabs::key(TABS_ID, nth),
            _ if panel == Panel::About => title::about_key(),
            _ => return,
        };
        Kit::of(cx).focus_handle(key, cx).focus(window, cx);
    }

    /// A key that is the window's own, wherever the keyboard stands. A box for typing comes first and keeps
    /// the keys it takes.
    fn key(&mut self, key: &KeyDownEvent, cx: &mut Context<Frame>) {
        let plain = !key.keystroke.modifiers.modified();
        if key.keystroke.key == "escape" && plain && !key.is_held {
            cx.stop_propagation();
            self.act(Action::Flow(Act::Escape), cx);
        } else if plain && self.scroll.key(&key.keystroke.key, Kit::of(cx).now()) {
            cx.stop_propagation();
            cx.notify();
        }
    }

    /// The wheel over a panel that is not seen whole. A list inside it keeps the wheel to itself.
    fn wheel(&mut self, wheel: &ScrollEvent, cx: &mut Context<Frame>) {
        let now = Kit::of(cx).now();
        match wheel.delta {
            ScrollDelta::Pixels(by) => self.scroll.shift(-f32::from(by.y) / zoom(), now),
            ScrollDelta::Lines(by) => self.scroll.wheel(-by.y * WHEEL_LINE, now),
            ScrollDelta::Pages(by) => self.scroll.wheel(-by.y * WHEEL_LINE * 3.0, now),
        }
        cx.stop_propagation();
        cx.notify();
    }

    /// The bar of a panel that is not seen whole, in the window's right margin: the look and the ways of the
    /// one beside the list of versions.
    fn bar(
        &self,
        top: f32,
        shown: f32,
        (from, long): (f32, f32),
        cx: &mut Context<Frame>,
    ) -> impl IntoElement {
        let id = ElementId::from("frame-panel-handle");
        let key = Key::new(&id);
        let colour = match (self.scroll.held(), Kit::of(cx).hovered(key)) {
            (true, _) => MID,
            (_, true) => THUMB_HOVER,
            _ => THUMB,
        };
        let seen = div()
            .absolute()
            .left(z(BAR_EDGE))
            .top(z(BAR_EDGE))
            .w(z(BAR_WIDTH - 2.0 * BAR_EDGE))
            .h(z(long - 2.0 * BAR_EDGE))
            .rounded(z(2.0))
            .bg(col(colour));
        let handle = div()
            .id(id)
            .absolute()
            .top(z(from))
            .w(z(BAR_WIDTH))
            .h(z(long))
            .child(seen)
            .touch(key, cx);
        let frame = cx.entity().downgrade();
        let pointer = canvas(
            |_, _, _| (),
            move |_, (), window, _| follow_pointer(frame, window),
        );
        div()
            .id("frame-panel-bar")
            .absolute()
            .left(z(WIDTH - BAR_WIDTH))
            .w(z(BAR_WIDTH))
            .h(tall(shown))
            .child(pointer.absolute().size_full())
            .child(handle)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|frame, press: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    let now = Kit::of(cx).now();
                    frame.scroll.press(f32::from(press.position.y) / zoom(), now);
                    cx.notify();
                }),
            )
            .at(top)
    }

    /// With a pipe: what this picture is drawn into, and a word on the pipe once it has been on the screen.
    fn seen(&mut self, goal: f32, window: &mut Window, cx: &mut Context<Frame>) {
        let Some(pipe) = &mut self.pipe else { return };
        let (inside, at, scale) = (
            window.viewport_size(),
            window.bounds().origin,
            window.scale_factor(),
        );
        let pixels = |v: gpui::Pixels| (f32::from(v) * scale).round() as i32;
        let height = pixels(inside.height);
        pipe.pictures += 1;
        pipe.seen = Some(Seen {
            width: pixels(inside.width),
            height,
            x: pixels(at.x),
            y: pixels(at.y),
            scale: scale * zoom(),
            design: (WIDTH, goal),
            // within Windows' thin edge and a pixel of rounding
            settled: (height as f32 - goal * zoom() * scale).abs() <= 8.0,
        });
        if pipe.waiting.is_some() || pipe.news || !pipe.ready {
            let picture = pipe.pictures;
            cx.on_next_frame(window, move |frame, _, cx| frame.shown(picture, cx));
        }
    }

    fn tabs(&self) -> impl IntoElement + use<> {
        let shown: Vec<&TabView> = self.view.tabs.iter().filter(|tab| !tab.hidden).collect();
        let panels: Vec<Panel> = shown.iter().map(|tab| tab.panel).collect();
        let tabs = shown.iter().map(|tab| {
            let dot = match (tab.fresh, tab.mine) {
                (true, _) => Dot::New,
                (false, true) => Dot::Ink,
                _ => Dot::None,
            };
            let named = Tab::new(tab.label.clone()).dot(dot);
            if tab.tip.is_empty() {
                named
            } else {
                named.tip(tab.tip.join("\n"))
            }
        });
        let send = self.send.clone();
        div().absolute().left(z(PAD)).top(z(0.0)).child(
            Tabs::thick(TABS_ID)
                .called(dlpack_words::t("Settings"))
                .tabs(tabs)
                .open(shown.iter().position(|tab| tab.open))
                .spread(WIDTH - 2.0 * PAD)
                .on_pick(move |n: &usize, window, cx| {
                    if let Some(panel) = panels.get(*n) {
                        send(Action::Toggle(*panel), window, cx);
                    }
                }),
        )
    }
}

fn send(frame: WeakEntity<Frame>) -> Send {
    Rc::new(move |action, _, cx| {
        let _ = frame.update(cx, |frame, cx| frame.act(action, cx));
    })
}

/// Does the steps of `--play`, one after the other.
fn play(steps: Vec<Step>, cx: &mut Context<Frame>) {
    cx.spawn(async move |frame, cx| {
        let executor = cx.background_executor().clone();
        let pause = |ms: u64| executor.timer(Duration::from_millis(ms));
        pause(300).await;
        for step in steps {
            match step {
                Step::Wait(ms) => pause(ms).await,
                Step::Quit => return cx.update(|cx| cx.quit()),
                step => {
                    if frame.update(cx, |frame, cx| frame.run(&step, cx)).is_err() {
                        return;
                    }
                    // the kit sees a change when the window is drawn: that comes before a stopped clock moves on
                    if !matches!(step, Step::Advance(_)) {
                        pause(150).await;
                    }
                }
            }
        }
    })
    .detach();
}

impl Render for Frame {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let kit = Kit::of(cx);
        if self.timing.is_some() {
            let (frame, began) = (cx.entity().downgrade(), Instant::now());
            // done once the picture has been handed to Windows
            cx.defer(move |cx| {
                let _ = frame.update(cx, |frame, cx| {
                    let (moving, ended) = (frame.moving(cx), Instant::now());
                    if let Some(timing) = &mut frame.timing {
                        timing.picture(began, ended, moving);
                    }
                });
            });
        }
        kit.frame(window);
        if let Some(album) = Album::of(cx) {
            album.frame(window, cx);
        }
        for ask in std::mem::take(&mut self.asks) {
            match ask {
                Ask::Focus(Focus::Tab(panel)) => self.focus_tab(panel, window, cx),
                Ask::Cue(Cue::Led) => kit.park(window),
                _ => {}
            }
            self.screens.ask(&ask, window, cx);
        }
        let (view, send) = (self.view.clone(), self.send.clone());
        let head = self.screens.draw_head(&view, &send, window, cx);
        let with_tabs = view.main.tabs;
        let open = open_panel(&view);
        if open != self.shown {
            self.scroll.reset();
        }
        let coming = self.coming(open, cx);
        self.leave(open, with_tabs, view.main.state, &kit);
        let panel = open.map(|panel| self.screens.draw_panel(panel, &view, coming, &send, window, cx));

        let frame = cx.entity().downgrade();
        let close = move |_: &mut Window, cx: &mut App| {
            let _ = frame.update(cx, |frame, cx| frame.close(cx));
        };
        self.title.heard(&view.main, cx);
        let title = title::bar(&self.title, &view.main, &send, close, window, cx);

        let mut top = TITLE + head.height;
        let whole = root(window, cx)
            .size_full()
            .relative()
            .overflow_hidden()
            .bg(col(BASE))
            .capture_any_mouse_down(cx.listener(|frame, _, _, cx| frame.touch(cx)))
            .capture_key_down(cx.listener(|frame, ev: &KeyDownEvent, window, cx| {
                frame.touch(cx);
                // an open picture shuts first, and then nothing else hears the key
                if ev.keystroke.key == "escape" && !ev.keystroke.modifiers.modified() && !ev.is_held {
                    frame.escape(window, cx);
                }
            }))
            .on_key_down(cx.listener(|frame, key, _, cx| frame.key(key, cx)))
            // Ctrl+V and Shift+Insert, on a Russian keyboard too
            .on_paste(cx.listener(|frame, text: &String, _, cx| {
                frame.act(Action::Flow(Act::Paste(Some(text.clone()))), cx);
            }));
        // On Windows the part that is drawn in begins inside Windows' thin edge. The page of app 1.3.x began
        // under that edge, at the corner that is seen: so does this, and the edge hides as much of it.
        let scale = window.scale_factor();
        let (right, down) = self.edge.of(self.hwnd, scale);
        let mut all = div()
            .absolute()
            .left(px(-(right as f32) / scale))
            .w(z(WIDTH))
            .child(title)
            .child(div().absolute().left(z(0.0)).child(head.element).at(TITLE));
        if with_tabs {
            top += ABOVE_TABS;
            all = all.child(
                div()
                    .absolute()
                    .left(z(0.0))
                    .w(z(WIDTH))
                    .h(tall(TABS))
                    .child(self.tabs())
                    .at(top),
            );
            top += TABS;
        }
        let height = match panel {
            Some(panel) => {
                if !with_tabs {
                    top += APART;
                }
                // on a screen too low for all of it the panel scrolls, as on the 1.3.x page
                let now = kit.now();
                // and what the Tab key comes to comes into sight, as in a browser: once per stop, so
                // that the wheel may go on from there
                match kit.ring_drawn() {
                    Some((stop, ring)) if self.ringed != Some(stop) => {
                        self.ringed = Some(stop);
                        let under = |y: gpui::Pixels| (f32::from(y) + down as f32 / scale) / zoom();
                        self.scroll.show(under(ring.top()), under(ring.bottom()), now);
                    }
                    Some(_) => {}
                    None => self.ringed = None,
                }
                // a setting's picture that opens takes the panel with it to where all of it is seen
                let tallest = self.tallest(window, cx);
                let peek = open.and_then(|panel| self.screens.peek(panel));
                self.scroll.peek(peek, top, tallest, now);
                let cut = room(tallest, top, panel.height);
                let shown = cut.unwrap_or(panel.height);
                let at = self.scroll.place(top, cut, panel.height, now);
                if self.scroll.moving(now) {
                    window.request_animation_frame();
                }
                let whole = div()
                    .absolute()
                    .left(z(0.0))
                    .top(z(-at))
                    .w(z(WIDTH))
                    .h(z(panel.height))
                    .child(panel.element);
                let mut place = div()
                    .absolute()
                    .left(z(0.0))
                    .w(z(WIDTH))
                    .h(tall(shown))
                    .bg(col(PANEL))
                    .overflow_hidden()
                    .child(rings_watched(whole));
                if cut.is_some() {
                    place = place
                        .on_scroll(cx.listener(|frame, wheel: &ScrollEvent, _, cx| frame.wheel(wheel, cx)));
                }
                all = all.child(place.at(top));
                self.on_screen = Some(OnScreen {
                    panel: open.expect("a panel is drawn"),
                    view: view.clone(),
                    top,
                    shown,
                    at,
                });
                if let Some(handle) = self.scroll.handle(now) {
                    all = all.child(self.bar(top, shown, handle, cx));
                }
                top + shown
            }
            None if with_tabs => top + UNDER_TABS,
            None => top + UNDER_HEAD,
        };

        // a height that jumps is shown as one that glides: the window follows what is shown
        let goal = height.min(self.tallest(window, cx));
        let shown = self.glide(goal, open, &view, window, cx);
        // Windows gives the window its new height only after this picture: while it shrinks, the picture is
        // seen in the higher window of the one before it.
        let window_high = f32::from(window.viewport_size().height) + down as f32 / scale;
        let reach = (window_high / zoom()).max(shown);
        // while the window is higher than the panel, the panel's ground reaches its foot
        if open.is_some() && reach > goal {
            let ground = div().absolute().left(z(0.0)).w(z(WIDTH)).h(tall(reach - goal));
            all = all.child(
                ground
                    .bg(col(PANEL))
                    .debug_selector(|| "frame-ground".into())
                    .at(goal),
            );
        }
        if let Some((gone, since)) = self.leaving.clone() {
            all = all.child(self.gone(&gone, kit.now() - since, reach, window, cx));
            window.request_animation_frame();
        }

        self.fit(shown, window, cx);
        if self.pipe.is_some() {
            self.seen(goal, window, cx);
        }
        if let Some(desk) = &mut self.desk {
            // only the first one that shows something counts, the desk sees to that
            cx.on_next_frame(window, |frame, _, _| {
                if let Some(desk) = &mut frame.desk {
                    desk.painted();
                }
            });
            let _ = desk;
        }
        whole.child(all.h(z(shown)).at_corner(down as f32))
    }
}

/// The window's inside for what is drawn `height` px of the design high. The page of app 1.3.x adds up
/// whole px of the design. What is added up here is snapped to the screen's own pixels and can end a third of
/// a px above or below that, so the nearest whole one is taken first.
fn inside(height: f32, zoom: f32) -> gpui::Size<gpui::Pixels> {
    size(px((WIDTH * zoom).round()), px((height.round() * zoom).ceil()))
}

/// While the bar's handle is held, the pointer moves the panel wherever it is, in the window or outside it.
fn follow_pointer(frame: WeakEntity<Frame>, window: &mut Window) {
    let up = frame.clone();
    window.on_mouse_event(move |moved: &MouseMoveEvent, _, _, cx| {
        let released = moved.pressed_button != Some(MouseButton::Left);
        let y = f32::from(moved.position.y) / zoom();
        let _ = frame.update(cx, |frame, cx| {
            if frame.scroll.pointer(y, released) {
                cx.notify();
            }
        });
    });
    window.on_mouse_event(move |button: &MouseUpEvent, _, _, cx| {
        if button.button == MouseButton::Left {
            let _ = up.update(cx, |frame, cx| {
                if frame.scroll.release() {
                    cx.notify();
                }
            });
        }
    });
}

/// What the window is opened with: its first height, before anything is measured.
pub fn first_size() -> gpui::Size<gpui::Pixels> {
    size(
        px(WIDTH * zoom()),
        px((TITLE + 70.0 + ABOVE_TABS + TABS + UNDER_TABS) * zoom()),
    )
}

#[cfg(test)]
mod height_tests {
    use super::*;

    #[test]
    fn the_window_is_as_high_as_the_page_of_app_1_3() {
        // heights measured at 150 %: Graphics, Map, and Graphics with everything shown, which the page has at 771
        for (drawn, page) in [
            (382.6667, 383.0),
            (418.6667, 419.0),
            (771.3334, 771.0),
            (456.0, 456.0),
        ] {
            assert_eq!(f32::from(inside(drawn, 1.0).height), page, "{drawn}");
        }
        assert_eq!(f32::from(inside(771.3334, 1.25).height), 964.0);
    }
}
