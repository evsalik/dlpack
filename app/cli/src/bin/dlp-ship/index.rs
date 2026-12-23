//! mods.json, the index the app reads: every file of the pack with its size and SHA256, unpacked and as
//! downloaded, and the commit they are downloaded from.
use crate::git::Git;
use crate::pack::Pack;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub const NAME: &str = "mods.json";
/// The first app that reads this index.
pub const FIRST_APP: &str = "1.0.0-beta.4";

#[derive(Serialize, Deserialize, Debug, PartialEq)]
pub struct Blob {
    pub size: u64,
    pub sha256: String,
}

#[derive(Serialize, Deserialize, Debug, PartialEq)]
pub struct Tree {
    pub size: u64,
    pub sha256: String,
    pub gz: Blob,
}

#[derive(Serialize, Deserialize, Debug, PartialEq)]
pub struct Entry {
    pub path: String,
    pub size: u64,
    pub sha256: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gz: Option<Blob>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tree: Option<Tree>,
}

#[derive(Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Index {
    pub schema: u64,
    pub serial: u64,
    pub min_app: String,
    pub commit: String,
    pub pack: String,
    pub files: Vec<Entry>,
}

fn blob(bytes: &[u8]) -> Blob {
    Blob {
        size: bytes.len() as u64,
        sha256: Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect(),
    }
}

/// The manifest first, then the other files by path.
pub fn entries(pack: &Pack) -> Vec<Entry> {
    let mut out: Vec<Entry> = pack
        .iter()
        .map(|(path, f)| {
            let own = blob(&f.bytes);
            Entry {
                path: path.clone(),
                size: own.size,
                sha256: own.sha256,
                gz: f.gz.as_deref().map(blob),
                tree: f.tree.as_ref().map(|(tree, gz)| {
                    let t = blob(tree);
                    Tree {
                        size: t.size,
                        sha256: t.sha256,
                        gz: blob(gz),
                    }
                }),
            }
        })
        .collect();
    out.sort_by_key(|e| e.path != "manifest.json");
    out
}

pub fn parse(text: &[u8]) -> Result<Index, String> {
    serde_json::from_slice(text).map_err(|e| format!("{NAME} is damaged: {e}"))
}

pub fn write(git: &Git, index: &Index) -> Result<(), String> {
    let mut text = serde_json::to_string_pretty(index).map_err(|e| e.to_string())?;
    text.push('\n');
    std::fs::write(git.repo.join(NAME), text).map_err(|e| format!("{NAME}: {e}"))
}

/// The index of every commit that changed it, newest first.
pub fn history(git: &Git) -> Result<Vec<Index>, String> {
    let commits = git.run(&["log", "--format=%H", "--", NAME])?;
    Ok(commits
        .lines()
        .filter_map(|c| git.bytes(&["show", &format!("{c}:{NAME}")]).ok())
        .filter_map(|b| parse(&b).ok())
        .collect())
}
