//! The window's Rust side against a made-up game and Steam folder in a temp dir.
//! Needs a pack, see common/mod.rs.
mod common;
use common::{need_pack, zip_bytes};
use dlpack_core::context::thread_pool_choice;
use dlpack_core::env::Cpu;
use dlpack_core::gameinfo;
use dlpack_shell::gain::Gain;
use dlpack_shell::run::{self, Reply};
use dlpack_shell::setup::{Choices, MARKER, MapMod, Options, Session, Setup};
use serde_json::{Value, json};
use std::collections::BTreeMap;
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
    DIR.get_or_init(|| {
        let dir = common::unpack_zip(zip_bytes().unwrap(), &temp("pack")).unwrap();
        // the newer figures this app lays over the others change with every test of the pack, and its stretches
        // change what a number of the player's own reads as: the tests that are about them write their own
        let mut manifest = manifest_of(&dir);
        for key in ["tested", "exact"] {
            manifest.as_object_mut().unwrap().remove(key);
        }
        put(&dir.join("manifest.json"), manifest.to_string());
        // and the two draw distance lines are the app's own, which the tests count from: a pack with others is
        // caught by the_packs_draw_distance_is_the_one_the_app_recommends
        let gameinfo = std::fs::read_to_string(dir.join("gameinfo.gi")).unwrap();
        let apps = [
            ("r_farz".into(), "6000".into()),
            ("r_mapextents".into(), "3500".into()),
        ];
        put(&dir.join("gameinfo.gi"), gameinfo::merge(&gameinfo, &apps, &[]).0);
        dir
    })
    .clone()
}

/// The pack as the app ships it, its manifest untouched.
fn shipped_dir() -> PathBuf {
    static DIR: OnceLock<PathBuf> = OnceLock::new();
    DIR.get_or_init(|| common::unpack_zip(zip_bytes().unwrap(), &temp("shipped")).unwrap())
        .clone()
}

/// What the test pack's manifest says, so that no test names a version or a number a later pack changes.
fn manifest_of(pack: &Path) -> Value {
    let text = std::fs::read_to_string(pack.join("manifest.json")).unwrap();
    serde_json::from_str(text.trim_start_matches('\u{feff}')).unwrap()
}

/// One control of the manifest's graphics settings.
fn control<'a>(manifest: &'a Value, id: &str) -> &'a Value {
    let all = manifest["quality"]["controls"].as_array().unwrap();
    all.iter().find(|c| c["id"] == id).unwrap()
}

