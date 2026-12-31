//! Outdated mods (L1006-1051) and the addons folder: the pack's mods next to the player's own (L1053-1658).
//! The scan reads the folder; the plan only says what would be removed and moved.
use crate::model::ModEntry;
use crate::ps::{self, CiMap, CiSet};
use crate::{variants, vpk};
use regex_lite::Regex;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

/// modFile -> gamePath -> CRC32.
pub type BaseCrcs = CiMap<CiMap<u32>>;

/// `Read-BaseCrcs` (L1018): pack\basecrc.txt, lines of mod TAB path TAB hex CRC.
pub fn read_base_crcs(path: &Path) -> Result<BaseCrcs, String> {
    let mut out: BaseCrcs = CiMap::new();
    let Some(text) = ps::read_text(path) else {
        return Ok(out);
    };
    for line in ps::split_lines(&text) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let parts: Vec<&str> = line.split('\t').collect();
        if parts.len() != 3 {
            continue;
        }
        let hex = parts[2]
            .strip_prefix("0x")
            .or_else(|| parts[2].strip_prefix("0X"))
            .unwrap_or(parts[2]);
        let crc = u32::from_str_radix(hex, 16)
            .map_err(|_| format!("basecrc.txt: \"{}\" is not a CRC", parts[2]))?;
        if !out.contains(parts[0]) {
            out.insert(parts[0], CiMap::new());
        }
        out.get_mut(parts[0]).expect("just added").insert(parts[1], crc);
    }
    Ok(out)
}

/// `Get-StaleMods` (L1034): modFile -> number of its game files that differ now; only mods with at least one.
pub fn stale_mods(game_pak: &Path, base: &BaseCrcs) -> Result<CiMap<usize>, String> {
    let mut stale = CiMap::new();
    if base.is_empty() {
        return Ok(stale);
    }
    let wanted: Vec<&str> = base.iter().flat_map(|(_, m)| m.keys()).collect();
    let game = vpk::read(game_pak, Some(&wanted))?;
    for (file, paths) in base.iter() {
        let n = paths
            .iter()
            .filter(|(p, crc)| game.get(p).is_some_and(|g| g != *crc))
            .count();
        if n > 0 {
            stale.insert(file, n);
        }
    }
    Ok(stale)
}

/// The outdated-mods step of `Get-Context` (L2561): the counts, and why they could not be worked out.
pub fn check_stale(citadel_dir: &Path, pack_dir: &Path) -> (CiMap<usize>, Option<String>) {
    let game_pak = citadel_dir.join("pak01_dir.vpk");
    let result = read_base_crcs(&pack_dir.join("basecrc.txt")).and_then(|base| {
        if base.is_empty() || !game_pak.is_file() {
            Ok(CiMap::new())
        } else {
            stale_mods(&game_pak, &base)
        }
    });
    match result {
        Ok(s) => (s, None),
        Err(e) => (CiMap::new(), Some(e)),
    }
}

/// Hero folder and code names -> names in the game (L1068).
const HERO_NAMES: &[(&str, &str)] = &[
    ("abrams", "Abrams"),
    ("archer", "Grey Talon"),
    ("artist", "Violet"),
    ("astro", "Holliday"),
    ("atlas", "Abrams"),
    ("baba", "Baba"),
    ("bebop", "Bebop"),
    ("boho", "Boho"),
    ("bookworm", "Paige"),
    ("chessmaster", "Solomon"),
    ("chrono", "Paradox"),
    ("deadpack", "Deadman Danny"),
    ("digger", "Mo & Krill"),
    ("doorman", "The Doorman"),
    ("doorman_v2", "The Doorman"),
    ("drifter", "Drifter"),
    ("druid", "Druid"),
    ("dynamo", "Dynamo"),
    ("engineer", "McGinnis"),
    ("familiar", "Rem"),
    ("fencer", "Apollo"),
    ("forge", "McGinnis"),
    ("fortuna", "Fortuna"),
    ("frank", "Victor"),
    ("geist", "Lady Geist"),
    ("ghost", "Lady Geist"),
    ("gigawatt", "Seven"),
    ("gigawatt_prisoner", "Seven"),
    ("graf", "Graf"),
    ("graffiti_girl", "Graf"),
    ("grey_talon", "Grey Talon"),
    ("gunslinger", "Gunslinger"),
    ("haze", "Haze"),
    ("hornet", "Vindicta"),
    ("hornet_v3", "Vindicta"),
    ("inferno", "Infernus"),
    ("ivy", "Ivy"),
    ("kelvin", "Kelvin"),
    ("kelvin_v2", "Kelvin"),
    ("krill", "Mo & Krill"),
    ("lash", "Lash"),
    ("magician", "Sinclair"),
    ("magician_v2", "Sinclair"),
    ("mcginnis", "McGinnis"),
    ("mirage", "Mirage"),
    ("mirage_v2", "Mirage"),
    ("nano", "Calico"),
    ("necro", "Graves"),
    ("nurse", "Nurse Harrow"),
    ("operative", "Raven"),
    ("orion", "Grey Talon"),
    ("pocket", "Pocket"),
    ("priest", "Venator"),
    ("prof_dynamo", "Dynamo"),
    ("punkgoat", "Billy"),
    ("ratking", "Rat King"),
    ("shiv", "Shiv"),
    ("skyrunner", "Skyrunner"),
    ("swan", "Swan"),
    ("synth", "Pocket"),
    ("tengu", "Ivy"),
    ("unicorn", "Celeste"),
    ("vampirebat", "Mina"),
    ("vindicta", "Vindicta"),
    ("viper", "Vyper"),
    ("viscous", "Viscous"),
    ("warden", "Warden"),
    ("werewolf", "Silver"),
    ("wraith", "Wraith"),
    ("wrecker", "Wrecker"),
    ("yamato", "Yamato"),
    ("yamato_v2", "Yamato"),
];

