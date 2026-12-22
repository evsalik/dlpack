//! What the window shows and what it picks: this PC's setup as one flat set of choices (PACK.settings in the
//! page's model), and the library's `Window` for any such set. Nothing here writes anywhere.
use crate::pack::{self, Pack};
use crate::pc;
use dlpack_core::addons::{Slot, SlotKind};
use dlpack_core::context::{self, Context};
use dlpack_core::env::Env;
use dlpack_core::plan::{self, Plan};
use dlpack_core::ps::{self, eq_ci, prop, str_of};
use dlpack_core::state::{self, ResPick, SolOffer, Window};
use dlpack_core::{quality, variants};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The file that marks a practice folder: a made-up game and Steam folder an install may be tried on.
pub const MARKER: &str = ".oracle-sandbox";

#[derive(Clone, Debug, Default)]
pub struct Options {
    pub pack: Option<PathBuf>,
    pub game: Option<PathBuf>,
    /// A practice folder holding game\, steam\ and the marker. Nothing outside it is written.
    pub sandbox: Option<PathBuf>,
}

pub struct Session {
    pub options: Options,
    pub pack: Pack,
    pub env: Env,
    /// The game folder, once one is known.
    pub game: Option<PathBuf>,
    pub ctx: Option<Context>,
}

/// The PC as the library sees it. In a practice folder, every place that may be written is inside it.
fn read_env(options: &Options, pack: &Pack) -> Env {
    let mut env = pc::env(&pack.dir);
    if let Some(dir) = &options.sandbox {
        env.steam_path = Some(dir.join("steam"));
        env.backup_root = dir.join("backup");
        env.temp_dir = dir.join("temp");
        env.sol_cache_dirs = vec![dir.join("sol-cache")];
    }
    env
}

/// The practice folder as a full path, or why it cannot be one.
fn checked_sandbox(dir: &Path) -> Result<PathBuf, String> {
    let dir = std::path::absolute(dir).map_err(|e| e.to_string())?;
    if !dir.join(MARKER).is_file() {
        return Err(format!("{} is not a practice folder.", dir.display()));
    }
    for part in ["game", "steam"] {
        let p = dir.join(part);
        // a link could lead out of the folder
        if p.symlink_metadata().is_ok_and(|m| m.file_type().is_symlink()) {
            return Err(format!("{} must be a real folder.", p.display()));
        }
    }
    Ok(dir)
}

impl Session {
    pub fn new(mut options: Options, pack_dir: PathBuf) -> Result<Session, String> {
        if let Some(dir) = &options.sandbox {
            let dir = checked_sandbox(dir)?;
            options.game = Some(dir.join("game"));
            options.sandbox = Some(dir);
        }
        let pack = Pack::load(&pack_dir)?;
        let env = read_env(&options, &pack);
        let game = match &options.game {
            // A folder named on the command line is used or refused, never replaced by another one.
            Some(g) => pc::normalise(g),
            None => pc::find_game(env.steam_path.as_deref()),
        };
        let mut session = Session {
            options,
            pack,
            env,
            game,
            ctx: None,
        };
        session.reload();
        Ok(session)
    }

    /// Reads the PC again: before and after an install, and after another folder is picked.
    pub fn reload(&mut self) {
        self.env = read_env(&self.options, &self.pack);
        self.ctx = self
            .game
            .as_ref()
            .map(|g| context::read(g, &self.pack.manifest, &self.env));
    }

    /// Another game folder. A practice folder stays the only one there is.
    pub fn choose(&mut self, picked: &Path) -> Result<(), String> {
        if self.options.sandbox.is_some() {
            return Err("This is a practice run.".into());
        }
        let dir = pc::normalise(picked).ok_or("That is not the Deadlock folder.")?;
        self.game = Some(dir);
        self.reload();
        Ok(())
    }

