//! What the player is told when something goes wrong. Every reason here comes from the function that makes it, in an
//! install, a download or an update that really fails, so a reason that is worded differently one day fails here.
mod common;
use common::server::{Server, sha, temp};
use dlpack_core::download::{Downloader, HttpDownloader, Response};
use dlpack_core::install::{self, Outcome, explain};
use dlpack_core::maps::{self, map_signature};
use dlpack_core::{addons, vpk};
use dlpack_shell::back;
use dlpack_shell::fetch::{self, Fetch};
use dlpack_shell::run::{self, Reply};
use dlpack_shell::setup::{Choices, MARKER, Options, Session};
use dlpack_shell::trouble::{self, Fault, Places, fault_of};
use dlpack_shell::update::{self, Store, SwapError, Update};
use dlpack_shell::{Mods, details};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::io::{self, Cursor, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

static ONE: Mutex<()> = Mutex::new(());

fn turn() -> MutexGuard<'static, ()> {
    ONE.lock().unwrap_or_else(|p| p.into_inner())
}

fn put(path: &Path, bytes: impl AsRef<[u8]>) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, bytes).unwrap();
}

const GI: &str = "\"GameInfo\"\r\n{\r\n\tFileSystem\r\n\t{\r\n\t\tSearchPaths\r\n\t\t{\r\n\t\t\tGame citadel/addons\r\n\t\t\tGame citadel\r\n\t\t}\r\n\t}\r\n\tConVars\r\n\t{\r\n\t}\r\n}\r\n";
const VIDEO: &str = "\"video.cfg\"\r\n{\r\n\t\"setting.defaultres\"\t\t\"1920\"\r\n\t\"setting.defaultresheight\"\t\t\"1080\"\r\n}\r\n";
const VALVE: &[u8] = b"the map as Valve has it";
const SOL: &[u8] = b"the map as Sol has it";

/// A mod file with nothing in it.
fn empty_vpk() -> Vec<u8> {
    [0x55aa_1234u32, 1, 1]
        .iter()
        .flat_map(|n| n.to_le_bytes())
        .chain([0])
        .collect()
}

/// How the library tells one map file from another: its MD5 and its size.
fn signature(bytes: &[u8]) -> String {
    let dir = temp("signature");
    std::fs::write(dir.join("x"), bytes).unwrap();
    let signature = map_signature(&dir.join("x")).unwrap();
    let _ = std::fs::remove_dir_all(dir);
    signature
}

fn md5(bytes: &[u8]) -> String {
    signature(bytes).split('_').next().unwrap().to_uppercase()
}

/// Project Sol's release, as far as the app looks into it.
fn sol_zip(map: &[u8], build: &str) -> Vec<u8> {
    let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let plain = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    w.start_file("Sol/files/m.vpk", plain).unwrap();
    w.write_all(map).unwrap();
    w.start_file("Sol/files/info.json", plain).unwrap();
    write!(w, "{}", json!({"build_name": build, "md5": md5(SOL)})).unwrap();
    w.finish().unwrap().into_inner()
}

/// A pack with one mod and Project Sol.
fn small_pack() -> BTreeMap<String, Vec<u8>> {
    let manifest = json!({
        "title": "t", "version": "9.1.0 (23 Dec)",
        "mods": [{"file": "pak01_dir.vpk", "name": "One", "default": true}],
        "sol": {"version": "1.2", "build": "Update 1.2", "zipName": "Project.Sol.zip",
            "zipBytes": sol_zip(SOL, "Update 1.2").len(), "url": "https://example.org/sol.zip",
            "maps": [{"id": "dl_midtown", "name": "Midtown", "zipPath": "Sol/files/m.vpk",
                "buildInfo": "Sol/files/info.json", "md5": md5(SOL), "bytes": SOL.len(),
                "signature": signature(VALVE)}],
            "colors": [{"id": "today", "name": "Today"}]},
    });
    BTreeMap::from([
        ("manifest.json".into(), manifest.to_string().into_bytes()),
        ("CHANGELOG.txt".into(), b"9.1.0 (23 Dec)\n- New.\n".to_vec()),
        ("gameinfo.gi".into(), GI.as_bytes().to_vec()),
        ("video.txt".into(), VIDEO.as_bytes().to_vec()),
        ("autoexec.cfg".into(), b"// pack\r\n".to_vec()),
        ("addons/pak01_dir.vpk".into(), empty_vpk()),
    ])
}

struct Pc {
    root: PathBuf,
}