/// `Get-HeroName` (L1357): 'wraith_magician' -> 'Wraith'; unknown folders come back capitalised.
pub fn hero_name(folder: &str) -> String {
    let lower = ps::lower_inv(folder);
    let mut f = lower.as_str();
    while !f.is_empty() {
        if let Some((_, name)) = HERO_NAMES.iter().find(|(k, _)| ps::eq_ci(k, f)) {
            return name.to_string();
        }
        match f.rfind('_') {
            Some(cut) if cut > 0 => f = &f[..cut],
            _ => break,
        }
    }
    let mut c = folder.chars();
    let first: String = c.next().into_iter().collect();
    ps::fold(&first) + c.as_str()
}

/// Counts by name in first-seen order.
fn bump<T: Default>(list: &mut Vec<(String, T)>, key: &str) -> usize {
    list.iter()
        .position(|(k, _)| ps::eq_ci(k, key))
        .unwrap_or_else(|| {
            list.push((key.to_string(), T::default()));
            list.len() - 1
        })
}

const HERO_PARTS: [&str; 3] = ["model", "weapon", "ability effects"];

#[derive(Default)]
struct Hero {
    files: usize,
    parts: [bool; 3],
}

/// `Get-ModLabel` (L1370): a short description of a mod from its file list.
pub fn mod_label<'a>(paths: impl IntoIterator<Item = &'a str>) -> String {
    static MODEL: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^(?:materials/)?models/heroes(?:_wip|_staging)?/([^/]+)/").expect("regex")
    });
    static ABILITY: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^particles/abilities/([^/]+)/").expect("regex"));
    const WEAPON: [&str; 7] = ["weapon", "_gun", "/gun", "_wpn", "pistol", "rifle", "shotgun"];

    let mut count = 0;
    let mut heroes: Vec<(String, Hero)> = Vec::new();
    let mut other: Vec<(String, ())> = Vec::new();
    let mut kinds: Vec<(String, usize)> = Vec::new();
    for p in paths {
        count += 1;
        let s = ps::lower_inv(p);
        let mut hero = None;
        match MODEL.captures(&s) {
            Some(m) if !["_prefabs", "items", "gen_man"].contains(&&m[1]) => {
                hero = Some((
                    hero_name(&m[1]),
                    usize::from(WEAPON.iter().any(|w| s.contains(w))),
                ))
            }
            _ => {
                if let Some(m) = ABILITY.captures(&s) {
                    hero = Some((hero_name(&m[1]), 2));
                }
            }
        }
        if let Some((name, part)) = hero {
            let i = bump(&mut heroes, &name);
            heroes[i].1.files += 1;
            heroes[i].1.parts[part] = true;
        } else if s.starts_with("models/npc/") || s.starts_with("models/npc_units/") {
            bump(&mut other, "troopers and NPCs");
        } else if s.starts_with("models/weapons/") {
            bump(&mut other, "weapons");
        } else if s.starts_with("models/items/") {
            bump(&mut other, "items");
        }
        let kind = match s.split('/').next().unwrap_or("") {
            "panorama" => "HUD",
            "particles" => "effects",
            "sounds" | "soundevents" => "sounds",
            "models" => "models",
            "materials" => "materials",
            "maps" => "map",
            "scripts" => "game data",
            "resource" => "text",
            _ => "other files",
        };
        let i = bump(&mut kinds, kind);
        kinds[i].1 += 1;
    }
    if count == 0 {
        return "could not read its file list".into();
    }
    let files = if count == 1 {
        "1 file".to_string()
    } else {
        format!("{count} files")
    };
    // The script lists these and breaks ties in hashtable order, which is random; here the order is fixed.
    let others = ["troopers and NPCs", "weapons", "items"]
        .into_iter()
        .filter(|k| other.iter().any(|(o, _)| o == k))
        .collect::<Vec<_>>()
        .join(", ");
    if !heroes.is_empty() {
        heroes.sort_by(|a, b| {
            b.1.files
                .cmp(&a.1.files)
                .then_with(|| ps::fold(&a.0).cmp(&ps::fold(&b.0)))
        });
        let mut text = if heroes.len() == 1 {
            let (name, h) = &heroes[0];
            let parts: Vec<&str> = (0..3).filter(|&i| h.parts[i]).map(|i| HERO_PARTS[i]).collect();
            format!("{name} skin ({})", parts.join(", "))
        } else {
            let shown: Vec<&str> = heroes.iter().take(4).map(|(n, _)| n.as_str()).collect();
            let mut t = format!("skins: {}", shown.join(", "));
            if heroes.len() > 4 {
                t += &format!(" and {} more", heroes.len() - 4);
            }
            t
        };
        if !other.is_empty() {
            text += &format!(" + {others}");
        }
        return format!("{text}, {files}");
    }
    if !other.is_empty() {
        return format!("skin for {others}, {files}");
    }
    kinds.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| ps::fold(&a.0).cmp(&ps::fold(&b.0))));
    let top: Vec<&str> = kinds.iter().take(2).map(|(k, _)| k.as_str()).collect();
    format!("{}, {files}", top.join(" + "))
}

