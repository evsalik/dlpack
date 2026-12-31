//! Mod variants (L1143-1341): voice volume, snow mode, classic flash, outline width, the map mod without Project
//! Sol's shared materials, and which of these is installed now.
use crate::addons::PackModPaths;
use crate::maps::{add_map_mods, is_map_mod};
use crate::model::ModEntry;
use crate::ps::{self, CiMap, eq_ci};
use crate::vpk;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

fn find(manifest: &Value, f: impl Fn(&ModEntry) -> bool) -> Option<ModEntry> {
    ModEntry::all(manifest).into_iter().find(|m| f(m))
}

/// `Test-VoiceMod` (L1150): not in the mod list; the Voice lines buttons pick one of its volumes.
pub fn is_voice_mod(m: &ModEntry) -> bool {
    m.group.as_deref().is_some_and(|g| eq_ci(g, "voice"))
}

/// `Test-ListedMod` (L1678): neither the voice mod nor a map mod.
pub fn is_listed_mod(m: &ModEntry) -> bool {
    !is_voice_mod(m) && !is_map_mod(m)
}

pub fn voice_mod(manifest: &Value) -> Option<ModEntry> {
    find(manifest, is_voice_mod)
}

/// `New-VoiceModCopy` (L1161): the voice mod at one volume, same slot, file from pack\voice.
pub fn voice_copy(m: &ModEntry, pct: u32) -> Result<ModEntry, String> {
    let src = ps::str_of(ps::prop(&m.raw, "variants").and_then(|v| ps::prop(v, &pct.to_string())));
    if src.is_empty() {
        return Err(format!("The pack has no {pct}% voice lines file."));
    }
    Ok(ModEntry {
        file: m.file.clone(),
        name: format!("{} {pct}%", m.name),
        description: m.description.clone(),
        group: Some("voice".into()),
        src: Some(src),
        voice_pct: Some(pct),
        raw: m.raw.clone(),
        ..Default::default()
    })
}

fn snow_files(m: &ModEntry) -> Vec<String> {
    ps::list(ps::prop(&m.raw, "snowFiles"))
        .into_iter()
        .map(|v| ps::str_of(Some(v)))
        .collect()
}

/// `Get-SnowMod` (L1169): the mod that hides the falling snow (Low detail map).
pub fn snow_mod(manifest: &Value) -> Option<ModEntry> {
    find(manifest, |m| !snow_files(m).is_empty())
}

/// `New-SnowModCopy` (L1175): "ground" or "all".
pub fn snow_copy(m: &ModEntry, mode: &str) -> ModEntry {
    ModEntry {
        snow_mode: Some(mode.into()),
        ..m.clone()
    }
}

/// `Get-ModSnowMode` (L1186): none | ground | all.
pub fn snow_mode(m: &ModEntry) -> &str {
    m.snow_mode.as_deref().filter(|s| !s.is_empty()).unwrap_or("none")
}

/// `Test-SnowOnMod` (L1193).
pub fn snow_on(m: &ModEntry) -> bool {
    !eq_ci(snow_mode(m), "none")
}

/// `Test-BuiltMapMod` (L1205): written fresh for this install.
pub fn is_built(m: &ModEntry) -> bool {
    snow_on(m) || !m.sol_drop.is_empty()
}

/// `New-SolDropCopy` (L1211): without the materials Project Sol's maps also have (`sol.sharedFiles`).
pub fn sol_drop_copy(m: &ModEntry, sol: &Value) -> ModEntry {
    ModEntry {
        sol_drop: ps::list(ps::prop(sol, "sharedFiles"))
            .into_iter()
            .map(|v| ps::str_of(Some(v)))
            .collect(),
        ..m.clone()
    }
}

/// `New-SnowBuild` (L1221): the bytes of the map mod for its snow mode and Sol drop list. Nothing is written.
pub fn build_map_mod(m: &ModEntry, pack_dir: &Path) -> Result<Vec<u8>, String> {
    let src = ps::pj(&pack_dir.join("addons"), &m.file);
    let mut drop = if eq_ci(snow_mode(m), "all") {
        snow_files(m)
    } else {
        Vec::new()
    };
    drop.extend(m.sol_drop.iter().cloned());
    let add = snow_on(m).then(|| ps::pj(pack_dir, &ps::str_of(ps::prop(&m.raw, "groundSnow"))));
    Ok(vpk::filter(&src, &drop, add.as_deref())?.data)
}

