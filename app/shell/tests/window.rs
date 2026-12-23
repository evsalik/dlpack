//! Where the window goes while the page asks for one height after another, and the colour behind the page.
use dlpack_shell::window::{BACKGROUND, Moved, top_for};

const TOP: i32 = 0;
const BOTTOM: i32 = 1040;

#[test]
fn a_window_that_fits_stays_where_the_player_has_it() {
    let mut moved = Moved::default();
    assert_eq!(top_for(300, 500, TOP, BOTTOM, &mut moved), 300);
    assert_eq!(moved, None);
}

#[test]
fn one_height_a_frame_goes_up_as_far_as_it_must_and_comes_all_the_way_back() {
    let mut moved = Moved::default();
    let mut at = 500;
    for tall in (400..=700).step_by(7).chain([700]) {
        at = top_for(at, tall, TOP, BOTTOM, &mut moved);
        assert_eq!(at, 500.min(BOTTOM - tall), "height {tall}");
    }
    for tall in (400..=700).rev().step_by(9).chain([400]) {
        at = top_for(at, tall, TOP, BOTTOM, &mut moved);
        assert_eq!(at, 500.min(BOTTOM - tall), "height {tall}");
    }
    assert_eq!((at, moved), (500, None));
}

#[test]
fn a_window_dragged_after_it_was_moved_up_stays_at_the_new_place() {
    let mut moved = Moved::default();
    let at = top_for(800, 600, TOP, BOTTOM, &mut moved);
    assert_eq!(at, 440);
    // the player drags it from 440 to 100, then the page gets shorter
    assert_eq!(top_for(100, 300, TOP, BOTTOM, &mut moved), 100);
    assert_eq!(moved, None);
}

#[test]
fn a_window_taller_than_the_screen_starts_at_its_top() {
    let mut moved = Moved::default();
    assert_eq!(top_for(300, 2000, 40, BOTTOM, &mut moved), 40);
    assert_eq!(top_for(40, 500, 40, BOTTOM, &mut moved), 300);
}

#[test]
fn the_colour_behind_the_page_is_the_panels() {
    let css = include_str!("../ui/app/app.css");
    let [r, g, b] = BACKGROUND;
    let panel = format!("--panel:#{r:02x}{g:02x}{b:02x};");
    assert!(css.contains(&panel), "app.css has no {panel}");
}
