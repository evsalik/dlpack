//! A mod as it sits in the install list: the manifest's entry plus what the window adds to a copy of it.
use serde_json::Value;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ModEntry {
    pub file: String,
    pub name: String,
    pub description: String,
    pub default: bool,
    pub group: Option<String>,
    /// Path below pack\ of a variant file (voice volume, classic flash).
    pub src: Option<String>,
    pub voice_pct: Option<u32>,
    /// "classic" for the classic flash.
    pub flash_mode: Option<String>,
    /// "1x" or "2x": Thicker outlines at another width than the pack's own 1.5x.
    pub outline_width: Option<String>,
    /// The variant of a mod with `choiceVariants` this copy installs.
    pub option: Option<String>,
    /// "ground" or "all": the map mod is rewritten for this snow mode.
    pub snow_mode: Option<String>,
    /// Files left out of the map mod because Project Sol is on.
    pub sol_drop: Vec<String>,
    /// The manifest entry this came from (snowFiles, groundSnow, variants, flashVariants, fps, ...).
    pub raw: Value,
}

impl ModEntry {
    pub fn from_manifest(v: &Value) -> ModEntry {
        let s = |k: &str| v.get(k).and_then(Value::as_str).map(str::to_string);
        ModEntry {
            file: s("file").unwrap_or_default(),
            name: s("name").unwrap_or_default(),
            description: s("description").unwrap_or_default(),
            default: v.get("default").and_then(Value::as_bool).unwrap_or(false),
            group: s("group"),
            src: s("src"),
            raw: v.clone(),
            ..Default::default()
        }
    }

    pub fn all(manifest: &Value) -> Vec<ModEntry> {
        manifest
            .get("mods")
            .and_then(Value::as_array)
            .map(|a| a.iter().map(ModEntry::from_manifest).collect())
            .unwrap_or_default()
    }
}
