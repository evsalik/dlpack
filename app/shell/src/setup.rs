//! What the window shows and what it picks: this PC's setup as one flat set of choices (PACK.settings in the
//! page's model), and the library's `Window` for any such set. Nothing here writes anywhere.
use crate::gain::{self, Figure, InGame, Loaded};
use crate::keep;
use crate::own as own_names;
use crate::own_words;
use crate::pack::{self, Pack};
use crate::pc;
use dlpack_core::addons::{self, Slot, SlotKind};
use dlpack_core::context::{self, Context};
use dlpack_core::env::Env;
use dlpack_core::exact::{self, Stretch};
use dlpack_core::model::ModEntry;
use dlpack_core::plan::{self, Plan};
use dlpack_core::ps::{self, eq_ci, prop, str_of};
use dlpack_core::state::{self, ResPick, SolOffer, Window};
use dlpack_core::{maps, quality, variants};
use dlpack_words::{t, tf};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::borrow::Cow;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The file that marks a practice folder: a made-up game and Steam folder an install may be tried on.
pub const MARKER: &str = ".oracle-sandbox";
/// The backups and the log of a practice folder, in it.
const PRACTICE_BACKUP: &str = "backup";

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
        env.backup_root = dir.join(PRACTICE_BACKUP);
        env.temp_dir = dir.join("temp");
        env.sol_cache_dirs = vec![dir.join("sol-cache")];
        // a check names the processor, so that a made-up PC is read the same on every machine
        #[cfg(feature = "test-server")]
        if let Ok(name) = std::env::var("DLP_CPU") {
            env.cpu = Some(dlpack_core::env::Cpu {
                manufacturer: String::new(),
                name,
            });
        }
    }
    env
}

