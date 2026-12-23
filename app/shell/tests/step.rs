//! The first start on a PC that 7.0.0-beta.3 left: its packs unpacked under pack\, updates.json, and its
//! state.json where it installed. Only what is not on the PC already may be downloaded, and nothing old may
//! stand in for what is new. "The new pack" is the repository's. "The old pack" is the one DLP_TEST_PACK_ZIP
//! names when that is older, else one made from the new pack.
mod common;
use common::server::{Server, TREE_OVER, head_of, sha, temp};
use common::{pack_files, repo_files};
use dlpack_core::state::listed_mods;
use dlpack_shell::Mods;
use dlpack_shell::fetch::{self, Fetch};
use dlpack_shell::setup::{MARKER, Options, Session, Setup};
use dlpack_shell::update;
use dlpack_shell::{gain, run};
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

const APP: &str = env!("CARGO_PKG_VERSION");
const HUD: &str = "addons/pak02_dir.vpk";

type Files = BTreeMap<String, Vec<u8>>;

/// Installs share one lock file, so the tests take turns.
static ONE: Mutex<()> = Mutex::new(());

fn turn() -> MutexGuard<'static, ()> {
    ONE.lock().unwrap_or_else(|p| p.into_inner())
}

fn manifest(files: &Files) -> Value {
    let text = std::str::from_utf8(&files["manifest.json"]).unwrap();
    serde_json::from_str(text.trim_start_matches('\u{feff}')).unwrap()
}

fn version_of(files: &Files) -> String {
    let manifest = manifest(files);
    let version = manifest["version"].as_str().unwrap();
    version.split(' ').next().unwrap().to_string()
}

/// The same pack as it was published for beta.3: no numbers and no changes on the mods.
fn as_beta3_had_it(new: &Files) -> Files {
    let mut old = new.clone();
    let mut m = manifest(new);
    for entry in m["mods"].as_array_mut().unwrap() {
        let entry = entry.as_object_mut().unwrap();
        entry.remove("version");
        entry.remove("changes");
    }
    old.insert("manifest.json".into(), serde_json::to_vec_pretty(&m).unwrap());
    old
}

/// The pack inside beta.3.
fn old_pack(new: &Files) -> Files {
    if std::env::var_os("DLP_TEST_PACK_ZIP").is_some() {
        let files = pack_files();
        if update::newer(&version_of(new), &version_of(&files)) {
            return files;
        }
    }
    let mut old = as_beta3_had_it(new);
    let mut m = manifest(&old);
    m["version"] = json!("0.1.0 (1 Jan)");
    old.insert("manifest.json".into(), serde_json::to_vec_pretty(&m).unwrap());
    old.insert("CHANGELOG.txt".into(), b"0.1.0 (1 Jan)\n- Before.\n".to_vec());
    old.get_mut(HUD).unwrap().push(7);
    old
}

const STOCK_GI: &str = "\"GameInfo\"\r\n{\r\n\tgame\t\t\"citadel\"\r\n\tFileSystem\r\n\t{\r\n\t\tSearchPaths\r\n\t\t{\r\n\t\t\tGame\t\t\t\tcitadel\r\n\t\t\tGame\t\t\t\tcore\r\n\t\t}\r\n\t}\r\n\tEngine2\r\n\t{\r\n\t\t\"UserSettingsPathID\"\t\t\"USRLOCAL\"\r\n\t}\r\n\tConVars\r\n\t{\r\n\t\t\"fps_max\"\t\t\"400\"\r\n\t}\r\n}\r\n";

/// A practice folder: a made-up game and Steam, and beta.3's own folder, which in practice is the same one.
struct Pc {
    root: PathBuf,
}

impl Drop for Pc {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn put(path: &Path, bytes: impl AsRef<[u8]>) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, bytes).unwrap();
}

impl Pc {
    fn new(tag: &str) -> Pc {
        let pc = Pc { root: temp(tag) };
        put(&pc.root.join(MARKER), "");
        put(&pc.root.join("game/game/citadel/gameinfo.gi"), STOCK_GI);
        std::fs::create_dir_all(pc.root.join("game/game/citadel/cfg")).unwrap();
        std::fs::create_dir_all(pc.root.join("game/game/citadel/addons")).unwrap();
        put(
            &pc.root.join("steam/userdata/1001/1422450/local/cfg/video.txt"),
            "\"video.cfg\"\r\n{\r\n\t\"setting.knowndevice\"\t\t\"1\"\r\n\t\"setting.defaultres\"\t\t\"2560\"\r\n\t\"setting.defaultresheight\"\t\t\"1440\"\r\n}\r\n",
        );
        pc
    }

