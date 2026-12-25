//! What a mod of the player's own is called and what it does: from the text a mod file may carry about itself, and
//! else from its file list alone.

use crate::addons::hero_name;
use crate::ps;
use regex_lite::Regex;
use std::sync::LazyLock;

/// What a mod's own `addoninfo.txt` says of it, cleaned for showing. "" where it says nothing that is a name.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct About {
    pub title: String,
    pub author: String,
    /// Put together from several mods.
    pub merged: bool,
}

/// The longest a name is shown.
const NAME: usize = 80;

/// Control characters and runs of spaces to one space, trimmed, at most `most` characters.
pub fn clean(text: &str, most: usize) -> String {
    let spaced: String = text
        .chars()
        .map(|c| if c.is_control() || c == '\u{feff}' { ' ' } else { c })
        .collect();
    let joined = spaced.split_whitespace().collect::<Vec<_>>().join(" ");
    if joined.chars().count() <= most {
        return joined;
    }
    let start: String = joined.chars().take(most.saturating_sub(3)).collect();
    format!("{}...", start.trim_end())
}

/// `title` cleaned and cut to the length a name is shown at, or "" where it is no name: only digits, "pak05",
/// "addon" and the like.
pub fn name(title: &str) -> String {
    let title = clean(title, usize::MAX);
    let low = title.to_lowercase();
    let pak = low
        .strip_prefix("pak")
        .map(|rest| rest.strip_suffix("_dir").unwrap_or(rest))
        .is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()));
    let none = pak
        || low.chars().all(|c| c.is_ascii_digit())
        || ["addon", "my addon", "untitled", "test"].contains(&low.as_str());
    if none { String::new() } else { clean(&title, NAME) }
}

/// The words of a KeyValues text: names and values, quoted or bare, and the braces (None).
fn words(text: &str) -> Vec<Option<String>> {
    let mut out = Vec::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '{' | '}' => out.push(None),
            '/' if chars.peek() == Some(&'/') => while chars.next().is_some_and(|c| c != '\n') {},
            '"' => {
                let mut word = String::new();
                while let Some(c) = chars.next() {
                    match c {
                        '"' => break,
                        '\\' if matches!(chars.peek(), Some('"' | '\\')) => word.extend(chars.next()),
                        c => word.push(c),
                    }
                }
                out.push(Some(word));
            }
            c if c.is_whitespace() => {}
            c => {
                let mut word = String::from(c);
                while let Some(c) = chars.next_if(|c| !c.is_whitespace() && !matches!(c, '{' | '}' | '"')) {
                    word.push(c);
                }
                out.push(Some(word));
            }
        }
    }
    out
}

/// The name and the author in an `addoninfo.txt`. Never an error: a bad file says less.
pub fn about(bytes: &[u8]) -> About {
    let text = String::from_utf8_lossy(bytes);
    let (mut title, mut author) = (None, None);
    let mut key: Option<String> = None;
    for word in words(text.trim_start_matches('\u{feff}')) {
        match (word, key.take()) {
            (None, _) => {}
            (Some(word), None) => key = Some(word),
            (Some(value), Some(key)) => {
                if key.eq_ignore_ascii_case("addontitle") {
                    title.get_or_insert(value);
                } else if key.eq_ignore_ascii_case("addonauthor") {
                    author.get_or_insert(value);
                }
            }
        }
    }
    let mut author = clean(&author.unwrap_or_default(), NAME);
    let merged = author == "Multiple (merged)";
    let title = title.unwrap_or_default();
    let mut title = clean(&title, usize::MAX);
    if let Some(start) = title.strip_suffix(&format!(" - {author}")) {
        title = start.trim_end().to_string();
    }
    if merged {
        author.clear();
    }
    About {
        title: name(&title),
        author,
        merged,
    }
}

