//! Get-Plan (L2974-3533): turns the choices into the exact files to write, with the texts the window shows.
use crate::addons::{self, AddonPlan};
use crate::autoexec;
use crate::context::{Carry, Context};
use crate::env::Env;
use crate::exact;
use crate::gameinfo;
use crate::maps::{self, MapAction, MapClass, MapPlan};
use crate::model::ModEntry;
use crate::ps::{self, CiMap, eq_ci, list, long_of, prop, str_of, truthy};
use crate::quality;
use crate::variants;
use crate::video::{self, Values};
use regex_lite::Regex;
use serde_json::Value;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

/// The choices, as the window hands them to Get-Plan.
#[derive(Debug, Clone, Default)]
pub struct State {
    pub mods: Vec<ModEntry>,
    /// "pakNN_dir.vpk" -> keep.
    pub keep_foreign: CiMap<bool>,
    /// "pakNN_dir.vpk" -> the name the log gives a mod of the player's own, instead of its description.
    pub foreign_titles: CiMap<String>,
    /// "keep", "preset" or "custom".
    pub res_mode: String,
    pub res_w: String,
    pub res_h: String,
    /// "keep", "pack" or "custom".
    pub ar_mode: String,
    pub ar_custom: String,
    /// Row id -> keep mine.
    pub keep_mine: CiMap<bool>,
    pub bind_on: bool,
    /// Hero icons on the minimap: "game" (nothing is written), "small" or "large".
    pub icons: String,
    pub tp_mode: String,
    pub farz_mode: String,
    pub farz_own: Option<String>,
    pub mapext_mode: String,
    pub lighting: String,
    pub sol_color: String,
    pub quality: CiMap<String>,
    pub hideout_fix: bool,
    /// "1x", "1.5x" or "2x"; empty counts as 1.5x.
    pub outline_width: String,
}

pub struct Plan {
    pub errors: Vec<String>,
    pub notes: Vec<String>,
    pub review: Vec<String>,
    pub summary: Vec<String>,
    pub status: String,
    pub gameinfo: String,
    pub video: String,
    pub autoexec: String,
    pub video_targets: Vec<PathBuf>,
    pub mods: Vec<ModEntry>,
    pub addons: AddonPlan,
    pub map: MapPlan,
    pub lighting: String,
    pub low_detail: bool,
    pub carry: Vec<Carry>,
    pub refresh_text: String,
    pub voice_text: String,
    pub snow_text: String,
    pub flash_text: String,
    pub light_text: String,
    /// Graphics picks by control id, for the install record.
    pub graphics: CiMap<String>,
    pub hideout_fix: bool,
    /// "1x", "1.5x" or "2x", for the install record.
    pub outline_width: String,
    /// What the log of the install says before it begins.
    pub log: Vec<String>,
}

/// .NET Framework's "N1"/"N2": 15 significant digits first, then round half away from zero.
pub fn fixed(value: f64, decimals: usize) -> String {
    let fifteen: f64 = format!("{value:.14e}").parse().unwrap_or(value);
    let p = 10f64.powi(decimals as i32);
    let scaled: f64 = format!("{:.14e}", fifteen * p).parse().unwrap_or(fifteen * p);
    format!("{:.*}", decimals, scaled.round() / p)
}

const GB: f64 = 1_073_741_824.0;

fn gb(bytes: Option<&Value>, decimals: usize) -> String {
    fixed(long_of(bytes).unwrap_or(0) as f64 / GB, decimals)
}

fn strings(v: &Value, key: &str) -> Vec<String> {
    list(prop(v, key)).into_iter().map(|x| str_of(Some(x))).collect()
}

fn leaf_exists(p: &Path) -> bool {
    p.is_file()
}

/// Get-ChangedLineCount (L2964).
fn changed_lines(old: Option<&str>, new: &str) -> Option<usize> {
    let old = old.filter(|t| !t.is_empty())?;
    let have: HashSet<String> = ps::split_lines(old)
        .iter()
        .map(|l| ps::fold(ps::trim(l)))
        .collect();
    Some(
        ps::split_lines(new)
            .iter()
            .filter(|l| !have.contains(&ps::fold(ps::trim(l))))
            .count(),
    )
}

static NUMBER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\d+(\.\d+)?\n?$").expect("regex"));
static SIZE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\d{3,5}\n?$").expect("regex"));
static VOICE_LINE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^\s*snd_gamevoicevolume(\s|$)").expect("regex"));
static DIST_LINE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(\S+)\s+(.*)$").expect("regex"));

