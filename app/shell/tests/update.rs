//! Updates against a server on this PC that plays GitHub. No network.
mod common;
use common::server::{Server, entry, sha, temp};
use dlpack_core::download::HttpDownloader;
use dlpack_shell::fetch;
use dlpack_shell::pack::Pack;
use dlpack_shell::update::{self, Have, Redirect, Store, Update};
use std::collections::BTreeMap;

/// A small pack with one mod, under `version`.
fn small_pack(version: &str) -> BTreeMap<String, Vec<u8>> {
    let manifest = format!(
        "{{\"title\":\"t\",\"version\":\"{version} (23 Dec)\",\"mods\":[{{\"file\":\"pak01_dir.vpk\",\"name\":\"One\",\"default\":true}}]}}"
    );
    BTreeMap::from([
        ("manifest.json".into(), manifest.into_bytes()),
        (
            "CHANGELOG.txt".into(),
            format!("{version} (23 Dec)\n- Something new.\n").into_bytes(),
        ),
        ("addons/pak01_dir.vpk".into(), version.as_bytes().to_vec()),
    ])
}

fn run(store: &Store, server: &Server, app: &str, mods: u64) -> Vec<Update> {
    let mut seen = Vec::new();
    let have = Have {
        app,
        mods: Some(mods),
        app_updates: true,
    };
    update::check(store, &server.net(), &have, &mut |u| seen.push(u));
    assert_eq!(seen[0].state, "checking");
    seen
}

fn last(seen: &[Update]) -> (&str, String, String) {
    let u = seen.last().unwrap();
    (
        u.state,
        u.version.clone().unwrap_or_default(),
        u.why.clone().unwrap_or_default(),
    )
}

#[test]
fn private_repository_is_closed_and_no_server_is_offline() {
    let store = Store::new(temp("closed"));
    let server = Server::new();
    assert_eq!(last(&run(&store, &server, "7.0.0", 1)).0, "closed");
    // port 1, where nobody listens: a port that was free a moment ago may be another test's server by now
    let net = Redirect {
        inner: HttpDownloader,
        server: "http://127.0.0.1:1/".into(),
    };
    let mut seen = Vec::new();
    let have = Have {
        app: "7.0.0",
        mods: Some(1),
        app_updates: true,
    };
    update::check(&store, &net, &have, &mut |u| seen.push(u));
    assert_eq!(last(&seen).0, "offline");
}

#[test]
fn new_mods_are_downloaded_checked_and_used_from_then_on() {
    let store = Store::new(temp("pack"));
    let server = Server::new();
    server.publish(&small_pack("6.5.0-beta.8"), 2, "");
    // release.json is missing: not "closed", the mods still come
    let seen = run(&store, &server, "7.0.0", 1);
    assert_eq!(last(&seen).0, "pack", "{seen:?}");
    assert_eq!(last(&seen).1, "6.5.0-beta.8");
    let shares: Vec<f64> = seen.iter().filter_map(|u| u.share).collect();
    assert_eq!((shares.first(), shares.last()), (Some(&0.0), Some(&1.0)));
    assert!(shares.windows(2).all(|w| w[0] <= w[1]) && shares.len() <= 110);
    let (index, set) = fetch::current(&store).expect("the downloaded set");
    let pack = Pack::load(&set.join("pack")).unwrap();
    assert_eq!((index.serial, pack.serial), (2, 2));
    assert_eq!(pack.version, "6.5.0-beta.8");
    assert_eq!(pack.changelog[0].1, ["Something new."]);
    // checked again while the window still shows the old one: no second download
    server.take_asked();
    assert_eq!(last(&run(&store, &server, "7.0.0", 1)).0, "pack");
    assert_eq!(server.take_asked(), ["raw/release.json", "raw/mods.json"]);
    // and once it is shown, nothing is newer
    assert_eq!(last(&run(&store, &server, "7.0.0", 2)).0, "current");
    // without a connection the downloaded one is still offered
    server.remove("raw/mods.json");
    assert_eq!(last(&run(&store, &server, "7.0.0", 1)).0, "pack");
    // while the mods are first being fetched, only the app is looked for
    server.take_asked();
    let mut seen = Vec::new();
    let have = Have {
        app: "7.0.0",
        mods: None,
        app_updates: true,
    };
    update::check(&store, &server.net(), &have, &mut |u| seen.push(u));
    assert_eq!(server.take_asked(), ["raw/release.json"]);
}

