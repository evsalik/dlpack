//! Where a part answers a press beyond what is drawn of it, and that no two parts share a pixel.

use dlpack_kit::gpui::{
    self, App, Context, IntoElement, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, Render,
    TestAppContext, VisualTestContext, Window, point, px,
};
use dlpack_kit::gpui::{ElementId, prelude::*};
use dlpack_kit::{
    ChoiceRow, Key, Kit, KitOptions, Label, Plates, Slider, SliderRow, SwitchRow, Tabs, Type, root, spot,
};

/// The left edge of every part, and how wide a row is.
const X: f32 = 100.0;
const WIDE: f32 = 504.0;
const TABS: f32 = 20.0;
const GROUPS: f32 = 90.0;
const CHOICES: f32 = 150.0;
const SWITCH: f32 = 210.0;
const HALVES: f32 = 270.0;
const SLIDER: f32 = 340.0;
const TRACK: f32 = 400.0;

const NAMES: [&str; 4] = ["Map", "Graphics", "Sound", "Full list"];
const KINDS: [&str; 3] = ["Performance", "Interface", "Sound"];
const SNOW: [&str; 3] = ["None", "On the ground", "Falling too"];

#[derive(Default)]
struct Page {
    pressed: Vec<String>,
}

/// Notes what was pressed: which part, and which of its places.
fn said(what: &'static str, cx: &Context<Page>) -> impl Fn(&usize, &mut Window, &mut App) + use<> {
    let page = cx.entity().downgrade();
    move |n, _, cx| {
        let _ = page.update(cx, |page, _| page.pressed.push(format!("{what} {n}")));
    }
}

impl Render for Page {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Kit::of(cx).frame(window);
        let flip = |id: &'static str, cx: &mut Context<Self>| {
            SwitchRow::new(id, id)
                .hint(id)
                .on_flip(cx.listener(move |this, _, _, _| this.pressed.push(id.into())))
        };
        root(window, cx)
            .size_full()
            .child(spot(
                X,
                TABS,
                Tabs::thick("tabs")
                    .tabs(NAMES)
                    .spread(WIDE)
                    .on_pick(said("tab", cx)),
            ))
            .child(spot(
                X,
                GROUPS,
                Tabs::thin("groups")
                    .tabs(KINDS)
                    .open(Some(0))
                    .on_pick(said("group", cx)),
            ))
            .child(spot(
                X,
                CHOICES,
                ChoiceRow::new(
                    "snow",
                    "Snow",
                    Plates::new("plates").choices(SNOW).on_pick(said("snow", cx)),
                ),
            ))
            .child(spot(X, SWITCH, flip("switch", cx)))
            .child(spot(X, HALVES, flip("left", cx).half()))
            .child(spot(X + 268.0, HALVES, flip("right", cx).half()))
            .child(spot(
                X,
                SLIDER,
                SliderRow::new(
                    "voices",
                    "Voices",
                    Slider::new("voice", 4).at(1).on_slide(said("voice", cx)),
                )
                .value("75%"),
            ))
            .child(spot(
                X,
                TRACK,
                Slider::new("far", 11)
                    .width(416.0)
                    .at(5)
                    .labels([Label::new(0, "Near"), Label::new(10, "Far")])
                    .on_slide(said("far", cx)),
            ))
    }
}

fn page(cx: &mut TestAppContext) -> (gpui::Entity<Page>, VisualTestContext) {
    dlpack_kit::watch_text();
    cx.update(|cx| Kit::install(cx, KitOptions::default()).expect("the kit"));
    let (page, mut cx) = cx.add_window_view(|_, _| Page::default());
    cx.update(|window, _| window.activate_window());
    frames(&mut cx);
    (page, cx)
}

fn frames(cx: &mut VisualTestContext) {
    for _ in 0..3 {
        cx.run_until_parked_with_frame();
    }
}

/// What a press at `x`, `y` does, and a line for every part that the pointer is on there.
fn click(page: &gpui::Entity<Page>, cx: &mut VisualTestContext, x: f32, y: f32) -> String {
    page.update(cx, |page, _| page.pressed.clear());
    let at = point(px(x), px(y));
    cx.simulate_mouse_move(at, None, Modifiers::default());
    cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::default());
    frames(cx);
    page.read_with(cx, |page, _| page.pressed.join(", "))
}

fn width(cx: &mut VisualTestContext, words: &str, ty: Type) -> f32 {
    cx.update(|window, cx| Kit::of(cx).width(window, words, ty))
}

/// Left and right edge of every name in a line of tabs `gap` apart.
fn names(cx: &mut VisualTestContext, all: &[&str], ty: Type, gap: f32) -> Vec<(f32, f32)> {
    let mut x = X;
    let edges = all.iter().map(|name| {
        let left = x;
        x += width(cx, name, ty) + gap;
        (left, x - gap)
    });
    edges.collect()
}

