//! The window's Rust side against a made-up game and Steam folder in a temp dir.
//! Needs a pack, see common/mod.rs.
mod common;
use common::{need_pack, zip_bytes};
use dlpack_shell::pack::{self, Pack};
use dlpack_shell::run::{self, Reply};
use dlpack_shell::setup::{Choices, MARKER, Options, Session, Setup};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, OnceLock};

/// Installs share one lock file, so the tests that install take turns.
static ONE: Mutex<()> = Mutex::new(());

fn turn() -> MutexGuard<'static, ()> {
    ONE.lock().unwrap_or_else(|p| p.into_inner())
}

fn temp(tag: &str) -> PathBuf {
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("dlp-shell-test-{}-{n}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn pack_dir() -> PathBuf {
    static DIR: OnceLock<PathBuf> = OnceLock::new();
    DIR.get_or_init(|| pack::unpack_zip(zip_bytes().unwrap(), &temp("pack")).unwrap())
        .clone()
}

fn put(path: &Path, bytes: impl AsRef<[u8]>) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, bytes).unwrap();
}

const STOCK_GI: &str = "\"GameInfo\"\r\n{\r\n\tgame\t\t\"citadel\"\r\n\tFileSystem\r\n\t{\r\n\t\tSearchPaths\r\n\t\t{\r\n\t\t\tGame\t\t\t\tcitadel\r\n\t\t\tGame\t\t\t\tcore\r\n\t\t}\r\n\t}\r\n\tEngine2\r\n\t{\r\n\t\t\"UserSettingsPathID\"\t\t\"USRLOCAL\"\r\n\t}\r\n\tConVars\r\n\t{\r\n\t\t\"fps_max\"\t\t\"400\"\r\n\t}\r\n}\r\n";

const VIDEO: &[(&str, &str)] = &[
    ("Version", "20"),
    ("setting.knowndevice", "1"),
    ("setting.defaultres", "3840"),
    ("setting.defaultresheight", "2160"),
    ("setting.refreshrate_numerator", "144000"),
    ("setting.refreshrate_denominator", "1001"),
    ("setting.fullscreen", "1"),
    ("setting.fps_max", "0"),
    ("setting.r_texture_stream_mip_bias", "4"),
    ("setting.r_citadel_shader_quality", "0"),
];

struct Pc {
    root: PathBuf,
}

/// Each practice PC takes a few hundred MB once a pack is in it.
impl Drop for Pc {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

impl Pc {
    fn new(tag: &str) -> Pc {
        let root = temp(tag);
        put(&root.join(MARKER), "");
        put(&root.join("game/game/citadel/gameinfo.gi"), STOCK_GI);
        std::fs::create_dir_all(root.join("game/game/citadel/cfg")).unwrap();
        std::fs::create_dir_all(root.join("game/game/citadel/addons")).unwrap();
        let mut video = String::from("\"video.cfg\"\r\n{\r\n");
        for (k, v) in VIDEO {
            video += &format!("\t\"{k}\"\t\t\"{v}\"\r\n");
        }
        video += "}\r\n";
        let pc = Pc { root };
        put(&pc.video(), video);
        pc
    }
    fn video(&self) -> PathBuf {
        self.root.join("steam/userdata/1001/1422450/local/cfg/video.txt")
    }
    fn citadel(&self) -> PathBuf {
        self.root.join("game/game/citadel")
    }
    fn addon(&self, name: &str) -> PathBuf {
        self.citadel().join("addons").join(name)
    }
    fn set_video(&self, key: &str, value: &str) {
        let text = std::fs::read_to_string(self.video()).unwrap();
        let out: Vec<String> = text
            .lines()
            .map(|l| {
                if l.contains(&format!("\"{key}\"")) {
                    format!("\t\"{key}\"\t\t\"{value}\"")
                } else {
                    l.to_string()
                }
            })
            .collect();
        put(&self.video(), out.join("\r\n"));
    }
    fn session(&self) -> Session {
        let options = Options {
            sandbox: Some(self.root.clone()),
            ..Options::default()
        };
        Session::new(options, pack_dir()).unwrap()
    }
    /// Every file of the game and Steam folders.
    fn files(&self) -> BTreeMap<PathBuf, Vec<u8>> {
        fn walk(dir: &Path, out: &mut BTreeMap<PathBuf, Vec<u8>>) {
            for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
                if e.path().is_dir() {
                    walk(&e.path(), out);
                } else {
                    out.insert(e.path(), std::fs::read(e.path()).unwrap());
                }
            }
        }
        let mut out = BTreeMap::new();
        walk(&self.root.join("game"), &mut out);
        walk(&self.root.join("steam"), &mut out);
        out
    }
}

