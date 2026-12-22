//! The pack folder as the window needs it: the manifest (read by the library), the changelog and the short
//! texts of the mod rows.
use dlpack_core::model::ModEntry;
use dlpack_core::ps::{self, prop, str_of};
use dlpack_core::{context, maps};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};

pub struct Pack {
    /// The `pack` folder, as a full path.
    pub dir: PathBuf,
    pub manifest: Value,
    /// The pack's own version number.
    pub version: String,
    pub changelog: Vec<(String, Vec<String>)>,
}

impl Pack {
    pub fn load(dir: &Path) -> Result<Pack, String> {
        let dir = std::path::absolute(dir).unwrap_or_else(|_| dir.to_path_buf());
        let manifest = context::load_manifest(&dir)?;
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
        Ok(Pack {
            dir,
            manifest,
            version,
            changelog,
        })
    }

    /// The pack that comes inside the program, written out under `base` on first use.
    pub fn unpack(base: &Path) -> Result<Option<PathBuf>, String> {
        match EMBEDDED {
            Some(zip) => unpack_zip(zip, base).map(Some),
            None => Ok(None),
        }
    }

    /// The pack folder next to the program, or `pack` under the working folder.
    pub fn find() -> Option<PathBuf> {
        let mut tries = Vec::new();
        if let Ok(exe) = std::env::current_exe()
            && let Some(d) = exe.parent()
        {
            tries.push(d.join("pack"));
        }
        tries.push(PathBuf::from("pack"));
        tries.into_iter().find(|d| d.join("manifest.json").is_file())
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
    ("4:3 menu fixes", "Fixes menus and the scoreboard on 4:3 screens."),
    (
        "No air move indicator",
        "Hides the air jump and dash pips by the stamina bar.",
    ),
    ("HUD++", "CompLock's faster HUD."),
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
    ("No music, quieter guns", "Music off, your own gun 5 dB quieter."),
    ("Kill sounds", "Quake kill sounds."),
    (
        "Thicker outlines (1.5x)",
        "Hero outlines 1.5x thicker. DX11 only.",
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
        "Positional sound updates less often. Sounds the same.",
    ),
];

/// The line under a mod's name.
pub fn short_text(m: &ModEntry) -> String {
    Some(str_of(prop(&m.raw, "short")))
        .filter(|x| !x.is_empty())
        .or_else(|| SHORT.iter().find(|x| x.0 == m.name).map(|x| x.1.to_string()))
        .unwrap_or_else(|| m.description.clone())
}

/// Entries start with a version number at the left margin; "- " lines are the points.
pub fn parse_changelog(text: &str) -> Vec<(String, Vec<String>)> {
    let mut out: Vec<(String, Vec<String>)> = Vec::new();
    let mut in_point = false;
    for line in text.lines() {
        if line.starts_with(|c: char| c.is_ascii_digit()) {
            if out.len() == 4 {
                break;
            }
            out.push((line.trim().to_string(), Vec::new()));
            in_point = false;
        } else if let Some((_, points)) = out.last_mut() {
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

#[cfg(embedded_pack)]
const EMBEDDED: Option<&[u8]> = Some(include_bytes!(concat!(env!("OUT_DIR"), "/pack.zip")));
#[cfg(not(embedded_pack))]
const EMBEDDED: Option<&[u8]> = None;

/// The only kinds of file a pack holds.
const KINDS: [&str; 5] = ["vpk", "cfg", "gi", "txt", "json"];
/// A pack is well under this when unpacked.
const LIMIT: u64 = 500 * 1024 * 1024;

/// Writes a pack zip (<version>/CHANGELOG.txt and <version>/pack/...) to a folder named after its contents, and
/// gives the `pack` folder in it. A folder that was written completely is used again after its files are compared.
pub fn unpack_zip(zip: &[u8], base: &Path) -> Result<PathBuf, String> {
    let digest = Sha256::digest(zip);
    let name: String = digest.iter().take(8).map(|b| format!("{b:02x}")).collect();
    let target = base.join(&name);
    let mut archive =
        zip::ZipArchive::new(Cursor::new(zip)).map_err(|e| format!("The pack is damaged: {e}"))?;
    let mut files = Vec::new();
    let mut total = 0u64;
    let mut top: Option<PathBuf> = None;
    for i in 0..archive.len() {
        let entry = archive.by_index(i).map_err(|e| e.to_string())?;
        if entry.is_dir() {
            continue;
        }
        let path = entry
            .enclosed_name()
            .ok_or("The pack has a file with a bad name.")?;
        let kind = path
            .extension()
            .map(|e| e.to_string_lossy().to_ascii_lowercase())
            .unwrap_or_default();
        if !KINDS.contains(&kind.as_str()) {
            return Err(format!("The pack holds a file it should not: {}", path.display()));
        }
        let first: PathBuf = path.components().take(1).collect();
        if top.get_or_insert_with(|| first.clone()) != &first {
            return Err("The pack has more than one top folder.".into());
        }
        total = total.saturating_add(entry.size());
        files.push((i, path));
    }
    if total > LIMIT {
        return Err("The pack is too large.".into());
    }
    let top = top.ok_or("The pack is empty.")?;
    let fail = |e: std::io::Error| format!("The pack could not be written to {}: {e}", base.display());
    for (i, path) in files {
        let mut entry = archive.by_index(i).map_err(|e| e.to_string())?;
        let mut bytes = Vec::new();
        entry.by_ref().take(LIMIT).read_to_end(&mut bytes).map_err(fail)?;
        let file = target.join(&path);
        if std::fs::read(&file).is_ok_and(|have| have == bytes) {
            continue;
        }
        if let Some(dir) = file.parent() {
            std::fs::create_dir_all(dir).map_err(fail)?;
        }
        std::fs::write(&file, &bytes).map_err(fail)?;
    }
    Ok(target.join(top).join("pack"))
}