/// What the pack under test calls the mod in `file`: a release may rename one.
fn name_of(file: &str) -> String {
    let mut manifest = manifest_of(&pack_dir());
    mod_of(&mut manifest, file)["name"].as_str().unwrap().into()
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
        self.session_with(pack_dir())
    }
    fn session_with(&self, pack: PathBuf) -> Session {
        let options = Options {
            sandbox: Some(self.root.clone()),
            ..Options::default()
        };
        Session::new(options, pack).unwrap()
    }
    /// The thread_pool_option in the game's gameinfo.gi.
    fn thread_pool_option(&self) -> String {
        let text = std::fs::read_to_string(self.citadel().join("gameinfo.gi")).unwrap();
        let key = "thread_pool_option".to_string();
        gameinfo::values(Some(&text), std::slice::from_ref(&key))
            .get(&key)
            .cloned()
            .unwrap_or_default()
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

/// The setup with "Start clean" off: the player's own config is read, as it is where the switch does not show.
fn kept(s: Setup) -> Setup {
    match &s.clean {
        Some(c) if c.on => (*c.other).clone(),
        _ => s,
    }
}

/// What Auto writes on the PC running the test: the pick for its processor, else the pack's own value.
fn auto_value(session: &Session) -> String {
    let ctx = session.ctx.as_ref().unwrap();
    let pick = ctx.thread_pool.as_ref().map(|t| t.value.to_string());
    pick.or_else(|| ctx.pack_thread_pool.clone()).unwrap()
}

/// Has the session take the PC to have this processor, as (manufacturer, name). It lasts until the PC is read again,
/// which every install does.
fn give_cpu(session: &mut Session, processor: Option<(&str, &str)>) {
    let ctx = session.ctx.as_mut().unwrap();
    ctx.cpu = processor.map(|(manufacturer, name)| Cpu {
        manufacturer: manufacturer.into(),
        name: name.into(),
    });
    ctx.thread_pool = processor.and_then(|(manufacturer, name)| thread_pool_choice(manufacturer, name));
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
    // on a new PC every mod is as the pack starts it, and the two choices with files of their own as well
    for m in &s.mods {
        assert_eq!(c.mods.get(&m.name), Some(&m.start), "{}", m.name);
    }
    let start = |id: &str| row(&s, id).rec.as_str().unwrap().to_string();
    assert_eq!(
        (
            c.thick.as_str(),
            c.flash.as_str(),
            c.light.as_str(),
            c.low.as_str(),
            c.snow.as_str()
        ),
        (
            start("thick").as_str(),
            start("flash").as_str(),
            "brighter",
            "on",
            "ground"
        ),
        "{}",
        s.choices
    );
    // the graphics positions are the pack's; textures are told by the mip bias of theirs
    let manifest = manifest_of(&pack_dir());
    let textures = control(&manifest, "textures");
    let bias = textures["positions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["id"] == textures["default"])
        .and_then(|p| p["video"]["setting.r_texture_stream_mip_bias"].as_str())
        .unwrap();
    assert_eq!(
        (c.textures.clone(), c.filter.as_str(), c.shader.as_str()),
        (
            json!(bias.parse::<u64>().unwrap()),
            control(&manifest, "filter")["default"].as_str().unwrap(),
            control(&manifest, "shader")["default"].as_str().unwrap()
        ),
        "{}",
        s.choices
    );
    assert_eq!(
        (c.voice, c.bind.as_str(), c.cpu.as_str(), c.farz.as_str()),
        (100, "off", "auto", "6000")
    );
    assert!(
        s.skins.is_empty() && !s.sol_colors.is_empty() && !s.resolutions.is_empty(),
        "{:?}",
        s.resolutions
    );
}

/// The app calls 6000 and 3500 recommended and counts the FPS they give from them, so a pack that moves either
/// line needs an app that knows it.
#[test]
fn the_packs_draw_distance_is_the_one_the_app_recommends() {
    need_pack!();
    let gameinfo = String::from_utf8_lossy(&common::pack_files()["gameinfo.gi"]).into_owned();
    let keys = ["r_farz", "r_mapextents"].map(String::from);
    let packs = gameinfo::values(Some(&gameinfo), &keys);
    assert_eq!(
        keys.map(|k| packs.get(&k).cloned().unwrap_or_default()),
        ["6000", "3500"],
        "pack/gameinfo.gi has another r_farz or r_mapextents than the app has written in. Either keep the pack at \
         these, or change the app with it (FAR in shell/src/setup.rs, the draw distance rows in model/src/rows.rs, \
         rules.rs and read.rs), then these figures here and in pack_dir()."
    );
}

/// A player with a config from somewhere else who never had the pack starts as on a new PC.
#[test]
fn a_config_from_elsewhere_is_still_a_first_install() {
    need_pack!();
    let pc = Pc::new("elsewhere");
    // an addons line of their own: not Valve's file any more, and nothing of the pack
    let core = "Game\t\t\t\tcore\r\n";
    let theirs = STOCK_GI.replace(core, &format!("{core}\t\t\tGame\t\t\t\tcitadel/addons\r\n"));
    // and a draw distance of their own, which stays theirs as long as they say nothing else
    let cap = "\"fps_max\"\t\t\"400\"\r\n";
    let theirs = theirs.replace(cap, &format!("{cap}\t\t\"r_farz\"\t\t\"9000\"\r\n"));
    put(&pc.citadel().join("gameinfo.gi"), theirs);
    put(&pc.citadel().join("cfg/autoexec.cfg"), "fps_max 300\r\n");
    let s = kept(pc.session().setup("test"));
    assert_eq!(s.choices["fresh"], json!(true), "{}", s.choices);
    let c = choices(&s);
    let start = |id: &str| row(&s, id).rec.as_str().unwrap().to_string();
    assert_eq!(c.farz, "keep", "{}", s.choices);
    assert_eq!(
        (&c.flash, &c.thick),
        (&start("flash"), &start("thick")),
        "{}",
        s.choices
    );
}

/// Putting a mod in by hand means editing gameinfo.gi: that alone is no setting of the player's.
#[test]
fn a_player_with_only_a_mod_of_their_own_gets_the_recommended_draw_distance() {
    need_pack!();
    let pc = Pc::new("own-mod");
    // as the guides for skins have it: not Valve's file any more
    let core = "Game\t\t\t\tcore\r\n";
    let theirs = STOCK_GI.replace(core, &format!("{core}\t\t\tGame\t\t\t\tcitadel/addons\r\n"));
    put(&pc.citadel().join("gameinfo.gi"), &theirs);
    put(&pc.addon("pak01_dir.vpk"), hero("haze", 1));
    let s = pc.session().setup("test");
    assert_eq!(s.choices["fresh"], json!(true), "{}", s.choices);
    assert_eq!(choices(&s).farz, "6000", "{}", s.choices);
    // a distance set by the other line is theirs
    let cap = "\"fps_max\"\t\t\"400\"\r\n";
    let extents = theirs.replace(cap, &format!("{cap}\t\t\"r_mapextents\"\t\t\"9000\"\r\n"));
    put(&pc.citadel().join("gameinfo.gi"), extents);
    assert_eq!(choices(&kept(pc.session().setup("test"))).farz, "default");
}

/// For a player who has had the pack a line that is missing can be what they picked.
#[cfg(not(feature = "practice-only"))]
#[test]
fn a_draw_distance_taken_out_after_an_install_stays_out() {
    need_pack!();
    let _t = turn();
    let pc = Pc::new("taken-out");
    let mut session = pc.session();
    let first = session.setup("test");
    let mut c = choices(&first);
    c.farz = "default".into();
    let second = installed(&mut session, &c);
    assert_eq!(choices(&second).farz, "default", "{}", second.choices);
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

    #[test]
    fn a_running_game_stops_the_install_before_the_first_change_and_the_page_is_told_why() {
        need_pack!();
        let _t = turn();
        let pc = Pc::new("running");
        let mut session = pc.session();
        let c = choices(&session.setup("test"));
        let before = pc.files();
        // already there when the install begins, or started while Project Sol was downloading
        for free in [0, 1] {
            let looks = std::cell::Cell::new(0);
            let running = || looks.replace(looks.get() + 1) >= free;
            let reply = run::install_with(&mut session, &c, &running, &mut |_| {});
            assert!(!reply.ok && reply.running && !reply.refetch, "{reply:?}");
            assert_eq!(looks.get(), free + 1);
            assert_eq!(reply.title, "Deadlock is running");
            assert!(pc.files() == before, "something was written");
        }
        let reply = run::install_with(&mut session, &c, &|| false, &mut |_| {});
        assert!(reply.ok && !reply.running, "{reply:?}");
        // what stops an install for another reason is not taken for the game
        let mut none = c.clone();
        none.cpu = "no such value".into();
        let reply = run::install_with(&mut session, &none, &|| false, &mut |_| {});
        assert!(!reply.running, "{reply:?}");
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
        // the processor is the test PC's own: it differs from one PC to the next, and with it what Auto writes
        let auto = auto_value(&session);
        let written = if wanted.cpu == "auto" {
            auto.clone()
        } else {
            wanted.cpu.clone()
        };
        let got = choices(&installed(&mut session, &wanted));
        assert_eq!(pc.thread_pool_option(), written);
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
            // Auto and the value it would write on this PC are the same files, so they read back as Auto
            if c.cpu == auto || c.cpu == "auto" {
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
        assert_eq!(pc.thread_pool_option(), written, "second install");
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
    fn a_thread_pick_reads_back_as_auto_only_where_auto_writes_the_same() {
        need_pack!();
        let _t = turn();
        let pc = Pc::new("cpu");
        let mut session = pc.session();
        let mut c = choices(&session.setup("test"));
        let pack = session.ctx.as_ref().unwrap().pack_thread_pool.clone().unwrap();
        for pick in ["-1", "0", "4"] {
            c.cpu = pick.into();
            installed(&mut session, &c);
            assert_eq!(pc.thread_pool_option(), pick);
            for (processor, auto) in [
                (
                    Some(("GenuineIntel", "Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz")),
                    "-1",
                ),
                (
                    Some(("GenuineIntel", "13th Gen Intel(R) Core(TM) i7-13700K")),
                    "0",
                ),
                (Some(("AuthenticAMD", "AMD EPYC 7763 64-Core Processor")), "4"),
                // unknown: Auto leaves the pack's value
                (None, pack.as_str()),
            ] {
                give_cpu(&mut session, processor);
                let read = choices(&session.setup("test")).cpu;
                let expected = if pick == auto { "auto" } else { pick };
                assert_eq!(read, expected, "{pick} written, on {processor:?}");
            }
        }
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
    fn what_an_own_mod_shares_is_a_sentence_of_its_own() {
        need_pack!();
        let _t = turn();
        let pc = Pc::new("shares");
        // a skin of one hero that also changes a few files one of the pack's mods changes
        let mut paths = vec![
            "models/heroes_wip/wraith/a.vmdl_c".to_string(),
            "models/heroes_wip/wraith/b.vmdl_c".to_string(),
        ];
        let mut mods: Vec<_> = std::fs::read_dir(pack_dir().join("addons"))
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect();
        mods.sort();
        for file in mods {
            let files = dlpack_core::vpk::read(&file, None).unwrap();
            let plain = |p: &&str| p.starts_with("materials/") || p.starts_with("models/props");
            paths.extend(files.keys().filter(plain).take(1).map(str::to_string));
        }
        put(&pc.addon("pak50_dir.vpk"), vpk(&paths));
        let s = pc.session().setup("test");
        let note = &s.skins[0].note;
        assert!(note.contains(" files. ") && note.contains("shows on"), "{note}");
    }

    #[test]
    fn a_mod_of_the_players_in_a_game_with_the_pack_starts_on() {
        need_pack!();
        let _t = turn();
        let pc = Pc::new("own-on");
        let mut session = pc.session();
        let c = choices(&session.setup("test"));
        installed(&mut session, &c);
        // put there by hand afterwards; a HUD mod starts switched off on a game without the pack
        let hud = vpk(&["panorama/layout/hud_mine.vxml_c".to_string()]);
        put(&pc.addon("pak60_dir.vpk"), &hud);
        let mut session = pc.session();
        let s = session.setup("test");
        let c = choices(&s);
        assert_eq!(c.skins.len(), 1, "{:?}", c.skins);
        assert!(c.skins.values().all(|k| *k), "{:?}", c.skins);
        let after = installed(&mut session, &c);
        assert_eq!(std::fs::read(pc.addon("pak60_dir.vpk")).unwrap(), hud);
        // and is still on at the start after that
        assert!(choices(&after).skins.values().all(|k| *k), "{}", after.choices);
    }

    #[test]
    fn a_players_own_mod_starts_off_only_where_it_would_not_work() {
        need_pack!();
        let _t = turn();
        let pc = Pc::new("own-rule");
        let mods = [
            (
                "pak50_dir.vpk",
                vpk(&["panorama/layout/hud_mine.vxml_c".to_string()]),
            ),
            (
                "pak51_dir.vpk",
                vpk(&["panorama/styles/hud_minimap.vcss_c".to_string()]),
            ),
            ("pak52_dir.vpk", vpk(&["scripts/mine.vdata_c".to_string()])),
            ("pak53_dir.vpk", vpk(&["maps/mine.vpk".to_string()])),
            ("pak54_dir.vpk", vpk(&["cursors/mine.cur".to_string()])),
            ("pak55_dir.vpk", b"not a mod file".to_vec()),
        ];
        for (name, bytes) in mods {
            put(&pc.addon(name), bytes);
        }
        let s = pc.session().setup("test");
        let c = choices(&s);
        let got: Vec<(&str, bool, &str)> = s
            .skins
            .iter()
            .map(|k| (k.file.as_str(), c.skins[&k.name], k.why.as_str()))
            .collect();
        assert_eq!(
            got,
            [
                ("pak50", true, ""),
                ("pak51", false, "Off because HUD++ changes the same files."),
                (
                    "pak52",
                    false,
                    "Off because it changes game data, which doesn't work on servers."
                ),
                ("pak53", false, "Off because it changes the map."),
                ("pak54", true, ""),
                ("pak55", false, "This file can't be read. It may be damaged."),
            ]
        );
        assert!(
            s.skins.iter().all(|k| k.recommended == c.skins[&k.name]),
            "{:?}",
            s.skins
        );
    }

    #[test]
    fn a_typed_name_stays_with_its_mod_through_an_install_and_a_new_start() {
        need_pack!();
        let _t = turn();
        let pc = Pc::new("own-names");
        // on a number the pack uses: an install moves it
        put(&pc.addon("pak13_dir.vpk"), hero("wraith", 1));
        let session = pc.session();
        let c = choices(&session.setup("test"));
        let s = session.setup("test");
        assert_eq!(
            (s.skins[0].title.as_str(), s.skins[0].source),
            ("Wraith skin", "none")
        );
        assert_eq!(s.skins[0].about, "Changes Wraith's model, pak13");
        let names = session.keep_name("pak13", "  My   Wraith ");
        assert_eq!(names[0].shown.title, "My Wraith");
        assert_eq!(names[0].key, s.skins[0].name);
        let (_, plan) = session.plan(&c).unwrap();
        assert!(
            plan.review.iter().any(|line| line.contains("My Wraith: ")),
            "{:?}",
            plan.review
        );

        let after = installed(&mut pc.session(), &c);
        assert_ne!(after.skins[0].file, "pak13");
        assert_eq!(after.skins[0].name, s.skins[0].name, "the key stays");
        assert_eq!(
            (after.skins[0].title.as_str(), after.skins[0].source),
            ("My Wraith", "typed")
        );

        let session = pc.session();
        let file = session.setup("test").skins[0].file.clone();
        // the name that was found is no typed one
        session.keep_name(&file, "Wraith skin");
        assert_eq!(pc.session().setup("test").skins[0].source, "none");
        session.keep_name(&file, "Again");
        session.keep_name(&file, "");
        assert_eq!(pc.session().setup("test").skins[0].title, "Wraith skin");
    }

    /// A model of Wraith's, and an `addoninfo.txt` that gives it a title.
    fn titled(title: &str) -> Vec<u8> {
        let held = format!("addontitle \"{title}\"");
        let mut tree = Vec::new();
        let entry = |tree: &mut Vec<u8>, ext: &str, dir: &str, name: &str, held: &[u8]| {
            for s in [ext, dir, name] {
                tree.extend_from_slice(s.as_bytes());
                tree.push(0);
            }
            tree.extend_from_slice(&crc32fast::hash(held).to_le_bytes());
            tree.extend_from_slice(&(held.len() as u16).to_le_bytes());
            tree.extend_from_slice(&0x7fffu16.to_le_bytes());
            tree.extend_from_slice(&[0; 8]);
            tree.extend_from_slice(&0xffffu16.to_le_bytes());
            tree.extend_from_slice(held);
            tree.extend_from_slice(&[0, 0]);
        };
        entry(&mut tree, "vmdl_c", "models/heroes_wip/wraith", "a", b"");
        entry(&mut tree, "txt", " ", "addoninfo", held.as_bytes());
        tree.push(0);
        let mut out = Vec::new();
        for n in [0x55aa_1234u32, 2, tree.len() as u32, 0, 0, 0, 0] {
            out.extend_from_slice(&n.to_le_bytes());
        }
        out.extend_from_slice(&tree);
        out
    }

    /// The list of names as a pass saves it.
    fn listed(pc: &Pc, lines: &str) {
        let list = format!(
            "{{\"schema\":1,\"serial\":1,\"file\":{{\"path\":\"modnames/{}.txt\",\"size\":{},\"sha256\":\"{}\"}}}}",
            "0".repeat(16),
            lines.len(),
            "0".repeat(64)
        );
        put(&pc.root.join("modnames/names.txt"), lines);
        put(&pc.root.join("modnames/modnames.json"), list);
    }

    #[test]
    fn a_name_of_the_list_goes_before_the_files_own_and_a_typed_one_before_both() {
        need_pack!();
        let _t = turn();
        let pc = Pc::new("own-listed");
        let bytes = titled("Inside title");
        put(&pc.addon("pak50_dir.vpk"), &bytes);
        let session = pc.session();
        let shown = |s: &Session| {
            let skin = s.setup("test").skins.remove(0);
            (skin.title, skin.about, skin.source)
        };
        assert_eq!(shown(&session).0, "Inside title");
        listed(
            &pc,
            &format!("m1\tFrom the list\t{:08x}\n", crc32fast::hash(&bytes)),
        );
        // nothing is read of the file before it was read once
        session.own_names();
        assert_eq!(
            shown(&session),
            (
                "From the list".into(),
                "From GameBanana. Skin, pak50".into(),
                "list"
            )
        );
        assert_eq!(session.own_names()[0].shown.title, "From the list");
        let names = session.keep_name("pak50", "Typed");
        assert_eq!(names[0].shown.title, "Typed");
        let names = session.keep_name("pak50", "");
        assert_eq!(names[0].shown.title, "From the list");
        // the found name, typed again, is no typed one
        session.keep_name("pak50", "From the list");
        listed(&pc, "m1\tAnother\t00000000\n");
        assert_eq!(shown(&session).0, "Inside title");
    }

    #[test]
    fn a_mod_with_nothing_to_read_is_said_without_a_stray_full_stop() {
        need_pack!();
        let _t = turn();
        let pc = Pc::new("own-empty");
        put(&pc.addon("pak81_dir.vpk"), vpk(&[]));
        let skin = pc.session().setup("test").skins.remove(0);
        assert_eq!(skin.about, "No name in the file, pak81");
    }

    #[test]
    fn damaged_notes_are_no_error_and_a_file_written_anew_is_read_again() {
        need_pack!();
        let _t = turn();
        let pc = Pc::new("own-notes");
        let file = pc.addon("pak50_dir.vpk");
        put(&file, hero("wraith", 1));
        let notes = pc.root.join("own-mods.json");
        put(&notes, "no json {");
        let session = pc.session();
        session.setup("test");
        session.keep_name("pak50", "Mine");
        assert_eq!(session.setup("test").skins[0].title, "Mine");
        // other bytes under the same name, a moment later: not the mod that was named
        std::thread::sleep(std::time::Duration::from_millis(20));
        put(&file, hero("haze", 2));
        let session = pc.session();
        session.setup("test");
        assert_eq!(session.own_names()[0].shown.title, "Haze skin");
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

    /// Whoever has a pack keeps what is in the game, whatever a later pack recommends.
    #[test]
    fn a_new_recommendation_changes_nothing_for_an_installed_pack() {
        need_pack!();
        let _t = turn();
        let pc = Pc::new("keeps");
        let set = Set::new("keeps-set", 1);
        said(&set, false);
        let mut session = pc.session_with(set.pack());
        let first = session.setup("test");
        let s = installed(&mut session, &choices(&first));
        let had = choices(&s);
        said(&set, true);
        let check = |what: &str| {
            let s = pc.session_with(set.pack()).setup("test");
            let c = choices(&s);
            assert_eq!(s.choices["fresh"], json!(false), "{what}");
            assert_eq!((c.thick.as_str(), c.flash.as_str()), ("1.5", "full"), "{what}");
            assert_eq!(c.mods, had.mods, "{what}");
            assert_eq!(c.mods.get("No music, quieter guns"), Some(&true), "{what}");
        };
        check("6.5.0 in the game");
        // the pack's own width is not noted, as in 6.4.0 and older: its absence must not read as a first install
        let record = std::fs::read_to_string(pc.citadel().join("deadlockpack_install.json")).unwrap();
        assert!(!record.contains("outlineWidth"), "{record}");
        // after a game update Valve's gameinfo.gi is back
        put(&pc.citadel().join("gameinfo.gi"), STOCK_GI);
        check("after a game update");
    }

    /// The field of view a player picks is the only one in the game's file, wherever their own line stood before. Not
    /// picked, the last line in a ConVars block counts, and what the game's file can't say shows the pack's own.
    #[test]
    fn a_picked_field_of_view_is_the_only_one() {
        need_pack!();
        let _t = turn();
        let ratio = "r_aspectratio".to_string();
        let own = |lines: &str| STOCK_GI.replace("\t\t\"fps_max\"", &format!("{lines}\t\t\"fps_max\""));
        let block = "\tConVars\r\n\t{\r\n\t\tr_aspectratio \"1.9\"\r\n\t}\r\n";
        let addons = |text: &str| {
            text.replace(
                "\t\t\tGame\t\t\t\tcitadel\r\n",
                "\t\t\tGame\t\t\t\tcitadel/addons\r\n\t\t\tGame\t\t\t\tcitadel\r\n",
            )
        };
        let pack = std::fs::read_to_string(pack_dir().join("gameinfo.gi")).unwrap();
        let packs = gameinfo::values(Some(&pack), std::slice::from_ref(&ratio))
            .get(&ratio)
            .cloned()
            .unwrap();
        let by_hand = pack.replace(&format!("{ratio} \"{packs}\""), &format!("{ratio} \"1.9\""));
        let packs: f64 = packs.parse().unwrap();
        let line = own("\t\tr_aspectratio \"1.9\"\r\n");
        let cases = [
            ("no line", STOCK_GI.to_string(), "", packs),
            ("a line", line.clone(), "", 1.9),
            ("no quotes", own("\t\tr_aspectratio 1.9 // mine\r\n"), "", 1.9),
            ("1.90", own("\t\t\"r_aspectratio\"\t\"1.90\"\r\n"), "", 1.9),
            ("1.875", own("\t\tr_aspectratio \"1.875\"\r\n"), "", 1.875),
            ("a comma", own("\t\tr_aspectratio \"1,9\"\r\n"), "", packs),
            (
                "2.2, then 1.9",
                own("\t\tr_aspectratio \"2.2\"\r\n\t\tr_aspectratio \"1.9\"\r\n"),
                "",
                1.9,
            ),
            (
                "1.9, then 2.2",
                own("\t\tr_aspectratio \"1.9\"\r\n\t\tr_aspectratio \"2.2\"\r\n"),
                "",
                2.2,
            ),
            (
                "a block before",
                STOCK_GI.replace("\tConVars\r\n", &format!("{block}\tConVars\r\n")),
                "",
                1.9,
            ),
            (
                "a block after",
                STOCK_GI.replace("\t}\r\n}\r\n", &format!("\t}}\r\n{block}}}\r\n")),
                "",
                1.9,
            ),
            (
                "outside the block",
                STOCK_GI.replace("\tConVars\r\n", "\tr_aspectratio \"1.9\"\r\n\tConVars\r\n"),
                "",
                packs,
            ),
            (
                "with a default",
                own("\t\t\"r_aspectratio\"\r\n\t\t{\r\n\t\t\t\"default\" \"1.9\"\r\n\t\t}\r\n"),
                "",
                packs,
            ),
            ("mods, a line", addons(&line), "", 1.9),
            ("mods, no line", addons(STOCK_GI), "", packs),
            ("the pack's, by hand", by_hand, "", 1.9),
            (
                "autoexec only",
                STOCK_GI.to_string(),
                "r_aspectratio 1.9\r\n",
                packs,
            ),
            ("autoexec too", line, "r_aspectratio 2.15\r\n", 1.9),
        ];
        for (what, gi, auto, shown) in cases {
            let pc = Pc::new("ratio");
            put(&pc.citadel().join("gameinfo.gi"), gi);
            if !auto.is_empty() {
                put(&pc.citadel().join("cfg/autoexec.cfg"), auto);
            }
            let mut session = pc.session();
            let mut c = choices(&kept(session.setup("test")));
            assert_eq!(c.fov, shown, "{what}");
            c.fov = 1.9;
            installed(&mut session, &c);
            let text = std::fs::read_to_string(pc.citadel().join("gameinfo.gi")).unwrap();
            let lines: Vec<f64> = gameinfo::entries(&text)
                .iter()
                .filter(|e| !e.commented && e.key == ratio)
                .map(|e| e.value.parse().unwrap())
                .collect();
            assert_eq!(lines, [1.9], "{what}");
            session.reload();
            assert_eq!(choices(&session.setup("test")).fov, 1.9, "{what}");
        }
    }

    /// The game's "Camera FOV" makes the view wider or narrower at the same field of view. A player's own line for it
    /// stays, also at the next install, and nobody else gets one.
    #[test]
    fn the_players_own_camera_fov_stays() {
        need_pack!();
        let _t = turn();
        let camera = "citadel_camera_hero_fov".to_string();
        let ratio = "r_aspectratio".to_string();
        let names = [camera.clone(), ratio.clone()];
        for (own, stays) in [(Some("80"), true), (Some("wide"), false), (None, false)] {
            let pc = Pc::new("camera");
            let line = own.map_or(String::new(), |v| format!("\t\t{camera} \"{v}\"\r\n"));
            let gi = STOCK_GI.replace(
                "\t\t\"fps_max\"",
                &format!("\t\t{ratio} \"1.9\"\r\n{line}\t\t\"fps_max\""),
            );
            put(&pc.citadel().join("gameinfo.gi"), gi);
            let mut session = pc.session();
            for time in ["first install", "second install"] {
                let mut c = choices(&kept(session.setup("test")));
                c.fov = 1.9;
                installed(&mut session, &c);
                let text = std::fs::read_to_string(pc.citadel().join("gameinfo.gi")).unwrap();
                let got = gameinfo::values(Some(&text), &names);
                assert_eq!(
                    got.get(&ratio).map(String::as_str),
                    Some("1.9"),
                    "{own:?}, {time}"
                );
                assert_eq!(
                    got.get(&camera).map(String::as_str),
                    own.filter(|_| stays),
                    "{own:?}, {time}"
                );
                assert_eq!(
                    text.matches(&camera).count(),
                    usize::from(stays),
                    "{own:?}, {time}"
                );
                session.reload();
            }
        }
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
        assert_eq!((got.farz.as_str(), got.cpu.as_str()), ("6000", "auto"));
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

fn copy_dir(from: &Path, to: &Path) {
    for e in std::fs::read_dir(from).unwrap().flatten() {
        let target = to.join(e.file_name());
        if e.path().is_dir() {
            copy_dir(&e.path(), &target);
        } else {
            std::fs::create_dir_all(to).unwrap();
            std::fs::copy(e.path(), target).unwrap();
        }
    }
}

/// A copy of the pack that a test may change, laid out as a downloaded set: <dir>/index.json and <dir>/pack.
struct Set {
    root: PathBuf,
}

impl Drop for Set {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

impl Set {
    fn new(tag: &str, serial: u64) -> Set {
        let root = temp(tag);
        copy_dir(&pack_dir(), &root.join("pack"));
        let log = pack_dir().join("../CHANGELOG.txt");
        if log.is_file() {
            std::fs::copy(log, root.join("pack/CHANGELOG.txt")).unwrap();
        }
        put(&root.join("index.json"), json!({ "serial": serial }).to_string());
        Set { root }
    }
    fn pack(&self) -> PathBuf {
        self.root.join("pack")
    }
    fn file(&self, name: &str) -> PathBuf {
        self.pack().join(name)
    }
    fn manifest(&self, edit: impl FnOnce(&mut Value)) {
        let path = self.file("manifest.json");
        let text = std::fs::read_to_string(&path).unwrap();
        let mut m: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).unwrap();
        edit(&mut m);
        put(&path, serde_json::to_vec_pretty(&m).unwrap());
    }
}

fn mod_of<'a>(manifest: &'a mut Value, file: &str) -> &'a mut Value {
    manifest["mods"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|m| m["file"] == file)
        .unwrap()
}

/// `from` with a byte more: another file that lists the same game files.
fn variant(set: &Set, from: &str, to: &str) {
    let mut bytes = std::fs::read(set.file(from)).unwrap();
    bytes.push(7);
    put(&set.file(to), bytes);
}

/// What a later pack can bring without a new app: a mod that is on or off, a mod with choices of its own, and
/// one more choice for the outline width, the headshot flash and the voice volume.
fn newer_pack(tag: &str) -> Set {
    let set = Set::new(tag, 2);
    put(
        &set.file("addons/pak30_dir.vpk"),
        vpk(&["particles/new/thing.vpcf_c".into()]),
    );
    put(
        &set.file("addons/pak31_dir.vpk"),
        vpk(&["materials/dot/white.vmat_c".into()]),
    );
    // other game files than the mod's own
    put(
        &set.file("opt/pak31_red.vpk"),
        vpk(&[
            "materials/dot/red.vmat_c".into(),
            "materials/dot/red2.vmat_c".into(),
        ]),
    );
    variant(&set, "width/pak03_2x.vpk", "width/pak03_3x.vpk");
    variant(&set, "flash/pak08_classic.vpk", "flash/pak08_soft.vpk");
    variant(&set, "voice/pak28_25.vpk", "voice/pak28_10.vpk");
    set.manifest(|m| {
        let width = mod_of(m, "pak03_dir.vpk");
        width["widthVariants"]["3x"] = json!("width/pak03_3x.vpk");
        width["choice"] = json!({"name": "Outline width", "about": "Colour: in the game.", "rec": "1.5",
            "base": "1.5", "off": true, "options": [
                {"id": "off", "label": "Off", "tip": "None."}, {"id": "1", "label": "1x", "tip": "Thin."},
                {"id": "1.5", "label": "1.5x", "tip": "Wider."}, {"id": "2", "label": "2x", "tip": "Widest."}]});
        let flash = mod_of(m, "pak08_dir.vpk");
        flash["flashVariants"]["soft"] = json!("flash/pak08_soft.vpk");
        flash["choice"] = json!({"name": "Headshot-only hit flash", "rec": "full", "base": "full", "off": true,
            "options": [{"id": "off", "label": "Off", "tip": "The game's."},
                {"id": "full", "label": "Whole body", "tip": "Yellow."},
                {"id": "classic", "label": "Classic", "tip": "Orange."},
                {"id": "soft", "label": "Soft", "tip": "Softer."}]});
        let voice = mod_of(m, "pak28_dir.vpk");
        voice["variants"]["10"] = json!("voice/pak28_10.vpk");
        voice["choice"] = json!({"name": "Hero voices", "about": "Voice lines.", "rec": "100", "base": "100",
            "options": [{"id": "25", "label": "25%"}, {"id": "50", "label": "50%"},
                {"id": "75", "label": "75%"}, {"id": "100", "label": "100%"}]});
        let mods = m["mods"].as_array_mut().unwrap();
        mods.push(json!({"file": "pak30_dir.vpk", "name": "New thing", "description": "Long words.",
            "short": "A new thing.", "default": false, "category": "fps", "tab": "map", "fps": "+3%",
            "fpsKind": "measured", "version": 1,
            "changes": [{"version": 1, "lines": ["First version."]}]}));
        mods.push(json!({"file": "pak31_dir.vpk", "name": "Dot", "description": "A dot.", "default": true,
            "category": "qol", "section": "extras", "tab": "graphics", "version": 1,
            "choiceVariants": {"red": "opt/pak31_red.vpk"},
            "choice": {"name": "Dot colour", "about": "The dot.", "rec": "white", "base": "white", "off": true,
                "options": [{"id": "off", "label": "Off", "tip": "No dot."},
                    {"id": "white", "label": "White", "tip": "A white dot."},
                    {"id": "red", "label": "Red", "tip": "A red dot."}]}}));
    });
    set
}

fn row<'a>(s: &'a Setup, id: &str) -> &'a dlpack_shell::setup::ChoiceMod {
    s.choice_mods
        .iter()
        .find(|c| c.id == id)
        .unwrap_or_else(|| panic!("{id}: {:?}", s.choice_mods))
}

fn ids(s: &Setup, id: &str) -> Vec<Value> {
    row(s, id).options.iter().map(|o| o["id"].clone()).collect()
}

/// The row's choices among `wanted`, in the row's order. A later pack can have more.
fn ids_among(s: &Setup, id: &str, wanted: &Value) -> Value {
    let wanted = wanted.as_array().unwrap();
    ids(s, id).into_iter().filter(|x| wanted.contains(x)).collect()
}

#[test]
fn new_mods_and_choices_come_from_the_manifest() {
    need_pack!();
    let pc = Pc::new("rows");
    let set = newer_pack("rows-set");
    let s = pc.session_with(set.pack()).setup("test");
    assert_eq!(s.serial, 2);
    let new = s.mods.iter().find(|m| m.name == "New thing").unwrap();
    assert_eq!(
        (new.tab, new.group, new.start, new.fps.as_str(), new.tip.as_str()),
        ("map", "fps", false, "+3%", "A new thing.")
    );
    // `section` says where it is listed, over its category
    assert_eq!(s.mods.iter().find(|m| m.name == "Dot").unwrap().group, "extras");
    for (id, wanted) in [
        ("thick", json!(["off", "1", "1.5", "2", "3"])),
        ("flash", json!(["off", "full", "classic", "soft"])),
        ("voice", json!([10, 25, 50, 75, 100])),
    ] {
        assert_eq!(ids_among(&s, id, &wanted), wanted, "{id}");
    }
    assert_eq!(row(&s, "voice").rec, json!(100));
    assert_eq!(row(&s, "voice").tab, "sound");
    assert_eq!(row(&s, "opt:Dot").name, "Dot colour");
    assert_eq!(row(&s, "opt:Dot").tab, "graphics");
    assert_eq!(ids(&s, "opt:Dot"), ["off", "white", "red"].map(|x| json!(x)));
    // nothing is installed: no choice is "in the game", and the new mod is off as the pack recommends
    let c = choices(&s);
    assert!(c.options.is_empty(), "{:?}", c.options);
    assert_eq!(c.mods.get("New thing"), Some(&false));
    assert_eq!(c.mods.get("Dot"), Some(&true));
    // the test pack's own rows are where its manifest puts them
    let old = pc.session().setup("test");
    let manifest = manifest_of(&pack_dir());
    for m in &old.mods {
        let entry = manifest["mods"]
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["name"] == m.name.as_str())
            .unwrap();
        assert_eq!(
            (m.tab, m.start),
            (
                entry["tab"].as_str().unwrap_or("mods"),
                entry["default"].as_bool().unwrap_or(false)
            ),
            "{}",
            m.name
        );
    }
    let said = |m: &MapMod| m.fps.clone().unwrap_or_default();
    assert!(
        !said(&old.map_mods.low).is_empty() && !said(&old.map_mods.light).is_empty(),
        "{:?}",
        old.map_mods
    );
}

/// The keys of pack 6.6.0 put into the test pack, or taken out of it.
fn said(set: &Set, says: bool) {
    set.manifest(|m| {
        for (file, start) in [("pak96_dir.vpk", false), ("pak99_dir.vpk", false)] {
            let m = mod_of(m, file);
            m["default"] = json!(!says || start);
        }
        for file in [
            "pak04_dir.vpk",
            "pak05_dir.vpk",
            "pak28_dir.vpk",
            "pak96_dir.vpk",
            "pak99_dir.vpk",
        ] {
            let m = mod_of(m, file).as_object_mut().unwrap();
            m.remove("recommended");
            if says {
                m.insert("recommended".into(), json!(false));
            }
        }
        let narrow = mod_of(m, "pak07_dir.vpk").as_object_mut().unwrap();
        // on at first whatever the pack under test says: what is checked of it is told from a mod that starts on
        narrow.insert("default".into(), json!(true));
        narrow.remove("recommendedAt");
        if says {
            narrow.insert("recommendedAt".into(), json!(["4:3", 7, "wide", "5:4", "4:0"]));
        }
        mod_of(m, "pak03_dir.vpk")["choice"]["rec"] = json!(if says { "1" } else { "1.5" });
        mod_of(m, "pak08_dir.vpk")["choice"]["rec"] = json!(if says { "classic" } else { "full" });
        let m = m.as_object_mut().unwrap();
        m.remove("rows");
        m["sol"].as_object_mut().unwrap().remove("colorsAbout");
        if says {
            m.insert(
                "rows".into(),
                json!({ "fov": { "recommended": [1.9, 2.5] }, "res": { "recommended": false } }),
            );
            m["sol"]["colorsAbout"] = json!("How strong.");
        }
    });
}

#[test]
fn recommended_and_started_with_are_two_things() {
    need_pack!();
    let pc = Pc::new("said");
    let set = Set::new("said-set", 2);
    said(&set, true);
    let s = pc.session_with(set.pack()).setup("test");
    let of = |s: &Setup, name: &str| s.mods.iter().find(|m| m.name == name).unwrap().clone();
    let music = of(&s, "No music, quieter guns");
    assert_eq!((music.start, music.recommended), (false, None));
    let narrow = of(&s, "4:3 menu fixes");
    assert_eq!((narrow.start, narrow.recommended), (true, Some(true)));
    // what is no shape is left out
    assert_eq!(narrow.at, ["4:3", "5:4"]);
    assert_eq!(of(&s, "HUD++").recommended, Some(true));
    assert!(!of(&s, "HUD++").about.is_empty() && !row(&s, "flash").more.is_empty());
    assert!(!row(&s, "voice").recommended && row(&s, "flash").recommended);
    assert_eq!(row(&s, "voice").rec, json!(100));
    assert_eq!(s.map_mods.low.recommended, Some(false));
    assert!(!s.map_mods.light.about.is_empty());
    assert_eq!(s.rows["fov"]["recommended"], json!([1.9, 2.5]));
    assert_eq!(s.sol_colors_about, "How strong.");
    // a first install starts with the new picks
    let c = choices(&s);
    assert_eq!((c.thick.as_str(), c.flash.as_str()), ("1", "classic"));
    assert_eq!(c.mods.get("Quake kill sounds"), Some(&false));

    // a pack from before 6.6.0 says none of it
    said(&set, false);
    let s = pc.session_with(set.pack()).setup("test");
    let music = of(&s, "No music, quieter guns");
    assert_eq!((music.start, music.recommended), (true, Some(true)));
    assert!(of(&s, "4:3 menu fixes").at.is_empty());
    assert!(of(&s, "HUD++").about.is_empty() && row(&s, "flash").more.is_empty());
    assert_eq!(s.map_mods.low.recommended, None);
    assert!(s.rows.is_null() && s.sol_colors_about.is_empty());
    let c = choices(&s);
    assert_eq!((c.thick.as_str(), c.flash.as_str()), ("1.5", "full"));
}

#[cfg(not(feature = "practice-only"))]
mod later_packs {
    use super::*;

    fn same(a: &Path, b: &Path) -> bool {
        std::fs::read(a).unwrap() == std::fs::read(b).unwrap()
    }

    fn picked(s: &Setup) -> (String, String, u32, Option<String>, Option<bool>) {
        let c = choices(s);
        (
            c.flash,
            c.thick,
            c.voice,
            c.options.get("Dot").cloned(),
            c.mods.get("New thing").copied(),
        )
    }

    fn pick_the_new_ones(c: &mut Choices) {
        c.flash = "soft".into();
        c.thick = "3".into();
        c.voice = 10;
        c.options.insert("Dot".into(), "red".into());
        c.mods.insert("New thing".into(), true);
    }

    #[test]
    fn new_mods_and_choices_install_and_read_back() {
        need_pack!();
        let _t = turn();
        let pc = Pc::new("new");
        let set = newer_pack("new-set");
        let mut session = pc.session_with(set.pack());
        let mut c = choices(&session.setup("test"));
        pick_the_new_ones(&mut c);
        let s = installed(&mut session, &c);
        let wanted = ("soft".into(), "3".into(), 10, Some("red".into()), Some(true));
        assert_eq!(picked(&s), wanted);
        for (slot, file) in [
            ("pak03_dir.vpk", "width/pak03_3x.vpk"),
            ("pak08_dir.vpk", "flash/pak08_soft.vpk"),
            ("pak28_dir.vpk", "voice/pak28_10.vpk"),
            ("pak31_dir.vpk", "opt/pak31_red.vpk"),
            ("pak30_dir.vpk", "addons/pak30_dir.vpk"),
        ] {
            assert!(same(&pc.addon(slot), &set.file(file)), "{slot}");
        }
        assert!(s.skins.is_empty(), "{:?}", s.skins);
        // from the files alone, without what the app noted
        std::fs::remove_file(pc.root.join("state.json")).unwrap();
        let s = session.setup("test");
        assert_eq!(picked(&s), wanted);
        assert!(s.skins.is_empty(), "{:?}", s.skins);
        let before = pc.files();
        let s = installed(&mut session, &choices(&s));
        assert_eq!(picked(&s), wanted);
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
        // and each back to the pack's own
        let mut c = choices(&s);
        c.flash = "full".into();
        c.thick = "1.5".into();
        c.voice = 100;
        c.options.insert("Dot".into(), "white".into());
        c.mods.insert("New thing".into(), false);
        let s = installed(&mut session, &c);
        assert_eq!(
            picked(&s),
            (
                "full".into(),
                "1.5".into(),
                100,
                Some("white".into()),
                Some(false)
            )
        );
        assert!(same(
            &pc.addon("pak31_dir.vpk"),
            &set.file("addons/pak31_dir.vpk")
        ));
        assert!(!pc.addon("pak30_dir.vpk").is_file() && !pc.addon("pak28_dir.vpk").is_file());
    }

    #[test]
    fn picks_stay_when_a_later_pack_has_other_files_for_them() {
        need_pack!();
        let _t = turn();
        let pc = Pc::new("stay");
        let set = newer_pack("stay-set");
        let mut session = pc.session_with(set.pack());
        let mut c = choices(&session.setup("test"));
        pick_the_new_ones(&mut c);
        installed(&mut session, &c);
        let later = newer_pack("stay-later");
        for f in ["flash/pak08_soft.vpk", "voice/pak28_10.vpk", "opt/pak31_red.vpk"] {
            let mut bytes = std::fs::read(later.file(f)).unwrap();
            bytes.push(9);
            put(&later.file(f), bytes);
        }
        session.use_pack(&later.pack()).unwrap();
        let s = session.setup("test");
        assert_eq!(
            picked(&s),
            ("soft".into(), "3".into(), 10, Some("red".into()), Some(true))
        );
        let s = installed(&mut session, &choices(&s));
        assert!(same(&pc.addon("pak31_dir.vpk"), &later.file("opt/pak31_red.vpk")));
        assert_eq!(picked(&s).0, "soft");
    }

    #[test]
    fn a_newer_pack_says_what_changed() {
        need_pack!();
        let _t = turn();
        let pc = Pc::new("news");
        let first = Set::new("news-1", 1);
        let mut session = pc.session_with(first.pack());
        let s = session.setup("test");
        assert!(!s.newer && s.whats_new.is_empty());
        let s = installed(&mut session, &choices(&s));
        assert!(!s.newer && s.whats_new.is_empty(), "{:?}", s.whats_new);
        assert_eq!(s.pack_in_game, s.pack);

        // only the number is higher: something else in the pack changed
        let second = Set::new("news-2", 2);
        session.use_pack(&second.pack()).unwrap();
        let s = session.setup("test");
        assert!(s.newer && s.whats_new.is_empty(), "{:?}", s.whats_new);
        assert_eq!(s.pack_in_game, s.pack);

        // a mod with a new version, a mod of the map and a new mod
        let third = newer_pack("news-3");
        let had = |name_or_file: &str| {
            manifest_of(&first.pack())["mods"]
                .as_array()
                .unwrap()
                .iter()
                .find(|x| x["name"] == name_or_file || x["file"] == name_or_file)
                .unwrap()["version"]
                .as_u64()
                .unwrap_or(1)
        };
        let (blur_had, light_had) = (had("No UI blur"), had("pak05_dir.vpk"));
        third.manifest(|m| {
            let blur = m["mods"]
                .as_array_mut()
                .unwrap()
                .iter_mut()
                .find(|x| x["name"] == "No UI blur")
                .unwrap();
            blur["version"] = json!(blur_had + 2);
            blur["changes"] = json!([{"version": blur_had + 2, "lines": ["Three."]},
                {"version": blur_had + 1, "lines": ["Two."]}, {"version": blur_had, "lines": ["One."]}]);
            mod_of(m, "pak05_dir.vpk")["version"] = json!(light_had + 1);
        });
        session.use_pack(&third.pack()).unwrap();
        let s = session.setup("test");
        assert!(s.newer);
        let news: Vec<(&str, &str, &[String])> = s
            .whats_new
            .iter()
            .map(|n| (n.name.as_str(), n.version.as_str(), n.lines.as_slice()))
            .collect();
        let line = |l: &str| l.to_string();
        let find = |name: &str| news.iter().find(|n| n.0 == name).cloned();
        assert_eq!(
            find("No UI blur").unwrap(),
            (
                "No UI blur",
                (blur_had + 2).to_string().as_str(),
                &[line("Three."), line("Two.")][..]
            )
        );
        assert_eq!(
            find("New thing").unwrap(),
            ("New thing", "1", &[line("First version.")][..])
        );
        assert_eq!(find("Dot").unwrap().2, [line("A dot.")]);
        assert_eq!(find("Brighter lighting").unwrap().1, (light_had + 1).to_string());
        assert_eq!(news.len(), 4, "{news:?}");
        let s = installed(&mut session, &choices(&s));
        assert!(!s.newer && s.whats_new.is_empty(), "{:?}", s.whats_new);
    }

    #[test]
    fn what_beta3_noted_does_not_count_as_older() {
        need_pack!();
        let _t = turn();
        let pc = Pc::new("beta3");
        let mut session = pc.session();
        let c = choices(&session.setup("test"));
        installed(&mut session, &c);
        let state = pc.root.join("state.json");
        let mut held: Value = serde_json::from_str(&std::fs::read_to_string(&state).unwrap()).unwrap();
        for key in ["serial", "versions", "picks"] {
            held.as_object_mut().unwrap().remove(key);
        }
        put(&state, held.to_string());
        let set = Set::new("beta3-set", 1);
        session.use_pack(&set.pack()).unwrap();
        let s = session.setup("test");
        assert!(!s.newer && s.whats_new.is_empty(), "{:?}", s.whats_new);
        assert_eq!(s.pack_in_game, s.pack);
    }
}

/// The stand-in used while big mods still download: every file as it is, but of a big mod only its header and
/// list of game files. Returns how many were cut.
fn view_of(pack: &Path, to: &Path) -> usize {
    copy_dir(pack, to);
    let mut cut = 0;
    for e in std::fs::read_dir(to.join("addons")).unwrap().flatten() {
        let bytes = std::fs::read(e.path()).unwrap();
        if bytes.len() > 256 * 1024 {
            let word = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()) as usize;
            let head = if word(4) == 2 { 28 } else { 12 };
            std::fs::write(e.path(), &bytes[..head + word(8)]).unwrap();
            cut += 1;
        }
    }
    cut
}

/// What the window is told for this PC, with the full pack and with its view.
fn assert_view_reads_the_same(pc: &Pc, full: &Path, view: &Path, state: &str) {
    let read = |pack: &Path| {
        let s = pc.session_with(pack.to_path_buf()).setup("test");
        serde_json::to_value(s).unwrap()
    };
    assert_eq!(read(view), read(full), "{state}");
    // and from the files alone, without what the app noted at its install
    let noted = pc.root.join("state.json");
    if let Ok(text) = std::fs::read(&noted) {
        std::fs::remove_file(&noted).unwrap();
        assert_eq!(read(view), read(full), "{state}, nothing noted");
        put(&noted, text);
    }
}

#[cfg(not(feature = "practice-only"))]
#[test]
fn a_view_of_the_pack_recognises_the_pc_like_the_full_pack() {
    need_pack!();
    let _t = turn();
    let full = Set::new("view-full", 1);
    let root = temp("view");
    let view = root.join("pack");
    let cut = view_of(&full.pack(), &view);
    assert!(cut > 0, "no mod file is big enough to be cut");
    put(&root.join("index.json"), json!({ "serial": 1 }).to_string());

    let check = |pc: &Pc, state: &str| assert_view_reads_the_same(pc, &full.pack(), &view, state);
    let install_with = |tag: &str, edit: &dyn Fn(&mut Choices)| {
        let pc = Pc::new(tag);
        let mut session = pc.session_with(full.pack());
        let mut c = choices(&session.setup("test"));
        edit(&mut c);
        installed(&mut session, &c);
        pc
    };

    check(&Pc::new("view-stock"), "stock");
    check(&install_with("view-default", &|_| ()), "recommended");
    let pc = install_with("view-other", &|c| {
        c.thick = "2".into();
        c.flash = "classic".into();
        c.voice = 50;
        c.snow = "falling".into();
        c.light = "game".into();
        c.textures = json!(1);
        c.mods.insert("Quake kill sounds".into(), false);
    });
    check(&pc, "other picks");
    check(
        &install_with("view-less", &|c| {
            c.low = "off".into();
            c.mods.insert("Thicker outlines".into(), false);
            c.mods.insert("Headshot-only hit flash".into(), false);
            c.voice = 25;
        }),
        "mods off",
    );
    check(
        &install_with("view-nosnow", &|c| c.snow = "off".into()),
        "no snow",
    );

    // the game has updated files that two mods change since they were made
    let pc = install_with("view-old", &|_| ());
    let base = std::fs::read_to_string(full.file("basecrc.txt")).unwrap();
    let changed: Vec<String> = ["pak02_dir.vpk", "pak04_dir.vpk"]
        .iter()
        .filter_map(|m| base.lines().find(|l| l.starts_with(m)))
        .map(|l| l.split('\t').nth(1).unwrap().to_string())
        .collect();
    put(&pc.citadel().join("pak01_dir.vpk"), vpk(&changed));
    check(&pc, "outdated mods");
    let s = pc.session_with(view.clone()).setup("test");
    // the Low detail map is a row of the map tab, not of the mod list
    assert!(
        s.old.contains(&"HUD++".to_string()) && s.old.contains(&"Low detail map".to_string()),
        "{:?}",
        s.old
    );

    // the player's own mods: skins, one on a pack mod's number, and a copy of a big pack mod on another number
    let pc = install_with("view-own", &|_| ());
    put(&pc.addon("pak50_dir.vpk"), hero("wraith", 1));
    put(&pc.addon("pak13_dir.vpk"), hero("haze", 2));
    std::fs::copy(full.file("addons/pak02_dir.vpk"), pc.addon("pak40_dir.vpk")).unwrap();
    std::fs::copy(full.file("addons/pak04_dir.vpk"), pc.addon("pak41_dir.vpk")).unwrap();
    check(&pc, "own mods");
    let s = pc.session_with(view.clone()).setup("test");
    assert_eq!(s.skins.len(), 2, "{:?}", s.skins);

    // a game that has mods but was never installed by the pack
    let pc = Pc::new("view-foreign");
    put(&pc.addon("pak02_dir.vpk"), hero("wraith", 1));
    std::fs::copy(full.file("addons/pak13_dir.vpk"), pc.addon("pak07_dir.vpk")).unwrap();
    std::fs::copy(full.file("addons/pak04_dir.vpk"), pc.addon("pak04_dir.vpk")).unwrap();
    check(&pc, "mods without an install");
    let _ = std::fs::remove_dir_all(&root);
}

/// Today's measured figures (average, 1% low), written into a copy of the pack, so that the sums below hold for
/// any pack the tests are given.
const FIGURES: [(&str, f64, f64); 5] = [
    ("pak02_dir.vpk", 7.9, 8.1),
    ("pak13_dir.vpk", 7.7, 5.1),
    ("pak15_dir.vpk", 9.7, 11.1),
    ("pak04_dir.vpk", 1.4, 1.3),
    ("pak05_dir.vpk", 2.1, 1.2),
];

fn figure(average: f64, low: f64) -> Value {
    json!({ "average": average, "low": low, "source": "CompLock benchmark", "build": 6861 })
}

fn measured_pack(tag: &str, serial: u64, edit: impl FnOnce(&mut Value)) -> Set {
    let set = Set::new(tag, serial);
    set.manifest(|m| {
        for mod_ in m["mods"].as_array_mut().unwrap() {
            mod_.as_object_mut().unwrap().remove("gain");
        }
        for (file, average, low) in FIGURES {
            mod_of(m, file)["gain"] = figure(average, low);
        }
        m["estimate"] = json!({ "base": 12, "farz": 2, "ext": 1 });
        m.as_object_mut().unwrap().remove("exact");
        edit(m);
    });
    set
}

fn bump(manifest: &mut Value, file: &str, by: u64) {
    let m = mod_of(manifest, file);
    m["version"] = json!(m["version"].as_u64().unwrap_or(1) + by);
}

/// "on HUD++ 0.079", "updated HUD++ -".
fn rows(gain: &Gain) -> Vec<String> {
    let number = |a: Option<f64>| a.map_or("-".to_string(), |a| a.to_string());
    gain.rows
        .iter()
        .map(|r| format!("{} {} {}", r.how, r.name, number(r.avg)))
        .collect()
}

#[cfg(not(feature = "practice-only"))]
#[test]
fn what_was_measured_for_this_app_is_laid_over_the_older_figures() {
    need_pack!();
    let _turn = turn();
    let pc = Pc::new("tested");
    let (file, ..) = FIGURES[0];
    let set = measured_pack("tested-a", 1, |m| {
        m["tested"] = json!({
            "config": 32.8,
            "estimate": { "base": 5 },
            "measured": { "about": "Measured here." },
            "mods": { file: { "gain": figure(20.0, 20.0) } },
        });
    });
    let mut session = pc.session_with(set.pack());
    let setup = session.setup("test");
    // the parts `tested` doesn't name stay
    assert_eq!(setup.estimate, json!({ "base": 5, "farz": 2, "ext": 1 }));
    assert_eq!(setup.measured.as_deref(), Some("Measured here."));
    assert_eq!(setup.config, Some(32.8));
    assert!(setup.figures.iter().any(|f| f.1 == 20.0), "{:?}", setup.figures);
    // every other mod's figure is from somewhere else than the line says
    assert_eq!(setup.elsewhere.len(), setup.figures.len() - 1);
    assert!(
        setup
            .figures
            .iter()
            .filter(|f| f.1 == 20.0)
            .all(|f| !setup.elsewhere.contains(&f.0))
    );

    let c = choices(&setup);
    let reply = install(&mut session, &c);
    assert!(reply.ok, "{}: {}", reply.title, reply.why);
    let g = *reply.gain.unwrap();
    // one row for the settings, with what was measured of them; the total is the sum as ever
    assert!(
        rows(&g).contains(&"settings Settings 0.328".to_string()),
        "{:?}",
        rows(&g)
    );
    let mods = setup.figures.iter().fold(1.0, |f, m| f * (1.0 + m.1 / 100.0));
    let sum: f64 = 1.05 * 1.03 * mods - 1.0;
    assert_eq!(g.total, (sum * 10_000.0).round() / 10_000.0);
}

#[cfg(not(feature = "practice-only"))]
#[test]
fn each_install_shows_what_it_changed() {
    need_pack!();
    let _turn = turn();
    let pc = Pc::new("gain");
    let first = measured_pack("gain-a", 1, |_| {});
    let mut session = pc.session_with(first.pack());
    let mut c = choices(&session.setup("test"));
    let gain = |session: &mut Session, c: &Choices| {
        let reply = install(session, c);
        assert!(reply.ok, "{}: {}", reply.title, reply.why);
        *reply.gain.unwrap()
    };

    // a first install is the whole gain: 1.12 x 1.03 x 1.097 x 1.079 x 1.077 x 1.021 x 1.014, the settings as one row
    let g = gain(&mut session, &c);
    assert_eq!((g.first, g.total, g.change), (true, 0.5225, 0.5225));
    assert_eq!((g.total_low, g.change_low), (None, None));
    assert_eq!(
        rows(&g)[..6],
        [
            "settings Settings 0.1536",
            "on Sound update cap 0.097",
            "on HUD++ 0.079",
            "on Particle Pruning 0.077",
            "on Brighter lighting 0.021",
            "on Low detail map 0.014",
        ]
    );
    // a mod with no figure is named without one, after those with one
    let shake = name_of("pak06_dir.vpk");
    assert!(rows(&g)[6..].contains(&format!("on {shake} -")));

    // nothing changed
    let g = gain(&mut session, &c);
    assert_eq!((g.first, g.total, g.change), (false, 0.5225, 0.0));
    assert_eq!(rows(&g), [""; 0]);

    // one switched off is a loss, on again the same gain
    c.mods.insert("Sound update cap".into(), false);
    let g = gain(&mut session, &c);
    assert_eq!((g.total, g.change), (0.3879, -0.0884));
    assert_eq!(rows(&g), ["off Sound update cap -0.0884"]);
    c.mods.insert("Sound update cap".into(), true);
    let g = gain(&mut session, &c);
    assert_eq!((g.total, g.change), (0.5225, 0.097));
    assert_eq!(rows(&g), ["on Sound update cap 0.097"]);

    // brighter lighting counts only while it is the lighting
    c.light = "game".into();
    let g = gain(&mut session, &c);
    assert_eq!((g.total, g.change), (0.4912, -0.0206));
    assert_eq!(rows(&g), ["off Brighter lighting -0.0206"]);

    // settings only, under the name of their row
    c.farz = "default".into();
    let g = gain(&mut session, &c);
    assert_eq!((g.total, g.change), (0.4478, -0.0291));
    assert_eq!(rows(&g), ["settings Draw distance -0.0291"]);

    // updates that bring no new figure: no number, no gain
    let second = measured_pack("gain-b", 2, |m| {
        bump(m, "pak02_dir.vpk", 1);
        bump(m, "pak06_dir.vpk", 1);
    });
    let mut session = pc.session_with(second.pack());
    let g = gain(&mut session, &c);
    assert_eq!(g.change, 0.0);
    assert_eq!(
        rows(&g),
        ["updated HUD++ -".to_string(), format!("updated {shake} -")]
    );

    // an update with a new figure shows its own part
    let third = measured_pack("gain-c", 3, |m| {
        bump(m, "pak02_dir.vpk", 2);
        bump(m, "pak06_dir.vpk", 1);
        mod_of(m, "pak02_dir.vpk")["gain"] = figure(12.0, 10.0);
    });
    let mut session = pc.session_with(third.pack());
    let g = gain(&mut session, &c);
    assert_eq!((g.total, g.change), (0.5028, 0.038));
    assert_eq!(rows(&g), ["updated HUD++ 0.038"]);

    // a corrected figure for the same file is not a gain
    let fourth = measured_pack("gain-d", 4, |m| {
        bump(m, "pak02_dir.vpk", 2);
        bump(m, "pak06_dir.vpk", 1);
        mod_of(m, "pak02_dir.vpk")["gain"] = figure(20.0, 10.0);
    });
    let mut session = pc.session_with(fourth.pack());
    assert_eq!(gain(&mut session, &c).change, 0.0);

    // after a game update the game loads none of it, so it all comes back
    put(&pc.citadel().join("gameinfo.gi"), STOCK_GI);
    let g = gain(&mut session, &c);
    assert_eq!((g.first, g.change), (true, g.total));

    let reply = serde_json::to_value(install(&mut session, &c)).unwrap();
    let keys = |v: &Value| v.as_object().unwrap().keys().cloned().collect::<Vec<_>>();
    let mut got = keys(&reply["gain"]);
    got.sort();
    assert_eq!(got, ["change", "changeLow", "first", "rows", "total", "totalLow"]);
}

/// What the window counts from while choosing: the very figure the next install is measured against.
#[cfg(not(feature = "practice-only"))]
#[test]
fn the_setup_says_what_the_game_has_now() {
    need_pack!();
    let _turn = turn();
    let pc = Pc::new("gain-now");
    let first = measured_pack("gain-now-a", 1, |_| {});
    let mut session = pc.session_with(first.pack());
    // nothing of the pack is in there, so everything counts from the plain game
    let before = session.setup("test");
    assert_eq!(before.fps_now, None);

    let mut c = choices(&before);
    let near = |a: Option<f64>, b: f64| a.is_some_and(|a| (a - b).abs() < 0.00005);
    let total = install(&mut session, &c).gain.unwrap().total;
    let now = session.setup("test").fps_now;
    assert!(near(now, total), "{now:?}, {total}");

    // another setup, and the next install starts from exactly there
    c.mods.insert("HUD++".into(), false);
    let g = install(&mut session, &c).gain.unwrap();
    let then = session.setup("test").fps_now;
    assert!(near(then, g.total), "{then:?}, {}", g.total);
    let step = (1.0 + then.unwrap()) / (1.0 + now.unwrap()) - 1.0;
    assert!(near(Some(step), g.change), "{step}, {}", g.change);

    // a newer pack is here and not installed: the older version of a mod counts with the figure it went in with
    let second = measured_pack("gain-now-b", 2, |m| {
        bump(m, "pak15_dir.vpk", 1);
        mod_of(m, "pak15_dir.vpk")["gain"] = figure(20.0, 10.0);
    });
    let mut session = pc.session_with(second.pack());
    assert!(near(session.setup("test").fps_now, g.total));

    // Deadlock updated itself and loads none of it
    put(&pc.citadel().join("gameinfo.gi"), STOCK_GI);
    session.reload();
    assert_eq!(session.setup("test").fps_now, None);

    // the page reads it under this name
    let page = serde_json::to_value(session.setup("test")).unwrap();
    assert!(page.get("fpsNow").is_some_and(Value::is_null));
}

/// The pack's own config got faster: whoever still has the old line gains it with the update, whatever they picked.
#[cfg(not(feature = "practice-only"))]
#[test]
fn an_update_that_makes_the_packs_config_faster_shows_it() {
    need_pack!();
    let _turn = turn();
    let pc = Pc::new("gain-config");
    let old_pack = measured_pack("gain-config-a", 1, |_| {});
    let mut session = pc.session_with(old_pack.pack());
    let c = choices(&session.setup("test"));
    let gain = |session: &mut Session, c: &Choices| {
        let reply = install(session, c);
        assert!(reply.ok, "{}: {}", reply.title, reply.why);
        *reply.gain.unwrap()
    };
    let total = gain(&mut session, &c).total;
    // the line as the pack before had it. This pack has another value
    let gi = pc.citadel().join("gameinfo.gi");
    let set = |value: &str| {
        let text = std::fs::read_to_string(&gi).unwrap();
        let line = |l: &str| l.trim_start().starts_with("r_particle_timescale ");
        assert_eq!(text.lines().filter(|l| line(l)).count(), 1);
        let new = |l| {
            if line(l) {
                format!("r_particle_timescale \"{value}\"")
            } else {
                l.to_string()
            }
        };
        put(&gi, text.lines().map(new).collect::<Vec<_>>().join("\r\n"));
    };
    let gains = |low: bool| {
        move |m: &mut Value| {
            m["configGains"] = json!([
                { "name": "No particle limit", "fps": "18.7", "was": { "r_particle_timescale": "0.5" } },
            ]);
            if low {
                m["estimate"]["low"] = json!(15);
            }
        }
    };
    let new_pack = measured_pack("gain-config-b", 2, gains(true));

    set("0.5");
    let mut session = pc.session_with(new_pack.pack());
    let g = gain(&mut session, &c);
    // the total is the pack's as it always was, only the game before the update had less
    assert_eq!((g.first, g.total, g.change), (false, total, 0.187));
    assert_eq!(rows(&g), ["settings No particle limit 0.187"]);
    assert!(g.total_low.is_some());

    // once in, it is no gain any more, and a value nobody measured is none either
    assert_eq!(gain(&mut session, &c).change, 0.0);
    set("0.7");
    let mut session = pc.session_with(new_pack.pack());
    let g = gain(&mut session, &c);
    assert_eq!((g.total, g.change), (total, 0.0));
    assert_eq!(rows(&g), [""; 0]);

    // a mod switched off in the same install: each has its own row
    set("0.5");
    let mut session = pc.session_with(new_pack.pack());
    let mut without = c.clone();
    without.mods.insert("Sound update cap".into(), false);
    let g = gain(&mut session, &without);
    assert_eq!(
        rows(&g),
        ["settings No particle limit 0.187", "off Sound update cap -0.0884"]
    );
    assert_eq!(g.change, 0.082);

    // a first install has it in its one row, which stays the pack's own figure
    put(&gi, STOCK_GI);
    let g = gain(&mut session, &c);
    assert_eq!((g.first, g.total), (true, total));
    assert_eq!(rows(&g)[0], "settings Settings 0.1536");

    // without a figure for the settings there is nothing it could be a part of
    let none = measured_pack("gain-config-c", 3, |m| {
        gains(false)(m);
        m.as_object_mut().unwrap().remove("estimate");
    });
    set("0.5");
    let g = gain(&mut pc.session_with(none.pack()), &c);
    assert_eq!(g.change, 0.0);
    assert_eq!(rows(&g), [""; 0]);
}

#[cfg(not(feature = "practice-only"))]
#[test]
fn a_setting_the_pack_gives_no_figure_for_counts_nothing() {
    need_pack!();
    let _turn = turn();
    let pc = Pc::new("gain-none");
    let set = measured_pack("gain-none", 1, |m| {
        m["estimate"] = json!({ "base": 12 });
    });
    let mut session = pc.session_with(set.pack());
    let mut c = choices(&session.setup("test"));
    c.farz = "default".into();
    let gain = |session: &mut Session, c: &Choices| *install(session, c).gain.unwrap();
    let total = gain(&mut session, &c).total;

    c.farz = "boost".into();
    let g = gain(&mut session, &c);
    assert_eq!((g.total, g.change), (total, 0.0));
    assert_eq!(rows(&g), ["settings Draw distance -"]);
}

/// A pack whose figures were measured: what each choice does to the FPS is in the manifest, and what made no
/// difference is a 0 there.
#[cfg(not(feature = "practice-only"))]
fn all_measured(tag: &str) -> Set {
    measured_pack(tag, 1, |m| {
        m["measured"] = json!({
            "about": "Measured on one fast PC. Yours can differ.",
            "rows": { "snow": { "off": "2", "falling": "-3" }, "hide": { "off": "1" }, "light": { "sol": "-5", "game": "4" },
                "fov": { "2.4": "-1" }, "shader": { "med": "-50" } },
        });
        m["estimate"]["low"] = json!(15);
        // whatever the pack in this repository has for them by now
        for control in ["textures", "filter", "shader"] {
            let controls = m["quality"]["controls"].as_array_mut().unwrap();
            let c = controls.iter_mut().find(|c| c["id"] == control).unwrap();
            for p in c["positions"].as_array_mut().unwrap() {
                p["fps"] = json!("0");
                p.as_object_mut().unwrap().remove("fpsKind");
            }
        }
        for (control, position, fps) in [
            ("textures", "low", "-1"),
            ("textures", "high", "-4"),
            ("filter", "a4", "0"),
            ("filter", "a16", "-2"),
            ("shader", "high", "-8"),
        ] {
            let p = position_of(m, control, position);
            (p["fps"], p["fpsKind"]) = (json!(fps), json!("measured"));
        }
        position_of(m, "shader", "med")
            .as_object_mut()
            .unwrap()
            .remove("fps");
        let low = mod_of(m, "pak04_dir.vpk");
        low.as_object_mut().unwrap().remove("gain");
        (low["fps"], low["fpsKind"]) = (json!("0"), json!("measured"));
        // a figure of 0 that nobody measured is no figure
        let light = mod_of(m, "pak05_dir.vpk");
        (light["fps"], light["fpsKind"]) = (json!("0"), json!("est"));
    })
}

#[cfg(not(feature = "practice-only"))]
fn position_of<'a>(manifest: &'a mut Value, control: &str, position: &str) -> &'a mut Value {
    let controls = manifest["quality"]["controls"].as_array_mut().unwrap();
    let c = controls.iter_mut().find(|c| c["id"] == control).unwrap();
    let positions = c["positions"].as_array_mut().unwrap();
    positions.iter_mut().find(|p| p["id"] == position).unwrap()
}