/// The folder of the backups and the log, without reading the PC or a pack. None: the practice folder is none.
pub fn backup_root(options: &Options) -> Option<PathBuf> {
    match &options.sandbox {
        Some(dir) => Some(checked_sandbox(dir).ok()?.join(PRACTICE_BACKUP)),
        None => Some(pc::backups()),
    }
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
            None => None,
        };
        let search = options.game.is_none();
        let mut session = Session {
            options,
            pack,
            env,
            game,
            ctx: None,
        };
        if search {
            session.game = session.find_game();
        }
        crate::back::at_start(&session, &crate::wait::game_running);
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
            return Err(t("This is a practice run.").into());
        }
        let dir = pc::normalise(picked).ok_or_else(|| keep::why_not(picked))?;
        self.remember_folder(&dir);
        self.game = Some(dir);
        self.reload();
        Ok(())
    }

    pub(crate) fn state_file(&self) -> Option<PathBuf> {
        match &self.options.sandbox {
            Some(dir) => Some(dir.join("state.json")),
            None => std::env::var_os("LOCALAPPDATA")
                .filter(|v| !v.is_empty())
                .map(|v| PathBuf::from(v).join("DeadlockPack").join("state.json")),
        }
    }

    /// What was noted at the last install made with this app.
    pub(crate) fn state(&self) -> Value {
        let text = self.state_file().and_then(|f| ps::read_text(&f));
        let mut state = text
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        self.renamed(&mut state);
        state
    }

    /// A mod the pack has renamed (`was`: its name before) is noted under the old name by earlier installs. It is
    /// read under the new one, or it would count as a mod the player never had and be switched off.
    pub(crate) fn renamed(&self, noted: &mut Value) {
        let names = self.renames();
        if !names.is_empty() {
            rename(noted, &names);
        }
    }

    /// The mods the pack has renamed: (the name before, the name now). The window gets the same list for the
    /// picks it holds itself.
    fn renames(&self) -> Vec<(String, String)> {
        ps::list(prop(&self.pack.manifest, "mods"))
            .into_iter()
            .map(|m| (str_of(prop(m, "was")), str_of(prop(m, "name"))))
            .filter(|(was, _)| !was.is_empty())
            .collect()
    }

    /// Puts older notes back, or none: then no pack was installed, as far as the app knows.
    pub(crate) fn set_state(&self, state: Option<&Value>) {
        let Some(file) = self.state_file() else { return };
        let _ = match state {
            Some(state) => std::fs::write(file, state.to_string()),
            None => std::fs::remove_file(file),
        };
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
    pub(crate) fn pack_in_game(&self, ctx: &Context) -> String {
        let state = self.state();
        if ctx.first_install
            || !self.dropped(ctx).is_empty()
            || str_of(prop(&state, "record")) != record_id(ctx)
        {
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

    /// Remembers what this pack offers, so that a later one's new and changed mods can be told apart, which
    /// version went into the game, and the choices that are told apart by their files. Call after an install, with
    /// the PC read again. Best effort.
    pub fn remember(&self) {
        self.remember_snow(None);
    }

    /// The same, after an install that was asked for `snow`. Without the Low detail map no file in the game tells what
    /// was picked for the snow. None keeps what was noted before.
    pub(crate) fn remember_snow(&self, snow: Option<&str>) {
        let snow = snow.map_or_else(|| str_of(prop(&self.state(), "snow")), str::to_string);
        let Some(file) = self.state_file() else { return };
        let names: Vec<String> = state::listed_mods(&self.pack.manifest)
            .into_iter()
            .map(|m| m.name)
            .collect();
        let versions: BTreeMap<String, u64> = ModEntry::all(&self.pack.manifest)
            .into_iter()
            .map(|m| (m.name.clone(), mod_version(&m)))
            .collect();
        if let Some(dir) = file.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let record = self.ctx.as_ref().map(record_id).unwrap_or_default();
        // just written from these files, so they are recognised exactly
        let last = self
            .ctx
            .as_ref()
            .map(|ctx| keep::noted(ctx, self.found(ctx, false).1.picks));
        let variants = last
            .as_ref()
            .map(|c| json!({ "flash": c.flash, "voice": c.voice, "options": c.options }));
        let figures: BTreeMap<String, f64> = gain::averages(&self.pack.manifest).into_iter().collect();
        let state = json!({ "mods": names, "pack": self.pack.version, "record": record,
            "serial": self.pack.serial, "versions": versions, "figures": figures, "picks": variants, "last": last, "snow": snow });
        let _ = std::fs::write(file, state.to_string());
        // what was picked is in the game now
        self.keep_picks(None);
    }

    /// What of the pack the game loads, as last read. `noted`: the versions and figures the last install made with
    /// this app noted count for what is still there from it. Without it, the pack in use is what is in the game.
    pub(crate) fn in_game(&self, noted: bool) -> InGame {
        let mut out = InGame::default();
        // without the pack's lines in gameinfo.gi the game loads none of it, as after a game update
        let Some(ctx) = self.ctx.as_ref().filter(|c| !c.gameinfo_is_stock) else {
            return out;
        };
        if ctx.install_record.is_some() {
            // no figure where the pack gives none
            let estimate = prop(&self.pack.manifest, "estimate");
            let share = |key: &str| estimate.and_then(|e| prop(e, key)).and_then(percent);
            // What a config of the pack gained is a part of its settings, which this game may not have yet
            let base = share("base");
            let gains = quality::config_gains(&self.pack.manifest)
                .into_iter()
                .filter_map(|g| Some((g, base.and(figure_of(g))?)));
            let (mut own, mut behind) = (base, false);
            let mut parts = Vec::new();
            for (gain, percent) in gains {
                own = own.map(|b| 100.0 * ((100.0 + b) / (100.0 + percent) - 1.0));
                if stand(ctx, prop(gain, "was")) {
                    behind = true;
                } else {
                    parts.push((quality::text(gain, "name"), Some(percent)));
                }
            }
            out.settings.push(("Settings".into(), own));
            out.overlap = prop(&self.pack.manifest, "overlap")
                .and_then(Value::as_f64)
                .unwrap_or(0.0);
            // the draw distance is a number of the player's own: the 1% lows were not measured so
            let mut stepped = false;
            if ctx.user_gi.get("r_farz").is_some_and(|v| v == FAR) {
                // one row moves both lines, so it has both figures
                let both = [share("farz"), share("ext")];
                let known = both.iter().any(Option::is_some);
                let sum = both.into_iter().flatten().sum();
                out.settings.push((DISTANCE.into(), known.then_some(sum)));
            } else if let Some(there) = ctx
                .user_gi
                .get("r_farz")
                .and_then(|v| v.trim().parse::<f64>().ok())
                && let Some(stretch) = exact::of(&self.pack.manifest, "farz")
                && stretch.on_step(there)
            {
                // measured against the pack's 6000, so it comes on top of that one's figure
                let far = far_share(&self.pack.manifest);
                if let Some(rel) = exact::on_line(&distance_points(&self.pack.manifest), there) {
                    let figure = over(far, rel);
                    if figure.abs() > 1e-9 {
                        out.settings.push((DISTANCE.into(), Some(figure)));
                    }
                    out.overlapping.push(rel);
                    // the 1% lows were measured at the pack's distance only
                    stepped = there != 6000.0;
                }
            }
            let picks = keep::noted(ctx, self.found(ctx, false).1.picks);
            // something is not as the pack has it, and nobody measured it
            let mut unknown = false;
            for control in switches(&self.pack.manifest) {
                let id = quality::text(control, "id");
                let there = picks.see.get(&id);
                unknown |= there.is_some_and(|v| v == "yours");
                if let Some(figure) = there.and_then(|v| own_figure(&self.pack.manifest, control, v)) {
                    unknown |= figure.is_none();
                    out.settings.push((quality::text(control, "name"), figure));
                    continue;
                }
                // "off" is the pack as it is: anything else that is in the game is named, with its figure
                let others = quality::positions(control)
                    .into_iter()
                    .filter(|p| quality::text(p, "id") != "off");
                if let Some(there) = others.into_iter().find(|p| written(ctx, p)) {
                    out.settings
                        .push((quality::text(control, "name"), figure_of(there)));
                }
            }
            for control in detail(&self.pack.manifest) {
                let id = quality::text(control, "id");
                let there = picks.see.get(&id).map_or("", String::as_str);
                if there == quality::text(control, "default") {
                    continue;
                }
                let figure = own_figure(&self.pack.manifest, control, there)
                    .unwrap_or_else(|| position(control, there).and_then(figure_of));
                unknown |= figure.is_none();
                out.overlapping.extend(figure);
                out.settings.push((quality::text(control, "name"), figure));
            }
            let figures = row_figures(&self.pack.manifest);
            for (row, name, pick) in with_figures(&picks) {
                let own = quality::controls(&self.pack.manifest)
                    .into_iter()
                    .find(|c| quality::text(c, "id") == row)
                    .and_then(|c| own_figure(&self.pack.manifest, c, &pick));
                let fps = match own {
                    Some(figure) => {
                        unknown |= figure.is_none();
                        figure
                    }
                    None => {
                        let figure = figures.get(row).and_then(|f| f.get(&pick));
                        unknown |= figure.is_none() && !packs_own(row, &pick);
                        figure.map(|f| f.fps)
                    }
                };
                if let Some(fps) = fps.filter(|f| *f != 0.0) {
                    out.settings.push((name.into(), Some(fps)));
                }
            }
            // measured with the draw distance, and with nothing on that costs FPS
            let distance = !behind && out.settings.iter().any(|s| s.0 == DISTANCE);
            let rest = out.settings.iter().filter(|s| s.0 != DISTANCE).skip(1);
            if distance && !stepped && !unknown && rest.into_iter().all(|s| s.1 == Some(0.0)) {
                out.settings_low = share("low");
            }
            out.settings.extend(parts);
            out.config_scale = config_figure(&self.pack.manifest).map(|config| {
                let of = |key: &str| share(key).unwrap_or_default();
                let sum = (1.0 + of("base") / 100.0) * (1.0 + (of("farz") + of("ext")) / 100.0);
                (1.0 + config / 100.0) / sum
            });
        }
        let state = self.state();
        let noted = noted && str_of(prop(&state, "record")) == record_id(ctx);
        for m in ModEntry::all(&self.pack.manifest) {
            let there = ctx.scan.slots.iter().any(|s| {
                s.kind == SlotKind::Pack && s.pack_mod.as_deref().is_some_and(|f| eq_ci(f, &m.file))
            });
            if !there {
                continue;
            }
            let mut version = mod_version(&m);
            let mut figure = Figure::of(&m);
            let had = prop(&state, "versions")
                .and_then(|v| v.get(&m.name))
                .and_then(Value::as_u64);
            // An older version is in the game: its figure is the one noted when it went in. The same version
            // keeps the pack's figure, so a corrected figure alone is not shown as a gain.
            if noted && had.is_some_and(|v| v != version) {
                version = had.unwrap_or(version);
                if let Some(figures) = prop(&state, "figures") {
                    figure = figures
                        .get(&m.name)
                        .and_then(Value::as_f64)
                        .map(|average| Figure {
                            average,
                            ..Figure::default()
                        });
                }
            }
            out.mods.push(Loaded {
                name: m.name,
                version,
                figure,
            });
        }
        out
    }

    /// Whether the last install made with this app is what is in the game, and the pack now loaded has something
    /// it did not.
    fn newer(&self, ctx: &Context) -> bool {
        let state = self.state();
        let installed = self.pack_in_game(ctx);
        if installed.is_empty() {
            return false;
        }
        let serial = prop(&state, "serial").and_then(Value::as_u64);
        // a state from before there were sets (beta.3) has no number: only versions can tell
        crate::update::newer(&self.pack.version, &installed)
            || serial.is_some_and(|s| s > 0 && self.pack.serial > s)
            || !self.whats_new().is_empty()
    }

    /// The mods that are new or changed since the last install made with this app, with what changed.
    fn whats_new(&self) -> Vec<News> {
        let state = self.state();
        if state.get("mods").is_none() {
            return Vec::new();
        }
        let known = self.known_mods();
        let versions = prop(&state, "versions");
        // beta.3 noted only the pack's version: a pack no newer than that one has no newer mods
        let same_as_beta3_had =
            versions.is_none() && !crate::update::newer(&self.pack.version, &str_of(prop(&state, "pack")));
        let mut out = Vec::new();
        for m in ModEntry::all(&self.pack.manifest) {
            let version = mod_version(&m);
            let had = versions.and_then(|v| v.get(&m.name)).and_then(Value::as_u64);
            let listed = variants::is_listed_mod(&m);
            let new = had.is_none() && listed && !known.iter().any(|k| eq_ci(k, &m.name));
            // a mod the state has no number for is as it first was
            if !new && (same_as_beta3_had || version <= had.unwrap_or(1)) {
                continue;
            }
            let since = if new { 0 } else { had.unwrap_or(1) };
            let entries = ps::list(prop(&m.raw, "changes"));
            let mut lines: Vec<String> = entries
                .iter()
                .filter(|e| {
                    prop(e, "version")
                        .and_then(Value::as_u64)
                        .is_some_and(|v| v > since)
                })
                .flat_map(|e| ps::list(prop(e, "lines")))
                .map(|l| str_of(Some(l)))
                .collect();
            if new {
                // a new mod is introduced by its newest entry, not by its whole history
                lines = entries
                    .first()
                    .map(|e| {
                        ps::list(prop(e, "lines"))
                            .into_iter()
                            .map(|l| str_of(Some(l)))
                            .collect()
                    })
                    .unwrap_or_default();
            }
            if lines.is_empty() {
                lines.push(pack::short_text(&m));
            }
            out.push(News {
                name: m.name,
                version: version.to_string(),
                lines,
            });
        }
        out
    }

    /// The window as the player last left the game, on top of the script's own starting state. `recorded`: where
    /// the install record is still the one this app left, the variants picked then count, also when the pack has
    /// other files for them by now.
    fn found(&self, ctx: &Context, recorded: bool) -> (Window, Picks) {
        let manifest = &self.pack.manifest;
        let mut w = Window::new(ctx, manifest, &self.env.pack_dir);
        // a render scale below 100% stays, also on a first install, where the menu's other picture settings do not
        if low_scale(&w).is_some() {
            w.keep_mine.insert(SCALE_ROW, true);
        }
        let installed = !ctx.first_install;
        // gameinfo.gi has lines that are not Valve's, the pack's or the player's own: their values count. After a game
        // update they are gone, and the pack's values are meant.
        let lines = !ctx.gameinfo_is_stock;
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
        for (_, skin) in skins(ctx) {
            c.picks.skins.insert(skin.name, skin.recommended);
        }
        for m in &w.listed {
            if let Some((_, id)) = w.options.iter().find(|(f, _)| eq_ci(f, &m.file))
                && installed
                && has(&m.file)
                && !is_new(&m.name)
            {
                c.picks.options.insert(m.name.clone(), id.clone());
            }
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
        p.textures = MIP.iter().find(|m| m.0 == mip).map_or_else(
            || json!(if mip.starts_with('=') { mip } else { "yours" }),
            |m| json!(m.1),
        );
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
        // without r_farz the game takes the distance from r_mapextents, so the row stands for both lines
        p.farz = match ctx.user_gi.get("r_farz").map(String::as_str) {
            Some(FAR) => FAR.into(),
            _ if !lines => FAR.into(),
            // neither line on a PC that never had the pack: nobody chose that. Lines for the player's own mods are
            // enough to make the file theirs. After the pack, a line that is gone can be their pick.
            None if ctx.first_install && !ctx.user_gi.contains("r_mapextents") => FAR.into(),
            None => "default".into(),
            Some(there) => named_distance(manifest, there)
                .or_else(|| own_distance(manifest, ctx).map(|(_, n)| format!("={}", exact::text(n))))
                .unwrap_or_else(|| "keep".into()),
        };
        for control in switches(manifest).into_iter().chain(steps(manifest)) {
            let id = quality::text(control, "id");
            let pick = pick_of(&w, &id).to_string();
            p.see.insert(id, pick);
        }
        p.voice = w.voice_pct;
        p.bind = on_off(w.bind_on);
        p.heroicons = w.icons.clone();
        if let Some(keep) = keeps_fps(&w) {
            p.own.insert("fps".into(), keep);
        }
        if let Some(keep) = keeps_scale(&w) {
            p.own.insert("scale".into(), keep);
        }
        let state = self.state();
        if recorded
            && installed
            && str_of(prop(&state, "record")) == record_id(ctx)
            && let Some(last) = prop(&state, "picks")
        {
            let flash = str_of(prop(last, "flash"));
            if let Some(fm) = variants::flash_mod(manifest)
                && has(&fm.file)
                && (flash == "full" || variants::variant_keys(&fm, "flashVariants").contains(&flash))
            {
                p.flash = flash;
            }
            let voice = prop(last, "voice").and_then(Value::as_u64).map(|v| v as u32);
            if let Some(vm) = variants::voice_mod(manifest)
                && has(&vm.file)
                && let Some(v) = voice.filter(|v| variants::voice_pcts(&vm).contains(v))
            {
                p.voice = v;
            }
            let snow = str_of(prop(&state, "snow"));
            if variants::snow_mod(manifest).is_some_and(|sm| !has(&sm.file))
                && ["off", "ground", "falling"].contains(&snow.as_str())
            {
                p.snow = snow;
            }
            for m in &w.listed {
                let id = str_of(prop(last, "options").and_then(|o| o.get(&m.name)));
                if p.options.contains_key(&m.name) && choice_ids(m).contains(&id) {
                    p.options.insert(m.name.clone(), id);
                }
            }
        }
        if recorded {
            self.put_back(ctx, &w, p);
        }
        (w, c)
    }

    /// Everything the page starts from. `version` is the app's own.
    pub fn setup(&self, version: &str) -> Setup {
        let mods = mod_list(&self.pack.manifest);
        let choice_mods = choice_mods(&self.pack.manifest);
        let changelog = self.pack.changelog.iter().take(4).cloned().collect();
        let setup = Setup {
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
            vsync: false,
            render_scale: None,
            sol: false,
            sol_stale: false,
            sol_colors: maps::sol_colors(&self.pack.manifest)
                .iter()
                .map(|c| SolColor {
                    id: str_of(prop(c, "id")),
                    name: str_of(prop(c, "name")),
                    tip: str_of(prop(c, "tip")),
                })
                .collect(),
            sol_colors_about: str_of(maps::sol(&self.pack.manifest).and_then(|s| prop(s, "colorsAbout"))),
            sol_snow_stays: maps::sol_snow_stays(&self.pack.manifest),
            resolutions: Vec::new(),
            choices: Value::Null,
            yours: BTreeMap::new(),
            skins: Vec::new(),
            old: Vec::new(),
            mods,
            changelog,
            serial: self.pack.serial,
            newer: false,
            choice_mods,
            map_mods: map_mods(&self.pack.manifest),
            switches: switch_rows(&self.pack.manifest),
            steps: step_rows(&self.pack.manifest),
            rows: prop(&self.pack.manifest, "rows")
                .filter(|r| r.is_object())
                .cloned()
                .unwrap_or_default(),
            risky: prop(&self.pack.manifest, "risky")
                .filter(|r| r.is_array())
                .cloned()
                .unwrap_or_default(),
            estimate: prop(&self.pack.manifest, "estimate")
                .filter(|e| e.is_object())
                .cloned()
                .unwrap_or_default(),
            exact: prop(&self.pack.manifest, "exact")
                .filter(|e| e.is_array())
                .cloned()
                .unwrap_or_default(),
            row_figures: row_figures(&self.pack.manifest),
            overlap: prop(&self.pack.manifest, "overlap").and_then(Value::as_f64),
            config: config_figure(&self.pack.manifest),
            measured: prop(&self.pack.manifest, "measured")
                .map(|m| quality::text(m, "about"))
                .filter(|line| !line.is_empty()),
            figures: gain::averages(&self.pack.manifest),
            elsewhere: elsewhere(&self.pack.manifest),
            fps_now: self.in_game(true).share(),
            whats_new: self.whats_new(),
            last_picks: None,
            renamed: self.renames(),
            clean: None,
        };
        let Some(ctx) = &self.ctx else { return setup };
        let Some(on) = self.start_clean(ctx) else {
            return self.read_into(setup, ctx, "");
        };
        let clean = self.read_into(setup.clone(), &ctx.clean(), "on");
        let kept = self.read_into(setup, ctx, "off");
        let (mut start, other) = if on { (clean, kept) } else { (kept, clean) };
        start.clean = Some(CleanStart {
            on,
            other: Box::new(other),
        });
        start
    }

    /// Fills in what is read from the PC, as `ctx` has it. `clean`: what the "Start clean" switch says there, "" where
    /// there is none.
    fn read_into(&self, mut setup: Setup, ctx: &Context, clean: &str) -> Setup {
        let manifest = &self.pack.manifest;
        let (w, mut c) = self.found(ctx, true);
        c.picks.clean = clean.into();
        setup.found = true;
        setup.pack_in_game = self.pack_in_game(ctx);
        setup.newer = self.newer(ctx);
        setup.last_picks = self.last_picks(ctx);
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
        setup.sol_stale = maps::installed_sol_stale(&ctx.maps);
        setup.resolutions = w.res_presets.iter().map(|(x, y)| format!("{x}x{y}")).collect();
        setup.fps_limit = w
            .rows
            .iter()
            .find(|r| eq_ci(&r.id, FPS_ROW))
            .map(|r| r.mine.clone());
        setup.vsync = video.get("setting.mat_vsync").and_then(number) == Some(1.0);
        setup.render_scale = low_scale(&w);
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
        if let Some(v) = ctx.user_gi.get("r_farz") {
            setup.yours.entry("farz".into()).or_insert_with(|| v.clone());
        }
        let shown = self.own_shown(ctx);
        setup.skins = skins(ctx)
            .into_iter()
            .map(|(file, mut skin)| {
                if let Some((_, s)) = shown.iter().find(|(n, _)| eq_ci(n, &file)) {
                    let s = own_words::shown(s.clone());
                    skin.title = s.title;
                    skin.about = s.about;
                    skin.source = s.source;
                }
                let tags = self.tags(ctx, &w);
                if let Some((_, t)) = tags
                    .foreign
                    .iter()
                    .find(|(n, t)| eq_ci(n, &file) && t.shown && t.text.contains("shared"))
                {
                    let shared = t.text.replace('\n', " ");
                    skin.note = match skin.note.as_str() {
                        "" => shared,
                        own => format!("{own}. {shared}"),
                    };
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
        // the map mods are not rows of the mod list, but their rows can be behind the game as well
        let map_mods = ModEntry::all(manifest)
            .into_iter()
            .filter(maps::is_map_mod)
            .filter(|m| ctx.stale.contains(&m.file));
        setup.old.extend(map_mods.map(|m| m.name));

        let mut choices = serde_json::to_value(&c.picks).unwrap_or_default();
        if let Some(map) = choices.as_object_mut() {
            map.insert("fresh".into(), json!(ctx.first_install));
            map.insert("dropped".into(), json!(self.dropped(ctx)));
            map.insert("now".into(), json!(setup.now));
            map.insert("hz".into(), json!(setup.hz));
            // a setting the installed pack did not have is left out, and the page marks it "New"
            if before_hideout_fix(ctx) {
                map.remove("hide");
            }
            if !ctx.first_install
                && let Some(see) = map.get_mut("see").and_then(Value::as_object_mut)
            {
                for control in steps(manifest) {
                    // a value of the player's own is one to keep, whoever knew of it
                    let id = quality::text(control, "id");
                    if !quality::knew(ctx, control) && see.get(&id) == prop(control, "default") {
                        see.remove(&id);
                    }
                }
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
        let ctx = self.context_for(c).ok_or("Deadlock was not found.")?;
        self.plan_on(&ctx, c)
    }

    fn plan_on(&self, ctx: &Context, c: &Choices) -> Result<(Window, Plan), String> {
        let mut w = apply(ctx, &self.pack, &self.env, c);
        // the log calls a mod of the player's own what the window calls it
        for (file, shown) in self.own_shown(ctx) {
            w.foreign_titles.insert(file, shown.title);
        }
        let picked = w.state(&self.pack.manifest)?;
        let plan = plan::build(ctx, &self.pack.manifest, &picked, &self.env);
        Ok((w, plan))
    }

    /// The PC as an install of these picks takes it: as read, or started clean. Only a first install can start clean,
    /// so an update never does, whatever the picks say.
    pub(crate) fn context_for(&self, c: &Choices) -> Option<Cow<'_, Context>> {
        let ctx = self.ctx.as_ref()?;
        Some(if c.clean == "on" && ctx.first_install {
            Cow::Owned(ctx.clean())
        } else {
            Cow::Borrowed(ctx)
        })
    }

    /// Whether the "Start clean" switch shows, and if so whether it starts on: not with mods of the player's own,
    /// which here is every mod in the game, also one the pack has too. It shows where it makes a difference to what would be written.
    fn start_clean(&self, ctx: &Context) -> Option<bool> {
        if !ctx.first_install {
            return None;
        }
        let written = |ctx: &Context| {
            let picks = self.found(ctx, true).1.picks;
            let plan = self.plan_on(ctx, &picks).ok()?.1;
            Some([plan.gameinfo, plan.autoexec, plan.video])
        };
        let own_mods = ctx.scan.slots.iter().any(|s| s.kind != SlotKind::Parts);
        (written(ctx)? != written(&ctx.clean())?).then_some(!own_mods)
    }
}

const FPS_ROW: &str = "video|setting.fps_max";
/// The game's "render scale": the share of the screen's size it draws at.
const SCALE_ROW: &str = "video|setting.mat_viewportscale";
/// The pack's draw distance, r_farz.
const FAR: &str = "6000";
const DISTANCE: &str = "Draw distance";

const MIP: [(&str, u64); 5] = [("min", 4), ("vlow", 3), ("low", 2), ("med", 1), ("high", 0)];

/// Every key and text that is an old name, in all of a note.
fn rename(noted: &mut Value, names: &[(String, String)]) {
    let now = |text: &str| names.iter().find(|n| n.0 == text).map(|n| n.1.clone());
    match noted {
        Value::String(text) => {
            if let Some(new) = now(text) {
                *text = new;
            }
        }
        Value::Array(list) => list.iter_mut().for_each(|v| rename(v, names)),
        Value::Object(map) => {
            *map = std::mem::take(map)
                .into_iter()
                .map(|(key, mut v)| {
                    rename(&mut v, names);
                    (now(&key).unwrap_or(key), v)
                })
                .collect();
        }
        _ => {}
    }
}

/// The choices, under the names the page uses.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Default)]
#[serde(default)]
pub struct Choices {
    pub flash: String,
    pub thick: String,
    pub light: String,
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
    /// Switch id -> "off", "on" or "yours": what the pack hides and can show again. And the id of a row of [`Steps`]
    /// -> its position or "yours".
    pub see: BTreeMap<String, String>,
    pub voice: u32,
    pub bind: String,
    /// Hero icons on the minimap: "game", "small" or "large". "" (an app before this wrote it): as found.
    pub heroicons: String,
    /// Mod name -> ticked.
    pub mods: BTreeMap<String, bool>,
    /// Mod name -> the picked id, for the mods with choices of their own (rows "opt:<name>").
    pub options: BTreeMap<String, String>,
    /// The player's own mods, by the name shown -> kept.
    pub skins: BTreeMap<String, bool>,
    /// "fps": keep the player's own frame limit. "scale": keep their render scale.
    pub own: BTreeMap<String, bool>,
    /// "Start clean", "on" or "off", where the window shows that switch: on a PC the pack was never on. "" counts as
    /// off, and every install but the first ignores it.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub clean: String,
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
    /// Whether it starts switched on, and counts as recommended so.
    pub recommended: bool,
    /// Why it starts switched off, "" when it starts on.
    pub why: String,
    /// The name shown, and the line under it. `name` stays what the picks know the mod by.
    pub title: String,
    pub about: String,
    /// Where `title` comes from: "typed", "inside" or "none".
    pub source: &'static str,
    /// It changes the HUD.
    pub hud: bool,
}

#[derive(Serialize, Debug, Clone)]
pub struct ModInfo {
    pub name: String,
    /// "fps", "fix", "qol" or "extras".
    pub group: &'static str,
    pub tip: String,
    pub fps: String,
    /// The tab the row is on: "mods", "map", "graphics" or "sound".
    pub tab: &'static str,
    /// What it does in two to four sentences, "" when the pack has only the short text.
    pub about: String,
    /// Whether a first install starts with it.
    pub start: bool,
    /// Whether the pack recommends it on or off. None: it recommends neither.
    pub recommended: Option<bool>,
    /// The shapes of the picture ("4:3") it is recommended at, everywhere when empty.
    pub at: Vec<String>,
}

/// A mod that is a row of choices, as the manifest's `choice` describes it.
#[derive(Serialize, Debug, Clone)]
pub struct ChoiceMod {
    #[serde(rename = "mod")]
    pub mod_name: String,
    /// "flash", "thick", "voice" or "opt:<mod name>".
    pub id: String,
    pub name: String,
    pub about: String,
    pub tab: &'static str,
    pub group: &'static str,
    /// What it does in two to four sentences, "" when the pack has only `about`.
    pub more: String,
    /// What a first install starts with. Numbers for "voice", as the page holds that choice.
    pub rec: Value,
    /// Whether the pack also recommends `rec`.
    pub recommended: bool,
    /// The id of the mod's own file.
    pub base: Value,
    /// Whether there is an "off" choice: the mod is not installed.
    pub off: bool,
    /// {id, label, tip, fps?}, "off" first.
    pub options: Vec<Value>,
}

/// The mod behind a row of the Map tab.
#[derive(Serialize, Debug, Clone, Default)]
pub struct MapMod {
    pub name: String,
    /// None when the pack has none.
    pub fps: Option<String>,
    pub about: String,
    /// None when the pack doesn't say.
    pub recommended: Option<bool>,
}

#[derive(Serialize, Debug, Clone)]
pub struct MapMods {
    pub low: MapMod,
    pub light: MapMod,
}

/// A switch the pack describes in `quality.controls`: off is what the pack does, on is the game's own.
#[derive(Serialize, Debug, Clone)]
pub struct Switch {
    pub id: String,
    pub name: String,
    pub tip: String,
    /// What each of the two means right now.
    pub off: String,
    pub on: String,
    /// What "on" does to the FPS, percent. None: nobody has measured it.
    pub fps: Option<f64>,
    /// Every choice, for a control with more than "off" and "on": the window shows a row of them. In the pack's
    /// order, the pack's own ("off") first.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub choices: Vec<SwitchChoice>,
}

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct SwitchChoice {
    pub id: String,
    pub label: String,
    pub tip: String,
}

/// A row of choices the pack describes in `quality.controls` and puts on a tab: the window needs to know nothing of it.
#[derive(Serialize, Debug, Clone)]
pub struct Steps {
    pub id: String,
    pub name: String,
    pub tip: String,
    /// The tab the row is on: "network".
    pub tab: String,
    /// The position a first install starts with, which is also the recommended one.
    pub start: String,
    pub positions: Vec<Step>,
}

#[derive(Serialize, Debug, Clone)]
pub struct Step {
    pub id: String,
    pub label: String,
    pub tip: String,
    /// Not in the row at rest, only the slider's right end (`end` in the manifest).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub end: bool,
}

/// What a choice does to the FPS, percent.
#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct RowFigure {
    pub fps: f64,
    /// False for an estimate.
    pub measured: bool,
}

#[derive(Serialize, Debug, Clone)]
pub struct SolColor {
    pub id: String,
    pub name: String,
    pub tip: String,
}

/// A mod that is new or changed since the last install made with this app.
#[derive(Serialize, Debug, Clone)]
pub struct News {
    pub name: String,
    pub version: String,
    pub lines: Vec<String>,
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
    /// VSync is on. An install keeps it.
    pub vsync: bool,
    /// The player's own render scale, when it is below 1.
    pub render_scale: Option<String>,
    /// Whether Project Sol can be picked.
    pub sol: bool,
    /// A Sol map in the game is for an older version of the game's map. It stays; nothing is preselected for it.
    pub sol_stale: bool,
    /// The Project Sol releases the pack offers, its colour choices, and what the colours are ("" when the pack
    /// doesn't say).
    pub sol_colors: Vec<SolColor>,
    pub sol_colors_about: String,
    /// The pack never puts Project Sol in without snow on the ground.
    pub sol_snow_stays: bool,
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
    pub changelog: Vec<pack::Entry>,
    /// The number of the downloaded set in use, 0 without one.
    pub serial: u64,
    /// The pack in use has something the last install made with this app did not put into the game.
    pub newer: bool,
    pub choice_mods: Vec<ChoiceMod>,
    pub map_mods: MapMods,
    /// In the pack's order. Empty for a pack without any.
    pub switches: Vec<Switch>,
    /// The rows of choices the pack puts on a tab, in its order.
    pub steps: Vec<Steps>,
    /// The manifest's `rows`: what the pack recommends in the rows that are no mod, or null. The page takes what it
    /// knows of it.
    pub rows: Value,
    /// The manifest's `risky`: the values the window asks about before they go in. Left out without any.
    #[serde(skip_serializing_if = "Value::is_null")]
    pub risky: Value,
    /// The manifest's FPS estimate of the settings, or null.
    pub estimate: Value,
    /// How much of every further gain of the rows of values in "Detail" counts, 0 to 1.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub overlap: Option<f64>,
    /// The manifest's `exact`: the rows that can be set to a number. Left out without any.
    #[serde(skip_serializing_if = "Value::is_null")]
    pub exact: Value,
    /// Row -> choice -> percent, for the rows of `with_figures`, under the page's names. A 0 is a figure too.
    pub row_figures: BTreeMap<String, BTreeMap<String, RowFigure>>,
    /// What the settings give by themselves, measured, percent. None: the pack has no such figure.
    pub config: Option<f64>,
    /// The pack's own line on who measured its figures, and on what. None: a pack from before there was one.
    pub measured: Option<String>,
    /// The mods that have a measured figure, [name, percent], in the pack's order.
    pub figures: Vec<(String, f64)>,
    /// The mods whose figure is not of the test that `measured` speaks of: where `tested` has its own line, those it
    /// gives no figure for.
    pub elsewhere: Vec<String>,
    /// What the game has now against the plain game, as a share, by the pack's figures. None: nothing of the pack is
    /// in it.
    pub fps_now: Option<f64>,
    pub whats_new: Vec<News>,
    /// Picks from the last start that were not installed, as the page gave them.
    pub last_picks: Option<Value>,
    /// Mods the pack has renamed, [the name before, the name now].
    pub renamed: Vec<(String, String)>,
    /// The "Start clean" switch of the first start. None: there is none to show.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub clean: Option<CleanStart>,
}

/// The "Start clean" switch: the setup it stands in is as the switch starts, `other` is the same PC with the switch the
/// other way.
#[derive(Serialize, Debug, Clone)]
pub struct CleanStart {
    pub on: bool,
    pub other: Box<Setup>,
}

/// The pack's mod list, as the page draws it.
fn mod_list(manifest: &Value) -> Vec<ModInfo> {
    state::listed_mods(manifest)
        .into_iter()
        .map(|m| ModInfo {
            tip: pack::short_text(&m),
            group: group_of(&m),
            fps: fps_of(&m),
            tab: tab_of(&m, "mods"),
            about: long_text(manifest, &m),
            start: m.default,
            recommended: match recommended(&m) {
                Some(false) => None,
                _ => Some(m.default),
            },
            at: shapes(&m),
            name: m.name,
        })
        .collect()
}

/// The mod's `recommended`, None when it says nothing.
fn recommended(m: &ModEntry) -> Option<bool> {
    prop(&m.raw, "recommended").and_then(Value::as_bool)
}

/// The mod's `recommendedAt`: shapes such as "4:3". Anything else in it is left out.
fn shapes(m: &ModEntry) -> Vec<String> {
    let whole = |s: &str| !s.is_empty() && s.len() < 4 && s.bytes().all(|b| b.is_ascii_digit());
    ps::list(prop(&m.raw, "recommendedAt"))
        .into_iter()
        .filter_map(Value::as_str)
        .filter(|s| {
            s.split_once(':')
                .is_some_and(|(w, h)| whole(w) && whole(h) && h != "0")
        })
        .map(str::to_string)
        .collect()
}

/// The description, for the window's foot. A pack without `rows` is older than 6.6.0: its descriptions were
/// written for another window, and the short texts are used instead.
fn long_text(manifest: &Value, m: &ModEntry) -> String {
    match prop(manifest, "rows") {
        Some(_) => m.description.clone(),
        None => String::new(),
    }
}

/// Where the window lists a mod: `section`, else its category (which also orders the install).
fn group_of(m: &ModEntry) -> &'static str {
    let mut category = str_of(prop(&m.raw, "section"));
    if category.is_empty() {
        category = str_of(prop(&m.raw, "category"));
    }
    if category.is_empty() {
        category = str_of(prop(&m.raw, "group"));
    }
    match category.as_str() {
        "fps" => "fps",
        "fixes" | "fix" => "fix",
        "extras" => "extras",
        _ => "qol",
    }
}

fn tab_of(m: &ModEntry, default: &'static str) -> &'static str {
    let tab = str_of(prop(&m.raw, "tab"));
    ["mods", "map", "graphics", "sound"]
        .into_iter()
        .find(|t| *t == tab)
        .unwrap_or(default)
}

/// `fpsKind` of a mod or a position.
fn is_measured(v: &Value) -> bool {
    eq_ci(&quality::text(v, "fpsKind"), "measured")
}

/// The gain as a row shows it: "" for none, "0" for one that was measured as nothing, "~" in front of an estimate.
fn fps_of(m: &ModEntry) -> String {
    let gain = str_of(prop(&m.raw, "fps"));
    let measured = is_measured(&m.raw);
    if number(gain.trim_start_matches('~').trim_end_matches('%')) == Some(0.0) || gain.is_empty() {
        (if measured && !gain.is_empty() { "0" } else { "" }).into()
    } else if measured || gain.starts_with('~') {
        gain
    } else {
        format!("~{gain}")
    }
}

fn map_mods(manifest: &Value) -> MapMods {
    let of = |m: Option<ModEntry>| {
        m.map(|m| MapMod {
            fps: prop(&m.raw, "fps").map(|_| fps_of(&m)),
            about: long_text(manifest, &m),
            recommended: recommended(&m),
            name: m.name,
        })
        .unwrap_or_default()
    };
    MapMods {
        low: of(variants::snow_mod(manifest)),
        light: of(maps::lighting_mod(manifest)),
    }
}

/// The ids a mod with `choiceVariants` can have.
fn choice_ids(m: &ModEntry) -> Vec<String> {
    let mut ids = variants::variant_keys(m, "choiceVariants");
    if !ids.is_empty() {
        ids.push(variants::base_choice(m));
    }
    ids
}

/// The rows of choices: a mod with a `choice` text and files to choose from.
pub(crate) fn choice_mods(manifest: &Value) -> Vec<ChoiceMod> {
    let mut mods = state::listed_mods(manifest);
    mods.extend(variants::voice_mod(manifest));
    mods.iter().filter_map(|m| choice_mod(manifest, m)).collect()
}

fn choice_mod(manifest: &Value, m: &ModEntry) -> Option<ChoiceMod> {
    let choice = prop(&m.raw, "choice").filter(|c| c.is_object())?;
    let keys = |table| variants::variant_keys(m, table);
    let voice = variants::is_voice_mod(m);
    // the id of the row, the ids that have a file, and the id of the mod's own file
    let (id, mut ids, own): (String, Vec<String>, &str) = if voice {
        let pcts = variants::voice_pcts(m).iter().map(u32::to_string).collect();
        ("voice".into(), pcts, "100")
    } else if !keys("flashVariants").is_empty() {
        ("flash".into(), keys("flashVariants"), "full")
    } else if !keys("widthVariants").is_empty() {
        let widths = keys("widthVariants")
            .iter()
            .map(|k| k.trim_end_matches('x').to_string())
            .collect();
        ("thick".into(), widths, "1.5")
    } else if !keys("choiceVariants").is_empty() {
        (format!("opt:{}", m.name), keys("choiceVariants"), "base")
    } else {
        return None;
    };
    let base = Some(str_of(prop(choice, "base")))
        .filter(|b| !b.is_empty())
        .unwrap_or_else(|| own.to_string());
    ids.push(base.clone());
    let off = !voice && prop(choice, "off").is_some_and(|v| ps::truthy(Some(v)));

    let mut options: Vec<Value> = ps::list(prop(choice, "options"))
        .into_iter()
        .filter(|o| {
            let id = str_of(prop(o, "id"));
            ids.contains(&id) || (off && id == "off")
        })
        .cloned()
        .collect();
    let has = |options: &[Value], id: &str| options.iter().any(|o| str_of(prop(o, "id")) == id);
    // a file without a text of its own is still offered, under its id
    let mut added = false;
    for id in &ids {
        if !has(&options, id) {
            options.push(json!({ "id": id, "label": id, "tip": "" }));
            added = true;
        }
    }
    if off && !has(&options, "off") {
        options.insert(0, json!({ "id": "off", "label": "Off", "tip": "" }));
    }
    let size = |o: &Value| number(&str_of(prop(o, "id"))).unwrap_or(-1.0);
    // the voice slider goes from quiet to loud; an added outline width takes its place by size
    if voice || (added && id == "thick") {
        options.sort_by(|a, b| size(a).total_cmp(&size(b)));
    }
    // the page holds the voice volume as a number
    let value = |id: &str| match id.parse::<u64>() {
        Ok(n) if voice => json!(n),
        _ => json!(id),
    };
    if voice {
        for o in &mut options {
            let number = value(&str_of(prop(o, "id")));
            o["id"] = number;
        }
    }
    let rec = str_of(prop(choice, "rec"));
    let rec = if ids.contains(&rec) || (off && rec == "off") {
        rec
    } else {
        base.clone()
    };
    Some(ChoiceMod {
        id,
        name: Some(str_of(prop(choice, "name")))
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| m.name.clone()),
        about: Some(str_of(prop(choice, "about")))
            .filter(|a| !a.is_empty())
            .unwrap_or_else(|| pack::short_text(m)),
        tab: tab_of(m, if voice { "sound" } else { "mods" }),
        group: group_of(m),
        more: long_text(manifest, m),
        rec: value(&rec),
        recommended: recommended(m) != Some(false),
        base: value(&base),
        off,
        options,
        mod_name: m.name.clone(),
    })
}

/// The graphics controls the window shows as a switch. One without both positions is left out.
fn switches(manifest: &Value) -> Vec<&Value> {
    quality::controls(manifest)
        .into_iter()
        .filter(|c| prop(c, "switch").and_then(Value::as_bool) == Some(true))
        .filter(|c| position(c, "off").is_some() && position(c, "on").is_some())
        .collect()
}

/// The positions of a switch that has more than its two: empty for an ordinary one.
fn choices_of(control: &Value) -> Vec<&Value> {
    let all = quality::positions(control);
    if all.len() > 2 { all } else { Vec::new() }
}

/// The controls with a `tab` of their own.
fn steps(manifest: &Value) -> Vec<&Value> {
    quality::controls(manifest)
        .into_iter()
        .filter(|c| {
            let placed = !quality::text(c, "tab").is_empty() || quality::is_detail(c);
            placed && prop(c, "switch").is_none()
        })
        .collect()
}

fn step_rows(manifest: &Value) -> Vec<Steps> {
    let step = |p: &Value| Step {
        id: quality::text(p, "id"),
        label: quality::text(p, "label"),
        tip: quality::text(p, "tip"),
        end: prop(p, "end").and_then(Value::as_bool) == Some(true),
    };
    steps(manifest)
        .into_iter()
        .map(|c| Steps {
            id: quality::text(c, "id"),
            name: quality::text(c, "name"),
            tip: quality::text(c, "tip"),
            tab: match quality::is_detail(c) {
                true => "detail".into(),
                false => quality::text(c, "tab"),
            },
            start: quality::text(c, "default"),
            positions: quality::positions(c).into_iter().map(step).collect(),
        })
        .collect()
}

fn position<'a>(control: &'a Value, id: &str) -> Option<&'a Value> {
    quality::positions(control)
        .into_iter()
        .find(|p| quality::text(p, "id") == id)
}

/// The draw distance in the game, where it is a number of the player's picking: on the pack's stretch, and not the
/// one a named choice stands for.
fn own_distance(manifest: &Value, ctx: &Context) -> Option<(Stretch, f64)> {
    let s = exact::of(manifest, "farz")?;
    let n: f64 = ctx.user_gi.get("r_farz")?.trim().parse().ok()?;
    (s.on_step(n) && s.named(n).is_none()).then_some((s, n))
}

/// The figure of a control that stands on an exact number, "=n". None: it doesn't. `Some(None)`: no figure.
fn own_figure(manifest: &Value, control: &Value, pick: &str) -> Option<Option<f64>> {
    let id = quality::text(control, "id");
    let n = exact::of(manifest, &id)?.picked(pick)?;
    let default = quality::text(control, "default");
    let points = exact::measured(manifest, &id, &|choice| {
        if choice == default {
            Some(0.0)
        } else {
            position(control, choice).and_then(figure_of)
        }
    });
    Some(exact::on_line(&points, n))
}

/// The named choices of the draw distance that the pack adds beside 6000 (`rows.farz.named`).
fn named_distances(manifest: &Value) -> Vec<&Value> {
    let named = prop(manifest, "rows")
        .and_then(|r| prop(r, "farz"))
        .and_then(|f| prop(f, "named"));
    ps::list(named)
}

/// The number of such a choice.
fn distance_of(manifest: &Value, id: &str) -> Option<f64> {
    named_distances(manifest)
        .into_iter()
        .any(|p| quality::text(p, "id") == id)
        .then_some(())?;
    let s = exact::of(manifest, "farz")?;
    s.at.iter().find(|a| a.0 == id).map(|a| a.1)
}

/// The such choice that the line `value` is.
fn named_distance(manifest: &Value, value: &str) -> Option<String> {
    let ids = named_distances(manifest)
        .into_iter()
        .map(|p| quality::text(p, "id"));
    ids.into_iter()
        .find(|id| distance_of(manifest, id).is_some_and(|n| ps::same_value(&exact::text(n), value)))
}

/// What the two lines of the draw distance give at 6000, percent over the game's own.
fn far_share(manifest: &Value) -> f64 {
    let estimate = prop(manifest, "estimate");
    let share = |key: &str| estimate.and_then(|e| prop(e, key)).and_then(percent);
    [share("farz"), share("ext")].into_iter().flatten().sum()
}

/// What was measured for the draw distance, against 6000. The game's own is the figure of 6000 turned round.
fn distance_points(manifest: &Value) -> Vec<(f64, f64)> {
    let far = far_share(manifest);
    exact::measured(manifest, "farz", &|choice| match choice {
        FAR => Some(0.0),
        "default" => Some(100.0 * (100.0 / (100.0 + far) - 1.0)),
        _ => named_distances(manifest)
            .into_iter()
            .find(|p| quality::text(p, "id") == choice)
            .and_then(figure_of),
    })
}

/// The two percentages one after the other.
fn over(a: f64, b: f64) -> f64 {
    100.0 * ((1.0 + a / 100.0) * (1.0 + b / 100.0) - 1.0)
}

/// The rows of values in "Detail".
fn detail(manifest: &Value) -> Vec<&Value> {
    steps(manifest)
        .into_iter()
        .filter(|c| quality::is_detail(c))
        .collect()
}

/// A percentage that can be multiplied with.
fn percent(v: &Value) -> Option<f64> {
    v.as_f64().filter(|v| v.is_finite() && *v > -100.0)
}

/// `fps` of a position. A 0 was measured too.
fn figure_of(position: &Value) -> Option<f64> {
    number(&quality::text(position, "fps")).filter(|v| *v > -100.0)
}

/// The rows whose choices can each have a figure, by their id, with the name on the page and what is picked.
fn with_figures(c: &Choices) -> [(&'static str, &'static str, String); 6] {
    // there is no snow to pick without the map it lies on
    let snow = if c.low == "on" {
        c.snow.clone()
    } else {
        String::new()
    };
    [
        (
            "textures",
            "Texture resolution (mip bias)",
            str_of(Some(&c.textures)),
        ),
        ("filter", "Filtering", c.filter.clone()),
        ("shader", "Shader detail", c.shader.clone()),
        ("snow", "Snow", snow),
        ("hide", "Hideout fix", c.hide.clone()),
        ("light", "Lighting", c.light.clone()),
    ]
}

/// Whether the choice needs no figure: it is what the pack's own figures were measured with, or only leaves out a mod.
fn packs_own(row: &str, pick: &str) -> bool {
    matches!(
        (row, pick),
        ("textures", "4")
            | ("filter", "bi")
            | ("shader", "low")
            | ("snow", "" | "ground")
            | ("hide", "on")
            | ("light", "brighter" | "game")
    )
}

fn row_figures(manifest: &Value) -> BTreeMap<String, BTreeMap<String, RowFigure>> {
    let mut out: BTreeMap<String, BTreeMap<String, RowFigure>> = BTreeMap::new();
    let mut put = |row: &str, choice: String, figure: Option<f64>, measured: bool| {
        if let Some(fps) = figure {
            let figure = RowFigure { fps, measured };
            out.entry(row.into()).or_default().insert(choice, figure);
        }
    };
    for control in quality::controls(manifest) {
        let id = quality::text(control, "id");
        if !["textures", "filter", "shader"].contains(&id.as_str()) {
            continue;
        }
        for p in quality::positions(control) {
            let at = quality::text(p, "id");
            let choice = match MIP.iter().find(|m| id == "textures" && m.0 == at) {
                Some(mip) => mip.1.to_string(),
                None => at,
            };
            put(&id, choice, figure_of(p), is_measured(p));
        }
    }
    for control in switches(manifest) {
        let row = format!("see-{}", quality::text(control, "id"));
        for p in choices_of(control) {
            put(&row, quality::text(p, "id"), figure_of(p), is_measured(p));
        }
    }
    for control in detail(manifest) {
        let row = format!("see-{}", quality::text(control, "id"));
        for p in quality::positions(control) {
            put(&row, quality::text(p, "id"), figure_of(p), is_measured(p));
        }
    }
    // the row's figures are against the plain game: a step's comes on top of 6000's
    let estimate = prop(manifest, "estimate");
    let share = |key: &str| estimate.and_then(|e| prop(e, key)).and_then(percent);
    let far = [share("farz"), share("ext")].into_iter().flatten().sum::<f64>();
    for p in named_distances(manifest) {
        let figure = figure_of(p).map(|f| over(far, f));
        put("farz", quality::text(p, "id"), figure, is_measured(p));
    }
    let rows = prop(manifest, "measured").and_then(|m| prop(m, "rows"));
    for (row, choices) in quality::MEASURED_ROWS {
        for choice in choices {
            let figure = rows.and_then(|r| prop(r, row)).and_then(|r| prop(r, choice));
            let figure = number(&str_of(figure)).filter(|v| *v > -100.0);
            put(row, (*choice).into(), figure, true);
        }
    }
    out
}

/// The mods with a figure that `tested.mods` doesn't have, by name. None without a line of `tested`'s own: the
/// pack's older line then says whose the figures are.
fn elsewhere(manifest: &Value) -> Vec<String> {
    let tested = prop(manifest, "tested");
    if tested.and_then(|t| prop(t, "measured")).is_none() {
        return Vec::new();
    }
    let here = tested.and_then(|t| prop(t, "mods"));
    gain::averages(manifest)
        .into_iter()
        .map(|(name, _)| name)
        .filter(|name| {
            !ModEntry::all(manifest)
                .iter()
                .any(|m| m.name == *name && here.and_then(|h| h.get(&m.file)).is_some())
        })
        .collect()
}

/// `tested.config` of the manifest.
fn config_figure(manifest: &Value) -> Option<f64> {
    let config = prop(manifest, "tested").and_then(|t| prop(t, "config"));
    number(&str_of(config)).filter(|v| *v > -100.0)
}

fn switch_rows(manifest: &Value) -> Vec<Switch> {
    let tip =
        |control: &Value, id| position(control, id).map_or_else(String::new, |p| quality::text(p, "tip"));
    switches(manifest)
        .into_iter()
        .map(|c| Switch {
            id: quality::text(c, "id"),
            name: quality::text(c, "name"),
            tip: quality::text(c, "tip"),
            off: tip(c, "off"),
            on: tip(c, "on"),
            fps: position(c, "on").and_then(figure_of),
            choices: choices_of(c)
                .into_iter()
                .map(|p| SwitchChoice {
                    id: quality::text(p, "id"),
                    label: quality::text(p, "label"),
                    tip: quality::text(p, "tip"),
                })
                .collect(),
        })
        .collect()
}

/// Whether gameinfo.gi in the game has every line of this position.
fn written(ctx: &Context, position: &Value) -> bool {
    stand(ctx, prop(position, "gameinfo"))
}

/// Whether gameinfo.gi in the game has all these lines. null: it must not have the line.
fn stand(ctx: &Context, lines: Option<&Value>) -> bool {
    lines.and_then(Value::as_object).is_some_and(|lines| {
        !lines.is_empty()
            && lines.iter().all(|(name, value)| {
                let there = ctx.user_gi.get(name);
                match value {
                    Value::Null => there.is_none(),
                    _ => there.is_some_and(|v| ps::same_value(v, &str_of(Some(value)))),
                }
            })
    })
}

/// The number of the mod's own version (`version` in the manifest), 1 without one.
fn mod_version(m: &ModEntry) -> u64 {
    prop(&m.raw, "version").and_then(Value::as_u64).unwrap_or(1)
}

/// Why a mod of the player's own starts switched off, "" when it starts on. With the pack in the game it was
/// kept or put there by the player, so only a file that can't be read starts off.
fn why_off(s: &Slot, installed: bool) -> String {
    let under = |folder: &str| {
        s.paths
            .keys()
            .any(|p| p.split_once('/').is_some_and(|(first, _)| eq_ci(first, folder)))
    };
    if !addons::starts_off(s, installed) {
        String::new()
    } else if !s.readable {
        t("This file can't be read. It may be damaged.").into()
    } else if under("scripts") {
        t("Off because it changes game data, which doesn't work on servers.").into()
    } else if under("maps") {
        t("Off because it changes the map.").into()
    } else {
        // the pack's mods by the names the window gives them
        match s.pack_overlap.as_slice() {
            [a] => tf!("Off because {a} changes the same files.", a = t(a)),
            [a, b] => tf!(
                "Off because {a} and {b} change the same files.",
                a = t(a),
                b = t(b)
            ),
            [a, b, ..] => tf!(
                "Off because {a}, {b} and more change the same files.",
                a = t(a),
                b = t(b)
            ),
            [] => unreachable!(),
        }
    }
}

/// The player's own mods with the names the page knows them by, which are made unique.
pub(crate) fn skins(ctx: &Context) -> Vec<(String, Skin)> {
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
            let why = why_off(s, !ctx.first_install);
            let skin = Skin {
                name,
                file: s.name.trim_end_matches("_dir.vpk").to_string(),
                note: rest,
                recommended: why.is_empty(),
                why,
                title: String::new(),
                about: String::new(),
                source: "",
                hud: own_names::hud(s),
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
    if let Some(keep) = c.own.get("scale")
        && low_scale(&w).is_some()
    {
        w.keep_mine.insert(SCALE_ROW, *keep);
    }
    let offered =
        |m: Option<ModEntry>, table: &str| m.map(|m| variants::variant_keys(&m, table)).unwrap_or_default();
    let flashes = offered(variants::flash_mod(manifest), "flashVariants");
    if c.flash == "full" || flashes.contains(&c.flash) {
        w.flash_mode = c.flash.clone();
    }
    let width = format!("{}x", c.thick);
    if width == "1.5x" || offered(variants::width_mod(manifest), "widthVariants").contains(&width) {
        w.outline_width = width;
    }
    let choices: Vec<(String, String)> = w
        .listed
        .iter()
        .filter_map(|m| {
            let id = c.options.get(&m.name).filter(|id| choice_ids(m).contains(id))?;
            Some((m.file.clone(), id.clone()))
        })
        .collect();
    for (file, id) in choices {
        w.options.insert(&file, id);
    }
    if c.light != "sol" || w.sol == SolOffer::Enabled {
        set(&mut w.lighting, &c.light, &["game", "brighter", "sol"]);
    }
    if maps::sol_colors(manifest)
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

    // "=n" is checked against the pack's stretch where it is written
    let textures = MIP
        .iter()
        .find(|m| c.textures.as_u64() == Some(m.1))
        .map(|m| m.0)
        .or_else(|| c.textures.as_str().filter(|t| t.starts_with('=')))
        .unwrap_or("yours");
    // a switch or a row of steps the page says nothing about stays as found
    let see = switches(manifest)
        .into_iter()
        .chain(steps(manifest))
        .filter_map(|x| {
            let id = quality::text(x, "id");
            let pick = c.see.get(&id)?;
            Some((id, pick.as_str()))
        });
    let named = [
        ("textures".to_string(), textures),
        ("filter".to_string(), c.filter.as_str()),
        ("shader".to_string(), c.shader.as_str()),
    ];
    for (control, position) in named.into_iter().chain(see) {
        let offered = quality::controls(manifest)
            .into_iter()
            .filter(|x| str_of(prop(x, "id")) == control)
            .any(|x| {
                quality::positions(x)
                    .iter()
                    .any(|p| str_of(prop(p, "id")) == position)
            })
            || position.starts_with('=')
            || (position == "yours" && w.quality_yours.contains(&control));
        if offered {
            w.quality.insert(&control, position.to_string());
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
    // The line for the map's extents goes with the distance: without r_farz the game takes the distance from it,
    // and the pack's 3500 would then draw less than 6000 does.
    let modes = match c.farz.as_str() {
        "default" => Some(("off", "off")),
        "keep" if w.farz_keep.is_some() => {
            let same = w.mapext_keep.is_none() && ctx.user_gi.contains("r_mapextents");
            Some(("keep", if same { "rec" } else { "keep" }))
        }
        FAR => Some(("rec", "rec")),
        named if distance_of(manifest, named).is_some() => {
            w.farz_own = distance_of(manifest, named).map(exact::text);
            Some(("own", "rec"))
        }
        // with r_farz set the game doesn't use the map's extents: they are as with 6000
        own if own.starts_with('=') => {
            w.farz_own = Some(own[1..].to_string());
            Some(("own", "rec"))
        }
        _ => None,
    };
    if let Some((distance, extents)) = modes {
        w.farz_mode = distance.into();
        w.mapext_mode = extents.into();
    }
    let pcts = variants::voice_mod(manifest).map(|m| variants::voice_pcts(&m));
    if c.voice == 100 || pcts.is_some_and(|p| p.contains(&c.voice)) {
        w.voice_pct = c.voice;
    }
    w.bind_on = c.bind == "on";
    set(&mut w.icons, &c.heroicons, &["game", "small", "large"]);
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

/// The player's render scale, when it is a number below 1.
fn low_scale(w: &Window) -> Option<String> {
    let row = w.rows.iter().find(|r| eq_ci(&r.id, SCALE_ROW))?;
    number(&row.mine).filter(|v| *v < 1.0)?;
    Some(row.mine.clone())
}

fn keeps_scale(w: &Window) -> Option<bool> {
    low_scale(w).map(|_| w.keep_mine.iter().any(|(k, v)| eq_ci(k, SCALE_ROW) && *v))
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
pub(crate) fn record_id(ctx: &Context) -> String {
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
