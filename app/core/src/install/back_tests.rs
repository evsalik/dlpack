//! Undo, removal and the clearing of backups on made-up game folders, after real installs of a made-up pack.
use super::back::{OFF_BACK, OFF_LOST, OFF_MOVED};
use super::*;
use crate::context;
use crate::download::{Downloader, Response};
use crate::state::Window;
use crate::valve;
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;

type Files = BTreeMap<String, Vec<u8>>;

const VIDEO: &str = "\"video.cfg\"\r\n{\r\n\t\"Version\"\t\t\"15\"\r\n\t\"VendorID\"\t\t\"4318\"\r\n\t\"DeviceID\"\t\t\"1\"\r\n\t\"setting.defaultres\"\t\t\"2560\"\r\n\t\"setting.defaultresheight\"\t\t\"1440\"\r\n\t\"setting.shadows\"\t\t\"9\"\r\n}\r\n";
const PACK_VIDEO: &str = "\"video.cfg\"\r\n{\r\n\t\"Version\"\t\t\"15\"\r\n\t\"VendorID\"\t\t\"0\"\r\n\t\"DeviceID\"\t\t\"0\"\r\n\t\"setting.defaultres\"\t\t\"1920\"\r\n\t\"setting.defaultresheight\"\t\t\"1080\"\r\n\t\"setting.shadows\"\t\t\"0\"\r\n}\r\n";
/// Not as the installer writes it: one line end, tabs, no line end at the end.
const AUTOEXEC: &str = "// mine\nfps_max 0\n\n\n\tmine 1";

/// A version 1 VPK with its data in the file itself, as the game's maps are.
pub(super) fn vpk(files: &[(&str, &[u8])]) -> Vec<u8> {
    let (mut tree, mut data) = (Vec::new(), Vec::new());
    for (path, body) in files {
        let (dir, file) = path.rsplit_once('/').unwrap();
        let (name, ext) = file.rsplit_once('.').unwrap();
        for s in [ext, dir, name] {
            tree.extend_from_slice(s.as_bytes());
            tree.push(0);
        }
        tree.extend_from_slice(&crc32fast::hash(body).to_le_bytes());
        tree.extend_from_slice(&0u16.to_le_bytes());
        tree.extend_from_slice(&0x7fffu16.to_le_bytes());
        tree.extend_from_slice(&(data.len() as u32).to_le_bytes());
        tree.extend_from_slice(&(body.len() as u32).to_le_bytes());
        tree.extend_from_slice(&0xffffu16.to_le_bytes());
        tree.extend_from_slice(&[0, 0]);
        data.extend_from_slice(body);
    }
    tree.push(0);
    let mut out = Vec::new();
    for n in [0x55aa_1234u32, 1, tree.len() as u32] {
        out.extend_from_slice(&n.to_le_bytes());
    }
    [out, tree, data].concat()
}

pub(super) fn put(path: &Path, bytes: impl AsRef<[u8]>) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, bytes).unwrap();
}

pub(super) struct Nowhere;

impl Downloader for Nowhere {
    fn get(&self, _: &str, _: u64) -> Result<Response<'_>, String> {
        Err("no server".into())
    }
    fn pause(&self, _: std::time::Duration) {}
}

struct Pc {
    root: PathBuf,
    manifest: Value,
    env: Env,
    game_runs: Rc<Cell<bool>>,
}

impl Drop for Pc {
    fn drop(&mut self) {
        hooks::clear();
        let _ = std::fs::remove_dir_all(self.root.parent().unwrap());
    }
}

fn sol_map() -> Vec<u8> {
    vpk(&[
        ("a/look.vpost_c", b"sols own look"),
        ("a/walls.vmdl_c", &[7; 5000]),
    ])
}

impl Pc {
    /// A player's PC before the pack: Valve's gameinfo.gi, own settings, a skin on a number the pack uses.
    fn new(tag: &str) -> Pc {
        let steamapps = std::env::temp_dir().join(format!("dlp-back-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&steamapps);
        let root = steamapps.join("common");
        let pack = root.join("pack");
        put(
            &pack.join("addons/pak01_dir.vpk"),
            vpk(&[("panorama/one.vxml_c", b"1"), ("panorama/uno.vxml_c", b"1")]),
        );
        put(
            &pack.join("addons/pak02_dir.vpk"),
            vpk(&[("particles/two.vpcf_c", b"2")]),
        );
        put(
            &pack.join("maps/red.vpk"),
            vpk(&[("a/look.vpost_c", b"red, and a good deal longer")]),
        );
        put(&pack.join("maps/low.vpk"), vpk(&[("a/walls.vmdl_c", b"low")]));
        let gameinfo = valve::with_addons(&ps::decode(valve::GAMEINFO)).unwrap();
        put(
            &pack.join("gameinfo.gi"),
            gameinfo.replace("// added by", "// for"),
        );
        put(&pack.join("video.txt"), PACK_VIDEO);
        put(&pack.join("autoexec.cfg"), "fps_max 0\r\npack 1\r\n");
        let citadel = root.join("game/game/citadel");
        put(&citadel.join("maps/dl_midtown.vpk"), b"valve's midtown");
        let zip_path = root.join("cache/sol.zip");
        std::fs::create_dir_all(root.join("cache")).unwrap();
        let md5 = digest::hex(&<md5::Md5 as sha2::Digest>::digest(sol_map()));
        let mut zip = zip::ZipWriter::new(std::fs::File::create(&zip_path).unwrap());
        let plain = zip::write::SimpleFileOptions::default();
        for (name, bytes) in [
            ("Sol/files/m.vpk", sol_map()),
            (
                "Sol/files/info.json",
                json!({"build_name": "1.2", "md5": md5}).to_string().into_bytes(),
            ),
        ] {
            use std::io::Write;
            zip.start_file(name, plain).unwrap();
            zip.write_all(&bytes).unwrap();
        }
        zip.finish().unwrap();
        let signature = maps::map_signature(&citadel.join("maps/dl_midtown.vpk")).unwrap();
        let manifest = json!({
            "title": "Deadlock Pack", "version": "7.0.0",
            "mods": [
                {"file": "pak01_dir.vpk", "name": "One", "default": true},
                {"file": "pak02_dir.vpk", "name": "Two", "default": true},
            ],
            "videoAlwaysKept": ["Version", "VendorID", "DeviceID"], "videoHardwareKeys": ["VendorID", "DeviceID"],
            "sol": {
                "version": "1.2", "build": "1.2", "zipName": "sol.zip", "zipBytes": zip_path.metadata().unwrap().len(),
                "lowDetail": "maps/low.vpk",
                "maps": [{"id": "dl_midtown", "name": "Midtown", "zipPath": "Sol/files/m.vpk", "buildInfo": "Sol/files/info.json",
                    "md5": md5, "bytes": sol_map().len(), "signature": signature}],
                "colors": [{"id": "today", "name": "Own"}, {"id": "red", "name": "Red", "file": "maps/red.vpk"}],
            },
        });
        let env = Env {
            pack_dir: pack,
            backup_root: root.join("backup"),
            steam_path: Some(root.join("steam")),
            sol_cache_dirs: vec![root.join("cache")],
            temp_dir: root.join("temp"),
            ..Default::default()
        };
        let pc = Pc {
            root,
            manifest,
            env,
            game_runs: Default::default(),
        };
        put(&pc.citadel("gameinfo.gi"), valve::GAMEINFO);
        pc.update("6950");
        put(&pc.citadel("cfg/autoexec.cfg"), AUTOEXEC);
        put(&pc.citadel("cfg/user_keys_0_slot0.vcfg"), "keys");
        put(&pc.citadel("addons/pak01_dir.vpk"), skin("abrams"));
        put(&pc.citadel("addons/readme.txt"), "not a mod");
        put(&pc.video(), VIDEO);
        pc
    }
    fn citadel(&self, name: &str) -> PathBuf {
        self.root.join("game/game/citadel").join(name)
    }
    /// The game is of this version now. Its gameinfo.gi is left as it is.
    fn update(&self, version: &str) {
        let text = format!("ClientVersion={version}\r\nServerVersion={version}\r\n");
        put(&self.citadel("steam.inf"), text);
    }
    /// Steam's list of the installed files: in two parts, the second with the hash of `file`.
    fn steam_lists(&self, file: &[u8]) {
        let part = |id: u32| format!("\"{id}\"\n{{\n\"manifest\"\t\t\"{id}0\"\n}}\n");
        let acf = format!(
            "\"AppState\"\n{{\n\"InstalledDepots\"\n{{\n{}{}}}\n}}\n",
            part(1),
            part(2)
        );
        put(&self.root.with_file_name("appmanifest_1422450.acf"), acf);
        let list = |hash: &[u8]| [&[0xD0, 0x17, 0xF6, 0x71, 9, 9], hash, &[7; 40]].concat();
        put(&self.root.join("steam/depotcache/1_10.manifest"), list(&[1; 20]));
        let sha = <sha1::Sha1 as sha2::Digest>::digest(file);
        put(&self.root.join("steam/depotcache/2_20.manifest"), list(&sha));
    }
    fn video(&self) -> PathBuf {
        self.root.join("steam/userdata/1001/1422450/local/cfg/video.txt")
    }
    fn map(&self) -> PathBuf {
        self.citadel("addons/maps/dl_midtown.vpk")
    }
    fn ctx(&self) -> Context {
        context::read(&self.root.join("game"), &self.manifest, &self.env)
    }
    /// Every file and empty folder of the game and Steam, named with / on Windows too.
    fn files(&self) -> Files {
        let name = |p: &Path| ps::show(p.strip_prefix(&self.root).unwrap()).replace('\\', "/");
        fn walk(name: &dyn Fn(&Path) -> String, dir: &Path, out: &mut Files) {
            let mut empty = true;
            for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
                empty = false;
                if e.path().is_dir() {
                    walk(name, &e.path(), out);
                } else {
                    out.insert(name(&e.path()), std::fs::read(e.path()).unwrap());
                }
            }
            if empty {
                out.insert(name(dir) + "/", Vec::new());
            }
        }
        let mut out = Files::new();
        walk(&name, &self.root.join("game"), &mut out);
        walk(&name, &self.root.join("steam"), &mut out);
        out
    }
    fn with<T>(&self, run: impl FnOnce(&Options) -> T) -> T {
        run(&Options {
            downloader: &Nowhere,
            game_running: &|| self.game_runs.get(),
            log_path: Some(self.root.join("log.txt")),
        })
    }
    fn try_install(&self, pick: impl FnOnce(&mut Window)) -> Outcome {
        let ctx = self.ctx();
        let mut window = Window::new(&ctx, &self.manifest, &self.env.pack_dir);
        window.lighting = "game".into();
        pick(&mut window);
        let state = window.state(&self.manifest).unwrap();
        let plan = crate::plan::build(&ctx, &self.manifest, &state, &self.env);
        self.with(|o| install(&ctx, &self.manifest, &plan, &self.env, o, &mut |_| {}))
    }
    fn install(&self, pick: impl FnOnce(&mut Window)) {
        match self.try_install(pick) {
            Outcome::Finished(f) if !f.failed => {}
            other => panic!("{other:?}"),
        }
    }
    fn undo(&self) -> back::Went {
        let ctx = self.ctx();
        self.with(|o| {
            let steps = RefCell::new(Vec::new());
            let went = back::undo(&ctx, &self.manifest, &self.env, o, &mut |e| {
                if let Event::Progress { text, percent, .. } = e {
                    steps.borrow_mut().push((text.to_string(), percent));
                }
            });
            let steps = steps.into_inner();
            assert!(steps.windows(2).all(|w| w[0].1 <= w[1].1), "{steps:?}");
            assert!(steps.iter().all(|s| !s.0.contains(|c: char| c.is_ascii_digit())));
            went
        })
    }
    fn remove(&self, keep_own: bool) -> back::Went {
        let ctx = self.ctx();
        self.with(|o| back::remove(&ctx, &self.manifest, &self.env, keep_own, o, &mut |_| {}))
    }
    /// What the app does first at its next start.
    fn start_again(&self) {
        back::recover_install(&self.env, Some(&self.root.join("game"))).unwrap();
    }
    /// The mods made for this PC that still wait in the temp folder.
    fn built(&self) -> Vec<String> {
        let dir = self.env.temp_dir.join("DeadlockPack-snow");
        let all = std::fs::read_dir(dir).into_iter().flatten().flatten();
        all.map(|e| e.file_name().to_string_lossy().into_owned())
            .collect()
    }
    fn log(&self) -> String {
        std::fs::read_to_string(self.env.backup_root.join(LOG_NAME)).unwrap_or_default()
    }
    fn ways(&self) -> back::Ways {
        back::ways(Some(&self.ctx()), &self.manifest, &self.env)
    }
    fn undo_way(&self) -> back::UndoWay {
        self.ways().undo.expect("something to undo")
    }
    fn backups(&self) -> Vec<String> {
        journal::folders(&self.env.backup_root)
    }
}

fn skin(hero: &str) -> Vec<u8> {
    vpk(&[(&format!("models/heroes_wip/{hero}/a.vmdl_c"), b"skin")])
}

fn ok(went: back::Went) -> back::Went {
    assert!(went.ok, "{}", went.why);
    went
}

fn sol(color: &str) -> impl Fn(&mut Window) {
    let color = color.to_string();
    move |w| {
        w.lighting = "sol".into();
        w.sol_color = Some(color.clone());
    }
}

fn differ(a: &Files, b: &Files) -> Vec<String> {
    let names: std::collections::BTreeSet<&String> = a.keys().chain(b.keys()).collect();
    names
        .into_iter()
        .filter(|n| a.get(*n) != b.get(*n))
        .cloned()
        .collect()
}

#[track_caller]
fn same(a: &Files, b: &Files) {
    assert_eq!(differ(a, b), Vec::<String>::new());
}

#[test]
fn undo_puts_back_exactly_what_was_there() {
    let pc = Pc::new("undo");
    let before = pc.files();
    pc.install(|_| {});
    let installed = differ(&before, &pc.files());
    assert!(installed.len() > 7, "{installed:?}");
    let way = pc.undo_way();
    assert_eq!(
        (way.what.as_str(), way.pack.as_str(), way.first),
        ("install", "7.0.0", true)
    );
    assert_eq!(
        (way.changed, way.stays, way.blocked),
        (vec![], vec![], String::new())
    );
    let went = ok(pc.undo());
    assert_eq!(went.notes, Vec::<String>::new());
    same(&pc.files(), &before);
    assert!(pc.ctx().first_install);
    assert!(pc.ways().undo.is_none() && pc.ways().remove.is_none());
    let again = pc.undo();
    assert!(!again.ok && again.untouched);
}

/// The map mod is put together while the backup is made.
#[test]
fn a_mod_that_is_built_is_whole_and_a_failed_one_changes_nothing() {
    let mut pc = Pc::new("built");
    let snow = pc.env.pack_dir.join("snow/g.vpk");
    put(&snow, vpk(&[("materials/ground.vmat_c", b"plain snow")]));
    pc.manifest["mods"][1]["snowFiles"] = json!(["particles/two.vpcf_c"]);
    pc.manifest["mods"][1]["groundSnow"] = json!("snow/g.vpk");
    let before = pc.files();
    pc.install(|w| w.snow_mode = "all".into());
    // the snow's file takes the place of the one that hides it
    let want = vpk(&[("materials/ground.vmat_c", b"plain snow")]);
    assert_eq!(std::fs::read(pc.citadel("addons/pak02_dir.vpk")).unwrap(), want);
    assert!(!pc.env.temp_dir.join("DeadlockPack-snow/pak02_dir.vpk").exists());
    ok(pc.undo());
    same(&pc.files(), &before);
    put(&snow, "not a vpk");
    match pc.try_install(|w| w.snow_mode = "ground".into()) {
        Outcome::Finished(f) => {
            assert!(f.failed && f.restored, "{f:?}");
            let why = f.error.unwrap();
            assert!(why.ends_with("is not a VPK file"), "{why}");
        }
        other => panic!("{other:?}"),
    }
    same(&pc.files(), &before);
}

#[test]
fn each_undo_goes_one_install_further_back() {
    let pc = Pc::new("chain");
    let states: Vec<Files> = (0..3)
        .map(|i| {
            let now = pc.files();
            pc.install(|w| {
                if i == 1 {
                    w.ticked = Default::default();
                }
            });
            now
        })
        .collect();
    // the same picks once more change nothing: there is nothing to undo in that one
    pc.install(|_| {});
    for (i, state) in states.iter().enumerate().rev() {
        assert_eq!(pc.undo_way().first, i == 0);
        ok(pc.undo());
        same(&pc.files(), state);
    }
    assert!(pc.ways().undo.is_none());
    // and an install after that can be undone again
    pc.install(|_| {});
    ok(pc.undo());
    same(&pc.files(), &states[0]);
    assert!(pc.ways().undo.is_none());
}

#[test]
fn what_changed_since_is_copied_and_goes_back_too() {
    let pc = Pc::new("changed");
    let before = pc.files();
    pc.install(|_| {});
    put(&pc.video(), "in the game's menu");
    put(&pc.citadel("cfg/autoexec.cfg"), "by hand");
    let way = pc.undo_way();
    assert_eq!(way.changed, ["autoexec.cfg", "video.txt"]);
    ok(pc.undo());
    same(&pc.files(), &before);
    let copies = pc.env.backup_root.join(pc.backups().last().unwrap());
    assert_eq!(
        std::fs::read_to_string(copies.join("userdata/1001/video.txt")).unwrap(),
        "in the game's menu"
    );
    assert_eq!(
        std::fs::read_to_string(copies.join("game/citadel/cfg/autoexec.cfg")).unwrap(),
        "by hand"
    );
    assert!(copies.join(journal::HOW_TO).is_file());
    // the folder of the undo does not hide what came before it
    assert!(pc.ways().undo.is_none());
    pc.install(|_| {});
    ok(pc.undo());
    same(&pc.files(), &before);
}

#[test]
fn a_game_update_in_between_keeps_valves_new_file() {
    let pc = Pc::new("update");
    let first = pc.files();
    pc.install(|_| {});
    let newer = ps::decode(valve::GAMEINFO).replace("\"citadel\"", "\"citadel\" // newer");
    put(&pc.citadel("gameinfo.gi"), &newer);
    let way = pc.undo_way();
    assert_eq!(way.changed, Vec::<String>::new());
    assert_eq!(
        way.stays,
        ["A game update has put Valve's own gameinfo.gi back. It stays."]
    );
    let went = ok(pc.undo());
    assert_eq!(went.notes, way.stays);
    assert_eq!(differ(&pc.files(), &first), ["game/game/citadel/gameinfo.gi"]);
    assert_eq!(std::fs::read_to_string(pc.citadel("gameinfo.gi")).unwrap(), newer);
}

#[test]
fn keybinds_changed_since_stay() {
    let pc = Pc::new("keys");
    let before = pc.files();
    pc.install(|_| {});
    let keys = pc.video().with_file_name("user_keys_0_slot0.vcfg");
    assert_eq!(std::fs::read_to_string(&keys).unwrap(), "keys");
    put(&keys, "new keys");
    assert_eq!(
        pc.undo_way().stays,
        ["Keybinds you have changed since then stay."]
    );
    ok(pc.undo());
    assert_eq!(differ(&pc.files(), &before).len(), 1);
    assert_eq!(std::fs::read_to_string(&keys).unwrap(), "new keys");
}

#[test]
fn an_install_that_can_not_be_undone_whole_is_not_touched() {
    let pc = Pc::new("blocked");
    pc.install(|_| {});
    let dir = pc.env.backup_root.join(&pc.backups()[0]);
    // another program has put its own file there
    let mine = std::fs::read(pc.citadel("addons/pak02_dir.vpk")).unwrap();
    put(&pc.citadel("addons/pak02_dir.vpk"), skin("haze"));
    let now = pc.files();
    let blocked = pc.undo_way().blocked;
    assert_eq!(
        blocked,
        "pak02_dir.vpk was changed by something else since then, so this can't be undone."
    );
    let went = pc.undo();
    assert!(!went.ok && went.untouched && went.why == blocked, "{went:?}");
    same(&pc.files(), &now);
    put(&pc.citadel("addons/pak02_dir.vpk"), mine);
    // a copy is damaged: noticed before anything changes
    let copy = dir.join("game/citadel/gameinfo.gi");
    let good = std::fs::read(&copy).unwrap();
    put(&copy, "damaged");
    let now = pc.files();
    let went = pc.undo();
    assert!(
        !went.ok && went.untouched && went.why.ends_with("gameinfo.gi is damaged."),
        "{went:?}"
    );
    same(&pc.files(), &now);
    // a copy is gone
    std::fs::remove_file(&copy).unwrap();
    assert_eq!(
        pc.undo_way().blocked,
        "The backup from then is incomplete: gameinfo.gi is missing."
    );
    assert!(!pc.undo().ok);
    same(&pc.files(), &now);
    // the whole backup is gone
    put(&copy, good);
    std::fs::rename(&dir, pc.root.join("elsewhere")).unwrap();
    assert!(pc.ways().undo.is_none());
    assert!(!pc.undo().ok);
    same(&pc.files(), &now);
    // the pack can still be taken out
    ok(pc.remove(true));
    assert!(pc.ctx().first_install);
}

#[test]
fn nothing_happens_while_the_game_runs() {
    let pc = Pc::new("running");
    pc.install(|_| {});
    let now = pc.files();
    pc.game_runs.set(true);
    for went in [pc.undo(), pc.remove(true)] {
        assert!(went.running && went.untouched && !went.ok);
    }
    same(&pc.files(), &now);
}

#[test]
fn a_failed_install_does_not_hide_the_one_before() {
    let pc = Pc::new("failed");
    let before = pc.files();
    pc.install(|_| {});
    let installed = pc.files();
    hooks::set(|what, _| {
        if what == "verify" {
            Err("no".into())
        } else {
            Ok(())
        }
    });
    let Outcome::Finished(f) = pc.try_install(|w| w.ticked = Default::default()) else {
        panic!()
    };
    hooks::clear();
    assert!(f.failed && f.restored);
    same(&pc.files(), &installed);
    // the backup itself fails
    hooks::set(|what, p| {
        if what == "copy" && p.ends_with("video.txt") {
            Err("no".into())
        } else {
            Ok(())
        }
    });
    assert!(matches!(pc.try_install(|_| {}), Outcome::Stopped(_)));
    hooks::clear();
    ok(pc.undo());
    same(&pc.files(), &before);
}

/// An install that fails at its last check, after which nothing can be done to this file any more.
fn fails_and_leaves(pc: &Pc, name: &str, pick: impl FnOnce(&mut Window)) -> Box<Finished> {
    let (name, mut putting_back) = (name.to_string(), false);
    hooks::set(move |what, path| {
        putting_back |= what == "verify";
        if what == "verify" || (putting_back && path.ends_with(&name) && what != "write") {
            return Err(format!("{what} {name}"));
        }
        Ok(())
    });
    let Outcome::Finished(f) = pc.try_install(pick) else {
        panic!()
    };
    hooks::clear();
    assert!(f.failed && f.backup_dir.join(journal::HOW_TO).is_file());
    f
}

#[test]
fn a_failed_install_that_left_files_changed_can_be_undone() {
    // the first install on this PC, and one over another
    for again in [false, true] {
        let mut mixed = 0;
        for name in [
            "pak01_dir.vpk",
            "pak02_dir.vpk",
            "pak40_dir.vpk",
            "gameinfo.gi",
            "autoexec.cfg",
            "video.txt",
        ] {
            let pc = Pc::new("mixed");
            let first = pc.files();
            if again {
                pc.install(|w| w.ticked = Default::default());
                put(&pc.video(), VIDEO);
                put(&pc.citadel("cfg/autoexec.cfg"), AUTOEXEC);
            }
            let before = pc.files();
            let f = fails_and_leaves(&pc, name, |_| {});
            if f.restored {
                // this one was not changed
                assert!(!f.undo);
                same(&pc.files(), &before);
                continue;
            }
            mixed += 1;
            assert!(f.undo, "{name}");
            let left = differ(&pc.files(), &before);
            // (the player's own mod on number 1 waits on number 40)
            let known = |p: &String| p.ends_with(name) || p.ends_with("pak40_dir.vpk");
            assert!(!left.is_empty() && left.iter().all(known), "{left:?}");
            let way = pc.undo_way();
            assert!(f.backup_dir.ends_with(&way.when));
            assert_eq!((way.first, way.blocked.as_str()), (!again, ""));
            assert_eq!((way.changed, way.stays), (vec![], vec![]));
            // the player's own settings are in this backup when it was the first
            let theirs = journal::before_pack(&pc.env.backup_root, &pc.ctx().game_path).unwrap();
            assert_eq!(theirs == f.backup_dir, !again);
            ok(pc.undo());
            same(&pc.files(), &before);
            if again {
                // and then the install before it, whose two files were changed since
                assert!(pc.undo_way().first);
                ok(pc.undo());
                same(&pc.files(), &first);
            }
            assert!(pc.ways().undo.is_none(), "{name}");
        }
        assert!(mixed > 2, "{mixed}");
    }
}

#[test]
fn an_install_over_what_a_failed_one_left() {
    let pc = Pc::new("over");
    let before = pc.files();
    // the game's own file is back, so that the next install takes the game for one without the pack
    let f = fails_and_leaves(&pc, "video.txt", |_| {});
    assert!(f.undo && pc.ctx().first_install);
    let left = pc.files();
    pc.install(|_| {});
    let root = &pc.env.backup_root;
    let game = pc.ctx().game_path;
    // the player's own video.txt is in the older one
    assert_eq!(journal::before_pack(root, &game).unwrap(), f.backup_dir);
    let went = ok(pc.remove(true));
    assert_eq!(std::fs::read_to_string(pc.video()).unwrap(), VIDEO, "{went:?}");
    // each undo one step back, all the way
    ok(pc.undo());
    ok(pc.undo());
    same(&pc.files(), &left);
    ok(pc.undo());
    same(&pc.files(), &before);
    // the next one is a first install again
    pc.install(|_| {});
    assert!(pc.undo_way().first);
}

#[test]
fn what_a_failed_install_left_can_be_taken_out_too() {
    let pc = Pc::new("out");
    let f = fails_and_leaves(&pc, "pak02_dir.vpk", |_| {});
    assert!(f.undo && pc.ways().remove.is_some());
    ok(pc.remove(true));
    let mut now = pc.files();
    now.retain(|p, _| p.ends_with("pak02_dir.vpk"));
    assert!(now.is_empty());
    assert_eq!(std::fs::read_to_string(pc.video()).unwrap(), VIDEO);
}

#[test]
fn the_guards_hold_for_a_failed_install_too() {
    let pc = Pc::new("guards");
    assert!(fails_and_leaves(&pc, "pak02_dir.vpk", |_| {}).undo);
    put(&pc.citadel("addons/pak02_dir.vpk"), skin("haze"));
    let now = pc.files();
    assert!(pc.undo_way().blocked.contains("was changed by something else"));
    let went = pc.undo();
    assert!(!went.ok && went.untouched);
    same(&pc.files(), &now);
}

#[test]
fn a_failed_install_without_a_whole_note_is_left_to_the_player() {
    // the maps were changed too
    let pc = Pc::new("maps");
    let f = fails_and_leaves(&pc, "dl_midtown.vpk", sol("today"));
    assert!(!f.restored && !f.undo);
    assert!(pc.ways().undo.is_none());
    // the note itself cannot be written
    let pc = Pc::new("no-note");
    let mut putting_back = false;
    hooks::set(move |what, path| {
        putting_back |= what == "verify";
        let stuck = path.ends_with("video.txt") || path.ends_with(journal::UNDO);
        if what == "verify" || (putting_back && stuck) {
            return Err("no".into());
        }
        Ok(())
    });
    let Outcome::Finished(f) = pc.try_install(|_| {}) else {
        panic!()
    };
    hooks::clear();
    assert!(f.failed && !f.restored && !f.undo);
    assert!(!f.backup_dir.join(journal::UNDO).exists());
    assert!(pc.ways().undo.is_none());
}

/// Ends the program at every step of an install in turn, as a power cut or Task Manager would, and starts it again.
fn cut_at_every_step(tag: &str, prepare: impl Fn(&Pc), pick: impl Fn(&mut Window)) {
    let (done, mut put_back, mut finished) = {
        let pc = Pc::new(tag);
        prepare(&pc);
        pc.install(&pick);
        (pc.files(), 0, 0)
    };
    for n in 1.. {
        let pc = Pc::new(tag);
        prepare(&pc);
        let before = pc.files();
        let steps = Rc::new(Cell::new(0));
        let count = steps.clone();
        hooks::set(move |_, _| {
            count.set(count.get() + 1);
            assert!(count.get() != n, "the program ends");
            Ok(())
        });
        let run = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| pc.try_install(&pick)));
        hooks::clear();
        if steps.get() < n {
            break;
        }
        assert!(run.is_err(), "step {n}");
        pc.start_again();
        assert_eq!(pc.built(), Vec::<String>::new(), "made for this PC, step {n}");
        let mut now = pc.files();
        let differ = |a: &Files, b: &Files| {
            let mut names = differ(a, b);
            names.retain(|p| !p.ends_with('/'));
            names
        };
        if differ(&now, &before).is_empty() {
            put_back += 1;
            // the next install works, and undoing it gives every file back
            pc.install(&pick);
            assert_eq!(differ(&pc.files(), &done), Vec::<String>::new(), "step {n}");
            ok(pc.undo());
            now = pc.files();
        } else {
            // it had all been written and noted: the install counts, and can be undone
            finished += 1;
            assert_eq!(differ(&now, &done), Vec::<String>::new(), "step {n}");
            ok(pc.undo());
            now = pc.files();
        }
        assert_eq!(differ(&now, &before), Vec::<String>::new(), "undo after step {n}");
    }
    assert!(put_back > 10, "{put_back} {finished}");
}

