//! The pictures of the settings, from a server on this PC that plays GitHub. No network.
mod common;
use common::server::{Server, commit, sha, temp};
use dlpack_core::download::{Downloader, HttpDownloader, Response};
use dlpack_shell::fetch::Index;
use dlpack_shell::previews::{self, List, Outcome, Pictures, Previews};
use dlpack_shell::update::{Redirect, Store, Update};
use serde_json::{Value, json};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::Duration;

/// `len` bytes that no other `fill` gives. Nothing here looks into a picture.
fn picture(fill: u32, len: usize) -> Vec<u8> {
    let mut x = fill.wrapping_mul(7919) + 1;
    (0..len)
        .map(|_| {
            x = x.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            (x >> 16) as u8
        })
        .collect()
}

fn setup(tag: &str) -> (Server, Store, Previews) {
    let store = Store::new(temp(tag));
    let previews = Previews::new(&store);
    (Server::new(), store, previews)
}

fn go() -> AtomicBool {
    AtomicBool::new(false)
}

/// One pass that nobody stops or listens to.
fn pass(previews: &Previews, server: &Server) -> Outcome {
    previews.run(&server.net(), &go(), &mut |_, _| {})
}

/// "light: brighter game, snow: off", which is quicker to compare.
fn said(p: &Pictures) -> String {
    let rows: Vec<String> =
        p.0.iter()
            .map(|(row, choices)| {
                let all: Vec<&str> = choices.iter().map(String::as_str).collect();
                format!("{row}: {}", all.join(" "))
            })
            .collect();
    rows.join(", ")
}

fn shown(previews: &Previews) -> String {
    said(&previews.pictures())
}

fn dir(store: &Store) -> PathBuf {
    store.dir.join("previews")
}

fn file(store: &Store, bytes: &[u8]) -> PathBuf {
    dir(store).join(format!("{}.webp", sha(bytes)))
}

fn names(dir: &Path) -> Vec<String> {
    let mut out: Vec<String> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    out.sort();
    out
}

/// What the folder holds when it holds these pictures and the list.
fn whole(pictures: &[&[u8]]) -> Vec<String> {
    let mut out: Vec<String> = pictures.iter().map(|p| format!("{}.webp", sha(p))).collect();
    out.push("previews.json".into());
    out.sort();
    out
}

fn saved_serial(store: &Store) -> Option<u64> {
    let bytes = std::fs::read(dir(store).join("previews.json")).ok()?;
    List::parse(&bytes).ok().map(|l| l.serial)
}

/// The pictures asked for since the last call, in order.
fn asked(server: &Server) -> Vec<String> {
    server
        .take_asked()
        .iter()
        .filter_map(|p| p.strip_prefix("commit/"))
        .map(|p| p.split_once("/previews/").unwrap().1.to_string())
        .collect()
}

fn url(serial: u64, path: &str) -> String {
    format!("commit/{}/previews/{path}", commit(serial))
}

/// The server, with something that happens each time a part of a picture was read.
struct Watched<F> {
    inner: Redirect<HttpDownloader>,
    after: F,
}

struct Body<'a, F> {
    inner: Box<dyn Read + 'a>,
    after: &'a F,
    url: String,
}

impl<F: Fn(&str)> Read for Body<'_, F> {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        // small parts, so that there is a middle
        let most = buffer.len().min(1000);
        let n = self.inner.read(&mut buffer[..most])?;
        (self.after)(&self.url);
        Ok(n)
    }
}

impl<F: Fn(&str)> Downloader for Watched<F> {
    fn get(&self, url: &str, from: u64) -> Result<Response<'_>, String> {
        let r = self.inner.get(url, from)?;
        if !url.ends_with(".webp") {
            return Ok(r);
        }
        Ok(Response {
            partial: r.partial,
            body: Box::new(Body {
                inner: r.body,
                after: &self.after,
                url: url.into(),
            }),
        })
    }

    fn pause(&self, time: Duration) {
        self.inner.pause(time);
    }
}

/// The connection is lost once `path` is asked for.
struct Lost {
    inner: Redirect<HttpDownloader>,
    path: &'static str,
}

impl Downloader for Lost {
    fn get(&self, url: &str, from: u64) -> Result<Response<'_>, String> {
        if url.ends_with(self.path) {
            return Err("error sending request".into());
        }
        self.inner.get(url, from)
    }
}

/// The server, with something that happens before each answer.
struct Before<F> {
    inner: Redirect<HttpDownloader>,
    first: F,
}

impl<F: Fn(&str)> Downloader for Before<F> {
    fn get(&self, url: &str, from: u64) -> Result<Response<'_>, String> {
        (self.first)(url);
        self.inner.get(url, from)
    }
}

// ---- the list

fn list() -> Value {
    json!({"schema": 1, "serial": 1, "commit": "0123456789abcdef0123456789abcdef01234567", "files": [
        {"path": "light/game.webp", "size": 59902, "sha256": sha(b"a"), "build": 6956,
            "with": {"addons/pak05_dir.vpk": sha(b"m")}},
        {"path": "light/brighter.webp", "size": 61000, "sha256": sha(b"b")},
        {"path": "fov/1.78.webp", "size": 97000, "sha256": sha(b"c"), "build": 6956, "with": {}},
        {"path": "mod-flat-hp-bars/on.webp", "size": 1, "sha256": sha(b"d")},
    ]})
}

fn parse(v: &Value) -> Result<List, dlpack_shell::update::NoList> {
    List::parse(v.to_string().as_bytes())
}

#[test]
fn a_list_as_it_is_published_is_read() {
    let read = parse(&list()).unwrap();
    assert_eq!(read.serial, 1);
    let files: Vec<_> = read.files.iter().map(|f| (f.row(), f.choice(), f.size)).collect();
    assert_eq!(
        files,
        [
            ("light", "game", 59902),
            ("light", "brighter", 61000),
            ("fov", "1.78", 97000),
            ("mod-flat-hp-bars", "on", 1),
        ]
    );
    let mut bytes = b"\xef\xbb\xbf".to_vec();
    bytes.extend(list().to_string().into_bytes());
    assert_eq!(List::parse(&bytes).unwrap(), read);
}

#[test]
fn what_the_app_does_not_know_is_read_past() {
    let mut v = list();
    v["note"] = json!({"any": ["thing"]});
    v["files"][0]["build"] = json!("a word");
    v["files"][0]["with"] = json!(7);
    v["files"][1]["shot"] = json!(null);
    v["files"][3]["path"] = json!("a-row-of-tomorrow/new.choice-2.webp");
    let read = parse(&v).unwrap();
    assert_eq!(
        (read.files[3].row(), read.files[3].choice()),
        ("a-row-of-tomorrow", "new.choice-2")
    );
    v["files"] = json!([]);
    assert!(parse(&v).unwrap().files.is_empty());
}

#[test]
fn a_hash_in_capitals_is_the_same_hash() {
    let mut v = list();
    v["files"][0]["sha256"] = json!(sha(b"a").to_uppercase());
    assert_eq!(parse(&v), parse(&list()));
}