impl Drop for Pc {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

impl Pc {
    fn new(tag: &str) -> Pc {
        let root = temp(tag);
        put(&root.join(MARKER), "");
        let pc = Pc { root };
        put(&pc.citadel("gameinfo.gi"), GI.replace("citadel/addons", "core"));
        put(&pc.citadel("maps/dl_midtown.vpk"), VALVE);
        for dir in ["cfg", "addons"] {
            std::fs::create_dir_all(pc.citadel(dir)).unwrap();
        }
        put(&pc.video(), VIDEO);
        for (name, bytes) in small_pack() {
            put(&pc.pack().join(name), bytes);
        }
        pc
    }
    fn pack(&self) -> PathBuf {
        self.root.join("the pack")
    }
    fn citadel(&self, name: &str) -> PathBuf {
        self.root.join("game/game/citadel").join(name)
    }
    fn video(&self) -> PathBuf {
        self.root.join("steam/userdata/1001/1422450/local/cfg/video.txt")
    }
    fn options(&self) -> Options {
        Options {
            sandbox: Some(self.root.clone()),
            ..Options::default()
        }
    }
    fn session(&self) -> Session {
        Session::new(self.options(), self.pack()).unwrap()
    }
    fn log(&self) -> String {
        std::fs::read_to_string(self.root.join("backup/install-log.txt")).unwrap_or_default()
    }
}

fn picks(session: &Session, light: &str) -> Choices {
    let mut c: Choices = serde_json::from_value(session.setup("test").choices).unwrap();
    c.light = light.into();
    c.solv = "1.2".into();
    c.solc = "today".into();
    c.low = "off".into();
    c
}

fn install_with(session: &mut Session, light: &str) -> Reply {
    let c = picks(session, light);
    run::install(session, &c, &mut |_| {})
}

/// Every sentence is whole, short enough for three lines and without anything only the details need.
fn readable(text: &str) {
    // a file's name may be the first word
    let first = text.split(' ').next().unwrap_or_default();
    let starts = first.contains('.') || first.starts_with(|c: char| !c.is_lowercase());
    assert!(text.ends_with('.') && starts, "{text:?}");
    assert!(
        text.chars().count() <= 175,
        "{} long: {text}",
        text.chars().count()
    );
    for not in ["/", "\\", "os error", "!", "Install", "bundle", "\n", "  "] {
        assert!(!text.contains(not), "{not:?} in {text}");
    }
}

/// An install that ends without a change: the sentence, and the reason that is kept for the details.
#[track_caller]
fn fails(reply: &Reply, says: &str) -> String {
    assert!(!reply.ok && !reply.why.is_empty(), "{reply:?}");
    readable(&reply.why);
    assert_eq!(
        (
            reply.title.as_str(),
            reply.why.as_str(),
            reply.ok,
            reply.fault,
            reply.mixed
        ),
        ("Nothing was changed", says, false, true, false)
    );
    trouble::reason(&format!("{}. {}", reply.title, reply.why)).expect("a reason")
}

#[test]
fn a_backup_folder_that_cannot_be_written_says_what_may_block_it() {
    let _turn = turn();
    let pc = Pc::new("backup");
    // a file where the folder should be: the permission bits don't stop a test that runs as root
    put(&pc.root.join("backup"), "");
    let reply = install_with(&mut pc.session(), "game");
    let raw = fails(
        &reply,
        "The app could not write to its backup folder. Windows' ransomware protection or OneDrive may be blocking it. Allow the app there, then try again.",
    );
    assert!(raw.contains("os error") && raw.contains("backup"), "{raw}");
    assert!(reply.nolog, "there can be no log");
    // the codes such a folder really answers with, 2 is what the ransomware protection makes of a new file
    let at = Places {
        backup: Some(r"A:\People\Ann\Documents\DeadlockPack backup".into()),
        ..Places::default()
    };
    for code in if cfg!(windows) { [5, 2, 3] } else { [13, 2, 20] } {
        let raw = explain(
            Path::new(r"A:\People\Ann\Documents\DeadlockPack backup\2026-12-24_10-00-00"),
            io::Error::from_raw_os_error(code),
        );
        assert_eq!(trouble::say(&raw, &at), reply.why, "{raw}");
    }
}

#[test]
fn a_file_that_cannot_be_written_is_named_and_everything_is_put_back() {
    let _turn = turn();
    let pc = Pc::new("denied");
    // a folder in the place of a file is refused in the words for a file without access
    std::fs::create_dir_all(pc.citadel("cfg/autoexec.cfg")).unwrap();
    let reply = install_with(&mut pc.session(), "game");
    let raw = fails(
        &reply,
        "Windows did not let the app open autoexec.cfg in the game folder. Close Deadlock and Steam, then try again. If that does not help, restart the PC.",
    );
    let path = pc.citadel("cfg/autoexec.cfg");
    assert!(
        raw.starts_with("Access to the path '") && raw.ends_with("autoexec.cfg' is denied."),
        "{raw}"
    );
    assert!(!reply.nolog);
    let log = pc.log();
    assert!(
        log.contains("Install started. App ") && log.contains(", pack 9.1.0, in the game: none"),
        "{log}"
    );
    assert!(
        log.contains("Failed: True. Restored: True.") && log.contains(&raw),
        "{log}"
    );
    assert!(path.is_dir());
}

#[test]
fn a_file_in_the_place_of_the_addons_folder() {
    let _turn = turn();
    let pc = Pc::new("way");
    std::fs::remove_dir(pc.citadel("addons")).unwrap();
    put(&pc.citadel("addons"), "");
    let reply = install_with(&mut pc.session(), "game");
    readable(&reply.why);
    // Windows says only that there is no such folder
    let says = if cfg!(windows) {
        "is gone now. Steam may be updating Deadlock."
    } else {
        "in the way in the game folder"
    };
    assert!(reply.fault && reply.why.contains(says), "{}", reply.why);
}

#[test]
fn what_could_not_be_put_back_leads_to_the_backup() {
    let raw = "Error: x\nNot restored: y";
    let text = trouble::mixed(raw, Some(Path::new("/srv/ann/backup/2026-12-24_10-00-00")));
    readable(&text);
    assert_eq!(
        text,
        "Some of your game's files are changed now. Close Deadlock and Steam, open the backup folder 2026-12-24_10-00-00 and follow HOW TO RESTORE.txt."
    );
    assert_eq!(trouble::reason(&text).as_deref(), Some(raw));
    let reply = run::broke_off("task 3 panicked");
    readable(&reply.why);
    assert!(reply.fault && reply.mixed && reply.title == "The install stopped early");
    for text in [
        trouble::mixed(raw, None),
        trouble::halfway(raw),
        trouble::back_broke_off(raw, true),
        trouble::back_broke_off(raw, false),
        trouble::clean_broke_off(raw),
        trouble::no_steam_check(raw),
    ] {
        readable(&text);
        assert_eq!(trouble::reason(&text).as_deref(), Some(raw));
    }
    readable(&trouble::not_as_written(
        Path::new("/x/addons/pak01_dir.vpk"),
        "Check failed: y",
    ));
}

#[test]
fn a_pack_with_a_missing_file_is_not_installed() {
    let _turn = turn();
    let pc = Pc::new("missing");
    let mut session = pc.session();
    std::fs::remove_file(pc.pack().join("addons/pak01_dir.vpk")).unwrap();
    std::fs::remove_file(pc.pack().join("video.txt")).unwrap();
    let reply = install_with(&mut session, "game");
    let raw = fails(
        &reply,
        "The pack on this PC is missing video.txt. Close the app and open it again. If that does not help, wait for a newer pack.",
    );
    assert_eq!(
        raw,
        "pack\\video.txt is missing from the bundle.\npack\\addons\\pak01_dir.vpk is missing from the bundle."
    );
    // the library does not log a plan it refuses: the app does
    for line in raw.lines() {
        assert!(
            pc.log().contains(&format!("  Not installed: {line}")),
            "{}",
            pc.log()
        );
    }
}

/// `body` for every request, and no waiting between the tries.
struct Gives(Result<Vec<u8>, String>);

impl Downloader for Gives {
    fn get(&self, _: &str, _: u64) -> Result<Response<'_>, String> {
        let body = Box::new(Cursor::new(self.0.clone()?));
        Ok(Response { partial: false, body })
    }
    fn pause(&self, _: Duration) {}
}

