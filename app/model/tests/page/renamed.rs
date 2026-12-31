//! A pack that renames a mod and says what it was called (`was`, `renamed` in the setup): what the window holds
//! by the mod's name, or has been handed from before, goes on under the new one.

use crate::page::{Ask, Page};
use crate::pc::{Who, setup};
use crate::share::paste_setup;
use dlpack_model::{Panel, Picks};
use serde_json::{Value, json};

const OLD: &str = "HUD++";
const NEW: &str = "HUD";

/// `setup` as the engine reads it from a pack that calls HUD++ "HUD".
fn renamed(mut setup: Value) -> Value {
    for m in setup["mods"].as_array_mut().expect("mods") {
        if m["name"] == OLD {
            m["name"] = NEW.into();
        }
    }
    let mods = setup["choices"]["mods"].as_object_mut().expect("picks");
    let on = mods.remove(OLD).expect("the mod is picked");
    mods.insert(NEW.into(), on);
    setup["renamed"] = json!([[OLD, NEW]]);
    setup
}

/// With a newer pack's version, so that it counts as one that came.
fn newer(mut setup: Value) -> Value {
    setup["pack"] = "99.0.0".into();
    setup
}

fn copy_setup(p: &mut Page) -> String {
    p.tab(Panel::Full).press("Copy setup");
    let code = p.asked().into_iter().find_map(|a| match a {
        Ask::Copy(text) => Some(text),
        _ => None,
    });
    code.expect("a text for the clipboard")
}

/// A code with HUD++ switched off.
fn code_without_the_mod() -> String {
    let mut p = Page::open(Who::Yours);
    p.switch(OLD);
    copy_setup(&mut p)
}

#[test]
fn a_switch_of_the_players_stays_on_the_renamed_mod() {
    let mut p = Page::open(Who::Yours);
    p.switch(OLD);
    p.arrives(newer(renamed(setup(Who::Yours))), "18:00");
    assert!(!p.s().has(NEW));
    assert!(!p.s().mods.contains_key(OLD));
}

#[test]
fn what_was_set_aside_comes_back_to_the_renamed_mod() {
    let mut p = Page::open(Who::Yours);
    p.switch(OLD);
    p.press("3 changes from recommended")
        .press("Use everything recommended");
    assert!(p.s().has(OLD), "it is recommended");
    p.arrives(newer(renamed(setup(Who::Yours))), "18:00");
    p.press("Put mine back");
    assert!(!p.s().has(NEW));
    assert!(!p.s().mods.contains_key(OLD));
}

#[test]
fn a_used_setup_gives_back_the_renamed_mod() {
    let code = code_without_the_mod();
    let mut p = Page::open(Who::Yours);
    paste_setup(&mut p, Some(&code));
    p.press("Use this setup");
    assert!(!p.s().has(OLD));
    p.arrives(newer(renamed(setup(Who::Yours))), "18:00");
    p.tab(Panel::Full).press("Put mine back");
    assert!(p.s().has(NEW));
    assert!(!p.s().mods.contains_key(OLD));
}

#[test]
fn a_code_from_before_the_rename_still_says_the_mod() {
    let code = code_without_the_mod();
    let mut p = Page::with(renamed(setup(Who::Yours)));
    paste_setup(&mut p, Some(&code));
    assert_eq!(p.says("Off").as_deref(), Some(NEW));
    assert_eq!(p.says("Left out"), None);
    p.press("Use this setup");
    assert!(!p.s().has(NEW));
}

/// A mod that is a row of choices has "opt:<name>" as its row in a code.
#[test]
fn a_code_from_before_the_rename_still_says_the_choice() {
    let with_choices = |mut setup: Value, name: &str| {
        let row = json!({"mod": name, "id": format!("opt:{name}"), "name": name, "tab": "mods", "group": "qol",
            "rec": "base", "recommended": true, "off": true, "options": [
                {"id": "off", "label": "Off"}, {"id": "base", "label": "One"}, {"id": "two", "label": "Two"}]});
        setup["choiceMods"].as_array_mut().expect("rows").push(row);
        setup["choices"]["options"][name] = "base".into();
        setup
    };
    let mut old = Page::with(with_choices(setup(Who::Yours), OLD));
    old.pick(&format!("opt:{OLD}"), "two");
    let code = copy_setup(&mut old);
    let mut new = renamed(with_choices(setup(Who::Yours), NEW));
    new["choices"]["options"]
        .as_object_mut()
        .expect("options")
        .remove(OLD);
    let mut p = Page::with(new);
    paste_setup(&mut p, Some(&code));
    p.press("Use this setup");
    assert_eq!(p.val(&format!("opt:{NEW}")), "two");
}

/// What the app hands on when it restarts into a new version, from before the pack renamed the mod.
#[test]
fn picks_from_before_a_restart_follow_the_rename() {
    let mut old = Page::open(Who::Yours);
    old.switch(OLD);
    let picks: Picks = old.s().clone();
    let mut p = Page::empty();
    p.load_after_restart(renamed(setup(Who::Yours)), picks);
    assert!(!p.s().has(NEW));
    assert!(!p.s().mods.contains_key(OLD));
}

/// The setup with HUD++ as a row of choices, as a pack has it that made its switch one.
fn as_a_row(mut setup: Value) -> Value {
    setup["mods"]
        .as_array_mut()
        .expect("mods")
        .retain(|m| m["name"] != OLD);
    let row = json!({"mod": OLD, "id": format!("opt:{OLD}"), "name": OLD, "tab": "mods", "group": "qol",
        "rec": "big", "recommended": true, "off": true, "options": [
            {"id": "off", "label": "Off"}, {"id": "slim", "label": "Slim"}, {"id": "big", "label": "Big"}]});
    setup["choiceMods"].as_array_mut().expect("rows").push(row);
    setup["choices"]["options"][OLD] = "slim".into();
    setup
}

/// A code from when the mod was a switch: on is the recommended choice, off is "off", and nothing counts as left out.
#[test]
fn a_code_from_when_the_row_was_a_switch_still_says_it() {
    let on = copy_setup(&mut Page::open(Who::Yours));
    for (code, says) in [(on, "big"), (code_without_the_mod(), "off")] {
        let mut p = Page::with(as_a_row(setup(Who::Yours)));
        assert_eq!(p.val(&format!("opt:{OLD}")), "slim");
        paste_setup(&mut p, Some(&code));
        assert_eq!(p.says("Left out"), None);
        p.press("Use this setup");
        assert_eq!(p.val(&format!("opt:{OLD}")), says);
    }
}