    fn state_file(&self) -> Option<PathBuf> {
        match &self.options.sandbox {
            Some(dir) => Some(dir.join("state.json")),
            None => std::env::var_os("LOCALAPPDATA")
                .filter(|v| !v.is_empty())
                .map(|v| PathBuf::from(v).join("DeadlockPack").join("state.json")),
        }
    }

    /// What was noted at the last install made with this app.
    fn state(&self) -> Value {
        let text = self.state_file().and_then(|f| ps::read_text(&f));
        text.and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }

    /// The mods the pack had at the last install made with this app. Empty when there was none.
    fn known_mods(&self) -> Vec<String> {
        ps::list(prop(&self.state(), "mods"))
            .into_iter()
            .map(|v| str_of(Some(v)))
            .collect()
    }

    /// The pack version in the game, or "" when this app can't know it: the install record names no version, so
    /// it counts only while the record is the one this app's last install left.
    fn pack_in_game(&self, ctx: &Context) -> String {
        let state = self.state();
        if ctx.first_install || str_of(prop(&state, "record")) != record_id(ctx) {
            return String::new();
        }
        // "A new pack is ready" would be wrong for a game that already has a later one than the app
        let pack = str_of(prop(&state, "pack"));
        if crate::update::newer(&pack, &self.pack.version) {
            return String::new();
        }
        pack
    }

    /// Another copy of the pack, once it is downloaded.
    pub fn use_pack(&mut self, dir: &Path) -> Result<(), String> {
        if dir != self.pack.dir {
            self.pack = Pack::load(dir)?;
            self.reload();
        }
        Ok(())
    }

    /// Remembers what this pack offers, so that a later one's new mods can be told apart, and which version went
    /// into the game. Best effort.
    pub fn remember(&self) {
        let Some(file) = self.state_file() else { return };
        let names: Vec<String> = state::listed_mods(&self.pack.manifest)
            .into_iter()
            .map(|m| m.name)
            .collect();
        if let Some(dir) = file.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let record = self.ctx.as_ref().map(record_id).unwrap_or_default();
        let state = json!({ "mods": names, "pack": self.pack.version, "record": record });
        let _ = std::fs::write(file, state.to_string());
    }