#[test]
fn one_thing_wrong_and_the_whole_list_is_refused() {
    let refused = |what: &str, change: &dyn Fn(&mut Value)| {
        let mut v = list();
        change(&mut v);
        assert!(parse(&v).is_err(), "{what}");
    };
    let keys = [
        (
            "schema",
            vec![json!(0), json!(2), json!("1"), json!(1.0), json!(null)],
        ),
        ("serial", vec![json!(0), json!(-1), json!("1"), json!(1.5)]),
        (
            "commit",
            vec![
                json!(""),
                json!("main"),
                json!("0".repeat(39)),
                json!("0".repeat(41)),
                json!("g".repeat(40)),
                json!(1),
            ],
        ),
        ("files", vec![json!(null), json!({}), json!([1])]),
    ];
    for (key, values) in keys {
        refused(key, &|v| _ = v.as_object_mut().unwrap().remove(key));
        for bad in values {
            refused(&format!("{key} {bad}"), &|v| v[key] = bad.clone());
        }
    }
    let keys = [
        (
            "size",
            vec![json!(0), json!(-1), json!(400_001), json!("5"), json!(5.5)],
        ),
        (
            "sha256",
            vec![
                json!(""),
                json!("0".repeat(63)),
                json!("0".repeat(65)),
                json!("x".repeat(64)),
                json!(5),
            ],
        ),
        (
            "path",
            [
                "",
                "light",
                "light.webp",
                "light/",
                "light/.webp",
                "/light.webp",
                "/light/game.webp",
                "light/game",
                "light/game.png",
                "light/game.webp ",
                "light/game.WEBP",
                "light/game.webp.exe",
                "Light/game.webp",
                "light/Game.webp",
                "li.ght/game.webp",
                "li ght/game.webp",
                "light/ga me.webp",
                "light/ga_me.webp",
                "light/a/game.webp",
                "light//game.webp",
                "light\\game.webp",
                "../light/game.webp",
                "../game.webp",
                "light/../game.webp",
                "light/..webp",
                "light/a..b.webp",
                "light/%2e%2e.webp",
                "light/spiel\u{e4}.webp",
                "light/game.webp?x",
                "c:light/game.webp",
            ]
            .map(Value::from)
            .to_vec(),
        ),
    ];
    for (key, values) in keys {
        refused(key, &|v| _ = v["files"][0].as_object_mut().unwrap().remove(key));
        for bad in values {
            refused(&format!("{key} {bad}"), &|v| v["files"][0][key] = bad.clone());
        }
    }
    refused("a path twice", &|v| {
        v["files"][1]["path"] = json!("light/game.webp")
    });

    for text in ["", "null", "[]", "404: Not Found"] {
        assert!(List::parse(text.as_bytes()).is_err(), "{text}");
    }
    let text = list().to_string();
    assert!(List::parse(&text.as_bytes()[..text.len() - 5]).is_err());
}

#[test]
fn a_list_may_be_as_large_as_the_limits_and_no_larger() {
    let of = |count: usize, size: u64| {
        let files: Vec<Value> = (0..count)
            .map(|i| json!({"path": format!("row/{i}.webp"), "size": size, "sha256": sha(b"x")}))
            .collect();
        let mut v = list();
        v["files"] = json!(files);
        v
    };
    assert!(parse(&of(200, 100_000)).is_ok(), "200 files, 20 MB");
    assert!(parse(&of(201, 1)).is_err(), "201 files");
    assert!(parse(&of(50, 400_000)).is_ok(), "400 KB each, 20 MB");
    assert!(parse(&of(200, 100_001)).is_err(), "more than 20 MB");
    // the app reads no more than this of an answer, so a longer list would never arrive whole
    let mut text = list().to_string();
    text.push_str(&" ".repeat(256 * 1024 - text.len()));
    assert!(List::parse(text.as_bytes()).is_ok(), "256 KB");
    text.push(' ');
    assert!(List::parse(text.as_bytes()).is_err(), "more than 256 KB");
}

#[test]
fn the_list_of_mods_and_the_list_of_pictures_stay_apart() {
    let mut mods = json!({"schema": 1, "serial": 1, "commit": "c".repeat(40), "pack": "1.0.0", "files": [
        {"path": "manifest.json", "size": 5, "sha256": sha(b"m")}]});
    assert!(Index::parse(mods.to_string().as_bytes()).is_ok());
    assert!(parse(&mods).is_err());
    assert!(Index::parse(list().to_string().as_bytes()).is_err());
    // why the pictures have a list of their own: the apps that are out call this one damaged
    let picture = list()["files"][0].clone();
    mods["files"].as_array_mut().unwrap().push(picture);
    assert!(Index::parse(mods.to_string().as_bytes()).is_err());

    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    if let Ok(bytes) = std::fs::read(repo.join("mods.json")) {
        let index = Index::parse(&bytes).unwrap_or_else(|e| panic!("{e:?}"));
        assert!(!index.files.iter().any(|f| f.path.ends_with(".webp")));
        assert!(List::parse(&bytes).is_err());
    }
}

/// When only pictures change, this is what shows that the app can read them.
#[test]
fn the_repository_s_own_list_is_one_the_app_takes() {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../previews.json");
    if !file.exists() {
        return;
    }
    let bytes = std::fs::read(file).unwrap();
    List::parse(&bytes).unwrap_or_else(|e| panic!("{e:?}"));
}

// ---- fetching

#[test]
fn nothing_is_touched_before_the_first_call() {
    let (_, store, _) = setup("untouched");
    assert!(names(&store.dir).is_empty());
    let gone = Store::new(store.dir.join("not/there"));
    assert_eq!(shown(&Previews::new(&gone)), "");
    assert!(!gone.dir.exists());
}

#[test]
fn the_first_pass_gets_every_picture_in_the_list_s_order() {
    let (server, store, previews) = setup("first");
    let (a, b, c, d) = (
        picture(1, 900),
        picture(2, 800),
        picture(3, 700),
        picture(4, 90_000),
    );
    server.publish_previews(
        &[
            ("light/sol", &a),
            ("fov/3", &b),
            ("light/game", &c),
            ("a-row-of-tomorrow/1.5", &d),
        ]
        .map(|(p, x)| (format!("{p}.webp"), x))
        .each_ref()
        .map(|(p, x)| (p.as_str(), x.as_slice())),
        1,
    );
    let mut told = Vec::new();
    let done = previews.run(&server.net(), &go(), &mut |p, rows| {
        // the list comes last, and whoever is told may ask back at once
        assert_eq!(saved_serial(&store), None);
        assert_eq!(&previews.pictures(), p);
        assert!(previews.read(&rows[0], "none").is_none());
        told.push((said(p), rows.join(" ")));
    });
    assert_eq!(done, Outcome::Complete);
    let all = "a-row-of-tomorrow: 1.5, fov: 3, light: game sol";
    let told: Vec<(&str, &str)> = told.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
    assert_eq!(
        told,
        [
            ("fov: 3", "fov"),
            ("fov: 3, light: game sol", "light"),
            (all, "a-row-of-tomorrow"),
        ]
    );
    assert_eq!(
        asked(&server),
        [
            "light/sol.webp",
            "fov/3.webp",
            "light/game.webp",
            "a-row-of-tomorrow/1.5.webp"
        ]
    );
    assert_eq!(names(&dir(&store)), whole(&[&a, &b, &c, &d]));
    assert_eq!(previews.read("light", "sol"), Some(a));
    assert_eq!(previews.read("a-row-of-tomorrow", "1.5"), Some(d));
    assert_eq!(previews.read("light", "brighter"), None);
    assert_eq!(previews.read("snow", "off"), None);

    // the next start: read from the disk, and only the list is asked for
    let next = Previews::new(&store);
    assert_eq!(shown(&next), all);
    assert_eq!(pass(&next, &server), Outcome::Complete);
    assert_eq!(server.take_asked(), ["raw/previews.json"]);
    // nothing but the pictures' own folder
    assert_eq!(names(&store.dir), ["previews"]);
}