#[test]
fn a_first_install_that_is_cut_off_anywhere_is_put_back() {
    cut_at_every_step("cut-first", |_| {}, |_| {});
}

#[test]
fn an_install_over_another_that_is_cut_off_anywhere_is_put_back() {
    cut_at_every_step(
        "cut-again",
        |pc| pc.install(|w| w.ticked = Default::default()),
        |_| {},
    );
}

#[test]
fn an_install_of_sols_maps_that_is_cut_off_anywhere_is_put_back() {
    cut_at_every_step("cut-sol", |_| {}, sol("today"));
    cut_at_every_step("cut-unsol", |pc| pc.install(sol("today")), |_| {});
}

/// The mod that is made for this PC waits in the temp folder while it is copied.
#[test]
fn an_install_with_a_built_mod_that_is_cut_off_anywhere_leaves_nothing_in_temp() {
    for n in 1.. {
        let mut pc = Pc::new("cut-built");
        put(
            &pc.env.pack_dir.join("snow/g.vpk"),
            vpk(&[("materials/ground.vmat_c", b"plain snow")]),
        );
        pc.manifest["mods"][1]["snowFiles"] = json!(["particles/two.vpcf_c"]);
        pc.manifest["mods"][1]["groundSnow"] = json!("snow/g.vpk");
        // somebody's file in the same folder
        let theirs = pc.env.temp_dir.join("DeadlockPack-snow/notes.txt");
        put(&theirs, "mine");
        let steps = Rc::new(Cell::new(0));
        let count = steps.clone();
        hooks::set(move |_, _| {
            count.set(count.get() + 1);
            assert!(count.get() != n, "the program ends");
            Ok(())
        });
        let run = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            pc.try_install(|w| w.snow_mode = "all".into())
        }));
        hooks::clear();
        if steps.get() < n {
            break;
        }
        assert!(run.is_err(), "step {n}");
        pc.start_again();
        pc.start_again();
        assert_eq!(pc.built(), ["notes.txt"], "step {n}");
    }
}

/// The mods made for this PC are what a half-written one is known by: they stay while putting back has to wait.
#[test]
fn a_built_mod_stays_in_temp_while_putting_back_waits() {
    let mut pc = Pc::new("cut-waits");
    put(
        &pc.env.pack_dir.join("snow/g.vpk"),
        vpk(&[("materials/ground.vmat_c", b"plain snow")]),
    );
    pc.manifest["mods"][1]["snowFiles"] = json!(["particles/two.vpcf_c"]);
    pc.manifest["mods"][1]["groundSnow"] = json!("snow/g.vpk");
    hooks::set(|what, _| {
        assert!(what != "verify", "the program ends");
        Ok(())
    });
    let run = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        pc.try_install(|w| w.snow_mode = "all".into())
    }));
    hooks::clear();
    assert!(run.is_err());
    let built = pc.built();
    assert!(!built.is_empty(), "the snow mod is made for this PC");
    // the game's folder can't be reached
    std::fs::rename(pc.root.join("game"), pc.root.join("away")).unwrap();
    assert!(back::recover_install(&pc.env, Some(&pc.root.join("game"))).is_err());
    assert_eq!(pc.built(), built);
    std::fs::rename(pc.root.join("away"), pc.root.join("game")).unwrap();
    pc.start_again();
    assert!(pc.built().is_empty());
}

/// Ends the program at the check, after every file is written.
fn cut_late(pc: &Pc) {
    hooks::set(|what, _| {
        assert!(what != "verify", "the program ends");
        Ok(())
    });
    let run = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| pc.try_install(|_| {})));
    hooks::clear();
    assert!(run.is_err());
}

#[test]
fn the_install_before_a_cut_off_one_can_still_be_undone() {
    let pc = Pc::new("cut-chain");
    let before = pc.files();
    pc.install(|w| w.ticked = Default::default());
    cut_late(&pc);
    assert!(back::unfinished(&pc.env));
    pc.start_again();
    assert!(!back::unfinished(&pc.env));
    ok(pc.undo());
    same(&pc.files(), &before);
}

