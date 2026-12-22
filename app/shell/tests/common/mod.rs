//! The pack the tests work with: DLP_TEST_PACK_ZIP names a pack zip, else the repository's pack folder
//! (beside app/) is zipped. With neither, the tests that need one do nothing and say so.
use std::io::Write;
use std::path::Path;
use std::sync::OnceLock;

/// The pack as a zip, or None when there is none to test with.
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
        return None;
    }
    let mut w = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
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
            } else {
                let name = path
                    .strip_prefix(&pack)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/");
                add(format!("v/pack/{name}"), std::fs::read(&path).unwrap());
            }
        }
    }
    Some(w.finish().unwrap().into_inner())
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