#[test]
fn the_same_picture_under_two_names_is_fetched_and_kept_once() {
    let (server, store, previews) = setup("twice");
    let (a, b) = (picture(1, 900), picture(2, 800));
    let text = server
        .publish_preview_files(
            &[
                ("light/sol.webp", &a),
                ("solc/richer.webp", &b),
                ("solc/today.webp", &a),
            ],
            1,
        )
        // hashes in capitals name the same files
        .replacen(&sha(&a), &sha(&a).to_uppercase(), 1);
    server.put("raw/previews.json", text);
    assert_eq!(pass(&previews, &server), Outcome::Complete);
    assert_eq!(asked(&server), ["light/sol.webp", "solc/richer.webp"]);
    assert_eq!(names(&dir(&store)), whole(&[&a, &b]));
    assert_eq!(shown(&previews), "light: sol, solc: richer today");
    assert_eq!(previews.read("light", "sol"), previews.read("solc", "today"));
}

#[test]
fn a_download_cut_off_once_is_tried_again() {
    let (server, store, previews) = setup("cut");
    let a = picture(1, 90_000);
    server.publish_previews(&[("light/game.webp", &a)], 1);
    server.cut(&url(1, "light/game.webp"), 1);
    assert_eq!(pass(&previews, &server), Outcome::Complete);
    assert_eq!(asked(&server).len(), 2);
    assert_eq!(names(&dir(&store)), whole(&[&a]));
}

#[test]
fn what_does_not_arrive_holds_back_its_row_only() {
    let (a, b, c) = (picture(1, 90_000), picture(2, 800), picture(3, 700));
    type Break = fn(&Server, &str);
    let ways: [(&str, usize, Break); 4] = [
        ("cut off every time", 3, |s, p| s.cut(p, 1000)),
        ("other bytes", 3, |s, p| s.put(p, picture(9, 90_000))),
        ("too long", 3, |s, p| s.put(p, picture(1, 90_001))),
        // asking again does not help
        ("not there", 1, |s, p| s.remove(p)),
    ];
    for (what, tries, spoil) in ways {
        let (server, store, previews) = setup("spoilt");
        let files: [(&str, &[u8]); 3] = [
            ("light/game.webp", &a),
            ("light/sol.webp", &b),
            ("fov/3.webp", &c),
        ];
        server.publish_previews(&files, 1);
        spoil(&server, &url(1, "light/game.webp"));
        let done = pass(&previews, &server);
        assert!(matches!(done, Outcome::NotComplete(_)), "{what}: {done:?}");
        let mut want = vec!["light/game.webp"; tries];
        want.extend(["light/sol.webp", "fov/3.webp"]);
        assert_eq!(asked(&server), want, "{what}");
        assert_eq!(shown(&previews), "fov: 3", "{what}");
        assert_eq!(previews.read("light", "sol"), None, "{what}");
        // nothing half left, and no list that says all is there
        let mut left = whole(&[&b, &c]);
        left.retain(|n| n != "previews.json");
        assert_eq!(names(&dir(&store)), left, "{what}");

        // the next start gets the rest
        server.cut(&url(1, "light/game.webp"), 0);
        server.publish_previews(&files, 1);
        let next = Previews::new(&store);
        assert_eq!(pass(&next, &server), Outcome::Complete, "{what}");
        assert_eq!(asked(&server), ["light/game.webp"], "{what}");
        assert_eq!(names(&dir(&store)), whole(&[&a, &b, &c]), "{what}");
    }
}

#[test]
fn without_a_connection_what_is_here_stays() {
    let (server, store, previews) = setup("offline");
    let (a, b, c) = (picture(1, 900), picture(2, 800), picture(3, 700));
    // port 1, where nobody listens: a port that was free a moment ago may be another test's server by now
    let nobody = Redirect {
        inner: HttpDownloader,
        server: "http://127.0.0.1:1/".into(),
    };
    assert_eq!(previews.run(&nobody, &go(), &mut |_, _| {}), Outcome::Offline);
    assert!(!dir(&store).exists());

    // lost in the middle: nothing more is asked for
    server.publish_previews(
        &[("light/game.webp", &a), ("fov/3.webp", &b), ("snow/off.webp", &c)],
        1,
    );
    let lost = Lost {
        inner: server.net(),
        path: "fov/3.webp",
    };
    assert_eq!(previews.run(&lost, &go(), &mut |_, _| {}), Outcome::Offline);
    assert_eq!(asked(&server), ["light/game.webp"]);
    assert_eq!(shown(&previews), "light: game");
    assert_eq!(saved_serial(&store), None);

    assert_eq!(pass(&previews, &server), Outcome::Complete);
    let next = Previews::new(&store);
    assert_eq!(next.run(&nobody, &go(), &mut |_, _| {}), Outcome::Offline);
    assert_eq!(shown(&next), "fov: 3, light: game, snow: off");
}

#[test]
fn a_list_that_is_missing_or_damaged_changes_nothing() {
    let (server, store, previews) = setup("nolist");
    assert!(matches!(pass(&previews, &server), Outcome::NoList(_)));
    assert!(!dir(&store).exists());
    let (a, b) = (picture(1, 900), picture(2, 800));
    server.publish_previews(&[("light/game.webp", &a), ("fov/3.webp", &b)], 1);
    assert_eq!(pass(&previews, &server), Outcome::Complete);
    for text in ["not a list", "{\"schema\":2,\"serial\":9}"] {
        server.put("raw/previews.json", text);
        std::fs::remove_file(file(&store, &a)).unwrap();
        // the saved list still says where its own pictures are
        assert!(matches!(pass(&previews, &server), Outcome::NoList(_)));
        assert_eq!(shown(&previews), "fov: 3, light: game");
        assert_eq!(saved_serial(&store), Some(1));
    }
}

