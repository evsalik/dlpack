//! That the pack in this repository is good to publish: mods.json lists exactly the files in pack/ with their
//! sizes and hashes, every gzipped file unpacks, and every mod has a version and a changelog. The checks on GitHub
//! run this for a change to the mods alone too.
use dlpack_shell::fetch::{Blob, Index};
use flate2::read::GzDecoder;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::io::Read;
use std::path::{Path, PathBuf};

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// What to do about a list that is behind pack/, said with each way of finding that out.
const REINDEX: &str = "If pack/ was meant to change, write mods.json anew and commit it: in app/, run \
                       cargo run --bin dlp-ship -- --reindex --no-push --repo ..";

/// None without a pack, which only a copy of app/ alone may be: on GitHub (CI is set) it fails the tests.
fn index() -> Option<Index> {
    match std::fs::read(repo().join("mods.json")) {
        Ok(bytes) => Some(Index::parse(&bytes).expect("mods.json is damaged")),
        Err(e) => {
            assert!(std::env::var_os("CI").is_none(), "mods.json: {e}");
            eprintln!("skipped: no mods.json beside app/");
            None
        }
    }
}

/// The file under pack/, which the list says is `size` bytes with this hash.
fn read(name: &str, size: u64, sha256: &str) -> Vec<u8> {
    let bytes = std::fs::read(repo().join("pack").join(name))
        .unwrap_or_else(|e| panic!("pack/{name}: {e}. {REINDEX}"));
    check(name, &bytes, size, sha256);
    bytes
}

fn check(name: &str, bytes: &[u8], size: u64, sha256: &str) {
    assert_eq!(bytes.len() as u64, size, "{name}: size. {REINDEX}");
    let hash: String = Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect();
    assert_eq!(hash, sha256, "{name}: sha256. {REINDEX}");
}

fn unpack(name: &str, gz: &Blob) -> Vec<u8> {
    let packed = read(name, gz.size, &gz.sha256);
    let mut out = Vec::new();
    GzDecoder::new(&packed[..])
        .read_to_end(&mut out)
        .unwrap_or_else(|e| panic!("pack/{name} does not unpack: {e}"));
    out
}

fn files_under(dir: &Path, base: &Path, out: &mut BTreeSet<String>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files_under(&path, base, out);
        } else {
            let name = path.strip_prefix(base).unwrap().to_string_lossy();
            out.insert(name.replace('\\', "/"));
        }
    }
}

#[test]
fn mods_json_matches_the_files() {
    let Some(index) = index() else { return };
    let mut stored = BTreeSet::new();
    for f in &index.files {
        let name = match &f.gz {
            Some(gz) => {
                let name = format!("{}.gz", f.path);
                check(&f.path, &unpack(&name, gz), f.size, &f.sha256);
                name
            }
            None => {
                assert!(!f.path.ends_with(".vpk"), "{} is not gzipped", f.path);
                read(&f.path, f.size, &f.sha256);
                f.path.clone()
            }
        };
        if let Some(tree) = &f.tree {
            let head = format!("{}.tree.gz", f.path);
            let bytes = unpack(&head, &tree.gz);
            check(&head, &bytes, tree.size, &tree.sha256);
            let mut whole = Vec::new();
            let packed = std::fs::read(repo().join("pack").join(&name)).unwrap();
            GzDecoder::new(&packed[..]).read_to_end(&mut whole).unwrap();
            assert!(whole.starts_with(&bytes), "{head} is not the start of its file");
            stored.insert(head);
        }
        stored.insert(name);
    }
    let pack = repo().join("pack");
    let mut there = BTreeSet::new();
    files_under(&pack, &pack, &mut there);
    assert_eq!(
        there, stored,
        "pack/ and mods.json list different files. {REINDEX}"
    );
}

#[test]
fn every_mod_has_a_version_and_a_changelog() {
    if index().is_none() {
        return;
    }
    let text = std::fs::read_to_string(repo().join("pack/manifest.json")).unwrap();
    let manifest: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).unwrap();
    let mods = manifest["mods"].as_array().expect("manifest.json lists no mods");
    assert!(!mods.is_empty());
    for m in mods {
        let name = m["name"].as_str().expect("a mod without a name");
        let version = m["version"].as_u64().filter(|v| *v > 0);
        let version = version.unwrap_or_else(|| panic!("{name} has no version"));
        let entry = m["changes"]
            .as_array()
            .and_then(|c| c.iter().find(|e| e["version"].as_u64() == Some(version)));
        let lines = entry.and_then(|e| e["lines"].as_array());
        assert!(
            lines.is_some_and(|l| !l.is_empty() && l.iter().all(|x| x.as_str().is_some_and(|s| !s.is_empty()))),
            "{name} has no changelog for version {version}"
        );
    }
}
