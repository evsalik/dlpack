//! What can be decided about the window without having one: how far up it goes, and the colours Windows is given.

/// The colour of the panel, which stands at the window's foot: Windows gets it for its caption.
pub const BACKGROUND: [u8; 3] = [0x23, 0x23, 0x23];

/// The thin line around the window where Windows draws it.
pub const EDGE: [u8; 3] = [0x3b, 0x3b, 0x3b];

/// How tall the window is on average with one of its tabs, lists or the finished screen open. They are between 300 and
/// 730. Measure them again when the page changes a lot.
pub const OPEN_HEIGHT: f64 = 440.0;

/// Where the player had the window (first), and where it was put from there to fit on the screen (second).
pub type Moved = Option<(i32, i32)>;

/// The window's top for a height of `tall` on a screen from `top` to `bottom`, when it is at `at` now. It is asked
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
