//! The Deadlock Pack window. It opens the window, owns the desk between the window and the installer
//! (`dlpack-engine`) and draws the model's view with the kit; `screens.rs` lists the screens it is made of.

pub mod args;
mod frame;
mod no_window;
mod notices;
mod picker;
pub mod pipe;
pub mod screen;
pub mod screens;
mod scroll;
mod timing;
mod title;
mod win;

#[cfg(test)]
mod asks;
#[cfg(test)]
mod drawers;
#[cfg(test)]
mod low;
#[cfg(test)]
mod presses;
#[cfg(test)]
mod reads;
#[cfg(test)]
mod roll;
#[cfg(test)]
mod warns;

use std::sync::Arc;

use dlpack_engine::{Engine, marks};
use dlpack_kit::gpui::{
    self, App, AppAccessError, Bounds, Entity, GraphicalEnvironment, Pixels, Point, TitlebarOptions,
    WindowBackgroundAppearance, WindowBounds, WindowOptions, WindowingRequest, point, prelude::*, px,
};
use dlpack_kit::{Kit, KitOptions};
use dlpack_model::View;

pub use args::Args;
pub use frame::Frame;
/// What the program ends with when its window cannot open.
pub use no_window::EXIT as NO_WINDOW;
use no_window::Pretend;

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

/// A desktop that is not there, for [`Pretend::Session`].
fn elsewhere() -> WindowingRequest {
    #[cfg(windows)]
    let desktop = GraphicalEnvironment {
        session_id: Some(u32::MAX),
    };
    #[cfg(target_os = "linux")]
    let desktop = GraphicalEnvironment {
        x11_display: Some("nowhere".into()),
        ..Default::default()
    };
    WindowingRequest::Windowed(desktop)
}

/// Runs the app until its window is closed. When none can open, the player is told and the program ends here
/// (`no_window.rs`). `engine` None: the fixed `view` is drawn and nothing is read.
pub fn run(args: Args, engine: Option<Arc<Engine>>, view: View) {
    // or the linker leaves them out of the exe
    std::hint::black_box(notices::CARRIED);
    no_window::watch(engine.clone());
    let pretend = Pretend::asked();
    let mut app = application();
    if pretend == Some(Pretend::Session) {
        app = app.with_windowing(elsewhere());
    }
    marks::mark("window system made");
    app.run(move |cx: &mut App| {
        marks::mark("app running");
        if pretend == Some(Pretend::Graphics) {
            panic!("failed to initialize graphics: asked for with DLP_NO_WINDOW");
        }
        let options = KitOptions {
            zoom: args.scale.unwrap_or(1.0),
            stopped_clock: args.stopped_clock,
        };
        Kit::install(cx, options).expect("the kit's fonts");
        if args.test {
            dlpack_kit::watch_text();
        }
        marks::mark("fonts in");
        // the frame lives from here on; it opens its window once there is something to show
        let frame = cx.new(|cx| Frame::new(args, engine, view, cx));
        cx.on_window_closed(|cx, _| cx.quit()).detach();
        marks::mark("frame made");
        // kept alive by the app until then
        cx.set_global(Kept(frame));
    });
}

struct Kept(#[allow(dead_code)] Entity<Frame>);

impl gpui::Global for Kept {}

/// Where the window opens on this screen without its taskbar: in the middle from left to right, its top where
/// it would be with a window of the usual open height in the middle, because everything opens downwards from
/// there. The rule of app 1.3.x.
fn opening_place(screen: Bounds<Pixels>, wide: Pixels) -> Point<Pixels> {
    let tall = px(dlpack_shell::window::OPEN_HEIGHT as f32 * dlpack_kit::zoom());
    point(
        screen.origin.x + (screen.size.width - wide) / 2.0,
        screen.origin.y + ((screen.size.height - tall) / 2.0).max(px(0.0)),
    )
}

/// Opens the window with this frame in it. `at`: where the old version stood, after an update.
fn open(frame: Entity<Frame>, at: Option<(i32, i32)>, cx: &mut App) {
    marks::mark("window asked for");
    let size = frame::first_size();
    let mut bounds = Bounds::centered(None, size, cx);
    if let Some(screen) = cx.primary_display() {
        bounds.origin = opening_place(screen.visible_bounds(), size.width);
    }
    if let (Some((x, y)), false) = (at, cfg!(windows)) {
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
        // before Windows shows the window: its look, and the old version's place if a screen is still there
        let hwnd = win::handle(window);
        win::dress(hwnd);
        if let Some((x, y)) = at {
            win::move_to(hwnd, x, y);
        }
        frame.update(cx, |frame, _| frame.opened(hwnd));
        window.on_next_frame(|_, _| {
            marks::mark("first picture");
            no_window::up();
        });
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
        marks::mark("window made");
        frame
    });
    cx.spawn(async move |cx| {
        match opened.await {
            Ok(_) => cx.update(|cx| cx.activate(true)),
            Err(why) => match why.downcast_ref() {
                // the app was on its way out: `--play quit` can be faster than the reading of this PC
                Some(AppAccessError::Quitting | AppAccessError::Released) => {}
                _ => no_window::tell(&format!("{why:#}")),
            },
        }
    })
    .detach();
}

#[cfg(test)]
mod tests {
    use super::*;
    use dlpack_kit::gpui::size;

    fn screen(x: f32, y: f32, wide: f32, tall: f32) -> Bounds<Pixels> {
        Bounds::new(point(px(x), px(y)), size(px(wide), px(tall)))
    }

    #[test]
    fn the_window_opens_where_an_open_one_would_be_in_the_middle() {
        // a screen of 1920 x 1080 with a taskbar of 48
        assert_eq!(
            opening_place(screen(0.0, 0.0, 1920.0, 1032.0), px(560.0)),
            point(px(680.0), px(296.0))
        );
        // a second screen to the left, above the first
        assert_eq!(
            opening_place(screen(-1280.0, -200.0, 1280.0, 984.0), px(560.0)),
            point(px(-920.0), px(72.0))
        );
    }

    #[test]
    fn on_a_screen_too_low_it_opens_at_the_top() {
        assert_eq!(
            opening_place(screen(0.0, 0.0, 800.0, 400.0), px(560.0)),
            point(px(120.0), px(0.0))
        );
    }

    /// Windows is given these two colours (`win.rs`): they are the ones the window draws with.
    #[test]
    fn the_colours_windows_is_given_are_the_windows_own() {
        use dlpack_shell::window::{BACKGROUND, EDGE};
        let number = |[r, g, b]: [u8; 3]| u32::from_be_bytes([0, r, g, b]);
        assert_eq!(number(BACKGROUND), dlpack_kit::PANEL);
        assert_eq!(number(EDGE), dlpack_kit::FILL);
    }
}
