//! The list of mods' names, from a server on this PC that plays GitHub. No network.
mod common;
use common::server::{Server, sha, temp};
use dlpack_shell::modnames::{ModNames, Outcome};
use dlpack_shell::update::Store;
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;

const BHOP: &str = "Bhop timer feedback sound + air strafe guide";

fn text(lines: &[&str]) -> Vec<u8> {
    lines
        .iter()
        .map(|l| format!("{l}\n"))
        .collect::<String>()
        .into_bytes()
}

fn path_of(bytes: &[u8]) -> String {
    format!("modnames/{}.txt", &sha(bytes)[..16])
}

fn list(serial: u64, path: &str, size: usize, sha256: &str) -> String {
    format!(
        "{{\"schema\":1,\"serial\":{serial},\"made\":\"2026-12-27\",\
         \"file\":{{\"path\":\"{path}\",\"size\":{size},\"sha256\":\"{sha256}\"}}}}"
    )
}

/// Puts up the text and a list that names it.
fn publish(server: &Server, serial: u64, bytes: &[u8]) {
    let path = path_of(bytes);
    server.put(&format!("raw/{path}"), bytes);
    server.put("raw/modnames.json", list(serial, &path, bytes.len(), &sha(bytes)));
}

fn setup(tag: &str) -> (Server, PathBuf, ModNames) {
    let store = Store::new(temp(tag));
    let names = ModNames::new(&store);
    (Server::new(), store.dir.join("modnames"), names)
}

fn pass(names: &ModNames, server: &Server) -> Outcome {
    names.run(&server.net(), &AtomicBool::new(false))
}

fn title(names: &ModNames, crc: &str) -> Option<String> {
    let wanted = BTreeSet::from([crc.to_string()]);
    names.find(&wanted).remove(crc)
}

fn example() -> Vec<u8> {
    text(&[
        &format!("m737150\t{BHOP}\ta1698d83,1c22f0aa"),
        "s12\tQuiet  guns\t00000001",
    ])
}

#[test]
fn the_list_comes_and_a_checksum_finds_its_name() {
    let (server, dir, names) = setup("modnames-found");
    publish(&server, 3, &example());
    assert_eq!(title(&names, "a1698d83"), None, "nothing has come yet");
    assert_eq!(pass(&names, &server), Outcome::New);
    assert_eq!(title(&names, "a1698d83").as_deref(), Some(BHOP));
    assert_eq!(title(&names, "1c22f0aa").as_deref(), Some(BHOP));
    assert_eq!(title(&names, "00000001").as_deref(), Some("Quiet guns"));
    assert_eq!(title(&names, "deadbeef"), None);
    assert!(dir.join("modnames.json").is_file() && dir.join("names.txt").is_file());
    // a new start reads what was saved
    assert_eq!(
        title(
            &ModNames::new(&Store::new(dir.parent().unwrap().into())),
            "a1698d83"
        )
        .as_deref(),
        Some(BHOP)
    );
    assert_eq!(pass(&names, &server), Outcome::Current);
}

#[test]
fn nothing_but_the_two_files_is_asked_for() {
    let (server, _, names) = setup("modnames-asked");
    let bytes = example();
    publish(&server, 1, &bytes);
    pass(&names, &server);
    title(&names, "a1698d83");
    assert_eq!(
        server.take_asked(),
        [
            "raw/modnames.json".to_string(),
            format!("raw/{}", path_of(&bytes))
        ]
    );
}

#[test]
fn lines_that_do_not_fit_are_skipped() {
    let (server, _, names) = setup("modnames-lines");
    publish(
        &server,
        1,
        &text(&[
            "x1\tNo such kind\t11111111",
            "mfive\tNo number\t22222222",
            "m2\tNo checksum",
            "m3\tShort\t333",
            "m4\tCapitals\tABCDEF01",
            "m5\t\t55555555",
            "m6\t1234\t66666666",
            "m7\tGood\t77777777",
            "m8\tToo many\tcolumns\t88888888",
        ]),
    );
    pass(&names, &server);
    for crc in ["11111111", "22222222", "333", "55555555", "66666666", "88888888"] {
        assert_eq!(title(&names, crc), None, "{crc}");
    }
    assert_eq!(title(&names, "77777777").as_deref(), Some("Good"));
}

