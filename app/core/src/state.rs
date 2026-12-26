//! What the window shows before anyone touches it, what it hands to the plan, and the marks it puts on mods
//! (Set-GamePath L5164, Get-UiState L5234, Initialize-PerfPills L5430, Set-DistPills L5498, Update-Tags L5639).
use crate::addons::SlotKind;
use crate::autoexec;
use crate::context::Context;
use crate::maps;
use crate::model::ModEntry;
use crate::plan::{Plan, State};
use crate::ps::{self, CiMap, CiSet, eq_ci, list, prop, str_of};
use crate::quality;
use crate::variants;
use serde_json::Value;
use std::path::Path;

/// The resolution control: keep the current one, one of the pack's presets, or the two boxes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResPick {
    Keep,
    Preset(usize),
    Custom,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SolOffer {
    Enabled,
    Disabled,
    #[default]
    Absent,
}

impl SolOffer {
    pub fn as_str(self) -> &'static str {
        match self {
            SolOffer::Enabled => "enabled",
            SolOffer::Disabled => "disabled",
            SolOffer::Absent => "absent",
        }
    }
}

/// Every control of the window, as it stands.
#[derive(Clone, Debug)]
pub struct Window {
    /// The mods of the mod list, in the order the window shows them.
    pub listed: Vec<ModEntry>,
    pub ticked: CiSet,
    /// "pakNN_dir.vpk" -> keep, for the player's own mods.
    pub keep_foreign: CiMap<bool>,
    /// "pakNN_dir.vpk" -> the name the log gives one of the player's own mods, where it has a better one.
    pub foreign_titles: CiMap<String>,
    pub rows: Vec<quality::Row>,
    /// Row id -> keep mine.
    pub keep_mine: CiMap<bool>,
    /// The pack's resolutions, as (width, height).
    pub res_presets: Vec<(String, String)>,
    /// The resolution on this PC now.
    pub current_res: Option<(String, String)>,
    pub res: ResPick,
    pub res_w: String,
    pub res_h: String,
    /// "keep", "pack" or "custom".
    pub ar_mode: String,
    pub ar_custom: String,
    pub pack_ar: Option<String>,
    pub user_ar: Option<String>,
    pub bind_on: bool,
    pub tp_mode: String,
    /// "rec", "keep", "off", or "own" with the number in `farz_own`.
    pub farz_mode: String,
    pub farz_own: Option<String>,
    pub mapext_mode: String,
    /// The player's own distance, when it differs from the pack's and can be kept.
    pub farz_keep: Option<String>,
    pub mapext_keep: Option<String>,
    pub voice_pct: u32,
    pub low_detail: bool,
    pub lighting: String,
    pub sol: SolOffer,
    pub sol_versions: Vec<String>,
    pub sol_version: Option<String>,
    pub sol_color: Option<String>,
    pub hideout_fix: bool,
    /// "none", "ground" or "all".
    pub snow_mode: String,
    /// "full", "classic", or another key of the manifest's `flashVariants`.
    pub flash_mode: String,
    /// Mod file -> the picked id, for mods with `choiceVariants`.
    pub options: CiMap<String>,
    /// Outline width: "1.5x" or a key of the manifest's `widthVariants`.
    pub outline_width: String,
    /// Not used any more (the enemy outline colour of 6.5.0-beta.6 is gone): always "stock" and ignored by the
    /// plan. Kept so that a window written for it still builds; to be removed with it.
    pub outline: String,
    /// Graphics control id -> the picked position (or "yours"); a control with nothing picked is not in it.
    pub quality: CiMap<String>,
    /// Controls that offer "yours".
    pub quality_yours: Vec<String>,
}

/// Get-ModGroups (L4775): the listed mods by the manifest's categories, the rest last.
pub fn listed_mods(manifest: &Value) -> Vec<ModEntry> {
    let mut ids: Vec<String> = Vec::new();
    for c in list(prop(manifest, "categories")) {
        let id = str_of(prop(c, "id"));
        if !id.is_empty() && !ids.iter().any(|x| eq_ci(x, &id)) {
            ids.push(id);
        }
    }
    let all: Vec<ModEntry> = ModEntry::all(manifest)
        .into_iter()
        .filter(variants::is_listed_mod)
        .collect();
    let group = |m: &ModEntry| {
        let cat = str_of(prop(&m.raw, "category"));
        if cat.is_empty() {
            ids.len()
        } else {
            ids.iter().position(|x| eq_ci(x, &cat)).unwrap_or(ids.len())
        }
    };
    let mut out = all;
    out.sort_by_key(group);
    out
}

