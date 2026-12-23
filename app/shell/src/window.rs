//! What can be decided about the window without having one: where it goes, and the colour behind the page.

/// Seen for the moment in which the window is taller than what the page has drawn: at first, and while rows open.
/// It is the colour of the panel (--panel in app.css), which is what stands at the window's foot as it grows.
pub const BACKGROUND: [u8; 3] = [0x23, 0x23, 0x23];

/// The thin line around the window where Windows draws it: the colour the page has for its own (--fill in app.css).
pub const EDGE: [u8; 3] = [0x3b, 0x3b, 0x3b];

/// The design's width, and its height before anything is opened.
pub const WIDTH: f64 = 560.0;
pub const START_HEIGHT: f64 = 176.0;

/// How tall the window is on average with one of its tabs, lists or the finished screen open. They are between 300 and
/// 730. Measure them again when the page changes a lot.
pub const OPEN_HEIGHT: f64 = 440.0;

/// A part of the desktop, in its pixels.
#[derive(Clone, Copy, Debug)]
pub struct Screen {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// Where the window opens on a screen without its taskbar. In the middle from left to right; its top is where it
/// would be with the window at OPEN_HEIGHT in the middle, because everything opens downwards from there.
/// `scale` is how many pixels one of the design's has.
pub fn opening_place(screen: Screen, scale: f64) -> (i32, i32) {
    let [wide, tall] = [WIDTH, OPEN_HEIGHT].map(|n| (n * scale).round() as i32);
    (
        screen.x + (screen.width - wide) / 2,
        screen.y + ((screen.height - tall) / 2).max(0),
    )
}

/// Whether any of `window` can be seen on `screen`.
pub fn overlaps(window: Screen, screen: Screen) -> bool {
    window.x < screen.x + screen.width
        && screen.x < window.x + window.width
        && window.y < screen.y + screen.height
        && screen.y < window.y + window.height
}

/// Where the player had the window (first), and where it was put from there to fit on the screen (second).
pub type Moved = Option<(i32, i32)>;

/// The window's top for a height of `tall` on a screen from `top` to `bottom`, when it is at `at` now. The page asks
/// once a frame while rows open: the window goes up only as far as it must and comes back as it gets shorter,
/// unless the player dragged it meanwhile.
pub fn top_for(at: i32, tall: i32, top: i32, bottom: i32, moved: &mut Moved) -> i32 {
    let home = match *moved {
        Some((from, to)) if to == at => from,
        _ => at,
    };
    let y = home.min(bottom - tall).max(top);
    *moved = (y != home).then_some((home, y));
    y
}