#[test]
fn a_list_that_cannot_be_trusted_changes_nothing() {
    let (server, dir, names) = setup("modnames-damaged");
    let bytes = example();
    let path = path_of(&bytes);
    server.put(&format!("raw/{path}"), bytes.clone());
    let good = sha(&bytes);
    let bad = [
        "no json".to_string(),
        list(1, &path, bytes.len(), &good).replace("\"schema\":1", "\"schema\":2"),
        list(0, &path, bytes.len(), &good),
        list(1, "modnames/../x.txt", bytes.len(), &good),
        list(1, "modnames/3F9AC01B22D47E10.txt", bytes.len(), &good),
        list(1, &path, 4_000_001, &good),
        list(1, &path, bytes.len(), "beef"),
        " ".repeat(5000),
    ];
    for l in bad {
        server.put("raw/modnames.json", l.clone());
        assert!(matches!(pass(&names, &server), Outcome::NoList(_)), "{l:.80}");
        assert!(!dir.join("modnames.json").exists() && !dir.join("names.txt").exists());
    }
}

#[test]
fn a_text_that_is_not_the_one_listed_leaves_the_old_names() {
    let (server, _, names) = setup("modnames-wrong");
    publish(&server, 1, &example());
    pass(&names, &server);
    let next = text(&["m737150\tAnother\ta1698d83"]);
    let path = path_of(&next);
    // other bytes than listed, then none at all
    server.put(&format!("raw/{path}"), text(&["m1\tSpoiled\ta1698d83"]));
    server.put("raw/modnames.json", list(2, &path, next.len(), &sha(&next)));
    assert!(matches!(pass(&names, &server), Outcome::NotComplete(_)));
    assert_eq!(title(&names, "a1698d83").as_deref(), Some(BHOP));
    server.remove(&format!("raw/{path}"));
    assert!(matches!(pass(&names, &server), Outcome::NotComplete(_)));
    assert_eq!(title(&names, "a1698d83").as_deref(), Some(BHOP));
    server.put(&format!("raw/{path}"), next);
    assert_eq!(pass(&names, &server), Outcome::New);
    assert_eq!(title(&names, "a1698d83").as_deref(), Some("Another"));
}

#[test]
fn an_older_list_no_list_no_connection_and_an_install() {
    let (server, dir, names) = setup("modnames-older");
    assert!(matches!(pass(&names, &server), Outcome::NoList(_)), "404");
    publish(&server, 5, &example());
    assert_eq!(names.run(&server.net(), &AtomicBool::new(true)), Outcome::Stopped);
    assert!(!dir.exists());
    pass(&names, &server);
    publish(&server, 4, &text(&["m1\tOlder\ta1698d83"]));
    assert_eq!(pass(&names, &server), Outcome::Current);
    assert_eq!(title(&names, "a1698d83").as_deref(), Some(BHOP));
    let gone = dlpack_shell::update::Redirect {
        inner: dlpack_core::download::HttpDownloader,
        server: "http://127.0.0.1:1/".into(),
    };
    assert_eq!(names.run(&gone, &AtomicBool::new(false)), Outcome::Offline);
    assert_eq!(title(&names, "a1698d83").as_deref(), Some(BHOP));
}

#[test]
fn a_text_that_was_lost_comes_again_and_remove_takes_all() {
    let (server, dir, names) = setup("modnames-lost");
    publish(&server, 2, &example());
    pass(&names, &server);
    std::fs::write(dir.join("names.txt"), "m1\tHalf").unwrap();
    assert_eq!(title(&names, "a1698d83"), None);
    assert_eq!(pass(&names, &server), Outcome::New);
    assert_eq!(title(&names, "a1698d83").as_deref(), Some(BHOP));
    assert!(names.remove());
    assert!(!dir.exists());
    assert_eq!(title(&names, "a1698d83"), None);
}