#[test]
fn putting_back_that_is_cut_off_itself_goes_on_at_the_next_start() {
    for n in 1.. {
        let pc = Pc::new("cut-twice");
        let before = pc.files();
        cut_late(&pc);
        let steps = Rc::new(Cell::new(0));
        let count = steps.clone();
        hooks::set(move |_, _| {
            count.set(count.get() + 1);
            assert!(count.get() != n, "the program ends");
            Ok(())
        });
        let run = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| pc.start_again()));
        hooks::clear();
        if steps.get() < n {
            assert!(n > 10, "{n}");
            break;
        }
        assert!(run.is_err());
        assert!(back::unfinished(&pc.env), "step {n}");
        pc.start_again();
        same(&pc.files(), &before);
    }
}

#[test]
fn a_write_protected_file_is_put_back_write_protected() {
    let pc = Pc::new("cut-locked");
    let mut permissions = std::fs::metadata(pc.video()).unwrap().permissions();
    permissions.set_readonly(true);
    std::fs::set_permissions(pc.video(), permissions).unwrap();
    let before = pc.files();
    cut_late(&pc);
    pc.start_again();
    same(&pc.files(), &before);
    assert!(std::fs::metadata(pc.video()).unwrap().permissions().readonly());
}

#[test]
fn a_failed_install_that_can_neither_be_put_back_nor_noted_is_tried_again_at_the_next_start() {
    let pc = Pc::new("cut-stuck");
    let before = pc.files();
    let mut putting_back = false;
    hooks::set(move |what, path| {
        putting_back |= what == "verify";
        let stuck = path.ends_with("video.txt") || path.ends_with(journal::UNDO);
        if what == "verify" || (putting_back && stuck) {
            return Err("no".into());
        }
        Ok(())
    });
    assert!(matches!(pc.try_install(|_| {}), Outcome::Finished(f) if !f.restored));
    hooks::clear();
    pc.start_again();
    same(&pc.files(), &before);
}

#[test]
fn a_file_half_written_is_put_back_and_one_changed_since_is_kept() {
    let pc = Pc::new("cut-half");
    let before = pc.files();
    cut_late(&pc);
    // the power went in the middle of a mod
    put(
        &pc.citadel("addons/pak02_dir.vpk"),
        &std::fs::read(pc.env.pack_dir.join("addons/pak02_dir.vpk")).unwrap()[..9],
    );
    // and the player has since put something else where the pack's video.txt was
    put(&pc.video(), "changed since");
    pc.start_again();
    same(&pc.files(), &before);
    let kept: Vec<String> = std::fs::read_dir(&pc.env.backup_root)
        .unwrap()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with("kept_"))
        .flat_map(|e| std::fs::read_dir(e.path()).unwrap().flatten())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(kept, ["video.txt"]);
}

#[test]
fn a_game_update_after_a_cut_off_install_keeps_valves_new_file() {
    let pc = Pc::new("cut-update");
    cut_late(&pc);
    let new = [b"// newer\r\n".as_slice(), valve::GAMEINFO].concat();
    put(&pc.citadel("gameinfo.gi"), &new);
    pc.start_again();
    assert_eq!(std::fs::read(pc.citadel("gameinfo.gi")).unwrap(), new);
}

#[test]
fn what_a_power_cut_leaves_of_a_file_is_put_back() {
    for left in [
        b"".as_slice(),
        &[0; 400],
        b"\"GameInfo\"\r\n{",
        b"\"GameInfo\"\r\n{\0\0\0",
    ] {
        let pc = Pc::new("cut-power");
        let before = pc.files();
        cut_late(&pc);
        put(&pc.citadel("gameinfo.gi"), left);
        pc.start_again();
        same(&pc.files(), &before);
    }
}

#[test]
fn a_cut_off_install_is_left_alone_once_another_backup_is_newer() {
    let pc = Pc::new("cut-newer");
    cut_late(&pc);
    let now = pc.files();
    // (an older app tries, fails and tries again: it knows nothing of the list)
    let (dir, prev) = journal::new_folder(&pc.env.backup_root).unwrap();
    journal::Journal::bare("failed", prev)
        .write(&dir, journal::UNDONE)
        .unwrap();
    let (dir, prev) = journal::new_folder(&pc.env.backup_root).unwrap();
    journal::copied(&dir).unwrap();
    journal::Journal::bare("install", prev)
        .write(&dir, journal::UNDO)
        .unwrap();
    pc.start_again();
    same(&pc.files(), &now);
    assert!(!back::unfinished(&pc.env));
    assert!(
        pc.log()
            .contains("Nothing was put back: the game was changed by a later install")
    );
}

/// An hour that the clock repeats puts an older backup's name after this one's.
#[test]
fn the_clock_going_back_does_not_hide_a_cut_off_install() {
    let pc = Pc::new("cut-clock");
    let before = pc.files();
    put(
        &pc.env
            .backup_root
            .join("2999-01-01_00-00-00")
            .join(journal::HOW_TO),
        "older",
    );
    cut_late(&pc);
    pc.start_again();
    same(&pc.files(), &before);
}

#[test]
fn an_install_that_was_cut_off_ends_what_can_be_undone() {
    let pc = Pc::new("cut");
    pc.install(|_| {});
    hooks::set(|what, _| {
        if what == "verify" {
            panic!("the program ends")
        } else {
            Ok(())
        }
    });
    let run = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| pc.try_install(|_| {})));
    hooks::clear();
    assert!(run.is_err());
    // until the app is started again: see above
    assert!(pc.ways().undo.is_none());
}

/// Lets a run fail, or the program end, at every step in turn. The game must be fully as before or fully done.
fn at_every_step(tag: &str, prepare: impl Fn(&Pc), run: impl Fn(&Pc) -> back::Went) {
    let done = {
        let pc = Pc::new(tag);
        prepare(&pc);
        ok(run(&pc));
        pc.files()
    };
    for end in [false, true] {
        let (mut before_count, mut after_count) = (0, 0);
        for n in 1.. {
            let pc = Pc::new(tag);
            prepare(&pc);
            let before = pc.files();
            let steps = Rc::new(Cell::new(0));
            let count = steps.clone();
            hooks::set(move |what, path| {
                count.set(count.get() + 1);
                if count.get() != n {
                    return Ok(());
                }
                assert!(!end, "the program ends");
                Err(format!("{what} {}", path.display()))
            });
            let went = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(&pc)));
            hooks::clear();
            if steps.get() < n {
                break;
            }
            assert_eq!(went.is_err(), end);
            back::recover(&pc.env, None).unwrap();
            let now = pc.files();
            // nothing that was written beside the files is left over. An empty folder may be.
            let differ = |a: &Files, b: &Files| {
                let mut names = differ(a, b);
                names.retain(|p| !p.ends_with('/'));
                names
            };
            if differ(&now, &before).is_empty() {
                before_count += 1;
                if let Ok(went) = went {
                    assert!(!went.ok && went.untouched, "step {n}: {went:?}");
                }
            } else {
                assert_eq!(differ(&now, &done), Vec::<String>::new(), "step {n}");
                after_count += 1;
                if let Ok(went) = went {
                    assert!(went.ok, "step {n}: {went:?}");
                }
            }
            if before_count > 0 && after_count == 0 {
                ok(run(&pc));
                same(&pc.files(), &done);
            }
        }
        assert!(
            before_count > 10 && after_count > 1,
            "{before_count} {after_count}"
        );
    }
}

#[test]
fn an_undo_that_fails_or_is_cut_off_leaves_all_or_nothing() {
    at_every_step(
        "undo-steps",
        |pc| {
            pc.install(sol("red"));
            put(&pc.video(), "changed since");
        },
        Pc::undo,
    );
}

#[test]
fn a_removal_that_fails_or_is_cut_off_leaves_all_or_nothing() {
    at_every_step("remove-steps", |pc| pc.install(sol("red")), |pc| pc.remove(true));
}

#[test]
fn removing_leaves_the_game_as_it_was_before_the_pack() {
    let pc = Pc::new("remove");
    std::fs::remove_file(pc.citadel("addons/pak01_dir.vpk")).unwrap();
    std::fs::remove_file(pc.citadel("addons/readme.txt")).unwrap();
    std::fs::remove_dir(pc.citadel("addons")).unwrap();
    let before = pc.files();
    pc.install(|_| {});
    pc.install(sol("red"));
    put(&pc.video(), VIDEO.replace("1440", "1200"));
    let way = pc.ways().remove.unwrap();
    assert_eq!((way.mods, way.own, way.sol_back), (2, 0, true));
    assert_eq!(way.sol, pc.map().metadata().unwrap().len());
    let installed = pc.files();
    assert_eq!(ok(pc.remove(true)).notes, Vec::<String>::new());
    // only the keybinds that the pack carried over are still there
    let keys = "steam/userdata/1001/1422450/local/cfg/user_keys_0_slot0.vcfg";
    assert_eq!(differ(&pc.files(), &before), [keys]);
    let ctx = pc.ctx();
    assert!(ctx.first_install && ctx.gameinfo_is_stock);
    assert!(pc.ways().remove.is_none());
    assert_eq!(pc.undo_way().what, "removal");
    ok(pc.undo());
    same(&pc.files(), &installed);
    // and the installs before it can still be undone
    assert_eq!(pc.undo_way().what, "install");
}

#[test]
fn own_mods_stay_and_keep_loading_or_go_to_the_backup() {
    let pc = Pc::new("own");
    pc.install(|_| {});
    let installed = pc.files();
    // the pack moved the player's skin to a free number
    let moved = pc
        .ctx()
        .scan
        .slots
        .iter()
        .find(|s| s.kind == crate::addons::SlotKind::Foreign)
        .unwrap()
        .name
        .clone();
    assert_eq!(pc.ways().remove.unwrap().own, 1);
    ok(pc.remove(true));
    assert_eq!(
        std::fs::read(pc.citadel("addons").join(&moved)).unwrap(),
        skin("abrams")
    );
    let text = std::fs::read_to_string(pc.citadel("gameinfo.gi")).unwrap();
    assert_eq!(valve::without_addons(&text).as_bytes(), valve::GAMEINFO);
    assert!(text.contains("citadel/addons"));
    // to the app the pack was never here
    let ctx = pc.ctx();
    assert!(ctx.first_install && ctx.gameinfo_is_stock && !ctx.settings_in_game_folder);
    ok(pc.undo());
    same(&pc.files(), &installed);
    ok(pc.remove(false));
    assert!(!pc.citadel("addons").join(&moved).exists());
    assert!(pc.citadel("addons/readme.txt").is_file());
    assert_eq!(std::fs::read(pc.citadel("gameinfo.gi")).unwrap(), valve::GAMEINFO);
    ok(pc.undo());
    same(&pc.files(), &installed);
    // an install on top of a removal starts from Valve's file again, also in the next removal
    ok(pc.remove(true));
    pc.install(|_| {});
    ok(pc.remove(false));
    assert_eq!(std::fs::read(pc.citadel("gameinfo.gi")).unwrap(), valve::GAMEINFO);
}

#[test]
fn removing_without_any_backup_gives_valves_files() {
    let pc = Pc::new("nobackup");
    pc.install(|_| {});
    std::fs::remove_dir_all(&pc.env.backup_root).unwrap();
    let went = ok(pc.remove(false));
    assert_eq!(went.notes.len(), 1, "{:?}", went.notes);
    assert_eq!(std::fs::read(pc.citadel("gameinfo.gi")).unwrap(), valve::GAMEINFO);
    assert!(!pc.video().exists() && !pc.citadel("cfg/video.txt").exists());
    // fps_max 0 was in the pack's block: without a backup nobody knows that it was the player's too
    assert_eq!(
        std::fs::read_to_string(pc.citadel("cfg/autoexec.cfg")).unwrap(),
        "// mine\r\n\r\n\tmine 1\r\n"
    );
}

#[test]
fn removing_after_a_game_update_keeps_valves_new_file() {
    let pc = Pc::new("dropped");
    pc.install(|_| {});
    let newer = ps::decode(valve::GAMEINFO) + "// newer\r\n";
    put(&pc.citadel("gameinfo.gi"), &newer);
    ok(pc.remove(false));
    assert_eq!(std::fs::read_to_string(pc.citadel("gameinfo.gi")).unwrap(), newer);
    ok(pc.undo());
    assert_eq!(std::fs::read_to_string(pc.citadel("gameinfo.gi")).unwrap(), newer);
}

#[test]
fn the_players_new_lines_and_new_graphics_card_are_kept() {
    let pc = Pc::new("card");
    pc.install(|_| {});
    let auto = pc.citadel("cfg/autoexec.cfg");
    put(&auto, std::fs::read_to_string(&auto).unwrap() + "mine 2\r\n");
    let video = std::fs::read_to_string(pc.video()).unwrap();
    put(
        &pc.video(),
        video.replace("\"DeviceID\"\t\t\"1\"", "\"DeviceID\"\t\t\"77\""),
    );
    ok(pc.remove(true));
    assert_eq!(
        std::fs::read_to_string(&auto).unwrap(),
        "fps_max 0\r\n// mine\r\n\r\n\tmine 1\r\nmine 2\r\n"
    );
    let want = VIDEO.replace("\"DeviceID\"\t\t\"1\"", "\"DeviceID\"\t\t\"77\"");
    assert_eq!(std::fs::read_to_string(pc.video()).unwrap(), want);
}

#[test]
fn a_write_protected_file_stays_so() {
    let pc = Pc::new("readonly");
    fsops::set_read_only(&pc.video(), true).unwrap();
    let before = pc.files();
    pc.install(|_| {});
    ok(pc.undo());
    same(&pc.files(), &before);
    assert!(fsops::read_only(&pc.video()));
}

#[test]
fn project_sols_maps_come_back() {
    let pc = Pc::new("sol");
    let plain = pc.files();
    pc.install(sol("today"));
    let own = pc.files();
    pc.install(sol("red"));
    let red = pc.files();
    assert_ne!(own[&key(&pc)], red[&key(&pc)]);
    // another colour, made from the map in the game: the download is not needed
    std::fs::rename(pc.root.join("cache/sol.zip"), pc.root.join("sol.zip")).unwrap();
    pc.install(sol("today"));
    ok(pc.undo());
    same(&pc.files(), &red);
    pc.install(|_| {});
    let without = pc.files();
    // taken out, and the download is gone: nothing else has changed, so there is nothing to undo
    let gone = "Project Sol's maps don't come back. Their download is not saved any more.";
    assert_eq!(pc.undo_way().blocked, gone);
    assert!(!pc.undo().ok);
    same(&pc.files(), &without);
    // the rest comes back without them
    std::fs::rename(pc.root.join("sol.zip"), pc.root.join("cache/sol.zip")).unwrap();
    pc.install(sol("red"));
    std::fs::rename(pc.root.join("cache/sol.zip"), pc.root.join("sol.zip")).unwrap();
    pc.install(|w| w.ticked = Default::default());
    assert_eq!(pc.undo_way().stays, [gone]);
    ok(pc.undo());
    assert!(!pc.map().exists() && !pc.citadel("deadlockpack_maps.json").exists());
    assert!(pc.citadel("addons/pak02_dir.vpk").is_file());
    // with the download
    std::fs::rename(pc.root.join("sol.zip"), pc.root.join("cache/sol.zip")).unwrap();
    pc.install(sol("red"));
    let red = pc.files();
    pc.install(|_| {});
    ok(pc.undo());
    same(&pc.files(), &red);
    // a map that was not there before goes
    let clean = Pc::new("sol-clean");
    clean.install(sol("red"));
    ok(clean.undo());
    same(&clean.files(), &plain);
}

fn key(pc: &Pc) -> String {
    ps::show(pc.map().strip_prefix(&pc.root).unwrap()).replace('\\', "/")
}

#[test]
fn maps_that_valve_has_changed_since_do_not_come_back() {
    let pc = Pc::new("sol-old");
    pc.install(sol("red"));
    ok(pc.remove(true));
    put(&pc.citadel("maps/dl_midtown.vpk"), b"valve's new midtown");
    let way = pc.undo_way();
    assert_eq!(
        way.stays,
        ["Project Sol's maps don't come back. A game update has changed these maps since then."]
    );
    ok(pc.undo());
    assert!(!pc.map().exists() && pc.citadel("addons/pak02_dir.vpk").is_file());
    assert_eq!(pc.ctx().maps.error, None);
}

#[test]
fn another_mods_map_comes_back_from_its_copy() {
    let pc = Pc::new("foreign");
    put(&pc.map(), "another mod's map");
    let before = pc.files();
    pc.install(sol("red"));
    ok(pc.undo());
    same(&pc.files(), &before);
}

