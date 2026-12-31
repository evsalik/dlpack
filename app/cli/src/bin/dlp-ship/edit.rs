//! The changes a publish makes to pack/manifest.json and pack/CHANGELOG.txt.
use crate::pack::{self, text, variant_key};
use serde_json::{Map, Value, json};
use std::path::Path;

/// How many entries of a mod's own changelog are kept.
const KEEP: usize = 5;

pub fn read_manifest(dir: &Path) -> Result<Value, String> {
    let bytes = std::fs::read(dir.join("manifest.json")).map_err(|e| format!("manifest.json: {e}"))?;
    let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes);
    serde_json::from_slice(bytes).map_err(|e| format!("manifest.json: {e}"))
}

pub fn write_manifest(dir: &Path, manifest: &Value) -> Result<(), String> {
    let mut out = serde_json::to_string_pretty(manifest).map_err(|e| e.to_string())?;
    out.push('\n');
    std::fs::write(dir.join("manifest.json"), out).map_err(|e| format!("manifest.json: {e}"))
}

pub fn mods(manifest: &Value) -> Result<&Vec<Value>, String> {
    manifest
        .get("mods")
        .and_then(Value::as_array)
        .ok_or_else(|| "manifest.json lists no mods.".into())
}

/// A name in small letters and digits, with one dash for every run of anything else.
pub fn slug(name: &str) -> String {
    name.to_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}

/// The mod called `which`, by its name or its file ("pak02" or "pak02_dir.vpk").
pub fn find(manifest: &Value, which: &str) -> Result<usize, String> {
    let which = which.to_lowercase();
    mods(manifest)?
        .iter()
        .position(|m| {
            let file = text(m, "file").to_lowercase();
            text(m, "name").to_lowercase() == which
                || file == which
                || file.trim_end_matches("_dir.vpk") == which
        })
        .ok_or_else(|| format!("The pack has no mod called \"{which}\". Use --new to add one."))
}

fn entry(manifest: &mut Value, at: usize) -> Result<&mut Map<String, Value>, String> {
    manifest
        .get_mut("mods")
        .and_then(Value::as_array_mut)
        .and_then(|a| a.get_mut(at))
        .and_then(Value::as_object_mut)
        .ok_or_else(|| "manifest.json is not laid out as expected.".into())
}

/// The mod's next version, with what changed in it. Gives the number.
pub fn bump(manifest: &mut Value, at: usize, notes: &[String]) -> Result<u64, String> {
    let m = entry(manifest, at)?;
    let version = m.get("version").and_then(Value::as_u64).unwrap_or(0) + 1;
    let mut changes = vec![json!({ "version": version, "lines": notes })];
    changes.extend(
        m.get("changes")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .cloned(),
    );
    changes.truncate(KEEP);
    m.insert("version".into(), json!(version));
    m.insert("changes".into(), Value::Array(changes));
    Ok(version)
}

/// Which list of further files a mod has.
pub fn variant_list(m: &Value) -> &'static str {
    pack::VARIANTS
        .into_iter()
        .find(|k| m.get(k).is_some())
        .unwrap_or(match text(m, "group") {
            "voice" => "variants",
            _ => "choiceVariants",
        })
}

/// What a new choice is called in the window.
#[derive(Default, Clone)]
pub struct Label {
    pub label: Option<String>,
    pub tip: Option<String>,
    /// For the mod's first further choice: what to call its own file.
    pub base_label: Option<String>,
}

