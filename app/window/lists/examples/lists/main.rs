//! The panels of text with sample views, for pictures and for trying them by hand.
//!
//! `cargo run -p dlpack-lists --example lists -- --show paste` opens one of the samples (`samples.rs` has their
//! names). Ctrl+V shows a pasted setup. A link goes to the sample that the real program would show then, or does
//! nothing.
//!
//! `--zoom 1.5` draws it larger, `--at 0,0` places the window (Linux). `--virtual` stops the clock, so that
//! `--play` decides the moment: `--play "show:plan-mine,press:reset,adv:80"`. Steps: `show:NAME`, `press:LINK`
//! (its name in the model), `adv:MS` (stopped clock), `wait:MS` (real time), `quit`.
#![cfg_attr(windows, windows_subsystem = "windows")]

mod samples;

use std::time::Duration;

use dlpack_kit::{BASE, INK, Key, Kit, KitOptions, MID, Tab, Tabs, Type, col, root, text, z, zoom};
use dlpack_lists::{ListPanel, PasteAnywhere, clipboard_text};
use dlpack_model::flow::Link;
use dlpack_model::view::Panel;
use dlpack_text::Arrival;
use gpui::{
    App, Bounds, Context, Render, TitlebarOptions, Window, WindowBounds, WindowOptions, div, point,
    prelude::*, px, size,
};
use samples::Sample;

const WIDTH: f32 = 560.0;
/// The height of everything above the panel.
const TOP: f32 = 168.0;

#[derive(Clone, Debug)]
enum Step {
    Press(Link),
    Show(String),
    Advance(f64),
    Wait(u64),
    Quit,
}

impl Step {
    fn parse(s: &str) -> Option<Step> {
        let (name, value) = s.trim().split_once(':').unwrap_or((s.trim(), ""));
        Some(match name {
            "press" => Step::Press(serde_json::from_value(value.into()).ok()?),
            "show" => Step::Show(value.to_string()),
            "adv" => Step::Advance(value.parse().ok()?),
            "wait" => Step::Wait(value.parse().ok()?),
            "quit" => Step::Quit,
            _ => return None,
        })
    }
}

#[derive(Clone)]
struct Options {
    zoom: f32,
    at: Option<(i32, i32)>,
    show: String,
    stopped_clock: bool,
    play: Vec<Step>,
}

fn options() -> Options {
    let mut o = Options {
        zoom: 1.0,
        at: None,
        show: "full-changes".to_string(),
        stopped_clock: false,
        play: Vec::new(),
    };
    let mut args = std::env::args().skip(1);
    while let Some(flag) = args.next() {
        let mut value = || args.next().unwrap_or_default();
        match flag.as_str() {
            "--zoom" => o.zoom = value().parse().unwrap_or(1.0f32).clamp(0.5, 3.0),
            "--at" => {
                let v = value();
                let mut p = v.split(',').filter_map(|n| n.trim().parse::<i32>().ok());
                o.at = p.next().zip(p.next());
            }
            "--show" => o.show = value(),
            "--play" => o.play = value().split(',').filter_map(Step::parse).collect(),
            "--virtual" => o.stopped_clock = true,
            _ => {}
        }
    }
    o
}

struct Gallery {
    shown: &'static str,
    sample: Sample,
    /// Counts the panels that were opened, for their coming in.
    opened: u64,
    /// Counts the links that took another's place.
    swapped: u64,
}

impl Gallery {
    fn show(&mut self, name: &str) {
        if let Some((name, sample)) = samples::read(name) {
            if sample.panel.panel != self.sample.panel.panel {
                self.opened += 1;
            }
            (self.shown, self.sample) = (name, sample);
        }
    }

    /// Where the real program would be after a press on this link.
    fn press(&mut self, link: Link, cx: &App) {
        if link == Link::Paste {
            return self.show(samples::pasted(&clipboard_text(cx)));
        }
        if let Some((name, swapped)) = samples::after(self.shown, link) {
            self.swapped += u64::from(swapped);
            self.show(name);
        }
    }

