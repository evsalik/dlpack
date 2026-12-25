//! Valve's own gameinfo.gi: how it is told from a changed one, a copy of it for when no backup holds one, and the
//! same file with the few lines that let the game load the player's own mods.
use crate::ps;
use regex_lite::Regex;
use std::sync::LazyLock;

pub mod steam;

/// As build 6950 (23 Dec 2026) and those after it ship it, byte for byte: the SHA-1 is the one in Steam's list of the
/// game's files. As long as that list has it, it is the right one, whatever the build (see `steam::Lists`).
pub const GAMEINFO: &[u8] = include_bytes!("gameinfo.gi");

/// The versions in steam.inf that are known to ship this file. Only asked when Steam's list can't be read, so a game
/// update that leaves the file alone needs no new app.
pub const GAMEINFO_BUILDS: [&str; 4] = ["6950", "6953", "6954", "6956"];

/// Ends every line `with_addons` adds.
const MARK: &str = "// added by Deadlock Pack so that your own mods load";

static ADDONS_LINE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?im)^\s*Game\s+"?citadel/addons"?"#).expect("regex"));
static GAME_LINE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?i)^(\s*)Game\s+"?(citadel|core)"?\s*(//.*)?$"#).expect("regex"));

/// Does this gameinfo.gi load no addons folder? The lines of `with_addons` don't count: such a file is Valve's too.
pub fn is_stock(text: &str) -> bool {
    !ADDONS_LINE.is_match(text) || !ADDONS_LINE.is_match(&without_addons(text))
}

/// Valve's file with the addons folder in its search paths, in the order the pack's own file has them. `None` when
/// its search paths are not where they always were.
pub fn with_addons(text: &str) -> Option<String> {
    let nl = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let (mut out, mut found) = (Vec::new(), Vec::new());
    let mut inside = false;
    for line in ps::split_lines(text) {
        match ps::trim(line).trim_matches('"') {
            "SearchPaths" => inside = true,
            "}" => inside = false,
            _ => {}
        }
        if let Some(m) = GAME_LINE.captures(line).filter(|_| inside) {
            let what = m[2].to_lowercase();
            let mut add = |key: &str, path: &str| out.push(format!("{}{key}\t\t\t\t{path}\t\t{MARK}", &m[1]));
            if what == "citadel" {
                add("Game", "citadel/addons");
            }
            // the first Game path would otherwise be where the game writes
            add("Mod", &what);
            add("Write", &what);
            found.push(what);
        }
        out.push(line.to_string());
    }
    (found == ["citadel", "core"]).then(|| out.join(nl))
}

/// The file as it was before `with_addons`.
pub fn without_addons(text: &str) -> String {
    text.split_inclusive('\n').filter(|l| !l.contains(MARK)).collect()
}

/// The same for the bytes of a file, whatever else is in it.
pub fn without_addons_bytes(bytes: Vec<u8>) -> Vec<u8> {
    let mark = |l: &&[u8]| !l.windows(MARK.len()).any(|w| w == MARK.as_bytes());
    bytes
        .split_inclusive(|b| *b == b'\n')
        .filter(mark)
        .flatten()
        .copied()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valves_file_is_the_one_in_steams_list() {
        // SHA-256 of the file whose SHA-1 is 4035ec91c3f4e9e0dfe6bf4bdecc6b7f9c52396b. A changed line end shows here.
        assert_eq!(GAMEINFO.len(), 18848);
        assert_eq!(
            ps::fold(&sha(GAMEINFO)),
            "B104F2D5C7CF319D8727D1076D59A618FD76D0BF1333EF2CF84DDCFE174AA3ED"
        );
        assert!(is_stock(&ps::decode(GAMEINFO)));
    }

    fn sha(bytes: &[u8]) -> String {
        use sha2::Digest;
        sha2::Sha256::digest(bytes)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    }

    #[test]
    fn own_mods_get_their_search_path_and_the_file_goes_back() {
        let valve = ps::decode(GAMEINFO);
        let with = with_addons(&valve).unwrap();
        let paths: Vec<String> = ps::split_lines(&with)
            .into_iter()
            .skip_while(|l| ps::trim(l) != "SearchPaths")
            .map(|l| l.split("//").next().unwrap_or_default())
            .map(|l| l.split_whitespace().collect::<Vec<_>>().join(" "))
            .filter(|l| l.starts_with("Game ") || l.starts_with("Mod ") || l.starts_with("Write "))
            .take(7)
            .collect();
        assert_eq!(
            paths,
            [
                "Game citadel/addons",
                "Mod citadel",
                "Write citadel",
                "Game citadel",
                "Mod core",
                "Write core",
                "Game core"
            ]
        );
        assert_eq!(without_addons(&with), valve);
        assert_eq!(without_addons_bytes(with.clone().into_bytes()), GAMEINFO);
        assert!(is_stock(&with));
        // a file of the pack or of a mod manager is not Valve's
        assert!(!is_stock(&with.replace(MARK, "")));
        assert_eq!(with_addons("\"GameInfo\" {}"), None);
    }
}