/// What a file list says of a mod.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Described {
    /// A name made of what it changes.
    pub title: String,
    /// What it does, in a few words. "" when nothing can be said.
    pub does: String,
    /// The kinds of files, two at most: "Sounds and HUD".
    pub kinds: String,
    /// It changes the HUD.
    pub hud: bool,
    /// Named after its heroes.
    pub hero: bool,
}

/// The kinds of files, in the order they are named.
const KINDS: [&str; 8] = [
    "Skin",
    "Effects",
    "Sounds",
    "HUD",
    "Map",
    "Game data",
    "Text",
    "Other files",
];
const SKIN: usize = 0;
const EFFECTS: usize = 1;
const SOUNDS: usize = 2;
const HUD: usize = 3;
const MAP: usize = 4;
const DATA: usize = 5;
const OTHER: usize = 7;

/// The parts of the HUD: what a file name holds, and what the part is called. The first that fits counts, so
/// "ability" comes late: many names hold it.
const PARTS: [(&[&str], &str); 10] = [
    (&["unit_status", "health_bar", "healthbar"], "health bars"),
    (&["minimap"], "minimap"),
    (&["crosshair"], "crosshair"),
    (&["top_bar", "topbar"], "top bar"),
    (&["hero_shop", "shop_mod", "quickbuy"], "shop"),
    (&["hero_builds"], "hero builds"),
    (&["hud_event_indicator"], "damage numbers"),
    (&["scoreboard"], "scoreboard"),
    (&["ability", "abilities", "element_"], "ability display"),
    (&[], "hero pictures"),
];

/// The part of the HUD a file under panorama/ belongs to, by its place in [`PARTS`].
fn hud_part(path: &str) -> Option<usize> {
    let (folders, file) = path.rsplit_once('/').unwrap_or(("", path));
    let name = file.rsplit_once('.').map_or(file, |(name, _)| name);
    PARTS.iter().position(|(held, part)| match *part {
        "crosshair" if folders.contains("images/crosshair") => true,
        "hero pictures" => folders.contains("images/heroes"),
        _ => held.iter().any(|h| name.contains(h)),
    })
}

/// "A", "A and B", "A, B and C".
fn listed(words: &[&str]) -> String {
    match words {
        [start @ .., last] if !start.is_empty() => format!("{} and {last}", start.join(", ")),
        _ => words.concat(),
    }
}

fn small(kind: &str) -> String {
    if kind == KINDS[HUD] {
        kind.into()
    } else {
        kind.to_lowercase()
    }
}