#[test]
fn only_the_apps_own_old_backups_are_deleted() {
    let pc = Pc::new("clean");
    let root = pc.env.backup_root.clone();
    // eight older ones, as an app before this one left them; the third is the last from before the pack
    for i in 1..=8 {
        let dir = root.join(format!("2026-01-0{i}_10-00-00"));
        put(&dir.join(journal::HOW_TO), "how");
        put(&dir.join("userdata/1001/video.txt"), "0123456789");
        let mark = if i > 3 { autoexec_start() } else { "mine".into() };
        put(&dir.join("game/citadel/cfg/autoexec.cfg"), mark);
        let gi = ps::decode(valve::GAMEINFO);
        put(
            &dir.join("game/citadel/gameinfo.gi"),
            if i > 3 {
                valve::with_addons(&gi).unwrap().replace("// added by", "// ")
            } else {
                gi
            },
        );
    }
    // none of these is the app's own
    let others = [
        root.join("2026-01-01_10-00-01/a file of the player's.txt"),
        root.join("My screenshots/1.png"),
        root.join("2026-01-01/HOW TO RESTORE.txt"),
        root.join("install-log.txt"),
    ];
    for p in &others {
        put(p, "keep");
    }
    put(&others[0].with_file_name(journal::HOW_TO), "how");
    let list = |pc: &Pc| journal::backups(&root, Some(&pc.root.join("game")));
    let have = list(&pc);
    assert_eq!(have.count, 8);
    let old = have.old.unwrap();
    assert_eq!(old.names, ["2026-01-02_10-00-00"]);
    // names that were not offered are never deleted, whatever asks for it
    let all: Vec<String> = [
        "2026-01-02_10-00-00",
        "2026-01-08_10-00-00",
        "My screenshots",
        "..",
        "2026-01-01_10-00-01",
    ]
    .map(String::from)
    .into();
    let done = back::clean(Some(&pc.ctx()), &pc.env, &all);
    assert_eq!((done.removed, done.freed, done.left), (1, old.bytes, 4));
    assert!(others.iter().all(|p| p.is_file()));
    assert_eq!((list(&pc).count, list(&pc).old), (7, None));
}

fn autoexec_start() -> String {
    format!(
        "{}\r\nx\r\n{}\r\n",
        crate::autoexec::AUTO_START,
        crate::autoexec::AUTO_END
    )
}

#[test]
fn a_backup_that_could_not_be_deleted_whole_can_be_tried_again() {
    let pc = Pc::new("clean-fails");
    for i in 0..9 {
        pc.install(|w| {
            if i % 2 == 1 {
                w.ticked = Default::default();
            }
        });
    }
    let old = pc.ways().backups.old.unwrap();
    assert_eq!(old.names.len(), 3);
    hooks::set(|what, p| {
        if what == "remove" && p.ends_with("gameinfo.gi") {
            Err("held".into())
        } else {
            Ok(())
        }
    });
    let done = back::clean(Some(&pc.ctx()), &pc.env, &old.names);
    hooks::clear();
    assert_eq!((done.removed, done.left, done.why.as_str()), (0, 3, "held"));
    assert_eq!(pc.ways().backups.old.unwrap().names, old.names);
    assert_eq!(back::clean(Some(&pc.ctx()), &pc.env, &old.names).removed, 3);
    // the newest ones can still be undone, one after the other
    for _ in 0..5 {
        ok(pc.undo());
    }
    assert!(pc.ways().undo.is_none());
    // and the first one is still there for a removal
    ok(pc.remove(true));
    assert_eq!(
        std::fs::read(pc.citadel("cfg/autoexec.cfg")).unwrap(),
        AUTOEXEC.as_bytes()
    );
}

#[cfg(unix)]
#[test]
fn links_are_never_followed() {
    let pc = Pc::new("links");
    let root = &pc.env.backup_root;
    put(&pc.root.join("private/1.txt"), "mine");
    for i in 1..=9 {
        put(
            &root.join(format!("2026-01-0{i}_10-00-00")).join(journal::HOW_TO),
            "how",
        );
    }
    std::os::unix::fs::symlink(pc.root.join("private"), root.join("2026-01-02_10-00-00/game")).unwrap();
    std::fs::remove_dir_all(root.join("2026-01-03_10-00-00")).unwrap();
    std::os::unix::fs::symlink(pc.root.join("private"), root.join("2026-01-03_10-00-00")).unwrap();
    let old = journal::backups(root, Some(&pc.root.join("game"))).old.unwrap();
    assert_eq!(old.names, ["2026-01-04_10-00-00"]);
    let all: Vec<String> = pc.backups();
    assert_eq!(journal::clean(root, None, &all).removed, 0);
    assert_eq!(journal::clean(root, Some(&pc.root.join("game")), &all).removed, 1);
    assert_eq!(
        std::fs::read_to_string(pc.root.join("private/1.txt")).unwrap(),
        "mine"
    );
}

#[test]
fn a_removal_cut_off_while_copying_does_not_hide_the_install() {
    for (step, name) in [
        ("copy", "video.txt"),
        ("write", journal::UNDO),
        ("remove", journal::UNDONE),
    ] {
        let pc = Pc::new("copying");
        let before = pc.files();
        pc.install(|_| {});
        hooks::set(move |what, p| {
            if what == step && p.ends_with(name) {
                panic!("the program ends")
            } else {
                Ok(())
            }
        });
        let run = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| pc.remove(true)));
        hooks::clear();
        assert!(run.is_err());
        assert!(!back::recover(&pc.env, None).unwrap());
        assert_eq!(pc.undo_way().what, "install", "{step} {name}");
        ok(pc.undo());
        same(&pc.files(), &before);
    }
}

#[test]
fn the_backup_that_the_next_undo_needs_is_never_old() {
    let pc = Pc::new("needed");
    pc.install(|_| {});
    let first = pc.files();
    pc.install(|w| w.ticked = Default::default());
    let need = pc.backups().pop().unwrap();
    let all = |pc: &Pc| pc.ways().backups.old.map(|o| o.names).unwrap_or_default();
    for i in 0..7 {
        hooks::set(|what, p| {
            if what == "write" && p.ends_with("citadel/gameinfo.gi") && !ps::show(p).contains("backup") {
                return Err("the disk is full".into());
            }
            Ok(())
        });
        let failed = !matches!(pc.try_install(|_| {}), Outcome::Finished(f) if !f.failed);
        hooks::clear();
        assert!(failed);
        assert!(!all(&pc).contains(&need), "after {i}");
    }
    assert!(pc.backups().len() > 7);
    back::clean(Some(&pc.ctx()), &pc.env, &all(&pc));
    ok(pc.undo());
    same(&pc.files(), &first);
}

#[test]
fn what_another_pc_did_is_left_alone() {
    let pc = Pc::new("two-pcs");
    let before = pc.files();
    pc.install(|_| {});
    for i in 1..=9 {
        // the game is in the same place there, and Documents is shared
        let dir = pc
            .env
            .backup_root
            .join(format!("20{}-01-01_10-00-00", 20 + 9 * i));
        put(&dir.join(journal::HOW_TO), "how");
        let note = serde_json::json!({ "format": 1, "pc": "OTHER", "what": "install", "first": true,
            "game": ps::show(&pc.root.join("game")), "prev": "" });
        put(&dir.join(journal::UNDO), note.to_string());
    }
    let ways = pc.ways();
    assert_eq!((ways.backups.count, ways.backups.old), (1, None));
    pc.install(|w| w.ticked = Default::default());
    ok(pc.undo());
    ok(pc.undo());
    same(&pc.files(), &before);
    assert!(pc.ways().undo.is_none());
    assert_eq!(pc.backups().len(), 2);
    let all = std::fs::read_dir(&pc.env.backup_root).unwrap().flatten();
    assert_eq!(all.filter(|e| e.path().is_dir()).count(), 11);
}

fn gameinfo(pc: &Pc) -> Vec<u8> {
    std::fs::read(pc.citadel("gameinfo.gi")).unwrap()
}

#[test]
fn an_older_versions_gameinfo_is_never_called_valves_own() {
    let pc = Pc::new("older");
    let older = [b"// older\r\n", valve::GAMEINFO].concat();
    put(&pc.citadel("gameinfo.gi"), &older);
    pc.update("6900");
    pc.install(|_| {});
    // of the version that is installed
    assert!(!ok(pc.remove(false)).check);
    assert_eq!(gameinfo(&pc), older);
    ok(pc.undo());
    // Steam has updated the game, and nothing tells whether this file is another one now
    pc.update("6960");
    assert!(ok(pc.remove(false)).check);
    assert_eq!(gameinfo(&pc), older);
    // an install and another removal don't make it any surer
    pc.install(|_| {});
    assert!(ok(pc.remove(false)).check);
    // Steam's file has come over the pack's: that one is of the version there is
    pc.install(|_| {});
    let newer = [b"// newer\r\n", valve::GAMEINFO].concat();
    put(&pc.citadel("gameinfo.gi"), &newer);
    assert!(!ok(pc.remove(false)).check);
    assert_eq!(gameinfo(&pc), newer);
}

#[test]
fn the_built_in_gameinfo_is_valves_own_for_its_version_only() {
    for (version, check) in [
        ("6950", false),
        ("6953", false),
        ("6954", false),
        ("6956", false),
        ("6951", true),
        ("", true),
    ] {
        let pc = Pc::new("built-in");
        pc.install(|_| {});
        std::fs::remove_dir_all(&pc.env.backup_root).unwrap();
        pc.update(version);
        assert_eq!(ok(pc.remove(true)).check, check, "{version}");
    }
}

/// A game update that leaves gameinfo.gi alone needs no new app: Steam's list has the built-in file's hash.
#[test]
fn the_built_in_gameinfo_is_valves_own_on_any_version_whose_list_has_it() {
    for version in ["6955", "7100", ""] {
        let pc = Pc::new("any-build");
        pc.install(|_| {});
        std::fs::remove_dir_all(&pc.env.backup_root).unwrap();
        pc.update(version);
        pc.steam_lists(valve::GAMEINFO);
        assert!(!ok(pc.remove(false)).check, "{version}");
        assert_eq!(gameinfo(&pc), valve::GAMEINFO);
        // the list has another one: a build that is known doesn't make it right
        let pc = Pc::new("any-build-changed");
        pc.install(|_| {});
        std::fs::remove_dir_all(&pc.env.backup_root).unwrap();
        pc.update("6954");
        pc.steam_lists(b"a new gameinfo.gi");
        assert!(ok(pc.remove(false)).check);
    }
}

#[test]
fn steams_list_tells_which_gameinfo_is_the_right_one() {
    let pc = Pc::new("list");
    let older = [b"// older\r\n", valve::GAMEINFO].concat();
    put(&pc.citadel("gameinfo.gi"), &older);
    pc.install(|_| {});
    // an update that has not changed the file
    pc.update("6960");
    pc.steam_lists(&older);
    assert!(!ok(pc.remove(false)).check);
    assert_eq!(gameinfo(&pc), older);
    ok(pc.undo());
    // the right one is not the newest copy
    pc.steam_lists(valve::GAMEINFO);
    assert!(!ok(pc.remove(false)).check);
    assert_eq!(gameinfo(&pc), valve::GAMEINFO);
    ok(pc.undo());
    // none of the copies is the right one, whatever the version says
    pc.update("6950");
    pc.steam_lists(b"another");
    assert!(ok(pc.remove(false)).check);
    ok(pc.undo());
    // one list is missing: the version decides
    std::fs::remove_file(pc.root.join("steam/depotcache/2_20.manifest")).unwrap();
    assert!(!ok(pc.remove(false)).check);
}

/// A player who loaded own mods before the pack: their gameinfo.gi has the addons line.
fn modder(tag: &str) -> Pc {
    let pc = Pc::new(tag);
    let gi = valve::with_addons(&ps::decode(valve::GAMEINFO)).unwrap();
    put(
        &pc.citadel("gameinfo.gi"),
        gi.replace("// added by Deadlock Pack so that your own mods load", ""),
    );
    pc
}

#[test]
fn a_player_with_own_mods_gets_their_settings_back_at_a_removal() {
    let pc = modder("modder");
    assert!(!pc.ctx().gameinfo_is_stock);
    pc.install(|_| {});
    let dir = pc.env.backup_root.join(&pc.backups()[0]);
    assert_eq!(
        std::fs::read_to_string(dir.join("userdata/1001/video.txt")).unwrap(),
        VIDEO
    );
    let went = ok(pc.remove(true));
    assert_eq!(
        std::fs::read_to_string(pc.video()).ok().as_deref(),
        Some(VIDEO),
        "{:?}",
        went.notes
    );
    assert_eq!(
        std::fs::read_to_string(pc.citadel("cfg/autoexec.cfg")).unwrap(),
        AUTOEXEC
    );
}

#[test]
fn the_same_after_a_first_install_by_an_older_app() {
    let pc = modder("older");
    pc.install(|_| {});
    std::fs::remove_file(pc.env.backup_root.join(&pc.backups()[0]).join(journal::UNDO)).unwrap();
    pc.install(|w| w.ticked = Default::default());
    let went = ok(pc.remove(true));
    assert_eq!(
        std::fs::read_to_string(pc.video()).ok().as_deref(),
        Some(VIDEO),
        "{:?}",
        went.notes
    );
}

/// The pack made the second account's video.txt: no backup holds one of the player's.
#[test]
fn a_video_txt_that_the_pack_made_goes() {
    let pc = Pc::new("made");
    std::fs::create_dir_all(second(&pc).parent().unwrap()).unwrap();
    pc.install(|_| {});
    assert!(second(&pc).is_file());
    pc.install(|w| w.ticked = Default::default());
    ok(pc.remove(true));
    assert!(!second(&pc).exists());
}

fn second(pc: &Pc) -> PathBuf {
    pc.root.join("steam/userdata/2002/1422450/local/cfg/video.txt")
}

#[test]
fn an_account_that_came_after_the_first_install_gets_its_own_back() {
    let pc = Pc::new("second");
    pc.install(|_| {});
    let theirs = VIDEO.replace("1440", "1080");
    put(&second(&pc), &theirs);
    pc.install(|w| w.ticked = Default::default());
    let went = ok(pc.remove(true));
    assert_eq!(
        std::fs::read_to_string(second(&pc)).ok(),
        Some(theirs),
        "{:?}",
        went.notes
    );
}

#[test]
fn an_account_the_pack_never_wrote_to_is_left_alone() {
    let pc = Pc::new("never");
    pc.install(|_| {});
    let theirs = VIDEO.replace("1440", "1080");
    put(&second(&pc), &theirs);
    let went = ok(pc.remove(true));
    assert_eq!(
        std::fs::read_to_string(second(&pc)).ok(),
        Some(theirs),
        "{:?}",
        went.notes
    );
}

const NO_BACKUP: &str = "The game picks its graphics settings anew at the next start: there was no backup of yours from before the pack.";
const NONE_BEFORE: &str =
    "The game picks its graphics settings anew at the next start: it had none before the pack.";
const ACCOUNT_BACK: &str = "Your graphics settings from before the pack are back. A Steam account that had none of its own then has none again.";
const ACCOUNT: &str =
    "A Steam account that had no graphics settings of its own before the pack has none again.";

const MISSED: &str =
    "Not all of your graphics settings from before the pack are back in the game. The backup has them.";

/// Removes the pack and compares both video.txt of the first account and the second account's with what they should
/// be, and what is said about them.
#[track_caller]
fn settings_after(pc: &Pc, files: [Option<&str>; 3], notes: &[&str]) {
    let went = ok(pc.remove(true));
    let read = |p: PathBuf| std::fs::read_to_string(p).ok();
    let now = [
        read(pc.citadel("cfg/video.txt")),
        read(pc.video()),
        read(second(pc)),
    ];
    assert_eq!(now.each_ref().map(Option::as_deref), files);
    assert_eq!(went.notes, notes);
}

/// The Steam account has a folder for the game, but no video.txt in it, and the game folder has one.
#[test]
fn an_account_without_settings_does_not_mean_that_there_was_no_backup() {
    let pc = Pc::new("words-folder");
    let theirs = VIDEO.replace("1440", "1080");
    put(&pc.citadel("cfg/video.txt"), &theirs);
    std::fs::remove_file(pc.video()).unwrap();
    pc.install(|_| {});
    assert!(pc.video().is_file());
    settings_after(&pc, [Some(&theirs), None, None], &[ACCOUNT_BACK]);
    // the same with the backups of two installs, and after going back to the pack
    ok(pc.undo());
    pc.install(|w| w.ticked = Default::default());
    settings_after(&pc, [Some(&theirs), None, None], &[ACCOUNT_BACK]);
}