/// Where the file for choice `id` goes (a new list entry and window choice when `id` is new), below pack/.
pub fn variant(manifest: &mut Value, at: usize, id: &str, names: &Label) -> Result<String, String> {
    let m = entry(manifest, at)?;
    let snapshot = Value::Object(m.clone());
    let key = variant_list(&snapshot);
    let name = text(&snapshot, "name").to_string();
    let base = snapshot.get("choice").map_or("base", |c| text(c, "base"));
    let id = if key == "widthVariants" {
        id.trim_end_matches('x')
    } else {
        id
    };
    let good = !id.is_empty()
        && id.len() <= 16
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "._-".contains(c))
        && !id.starts_with('.')
        && id != "off"
        && id != base;
    if !good {
        return Err(format!(
            "\"{id}\" cannot name a choice: use small letters, digits, dots or dashes, not \"off\" or \"{base}\"."
        ));
    }
    if key == "variants" && !id.parse::<u32>().is_ok_and(|n| (1..100).contains(&n)) {
        return Err(format!("A {name} choice is a volume in percent, 1 to 99."));
    }
    let listed = variant_key(key, id);
    if let Some(path) = snapshot
        .get(key)
        .and_then(|v| v.get(&listed))
        .and_then(Value::as_str)
    {
        return Ok(path.to_string());
    }

    let label = names
        .label
        .clone()
        .ok_or("A new choice needs a name for the window (--label).")?;
    let folder = match key {
        "flashVariants" => "flash",
        "widthVariants" => "width",
        "variants" => "voice",
        _ => "opt",
    };
    let stem = text(&snapshot, "file").trim_end_matches("_dir.vpk").to_string();
    let path = format!("{folder}/{stem}_{listed}.vpk");
    m.entry(key)
        .or_insert_with(|| json!({}))
        .as_object_mut()
        .ok_or("manifest.json is not laid out as expected.")?
        .insert(listed, json!(path));

    let tip = names.tip.clone().unwrap_or_default();
    let short = [text(&snapshot, "short"), text(&snapshot, "description")]
        .into_iter()
        .find(|t| !t.is_empty())
        .unwrap_or_default();
    let choice = m.entry("choice").or_insert_with(|| {
        let own = names.base_label.clone().unwrap_or_else(|| "Standard".into());
        json!({ "name": name, "about": short, "rec": "base", "base": "base", "off": true, "options": [
            { "id": "off", "label": "Off", "tip": "The game's own." },
            { "id": "base", "label": own, "tip": short } ] })
    });
    let options = choice
        .get_mut("options")
        .and_then(Value::as_array_mut)
        .ok_or("The mod's choices in manifest.json have no options.")?;
    // numbers stay in order (25, 50, 75, 100); anything else goes to the end
    let number = |o: &Value| text(o, "id").parse::<f64>().ok();
    let place = id
        .parse::<f64>()
        .ok()
        .and_then(|n| options.iter().position(|o| number(o).is_some_and(|v| v > n)))
        .unwrap_or(options.len());
    options.insert(place, json!({ "id": id, "label": label, "tip": tip }));
    Ok(path)
}

/// The mod called `which`, and where its own file or that of one of its choices goes, below pack/.
pub fn target(
    manifest: &mut Value,
    which: &str,
    choice: Option<&(String, Label)>,
) -> Result<(usize, String), String> {
    let at = find(manifest, which)?;
    let path = match choice {
        Some((id, names)) => variant(manifest, at, id, names)?,
        None => format!("addons/{}", text(&mods(manifest)?[at], "file")),
    };
    Ok((at, path))
}

/// What a new mod is, apart from its file.
#[derive(Default, Clone)]
pub struct NewMod {
    pub name: String,
    pub category: String,
    pub short: String,
    pub tab: Option<String>,
}

/// A mod's FPS figure as given on publishing. Nothing given: the mod keeps the one it has.
#[derive(Default, Clone)]
pub struct Fps {
    /// "+7.9%" measured, "~+1%" an estimate, "0" none.
    pub average: Option<String>,
    /// The measured 1% low, percent.
    pub low: Option<String>,
    /// Who measured it and on what.
    pub source: Option<String>,
    /// The game build it was measured on.
    pub build: Option<String>,
}

/// "+7.9%" as the number and whether it is an estimate.
pub fn percent(text: &str) -> Result<(f64, bool), String> {
    let given = text.trim();
    let estimate = given.starts_with('~');
    let number = given.trim_start_matches('~').trim_start_matches('+');
    number
        .trim_end_matches('%')
        .trim()
        .replace(',', ".")
        .parse()
        .ok()
        .filter(|n: &f64| n.is_finite() && *n > -100.0 && *n < 1000.0)
        .map(|n| (n, estimate))
        .ok_or_else(|| format!("\"{given}\" is not an FPS figure like +7.9% or ~+1%."))
}

