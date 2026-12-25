//! From share-code.js (app 1.3.0), only what the window shows and picks of a code. The text itself (its
//! letters, its check sum, names as hashes, how friends quote and break it, thousands of random setups there
//! and back) is ported with the share code and has its own test vectors there. The codes below were made by
//! the page.

use crate::page::Page;
use crate::pc::{Who, setup, with};
use crate::share::{REST, assert_changes, code, paste_setup};
use dlpack_model::Val;
use serde_json::json;

/// `Mine` with this code pasted.
fn pasted(code: &str) -> Page {
    let mut p = Page::open(Who::Mine);
    paste_setup(&mut p, Some(code));
    p
}

/// share-code.js 7: values of the friend's own mean nothing on another PC. They are not in the code, and
/// those rows are named among what stays.
#[test]
fn a_friends_own_values_are_not_taken_over() {
    let mut p = pasted(code("own values"));
    let stays = "Field of view, Texture resolution (mip bias), Filtering, Draw distance, resolution, \
                 processor type, IAD keybind, 4:3 menu fixes, your own mods";
    assert_changes(
        &p,
        &[
            ("Settings", "Hero voices from 100% to 50%"),
            ("Stays as it is", stays),
        ],
    );
    p.press("Use this setup");
    for (id, own) in [
        ("fov", "1.8"),
        ("textures", "4"),
        ("filter", "bi"),
        ("farz", "6000"),
    ] {
        assert_eq!(p.val(id), own, "{id}");
    }
}

/// share-code.js 2: a row that counts for nothing in the pasted setup stays as it was picked here: snow
/// without Low detail map, the version and colours of Sol without Sol.
#[test]
fn rows_that_count_for_nothing_stay() {
    let mut setup = setup(Who::Mine);
    setup["choices"]["snow"] = json!("falling");
    let mut p = Page::with(setup);
    paste_setup(&mut p, Some(code("low off")));
    assert_changes(&p, &[("Off", "Low detail map"), ("Stays as it is", REST)]);
    p.press("Use this setup");
    assert_eq!(p.s().word("snow"), "falling");

    paste_setup(&mut p, Some(code("game light")));
    assert_eq!(
        p.says("Settings").as_deref(),
        Some("Lighting from Project Sol to Game default")
    );
    p.press("Use this setup");
    assert_eq!((p.s().word("solv"), p.s().word("solc")), ("1.2", "today"));
}

/// share-code.js 8: a code carries the switches for what the pack hides.
#[test]
fn the_switches_come_with_the_code() {
    let mut p = Page::open(Who::Same);
    paste_setup(&mut p, Some(code("switches")));
    let on = "Small things far away, Complete effects, Trooper and boss glow";
    assert_changes(&p, &[("On", on), ("Stays as it is", REST)]);
    p.press("Use this setup");
    for (id, v) in [
        ("far", "on"),
        ("heroes", "off"),
        ("effects", "on"),
        ("glow", "on"),
    ] {
        assert_eq!(p.s().see.get(id).map(String::as_str), Some(v), "{id}");
    }
}

/// share-code.js 8: a code from before the switches leaves them, and names them.
#[test]
fn an_older_code_leaves_the_switches() {
    let mut setup = setup(Who::Mine);
    setup["choices"]["see"] = json!({"far": "on", "heroes": "on", "effects": "off", "glow": "off"});
    let mut p = Page::with(setup);
    let see = p.s().see.clone();
    paste_setup(&mut p, Some(code("before switches")));
    let stays = "Small things far away, Full hero models, Complete effects, Trooper and boss glow, \
                 resolution, processor type, IAD keybind, 4:3 menu fixes, your own mods";
    assert_changes(
        &p,
        &[
            ("Settings", "Field of view from 1.8 to 2"),
            ("Stays as it is", stays),
        ],
    );
    p.press("Use this setup");
    assert_eq!(p.s().see, see);
}

/// share-code.js 5 and 8: what this pack does not have is only a loss when it was on: three switches count,
/// the fourth, which is off, does not, nor does a mod that is off.
#[test]
fn what_was_off_is_no_loss() {
    let mut p = Page::with(with(setup(Who::Mine), json!({"switches": []})));
    paste_setup(&mut p, Some(code("switches fov")));
    assert_changes(
        &p,
        &[
            ("Settings", "Field of view from 1.8 to 2"),
            ("Left out", "3 picks your pack doesn't have."),
            ("Stays as it is", REST),
        ],
    );
    let p = pasted(code("gone off"));
    assert_eq!(
        p.says("Paste setup").as_deref(),
        Some("You already have this setup picked.")
    );
    assert_eq!(p.says("Left out"), None);
}

/// share-code.js 7: a code has the field of view with two digits. A player's own with more digits is the same
/// one and is left alone.
#[test]
fn a_field_of_view_with_more_digits_is_left_alone() {
    let mut setup = setup(Who::Mine);
    setup["choices"]["fov"] = json!(1.77778);
    let mut p = Page::with(setup);
    paste_setup(&mut p, Some(code("two digits")));
    assert_eq!(
        p.says("Paste setup").as_deref(),
        Some("You already have this setup picked.")
    );
    assert_eq!(p.s().get("fov"), Some(&Val::Num(1.77778)));
}
