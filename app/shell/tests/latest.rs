//! The app's version rules, and which lists a check asks for. A server on this PC plays GitHub.
mod common;
use common::server::{Server, sha, temp};
use dlpack_core::download::HttpDownloader;
use dlpack_shell::update::{self, Have, Redirect, Store, Update};
use std::collections::BTreeMap;
use std::net::TcpListener;
use std::time::{Duration, Instant};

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
fn a_start_and_a_press_read_the_newest_lists() {
    for asked in [false, true] {
        let store = Store::new(temp(&format!("newest {asked}")));
        let server = Server::new();
        server.put("raw/release.json", list_of("1.0.0"));
        server.put("api/release.json", list_of("1.0.1"));
        server.put("releases/v1.0.1/app.exe", *b"MZ new");
        let seen = run(&store, &server, "1.0.0", None, asked);
        assert_eq!(last(&seen).state, "restart", "{seen:?}");
        assert_eq!(last(&seen).version.as_deref(), Some("1.0.1"));
        assert_eq!(
            server.take_asked(),
            ["api/release.json", "releases/v1.0.1/app.exe"]
        );
    }
}

#[test]
fn a_start_gets_mods_the_raw_list_does_not_show_yet() {
    let store = Store::new(temp("start mods"));
    let server = Server::new();
    server.put("api/release.json", list_of("1.0.0"));
    server.publish(&small_pack("6.5.0-beta.8"), 1, "");
    server.put(
        "api/mods.json",
        server.publish_files(&small_pack("6.5.0-beta.9"), 2, ""),
    );
    let seen = run(&store, &server, "1.0.0", Some(1), false);
    assert_eq!(
        (last(&seen).state, last(&seen).version.as_deref()),
        ("pack", Some("6.5.0-beta.9")),
        "{seen:?}"
    );
    let asked = server.take_asked();
    assert!(!asked.iter().any(|p| p.starts_with("raw/")), "{asked:?}");
}

#[test]
fn only_the_first_check_of_a_run_asks_the_api_by_itself() {
    let store = Store::new(temp("once"));
    let server = Server::new();
    server.put("api/release.json", list_of("1.0.0"));
    server.put("raw/release.json", list_of("1.0.0"));
    run(&store, &server, "1.0.0", None, false);
    assert_eq!(server.take_asked(), ["api/release.json"]);
    // a later check nobody asked for, of the same run, with a copy of the store
    run(&store.clone(), &server, "1.0.0", None, false);
    assert_eq!(server.take_asked(), ["raw/release.json"]);
    run(&store, &server, "1.0.0", None, true);
    assert_eq!(server.take_asked(), ["api/release.json"]);
}

/// The app's and the mods' lists on the raw side, and both on the API's.
fn published() -> Server {
    let server = Server::new();
    server.publish(&small_pack("6.5.0-beta.8"), 1, "");
    server.put("raw/release.json", list_of("1.0.0"));
    server.put("api/release.json", list_of("1.0.0"));
    server.put("api/mods.json", server.get("raw/mods.json").unwrap());
    server
}

#[test]
fn a_refusal_leaves_the_api_alone_for_an_hour() {
    for status in ["403 Forbidden", "429 Too Many Requests"] {
        let dir = temp(&format!("limit {}", &status[..3]));
        let server = published();
        server.refuse("api/release.json", status);
        // the start: the raw files, and nothing is said
        let seen = run(&Store::new(dir.clone()), &server, "1.0.0", Some(1), false);
        assert_eq!(
            (last(&seen).state, last(&seen).stale),
            ("current", None),
            "{seen:?}"
        );
        assert_eq!(
            server.take_asked(),
            ["api/release.json", "raw/release.json", "raw/mods.json"]
        );
        // the next start, and a press, which says the lists may be old
        let store = Store::new(dir.clone());
        run(&store, &server, "1.0.0", Some(1), false);
        assert_eq!(server.take_asked(), ["raw/release.json", "raw/mods.json"]);
        let seen = run(&store, &server, "1.0.0", Some(1), true);
        assert_eq!(last(&seen).stale, Some(true), "{seen:?}");
        assert_eq!(server.take_asked(), ["raw/release.json", "raw/mods.json"]);
    }
}

#[test]
fn the_api_is_asked_again_after_the_hour_and_after_a_clock_set_back() {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    for (name, refused, api) in [
        ("old", now - 3601, true),
        ("fresh", now - 3000, false),
        ("future", now + 86_400, true),
    ] {
        let store = Store::new(temp(name));
        store.change(|m| m.api_refused = refused).unwrap();
        let server = published();
        run(&store, &server, "1.0.0", None, false);
        let first = if api {
            "api/release.json"
        } else {
            "raw/release.json"
        };
        assert_eq!(server.take_asked(), [first], "{name}");
    }
}