/// The installed copy of a pack mod, when there is one.
fn installed(addons_dir: &Path, m: &ModEntry) -> Option<PathBuf> {
    Some(ps::pj(addons_dir, &m.file)).filter(|p| p.is_file())
}

/// `Get-InstalledSnowMode` (L1239): none | ground | all; "ground" when the map mod is not installed.
pub fn installed_snow_mode(
    addons_dir: &Path,
    manifest: &Value,
    pack_dir: &Path,
    pack_paths: &PackModPaths,
) -> &'static str {
    let Some(sm) = snow_mod(manifest) else {
        return "ground";
    };
    let Some(have) = installed(addons_dir, &sm) else {
        return "ground";
    };
    let check = || -> Result<&'static str, String> {
        let all = vpk::read(&have, None)?;
        let pack = pack_paths.get(&sm.file);
        if all.len() < 20 {
            return Ok("ground");
        }
        let same = pack.map_or(0, |p| all.shared(p));
        if (same as f64) < all.len() as f64 * 0.9 {
            return Ok("ground");
        }
        if !snow_files(&sm).iter().any(|f| all.contains(f)) {
            return Ok("all");
        }
        let ground = vpk::read(
            &ps::pj(pack_dir, &ps::str_of(ps::prop(&sm.raw, "groundSnow"))),
            None,
        )?;
        let has_ground = ground.iter().any(|(k, crc)| all.get(k) == Some(crc));
        Ok(if has_ground { "ground" } else { "none" })
    };
    check().unwrap_or("ground")
}

/// `Get-FlashMod` (L1262): the mod with a classic version of the headshot flash.
pub fn flash_mod(manifest: &Value) -> Option<ModEntry> {
    find(manifest, |m| ps::truthy(ps::prop(&m.raw, "flashVariants")))
}

/// The file a key of one of the variant tables names, "" without it.
fn variant_src(m: &ModEntry, table: &str, key: &str) -> String {
    ps::str_of(ps::prop(&m.raw, table).and_then(|v| ps::prop(v, key)))
}

/// The keys of one of the variant tables that name a file, in manifest order.
pub fn variant_keys(m: &ModEntry, table: &str) -> Vec<String> {
    ps::prop(&m.raw, table)
        .and_then(Value::as_object)
        .map(|o| {
            o.iter()
                .filter(|(_, v)| !ps::str_of(Some(v)).is_empty())
                .map(|(k, _)| k.clone())
                .collect()
        })
        .unwrap_or_default()
}

/// `New-FlashModCopy` (L1268): the flash mod's file for another mode than "full".
pub fn flash_copy(m: &ModEntry, mode: &str) -> Result<ModEntry, String> {
    let src = variant_src(m, "flashVariants", mode);
    if src.is_empty() {
        return Err(format!("The pack has no {mode} headshot flash file."));
    }
    Ok(ModEntry {
        src: Some(src),
        flash_mode: Some(mode.into()),
        name: format!("{} ({mode})", m.name),
        ..m.clone()
    })
}

/// `Get-ModFlashMode` (L1280): full, classic, or another key of `flashVariants`.
pub fn flash_mode(m: &ModEntry) -> &str {
    m.flash_mode
        .as_deref()
        .filter(|s| !s.is_empty())
        .unwrap_or("full")
}

/// Same content, as the script's SHA-256 comparison finds it.
fn same_file(a: &Path, b: &Path) -> bool {
    let len = |p: &Path| p.metadata().ok().filter(|m| m.is_file()).map(|m| m.len());
    len(a).is_some()
        && len(a) == len(b)
        && matches!((std::fs::read(a), std::fs::read(b)), (Ok(x), Ok(y)) if x == y)
}

/// The file is one whose SHA-256 the list names (case ignored).
fn hash_listed(file: &Path, list: &[&Value]) -> bool {
    let Ok(bytes) = std::fs::read(file) else {
        return false;
    };
    let hash: String = Sha256::digest(&bytes)
        .iter()
        .map(|b| format!("{b:02X}"))
        .collect();
    list.iter().any(|v| eq_ci(&ps::str_of(Some(v)), &hash))
}

