//! The pack the tests work with: DLP_TEST_PACK_ZIP names a pack zip, else the repository's pack folder
//! (beside app/) is zipped, with its gzipped mod files unpacked. With neither, the tests that need one do nothing
//! and say so, except on GitHub (CI is set), where that fails them.
#![allow(dead_code, unused_imports, unused_macros)]
pub mod server;

use std::collections::BTreeMap;
use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// The pack as a zip (<version>/CHANGELOG.txt and <version>/pack/...), or None when there is none to test with.
pub fn zip_bytes() -> Option<&'static [u8]> {
    static ZIP: OnceLock<Option<Vec<u8>>> = OnceLock::new();
    ZIP.get_or_init(|| match std::env::var_os("DLP_TEST_PACK_ZIP") {
        Some(path) => Some(std::fs::read(path).expect("DLP_TEST_PACK_ZIP")),
        None => zip_repo_pack(),
    })
    .as_deref()
}

/// Zips the repository's pack folder the way a release does.
fn zip_repo_pack() -> Option<Vec<u8>> {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let pack = repo.join("pack");
    if !pack.join("manifest.json").is_file() {
        assert!(
            std::env::var_os("CI").is_none(),
            "no pack to test with: pack/manifest.json is missing"
        );
        return None;
    }
    let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let stored = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    let mut add = |name: String, bytes: Vec<u8>| {
        w.start_file(name, stored).unwrap();
        w.write_all(&bytes).unwrap();
    };
    let log = std::fs::read(pack.join("CHANGELOG.txt")).unwrap_or_else(|_| b"1.0\n- A stand-in.\n".to_vec());
    add("v/CHANGELOG.txt".into(), log);
    let mut dirs = vec![pack.clone()];
    while let Some(dir) = dirs.pop() {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                dirs.push(path);
                continue;
            }
            let name = path
                .strip_prefix(&pack)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            if name == "CHANGELOG.txt" || name.ends_with(".tree.gz") {
                continue;
            }
            let bytes = std::fs::read(&path).unwrap();
            match name.strip_suffix(".gz") {
                Some(plain) => {
                    let mut unpacked = Vec::new();
                    flate2::read::GzDecoder::new(&bytes[..])
                        .read_to_end(&mut unpacked)
                        .unwrap();
                    add(format!("v/pack/{plain}"), unpacked);
                }
                None => add(format!("v/pack/{name}"), bytes),
            }
        }
    }
    Some(w.finish().unwrap().into_inner())
}

/// The pack's files by their path under pack/, the changelog among them.
pub fn pack_files() -> BTreeMap<String, Vec<u8>> {
    files_of_zip(zip_bytes().expect("the pack zip"))
}

/// The repository's own pack, whatever DLP_TEST_PACK_ZIP names. None without a pack folder.
pub fn repo_files() -> Option<BTreeMap<String, Vec<u8>>> {
    zip_repo_pack().map(|zip| files_of_zip(&zip))
}

fn files_of_zip(zip: &[u8]) -> BTreeMap<String, Vec<u8>> {
    let mut zip = zip::ZipArchive::new(Cursor::new(zip)).unwrap();
    let mut out = BTreeMap::new();
    for i in 0..zip.len() {
        let mut file = zip.by_index(i).unwrap();
        if file.is_dir() {
            continue;
        }
        let name = file.name().unwrap().to_string();
        let (_, rest) = name.split_once('/').unwrap();
        let rest = rest.strip_prefix("pack/").unwrap_or(rest).to_string();
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).unwrap();
        out.insert(rest, bytes);
    }
    out
}

/// Writes a pack zip out under `base` and gives its `pack` folder.
pub fn unpack_zip(zip: &[u8], base: &Path) -> Result<PathBuf, String> {
    let mut zip = zip::ZipArchive::new(Cursor::new(zip)).map_err(|e| e.to_string())?;
    let mut pack = None;
    for i in 0..zip.len() {
        let mut file = zip.by_index(i).map_err(|e| e.to_string())?;
        if file.is_dir() {
            continue;
        }
        let path = file.enclosed_name().ok_or("bad name")?;
        let target = base.join(&path);
        std::fs::create_dir_all(target.parent().unwrap()).map_err(|e| e.to_string())?;
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).map_err(|e| e.to_string())?;
        std::fs::write(&target, bytes).map_err(|e| e.to_string())?;
        pack = path.components().next().map(|top| base.join(top).join("pack"));
    }
    pack.ok_or_else(|| "empty".into())
}

/// Ends a test that needs a pack when there is none.
macro_rules! need_pack {
    () => {
        if common::zip_bytes().is_none() {
            eprintln!("skipped: no pack (set DLP_TEST_PACK_ZIP, or keep pack/ beside app/)");
            return;
        }
    };
}

pub(crate) use need_pack;