#[gpui::test]
fn tabs_share_the_room_between_them_and_take_16_px_beside_them_at_most(cx: &mut TestAppContext) {
    let (page, cx) = &mut page(cx);
    let mut at = names(cx, &NAMES, Type::NAME, 26.0);
    let last = width(cx, NAMES[3], Type::NAME);
    at[3] = (X + WIDE - last, X + WIDE);
    let y = TABS + 24.0;
    for (x, wanted) in [
        (at[0].0 - 17.0, ""),
        (at[0].0 - 15.0, "tab 0"),
        (at[0].1 + 12.0, "tab 0"),
        (at[1].0 - 12.0, "tab 1"),
        (at[1].1 + 12.0, "tab 1"),
        (at[2].0 - 12.0, "tab 2"),
        // the last one stands apart
        (at[2].1 + 15.0, "tab 2"),
        (at[2].1 + 17.0, ""),
        (at[3].0 - 17.0, ""),
        (at[3].0 - 15.0, "tab 3"),
        (at[3].1 + 15.0, "tab 3"),
        (at[3].1 + 17.0, ""),
    ] {
        assert_eq!(click(page, cx, x, y), wanted, "{x}");
    }

    let at = names(cx, &KINDS, Type::BODY, 22.0);
    for (x, wanted) in [
        (at[0].0 - 15.0, "group 0"),
        (at[0].1 + 10.0, "group 0"),
        (at[1].0 - 10.0, "group 1"),
        (at[2].1 + 15.0, "group 2"),
        (at[2].1 + 17.0, ""),
    ] {
        assert_eq!(click(page, cx, x, GROUPS + 19.0), wanted, "{x}");
    }
}

/// Only what shows something else answers that early: a switch, a choice and a button wait for the release, so that
/// a press can still be pulled away.
#[gpui::test]
fn a_tab_answers_when_the_mouse_button_goes_down_and_the_rest_when_it_is_let_go(cx: &mut TestAppContext) {
    let (page, cx) = &mut page(cx);
    let down = |cx: &mut VisualTestContext, at, button, click_count| {
        page.update(cx, |page, _| page.pressed.clear());
        cx.simulate_mouse_move(at, None, Modifiers::default());
        cx.simulate_event(MouseDownEvent {
            button,
            position: at,
            modifiers: Modifiers::default(),
            click_count,
            first_mouse: false,
        });
        let now = page.read_with(cx, |page, _| page.pressed.join(", "));
        frames(cx);
        cx.simulate_event(MouseUpEvent {
            button,
            position: at,
            modifiers: Modifiers::default(),
            click_count,
        });
        frames(cx);
        (now, page.read_with(cx, |page, _| page.pressed.join(", ")))
    };
    let (tab, group) = (
        point(px(X + 5.0), px(TABS + 24.0)),
        point(px(X + 5.0), px(GROUPS + 19.0)),
    );
    for (at, name) in [(tab, "tab 0"), (group, "group 0")] {
        let once = (name.to_string(), name.to_string());
        assert_eq!(down(cx, at, MouseButton::Left, 1), once);
        // the second press of a double click does not take back what the first one did
        assert_eq!(down(cx, at, MouseButton::Left, 2), Default::default(), "{name}");
        assert_eq!(down(cx, at, MouseButton::Left, 3), once);
        assert_eq!(down(cx, at, MouseButton::Right, 1), Default::default(), "{name}");
    }
    for (x, y, name) in [
        (X + 5.0, SWITCH + 20.0, "switch"),
        (X + WIDE - 20.0, CHOICES + 20.0, "snow 2"),
    ] {
        let now = down(cx, point(px(x), px(y)), MouseButton::Left, 1);
        assert_eq!(now, (String::new(), name.to_string()));
    }
    // and by the keyboard, which has no press of its own
    for keys in ["enter", "space"] {
        page.update(cx, |page, _| page.pressed.clear());
        cx.update(|window, cx| {
            let key = Tabs::key("tabs", 1);
            Kit::of(cx).focus_handle(key, cx).focus(window, cx)
        });
        cx.simulate_keystrokes(keys);
        frames(cx);
        assert_eq!(
            page.read_with(cx, |page, _| page.pressed.join(", ")),
            "tab 1",
            "{keys}"
        );
    }
}