#[test]
fn a_folder_that_cannot_be_written_ends_the_pass() {
    let (server, store, previews) = setup("disk");
    let (a, b) = (picture(1, 900), picture(2, 800));
    server.publish_previews(&[("light/game.webp", &a), ("fov/3.webp", &b)], 1);
    // a file where the folder should be
    std::fs::write(dir(&store), "mine").unwrap();
    assert!(matches!(pass(&previews, &server), Outcome::Disk(_)));
    assert_eq!(asked(&server), ["light/game.webp"]);
    assert_eq!(shown(&previews), "");
    assert_eq!(std::fs::read(dir(&store)).unwrap(), b"mine");
    std::fs::remove_file(dir(&store)).unwrap();
    assert_eq!(pass(&previews, &server), Outcome::Complete);
}

#[test]
fn a_folder_in_the_place_of_a_file_is_left_alone() {
    let (server, store, previews) = setup("folder");
    let (a, b) = (picture(1, 900), picture(2, 800));
    server.publish_previews(&[("light/game.webp", &a), ("fov/3.webp", &b)], 1);
    std::fs::create_dir_all(file(&store, &a)).unwrap();
    std::fs::write(file(&store, &a).join("mine.txt"), "mine").unwrap();
    assert!(matches!(pass(&previews, &server), Outcome::NotComplete(_)));
    assert_eq!(shown(&previews), "fov: 3");
    assert!(file(&store, &a).join("mine.txt").exists());
    // an empty one is nobody's
    std::fs::remove_file(file(&store, &a).join("mine.txt")).unwrap();
    // and one in the place of the list
    std::fs::create_dir_all(dir(&store).join("previews.json/x")).unwrap();
    assert!(matches!(pass(&previews, &server), Outcome::Disk(_)));
    assert_eq!(shown(&previews), "fov: 3, light: game");
    assert!(!names(&dir(&store)).iter().any(|n| n.ends_with(".part")));
}

#[test]
fn what_is_missing_on_the_disk_is_fetched_again() {
    let (server, store, previews) = setup("deleted");
    let (a, b, c) = (picture(1, 900), picture(2, 800), picture(3, 700));
    server.publish_previews(
        &[
            ("light/game.webp", &a),
            ("light/sol.webp", &b),
            ("fov/3.webp", &c),
        ],
        4,
    );
    assert_eq!(pass(&previews, &server), Outcome::Complete);
    asked(&server);

    // one deleted, one cut short, by hand
    std::fs::remove_file(file(&store, &a)).unwrap();
    std::fs::write(file(&store, &c), &c[..100]).unwrap();
    let next = Previews::new(&store);
    assert_eq!(shown(&next), "");
    assert_eq!(next.read("light", "sol"), None);
    // an older list on GitHub's side does not keep them from coming back
    server.put(
        "raw/previews.json",
        server.publish_preview_files(&[("old/x.webp", &b)], 3),
    );
    assert_eq!(pass(&next, &server), Outcome::Complete);
    assert_eq!(asked(&server), ["light/game.webp", "fov/3.webp"]);
    assert_eq!(shown(&next), "fov: 3, light: game sol");
    assert_eq!(saved_serial(&store), Some(4));

    // the saved list damaged: the pictures are still good
    std::fs::write(dir(&store).join("previews.json"), "{").unwrap();
    server.publish_previews(
        &[
            ("light/game.webp", &a),
            ("light/sol.webp", &b),
            ("fov/3.webp", &c),
        ],
        4,
    );
    let next = Previews::new(&store);
    assert_eq!(shown(&next), "");
    assert_eq!(pass(&next, &server), Outcome::Complete);
    assert!(asked(&server).is_empty());
    assert_eq!(saved_serial(&store), Some(4));
}

#[test]
fn a_damaged_picture_is_found_when_it_is_opened() {
    let (server, store, previews) = setup("opened");
    let (a, b, c) = (picture(1, 900), picture(2, 800), picture(3, 700));
    server.publish_previews(
        &[
            ("light/sol.webp", &a),
            ("light/game.webp", &b),
            ("solc/today.webp", &a),
            ("fov/3.webp", &c),
        ],
        1,
    );
    assert_eq!(pass(&previews, &server), Outcome::Complete);
    asked(&server);
    // the size still fits, so nothing sees it before
    std::fs::write(file(&store, &a), picture(9, 900)).unwrap();
    assert_eq!(shown(&previews), "fov: 3, light: game sol, solc: today");
    assert_eq!(previews.read("light", "sol"), None);
    assert!(!file(&store, &a).exists());
    assert_eq!(shown(&previews), "fov: 3");
    assert_eq!(previews.read("light", "game"), None);
    assert_eq!(previews.read("fov", "3"), Some(c.clone()));

    let mut told = Vec::new();
    let done = previews.run(&server.net(), &go(), &mut |p, rows| {
        told.push((said(p), rows.join(" ")));
    });
    assert_eq!(done, Outcome::Complete);
    assert_eq!(asked(&server), ["light/sol.webp"]);
    assert_eq!(
        told,
        [(
            "fov: 3, light: game sol, solc: today".to_string(),
            "light solc".to_string()
        )]
    );
    assert_eq!(previews.read("light", "sol"), Some(a));

    // gone since the last look
    std::fs::remove_file(file(&store, &c)).unwrap();
    assert_eq!(previews.read("fov", "3"), None);
    assert_eq!(shown(&previews), "light: game sol, solc: today");
}

#[test]
fn an_older_or_equal_list_is_ignored() {
    let (server, store, previews) = setup("stale");
    let (a, b) = (picture(1, 900), picture(2, 800));
    server.publish_previews(&[("light/game.webp", &a)], 5);
    assert_eq!(pass(&previews, &server), Outcome::Complete);
    asked(&server);
    // the CDN may give the list from before for some minutes, and the same number never means something new
    for serial in [4, 5] {
        server.publish_previews(&[("light/game.webp", &b), ("fov/3.webp", &b)], serial);
        for p in [&previews, &Previews::new(&store)] {
            assert_eq!(pass(p, &server), Outcome::Complete);
            assert!(asked(&server).is_empty());
            assert_eq!(shown(p), "light: game");
        }
        assert_eq!(saved_serial(&store), Some(5));
        assert_eq!(names(&dir(&store)), whole(&[&a]));
    }
}