/// What `Get-ModKind` says about a file list.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct KindInfo {
    pub mod_type: String,
    pub risky: bool,
    pub reason: String,
}

/// `Get-ModKind` (L1434): what kind of mod a file list is, and whether it is safe to keep without asking.
pub fn mod_kind<'a>(paths: impl IntoIterator<Item = &'a str>) -> KindInfo {
    static INFO: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^(addoninfo\.txt|modinfo\.json|readme[^/]*|[^/]*\.(png|jpg|txt|json))\n?$")
            .expect("regex")
    });
    let mut parts: Vec<&str> = Vec::new();
    let mut n = 0;
    for p in paths {
        n += 1;
        let s = ps::lower_inv(p);
        let part = match s.split('/').next().unwrap_or("") {
            "models" | "materials" => "look",
            "particles" => "effects",
            "sounds" | "soundevents" => "sound",
            "panorama" => "hud",
            "scripts" => "scripts",
            "maps" => "map",
            "resource" => "text",
            _ if INFO.is_match(&s) => "info",
            _ => "other",
        };
        if !parts.contains(&part) {
            parts.push(part);
        }
    }
    if n == 0 {
        return KindInfo {
            mod_type: "Unreadable".into(),
            risky: true,
            reason: "its file list could not be read".into(),
        };
    }
    let has = |x: &str| parts.contains(&x);
    let only = |set: &[&str]| parts.iter().all(|p| set.contains(p));
    let risky: Vec<&str> = [
        (
            "hud",
            "changes the HUD, which can break or crash the game after a Deadlock update",
        ),
        (
            "scripts",
            "changes game data (scripts), which can break gameplay and does not work on servers",
        ),
        ("map", "changes the map"),
        ("other", "changes files of an unknown kind"),
    ]
    .iter()
    .filter(|(p, _)| has(p))
    .map(|(_, t)| *t)
    .collect();
    let cosmetic = only(&["look", "effects", "info"]);
    let mod_type = if cosmetic && has("look") {
        "Skin"
    } else if cosmetic {
        "Effects"
    } else if only(&["sound", "info"]) {
        "Sound"
    } else if only(&["hud", "info", "text"]) {
        "HUD"
    } else if only(&["scripts", "info", "text"]) {
        "Gameplay"
    } else if only(&["look", "effects", "sound", "info", "text"]) {
        "Skin + sound"
    } else {
        "Mixed"
    };
    KindInfo {
        mod_type: mod_type.into(),
        risky: !risky.is_empty(),
        reason: risky.join("; "),
    }
}

/// modFile -> the game files the pack's mod contains, in manifest order.
pub type PackModPaths = CiMap<CiSet>;

/// `Get-PackModPaths` (L1326). A missing or unreadable file gives an empty set. The script reads this once;
/// keep the result and pass it on.
pub fn pack_mod_paths(manifest: &Value, pack_dir: &Path) -> PackModPaths {
    ModEntry::all(manifest)
        .into_iter()
        .map(|m| {
            let p = ps::pj(&pack_dir.join("addons"), &m.file);
            let set = if p.is_file() {
                vpk::read(&p, None).map(CiMap::into_set).unwrap_or_default()
            } else {
                CiSet::new()
            };
            (m.file, set)
        })
        .collect()
}