/// `Get-InstalledFlashMode` (L1287).
pub fn installed_flash_mode(addons_dir: &Path, manifest: &Value, pack_dir: &Path) -> String {
    let Some(fm) = flash_mod(manifest) else {
        return "full".into();
    };
    let Some(have) = installed(addons_dir, &fm) else {
        return "full".into();
    };
    for mode in variant_keys(&fm, "flashVariants") {
        if same_file(
            &ps::pj(pack_dir, &variant_src(&fm, "flashVariants", &mode)),
            &have,
        ) {
            return mode;
        }
    }
    // 6.5.0-beta.6 installed its own classic files when an outline colour was picked
    if hash_listed(&have, &ps::list(ps::prop(&fm.raw, "flashClassicOld"))) {
        "classic".into()
    } else {
        "full".into()
    }
}

/// The flash a first install starts with (`choice.rec`): the pack's own file without one.
pub fn recommended_flash(manifest: &Value) -> String {
    flash_mod(manifest)
        .and_then(|m| {
            let rec = recommended_id(&m);
            variant_keys(&m, "flashVariants")
                .into_iter()
                .find(|k| eq_ci(k, &rec))
        })
        .unwrap_or_else(|| "full".into())
}

/// The outline width a first install starts with (`choice.rec`, without the x): the pack's own 1.5x without one.
pub fn recommended_width(manifest: &Value) -> String {
    width_mod(manifest)
        .and_then(|m| {
            let rec = format!("{}x", recommended_id(&m).trim_end_matches('x'));
            variant_keys(&m, "widthVariants")
                .into_iter()
                .find(|k| eq_ci(k, &rec))
        })
        .unwrap_or_else(|| "1.5x".into())
}

/// `Get-WidthMod`: the pack mod that comes in more than one outline width (Thicker outlines).
pub fn width_mod(manifest: &Value) -> Option<ModEntry> {
    find(manifest, |m| ps::truthy(ps::prop(&m.raw, "widthVariants")))
}

/// `New-WidthModCopy`: the outline mod at another width than its own 1.5x: the same slot, its file from pack\width.
pub fn width_copy(m: &ModEntry, width: &str) -> Result<ModEntry, String> {
    let src = ps::str_of(ps::prop(&m.raw, "widthVariants").and_then(|v| ps::prop(v, width)));
    if src.is_empty() {
        return Err(format!("The pack has no {width} outline width file."));
    }
    Ok(ModEntry {
        src: Some(src),
        outline_width: Some(width.into()),
        name: format!("{} ({width})", m.name),
        ..m.clone()
    })
}

/// `Get-ModWidth`: 1x | 1.5x | 2x (1.5x is the pack's own file).
pub fn width(m: &ModEntry) -> &str {
    m.outline_width
        .as_deref()
        .filter(|s| !s.is_empty())
        .unwrap_or("1.5x")
}

/// `Get-ModSource` (L1301): pack\addons\<file>, or the file a variant names. A built map mod has no file until
/// install time; see `build_map_mod`.
pub fn mod_source(m: &ModEntry, pack_dir: &Path) -> PathBuf {
    match m.src.as_deref().filter(|s| !s.is_empty()) {
        Some(src) => ps::pj(pack_dir, src),
        None => ps::pj(&pack_dir.join("addons"), &m.file),
    }
}

/// The volumes the voice mod has a file for, loudest first.
pub fn voice_pcts(m: &ModEntry) -> Vec<u32> {
    let mut out: Vec<u32> = variant_keys(m, "variants")
        .iter()
        .filter_map(|k| k.parse().ok())
        .filter(|n| *n < 100)
        .collect();
    out.sort_unstable_by(|a, b| b.cmp(a));
    out
}

/// `Get-InstalledVoicePct` (L1309): 100, or a volume of the voice mod's `variants`.
pub fn installed_voice_pct(addons_dir: &Path, manifest: &Value, pack_dir: &Path) -> u32 {
    let Some(vm) = voice_mod(manifest) else { return 100 };
    let Some(have) = installed(addons_dir, &vm) else {
        return 100;
    };
    for pct in voice_pcts(&vm) {
        if same_file(
            &ps::pj(pack_dir, &variant_src(&vm, "variants", &pct.to_string())),
            &have,
        ) {
            return pct;
        }
    }
    100
}