/// A mod file listing `paths`, with no data behind them.
fn vpk(paths: &[String]) -> Vec<u8> {
    let mut tree = Vec::new();
    for p in paths {
        let (dir, file) = p.rsplit_once('/').unwrap();
        let (name, ext) = file.rsplit_once('.').unwrap();
        for s in [ext, dir, name] {
            tree.extend_from_slice(s.as_bytes());
            tree.push(0);
        }
        tree.extend_from_slice(&7u32.to_le_bytes());
        tree.extend_from_slice(&0u16.to_le_bytes());
        tree.extend_from_slice(&0x7fffu16.to_le_bytes());
        tree.extend_from_slice(&0u32.to_le_bytes());
        tree.extend_from_slice(&0u32.to_le_bytes());
        tree.extend_from_slice(&0xffffu16.to_le_bytes());
        tree.push(0);
        tree.push(0);
    }
    tree.push(0);
    let mut out = Vec::new();
    for n in [0x55aa_1234u32, 2, tree.len() as u32, 0, 0, 0, 0] {
        out.extend_from_slice(&n.to_le_bytes());
    }
    out.extend_from_slice(&tree);
    out
}

fn hero(name: &str, seed: u32) -> Vec<u8> {
    vpk(&[
        format!("models/heroes_wip/{name}/a{seed}.vmdl_c"),
        format!("models/heroes_wip/{name}/b{seed}.vmdl_c"),
    ])
}

fn choices(s: &Setup) -> Choices {
    serde_json::from_value(s.choices.clone()).unwrap()
}

fn install(session: &mut Session, c: &Choices) -> Reply {
    let mut shares = Vec::new();
    let reply = run::install(session, c, &mut |step| shares.push(step.share));
    assert!(
        shares.windows(2).all(|w| w[0] <= w[1]),
        "the bar went back: {shares:?}"
    );
    reply
}

#[cfg(not(feature = "practice-only"))]
fn installed(session: &mut Session, c: &Choices) -> Setup {
    let reply = install(session, c);
    assert!(reply.ok, "{}: {}", reply.title, reply.why);
    session.setup("test")
}

#[test]
fn first_install_setup() {
    need_pack!();
    let pc = Pc::new("first");
    let s = pc.session().setup("test");
    assert!(s.found && s.practice);
    assert!(s.path.ends_with("game"), "{}", s.path);
    assert_eq!(s.now, "3840×2160");
    assert_eq!(s.hz, 144);
    assert_eq!(s.choices["fresh"], json!(true));
    assert_eq!(s.choices["hide"], json!("on"));
    let c = choices(&s);
    for m in &s.mods {
        assert!(c.mods.contains_key(&m.name), "{}", m.name);
    }
    assert!(c.mods.values().all(|on| *on));
    assert_eq!(
        (
            c.thick.as_str(),
            c.flash.as_str(),
            c.light.as_str(),
            c.low.as_str(),
            c.snow.as_str()
        ),
        ("1.5", "full", "brighter", "on", "ground"),
        "{}",
        s.choices
    );
    assert_eq!(
        (c.textures.clone(), c.filter.as_str(), c.shader.as_str()),
        (json!(4), "bi", "low"),
        "{}",
        s.choices
    );
    assert_eq!(
        (
            c.voice,
            c.bind.as_str(),
            c.cpu.as_str(),
            c.farz.as_str(),
            c.ext.as_str()
        ),
        (100, "off", "auto", "6000", "3500")
    );
    assert!(
        s.skins.is_empty() && s.sol_versions.len() >= 2 && s.resolutions.len() == 2,
        "{:?} {:?}",
        s.sol_versions,
        s.resolutions
    );
}