fn distance(ctx: &Context, name: &str) -> Option<String> {
    let pack = ctx.pack_gi.get(name);
    let mine = ctx.user_gi.get(name)?;
    (!pack.is_some_and(|p| eq_ci(p, mine))).then(|| mine.clone())
}

impl Window {
    /// The starting state for this PC.
    pub fn new(ctx: &Context, manifest: &Value, pack_dir: &Path) -> Window {
        let listed = listed_mods(manifest);
        let mut ticked = CiSet::default();
        for m in listed.iter().filter(|m| m.default) {
            ticked.insert(&m.file, ());
        }

        let mut keep_foreign = CiMap::default();
        for g in ctx
            .scan
            .slots
            .iter()
            .filter(|g| matches!(g.kind, SlotKind::Foreign))
        {
            keep_foreign.insert(&g.name, g.default_keep);
        }

        let res_presets: Vec<(String, String)> = list(prop(manifest, "resolutionPresets"))
            .into_iter()
            .map(|p| (str_of(prop(p, "width")), str_of(prop(p, "height"))))
            .collect();
        let current_res = match (
            ctx.user_video_values.get("setting.defaultres"),
            ctx.user_video_values.get("setting.defaultresheight"),
        ) {
            (Some(w), Some(h)) => Some((w.to_string(), h.to_string())),
            _ => None,
        };
        let res = if current_res.is_some() {
            ResPick::Keep
        } else if !res_presets.is_empty() {
            ResPick::Preset(0)
        } else {
            ResPick::Custom
        };
        let (res_w, res_h) = current_res.clone().unwrap_or_default();

        let pack_ar = ctx.pack_gi.get("r_aspectratio").cloned();
        let user_ar = ctx.user_gi.get("r_aspectratio").cloned();
        let ar_custom = user_ar
            .clone()
            .or_else(|| pack_ar.clone().filter(|v| !v.is_empty()))
            .unwrap_or_default();
        let ar_mode = if user_ar.is_some() || !ctx.gameinfo_is_stock {
            "keep"
        } else {
            "pack"
        };

        let bind_line = str_of(prop(manifest, "bind").and_then(|b| prop(b, "line")));
        let bind_on = autoexec::has_line(ctx.user_autoexec.as_deref(), &bind_line);

        // where the pack never was, a file on one of its names is the player's own and says nothing of a choice
        let voice_pct = if ctx.first_install {
            100
        } else {
            variants::installed_voice_pct(&ctx.addons_dir, manifest, pack_dir)
        };

        let sol = maps::sol(manifest);
        let sol_versions = if sol.is_some() {
            maps::sol_version_ids(manifest)
        } else {
            Vec::new()
        };
        let mut version = ctx.maps.installed.clone().unwrap_or_default();
        if version.is_empty()
            && let Some(sol) = sol
        {
            version = str_of(prop(sol, "version"));
        }
        let sol_version = sol_versions.iter().find(|v| eq_ci(v, &version)).cloned();
        let map_state = maps::sol_context(&ctx.maps, &ctx.citadel, &ctx.addons_dir, manifest, &version).1;
        let colour = maps::installed_sol_color(map_state.as_ref(), manifest, pack_dir);
        let sol_color = maps::sol_colors(manifest)
            .iter()
            .map(|c| str_of(prop(c, "id")))
            .find(|id| eq_ci(id, &colour));
        let sol_ok = sol.is_some()
            && map_state
                .as_ref()
                .is_some_and(|s| s.installed || (s.available && s.valve_missing.is_empty()));
        let offer = match (sol.is_some(), sol_ok) {
            (false, _) => SolOffer::Absent,
            (true, true) => SolOffer::Enabled,
            (true, false) => SolOffer::Disabled,
        };
        let lighting = if sol_ok && map_state.as_ref().is_some_and(|s| s.found) {
            "sol"
        } else {
            "brighter"
        };

        let mut options = CiMap::default();
        for m in &listed {
            if !variants::variant_keys(m, "choiceVariants").is_empty() {
                let id = (!ctx.first_install)
                    .then(|| variants::installed_choice(&ctx.addons_dir, m, pack_dir))
                    .flatten()
                    .unwrap_or_else(|| variants::recommended_choice(m));
                options.insert(&m.file, id);
            }
        }

        let rows = quality::personal_rows(ctx, manifest);
        let mut keep_mine = CiMap::default();
        for r in &rows {
            keep_mine.insert(&r.id, r.keep_by_default);
        }

        let mut picks = CiMap::default();
        let mut quality_yours = Vec::new();
        for control in quality::controls(manifest) {
            let id = str_of(prop(control, "id"));
            let pick = quality::pick(Some(ctx), manifest, control);
            let offered = quality::positions(control)
                .iter()
                .any(|p| eq_ci(&str_of(prop(p, "id")), &pick.id));
            if eq_ci(&pick.id, "yours") {
                quality_yours.push(id.clone());
                picks.insert(&id, pick.id);
            } else if offered || pick.id.starts_with('=') {
                picks.insert(&id, pick.id);
            }
        }

        Window {
            listed,
            ticked,
            keep_foreign,
            foreign_titles: CiMap::default(),
            rows,
            keep_mine,
            res_presets,
            current_res,
            res,
            res_w,
            res_h,
            ar_mode: ar_mode.into(),
            ar_custom,
            pack_ar,
            user_ar,
            bind_on,
            tp_mode: "auto".into(),
            farz_mode: "rec".into(),
            farz_own: None,
            mapext_mode: "rec".into(),
            farz_keep: distance(ctx, "r_farz"),
            mapext_keep: distance(ctx, "r_mapextents"),
            voice_pct,
            low_detail: true,
            lighting: lighting.into(),
            sol: offer,
            sol_versions,
            sol_version,
            sol_color,
            hideout_fix: quality::hideout_fix_pick(Some(ctx)),
            snow_mode: if ctx.first_install {
                "ground".into()
            } else {
                variants::installed_snow_mode(&ctx.addons_dir, manifest, pack_dir, &ctx.pack_paths).into()
            },
            flash_mode: if ctx.first_install {
                variants::recommended_flash(manifest)
            } else {
                variants::installed_flash_mode(&ctx.addons_dir, manifest, pack_dir)
            },
            options,
            // a recorded width the pack has no file for reads as 1.5x
            outline_width: ps::lower_inv(&quality::width_pick(Some(ctx), manifest)),
            outline: "stock".into(),
            quality: picks,
            quality_yours,
        }
    }

