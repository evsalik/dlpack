//! The player's own mods are read once the first picture is up, and a name the player types is kept.
use crate::common::server::{Server, sha};
use crate::common::{self, need_pack};
use crate::desk::Window;
use crate::mods::pack;
use crate::pc::{Pc, put, turn};
use crate::update::app;
use dlpack_model::view::{RowKey, RowView};
use dlpack_model::{Action, Panel};

/// A mod file with a sound in it and an `addoninfo.txt` whose bytes stand in the file list.
fn vpk(info: &str) -> Vec<u8> {
    let mut tree = Vec::new();
    for (ext, dir, name, held) in [("vsnd_c", "sounds", "mine", ""), ("txt", " ", "addoninfo", info)] {
        for word in [ext, dir, name] {
            tree.extend_from_slice(word.as_bytes());
            tree.push(0);
        }
        tree.extend_from_slice(&crc32fast::hash(held.as_bytes()).to_le_bytes());
        tree.extend_from_slice(&(held.len() as u16).to_le_bytes());
        tree.extend_from_slice(&0x7fffu16.to_le_bytes());
        tree.extend_from_slice(&[0; 8]);
        tree.extend_from_slice(&0xffffu16.to_le_bytes());
        tree.extend_from_slice(held.as_bytes());
        tree.extend_from_slice(&[0, 0]);
    }
    tree.push(0);
    let mut out = Vec::new();
    for n in [0x55aa_1234u32, 2, tree.len() as u32, 0, 0, 0, 0] {
        out.extend_from_slice(&n.to_le_bytes());
    }
    out.extend_from_slice(&tree);
    out
}

fn row(window: &Window) -> RowView {
    let rows = window.desk.view().rows.expect("Your mods").rows;
    let own = rows.into_iter().find(|r| matches!(r.key, RowKey::Skin(_)));
    own.expect("the own mod")
}

fn yours(pc: &Pc) -> Window {
    let mut window = Window::started(pc.with_pack());
    window.desk.act(Action::Toggle(Panel::Yours));
    window
}

#[test]
fn a_typed_name_is_kept_for_the_next_start() {
    need_pack!();
    let _turn = turn();
    let pc = Pc::new("own names");
    put(
        &pc.root.join("game/game/citadel/addons/pak50_dir.vpk"),
        vpk("addontitle \"Bhop timer\""),
    );
    let notes = pc.root.join("own-mods.json");

    let mut window = yours(&pc);
    assert_eq!(row(&window).name, "Bhop timer");
    assert!(!notes.exists(), "nothing is read before the first picture");
    window.desk.painted();
    window.rest();
    assert!(notes.exists());

    let RowKey::Skin(key) = row(&window).key else {
        unreachable!()
    };
    window.desk.act(Action::Rename(key.clone()));
    window.desk.act(Action::Renamed {
        key,
        text: "My timer".into(),
    });
    window.rest();
    window.desk.poll();
    assert_eq!(row(&window).name, "My timer");
    drop(window);

    let window = yours(&pc);
    assert_eq!(row(&window).name, "My timer");
    let what = row(&window).what.expect("the line").text;
    assert_eq!(what, "Changes sounds, pak50");
}

/// Puts a list of names on the server that gives `file` this title.
pub fn publish_names(server: &Server, file: &[u8], title: &str) {
    let text = format!("m1\t{title}\t{:08x}\n", crc32fast::hash(file));
    let name = format!("modnames/{}.txt", &sha(text.as_bytes())[..16]);
    let list = format!(
        "{{\"schema\":1,\"serial\":1,\"file\":{{\"path\":\"{name}\",\"size\":{},\"sha256\":\"{}\"}}}}",
        text.len(),
        sha(text.as_bytes())
    );
    server.put(&format!("raw/{name}"), text);
    server.put("raw/modnames.json", list);
}

#[test]
fn the_list_of_names_comes_after_the_look_and_names_the_own_mod() {
    need_pack!();
    let _turn = turn();
    let (pc, server) = (Pc::new("own names listed"), Server::new());
    server.publish(&pack("1.0.0"), 1, "");
    app(&pc, &server).fetch(&mut |_| {}).unwrap();
    let file = vpk("addontitle \"Bhop timer\"");
    put(&pc.root.join("game/game/citadel/addons/pak50_dir.vpk"), &file);
    publish_names(&server, &file, "From the list");
    server.take_asked();

    let mut window = Window::started(app(&pc, &server));
    window.desk.act(Action::Toggle(Panel::Yours));
    window.desk.painted();
    window.until("the name of the list", |d| {
        let rows = d.view().rows.map(|r| r.rows).unwrap_or_default();
        rows.iter().any(|r| r.name == "From the list")
    });
    assert!(
        row(&window)
            .what
            .expect("the line")
            .text
            .starts_with("From GameBanana. ")
    );
    // nothing about the mod is asked for: the list is read whole and searched here
    let asked = server.take_asked();
    let of_names: Vec<&String> = asked.iter().filter(|p| p.contains("modnames")).collect();
    assert_eq!(of_names.len(), 2, "{asked:?}");
    assert_eq!(of_names[0], "raw/modnames.json");
    assert!(pc.root.join("modnames/names.txt").is_file());
}