/// The library's own reason for not installing Project Sol.
fn sol_reason(session: &Session, net: &dyn Downloader) -> String {
    let (_, plan) = session.plan(&picks(session, "sol")).unwrap();
    let options = install::Options {
        downloader: net,
        game_running: &|| false,
        log_path: None,
    };
    let manifest = &session.pack.manifest;
    let ctx = session.ctx.as_ref().unwrap();
    match install::install(ctx, manifest, &plan, &session.env, &options, &mut |_| {}) {
        Outcome::Refused(errors) => errors.join("\n"),
        Outcome::Stopped(s) => s.body,
        Outcome::Finished(f) => f.error.unwrap_or_default(),
    }
}

#[test]
fn project_sol_that_does_not_come_says_why() {
    let _turn = turn();
    let pc = Pc::new("sol");
    let session = pc.session();
    let at = Places::of(&session);
    let says = |raw: &str, text: &str| {
        readable(text);
        assert_eq!(trouble::say(raw, &at), text, "{raw}");
        assert_eq!(trouble::reason(text).as_deref(), Some(raw));
    };
    // a real server and a port nobody listens on
    let server = Server::new();
    struct At<'a>(&'a str);
    impl Downloader for At<'_> {
        fn get(&self, _: &str, from: u64) -> Result<Response<'_>, String> {
            HttpDownloader.get(self.0, from)
        }
        fn pause(&self, _: Duration) {}
    }
    let raw = sol_reason(&session, &At(&format!("{}sol.zip", server.base)));
    says(
        &raw,
        "GitHub did not hand out Project Sol (error 404). Try again later, or pick another lighting.",
    );
    // port 1: a port that was free a moment ago may be another test's server by now
    let raw = sol_reason(&session, &At("http://127.0.0.1:1/sol.zip"));
    says(
        &raw,
        "GitHub could not be reached for the Project Sol download. Check your connection and try again, or pick another lighting.",
    );
    // cut off, without any error: the script's way
    let raw = sol_reason(&session, &Gives(Ok(b"PK".to_vec())));
    assert!(raw.starts_with("Project Sol could not be downloaded ("), "{raw}");
    says(
        &raw,
        "The Project Sol download broke off. Try again and it carries on where it stopped, or pick another lighting.",
    );
    let part = pc.root.join("sol-cache/Project.Sol.zip.part");
    std::fs::remove_file(&part).unwrap();
    // the right size, but not Sol
    let size = sol_zip(SOL, "Update 1.2").len();
    let raw = sol_reason(&session, &Gives(Ok(vec![7; size])));
    says(
        &raw,
        "Project Sol on GitHub is not what this pack was made for. Pick another lighting until there is a newer pack.",
    );
    // a folder where the download should go
    std::fs::create_dir_all(&part).unwrap();
    let raw = sol_reason(&session, &Gives(Ok(sol_zip(SOL, "Update 1.2"))));
    assert!(raw.contains("Access to the path"), "{raw}");
    says(
        &raw,
        "Windows did not let the app save its downloads. An antivirus program may be blocking it. Allow the app there, then try again.",
    );
    std::fs::remove_dir_all(pc.root.join("sol-cache")).unwrap();
    put(&pc.root.join("sol-cache"), "");
    let raw = sol_reason(&session, &Gives(Err("not asked".into())));
    assert!(
        raw.starts_with("No folder could be written for the Project Sol download"),
        "{raw}"
    );
    says(
        &raw,
        "Windows did not let the app save the Project Sol download. An antivirus program may be blocking it. Allow the app there, or pick another lighting.",
    );
}

#[test]
fn a_damaged_project_sol_is_thrown_away_or_not_touched() {
    let _turn = turn();
    let pc = Pc::new("sol-damaged");
    let mut session = pc.session();
    // the build and the size are right, the map inside is not
    let mut other = SOL.to_vec();
    other[0] ^= 1;
    put(
        &pc.root.join("sol-cache/Project.Sol.zip"),
        sol_zip(&other, "Update 1.2"),
    );
    let reply = install_with(&mut session, "sol");
    let raw = fails(
        &reply,
        "The Project Sol download was damaged, so it was thrown away. Try again and the app downloads it anew.",
    );
    assert!(raw.contains("map in the download is damaged"), "{raw}");

    // Sol's map is in the game, but not as Sol made it, and other colours are to go into it
    let mut pack: Value = serde_json::from_slice(&small_pack()["manifest.json"]).unwrap();
    pack["sol"]["colors"][0]["file"] = json!("maps/today.vpk");
    put(&pc.pack().join("manifest.json"), pack.to_string());
    put(&pc.pack().join("maps/today.vpk"), empty_vpk());
    put(&pc.citadel("addons/maps/dl_midtown.vpk"), &other);
    let reply = install_with(&mut pc.session(), "sol");
    let raw = fails(
        &reply,
        "Something else has changed the Project Sol map in your game. Pick another lighting and install, then pick Project Sol again.",
    );
    assert!(
        raw.contains("already installed is not Sol's own file any more"),
        "{raw}"
    );

    // Sol can't be picked while its maps don't fit the game's, so the library is asked itself
    let _ = std::fs::remove_file(pc.citadel("addons/maps/dl_midtown.vpk"));
    let session = pc.session();
    let refused = |text: &str| {
        let addons = pc.citadel("addons");
        let state = maps::map_state(&pc.citadel(""), &addons, &session.pack.manifest).unwrap();
        let plan = maps::map_plan(
            Some(&state),
            &session.pack.manifest,
            &pc.pack(),
            &[],
            "sol",
            false,
            "today",
        );
        assert_eq!(trouble::refused(&plan.errors, &Places::of(&session)), text);
        readable(text);
    };
    // a colour file the pack lists and doesn't have
    std::fs::remove_file(pc.pack().join("maps/today.vpk")).unwrap();
    refused(
        "The pack on this PC is missing today.vpk. Close the app and open it again. If that does not help, wait for a newer pack.",
    );
    put(&pc.pack().join("maps/today.vpk"), empty_vpk());
    put(&pc.citadel("maps/dl_midtown.vpk"), "newer");
    refused(
        "Deadlock has updated Midtown since Project Sol was made. Pick another lighting until Sol is updated too.",
    );
    std::fs::remove_file(pc.citadel("maps/dl_midtown.vpk")).unwrap();
    refused("The game's own Midtown map is missing. Have Steam verify Deadlock's files, then try again.");
}