#[cfg(not(feature = "practice-only"))]
#[test]
fn the_page_gets_the_packs_figure_for_every_choice() {
    need_pack!();
    let pc = Pc::new("row-figures");
    let s = pc.session_with(all_measured("row-figures").pack()).setup("test");
    let is = |fps: f64| json!({ "fps": fps, "measured": false });
    let tested = |fps: f64| json!({ "fps": fps, "measured": true });
    // under the names the page has for them. What has no figure is not there; rows the app doesn't know are left out
    assert_eq!(
        json!(s.row_figures),
        json!({
            "textures": { "4": is(0.0), "3": is(0.0), "2": tested(-1.0), "1": is(0.0), "0": tested(-4.0) },
            "filter": { "bi": is(0.0), "a4": tested(0.0), "a16": tested(-2.0) },
            "shader": { "low": is(0.0), "high": tested(-8.0) },
            "snow": { "off": tested(2.0), "falling": tested(-3.0) },
            "hide": { "off": tested(1.0) },
            "light": { "sol": tested(-5.0), "game": tested(4.0) },
        })
    );
    assert_eq!(
        s.measured.as_deref(),
        Some("Measured on one fast PC. Yours can differ.")
    );
    // measured as nothing, no figure that was measured, and a pack that says nothing
    assert_eq!(s.map_mods.low.fps.as_deref(), Some("0"));
    assert_eq!(s.map_mods.light.fps.as_deref(), Some(""));
    let page = serde_json::to_value(&s).unwrap();
    assert!(page["rowFigures"].is_object() && page["measured"].is_string());

    let bare = measured_pack("row-figures-none", 1, |m| {
        m["quality"]["controls"] = json!([]);
        m["quality"]["presets"] = json!([]);
        // rows alone, while the total is still the old estimate: the line on who measured stays the app's own
        m["measured"] = json!({ "rows": {} });
        for file in ["pak04_dir.vpk", "pak05_dir.vpk"] {
            mod_of(m, file).as_object_mut().unwrap().remove("fps");
        }
    });
    let s = pc.session_with(bare.pack()).setup("test");
    assert!(s.row_figures.is_empty() && s.measured.is_none());
    assert_eq!((s.map_mods.low.fps, s.map_mods.light.fps), (None, None));
}