    /// The window as the player last left the game, on top of the script's own starting state.
    fn found(&self, ctx: &Context) -> (Window, Picks) {
        let manifest = &self.pack.manifest;
        let w = Window::new(ctx, manifest, &self.env.pack_dir);
        let installed = !ctx.first_install;
        // the pack's lines are in gameinfo.gi: after a game update they are gone, and the pack's values are meant
        let lines = installed && !ctx.gameinfo_is_stock;
        let there: Vec<&str> = ctx
            .scan
            .slots
            .iter()
            .filter(|s| s.kind == SlotKind::Pack)
            .filter_map(|s| s.pack_mod.as_deref())
            .collect();
        let has = |file: &str| there.iter().any(|f| eq_ci(f, file));
        let known = self.known_mods();
        let is_new = |name: &str| !known.is_empty() && !known.iter().any(|k| eq_ci(k, name));

        let mut c = Picks::default();
        for m in &w.listed {
            if installed && is_new(&m.name) {
                c.new_mods.push(m.name.clone());
            }
            let on = if installed && !there.is_empty() && !is_new(&m.name) {
                has(&m.file)
            } else {
                w.ticked.contains(&m.file)
            };
            c.picks.mods.insert(m.name.clone(), on);
        }
        for (name, label) in skins(ctx) {
            let keep = w.keep_foreign.iter().any(|(k, v)| eq_ci(k, &name) && *v);
            c.picks.skins.insert(label.name, keep);
        }
        let p = &mut c.picks;
        p.flash = w.flash_mode.clone();
        p.thick = w.outline_width.trim_end_matches('x').to_string();
        // the maps of the pack that are in the game now
        let map_there = |file: &str| !installed || there.is_empty() || has(file);
        p.light = match w.lighting.as_str() {
            "sol" => "sol",
            _ if map_there("pak05_dir.vpk") => "brighter",
            _ => "game",
        }
        .into();
        p.solv = w.sol_version.clone().unwrap_or_default();
        p.solc = w.sol_color.clone().unwrap_or_else(|| "today".into());
        p.low = on_off(map_there("pak04_dir.vpk"));
        p.snow = match w.snow_mode.as_str() {
            "none" => "off",
            "all" => "falling",
            _ => "ground",
        }
        .into();
        p.hide = on_off(w.hideout_fix);
        let mip = pick_of(&w, "textures");
        p.textures = MIP
            .iter()
            .find(|m| m.0 == mip)
            .map_or(json!("yours"), |m| json!(m.1));
        p.filter = pick_of(&w, "filter").into();
        p.shader = pick_of(&w, "shader").into();
        p.res = match w.res {
            ResPick::Keep => "keep".into(),
            ResPick::Preset(i) => w
                .res_presets
                .get(i)
                .map_or("custom".into(), |(x, y)| format!("{x}x{y}")),
            ResPick::Custom => "custom".into(),
        };
        p.cw = w.res_w.clone();
        p.ch = w.res_h.clone();
        let fov = match w.ar_mode.as_str() {
            "keep" => w.user_ar.as_deref().or(w.pack_ar.as_deref()),
            _ => w.pack_ar.as_deref(),
        };
        p.fov = fov.and_then(number).unwrap_or(2.4);
        // what Auto writes: the pick for this processor, else the pack's own value
        let auto = match (&ctx.thread_pool, &ctx.cpu) {
            (Some(t), Some(_)) => Some(t.value.to_string()),
            _ => ctx.pack_thread_pool.clone(),
        };
        p.cpu = match ctx.user_gi.get("thread_pool_option") {
            Some(v) if lines && Some(v) != auto.as_ref() && ["-1", "0", "4"].contains(&v.as_str()) => {
                v.clone()
            }
            _ => "auto".into(),
        };
        let distance = |name: &str, recommended: &str| -> String {
            match ctx.user_gi.get(name) {
                _ if !lines => recommended.into(),
                None => "default".into(),
                Some(v) if v == recommended => recommended.into(),
                Some(_) => "keep".into(),
            }
        };
        p.farz = distance("r_farz", "6000");
        p.ext = distance("r_mapextents", "3500");
        p.voice = w.voice_pct;
        p.bind = on_off(w.bind_on);
        if let Some(keep) = keeps_fps(&w) {
            p.own.insert("fps".into(), keep);
        }
        (w, c)
    }