    fn options(&self) -> Options {
        Options {
            sandbox: Some(self.root.clone()),
            ..Options::default()
        }
    }

    /// pack\<hash>\<version>\CHANGELOG.txt and ...\pack\, as beta.3 unpacks a pack zip. Gives the pack folder.
    fn unpack(&self, hash: &str, files: &Files) -> PathBuf {
        let top = self.root.join("pack").join(hash).join(version_of(files));
        for (path, bytes) in files {
            match path.as_str() {
                "CHANGELOG.txt" => put(&top.join(path), bytes),
                _ => put(&top.join("pack").join(path), bytes),
            }
        }
        top.join("pack")
    }

    /// The pack inside beta.3, which it unpacks at every start.
    fn built_in(&self, files: &Files) -> PathBuf {
        self.unpack("0123456789abcdef", files)
    }

    /// A pack beta.3 downloaded, with what it notes about it.
    fn downloaded(&self, files: &Files) -> PathBuf {
        let version = version_of(files);
        let dir = self.unpack("fedcba9876543210", files);
        let memory = json!({
            "pack": {"version": version, "path": format!("pack/fedcba9876543210/{version}/pack"),
                "size": 1, "sha256": "0".repeat(64)},
            "app": null, "bad": [], "seen": "7.0.0-beta.3", "report": null,
        });
        put(&self.root.join("updates.json"), memory.to_string());
        dir
    }

    /// An install made with beta.3: the game as that pack leaves it, and a state.json with the three things
    /// beta.3 noted.
    fn install_as_beta3(&self, pack: PathBuf) {
        let mut session = Session::new(self.options(), pack).unwrap();
        install(&mut session);
        let file = self.root.join("state.json");
        let noted: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
        let beta3 = json!({"mods": noted["mods"], "pack": noted["pack"], "record": noted["record"]});
        put(&file, beta3.to_string());
    }

    fn noted_mods(&self) -> Vec<String> {
        let text = std::fs::read_to_string(self.root.join("state.json")).unwrap();
        let state: Value = serde_json::from_str(&text).unwrap();
        serde_json::from_value(state["mods"].clone()).unwrap()
    }

    fn in_game(&self, path: &str) -> Vec<u8> {
        std::fs::read(self.root.join("game/game/citadel").join(path)).unwrap()
    }

    /// The SHA256 of every file beta.3 unpacked.
    fn has(&self) -> HashSet<String> {
        let mut out = HashSet::new();
        let mut dirs = vec![self.root.join("pack")];
        while let Some(dir) = dirs.pop() {
            for e in std::fs::read_dir(dir).unwrap() {
                let path = e.unwrap().path();
                if path.is_dir() {
                    dirs.push(path);
                } else {
                    out.insert(sha(&std::fs::read(path).unwrap()));
                }
            }
        }
        out
    }
}

/// Installs what the window shows, unchanged.
fn install(session: &mut Session) {
    let choices = serde_json::from_value(session.setup(APP).choices).unwrap();
    let reply = run::install(session, &choices, &mut |_| {});
    assert!(reply.ok, "{}: {}", reply.title, reply.why);
}

/// What has to come from GitHub for a PC with the files `have`, as paths under pack/ on the server.
fn to_download(new: &Files, have: &HashSet<String>) -> Vec<String> {
    let mut out = Vec::new();
    for (path, bytes) in new {
        if have.contains(&sha(bytes)) {
            continue;
        }
        if path.ends_with(".vpk") {
            out.push(format!("{path}.gz"));
            if bytes.len() > TREE_OVER {
                out.push(format!("{path}.tree.gz"));
            }
        } else {
            out.push(path.clone());
        }
    }
    out.sort();
    out
}