/// The free space is only known on Windows.
#[cfg(windows)]
#[test]
fn project_sol_needs_room() {
    let _turn = turn();
    let pc = Pc::new("room");
    let mut pack: Value = serde_json::from_slice(&small_pack()["manifest.json"]).unwrap();
    pack["sol"]["maps"][0]["bytes"] = json!(4_000_000_000_000_000u64);
    put(&pc.pack().join("manifest.json"), pack.to_string());
    let reply = install_with(&mut pc.session(), "sol");
    readable(&reply.why);
    assert!(
        reply
            .why
            .starts_with("Project Sol needs 3,725,290.4 GB on drive ")
            && reply
                .why
                .ends_with(" GB are free. Make some room, or pick another lighting."),
        "{}",
        reply.why
    );
}

#[test]
fn room_for_project_sol_is_asked_for_by_drive() {
    let at = Places {
        game: Some(r"B:\Steam\steamapps\common\Deadlock".into()),
        ..Places::default()
    };
    // install/sol.rs, space_problem, install_maps and download
    for (raw, text) in [
        (
            "Not enough free space on the drive Deadlock is on for Project Sol: it needs 3.1 GB, 0.4 GB are free. Nothing was installed.\r\n\r\nTo install without it, pick Brighter or Game default under Lighting.",
            "Project Sol needs 3.1 GB on drive B:, and 0.4 GB are free. Make some room, or pick another lighting.",
        ),
        (
            "Not enough free space on the drive Deadlock is on for Project Sol: it needs 2.0 GB.",
            "Project Sol needs 2.0 GB on drive B:. Make some room, or pick another lighting.",
        ),
        (
            r"Not enough free space for the Project Sol download in A:\People\Ann\AppData\Local\DeadlockPack\cache: it needs 1.01 GB.",
            "Project Sol needs 1.01 GB on drive A:. Make some room, or pick another lighting.",
        ),
    ] {
        assert_eq!(trouble::say(raw, &at), text);
        readable(text);
    }
}

#[test]
fn too_many_mods_and_other_reasons_of_a_plan() {
    let at = Places::default();
    let pc = Pc::new("slots");
    // a mod of the player's on every number there is: the pack's one pushes one out, and there is no other
    let one = |n: u8| {
        let mut tree = Vec::new();
        for s in ["vmdl_c", "models/heroes_wip/ivy", &format!("a{n}")] {
            tree.extend_from_slice(s.as_bytes());
            tree.push(0);
        }
        tree.extend_from_slice(&[
            0, 0, 0, 0, 0, 0, 0xff, 0x7f, 0, 0, 0, 0, 0, 0, 0, 0, 0xff, 0xff, 0, 0, 0,
        ]);
        let head = [0x55aa_1234u32, 1, tree.len() as u32];
        head.iter()
            .flat_map(|n| n.to_le_bytes())
            .chain(tree)
            .collect::<Vec<u8>>()
    };
    let dir = pc.citadel("addons");
    for n in 1..=99 {
        put(&dir.join(format!("pak{n:02}_dir.vpk")), one(n));
    }
    let manifest = &pc.session().pack.manifest;
    let paths = addons::pack_mod_paths(manifest, &pc.pack());
    let scan = addons::scan_addons(&dir, manifest, &pc.pack(), &paths).unwrap();
    let mods = dlpack_core::model::ModEntry::all(manifest);
    let plan = addons::plan_addons(&scan, manifest, &mods, &Default::default(), &dir, &paths);
    let text = trouble::refused(&plan.errors, &at);
    assert!(
        plan.errors[0].starts_with("There is no free number"),
        "{:?}",
        plan.errors
    );
    assert_eq!(
        text,
        "There is no room left for all of your own mods. Switch one off under Your mods, then try again."
    );
    readable(&text);

    // picks the page can't send, through the real plan: the sentences are for the player already or replaced
    let pc = Pc::new("keep");
    std::fs::remove_file(pc.video()).unwrap();
    let session = pc.session();
    let mut c = picks(&session, "game");
    c.res = "keep".into();
    let (_, plan) = session.plan(&c).unwrap();
    let raw = plan.errors.first().expect("no resolution to keep");
    assert_eq!(&trouble::say(raw, &at), raw);
    readable(raw);
    for raw in [
        "The pack has no 35% voice lines file.",
        "The pack has no x headshot flash file.",
        "This pack has no Project Sol entry.",
        "r_aspectratio: the custom value must be a number, for example 2.15.",
        "thread_pool_option must be -1, 0 or 4.",
        r"A:\g\addons\pak40_dir.vpk already exists.",
        r"The backup of A:\g\gameinfo.gi is incomplete. Nothing was installed.",
        "The map record holds \"zz\", which is not a list of bytes.",
        "",
        "something nobody has thought of {x: 1}",
    ] {
        readable(&trouble::say(raw, &at));
    }
}

