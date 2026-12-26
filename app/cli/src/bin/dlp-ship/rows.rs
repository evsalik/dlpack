//! Which settings have pictures: the rows and choices as the app names them, and the files of the pack that each
//! picture shows.
use crate::edit;
use crate::pack::{self, text, variant_key};
use crate::picture::Size;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

const SIZE: Size = (1280, 720);
/// Every step of the field of view can be cut out of this one, so it is larger.
const WIDEST: &str = "3";
const WIDEST_SIZE: Size = (1792, 1008);
/// What the app's slider goes through.
const FOV: std::ops::RangeInclusive<f64> = 1.6..=3.0;

/// The rows in the order the app fetches them: id, the plain game's own choice, all choices. The mods that are
/// switches come after them, and what the pack hides and a switch shows again comes before BEHIND_SWITCHES.
const ROWS: [(&str, &str, &[&str]); 12] = [
    ("light", "game", &["game", "brighter", "sol"]),
    ("low", "off", &["off", "on"]),
    ("fov", WIDEST, &[]),
    ("solv", "1.1", &["1.2", "1.1"]),
    ("solc", "today", &["today", "richer", "vibrant"]),
    ("snow", "falling", &["off", "ground", "falling"]),
    ("thick", "off", &["off", "1", "1.5", "2"]),
    ("farz", "default", &["6000", "default"]),
    ("preset", "qual", &["comp", "bal", "qual"]),
    ("textures", "0", &["4", "3", "2", "1", "0"]),
    ("filter", "a16", &["bi", "a4", "a16"]),
    ("shader", "high", &["low", "med", "high"]),
];
const BEHIND_SWITCHES: &str = "farz";
const SWITCH: &[&str] = &["off", "on"];

/// "HUD++" as "mod-hud": small letters and digits, one dash for every run of anything else.
fn mod_row(name: &str) -> String {
    format!("mod-{}", edit::slug(name))
}

/// A number as the app writes it: 2.4, not 2.40.
fn is_fov(choice: &str) -> bool {
    choice
        .parse::<f64>()
        .is_ok_and(|n| FOV.contains(&n) && n.to_string() == choice)
}

pub fn size_of(row: &str, choice: &str) -> Size {
    match (row, choice) {
        ("fov", WIDEST) => WIDEST_SIZE,
        _ => SIZE,
    }
}

/// The rows that can have pictures with this pack.
/// "light--2" is the folder of the second place "light" is shown at: the setting and the place's number.
pub fn place_of(row: &str) -> (&str, usize) {
    let further = |(end, n): (&str, usize)| row.strip_suffix(end).map(|setting| (setting, n));
    [("--2", 2), ("--3", 3)]
        .into_iter()
        .find_map(further)
        .unwrap_or((row, 1))
}

/// The setting a folder of pictures is of.
pub fn setting_of(row: &str) -> &str {
    place_of(row).0
}

/// The names of each setting's places, as places.json and previews.json have them.
pub type Names = BTreeMap<String, Vec<String>>;

/// Where the line of each folder's picture starts, in percent, as line.json and previews.json have it.
pub type Starts = BTreeMap<String, u8>;

/// What is wrong between the folders of pictures and the starts of their lines.
pub fn starts_wrong(folders: &BTreeMap<String, BTreeSet<String>>, starts: &Starts) -> Vec<String> {
    let mut out = Vec::new();
    for (folder, at) in starts {
        if !(10..=90).contains(at) {
            out.push(format!(
                "{folder}: the line starts at a whole number from 10 to 90, not {at}."
            ));
        }
        if !folders.contains_key(folder) {
            out.push(format!(
                "{folder}: there is a start for its line, but no such folder of pictures."
            ));
        }
    }
    out
}

/// Why the app would not show these names.
fn bad_names(names: &[String]) -> Option<&'static str> {
    if !(2..=3).contains(&names.len()) {
        return Some("a setting is shown in two places or three.");
    }
    for (n, name) in names.iter().enumerate() {
        if name.trim().is_empty() || name.chars().any(char::is_control) {
            return Some("a place needs a name of plain letters.");
        }
        if name.chars().count() > 20 {
            return Some("a place's name has 20 letters at most.");
        }
        if names[..n].contains(name) {
            return Some("two places have one name.");
        }
    }
    None
}