    /// Everything the page starts from. `version` is the app's own.
    pub fn setup(&self, version: &str) -> Setup {
        let mods = mod_list(&self.pack.manifest);
        let changelog = self.pack.changelog.iter().take(4).cloned().collect();
        let mut setup = Setup {
            found: false,
            practice: self.options.sandbox.is_some(),
            path: String::new(),
            version: version.to_string(),
            pack: self.pack.version.clone(),
            pack_in_game: String::new(),
            now: String::new(),
            hz: 0,
            backup: ps::show(&self.env.backup_root),
            fps_limit: None,
            sol: false,
            sol_versions: Vec::new(),
            sol_colors: dlpack_core::maps::sol_colors(&self.pack.manifest)
                .iter()
                .map(|c| (str_of(prop(c, "id")), str_of(prop(c, "name"))))
                .collect(),
            resolutions: Vec::new(),
            choices: Value::Null,
            yours: BTreeMap::new(),
            skins: Vec::new(),
            old: Vec::new(),
            mods,
            changelog,
        };
        let Some(ctx) = &self.ctx else { return setup };
        let manifest = &self.pack.manifest;
        let (w, c) = self.found(ctx);
        setup.found = true;
        setup.pack_in_game = self.pack_in_game(ctx);
        setup.path = real_case(&ctx.game_path);
        let video = &ctx.user_video_values;
        setup.hz = video
            .get("setting.refreshrate_numerator")
            .and_then(number)
            .and_then(|n| {
                let d = video
                    .get("setting.refreshrate_denominator")
                    .and_then(number)
                    .unwrap_or(1.0);
                (d > 0.0).then(|| (n / d).round() as u32)
            })
            .unwrap_or(0);
        setup.now = w
            .current_res
            .as_ref()
            .map_or_else(|| "1920×1080".into(), |(x, y)| format!("{x}×{y}"));
        setup.sol = w.sol == SolOffer::Enabled;
        setup.sol_versions = w.sol_versions.clone();
        setup.resolutions = w.res_presets.iter().map(|(x, y)| format!("{x}x{y}")).collect();
        setup.fps_limit = w
            .rows
            .iter()
            .find(|r| eq_ci(&r.id, FPS_ROW))
            .map(|r| r.mine.clone());
        // what the window calls "yours": the value that is in the game
        for control in quality::controls(manifest) {
            let id = str_of(prop(control, "id"));
            if !w.quality_yours.iter().any(|y| eq_ci(y, &id)) {
                continue;
            }
            let mine = ps::list(prop(control, "match")).into_iter().find_map(|key| {
                let key = str_of(Some(key));
                let name = key.split_once('.').map_or(key.as_str(), |(_, n)| n);
                ctx.user_video_values
                    .get(&key)
                    .map(str::to_string)
                    .or_else(|| ctx.user_gi.get(name).cloned())
            });
            setup.yours.insert(id, mine.unwrap_or_else(|| "own".into()));
        }
        for (name, recommended) in [("farz", "r_farz"), ("ext", "r_mapextents")] {
            if let Some(v) = ctx.user_gi.get(recommended) {
                setup.yours.entry(name.into()).or_insert_with(|| v.clone());
            }
        }
        setup.skins = skins(ctx)
            .into_iter()
            .map(|(file, mut skin)| {
                let tags = self.tags(ctx, &w);
                if let Some((_, t)) = tags
                    .foreign
                    .iter()
                    .find(|(n, t)| eq_ci(n, &file) && t.shown && t.text.contains("shared"))
                {
                    skin.note = format!("{} {}", skin.note, t.text.replace('\n', " "))
                        .trim()
                        .to_string();
                }
                skin
            })
            .collect();
        let tags = self.tags(ctx, &w);
        setup.old = tags
            .mods
            .iter()
            .filter(|(_, tags)| tags.iter().any(|t| t.text.contains("outdated")))
            .filter_map(|(file, _)| {
                w.listed
                    .iter()
                    .find(|m| eq_ci(&m.file, file))
                    .map(|m| m.name.clone())
            })
            .collect();

        let mut choices = serde_json::to_value(&c.picks).unwrap_or_default();
        if let Some(map) = choices.as_object_mut() {
            map.insert("fresh".into(), json!(ctx.first_install));
            map.insert("now".into(), json!(setup.now));
            map.insert("hz".into(), json!(setup.hz));
            // a setting the installed pack did not have is left out, and the page marks it "New"
            if before_hideout_fix(ctx) {
                map.remove("hide");
            }
            if let Some(mods) = map.get_mut("mods").and_then(Value::as_object_mut) {
                for name in &c.new_mods {
                    mods.remove(name);
                }
            }
        }
        setup.choices = choices;
        setup
    }

    fn tags(&self, ctx: &Context, w: &Window) -> state::Tags {
        match w.state(&self.pack.manifest) {
            Ok(picked) => {
                let plan = plan::build(ctx, &self.pack.manifest, &picked, &self.env);
                state::tags(ctx, w, &plan)
            }
            Err(_) => state::Tags::default(),
        }
    }

    /// What an install of these picks would write, built from the PC as it was last read.
    pub fn plan(&self, c: &Choices) -> Result<(Window, Plan), String> {
        let ctx = self.ctx.as_ref().ok_or("Deadlock was not found.")?;
        let w = apply(ctx, &self.pack, &self.env, c);
        let picked = w.state(&self.pack.manifest)?;
        let plan = plan::build(ctx, &self.pack.manifest, &picked, &self.env);
        Ok((w, plan))
    }
}