#[test]
fn a_newer_list_takes_over_row_by_row() {
    let (server, store, previews) = setup("newer");
    let (a1, b1, a2, b2) = (
        picture(1, 900),
        picture(2, 800),
        picture(11, 910),
        picture(12, 810),
    );
    let (fov, gone, new) = (picture(3, 700), picture(4, 600), picture(5, 500));
    server.publish_previews(
        &[
            ("light/game.webp", &a1),
            ("light/sol.webp", &b1),
            ("fov/3.webp", &fov),
            ("snow/off.webp", &gone),
        ],
        1,
    );
    assert_eq!(pass(&previews, &server), Outcome::Complete);
    asked(&server);

    // light has new pictures and one more, snow is dropped, farz is added
    let c2 = picture(13, 820);
    let files: [(&str, &[u8]); 5] = [
        ("light/game.webp", &a2),
        ("light/sol.webp", &b2),
        ("light/brighter.webp", &c2),
        ("fov/3.webp", &fov),
        ("farz/6000.webp", &new),
    ];
    server.publish_previews(&files, 2);
    server.remove(&url(2, "light/brighter.webp"));
    let mut told = Vec::new();
    let done = previews.run(&server.net(), &go(), &mut |p, rows| {
        told.push((said(p), rows.join(" ")));
        // never one of the new ones beside one of the old ones
        assert_eq!(previews.read("light", "game"), Some(a1.clone()));
        assert_eq!(previews.read("light", "sol"), Some(b1.clone()));
        assert_eq!(previews.read("snow", "off"), None);
    });
    assert!(matches!(done, Outcome::NotComplete(_)), "{done:?}");
    let told: Vec<(&str, &str)> = told.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
    assert_eq!(
        told,
        [
            // what the new list drops goes at once
            ("fov: 3, light: game sol", ""),
            ("farz: 6000, fov: 3, light: game sol", "farz"),
        ]
    );
    // the old list and everything it names is still there for the next start
    assert_eq!(saved_serial(&store), Some(1));
    assert!(file(&store, &a1).exists() && file(&store, &gone).exists());
    asked(&server);

    server.publish_previews(&files, 2);
    let mut told = Vec::new();
    let done = previews.run(&server.net(), &go(), &mut |p, rows| {
        told.push((said(p), rows.join(" ")))
    });
    assert_eq!(done, Outcome::Complete);
    assert_eq!(asked(&server), ["light/brighter.webp"]);
    let all = "farz: 6000, fov: 3, light: brighter game sol";
    assert_eq!(told, [(all.to_string(), "light".to_string())]);
    assert_eq!(previews.read("light", "game"), Some(a2.clone()));
    assert_eq!(previews.read("light", "sol"), Some(b2.clone()));
    // what only the old list named is gone
    assert_eq!(names(&dir(&store)), whole(&[&a2, &b2, &c2, &fov, &new]));
    assert_eq!(saved_serial(&store), Some(2));
    assert_eq!(shown(&Previews::new(&store)), all);
}

#[test]
fn a_row_with_the_same_choices_but_other_pictures_is_told_too() {
    let (server, _store, previews) = setup("same-choices");
    let (a, b) = (picture(1, 900), picture(2, 800));
    server.publish_previews(&[("fov/3.webp", &a)], 1);
    assert_eq!(pass(&previews, &server), Outcome::Complete);
    server.publish_previews(&[("fov/3.webp", &b)], 2);
    let mut told = Vec::new();
    previews.run(&server.net(), &go(), &mut |p, rows| {
        told.push((said(p), rows.join(" ")));
        assert_eq!(previews.read("fov", "3"), Some(b.clone()));
    });
    assert_eq!(told, [("fov: 3".to_string(), "fov".to_string())]);
}

#[test]
fn a_newer_list_that_was_seen_is_not_forgotten_for_an_older_one() {
    let (server, store, previews) = setup("seen");
    let (a, b, c) = (picture(1, 900), picture(2, 800), picture(3, 700));
    server.publish_previews(&[("light/game.webp", &a)], 1);
    assert_eq!(pass(&previews, &server), Outcome::Complete);
    server.publish_previews(&[("fov/3.webp", &b), ("fov/2.webp", &c)], 3);
    server.remove(&url(3, "fov/2.webp"));
    assert!(matches!(pass(&previews, &server), Outcome::NotComplete(_)));
    server.put(&url(3, "fov/2.webp"), c.clone());
    server.publish_previews(&[("snow/off.webp", &a)], 2);
    assert_eq!(pass(&previews, &server), Outcome::Complete);
    assert_eq!(shown(&previews), "fov: 2 3");
    assert_eq!(saved_serial(&store), Some(3));
}

#[test]
fn an_empty_list_takes_every_picture_off() {
    let (server, store, previews) = setup("empty");
    let a = picture(1, 900);
    server.publish_previews(&[("light/game.webp", &a)], 1);
    assert_eq!(pass(&previews, &server), Outcome::Complete);
    server.publish_previews(&[], 2);
    let mut told = Vec::new();
    let done = previews.run(&server.net(), &go(), &mut |p, _| told.push(said(p)));
    assert_eq!((done, told), (Outcome::Complete, vec![String::new()]));
    assert_eq!(previews.read("light", "game"), None);
    assert_eq!(names(&dir(&store)), ["previews.json"]);
    assert_eq!(saved_serial(&store), Some(2));
}

#[test]
fn tidying_takes_only_what_the_app_put_there() {
    let (server, store, previews) = setup("tidy");
    let (a, b) = (picture(1, 900), picture(2, 800));
    let at = dir(&store);
    std::fs::create_dir_all(at.join("folder")).unwrap();
    std::fs::create_dir_all(at.join(format!("{}.webp", sha(b"a folder")))).unwrap();
    let old = format!("{}.webp", sha(&b));
    for name in [
        &old,
        "previews.json.new",
        "x.77.part",
        "mine.txt",
        "mine.webp",
        &format!("folder/{old}"),
        "folder/x.part",
    ] {
        std::fs::write(at.join(name), &b).unwrap();
    }
    std::fs::write(store.dir.join("memory.json.new"), "x").unwrap();
    // half files go in any case, a picture only when the list is saved
    assert!(matches!(pass(&previews, &server), Outcome::NoList(_)));
    assert!(at.join(&old).exists() && !at.join("x.77.part").exists());
    server.publish_previews(&[("light/game.webp", &a)], 1);
    assert_eq!(pass(&previews, &server), Outcome::Complete);
    let mut left = whole(&[&a]);
    left.extend([
        "folder".into(),
        "mine.txt".into(),
        "mine.webp".into(),
        format!("{}.webp", sha(b"a folder")),
    ]);
    left.sort();
    assert_eq!(names(&at), left);
    assert_eq!(names(&at.join("folder")).len(), 2);
    assert!(store.dir.join("memory.json.new").exists());
}

// ---- stopping, and two at a time

#[test]
fn a_stopped_pass_leaves_no_half_file_and_goes_on_later() {
    let (server, store, previews) = setup("stop");
    let (a, b, c) = (picture(1, 900), picture(2, 300_000), picture(3, 700));
    server.publish_previews(
        &[("light/game.webp", &a), ("fov/3.webp", &b), ("snow/off.webp", &c)],
        1,
    );
    // set before the start: nothing is asked for
    let stop = AtomicBool::new(true);
    assert_eq!(
        previews.run(&server.net(), &stop, &mut |_, _| {}),
        Outcome::Stopped
    );
    assert!(server.take_asked().is_empty() && !dir(&store).exists());

    // in the middle of the second file
    let stop = go();
    let after = AtomicU32::new(0);
    let net = Watched {
        inner: server.net(),
        after: |url: &str| {
            if url.ends_with("fov/3.webp") {
                assert!(names(&dir(&store)).iter().any(|n| n.ends_with(".part")));
                stop.store(true, Ordering::SeqCst);
                after.fetch_add(1, Ordering::SeqCst);
            }
        },
    };
    assert_eq!(previews.run(&net, &stop, &mut |_, _| {}), Outcome::Stopped);
    assert_eq!(
        after.load(Ordering::SeqCst),
        1,
        "nothing more is read once it was stopped"
    );
    assert_eq!(names(&dir(&store)), [format!("{}.webp", sha(&a))]);
    assert_eq!(shown(&previews), "light: game");
    assert_eq!(asked(&server), ["light/game.webp", "fov/3.webp"]);

    assert_eq!(pass(&previews, &server), Outcome::Complete);
    assert_eq!(asked(&server), ["fov/3.webp", "snow/off.webp"]);
    assert_eq!(names(&dir(&store)), whole(&[&a, &b, &c]));
}

