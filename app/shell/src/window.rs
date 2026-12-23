//! What can be decided about the window without having one: where it goes, and the colour behind the page.

/// Seen for the moment in which the window is taller than what the page has drawn: at first, and while rows open.
/// It is the colour of the panel (--panel in app.css), which is what stands at the window's foot as it grows.
pub const BACKGROUND: [u8; 3] = [0x23, 0x23, 0x23];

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
