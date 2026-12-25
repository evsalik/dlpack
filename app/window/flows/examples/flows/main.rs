//! Every state of the flows with fixed views, for pictures and for trying them by hand.
//!
//! `--view failed-undo` starts with one of the samples (`sample.rs` has their names). Any press on the button or a
//! link shows the next one, and so do the arrow keys; those show it at once, as everywhere after a key.
//!
//! `--zoom 1.5`, `--at 0,0`, `--virtual` and `--play` as in the kit's gallery. Steps: `show:NAME` (with the
//! heading's rise), `put:NAME` (without), `bar:PERCENT:MS`, `changes:N`, `total:N`, `arrived`, `adv:MS` (stopped
//! clock), `wait:MS` (real time), `quit`.
#![cfg_attr(windows, windows_subsystem = "windows")]

mod asked;
mod finished;
mod sample;

use std::rc::Rc;
use std::time::Duration;

use dlpack_flows::{Cues, FlowPanel, Head};
use dlpack_kit::gpui::{
    self, App, Bounds, Context, KeyDownEvent, Render, TitlebarOptions, Window, WindowBounds, WindowOptions,
    div, point, prelude::*, px, size,
};
use dlpack_kit::{BASE, Dot, INK, Kit, KitOptions, MID, Tab, Tabs, Type, col, root, text, thinned, z, zoom};
use dlpack_model::Action;
use dlpack_model::action::Cue;
use dlpack_model::flow::{MainView, Piece};

const WIDTH: f32 = 560.0;
const TITLE: f32 = 36.0;
const PAD: f32 = 28.0;
const TABS: f32 = 48.0;

#[derive(Clone, Debug)]
enum Step {
    Show(String, bool),
    Bar(f64, u32),
    Changes(u32),
    Total(i32),
    Arrived,
    Advance(f64),
    Wait(u64),
    Quit,
}

impl Step {
    fn parse(s: &str) -> Option<Step> {
        let mut it = s.trim().split(':');
        let name = it.next()?;
        let mut next = || it.next();
        Some(match name {
            "show" => Step::Show(next()?.into(), true),
            "put" => Step::Show(next()?.into(), false),
            "bar" => Step::Bar(next()?.parse::<f64>().ok()? / 100.0, next()?.parse().ok()?),
            "changes" => Step::Changes(next()?.parse().ok()?),
            "total" => Step::Total(next()?.parse().ok()?),
            "arrived" => Step::Arrived,
            "adv" => Step::Advance(next()?.parse().ok()?),
            "wait" => Step::Wait(next()?.parse().ok()?),
            "quit" => Step::Quit,
            _ => return None,
        })
    }
}

#[derive(Clone, Default)]
struct Options {
    zoom: Option<f32>,
    at: Option<(i32, i32)>,
    view: String,
    stopped_clock: bool,
    play: Vec<Step>,
}

fn options() -> Options {
    let mut o = Options {
        view: sample::NAMES[0].into(),
        ..Options::default()
    };
    let mut args = std::env::args().skip(1);
    while let Some(flag) = args.next() {
        let mut value = || args.next().unwrap_or_default();
        match flag.as_str() {
            "--zoom" => o.zoom = value().parse().ok(),
            "--at" => {
                let v = value();
                let mut p = v.split(',').filter_map(|n| n.trim().parse::<i32>().ok());
                o.at = p.next().zip(p.next());
            }
            "--view" => o.view = value(),
            "--play" => o.play = value().split(',').filter_map(Step::parse).collect(),
            "--virtual" => o.stopped_clock = true,
            _ => {}
        }
    }
    o
}

fn names() -> impl Iterator<Item = &'static str> {
    let install = sample::NAMES.iter().chain(&finished::NAMES);
    install.chain(&asked::NAMES).copied()
}

type Next = Box<dyn Fn(&Action, &mut Window, &mut App)>;

struct Flows {
    name: String,
    main: Rc<MainView>,
    cues: Cues,
}

impl Flows {
    fn show(&mut self, name: &str, with_cue: bool) {
        if let Some(main) = sample::view(name)
            .or_else(|| finished::view(name))
            .or_else(|| asked::view(name))
        {
            self.name = name.into();
            self.main = Rc::new(main);
            if with_cue {
                self.cues.note(Cue::Heading);
                if finished::NAMES.contains(&name) {
                    self.cues.note(Cue::Finished);
                }
            }
        }
    }

    /// The sample `by` places further on, round and round.
    fn leaf(&mut self, by: usize) {
        let names: Vec<&str> = names().collect();
        let at = names.iter().position(|x| *x == self.name).unwrap_or(0);
        self.show(names[(at + by) % names.len()], true);
    }

    /// What any press does here.
    fn next(cx: &Context<Self>) -> Next {
        Box::new(cx.listener(|this, _, _, cx| {
            this.leaf(1);
            cx.notify();
        }))
    }

    fn run(&mut self, step: &Step, cx: &mut Context<Self>) {
        let main = Rc::make_mut(&mut self.main);
        match step {
            Step::Show(name, with_cue) => self.show(name, *with_cue),
            Step::Bar(share, ms) => {
                main.button.share = Some(*share);
                main.button.ms = *ms;
                main.button.label = format!("{}%", (share * 100.0).round());
            }
            Step::Changes(n) => {
                for piece in &mut main.sub {
                    if let Piece::Link(link) = piece {
                        link.label = format!("{n} changes from recommended");
                    }
                }
            }
            Step::Total(n) => {
                for piece in &mut main.total {
                    if let Piece::Tick(t) = piece {
                        *t = format!("{n:+}%").replace('-', "\u{2212}");
                    }
                }
            }
            Step::Arrived => self.cues.note(Cue::Arrived),
            Step::Advance(ms) => Kit::of(cx).advance(*ms),
            Step::Wait(_) | Step::Quit => {}
        }
        cx.notify();
    }
}