#[test]
fn a_pass_stopped_after_its_last_file_does_not_save_the_list() {
    let (server, store, previews) = setup("stop-last");
    let a = picture(1, 900);
    server.publish_previews(&[("light/game.webp", &a)], 1);
    let stop = go();
    let done = previews.run(&server.net(), &stop, &mut |_, _| {
        stop.store(true, Ordering::SeqCst)
    });
    assert_eq!(done, Outcome::Stopped);
    assert_eq!(names(&dir(&store)), [format!("{}.webp", sha(&a))]);
}

#[test]
fn one_pass_at_a_time() {
    let (server, _store, previews) = setup("busy");
    let a = picture(1, 900);
    server.publish_previews(&[("light/game.webp", &a)], 1);
    let mut second = None;
    let first = previews.run(&server.net(), &go(), &mut |_, _| {
        std::thread::scope(|s| {
            second = Some(s.spawn(|| pass(&previews, &server)).join().unwrap());
        });
    });
    assert_eq!((first, second), (Outcome::Complete, Some(Outcome::Busy)));
    assert_eq!(asked(&server).len(), 1);
    assert_eq!(pass(&previews, &server), Outcome::Complete);
}

#[test]
fn reading_goes_on_while_passes_replace_the_pictures() {
    let (server, _store, previews) = setup("threads");
    let of = |serial: u32| (picture(serial * 2, 3000), picture(serial * 2 + 1, 3000));
    let publish = |serial: u32| {
        let (a, b) = of(serial);
        server.publish_previews(&[("light/game.webp", &a), ("light/sol.webp", &b)], serial.into());
    };
    publish(1);
    assert_eq!(pass(&previews, &server), Outcome::Complete);
    let over = go();
    std::thread::scope(|s| {
        for (choice, second) in [("game", false), ("sol", true)] {
            let (over, previews) = (&over, &previews);
            s.spawn(move || {
                let mut last = 1;
                while !over.load(Ordering::SeqCst) {
                    // there at every moment, and never one from before the last one seen
                    let got = previews.read("light", choice).expect("the row lost its picture");
                    last = (last..=12)
                        .find(|&n| got == if second { of(n).1 } else { of(n).0 })
                        .expect("not a picture of any list, or an old one again");
                    assert_eq!(said(&previews.pictures()), "light: game sol");
                }
            });
        }
        let passes = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            for serial in 2..=12 {
                publish(serial);
                assert_eq!(pass(&previews, &server), Outcome::Complete);
            }
        }));
        over.store(true, Ordering::SeqCst);
        passes.unwrap();
    });
}

// ---- taking them away

#[test]
fn remove_takes_the_folder_and_nothing_else() {
    let (server, store, previews) = setup("remove");
    let a = picture(1, 900);
    server.publish_previews(&[("light/game.webp", &a)], 1);
    assert!(previews.remove(), "there is nothing yet");
    assert_eq!(pass(&previews, &server), Outcome::Complete);
    std::fs::create_dir_all(store.dir.join("sets")).unwrap();
    std::fs::write(store.dir.join("memory.json"), "{}").unwrap();
    assert!(previews.remove());
    assert_eq!(shown(&previews), "");
    assert_eq!(previews.read("light", "game"), None);
    assert_eq!(names(&store.dir), ["memory.json", "sets"]);
    // a later pass begins from nothing
    assert_eq!(pass(&previews, &server), Outcome::Complete);
    assert_eq!(shown(&previews), "light: game");
}

#[test]
fn a_running_pass_brings_nothing_back_after_a_removal() {
    let (a, b, c) = (picture(1, 900), picture(2, 300_000), picture(3, 700));
    let files: [(&str, &[u8]); 3] = [("light/game.webp", &a), ("fov/3.webp", &b), ("snow/off.webp", &c)];
    // between two files
    let (server, store, previews) = setup("remove-between");
    server.publish_previews(&files, 1);
    let done = previews.run(&server.net(), &go(), &mut |_, _| {
        previews.remove();
    });
    assert_eq!(done, Outcome::Stopped);
    assert!(!dir(&store).exists());
    assert_eq!(asked(&server), ["light/game.webp"]);
    assert_eq!(shown(&previews), "");

    // after the last one, before the list is saved
    let (server, store, previews) = setup("remove-last");
    server.publish_previews(&files[..1], 1);
    let done = previews.run(&server.net(), &go(), &mut |_, _| {
        previews.remove();
    });
    assert_eq!(done, Outcome::Stopped);
    assert!(!dir(&store).exists());

    // in the middle of one, on another thread as the window does it
    let (server, store, previews) = setup("remove-middle");
    server.publish_previews(&files, 1);
    let once = go();
    let net = Watched {
        inner: server.net(),
        after: |url: &str| {
            if url.ends_with("fov/3.webp") && !once.swap(true, Ordering::SeqCst) {
                std::thread::scope(|s| {
                    s.spawn(|| previews.remove());
                });
            }
        },
    };
    assert_eq!(previews.run(&net, &go(), &mut |_, _| {}), Outcome::Stopped);
    assert!(!dir(&store).exists());
    assert_eq!(asked(&server), ["light/game.webp", "fov/3.webp"]);

    // while the first answer is awaited: that download makes the folder anew and arrives whole
    let (server, store, previews) = setup("remove-waiting");
    server.publish_previews(&files, 1);
    let net = Before {
        inner: server.net(),
        first: |url: &str| {
            if url.ends_with("light/game.webp") {
                assert!(previews.remove());
            }
        },
    };
    assert_eq!(previews.run(&net, &go(), &mut |_, _| {}), Outcome::Stopped);
    assert_eq!(asked(&server), ["light/game.webp"]);
    assert!(!dir(&store).exists());
}

// ---- when the window may ask

#[test]
fn a_pass_follows_a_check_that_has_ended_and_found_no_new_app() {
    let after = |state: &'static str| {
        previews::may_follow(&Update {
            state,
            ..Update::default()
        })
    };
    for state in ["current", "pack", "failed", "closed"] {
        assert!(after(state), "{state}");
    }
    for state in ["", "checking", "downloading", "restart", "offline"] {
        assert!(!after(state), "{state}");
    }
}