/// Writes the figure: `gain` holds a measured one as numbers, `fps`, `fpsKind` and `fpsNote` the texts beside it.
pub fn set_fps(manifest: &mut Value, at: usize, fps: &Fps) -> Result<(), String> {
    let given = |v: &Option<String>| {
        v.as_deref()
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .map(str::to_string)
    };
    let (low, source, build) = (given(&fps.low), given(&fps.source), given(&fps.build));
    let extra = low.is_some() || source.is_some() || build.is_some();
    let alone = "--fps-low, --fps-source and --fps-build go with a measured --fps.";
    let Some(average) = given(&fps.average) else {
        return if extra { Err(alone.into()) } else { Ok(()) };
    };
    let (average, estimate) = percent(&average)?;
    let m = entry(manifest, at)?;
    if estimate || average == 0.0 {
        if extra {
            return Err(alone.into());
        }
        let text = match average {
            a if a == 0.0 && estimate => "~0".into(),
            0.0 => "0".into(),
            a => format!("~{a:+}%"),
        };
        m.insert("fps".into(), json!(text));
        m.insert("fpsKind".into(), json!("est"));
        m.insert("fpsNote".into(), json!(""));
        m.remove("gain");
        return Ok(());
    }
    let low = low.map(|l| percent(&l).map(|p| p.0)).transpose()?;
    let build = build
        .map(|b| {
            b.parse::<u64>()
                .map_err(|_| format!("The game build is a number like 6938, not {b}."))
        })
        .transpose()?;
    // the same people and PC measure again, unless said otherwise; the build and the 1% low are of the new run
    let source = source.unwrap_or_else(|| {
        m.get("gain")
            .map_or_else(String::new, |g| text(g, "source").to_string())
    });
    let mut note = if source.is_empty() {
        "Measured".to_string()
    } else {
        source.clone()
    };
    if let Some(b) = build {
        note += &format!(", build {b}");
    }
    note += &format!(": {average:+}% average");
    if let Some(l) = low {
        note += &format!(", {l:+}% 1% lows");
    }
    note.push('.');
    let mut gain = json!({ "average": average });
    if let Some(l) = low {
        gain["low"] = json!(l);
    }
    if !source.is_empty() {
        gain["source"] = json!(source);
    }
    if let Some(b) = build {
        gain["build"] = json!(b);
    }
    m.insert("fps".into(), json!(format!("{average:+}%")));
    m.insert("fpsKind".into(), json!("measured"));
    m.insert("fpsNote".into(), json!(note));
    m.insert("gain".into(), gain);
    Ok(())
}

/// Adds a mod on the lowest free pak number from 14 up (the pack's own numbers have gaps there). Gives its
/// place and file.
pub fn add(manifest: &mut Value, new: &NewMod) -> Result<(usize, String), String> {
    let name = new.name.trim();
    if name.is_empty() || new.short.trim().is_empty() {
        return Err("A new mod needs a name and one line that explains it (--short).".into());
    }
    if find(manifest, name).is_ok() {
        return Err(format!("The pack already has a mod called \"{name}\"."));
    }
    let known: Vec<&str> = pack::list(manifest, "categories")
        .into_iter()
        .map(|c| text(c, "id"))
        .collect();
    if !known.contains(&new.category.as_str()) {
        return Err(format!("--category is one of: {}.", known.join(", ")));
    }
    let used: Vec<String> = mods(manifest)?
        .iter()
        .map(|m| text(m, "file").to_lowercase())
        .collect();
    let file = (14..100)
        .chain(1..14)
        .map(|n| format!("pak{n:02}_dir.vpk"))
        .find(|f| !used.contains(f))
        .ok_or("All 99 pak numbers are taken.")?;
    let mut m = json!({
        "file": file, "name": name, "description": new.short.trim(), "short": new.short.trim(), "default": true,
        "fps": "0",
        "fpsKind": "est",
        "fpsNote": "",
        "category": new.category,
    });
    if let Some(tab) = new.tab.as_deref().filter(|t| *t != "mods") {
        if !["map", "graphics", "sound"].contains(&tab) {
            return Err("--tab is one of: mods, map, graphics, sound.".into());
        }
        m["tab"] = json!(tab);
    }
    let list = manifest
        .get_mut("mods")
        .and_then(Value::as_array_mut)
        .ok_or("manifest.json lists no mods.")?;
    list.push(m);
    Ok((list.len() - 1, file))
}

/// Which part of the pack's number a change raises.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Bump {
    /// Something it had is changed or fixed: 6.5.0 to 6.5.1.
    Patch,
    /// A new mod or a new choice: 6.5.0 to 6.6.0.
    Minor,
}

/// The number after `current`. A beta stays a beta: it counts up, or starts the next minor one's.
pub fn next_number(current: &str, bump: Bump) -> Result<String, String> {
    let odd = || format!("The pack's version in manifest.json is not a number like 6.5.0: {current}");
    let (core, beta) = match current.split_once("-beta.") {
        Some((core, n)) => (core, Some(n.parse::<u64>().map_err(|_| odd())?)),
        None => (current, None),
    };
    let parts = core
        .split('.')
        .map(str::parse)
        .collect::<Result<Vec<u64>, _>>()
        .map_err(|_| odd())?;
    let [major, minor, patch] = parts[..] else {
        return Err(odd());
    };
    Ok(match (bump, beta) {
        (Bump::Patch, None) => format!("{major}.{minor}.{}", patch + 1),
        (Bump::Minor, None) => format!("{major}.{}.0", minor + 1),
        (Bump::Minor, Some(_)) if patch != 0 => format!("{major}.{}.0-beta.1", minor + 1),
        (_, Some(n)) => format!("{core}-beta.{}", n + 1),
    })
}

