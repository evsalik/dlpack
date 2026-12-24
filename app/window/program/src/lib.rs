//! The Deadlock Pack window. It opens the window, owns the desk between the window and the installer
//! (`dlpack-engine`) and draws the model's view with the kit; `screens.rs` lists the screens it is made of.

pub mod args;
mod frame;
pub mod screen;
pub mod screens;
mod title;
mod win;

use std::sync::Arc;

use dlpack_engine::Engine;
use dlpack_kit::gpui::{
    self, App, Bounds, Entity, TitlebarOptions, WindowBackgroundAppearance, WindowBounds, WindowOptions,
    point, prelude::*, px,
};
use dlpack_kit::{Kit, KitOptions};
use dlpack_model::View;

pub use args::Args;
pub use frame::Frame;

/// The window is this wide, always, in px of the design.
pub const WIDTH: f32 = 560.0;

fn application() -> gpui::Application {
    #[cfg(target_os = "linux")]
    return gpui_platform::application();
    #[cfg(windows)]
    return gpui::Application::with_platform(std::rc::Rc::new(
        gpui_platform_windows::WindowsPlatform::new(false).expect("the Windows platform"),
    ));
}

/// Runs the app until its window is closed. `engine` None: the fixed `view` is drawn and nothing is read.
pub fn run(args: Args, engine: Option<Arc<Engine>>, view: View) {
    application().run(move |cx: &mut App| {
        let options = KitOptions {
            zoom: args.scale.unwrap_or(1.0),
            stopped_clock: args.stopped_clock,
        };
        Kit::install(cx, options).expect("the kit's fonts");
        // the frame lives from here on; it opens its window once there is something to show
        let frame = cx.new(|cx| Frame::new(args, engine, view, cx));
        cx.on_window_closed(|cx, _| cx.quit()).detach();
        // kept alive by the app until then
        cx.set_global(Kept(frame));
    });
}

struct Kept(#[allow(dead_code)] Entity<Frame>);

impl gpui::Global for Kept {}

/// Opens the window with this frame in it.
fn open(frame: Entity<Frame>, at: Option<(i32, i32)>, cx: &mut App) {
    let size = frame::first_size();
    let mut bounds = Bounds::centered(None, size, cx);
    if let Some((x, y)) = at {
        bounds.origin = point(px(x as f32), px(y as f32));
    }
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions {
            title: Some("Deadlock Pack".into()),
            appears_transparent: true,
            ..Default::default()
        }),
        is_resizable: false,
        window_background: WindowBackgroundAppearance::Opaque,
        ..Default::default()
    };
    let opened = cx.open_window(options, move |window, cx| {
        let weak = frame.downgrade();
        window.on_window_should_close(cx, move |_, cx| {
            // the desk decides: it keeps the picks first, and refuses while the game is written to
            let _ = weak.update(cx, |frame, cx| frame.close(cx));
            false
        });
        frame.update(cx, |_, cx| {
            cx.observe_window_bounds(window, |frame, window, _| {
                let (at, scale) = (window.bounds().origin, window.scale_factor());
                frame.moved(
                    (f32::from(at.x) * scale).round() as i32,
                    (f32::from(at.y) * scale).round() as i32,
                );
            })
            .detach();
        });
        frame
    });
    cx.spawn(async move |cx| {
        let opened = opened.await.is_ok();
        cx.update(|cx| if opened { cx.activate(true) } else { cx.quit() });
    })
    .detach();
}