const FPS_ROW: &str = "video|setting.fps_max";
const MIP: [(&str, u64); 5] = [("min", 4), ("vlow", 3), ("low", 2), ("med", 1), ("high", 0)];

/// The choices, under the names the page uses.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Default)]
#[serde(default)]
pub struct Choices {
    pub flash: String,
    pub thick: String,
    pub light: String,
    pub solv: String,
    pub solc: String,
    pub low: String,
    pub snow: String,
    pub hide: String,
    /// Mip bias 4 (softest) to 0 (sharpest), or "yours".
    pub textures: Value,
    pub filter: String,
    pub shader: String,
    /// "keep", "WIDTHxHEIGHT" or "custom" with cw and ch.
    pub res: String,
    pub cw: String,
    pub ch: String,
    pub fov: f64,
    pub cpu: String,
    pub farz: String,
    pub ext: String,
    pub voice: u32,
    pub bind: String,
    /// Mod name -> ticked.
    pub mods: BTreeMap<String, bool>,
    /// The player's own mods, by the name shown -> kept.
    pub skins: BTreeMap<String, bool>,
    /// "fps": keep the player's own frame limit.
    pub own: BTreeMap<String, bool>,
}

#[derive(Default)]
struct Picks {
    picks: Choices,
    new_mods: Vec<String>,
}

#[derive(Serialize, Debug, Clone)]
pub struct Skin {
    pub name: String,
    pub file: String,
    pub note: String,
}

#[derive(Serialize, Debug, Clone)]
pub struct ModInfo {
    pub name: String,
    /// "fps", "fix" or "qol".
    pub group: &'static str,
    pub tip: String,
    pub fps: String,
}

#[derive(Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Setup {
    pub found: bool,
    /// A practice folder is in use.
    pub practice: bool,
    pub path: String,
    pub version: String,
    pub pack: String,
    /// The pack version in the game, "" when that is not known.
    pub pack_in_game: String,
    /// The resolution the game runs at, "W×H".
    pub now: String,
    pub hz: u32,
    pub backup: String,
    /// The player's own FPS limit, when it differs from the pack's.
    pub fps_limit: Option<String>,
    /// Whether Project Sol can be picked.
    pub sol: bool,
    /// The Project Sol releases the pack offers, and its colour choices as (id, name).
    pub sol_versions: Vec<String>,
    pub sol_colors: Vec<(String, String)>,
    /// The pack's resolution presets, "WIDTHxHEIGHT".
    pub resolutions: Vec<String>,
    /// The page's setup as found, or null without a game folder.
    pub choices: Value,
    /// Control id -> the value in the game, where the pack has no position for it.
    pub yours: BTreeMap<String, String>,
    pub skins: Vec<Skin>,
    /// Pack mods that are behind the installed game.
    pub old: Vec<String>,
    pub mods: Vec<ModInfo>,
    pub changelog: Vec<(String, Vec<String>)>,
}

/// The pack's mod list, as the page draws it.
fn mod_list(manifest: &Value) -> Vec<ModInfo> {
    state::listed_mods(manifest)
        .into_iter()
        .map(|m| {
            let mut category = str_of(prop(&m.raw, "category"));
            if category.is_empty() {
                category = str_of(prop(&m.raw, "group"));
            }
            let group = match category.as_str() {
                "fps" => "fps",
                "fixes" | "fix" => "fix",
                _ => "qol",
            };
            let gain = str_of(prop(&m.raw, "fps"));
            let fps = if gain.trim_start_matches('~').trim_matches(['+', '%']) == "0" || gain.is_empty() {
                String::new()
            } else if eq_ci(&str_of(prop(&m.raw, "fpsKind")), "measured") || gain.starts_with('~') {
                gain
            } else {
                format!("~{gain}")
            };
            ModInfo {
                tip: pack::short_text(&m),
                group,
                fps,
                name: m.name,
            }
        })
        .collect()
}