/// `Get-SlotNumber` (L1343): pak07_dir.vpk -> 7, anything that is not pakNN_(dir|NNN).vpk -> -1.
pub fn slot_number(file_name: &str) -> i32 {
    let b = file_name.as_bytes();
    let digits = |r: std::ops::Range<usize>| b[r].iter().all(u8::is_ascii_digit);
    let ok = b.len() == 13
        && b[..3].eq_ignore_ascii_case(b"pak")
        && digits(3..5)
        && b[5] == b'_'
        && (b[6..9].eq_ignore_ascii_case(b"dir") || digits(6..9))
        && b[9..].eq_ignore_ascii_case(b".vpk");
    if ok {
        ((b[3] - b'0') * 10 + (b[4] - b'0')) as i32
    } else {
        -1
    }
}

/// `Get-SlotFileName` (L1351): (7, "pak12_000.vpk") -> "pak07_000.vpk".
pub fn slot_file_name(slot: i32, file_name: &str) -> String {
    format!("pak{slot:02}{}", file_name.get(5..).unwrap_or(""))
}

#[derive(Clone, Debug, PartialEq)]
pub struct AddonFile {
    pub name: String,
    pub path: PathBuf,
    pub len: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlotKind {
    /// The player's own mod.
    Foreign,
    /// Leftover parts with no _dir file.
    Parts,
    /// A copy of one of the pack's mods.
    Pack,
}

#[derive(Clone, Debug)]
pub struct Slot {
    pub slot: i32,
    /// pakNN_dir.vpk
    pub name: String,
    pub files: Vec<AddonFile>,
    pub bytes: u64,
    pub kind: SlotKind,
    /// The pack mod whose file list is closest, also when that is not close enough to be a copy.
    pub pack_mod: Option<String>,
    pub paths: CiSet,
    pub label: String,
    /// Filled for the player's own mods only.
    pub mod_type: String,
    pub risky: bool,
    pub reason: String,
    pub pack_overlap: Vec<String>,
    pub default_keep: bool,
    pub readable: bool,
    /// Why the _dir file could not be read (the script logs it).
    pub read_error: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct Scan {
    pub slots: Vec<Slot>,
    /// Names of everything that is not a numbered mod file.
    pub others: Vec<String>,
}

/// Old files of two of the pack's mods, installed by hand up to 3.2.0 on other numbers. Too little in them is the
/// same as today's files to tell by contents: damage numbers as pak11, the headshot flash as pak03 or pak04.
const FORMER_PACK_SHA: [&str; 7] = [
    "59736D233C4A8AEAC917C568C71B11FD3EDEFB6D0B229F557029445EBF6E7E7C",
    "F3D3308F0C5B67AE77B5A9C141464BC9D4CD2012BFE8F8A58B494FCBC4C5D933",
    "7FE1D524A4C0D41474899F1E1DF16311A43BEFA44B8EECD56B1CD10BC80C8365",
    "8BC6D6C86953544D46E7284A21FB85DE1EE54812768883BD577F559F0AB7E2B1",
    "C7BB33357F0312C32E54B39A194547CB24AE12C14F136E509BE9F0A18D960055",
    "FFAD71D18A1BF214C2D08725CBECB04A2EE1CE0C22A381DFD115499B2B7B1B42",
    "FD94DAF928B98C3AA3C3E16F652EEBD1D9D9F2366D6DA2A391D9017CEDC07995",
];

/// The same file names are not enough: a player's own sound, particle or HUD mod replaces exactly the same files.
/// On the pack mod's own number it is the pack's. On another number (an old pack numbering) at least 40% of the
/// files must also have the same contents.
fn same_as_pack(dir_file: &Path, slot: i32, best: &str, pack_dir: &Path) -> bool {
    if slot_number(best) == slot {
        return true;
    }
    let former = std::fs::read(dir_file).is_ok_and(|bytes| {
        let sha: String = Sha256::digest(&bytes)
            .iter()
            .map(|b| format!("{b:02X}"))
            .collect();
        FORMER_PACK_SHA.contains(&sha.as_str())
    });
    if former {
        return true;
    }
    let (Ok(have), Ok(ours)) = (
        vpk::read(dir_file, None),
        vpk::read(&ps::pj(&pack_dir.join("addons"), best), None),
    ) else {
        return false;
    };
    let same = have.iter().filter(|(k, v)| ours.get(k) == Some(*v)).count();
    same as f64 >= have.len() as f64 * 0.4
}

/// `Get-AddonsScan` (L1474): everything in the addons folder, by number. An error means the folder is there but
/// could not be listed.
pub fn scan_addons(
    addons_dir: &Path,
    manifest: &Value,
    pack_dir: &Path,
    pack_paths: &PackModPaths,
) -> Result<Scan, String> {
    let mut scan = Scan::default();
    if !addons_dir.is_dir() {
        return Ok(scan);
    }
    let mut groups: std::collections::BTreeMap<i32, Vec<AddonFile>> = Default::default();
    for item in ps::dir_items(addons_dir).map_err(|e| e.to_string())? {
        let slot = if item.is_dir { -1 } else { slot_number(&item.name) };
        if slot < 1 {
            scan.others.push(item.name);
        } else {
            groups.entry(slot).or_default().push(AddonFile {
                name: item.name,
                path: item.path,
                len: item.len,
            });
        }
    }
    let mods = ModEntry::all(manifest);
    let variant_paths: Vec<(String, CiSet)> = mods
        .iter()
        .flat_map(|m| {
            variants::variant_keys(m, "choiceVariants").into_iter().map(|id| {
                let file = variants::mod_source(&variants::choice_copy(m, &id), pack_dir);
                (
                    m.file.clone(),
                    vpk::read(&file, None).map(CiMap::into_set).unwrap_or_default(),
                )
            })
        })
        .collect();
    for (slot, files) in groups {
        let dir = files
            .iter()
            .rfind(|f| ps::lower_inv(&f.name).ends_with("_dir.vpk"));
        let (mut set, mut readable, mut read_error) = (CiSet::new(), false, None);
        if let Some(d) = dir {
            match vpk::read(&d.path, None) {
                Ok(map) => (set, readable) = (map.into_set(), true),
                Err(e) => read_error = Some(e),
            }
        }
        // A copy of a pack mod has mostly the same file list (Jaccard 0.5 or more).
        let mut best = None;
        let mut best_score = 0.0;
        if !set.is_empty() {
            let mut pack: Vec<_> = pack_paths.iter().collect();
            pack.sort_by_key(|(file, _)| ps::fold(file));
            for (file, theirs) in pack {
                let inter = set.shared(theirs);
                if inter == 0 {
                    continue;
                }
                let score = inter as f64 / (set.len() + theirs.len() - inter) as f64;
                if score > best_score {
                    (best_score, best) = (score, Some(file.to_string()));
                }
            }
            // a variant of a mod with `choiceVariants` may change other game files than the mod's own
            for (file, theirs) in &variant_paths {
                let inter = set.shared(theirs);
                let score = inter as f64 / (set.len() + theirs.len() - inter).max(1) as f64;
                if score > best_score {
                    (best_score, best) = (score, Some(file.clone()));
                }
            }
        }
        let kind = if dir.is_none() {
            SlotKind::Parts
        } else if best_score >= 0.5
            && dir
                .zip(best.as_deref())
                .is_some_and(|(d, b)| same_as_pack(&d.path, slot, b, pack_dir))
        {
            SlotKind::Pack
        } else {
            SlotKind::Foreign
        };
        let mut info = KindInfo::default();
        let mut pack_overlap = Vec::new();
        let mut default_keep = true;
        if kind == SlotKind::Foreign {
            info = mod_kind(set.keys());
            for m in mods.iter().filter(|m| m.default) {
                if pack_paths
                    .get(&m.file)
                    .is_some_and(|theirs| set.shared(theirs) > 0)
                {
                    pack_overlap.push(m.name.clone());
                }
            }
            default_keep = !info.risky;
        }
        let label = if dir.is_some() {
            mod_label(set.keys())
        } else {
            "leftover parts with no _dir file".into()
        };
        scan.slots.push(Slot {
            slot,
            name: format!("pak{slot:02}_dir.vpk"),
            bytes: files.iter().map(|f| f.len).sum(),
            files,
            kind,
            pack_mod: best,
            paths: set,
            label,
            mod_type: info.mod_type,
            risky: info.risky,
            reason: info.reason,
            pack_overlap,
            default_keep,
            readable,
            read_error,
        });
    }
    Ok(scan)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Move {
    pub from: PathBuf,
    pub to: PathBuf,
}

/// Whether a mod of the player's own starts switched off when the player does not touch its switch. With the pack in
/// the game it was kept or put there by the player, so only a file that can't be read does.
pub fn starts_off(s: &Slot, installed: bool) -> bool {
    let under = |folder: &str| {
        s.paths.keys().any(|p| {
            p.split_once('/')
                .is_some_and(|(first, _)| ps::eq_ci(first, folder))
        })
    };
    !s.readable
        || (!installed
            && (under("scripts") || under("maps") || (under("panorama") && !s.pack_overlap.is_empty())))
}

/// A number for a mod that can't stay on `from`: the first free one of 40-49, else the nearest free one.
pub fn free_slot(
    from: i32,
    pack_slots: &std::collections::HashSet<i32>,
    taken: &std::collections::HashSet<i32>,
) -> Option<i32> {
    let free = |c: i32| !pack_slots.contains(&c) && !taken.contains(&c);
    (40..=49).find(|&c| free(c)).or_else(|| {
        (1..=98)
            .flat_map(|d| [from + d, from - d])
            .find(|&c| (1..=99).contains(&c) && free(c))
    })
}

/// A pack mod that changes some of the same game files as a kept mod of the player's.
#[derive(Clone, Debug, PartialEq)]
pub struct Conflict {
    /// The pack mod's file.
    pub file: String,
    /// The pack mod's name.
    pub name: String,
    pub count: usize,
    pub yours_wins: bool,
}

#[derive(Clone, Debug)]
pub struct ForeignMod {
    pub name: String,
    pub slot: i32,
    pub new_slot: i32,
    pub label: String,
    pub keep: bool,
    pub paths: CiSet,
    pub files: Vec<AddonFile>,
    pub conflicts: Vec<Conflict>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PackCopy {
    pub name: String,
    /// The name of the pack mod it is a copy of.
    pub mod_name: String,
    pub what: String,
}

#[derive(Clone, Debug, Default)]
pub struct AddonPlan {
    pub remove: Vec<PathBuf>,
    pub moves: Vec<Move>,
    pub foreign: Vec<ForeignMod>,
    pub pack_copies: Vec<PackCopy>,
    pub others: Vec<String>,
    pub errors: Vec<String>,
}

/// `Get-AddonPlan` (L1559): what happens in the addons folder for the chosen mods. `keep_foreign` holds the
/// player's choice per "pakNN_dir.vpk"; a mod not in it keeps its default.
pub fn plan_addons(
    scan: &Scan,
    manifest: &Value,
    mods: &[ModEntry],
    keep_foreign: &CiMap<bool>,
    addons_dir: &Path,
    pack_paths: &PackModPaths,
) -> AddonPlan {
    let mut plan = AddonPlan::default();
    let all = ModEntry::all(manifest);
    let pack_slots: std::collections::HashSet<i32> = all.iter().map(|m| slot_number(&m.file)).collect();
    let mod_names: CiMap<&str> = all.iter().map(|m| (m.file.as_str(), m.name.as_str())).collect();
    let chosen: CiSet = mods.iter().map(|m| (m.file.as_str(), ())).collect();

    let mut taken = std::collections::HashSet::new();
    let mut to_move = Vec::new();
    for g in &scan.slots {
        let paths = g.files.iter().map(|f| f.path.clone());
        match g.kind {
            SlotKind::Pack => {
                plan.remove.extend(paths);
                let of = g.pack_mod.as_deref().unwrap_or("");
                let what = if chosen.contains(of) && slot_number(of) == g.slot {
                    "updated".to_string()
                } else if chosen.contains(of) {
                    format!("old copy removed, now {of}")
                } else {
                    "removed (not ticked)".to_string()
                };
                plan.pack_copies.push(PackCopy {
                    name: g.name.clone(),
                    mod_name: mod_names.get(of).copied().unwrap_or("").into(),
                    what,
                });
            }
            SlotKind::Parts => {
                if pack_slots.contains(&g.slot) {
                    plan.remove.extend(paths);
                } else {
                    taken.insert(g.slot);
                }
            }
            SlotKind::Foreign => {
                let keep = keep_foreign.get(&g.name).copied().unwrap_or(g.default_keep);
                plan.foreign.push(ForeignMod {
                    name: g.name.clone(),
                    slot: g.slot,
                    new_slot: g.slot,
                    label: g.label.clone(),
                    keep,
                    paths: g.paths.clone(),
                    files: g.files.clone(),
                    conflicts: Vec::new(),
                });
                if !keep {
                    plan.remove.extend(paths);
                } else if pack_slots.contains(&g.slot) {
                    to_move.push(plan.foreign.len() - 1);
                } else {
                    taken.insert(g.slot);
                }
            }
        }
    }

    // A mod on a number the pack uses moves to the first free number of 40-49, else to the nearest free one.
    for i in to_move {
        let row = &mut plan.foreign[i];
        let Some(new) = free_slot(row.slot, &pack_slots, &taken) else {
            plan.errors.push(format!(
                "There is no free number in the addons folder for your {}. Untick one of your mods.",
                row.name
            ));
            continue;
        };
        taken.insert(new);
        row.new_slot = new;
        for f in &row.files {
            plan.moves.push(Move {
                from: f.path.clone(),
                to: addons_dir.join(slot_file_name(new, &f.name)),
            });
        }
    }

    // Where a kept mod and a ticked pack mod change the same game file, the lower number wins. (The script lists
    // these in hashtable order; here it is by pack file name.)
    let mut by_name: Vec<&str> = chosen.keys().collect();
    by_name.sort_by_key(|file| ps::fold(file));
    for row in plan.foreign.iter_mut().filter(|r| r.keep) {
        for &file in &by_name {
            let Some(theirs) = pack_paths.get(file) else {
                continue;
            };
            let count = row.paths.shared(theirs);
            if count > 0 {
                row.conflicts.push(Conflict {
                    file: file.into(),
                    name: mod_names.get(file).copied().unwrap_or("").into(),
                    count,
                    yours_wins: row.new_slot < slot_number(file),
                });
            }
        }
    }
    plan.others = scan.others.clone();
    plan
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vpk::tests::make;
    use serde_json::json;

    #[test]
    fn slot_names() {
        assert_eq!(slot_number("pak07_dir.vpk"), 7);
        assert_eq!(slot_number("PAK41_000.VPK"), 41);
        assert_eq!(slot_number("pak7_dir.vpk"), -1);
        assert_eq!(slot_number("pak07_dir.vpk.bak"), -1);
        assert_eq!(slot_file_name(40, "pak07_000.vpk"), "pak40_000.vpk");
    }

    #[test]
    fn labels_and_kinds() {
        assert_eq!(hero_name("wraith_magician"), "Wraith");
        assert_eq!(hero_name("newhero_v2"), "Newhero_v2");
        assert_eq!(
            mod_label([
                "models/heroes_wip/wraith/a.vmdl_c",
                "models/heroes/wraith/gun/b",
                "particles/abilities/wraith/c"
            ]),
            "Wraith skin (model, weapon, ability effects), 3 files"
        );
        assert_eq!(
            mod_label([
                "models/heroes/haze/a",
                "models/heroes/lash/a",
                "models/heroes/lash/b",
                "models/items/x"
            ]),
            "skins: Lash, Haze + items, 4 files"
        );
        assert_eq!(
            mod_label(["panorama/a", "sounds/b", "sounds/c"]),
            "sounds + HUD, 3 files"
        );
        assert_eq!(mod_label([]), "could not read its file list");
        assert_eq!(mod_kind(["materials/a", "readme.md"]).mod_type, "Skin");
        assert_eq!(mod_kind(["particles/a", "sounds/b"]).mod_type, "Skin + sound");
        let k = mod_kind(["panorama/a", "cfg/x.cfg"]);
        assert!(k.risky && k.mod_type == "Mixed" && k.reason.ends_with("; changes files of an unknown kind"));
    }

    #[test]
    fn moves_a_players_mod_off_a_pack_number() {
        let root = std::env::temp_dir().join(format!("dlpack-addons-{}", std::process::id()));
        let (pack, addons) = (root.join("pack"), root.join("addons"));
        std::fs::create_dir_all(pack.join("addons")).unwrap();
        std::fs::create_dir_all(addons.join("maps")).unwrap();
        let vpk = |names: &[&str]| {
            make(
                2,
                false,
                &names
                    .iter()
                    .map(|n| ("vmat_c", "materials", *n, &b""[..], &b"x"[..]))
                    .collect::<Vec<_>>(),
            )
        };
        std::fs::write(pack.join("addons/pak07_dir.vpk"), vpk(&["a", "b", "c"])).unwrap();
        std::fs::write(addons.join("pak05_dir.vpk"), vpk(&["a", "b", "d"])).unwrap(); // Jaccard 0.5: the pack's
        std::fs::write(addons.join("pak07_dir.vpk"), vpk(&["a", "p", "q", "r"])).unwrap(); // the player's
        std::fs::write(addons.join("pak07_000.vpk"), b"part").unwrap();
        std::fs::write(addons.join("pak40_000.vpk"), b"leftover").unwrap();
        let manifest = json!({"mods": [{"file": "pak07_dir.vpk", "name": "Seven", "default": true}]});
        let paths = pack_mod_paths(&manifest, &pack);
        let scan = scan_addons(&addons, &manifest, &pack, &paths).unwrap();
        assert_eq!(
            scan.slots.iter().map(|s| (s.slot, s.kind)).collect::<Vec<_>>(),
            [(5, SlotKind::Pack), (7, SlotKind::Foreign), (40, SlotKind::Parts)]
        );
        let plan = plan_addons(
            &scan,
            &manifest,
            &ModEntry::all(&manifest),
            &CiMap::new(),
            &addons,
            &paths,
        );
        assert_eq!(plan.others, ["maps"]);
        assert_eq!(plan.pack_copies[0].what, "old copy removed, now pak07_dir.vpk");
        assert_eq!(
            plan.moves
                .iter()
                .map(|m| m.to.file_name().unwrap().to_str().unwrap())
                .collect::<Vec<_>>(),
            ["pak41_000.vpk", "pak41_dir.vpk"]
        );
        assert_eq!(
            plan.foreign[0].conflicts,
            [Conflict {
                file: "pak07_dir.vpk".into(),
                name: "Seven".into(),
                count: 1,
                yours_wins: false
            }]
        );
        let drop: CiMap<bool> = [("PAK07_DIR.VPK", false)].into_iter().collect();
        let plan = plan_addons(&scan, &manifest, &[], &drop, &addons, &paths);
        assert!(plan.moves.is_empty() && plan.remove.len() == 3);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn counts_outdated_mods() {
        let root = std::env::temp_dir().join(format!("dlpack-stale-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let entry = |n| ("txt", "d", n, &b""[..], &b"new"[..]);
        std::fs::write(
            root.join("pak01_dir.vpk"),
            make(2, false, &[entry("a"), entry("b")]),
        )
        .unwrap();
        let new = crc32fast::hash(b"new");
        std::fs::write(root.join("basecrc.txt"), format!("# x\r\nm.vpk\td/a.txt\t{new:x}\r\nm.vpk\tD/B.TXT\t1\r\nm.vpk\td/gone.txt\t1\r\nn.vpk\td/a.txt\t{new:X}\r\nbad line\r\n")).unwrap();
        let (stale, error) = check_stale(&root, &root);
        assert_eq!(error, None);
        assert_eq!(stale.iter().collect::<Vec<_>>(), [("m.vpk", &1)]);
        std::fs::write(root.join("basecrc.txt"), "m.vpk\td/a.txt\tzz\n").unwrap();
        assert!(check_stale(&root, &root).1.is_some());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_name_that_is_nearly_a_mod_number_is_not_one() {
        for name in [
            "pak07-dir.vpk",
            "lak07_dir.vpk",
            "pak07_dir.txt",
            "pak0a_dir.vpk",
            "pak07_abc.vpk",
        ] {
            assert_eq!(slot_number(name), -1, "{name}");
        }
    }

    #[test]
    fn a_mod_moves_below_its_number_when_that_is_the_nearest_free_one() {
        let pack = std::collections::HashSet::from([6]);
        let taken: std::collections::HashSet<i32> = (40..=49).collect();
        assert_eq!(free_slot(5, &pack, &taken), Some(4));
    }

    #[test]
    fn nothing_is_outdated_without_the_list_or_without_the_games_file() {
        let root = std::env::temp_dir().join(format!("dlpack-no-base-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        // a list, no game file
        std::fs::write(root.join("basecrc.txt"), "m.vpk\td/a.txt\t1\n").unwrap();
        let (stale, error) = check_stale(&root, &root);
        assert_eq!((stale.iter().count(), error), (0, None));
        // a game file that cannot be read, no list: it is not even opened
        std::fs::write(root.join("pak01_dir.vpk"), b"not a vpk").unwrap();
        std::fs::write(root.join("basecrc.txt"), "").unwrap();
        let (stale, error) = check_stale(&root, &root);
        assert_eq!((stale.iter().count(), error), (0, None));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_players_mod_on_a_lower_number_than_the_packs_wins() {
        let root = std::env::temp_dir().join(format!("dlpack-wins-{}", std::process::id()));
        let (pack, addons) = (root.join("pack"), root.join("addons"));
        std::fs::create_dir_all(pack.join("addons")).unwrap();
        std::fs::create_dir_all(&addons).unwrap();
        let vpk = |names: &[&str]| {
            let entries: Vec<_> = names
                .iter()
                .map(|n| ("vmat_c", "materials", *n, &b""[..], &b"x"[..]))
                .collect();
            make(2, false, &entries)
        };
        std::fs::write(pack.join("addons/pak07_dir.vpk"), vpk(&["a", "b", "c"])).unwrap();
        std::fs::write(addons.join("pak05_dir.vpk"), vpk(&["a", "p", "q", "r"])).unwrap();
        let manifest = json!({"mods": [{"file": "pak07_dir.vpk", "name": "Seven", "default": true}]});
        let paths = pack_mod_paths(&manifest, &pack);
        let scan = scan_addons(&addons, &manifest, &pack, &paths).unwrap();
        let mods = ModEntry::all(&manifest);
        let plan = plan_addons(&scan, &manifest, &mods, &CiMap::new(), &addons, &paths);
        assert_eq!(plan.foreign[0].new_slot, 5);
        assert!(plan.foreign[0].conflicts[0].yours_wins);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_mods_label_and_kind_say_what_it_changes() {
        assert_eq!(mod_label(["scripts/abilities.vdata_c"]), "game data, 1 file");
        assert_eq!(
            mod_label(["models/heroes_wip/_prefabs/a.vmdl_c"]),
            "models, 1 file"
        );
        assert_eq!(mod_kind(["materials/a", "sounds/b"]).mod_type, "Skin + sound");
    }
}