#[cfg(not(feature = "practice-only"))]
mod installs {
    use super::*;

    /// The keys that say what is in the game, without the ones about where it was read from.
    fn picks(s: &Setup) -> Value {
        let mut v = s.choices.clone();
        let m = v.as_object_mut().unwrap();
        m.remove("fresh");
        // the size the game runs at is what "keep" means afterwards
        m.remove("now");
        m.remove("res");
        v
    }

    #[test]
    fn found_choices_install_and_read_back_and_change_nothing_the_second_time() {
        need_pack!();
        let _t = turn();
        let pc = Pc::new("same");
        let mut session = pc.session();
        let first = session.setup("test");
        let second = installed(&mut session, &choices(&first));
        assert_eq!(second.choices["fresh"], json!(false));
        assert_eq!(picks(&second), picks(&first));
        assert!(pc.addon("pak13_dir.vpk").is_file());
        let before = pc.files();
        let third = installed(&mut session, &choices(&second));
        assert_eq!(picks(&third), picks(&second));
        let after = pc.files();
        let changed: Vec<_> = before
            .keys()
            .chain(after.keys())
            .filter(|k| before.get(*k) != after.get(*k))
            .collect();
        assert!(
            changed.iter().all(|p| p.to_string_lossy().ends_with(".json")),
            "{changed:?}"
        );
    }

    /// Two of the pack's mods that are on, whatever today's pack calls them.
    fn two_mods(c: &Choices) -> (String, String) {
        let mut names = c.mods.iter().filter(|m| *m.1).map(|m| m.0.clone());
        (names.next().unwrap(), names.next().unwrap())
    }

    fn check(tag: &str, edit: impl FnOnce(&mut Choices)) {
        need_pack!();
        let _t = turn();
        let pc = Pc::new(tag);
        let mut session = pc.session();
        let mut wanted = choices(&session.setup("test"));
        edit(&mut wanted);
        let got = choices(&installed(&mut session, &wanted));
        // a size that is in the game now reads back as that preset, custom size or "keep"
        let size = |c: &Choices, now: &str| match c.res.as_str() {
            "keep" => now.replace('×', "x"),
            "custom" => format!("{}x{}", c.cw, c.ch),
            r => r.to_string(),
        };
        let now = session.setup("test").now;
        if wanted.res != "keep" {
            assert_eq!(size(&got, &now), size(&wanted, &now), "res");
        }
        let strip = |c: &Choices| {
            let mut v = serde_json::to_value(c).unwrap();
            let m = v.as_object_mut().unwrap();
            for k in ["res", "cw", "ch"] {
                m.remove(k);
            }
            // Auto and the value it would write are the same files, so they read back as Auto
            // (here the processor is unknown, and Auto writes the pack's 4)
            if c.cpu == "4" || c.cpu == "auto" {
                m.remove("cpu");
            }
            // without the low detail map there is no snow to choose
            if c.low == "off" {
                m.remove("snow");
            }
            // these count only while their mod is on
            if c.mods.get("Thicker outlines") == Some(&false) {
                m.remove("thick");
            }
            if c.mods.get("Headshot-only hit flash") == Some(&false) {
                m.remove("flash");
            }
            v
        };
        assert_eq!(strip(&got), strip(&wanted));
        // and once more from what was read: the same again
        assert_eq!(
            strip(&choices(&installed(&mut session, &got))),
            strip(&wanted),
            "second install"
        );
    }