#[test]
fn a_slow_api_is_given_up_for_both_lists() {
    let store = Store::new(temp("slow"));
    let server = published();
    server.delay("api/release.json", Duration::from_secs(20));
    let started = Instant::now();
    let seen = run(&store, &server, "1.0.0", Some(1), false);
    let took = started.elapsed();
    assert_eq!(
        (last(&seen).state, last(&seen).stale),
        ("current", None),
        "{seen:?}"
    );
    assert!(
        took >= Duration::from_secs(3) && took < Duration::from_secs(10),
        "{took:?}"
    );
    assert_eq!(
        server.take_asked(),
        ["api/release.json", "raw/release.json", "raw/mods.json"]
    );
    // slow is not a refusal: nothing is remembered
    assert_eq!(store.memory().api_refused, 0);
}

#[test]
fn a_start_without_a_connection_is_offline_and_remembers_nothing() {
    let store = Store::new(temp("start offline"));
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
    update::check(&store, &net, &have, &mut |u| seen.push(u));
    assert_eq!(
        (last(&seen).state, last(&seen).stale),
        ("offline", None),
        "{seen:?}"
    );
    assert_eq!(store.memory().api_refused, 0);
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
    // port 1, where nobody listens: a port that was free a moment ago may be another test's server by now
    let net = Redirect {
        inner: HttpDownloader,
        server: "http://127.0.0.1:1/".into(),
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

/// release.json as dlp-ship writes it: the stable entry and the beta one, either of which may be absent.
fn put_release(server: &Server, stable: Option<&str>, beta: Option<&str>) {
    let entry = |version: Option<&str>| {
        version.map_or_else(
            || "null".to_string(),
            |v| {
                let tag = format!("v{v}/app.exe");
                server.put(&format!("releases/{tag}"), b"MZ new".to_vec());
                common::server::entry(v, &tag, 6, &sha(b"MZ new"), "")
            },
        )
    };
    let list = format!(
        "{{\"schema\":1,\"stable\":{},\"beta\":{}}}",
        entry(stable),
        entry(beta)
    );
    server.put("raw/release.json", list);
}

#[test]
fn the_first_final_app_is_offered_to_a_beta_4_user() {
    let store = Store::new(temp("final"));
    let server = Server::new();
    put_release(&server, Some("1.0.0"), None);
    let found = last(&run(&store, &server, "1.0.0-beta.4", None, false));
    assert_eq!(
        (found.state, found.version.as_deref()),
        ("restart", Some("1.0.0"))
    );
    assert_eq!(store.staged_app("1.0.0-beta.4").unwrap().0, "1.0.0");
}

#[test]
fn a_final_app_is_not_offered_an_older_beta() {
    // alone, as release.json reads until the final version is announced, and beside the final one
    for stable in [None, Some("1.0.0")] {
        let store = Store::new(temp("no way back"));
        let server = Server::new();
        put_release(&server, stable, Some("1.0.0-beta.4"));
        let found = last(&run(&store, &server, "1.0.0", None, false));
        assert_eq!(found.state, "current", "{stable:?}: {found:?}");
        assert_eq!(
            server.take_asked(),
            ["api/release.json", "raw/release.json"],
            "nothing is downloaded"
        );
    }
}

#[test]
fn a_beta_that_was_waiting_is_not_put_over_the_final_app() {
    // beta.4 downloaded it, then the player got the final version by hand
    let store = Store::new(temp("waiting beta"));
    let server = Server::new();
    put_release(&server, None, Some("1.0.0-beta.5"));
    assert_eq!(
        last(&run(&store, &server, "1.0.0-beta.4", None, false)).state,
        "restart"
    );
    assert!(store.staged_app("1.0.0").is_none());
}

#[test]
fn the_final_app_still_gets_the_beta_pack() {
    // what mods.json asks for now, and what a later one may ask for
    for min in ["1.0.0-beta.4", "1.0.0"] {
        let store = Store::new(temp("beta pack"));
        let server = Server::new();
        put_release(&server, Some("1.0.0"), None);
        server.publish(&small_pack("6.5.0-beta.10"), 2, &format!(",\"minApp\":\"{min}\""));
        let found = last(&run(&store, &server, "1.0.0", Some(1), false));
        assert_eq!(
            (found.state, found.version.as_deref()),
            ("pack", Some("6.5.0-beta.10")),
            "{min}: {found:?}"
        );
    }
}