/// This app's first start: it reads nothing beta.3 left, and fetches the new pack. Gives the files asked for.
fn first_start(pc: &Pc, new: &Files) -> (Mods, Vec<String>) {
    let server = Server::new();
    server.publish(new, 2, "");
    let expected = to_download(new, &pc.has());

    let mods = Mods::new(pc.options(), None);
    assert!(mods.nothing_to_read(), "beta.3's pack must not be shown");
    let mut seen = Vec::new();
    mods.fetch(&server.net(), APP, Duration::ZERO, &mut |e| seen.push(e));
    assert_eq!(seen.last(), Some(&Fetch::Ready), "{seen:?}");

    let mut asked: Vec<String> = server
        .take_asked()
        .into_iter()
        .filter_map(|p| Some(p.strip_prefix("commit/")?.split_once("/pack/")?.1.to_string()))
        .collect();
    asked.sort();
    assert_eq!(asked, expected);

    let (_, set) = fetch::current(mods.store.as_ref().unwrap()).unwrap();
    for (path, bytes) in new {
        assert!(
            &std::fs::read(set.join("pack").join(path)).unwrap() == bytes,
            "{path}"
        );
    }
    let head = std::fs::read(set.join("view/pack").join(HUD)).unwrap();
    assert!(
        head == head_of(&new[HUD]),
        "the view's HUD++ is not the new one's"
    );
    (mods, asked)
}

fn setup_of(mods: &Mods) -> Setup {
    mods.with(|s| s.setup(APP)).unwrap().unwrap()
}

/// The game has the old pack from beta.3, and this app has the new one: it says so, and installing brings it.
fn offers_the_new_pack(pc: &Pc, mods: &Mods, old: &Files, new: &Files) {
    let s = setup_of(mods);
    assert_eq!(s.pack, version_of(new));
    assert_eq!(s.pack_in_game, version_of(old));
    assert!(s.newer);
    // the old HUD++ in the game is still known as the pack's, not as a skin of the player's
    assert_eq!(s.choices["mods"]["HUD++"], json!(true), "{}", s.choices);
    assert!(s.skins.is_empty(), "{:?}", s.skins);

    // beta.3 noted no numbers: what is past its first version is news, and so is a mod it did not know
    let known = pc.noted_mods();
    let listed: Vec<String> = listed_mods(&manifest(new)).into_iter().map(|m| m.name).collect();
    let news: Vec<&str> = s.whats_new.iter().map(|n| n.name.as_str()).collect();
    for entry in manifest(new)["mods"].as_array().unwrap() {
        let name = entry["name"].as_str().unwrap();
        let changed = entry["version"].as_u64().unwrap_or(1) > 1;
        let added = listed.iter().any(|n| n == name) && !known.iter().any(|n| n == name);
        assert_eq!(news.contains(&name), changed || added, "{name}: {news:?}");
    }

    assert!(pc.in_game(HUD) == old[HUD]);
    mods.with(install).unwrap();
    assert!(pc.in_game(HUD) == new[HUD], "the game's HUD++ is not the new one");
    is_up_to_date(mods, new);
}

fn is_up_to_date(mods: &Mods, new: &Files) {
    let s = setup_of(mods);
    assert_eq!((&s.pack, &s.pack_in_game), (&version_of(new), &version_of(new)));
    assert!(!s.newer && s.whats_new.is_empty(), "{:?}", s.whats_new);
}

/// What of the new pack is byte for byte in the old one is not downloaded.
fn assert_kept(asked: &[String], old: &Files, new: &Files) {
    for (path, bytes) in new {
        if old.get(path) == Some(bytes) {
            assert!(
                !asked.iter().any(|a| a == path || *a == format!("{path}.gz")),
                "{path}"
            );
        }
    }
}

#[test]
fn from_beta3_with_only_its_built_in_pack() {
    let Some(new) = repo_files() else { return };
    let _t = turn();
    let old = old_pack(&new);
    assert!(old[HUD] != new[HUD]);
    let pc = Pc::new("step-built-in");
    let built_in = pc.built_in(&old);
    pc.install_as_beta3(built_in);
    let (mods, asked) = first_start(&pc, &new);
    assert!(asked.contains(&format!("{HUD}.gz")), "{asked:?}");
    assert_kept(&asked, &old, &new);
    println!(
        "from {}: {} files asked for: {asked:?}",
        version_of(&old),
        asked.len()
    );
    offers_the_new_pack(&pc, &mods, &old, &new);
}

