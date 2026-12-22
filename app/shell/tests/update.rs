//! Updates against a server on this PC that plays GitHub. No network.
//! Needs a pack, see common/mod.rs.
mod common;
use common::{need_pack, zip_bytes};
use dlpack_core::download::HttpDownloader;
use dlpack_shell::pack::Pack;
use dlpack_shell::update::{self, Have, Redirect, Store, Update};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Cursor, Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

type Files = Arc<Mutex<HashMap<String, Vec<u8>>>>;

/// Serves `files` by path; anything else is a 404.
struct Server {
    base: String,
    files: Files,
    asked: Arc<Mutex<Vec<String>>>,
}

impl Server {
    fn new() -> Server {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}/", listener.local_addr().unwrap());
        let files: Files = Arc::default();
        let asked: Arc<Mutex<Vec<String>>> = Arc::default();
        let (have, seen) = (files.clone(), asked.clone());
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut s = stream.unwrap();
                let lines: Vec<String> = BufReader::new(s.try_clone().unwrap())
                    .lines()
                    .map_while(Result::ok)
                    .take_while(|l| !l.is_empty())
                    .collect();
                let path = lines[0].split(' ').nth(1).unwrap()[1..].to_string();
                seen.lock().unwrap().push(path.clone());
                let body = have.lock().unwrap().get(&path).cloned();
                let (status, body) = match body {
                    Some(b) => ("200 OK", b),
                    None => ("404 Not Found", Vec::new()),
                };
                let head = format!(
                    "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = s.write_all(head.as_bytes());
                let _ = s.write_all(&body);
            }
        });
        Server { base, files, asked }
    }

    fn put(&self, path: &str, bytes: impl Into<Vec<u8>>) {
        self.files.lock().unwrap().insert(path.into(), bytes.into());
    }

    fn net(&self) -> Redirect<HttpDownloader> {
        Redirect {
            inner: HttpDownloader,
            server: self.base.clone(),
        }
    }

    /// Publishes `bytes` as a release file and lists it in `list` under `key`.
    fn release(&self, list: &str, key: &str, version: &str, bytes: &[u8], extra: &str) {
        let tag = format!("v{version}/file-{version}.bin");
        self.put(&format!("releases/{tag}"), bytes);
        self.list(list, key, &entry(version, &tag, bytes.len(), &sha(bytes), extra));
    }

    fn list(&self, list: &str, key: &str, entry: &str) {
        let other = if key == "beta" { "stable" } else { "beta" };
        self.put(
            &format!("raw/{list}"),
            format!("{{\"schema\":1,\"{other}\":null,\"{key}\":{entry}}}"),
        );
    }
}

fn entry(version: &str, tag: &str, size: usize, sha256: &str, extra: &str) -> String {
    format!(
        "{{\"version\":\"{version}\",\"date\":\"2026-12-22\",\"file\":\"x\",\"url\":\"{}{tag}\",\"size\":{size},\"sha256\":\"{sha256}\"{extra}}}",
        update::RELEASE_BASE
    )
}

