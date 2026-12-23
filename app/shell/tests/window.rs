//! Where the window opens, where it goes while the page asks for one height after another, and the colours of its
//! background and its edge.
use dlpack_shell::window::{
    BACKGROUND, EDGE, Moved, OPEN_HEIGHT, Screen, WIDTH, opening_place, overlaps, top_for,
};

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

#[test]
fn the_edge_windows_draws_has_the_colour_of_the_pages() {
    let css = include_str!("../ui/app/app.css");
    let [r, g, b] = EDGE;
    let fill = format!("--fill:#{r:02x}{g:02x}{b:02x};");
    assert!(css.contains(&fill), "app.css has no {fill}");
    let rule = css
        .lines()
        .find(|l| l.contains("::after{content:'';position:fixed;inset:0;"));
    let rule = rule.expect("the page's own edge");
    assert!(
        rule.starts_with("body:not([data-framed])::after"),
        "it stays when Windows draws one: {rule}"
    );
    assert!(
        rule.contains("border:1px solid var(--fill)"),
        "another colour or width: {rule}"
    );
}

const fn screen(x: i32, y: i32, width: i32, height: i32) -> Screen {
    Screen { x, y, width, height }
}

#[test]
fn it_opens_in_the_middle_from_left_to_right_and_a_bit_above_it_from_top_to_bottom() {
    // each without its taskbar
    for (name, area, scale, place) in [
        ("1920x1080 at 100%", screen(0, 0, 1920, 1032), 1.0, (680, 296)),
        ("1920x1080 at 125%", screen(0, 0, 1920, 1020), 1.25, (610, 235)),
        ("1920x1080 at 150%", screen(0, 0, 1920, 1008), 1.5, (540, 174)),
        ("1366x768 at 100%", screen(0, 0, 1366, 720), 1.0, (403, 140)),
        ("2560x1440 at 100%", screen(0, 0, 2560, 1392), 1.0, (1000, 476)),
        ("3840x2160 at 150%", screen(0, 0, 3840, 2088), 1.5, (1500, 714)),
        (
            "2368x1332, small taskbar",
            screen(0, 0, 2368, 1300),
            1.0,
            (904, 430),
        ),
    ] {
        assert_eq!(opening_place(area, scale), place, "{name}");
    }
}

#[test]
fn a_taskbar_at_the_top_or_the_side_and_another_screen_move_it_along() {
    assert_eq!(opening_place(screen(0, 48, 1920, 1032), 1.0), (680, 344));
    assert_eq!(opening_place(screen(62, 0, 1858, 1080), 1.0), (711, 320));
    assert_eq!(opening_place(screen(-1920, -200, 1920, 1032), 1.0), (-1240, 96));
}

#[test]
fn a_view_of_the_usual_height_is_centred_where_it_opens() {
    for (area, scale) in [(screen(0, 0, 1920, 1032), 1.0), (screen(0, 72, 3840, 2088), 1.5)] {
        let (x, y) = opening_place(area, scale);
        let (wide, tall) = ((WIDTH * scale) as i32, (OPEN_HEIGHT * scale) as i32);
        let (right, bottom) = (area.x + area.width, area.y + area.height);
        assert_eq!(x - area.x, right - (x + wide), "left and right");
        assert_eq!(y - area.y, bottom - (y + tall), "above and below");
        // so opening it moves nothing
        assert_eq!(top_for(y, tall, area.y, bottom, &mut Moved::default()), y);
    }
}

#[test]
fn on_a_screen_lower_than_an_open_window_it_opens_at_the_top() {
    assert_eq!(opening_place(screen(0, 30, 1280, 400), 1.0), (360, 30));
}

#[test]
fn the_old_windows_place_counts_only_where_a_window_can_be_seen() {
    let screens = [screen(0, 0, 1920, 1080), screen(1920, 0, 2560, 1440)];
    let seen = |x, y| screens.iter().any(|s| overlaps(screen(x, y, 560, 176), *s));
    assert!(seen(680, 296));
    assert!(seen(2600, 900), "on the second screen");
    assert!(seen(-300, 500), "half past the left edge");
    assert!(!seen(-32000, -32000), "where Windows keeps a minimised window");
    assert!(!seen(4480, 100), "on a screen that is gone");
}