/// The system's words come in the player's language, the numbers don't.
#[test]
fn a_system_error_is_told_by_its_number() {
    use Fault::*;
    for (code, fault) in [
        (5, Denied),
        (19, Protected),
        (32, InUse),
        (33, InUse),
        (1224, InUse),
        (39, Full),
        (112, Full),
        (2, Missing),
        (3, Missing),
        (183, InTheWay),
        (225, Blocked),
        (1117, Broken),
        (21, Gone),
        (64, Gone),
    ] {
        assert_eq!(fault_of(code, true), Some(fault), "{code}");
    }
    assert_eq!(fault_of(0, true), None);
    assert_eq!((fault_of(28, true), fault_of(28, false)), (None, Some(Full)));

    let full = if cfg!(windows) { 112 } else { 28 };
    let at = Places {
        backup: Some(r"A:\People\Ann\OneDrive\Documents\DeadlockPack backup".into()),
        game: Some(r"B:\SteamLibrary\steamapps\common\Deadlock".into()),
        steam: Some(r"A:\Steam".into()),
        temp: Some(r"A:\People\Ann\AppData\Local\Temp".into()),
        pack: Some(r"A:\People\Ann\AppData\Local\DeadlockPack\sets\7-abc\pack".into()),
        saved: vec![r"A:\People\Ann\AppData\Local\DeadlockPack\cache".into()],
    };
    let says = |path: &str, code: i32| {
        let raw = explain(Path::new(path), io::Error::from_raw_os_error(code));
        let text = trouble::say(&raw, &at);
        readable(&text);
        assert_eq!(trouble::reason(&text), Some(raw));
        text
    };
    assert_eq!(
        says(
            r"b:/steamlibrary/STEAMAPPS\common\Deadlock\game\citadel\addons\pak06_dir.vpk",
            full
        ),
        "Drive B: is full. Make some room on it, then try again."
    );
    assert_eq!(
        says(
            r"A:\People\Ann\OneDrive\Documents\DeadlockPack backup\2026\x.vpk",
            full
        ),
        "Drive A: is full. Make some room on it, then try again."
    );
    // without a drive letter
    let plain = Places {
        game: Some("/g".into()),
        ..Places::default()
    };
    let raw = explain(Path::new("/g/pak06_dir.vpk"), io::Error::from_raw_os_error(full));
    assert_eq!(
        trouble::say(&raw, &plain),
        "The drive Deadlock is on is full. Make some room on it, then try again."
    );
    // a file of the VPK reader, which gives its name only, in another language
    let raw = format!("dl_midtown.vpk.dlp_new: Недостаточно места на диске. (os error {full})");
    assert_eq!(
        trouble::say(&raw, &plain),
        "The drive is full. Make some room on it, then try again."
    );
    let denied = if cfg!(windows) { 5 } else { 13 };
    assert_eq!(
        says(r"A:\Steam\userdata\123\1422450\local\cfg\video.txt", denied),
        "Windows did not let the app open video.txt in the Steam folder. Close Deadlock and Steam, then try again. If that does not help, restart the PC."
    );
    for (path, part) in [
        (
            r"A:\People\Ann\AppData\Local\Temp\DeadlockPack-snow",
            "temporary files",
        ),
        (
            r"A:\People\Ann\AppData\Local\DeadlockPack\cache\x.zip",
            "save its downloads",
        ),
        (
            r"A:\People\Ann\AppData\Local\DeadlockPack\sets\7-abc\pack\addons\pak06_dir.vpk",
            "read pak06_dir.vpk, one of its own files",
        ),
    ] {
        let text = says(path, denied);
        assert!(text.contains(part), "{text}");
    }
    // a reader that can't open its file
    let gone = temp("gone").join("pak09_dir.vpk");
    let raw = vpk::read(&gone, None).unwrap_err();
    assert!(
        trouble::say(&raw, &plain).starts_with("pak09_dir.vpk was there a moment ago"),
        "{raw}"
    );
}

/// Windows' words for a file somebody holds are the library's own there; see also the tests in fsops.rs.
#[cfg(windows)]
#[test]
fn a_held_file_is_named() {
    use std::os::windows::fs::OpenOptionsExt;
    let _turn = turn();
    let pc = Pc::new("held");
    let mut session = pc.session();
    let held = |path: &Path, share: u32| {
        std::fs::OpenOptions::new()
            .read(true)
            .share_mode(share)
            .open(path)
            .unwrap()
    };
    // may be read, not written
    let hold = held(&pc.citadel("gameinfo.gi"), 1);
    let text = "Another program is using gameinfo.gi. Most likely Deadlock or Steam is still closing. Wait a moment, then try again.";
    fails(&install_with(&mut session, "game"), text);
    drop(hold);
    // may not even be read: the plan refuses
    let hold = held(&pc.citadel("gameinfo.gi"), 0);
    let raw = fails(&install_with(&mut session, "game"), text);
    assert!(raw.starts_with("Could not read your settings. "), "{raw}");
    drop(hold);
    assert!(install_with(&mut session, "game").ok);
}

#[test]
fn a_held_file_in_the_words_of_the_library() {
    let at = Places::default();
    for (raw, name) in [
        (
            r"The process cannot access the file 'B:\g\video.txt' because it is being used by another process.",
            "video.txt",
        ),
        (
            "The process cannot access the file because it is being used by another process.",
            "one of the game's files",
        ),
        (
            r"Could not read your settings. The process cannot access the file 'A:\People\O'Sample\cfg\video.txt' because it is being used by another process.",
            "video.txt",
        ),
        (
            r"The file 'B:\g\pak06_dir.vpk' cannot be read: The process cannot access the file 'B:\g\pak06_dir.vpk' because it is being used by another process.",
            "pak06_dir.vpk",
        ),
    ] {
        let text = trouble::say(raw, &at);
        assert_eq!(
            text,
            format!(
                "Another program is using {name}. Most likely Deadlock or Steam is still closing. Wait a moment, then try again."
            )
        );
        readable(&text);
    }
}

fn first_download(server: &Server, store: &Store) -> (String, String) {
    let at = Places::downloads(Some(store));
    let mut raw = String::new();
    fetch::run(store, &server.net(), "1.0.0", Duration::ZERO, &mut |e, _| {
        if let Fetch::Failed { why } = &e {
            raw = why.clone();
            if let Fetch::Failed { why } = trouble::fetch(e, &at) {
                raw = format!("{raw}|{why}");
            }
        }
    });
    let (raw, text) = raw.split_once('|').expect("it did not fail");
    readable(text);
    if raw != text {
        assert_eq!(trouble::reason(text).as_deref(), Some(raw));
    }
    (raw.into(), text.into())
}