    /// The ticked mods of the list, in list order.
    pub fn ticked_mods(&self) -> Vec<ModEntry> {
        self.listed
            .iter()
            .filter(|m| self.ticked.contains(&m.file))
            .cloned()
            .collect()
    }

    /// The resolution mode and the width and height that go with it.
    pub fn resolution(&self) -> (&'static str, String, String) {
        match self.res {
            ResPick::Keep => ("keep", self.res_w.clone(), self.res_h.clone()),
            ResPick::Preset(i) => match self.res_presets.get(i) {
                Some((w, h)) => ("preset", w.clone(), h.clone()),
                None => ("custom", self.res_w.clone(), self.res_h.clone()),
            },
            ResPick::Custom => ("custom", self.res_w.clone(), self.res_h.clone()),
        }
    }

    /// The flash choice can be changed only while its mod is ticked.
    pub fn flash_enabled(&self, manifest: &Value) -> bool {
        variants::flash_mod(manifest).is_some_and(|f| self.ticked.contains(&f.file))
    }

    /// The outline width can be changed only while its mod is ticked.
    pub fn width_enabled(&self, manifest: &Value) -> bool {
        variants::width_mod(manifest).is_some_and(|m| self.ticked.contains(&m.file))
    }

    /// What Get-UiState hands to the plan.
    pub fn state(&self, manifest: &Value) -> Result<State, String> {
        let choices = variants::ModChoices {
            voice_pct: self.voice_pct,
            low_detail: self.low_detail,
            lighting: &self.lighting,
            snow_mode: &self.snow_mode,
            flash_mode: &self.flash_mode,
            options: &self.options,
        };
        let (res_mode, res_w, res_h) = self.resolution();
        Ok(State {
            mods: variants::compose_mods(manifest, &self.ticked_mods(), &choices)?,
            keep_foreign: self.keep_foreign.clone(),
            foreign_titles: self.foreign_titles.clone(),
            res_mode: res_mode.into(),
            res_w,
            res_h,
            ar_mode: self.ar_mode.clone(),
            ar_custom: self.ar_custom.clone(),
            keep_mine: self.keep_mine.clone(),
            bind_on: self.bind_on,
            tp_mode: self.tp_mode.clone(),
            farz_mode: self.farz_mode.clone(),
            farz_own: self.farz_own.clone(),
            mapext_mode: self.mapext_mode.clone(),
            lighting: self.lighting.clone(),
            sol_version: self.sol_version.clone(),
            sol_color: self.sol_color.clone().unwrap_or_else(|| "today".into()),
            quality: self.quality.clone(),
            hideout_fix: self.hideout_fix,
            outline_width: self.outline_width.clone(),
        })
    }
}

