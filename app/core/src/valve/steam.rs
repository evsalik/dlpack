//! Is a gameinfo.gi the one that belongs to the game version that is installed now? Steam's own list of the game's
//! files answers that: it has the SHA-1 of every file. Where it can't be read, the game's version has to do.
use crate::context::APP_ID;
use crate::ps::{self, pj};
use regex_lite::Regex;
use sha1::Digest;
use std::path::Path;
use std::sync::LazyLock;

/// How Steam's list of a depot's files begins.
const MAGIC: [u8; 4] = [0xD0, 0x17, 0xF6, 0x71];

/// The game's version, "6950", from its steam.inf. "" when it can't be read.
pub fn build(citadel: &Path) -> String {
    static VERSION: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?im)^\s*ClientVersion\s*=\s*(\d+)").expect("regex"));
    ps::read_text(&citadel.join("steam.inf"))
        .and_then(|t| VERSION.captures(&t).map(|m| m[1].to_string()))
        .unwrap_or_default()
}

/// Steam's lists of the files of the installed version.
#[derive(Default)]
pub struct Lists {
    lists: Vec<Vec<u8>>,
    /// Every part of the game has one, so what is in none of them is not of this version.
    whole: bool,
}

impl Lists {
    pub fn read(game: &Path, steam: Option<&Path>) -> Lists {
        let acf = game
            .ancestors()
            .nth(2)
            .and_then(|apps| ps::read_text(&apps.join(format!("appmanifest_{APP_ID}.acf"))));
        let names = installed(&acf.unwrap_or_default());
        let lists: Vec<Vec<u8>> = names
            .iter()
            .filter_map(|n| list(&pj(steam?, &format!("depotcache/{n}.manifest"))))
            .collect();
        Lists {
            whole: !names.is_empty() && lists.len() == names.len(),
            lists,
        }
    }

    /// `None` when the lists don't tell. The names in them can be encrypted, the hashes are not, so the hash alone is
    /// looked for.
    pub fn has(&self, file: &[u8]) -> Option<bool> {
        let sha = sha1::Sha1::digest(file);
        let found = self
            .lists
            .iter()
            .any(|l| l.windows(sha.len()).any(|w| w == &sha[..]));
        (found || self.whole).then_some(found)
    }
}

/// "<depot>_<manifest>" of every part of the game that is installed.
fn installed(acf: &str) -> Vec<String> {
    static PART: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r#""(\d+)"\s*\{[^{}]*"manifest"\s+"(\d+)"[^{}]*\}"#).expect("regex"));
    static BLOCK: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#""InstalledDepots"\s*\{((?:[^{}]*\{[^{}]*\})*)[^{}]*\}"#).expect("regex")
    });
    let block = BLOCK
        .captures(acf)
        .map_or("", |m| m.get(1).map_or("", |b| b.as_str()));
    PART.captures_iter(block)
        .map(|m| format!("{}_{}", &m[1], &m[2]))
        .collect()
}

fn list(path: &Path) -> Option<Vec<u8>> {
    std::fs::read(path).ok().filter(|b| b.starts_with(&MAGIC))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_installed_parts_are_read_from_steams_note() {
        let acf = "\"AppState\"\n{\n\t\"StagedDepots\"\n\t{\n\t\t\"9\"\n\t\t{\n\t\t\t\"manifest\"\t\t\"99\"\n\t\t}\n\t}\n\t\
            \"InstalledDepots\"\n\t{\n\t\t\"1422451\"\n\t\t{\n\t\t\t\"manifest\"\t\t\"11\"\n\t\t\t\"size\"\t\t\"5\"\n\t\t}\n\t\t\
            \"1422456\"\n\t\t{\n\t\t\t\"manifest\"\t\t\"22\"\n\t\t}\n\t}\n\t\"SharedDepots\"\n\t{\n\t\t\"228989\"\t\t\"228980\"\n\t}\n}\n";
        assert_eq!(installed(acf), ["1422451_11", "1422456_22"]);
        assert!(installed("").is_empty());
    }
}