#[cfg(not(feature = "practice-only"))]
#[test]
fn a_choice_counts_with_the_packs_figure() {
    need_pack!();
    let _turn = turn();
    let pc = Pc::new("row-gain");
    let set = all_measured("row-gain");
    let mut session = pc.session_with(set.pack());
    let mut c = choices(&session.setup("test"));
    let gain = |session: &mut Session, c: &Choices| {
        let reply = install(session, c);
        assert!(reply.ok, "{}: {}", reply.title, reply.why);
        *reply.gain.unwrap()
    };
    let near = |a: f64, b: f64| assert!((a - b).abs() < 0.0001, "{a} is not {b}");
    let first = gain(&mut session, &c);
    let default = first.total;
    // the 1% lows of the pack as it is: 1.15 x 1.111 x 1.081 x 1.051 x 1.012 (Low detail map has no figure here)
    assert_eq!((first.total_low, first.change_low), (Some(0.469), None));
    // the only thing picked has no figure: the average leaves it out, the 1% lows are not known
    c.shader = "med".into();
    let g = gain(&mut session, &c);
    assert_eq!((g.total, g.total_low), (default, None));
    c.shader = "low".into();
    assert_eq!(gain(&mut session, &c).total_low, first.total_low);

    // each with its own part, and the total has all of them
    c.textures = json!(0);
    c.filter = "a16".into();
    c.shader = "high".into();
    let g = gain(&mut session, &c);
    assert_eq!(
        rows(&g),
        [
            "settings Shader detail -0.08",
            "settings Texture resolution (mip bias) -0.04",
            "settings Filtering -0.02",
        ]
    );
    // nobody knows what these do to the 1% lows
    assert_eq!(g.total_low, None);
    let cost = 0.92 * 0.96 * 0.98;
    near(g.change, cost - 1.0);
    near(g.total, (1.0 + default) * cost - 1.0);

    // from one figure to another; to one that has none; to one that is 0
    c.textures = json!(2);
    let g = gain(&mut session, &c);
    assert_eq!(rows(&g), ["settings Texture resolution (mip bias) 0.0313"]);
    c.shader = "med".into();
    let g = gain(&mut session, &c);
    assert_eq!(rows(&g), ["settings Shader detail 0.087"]);
    c.filter = "a4".into();
    c.textures = json!(4);
    c.shader = "low".into();
    let g = gain(&mut session, &c);
    near(g.total, default);
    assert_eq!(g.total_low, first.total_low);
    c.farz = "default".into();
    assert_eq!(gain(&mut session, &c).total_low, None);
    c.farz = "6000".into();
    gain(&mut session, &c);

    // the snow counts only while the map it lies on is in
    c.snow = "falling".into();
    c.hide = "off".into();
    let g = gain(&mut session, &c);
    assert_eq!(rows(&g), ["settings Snow -0.03", "settings Hideout fix 0.01"]);
    c.low = "off".into();
    let g = gain(&mut session, &c);
    assert_eq!(rows(&g), ["settings Snow 0.0309", "off Low detail map -"]);
    near(g.total, (1.0 + default) * 1.01 - 1.0);

    // none of the pack's mods is in: there is no map for the snow, and the lighting is the game's own
    let mods = c.mods.clone();
    let light = std::mem::replace(&mut c.light, "game".into());
    c.mods.values_mut().for_each(|on| *on = false);
    let g = gain(&mut session, &c);
    near(g.total, 1.12 * 1.03 * 1.01 * 1.04 - 1.0);
    (c.mods, c.light) = (mods, light);

    // a first install has them all in its one row
    put(&pc.citadel().join("gameinfo.gi"), STOCK_GI);
    c.shader = "high".into();
    let g = gain(&mut session, &c);
    let settings: Vec<_> = g.rows.iter().filter(|r| r.how == "settings").collect();
    assert!(g.first && settings.len() == 1, "{g:?}");
    near(settings[0].avg.unwrap(), 1.12 * 1.03 * 0.92 * 1.01 - 1.0);
}

/// The line these tests take for their own switch, at 1.6 whatever the pack under test has there.
#[cfg(not(feature = "practice-only"))]
fn small_things_at_1_6(set: &Set) {
    let path = set.file("gameinfo.gi");
    let mut lines: Vec<String> = std::fs::read_to_string(&path)
        .unwrap()
        .split('\n')
        .map(str::to_string)
        .collect();
    let line = lines
        .iter_mut()
        .find(|l| l.trim_start().starts_with("r_size_cull_threshold "))
        .expect("the pack has the line");
    let (from, to) = (line.find('"').unwrap(), line.rfind('"').unwrap());
    line.replace_range(from + 1..to, "1.6");
    put(&path, lines.join("\n"));
}

/// The pack with two switches of its own, whatever the one under test has.
#[cfg(not(feature = "practice-only"))]
fn switch_pack(tag: &str) -> Set {
    let switch = |id: &str, name: &str, line: &str, off: &str, on: &str| {
        json!({ "id": id, "name": name, "default": "off", "switch": true, "tip": "What it is.", "match": [line],
            "positions": [
                { "id": "off", "label": "Off", "tip": "Not drawn.", "video": {}, "gameinfo": { line: off } },
                { "id": "on", "label": "On", "tip": "Drawn.", "video": {}, "gameinfo": { line: on } },
            ] })
    };
    let mut far = switch("far", "Small things", "r_size_cull_threshold", "1.6", "0.8");
    far["positions"][1]["fps"] = json!("-6");
    let props = switch("props", "Loose props", "r_propsmaxdist", "600", "1200");
    let set = measured_pack(tag, 1, move |m| {
        let controls = m["quality"]["controls"].as_array_mut().unwrap();
        controls.retain(|c| c["switch"] != json!(true) && c["tab"].is_null());
        controls.extend([far, props]);
    });
    small_things_at_1_6(&set);
    set
}

#[cfg(not(feature = "practice-only"))]
#[test]
fn a_third_position_makes_a_row_of_choices() {
    need_pack!();
    let _turn = turn();
    let pc = Pc::new("three");
    let with = switch_pack("three");
    with.manifest(|m| {
        let far = m["quality"]["controls"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|c| c["id"] == "far")
            .unwrap();
        let positions = far["positions"].as_array_mut().unwrap();
        positions.insert(
            1,
            json!({ "id": "fewer", "label": "Most FPS", "tip": "Gone sooner.", "fps": "3", "video": {},
                "gameinfo": { "r_size_cull_threshold": "2.4" } }),
        );
    });
    let game = || std::fs::read_to_string(pc.citadel().join("gameinfo.gi")).unwrap();
    let mut session = pc.session_with(with.pack());
    let s = session.setup("test");
    let ids: Vec<_> = s.switches[0].choices.iter().map(|c| c.id.as_str()).collect();
    assert_eq!(ids, ["off", "fewer", "on"]);
    assert!(s.switches[1].choices.is_empty());
    let figure = &s.row_figures["see-far"]["fewer"];
    assert_eq!((figure.fps, figure.measured), (3.0, false));
    assert_eq!(choices(&s).see["far"], "off");
    installed(&mut session, &choices(&s));

    let mut c = choices(&session.setup("test"));
    c.see.insert("far".into(), "fewer".into());
    let g = *install(&mut session, &c).gain.unwrap();
    assert_eq!(rows(&g), ["settings Small things 0.03"]);
    assert!(game().contains("r_size_cull_threshold \"2.4\""));
    assert_eq!(choices(&session.setup("test")).see["far"], "fewer");
}