#[test]
fn a_bad_download_is_refused_and_the_old_set_stays() {
    let server = Server::new();
    let store = Store::new(temp("bad"));
    server.publish(&small_pack("6.5.0-beta.7"), 1, "");
    assert_eq!(last(&run(&store, &server, "7.0.0", 0)).0, "pack");
    server.publish(&small_pack("6.5.0-beta.8"), 2, ",\"minApp\":\"7.1.0\"");
    let seen = run(&store, &server, "7.0.0", 1);
    assert_eq!(last(&seen).0, "failed");
    assert!(last(&seen).2.contains("need app 7.1.0"), "{seen:?}");
    server.publish(&small_pack("6.5.0-beta.8"), 2, "");
    server.put(
        &format!(
            "commit/{}/pack/addons/pak01_dir.vpk.gz",
            common::server::commit(2)
        ),
        common::server::gzip(b"something else"),
    );
    let seen = run(&store, &server, "7.0.0", 1);
    assert_eq!(last(&seen).0, "failed", "{seen:?}");
    assert!(last(&seen).2.contains("Nothing changed."), "{seen:?}");
    assert_eq!(fetch::current(&store).unwrap().0.serial, 1);
    server.put("raw/mods.json", "<html>");
    assert!(last(&run(&store, &server, "7.0.0", 1)).2.contains("damaged"));
    server.put("raw/mods.json", "{\"schema\":2}");
    assert!(last(&run(&store, &server, "7.0.0", 1)).2.contains("newer app"));
}

#[test]
fn a_new_app_comes_first_and_waits_for_a_restart() {
    let store = Store::new(temp("app"));
    let server = Server::new();
    // the real program is tens of megabytes: a limit of a few would refuse every new version
    let exe = vec![b'M'; 40_000_000];
    server.release("release.json", "beta", "7.0.1", &exe, "");
    server.publish(&small_pack("6.5.0-beta.8"), 2, "");
    let seen = run(&store, &server, "7.0.0", 1);
    assert_eq!(last(&seen), ("restart", "7.0.1".into(), String::new()));
    let shares: Vec<f64> = seen.iter().filter_map(|u| u.share).collect();
    assert_eq!(
        (shares.first(), shares.last()),
        (Some(&0.0), Some(&1.0)),
        "the download says how far it is"
    );
    assert!(
        seen.iter()
            .any(|u| u.state == "downloading" && u.what == Some("app"))
    );
    assert!(!server.asked.lock().unwrap().iter().any(|p| p == "raw/mods.json"));
    let (version, path) = store.staged_app("7.0.0").unwrap();
    assert_eq!(
        (version.as_str(), std::fs::read(&path).unwrap()),
        ("7.0.1", exe.clone())
    );
    // the next launch needs no second download, and still knows it without a connection
    let asked = server.asked.lock().unwrap().len();
    assert_eq!(last(&run(&store, &server, "7.0.0", 1)).0, "restart");
    assert_eq!(server.asked.lock().unwrap().len(), asked + 1);
    // a file that changed on disk is not put in place
    std::fs::write(&path, b"changed").unwrap();
    assert!(store.staged_app("7.0.0").is_none());
    // the version that runs now is not newer than itself; the pack comes next
    assert_eq!(last(&run(&store, &server, "7.0.1", 1)).0, "pack");
}

#[test]
fn a_version_that_did_not_start_is_reported_once_and_not_tried_again() {
    let store = Store::new(temp("didnot"));
    let server = Server::new();
    server.release("release.json", "beta", "7.0.1", b"MZ new", "");
    assert_eq!(last(&run(&store, &server, "7.0.0", 1)).0, "restart");
    let text = store.did_not_start("7.0.1", "7.0.0", "Its window did not come up.");
    assert!(text.starts_with("7.0.1 did not start, so 7.0.0 is back."));
    assert!(store.staged_app("7.0.0").is_none());
    let seen = run(&store, &server, "7.0.0", 1);
    assert_eq!(last(&seen), ("failed", String::new(), text));
    assert_eq!(last(&run(&store, &server, "7.0.0", 1)).0, "current");
    server.release("release.json", "beta", "7.0.2", b"MZ newer", "");
    assert_eq!(last(&run(&store, &server, "7.0.0", 1)).1, "7.0.2");
}