/// What comes under a pointer that nobody has moved is not what the player points at.
#[gpui::test]
fn a_parked_pointer_points_at_nothing_until_it_moves_or_is_pressed(cx: &mut TestAppContext) {
    let (_page, cx) = &mut page(cx);
    // whether the row is pointed at, and what the foot line says
    let pointed = |id: &'static str, cx: &mut VisualTestContext| {
        frames(cx);
        cx.update(|_, cx| {
            let (kit, key) = (Kit::of(cx), Key::new(&ElementId::from(id)));
            (kit.hovered(key), kit.hint().map(|hint| hint.to_string()))
        })
    };
    let (silent, speaks) = ((false, None), |id: &str| (true, Some(id.to_string())));
    let at = |by: f32| point(px(X + 20.0 + by), px(SWITCH + 20.0));
    cx.simulate_mouse_move(at(0.0), None, Modifiers::default());
    assert_eq!(pointed("switch", cx), speaks("switch"));
    cx.update(|window, cx| Kit::of(cx).park(window));
    assert_eq!(pointed("switch", cx), silent);
    // a hand that trembles
    cx.simulate_mouse_move(at(3.0), None, Modifiers::default());
    assert_eq!(pointed("switch", cx), silent);
    cx.simulate_mouse_move(at(8.0), None, Modifiers::default());
    assert_eq!(pointed("switch", cx), speaks("switch"));

    cx.update(|window, cx| Kit::of(cx).park(window));
    assert_eq!(pointed("switch", cx), silent);
    cx.simulate_mouse_down(at(8.0), MouseButton::Left, Modifiers::default());
    assert_eq!(pointed("switch", cx), speaks("switch"));
    cx.simulate_mouse_up(at(8.0), MouseButton::Left, Modifiers::default());

    // on its way to another row it says what that one is about
    cx.update(|window, cx| Kit::of(cx).park(window));
    cx.simulate_mouse_move(point(px(X + 20.0), px(HALVES + 20.0)), None, Modifiers::default());
    assert!(!pointed("switch", cx).0);
    assert_eq!(pointed("left", cx), speaks("left"));
}

#[gpui::test]
fn a_choice_takes_the_whole_height_of_its_row_and_leaves_no_gap(cx: &mut TestAppContext) {
    let (page, cx) = &mut page(cx);
    let wide: Vec<f32> = SNOW
        .iter()
        .map(|name| width(cx, name, Type::BODY) + 24.0)
        .collect();
    let right = X + WIDE;
    let third = right - wide[2];
    let second = third - 2.0 - wide[1];
    for y in [CHOICES + 1.0, CHOICES + 21.0, CHOICES + 41.0] {
        assert_eq!(click(page, cx, third + 20.0, y), "snow 2", "{y}");
        assert_eq!(click(page, cx, second + 20.0, y), "snow 1", "{y}");
        assert_eq!(click(page, cx, third - 0.2, y), "snow 2", "{y}");
        assert_eq!(click(page, cx, third - 1.8, y), "snow 1", "{y}");
    }
    for y in [CHOICES - 1.0, CHOICES + 43.0] {
        assert_eq!(click(page, cx, third + 20.0, y), "", "{y}");
    }
}

#[gpui::test]
fn a_row_answers_as_far_as_its_light_reaches(cx: &mut TestAppContext) {
    let (page, cx) = &mut page(cx);
    let (y, half) = (SWITCH + 20.0, HALVES + 20.0);
    for (x, y, wanted) in [
        (X - 11.0, y, ""),
        (X - 9.0, y, "switch"),
        (X + WIDE + 9.0, y, "switch"),
        (X + WIDE + 11.0, y, ""),
        (X - 9.0, half, "left"),
        (X + 236.0 + 9.0, half, "left"),
        (X + 252.0, half, ""),
        (X + 268.0 - 9.0, half, "right"),
        (X + WIDE + 9.0, half, "right"),
    ] {
        assert_eq!(click(page, cx, x, y), wanted, "{x} {y}");
    }
    // the rows that only light up do so in the same place, or the light would jump at the margin
    for (name, y) in [("snow", CHOICES), ("voices", SLIDER), ("switch", SWITCH)] {
        for (x, lit) in [(X - 9.0, true), (X + WIDE + 9.0, true), (X - 11.0, false)] {
            cx.simulate_mouse_move(point(px(x), px(y + 20.0)), None, Modifiers::default());
            frames(cx);
            let hovered = cx.update(|_, cx| Kit::of(cx).hovered(Key::new(&ElementId::from(name))));
            assert_eq!(hovered, lit, "{name} {x}");
        }
    }
}

#[gpui::test]
fn a_slider_takes_a_press_over_its_whole_strip_and_past_its_ends(cx: &mut TestAppContext) {
    let (page, cx) = &mut page(cx);
    // the value takes 38 px and 12 before it, the track is 190 wide
    let left = X + WIDE - 50.0 - 190.0;
    for (x, y, wanted) in [
        (left + 180.0, SLIDER + 1.0, "voice 3"),
        (left + 180.0, SLIDER + 41.0, "voice 3"),
        (left - 7.0, SLIDER + 20.0, "voice 0"),
        (left + 197.0, SLIDER + 20.0, "voice 3"),
        (left + 180.0, SLIDER - 1.0, ""),
        (left + 180.0, SLIDER + 43.0, ""),
        (left - 9.0, SLIDER + 20.0, ""),
        (left + 199.0, SLIDER + 20.0, ""),
        // with words under the track it goes down to them, and they answer themselves
        (X + 60.0, TRACK - 8.0, "far 1"),
        (X + 60.0, TRACK + 26.0, "far 1"),
        (X + 60.0, TRACK + 28.0, ""),
        (X + 5.0, TRACK + 28.0, "far 0"),
    ] {
        assert_eq!(click(page, cx, x, y), wanted, "{x} {y}");
    }
}