/// What is wrong between the folders of places (with the choices in each) and their names.
pub fn places_wrong(folders: &BTreeMap<String, BTreeSet<String>>, names: &Names) -> Vec<String> {
    let mut out = Vec::new();
    for (folder, choices) in folders {
        let (setting, n) = place_of(folder);
        if n == 1 {
            continue;
        }
        let before = match n {
            2 => setting.to_string(),
            _ => format!("{setting}--{}", n - 1),
        };
        if !folders.contains_key(&before) {
            out.push(format!("{folder}: there is no {before}/ before it."));
        }
        if !names.contains_key(setting) {
            out.push(format!("{folder}: its places have no names."));
        }
        let first = folders.get(setting).into_iter().flatten();
        for missing in first.filter(|c| !choices.contains(*c)) {
            out.push(format!(
                "{folder}: it has no {missing}, which {setting}/ has. Every place shows all the choices of the first."
            ));
        }
    }
    for (setting, names) in names {
        if let Some(why) = bad_names(names) {
            out.push(format!("Names of {setting}: {why}"));
        }
        let there = folders.keys().filter(|f| setting_of(f) == setting).count();
        if there != names.len() || !folders.contains_key(setting) {
            out.push(format!(
                "Names of {setting}: {} names, and {there} folders. The folders are {setting}/, {setting}--2/ and \
                 {setting}--3/.",
                names.len()
            ));
        }
    }
    out
}

pub struct Rows<'a> {
    manifest: &'a Value,
    /// "see-far" and the like. Only the pack names them, under quality.controls.
    switches: Vec<String>,
    /// The mods the app shows as a switch, by their row.
    mods: Vec<(String, &'a Value)>,
}