#[test]
fn the_model_and_the_page_can_take_the_pictures() {
    let (server, _store, previews) = setup("types");
    server.publish_previews(
        &[
            ("fov/3.webp", &picture(1, 9)),
            ("light/sol.webp", &picture(2, 9)),
            ("light/game.webp", &picture(3, 9)),
        ],
        1,
    );
    assert_eq!(pass(&previews, &server), Outcome::Complete);
    let p = previews.pictures();
    assert_eq!(p, p.clone());
    assert!(p.has("light", "sol") && !p.has("light", "brighter") && !p.has("snow", "sol"));
    assert_eq!(
        serde_json::to_value(&p).unwrap(),
        json!({"fov": ["3"], "light": ["game", "sol"]})
    );
    fn both<T: Send + Sync>(_: &T) {}
    both(&previews);
}

// ---- places ----

/// The list of these pictures with names of places.
fn with_places(server: &Server, files: &[(&str, &[u8])], serial: u64, places: Value) -> Value {
    let mut list: Value = serde_json::from_str(&server.publish_preview_files(files, serial)).unwrap();
    list["places"] = places;
    list
}

#[test]
fn names_of_places_are_read_and_saved() {
    let (server, store, previews) = setup("places");
    let (a, b) = (picture(1, 900), picture(2, 800));
    let files: [(&str, &[u8]); 2] = [("light/game.webp", &a), ("light--2/game.webp", &b)];
    let list = with_places(&server, &files, 1, json!({"light": ["Street", "Dark corner"]}));
    server.put("raw/previews.json", list.to_string());
    assert_eq!(pass(&previews, &server), Outcome::Complete);
    assert_eq!(shown(&previews), "light: game, light--2: game");
    assert_eq!(previews.places()["light"], ["Street", "Dark corner"]);
    assert_eq!(saved_serial(&store), Some(1));
    // and from the saved list at the next start
    assert_eq!(Previews::new(&store).places()["light"], ["Street", "Dark corner"]);
}

#[test]
fn names_that_cannot_be_shown_leave_the_row_with_one_place() {
    let places = |p: Value| {
        let mut v = list();
        v["places"] = p;
        parse(&v).unwrap().places
    };
    let good = json!({"light": ["Street", "Dark corner", "a name of 20 letters"]});
    assert_eq!(places(good)["light"].len(), 3);
    for bad in [
        json!(["Street"]),
        json!(["Street", "Avenue", "Roof", "Cellar"]),
        json!(["Street", ""]),
        json!(["Street", "  "]),
        json!(["Street", "Street"]),
        json!(["Street", "a name of 21 letters!"]),
        json!(["Street", "Ave\nnue"]),
        json!(["Street", 2]),
        json!("Street"),
    ] {
        let read = places(json!({"light": bad.clone(), "low": ["Near", "Far"]}));
        assert_eq!(read.keys().collect::<Vec<_>>(), ["low"], "{bad}");
    }
    for bad in [json!(null), json!(7), json!([["light"]]), json!("light")] {
        assert!(places(bad.clone()).is_empty(), "{bad}");
    }
}

#[test]
fn names_come_to_a_list_that_an_older_app_saved_without_them() {
    let (server, store, previews) = setup("places-older");
    let (a, b) = (picture(1, 900), picture(2, 800));
    let files: [(&str, &[u8]); 2] = [("light/game.webp", &a), ("light--2/game.webp", &b)];
    // what 2.2 leaves behind: the list of this number, without the key it does not know
    server.publish_previews(&files, 4);
    assert_eq!(pass(&previews, &server), Outcome::Complete);
    assert!(previews.places().is_empty());
    let list = with_places(&server, &files, 4, json!({"light": ["Street", "Avenue"]}));
    server.put("raw/previews.json", list.to_string());
    let next = Previews::new(&store);
    let mut told = Vec::new();
    let end = next.run(&server.net(), &go(), &mut |_, rows| told.extend_from_slice(rows));
    assert_eq!(end, Outcome::Complete);
    // first the pictures of the saved list, then the row whose names came
    assert_eq!(told, ["light", "light--2", "light"]);
    assert_eq!(Previews::new(&store).places()["light"], ["Street", "Avenue"]);
    // the same number with other names is not taken: the saved one has its own
    let other = with_places(&server, &files, 4, json!({"light": ["Roof", "Cellar"]}));
    server.put("raw/previews.json", other.to_string());
    assert_eq!(pass(&next, &server), Outcome::Complete);
    assert_eq!(next.places()["light"], ["Street", "Avenue"]);
}

#[test]
fn a_place_half_here_is_not_offered() {
    let (server, _store, previews) = setup("places-half");
    let (a, b) = (picture(1, 900), picture(2, 800));
    let files: [(&str, &[u8]); 2] = [("light/game.webp", &a), ("light--2/game.webp", &b)];
    let mut list = with_places(&server, &files, 1, json!({"light": ["Street", "Avenue"]}));
    let missing = json!({"path": "light--2/sol.webp", "size": 700, "sha256": sha(b"not on GitHub")});
    list["files"].as_array_mut().unwrap().push(missing);
    server.put("raw/previews.json", list.to_string());
    assert!(matches!(pass(&previews, &server), Outcome::NotComplete(_)));
    assert_eq!(shown(&previews), "light: game");
}

// ---- where the line starts ----

#[test]
fn where_the_line_starts_is_read_saved_and_never_refuses_a_list() {
    let (server, store, previews) = setup("line");
    let (a, b) = (picture(1, 900), picture(2, 800));
    let files: [(&str, &[u8]); 2] = [("light/game.webp", &a), ("light--2/game.webp", &b)];
    let mut list: Value = serde_json::from_str(&server.publish_preview_files(&files, 1)).unwrap();
    list["line"] = json!({"light--2": 72});
    server.put("raw/previews.json", list.to_string());
    assert_eq!(pass(&previews, &server), Outcome::Complete);
    assert_eq!(previews.lines(), [("light--2".to_string(), 72)].into());
    // and from the saved list at the next start
    assert_eq!(Previews::new(&store).lines()["light--2"], 72);
}

#[test]
fn a_bad_start_of_the_line_is_left_out_alone() {
    let lines = |l: Value| {
        let mut v = list();
        v["line"] = l;
        parse(&v).unwrap().line
    };
    let read = lines(json!({"light": 10, "low": 90}));
    assert_eq!((read["light"], read["low"]), (10, 90));
    for bad in [
        json!(9),
        json!(91),
        json!(-30),
        json!(57.5),
        json!("57"),
        json!(null),
        json!(328),
        json!([57]),
    ] {
        let read = lines(json!({"light": bad.clone(), "low": 57}));
        assert_eq!(read.keys().collect::<Vec<_>>(), ["low"], "{bad}");
    }
    for bad in [json!(null), json!(57), json!([57]), json!("light")] {
        assert!(lines(bad.clone()).is_empty(), "{bad}");
    }
}