#[cfg(not(feature = "practice-only"))]
#[test]
fn a_switch_shows_again_what_the_pack_hides() {
    need_pack!();
    let _turn = turn();
    let pc = Pc::new("switches");
    let with = switch_pack("switches");
    let without = measured_pack("no-switches", 1, |m| {
        let controls = m["quality"]["controls"].as_array_mut().unwrap();
        controls.retain(|c| c["switch"] != json!(true) && c["tab"].is_null());
    });
    small_things_at_1_6(&without);
    let game = || std::fs::read_to_string(pc.citadel().join("gameinfo.gi")).unwrap();
    let see = |s: &Setup| choices(s).see;
    let picks = |far: &str, props: &str| {
        BTreeMap::from([
            ("far".to_string(), far.to_string()),
            ("props".into(), props.into()),
        ])
    };

    // a pack without any has no rows, and the files are the same as with all of them off
    let mut session = pc.session_with(without.pack());
    let s = session.setup("test");
    assert!(s.switches.is_empty() && see(&s).is_empty());
    installed(&mut session, &choices(&s));
    let default = game();
    let mut session = pc.session_with(with.pack());
    let s = session.setup("test");
    // measured as 0 is a figure too: the row says so
    let zero = switch_pack("switches-zero");
    zero.manifest(|m| position_of(m, "props", "on")["fps"] = json!("0"));
    assert_eq!(
        pc.session_with(zero.pack()).setup("test").switches[1].fps,
        Some(0.0)
    );
    let rows_of: Vec<_> = s.switches.iter().map(|x| (x.id.as_str(), x.fps)).collect();
    assert_eq!(rows_of, [("far", Some(-6.0)), ("props", None)]);
    assert_eq!(
        (s.switches[0].off.as_str(), s.switches[0].on.as_str()),
        ("Not drawn.", "Drawn.")
    );
    assert_eq!(see(&s), picks("off", "off"));
    installed(&mut session, &choices(&s));
    assert_eq!(game(), default);

    // on: only its own line, and the finished screen names what it costs
    let mut c = choices(&session.setup("test"));
    c.see = picks("on", "off");
    let g = *install(&mut session, &c).gain.unwrap();
    assert_eq!(rows(&g), ["settings Small things -0.06"]);
    let line = "r_size_cull_threshold \"";
    let on = default.replace(&format!("{line}1.6\""), &format!("{line}0.8\""));
    assert_ne!(on, default);
    assert_eq!(game(), on);
    let s = session.setup("test");
    assert_eq!(see(&s), picks("on", "off"));

    // a page that says nothing of them, or something that is no pick, leaves them as they are
    for odd in [
        BTreeMap::new(),
        picks("yours", "maybe"),
        BTreeMap::from([("else".into(), "on".into())]),
    ] {
        c.see = odd;
        installed(&mut session, &c);
        assert_eq!(game(), on);
    }

    // a game update puts Valve's file back: they are remembered
    put(&pc.citadel().join("gameinfo.gi"), STOCK_GI);
    session.reload();
    let s = session.setup("test");
    assert_eq!(s.choices["dropped"], json!("gameinfo"));
    assert_eq!(see(&s), picks("on", "off"));
    installed(&mut session, &choices(&s));
    assert_eq!(game(), on);

    // one without a figure is named without one
    c.see = picks("off", "on");
    let g = *install(&mut session, &c).gain.unwrap();
    assert_eq!(
        rows(&g),
        ["settings Small things 0.0638", "settings Loose props -"]
    );
    c.see = picks("off", "off");
    installed(&mut session, &c);
    assert_eq!(game(), default);

    // a value of the player's own is neither, and stays until something is picked
    let own = default.replace(&format!("{line}1.6\""), &format!("{line}0.9\""));
    put(&pc.citadel().join("gameinfo.gi"), &own);
    session.reload();
    let s = session.setup("test");
    assert_eq!(see(&s), picks("yours", "off"));
    installed(&mut session, &choices(&s));
    assert_eq!(game(), own);
    installed(&mut session, &c);
    assert_eq!(game(), default);
}

/// Two packs around the day a row came onto a tab and its line changed: before, the line was "0" and nobody could pick
/// it. The second line changes with it and has no row.
#[cfg(not(feature = "practice-only"))]
fn packs_around_a_new_row(tag: &str) -> [Set; 2] {
    let at = |id: &str, line: &str, value: &str| json!({ "id": id, "label": id, "tip": format!("It is {id}."), "video": {}, "gameinfo": { line: value } });
    let smooth = "cl_smoothtime";
    let row = json!({ "id": "glide", "name": "Glide", "tab": "network", "default": "game", "tip": "How it glides.",
        "match": [smooth], "was": { smooth: "0.01" },
        "positions": [at("jump", smooth, "0.01"), at("game", smooth, "0.2"), at("slow", smooth, "0.4")] });
    let send = "cl_async_usercmd_send";
    let quiet = json!({ "id": "sending", "name": "Sending", "default": "game", "match": [send], "was": { send: "true" },
        "positions": [at("game", send, "false")] });
    [
        ("before", vec![], "0.01", "true"),
        ("after", vec![row, quiet], "0.2", "false"),
    ]
    .map(|(when, rows, time, sends)| {
        let set = measured_pack(&format!("{tag}-{when}"), 1, |m| {
            let controls = m["quality"]["controls"].as_array_mut().unwrap();
            controls.retain(|c| c["tab"].is_null() && c["was"].is_null());
            controls.extend(rows);
        });
        let file = set.pack().join("gameinfo.gi");
        let text = std::fs::read_to_string(&file).unwrap();
        put(&file, with_line(&with_line(&text, smooth, time), send, sends));
        set
    })
}

/// gameinfo.gi with another value in the one line of this name.
#[cfg(not(feature = "practice-only"))]
fn with_line(text: &str, name: &str, value: &str) -> String {
    let (line, old) = (
        text.lines().find(|l| names_line(l, name)).unwrap(),
        line_in(text, name),
    );
    let new = line.replacen(&format!("\"{old}\""), &format!("\"{value}\""), 1);
    text.replacen(line, &new, 1)
}

#[cfg(not(feature = "practice-only"))]
fn names_line(line: &str, name: &str) -> bool {
    line.split_whitespace()
        .next()
        .is_some_and(|w| w.trim_matches('"') == name)
}

/// The value of this name in gameinfo.gi, which has exactly one line for it.
#[cfg(not(feature = "practice-only"))]
fn line_in(text: &str, name: &str) -> String {
    let mut lines = text.lines().filter(|l| names_line(l, name));
    let line = lines.next().unwrap();
    assert!(lines.next().is_none(), "two lines for {name}");
    let value = line.split_whitespace().nth(1).unwrap();
    value.trim_matches('"').to_string()
}

#[cfg(not(feature = "practice-only"))]
#[test]
fn a_new_default_reaches_whoever_never_chose_and_nobody_else() {
    need_pack!();
    let _turn = turn();
    let [before, after] = packs_around_a_new_row("steps");
    let file = |pc: &Pc| pc.citadel().join("gameinfo.gi");
    let game = |pc: &Pc| {
        let text = std::fs::read_to_string(file(pc)).unwrap();
        ["cl_smoothtime", "cl_async_usercmd_send"].map(|name| line_in(&text, name))
    };
    let by_hand = |pc: &Pc, name: &str, value: &str| {
        let text = std::fs::read_to_string(file(pc)).unwrap();
        put(&file(pc), with_line(&text, name, value));
    };
    let see = |s: &Setup| choices(s).see.get("glide").cloned();
    let found = |s: &Setup| s.choices["see"].get("glide").cloned();

    // a first install has the new values, and an old pack no row at all
    let pc = Pc::new("steps-first");
    assert!(pc.session_with(before.pack()).setup("test").steps.is_empty());
    let mut session = pc.session_with(after.pack());
    let s = session.setup("test");
    let row = &s.steps[0];
    assert_eq!(
        (s.steps.len(), row.tab.as_str(), row.start.as_str()),
        (1, "network", "game")
    );
    let ids: Vec<&str> = row.positions.iter().map(|p| p.id.as_str()).collect();
    assert_eq!(ids, ["jump", "game", "slow"]);
    installed(&mut session, &choices(&s));
    assert_eq!(game(&pc), ["0.2", "false"]);

    // an update: the row is not said to be anywhere, so that it is new, and its lines move
    let pc = Pc::new("steps-update");
    let mut session = pc.session_with(before.pack());
    let s = session.setup("test");
    installed(&mut session, &choices(&s));
    assert_eq!(game(&pc), ["0.01", "true"]);
    let mut session = pc.session_with(after.pack());
    let s = session.setup("test");
    assert_eq!(found(&s), None);
    let s = installed(&mut session, &choices(&s));
    assert_eq!(game(&pc), ["0.2", "false"]);
    assert_eq!(see(&s).as_deref(), Some("game"));

    // from now on the old values are a choice like any other, picked or written by hand
    let mut c = choices(&s);
    c.see.insert("glide".into(), "jump".into());
    installed(&mut session, &c);
    by_hand(&pc, "cl_async_usercmd_send", "true");
    session.reload();
    let s = session.setup("test");
    assert_eq!(see(&s).as_deref(), Some("jump"));
    installed(&mut session, &choices(&s));
    assert_eq!(game(&pc), ["0.01", "true"]);

    // a game update puts Valve's file back: the pick is remembered
    put(&file(&pc), STOCK_GI);
    session.reload();
    let s = session.setup("test");
    assert_eq!(see(&s).as_deref(), Some("jump"));
    installed(&mut session, &choices(&s));
    assert_eq!(game(&pc)[0], "0.01");

    // values of the player's own in the old pack stay through the update, and are shown
    let pc = Pc::new("steps-own");
    let mut session = pc.session_with(before.pack());
    let s = session.setup("test");
    installed(&mut session, &choices(&s));
    by_hand(&pc, "cl_smoothtime", "0.33");
    by_hand(&pc, "cl_async_usercmd_send", "2");
    let mut session = pc.session_with(after.pack());
    let s = session.setup("test");
    assert_eq!(see(&s).as_deref(), Some("yours"));
    assert_eq!(s.yours.get("glide").map(String::as_str), Some("0.33"));
    let s = installed(&mut session, &choices(&s));
    assert_eq!(game(&pc), ["0.33", "2"]);
    let mut c = choices(&s);
    c.see.insert("glide".into(), "slow".into());
    installed(&mut session, &c);
    assert_eq!(game(&pc), ["0.4", "2"]);
}

/// Without r_farz the game takes the distance from r_mapextents, so one row moves both lines.
#[cfg(not(feature = "practice-only"))]
#[test]
fn the_draw_distance_moves_both_of_its_lines() {
    need_pack!();
    let _turn = turn();
    let pc = Pc::new("distance");
    let mut session = pc.session();
    let mut c = choices(&session.setup("test"));
    let path = pc.citadel().join("gameinfo.gi");
    let lines = || {
        let entries = gameinfo::entries(&std::fs::read_to_string(&path).unwrap());
        ["r_farz", "r_mapextents"].map(|name| {
            let found = gameinfo::select(&entries, name);
            found
                .iter()
                .find(|e| !e.commented)
                .map(|e| e.value.clone())
                .unwrap_or_default()
        })
    };
    installed(&mut session, &c);
    let default = std::fs::read_to_string(&path).unwrap();
    assert_eq!(lines(), ["6000", "3500"]);
    c.farz = "default".into();
    assert_eq!(choices(&installed(&mut session, &c)).farz, "default");
    assert_eq!(lines(), ["", ""]);
    c.farz = "6000".into();
    installed(&mut session, &c);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), default);

    // from an app that moved them one by one: "Game's own" means both now
    put(&path, default.replace("r_farz \"6000\"", "// r_farz \"6000\""));
    session.reload();
    let s = session.setup("test");
    assert_eq!(choices(&s).farz, "default");
    installed(&mut session, &choices(&s));
    assert_eq!(lines(), ["", ""]);

    // values of the player's own stay, both of them
    for (distance, extents) in [("9000", "3500"), ("9000", "5000")] {
        let own = default
            .replace("r_farz \"6000\"", &format!("r_farz \"{distance}\""))
            .replace("r_mapextents \"3500\"", &format!("r_mapextents \"{extents}\""));
        put(&path, own);
        session.reload();
        let s = session.setup("test");
        assert_eq!(choices(&s).farz, "keep");
        installed(&mut session, &choices(&s));
        assert_eq!(lines(), [distance, extents]);
    }
}

/// With the manifest as it is shipped, `tested` and `exact` included. The 1% lows are claimed for the pack's own
/// draw distance, and for no number on either side of it.
#[cfg(not(feature = "practice-only"))]
#[test]
fn the_shipped_pack_claims_1_percent_lows_only_where_they_were_measured() {
    need_pack!();
    let _turn = turn();
    let pc = Pc::new("shipped");
    let mut session = pc.session_with(shipped_dir());
    let mut c = choices(&session.setup("test"));
    let mut lows = |farz: &str| {
        c.farz = farz.into();
        let reply = install(&mut session, &c);
        assert!(reply.ok, "{}: {}", reply.title, reply.why);
        reply.gain.unwrap().total_low
    };
    assert!(lows("6000").is_some());
    assert_eq!(lows("=9000"), None);
    assert!(lows("6000").is_some());
}

/// While choosing, the page makes the total itself: from these figures and from what an install would put in.
#[test]
fn the_page_gets_every_figure_that_counts() {
    need_pack!();
    let pc = Pc::new("figures");
    let set = measured_pack("figures", 1, |m| {
        mod_of(m, "pak28_dir.vpk")["gain"] = figure(-1.5, 0.0);
        // none of these is a figure
        mod_of(m, "pak06_dir.vpk")["gain"] = figure(0.0, 1.0);
        mod_of(m, "pak07_dir.vpk")["gain"] = json!({ "average": "3" });
        mod_of(m, "pak09_dir.vpk")["gain"] = figure(-100.0, 0.0);
    });
    let s = pc.session_with(set.pack()).setup("test");
    // in the pack's order, so that the page multiplies them in the same one
    let given: Vec<(String, f64)> = manifest_of(&set.pack())["mods"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|m| {
            let figure = FIGURES.iter().find(|f| f.0 == m["file"]).map(|f| f.1);
            let figure = figure.or((m["file"] == "pak28_dir.vpk").then_some(-1.5));
            Some((m["name"].as_str()?.to_string(), figure?))
        })
        .collect();
    assert_eq!(given.len(), FIGURES.len() + 1);
    assert_eq!(s.figures, given);
    // the rows of the Map tab are not in the mod list: the page has to know which mod each one is
    let name = |file: &str| mod_of(&mut manifest_of(&set.pack()), file)["name"].clone();
    assert_eq!(json!(s.map_mods.low.name), name("pak04_dir.vpk"));
    assert_eq!(json!(s.map_mods.light.name), name("pak05_dir.vpk"));
    assert_eq!(serde_json::to_value(&s).unwrap()["figures"][0], json!(given[0]));

    // a pack without figures gives none
    let bare = measured_pack("figures-none", 1, |m| {
        m.as_object_mut().unwrap().remove("estimate");
        for mod_ in m["mods"].as_array_mut().unwrap() {
            mod_.as_object_mut().unwrap().remove("gain");
        }
    });
    let s = pc.session_with(bare.pack()).setup("test");
    assert!(s.figures.is_empty() && s.estimate.is_null(), "{:?}", s.figures);
}

/// Project Sol has no figure, takes the place of Brighter lighting, and leaves the Low detail map in, also with the
/// colours of its own: what the page counts then.
#[test]
fn project_sol_goes_in_instead_of_brighter_lighting() {
    need_pack!();
    let pc = Pc::new("sol-figures");
    let valve = pc.citadel().join("maps/dl_midtown.vpk");
    put(&valve, "the game's map");
    let set = measured_pack("sol-figures", 1, |m| {
        let maps = m["sol"]["maps"].as_array_mut().unwrap();
        maps.retain(|x| x["id"] == "dl_midtown");
        maps[0]["signature"] = json!(dlpack_core::maps::map_signature(&valve).unwrap());
    });
    let session = pc.session_with(set.pack());
    let s = session.setup("test");
    assert!(s.sol, "Sol is offered");
    let files = |c: &Choices| -> Vec<String> {
        let (_, plan) = session.plan(c).unwrap();
        let has = |file: &str| plan.mods.iter().any(|m| m.file == file);
        let with_figure = FIGURES.iter().map(|f| f.0).filter(|f| has(f));
        with_figure.map(str::to_string).collect()
    };
    let mut c = choices(&s);
    assert_eq!(files(&c), FIGURES.map(|f| f.0));
    c.light = "sol".into();
    let without_light = ["pak02_dir.vpk", "pak13_dir.vpk", "pak15_dir.vpk", "pak04_dir.vpk"];
    for color in &s.sol_colors {
        c.solc = color.id.clone();
        assert_eq!(files(&c), without_light, "{}", color.id);
    }
    // neither the snow nor the light of the game's own map changes that
    for snow in ["off", "falling"] {
        c.snow = snow.into();
        assert_eq!(files(&c), without_light, "{snow}");
    }
    c.low = "off".into();
    assert_eq!(files(&c), without_light[..3]);
    c.light = "game".into();
    assert_eq!(files(&c), without_light[..3]);
}

/// The figures in the repository's own manifest are numbers the app reads, and agree with the old texts.
#[test]
fn the_packs_figures_agree_with_their_texts() {
    let Some(files) = common::repo_files() else { return };
    let manifest: Value = serde_json::from_slice(&files["manifest.json"]).unwrap();
    let mods = manifest["mods"].as_array().unwrap();
    for m in mods {
        let text = m["fps"].as_str().unwrap_or_default();
        let measured = m["fpsKind"] == "measured" && !text.starts_with('~');
        let gain = m.get("gain");
        // measured, and no difference: "0" and no gain
        assert_eq!(gain.is_some(), measured && text != "0", "{}", m["name"]);
        if let Some(g) = gain {
            let average = g["average"].as_f64().unwrap();
            assert_eq!(format!("{average:+}%"), text, "{}", m["name"]);
            assert!(!g["source"].as_str().unwrap().is_empty() && g["build"].is_u64());
        }
    }
}

/// What outlasts the window, and what is said when the game has dropped the pack (keep.rs).
#[cfg(not(feature = "practice-only"))]
mod keeping {
    use super::*;

    fn dropped(s: &Setup) -> &str {
        s.choices["dropped"].as_str().unwrap()
    }

    /// Picks that differ from the pack's own in every file an install writes.
    fn own_picks(s: &Setup) -> Choices {
        let mut c = choices(s);
        c.fov = 2.2;
        c.cpu = "4".into();
        c.farz = "default".into();
        let switches = c.see.values_mut().filter(|pick| *pick == "off");
        switches.for_each(|pick| *pick = "on".into());
        c.voice = 50;
        c.thick = "2".into();
        c.flash = "classic".into();
        c.snow = "off".into();
        c.light = "game".into();
        c.bind = "on".into();
        c.mods.insert("Quake kill sounds".into(), false);
        c
    }

    fn empty_addons(pc: &Pc) {
        std::fs::remove_dir_all(pc.citadel().join("addons")).unwrap();
        std::fs::create_dir_all(pc.citadel().join("addons")).unwrap();
    }

    #[test]
    fn a_dropped_pack_is_seen_and_install_puts_all_of_it_back() {
        need_pack!();
        let _t = turn();
        let pc = Pc::new("dropped");
        let mut session = pc.session();
        let s = session.setup("test");
        assert_eq!(dropped(&s), "", "a first install has nothing to put back");
        let c = own_picks(&s);
        let healthy = installed(&mut session, &c);
        assert_eq!(dropped(&healthy), "");
        assert!(!healthy.pack_in_game.is_empty());
        let game = std::fs::read(pc.citadel().join("gameinfo.gi")).unwrap();
        let mods = |pc: &Pc| {
            pc.files()
                .into_keys()
                .filter(|f| f.extension().is_some_and(|e| e == "vpk"))
                .collect::<Vec<_>>()
        };
        let had = mods(&pc);

        type Damage = fn(&Pc);
        let cases: [(&str, Damage); 3] = [
            ("gameinfo", |pc| put(&pc.citadel().join("gameinfo.gi"), STOCK_GI)),
            ("gameinfo", |pc| {
                put(&pc.citadel().join("gameinfo.gi"), STOCK_GI);
                empty_addons(pc);
            }),
            ("mods", empty_addons),
        ];
        for (n, (what, damage)) in cases.into_iter().enumerate() {
            damage(&pc);
            session.reload();
            let s = session.setup("test");
            assert_eq!(dropped(&s), what, "case {n}");
            assert_eq!(
                (s.pack_in_game.as_str(), s.newer),
                ("", false),
                "nothing of the pack counts as in the game"
            );
            assert_eq!(s.choices["fresh"], json!(false));
            let got = choices(&s);
            assert_eq!(got, choices(&healthy), "case {n}");
            let back = installed(&mut session, &got);
            assert_eq!(dropped(&back), "", "case {n}");
            assert_eq!(std::fs::read(pc.citadel().join("gameinfo.gi")).unwrap(), game);
            assert_eq!(mods(&pc), had, "case {n}");
        }
    }