    #[test]
    fn non_default_picks_one_way() {
        need_pack!();
        check("picks1", |c| {
            let (first, second) = two_mods(c);
            c.mods.insert(first, false);
            c.mods.insert(second, false);
            c.thick = "2".into();
            c.flash = "classic".into();
            c.snow = "falling".into();
            c.light = "game".into();
            c.voice = 50;
            c.bind = "on".into();
            c.res = "1440x1080".into();
            c.fov = 2.2;
            c.cpu = "0".into();
            c.farz = "default".into();
            c.ext = "default".into();
            c.textures = json!(2);
            c.filter = "a4".into();
            c.shader = "med".into();
            c.hide = "off".into();
        });
    }

    #[test]
    fn non_default_picks_the_other_way() {
        need_pack!();
        check("picks2", |c| {
            c.mods.insert("Thicker outlines".into(), false);
            c.mods.insert("Headshot-only hit flash".into(), false);
            c.low = "off".into();
            c.voice = 25;
            c.res = "custom".into();
            c.cw = "1600".into();
            c.ch = "900".into();
            c.fov = 1.75;
            c.cpu = "-1".into();
            c.textures = json!(0);
            c.filter = "a16".into();
            c.shader = "high".into();
        });
    }

    #[test]
    fn outline_one_and_no_snow() {
        need_pack!();
        check("picks3", |c| {
            c.thick = "1".into();
            c.snow = "off".into();
            c.voice = 75;
            c.cpu = "4".into();
        });
    }

    #[test]
    fn values_changed_in_the_game_are_shown_and_kept() {
        need_pack!();
        let _t = turn();
        let pc = Pc::new("ingame");
        let mut session = pc.session();
        let c = choices(&session.setup("test"));
        installed(&mut session, &c);
        pc.set_video("setting.r_texture_stream_mip_bias", "7");
        session.reload();
        let s = session.setup("test");
        assert_eq!(s.choices["textures"], json!("yours"), "{}", s.choices);
        assert_eq!(
            s.yours.get("textures").map(String::as_str),
            Some("7"),
            "{:?}",
            s.yours
        );
        let after = installed(&mut session, &choices(&s));
        assert_eq!(after.choices["textures"], json!("yours"), "{}", after.choices);
        let video = std::fs::read_to_string(pc.video()).unwrap();
        assert!(
            video
                .lines()
                .any(|l| l.contains("mip_bias") && l.contains("\"7\"")),
            "{video}"
        );
    }

    #[test]
    fn own_skins_with_one_name_are_kept_or_removed_by_the_name_shown() {
        need_pack!();
        let _t = turn();
        let pc = Pc::new("skins");
        put(&pc.addon("pak50_dir.vpk"), hero("wraith", 1));
        put(&pc.addon("pak51_dir.vpk"), hero("wraith", 2));
        put(&pc.addon("pak52_dir.vpk"), hero("haze", 3));
        let mut session = pc.session();
        let s = session.setup("test");
        let names: Vec<&str> = s.skins.iter().map(|k| k.name.as_str()).collect();
        assert_eq!(
            names,
            ["Wraith skin", "Wraith skin 2", "Haze skin"],
            "{:?}",
            s.skins
        );
        assert_eq!(s.skins[0].file, "pak50");
        assert!(s.skins[0].note.contains("2 files"), "{:?}", s.skins);
        let mut c = choices(&s);
        assert!(c.skins.values().all(|k| *k), "{:?}", c.skins);
        c.skins.insert("Wraith skin".into(), false);
        let after = installed(&mut session, &c);
        assert!(!pc.addon("pak50_dir.vpk").is_file());
        assert_eq!(
            std::fs::read(pc.addon("pak51_dir.vpk")).unwrap(),
            hero("wraith", 2)
        );
        assert!(pc.addon("pak52_dir.vpk").is_file());
        // The one that stayed is now the only Wraith skin, so its name loses the number.
        let names: Vec<&str> = after.skins.iter().map(|k| k.name.as_str()).collect();
        assert_eq!(names, ["Wraith skin", "Haze skin"]);
        assert!(choices(&after).skins.values().all(|k| *k), "{}", after.choices);
    }

