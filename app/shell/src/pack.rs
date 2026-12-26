//! The pack folder as the window needs it: the manifest (read by the library), the changelog and the short
//! texts of the mod rows.
use dlpack_core::model::ModEntry;
use dlpack_core::ps::{self, prop, str_of};
use dlpack_core::{context, maps};
use serde_json::Value;
use std::path::{Path, PathBuf};

pub struct Pack {
    /// The `pack` folder, as a full path.
    pub dir: PathBuf,
    pub manifest: Value,
    /// The pack's own version number.
    pub version: String,
    /// The number of the downloaded set this is (index.json beside the folder), 0 without one.
    pub serial: u64,
    pub changelog: Vec<Entry>,
}

/// What a pack measured and only this app can show. Older apps read the figures outside `tested`, which therefore
/// stay as they can show them. Here `tested` is laid over them: its `estimate`, `measured` and, by file, `mods`.
/// Its `config`, what the settings give by themselves, is read where it is shown.
fn lay_over(manifest: &mut Value) {
    let Some(tested) = manifest.get("tested").cloned() else {
        return;
    };
    let over = |under: &mut Value, with: &Value| {
        if let (Some(under), Some(with)) = (under.as_object_mut(), with.as_object()) {
            under.extend(with.clone());
        }
    };
    for key in ["estimate", "measured"] {
        if let (Some(with), Some(all)) = (tested.get(key), manifest.as_object_mut()) {
            over(
                all.entry(key)
                    .or_insert_with(|| Value::Object(Default::default())),
                with,
            );
        }
    }
    let mods = manifest.get_mut("mods").and_then(Value::as_array_mut);
    for m in mods.into_iter().flatten() {
        let file = m.get("file").and_then(Value::as_str);
        if let Some(with) = file.and_then(|f| tested.get("mods")?.get(f)) {
            over(m, with);
        }
    }
}

/// One version in a changelog, as the page takes it: its number, its points and the day it came out ("23 Dec").
pub type Entry = (String, Vec<String>, String);

impl Pack {
    pub fn load(dir: &Path) -> Result<Pack, String> {
        let dir = std::path::absolute(dir).unwrap_or_else(|_| dir.to_path_buf());
        let mut manifest = context::load_manifest(&dir)?;
        lay_over(&mut manifest);
        let mods = ModEntry::all(&manifest);
        if mods.is_empty() {
            return Err("manifest.json lists no mods.".into());
        }
        // Mod file names become paths, so refuse anything that is not a plain pak name.
        if let Some(bad) = mods.iter().find(|m| !is_pak_name(&m.file)) {
            return Err(format!("manifest.json: unexpected mod file name {:?}.", bad.file));
        }
        let version = str_of(prop(&manifest, "version"))
            .split(' ')
            .next()
            .unwrap_or_default()
            .to_string();
        let changelog = ps::read_text(&dir.join("..").join("CHANGELOG.txt"))
            .or_else(|| ps::read_text(&dir.join("CHANGELOG.txt")))
            .map(|t| parse_changelog(&t))
            .unwrap_or_default();
        let serial = ps::read_text(&dir.join("..").join("index.json"))
            .and_then(|t| serde_json::from_str::<Value>(&t).ok())
            .and_then(|i| i.get("serial").and_then(Value::as_u64))
            .unwrap_or(0);
        Ok(Pack {
            dir,
            manifest,
            version,
            serial,
            changelog,
        })
    }

    /// A pack folder next to the program, or `pack` under the working folder: for development. Only one with its
    /// mod files unpacked counts (the repository keeps them gzipped).
    pub fn find() -> Option<PathBuf> {
        let mut tries = Vec::new();
        if let Ok(exe) = std::env::current_exe()
            && let Some(d) = exe.parent()
        {
            tries.push(d.join("pack"));
        }
        tries.push(PathBuf::from("pack"));
        let unpacked = |d: &PathBuf| {
            std::fs::read_dir(d.join("addons")).is_ok_and(|entries| {
                entries
                    .flatten()
                    .any(|e| e.path().extension().is_some_and(|x| x == "vpk"))
            })
        };
        tries
            .into_iter()
            .find(|d| d.join("manifest.json").is_file() && unpacked(d))
    }