/// The id a mod with `choiceVariants` gives its own file (`choice.base`).
pub fn base_choice(m: &ModEntry) -> String {
    Some(ps::str_of(
        ps::prop(&m.raw, "choice").and_then(|c| ps::prop(c, "base")),
    ))
    .filter(|b| !b.is_empty())
    .unwrap_or_else(|| "base".into())
}

/// `choice.rec`, "" without one.
fn recommended_id(m: &ModEntry) -> String {
    ps::str_of(ps::prop(&m.raw, "choice").and_then(|c| ps::prop(c, "rec")))
}

/// The id recommended for such a mod (`choice.rec`): its own file's without one.
pub fn recommended_choice(m: &ModEntry) -> String {
    let rec = recommended_id(m);
    if variant_keys(m, "choiceVariants").iter().any(|k| eq_ci(k, &rec)) {
        rec
    } else {
        base_choice(m)
    }
}

/// The copy of a mod with `choiceVariants` for one of its ids; its own file for any other id.
pub fn choice_copy(m: &ModEntry, id: &str) -> ModEntry {
    let src = variant_src(m, "choiceVariants", id);
    if src.is_empty() {
        return m.clone();
    }
    ModEntry {
        src: Some(src),
        option: Some(id.into()),
        name: format!("{} ({id})", m.name),
        ..m.clone()
    }
}

/// Which id of a mod with `choiceVariants` is installed, None when the mod is not.
pub fn installed_choice(addons_dir: &Path, m: &ModEntry, pack_dir: &Path) -> Option<String> {
    let have = installed(addons_dir, m)?;
    let id = variant_keys(m, "choiceVariants")
        .into_iter()
        .find(|id| same_file(&ps::pj(pack_dir, &variant_src(m, "choiceVariants", id)), &have));
    Some(id.unwrap_or_else(|| base_choice(m)))
}

/// The window's choices that change which mods are installed.
#[derive(Clone, Debug)]
pub struct ModChoices<'a> {
    /// 100, 75, 50 or 25.
    pub voice_pct: u32,
    pub low_detail: bool,
    /// brighter | game | sol
    pub lighting: &'a str,
    /// none | ground | all
    pub snow_mode: &'a str,
    /// full, classic, or another key of `flashVariants`
    pub flash_mode: &'a str,
    /// Mod file -> the picked id, for mods with `choiceVariants`.
    pub options: &'a CiMap<String>,
}