/// A short mark on a mod row, with the sentence behind it.
#[derive(Clone, Debug, PartialEq)]
pub struct Tag {
    pub text: String,
    pub tip: String,
}

/// The line under one of the player's own mods.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ForeignNote {
    pub shown: bool,
    pub text: String,
    pub tip: String,
}

#[derive(Clone, Debug, Default)]
pub struct Tags {
    /// Mod file -> its marks: outdated, overlap, optional. Only mods that have one.
    pub mods: Vec<(String, Vec<Tag>)>,
    /// One entry for each of the player's mods.
    pub foreign: Vec<(String, ForeignNote)>,
}

/// Get-Count (L1100): "1 file", "3 files".
fn count(n: usize, what: &str) -> String {
    format!("{n} {what}{}", if n == 1 { "" } else { "s" })
}

pub fn tags(ctx: &Context, window: &Window, plan: &Plan) -> Tags {
    let foreign = &plan.addons.foreign;
    let mut out = Tags::default();
    for m in &window.listed {
        let mut marks = Vec::new();
        if let Some(n) = ctx.stale.get(&m.file) {
            marks.push(Tag {
                text: "outdated".into(),
                tip: format!("Deadlock has updated {n} of the game files this mod changes since the mod was made. The mod still works; those {n} file(s) show their older version until the mod's author updates it."),
            });
        }
        let clashes: Vec<_> = foreign
            .iter()
            .filter(|f| f.keep)
            .flat_map(|f| {
                f.conflicts
                    .iter()
                    .filter(|c| eq_ci(&c.file, &m.file))
                    .map(move |c| (f, c))
            })
            .collect();
        if !clashes.is_empty() {
            let tip = clashes
                .iter()
                .map(|(f, c)| {
                    let who = if c.yours_wins {
                        "your version is shown there (yours loads first)"
                    } else {
                        "this mod's version is shown there (it loads first); the rest of yours shows as normal"
                    };
                    format!("Your pak{:02} ({}) changes {} this mod also changes: {who}.", f.new_slot, f.label, count(c.count, "game file"))
                })
                .collect::<Vec<_>>()
                .join("\n");
            let text = match clashes.as_slice() {
                [(f, c)] if c.yours_wins => format!("your pak{:02} on top", f.new_slot),
                [(f, _)] => format!("over your pak{:02}", f.new_slot),
                _ => format!("shared with {} of yours", clashes.len()),
            };
            marks.push(Tag { text, tip });
        }
        if !window.ticked.contains(&m.file) && !m.default {
            marks.push(Tag {
                text: "optional".into(),
                tip: "Off by default.".into(),
            });
        }
        if !marks.is_empty() {
            out.mods.push((m.file.clone(), marks));
        }
    }
    for f in foreign {
        if !window.keep_foreign.contains(&f.name) {
            continue;
        }
        let note = if !f.keep {
            ForeignNote {
                shown: true,
                text: "Will be moved to the backup (not loaded).".into(),
                tip: String::new(),
            }
        } else {
            let mut lines = Vec::new();
            let mut full = Vec::new();
            if f.new_slot != f.slot {
                let renamed = format!(
                    "Renamed pak{:02} \u{2192} pak{:02} (the pack uses {:02}). It keeps loading.",
                    f.slot, f.new_slot, f.slot
                );
                lines.push(renamed.clone());
                full.push(renamed);
            }
            for c in &f.conflicts {
                if c.yours_wins {
                    lines.push(format!(
                        "Yours shows on {} shared with {}.",
                        count(c.count, "file"),
                        c.name
                    ));
                    full.push(format!(
                        "Shares {} with {}: your version shows there (yours loads first).",
                        count(c.count, "file"),
                        c.name
                    ));
                } else {
                    lines.push(format!("{} shows on {}.", c.name, count(c.count, "shared file")));
                    full.push(format!("Shares {} with {}: the pack's version shows there (pack mods load first). The rest of yours shows as normal.", count(c.count, "file"), c.name));
                }
            }
            ForeignNote {
                shown: !lines.is_empty(),
                text: lines.join("\n"),
                tip: full.join("\n"),
            }
        };
        out.foreign.push((f.name.clone(), note));
    }
    out
}
