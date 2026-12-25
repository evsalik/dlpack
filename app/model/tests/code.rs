//! The share code of the model's setup.

use dlpack_model::{Action, Model, Setup};
use dlpack_setup_code as code;
use serde_json::json;

fn model() -> Model {
    let setup: Setup = serde_json::from_value(json!({
        "found": true,
        "pack": "6.6.1",
        "now": "2560×1440",
        "sol": true,
        "mods": [
            {"name": "HUD++", "group": "fps", "tab": "mods", "start": true, "recommended": true},
            {"name": "Kill sounds", "group": "qol", "tab": "mods", "start": false},
            {"name": "4:3 menu fixes", "group": "qol", "tab": "mods", "start": true, "recommended": true, "at": ["4:3"]},
        ],
        "choices": {"fresh": true, "now": "2560×1440", "res": "keep", "fov": 2.4, "light": "brighter", "low": "on",
            "snow": "ground", "textures": 4, "filter": "bi", "shader": "low", "farz": "6000", "voice": 100,
            "mods": {"HUD++": true, "Kill sounds": false, "4:3 menu fixes": false}},
    }))
    .unwrap();
    let mut model = Model::new();
    model.apply(Action::Load {
        setup: Box::new(setup),
        picks: None,
    });
    model
}

#[test]
fn a_code_carries_the_picks_to_another_setup() {
    let mut from = model();
    from.apply(Action::Pick {
        id: "light".into(),
        value: "sol".into(),
    });
    from.apply(Action::Pick {
        id: "textures".into(),
        value: 2.into(),
    });
    from.apply(Action::Flip("low".into()));
    from.apply(Action::Mod("Kill sounds".into()));
    from.apply(Action::Fov(1.9));
    let text = from.share_code();
    assert!(text.starts_with("DLP"), "{text}");

    let to = model();
    let code = code::read(&format!("try this: {text} thanks")).unwrap();
    let used = to.with_code(&code);
    assert_eq!(used.unknown, 0);
    let s = &used.next.s;
    assert!(s.is("light", "sol") && s.is("low", "off") && s.has("Kill sounds"));
    // the mip bias is a number in a setup, also when it comes out of a code
    assert_eq!(s.get("textures"), Some(&2.into()));
    assert_eq!(s.fov(), 1.9);
    // the setup it was asked of is as it was
    assert!(to.s.is("light", "brighter"));
}

#[test]
fn what_belongs_to_the_pc_stays() {
    let mut from = model();
    from.apply(Action::Pick {
        id: "res".into(),
        value: "1440x1080".into(),
    });
    from.apply(Action::Flip("bind".into()));
    let code = code::read(&from.share_code()).unwrap();
    let s = model().with_code(&code).next.s;
    assert!(s.is("res", "keep") && s.is("bind", "off"));
    // a mod for one shape of picture stays with the player's own resolution
    assert!(!s.has("4:3 menu fixes"));
}