/// The mod list `Get-UiState` hands to the plan (L5238, L5283-5332): the ticked mods, then the voice copy, the map
/// mods, the snow copy and the flash copy.
pub fn compose_mods(manifest: &Value, ticked: &[ModEntry], c: &ModChoices) -> Result<Vec<ModEntry>, String> {
    let mut mods: Vec<ModEntry> = ticked
        .iter()
        .map(|m| match c.options.get(&m.file) {
            Some(id) => choice_copy(m, id),
            None => m.clone(),
        })
        .collect();
    if let Some(vm) = voice_mod(manifest)
        && c.voice_pct < 100
    {
        mods.push(voice_copy(&vm, c.voice_pct)?);
    }
    let mut mods = add_map_mods(&mods, manifest, c.low_detail, c.lighting);
    // Project Sol never goes in without snow on the ground: its light is made for snowy maps
    let snow_mode =
        if eq_ci(c.lighting, "sol") && eq_ci(c.snow_mode, "none") && crate::maps::sol_snow_stays(manifest) {
            "ground"
        } else {
            c.snow_mode
        };
    if let Some(sm) = snow_mod(manifest)
        && !eq_ci(snow_mode, "none")
    {
        for m in mods
            .iter_mut()
            .filter(|m| eq_ci(&m.file, &sm.file) && !snow_on(m))
        {
            *m = snow_copy(m, snow_mode);
        }
    }
    if let Some(fm) = flash_mod(manifest)
        && !c.flash_mode.is_empty()
        && !eq_ci(c.flash_mode, "full")
    {
        for m in mods
            .iter_mut()
            .filter(|m| eq_ci(&m.file, &fm.file) && !eq_ci(flash_mode(m), c.flash_mode))
        {
            *m = flash_copy(m, c.flash_mode)?;
        }
    }
    Ok(mods)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn manifest() -> Value {
        json!({"mods": [
            {"file": "pak08_dir.vpk", "name": "Flash", "default": true, "flashVariants": {"classic": "flash/c.vpk"}},
            {"file": "pak04_dir.vpk", "name": "Low", "group": "map", "snowFiles": ["a/s.vmat_c"], "groundSnow": "snow/g.vpk"},
            {"file": "pak05_dir.vpk", "name": "Light", "group": "map", "lighting": "brighter"},
            {"file": "pak28_dir.vpk", "name": "Voice lines", "description": "Quieter heroes.", "group": "voice", "variants": {"75": "voice/75.vpk", "50": "voice/50.vpk", "25": "voice/25.vpk"}}
        ]})
    }

    #[test]
    fn composes_the_list_in_the_windows_order() {
        let m = manifest();
        let ticked = [ModEntry::all(&m)[0].clone()];
        let none = CiMap::default();
        let c = ModChoices {
            options: &none,
            voice_pct: 50,
            low_detail: true,
            lighting: "brighter",
            snow_mode: "ground",
            flash_mode: "classic",
        };
        let out = compose_mods(&m, &ticked, &c).unwrap();
        assert_eq!(
            out.iter().map(|x| x.name.as_str()).collect::<Vec<_>>(),
            ["Flash (classic)", "Voice lines 50%", "Low", "Light"]
        );
        assert_eq!(out[1].src.as_deref(), Some("voice/50.vpk"));
        // the copies install their own file in the mod's slot
        assert_eq!(
            (out[1].file.as_str(), out[1].voice_pct, out[1].group.as_deref()),
            ("pak28_dir.vpk", Some(50), Some("voice"))
        );
        assert_eq!(
            (out[0].file.as_str(), out[0].src.as_deref(), flash_mode(&out[0])),
            ("pak08_dir.vpk", Some("flash/c.vpk"), "classic")
        );
        assert_eq!(flash_mode(&out[2]), "full");
        assert_eq!(
            mod_source(&out[1], Path::new("p")),
            ps::pj(Path::new("p"), "voice/50.vpk")
        );
        assert_eq!(
            mod_source(&out[3], Path::new("p")),
            ps::pj(&Path::new("p").join("addons"), "pak05_dir.vpk")
        );
        // and keep what the mod is, which later steps read
        let voice = voice_mod(&m).unwrap();
        assert_eq!(
            (&out[1].raw, &out[1].description),
            (&voice.raw, &voice.description)
        );
        assert_eq!(
            sol_drop_copy(&out[2], &json!({"sharedFiles": ["a/s.vmat_c"]})).sol_drop,
            ["a/s.vmat_c"]
        );
        assert_eq!(snow_mode(&out[2]), "ground");
        assert!(is_built(&out[2]) && !is_built(&out[3]));
        let c = ModChoices {
            options: &none,
            voice_pct: 100,
            low_detail: false,
            lighting: "sol",
            snow_mode: "all",
            flash_mode: "full",
        };
        assert_eq!(compose_mods(&m, &ticked, &c).unwrap().len(), 1);
    }

    #[test]
    fn project_sol_never_goes_in_without_snow_on_the_ground() {
        let mut m = manifest();
        m["sol"] = json!({"snowStays": true});
        let none = CiMap::default();
        let with_sol = |m: &Value| {
            let c = ModChoices {
                options: &none,
                voice_pct: 100,
                low_detail: true,
                lighting: "sol",
                snow_mode: "none",
                flash_mode: "full",
            };
            snow_mode(&compose_mods(m, &[], &c).unwrap()[0]).to_string()
        };
        // a Sol that does not say its snow has to stay leaves the player's pick
        let mut bare = m.clone();
        bare["sol"] = json!({"snowStays": false});
        assert_eq!(with_sol(&bare), "none");
        let with = |lighting| {
            let c = ModChoices {
                options: &none,
                voice_pct: 100,
                low_detail: true,
                lighting,
                snow_mode: "none",
                flash_mode: "full",
            };
            compose_mods(&m, &[], &c).unwrap()
        };
        assert_eq!(snow_mode(&with("sol")[0]), "ground");
        assert_eq!(snow_mode(&with("game")[0]), "none");
    }

    #[test]
    fn detects_installed_voice_and_flash() {
        let root = std::env::temp_dir().join(format!("dlpack-variants-{}", std::process::id()));
        let (pack, addons) = (root.join("pack"), root.join("addons"));
        for d in [&pack.join("voice"), &pack.join("flash"), &addons] {
            std::fs::create_dir_all(d).unwrap();
        }
        for (f, b) in [
            ("voice/75.vpk", "a"),
            ("voice/50.vpk", "b"),
            ("voice/25.vpk", "c"),
            ("flash/c.vpk", "f"),
        ] {
            std::fs::write(ps::pj(&pack, f), b).unwrap();
        }
        let m = manifest();
        assert_eq!(
            (
                installed_voice_pct(&addons, &m, &pack),
                installed_flash_mode(&addons, &m, &pack)
            ),
            (100, "full".into())
        );
        std::fs::write(addons.join("pak28_dir.vpk"), "b").unwrap();
        std::fs::write(addons.join("pak08_dir.vpk"), "f").unwrap();
        assert_eq!(
            (
                installed_voice_pct(&addons, &m, &pack),
                installed_flash_mode(&addons, &m, &pack)
            ),
            (50, "classic".into())
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn knows_beta6s_coloured_classic_files() {
        let root = std::env::temp_dir().join(format!("dlpack-classic-old-{}", std::process::id()));
        let addons = root.join("addons");
        std::fs::create_dir_all(&addons).unwrap();
        // the SHA-256 of "abc", written in lower case: the script's -contains ignores case
        let m = json!({"mods": [{"file": "pak08_dir.vpk", "name": "Flash", "flashVariants": {"classic": "flash/c.vpk"},
            "flashClassicOld": ["ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"]}]});
        std::fs::write(addons.join("pak08_dir.vpk"), "abc").unwrap();
        assert_eq!(installed_flash_mode(&addons, &m, &root), "classic");
        std::fs::write(addons.join("pak08_dir.vpk"), "abd").unwrap();
        assert_eq!(installed_flash_mode(&addons, &m, &root), "full");
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn copies_the_outline_mod_at_another_width() {
        let m = json!({"mods": [{"file": "pak03_dir.vpk", "name": "Thicker outlines", "widthVariants": {"1x": "width/1.vpk", "2x": "width/2.vpk"}}]});
        let own = width_mod(&m).unwrap();
        let two = width_copy(&own, "2x").unwrap();
        assert_eq!(
            (two.file.as_str(), two.name.as_str(), two.src.as_deref()),
            ("pak03_dir.vpk", "Thicker outlines (2x)", Some("width/2.vpk"))
        );
        assert_eq!((width(&own), width(&two)), ("1.5x", "2x"));
        assert!(width_copy(&own, "3x").is_err());
    }

    #[test]
    fn a_mod_with_choices_copies_and_recognises_each_one() {
        let root = std::env::temp_dir().join(format!("dlpack-choices-{}", std::process::id()));
        let (pack, addons) = (root.join("pack"), root.join("addons"));
        for d in [&pack.join("addons"), &pack.join("opt"), &addons] {
            std::fs::create_dir_all(d).unwrap();
        }
        std::fs::write(pack.join("addons/pak30_dir.vpk"), "own").unwrap();
        std::fs::write(pack.join("opt/red.vpk"), "red").unwrap();
        let m = json!({"mods": [{"file": "pak30_dir.vpk", "name": "Dot", "choiceVariants": {"red": "opt/red.vpk"},
                                 "choice": {"base": "white", "rec": "red"}}]});
        let dot = ModEntry::all(&m)[0].clone();
        assert_eq!(
            (base_choice(&dot), recommended_choice(&dot)),
            ("white".into(), "red".into())
        );
        assert_eq!(installed_choice(&addons, &dot, &pack), None);
        for (bytes, id) in [("red", "red"), ("own", "white"), ("older", "white")] {
            std::fs::write(addons.join("pak30_dir.vpk"), bytes).unwrap();
            assert_eq!(
                installed_choice(&addons, &dot, &pack).as_deref(),
                Some(id),
                "{bytes}"
            );
        }
        assert_eq!(choice_copy(&dot, "red").src.as_deref(), Some("opt/red.vpk"));
        let red = choice_copy(&dot, "red");
        assert_eq!(
            (red.option.as_deref(), red.name.as_str()),
            (Some("red"), "Dot (red)")
        );
        assert_eq!(choice_copy(&dot, "white"), dot);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// An update keeps the snow the player has, so the installed map mod is read for what it is.
    #[test]
    fn detects_the_installed_snow_mode() {
        let root = std::env::temp_dir().join(format!("dlpack-snow-{}", std::process::id()));
        let (pack, addons) = (root.join("pack"), root.join("addons"));
        for d in [&pack.join("addons"), &pack.join("snow"), &addons] {
            std::fs::create_dir_all(d).unwrap();
        }
        let m = manifest();
        // the pack's map mod is nineteen files of the map and the falling snow's one; the ground's is apart
        let mod_of = |own: usize, others: usize, falling: bool, ground: bool| {
            let mut files: Vec<(String, &[u8])> =
                (0..own).map(|i| (format!("own{i}"), &b"map"[..])).collect();
            files.extend((0..others).map(|i| (format!("other{i}"), &b"else"[..])));
            files.extend(falling.then(|| ("s".to_string(), &b"flake"[..])));
            files.extend(ground.then(|| ("g".to_string(), &b"white"[..])));
            let entries: Vec<_> = files
                .iter()
                .map(|(n, b)| ("vmat_c", "a", n.as_str(), &b""[..], *b))
                .collect();
            crate::vpk::tests::make(2, false, &entries)
        };
        std::fs::write(pack.join("addons/pak04_dir.vpk"), mod_of(19, 0, true, false)).unwrap();
        std::fs::write(pack.join("snow/g.vpk"), mod_of(0, 0, false, true)).unwrap();
        let paths = crate::addons::pack_mod_paths(&m, &pack);
        let read = || installed_snow_mode(&addons, &m, &pack, &paths);
        assert_eq!(read(), "ground", "not installed");
        let have = |bytes: Vec<u8>| {
            std::fs::write(addons.join("pak04_dir.vpk"), bytes).unwrap();
            read()
        };
        assert_eq!(have(mod_of(19, 0, true, false)), "none", "the pack's own file");
        assert_eq!(have(mod_of(19, 0, true, true)), "ground");
        assert_eq!(
            have(mod_of(19, 0, false, true)),
            "all",
            "the game's own snow falls"
        );
        assert_eq!(
            have(mod_of(18, 0, false, true)),
            "ground",
            "too few files to tell"
        );
        assert_eq!(
            have(mod_of(0, 20, false, false)),
            "ground",
            "another mod on this number"
        );
        assert_eq!(
            have(mod_of(18, 2, false, false)),
            "all",
            "nine of ten are the pack's"
        );
        assert_eq!(have(mod_of(17, 3, false, false)), "ground");
        std::fs::remove_dir_all(root).unwrap();
    }

    /// A new player gets what the pack recommends, and the mod list shows the mods that are not the map's or the voice's.
    #[test]
    fn a_first_install_starts_where_the_pack_recommends() {
        let plain = manifest();
        assert_eq!(
            (
                recommended_flash(&plain).as_str(),
                recommended_width(&plain).as_str()
            ),
            ("full", "1.5x")
        );
        let m = json!({"mods": [
            {"file": "pak08_dir.vpk", "name": "Flash", "flashVariants": {"classic": "flash/c.vpk"}, "choice": {"rec": "Classic"}},
            {"file": "pak03_dir.vpk", "name": "Outlines", "widthVariants": {"1x": "width/1.vpk"}, "choice": {"rec": "1"}}
        ]});
        assert_eq!(
            (recommended_flash(&m).as_str(), recommended_width(&m).as_str()),
            ("classic", "1x")
        );
        let listed: Vec<String> = ModEntry::all(&plain)
            .into_iter()
            .filter(is_listed_mod)
            .map(|m| m.name)
            .collect();
        assert_eq!(listed, ["Flash"]);
    }
}