    #[test]
    fn without_notes_the_packs_own_values_come_back() {
        need_pack!();
        let _t = turn();
        let pc = Pc::new("dropped-old");
        let mut session = pc.session();
        let c = own_picks(&session.setup("test"));
        installed(&mut session, &c);
        // as an app before 1.2.1 left it
        let file = pc.root.join("state.json");
        let mut state: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
        state.as_object_mut().unwrap().remove("last").unwrap();
        put(&file, state.to_string());
        put(&pc.citadel().join("gameinfo.gi"), STOCK_GI);
        session.reload();
        let s = session.setup("test");
        let got = choices(&s);
        assert_eq!(dropped(&s), "gameinfo");
        assert_eq!((got.fov, got.farz.as_str(), got.voice), (2.4, "6000", 50));
        // the switches are in the install record, which every app writes
        assert_eq!(got.see, c.see);

        // a game folder installed anew has no trace of the pack
        std::fs::remove_dir_all(pc.citadel()).unwrap();
        put(&pc.citadel().join("gameinfo.gi"), STOCK_GI);
        session.reload();
        let s = session.setup("test");
        assert_eq!(dropped(&s), "");
        assert_eq!(s.choices["fresh"], json!(true));
    }

    #[test]
    fn a_pack_installed_without_mods_is_not_missing_any() {
        need_pack!();
        let _t = turn();
        let pc = Pc::new("no-mods");
        let mut session = pc.session();
        let mut c = choices(&session.setup("test"));
        c.mods.values_mut().for_each(|on| *on = false);
        c.light = "game".into();
        c.low = "off".into();
        let s = installed(&mut session, &c);
        assert_eq!(dropped(&s), "");
        let got = choices(&s);
        assert_eq!((got.mods, got.light, got.low), (c.mods, c.light, c.low));
    }

    #[test]
    fn picks_wait_for_the_next_start_but_not_past_an_install() {
        need_pack!();
        let _t = turn();
        let pc = Pc::new("picks");
        let picks = json!({ "fov": 2.6, "mods": { "Quake kill sounds": false } });
        let mut session = pc.session();
        assert!(session.setup("test").last_picks.is_none());
        session.keep_picks(Some(&picks));
        // the next start
        session = pc.session();
        let s = session.setup("test");
        assert_eq!(s.last_picks.as_ref(), Some(&picks));

        // any install since then ends them, also one that picks the same
        let c = choices(&s);
        let s = installed(&mut session, &c);
        assert!(s.last_picks.is_none());
        session.keep_picks(Some(&picks));
        assert!(pc.session().setup("test").last_picks.is_some());
        std::thread::sleep(std::time::Duration::from_millis(20));
        installed(&mut session, &c);
        assert!(pc.session().setup("test").last_picks.is_none());

        // a game update is no install
        session.keep_picks(Some(&picks));
        put(&pc.citadel().join("gameinfo.gi"), STOCK_GI);
        assert!(pc.session().setup("test").last_picks.is_some());

        // nothing picked, or a damaged file
        session.keep_picks(None);
        assert!(!pc.root.join("last-picks.json").exists());
        put(&pc.root.join("last-picks.json"), "{\"picks\":");
        assert!(pc.session().setup("test").last_picks.is_none());
    }
}

#[cfg(not(feature = "practice-only"))]
mod going_back {
    use super::*;
    use dlpack_shell::back::{self, GoingBack};

    fn setup(session: &Session) -> Value {
        serde_json::to_value(session.setup("test")).unwrap()
    }

    fn ways(session: &mut Session) -> GoingBack {
        back::going_back(session)
    }

    fn undo(session: &mut Session) -> Reply {
        let mut steps = Vec::new();
        let reply = back::undo(session, &mut |step| steps.push(step));
        assert!(reply.ok, "{}: {}", reply.title, reply.why);
        assert!(steps.windows(2).all(|w| w[0].share <= w[1].share), "{steps:?}");
        assert_eq!(steps.last().unwrap().share, 1.0);
        reply
    }

    #[track_caller]
    fn same(pc: &Pc, before: &BTreeMap<PathBuf, Vec<u8>>) {
        let now = pc.files();
        let names: Vec<_> = before
            .keys()
            .chain(now.keys())
            .filter(|k| before.get(*k) != now.get(*k))
            .collect();
        assert!(names.is_empty(), "{names:?}");
    }

    #[test]
    fn undoing_the_first_install_leaves_a_pc_without_the_pack() {
        need_pack!();
        let _t = turn();
        let pc = Pc::new("undo-first");
        put(&pc.addon("pak03_dir.vpk"), hero("abrams", 1));
        let before = pc.files();
        let mut session = pc.session();
        let was = setup(&session);
        assert!(ways(&mut session).undo.is_none() && ways(&mut session).remove.is_none());
        let c = choices(&session.setup("test"));
        installed(&mut session, &c);
        let undoable = ways(&mut session).undo.unwrap();
        assert_eq!(
            (undoable.what.as_str(), undoable.first, undoable.to.as_str()),
            ("install", true, "")
        );
        assert_eq!(undoable.pack, session.pack.version);
        assert!(undoable.changed.is_empty() && undoable.stays.is_empty() && undoable.blocked.is_empty());
        undo(&mut session);
        same(&pc, &before);
        assert_eq!(setup(&session), was);
        assert_eq!(setup(&pc.session()), was);
        assert!(!pc.root.join("state.json").exists());
        assert!(!back::undo(&mut session, &mut |_| {}).ok);
    }

    /// The pack's file of a mod, as a player has it who got that mod from its maker.
    pub(super) fn packs_copy(session: &Session, file: &str) -> Vec<u8> {
        std::fs::read(session.pack.dir.join("addons").join(file)).unwrap()
    }

    /// The files under `dir` whose names start with `start`.
    fn files_named(dir: &Path, start: &str) -> Vec<PathBuf> {
        let mut out = Vec::new();
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            if e.path().is_dir() {
                out.extend(files_named(&e.path(), start));
            } else if e.file_name().to_string_lossy().starts_with(start) {
                out.push(e.path());
            }
        }
        out
    }

    #[test]
    fn a_mod_of_the_packs_put_in_by_hand_is_still_a_first_start() {
        need_pack!();
        let _t = turn();
        let pc = Pc::new("by-hand");
        let mut session = pc.session();
        // HUD++ and an optional mod of the pack's, both from elsewhere, on numbers the pack does not use
        let (hud, extra) = (
            packs_copy(&session, "pak02_dir.vpk"),
            packs_copy(&session, "pak14_dir.vpk"),
        );
        put(&pc.addon("pak80_dir.vpk"), &hud);
        put(&pc.addon("pak81_dir.vpk"), &extra);
        session.reload();
        let before = pc.files();
        let s = session.setup("test");
        assert_eq!(s.choices["fresh"], json!(true), "{}", s.choices);
        assert_eq!(s.choices["dropped"], json!(""));
        assert_eq!(s.pack_in_game, "");
        // the recommended setup, not what the two files would say
        let c = choices(&s);
        assert_eq!(c.low, "on", "{}", s.choices);
        for name in ["HUD++".to_string(), name_of("pak06_dir.vpk")] {
            assert_eq!(c.mods.get(&name), Some(&true), "{name}: {}", s.choices);
        }
        assert_eq!(c.mods.get("Souls missing for Quickbuy"), Some(&false));
        // there is nothing to remove: the pack was never here
        assert!(ways(&mut session).remove.is_none());

        installed(&mut session, &c);
        assert_eq!(std::fs::read(pc.addon("pak02_dir.vpk")).unwrap(), hud);
        assert!(!pc.addon("pak80_dir.vpk").exists() && !pc.addon("pak81_dir.vpk").exists());
        // and their own two files are in the backup
        let kept: Vec<Vec<u8>> = files_named(&session.env.backup_root, "pak8")
            .iter()
            .map(|p| std::fs::read(p).unwrap())
            .collect();
        assert!(kept.contains(&hud) && kept.contains(&extra));
        undo(&mut session);
        same(&pc, &before);
    }

    #[test]
    fn a_first_start_takes_no_variant_from_a_file_that_is_already_there() {
        need_pack!();
        let _t = turn();
        let pc = Pc::new("by-hand-variant");
        let session = pc.session();
        // the whole-body flash, the 2x outline and quieter voices, on the pack's own numbers
        for (from, to) in [
            ("width/pak03_2x.vpk", "pak03_dir.vpk"),
            ("voice/pak28_50.vpk", "pak28_dir.vpk"),
        ] {
            put(&pc.addon(to), std::fs::read(session.pack.dir.join(from)).unwrap());
        }
        let plain = Pc::new("by-hand-plain").session().setup("test");
        let s = pc.session().setup("test");
        assert_eq!(s.choices["voice"], plain.choices["voice"]);
        assert_eq!(s.choices["thick"], plain.choices["thick"]);
        assert_eq!(s.choices["options"], plain.choices["options"]);
    }

    #[test]
    fn undoing_an_update_brings_the_older_pack_back() {
        need_pack!();
        let _t = turn();
        let pc = Pc::new("undo-update");
        let mut session = pc.session();
        let old = session.pack.version.clone();
        let c = choices(&session.setup("test"));
        installed(&mut session, &c);
        let set = newer_pack("undo-update");
        session.use_pack(&set.pack()).unwrap();
        let (before, was) = (pc.files(), setup(&session));
        let c = choices(&session.setup("test"));
        installed(&mut session, &c);
        assert_ne!(setup(&session), was);
        let undoable = ways(&mut session).undo.unwrap();
        assert_eq!(
            (undoable.first, &undoable.to, &undoable.pack),
            (false, &old, &session.pack.version)
        );
        undo(&mut session);
        same(&pc, &before);
        // the app offers the new pack again, as before that install
        assert_eq!(setup(&session), was);
        // once more, and the older pack is out too
        undo(&mut session);
        assert_eq!(setup(&session)["choices"]["fresh"], json!(true));
    }

    #[test]
    fn after_a_removal_nothing_offers_the_pack_again_and_it_can_be_undone() {
        need_pack!();
        let _t = turn();
        let pc = Pc::new("remove");
        put(&pc.addon("pak03_dir.vpk"), hero("abrams", 1));
        let mut session = pc.session();
        let mut c = choices(&session.setup("test"));
        c.fov = 2.0;
        installed(&mut session, &c);
        session.keep_picks(Some(&json!({ "fov": 2.6 })));
        let (before, was) = (pc.files(), setup(&session));
        let remove = ways(&mut session).remove.unwrap();
        assert_eq!((remove.own, remove.sol), (1, 0));
        assert!(remove.mods > 5 && remove.size > 1_000_000, "{remove:?}");
        let reply = back::remove(&mut session, true, &mut |_| {});
        assert!(reply.ok && reply.notes.is_empty(), "{reply:?}");
        for session in [&session, &pc.session()] {
            let s = session.setup("test");
            assert_eq!(serde_json::to_value(&s).unwrap()["dropped"], json!(null));
            assert_eq!(s.choices["fresh"], json!(true));
            assert!(s.last_picks.is_none() && s.skins.len() == 1);
        }
        let undoable = ways(&mut session).undo.unwrap();
        assert_eq!(
            (undoable.what.as_str(), &undoable.to),
            ("removal", &session.pack.version)
        );
        undo(&mut session);
        same(&pc, &before);
        let mut now = setup(&session);
        // picks that were not installed yet are gone, as after an install
        now["lastPicks"] = was["lastPicks"].clone();
        assert_eq!(now, was);
    }

    #[test]
    fn remove_everything_says_how_many_mods_of_ones_own_come_back() {
        need_pack!();
        let _t = turn();
        let pc = Pc::new("remove-off");
        // it changes game data, so an install switches it off
        put(
            &pc.addon("pak52_dir.vpk"),
            vpk(&["scripts/mine.vdata_c".to_string()]),
        );
        let mut session = pc.session();
        let c = choices(&session.setup("test"));
        installed(&mut session, &c);
        let said = serde_json::to_value(ways(&mut session)).unwrap();
        assert_eq!(said["remove"]["back"], 1, "{said}");
    }

    #[test]
    fn a_switched_off_pack_can_be_taken_out_too() {
        need_pack!();
        let _t = turn();
        let pc = Pc::new("remove-dropped");
        let mut session = pc.session();
        let c = choices(&session.setup("test"));
        installed(&mut session, &c);
        put(&pc.citadel().join("gameinfo.gi"), STOCK_GI);
        assert!(back::remove(&mut session, false, &mut |_| {}).ok);
        let s = setup(&session);
        assert_eq!(
            (&s["dropped"], &s["choices"]["fresh"]),
            (&json!(null), &json!(true))
        );
        assert_eq!(
            std::fs::read_to_string(pc.citadel().join("gameinfo.gi")).unwrap(),
            STOCK_GI
        );
    }

    #[test]
    fn what_was_cut_off_is_put_right_at_the_next_start() {
        need_pack!();
        let pc = Pc::new("cut-off");
        let before = pc.files();
        let _t = turn();
        // as the library leaves it when the power goes while files change places
        let gameinfo = pc.citadel().join("gameinfo.gi");
        std::fs::rename(&gameinfo, pc.citadel().join("gameinfo.gi.dlp_old")).unwrap();
        put(&gameinfo, "half");
        let list = json!({ "done": false, "files": [{ "path": gameinfo, "new": true, "old": true }] });
        let name = match std::env::var("COMPUTERNAME") {
            Ok(name) => format!("unfinished {name}.json"),
            Err(_) => "unfinished.json".into(),
        };
        let file = pc.root.join("backup").join(name);
        put(&file, list.to_string());
        pc.session();
        same(&pc, &before);
        assert!(!file.exists());
    }

    #[test]
    fn old_backups_go_by_the_names_that_were_shown() {
        need_pack!();
        let _t = turn();
        let pc = Pc::new("tidy");
        for i in 1..=8 {
            put(
                &pc.root
                    .join(format!("backup/2026-01-0{i}_10-00-00/HOW TO RESTORE.txt")),
                "how",
            );
        }
        let mut session = pc.session();
        let shown = ways(&mut session).backups;
        let old = shown.old.unwrap();
        assert_eq!((shown.count, old.count, old.bytes), (8, 2, 6));
        assert_eq!(
            (old.first.as_str(), old.last.as_str()),
            ("2026-01-02_10-00-00", "2026-01-03_10-00-00")
        );
        let done = back::clean(&session, &old.names[..1]);
        assert_eq!(
            (done.removed, done.freed, done.left, done.why.as_str()),
            (1, 3, 0, "")
        );
        assert_eq!(ways(&mut session).backups.count, 7);
    }
}

/// "Start clean" on the first install: what is written is what a plain game would get, and everything comes back.
#[cfg(not(feature = "practice-only"))]
mod start_clean {
    use super::*;
    use dlpack_shell::back;

    const THEIRS_AUTOEXEC: &str = "// theirs\r\nfps_max 300\r\nbind \"k\" \"+jump\"\r\nxx_their_own 1\r\n";

    /// A config from somewhere else: an addons line of their own, values the app reads and one it does not know.
    fn theirs(tag: &str) -> Pc {
        let pc = Pc::new(tag);
        let core = "Game\t\t\t\tcore\r\n";
        let gi = STOCK_GI.replace(core, &format!("{core}\t\t\tGame\t\t\t\tcitadel/addons\r\n"));
        let cap = "\"fps_max\"\t\t\"400\"\r\n";
        let own = [
            "r_farz\"\t\t\"9000",
            "r_aspectratio\"\t\t\"2.1",
            "xx_their_own\"\t\t\"1",
        ];
        let own: String = own.iter().map(|l| format!("\t\t\"{l}\"\r\n")).collect();
        put(
            &gameinfo(&pc),
            gi.replace(cap, &format!("\"fps_max\"\t\t\"300\"\r\n{own}")),
        );
        put(&autoexec(&pc), THEIRS_AUTOEXEC);
        pc
    }

    fn gameinfo(pc: &Pc) -> PathBuf {
        pc.citadel().join("gameinfo.gi")
    }
    fn autoexec(pc: &Pc) -> PathBuf {
        pc.citadel().join("cfg/autoexec.cfg")
    }

    /// What an install writes, as it is on the disk.
    fn written(pc: &Pc) -> [Vec<u8>; 3] {
        [gameinfo(pc), autoexec(pc), pc.video()].map(|p| std::fs::read(p).unwrap())
    }

    fn with_clean(s: &Setup, clean: &str) -> Choices {
        Choices {
            clean: clean.into(),
            ..choices(s)
        }
    }

    fn record(pc: &Pc) -> Value {
        let text = std::fs::read_to_string(pc.citadel().join("deadlockpack_install.json")).unwrap();
        serde_json::from_str(&text).unwrap()
    }

    /// The setup with the switch on, however it starts.
    fn switched_on(s: &Setup) -> Setup {
        let clean = s.clean.as_ref().expect("the switch shows");
        if clean.on {
            s.clone()
        } else {
            (*clean.other).clone()
        }
    }

    fn take_out(session: &mut Session) {
        let reply = back::remove(session, true, &mut |_| {});
        assert!(reply.ok, "{}: {}", reply.title, reply.why);
    }

    #[test]
    fn a_mod_of_the_packs_put_in_by_hand_counts_as_their_own_for_start_clean() {
        need_pack!();
        let _t = turn();
        let pc = theirs("clean-by-hand");
        let session = pc.session();
        put(
            &pc.addon("pak80_dir.vpk"),
            crate::going_back::packs_copy(&session, "pak02_dir.vpk"),
        );
        let s = pc.session().setup("test");
        assert_eq!(s.clean.map(|c| c.on), Some(false), "{}", s.choices);
    }

    #[test]
    fn a_clean_start_writes_what_a_plain_game_gets_to_the_byte() {
        need_pack!();
        let _t = turn();
        for fov in [None, Some(2.2)] {
            let plain = Pc::new("plain-twin");
            let other = theirs("theirs");
            for (pc, clean) in [(&plain, ""), (&other, "on")] {
                let mut session = pc.session();
                let s = session.setup("test");
                let s = if clean.is_empty() { s } else { switched_on(&s) };
                let mut c = choices(&s);
                assert_eq!(c.clean, clean);
                c.fov = fov.unwrap_or(c.fov);
                installed(&mut session, &c);
            }
            assert_eq!(written(&other), written(&plain), "field of view {fov:?}");
        }
    }

    #[test]
    fn keys_video_lines_and_own_mods_stay_and_undo_gives_everything_back() {
        need_pack!();
        let _t = turn();
        let pc = theirs("clean-undo");
        let skin = hero("abrams", 1);
        put(&pc.addon("pak60_dir.vpk"), &skin);
        let keys = pc
            .root
            .join("steam/userdata/1001/1422450/local/cfg/user_keys_0_slot0.vcfg");
        put(&keys, "keys of theirs");
        let before = pc.files();
        let mut session = pc.session();
        let s = session.setup("test");
        assert!(!s.clean.as_ref().unwrap().on, "off with mods of their own");
        let c = with_clean(&s, "on");
        installed(&mut session, &c);
        assert_eq!(std::fs::read(&keys).unwrap(), b"keys of theirs");
        assert_eq!(std::fs::read(pc.addon("pak60_dir.vpk")).unwrap(), skin);
        for (key, value) in VIDEO
            .iter()
            .filter(|(k, _)| k.contains("res") || k.ends_with("ID"))
        {
            let text = std::fs::read_to_string(pc.video()).unwrap();
            assert!(
                text.contains(&format!("\"{key}\"\t\t\"{value}\"")),
                "{key}: {text}"
            );
        }
        assert_eq!(record(&pc)["cleanStart"], json!(true));
        let reply = back::undo(&mut session, &mut |_| {});
        assert!(reply.ok, "{}: {}", reply.title, reply.why);
        assert_eq!(pc.files(), before);
        // a later install still says that the first one started clean
        let c = choices(&switched_on(&session.setup("test")));
        installed(&mut session, &c);
        let s = session.setup("test");
        assert!(s.clean.is_none(), "no switch once the pack is in the game");
        let mut c = choices(&s);
        c.voice = 50;
        installed(&mut session, &c);
        assert_eq!(record(&pc)["cleanStart"], json!(true));
    }