impl<'a> Rows<'a> {
    pub fn new(manifest: &'a Value) -> Rows<'a> {
        let all: Vec<(String, &Value)> = pack::list(manifest, "mods")
            .into_iter()
            .map(|m| (mod_row(text(m, "name")), m))
            .collect();
        let mods = all
            .iter()
            // a mod with choices has a row of its own above, and so have the map's two mods
            .filter(|(_, m)| m.get("choice").is_none() && m.get("group").is_none())
            // two names that shorten to one would both get the one's pictures
            .filter(|(id, _)| all.iter().filter(|(other, _)| other == id).count() == 1)
            .cloned()
            .collect();
        let controls = manifest
            .get("quality")
            .map_or_else(Vec::new, |q| pack::list(q, "controls"));
        let switches = controls
            .into_iter()
            .filter(|c| c.get("switch").and_then(Value::as_bool) == Some(true))
            .map(|c| format!("see-{}", text(c, "id")))
            .collect();
        Rows {
            manifest,
            switches,
            mods,
        }
    }

    /// Every row's id, in order.
    fn ids(&self) -> impl Iterator<Item = &str> {
        let at = ROWS
            .iter()
            .position(|r| r.0 == BEHIND_SWITCHES)
            .unwrap_or(ROWS.len());
        let (before, behind) = ROWS.split_at(at);
        let own = |part: &'static [(&'static str, _, _)]| part.iter().map(|r| r.0);
        own(before)
            .chain(self.switches.iter().map(String::as_str))
            .chain(own(behind))
            .chain(self.mods.iter().map(|m| m.0.as_str()))
    }

    /// The plain game's choice and all choices of a row.
    fn row(&self, row: &str) -> Option<(&'static str, &'static [&'static str])> {
        let (row, place) = place_of(row);
        if row == "fov" && place > 1 {
            return None;
        }
        ROWS.iter()
            .find(|r| r.0 == row)
            .map(|r| (r.1, r.2))
            .or_else(|| self.ids().any(|id| id == row).then_some(("off", SWITCH)))
    }

    /// Whether there is such a row, and such a choice in it.
    pub fn known(&self, row: &str, choice: Option<&str>) -> Result<(), String> {
        if place_of(row).1 > 1 && setting_of(row) == "fov" {
            return Err("The field of view is shown in one place.".into());
        }
        let Some((_, choices)) = self.row(row) else {
            let ids: Vec<&str> = self.ids().collect();
            return Err(format!(
                "There is no row \"{row}\". The rows are: {}.",
                ids.join(", ")
            ));
        };
        match choice {
            Some(c) if row == "fov" && !is_fov(c) => Err(format!(
                "\"{c}\" is no field of view. It is a number from {} to {}, written like 2.4.",
                FOV.start(),
                FOV.end()
            )),
            Some(c) if row != "fov" && !choices.contains(&c) => Err(format!(
                "The row {row} has no choice \"{c}\". It has: {}.",
                choices.join(", ")
            )),
            _ => Ok(()),
        }
    }

    /// Whether the app would show these pictures of a row: it needs the plain game's and one to compare it with.
    pub fn complete(&self, row: &str, choices: &[&str]) -> Result<(), String> {
        let plain = self.row(row).map(|r| r.0).unwrap_or_default();
        let no = |why: String| {
            Err(format!(
                "{row}: {why} Without it the app shows no picture for this row."
            ))
        };
        if !choices.contains(&plain) {
            return no(match row {
                "fov" => format!("the picture {plain} is missing, the one all other steps are cut out of."),
                _ => format!("the picture {plain} is missing, the left side for a new player."),
            });
        }
        if row != "fov" && choices.len() < 2 {
            return no(format!(
                "besides {plain} it needs the picture of one more choice."
            ));
        }
        Ok(())
    }

    /// Where a picture stands in the list.
    pub fn place(&self, row: &str, choice: &str) -> (usize, usize) {
        let choices = self.row(row).map(|r| r.1).unwrap_or_default();
        let (row, place) = place_of(row);
        let at = match row {
            // from the widest down: with that one alone the row is complete
            "fov" => ((*FOV.end() - choice.parse::<f64>().unwrap_or(0.0)) * 1e6) as usize,
            _ => choices.iter().position(|c| *c == choice).unwrap_or(choices.len()),
        };
        let at = (place - 1) * 10_000_000 + at;
        (self.ids().position(|id| id == row).unwrap_or(usize::MAX), at)
    }

    /// The pack's files that this picture shows and that are the row's own, by their path in mods.json. The other
    /// mods that were on when it was taken do not count. None: the pack has no such choice.
    pub fn own_files(&self, row: &str, choice: &str) -> Option<Vec<String>> {
        self.known(row, Some(choice)).ok()?;
        let row = setting_of(row);
        let mods = || pack::list(self.manifest, "mods").into_iter();
        let path = |v: &Value, key: &str| Some(text(v, key).to_string()).filter(|p| !p.is_empty());
        let addon = |m: &Value| path(m, "file").map(|f| format!("addons/{f}"));
        let map = || mods().find(|m| m.get("snowFiles").is_some());
        let sol = self.manifest.get("sol");
        let colour = |id: &str| {
            let all = pack::list(sol?, "colors");
            path(all.into_iter().find(|c| text(c, "id") == id)?, "file")
        };
        let files = match (row, choice) {
            ("light", "brighter") => vec![addon(mods().find(|m| text(m, "lighting") == "brighter")?)?],
            ("light", "sol") => vec![colour("today")?, path(sol?, "lowDetail")?],
            ("solc", id) => vec![colour(id)?],
            // Sol's own download, so there is no file of the pack
            ("solv", id) => {
                let others = pack::list(sol?, "otherVersions");
                let known = text(sol?, "version") == id || others.iter().any(|v| text(v, "version") == id);
                known.then(Vec::new)?
            }
            ("low", "on") => vec![addon(map()?)?, path(map()?, "groundSnow")?],
            ("snow", "off") => vec![addon(map()?)?],
            ("snow", _) => vec![path(map()?, "groundSnow")?],
            ("thick", id) if id != "off" => {
                let m = mods().find(|m| m.get("widthVariants").is_some())?;
                if text(m.get("choice")?, "base") == id {
                    vec![addon(m)?]
                } else {
                    vec![path(m.get("widthVariants")?, &variant_key("widthVariants", id))?]
                }
            }
            (_, "on") => self
                .mods
                .iter()
                .find(|m| m.0 == row)
                .map(|m| addon(m.1))
                .into_iter()
                .collect::<Option<Vec<_>>>()?,
            _ => Vec::new(),
        };
        Some(files)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The pack in this repository.
    fn manifest() -> Value {
        edit::read_manifest(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../pack")).unwrap()
    }

    #[test]
    fn the_files_of_the_real_pack_that_a_picture_shows() {
        let manifest = manifest();
        let rows = Rows::new(&manifest);
        for (row, choice, files) in [
            ("light", "game", &[][..]),
            ("light", "brighter", &["addons/pak05_dir.vpk"]),
            ("light", "sol", &["maps/sol_own.vpk", "maps/sol_lowdetail.vpk"]),
            ("solv", "1.2", &[]),
            ("solc", "today", &["maps/sol_own.vpk"]),
            ("solc", "richer", &["maps/sol_richer.vpk"]),
            ("solc", "vibrant", &["maps/sol_vibrant.vpk"]),
            ("low", "off", &[]),
            ("low", "on", &["addons/pak04_dir.vpk", "snow/pak04_ground.vpk"]),
            ("snow", "off", &["addons/pak04_dir.vpk"]),
            ("snow", "ground", &["snow/pak04_ground.vpk"]),
            ("snow", "falling", &["snow/pak04_ground.vpk"]),
            ("thick", "off", &[]),
            ("thick", "1", &["width/pak03_1x.vpk"]),
            ("thick", "1.5", &["addons/pak03_dir.vpk"]),
            ("thick", "2", &["width/pak03_2x.vpk"]),
            ("fov", "2.4", &[]),
            ("see-far", "on", &[]),
            ("see-heroes", "on", &[]),
            ("see-glow", "on", &[]),
            ("see-effects", "off", &[]),
            ("shader", "high", &[]),
            ("mod-hud", "off", &[]),
            ("mod-hud", "on", &["addons/pak02_dir.vpk"]),
            ("mod-flat-hp-bars", "on", &["addons/pak10_dir.vpk"]),
            ("mod-particle-pruning", "on", &["addons/pak13_dir.vpk"]),
        ] {
            assert_eq!(rows.own_files(row, choice).unwrap(), files, "{row}/{choice}");
        }
        // every choice of every row has its files in the real pack, however many mods that has
        let own = |m: &&Value| m.get("choice").is_none() && m.get("group").is_none();
        let mods = pack::list(&manifest, "mods").into_iter().filter(own).count();
        assert!(mods >= 16);
        let switches = pack::list(&manifest["quality"], "controls");
        let switches = switches.iter().filter(|c| c["switch"] == true).count();
        assert!(switches >= 4);
        assert_eq!(rows.ids().count(), 12 + switches + mods);
        for row in rows.ids().filter(|r| *r != "fov") {
            for choice in rows.row(row).unwrap().1 {
                assert!(rows.own_files(row, choice).is_some(), "{row}/{choice}");
            }
        }
    }

    #[test]
    fn a_typo_is_told_what_there_is() {
        let manifest = manifest();
        let rows = Rows::new(&manifest);
        let said = rows.known("lite", None).unwrap_err();
        assert!(
            said.contains("light, low, fov, solv") && said.contains("mod-hud"),
            "{said}"
        );
        let said = rows.known("light", Some("bright")).unwrap_err();
        assert!(said.contains("game, brighter, sol"), "{said}");
        for good in ["3", "2.4", "1.78", "1.6"] {
            rows.known("fov", Some(good)).unwrap();
        }
        for bad in ["2.40", "3.0", "1.5", "3.1", "wide", "+2", "NaN", ".5"] {
            assert!(rows.known("fov", Some(bad)).is_err(), "{bad}");
        }
        // the pack names the switches: without its line there is no such row, and a new one is there by itself
        let mut other = manifest.clone();
        other["quality"]["controls"] = serde_json::json!([
            { "id": "far", "name": "Not a switch" },
            { "id": "fog", "name": "Fog", "switch": true },
        ]);
        let changed = Rows::new(&other);
        assert!(changed.known("see-far", None).is_err());
        changed.known("see-fog", Some("on")).unwrap();
        assert!(changed.place("thick", "off") < changed.place("see-fog", "off"));
        assert!(changed.place("see-fog", "off") < changed.place("farz", "6000"));
        other["sol"]["otherVersions"] = serde_json::json!([]);
        assert_eq!(Rows::new(&other).own_files("solv", "1.1"), None);
        // rows that are not one switch in the app
        for bad in ["mod-thicker-outlines", "mod-low-detail-map", "mod-voice-lines"] {
            assert!(rows.known(bad, None).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_row_needs_the_plain_game_and_one_more() {
        let manifest = manifest();
        let rows = Rows::new(&manifest);
        rows.complete("light", &["game", "sol"]).unwrap();
        rows.complete("fov", &["3"]).unwrap();
        for (row, choices) in [
            ("light", &["brighter", "sol"][..]),
            ("light", &["game"]),
            ("fov", &["2.4"]),
            ("farz", &["6000"]),
            ("mod-hud", &["on"]),
        ] {
            let said = rows.complete(row, choices).unwrap_err();
            assert!(said.contains("shows no picture"), "{said}");
        }
    }

    #[test]
    fn the_first_rows_come_first() {
        let manifest = manifest();
        let rows = Rows::new(&manifest);
        let mut given = vec![
            ("mod-hud", "on"),
            ("snow", "off"),
            ("fov", "1.78"),
            ("fov", "3"),
            ("low", "on"),
            ("light", "sol"),
            ("light", "game"),
            ("solc", "today"),
        ];
        given.sort_by_key(|(r, c)| rows.place(r, c));
        assert_eq!(
            given,
            [
                ("light", "game"),
                ("light", "sol"),
                ("low", "on"),
                ("fov", "3"),
                ("fov", "1.78"),
                ("solc", "today"),
                ("snow", "off"),
                ("mod-hud", "on"),
            ]
        );
    }
}