#[test]
fn a_damaged_app_download_does_not_hold_back_the_mods() {
    let store = Store::new(temp("badapp"));
    let server = Server::new();
    server.put("releases/v/app.exe", b"MZ broken".to_vec());
    server.list(
        "release.json",
        "beta",
        &entry("7.0.1", "v/app.exe", 9, &sha(b"MZ good!!"), ""),
    );
    let seen = run(&store, &server, "7.0.0", 1);
    assert_eq!(last(&seen).0, "failed");
    assert!(last(&seen).2.contains("App 7.0.1 was not downloaded"), "{seen:?}");
    server.publish(&small_pack("6.5.0-beta.8"), 2, "");
    assert_eq!(last(&run(&store, &server, "7.0.0", 1)).0, "pack");
}

#[test]
fn practice_builds_never_fetch_an_app() {
    let store = Store::new(temp("noapp"));
    let server = Server::new();
    server.release("release.json", "beta", "9.0.0", b"MZ", "");
    let mut seen = Vec::new();
    let have = Have {
        app: "7.0.0",
        mods: Some(1),
        app_updates: false,
    };
    update::check(&store, &server.net(), &have, &mut |u| seen.push(u));
    assert_eq!(last(&seen).0, "closed");
    assert_eq!(*server.asked.lock().unwrap(), ["api/mods.json", "raw/mods.json"]);
}

#[test]
fn updated_from_and_the_changelog() {
    let store = Store::new(temp("seen"));
    assert_eq!(store.updated_from("7.0.0"), "");
    assert_eq!(store.updated_from("7.0.0"), "");
    assert_eq!(store.updated_from("7.0.1"), "7.0.0");
    assert_eq!(store.updated_from("7.0.1"), "7.0.0");
    store.seen("7.0.1");
    assert_eq!(store.updated_from("7.0.1"), "");
    let news = update::app_news();
    assert_eq!(news[0].0, env!("CARGO_PKG_VERSION"));
    assert!(!news[0].1.is_empty());
    // the list of all versions is sorted by the day, "23 Dec"
    let is_day = |d: &str| {
        let (day, month) = d.split_once(' ').unwrap_or_default();
        day.parse::<u8>().is_ok() && month.len() == 3
    };
    assert!(news[1..].iter().all(|(.., day)| is_day(day)), "{news:?}");
    let log = "6.5.1\n- One.\n\n6.5.0-beta.11 (22 Dec, beta)\n- Two\n  lines.\n  Exact changes:\n    ~ x\n";
    let entry = |v: &str, line: &str, day: &str| (v.to_string(), vec![line.to_string()], day.to_string());
    assert_eq!(
        dlpack_shell::pack::parse_changelog(log),
        [
            entry("6.5.1", "One.", ""),
            entry("6.5.0-beta.11", "Two lines.", "22 Dec")
        ]
    );
    assert!(update::newer("7.0.0", "7.0.0-beta.3") && update::newer("7.0.0-beta.10", "7.0.0-beta.9"));
    assert!(!update::newer("7.0.0", "7.0.0") && !update::newer("x", "7.0.0"));
}

#[test]
fn restart_keeps_the_arguments_that_last() {
    let old: Vec<std::ffi::OsString> = ["--sandbox", "d", "--drawn", "x", "--at", "1,2", "--open", "map"]
        .iter()
        .map(Into::into)
        .collect();
    let args = update::restart_args(&old, "f".as_ref(), Some((-5, 7)));
    assert_eq!(args, ["--sandbox", "d", "--drawn", "f", "--at", "-5,7"]);
}

#[test]
fn a_download_of_the_wrong_size_or_address_is_never_asked_for() {
    struct Never;
    impl dlpack_core::download::Downloader for Never {
        fn get(&self, url: &str, _: u64) -> Result<dlpack_core::download::Response<'_>, String> {
            panic!("asked for {url}");
        }
    }
    let good = format!("{}v1/app.exe", update::RELEASE_BASE);
    let elsewhere = "https://example.com/app.exe".to_string();
    let up = format!("{}v1/../../app.exe", update::RELEASE_BASE);
    for (url, size, why) in [
        (&good, 0, "size"),
        (&good, 101, "size"),
        (&elsewhere, 100, "address"),
        (&up, 100, "address"),
    ] {
        let entry = update::Entry {
            version: "9.0.0".into(),
            url: url.clone(),
            size,
            sha256: String::new(),
        };
        let target = temp("never").join("app.exe");
        let error = update::download(&Never, &entry, 100, &target, &mut |_| {}).unwrap_err();
        assert!(error.contains(why), "{url} {size}: {error}");
        assert!(!target.exists());
    }
}