/// What the window's own frame draws around the head: just enough of it to see the head in its place.
fn title_bar(kit: &Kit, window: &Window) -> impl IntoElement + use<> {
    let name = kit.width(window, "Deadlock Pack ", Type::SMALL);
    let place = |x: f32| div().absolute().left(z(x)).top(z(7.0));
    div()
        .relative()
        .flex_none()
        .h(z(TITLE))
        .child(place(PAD).child(text("Deadlock Pack", Type::SMALL, col(MID))))
        .child(place(PAD + name + 4.0).child(text("1.0.0-beta.4", Type::SMALL, thinned(col(MID), 0.75))))
}

fn tabs() -> impl IntoElement {
    let names = [
        "Map",
        "Graphics",
        "Sound and keys",
        "Mods",
        "Your mods",
        "Full list",
    ];
    let dots = [Dot::Gold, Dot::Ink, Dot::None, Dot::Gold, Dot::None, Dot::None];
    let tabs = names.iter().zip(dots).map(|(name, dot)| Tab::new(*name).dot(dot));
    div().absolute().left(z(PAD)).top(z(0.0)).child(
        Tabs::thick("tabs")
            .tabs(tabs)
            .open(None)
            .spread(WIDTH - 2.0 * PAD),
    )
}

impl Render for Flows {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let kit = Kit::of(cx);
        kit.frame(window);
        let main = self.main.clone();
        let head = Head::height(&kit, window, &main);
        let below = Head::room_below(&main, main.panel.is_some());
        let foot = match &main.panel {
            Some(panel) => FlowPanel::height(&kit, window, panel),
            None if main.tabs => TABS + 8.0,
            None => 0.0,
        };
        let height = TITLE + head + below + foot;
        let wanted = size(px((WIDTH * zoom()).round()), px((height * zoom()).ceil()));
        if window.viewport_size() != wanted {
            window.resize(wanted);
        }
        let place = |y: f32| div().absolute().left(z(0.0)).top(z(y)).w_full();
        let mut all = root(window, cx)
            .size_full()
            .relative()
            .overflow_hidden()
            .bg(col(BASE))
            .text_color(col(INK))
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, _, cx| {
                match ev.keystroke.key.as_str() {
                    "right" => this.leaf(1),
                    "left" => this.leaf(names().count() - 1),
                    _ => return,
                }
                cx.notify();
            }))
            .child(place(0.0).child(title_bar(&kit, window)))
            .child(place(TITLE).child(Head::new(main.clone()).cues(self.cues).on(Self::next(cx))));
        if let Some(panel) = &main.panel {
            let panel = FlowPanel::new(Rc::new(panel.clone()))
                .cues(self.cues)
                .on(Self::next(cx));
            all = all.child(place(TITLE + head + below).child(panel));
        }
        if main.tabs {
            all = all.child(place(TITLE + head + below).child(tabs()));
        }
        all
    }
}

fn run_script(steps: Vec<Step>, cx: &mut Context<Flows>) {
    cx.spawn(async move |this, cx| {
        let executor = cx.background_executor().clone();
        let pause = |ms: u64| executor.timer(Duration::from_millis(ms));
        pause(300).await;
        for step in steps {
            match step {
                Step::Wait(ms) => pause(ms).await,
                Step::Quit => {
                    cx.update(|cx| cx.quit());
                    return;
                }
                step => {
                    if this.update(cx, |this, cx| this.run(&step, cx)).is_err() {
                        return;
                    }
                    // the kit sees a change when the window is drawn: let that happen before a stopped clock is
                    // moved on
                    if !matches!(step, Step::Advance(_)) {
                        pause(150).await;
                    }
                }
            }
        }
    })
    .detach();
}

fn application() -> gpui::Application {
    #[cfg(target_os = "linux")]
    return gpui_platform::application();
    #[cfg(windows)]
    return gpui::Application::with_platform(std::rc::Rc::new(
        gpui_platform_windows::WindowsPlatform::new(false).expect("the Windows platform"),
    ));
}

fn main() {
    let options = options();
    application().run(move |cx: &mut App| {
        let zoom = options.zoom.unwrap_or(1.0).clamp(0.5, 3.0);
        let kit = KitOptions {
            zoom,
            stopped_clock: options.stopped_clock,
        };
        Kit::install(cx, kit).expect("the kit's fonts");
        let mut bounds = Bounds::centered(None, size(px(WIDTH * zoom), px(176.0 * zoom)), cx);
        if let Some((x, y)) = options.at {
            bounds.origin = point(px(x as f32), px(y as f32));
        }
        let options = options.clone();
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some("Deadlock Pack flows".into()),
                    appears_transparent: true,
                    ..Default::default()
                }),
                is_resizable: false,
                ..Default::default()
            },
            move |_, cx| {
                cx.new(|cx| {
                    if !options.play.is_empty() {
                        run_script(options.play.clone(), cx);
                    }
                    let mut flows = Flows {
                        name: String::new(),
                        main: Rc::default(),
                        cues: Cues::default(),
                    };
                    flows.show(&options.view, false);
                    flows
                })
            },
        )
        .detach();
        cx.activate(true);
    });
}