fn sha(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

fn temp(tag: &str) -> PathBuf {
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("dlp-update-test-{}-{n}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// The real pack zip, renamed to `version`: top folder, manifest and a changelog entry.
fn pack_zip(version: &str, top: &str) -> Vec<u8> {
    let bytes = zip_bytes().expect("the pack zip");
    let mut old = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut new = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    for i in 0..old.len() {
        let mut file = old.by_index(i).unwrap();
        if file.is_dir() {
            continue;
        }
        let name = file.name().unwrap().to_string();
        let (_, rest) = name.split_once('/').unwrap();
        let mut body = Vec::new();
        file.read_to_end(&mut body).unwrap();
        if rest == "pack/manifest.json" {
            // whatever number the pack at hand has, this copy gets `version`
            let text = String::from_utf8(body).unwrap();
            let mut manifest: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).unwrap();
            manifest["version"] = version.into();
            body = serde_json::to_vec(&manifest).unwrap();
        }
        if rest == "CHANGELOG.txt" {
            let mut log = format!("{version} (23 Dec)\n- Something new.\n\n").into_bytes();
            log.extend(body);
            body = log;
        }
        new.start_file(format!("{top}/{rest}"), options).unwrap();
        new.write_all(&body).unwrap();
    }
    new.finish().unwrap().into_inner()
}

fn run(store: &Store, server: &Server, app: &str, pack: &str) -> Vec<Update> {
    let mut seen = Vec::new();
    let have = Have {
        app,
        pack,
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
    assert_eq!(last(&run(&store, &server, "7.0.0", "6.5.0-beta.7")).0, "closed");
    // nothing listens here
    let gone = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
    let net = Redirect {
        inner: HttpDownloader,
        server: format!("http://{gone}/"),
    };
    let mut seen = Vec::new();
    let have = Have {
        app: "7.0.0",
        pack: "6.5.0-beta.7",
        app_updates: true,
    };
    update::check(&store, &net, &have, &mut |u| seen.push(u));
    assert_eq!(last(&seen).0, "offline");
}

#[test]
fn a_new_pack_is_downloaded_checked_and_used_from_then_on() {
    need_pack!();
    let store = Store::new(temp("pack"));
    let server = Server::new();
    let zip = pack_zip("6.5.0-beta.8", "6.5.0-beta.8");
    server.release("pack.json", "beta", "6.5.0-beta.8", &zip, "");
    // app.json is missing: not "closed", the pack still comes
    let seen = run(&store, &server, "7.0.0", "6.5.0-beta.7");
    assert_eq!(last(&seen).0, "pack", "{seen:?}");
    assert_eq!(last(&seen).1, "6.5.0-beta.8");
    let shares: Vec<f64> = seen.iter().filter_map(|u| u.share).collect();
    assert_eq!((shares.first(), shares.last()), (Some(&0.0), Some(&1.0)));
    assert!(shares.windows(2).all(|w| w[0] < w[1]) && shares.len() <= 102);
    let dir = store.newer_pack("6.5.0-beta.7").expect("the downloaded pack");
    let pack = Pack::load(&dir).unwrap();
    assert_eq!(pack.version, "6.5.0-beta.8");
    assert_eq!(pack.changelog[0].1, ["Something new."]);
    assert!(store.newer_pack("6.5.0-beta.8").is_none());
    assert!(!store.dir.join("downloads/pack-6.5.0-beta.8.zip").exists());
    // checked again while the app still shows the old one: no second download
    let before = server.asked.lock().unwrap().len();
    assert_eq!(last(&run(&store, &server, "7.0.0", "6.5.0-beta.7")).0, "pack");
    assert_eq!(server.asked.lock().unwrap().len(), before + 2);
    // and once it is in use, nothing is newer
    assert_eq!(last(&run(&store, &server, "7.0.0", "6.5.0-beta.8")).0, "current");
    // without a connection the downloaded pack is still offered
    update::tidy_packs(&store, &dir);
    assert!(Pack::load(&dir).is_ok());
}

#[test]
fn the_higher_of_stable_and_beta_counts() {
    need_pack!();
    let store = Store::new(temp("higher"));
    let server = Server::new();
    let zip = pack_zip("6.5.0", "6.5.0");
    server.put("releases/a/b.zip", zip.clone());
    server.put(
        "raw/pack.json",
        format!(
            "{{\"schema\":1,\"beta\":{},\"stable\":{}}}",
            entry("6.5.0-beta.9", "a/none.zip", 1, "00", ""),
            entry("6.5.0", "a/b.zip", zip.len(), &sha(&zip), "")
        ),
    );
    let seen = run(&store, &server, "7.0.0", "6.5.0-beta.7");
    assert_eq!(last(&seen), ("pack", "6.5.0".into(), String::new()));
}

#[test]
fn a_bad_pack_is_refused_and_the_old_one_stays() {
    need_pack!();
    let server = Server::new();
    let good = pack_zip("6.5.0-beta.8", "6.5.0-beta.8");
    let refused = |what: &str| {
        let store = Store::new(temp("bad"));
        let seen = run(&store, &server, "7.0.0", "6.5.0-beta.7");
        let (state, _, why) = last(&seen);
        assert_eq!(state, "failed", "{what}: {seen:?}");
        assert!(store.memory().pack.is_none(), "{what}");
        assert!(store.newer_pack("0.0.0").is_none(), "{what}");
        assert!(
            !store
                .dir
                .join("downloads")
                .read_dir()
                .is_ok_and(|mut d| d.next().is_some()),
            "{what}"
        );
        why
    };
    server.put("releases/v/p.zip", good.clone());
    let put = |size: usize, hash: &str| {
        server.list(
            "pack.json",
            "beta",
            &entry("6.5.0-beta.8", "v/p.zip", size, hash, ""),
        )
    };
    put(good.len(), &sha(b"other"));
    assert!(refused("wrong hash").contains("damaged"));
    put(good.len() - 1, &sha(&good));
    assert!(refused("longer than listed").contains("damaged"));
    put(good.len() + 1, &sha(&good));
    assert!(refused("shorter than listed").contains("damaged"));
    server.list(
        "pack.json",
        "beta",
        &entry(
            "6.5.0-beta.8",
            "../../../other/p.zip",
            good.len(),
            &sha(&good),
            "",
        ),
    );
    assert!(refused("outside the releases").contains("releases"));
    server.put(
        "raw/pack.json",
        r#"{"schema":1,"stable":null,"beta":{"version":"6.5.0-beta.8","url":"https://example.com/p.zip","size":1,"sha256":"00"}}"#,
    );
    assert!(refused("another host").contains("releases"));
    let other = pack_zip("6.5.0-beta.8", "9.9.9");
    server.release("pack.json", "beta", "6.5.0-beta.8", &other, "");
    assert!(refused("top folder").contains("not the version"));
    let renamed = pack_zip("6.5.0-beta.7", "6.5.0-beta.8");
    server.release("pack.json", "beta", "6.5.0-beta.8", &renamed, "");
    assert!(refused("manifest version").contains("not the version"));
    server.release("pack.json", "beta", "6.5.0-beta.8", b"not a zip", "");
    assert!(refused("not a zip").contains("damaged"));
    server.release(
        "pack.json",
        "beta",
        "6.5.0-beta.8",
        &good,
        ",\"minApp\":\"7.1.0\"",
    );
    assert!(refused("needs a newer app").contains("needs app 7.1.0"));
    server.put("raw/pack.json", "{\"schema\":2}");
    assert!(refused("unknown schema").contains("newer app"));
    server.put("raw/pack.json", "<html>");
    assert!(refused("not json").contains("damaged"));
    server.release("pack.json", "beta", "not-a-version", &good, "");
    assert!(refused("no version").contains("damaged"));
}

#[test]
fn a_new_app_comes_first_and_waits_for_a_restart() {
    need_pack!();
    let store = Store::new(temp("app"));
    let server = Server::new();
    let exe = vec![b'M'; 200_000];
    server.release("app.json", "beta", "7.0.1", &exe, "");
    server.release(
        "pack.json",
        "beta",
        "6.5.0-beta.8",
        &pack_zip("6.5.0-beta.8", "6.5.0-beta.8"),
        "",
    );
    let seen = run(&store, &server, "7.0.0", "6.5.0-beta.7");
    assert_eq!(last(&seen), ("restart", "7.0.1".into(), String::new()));
    assert!(
        seen.iter()
            .any(|u| u.state == "downloading" && u.what == Some("app"))
    );
    assert!(!server.asked.lock().unwrap().iter().any(|p| p == "raw/pack.json"));
    let (version, path) = store.staged_app("7.0.0").unwrap();
    assert_eq!(
        (version.as_str(), std::fs::read(&path).unwrap()),
        ("7.0.1", exe.clone())
    );
    // the next launch needs no second download, and still knows it without a connection
    let asked = server.asked.lock().unwrap().len();
    assert_eq!(last(&run(&store, &server, "7.0.0", "6.5.0-beta.7")).0, "restart");
    assert_eq!(server.asked.lock().unwrap().len(), asked + 1);
    // a file that changed on disk is not put in place
    std::fs::write(&path, b"changed").unwrap();
    assert!(store.staged_app("7.0.0").is_none());
    // the version that runs now is not newer than itself; the pack comes next
    assert_eq!(last(&run(&store, &server, "7.0.1", "6.5.0-beta.7")).0, "pack");
}

#[test]
fn a_version_that_did_not_start_is_reported_once_and_not_tried_again() {
    let store = Store::new(temp("didnot"));
    let server = Server::new();
    server.release("app.json", "beta", "7.0.1", b"MZ new", "");
    assert_eq!(last(&run(&store, &server, "7.0.0", "6.5.0-beta.7")).0, "restart");
    let text = store.did_not_start("7.0.1", "7.0.0", "Its window did not come up.");
    assert!(text.starts_with("7.0.1 did not start, so 7.0.0 is back."));
    assert!(store.staged_app("7.0.0").is_none());
    let seen = run(&store, &server, "7.0.0", "6.5.0-beta.7");
    assert_eq!(last(&seen), ("failed", String::new(), text));
    assert_eq!(last(&run(&store, &server, "7.0.0", "6.5.0-beta.7")).0, "current");
    server.release("app.json", "beta", "7.0.2", b"MZ newer", "");
    assert_eq!(last(&run(&store, &server, "7.0.0", "6.5.0-beta.7")).1, "7.0.2");
}

#[test]
fn a_damaged_app_download_does_not_hold_back_the_pack() {
    need_pack!();
    let store = Store::new(temp("badapp"));
    let server = Server::new();
    server.put("releases/v/app.exe", b"MZ broken".to_vec());
    server.list(
        "app.json",
        "beta",
        &entry("7.0.1", "v/app.exe", 9, &sha(b"MZ good!!"), ""),
    );
    let seen = run(&store, &server, "7.0.0", "6.5.0-beta.7");
    assert_eq!(last(&seen).0, "failed");
    assert!(last(&seen).2.contains("App 7.0.1 was not downloaded"), "{seen:?}");
    server.release(
        "pack.json",
        "beta",
        "6.5.0-beta.8",
        &pack_zip("6.5.0-beta.8", "6.5.0-beta.8"),
        "",
    );
    assert_eq!(last(&run(&store, &server, "7.0.0", "6.5.0-beta.7")).0, "pack");
}

#[test]
fn practice_builds_never_fetch_an_app() {
    let store = Store::new(temp("noapp"));
    let server = Server::new();
    server.release("app.json", "beta", "9.0.0", b"MZ", "");
    let mut seen = Vec::new();
    let have = Have {
        app: "7.0.0",
        pack: "6.5.0-beta.7",
        app_updates: false,
    };
    update::check(&store, &server.net(), &have, &mut |u| seen.push(u));
    assert_eq!(last(&seen).0, "closed");
    assert_eq!(*server.asked.lock().unwrap(), ["raw/pack.json"]);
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