#[test]
fn what_is_said_about_the_settings_is_so_for_each_account() {
    // (with no video.txt anywhere there is no resolution to start from)
    let size = |w: &mut Window| (w.res_w, w.res_h) = ("2560".into(), "1440".into());
    // both had settings: nothing to say
    let pc = Pc::new("words-both");
    let theirs = VIDEO.replace("1440", "1080");
    put(&second(&pc), &theirs);
    put(&pc.citadel("cfg/video.txt"), &theirs);
    pc.install(|_| {});
    settings_after(&pc, [Some(&theirs), Some(VIDEO), Some(&theirs)], &[]);
    // only the first had
    let pc = Pc::new("words-one");
    std::fs::create_dir_all(second(&pc).parent().unwrap()).unwrap();
    pc.install(|_| {});
    settings_after(&pc, [None, Some(VIDEO), None], &[ACCOUNT_BACK]);
    // the first had none, the second came later and is left alone
    let pc = Pc::new("words-later");
    std::fs::remove_file(pc.video()).unwrap();
    pc.install(size);
    put(&second(&pc), &theirs);
    settings_after(&pc, [None, None, Some(&theirs)], &[ACCOUNT]);
    // nobody had any, with and without an account
    let pc = Pc::new("words-none");
    std::fs::remove_file(pc.video()).unwrap();
    pc.install(size);
    settings_after(&pc, [None, None, None], &[NONE_BEFORE]);
    let pc = Pc::new("words-no-account");
    std::fs::remove_dir_all(pc.root.join("steam/userdata")).unwrap();
    pc.install(size);
    settings_after(&pc, [None, None, None], &[NONE_BEFORE]);
    // an account that had its own, and nothing in the game folder: nothing is missing
    let pc = Pc::new("words-usual");
    pc.install(|_| {});
    settings_after(&pc, [None, Some(VIDEO), None], &[]);
    // the backups are gone, with and without an account
    let pc = Pc::new("words-lost");
    pc.install(|_| {});
    std::fs::remove_dir_all(&pc.env.backup_root).unwrap();
    settings_after(&pc, [None, None, None], &[NO_BACKUP]);
    let pc = Pc::new("words-lost-no-account");
    std::fs::remove_dir_all(pc.root.join("steam/userdata")).unwrap();
    put(&pc.citadel("cfg/video.txt"), VIDEO);
    pc.install(|_| {});
    std::fs::remove_dir_all(&pc.env.backup_root).unwrap();
    settings_after(&pc, [None, None, None], &[NO_BACKUP]);
}

/// Copies in the backup that do not come back are never called missing.
#[test]
fn settings_that_only_the_backup_has_are_said_to_be_there() {
    let theirs = VIDEO.replace("1440", "1080");
    let gone = |p: PathBuf| std::fs::remove_file(p).unwrap();
    // deleted since the install: the account's, then the one in the game folder
    let pc = Pc::new("words-deleted");
    pc.install(|_| {});
    gone(pc.video());
    settings_after(&pc, [None, None, None], &[MISSED]);
    let pc = Pc::new("words-deleted-game");
    put(&pc.citadel("cfg/video.txt"), &theirs);
    gone(pc.video());
    pc.install(|_| {});
    gone(pc.citadel("cfg/video.txt"));
    settings_after(&pc, [None, None, None], &[MISSED, ACCOUNT]);
    // Steam is not found any more: the account keeps the pack's file
    let mut pc = Pc::new("words-no-steam");
    pc.install(|_| {});
    let packs = std::fs::read_to_string(pc.video()).unwrap();
    pc.env.steam_path = None;
    settings_after(&pc, [None, Some(&packs), None], &[MISSED]);
}

/// As a file that OneDrive keeps online only: it is there and can't be read, like the program's own memory here.
#[cfg(target_os = "linux")]
#[test]
fn a_copy_that_can_not_be_read_is_said_once_and_nothing_else_is_claimed() {
    const UNREAD: &str = "A video.txt stays as it is: the copy of yours in the backup can't be read.";
    let theirs = VIDEO.replace("1440", "1080");
    let install = |tag: &str, accounts: &[&str]| {
        let pc = Pc::new(tag);
        std::fs::create_dir_all(second(&pc).parent().unwrap()).unwrap();
        put(&pc.citadel("cfg/video.txt"), &theirs);
        if accounts.len() == 2 {
            put(&second(&pc), &theirs);
        }
        pc.install(|_| {});
        let dir = pc.env.backup_root.join(&pc.backups()[0]);
        for id in accounts {
            let copy = dir.join(format!("userdata/{id}/video.txt"));
            std::fs::remove_file(&copy).unwrap();
            std::os::unix::fs::symlink("/proc/self/mem", &copy).unwrap();
            assert!(copy.is_file() && std::fs::read(&copy).is_err());
        }
        let packs = std::fs::read_to_string(pc.video()).unwrap();
        (pc, packs)
    };
    let (pc, packs) = install("words-unread", &["1001", "2002"]);
    settings_after(&pc, [Some(&theirs), Some(&packs), Some(&packs)], &[UNREAD]);
    let (pc, packs) = install("words-unread-one", &["1001"]);
    settings_after(&pc, [Some(&theirs), Some(&packs), None], &[UNREAD, ACCOUNT]);
}

/// The first look at the files can be minutes before the first one moves.
#[test]
fn what_is_written_while_the_maps_are_made_is_not_lost() {
    for undo in [true, false] {
        let pc = Pc::new("between");
        pc.install(sol("red"));
        let video = pc.video();
        hooks::set(move |what, _| {
            if what == "list" {
                std::fs::write(&video, "new picks").unwrap();
            }
            Ok(())
        });
        let went = if undo { pc.undo() } else { pc.remove(true) };
        hooks::clear();
        assert!(!went.ok && went.untouched && !went.running);
        assert_eq!(went.why, "The file video.txt has changed just now. Try again.");
        assert_eq!(std::fs::read_to_string(pc.video()).unwrap(), "new picks");
        ok(if undo { pc.undo() } else { pc.remove(true) });
    }
}

#[test]
fn the_game_can_start_while_the_maps_are_made() {
    for undo in [true, false] {
        let pc = Pc::new("starts");
        pc.install(sol("red"));
        let before = pc.files();
        let runs = pc.game_runs.clone();
        hooks::set(move |what, _| {
            runs.set(runs.get() || what == "list");
            Ok(())
        });
        let went = if undo { pc.undo() } else { pc.remove(true) };
        hooks::clear();
        assert!(!went.ok && went.untouched && went.running);
        same(&pc.files(), &before);
    }
}

#[test]
fn clean_up_leaves_the_first_video_txt_of_every_account() {
    let pc = Pc::new("accounts");
    pc.install(|_| {});
    pc.install(|w| w.ticked = Default::default());
    put(&second(&pc), VIDEO.replace("1440", "1080"));
    for i in 0..8 {
        pc.install(|w| {
            if i % 2 == 0 {
                w.ticked = Default::default()
            }
        });
    }
    let (all, old) = (pc.backups(), pc.ways().backups.old.unwrap().names);
    assert_eq!(old, [&all[1..2], &all[3..all.len() - 5]].concat());
}

#[test]
fn an_undo_note_cannot_name_a_file_outside_the_game() {
    let pc = Pc::new("outside");
    pc.install(|_| {});
    let mine = pc.root.join("private/thesis.txt");
    put(&mine, "mine");
    let file = pc.env.backup_root.join(&pc.backups()[0]).join(journal::UNDO);
    let mut v: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    v["files"]
        .as_array_mut()
        .unwrap()
        .push(json!({"path": ps::show(&mine), "kind": "note", "was": null, "now": "00"}));
    put(&file, v.to_string());
    let went = pc.undo();
    assert!(mine.is_file(), "undo ok {}: deleted", went.ok);
}

/// The content of everything that lies anywhere below `dir`.
fn blobs(dir: &Path, out: &mut std::collections::HashSet<Vec<u8>>) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        if e.path().is_dir() {
            blobs(&e.path(), out)
        } else {
            out.insert(std::fs::read(e.path()).unwrap());
        }
    }
}

/// Installs, undos, removals, edits and game updates in any order, some failing or cut off at any step.
#[test]
fn nothing_of_the_players_is_ever_lost() {
    // (for more: DLP_RUNS=1000 DLP_FROM=5000)
    let number = |name: &str| std::env::var(name).ok().and_then(|v| v.parse::<u64>().ok());
    let (runs, from) = (number("DLP_RUNS").unwrap_or(15), number("DLP_FROM").unwrap_or(0));
    for seed in from..from + runs {
        let mut x = seed.wrapping_mul(0x9E3779B97F4A7C15) ^ 0xD1B54A32D192ED03;
        let mut rnd = move |n: u64| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x >> 11) % n
        };
        let pc = if rnd(2) == 0 {
            Pc::new("any")
        } else {
            modder("any")
        };
        let mut log: Vec<String> = Vec::new();
        // (what was there before each install or removal, whether anything was edited since)
        let mut stack: Vec<(Files, bool)> = Vec::new();
        let mut theirs: BTreeMap<String, Vec<u8>> = BTreeMap::new();
        for step in 0..14 {
            let before = pc.files();
            let tag = format!("{seed}-{step}");
            let op = rnd(12);
            let fail = rnd(4);
            let at = rnd(60) as usize + 1;
            let end = rnd(2) == 0 && op != 0 && op != 1 && op != 2;
            // the player's things that are in the game right now
            let mine: Vec<Vec<u8>> = theirs
                .values()
                .filter(|b| before.values().any(|v| v == *b))
                .cloned()
                .collect();
            if op <= 7 && fail == 0 {
                let n = Cell::new(0);
                hooks::set(move |what, p| {
                    n.set(n.get() + 1);
                    if n.get() != at {
                        return Ok(());
                    }
                    assert!(!end, "the program ends");
                    Err(format!("{what} {}", p.display()))
                });
            }
            let edited = |stack: &mut Vec<(Files, bool)>| stack.iter_mut().for_each(|s| s.1 = true);
            match op {
                0..=2 => {
                    let k = rnd(4);
                    let r = pc.try_install(|w| match k {
                        0 => w.ticked = Default::default(),
                        1 => sol("red")(w),
                        2 => sol("today")(w),
                        _ => {}
                    });
                    hooks::clear();
                    match r {
                        Outcome::Finished(f) if !f.failed => {
                            log.push(format!("install {k}"));
                            if pc.files() != before {
                                stack.push((before.clone(), false));
                            }
                        }
                        Outcome::Finished(f) if f.restored => {
                            log.push("install failed".into());
                            assert!(
                                differ(&pc.files(), &before).iter().all(|p| p.ends_with('/')),
                                "{log:#?}"
                            );
                        }
                        Outcome::Finished(f) => {
                            log.push("install mixed".into());
                            if f.undo {
                                stack.push((before.clone(), false));
                            } else {
                                stack.clear();
                            }
                        }
                        _ => {
                            // (no video.txt at all: the plan is refused)
                            log.push("install stopped".into());
                            assert!(
                                differ(&pc.files(), &before).iter().all(|p| p.ends_with('/')),
                                "{log:#?}"
                            );
                        }
                    }
                }
                3..=7 => {
                    let undo = op <= 5;
                    let way = if undo { pc.ways().undo } else { None };
                    let own = rnd(2) == 0;
                    let went = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        if undo { pc.undo() } else { pc.remove(own) }
                    }));
                    hooks::clear();
                    let whole = back::recover(&pc.env, None).unwrap();
                    let name = if undo { "undo" } else { "remove" };
                    let now = pc.files();
                    let strip = |f: &Files| {
                        let mut f = f.clone();
                        f.retain(|p, _| !p.ends_with('/') && !p.contains(".dlp_"));
                        f
                    };
                    let changed = strip(&now) != strip(&before);
                    log.push(format!(
                        "{name} own {own} {:?} recovered {whole} changed {changed}",
                        went.as_ref().map(|w| (w.ok, w.why.clone(), w.notes.clone())).ok()
                    ));
                    match &went {
                        Ok(w) if !w.ok => {
                            assert!(w.untouched && !changed, "{log:#?}");
                        }
                        _ => {}
                    }
                    let done = went.as_ref().map_or(changed, |w| w.ok);
                    if done && undo {
                        if let (Some((was, edited)), Some(way)) = (stack.pop(), way)
                            && !edited
                            && way.stays.is_empty()
                        {
                            assert_eq!(
                                differ(&strip(&now), &strip(&was)),
                                Vec::<String>::new(),
                                "{log:#?}"
                            );
                        }
                    } else if done {
                        stack.push((before.clone(), false));
                    }
                }
                // a mod of their own
                8 => {
                    let slot = [1, 2, 3, 40, 41][rnd(5) as usize];
                    let p = pc.citadel(&format!("addons/pak{slot:02}_dir.vpk"));
                    if p.is_file() && !mine.contains(&std::fs::read(&p).unwrap()) && rnd(2) == 0 {
                        continue;
                    }
                    let b = skin(&format!("hero{tag}"));
                    put(&p, &b);
                    theirs.insert(tag.clone(), b);
                    log.push(format!("own mod {slot}"));
                    edited(&mut stack);
                    continue;
                }
                9 => {
                    let b = VIDEO.replace("2560", &format!("9{step}{seed}")).into_bytes();
                    put(&pc.video(), &b);
                    theirs.insert(tag.clone(), b);
                    log.push("video".into());
                    edited(&mut stack);
                    continue;
                }
                10 => {
                    let b = format!(
                        "{}\r\nmine{tag} 1\r\n",
                        std::fs::read_to_string(pc.citadel("cfg/autoexec.cfg")).unwrap_or_default()
                    )
                    .into_bytes();
                    put(&pc.citadel("cfg/autoexec.cfg"), &b);
                    theirs.insert(tag.clone(), b);
                    log.push("autoexec".into());
                    edited(&mut stack);
                    continue;
                }
                _ => {
                    let b = format!("{}// {tag}\r\n", ps::decode(valve::GAMEINFO)).into_bytes();
                    pc.update(&format!("{}", 7000 + step));
                    put(&pc.citadel("gameinfo.gi"), &b);
                    log.push("game update".into());
                    edited(&mut stack);
                    continue;
                }
            }
            let mut all = Default::default();
            blobs(&pc.root, &mut all);
            for b in &mine {
                assert!(all.contains(b), "lost {}\n{log:#?}", String::from_utf8_lossy(b));
            }
            let left: Vec<String> = pc
                .files()
                .into_keys()
                .filter(|p| p.ends_with(".dlp_old"))
                .collect();
            assert!(
                op <= 2 || left.is_empty() || before.keys().any(|p| p.ends_with(".dlp_old")),
                "{left:?} {log:#?}"
            );
        }
    }
}

/// Cut off and put right again: such a removal never happened, also not later on.
#[test]
fn a_removal_that_was_rolled_back_does_not_come_alive_later() {
    let pc = Pc::new("alive");
    let plain = pc.files();
    pc.install(|w| w.ticked = Default::default());
    let first = pc.files();
    pc.install(|_| {});
    let second = pc.files();
    hooks::set(|what, p| {
        assert!(what != "move" || !p.ends_with("gameinfo.gi"), "the program ends");
        Ok(())
    });
    let cut = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| pc.remove(true)));
    hooks::clear();
    assert!(cut.is_err() && back::recover(&pc.env, None).unwrap());
    let now = pc.files();
    same(&now, &second);
    ok(pc.undo());
    same(&pc.files(), &first);
    assert_eq!(pc.undo_way().what, "install");
    ok(pc.undo());
    same(&pc.files(), &plain);
}

/// The undo worked but its note could not be closed (held, or the power went): it is not offered again later.
#[test]
fn an_undone_install_that_was_not_closed_does_not_come_alive_later() {
    let pc = Pc::new("close");
    let plain = pc.files();
    pc.install(|w| w.ticked = Default::default());
    pc.install(|_| {});
    hooks::set(|what, _| {
        if what == "close" {
            Err("held".into())
        } else {
            Ok(())
        }
    });
    ok(pc.undo());
    hooks::clear();
    ok(pc.undo());
    same(&pc.files(), &plain);
    assert!(pc.ways().undo.is_none(), "{:?}", pc.ways().undo);
}

/// The same with one ordinary change after it: the game writes its video.txt when it closes.
#[test]
fn a_removal_that_was_rolled_back_is_never_offered() {
    let pc = Pc::new("offered");
    pc.install(|_| {});
    hooks::set(|what, p| {
        assert!(what != "move" || !p.ends_with("gameinfo.gi"), "the program ends");
        Ok(())
    });
    let cut = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| pc.remove(true)));
    hooks::clear();
    assert!(cut.is_err() && back::recover(&pc.env, None).unwrap());
    assert_eq!(pc.undo_way().what, "install");
    put(&pc.video(), VIDEO.replace("1440", "1200"));
    assert_eq!(pc.undo_way().what, "install");
}

/// A config from somewhere else: not Valve's gameinfo.gi any more, but nothing of the pack either.
fn someone_elses_config(pc: &Pc) {
    let text = String::from_utf8(valve::GAMEINFO.to_vec()).unwrap();
    // their own addons line, not the one the app adds
    let theirs = valve::with_addons(&text)
        .unwrap()
        .replace("// added by Deadlock Pack so that your own mods load", "");
    put(&pc.citadel("gameinfo.gi"), theirs);
    put(
        &pc.citadel("cfg/autoexec.cfg"),
        "fps_max 300\r\nbind \"k\" \"+jump\"\r\n",
    );
}

#[test]
fn a_pc_that_never_had_the_pack_is_a_first_install() {
    let pc = Pc::new("never");
    // as a new game, with a skin of their own
    assert!(pc.ctx().first_install);
    someone_elses_config(&pc);
    let ctx = pc.ctx();
    assert!(ctx.first_install && !ctx.gameinfo_is_stock);
}

#[test]
fn any_one_mark_of_the_pack_means_it_was_here() {
    let pc = Pc::new("marks");
    someone_elses_config(&pc);
    let autoexec = pc.citadel("cfg/autoexec.cfg");
    let theirs = std::fs::read(&autoexec).unwrap();
    // the install record
    put(
        &pc.citadel("deadlockpack_install.json"),
        "{\"version\": \"7.0.0\"}",
    );
    assert!(!pc.ctx().first_install);
    std::fs::remove_file(pc.citadel("deadlockpack_install.json")).unwrap();
    // the pack's block in autoexec.cfg
    put(
        &autoexec,
        "// >>> Deadlock pack start\r\npack 1\r\n// <<< Deadlock pack end\r\n",
    );
    assert!(!pc.ctx().first_install);
    put(&autoexec, theirs);
}

