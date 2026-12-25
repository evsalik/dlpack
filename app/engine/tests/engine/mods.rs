//! A small pack for the pretend GitHub: made in a moment, and one of its mods is big enough to be fetched in two parts.
use crate::pc::pack_dir;
use std::collections::BTreeMap;

/// A VPK that holds one file of `len` bytes, which gzip does not shrink to nothing.
fn vpk(name: &str, len: usize, fill: u8) -> Vec<u8> {
    let (dir, file) = name.rsplit_once('/').unwrap();
    let (file, ext) = file.rsplit_once('.').unwrap();
    let mut tree = Vec::new();
    for part in [ext, dir, file] {
        tree.extend_from_slice(part.as_bytes());
        tree.push(0);
    }
    tree.extend(u32::from(fill).to_le_bytes());
    tree.extend(0u16.to_le_bytes());
    tree.extend(0x7fffu16.to_le_bytes());
    tree.extend(0u32.to_le_bytes());
    tree.extend((len as u32).to_le_bytes());
    tree.extend(0xffffu16.to_le_bytes());
    tree.extend([0; 3]);
    let head = [0x55aa_1234u32, 2, tree.len() as u32, 0, 0, 0, 0];
    let mut out: Vec<u8> = head.iter().flat_map(|word| word.to_le_bytes()).collect();
    out.extend(tree);
    let mut x = u32::from(fill) + 1;
    for _ in 0..len {
        x = x.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        out.push((x >> 16) as u8);
    }
    out
}

pub fn pack(version: &str) -> BTreeMap<String, Vec<u8>> {
    let manifest = serde_json::json!({
        "title": "t",
        "version": format!("{version} (x)"),
        "mods": [
            {"file": "pak01_dir.vpk", "name": "Big", "default": true},
            {"file": "pak02_dir.vpk", "name": "Small", "default": true},
        ],
    });
    BTreeMap::from([
        ("manifest.json".into(), manifest.to_string().into_bytes()),
        (
            "CHANGELOG.txt".into(),
            format!("{version}\n- Something new.\n").into_bytes(),
        ),
        ("gameinfo.gi".into(), b"\"GameInfo\"\n{\n}\n".to_vec()),
        (
            "addons/pak01_dir.vpk".into(),
            vpk("models/a/x.vmdl_c", 400_000, 1),
        ),
        ("addons/pak02_dir.vpk".into(), vpk("sounds/b/z.vsnd_c", 100, 2)),
    ])
}

/// The same with the repository's own settings files: this one can be installed.
pub fn whole(version: &str) -> BTreeMap<String, Vec<u8>> {
    let mut files = pack(version);
    let dir = pack_dir();
    for entry in std::fs::read_dir(&dir).unwrap().flatten() {
        let name = entry.file_name().into_string().unwrap();
        if entry.path().is_file() && !["manifest.json", "CHANGELOG.txt"].contains(&name.as_str()) {
            files.insert(name, std::fs::read(entry.path()).unwrap());
        }
    }
    files
}