    fn top(&self) -> impl IntoElement + use<> {
        let place = |x: f32, y: f32| div().absolute().left(z(x)).top(z(y));
        let mut names: Vec<Tab> = ["Map", "Graphics", "Sound and keys", "Mods", "Your mods"]
            .map(Tab::new)
            .into();
        names.push(Tab::new("Full list"));
        let open = (self.sample.panel.panel == Panel::Full).then_some(5);
        div()
            .relative()
            .flex_none()
            .h(z(TOP))
            .child(place(28.0, 7.0).child(text("Deadlock Pack", Type::SMALL, col(MID))))
            .child(place(28.0, 50.0).child(text(self.sample.heading.clone(), Type::HEADING, col(INK))))
            .child(place(28.0, 84.0).child(text(self.shown, Type::BODY, col(MID))))
            .child(
                place(28.0, 120.0).child(
                    Tabs::thick("tabs")
                        .tabs(names)
                        .open(open)
                        .spread(WIDTH - 2.0 * 28.0),
                ),
            )
    }
}

impl Render for Gallery {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let kit = Kit::of(cx);
        kit.frame(window);
        let height = TOP + ListPanel::height(&kit, window, &self.sample.panel);
        let wanted = size(px((WIDTH * zoom()).round()), px((height * zoom()).round()));
        if window.viewport_size() != wanted {
            window.resize(wanted);
        }
        let arrival = match kit.since_change(Key::from("panel"), self.opened) {
            Some(ms) => Arrival::Below { ms },
            None => Arrival::There,
        };
        root(window, cx)
            .on_paste(cx.listener(|this, text: &String, _, cx| {
                this.show(samples::pasted(text));
                cx.notify();
            }))
            .size_full()
            .relative()
            .overflow_hidden()
            .flex()
            .flex_col()
            .bg(col(BASE))
            .child(self.top())
            .child(
                ListPanel::new(&self.sample.panel, &self.sample.hint)
                    .arrival(arrival)
                    .swapped(kit.since_change(Key::from("swapped"), self.swapped))
                    .on_link(cx.listener(|this, link: &Link, _, cx| {
                        this.press(*link, cx);
                        cx.notify();
                    })),
            )
    }
}

fn play(steps: Vec<Step>, cx: &mut Context<Gallery>) {
    cx.spawn(async move |this, cx| {
        let executor = cx.background_executor().clone();
        let pause = |ms: u64| executor.timer(Duration::from_millis(ms));
        pause(300).await;
        for step in steps {
            let mut still = 0;
            match step {
                Step::Wait(ms) => still = ms,
                Step::Quit => {
                    cx.update(|cx| cx.quit());
                    return;
                }
                Step::Advance(ms) => {
                    let _ = this.update(cx, |_, cx| {
                        Kit::of(cx).advance(ms);
                        cx.notify();
                    });
                }
                Step::Press(link) => {
                    let _ = this.update(cx, |this, cx| {
                        this.press(link, cx);
                        cx.notify();
                    });
                    still = 150;
                }
                Step::Show(name) => {
                    let _ = this.update(cx, |this, cx| {
                        this.show(&name);
                        cx.notify();
                    });
                    // the kit sees a change when the window is drawn: let that happen before a stopped clock is
                    // moved on
                    still = 150;
                }
            }
            pause(still).await;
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
        let kit = KitOptions {
            zoom: options.zoom,
            stopped_clock: options.stopped_clock,
        };
        Kit::install(cx, kit).expect("the kit's fonts");
        let first = size(px(WIDTH * options.zoom), px(456.0 * options.zoom));
        let mut bounds = Bounds::centered(None, first, cx);
        if let Some((x, y)) = options.at {
            bounds.origin = point(px(x as f32), px(y as f32));
        }
        let window = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(TitlebarOptions {
                title: Some("Deadlock Pack lists".into()),
                appears_transparent: true,
                ..Default::default()
            }),
            is_resizable: false,
            ..Default::default()
        };
        cx.open_window(window, move |_, cx| {
            cx.new(move |cx| {
                if !options.play.is_empty() {
                    play(options.play.clone(), cx);
                }
                let name = samples::read(&options.show).map_or("full-changes", |(name, _)| name);
                let (shown, sample) = samples::read(name).expect("a sample");
                Gallery {
                    shown,
                    sample,
                    opened: 0,
                    swapped: 0,
                }
            })
        })
        .detach();
        cx.activate(true);
    });
}