#[test]
fn from_beta3_with_the_new_pack_downloaded_and_not_installed() {
    let Some(new) = repo_files() else { return };
    let _t = turn();
    let old = old_pack(&new);
    let pc = Pc::new("step-downloaded");
    let built_in = pc.built_in(&old);
    pc.install_as_beta3(built_in);
    pc.downloaded(&as_beta3_had_it(&new));
    let (mods, asked) = first_start(&pc, &new);
    assert_eq!(asked, ["manifest.json"]);
    offers_the_new_pack(&pc, &mods, &old, &new);
}

#[test]
fn from_beta3_with_the_new_pack_installed() {
    let Some(new) = repo_files() else { return };
    let _t = turn();
    let old = old_pack(&new);
    let pc = Pc::new("step-installed");
    pc.built_in(&old);
    let downloaded = pc.downloaded(&as_beta3_had_it(&new));
    pc.install_as_beta3(downloaded);
    let (mods, asked) = first_start(&pc, &new);
    assert_eq!(asked, ["manifest.json"]);
    assert!(pc.in_game(HUD) == new[HUD]);
    is_up_to_date(&mods, &new);
}

/// Install finds a saved file that changed on disk and throws it away; "Try again" fetches it and installs.
#[test]
fn try_again_after_a_damaged_saved_file_fetches_it_and_installs() {
    let Some(new) = repo_files() else { return };
    let _turn = turn();
    let pc = Pc::new("damaged");
    let server = Server::new();
    server.publish(&new, 1, "");
    let mods = Mods::new(pc.options(), None);
    let fetch_all = || {
        let mut seen = Vec::new();
        mods.fetch(&server.net(), APP, Duration::ZERO, &mut |e| seen.push(e));
        assert_eq!(seen.last(), Some(&Fetch::Ready), "{seen:?}");
    };
    let try_install = || {
        mods.with(|s| {
            let choices = serde_json::from_value(s.setup(APP).choices).unwrap();
            run::install(s, &choices, &mut |_| {})
        })
        .unwrap()
        .unwrap()
    };
    fetch_all();
    let reply = try_install();
    assert!(reply.ok, "{}: {}", reply.title, reply.why);

    let (_, set) = fetch::current(mods.store.as_ref().unwrap()).unwrap();
    let file = set.join("pack").join(HUD);
    let mut bytes = std::fs::read(&file).unwrap();
    *bytes.last_mut().unwrap() ^= 1;
    std::fs::write(&file, bytes).unwrap();
    let reply = try_install();
    assert!(!reply.ok && reply.refetch, "{}: {}", reply.title, reply.why);

    server.take_asked();
    fetch_all();
    let asked = server.take_asked();
    assert!(
        asked.iter().any(|p| p.ends_with(&format!("{HUD}.gz"))),
        "{asked:?}"
    );
    let reply = try_install();
    assert!(reply.ok, "{}: {}", reply.title, reply.why);
    assert!(std::fs::read(&file).unwrap() == new[HUD]);
}

/// Every field the window's script reads from the setup and from an install's reply is one the app sends: a
/// misspelt one is only ever empty there, with no error.
#[test]
fn the_windows_script_reads_only_fields_the_app_sends() {
    let Some(new) = repo_files() else { return };
    let _turn = turn();
    let pc = Pc::new("fields");
    let server = Server::new();
    server.publish(&new, 1, "");
    let mods = Mods::new(pc.options(), None);
    mods.fetch(&server.net(), APP, Duration::ZERO, &mut |_| {});
    let reply = run::Reply {
        gain: Some(Box::new(gain::between(&Default::default(), &Default::default()))),
        refetch: true,
        ..Default::default()
    };
    let mut sent = HashSet::new();
    for value in [
        serde_json::to_value(setup_of(&mods)).unwrap(),
        serde_json::to_value(reply).unwrap(),
    ] {
        sent.extend(value.as_object().unwrap().keys().cloned());
    }
    // the script's own mark on a reply
    sent.insert("lost".into());

    let script = include_str!("../ui/app/host.js");
    let word = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let mut read = 0;
    for (at, _) in script.match_indices("r.") {
        if script[..at].ends_with(|c| word(c) || c == '.') && !script[..at].ends_with("...") {
            continue;
        }
        let name: String = script[at + 2..].chars().take_while(|c| word(*c)).collect();
        if name.is_empty() {
            continue;
        }
        read += 1;
        assert!(
            sent.contains(&name),
            "host.js reads r.{name}, which the app does not send"
        );
    }
    assert!(read > 20, "only {read} fields found in host.js");
}
