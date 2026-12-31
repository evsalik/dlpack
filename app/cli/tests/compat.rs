//! Do the pack's mods work together in every state the app can produce? Nothing is installed and no game is needed:
//! the app's own planner runs on a made-up PC, and the files it would write are held against each other.
//!
//!   cargo test --release -p dlp-plan --test compat
//!   DLPACK_PACK=<dir with manifest.json> ...   checks another pack than the repository's
//!
//! What it cannot see: how a layout or a style looks in the game. Those meetings are listed in compat/expected.json
//! with "look" and have to be seen there.
#[path = "compat/check.rs"]
mod check;
#[path = "compat/world.rs"]
mod world;

use check::{findings, findings_given};
use world::{Pack, vpk};

fn assert_found(pack: &Pack, needle: &str) {
    let found = findings(pack);
    assert!(
        found.iter().any(|f| f.contains(needle)),
        "expected a finding with {needle:?}, got:\n{}",
        found.join("\n")
    );
}

#[test]
fn every_state_of_the_pack_is_clean() {
    let found = findings(&Pack::from_repository("real"));
    assert!(
        found.is_empty(),
        "{} findings:\n{}",
        found.len(),
        found.join("\n")
    );
}

#[test]
fn catches_two_mods_editing_one_layout() {
    let pack = Pack::from_repository("layout");
    let style: &[u8] = b"x";
    pack.add_mod(
        "pak60_dir.vpk",
        vpk(&[("panorama/styles/hud_event_indicator.vcss_c", style)]),
        true,
    );
    assert_found(&pack, "SAME FILE pak01_dir.vpk + pak60_dir.vpk");
}

#[test]
fn catches_a_variant_that_takes_another_mods_file() {
    let pack = Pack::from_repository("variant");
    pack.write(
        "width/pak03_2x.vpk",
        &vpk(&[("particles/generic/spirit_orb_ambient_model.vpcf_c", b"x")]),
    );
    assert_found(&pack, "SAME FILE pak03_dir.vpk + pak09_dir.vpk");
}

#[test]
fn catches_a_mod_that_reaches_into_another_mod() {
    let pack = Pack::from_repository("needs");
    pack.add_mod(
        "pak60_dir.vpk",
        vpk(&[(
            "panorama/layout/pak60.vxml_c",
            &resource("s2r://panorama/styles/pak61.vcss_c"),
        )]),
        false,
    );
    pack.add_mod(
        "pak61_dir.vpk",
        vpk(&[("panorama/styles/pak61.vcss_c", b"x")]),
        false,
    );
    assert_found(&pack, "REACHES pak60_dir.vpk -> pak61_dir.vpk");
}

#[test]
fn catches_two_controls_writing_one_line() {
    let pack = Pack::from_repository("lines");
    pack.edit_manifest(|m| {
        let controls = m["quality"]["controls"].as_array_mut().unwrap();
        let first = controls[0]["positions"][1]["gameinfo"].clone();
        let (name, _) = first.as_object().unwrap().iter().next().unwrap();
        let name = name.clone();
        for p in controls[1]["positions"].as_array_mut().unwrap() {
            p["gameinfo"][&name] = "7".into();
        }
    });
    assert_found(&pack, "ONE LINE");
}

#[test]
fn catches_a_variant_file_that_is_missing() {
    let pack = Pack::from_repository("missing");
    pack.remove("flash/pak08_classic.vpk");
    assert_found(&pack, "PLAN ERROR");
}

#[test]
fn catches_two_mods_on_one_number() {
    let pack = Pack::from_repository("number");
    pack.edit_manifest(|m| {
        let mut twin = m["mods"][0].clone();
        twin["name"] = "Twin".into();
        m["mods"].as_array_mut().unwrap().push(twin);
    });
    assert_found(&pack, "ONE NUMBER");
}

#[test]
fn catches_a_mod_left_without_the_mod_it_needs() {
    let pack = Pack::from_repository("without");
    // as if the flat bars could not do without HUD++: HUD++ can be switched off while the bars stay on
    let expected = include_str!("compat/expected.json").replace(
        r#"{"from": "pak10", "to": "pak02", "#,
        r#"{"from": "pak10", "to": "pak02", "needs": true, "#,
    );
    let found = findings_given(&pack, &expected);
    assert!(
        found.iter().any(|f| f.starts_with("NEEDS pak10 -> pak02")),
        "{}",
        found.join("\n")
    );
}

/// A compiled resource holding one text in its DATA block.
fn resource(data: &str) -> Vec<u8> {
    let mut out = Vec::new();
    for n in [0u32, 0x0000_000c, 8, 1] {
        out.extend(n.to_le_bytes());
    }
    out.extend(b"DATA");
    out.extend(8u32.to_le_bytes()); // offset, from here
    out.extend((data.len() as u32).to_le_bytes());
    out.extend(data.as_bytes());
    out
}