    #[test]
    fn a_skin_on_a_pack_number_survives_two_installs() {
        need_pack!();
        let _t = turn();
        let pc = Pc::new("renumber");
        put(&pc.addon("pak13_dir.vpk"), hero("wraith", 1));
        put(&pc.addon("pak50_dir.vpk"), hero("wraith", 2));
        let mut session = pc.session();
        let c = choices(&session.setup("test"));
        assert_eq!(c.skins.len(), 2, "{:?}", c.skins);
        let after = installed(&mut session, &c);
        let again = installed(&mut session, &choices(&after));
        assert_eq!(again.skins.len(), 2, "{:?}", again.skins);
        let kept: Vec<Vec<u8>> = again
            .skins
            .iter()
            .map(|k| std::fs::read(pc.addon(&format!("{}_dir.vpk", k.file))).unwrap())
            .collect();
        assert!(kept.contains(&hero("wraith", 1)) && kept.contains(&hero("wraith", 2)));
    }

    #[test]
    fn a_mod_new_in_the_pack_is_left_out() {
        need_pack!();
        let _t = turn();
        let pc = Pc::new("newmod");
        let mut session = pc.session();
        let mut c = choices(&session.setup("test"));
        let (off, fresh) = two_mods(&c);
        c.mods.insert(off.clone(), false);
        let s = installed(&mut session, &c);
        // switched off is not new
        assert_eq!(s.choices["mods"][&off], json!(false));
        let state = pc.root.join("state.json");
        let mut held: Value = serde_json::from_str(&std::fs::read_to_string(&state).unwrap()).unwrap();
        held["mods"]
            .as_array_mut()
            .unwrap()
            .retain(|n| n != fresh.as_str());
        put(&state, held.to_string());
        let s = session.setup("test");
        assert!(
            s.choices["mods"].get(fresh.as_str()).is_none(),
            "{}",
            s.choices["mods"]
        );
        // the page fills it in; installing that works and it is no longer new
        let mut c = choices(&s);
        c.mods.insert(fresh.clone(), true);
        let s = installed(&mut session, &c);
        assert_eq!(s.choices["mods"][&fresh], json!(true));
        // without a state file nothing is called new
        std::fs::remove_file(&state).unwrap();
        let s = session.setup("test");
        assert_eq!(s.choices["mods"].as_object().unwrap().len(), s.mods.len());
    }

    #[test]
    fn a_record_from_before_the_hideout_fix_leaves_hide_out() {
        need_pack!();
        let _t = turn();
        let pc = Pc::new("hide");
        let mut session = pc.session();
        let c = choices(&session.setup("test"));
        let s = installed(&mut session, &c);
        assert_eq!(s.choices["hide"], json!("on"));
        let record = pc.citadel().join("deadlockpack_install.json");
        let mut held: Value = serde_json::from_str(
            std::fs::read_to_string(&record)
                .unwrap()
                .trim_start_matches('\u{feff}'),
        )
        .unwrap();
        assert!(
            held.as_object_mut().unwrap().remove("hideoutFixOff").is_some(),
            "{held}"
        );
        put(&record, held.to_string());
        session.reload();
        let s = session.setup("test");
        assert!(s.choices.get("hide").is_none(), "{}", s.choices);
    }