#[test]
fn a_mod_of_the_packs_is_no_mark_of_it() {
    let pc = Pc::new("by-hand");
    // a player can have any of them from its maker, under any number
    let pack_mod = std::fs::read(pc.root.join("pack/addons/pak02_dir.vpk")).unwrap();
    for name in ["addons/pak80_dir.vpk", "addons/pak02_dir.vpk"] {
        put(&pc.citadel(name), &pack_mod);
        let ctx = pc.ctx();
        assert!(ctx.first_install, "{name}");
        // still known for what it is, so that an install does not leave it beside the pack's
        assert!(
            ctx.scan
                .slots
                .iter()
                .any(|s| s.kind == crate::addons::SlotKind::Pack)
        );
        assert!(
            back::ways(Some(&ctx), &pc.manifest, &pc.env).remove.is_none(),
            "{name}"
        );
        std::fs::remove_file(pc.citadel(name)).unwrap();
    }
}

#[test]
fn a_game_update_does_not_make_it_a_first_install_again() {
    let pc = Pc::new("updated");
    pc.install(|_| {});
    put(&pc.citadel("gameinfo.gi"), valve::GAMEINFO);
    let ctx = pc.ctx();
    assert!(ctx.gameinfo_is_stock && !ctx.first_install);
}

// ---- a cut off install, and what happened between the cut and the next start ----

fn kept(pc: &Pc) -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    for e in std::fs::read_dir(&pc.env.backup_root).unwrap().flatten() {
        if e.file_name().to_string_lossy().starts_with("kept_") {
            for f in std::fs::read_dir(e.path()).unwrap().flatten() {
                out.push(std::fs::read(f.path()).unwrap());
            }
        }
    }
    out
}

fn cut_list(pc: &Pc) -> (PathBuf, Value) {
    let path = std::fs::read_dir(&pc.env.backup_root)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .find(|p| p.file_name().unwrap().to_string_lossy().starts_with("installing"))
        .unwrap();
    let v = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    (path, v)
}

fn cut_backup(pc: &Pc) -> PathBuf {
    pc.env
        .backup_root
        .join(cut_list(pc).1["backup"].as_str().unwrap())
}

fn cut_late_with(pc: &Pc, pick: impl FnOnce(&mut Window)) {
    hooks::set(|what, _| {
        assert!(what != "verify", "the program ends");
        Ok(())
    });
    let run = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| pc.try_install(pick)));
    hooks::clear();
    assert!(run.is_err(), "{run:?}");
}

/// Maps are not copied into the backup, so a .dlp_old without its map is the only one there is.
#[test]
fn an_install_does_not_delete_the_only_copy_of_a_map() {
    let pc = Pc::new("cut-only-map");
    // app 2.2.0 was cut off between "old map aside" and "new map in place"
    let old = pc.citadel("addons/maps/dl_midtown.vpk.dlp_old");
    put(&old, b"the player's own map");
    pc.install(sol("today"));
    assert!(
        old.is_file(),
        "the player's own map is gone, and no backup has it"
    );
}

/// Sol's own installer, used after the pack's was cut off.
#[test]
fn a_map_somebody_else_put_there_since_is_kept() {
    for before in [false, true] {
        let pc = Pc::new("cut-map-since");
        if before {
            put(&pc.map(), b"an earlier map of the player's");
        }
        cut_late_with(&pc, sol("today"));
        put(&pc.map(), b"put here since by Sol's own installer");
        pc.start_again();
        let there = std::fs::read(pc.map()).unwrap_or_default();
        assert!(
            there.starts_with(b"put here since")
                || kept(&pc).iter().any(|k| k.starts_with(b"put here since")),
            "deleted without a copy (a map was there before: {before})"
        );
    }
}

/// The backup folder is gone (deleted by hand), the list beside it is not.
#[test]
fn nothing_is_deleted_when_the_backup_is_gone() {
    let pc = Pc::new("cut-gone");
    cut_late(&pc);
    let now = pc.files();
    std::fs::remove_dir_all(cut_backup(&pc)).unwrap();
    let said = back::recover_install(&pc.env, Some(&pc.root.join("game")));
    assert_ne!(said, Ok(true), "it says that every file is back");
    same(&pc.files(), &now);
    let log = pc.log();
    assert!(
        log.contains("Nothing was put back: ") && log.contains(" is missing. "),
        "{log}"
    );
    assert!(!log.contains("Your files are back"), "{log}");
    // the app can go on
    assert!(!back::unfinished(&pc.env));
    pc.install(|_| {});
}

/// One copy is missing.
#[test]
fn a_missing_copy_is_not_called_success() {
    let pc = Pc::new("cut-missing");
    cut_late(&pc);
    std::fs::remove_file(pj(&cut_backup(&pc), "game\\citadel\\gameinfo.gi")).unwrap();
    let said = back::recover_install(&pc.env, Some(&pc.root.join("game")));
    assert_ne!(said, Ok(true), "gameinfo.gi is still the pack's");
    assert!(pc.log().contains("gameinfo.gi is missing. "), "{}", pc.log());
}

/// A copy that is damaged must not replace a whole file.
#[test]
fn a_damaged_copy_is_not_put_into_the_game() {
    let pc = Pc::new("cut-damaged");
    cut_late(&pc);
    let copy = pj(&cut_backup(&pc), "game\\citadel\\gameinfo.gi");
    let long = std::fs::metadata(&copy).unwrap().len() as usize;
    std::fs::write(&copy, vec![0; long]).unwrap();
    let _ = back::recover_install(&pc.env, Some(&pc.root.join("game")));
    assert!(
        std::fs::read(pc.citadel("gameinfo.gi")).unwrap() != vec![0; long],
        "gameinfo.gi is all zeros now"
    );
    assert!(pc.log().contains("gameinfo.gi is damaged. "), "{}", pc.log());
}

/// Game and backups on two disks: the deletion of "unfinished" can be lost with the power while the game's
/// files are already changed.
#[test]
fn a_note_that_came_back_with_the_power_does_not_hide_the_cut() {
    let pc = Pc::new("cut-note");
    let before = pc.files();
    cut_late(&pc);
    let prev = cut_list(&pc).1["prev"].as_str().unwrap().to_string();
    journal::Journal::bare("unfinished", prev)
        .write(&cut_backup(&pc), journal::UNDONE)
        .unwrap();
    pc.start_again();
    same(&pc.files(), &before);
}

/// The player gave up on the pack and put a skin of their own on a free number; swap::recover leaves it.
#[test]
fn a_mod_the_player_added_since_stays_in_the_game() {
    let pc = Pc::new("cut-own-mod");
    cut_late(&pc);
    let own = skin("haze");
    put(&pc.citadel("addons/pak02_dir.vpk"), &own);
    pc.start_again();
    assert!(
        pc.files().values().any(|b| *b == own),
        "out of the game (copies kept: {})",
        kept(&pc).len()
    );
    let log = pc.log();
    assert!(
        log.contains("but for these:") && log.contains("pak02_dir.vpk stays: "),
        "{log}"
    );
}

/// Keybinds that a power cut left as zeros are not what "the game has saved since".
#[test]
fn keybinds_full_of_zeros_are_put_back() {
    let pc = Pc::new("cut-keys");
    let before = pc.files();
    cut_late(&pc);
    let keys: Vec<PathBuf> = cut_list(&pc).1["files"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["kind"] == "keys")
        .map(|f| PathBuf::from(f["path"].as_str().unwrap()))
        .collect();
    assert!(!keys.is_empty(), "this install carries no keybinds");
    for k in &keys {
        put(k, [0; 4]);
    }
    pc.start_again();
    same(&pc.files(), &before);
}

/// A file that can be copied but not deleted (another program has it open): every start makes one more copy.
#[test]
fn a_held_file_is_not_copied_again_at_every_start() {
    let pc = Pc::new("cut-held");
    cut_late(&pc);
    put(&pc.video(), "changed since");
    let video = pc.video();
    hooks::set(move |what, path| match what == "remove" && path == video {
        true => Err("held".into()),
        false => Ok(()),
    });
    for _ in 0..3 {
        assert!(back::recover_install(&pc.env, Some(&pc.root.join("game"))).is_err());
    }
    hooks::clear();
    assert!(kept(&pc).len() <= 1, "{} copies", kept(&pc).len());
}

/// One file that is held must not keep the others from going back.
#[test]
fn one_held_file_does_not_stop_the_others() {
    let pc = Pc::new("cut-one-held");
    cut_late(&pc);
    hooks::set(
        |what, path| match what != "copy" && path.to_string_lossy().contains("pak01_dir") {
            true => Err("held".into()),
            false => Ok(()),
        },
    );
    assert!(back::recover_install(&pc.env, Some(&pc.root.join("game"))).is_err());
    hooks::clear();
    assert!(
        std::fs::read(pc.citadel("gameinfo.gi")).unwrap() == valve::GAMEINFO,
        "gameinfo.gi was not tried"
    );
}

/// The same with a real lock: another program has the mod open and lets nobody replace or delete it.
#[cfg(windows)]
#[test]
fn a_mod_that_a_program_holds_goes_back_once_it_is_let_go() {
    use std::os::windows::fs::OpenOptionsExt;
    let pc = Pc::new("cut-really-held");
    let before = pc.files();
    cut_late(&pc);
    let held = std::fs::File::options()
        .read(true)
        .share_mode(1)
        .open(pc.citadel("addons/pak01_dir.vpk"))
        .unwrap();
    for _ in 0..2 {
        assert!(back::recover_install(&pc.env, Some(&pc.root.join("game"))).is_err());
    }
    assert!(std::fs::read(pc.citadel("gameinfo.gi")).unwrap() == valve::GAMEINFO);
    drop(held);
    pc.start_again();
    same(&pc.files(), &before);
}

/// Cut off after the write protection was lifted and before the text was written.
#[test]
fn write_protection_comes_back_when_the_text_is_the_same() {
    let pc = Pc::new("cut-locked");
    let lock = |on| fsops::set_read_only(&pc.video(), on).unwrap();
    lock(true);
    cut_late(&pc);
    lock(false);
    std::fs::write(pc.video(), VIDEO).unwrap();
    pc.start_again();
    assert!(fsops::read_only(&pc.video()));
}

/// An older app that tried after the cut and put everything back itself changed nothing about the cut.
#[test]
fn a_failed_try_of_an_older_app_does_not_hide_the_cut() {
    let pc = Pc::new("cut-older");
    let before = pc.files();
    cut_late(&pc);
    let (dir, prev) = journal::new_folder(&pc.env.backup_root).unwrap();
    journal::Journal::bare("failed", prev)
        .write(&dir, journal::UNDONE)
        .unwrap();
    pc.start_again();
    same(&pc.files(), &before);
}

/// A game update and then a mod manager's lines in the new gameinfo.gi.
#[test]
fn a_newer_gameinfo_with_a_mod_managers_lines_is_not_replaced_by_the_old_one() {
    let pc = Pc::new("cut-update-manager");
    cut_late(&pc);
    pc.update("6999");
    let new = [b"// newer\r\n".as_slice(), valve::GAMEINFO].concat();
    let new = valve::with_addons(&ps::decode(&new))
        .unwrap()
        .replace("// added by", "// for");
    put(&pc.citadel("gameinfo.gi"), &new);
    pc.start_again();
    let now = ps::read_text(&pc.citadel("gameinfo.gi")).unwrap();
    assert!(now.starts_with("// newer"), "the old version's file is back");
}

/// A map that waited before the install, without one in its place, is no install's to delete, however often one runs.
#[test]
fn a_map_that_waits_from_an_earlier_time_is_never_deleted() {
    let theirs = b"the player's own map".to_vec();
    let pc = Pc::new("cut-waits");
    let old = pc.citadel("addons/maps/dl_midtown.vpk.dlp_old");
    put(&old, &theirs);
    let before = pc.files();
    // cut off, and put back without being taken for the map from before
    cut_late_with(&pc, sol("today"));
    pc.start_again();
    same(&pc.files(), &before);
    // cut off right after the install was noted
    hooks::set(|what, path| {
        assert!(
            what != "remove" || !path.to_string_lossy().contains("installing"),
            "the program ends"
        );
        Ok(())
    });
    let run = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| pc.try_install(sol("today"))));
    hooks::clear();
    assert!(run.is_err());
    pc.start_again();
    assert_eq!(std::fs::read(&old).unwrap(), theirs);
    // the next install and its undo need the name, but not the file
    pc.install(sol("red"));
    ok(pc.undo());
    ok(pc.undo());
    assert!(pc.files().values().any(|b| *b == theirs));
}

/// The map from before waits beside the one that somebody else put there: both stay.
#[test]
fn neither_of_two_maps_is_lost() {
    let pc = Pc::new("cut-two-maps");
    put(&pc.map(), b"an earlier map of the player's");
    cut_late_with(&pc, sol("today"));
    // as long as the one that the install put there
    let long = std::fs::metadata(pc.map()).unwrap().len() as usize;
    let time = std::time::SystemTime::now() + std::time::Duration::from_secs(5);
    put(&pc.map(), vec![5; long]);
    std::fs::File::options()
        .write(true)
        .open(pc.map())
        .unwrap()
        .set_modified(time)
        .unwrap();
    pc.start_again();
    assert_eq!(std::fs::read(pc.map()).unwrap(), vec![5; long]);
    // the next install takes a copy of a map of somebody's, and does not delete the one that waits
    put(&pc.map(), vec![5; long + 1]);
    let long = long + 1;
    pc.install(sol("red"));
    let files = pc.files();
    let has = |bytes: &[u8]| files.values().any(|b| b == bytes);
    assert!(has(b"an earlier map of the player's"));
    assert!(in_backups(&pc, &vec![5; long]));
    assert!(
        pc.log().contains("it is the map from before the install"),
        "{}",
        pc.log()
    );
}

fn in_backups(pc: &Pc, bytes: &[u8]) -> bool {
    pc.backups().iter().any(|n| {
        let copy = pc
            .env
            .backup_root
            .join(n)
            .join("game/citadel/addons/maps/dl_midtown.vpk");
        std::fs::read(copy).is_ok_and(|b| b == bytes)
    })
}

/// The list knows a mod that is made during the install too.
#[test]
fn a_mod_that_was_built_for_this_pc_is_taken_out_again() {
    let mut pc = Pc::new("cut-built");
    let low = vpk(&[("a/s.vmat_c", b"snow"), ("a/b.vmat_c", b"floor")]);
    put(&pc.env.pack_dir.join("addons/pak04_dir.vpk"), &low);
    put(
        &pc.env.pack_dir.join("snow.vpk"),
        vpk(&[("a/g.vmat_c", b"white")]),
    );
    let entry = json!({"file": "pak04_dir.vpk", "name": "Low", "default": true, "snowFiles": ["a/s.vmat_c"], "groundSnow": "snow.vpk"});
    pc.manifest["mods"].as_array_mut().unwrap().push(entry);
    pc.manifest["sol"]["sharedFiles"] = json!(["a/b.vmat_c"]);
    for half in [false, true] {
        let before = pc.files();
        cut_late_with(&pc, sol("today"));
        let built = pc.citadel("addons/pak04_dir.vpk");
        let now = std::fs::read(&built).unwrap();
        assert!(now != low, "it was not built");
        if half {
            put(&built, &now[..now.len() - 2]);
        }
        pc.start_again();
        same(&pc.files(), &before);
        assert!(!pc.log().contains("stays"), "{}", pc.log());
        assert!(kept(&pc).is_empty(), "half of it is nobody's either");
    }
}

/// With Project Sol, the low detail map goes in without the materials Sol's maps hold themselves. No other mod
/// loses anything.
#[test]
fn sols_materials_are_left_out_of_the_low_detail_map_only() {
    let mut pc = Pc::new("sol-drop");
    let low = vpk(&[
        ("a/s.vmat_c", b"snow"),
        ("a/b.vmat_c", b"floor"),
        ("a/c.vmat_c", b"wall"),
    ]);
    put(&pc.env.pack_dir.join("addons/pak04_dir.vpk"), &low);
    put(
        &pc.env.pack_dir.join("snow.vpk"),
        vpk(&[("a/g.vmat_c", b"white")]),
    );
    let other = vpk(&[("a/b.vmat_c", b"their floor"), ("a/d.vmat_c", b"their door")]);
    put(&pc.env.pack_dir.join("addons/pak05_dir.vpk"), &other);
    let mods = pc.manifest["mods"].as_array_mut().unwrap();
    mods.push(json!({"file": "pak04_dir.vpk", "name": "Low", "default": true,
        "snowFiles": ["a/s.vmat_c"], "groundSnow": "snow.vpk"}));
    mods.push(json!({"file": "pak05_dir.vpk", "name": "Other", "default": true}));
    pc.manifest["sol"]["sharedFiles"] = json!(["a/b.vmat_c"]);
    pc.install(sol("today"));
    let built = crate::vpk::read(&pc.citadel("addons/pak04_dir.vpk"), None).unwrap();
    assert!(!built.contains("a/b.vmat_c") && built.contains("a/c.vmat_c"));
    assert_eq!(std::fs::read(pc.citadel("addons/pak05_dir.vpk")).unwrap(), other);
}