/// Names and describes a mod from the paths of its files. No path: the file could not be read.
pub fn describe<'a>(paths: impl IntoIterator<Item = &'a str>) -> Described {
    static INFO: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^(addoninfo\.txt|modinfo\.json|readme[^/]*|[^/]*\.(png|jpg))$").expect("regex")
    });
    static MODEL: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^(?:materials/)?models/heroes(?:_wip|_staging)?/([^/]+)/").expect("regex")
    });
    static ABILITY: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^particles/abilities/([^/]+)/").expect("regex"));
    static WEAPON: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"weapon|_gun|/gun|_wpn|pistol|rifle|shotgun").expect("regex"));

    let mut files = 0;
    let mut there = [false; 8];
    let mut music = true;
    // hero -> (files, model, weapon, effects)
    let mut heroes: Vec<(String, usize, [bool; 3])> = Vec::new();
    let mut parts = [false; PARTS.len()];
    let mut any = false;
    for p in paths {
        any = true;
        let s = ps::lower_inv(p);
        if INFO.is_match(&s) {
            continue;
        }
        files += 1;
        let kind = match s.split('/').next().unwrap_or("") {
            "models" | "materials" => SKIN,
            "particles" => EFFECTS,
            "sounds" | "soundevents" | "soundstacks" => SOUNDS,
            "panorama" => HUD,
            "maps" => MAP,
            "scripts" => DATA,
            "resource" => 6,
            _ => OTHER,
        };
        there[kind] = true;
        music &= kind != SOUNDS || s.starts_with("sounds/music/");
        if kind == HUD
            && let Some(part) = hud_part(&s)
        {
            parts[part] = true;
        }
        let hero = match MODEL.captures(&s) {
            Some(m) if !["_prefabs", "items", "gen_man"].contains(&&m[1]) => {
                Some((hero_name(&m[1]), usize::from(WEAPON.is_match(&s))))
            }
            _ => ABILITY.captures(&s).map(|m| (hero_name(&m[1]), 2)),
        };
        if let Some((name, part)) = hero {
            let i = heroes.iter().position(|h| h.0 == name).unwrap_or_else(|| {
                heroes.push((name, 0, [false; 3]));
                heroes.len() - 1
            });
            heroes[i].1 += 1;
            heroes[i].2[part] = true;
        }
    }
    if !any {
        return Described {
            title: "Unreadable file".into(),
            ..Described::default()
        };
    }
    let kinds: Vec<&str> = (0..KINDS.len())
        .filter(|&k| there[k])
        .take(2)
        .map(|k| KINDS[k])
        .collect();
    let kinds = match kinds[..] {
        [a, b] => format!("{a} and {}", small(b)),
        _ => kinds.concat(),
    };
    heroes.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| ps::fold(&a.0).cmp(&ps::fold(&b.0))));
    let names: Vec<&str> = heroes.iter().map(|h| h.0.as_str()).collect();
    let only = |kind: usize| there.iter().enumerate().all(|(k, on)| *on == (k == kind));
    let said = |title: &str, does: &str| (title.to_string(), does.to_string());
    let (title, does) = match heroes.as_slice() {
        [(name, _, [model, weapon, effects])] => {
            let whose = if name.ends_with('s') { "'" } else { "'s" };
            let what: Vec<&str> = [(*model, "model"), (*weapon, "weapon"), (*effects, "effects")]
                .iter()
                .filter(|(on, _)| *on)
                .map(|(_, word)| *word)
                .collect();
            let title = if *model || *weapon { "skin" } else { "effects" };
            (
                format!("{name} {title}"),
                format!("Changes {name}{whose} {}", listed(&what)),
            )
        }
        [_, _] | [_, _, _] => (
            format!("Skins for {}", listed(&names)),
            "Changes how these heroes look".into(),
        ),
        [_, _, _, ..] => (
            format!("Skins for {} heroes", names.len()),
            format!("Changes how {}, {} and others look", names[0], names[1]),
        ),
        [] if only(HUD) => {
            let found: Vec<&str> = (0..PARTS.len())
                .filter(|&i| parts[i])
                .map(|i| PARTS[i].1)
                .collect();
            match found[..] {
                [] => said("HUD mod", "Changes the HUD"),
                [part] => {
                    let mut title = match part {
                        "health bars" => "Health bar".to_string(),
                        part => part.to_string(),
                    };
                    title[..1].make_ascii_uppercase();
                    (format!("{title} mod"), format!("Changes the {part}"))
                }
                [a, b] => said("HUD mod", &format!("Changes the {a} and the {b}")),
                [a, b, ..] => said("HUD mod", &format!("Changes the {a}, the {b} and more")),
            }
        }
        [] if only(SOUNDS) => said(
            "Sound mod",
            if music { "Changes music" } else { "Changes sounds" },
        ),
        [] if only(EFFECTS) => said("Effects mod", "Changes effects"),
        [] if only(SKIN) => said("Look mod", "Changes models and surfaces"),
        [] if there[MAP] => said("Map mod", "Changes the map"),
        [] if there[DATA] => said("Game data mod", "Changes game data"),
        [] if there[HUD] => {
            let other = (0..KINDS.len())
                .find(|&k| k != HUD && there[k])
                .map_or(String::new(), |k| small(KINDS[k]));
            said("HUD mod", &format!("Changes the HUD and {other}"))
        }
        [] => {
            let s = if files == 1 { "" } else { "s" };
            (format!("Mod with {files} file{s}"), kinds.clone())
        }
    };
    Described {
        title,
        does,
        kinds,
        hud: there[HUD],
        hero: !heroes.is_empty(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(paths: &[&str]) -> (String, String, String) {
        let d = describe(paths.iter().copied());
        (d.title, d.does, d.kinds)
    }

    fn is(paths: &[&str], title: &str, does: &str, kinds: &str) {
        assert_eq!(
            said(paths),
            (title.into(), does.into(), kinds.into()),
            "{paths:?}"
        );
    }

    #[test]
    fn a_hero_names_the_mod() {
        let model = "models/heroes_wip/venator/a.vmdl_c";
        let gun = "models/heroes/venator/gun/b.vmdl_c";
        let effect = "particles/abilities/venator/c.vpcf_c";
        is(&[model], "Venator skin", "Changes Venator's model", "Skin");
        is(
            &[model, effect],
            "Venator skin",
            "Changes Venator's model and effects",
            "Skin and effects",
        );
        is(
            &[model, gun, effect],
            "Venator skin",
            "Changes Venator's model, weapon and effects",
            "Skin and effects",
        );
        is(
            &[effect],
            "Venator effects",
            "Changes Venator's effects",
            "Effects",
        );
        is(
            &["models/heroes/abrams/a"],
            "Abrams skin",
            "Changes Abrams' model",
            "Skin",
        );
    }

    #[test]
    fn more_heroes_are_named_most_files_first() {
        let paths = [
            "models/heroes/haze/a",
            "models/heroes/lash/a",
            "models/heroes/lash/b",
        ];
        is(
            &paths,
            "Skins for Lash and Haze",
            "Changes how these heroes look",
            "Skin",
        );
        let three = [paths.as_slice(), &["models/heroes/seven/a"]].concat();
        is(
            &three,
            "Skins for Lash, Haze and Seven",
            "Changes how these heroes look",
            "Skin",
        );
        let five = [
            three.as_slice(),
            &["models/heroes/kelvin/a", "models/heroes/yamato/a"],
        ]
        .concat();
        is(
            &five,
            "Skins for 5 heroes",
            "Changes how Lash, Haze and others look",
            "Skin",
        );
    }

    #[test]
    fn without_a_hero_the_folders_name_the_mod() {
        is(
            &["sounds/ui/a", "soundevents/b"],
            "Sound mod",
            "Changes sounds",
            "Sounds",
        );
        is(
            &["sounds/music/a", "sounds/music/x/b"],
            "Sound mod",
            "Changes music",
            "Sounds",
        );
        is(&["particles/ui/a"], "Effects mod", "Changes effects", "Effects");
        is(
            &["materials/a", "models/props/b"],
            "Look mod",
            "Changes models and surfaces",
            "Skin",
        );
        is(&["maps/a"], "Map mod", "Changes the map", "Map");
        is(
            &["scripts/a", "resource/b"],
            "Game data mod",
            "Changes game data",
            "Game data and text",
        );
        is(
            &["panorama/layout/x", "sounds/a"],
            "HUD mod",
            "Changes the HUD and sounds",
            "Sounds and HUD",
        );
        is(
            &["cfg/x", "cursors/y"],
            "Mod with 2 files",
            "Other files",
            "Other files",
        );
        is(&[], "Unreadable file", "", "");
        // what a mod says about itself is no file of the game
        is(
            &[
                "addoninfo.txt",
                "modinfo.json",
                "readme.md",
                "cover.png",
                "sounds/a",
            ],
            "Sound mod",
            "Changes sounds",
            "Sounds",
        );
    }

    #[test]
    fn a_hud_mod_is_named_after_the_part_of_the_hud() {
        for (file, part, title) in [
            ("unit_status_v2.vcss_c", "health bars", "Health bar mod"),
            ("hud_health_bar.vxml_c", "health bars", "Health bar mod"),
            ("healthbar.vcss_c", "health bars", "Health bar mod"),
            ("hud_Minimap.vcss_c", "minimap", "Minimap mod"),
            ("hud_crosshair.vcss_c", "crosshair", "Crosshair mod"),
            ("top_bar.vcss_c", "top bar", "Top bar mod"),
            ("citadel_topbar.vcss_c", "top bar", "Top bar mod"),
            ("hero_shop.vcss_c", "shop", "Shop mod"),
            ("hud_quickbuy.vcss_c", "shop", "Shop mod"),
            ("hero_builds.vcss_c", "hero builds", "Hero builds mod"),
            (
                "hud_event_indicator.vcss_c",
                "damage numbers",
                "Damage numbers mod",
            ),
            ("scoreboard.vcss_c", "scoreboard", "Scoreboard mod"),
            (
                "hud_ability_icon.vcss_c",
                "ability display",
                "Ability display mod",
            ),
            ("element_charge.vcss_c", "ability display", "Ability display mod"),
        ] {
            let path = format!("panorama/styles/{file}");
            is(&[&path], title, &format!("Changes the {part}"), "HUD");
        }
        is(
            &["panorama/images/crosshair/a.vtex_c"],
            "Crosshair mod",
            "Changes the crosshair",
            "HUD",
        );
        is(
            &["panorama/images/heroes/a.vtex_c"],
            "Hero pictures mod",
            "Changes the hero pictures",
            "HUD",
        );
        is(
            &["panorama/layout/base.vxml_c"],
            "HUD mod",
            "Changes the HUD",
            "HUD",
        );
        let map = "panorama/styles/hud_minimap.vcss_c";
        let bars = "panorama/styles/unit_status.vcss_c";
        let other = "panorama/layout/base.vxml_c";
        is(
            &[map, bars, other],
            "HUD mod",
            "Changes the health bars and the minimap",
            "HUD",
        );
        is(
            &[map, bars, "panorama/styles/scoreboard.vcss_c"],
            "HUD mod",
            "Changes the health bars, the minimap and more",
            "HUD",
        );
    }

    #[test]
    fn reads_what_a_mod_says_about_itself() {
        let said = |text: &str| about(text.as_bytes());
        let info = |title: &str, author: &str| About {
            title: title.into(),
            author: author.into(),
            merged: false,
        };
        assert_eq!(
            said("\"AddonInfo\"\n{\n \"addontitle\" \"Bhop timer\"\n \"addonauthor\" \"someone\"\n}"),
            info("Bhop timer", "someone")
        );
        assert_eq!(
            said("// a note\naddonTitle Minimap // another\nADDONAUTHOR me"),
            info("Minimap", "me")
        );
        assert_eq!(
            said("x { addontitle \"A \\\"quoted\\\" \\\\ one\" }"),
            info("A \"quoted\" \\ one", "")
        );
        assert_eq!(said("addontitle First\naddontitle Second"), info("First", ""));
        assert_eq!(
            said("\u{feff}addontitle \"  Much \t  room\u{1}here  \""),
            info("Much room here", "")
        );
        assert_eq!(
            said("addontitle \"HUD++ - HoppCX, jcStani\" addonauthor \"HoppCX, jcStani\""),
            info("HUD++", "HoppCX, jcStani")
        );
        assert_eq!(said("addontitle \"No end"), info("No end", ""));
        assert_eq!(said("}}} { \0\u{2}"), info("", ""));
        assert_eq!(about(&[0xff, 0xfe, 0, 1]), info("", ""));
        let long = "w".repeat(100);
        assert_eq!(
            said(&format!("addontitle {long}")).title,
            format!("{}...", "w".repeat(77))
        );
        for none in [
            "",
            "1234",
            "pak17",
            "PAK17_dir",
            "Addon",
            "My Addon",
            "untitled",
            "test",
        ] {
            assert_eq!(said(&format!("addontitle \"{none}\"")).title, "", "{none}");
        }
        let merged = said("addontitle Pack addonauthor \"Multiple (merged)\"");
        assert_eq!((merged.author.as_str(), merged.merged), ("", true));
    }
}