    #[test]
    fn switched_off_it_is_todays_install_and_an_update_never_cleans() {
        need_pack!();
        let _t = turn();
        let (today, off) = (theirs("today"), theirs("off"));
        for (pc, clean) in [(&today, ""), (&off, "off")] {
            let mut session = pc.session();
            let s = session.setup("test");
            let off_setup = match &s.clean {
                Some(c) if c.on => (*c.other).clone(),
                _ => s.clone(),
            };
            let mut c = choices(&off_setup);
            c.clean = clean.into();
            installed(&mut session, &c);
        }
        assert_eq!(written(&off), written(&today));
        let text = std::fs::read_to_string(autoexec(&off)).unwrap();
        assert!(text.contains("xx_their_own 1"), "{text}");
        assert_eq!(record(&off).get("cleanStart"), None);
        // on a PC with the pack, "on" changes nothing
        let after = written(&off);
        let mut session = off.session();
        let s = session.setup("test");
        installed(&mut session, &with_clean(&s, "on"));
        assert_eq!(written(&off), after);
        assert_eq!(record(&off).get("cleanStart"), None);
    }

    #[test]
    fn removing_brings_the_old_autoexec_back_whole() {
        need_pack!();
        let _t = turn();
        for added in ["", "mine_since 1\r\n"] {
            let pc = theirs("clean-remove");
            let mut session = pc.session();
            let c = choices(&switched_on(&session.setup("test")));
            installed(&mut session, &c);
            let text = std::fs::read_to_string(autoexec(&pc)).unwrap();
            put(&autoexec(&pc), format!("{text}{added}"));
            session.reload();
            assert!(back::going_back(&mut session).remove.unwrap().autoexec_back);
            take_out(&mut session);
            let back = std::fs::read_to_string(autoexec(&pc)).unwrap();
            assert_eq!(back, format!("{THEIRS_AUTOEXEC}{added}"));
        }
    }

    #[test]
    fn removing_without_the_old_copy_keeps_only_what_was_added_since() {
        need_pack!();
        let _t = turn();
        let pc = theirs("clean-no-copy");
        let mut session = pc.session();
        let c = choices(&switched_on(&session.setup("test")));
        installed(&mut session, &c);
        let text = std::fs::read_to_string(autoexec(&pc)).unwrap();
        put(&autoexec(&pc), format!("{text}mine_since 1\r\n"));
        // the copy from before the pack is gone
        fn drop_copies(dir: &Path, game: &Path) {
            for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
                let p = e.path();
                if p.is_dir() {
                    drop_copies(&p, game);
                } else if p.file_name().is_some_and(|n| n == "autoexec.cfg") && !p.starts_with(game) {
                    std::fs::remove_file(p).unwrap();
                }
            }
        }
        drop_copies(&pc.root, &pc.root.join("game"));
        session.reload();
        assert!(!back::going_back(&mut session).remove.unwrap().autoexec_back);
        take_out(&mut session);
        assert_eq!(
            std::fs::read_to_string(autoexec(&pc)).unwrap(),
            "mine_since 1\r\n"
        );
    }

    #[test]
    fn the_switch_shows_where_it_makes_a_difference() {
        need_pack!();
        let _t = turn();
        let shown = |pc: &Pc| pc.session().setup("test").clean.map(|c| c.on);
        assert_eq!(shown(&Pc::new("row-plain")), None);
        let pc = theirs("row-theirs");
        let s = pc.session().setup("test");
        assert_eq!(shown(&pc), Some(true));
        assert_eq!(s.choices["clean"], json!("on"));
        let other = s.clean.unwrap().other;
        assert_eq!(
            (other.choices["clean"].clone(), other.clean.is_none()),
            (json!("off"), true)
        );
        // the other way their own values are theirs still
        assert_eq!(other.choices["farz"], json!("keep"));
        assert_eq!(s.choices["farz"], json!("6000"));
        put(&pc.addon("pak60_dir.vpk"), hero("abrams", 1));
        assert_eq!(shown(&pc), Some(false));
        // and not once the pack is in the game
        let mut session = pc.session();
        let c = choices(&session.setup("test"));
        installed(&mut session, &c);
        assert_eq!(shown(&pc), None);
    }
}

// ---- exact values ----

fn draw_distance(m: &mut Value, from: u64, to: u64) {
    m["exact"] = json!([{"id": "farz", "line": "r_farz", "from": from, "to": to, "step": 100, "unit": "",
        "at": {"6000": 6000}, "last": "default"}]);
}

/// A switch with a stretch over its own line, and the two Network rows as they could get one: their second line is
/// one the pack's gameinfo.gi has ("inputs") and one it has not ("enemies").
fn control_stretches(m: &mut Value) {
    m["exact"] = json!([
        {"id": "far", "line": "r_size_cull_threshold", "from": 0.8, "to": 2.4, "step": 0.1,
            "at": {"off": 1.6, "on": 0.8}},
        {"id": "enemies", "line": "cl_clock_buffer_ticks", "from": 0, "to": 31, "step": 1, "unit": "ms",
            "at": {"exact": 0, "normal": 16, "smooth": 31},
            "add": {"line": "cl_clock_recvmargin_desired", "base": 5}},
        {"id": "inputs", "line": "cl_tickpacket_desired_queuelength", "from": 0, "to": 31, "step": 1,
            "unit": "ms", "at": {"fastest": 0, "normal": 16, "safe": 31},
            "add": {"line": "cl_tickpacket_recvmargin_desired", "base": 5}},
    ]);
}

/// The active value of each line in the game's gameinfo.gi, "" where it has none.
fn game_lines<const N: usize>(pc: &Pc, names: [&str; N]) -> [String; N] {
    let text = std::fs::read_to_string(pc.citadel().join("gameinfo.gi")).unwrap();
    let entries = gameinfo::entries(&text);
    names.map(|name| {
        let found = gameinfo::select(&entries, name);
        found.last().map(|e| e.value.clone()).unwrap_or_default()
    })
}

/// No mods, so that an install here copies little.
fn bare(s: &Setup) -> Choices {
    let mut c = choices(s);
    c.mods.values_mut().for_each(|on| *on = false);
    c.low = "off".into();
    c.light = "game".into();
    c
}

/// What the app reads after a game has been given what an install of these picks writes.
fn read_back(pc: &Pc, session: &mut Session, c: &Choices) -> Choices {
    let (_, plan) = session.plan(c).unwrap();
    assert!(plan.log.is_empty(), "{:?}", plan.log);
    put(&pc.citadel().join("gameinfo.gi"), plan.gameinfo);
    session.reload();
    choices(&kept(session.setup("test")))
}

fn logged(session: &Session) -> String {
    let files = std::fs::read_dir(&session.env.backup_root).unwrap().flatten();
    files
        .filter(|f| f.path().is_file())
        .filter_map(|f| std::fs::read_to_string(f.path()).ok())
        .collect()
}

/// Every place of each track comes back from the game as the pick that wrote it.
#[cfg(not(feature = "practice-only"))]
#[test]
fn every_exact_value_is_read_back_as_picked() {
    need_pack!();
    let _turn = turn();
    let pc = Pc::new("exact-places");
    let set = Set::new("exact-places", 1);
    set.manifest(|m| {
        control_stretches(m);
        let far = m["exact"].as_array_mut().unwrap();
        far.push(
            json!({"id": "farz", "line": "r_farz", "from": 6000, "to": 12000, "step": 100,
            "at": {"6000": 6000}, "last": "default"}),
        );
    });
    let mut session = pc.session_with(set.pack());
    let start = bare(&session.setup("test"));
    installed(&mut session, &start);

    let mut c = start.clone();
    for n in (6000..=12000).step_by(100) {
        c.farz = if n == 6000 { "6000".into() } else { format!("={n}") };
        assert_eq!(read_back(&pc, &mut session, &c).farz, c.farz);
        assert_eq!(
            game_lines(&pc, ["r_farz", "r_mapextents"]),
            [n.to_string(), "3500".into()]
        );
    }
    let mut c = start.clone();
    for tenth in 8..=24 {
        let pick = match tenth {
            8 => "on".into(),
            16 => "off".into(),
            _ => format!("={}", f64::from(tenth) / 10.0),
        };
        c.see.insert("far".into(), pick.clone());
        assert_eq!(read_back(&pc, &mut session, &c).see["far"], pick);
    }
    for (row, named) in [
        ("enemies", ["exact", "normal", "smooth"]),
        ("inputs", ["fastest", "normal", "safe"]),
    ] {
        let mut c = start.clone();
        for n in 0..=31 {
            let pick = match [0, 16, 31].iter().position(|at| *at == n) {
                Some(i) => named[i].to_string(),
                None => format!("={n}"),
            };
            c.see.insert(row.into(), pick.clone());
            assert_eq!(read_back(&pc, &mut session, &c).see[row], pick);
        }
    }
}

/// 7500 stays over a restart, a reinstall, a newer pack, a game update and an undo, and goes with a named choice.
#[cfg(not(feature = "practice-only"))]
#[test]
fn an_exact_draw_distance_stays() {
    use dlpack_shell::back;
    need_pack!();
    let _turn = turn();
    let pc = Pc::new("exact-stays");
    let set = measured_pack("exact-stays-a", 1, |m| draw_distance(m, 6000, 12000));
    let mut session = pc.session_with(set.pack());
    let mut c = bare(&session.setup("test"));
    installed(&mut session, &c);
    let gain = |session: &mut Session, c: &Choices| {
        let reply = install(session, c);
        assert!(reply.ok, "{}: {}", reply.title, reply.why);
        *reply.gain.unwrap()
    };

    // between 6000 and the game's own: a quarter of the way, so a quarter of its figure
    c.farz = "=7500".into();
    let g = gain(&mut session, &c);
    assert_eq!(rows(&g), ["settings Draw distance -0.0073"]);
    assert_eq!(game_lines(&pc, ["r_farz", "r_mapextents"]), ["7500", "3500"]);
    let seven = |session: &Session| assert_eq!(choices(&session.setup("test")).farz, "=7500");

    // restart, then the same picks again
    let mut session = pc.session_with(set.pack());
    seven(&session);
    let same = choices(&session.setup("test"));
    let g = gain(&mut session, &same);
    assert_eq!((g.change, rows(&g).len()), (0.0, 0));
    seven(&session);

    let newer = measured_pack("exact-stays-b", 2, |m| draw_distance(m, 6000, 12000));
    let mut session = pc.session_with(newer.pack());
    seven(&session);
    let same = choices(&session.setup("test"));
    installed(&mut session, &same);
    assert_eq!(game_lines(&pc, ["r_farz"]), ["7500"]);

    // a game update takes the line away, the note of the last install has it
    put(&pc.citadel().join("gameinfo.gi"), STOCK_GI);
    session.reload();
    seven(&session);
    let same = choices(&session.setup("test"));
    installed(&mut session, &same);
    assert_eq!(game_lines(&pc, ["r_farz"]), ["7500"]);

    let mut c = choices(&session.setup("test"));
    c.farz = "6000".into();
    let s = installed(&mut session, &c);
    assert_eq!(choices(&s).farz, "6000");
    assert_eq!(game_lines(&pc, ["r_farz"]), ["6000"]);
    let undone = back::undo(&mut session, &mut |_| {});
    assert!(undone.ok, "{}: {}", undone.title, undone.why);
    seven(&session);
    assert_eq!(game_lines(&pc, ["r_farz"]), ["7500"]);

    // a pack that narrows the stretch or drops it: the value is the player's own, and stays
    let seven_in_game = std::fs::read(pc.citadel().join("gameinfo.gi")).unwrap();
    for (tag, narrow) in [("exact-narrow", true), ("exact-gone", false)] {
        let other = measured_pack(tag, 3, |m| {
            if narrow {
                draw_distance(m, 6000, 7000);
            }
        });
        put(&pc.citadel().join("gameinfo.gi"), &seven_in_game);
        let mut session = pc.session_with(other.pack());
        let s = session.setup("test");
        assert_eq!(
            (choices(&s).farz.as_str(), s.yours["farz"].as_str()),
            ("keep", "7500")
        );
        assert_eq!(s.exact.is_null(), !narrow);
        assert_eq!(serde_json::to_value(&s).unwrap().get("exact").is_some(), narrow);
        // a pick from before the pack changed: the recommended one is written, and the log says so
        let mut c = choices(&s);
        c.farz = "=7500".into();
        let (_, plan) = session.plan(&c).unwrap();
        assert_eq!(plan.log.len(), 1, "{:?}", plan.log);
        if narrow {
            installed(&mut session, &c);
            assert_eq!(game_lines(&pc, ["r_farz"]), ["6000"]);
            assert!(logged(&session).contains("farz: 7500 is not on the pack's stretch"));
        }
    }
}

#[cfg(not(feature = "practice-only"))]
#[test]
fn a_distance_off_the_stretch_stays_the_players_own() {
    need_pack!();
    let _turn = turn();
    let pc = Pc::new("exact-own");
    let set = measured_pack("exact-own", 1, |m| draw_distance(m, 6000, 12000));
    let mut session = pc.session_with(set.pack());
    let c = bare(&session.setup("test"));
    installed(&mut session, &c);
    let path = pc.citadel().join("gameinfo.gi");
    let ours = std::fs::read_to_string(&path).unwrap();
    for own in ["4500", "7550", "20000"] {
        put(
            &path,
            ours.replace("r_farz \"6000\"", &format!("r_farz \"{own}\"")),
        );
        session.reload();
        let s = session.setup("test");
        assert_eq!(
            (choices(&s).farz.as_str(), s.yours["farz"].as_str()),
            ("keep", own)
        );
        installed(&mut session, &choices(&s));
        assert_eq!(game_lines(&pc, ["r_farz"]), [own]);
    }
}

/// Small things far away and the Network rows: the nearest position's lines with the number over them.
#[cfg(not(feature = "practice-only"))]
#[test]
fn an_exact_value_of_a_control_is_written_and_stays() {
    need_pack!();
    let _turn = turn();
    let pc = Pc::new("exact-control");
    let set = measured_pack("exact-control", 1, control_stretches);
    let mut session = pc.session_with(set.pack());
    let mut c = bare(&session.setup("test"));
    c.see.insert("far".into(), "off".into());
    installed(&mut session, &c);
    let far = ["r_size_cull_threshold", "r_propsmaxdist"];
    let net = ["cl_clock_buffer_ticks", "cl_clock_recvmargin_desired"];
    assert_eq!(game_lines(&pc, net), ["1", ""]);

    c.see.insert("far".into(), "=1.3".into());
    c.see.insert("enemies".into(), "=24".into());
    let reply = install(&mut session, &c);
    assert!(reply.ok, "{}", reply.why);
    // between the pack's own and the game's: on the straight line, 3/8 of the way
    let gain = reply.gain.unwrap();
    let name = |id: &str| {
        let manifest = manifest_of(&set.pack());
        let controls = manifest["quality"]["controls"].as_array().unwrap();
        let control = controls.iter().find(|x| x["id"] == id).unwrap();
        control["name"].as_str().unwrap().to_string()
    };
    assert_eq!(rows(&gain), [format!("settings {} -0.0225", name("far"))]);
    assert_eq!(game_lines(&pc, far), ["1.3", "600"]);
    assert_eq!(game_lines(&pc, net), ["1", "13"]);

    let stands = |session: &Session, far: &str, enemies: &str| {
        let got = choices(&session.setup("test"));
        assert_eq!(
            (got.see["far"].as_str(), got.see["enemies"].as_str()),
            (far, enemies)
        );
    };
    let mut session = pc.session_with(set.pack());
    stands(&session, "=1.3", "=24");
    put(&pc.citadel().join("gameinfo.gi"), STOCK_GI);
    session.reload();
    stands(&session, "=1.3", "=24");
    let same = choices(&session.setup("test"));
    installed(&mut session, &same);
    assert_eq!(game_lines(&pc, far), ["1.3", "600"]);
    assert_eq!(game_lines(&pc, net), ["1", "13"]);

    // a tie goes to the recommended position; a named number is that position
    let mut c = choices(&session.setup("test"));
    c.see.insert("far".into(), "=1.2".into());
    c.see.insert("enemies".into(), "=16".into());
    let s = installed(&mut session, &c);
    assert_eq!(game_lines(&pc, far), ["1.2", "600"]);
    // the added line is out again
    assert_eq!(game_lines(&pc, net), ["1", ""]);
    assert_eq!(choices(&s).see["enemies"], "normal");

    // off the stretch: the default, and a line in the log
    c.see.insert("far".into(), "=9".into());
    installed(&mut session, &c);
    assert_eq!(game_lines(&pc, far), ["1.6", "600"]);
    assert!(logged(&session).contains("far: 9 is not on the pack's stretch"));
}

/// A player who had the game draw fewer pixels ("render scale" below 100%) keeps that, unless they say otherwise.
#[cfg(not(feature = "practice-only"))]
mod render_scale {
    use super::*;
    use dlpack_shell::back;

    const SCALE: &str = "setting.mat_viewportscale";
    const UPSCALING: &str = "setting.r_citadel_upscaling";

    /// A PC whose video.txt has these lines too.
    fn with_video(tag: &str, lines: &[(&str, &str)]) -> Pc {
        let pc = Pc::new(tag);
        add_video(&pc, lines);
        pc
    }

    fn add_video(pc: &Pc, lines: &[(&str, &str)]) {
        let mut text = std::fs::read_to_string(pc.video()).unwrap();
        let at = text.rfind('}').unwrap();
        for (key, value) in lines {
            text.insert_str(at, &format!("\t\"{key}\"\t\t\"{value}\"\r\n"));
        }
        put(&pc.video(), text);
    }

    fn video(pc: &Pc, key: &str) -> String {
        let text = std::fs::read_to_string(pc.video()).unwrap();
        let values = dlpack_core::video::read(Some(&text));
        values.get(key).unwrap_or_default().to_string()
    }

    fn packs(key: &str) -> String {
        let text = std::fs::read_to_string(pack_dir().join("video.txt")).unwrap();
        let values = dlpack_core::video::read(Some(&text));
        values.get(key).unwrap().to_string()
    }

    fn switched(s: &Setup, on: bool) -> Choices {
        let mut c = choices(s);
        assert_eq!(c.own.insert("scale".into(), on), Some(true), "{}", s.choices);
        c
    }

    #[test]
    fn a_first_install_keeps_it_and_the_upscaler_still_goes_off() {
        need_pack!();
        let _t = turn();
        let pc = with_video("scale-kept", &[(SCALE, "0.600000"), (UPSCALING, "2")]);
        let mut session = pc.session();
        let s = session.setup("test");
        assert_eq!(s.render_scale.as_deref(), Some("0.600000"));
        installed(&mut session, &switched(&s, true));
        assert_eq!(video(&pc, SCALE), "0.600000");
        assert_eq!(video(&pc, UPSCALING), packs(UPSCALING));
    }

    #[test]
    fn switched_off_the_pack_draws_every_pixel_and_undo_gives_the_file_back() {
        need_pack!();
        let _t = turn();
        let pc = with_video("scale-off", &[(SCALE, "0.6")]);
        let before = pc.files();
        let mut session = pc.session();
        let s = session.setup("test");
        installed(&mut session, &switched(&s, false));
        assert_eq!(video(&pc, SCALE), packs(SCALE));
        let reply = back::undo(&mut session, &mut |_| {});
        assert!(reply.ok, "{}: {}", reply.title, reply.why);
        assert_eq!(pc.files(), before);
    }