#[test]
fn starts_of_the_line_come_to_a_list_that_an_older_app_saved_without_them() {
    let (server, store, previews) = setup("line-older");
    let (a, b) = (picture(1, 900), picture(2, 800));
    let files: [(&str, &[u8]); 2] = [("light/game.webp", &a), ("light--2/game.webp", &b)];
    // what 2.3 leaves behind: the list of this number with its places, without the key it does not know
    let mut list = with_places(&server, &files, 4, json!({"light": ["Street", "Avenue"]}));
    server.put("raw/previews.json", list.to_string());
    assert_eq!(pass(&previews, &server), Outcome::Complete);
    assert!(previews.lines().is_empty());
    list["line"] = json!({"light": 57});
    server.put("raw/previews.json", list.to_string());
    let next = Previews::new(&store);
    let mut told = Vec::new();
    let end = next.run(&server.net(), &go(), &mut |_, rows| told.extend_from_slice(rows));
    assert_eq!(end, Outcome::Complete);
    assert_eq!(told, ["light", "light--2", "light"]);
    assert_eq!(Previews::new(&store).lines()["light"], 57);
    // the same number with another start is not taken
    list["line"] = json!({"light": 30});
    server.put("raw/previews.json", list.to_string());
    assert_eq!(pass(&next, &server), Outcome::Complete);
    assert_eq!(next.lines()["light"], 57);
}

// ---- more than three places ----

/// Six names as long as they come, in Russian letters.
const SIX: [&str; 6] = [
    "Прицел на свету днём",
    "Прицел в тени ночью!",
    "Точка на свету днём!",
    "Точка в тени ночью!!",
    "Весь экран с миникар",
    "Полоса здоровья свер",
];

#[test]
fn a_row_of_over_three_places_has_them_all_and_an_older_app_its_three() {
    for count in 1..=7 {
        let mut v = list();
        let names = &["a", "b", "c", "d", "e", "f", "g"][..count];
        // as dlp-ship writes it
        v["places"] = json!({"light": &names[..count.min(3)]});
        if count > 3 {
            v["more"] = json!({"light": names});
        }
        let read = parse(&v).unwrap();
        assert_eq!(
            read.places.get("light").map_or(1, Vec::len),
            if count > 1 { count.min(3) } else { 1 }
        );
        assert_eq!(
            read.more.get("light").map_or(0, Vec::len),
            if (4..=6).contains(&count) { count } else { 0 }
        );
    }
}

#[test]
fn the_app_shows_all_six_names_and_keeps_them_for_the_next_start() {
    assert!(
        SIX.iter().all(|n| n.chars().count() == 20),
        "{:?}",
        SIX.map(|n| n.chars().count())
    );
    let (server, _store, previews) = setup("more-places");
    let shots: Vec<Vec<u8>> = (1..=6).map(|n| picture(n, 900)).collect();
    let paths = [
        "light/game.webp",
        "light--2/game.webp",
        "light--3/game.webp",
        "light--4/game.webp",
        "light--5/game.webp",
        "light--6/game.webp",
    ];
    let files: Vec<(&str, &[u8])> = paths
        .iter()
        .copied()
        .zip(shots.iter().map(Vec::as_slice))
        .collect();
    let mut list = with_places(&server, &files, 1, json!({"light": &SIX[..3]}));
    list["more"] = json!({"light": SIX});
    server.put("raw/previews.json", list.to_string());
    assert_eq!(pass(&previews, &server), Outcome::Complete);
    assert_eq!(previews.places()["light"], SIX);
    assert_eq!(Previews::new(&_store).places()["light"], SIX);
}

#[test]
fn damaged_names_of_more_places_leave_the_three() {
    let three = json!({"light": ["A", "B", "C"]});
    for bad in [
        json!("A"),
        json!(["A"]),
        json!({"light": "A"}),
        json!({"light": ["A", "B", "C"]}),
        json!({"light": ["A", "B", "C", "C"]}),
        json!({"light": ["A", "B", "C", ""]}),
        json!({"light": ["A", "B", "C", "a name of 21 letters!"]}),
        json!({"light": ["A", "B", "C", "D", "E", "F", "G"]}),
    ] {
        let mut v = list();
        v["places"] = three.clone();
        v["more"] = bad.clone();
        let read = parse(&v).unwrap_or_else(|e| panic!("{bad}: {e:?}"));
        assert!(read.more.is_empty(), "{bad}");
        assert_eq!(read.places["light"], ["A", "B", "C"], "{bad}");
    }
}

#[test]
fn more_places_come_to_a_list_that_an_older_app_saved_without_them() {
    let (server, store, previews) = setup("more-older");
    let shots: Vec<Vec<u8>> = (1..=4).map(|n| picture(n, 900)).collect();
    let paths = [
        "light/game.webp",
        "light--2/game.webp",
        "light--3/game.webp",
        "light--4/game.webp",
    ];
    let files: Vec<(&str, &[u8])> = paths
        .iter()
        .copied()
        .zip(shots.iter().map(Vec::as_slice))
        .collect();
    // what 2.7.0 saves: the list without the key it does not know
    let mut list = with_places(&server, &files, 4, json!({"light": ["A", "B", "C"]}));
    server.put("raw/previews.json", list.to_string());
    assert_eq!(pass(&previews, &server), Outcome::Complete);
    assert_eq!(previews.places()["light"], ["A", "B", "C"]);
    list["more"] = json!({"light": ["A", "B", "C", "D"]});
    server.put("raw/previews.json", list.to_string());
    let next = Previews::new(&store);
    assert_eq!(next.run(&server.net(), &go(), &mut |_, _| {}), Outcome::Complete);
    assert_eq!(Previews::new(&store).places()["light"], ["A", "B", "C", "D"]);
}

#[test]
fn places_past_the_third_are_shown_only_where_the_first_three_agree() {
    let four = ["A", "B", "C", "D"];
    for (name, places, expected) in [
        ("agree", json!({"light": ["A", "B", "C"]}), Some(four.as_slice())),
        (
            "other-name",
            json!({"light": ["A", "X", "C"]}),
            Some(["A", "X", "C"].as_slice()),
        ),
        (
            "other-order",
            json!({"light": ["C", "B", "A"]}),
            Some(["C", "B", "A"].as_slice()),
        ),
        (
            "only-two",
            json!({"light": ["A", "B"]}),
            Some(["A", "B"].as_slice()),
        ),
        ("no-three", json!({}), None),
    ] {
        let (server, _store, previews) = setup(name);
        let shots: Vec<Vec<u8>> = (1..=4).map(|n| picture(n, 900)).collect();
        let paths = [
            "light/game.webp",
            "light--2/game.webp",
            "light--3/game.webp",
            "light--4/game.webp",
        ];
        let files: Vec<(&str, &[u8])> = paths
            .iter()
            .copied()
            .zip(shots.iter().map(Vec::as_slice))
            .collect();
        let mut list = with_places(&server, &files, 1, places);
        list["more"] = json!({"light": four});
        server.put("raw/previews.json", list.to_string());
        assert_eq!(pass(&previews, &server), Outcome::Complete, "{name}");
        let shown = previews.places().get("light").cloned();
        let expected: Option<Vec<String>> = expected.map(|e| e.iter().map(|n| n.to_string()).collect());
        assert_eq!(shown, expected, "{name}");
    }
}
