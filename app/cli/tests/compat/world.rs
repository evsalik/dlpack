//! A copy of the pack to check (and to plant faults in), and the made-up PC it is planned on.
use flate2::read::GzDecoder;
use serde_json::Value;
use std::io::Read;
use std::path::{Path, PathBuf};

pub struct Pack {
    pub root: PathBuf,
}

fn unpack(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap().map(Result::unwrap) {
        let name = e.file_name().into_string().unwrap();
        if e.path().is_dir() {
            unpack(&e.path(), &to.join(name));
        } else if let Some(plain) = name.strip_suffix(".gz") {
            if plain.ends_with(".tree") {
                continue;
            }
            let mut bytes = Vec::new();
            GzDecoder::new(std::fs::File::open(e.path()).unwrap())
                .read_to_end(&mut bytes)
                .unwrap();
            std::fs::write(to.join(plain), bytes).unwrap();
        } else {
            std::fs::copy(e.path(), to.join(name)).unwrap();
        }
    }
}

impl Pack {
    pub fn from_repository(name: &str) -> Pack {
        let from = std::env::var_os("DLPACK_PACK").map_or_else(
            || Path::new(env!("CARGO_MANIFEST_DIR")).join("../../pack"),
            PathBuf::from,
        );
        let root = std::env::temp_dir().join(format!("dlpack-compat-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        unpack(&from, &root.join("pack"));
        Pack { root }
    }

    pub fn dir(&self) -> PathBuf {
        self.root.join("pack")
    }

    fn file(&self, rel: &str) -> PathBuf {
        rel.split('/').fold(self.dir(), |p, part| p.join(part))
    }

    pub fn write(&self, rel: &str, bytes: &[u8]) {
        std::fs::write(self.file(rel), bytes).unwrap();
    }

    pub fn remove(&self, rel: &str) {
        std::fs::remove_file(self.file(rel)).unwrap();
    }

    pub fn edit_manifest(&self, change: impl FnOnce(&mut Value)) {
        let path = self.file("manifest.json");
        let text = std::fs::read_to_string(&path).unwrap();
        let mut m: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).unwrap();
        change(&mut m);
        std::fs::write(path, serde_json::to_string(&m).unwrap()).unwrap();
    }

    pub fn add_mod(&self, file: &str, bytes: Vec<u8>, default: bool) {
        self.write(&format!("addons/{file}"), &bytes);
        self.edit_manifest(|m| {
            m["mods"].as_array_mut().unwrap().push(serde_json::json!(
                {"file": file, "name": file, "description": "planted", "default": default, "category": "qol"}
            ));
        });
    }
}

impl Drop for Pack {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

/// A VPK (version 2) holding these files.
pub fn vpk(files: &[(&str, &[u8])]) -> Vec<u8> {
    let (mut tree, mut data) = (Vec::new(), Vec::new());
    let z = |tree: &mut Vec<u8>, s: &str| {
        tree.extend(s.as_bytes());
        tree.push(0);
    };
    for (path, bytes) in files {
        let (dir, leaf) = path.rsplit_once('/').unwrap_or((" ", path));
        let (stem, ext) = leaf.rsplit_once('.').unwrap();
        z(&mut tree, ext);
        z(&mut tree, dir);
        z(&mut tree, stem);
        tree.extend(crc32(bytes).to_le_bytes());
        tree.extend(0u16.to_le_bytes());
        tree.extend(0x7fffu16.to_le_bytes());
        tree.extend((data.len() as u32).to_le_bytes());
        tree.extend((bytes.len() as u32).to_le_bytes());
        tree.extend(0xffffu16.to_le_bytes());
        data.extend_from_slice(bytes);
        z(&mut tree, "");
        z(&mut tree, "");
    }
    z(&mut tree, "");
    let mut out = Vec::new();
    for n in [0x55AA_1234u32, 2, tree.len() as u32, data.len() as u32, 0, 0, 0] {
        out.extend(n.to_le_bytes());
    }
    out.extend(tree);
    out.extend(data);
    out
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut c = !0u32;
    for b in bytes {
        c ^= u32::from(*b);
        for _ in 0..8 {
            c = if c & 1 == 1 {
                (c >> 1) ^ 0xEDB8_8320
            } else {
                c >> 1
            };
        }
    }
    !c
}