    #[test]
    fn a_game_update_keeps_the_picks() {
        need_pack!();
        let _t = turn();
        let pc = Pc::new("update");
        let mut session = pc.session();
        let mut c = choices(&session.setup("test"));
        c.voice = 50;
        c.snow = "falling".into();
        c.thick = "2".into();
        c.hide = "off".into();
        installed(&mut session, &c);
        put(&pc.citadel().join("gameinfo.gi"), STOCK_GI);
        session.reload();
        let s = session.setup("test");
        let got = choices(&s);
        assert_eq!(s.choices["fresh"], json!(false), "{}", s.choices);
        assert_eq!(
            (
                got.voice,
                got.snow.as_str(),
                got.thick.as_str(),
                got.hide.as_str()
            ),
            (50, "falling", "2", "off"),
            "{}",
            s.choices
        );
        assert_eq!(
            (got.farz.as_str(), got.ext.as_str(), got.cpu.as_str()),
            ("6000", "3500", "auto")
        );
    }
}

#[cfg(feature = "practice-only")]
#[test]
fn a_practice_only_build_refuses_a_folder_that_is_not_practice() {
    need_pack!();
    let _t = turn();
    let pc = Pc::new("refuse");
    let options = Options {
        game: Some(pc.root.join("game")),
        ..Options::default()
    };
    let mut session = Session::new(options, pack_dir()).unwrap();
    let before = pc.files();
    let reply = install(&mut session, &Choices::default());
    assert!(!reply.ok && reply.why.contains("practice"), "{}", reply.why);
    assert_eq!(pc.files(), before);
}

#[cfg(feature = "practice-only")]
#[test]
fn a_practice_only_build_installs_into_a_practice_folder() {
    need_pack!();
    let _t = turn();
    let pc = Pc::new("allowed");
    let mut session = pc.session();
    let c = choices(&session.setup("test"));
    let reply = install(&mut session, &c);
    assert!(reply.ok, "{}: {}", reply.title, reply.why);
}

#[test]
fn a_folder_without_the_marker_is_not_a_practice_folder() {
    need_pack!();
    let pc = Pc::new("nomarker");
    std::fs::remove_file(pc.root.join(MARKER)).unwrap();
    let options = Options {
        sandbox: Some(pc.root.clone()),
        ..Options::default()
    };
    assert!(Session::new(options, pack_dir()).is_err());
}

fn zip_of(entries: &[&str]) -> Vec<u8> {
    let mut w = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let stored = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    for name in entries {
        w.start_file(*name, stored).unwrap();
        w.write_all(b"x").unwrap();
    }
    w.finish().unwrap().into_inner()
}

#[test]
fn the_pack_zip_unpacks_loads_and_repairs_itself() {
    need_pack!();
    let base = temp("unpack");
    let zip = zip_bytes().unwrap();
    let dir = pack::unpack_zip(zip, &base).unwrap();
    let loaded = Pack::load(&dir).unwrap();
    assert!(
        loaded.version.starts_with(|c: char| c.is_ascii_digit()),
        "{}",
        loaded.version
    );
    assert!(!loaded.changelog.is_empty() && !loaded.changelog[0].1.is_empty());
    let manifest = std::fs::read(dir.join("manifest.json")).unwrap();
    put(&dir.join("manifest.json"), "broken");
    assert_eq!(pack::unpack_zip(zip, &base).unwrap(), dir);
    assert_eq!(std::fs::read(dir.join("manifest.json")).unwrap(), manifest);
}

#[test]
fn bad_zips_are_refused_and_write_nothing_outside() {
    let root = temp("badzip");
    let base = root.join("base");
    for bad in [
        &["v/pack/a.txt", "../evil.txt"][..],
        &["v/pack/a.txt", "v/../../evil.txt"],
        &["v/pack/a.txt", "/evil.txt"],
        &["v/pack/a.txt", "v/pack/run.exe"],
        &["v/pack/a.txt", "w/pack/b.txt"],
        &[],
    ] {
        let result = pack::unpack_zip(&zip_of(bad), &base);
        assert!(result.is_err(), "{bad:?} -> {result:?}");
        assert!(!base.exists(), "{bad:?}");
        assert!(!root.join("evil.txt").exists());
    }
    assert!(pack::unpack_zip(b"not a zip", &base).is_err());
}