/// The pack was updated since, so nobody knows any more what half a mod was: it goes, and is kept.
#[test]
fn half_a_mod_does_not_stay_in_the_game() {
    let pc = Pc::new("cut-half-mod");
    let before = pc.files();
    cut_late(&pc);
    let half = std::fs::read(pc.citadel("addons/pak02_dir.vpk")).unwrap()[..20].to_vec();
    put(&pc.citadel("addons/pak02_dir.vpk"), &half);
    std::fs::remove_file(pc.env.pack_dir.join("addons/pak02_dir.vpk")).unwrap();
    pc.start_again();
    same(&pc.files(), &before);
    assert_eq!(kept(&pc), [half]);
    assert!(pc.log().contains("It is kept as "), "{}", pc.log());
}

/// The power can go right after the note that says the install has ended.
#[test]
fn every_file_is_on_the_disk_before_the_install_is_noted_as_done() {
    let pc = Pc::new("cut-settle");
    let settled = Rc::new(RefCell::new(Vec::new()));
    let list = settled.clone();
    hooks::set(move |what, path| {
        if what == "settle" {
            list.borrow_mut().push(path.to_path_buf());
        }
        assert!(
            what != "write" || !path.ends_with(journal::UNDO) || list.borrow().len() > 7,
            "noted too early"
        );
        Ok(())
    });
    pc.install(sol("today"));
    hooks::clear();
    for name in [
        "gameinfo.gi",
        "addons/pak01_dir.vpk",
        "deadlockpack_install.json",
        "deadlockpack_maps.json",
    ] {
        assert!(settled.borrow().contains(&pc.citadel(name)), "{name}");
    }
    assert!(settled.borrow().contains(&pc.video()));
}

#[test]
fn the_list_of_a_game_that_has_moved_is_kept_under_another_name() {
    let pc = Pc::new("cut-moved");
    cut_late(&pc);
    let (from, to) = (pc.root.join("game"), pc.root.join("Games"));
    std::fs::rename(&from, &to).unwrap();
    std::fs::rename(pc.root.join("steam"), pc.root.join("steam2")).unwrap();
    assert!(
        back::recover_install(&pc.env, None)
            .unwrap_err()
            .ends_with("can't be reached.")
    );
    assert!(back::unfinished(&pc.env));
    assert_eq!(back::recover_install(&pc.env, Some(&to)), Ok(false));
    assert!(!back::unfinished(&pc.env));
    cut_list(&pc);
    assert!(
        pc.log().contains("the game is in another folder now"),
        "{}",
        pc.log()
    );
}

// ---- what must not happen after that, and what one failing step leaves ----

fn count_steps(hook: impl Fn(usize, &str, &Path) -> Result<(), String> + 'static) -> Rc<Cell<usize>> {
    let steps = Rc::new(Cell::new(0));
    let count = steps.clone();
    hooks::set(move |what, path| {
        count.set(count.get() + 1);
        hook(count.get(), what, path)
    });
    steps
}

/// Without empty folders.
fn files_differ(a: &Files, b: &Files) -> Vec<String> {
    let mut names = differ(a, b);
    names.retain(|p| !p.ends_with('/'));
    names
}

/// An install that fails at its check and is killed at every step while it puts everything back itself.
#[test]
fn killed_while_a_failed_install_puts_itself_back() {
    for own_map in [false, true] {
        for n in 1.. {
            let pc = Pc::new("cut2-fail-kill");
            if own_map {
                put(&pc.map(), b"an own map");
            }
            let before = pc.files();
            let bad = Rc::new(Cell::new(0));
            let after = bad.clone();
            hooks::set(move |what, _| {
                if what == "verify" && after.get() == 0 {
                    after.set(1);
                    return Err("no".into());
                }
                if after.get() > 0 {
                    after.set(after.get() + 1);
                    assert!(after.get() != n + 1, "the program ends");
                }
                Ok(())
            });
            let run = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| pc.try_install(sol("today"))));
            hooks::clear();
            if run.is_ok() {
                assert!(n > 5, "{n}");
                break;
            }
            pc.start_again();
            assert_eq!(
                files_differ(&pc.files(), &before),
                Vec::<String>::new(),
                "step {n}, {own_map}"
            );
            assert!(!back::unfinished(&pc.env));
        }
    }
}

/// Killed at every step with a map of the player's own in the way.
#[test]
fn killed_with_an_own_map_there() {
    cut_at_every_step("cut2-own-map", |pc| put(&pc.map(), b"an own map"), sol("red"));
}

/// One step fails (no kill): afterwards the install is in, or nothing has changed, and no list is left.
#[test]
fn one_failed_step_leaves_no_half_state() {
    let mut lists = Vec::new();
    for own_map in [false, true] {
        for n in 1.. {
            let pc = Pc::new("cut2-one-fails");
            if own_map {
                put(&pc.map(), b"an own map");
            }
            let before = pc.files();
            let at = Rc::new(RefCell::new(String::new()));
            let name = at.clone();
            let steps = count_steps(move |i, what, path| {
                if i == n {
                    *name.borrow_mut() = format!("{what} {}", path.file_name().unwrap().to_string_lossy());
                    return Err("no".into());
                }
                Ok(())
            });
            let out = pc.try_install(sol("today"));
            hooks::clear();
            if steps.get() < n {
                break;
            }
            let good = matches!(&out, Outcome::Finished(f) if !f.failed);
            if back::unfinished(&pc.env) {
                lists.push(format!("{} (installed: {good})", at.borrow()));
            }
            if !good {
                assert_eq!(
                    files_differ(&pc.files(), &before),
                    Vec::<String>::new(),
                    "{}",
                    at.borrow()
                );
            }
            let now = pc.files();
            pc.start_again();
            let changed = files_differ(&pc.files(), &now);
            assert!(
                changed.iter().all(|c| c.contains(".dlp_")),
                "{} {changed:?}",
                at.borrow()
            );
        }
    }
    // the list outlives its install only when it can't be deleted, or when an old map still waits for that
    assert!(
        lists
            .iter()
            .all(|l| l.starts_with("remove ") && (l.contains("installing") || l.contains(".dlp_old"))),
        "{lists:#?}"
    );
}

/// The install stopped before its first change, and says "Nothing was changed". Its list must not take the player's
/// later settings away.
#[test]
fn an_install_that_never_began_leaves_no_list() {
    let pc = Pc::new("cut2-never-began");
    hooks::set(
        |what, path| match what == "remove" && path.ends_with(journal::UNDONE) {
            true => Err("held".into()),
            false => Ok(()),
        },
    );
    assert!(matches!(pc.try_install(|_| {}), Outcome::Stopped(_)));
    hooks::clear();
    let theirs = VIDEO.replace("2560", "1280");
    put(&pc.video(), &theirs);
    pc.start_again();
    assert!(
        std::fs::read_to_string(pc.video()).unwrap() == theirs,
        "the player's new settings are gone from the game"
    );
}

/// Sol's own installer writes its record beside its map. Both are somebody's, not only the map.
#[test]
fn the_record_of_sols_own_installer_stays_with_its_map() {
    let pc = Pc::new("cut2-sol-record");
    let record = pc.citadel("project_sol_install.json");
    put(&pc.map(), sol_map());
    put(&record, r#"{"version": "1.2"}"#);
    cut_late_with(&pc, sol("red"));
    assert!(!record.exists(), "the install takes it away");
    put(&pc.map(), b"put here since by Sol's own installer");
    put(&record, r#"{"version": "1.3"}"#);
    pc.start_again();
    assert!(std::fs::read(pc.map()).unwrap().starts_with(b"put here"));
    let now = std::fs::read_to_string(&record).unwrap_or_default();
    let copy = kept(&pc).iter().any(|k| k.ends_with(b"\"1.3\"}"));
    assert!(
        now.contains("1.3") || copy,
        "now {now}, and no copy of the new one"
    );
}

/// One file that can't be flushed must not leave the ones after it unflushed.
#[test]
fn one_file_that_cant_be_flushed_does_not_stop_the_others() {
    let pc = Pc::new("cut2-settle");
    let tried = Rc::new(Cell::new(0));
    let count = tried.clone();
    hooks::set(move |what, _| {
        if what == "settle" {
            count.set(count.get() + 1);
            return if count.get() == 1 {
                Err("no".into())
            } else {
                Ok(())
            };
        }
        Ok(())
    });
    pc.install(|_| {});
    hooks::clear();
    assert!(tried.get() > 1, "only one file was tried");
}

/// A map that waits and could not be deleted at the end of a good install is the install's own: it must not become a
/// .dlp_kept that nothing ever deletes (1 GB each).
#[test]
fn a_map_held_at_the_end_of_an_install_is_deleted_later() {
    let pc = Pc::new("cut2-held-map");
    pc.install(sol("today"));
    hooks::set(
        |what, path| match what == "remove" && path.to_string_lossy().ends_with(".dlp_old") {
            true => Err("held".into()),
            false => Ok(()),
        },
    );
    pc.install(sol("red"));
    hooks::clear();
    pc.start_again();
    pc.install(sol("today"));
    let left: Vec<String> = pc.files().into_keys().filter(|k| k.contains(".dlp_")).collect();
    assert_eq!(left, Vec::<String>::new());
}

/// A later install by an app from before 1.3.0 (or the old script) has a backup folder and no note.
#[test]
fn a_later_install_without_a_note_is_not_taken_back() {
    let pc = Pc::new("cut2-older-app");
    cut_late(&pc);
    let now = pc.files();
    let (dir, _) = journal::new_folder(&pc.env.backup_root).unwrap();
    std::fs::remove_file(dir.join(journal::UNDONE)).unwrap();
    put(&dir.join(journal::HOW_TO), "an install");
    put(&dir.join("game/citadel/gameinfo.gi"), valve::GAMEINFO);
    pc.start_again();
    same(&pc.files(), &now);
}

/// The player has put a newer skin on the number their old one had.
#[test]
fn a_newer_skin_on_the_players_own_number_stays() {
    let pc = Pc::new("cut2-newer-skin");
    cut_late(&pc);
    let own = skin("haze");
    put(&pc.citadel("addons/pak01_dir.vpk"), &own);
    pc.start_again();
    assert_eq!(std::fs::read(pc.citadel("addons/pak01_dir.vpk")).unwrap(), own);
    // the one from before had been moved: it stays there too, so that it is not out of the game
    let files = pc.files();
    let mods: Vec<&String> = files.keys().filter(|k| k.contains("/addons/pak")).collect();
    assert_eq!(mods.len(), 2, "{mods:?}");
    assert!(files.values().any(|b| *b == skin("abrams")), "{mods:?}");
    let log = pc.log();
    assert!(
        log.contains("pak01_dir.vpk stays: it is not what the install wrote. The one from before is ")
            && log.contains(
                &pj(
                    &pc.env.backup_root.join(pc.backups().pop().unwrap()),
                    "game\\citadel\\addons\\pak01_dir.vpk"
                )
                .display()
                .to_string()
            ),
        "{log}"
    );
    assert!(log.contains("another mod has its old number now"), "{log}");
}

/// Half a mod on that number is nobody's choice.
#[test]
fn half_a_mod_on_the_players_own_number_is_replaced_by_theirs() {
    let pc = Pc::new("cut2-half-own");
    let before = pc.files();
    cut_late(&pc);
    put(&pc.citadel("addons/pak01_dir.vpk"), &skin("haze")[..20]);
    pc.start_again();
    same(&pc.files(), &before);
}

/// Putting back is cut off as well, then the player changes what had come back already.
#[test]
fn what_came_back_before_a_second_cut_is_not_put_back_again() {
    let pc = Pc::new("cut2-second-cut");
    cut_late(&pc);
    hooks::set(|what, path| {
        // the pack's mod that was not there before goes last
        assert!(
            what != "remove" || !path.to_string_lossy().ends_with("pak02_dir.vpk"),
            "the program ends"
        );
        Ok(())
    });
    let run = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| pc.start_again()));
    hooks::clear();
    assert!(run.is_err());
    assert_eq!(std::fs::read_to_string(pc.video()).unwrap(), VIDEO, "it is back");
    let theirs = VIDEO.replace("2560", "1280");
    put(&pc.video(), &theirs);
    pc.start_again();
    assert_eq!(std::fs::read_to_string(pc.video()).unwrap(), theirs);
    assert!(!pc.citadel("addons/pak02_dir.vpk").exists());
}

/// The copy of a file that has to wait is gone at the next start: the log does not say that nothing went back.
#[test]
fn the_log_says_when_only_some_files_went_back() {
    let pc = Pc::new("cut2-some");
    cut_late(&pc);
    let held =
        |what: &str, path: &Path| match what == "move" && path.to_string_lossy().contains("gameinfo.gi") {
            true => Err("held".into()),
            false => Ok(()),
        };
    hooks::set(held);
    assert!(back::recover_install(&pc.env, Some(&pc.root.join("game"))).is_err());
    hooks::clear();
    std::fs::remove_file(pj(&cut_backup(&pc), "game\\citadel\\gameinfo.gi")).unwrap();
    pc.start_again();
    let log = pc.log();
    assert!(
        log.contains("Some files are back, the others were not put back: ")
            && !log.contains("Nothing was put back"),
        "{log}"
    );
}

/// Restarting never helps when what is in the list is broken: it must not block the app for good.
#[test]
fn a_list_that_is_damaged_does_not_block_the_app() {
    for text in [
        "",
        "{\"backup\": \"2026-",
        "\0\0\0\0",
        "[]",
        "{}",
        "{\"files\": [1]}",
    ] {
        let pc = Pc::new("cut2-damaged-list");
        cut_late(&pc);
        let now = pc.files();
        put(&cut_list(&pc).0, text);
        assert_eq!(
            back::recover_install(&pc.env, Some(&pc.root.join("game"))),
            Ok(false)
        );
        same(&pc.files(), &now);
        assert!(!back::unfinished(&pc.env));
        assert!(
            pc.log().contains("Nothing was put back: its list is damaged"),
            "{}",
            pc.log()
        );
        pc.install(|_| {});
    }
}

/// Some players keep their config elsewhere and link to it.
#[cfg(unix)]
#[test]
fn a_linked_config_stays_a_link() {
    let pc = Pc::new("cut2-link");
    let autoexec = pc.citadel("cfg/autoexec.cfg");
    let real = pc.root.join("dotfiles/autoexec.cfg");
    put(&real, AUTOEXEC);
    std::fs::remove_file(&autoexec).unwrap();
    std::os::unix::fs::symlink(&real, &autoexec).unwrap();
    for since in [None, Some("changed since")] {
        cut_late(&pc);
        assert_ne!(
            std::fs::read_to_string(&real).unwrap(),
            AUTOEXEC,
            "the install writes through it"
        );
        if let Some(text) = since {
            put(&real, text);
        }
        pc.start_again();
        assert!(journal::is_link(&autoexec));
        assert_eq!(std::fs::read_to_string(&real).unwrap(), AUTOEXEC);
        assert_eq!(kept(&pc).len(), usize::from(since.is_some()));
    }
}

/// An old map that can't be deleted at the next start either: the player can go on, and the log names it.
#[test]
fn an_old_map_that_stays_held_blocks_nothing() {
    let pc = Pc::new("cut2-stays-held");
    pc.install(sol("today"));
    let hold = || {
        hooks::set(
            |what, path| match what == "remove" && path.to_string_lossy().ends_with(".dlp_old") {
                true => Err("held".into()),
                false => Ok(()),
            },
        )
    };
    hold();
    pc.install(sol("red"));
    hooks::clear();
    assert!(back::unfinished(&pc.env));
    hold();
    pc.start_again();
    hooks::clear();
    assert!(!back::unfinished(&pc.env));
    assert!(
        pc.log()
            .contains("an old map that nothing needs. It could not be deleted"),
        "{}",
        pc.log()
    );
    // the next install gives it another name, and says so too
    pc.install(sol("today"));
    assert!(
        pc.log()
            .contains("waited there from an earlier time. It is kept as "),
        "{}",
        pc.log()
    );
}

/// The list of another install is never written over.
#[test]
fn an_install_does_not_begin_while_another_one_has_not_ended() {
    let pc = Pc::new("cut2-two");
    let before = pc.files();
    cut_late(&pc);
    let (now, list) = (pc.files(), cut_list(&pc).1);
    assert!(matches!(pc.try_install(|_| {}), Outcome::Stopped(_)));
    same(&pc.files(), &now);
    assert_eq!(cut_list(&pc).1, list);
    pc.start_again();
    same(&pc.files(), &before);
}