pub fn build(ctx: &Context, manifest: &Value, state: &State, env: &Env) -> Plan {
    let pack_dir = env.pack_dir.as_path();
    let mut errors: Vec<String> = Vec::new();
    let mut notes: Vec<String> = Vec::new();
    let mut review: Vec<String> = Vec::new();
    let mut log: Vec<String> = Vec::new();
    for f in ["gameinfo.gi", "video.txt", "autoexec.cfg"] {
        if !leaf_exists(&pack_dir.join(f)) {
            errors.push(format!("pack\\{f} is missing from the bundle."));
        }
    }
    let rows = quality::personal_rows(ctx, manifest);

    review.push("GAME FOLDER".into());
    review.push(format!("  {}", ps::show(&ctx.game_path)));
    review.push(String::new());

    // ---- addons and the map card ----
    let mut mods = state.mods.clone();
    let snow_mod = variants::snow_mod(manifest);
    let light_mod = maps::lighting_mod(manifest);
    let has = |mods: &[ModEntry], m: &Option<ModEntry>| {
        m.as_ref()
            .is_some_and(|x| mods.iter().any(|y| eq_ci(&y.file, &x.file)))
    };
    let low_on = has(&mods, &snow_mod);
    let mut lighting = state.lighting.clone();
    if lighting.is_empty() {
        lighting = if has(&mods, &light_mod) {
            "brighter"
        } else {
            "game"
        }
        .into();
    }
    if !eq_ci(&lighting, "brighter")
        && let Some(l) = &light_mod
    {
        mods.retain(|m| !eq_ci(&m.file, &l.file));
    }
    let sol_picked = eq_ci(&lighting, "sol");
    // Sol goes in in the pack's one release; maps that come out are known by the release that is there
    let sol_ver = if sol_picked {
        String::new()
    } else {
        ctx.maps.installed.clone().unwrap_or_default()
    };
    let (sol_manifest, map_state) =
        maps::sol_context(&ctx.maps, &ctx.citadel, &ctx.addons_dir, manifest, &sol_ver);
    let color = if sol_picked && !state.sol_color.is_empty() {
        state.sol_color.as_str()
    } else {
        "today"
    };
    let map = maps::map_plan(
        map_state.as_ref(),
        &sol_manifest,
        pack_dir,
        &env.sol_cache_dirs,
        &lighting,
        low_on,
        color,
    );
    let shared: Vec<String> = map
        .sol
        .as_ref()
        .map(|s| strings(s, "sharedFiles"))
        .unwrap_or_default();
    let mut sol_drop_on = false;
    if sol_picked
        && !shared.is_empty()
        && let (Some(sm), Some(sol)) = (&snow_mod, &map.sol)
    {
        for m in &mut mods {
            if eq_ci(&m.file, &sm.file) && m.sol_drop.is_empty() {
                *m = variants::sol_drop_copy(m, sol);
                sol_drop_on = true;
            }
        }
    }
    // Outline width: a variant of the Thicker outlines mod's file.
    let width = if state.outline_width.is_empty() {
        "1.5x".to_string()
    } else {
        state.outline_width.clone()
    };
    let width_mod = variants::width_mod(manifest);
    if !eq_ci(&width, "1.5x")
        && let Some(wm) = &width_mod
    {
        for m in mods.iter_mut().filter(|m| eq_ci(&m.file, &wm.file)) {
            if !eq_ci(variants::width(m), &width) {
                match variants::width_copy(m, &width) {
                    Ok(copy) => *m = copy,
                    Err(e) => errors.push(e),
                }
            }
        }
    }
    errors.extend(map.errors.iter().cloned());
    notes.extend(map.notes.iter().cloned());

    for m in &mods {
        if !leaf_exists(&variants::mod_source(m, pack_dir)) {
            errors.push(format!("pack\\addons\\{} is missing from the bundle.", m.file));
        }
    }
    let ap = addons::plan_addons(
        &ctx.scan,
        manifest,
        &mods,
        &state.keep_foreign,
        &ctx.addons_dir,
        &ctx.pack_paths,
    );
    errors.extend(ap.errors.iter().cloned());
    errors.extend(
        ctx.unreadable
            .iter()
            .map(|e| format!("Could not read your settings. {e}")),
    );
    if let Some(e) = &ctx.scan_error {
        errors.push(format!("Could not read the addons folder: {e}"));
    }

    review.push("ADDONS".into());
    if !mods.is_empty() {
        review.push(format!("  Install {} of the pack's mods:", mods.len()));
        for m in &mods {
            let flag = ctx.stale.get(&m.file).map_or(String::new(), |n| format!("   (partly outdated: Deadlock has updated {n} of the game files it changes since it was made)"));
            review.push(format!("    {:<15} {}{}", m.file, m.name, flag));
        }
    } else {
        review.push("  Install none of the pack's mods.".into());
    }
    if !ap.pack_copies.is_empty() {
        review.push(format!(
            "  Pack mods already there ({}), backed up first:",
            ap.pack_copies.len()
        ));
        for c in &ap.pack_copies {
            review.push(format!("    {:<15} {}: {}", c.name, c.mod_name, c.what));
        }
    }
    if !ap.foreign.is_empty() {
        review.push(format!("  Your own mods ({}):", ap.foreign.len()));
        for f in &ap.foreign {
            let what = if !f.keep {
                "removed (backed up)".to_string()
            } else if f.new_slot != f.slot {
                format!(
                    "kept, renamed to pak{:02}_dir.vpk because the pack uses its number (original backed up)",
                    f.new_slot
                )
            } else {
                "kept".to_string()
            };
            let title = state.foreign_titles.get(&f.name).unwrap_or(&f.label);
            review.push(format!("    {:<15} {title}: {}", f.name, what));
            if f.keep {
                for c in &f.conflicts {
                    let who = if c.yours_wins {
                        "yours wins".to_string()
                    } else {
                        format!("{} wins", c.name)
                    };
                    review.push(format!(
                        "                    shares {} game file(s) with {}: {} (lower number loads first)",
                        c.count, c.name, who
                    ));
                }
            }
        }
    }
    let others: Vec<&String> = ap
        .others
        .iter()
        .filter(|o| !((map.picked || map.changes) && eq_ci(o, "maps")))
        .collect();
    if !others.is_empty() {
        review.push(format!(
            "  Left as they are: {}",
            others.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", ")
        ));
    }
    review.push(String::new());

    // ---- gameinfo.gi ----
    let mut gi_set: CiMap<String> = CiMap::new();
    let mut comment: Vec<String> = Vec::new();
    let pack_ar = ctx.pack_gi.get("r_aspectratio").cloned().unwrap_or_default();
    let user_ar = ctx.user_gi.get("r_aspectratio").cloned();
    let was_ar = user_ar.clone().unwrap_or_else(|| "not set".into());
    let mut ar_text = String::new();
    if eq_ci(&state.ar_mode, "keep") {
        if let Some(v) = &user_ar {
            gi_set.insert("r_aspectratio", v.clone());
            ar_text = format!("{v}  (kept; pack: {pack_ar})");
        } else {
            comment.push("r_aspectratio".into());
            ar_text = format!("not set, game default  (kept; pack: {pack_ar})");
        }
    } else if eq_ci(&state.ar_mode, "custom") {
        let custom = ps::trim(&state.ar_custom).replace(',', ".");
        if !NUMBER.is_match(&custom) {
            errors.push("r_aspectratio: the custom value must be a number, for example 2.15.".into());
        } else {
            ar_text = format!("{custom}  (custom; was: {was_ar})");
            gi_set.insert("r_aspectratio", custom);
        }
    } else {
        ar_text = format!("{pack_ar}  (pack; was: {was_ar})");
    }
    // A player's own "Camera FOV" stays: without it the game takes its widest, and the same field of view looks wider.
    let camera_fov = ctx
        .user_gi
        .get(gameinfo::CAMERA_FOV)
        .filter(|v| NUMBER.is_match(v));
    let mut pack_gameinfo = ctx.pack_gameinfo.clone();
    if let Some(v) = camera_fov {
        pack_gameinfo = gameinfo::with_line(&pack_gameinfo, "r_aspectratio", gameinfo::CAMERA_FOV, v);
        gi_set.insert(gameinfo::CAMERA_FOV, v.clone());
    }

    let keep_row = |row: &quality::Row| {
        state
            .keep_mine
            .get(&row.id)
            .copied()
            .unwrap_or(row.keep_by_default)
    };
    let mut setting_lines: Vec<String> = Vec::new();
    for row in &rows {
        let keep = keep_row(row);
        if row.file == "gameinfo.gi" && keep {
            gi_set.insert(row.name.clone(), row.mine.clone());
        }
        setting_lines.push(if keep {
            format!(
                "  {:<12} {:<40} keep yours: {}   (pack: {})",
                row.file, row.name, row.mine, row.pack
            )
        } else {
            format!(
                "  {:<12} {:<40} use pack:   {}   (yours: {})",
                row.file, row.name, row.pack, row.mine
            )
        });
    }

    // thread_pool_option: Auto follows this PC's processor.
    let mut cpu_text: Option<String> = None;
    let tp_mode = if state.tp_mode.is_empty() {
        "auto".to_string()
    } else {
        state.tp_mode.clone()
    };
    let tp_auto = eq_ci(&tp_mode, "auto");
    if let Some(pack_tp) = &ctx.pack_thread_pool {
        if !tp_auto {
            if !["-1", "0", "4"].contains(&tp_mode.as_str()) {
                errors.push("thread_pool_option must be -1, 0 or 4.".into());
            } else {
                gi_set.insert("thread_pool_option", tp_mode.clone());
                cpu_text = Some(format!("{tp_mode}  (picked by you; pack: {pack_tp})"));
            }
        } else if let (Some(tp), Some(cpu)) = (&ctx.thread_pool, &ctx.cpu) {
            gi_set.insert("thread_pool_option", tp.value.to_string());
            cpu_text = Some(format!(
                "{}  (auto, {}: {}; pack: {pack_tp})",
                tp.value, tp.reason, cpu.name
            ));
        } else {
            cpu_text = Some(format!(
                "{pack_tp}  (pack's value; Windows did not say which processor this PC has)"
            ));
            notes.push(format!("Could not read this PC's processor, so thread_pool_option stays at the pack's {pack_tp}. Pick one under Performance if you know better."));
        }
    }

    // PGIVersion is Valve's version stamp: the player's own is the newer one or the same.
    let pgi = "GameInfo/PGIVersion";
    if let (Some(mine), Some(pack)) = (ctx.user_gi.get(pgi), ctx.pack_gi.get(pgi)) {
        gi_set.insert(pgi, mine.clone());
        if !ps::same_value(mine, pack) {
            setting_lines.push(format!(
                "  {:<12} {:<40} keep yours: {}   (pack: {})",
                "gameinfo.gi", "PGIVersion", mine, pack
            ));
        }
    }

    // Far Z and map extents: recommended, the player's own, the game's default, or for Far Z an exact number.
    let mut dist_lines: Vec<String> = Vec::new();
    for (name, mode) in [("r_farz", &state.farz_mode), ("r_mapextents", &state.mapext_mode)] {
        let Some(pack_v) = ctx.pack_gi.get(name) else {
            continue;
        };
        let user_v = ctx.user_gi.get(name);
        let was = user_v.map_or("not set", String::as_str);
        // checked against the pack's stretch once more: a pick can be from before the pack changed
        let own =
            (name == "r_farz" && eq_ci(mode, "own")).then(|| state.farz_own.as_deref().unwrap_or_default());
        let number = own.and_then(|n| exact::of(manifest, "farz")?.picked(&format!("={n}")));
        if let (Some(n), None) = (own, number) {
            log.push(format!(
                "farz: {n} is not on the pack's stretch, so the recommended {pack_v} is written."
            ));
        }
        if let Some(n) = number {
            let n = exact::text(n);
            dist_lines.push(format!(
                "  {name:<14} {n}  (your exact value; recommended: {pack_v}; was: {was})"
            ));
            gi_set.insert(name, n);
        } else if eq_ci(mode, "keep") {
            if let Some(v) = user_v {
                gi_set.insert(name, v.clone());
                dist_lines.push(format!("  {name:<14} {v}  (yours kept; recommended: {pack_v})"));
            } else {
                comment.push(name.into());
                dist_lines.push(format!(
                    "  {name:<14} game default  (yours kept; recommended: {pack_v})"
                ));
            }
        } else if eq_ci(mode, "off") {
            comment.push(name.into());
            dist_lines.push(format!(
                "  {name:<14} game default, line switched off  (recommended: {pack_v}; was: {was})"
            ));
        } else {
            dist_lines.push(format!("  {name:<14} {pack_v}  (recommended; was: {was})"));
        }
    }

    // The Graphics card's gameinfo.gi part; a line that already has the value stays as the pack wrote it.
    let mut gfx = quality::writes(ctx, manifest, &state.quality);
    for (name, v) in gfx.set.iter() {
        if ctx.pack_gi.get(name).is_some_and(|p| ps::same_value(p, v)) {
            continue;
        }
        gi_set.insert(name, v.clone());
    }
    comment.extend(gfx.off.iter().cloned());
    log.append(&mut gfx.log);
    // a line the pack's file doesn't have goes in only with a value that needs it, so the next install leaves it out
    for (after, name, value) in &gfx.new_lines {
        pack_gameinfo = gameinfo::with_line(&pack_gameinfo, after, name, value);
    }

    // Hideout fix: some lines switched off here and in autoexec.cfg, some video.txt values set.
    let hideout = if state.hideout_fix {
        prop(manifest, "hideoutFix").filter(|h| truthy(Some(h)))
    } else {
        None
    };
    if let Some(h) = hideout {
        comment.extend(strings(h, "gameinfoOff"));
        for name in strings(h, "autoexecOff") {
            gfx.auto.insert(name, None);
        }
    }

    let set: Vec<(String, String)> = gi_set.iter().map(|(k, v)| (k.to_string(), v.clone())).collect();
    let (gi_text, missing) = gameinfo::merge(&pack_gameinfo, &set, &comment);
    for m in missing.iter().filter(|m| !m.is_empty()) {
        notes.push(format!(
            "gameinfo.gi: the pack file has no line for {m}, so that value was not carried over."
        ));
    }
    if let Some(e) = &ctx.stale_error {
        notes.push(format!(
            "Could not check whether the mods are older than your game: {e}"
        ));
    }
    if ctx.user_gameinfo.is_none() {
        notes
            .push("No gameinfo.gi was found to read your settings from, so the pack values are used.".into());
    } else if ctx.gameinfo_is_stock {
        notes.push("Your gameinfo.gi is the game's own file (it does not load addons yet), so its values start switched to the pack's. Switch any of them back under Your settings.".into());
    }

    // ---- video.txt ----
    let mut video_set = Values::default();
    let mut video_remove: Vec<String> = Vec::new();
    let user_video = &ctx.user_video_values;
    let has_video = ctx.user_video.is_some();
    let always = strings(manifest, "videoAlwaysKept");
    for key in &always {
        if ctx.card_mismatch
            && ["VendorID", "DeviceID", "setting.knowndevice"]
                .iter()
                .any(|k| eq_ci(k, key))
        {
            video_remove.push(key.clone());
            continue;
        }
        match user_video.get(key) {
            Some(v) if has_video => video_set.set(key.clone(), v),
            _ if !eq_ci(key, "Version") => video_remove.push(key.clone()),
            _ => {}
        }
    }
    if ctx.card_mismatch {
        notes.push(format!(
            "Your video.txt names a graphics card that is not in this PC (VendorID {}, DeviceID {}). Those lines are left out so the game detects your card on first start. Your other settings in it are still used.",
            user_video.get("VendorID").unwrap_or_default(),
            user_video.get("DeviceID").unwrap_or_default()
        ));
    }
    if has_video {
        for key in ["setting.refreshrate_numerator", "setting.refreshrate_denominator"] {
            if let Some(v) = user_video.get(key) {
                video_set.set(key, v);
            }
        }
    } else {
        notes.push("No video.txt from this PC was found. The graphics card lines are left out so the game detects your hardware on first start.".into());
    }

    let current = match (
        has_video,
        user_video.get("setting.defaultres"),
        user_video.get("setting.defaultresheight"),
    ) {
        (true, Some(w), Some(h)) => Some((w.to_string(), h.to_string())),
        _ => None,
    };
    let mut res_text = String::new();
    if eq_ci(&state.res_mode, "keep") {
        match &current {
            Some((w, h)) => {
                video_set.set("setting.defaultres", w.clone());
                video_set.set("setting.defaultresheight", h.clone());
                res_text = format!("{w} x {h}  (kept)");
            }
            None => errors.push(
                "Resolution: there is no current resolution to keep. Pick one of the other options.".into(),
            ),
        }
    } else {
        let (w, h) = (ps::trim(&state.res_w), ps::trim(&state.res_h));
        if !SIZE.is_match(w) || !SIZE.is_match(h) {
            errors.push(
                "Resolution: width and height must be whole numbers, for example 1920 and 1080.".into(),
            );
        } else {
            video_set.set("setting.defaultres", w);
            video_set.set("setting.defaultresheight", h);
            let was = current
                .as_ref()
                .map_or_else(|| "unknown".to_string(), |(w, h)| format!("{w} x {h}"));
            res_text = format!("{w} x {h}  (was: {was})");
        }
    }
    for row in rows.iter().filter(|r| r.file == "video.txt") {
        if keep_row(row) {
            video_set.set(row.name.clone(), row.mine.clone());
        }
    }
    for (name, v) in gfx.video.iter() {
        video_set.set(name, v);
    }
    let mut hideout_video: Vec<String> = Vec::new();
    if let Some(o) = hideout.and_then(|h| prop(h, "video")).and_then(Value::as_object) {
        for (name, v) in o {
            let v = str_of(Some(v));
            hideout_video.push(format!("{name} {v}"));
            video_set.set(name.clone(), v);
        }
    }
    let mut sol_video: Vec<String> = Vec::new();
    if sol_picked
        && let Some(o) = map
            .sol
            .as_ref()
            .and_then(|s| prop(s, "videoSet"))
            .and_then(Value::as_object)
    {
        // Sol bakes only Valve's baked lights, so the live ones are switched on with it.
        for (name, v) in o {
            let v = str_of(Some(v));
            sol_video.push(format!("{name} {v}"));
            video_set.set(name.clone(), v);
        }
    }
    let video_text = video::merge(&ctx.pack_video, &video_set, &video_remove);
    let mut video_targets = vec![ctx.video_path.clone()];
    video_targets.extend(ctx.userdata_videos.iter().cloned());

    let mut refresh_text = "not set in your file (the game decides)".to_string();
    if has_video && let Some(num) = user_video.get("setting.refreshrate_numerator") {
        let den = user_video.get("setting.refreshrate_denominator").unwrap_or("1");
        refresh_text = format!("{num} / {den}  (kept)");
    }

    review.push("DISPLAY".into());
    if let Some(src) = &ctx.user_video_source {
        review.push(format!("  Read from        {}", ps::show(src)));
    }
    review.push(format!("  Resolution       {res_text}"));
    review.push(format!("  Refresh rate     {refresh_text}"));
    review.push(format!("  r_aspectratio    {ar_text}"));
    if let Some(v) = camera_fov {
        review.push(format!("  Camera FOV       {v}  (yours, kept)"));
    }
    if has_video {
        let kept: Vec<String> = always
            .iter()
            .filter_map(|k| user_video.get(k).map(|v| format!("{k} = {v}")))
            .collect();
        if !kept.is_empty() {
            review.push(format!("  Always kept      {}", kept.join(", ")));
        }
    }
    review.push(format!(
        "  video.txt is written to {} place(s):",
        video_targets.len()
    ));
    for t in &video_targets {
        review.push(format!("    {}", ps::show(t)));
    }
    review.push(String::new());

    review.push("PERFORMANCE  (gameinfo.gi)".into());
    if let Some(t) = &cpu_text {
        review.push(format!("  thread_pool_option  {t}"));
    }
    review.extend(dist_lines.iter().cloned());
    review.push(String::new());

    let preset = quality::preset(manifest, &gfx.picks).map(|p| quality::text(p, "name"));
    let mut gfx_text = None;
    if !gfx.picks.is_empty() {
        gfx_text = Some(preset.clone().unwrap_or_else(|| gfx.short.join(", ")));
        review.push(format!(
            "GRAPHICS  ({})",
            preset.as_deref().unwrap_or("your own mix")
        ));
        review.extend(gfx.review.iter().cloned());
        review.push(String::new());
    }

    review.push("YOUR SETTINGS".into());
    if !setting_lines.is_empty() {
        review.extend(setting_lines);
    } else {
        review.push("  Nothing of yours differs from the pack.".into());
    }
    review.push(String::new());

    // ---- autoexec.cfg ----
    let bind_line = prop(manifest, "bind")
        .map(|b| str_of(prop(b, "line")))
        .unwrap_or_default();
    let voice_pct = mods.iter().filter_map(|m| m.voice_pct).next_back().unwrap_or(100);
    let user_auto = ctx.user_autoexec.as_ref().map(|t| {
        if t.is_empty() {
            return String::new();
        }
        ps::split_lines(t)
            .into_iter()
            .filter(|l| !VOICE_LINE.is_match(l))
            .collect::<Vec<_>>()
            .join("\r\n")
    });
    let pack_auto = quality::set_cfg_values(&ctx.pack_autoexec, &gfx.auto);
    let voice_text = if voice_pct < 100 {
        format!("{voice_pct}%  (voice lines mod, pak28)")
    } else {
        "100%  (Valve's own volumes)".to_string()
    };
    let find = |file: &str| mods.iter().find(|m| eq_ci(&m.file, file));
    let snow_text = snow_mod.as_ref().map(|sm| match find(&sm.file) {
        None => format!("the game's own  ({} not installed)", sm.name),
        Some(m) if eq_ci(variants::snow_mode(m), "all") => {
            "ground + falling  (plain ground snow, the game's falling snow)".to_string()
        }
        Some(m) if eq_ci(variants::snow_mode(m), "ground") => {
            "ground  (plain ground snow, no falling snow)".to_string()
        }
        Some(_) => format!("off  ({} hides all snow, for FPS)", sm.name),
    });
    let flash_text = variants::flash_mod(manifest).map(|fm| match find(&fm.file) {
        None => format!("not installed  ({} is not ticked)", fm.name),
        Some(m) if eq_ci(variants::flash_mode(m), "classic") => {
            "classic  (the game's orange burst at the hit spot, half size)".to_string()
        }
        Some(m) if !eq_ci(variants::flash_mode(m), "full") => variants::flash_mode(m).to_string(),
        Some(_) => "full body  (yellow flash on the whole enemy for 0.3 s)".to_string(),
    });
    let auto = autoexec::merge(
        &pack_auto,
        user_auto.as_deref(),
        state.bind_on,
        &bind_line,
        &state.icons,
    );
    let icons_text = match state.icons.as_str() {
        "small" => Some("smaller"),
        "large" => Some("larger"),
        _ => None,
    };
    review.push("AUTOEXEC".into());
    review.push(if state.bind_on {
        format!("  Bind added:  {bind_line}")
    } else {
        "  Mouse wheel bind not added.".to_string()
    });
    if let Some(size) = icons_text {
        review.push(format!(
            "  Hero icons on the minimap: {size}. Lines of your own for their size are commented out."
        ));
    }
    for r in auto.replaced.iter().filter(|r| !r.is_empty()) {
        review.push(format!(
            "  Your line is commented out so the pack bind works:  {r}"
        ));
    }
    review.push(format!(
        "  {} line(s) of your own are kept below the pack block.",
        auto.own_count
    ));
    review.push(String::new());

    // ---- keybinds and settings carried over ----
    let carry = ctx.carry.clone();
    if !carry.is_empty() || ctx.settings_in_game_folder {
        review.push("KEYBINDS AND SETTINGS".into());
        review.push("  The game keeps them in your Steam folder, as with Valve's own gameinfo.gi.".into());
        if !carry.is_empty() {
            review.push("  These files in game\\citadel\\cfg are newer than your Steam folder's copies, so they are copied there".into());
            review.push("  and your keybinds and settings stay as they are now:".into());
            for c in &carry {
                review.push(format!("    {}  ->  {}", c.name, ps::show(&c.target)));
            }
        } else {
            review.push("  Your Steam folder already has the newest copies, nothing to copy.".into());
        }
        review.push(String::new());
    }

    // ---- map card ----
    let sol_name = map
        .sol
        .as_ref()
        .map(|s| str_of(prop(s, "version")))
        .unwrap_or_default();
    let color_path = map
        .color
        .as_ref()
        .filter(|c| c.path.is_some())
        .map(|c| c.name.clone());
    let mut light_text = format!(
        "Brighter  (CompLock's lighting mod, {})",
        light_mod.as_ref().map_or("", |l| l.file.as_str())
    );
    if eq_ci(&lighting, "game") {
        light_text = "the game's own".into();
    }
    if sol_picked {
        light_text = format!("Project Sol {sol_name}, daytime Midtown and Hideout (by Mesh82023)");
        if !sol_video.is_empty() {
            light_text += ", with the game's live lights on";
        }
        if map.download && map.cached.is_some() {
            light_text += ", from the saved download (no download needed)";
        } else if map.download {
            light_text += &format!(
                ", downloaded from GitHub when you click Install ({} GB, kept for next time)",
                gb(map.sol.as_ref().and_then(|s| prop(s, "zipBytes")), 2)
            );
        }
    }
    let low_text = if low_on {
        "on"
    } else {
        "off  (the game's own textures)"
    };
    review.push("MAP".into());
    review.push(format!("  Low detail map   {low_text}"));
    if let Some(t) = &snow_text {
        review.push(format!("  Snow             {t}"));
    }
    review.push(format!("  Lighting         {light_text}"));
    if sol_picked {
        let c = color_path.as_ref().map_or_else(
            || "Sol's own".to_string(),
            |n| format!("{n}  (the pack's version of Sol's post-processing file)"),
        );
        review.push(format!("  Sol colours      {c}"));
    }
    if let Some(h) = hideout {
        review.push(format!(
            "  Hideout fix      on  (gameinfo.gi: {} lines switched off, autoexec.cfg: {}; no FPS difference seen on one PC)",
            strings(h, "gameinfoOff").len(),
            strings(h, "autoexecOff").len()
        ));
        review.push(format!(
            "                   video.txt:   {}",
            hideout_video.join(", ")
        ));
    } else {
        review.push("  Hideout fix      off".into());
    }
    if sol_drop_on {
        review.push(format!("  Low detail map   without the {} materials Sol's maps also have: Sol's map files hold them (Low detail versions, Sol's own for its glowing lamps and signs)", shared.len()));
    }
    if !sol_video.is_empty() {
        review.push(format!(
            "  Live lights      on for Project Sol (video.txt: {}); the pack has them off without {}, and Sol leaves those lights to the game",
            sol_video.join(", "),
            if hideout.is_some() { "Sol or the Hideout fix" } else { "Sol" }
        ));
    }
    for x in &map.maps {
        let r = &x.row;
        let place = format!("addons\\maps\\{}.vpk", r.id);
        let mut low = if x.want.split('+').next().is_some_and(|s| !s.is_empty()) {
            ", with the Low detail versions of the materials both change (Sol's own glowing lamps and signs kept)".to_string()
        } else {
            ", Sol's own materials".to_string()
        };
        if let Some(n) = &color_path {
            low += &format!(", {n} colours");
        }
        let line = match x.action {
            MapAction::Zip => {
                let mut line = format!(
                    "written from the download to {place} ({} GB){low}",
                    gb(prop(&r.map, "bytes"), 1)
                );
                if r.class == MapClass::Foreign {
                    line += "; the map file there now (another mod's) is backed up first";
                } else if r.class == MapClass::Old {
                    line += "; replaces another Project Sol version";
                }
                Some(line)
            }
            MapAction::Rebuild => Some(format!("rewritten from the file already there, no download{low}")),
            MapAction::Keep => Some(format!("kept as it is{low}")),
            MapAction::Remove => {
                let saved = map
                    .sol
                    .as_ref()
                    .is_some_and(|s| maps::find_sol_zip(s, &env.sol_cache_dirs).is_some());
                Some(format!(
                    "taken out of {place}{}",
                    if saved {
                        " (not backed up: the saved download puts it back when you pick Project Sol again)"
                    } else {
                        " (not backed up: pick Project Sol again to download it)"
                    }
                ))
            }
            MapAction::Leave => None,
        };
        if let Some(line) = line {
            review.push(format!("  {:<16} {}", format!("Sol {}", r.name), line));
        }
    }
    if map.own_record.is_some() {
        review.push("  Project Sol's own install record (project_sol_install.json) is taken out (backed up), so Sol's uninstaller leaves these maps alone.".into());
    }
    review.push(String::new());

    // ---- line counts and backup ----
    review.push("FILES".into());
    for (name, old, new) in [
        ("gameinfo.gi", ctx.user_gameinfo.as_deref(), &gi_text),
        ("video.txt", ctx.user_video.as_deref(), &video_text),
        ("autoexec.cfg", ctx.user_autoexec.as_deref(), &auto.text),
    ] {
        match changed_lines(old, new) {
            None => review.push(format!("  {name:<14} new file")),
            Some(n) => review.push(format!("  {name:<14} {n} line(s) differ from what you have now")),
        }
    }
    review.push(String::new());
    review.push("BACKUP".into());
    review.push("  Every file this changes, renames or removes is copied first to:".into());
    review.push(format!("    {}", ps::show(&env.backup_root.join("<date_time>"))));
    review.push("  If anything fails, all of it is put back automatically.".into());

    // ---- short texts ----
    let kept_own = ap.foreign.iter().filter(|f| f.keep).count();
    let moved_own = ap
        .foreign
        .iter()
        .filter(|f| f.keep && f.new_slot != f.slot)
        .count();
    let listed = ModEntry::all(manifest)
        .iter()
        .filter(|m| variants::is_listed_mod(m))
        .count();
    let picked = mods.iter().filter(|m| variants::is_listed_mod(m)).count();
    let mut summary = vec![format!("Mods: {picked} of {listed} from the pack")];
    if !ap.foreign.is_empty() {
        let mut line = format!("Your own mods: {kept_own} of {} kept", ap.foreign.len());
        if moved_own > 0 {
            line += &format!(", {moved_own} renamed to a free number");
        }
        summary.push(line);
    }
    summary.push(format!("Resolution: {res_text}"));
    summary.push(format!("Refresh rate: {refresh_text}"));
    summary.push(format!("FOV (r_aspectratio): {ar_text}"));
    summary.push("Display mode: full screen, 4:3 stretched (fixed by the pack)".into());
    if let Some(t) = &cpu_text {
        match (&ctx.thread_pool, &ctx.cpu) {
            (Some(tp), Some(cpu)) if tp_auto => summary.push(format!(
                "thread_pool_option: {} for this PC's {}",
                tp.value, cpu.name
            )),
            _ => summary.push(format!("thread_pool_option: {t}")),
        }
    }
    for dl in &dist_lines {
        let t = ps::trim(dl);
        summary.push(
            DIST_LINE
                .captures(t)
                .map_or_else(|| t.to_string(), |m| format!("{}: {}", &m[1], &m[2])),
        );
    }
    if !rows.is_empty() {
        summary.push(format!(
            "Your settings: {} of {} kept as yours",
            rows.iter().filter(|r| keep_row(r)).count(),
            rows.len()
        ));
    }
    if state.bind_on {
        summary.push("Mouse wheel down: instant air dash + bhop".into());
    }
    if let Some(size) = icons_text {
        summary.push(format!("Hero icons on the minimap: {size}"));
    }
    summary.push(format!("Voice lines: {voice_text}"));
    summary.push(format!("Low detail map: {low_text}"));
    if let Some(t) = &snow_text {
        summary.push(format!("Snow: {t}"));
    }
    summary.push(format!("Lighting: {light_text}"));
    if let Some(t) = &gfx_text {
        summary.push(format!("Graphics: {t}"));
    }
    summary.push(format!(
        "Hideout fix: {}",
        if hideout.is_some() { "on" } else { "off" }
    ));
    if sol_picked && let Some(n) = &color_path {
        summary.push(format!("Sol colours: {n}"));
    }
    if let Some(t) = &flash_text {
        summary.push(format!("Headshot flash: {t}"));
    }
    if !eq_ci(&width, "1.5x")
        && let Some(wm) = &width_mod
    {
        let text = if mods.iter().any(|m| eq_ci(&m.file, &wm.file)) {
            width.clone()
        } else {
            format!("not installed  ({} is not ticked)", wm.name)
        };
        summary.push(format!("Outline width: {text}"));
    }
    if !carry.is_empty() {
        summary.push(format!(
            "Keybinds and settings: {} newer file(s) copied to your Steam folder",
            carry.len()
        ));
    }

    let mut status = format!("{} mods", mods.len());
    if kept_own > 0 {
        status += &format!(", {kept_own} of your own kept");
    }
    if map.download && map.cached.is_some() {
        status += ", Project Sol from the saved download";
    } else if map.download {
        status += &format!(
            ", Project Sol downloaded first ({} GB)",
            gb(map.sol.as_ref().and_then(|s| prop(s, "zipBytes")), 2)
        );
    }
    status += ". Everything it changes is backed up next to Install.bat and put back if anything fails.";

    Plan {
        errors,
        notes,
        review,
        summary,
        status,
        gameinfo: gi_text,
        video: video_text,
        autoexec: auto.text,
        video_targets,
        mods,
        addons: ap,
        map,
        lighting,
        low_detail: low_on,
        carry,
        refresh_text,
        voice_text,
        snow_text: snow_text.unwrap_or_default(),
        flash_text: flash_text.unwrap_or_default(),
        light_text,
        graphics: gfx.picks,
        hideout_fix: hideout.is_some(),
        outline_width: width,
        log,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_like_the_framework() {
        assert_eq!(fixed(1.25, 1), "1.3");
        assert_eq!(fixed(1.005, 2), "1.01");
        assert_eq!(fixed(1_088_000_000.0 / GB, 2), "1.01");
        assert_eq!(fixed(0.0, 1), "0.0");
    }
}