    /// The download size of one Project Sol version, in bytes.
    pub fn sol_bytes(&self, version: &str) -> u64 {
        let m = maps::select_sol_version(&self.manifest, version);
        maps::sol(&m)
            .and_then(|s| prop(s, "zipBytes"))
            .and_then(Value::as_u64)
            .unwrap_or(0)
    }
}

fn is_pak_name(f: &str) -> bool {
    f.len() == 13
        && f.starts_with("pak")
        && f.ends_with("_dir.vpk")
        && f.as_bytes()[3..5].iter().all(u8::is_ascii_digit)
}

/// Short texts from the redesign. A later manifest can carry them as `short`.
const SHORT: &[(&str, &str)] = &[
    ("4:3 menu fixes", "For 4:3 screens: makes the menus fit."),
    (
        "No air move indicator",
        "Hides the air jump and dash pips by the stamina bar.",
    ),
    (
        "HUD++",
        "A cleaner HUD with cooldowns and timers. Costs less FPS.",
    ),
    (
        "No camera shake",
        "No screen shake from abilities and objectives.",
    ),
    ("No UI blur", "No blur behind menus and HUD panels."),
    ("Headshot-only hit flash", "Enemies flash on headshots only."),
    (
        "Flat HP bars",
        "Flat hero bars, enemies in yellow, big HP number.",
    ),
    (
        "Alive counter (R6 style)",
        "Shows 4 v 3 under the clock after a death or respawn.",
    ),
    (
        "No music, quieter guns",
        "No music, quieter deaths, and your own gun a bit quieter.",
    ),
    ("Kill sounds", "The Quake announcer calls your kill streaks."),
    (
        "Thicker outlines (1.5x)",
        "Thicker outlines around heroes. No effect with Vulkan.",
    ),
    (
        "Bigger damage numbers",
        "One-third bigger and clear of the crosshair.",
    ),
    ("Smooth soul orb glow", "Orb glow updates every frame."),
    ("Vindicta scope", "Plain round scope with thin lines."),
    ("Clean teleporter wall", "Simpler teleporter model."),
    (
        "Sinner's Sacrifice lights fix",
        "Fixes the lights on the machines.",
    ),
    (
        "Particle Pruning",
        "Keeps shapes and warnings, removes glow, smoke and sparks.",
    ),
    (
        "Sound update cap",
        "Less work for the processor. You can't hear it.",
    ),
];

/// The line under a mod's name.
pub fn short_text(m: &ModEntry) -> String {
    Some(str_of(prop(&m.raw, "short")))
        .filter(|x| !x.is_empty())
        .or_else(|| SHORT.iter().find(|x| x.0 == m.name).map(|x| x.1.to_string()))
        .unwrap_or_else(|| m.description.clone())
}

/// The newest entries of a changelog. Each starts at the left margin with its version number and, in brackets, the
/// day: "6.5.0-beta.11 (23 Dec, beta)". The "- " lines are the points.
pub fn parse_changelog(text: &str) -> Vec<Entry> {
    let mut out: Vec<Entry> = Vec::new();
    let mut in_point = false;
    for line in text.lines() {
        if line.starts_with(|c: char| c.is_ascii_digit()) {
            if out.len() == 4 {
                break;
            }
            let (version, rest) = line.trim().split_once(' ').unwrap_or((line.trim(), ""));
            let day = rest
                .trim_start_matches('(')
                .split([',', ')'])
                .next()
                .unwrap_or_default();
            out.push((version.to_string(), Vec::new(), day.to_string()));
            in_point = false;
        } else if let Some((_, points, _)) = out.last_mut() {
            if let Some(p) = line.strip_prefix("- ") {
                points.push(p.trim().to_string());
                in_point = true;
            } else if in_point
                && line.starts_with("  ")
                && !line.trim().is_empty()
                && !line.trim_start().starts_with("Exact changes")
            {
                if let Some(last) = points.last_mut() {
                    last.push(' ');
                    last.push_str(line.trim());
                }
            } else {
                in_point = false;
            }
        }
    }
    out
}