    #[test]
    fn at_full_scale_or_above_or_with_no_number_there_is_no_row() {
        need_pack!();
        let _t = turn();
        for scale in [Some("1"), Some("1.000000"), Some("1.5"), Some("abc"), None] {
            let pc = Pc::new("scale-none");
            if let Some(v) = scale {
                add_video(&pc, &[(SCALE, v)]);
            }
            let mut session = pc.session();
            let s = session.setup("test");
            assert_eq!(s.render_scale, None, "{scale:?}");
            let c = choices(&s);
            assert_eq!(c.own.get("scale"), None, "{scale:?}");
            installed(&mut session, &c);
            assert_eq!(video(&pc, SCALE), packs(SCALE), "{scale:?}");
        }
        // no video.txt at all
        let pc = Pc::new("scale-no-file");
        std::fs::remove_file(pc.video()).unwrap();
        let s = pc.session().setup("test");
        assert_eq!(s.render_scale, None);
        assert_eq!(choices(&s).own.get("scale"), None);
    }

    #[test]
    fn a_clean_start_shows_the_row_and_keeps_the_scale() {
        need_pack!();
        let _t = turn();
        let pc = with_video("scale-clean", &[(SCALE, "0.6")]);
        // a config from elsewhere, so that the switch "Start clean" shows
        let core = "Game\t\t\t\tcore\r\n";
        let gi = STOCK_GI.replace(core, &format!("{core}\t\t\tGame\t\t\t\tcitadel/addons\r\n"));
        let cap = "\"fps_max\"\t\t\"400\"\r\n";
        let gi = gi.replace(cap, &format!("{cap}\t\t\"r_farz\"\t\t\"9000\"\r\n"));
        put(&pc.citadel().join("gameinfo.gi"), gi);
        let mut session = pc.session();
        let s = session.setup("test");
        let clean = s.clean.clone().expect("the switch shows");
        let on = if clean.on {
            s.clone()
        } else {
            (*clean.other).clone()
        };
        assert_eq!(on.render_scale.as_deref(), Some("0.6"));
        let mut c = switched(&on, true);
        c.clean = "on".into();
        installed(&mut session, &c);
        assert_eq!(video(&pc, SCALE), "0.6");
    }

    #[test]
    fn a_later_install_keeps_it_as_before_and_can_let_it_go() {
        need_pack!();
        let _t = turn();
        let pc = Pc::new("scale-later");
        let mut session = pc.session();
        let c = choices(&session.setup("test"));
        installed(&mut session, &c);
        // turned down in the game's menu since
        pc.set_video(SCALE, "0.6");
        let mut session = pc.session();
        let s = session.setup("test");
        assert_eq!(s.render_scale.as_deref(), Some("0.6"));
        installed(&mut session, &switched(&s, true));
        assert_eq!(video(&pc, SCALE), "0.6");
        // picks that say nothing of it, as kept by an older app: it stays
        let s = session.setup("test");
        let mut c = switched(&s, true);
        c.own.remove("scale");
        installed(&mut session, &c);
        assert_eq!(video(&pc, SCALE), "0.6");
        let s = session.setup("test");
        installed(&mut session, &switched(&s, false));
        assert_eq!(video(&pc, SCALE), packs(SCALE));
        assert_eq!(session.setup("test").render_scale, None);
    }
}

/// Hero icons on the minimap: two lines of the game's own setting in the pack's block, only while a size is picked.
#[cfg(not(feature = "practice-only"))]
mod hero_icons {
    use super::*;
    use dlpack_shell::back;

    const THEIRS: &str =
        "mine 1\r\ncitadel_minimap_player_width 5.5\r\ncitadel_minimap_local_player_width 11\r\n";

    fn autoexec(pc: &Pc) -> String {
        std::fs::read_to_string(pc.citadel().join("cfg/autoexec.cfg")).unwrap_or_default()
    }

    fn lines(text: &str) -> Vec<&str> {
        text.lines()
            .filter(|l| l.starts_with("citadel_minimap"))
            .collect()
    }

    fn pick(s: &Setup, icons: &str) -> Choices {
        let mut c = choices(s);
        c.heroicons = icons.into();
        c
    }

    #[test]
    fn nothing_is_written_until_a_size_is_picked_and_nothing_stays_after() {
        need_pack!();
        let _t = turn();
        let pc = Pc::new("icons");
        let mut session = pc.session();
        let s = session.setup("test");
        assert_eq!(s.choices["heroicons"], json!("game"));
        let s = installed(&mut session, &choices(&s));
        assert!(!autoexec(&pc).contains("citadel_minimap"), "{}", autoexec(&pc));

        let s = installed(&mut session, &pick(&s, "small"));
        assert_eq!(s.choices["heroicons"], json!("small"));
        assert_eq!(
            lines(&autoexec(&pc)),
            [
                "citadel_minimap_player_width 5.5",
                "citadel_minimap_local_player_width 10"
            ]
        );
        // a pack that came in meanwhile keeps the pick
        let newer = newer_pack("icons-newer");
        let mut session = pc.session_with(newer.pack());
        let s = session.setup("test");
        assert_eq!(s.choices["heroicons"], json!("small"), "after an update");
        let s = installed(&mut session, &choices(&s));
        assert_eq!(lines(&autoexec(&pc)).len(), 2);

        let s = installed(&mut session, &pick(&s, "large"));
        assert_eq!(
            lines(&autoexec(&pc)),
            [
                "citadel_minimap_player_width 9",
                "citadel_minimap_local_player_width 14"
            ]
        );
        // an app from before says nothing of the row: it stays
        let s = installed(&mut session, &pick(&s, ""));
        assert_eq!(s.choices["heroicons"], json!("large"));
        let s = installed(&mut session, &pick(&s, "game"));
        assert_eq!(s.choices["heroicons"], json!("game"));
        assert!(!autoexec(&pc).contains("citadel_minimap"), "{}", autoexec(&pc));
    }

    #[test]
    fn the_players_own_sizes_are_there_after_back_undo_and_remove() {
        need_pack!();
        let _t = turn();
        let pc = Pc::new("icons-own");
        put(&pc.citadel().join("cfg/autoexec.cfg"), THEIRS);
        let mut session = pc.session();
        let s = kept(session.setup("test"));
        assert_eq!(s.choices["heroicons"], json!("game"));
        let s = installed(&mut session, &choices(&s));
        let without = autoexec(&pc);
        assert_eq!(lines(&without), lines(THEIRS));

        let s = installed(&mut session, &pick(&s, "small"));
        assert_eq!(
            lines(&autoexec(&pc)).len(),
            2,
            "only the pack's: {}",
            autoexec(&pc)
        );
        let s = installed(&mut session, &pick(&s, "game"));
        assert_eq!(autoexec(&pc), without);

        installed(&mut session, &pick(&s, "large"));
        let reply = back::undo(&mut session, &mut |_| {});
        assert!(reply.ok, "{}", reply.why);
        assert_eq!(autoexec(&pc), without, "undo");

        let s = session.setup("test");
        installed(&mut session, &pick(&s, "small"));
        let reply = back::remove(&mut session, true, &mut |_| {});
        assert!(reply.ok, "{}", reply.why);
        assert_eq!(autoexec(&pc), THEIRS, "remove everything");
    }
}

#[test]
fn a_field_of_view_picked_over_the_players_own_is_written() {
    need_pack!();
    let _turn = turn();
    let pc = Pc::new("picked-ratio");
    let own = STOCK_GI.replace("\t\t\"fps_max\"", "\t\tr_aspectratio \"1.9\"\r\n\t\t\"fps_max\"");
    put(&pc.citadel().join("gameinfo.gi"), own);
    let mut session = pc.session();
    let mut c = choices(&kept(session.setup("test")));
    assert_eq!(c.fov, 1.9);
    c.fov = 2.2;
    installed(&mut session, &c);
    let text = std::fs::read_to_string(pc.citadel().join("gameinfo.gi")).unwrap();
    let ratio = "r_aspectratio".to_string();
    let got = gameinfo::values(Some(&text), std::slice::from_ref(&ratio));
    assert_eq!(got.get(&ratio).map(String::as_str), Some("2.2"));
}

#[cfg(not(feature = "practice-only"))]
#[path = "session/less.rs"]
mod less;

/// Saved picks can come from another PC, as a share code brings them: "yours" means nothing where this PC has no
/// value of its own, and a position the pack does not have is left alone.
#[test]
fn a_saved_graphics_pick_that_does_not_fit_this_pc_is_left_alone() {
    need_pack!();
    let _turn = turn();
    // the Filtering control as the pack has it: the position it starts at, and one more
    let manifest = manifest_of(&pack_dir());
    let start = control(&manifest, "filter")["default"].as_str().unwrap();
    let positions = control(&manifest, "filter")["positions"].as_array().unwrap();
    let other = positions
        .iter()
        .filter_map(|p| p["id"].as_str())
        .find(|id| *id != start)
        .unwrap();
    let taken = |pc: &Pc, filter: &str| {
        let session = pc.session();
        let mut c = choices(&kept(session.setup("test")));
        c.filter = filter.into();
        let (window, _) = session.plan(&c).unwrap();
        window.quality.get("filter").cloned()
    };
    let without = Pc::new("foreign-picks");
    assert_eq!(taken(&without, "yours").as_deref(), Some(start));
    assert_eq!(taken(&without, "nonsense").as_deref(), Some(start));
    assert_eq!(taken(&without, other).as_deref(), Some(other));

    // a config of another maker's, which loads its mods and sets a filtering of its own, on a PC an earlier
    // install knows
    let with = Pc::new("own-filter");
    // a value of its own: one that none of the pack's positions writes
    let value = (1u32..)
        .map(|n| n.to_string())
        .find(|v| {
            positions
                .iter()
                .all(|p| p["gameinfo"]["r_texturefilteringquality"] != v.as_str())
        })
        .unwrap();
    let own = STOCK_GI
        .replace(
            "\t\t\tGame\t\t\t\tcitadel\r\n",
            "\t\t\tGame\tcitadel/addons\r\n\t\t\tGame\t\t\t\tcitadel\r\n",
        )
        .replace(
            "\t\t\"fps_max\"",
            &format!("\t\tr_texturefilteringquality \"{value}\"\r\n\t\t\"fps_max\""),
        );
    put(&with.citadel().join("gameinfo.gi"), own);
    let noted = json!({ "graphics": { "textures": control(&manifest, "textures")["default"] } });
    put(
        &with.citadel().join("deadlockpack_install.json"),
        noted.to_string(),
    );
    assert_eq!(taken(&with, "yours").as_deref(), Some("yours"));
    assert_eq!(taken(&with, "nonsense").as_deref(), Some("yours"));
}

#[test]
fn a_config_of_the_players_own_keeps_its_frame_rate_cap() {
    need_pack!();
    let _turn = turn();
    let pc = Pc::new("own-cap");
    // another maker's config: it loads its mods and caps the game at 144
    let addons = "\t\t\tGame\tcitadel/addons\r\n\t\t\tGame\t\t\t\tcitadel\r\n";
    let own = STOCK_GI
        .replace("\t\t\tGame\t\t\t\tcitadel\r\n", addons)
        .replace("\"400\"", "\"144\"");
    put(&pc.citadel().join("gameinfo.gi"), own);
    let session = pc.session();
    let (_, plan) = session.plan(&choices(&kept(session.setup("test")))).unwrap();
    let entries = gameinfo::entries(&plan.gameinfo);
    let cap = gameinfo::select(&entries, "fps_max")
        .last()
        .map(|e| e.value.clone());
    assert_eq!(cap.as_deref(), Some("144"));
    let said = &plan.summary;
    assert!(
        said.contains(&"Your settings: 1 of 1 kept as yours".to_string()),
        "{said:?}"
    );
}

#[test]
fn a_pc_without_video_txt_gets_the_packs_version_line() {
    need_pack!();
    let _turn = turn();
    let pc = Pc::new("no-video");
    std::fs::remove_file(pc.video()).unwrap();
    let session = pc.session();
    let (_, plan) = session.plan(&choices(&session.setup("test"))).unwrap();
    let version = |text: &str| {
        dlpack_core::video::read(Some(text))
            .get("Version")
            .map(str::to_string)
    };
    let packs = std::fs::read_to_string(pack_dir().join("video.txt")).unwrap();
    assert!(version(&packs).is_some());
    assert_eq!(version(&plan.video), version(&packs));
}

#[test]
fn a_typed_resolution_is_taken_only_with_both_sides() {
    need_pack!();
    let _turn = turn();
    let pc = Pc::new("typed-size");
    let session = pc.session();
    let plain = choices(&kept(session.setup("test")));
    let written = |width: &str, height: &str| {
        let mut c = plain.clone();
        (c.res, c.cw, c.ch) = ("custom".into(), width.into(), height.into());
        let (_, plan) = session.plan(&c).unwrap();
        // a size that is not taken is no error either: the choice stays as it was
        assert_eq!(plan.errors, [""; 0], "{width} x {height}");
        let size = |key: &str| {
            let line = plan
                .video
                .lines()
                .find(|l| l.contains(&format!("\"{key}\"")))
                .unwrap();
            line.split('"').nth(3).unwrap().to_string()
        };
        (size("setting.defaultres"), size("setting.defaultresheight"))
    };
    let pair = |w: &str, h: &str| (w.to_string(), h.to_string());
    let as_picked = written("", "");
    assert_eq!(written("1600", "900"), pair("1600", "900"));
    for (width, height) in [("1600", ""), ("", "900"), ("1600", "9oo"), ("160000", "900")] {
        assert_eq!(written(width, height), as_picked, "{width} x {height}");
    }
}

/// The finished screen is the player's record of what went in: every line says the pick it stands for.
#[test]
fn the_finished_screen_says_what_was_picked() {
    need_pack!();
    let _turn = turn();
    // what the screen takes from the pack is read from it: a later pack brings other mods, defaults and figures
    let manifest = manifest_of(&pack_dir());
    let mods = manifest["mods"].as_array().unwrap();
    let with_key = |key: &str| mods.iter().find(|m| !m[key].is_null()).unwrap();
    let text = |m: &Value, key: &str| m[key].as_str().unwrap().to_string();
    let (flash, outline) = (with_key("flashVariants"), with_key("widthVariants"));
    let (flash_name, flash_file) = (text(flash, "name"), text(flash, "file"));
    let outline_name = text(outline, "name");
    let lighting_file = text(with_key("lighting"), "file");
    // the voice mod and the map's mods have buttons of their own, not a tick
    let ticks: Vec<String> = mods
        .iter()
        .filter(|m| !matches!(m["group"].as_str(), Some("voice" | "map")))
        .map(|m| text(m, "name"))
        .collect();
    let gameinfo = std::fs::read_to_string(pack_dir().join("gameinfo.gi")).unwrap();
    let keys = ["thread_pool_option", "r_farz", "r_mapextents"].map(String::from);
    let packs = gameinfo::values(Some(&gameinfo), &keys);
    let [tp, farz, extents] = keys.map(|k| packs.get(&k).unwrap().clone());
    // a number none of the pack's mods has
    let free = (30..100)
        .map(|n| format!("pak{n}_dir.vpk"))
        .find(|f| mods.iter().all(|m| m["file"] != f.as_str()))
        .unwrap();

    let pc = Pc::new("finished");
    put(&pc.addon(&free), hero("wraith", 1));
    put(&pc.addon(&flash_file), hero("haze", 1)); // the number of a mod that goes in: it has to move
    let mut session = pc.session();
    let mut plain = choices(&kept(session.setup("test")));
    // two mods are ticked, so the count on the screen is neither the pack's whole list nor its defaults
    for name in &ticks {
        let ticked = *name == flash_name || *name == outline_name;
        plain.mods.insert(name.clone(), ticked);
    }
    give_cpu(
        &mut session,
        Some(("AuthenticAMD", "AMD Ryzen 7 5800X3D 8-Core Processor")),
    );
    let said = |pick: &dyn Fn(&mut Choices)| {
        let mut c = plain.clone();
        c.res = "keep".into();
        pick(&mut c);
        session.plan(&c).unwrap().1.summary
    };
    let lines = |said: &[String], of: &[&str]| -> Vec<String> {
        let wanted = |line: &&String| of.iter().any(|start| line.starts_with(start));
        said.iter().filter(wanted).cloned().collect()
    };

    let one = said(&|c| {
        (c.res, c.cw, c.ch) = ("custom".into(), "1600".into(), "900".into());
        c.fov = 2.07;
        c.cpu = "0".into();
        c.farz = "default".into();
        (c.bind, c.heroicons, c.voice) = ("on".into(), "small".into(), 50);
        (c.low, c.snow, c.light) = ("on".into(), "off".into(), "brighter".into());
        (c.hide, c.flash, c.thick) = ("off".into(), "classic".into(), "2".into());
    });
    let not_graphics = |line: &&String| !line.starts_with("Graphics:") && !line.starts_with("Your settings:");
    let screen = [
        format!("Mods: 2 of {} from the pack", ticks.len()),
        "Your own mods: 2 of 2 kept, 1 renamed to a free number".into(),
        "Resolution: 1600 x 900  (was: 3840 x 2160)".into(),
        "Refresh rate: 144000 / 1001  (kept)".into(),
        "FOV (r_aspectratio): 2.07  (custom; was: not set)".into(),
        "Display mode: full screen, 4:3 stretched (fixed by the pack)".into(),
        format!("thread_pool_option: 0  (picked by you; pack: {tp})"),
        format!("r_farz: game default, line switched off  (recommended: {farz}; was: not set)"),
        format!("r_mapextents: game default, line switched off  (recommended: {extents}; was: not set)"),
        "Mouse wheel down: instant air dash + bhop".into(),
        "Hero icons on the minimap: smaller".into(),
        "Voice lines: 50%  (voice lines mod, pak28)".into(),
        "Low detail map: on".into(),
        "Snow: off  (Low detail map hides all snow, for FPS)".into(),
        format!("Lighting: Brighter  (CompLock's lighting mod, {lighting_file})"),
        "Hideout fix: off".into(),
        "Headshot flash: classic  (the game's orange burst at the hit spot, half size)".into(),
        "Outline width: 2x".into(),
    ];
    assert_eq!(
        one.iter().filter(not_graphics).collect::<Vec<_>>(),
        screen.iter().collect::<Vec<_>>()
    );

    let two = said(&|c| {
        c.cpu = "auto".into();
        (c.bind, c.heroicons, c.voice) = ("off".into(), "large".into(), 100);
        (c.low, c.snow, c.light) = ("on".into(), "falling".into(), "game".into());
        (c.hide, c.flash, c.thick) = ("on".into(), "full".into(), "1".into());
        c.mods.insert(outline_name.clone(), false);
    });
    let of = [
        "Resolution:",
        "thread_pool",
        "Mouse",
        "Hero",
        "Voice",
        "Low detail",
        "Snow",
        "Lighting",
        "Hideout",
        "Headshot",
        "Outline",
    ];
    assert_eq!(
        lines(&two, &of),
        [
            "Resolution: 3840 x 2160  (kept)",
            "thread_pool_option: 4 for this PC's AMD Ryzen 7 5800X3D 8-Core Processor",
            "Hero icons on the minimap: larger",
            "Voice lines: 100%  (Valve's own volumes)",
            "Low detail map: on",
            "Snow: ground + falling  (plain ground snow, the game's falling snow)",
            "Lighting: the game's own",
            "Hideout fix: on",
            "Headshot flash: full body  (yellow flash on the whole enemy for 0.3 s)",
            &format!("Outline width: not installed  ({outline_name} is not ticked)"),
        ]
    );

    let of = ["Low detail", "Snow", "Headshot"];
    let three = said(&|c| {
        (c.low, c.snow) = ("on".into(), "ground".into());
        c.mods.insert(flash_name.clone(), false);
    });
    assert_eq!(
        lines(&three, &of),
        [
            "Low detail map: on",
            "Snow: ground  (plain ground snow, no falling snow)",
            &format!("Headshot flash: not installed  ({flash_name} is not ticked)"),
        ]
    );
    let four = said(&|c| c.low = "off".into());
    assert_eq!(
        lines(&four, &of[..2]),
        [
            "Low detail map: off  (the game's own textures)",
            "Snow: the game's own  (Low detail map not installed)",
        ]
    );
    // the one that would be renamed stays behind, so none is. The game's file is Valve's own: its cap is not kept
    let skins = session.setup("test").skins;
    let moved = flash_file.trim_end_matches("_dir.vpk");
    let renamed = &skins.iter().find(|k| k.file == moved).unwrap().name;
    let five = said(&|c| {
        c.skins.insert(renamed.clone(), false);
    });
    assert_eq!(
        lines(&five, &["Your own mods", "Your settings"]),
        [
            "Your own mods: 1 of 2 kept",
            "Your settings: 0 of 1 kept as yours"
        ]
    );
}
