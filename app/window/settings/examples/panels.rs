//! One panel in a window of its own, on the made-up PC the model's tests run on. Everything in it
//! works: the clicks go to a real model.
//!
//! `cargo run --example panels -- --panel map --who mine`. `--panel`: map, graphics, sound, mods,
//! yours. `--who`: yours, first, mine, same (`app/model/tests/page/pc.rs` says who they are).
//! `--setup '{"solStale": true}'` changes what the engine says of the PC. `--act '"fine"'` does
//! something before the window opens, `--then '{"mod": "HUD++"}'` after it is there; both can be
//! given several times and take the model's actions as JSON.
//!
//! `--zoom 1.5` draws it larger, `--at 0,0` places the window. `--virtual` stops the clock and
//! `--adv 120` moves it on after the `--then`s, for a picture of one moment.
#![cfg_attr(windows, windows_subsystem = "windows")]

use std::rc::Rc;
use std::time::Duration;

use dlpack_kit::gpui::{
    App, AppContext as _, Bounds, Context, Render, TitlebarOptions, Window, WindowBounds, WindowOptions, div,
    point, prelude::*, px, size,
};
use dlpack_kit::{Kit, KitOptions, PANEL, col, root, zoom};
use dlpack_model::{Action, Model, Panel};
use dlpack_settings::{Send, focus, panel};
use serde_json::Value;

struct Options {
    panel: Panel,
    who: String,
    setup: Vec<Value>,
    acts: Vec<Action>,
    then: Vec<Action>,
    zoom: f32,
    at: Option<(f32, f32)>,
    stopped_clock: bool,
    advance: f64,
}

fn options() -> Options {
    let mut o = Options {
        panel: Panel::Map,
        who: "yours".into(),
        setup: Vec::new(),
        acts: Vec::new(),
        then: Vec::new(),
        zoom: 1.0,
        at: None,
        stopped_clock: false,
        advance: 0.0,
    };
    let mut args = std::env::args().skip(1);
    while let Some(flag) = args.next() {
        if flag == "--virtual" {
            o.stopped_clock = true;
            continue;
        }
        let value = args.next().unwrap_or_else(|| panic!("{flag} needs a value"));
        let json = || serde_json::from_str(&value).unwrap_or_else(|e| panic!("{flag} {value}: {e}"));
        match flag.as_str() {
            "--panel" => o.panel = serde_json::from_value(value.into()).expect("a panel"),
            "--who" => o.who = value,
            "--setup" => o.setup.push(json()),
            "--act" => o.acts.push(serde_json::from_value(json()).expect("an action")),
            "--then" => o.then.push(serde_json::from_value(json()).expect("an action")),
            "--zoom" => o.zoom = value.parse().expect("a number"),
            "--adv" => o.advance = value.parse().expect("milliseconds"),
            "--at" => {
                let (x, y) = value.split_once(',').expect("--at x,y");
                o.at = Some((x.parse().expect("x"), y.parse().expect("y")));
            }
            _ => panic!("{flag}?"),
        }
    }
    o
}

/// The model after it has read the made-up PC of `who`.
fn model(o: &Options) -> Model {
    let all: Value =
        serde_json::from_str(include_str!("../../../model/tests/page/pc.json")).expect("pc.json");
    let mut setup = all["setup"].clone();
    setup["choices"] = all["picks"][&o.who].clone();
    if o.who == "first" {
        setup["packInGame"] = "".into();
        setup["now"] = "1920×1080".into();
        setup["hz"] = 144.into();
    }
    for fields in &o.setup {
        for (key, value) in fields.as_object().expect("--setup is an object") {
            setup[key] = value.clone();
        }
    }
    let setup = Box::new(serde_json::from_value(setup).expect("the engine's setup"));
    let mut model = Model::new();
    model.apply(Action::Load { setup, picks: None });
    model.apply(Action::Toggle(o.panel));
    for action in &o.acts {
        model.apply(action.clone());
    }
    model
}

struct Panels {
    model: Model,
}

impl Panels {
    fn act(&mut self, action: Action, window: &mut Window, cx: &mut Context<Self>) {
        for effect in self.model.apply(action) {
            focus(&effect, window, cx);
        }
        cx.notify();
    }
}

impl Render for Panels {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Kit::of(cx).frame(window);
        let this = cx.entity().downgrade();
        let send: Send = Rc::new(move |action, window, cx| {
            this.update(cx, |this, cx| this.act(action, window, cx)).ok();
        });
        let view = self.model.view().rows.expect("a panel with rows is open");
        let drawn = panel(&view, send, window, cx);
        let wanted = size(px((560.0 * zoom()).round()), px((drawn.height * zoom()).round()));
        if window.viewport_size() != wanted {
            window.resize(wanted);
        }
        root(window, cx)
            .size_full()
            .bg(col(PANEL))
            .child(div().child(drawn.element))
    }
}

/// Does what `--then` says once the window is there, and moves a stopped clock on.
fn then(o: &Options, window: &Window, cx: &mut Context<Panels>) {
    let (then, advance) = (o.then.clone(), o.advance);
    cx.spawn_in(window, async move |this, cx| {
        let executor = cx.background_executor().clone();
        let pause = |ms: u64| executor.timer(Duration::from_millis(ms));
        pause(300).await;
        for action in then {
            this.update_in(cx, |this, window, cx| this.act(action, window, cx))
                .ok();
        }
        // the kit sees a change when the window is drawn: let that happen first
        pause(150).await;
        this.update(cx, |_, cx| {
            Kit::of(cx).advance(advance);
            cx.notify();
        })
        .ok();
    })
    .detach();
}

fn application() -> dlpack_kit::gpui::Application {
    #[cfg(target_os = "linux")]
    return gpui_platform::application();
    #[cfg(windows)]
    return dlpack_kit::gpui::Application::with_platform(Rc::new(
        gpui_platform_windows::WindowsPlatform::new(false).expect("the Windows platform"),
    ));
}

fn main() {
    let o = options();
    application().run(move |cx: &mut App| {
        let kit = KitOptions {
            zoom: o.zoom,
            stopped_clock: o.stopped_clock,
        };
        Kit::install(cx, kit).expect("the fonts");
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        let mut bounds = Bounds::centered(None, size(px(560.0 * o.zoom), px(300.0 * o.zoom)), cx);
        if let Some((x, y)) = o.at {
            bounds.origin = point(px(x), px(y));
        }
        let window = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(TitlebarOptions {
                title: Some("Deadlock Pack settings".into()),
                appears_transparent: true,
                ..Default::default()
            }),
            is_resizable: false,
            ..Default::default()
        };
        cx.open_window(window, move |window, cx| {
            cx.new(|cx| {
                then(&o, window, cx);
                Panels { model: model(&o) }
            })
        })
        .detach();
        cx.activate(true);
    });
}