/// The player's own mods with the names the page knows them by, which are made unique.
fn skins(ctx: &Context) -> Vec<(String, Skin)> {
    let mut seen: Vec<String> = Vec::new();
    ctx.scan
        .slots
        .iter()
        .filter(|s| s.kind == SlotKind::Foreign)
        .map(|s: &Slot| {
            // "Wraith skin (model), 2 files": the name, and the rest for the explanation line
            let (base, rest) = match s.label.split_once(" (") {
                Some((base, rest)) => (base.to_string(), format!("({rest}")),
                None => (s.label.clone(), String::new()),
            };
            let mut name = base.clone();
            let mut n = 2;
            while seen.contains(&name) {
                name = format!("{base} {n}");
                n += 1;
            }
            seen.push(name.clone());
            let skin = Skin {
                name,
                file: s.name.trim_end_matches("_dir.vpk").to_string(),
                note: rest,
            };
            (s.name.clone(), skin)
        })
        .collect()
}

/// Puts the page's choices on a fresh window for this PC. A value the window does not offer is left as found.
pub fn apply(ctx: &Context, pack: &Pack, env: &Env, c: &Choices) -> Window {
    let manifest = &pack.manifest;
    let mut w = Window::new(ctx, manifest, &env.pack_dir);
    let set = |target: &mut String, value: &str, all: &[&str]| {
        if all.contains(&value) {
            *target = value.to_string();
        }
    };
    let ticked: Vec<(String, bool)> = w
        .listed
        .iter()
        .map(|m| {
            (
                m.file.clone(),
                c.mods
                    .get(&m.name)
                    .copied()
                    .unwrap_or_else(|| w.ticked.contains(&m.file)),
            )
        })
        .collect();
    w.ticked = ticked
        .iter()
        .filter(|(_, on)| *on)
        .map(|(f, _)| (f.as_str(), ()))
        .collect();
    for (file, skin) in skins(ctx) {
        if let Some(keep) = c.skins.get(&skin.name) {
            w.keep_foreign.insert(&file, *keep);
        }
    }
    if let Some(keep) = c.own.get("fps")
        && w.rows.iter().any(|r| eq_ci(&r.id, FPS_ROW))
    {
        w.keep_mine.insert(FPS_ROW, *keep);
    }
    set(&mut w.flash_mode, &c.flash, &["classic", "full"]);
    set(
        &mut w.outline_width,
        &format!("{}x", c.thick),
        &["1x", "1.5x", "2x"],
    );
    if c.light != "sol" || w.sol == SolOffer::Enabled {
        set(&mut w.lighting, &c.light, &["game", "brighter", "sol"]);
    }
    if w.sol_versions.contains(&c.solv) {
        w.sol_version = Some(c.solv.clone());
    }
    if dlpack_core::maps::sol_colors(manifest)
        .iter()
        .any(|x| str_of(prop(x, "id")) == c.solc)
    {
        w.sol_color = Some(c.solc.clone());
    }
    w.low_detail = c.low != "off";
    w.snow_mode = match c.snow.as_str() {
        "off" => "none",
        "falling" => "all",
        _ => "ground",
    }
    .into();
    w.hideout_fix = c.hide != "off";

    let textures = MIP
        .iter()
        .find(|m| c.textures.as_u64() == Some(m.1))
        .map_or("yours", |m| m.0);
    for (control, position) in [
        ("textures", textures),
        ("filter", c.filter.as_str()),
        ("shader", c.shader.as_str()),
    ] {
        let offered = quality::controls(manifest)
            .into_iter()
            .filter(|x| str_of(prop(x, "id")) == control)
            .any(|x| {
                quality::positions(x)
                    .iter()
                    .any(|p| str_of(prop(p, "id")) == position)
            })
            || (position == "yours" && w.quality_yours.iter().any(|y| y == control));
        if offered {
            w.quality.insert(control, position.to_string());
        }
    }

    let size = |s: &str| (1..=5).contains(&s.len()) && s.chars().all(|ch| ch.is_ascii_digit());
    match c.res.as_str() {
        "keep" if w.current_res.is_some() => w.res = ResPick::Keep,
        "custom" if size(&c.cw) && size(&c.ch) => {
            w.res = ResPick::Custom;
            w.res_w = c.cw.clone();
            w.res_h = c.ch.clone();
        }
        other => {
            if let Some(i) = w
                .res_presets
                .iter()
                .position(|(x, y)| format!("{x}x{y}") == other)
            {
                w.res = ResPick::Preset(i);
            }
        }
    }
    let same = |v: &Option<String>| {
        v.as_deref()
            .and_then(number)
            .is_some_and(|n| (n - c.fov).abs() < 0.001)
    };
    if c.fov.is_finite() && (0.1..=10.0).contains(&c.fov) {
        if w.ar_mode == "keep" && same(&w.user_ar) {
        } else if same(&w.pack_ar) {
            w.ar_mode = "pack".into();
        } else if same(&w.user_ar) {
            w.ar_mode = "keep".into();
        } else {
            w.ar_mode = "custom".into();
            w.ar_custom = format!("{}", (c.fov * 100.0).round() / 100.0);
        }
    }
    set(&mut w.tp_mode, &c.cpu, &["auto", "-1", "0", "4"]);
    for (target, keep, value, recommended) in [
        (&mut w.farz_mode, w.farz_keep.is_some(), &c.farz, "6000"),
        (&mut w.mapext_mode, w.mapext_keep.is_some(), &c.ext, "3500"),
    ] {
        match value.as_str() {
            "default" => *target = "off".into(),
            "keep" if keep => *target = "keep".into(),
            v if v == recommended => *target = "rec".into(),
            _ => {}
        }
    }
    if [100, 75, 50, 25].contains(&c.voice) {
        w.voice_pct = c.voice;
    }
    w.bind_on = c.bind == "on";
    w
}