/// The last place that still deletes a map that waits: an undo that brings a map back.
#[test]
fn an_undo_that_brings_a_map_back_keeps_one_that_waits() {
    let pc = Pc::new("cut2-exception");
    pc.install(sol("today"));
    pc.install(|_| {});
    assert!(!pc.map().exists());
    let old = pc.citadel("addons/maps/dl_midtown.vpk.dlp_old");
    put(&old, b"the only one");
    ok(pc.undo());
    assert!(pc.map().is_file());
    assert!(pc.files().values().any(|b| b == b"the only one"));
}

/// Moved to another number, and the old number can't be written yet: the mod must not be out of the game meanwhile.
#[test]
fn a_moved_skin_is_not_deleted_before_it_is_back() {
    let pc = Pc::new("cut2-moved");
    let own = std::fs::read(pc.citadel("addons/pak01_dir.vpk")).unwrap();
    cut_late(&pc);
    assert!(pc.files().values().any(|b| *b == own), "the install moves it");
    hooks::set(
        |what, path| match what == "move" && path.to_string_lossy().contains("pak01_dir") {
            true => Err("held".into()),
            false => Ok(()),
        },
    );
    assert!(back::recover_install(&pc.env, Some(&pc.root.join("game"))).is_err());
    hooks::clear();
    let files = pc.files();
    let there = |(k, b): (&String, &Vec<u8>)| k.ends_with(".vpk") && *b == own;
    assert!(files.iter().any(there), "in neither place");
}

/// One mod is held at the first start, so the list waits. What was put back then is the player's again: what they
/// change before the next start must stay.
#[test]
fn what_is_back_already_is_not_put_back_again() {
    let pc = Pc::new("cut2-again");
    cut_late(&pc);
    hooks::set(
        |what, path| match what != "copy" && path.to_string_lossy().contains("pak02_dir") {
            true => Err("held".into()),
            false => Ok(()),
        },
    );
    assert!(back::recover_install(&pc.env, Some(&pc.root.join("game"))).is_err());
    hooks::clear();
    assert_eq!(std::fs::read_to_string(pc.video()).unwrap(), VIDEO, "it is back");
    // the player plays, and picks another resolution in the game
    let theirs = VIDEO.replace("2560", "1280");
    put(&pc.video(), &theirs);
    pc.start_again();
    assert!(
        std::fs::read_to_string(pc.video()).unwrap() == theirs,
        "the player's new settings are gone from the game"
    );
}

/// What a power cut can leave of a pack's mod is not a mod that the player chose.
fn zeros_in_a_mod(had_len: usize, inner: bool, pack_gone: bool) {
    let pc = Pc::new(&format!("cut3-{had_len}-{inner}-{pack_gone}"));
    // the pack's mod is bigger than a disk block
    let body: Vec<u8> = (0..40000u32).map(|i| (i % 251) as u8 + 1).collect();
    put(
        &pc.env.pack_dir.join("addons/pak01_dir.vpk"),
        vpk(&[("panorama/one.vxml_c", &body)]),
    );
    let before = pc.files();
    cut_late(&pc);
    let p = pc.citadel("addons/pak01_dir.vpk");
    let mut b = std::fs::read(&p).unwrap();
    let n = b.len();
    let r = if inner { 8192..16384 } else { 8192..n };
    b[r].fill(0);
    put(&p, &b);
    if pack_gone {
        std::fs::remove_dir_all(&pc.env.pack_dir).unwrap();
    }
    pc.start_again();
    same(&pc.files(), &before);
}

#[test]
fn a_pack_mod_with_zeros_in_it_is_put_back() {
    zeros_in_a_mod(1, true, false)
}

#[test]
fn a_pack_mod_that_ends_in_zeros_is_put_back() {
    zeros_in_a_mod(2, false, false)
}

#[test]
fn a_pack_mod_that_ends_in_zeros_is_known_without_the_pack() {
    zeros_in_a_mod(3, false, true)
}

/// Undo note fails and the old map is held: the app said "installed"; what does the next start do?
#[test]
fn a_good_install_without_its_note_is_not_taken_back() {
    let pc = Pc::new("cut3-note");
    pc.install(sol("today"));
    hooks::set(|what, path| {
        let p = path.to_string_lossy();
        match (what == "remove" && p.ends_with(".dlp_old")) || (what != "remove" && p.contains("undo.json")) {
            true => Err("held".into()),
            false => Ok(()),
        }
    });
    pc.install(sol("red"));
    hooks::clear();
    let now = pc.files();
    pc.start_again();
    let d: Vec<_> = files_differ(&pc.files(), &now)
        .into_iter()
        .filter(|c| !c.contains(".dlp_"))
        .collect();
    assert!(d.is_empty(), "{d:?}");
}

/// The mod made for this PC: its source is deleted after the check, before anything is flushed.
#[test]
fn a_mod_made_for_this_pc_that_ends_in_zeros_is_put_back() {
    let mut pc = Pc::new("cut3-built");
    let body = vec![5u8; 40000];
    let low = vpk(&[
        ("a/s.vmat_c", b"snow"),
        ("a/b.vmat_c", b"floor"),
        ("a/z.vmat_c", &body),
    ]);
    put(&pc.env.pack_dir.join("addons/pak04_dir.vpk"), &low);
    put(
        &pc.env.pack_dir.join("snow.vpk"),
        vpk(&[("a/g.vmat_c", b"white")]),
    );
    let entry = json!({"file": "pak04_dir.vpk", "name": "Low", "default": true, "snowFiles": ["a/s.vmat_c"], "groundSnow": "snow.vpk"});
    pc.manifest["mods"].as_array_mut().unwrap().push(entry);
    pc.manifest["sol"]["sharedFiles"] = json!(["a/b.vmat_c"]);
    pc.install(|_| {});
    let before = pc.files();
    hooks::set(|what, _| {
        assert!(what != "settle", "power");
        Ok(())
    });
    let run = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| pc.try_install(sol("today"))));
    hooks::clear();
    assert!(run.is_err());
    let p = pc.citadel("addons/pak04_dir.vpk");
    let mut b = std::fs::read(&p).unwrap();
    b[8192..].fill(0);
    put(&p, &b);
    pc.start_again();
    same(&pc.files(), &before);
}

/// The same with the pack still there, however small the files in the mod are, and with zeros behind the last of them.
#[test]
fn zeros_where_the_files_of_a_mod_are_small_are_known() {
    let names: Vec<String> = (0..200).map(|i| format!("panorama/f{i}.vxml_c")).collect();
    let small: Vec<(&str, &[u8])> = names.iter().map(|n| (n.as_str(), [7; 90].as_slice())).collect();
    for pack_gone in [false, true] {
        let pc = Pc::new("cut3-small");
        put(&pc.env.pack_dir.join("addons/pak01_dir.vpk"), vpk(&small));
        let before = pc.files();
        cut_late(&pc);
        let mod_file = pc.citadel("addons/pak01_dir.vpk");
        let mut bytes = std::fs::read(&mod_file).unwrap();
        let from = bytes.len() / 512 * 512 - 4096;
        bytes[from..from + 1024].fill(0);
        put(&mod_file, &bytes);
        if pack_gone {
            std::fs::remove_dir_all(&pc.env.pack_dir).unwrap();
        }
        pc.start_again();
        same(&pc.files(), &before);
    }
}

/// Some tools write wrong checksums. Such a mod of the player's is whole all the same.
#[test]
fn a_players_mod_with_a_wrong_checksum_stays() {
    let pc = Pc::new("cut3-checksum");
    cut_late(&pc);
    let mut own = vpk(&[("models/heroes_wip/haze/a.vmdl_c", &[9; 3000])]);
    let last = own.len() - 1;
    own[last - 200] ^= 1;
    put(&pc.citadel("addons/pak01_dir.vpk"), &own);
    pc.start_again();
    assert_eq!(std::fs::read(pc.citadel("addons/pak01_dir.vpk")).unwrap(), own);
}

/// A mod of the player's own that starts switched off: it changes game data.
fn scripts_mod(body: &str) -> Vec<u8> {
    vpk(&[("scripts/abilities.vdata_c", body.as_bytes())])
}

impl Pc {
    fn addon(&self, name: &str) -> PathBuf {
        self.citadel("addons").join(name)
    }
    /// A player with a mod that the install switches off, on a number the pack does not use.
    fn with_off_mod(tag: &str) -> Pc {
        let pc = Pc::new(tag);
        put(&pc.addon("pak30_dir.vpk"), scripts_mod("30"));
        put(&pc.addon("pak30_000.vpk"), "the other part");
        pc
    }
    fn back(&self, name: &str) -> Option<Vec<u8>> {
        std::fs::read(self.addon(name)).ok()
    }
    /// The backup of the install that switched it off.
    fn first_backup(&self) -> PathBuf {
        self.env.backup_root.join(&self.backups()[0])
    }
}

fn off_is_back(pc: &Pc) {
    assert_eq!(pc.back("pak30_dir.vpk"), Some(scripts_mod("30")));
    assert_eq!(pc.back("pak30_000.vpk").as_deref(), Some(&b"the other part"[..]));
}

/// The note as an app from before this one wrote it.
fn as_an_older_app(dir: &Path) {
    let file = dir.join(journal::UNDO);
    let mut note: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    note.as_object_mut().unwrap().remove("off");
    std::fs::write(file, note.to_string()).unwrap();
}

#[test]
fn a_mod_the_install_switched_off_comes_back_at_a_removal() {
    let pc = Pc::with_off_mod("off");
    pc.install(|_| {});
    assert_eq!(pc.back("pak30_dir.vpk"), None);
    let way = pc.ways().remove.unwrap();
    assert_eq!((way.own, way.back), (1, 1));
    let went = ok(pc.remove(true));
    off_is_back(&pc);
    assert!(went.notes.contains(&OFF_BACK.to_string()), "{:?}", went.notes);
    let gameinfo = std::fs::read_to_string(pc.citadel("gameinfo.gi")).unwrap();
    assert!(gameinfo.contains("citadel/addons"));
}

#[test]
fn one_on_a_pack_number_comes_back_under_its_own_name() {
    let pc = Pc::new("offpack");
    put(&pc.addon("pak02_dir.vpk"), scripts_mod("02"));
    pc.install(|_| {});
    assert_ne!(pc.back("pak02_dir.vpk"), Some(scripts_mod("02")));
    ok(pc.remove(true));
    assert_eq!(pc.back("pak02_dir.vpk"), Some(scripts_mod("02")));
}

#[test]
fn it_comes_back_after_an_update_of_the_pack_too() {
    for older in [false, true] {
        let pc = Pc::with_off_mod("offupdate");
        pc.install(|_| {});
        if older {
            as_an_older_app(&pc.first_backup());
        }
        pc.install(|w| w.ticked = Default::default());
        ok(pc.remove(true));
        off_is_back(&pc);
    }
}

#[test]
fn a_mod_the_player_switched_off_stays_off() {
    for older in [false, true] {
        let pc = Pc::new("chosen");
        put(&pc.addon("pak30_dir.vpk"), skin("haze"));
        pc.install(|w| {
            w.keep_foreign.insert("pak30_dir.vpk", false);
        });
        if older {
            as_an_older_app(&pc.first_backup());
        }
        assert_eq!(pc.ways().remove.unwrap().back, 0);
        ok(pc.remove(true));
        assert_eq!(pc.back("pak30_dir.vpk"), None);
    }
}

#[test]
fn without_keep_your_own_mods_it_stays_in_the_backup() {
    let pc = Pc::with_off_mod("offgo");
    pc.install(|_| {});
    ok(pc.remove(false));
    assert_eq!(pc.back("pak30_dir.vpk"), None);
    assert_eq!(pc.back("pak30_000.vpk"), None);
}

#[test]
fn where_the_name_is_taken_it_comes_back_on_a_free_number() {
    let pc = Pc::with_off_mod("offtaken");
    pc.install(|_| {});
    put(&pc.addon("pak30_dir.vpk"), skin("new"));
    let went = ok(pc.remove(true));
    assert_eq!(pc.back("pak30_dir.vpk"), Some(skin("new")));
    // (40 is where the install moved the player's skin)
    assert_eq!(pc.back("pak41_dir.vpk"), Some(scripts_mod("30")));
    assert_eq!(pc.back("pak41_000.vpk").as_deref(), Some(&b"the other part"[..]));
    assert!(went.notes.contains(&OFF_MOVED.to_string()), "{:?}", went.notes);
}

#[test]
fn one_the_player_has_put_back_is_not_there_twice() {
    let pc = Pc::with_off_mod("offtwice");
    pc.install(|_| {});
    put(&pc.addon("pak35_dir.vpk"), scripts_mod("30"));
    put(&pc.addon("pak35_000.vpk"), "the other part");
    assert_eq!(pc.ways().remove.unwrap().back, 0);
    ok(pc.remove(true));
    assert_eq!(pc.back("pak30_dir.vpk"), None);
    assert_eq!(pc.back("pak35_dir.vpk"), Some(scripts_mod("30")));
}

#[test]
fn a_backup_copy_that_is_missing_or_changed_is_left_out() {
    for gone in [true, false] {
        let pc = Pc::with_off_mod("offlost");
        put(&pc.addon("pak31_dir.vpk"), scripts_mod("31"));
        pc.install(|_| {});
        let copy = pj(&pc.first_backup(), "game\\citadel\\addons\\pak30_000.vpk");
        if gone {
            std::fs::remove_file(copy).unwrap();
        } else {
            std::fs::write(copy, "something else").unwrap();
        }
        assert_eq!(pc.ways().remove.unwrap().back, 1);
        let went = ok(pc.remove(true));
        // all of a mod's files or none
        assert_eq!(pc.back("pak30_dir.vpk"), None);
        assert_eq!(pc.back("pak30_000.vpk"), None);
        assert_eq!(pc.back("pak31_dir.vpk"), Some(scripts_mod("31")));
        assert!(went.notes.contains(&OFF_LOST.to_string()), "{:?}", went.notes);
    }
}

#[test]
fn an_undo_of_the_removal_takes_it_out_again_and_a_second_removal_brings_it_back() {
    let pc = Pc::with_off_mod("offundo");
    pc.install(|_| {});
    let installed = pc.files();
    ok(pc.remove(true));
    ok(pc.undo());
    same(&pc.files(), &installed);
    ok(pc.remove(true));
    off_is_back(&pc);
    let removed = pc.files();
    // and there is nothing to remove twice
    let went = pc.remove(true);
    assert!(!went.ok && went.untouched);
    same(&pc.files(), &removed);
}

#[test]
fn an_install_that_was_undone_says_nothing_about_it() {
    let pc = Pc::new("offundone");
    put(&pc.addon("pak30_dir.vpk"), scripts_mod("30"));
    pc.install(|_| {});
    ok(pc.undo());
    // the player takes the mod away, and installs again
    std::fs::remove_file(pc.addon("pak30_dir.vpk")).unwrap();
    pc.install(|_| {});
    assert_eq!(pc.ways().remove.unwrap().back, 0);
    ok(pc.remove(true));
    assert_eq!(pc.back("pak30_dir.vpk"), None);
}

#[test]
fn a_removal_cut_off_half_way_takes_it_back_out_and_brings_it_the_next_time() {
    let pc = Pc::with_off_mod("offcut");
    pc.install(|_| {});
    let installed = pc.files();
    hooks::set(|what, p| {
        if what == "move" && p.to_string_lossy().contains("pak30") {
            panic!("the program ends")
        } else {
            Ok(())
        }
    });
    let run = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| pc.remove(true)));
    hooks::clear();
    assert!(run.is_err());
    assert!(back::recover(&pc.env, None).unwrap());
    same(&pc.files(), &installed);
    ok(pc.remove(true));
    off_is_back(&pc);
}

#[test]
fn a_gameinfo_of_their_own_without_the_steam_line_keeps_settings_in_the_game_folder() {
    let pc = Pc::new("in-game-folder");
    assert!(!pc.ctx().settings_in_game_folder);
    put(
        &pc.citadel("gameinfo.gi"),
        "\"GameInfo\"\n{\n\tGame citadel/addons\n}\n",
    );
    assert!(pc.ctx().settings_in_game_folder);
    put(
        &pc.citadel("gameinfo.gi"),
        "\"GameInfo\"\n{\n\tGame citadel/addons\n\t\"UserSettingsPathID\" \"USRLOCAL\"\n}\n",
    );
    assert!(!pc.ctx().settings_in_game_folder);
}

#[test]
fn another_pcs_graphics_card_in_the_settings_file_is_noticed() {
    let mut pc = Pc::new("card");
    put(
        &pc.video(),
        "\"video.cfg\"\n{\n\t\"VendorID\"\t\t\"4318\"\n\t\"DeviceID\"\t\t\"9860\"\n}\n",
    );
    // the cards of this PC are not known: nothing is held against the file
    assert!(!pc.ctx().card_mismatch);
    pc.env.gpu_ids = vec!["4318:9860".into()];
    assert!(!pc.ctx().card_mismatch);
    pc.env.gpu_ids = vec!["4098:29772".into()];
    assert!(pc.ctx().card_mismatch);
    // a laptop has two cards: the file may name either
    pc.env.gpu_ids = vec!["32902:18086".into(), "4318:9860".into()];
    assert!(!pc.ctx().card_mismatch);
}