/// Whether the mod has a file for choice `id` already.
pub fn has_variant(m: &Value, id: &str) -> bool {
    let key = variant_list(m);
    m.get(key).is_some_and(|v| v.get(variant_key(key, id)).is_some())
}

/// The notes at the top of the pack's changelog: into the entry of this version when it is the top one.
/// `day` is like "23 Dec", for the heading of a new entry.
pub fn changelog(old: &str, version: &str, day: &str, notes: &[String]) -> String {
    let points: String = notes.iter().map(|n| format!("- {n}\n")).collect();
    let old = old.trim_start_matches('\u{feff}');
    match old.split_once('\n') {
        Some((head, rest)) if head.split(' ').next() == Some(version) => {
            format!("{head}\n{points}{rest}")
        }
        _ => {
            let beta = if version.contains('-') { ", beta" } else { "" };
            format!("{version} ({day}{beta})\n{points}\n{old}")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn notes(n: &str) -> Vec<String> {
        vec![n.to_string()]
    }

    #[test]
    fn a_name_as_a_slug() {
        for (name, short) in [
            ("HUD++", "hud"),
            ("Flat HP bars", "flat-hp-bars"),
            ("4:3 menu fixes", "4-3-menu-fixes"),
            ("Sinner's Sacrifice lights fix", "sinner-s-sacrifice-lights-fix"),
            ("Alive counter (R6 style)", "alive-counter-r6-style"),
        ] {
            assert_eq!(slug(name), short);
        }
    }

    #[test]
    fn the_next_pack_number() {
        for (now, patch, minor) in [
            ("6.5.0", "6.5.1", "6.6.0"),
            ("6.5.9", "6.5.10", "6.6.0"),
            ("6.5.0-beta.11", "6.5.0-beta.12", "6.5.0-beta.12"),
            ("6.5.1-beta.1", "6.5.1-beta.2", "6.6.0-beta.1"),
        ] {
            assert_eq!(next_number(now, Bump::Patch).unwrap(), patch, "{now}");
            assert_eq!(next_number(now, Bump::Minor).unwrap(), minor, "{now}");
        }
        for odd in ["6.5", "6.5.0.1", "six", "6.5.0-rc.1", ""] {
            assert!(next_number(odd, Bump::Patch).is_err(), "{odd}");
        }
    }

    #[test]
    fn a_changelog_entry_gets_the_day_once() {
        let first = changelog("6.5.0 (23 Dec)\n- a\n", "6.5.1", "4 Jan", &notes("b"));
        assert_eq!(first, "6.5.1 (4 Jan)\n- b\n\n6.5.0 (23 Dec)\n- a\n");
        assert_eq!(
            changelog(&first, "6.5.1", "5 Jan", &notes("c")),
            "6.5.1 (4 Jan)\n- c\n- b\n\n6.5.0 (23 Dec)\n- a\n"
        );
        assert!(
            changelog("", "6.6.0-beta.1", "4 Jan", &notes("b")).starts_with("6.6.0-beta.1 (4 Jan, beta)\n")
        );
    }

    #[test]
    fn a_mod_keeps_its_last_five_changes() {
        let mut m = json!({"mods": [{"name": "A", "version": 1}]});
        for i in 0..6 {
            bump(&mut m, 0, &notes(&format!("change {i}"))).unwrap();
        }
        assert_eq!(m["mods"][0]["version"], 7);
        assert_eq!(m["mods"][0]["changes"].as_array().unwrap().len(), 5);
        assert_eq!(m["mods"][0]["changes"][0]["lines"][0], "change 5");
    }

    #[test]
    fn a_new_width_is_listed_and_offered_in_order() {
        let mut m = json!({"mods": [{"file": "pak03_dir.vpk", "name": "Outlines",
            "widthVariants": {"1x": "width/pak03_1x.vpk"},
            "choice": {"base": "1.5", "options": [{"id": "off"}, {"id": "1"}, {"id": "1.5"}, {"id": "3"}]}}]});
        let names = Label {
            label: Some("2x".into()),
            ..Label::default()
        };
        assert_eq!(variant(&mut m, 0, "2x", &names).unwrap(), "width/pak03_2x.vpk");
        assert_eq!(m["mods"][0]["widthVariants"]["2x"], "width/pak03_2x.vpk");
        assert_eq!(m["mods"][0]["choice"]["options"][3]["id"], "2");
        assert_eq!(
            variant(&mut m, 0, "1", &Label::default()).unwrap(),
            "width/pak03_1x.vpk"
        );
        assert!(variant(&mut m, 0, "1.5", &names).is_err());
        assert!(variant(&mut m, 0, "../x", &names).is_err());
    }

    #[test]
    fn a_plain_mod_gets_choices_of_its_own() {
        let mut m = json!({"mods": [{"file": "pak09_dir.vpk", "name": "Orbs", "short": "Glow."}]});
        let names = Label {
            label: Some("Bright".into()),
            ..Label::default()
        };
        assert_eq!(
            variant(&mut m, 0, "bright", &names).unwrap(),
            "opt/pak09_bright.vpk"
        );
        let choice = &m["mods"][0]["choice"];
        assert_eq!(choice["base"], "base");
        assert_eq!(choice["options"][2]["label"], "Bright");
        assert!(variant(&mut m, 0, "dim", &Label::default()).is_err());
    }

    #[test]
    fn a_new_mod_takes_a_free_number() {
        let mut m = json!({"categories": [{"id": "qol"}], "mods": [{"file": "pak14_dir.vpk", "name": "A"}]});
        let new = NewMod {
            name: "B".into(),
            category: "qol".into(),
            short: "Does B.".into(),
            ..NewMod::default()
        };
        assert_eq!(add(&mut m, &new).unwrap(), (1, "pak15_dir.vpk".into()));
        assert!(add(&mut m, &new).is_err());
    }

    #[test]
    fn a_new_mod_goes_on_the_tab_it_names() {
        let mut m = json!({"categories": [{"id": "qol"}], "mods": []});
        let new = |name: &str, tab: &str| NewMod {
            name: name.into(),
            category: "qol".into(),
            short: "Does it.".into(),
            tab: Some(tab.into()),
        };
        add(&mut m, &new("A", "sound")).unwrap();
        add(&mut m, &new("B", "mods")).unwrap();
        assert_eq!(m["mods"][0]["tab"], "sound");
        assert_eq!(m["mods"][1].get("tab"), None);
        assert!(add(&mut m, &new("C", "hud")).is_err());
    }

    #[test]
    fn a_new_figure_is_numbers_and_the_old_texts() {
        let mut m = json!({"mods": [{"name": "A", "fps": "+2%",
            "gain": {"average": 2, "low": 1, "source": "Theirs", "build": 1}}]});
        let fps = |average: &str| Fps {
            average: Some(average.into()),
            ..Fps::default()
        };
        // nothing given: the figure stays
        let before = m.clone();
        set_fps(&mut m, 0, &Fps::default()).unwrap();
        assert_eq!(m, before);
        let new = Fps {
            low: Some("8,1".into()),
            build: Some("6938".into()),
            ..fps("+7.9%")
        };
        set_fps(&mut m, 0, &new).unwrap();
        let a = &m["mods"][0];
        assert_eq!(
            a["gain"],
            json!({"average": 7.9, "low": 8.1, "source": "Theirs", "build": 6938})
        );
        assert_eq!((&a["fps"], &a["fpsKind"]), (&json!("+7.9%"), &json!("measured")));
        assert_eq!(a["fpsNote"], "Theirs, build 6938: +7.9% average, +8.1% 1% lows.");
        // an estimate or none has no numbers
        for (given, text) in [("~1", "~+1%"), ("0", "0"), ("~0", "~0")] {
            set_fps(&mut m, 0, &fps(given)).unwrap();
            assert_eq!(m["mods"][0]["fps"], text);
            assert!(m["mods"][0].get("gain").is_none());
        }
        assert!(set_fps(&mut m, 0, &fps("lots")).is_err());
        let alone = Fps {
            low: Some("1".into()),
            ..Fps::default()
        };
        assert!(set_fps(&mut m, 0, &alone).is_err());
    }

    #[test]
    fn notes_go_on_top_of_the_changelog() {
        let old = "2.0 (1 Jan)\n- old\n";
        assert_eq!(
            changelog(old, "2.0", "1 Jan", &notes("new")),
            "2.0 (1 Jan)\n- new\n- old\n"
        );
        assert_eq!(
            changelog(old, "2.1", "1 Jan", &notes("new")),
            "2.1 (1 Jan)\n- new\n\n2.0 (1 Jan)\n- old\n"
        );
    }
}