/// The pack's mod that carries the hit flash, by name.
pub fn flash_mod(manifest: &Value) -> Option<String> {
    variants::flash_mod(manifest).map(|m| m.name)
}

fn keeps_fps(w: &Window) -> Option<bool> {
    w.rows
        .iter()
        .any(|r| eq_ci(&r.id, FPS_ROW))
        .then(|| w.keep_mine.iter().any(|(k, v)| eq_ci(k, FPS_ROW) && *v))
}

fn pick_of<'a>(w: &'a Window, control: &str) -> &'a str {
    w.quality
        .iter()
        .find(|(k, _)| eq_ci(k, control))
        .map_or("yours", |(_, v)| v.as_str())
}

fn on_off(on: bool) -> String {
    (if on { "on" } else { "off" }).into()
}

fn number(s: &str) -> Option<f64> {
    s.trim().parse().ok().filter(|v: &f64| v.is_finite())
}

/// Tells one install record from another.
fn record_id(ctx: &Context) -> String {
    let text = ctx.install_record.as_ref().map(Value::to_string);
    Sha256::digest(text.unwrap_or_default())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Whether the pack in the game is from before the Hideout fix was on by default (6.5.0-beta.4). The install
/// record holds no version number: that release began to write "hideoutFixOff" into it.
fn before_hideout_fix(ctx: &Context) -> bool {
    !ctx.first_install
        && ctx
            .install_record
            .as_ref()
            .is_none_or(|r| prop(r, "hideoutFixOff").is_none())
}

/// The folder as the disk spells it. Steam's list of libraries is often all lower case.
fn real_case(path: &Path) -> String {
    match std::fs::canonicalize(path) {
        Ok(full) if cfg!(windows) => {
            let text = ps::show(&full);
            match text.strip_prefix(r"\\?\UNC\") {
                Some(rest) => format!(r"\\{rest}"),
                None => text.strip_prefix(r"\\?\").unwrap_or(&text).to_string(),
            }
        }
        _ => ps::show(path),
    }
}