#[test]
fn a_first_download_that_fails_says_what_to_do() {
    let pack = small_pack();
    let mod_url = format!(
        "commit/{}/pack/addons/pak01_dir.vpk.gz",
        common::server::commit(1)
    );
    let fresh = |tag: &str| {
        let server = Server::new();
        server.publish(&pack, 1, "");
        (server, Store::new(temp(tag)))
    };
    let (server, store) = fresh("404");
    server.remove(&mod_url);
    assert_eq!(
        first_download(&server, &store).1,
        "GitHub did not hand out one of the files (error 404). Try again in a few minutes."
    );
    let (server, store) = fresh("cut");
    server.cut(&mod_url, 9);
    assert_eq!(
        first_download(&server, &store).1,
        "The download was cut off. Check your connection, then try again."
    );
    let (server, store) = fresh("damaged");
    server.put(&mod_url, "something else");
    assert_eq!(
        first_download(&server, &store).1,
        "A download was damaged, so it was thrown away."
    );
    let (server, store) = fresh("list");
    server.put("raw/mods.json", "<html>");
    assert_eq!(
        first_download(&server, &store).1,
        "The list of mods on GitHub is damaged."
    );
    // a pack this app can't read
    let mut odd = pack.clone();
    odd.insert(
        "manifest.json".into(),
        br#"{"version": "1.0", "mods": []}"#.to_vec(),
    );
    server.publish(&odd, 2, "");
    assert_eq!(
        first_download(&server, &store).1,
        "The app can't read the pack on this PC. Close the app and open it again. If that does not help, look for a newer app."
    );
    // a file where the folder for the downloads should be
    let (server, store) = fresh("blocked");
    put(&store.dir.join("sets"), "");
    let (raw, text) = first_download(&server, &store);
    assert!(raw.starts_with("It could not be saved: "), "{raw}");
    assert_eq!(
        text,
        "Windows did not let the app save its downloads. An antivirus program may be blocking it. Allow the app there, then try again."
    );
    // nothing failed: other events pass as they are
    let at = Places::default();
    assert_eq!(trouble::fetch(Fetch::Offline, &at), Fetch::Offline);
    server.publish(&pack, 3, ",\"minApp\":\"99.0.0\"");
    let mut last = None;
    fetch::run(
        &Store::new(temp("min")),
        &server.net(),
        "1.0.0",
        Duration::ZERO,
        &mut |e, _| last = Some(e),
    );
    assert_eq!(
        trouble::fetch(last.unwrap(), &at),
        Fetch::NeedsApp {
            why: "New mods need app 99.0.0 or newer. The app is looking for a new version of itself.".into()
        }
    );
}

fn look(store: &Store, server: &Server) -> (String, String) {
    let at = Places::downloads(Some(store));
    let have = update::Have {
        app: "1.0.0",
        mods: Some(1),
        app_updates: true,
    };
    let mut last = Update::default();
    update::check(store, &server.net(), &have, &mut |u| last = u);
    let raw = last.why.clone().unwrap_or_default();
    let said = trouble::update(last.clone(), &at);
    assert_eq!((said.state, said.version), (last.state, last.version));
    let text = said.why.unwrap();
    readable(&text);
    (raw, text)
}

#[test]
fn an_update_that_fails_says_that_nothing_changed() {
    let server = Server::new();
    let release = |server: &Server| server.release(update::APP_LIST, "stable", "2.0.0", b"a program", "");
    release(&server);
    server.put("releases/v2.0.0/file-2.0.0.bin", "a pr0gram");
    let store = Store::new(temp("update"));
    assert_eq!(
        look(&store, &server).1,
        "App 2.0.0 was not downloaded. The download was damaged, so it was thrown away. Nothing changed."
    );
    server.remove("releases/v2.0.0/file-2.0.0.bin");
    let (raw, text) = look(&store, &server);
    assert_eq!(
        text,
        "App 2.0.0 was not downloaded. GitHub did not hand out the download (error 404). Try again in a few minutes. Nothing changed."
    );
    assert_eq!(trouble::reason(&text), Some(raw));
    release(&server);
    std::fs::create_dir_all(store.dir.join("app/DeadlockPack-2.0.0.part")).unwrap();
    assert_eq!(
        look(&store, &server).1,
        "App 2.0.0 was not downloaded. Windows did not let the app save its downloads. An antivirus program may be blocking it. Allow the app there, then try again. Nothing changed."
    );
    // the pack
    let server = Server::new();
    server.publish(&small_pack(), 2, "");
    server.remove(&format!("commit/{}/pack/video.txt", common::server::commit(2)));
    assert_eq!(
        look(&store, &server).1,
        "The new mods were not downloaded. GitHub did not hand out one of the files (error 404). Try again in a few minutes. Nothing changed."
    );
    // one that did not start last time is reported at the next check
    store.did_not_start("2.0.0", "1.0.0", "It closed before its window was up.");
    assert_eq!(
        look(&store, &server).1,
        "2.0.0 did not start, so 1.0.0 is back. It closed before its window was up."
    );
}

#[test]
fn a_program_that_cannot_be_replaced() {
    // It starts programs. On Linux a program being started holds the other tests' open files for a moment, the
    // install lock among them, and the next install there is told that another copy is installing.
    let _turn = turn();
    let at = Places::default();
    let dir = temp("swap");
    let (current, new) = (dir.join("DeadlockPack.exe"), dir.join("new.exe"));
    put(&current, "old");
    let swap = |new: &Path| {
        let drawn = dir.join("up-1");
        update::swap_and_start(&current, new, &[], &drawn, "2.0.0", Duration::from_secs(1)).unwrap_err()
    };
    // the new file can't be read
    let SwapError::Place(raw) = swap(&new) else {
        panic!()
    };
    assert!(
        raw.starts_with("The new version could not be put in the app's folder: "),
        "{raw}"
    );
    let text = trouble::update_text(&raw, &at);
    readable(&text);
    assert!(text.contains("Move it to another folder"), "{text}");
    // the new one is no program
    put(&new, "not a program");
    let SwapError::Start(why) = swap(&new) else {
        panic!()
    };
    let raw = Store::new(dir.join("store")).did_not_start("2.0.0", "1.0.0", &why);
    assert_eq!(
        trouble::update_text(&raw, &at),
        "2.0.0 did not start, so 1.0.0 is back. Windows or an antivirus program may have blocked it."
    );
    // the old one could not get its name back: update.rs, swap_and_start
    for old in [
        r"A:\Apps\DeadlockPack.412.old: Access is denied. (os error 5)",
        "/a/DeadlockPack.412.old: x",
    ] {
        let text = trouble::update_text(
            &format!("Its window did not come up. The old program is at {old}."),
            &at,
        );
        assert_eq!(
            text,
            "The update stopped halfway. Close the app, and in its folder rename DeadlockPack.412.old to DeadlockPack.exe before you start it again."
        );
        readable(&text);
    }
}

