//! The app's version rules, and what a press of the check button asks for. A server on this PC plays GitHub.
mod common;
use common::server::{Server, sha, temp};
use dlpack_core::download::HttpDownloader;
use dlpack_shell::update::{self, Have, Redirect, Store, Update};
use std::collections::BTreeMap;
use std::net::TcpListener;

#[test]
fn the_app_s_own_numbers_are_later_than_its_first_releases() {
    for (later, earlier) in [
        ("1.0.0-beta.4", "7.0.0-beta.3"),
        ("1.0.0-beta.4", "7.0.0-beta.4"),
        ("1.0.0", "7.0.0-beta.4"),
        ("7.0.0-beta.4", "7.0.0-beta.3"),
        ("1.0.0", "1.0.0-beta.4"),
        ("1.0.0-beta.10", "1.0.0-beta.9"),
    ] {
        assert!(update::newer_app(later, earlier), "{later} > {earlier}");
        assert!(!update::newer_app(earlier, later), "{earlier} < {later}");
    }
    assert!(!update::newer_app("x", "7.0.0-beta.3") && !update::newer_app("1.0.0", "1.0.0"));
}

#[test]
fn a_list_that_asks_for_beta_4_s_first_number_is_taken() {
    // mods.json was first published with "minApp": "7.0.0-beta.4"
    let store = Store::new(temp("minapp"));
    let server = Server::new();
    server.publish(&small_pack("6.5.0-beta.8"), 1, ",\"minApp\":\"7.0.0-beta.4\"");
    let seen = run(&store, &server, "1.0.0-beta.4", Some(0), false);
    assert_eq!(last(&seen).state, "pack", "{seen:?}");
}

fn small_pack(version: &str) -> BTreeMap<String, Vec<u8>> {
    let manifest = format!(
        "{{\"title\":\"t\",\"version\":\"{version} (23 Dec)\",\"mods\":[{{\"file\":\"pak01_dir.vpk\",\"name\":\"One\",\"default\":true}}]}}"
    );
    BTreeMap::from([
        ("manifest.json".into(), manifest.into_bytes()),
        ("addons/pak01_dir.vpk".into(), version.as_bytes().to_vec()),
    ])
}

fn run(store: &Store, server: &Server, app: &str, mods: Option<u64>, asked: bool) -> Vec<Update> {
    let mut seen = Vec::new();
    let have = Have {
        app,
        mods,
        app_updates: true,
    };
    update::check_with(store, &server.net(), &have, asked, &mut |u| seen.push(u));
    seen
}

fn last(seen: &[Update]) -> Update {
    seen.last().unwrap().clone()
}

/// The list as GitHub's API gives it: the file itself, newer than the raw copy may be.
fn list_of(version: &str) -> String {
    format!(
        "{{\"schema\":1,\"stable\":null,\"beta\":{{\"version\":\"{version}\",\"url\":\"{}v{version}/app.exe\",\"size\":6,\"sha256\":\"{}\"}}}}",
        update::RELEASE_BASE,
        sha(b"MZ new")
    )
}

#[test]
fn a_press_reads_the_newest_lists_and_a_start_does_not() {
    let store = Store::new(temp("asked"));
    let server = Server::new();
    server.put("raw/release.json", list_of("1.0.0"));
    server.put("api/release.json", list_of("1.0.1"));
    server.put("releases/v1.0.1/app.exe", *b"MZ new");

    // on start: the raw files only
    let seen = run(&store, &server, "1.0.0", None, false);
    assert_eq!((last(&seen).state, last(&seen).stale), ("current", None));
    assert_eq!(server.take_asked(), ["raw/release.json"]);

    let seen = run(&store, &server, "1.0.0", None, true);
    assert_eq!(last(&seen).state, "restart", "{seen:?}");
    assert_eq!(last(&seen).version.as_deref(), Some("1.0.1"));
    assert_eq!(
        server.take_asked(),
        ["api/release.json", "releases/v1.0.1/app.exe"]
    );
}

#[test]
fn a_press_that_gets_no_fresh_list_says_so() {
    let store = Store::new(temp("stale"));
    let server = Server::new();
    server.publish(&small_pack("6.5.0-beta.8"), 1, "");
    server.put("raw/release.json", list_of("1.0.0"));
    // the API refuses (here: 404, as for the hourly limit any answer that is not the file)
    let seen = run(&store, &server, "1.0.0", Some(1), true);
    assert_eq!(
        (last(&seen).state, last(&seen).stale),
        ("current", Some(true)),
        "{seen:?}"
    );
    assert_eq!(
        server.take_asked(),
        [
            "api/release.json",
            "raw/release.json",
            "api/mods.json",
            "raw/mods.json"
        ]
    );
    // something that is not the list
    server.put("api/release.json", "{\"message\":\"rate limit\"}");
    server.put("api/mods.json", "<html>");
    let seen = run(&store, &server, "1.0.0", Some(1), true);
    assert_eq!(
        (last(&seen).state, last(&seen).stale),
        ("current", Some(true)),
        "{seen:?}"
    );

    // both fresh: a plain "current", and the raw files are not asked
    server.put("api/release.json", list_of("1.0.0"));
    server.put("api/mods.json", server.get("raw/mods.json").unwrap());
    server.take_asked();
    let seen = run(&store, &server, "1.0.0", Some(1), true);
    assert_eq!(
        (last(&seen).state, last(&seen).stale),
        ("current", None),
        "{seen:?}"
    );
    assert_eq!(server.take_asked(), ["api/release.json", "api/mods.json"]);

    // newer mods that the raw copy does not show yet
    let newer = server.publish_files(&small_pack("6.5.0-beta.9"), 2, "");
    server.put("api/mods.json", newer);
    assert_eq!(
        last(&run(&store, &server, "1.0.0", Some(1), false)).state,
        "current"
    );
    let seen = run(&store, &server, "1.0.0", Some(1), true);
    assert_eq!(last(&seen).state, "pack", "{seen:?}");
}

#[test]
fn a_press_without_a_connection_is_offline() {
    let store = Store::new(temp("asked offline"));
    let gone = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
    let net = Redirect {
        inner: HttpDownloader,
        server: format!("http://{gone}/"),
    };
    let have = Have {
        app: "1.0.0",
        mods: Some(1),
        app_updates: true,
    };
    let mut seen = Vec::new();
    update::check_with(&store, &net, &have, true, &mut |u| seen.push(u));
    assert_eq!(last(&seen).state, "offline", "{seen:?}");
}