#[test]
fn a_damaged_pack_on_this_pc_is_thrown_away_and_comes_again() {
    let _turn = turn();
    let pc = Pc::new("unread");
    let server = Server::new();
    server.publish(&small_pack(), 1, "");
    let get = |mods: &Mods| {
        let mut last = None;
        mods.fetch(&server.net(), "1.0.0", Duration::ZERO, &mut |e| last = Some(e));
        assert_eq!(last, Some(Fetch::Ready));
    };
    get(&Mods::new(pc.options(), None));
    // the same size, so only its hash tells
    let mods = Mods::new(pc.options(), None);
    let file = mods.in_use().unwrap().join("manifest.json");
    let size = std::fs::metadata(&file).unwrap().len() as usize;
    std::fs::write(&file, vec![b'x'; size]).unwrap();
    let raw = mods.with(|_| ()).unwrap_err();
    let text = trouble::unread(&mods, &raw);
    readable(&text);
    assert_eq!(
        text,
        "The app's copy of the pack was damaged, so it was thrown away. Close the app and open it again, then it gets a new one."
    );
    assert_eq!(trouble::reason(&text), Some(raw));
    let copied = details::text(&mods, &format!("The pack could not be read. {text}"));
    assert!(
        copied.contains("manifest.json") && copied.lines().count() < 15,
        "{copied}"
    );
    // the next start
    let mods = Mods::new(pc.options(), None);
    assert!(mods.nothing_to_read());
    get(&mods);
    assert!(mods.with(|s| s.setup("1").found).unwrap().unwrap());
    // one the app can read again is not thrown away
    let text = trouble::unread(&mods, "pack\\manifest.json: expected value at line 1 column 1");
    assert!(
        text.starts_with("The app can't read the pack on this PC."),
        "{text}"
    );
    assert!(!mods.nothing_to_read());
}

#[test]
fn the_details_hold_the_versions_the_reason_and_the_last_install_only() {
    let _turn = turn();
    let pc = Pc::new("details");
    let mods = Mods::new(pc.options(), Some(pc.pack()));
    let install = |light: &str| mods.with(|s| install_with(s, light)).unwrap().unwrap();
    assert!(install("game").ok);
    // a long log from before
    let log = pc.root.join("backup/install-log.txt");
    put(
        &log,
        format!("{}2026-01-01 10:00:00  An older line.\r\n", pc.log()).repeat(9),
    );
    std::fs::remove_file(pc.citadel("cfg/autoexec.cfg")).unwrap();
    std::fs::create_dir_all(pc.citadel("cfg/autoexec.cfg")).unwrap();
    let reply = install("game");
    let text = details::text(&mods, &format!("{}. {}", reply.title, reply.why));
    let version = env!("CARGO_PKG_VERSION");
    for part in [
        &format!("Deadlock Pack {version}, details of a problem"),
        "Pack: 9.1.0, in the game: 9.1.0",
        "Game folder: ",
        "Backup folder: ",
        ", a practice copy",
        "The window said: Nothing was changed. Windows did not let the app open autoexec.cfg",
        "The reason:\nAccess to the path '",
        "The last install in the log:\n",
        &format!("Install started. App {version}, pack 9.1.0, in the game: 9.1.0"),
        "Failed: True. Restored: True.",
    ] {
        assert!(text.contains(part), "{part:?} is not in\n{text}");
    }
    assert!(
        !text.contains("An older line") && text.matches("Install started.").count() == 1,
        "{text}"
    );
    assert!(text.lines().count() <= 20, "{text}");
    assert!(text.contains("\nPC: Windows"), "{text}");
    // whatever the log holds, it stays short
    let mut long = pc.log();
    long += &"2026-12-24 10:00:00  one more line\r\n".repeat(200);
    put(&log, long);
    let text = details::text(&mods, &reply.why);
    assert!(text.lines().count() <= 40, "{}", text.lines().count());
    assert!(sha(text.as_bytes()).len() == 64 && !text.ends_with('\n'));
}

/// An install whose check fails, and then a folder is in the way of a file that has to come back.
fn install_that_cannot_put_back(session: &mut Session, pc: &Pc) -> Reply {
    let c = picks(session, "game");
    let gameinfo = pc.citadel("gameinfo.gi");
    let reply = run::install(session, &c, &mut |step| match step.name.as_str() {
        "Checking the installed files" => put(&pc.citadel("cfg/autoexec.cfg"), "not as written"),
        "Putting your files back" if gameinfo.is_file() => {
            std::fs::remove_file(&gameinfo).unwrap();
            std::fs::create_dir(&gameinfo).unwrap();
        }
        _ => {}
    });
    std::fs::remove_dir_all(&gameinfo).unwrap();
    reply
}

/// Every file of the game and Steam.
fn files(pc: &Pc) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut out = BTreeMap::new();
    let mut dirs = vec![pc.root.join("game"), pc.root.join("steam")];
    while let Some(dir) = dirs.pop() {
        for e in std::fs::read_dir(dir).unwrap() {
            let path = e.unwrap().path();
            if path.is_dir() {
                dirs.push(path);
            } else {
                out.insert(path.clone(), std::fs::read(path).unwrap());
            }
        }
    }
    out
}

#[test]
fn a_failed_install_that_left_files_changed_offers_its_undo() {
    let _turn = turn();
    let pc = Pc::new("undoable");
    let mods = Mods::new(pc.options(), Some(pc.pack()));
    let state = pc.root.join("state.json");
    assert!(mods.with(|s| install_with(s, "game")).unwrap().unwrap().ok);
    let (before, noted) = (files(&pc), std::fs::read(&state).unwrap());
    let reply = mods
        .with(|s| install_that_cannot_put_back(s, &pc))
        .unwrap()
        .unwrap();
    readable(&reply.why);
    assert_eq!(
        (reply.title.as_str(), reply.why.as_str()),
        (
            "Not all files were put back",
            "Some of your game's files are changed now. Close Deadlock and Steam, then undo this install."
        )
    );
    assert!(reply.undo && reply.mixed && reply.fault && !reply.ok && !reply.nolog);
    assert_eq!(serde_json::to_value(&reply).unwrap()["undo"], json!(true));
    let dir = reply.backup.unwrap();
    assert!(dir.join("app.json").is_file() && dir.join("HOW TO RESTORE.txt").is_file());
    assert_ne!(files(&pc), before);
    let way = mods.with(back::going_back).unwrap().unwrap().undo.unwrap();
    assert!(dir.ends_with(&way.when));
    assert_eq!((way.what.as_str(), way.to.as_str()), ("install", "9.1.0"));
    let undone = mods.with(|s| back::undo(s, &mut |_| {})).unwrap().unwrap();
    assert!(undone.ok, "{undone:?}");
    assert_eq!(files(&pc), before);
    assert_eq!(std::fs::read(&state).unwrap(), noted);
    // the details have the undo now, and only that
    let text = details::text(&mods, "");
    assert!(text.contains("The last undo in the log:\n"), "{text}");
    assert!(
        text.contains("Undo started. App ") && !text.contains("Install started."),
        "{text}"
    );
    // the install before it can still be undone
    let undone = mods.with(|s| back::undo(s, &mut |_| {})).unwrap().unwrap();
    assert!(undone.ok, "{undone:?}");
    // nothing is left of the pack
    let reply = mods.with(|s| back::undo(s, &mut |_| {})).unwrap().unwrap();
    assert_eq!(reply.why, "There is nothing to undo.");
    let reply = mods
        .with(|s| back::remove(s, true, &mut |_| {}))
        .unwrap()
        .unwrap();
    assert_eq!(
        (reply.title.as_str(), reply.why.as_str(), reply.fault, reply.nolog),
        (
            "Nothing was changed",
            "Nothing of the pack is in the game.",
            true,
            false
        )
    );
    let text = details::text(&mods, &reply.why);
    assert!(text.contains("The last removal in the log:\n"), "{text}");
}

#[test]
fn an_undo_that_cannot_change_a_file_says_so() {
    let _turn = turn();
    let pc = Pc::new("undo-denied");
    let mut session = pc.session();
    assert!(install_with(&mut session, "game").ok);
    let now = files(&pc);
    // in the way of the new file
    let beside = pc.citadel("gameinfo.gi.dlp_new");
    std::fs::create_dir_all(beside.join("x")).unwrap();
    let undone = back::undo(&mut session, &mut |_| {});
    let raw = fails(
        &undone,
        "Windows did not let the app open gameinfo.gi in the game folder. Close Deadlock and Steam, then try again. If that does not help, restart the PC.",
    );
    assert!(raw.contains("gameinfo.gi.dlp_new"), "{raw}");
    std::fs::remove_dir_all(beside).unwrap();
    assert!(files(&pc) == now);
}

/// Every reason of install/back.rs, swap.rs, mapback.rs and journal.rs that no other test here makes.
#[test]
fn going_back_has_words_for_every_reason() {
    let at = Places {
        backup: Some(r"B:\Backups\DeadlockPack backup".into()),
        game: Some(r"A:\Games\Deadlock".into()),
        ..Places::default()
    };
    let same = "The app has it in these words already";
    let sol = "What the app has saved of Project Sol's maps is damaged. A new install with another lighting still works.";
    for (raw, text) in [
        ("There is nothing to undo.", same),
        ("Nothing of the pack is in the game.", same),
        (
            "pak02_dir.vpk was changed by something else since then, so this can't be undone.",
            same,
        ),
        (
            "The backup from then is incomplete: pak02_dir.vpk is missing.",
            same,
        ),
        (
            "Project Sol's maps stay as they are. They have changed since then.",
            same,
        ),
        (
            "Project Sol's maps don't come back. Their download is not saved any more.",
            same,
        ),
        (
            "Project Sol's maps don't come back. A game update has changed these maps since then.",
            same,
        ),
        (
            "Project Sol's maps don't come back. Their copy is missing in the backup.",
            same,
        ),
        (
            "Project Sol's maps don't come back. The backup is incomplete.",
            same,
        ),
        (
            "Project Sol's maps don't come back. They need 3.1 GB of free space.",
            same,
        ),
        ("Keybinds you have changed since then stay.", same),
        (
            "A game update has put Valve's own gameinfo.gi back. It stays.",
            same,
        ),
        (
            "Your own mods stay in the addons folder, but the game does not load them now.",
            same,
        ),
        (
            "The game picks its graphics settings anew at the next start: there was no backup of yours from before the pack.",
            same,
        ),
        (
            "A video.txt stays as it is: the copy of yours in the backup can't be read.",
            same,
        ),
        (
            "Not all of your graphics settings from before the pack are back in the game. The backup has them.",
            same,
        ),
        (
            "The game picks its graphics settings anew at the next start: it had none before the pack.",
            same,
        ),
        (
            "Your graphics settings from before the pack are back. A Steam account that had none of its own then has none again.",
            same,
        ),
        (
            "A Steam account that had no graphics settings of its own before the pack has none again.",
            same,
        ),
        (
            r"A map of another mod stays in addons\maps.",
            "A map of another mod stays in the game folder.",
        ),
        (
            "There is not enough free space for the backup.",
            "Drive B: is full. Make some room on it, then try again.",
        ),
        (
            r"The copy of A:\Games\Deadlock\game\citadel\gameinfo.gi is not the same as the file.",
            "The copy of gameinfo.gi in the backup did not come out right. Check that the drive has room, then try again.",
        ),
        (
            r"B:\Backups\DeadlockPack backup\2026-12-24_10-00-00\game\citadel\gameinfo.gi is damaged.",
            "The copy of gameinfo.gi in the backup is damaged, so this can't be undone. A new install still works.",
        ),
        (
            r"No new folder could be made in B:\Backups\DeadlockPack backup.",
            "The app could not make a new folder for its backup. Wait a moment, then try again.",
        ),
        (
            r"A:\Games\Deadlock\game\citadel\gameinfo.gi can't be reached.",
            "An undo or a removal was cut off, and the game folder is out of reach now. Connect its drive, then try again.",
        ),
        (
            r"B:\Backups\DeadlockPack backup\unfinished PC.json can't be read.",
            "The app can't read its note about an undo or a removal that was cut off. Restart the PC, then try again. If it comes back, copy the details for a friend who can help.",
        ),
        (
            r"B:\Backups\DeadlockPack backup\2026-12-24_10-00-00\game is a link.",
            "One of the old backups has a link to another folder in it. The app leaves such a backup alone.",
        ),
        (r#"The map record holds "0", which is not a list of bytes."#, sol),
        ("Project Sol's dl_midtown is damaged.", sol),
        (
            r"B:\Backups\DeadlockPack backup\2026-12-24_10-00-00\maps\dl_midtown.tail is damaged.",
            sol,
        ),
        (r"A:\cache\Project.Sol.zip: it has no Sol/files/m.vpk", sol),
        (
            r"A:\cache\Project.Sol.zip: invalid Zip archive: Could not find EOCD",
            sol,
        ),
    ] {
        let want = if text == same { raw } else { text };
        assert_eq!(trouble::say(raw, &at), want, "{raw}");
        readable(want);
    }
    let raw =
        r#"Project Sol's maps don't come back. The map record holds "0", which is not a list of bytes."#;
    assert_eq!(
        trouble::say(raw, &at),
        format!("Project Sol's maps don't come back. {sol}")
    );
}
