//! What outlasts the window besides the notes of the last install: the game folder the player pointed at, and picks
//! that were not installed yet. Both lie beside state.json. Here is also what happens when the game has dropped the
//! pack: after a game update, or with an emptied addons folder, it loads none of it.
use crate::pc;
use crate::setup::{Choices, Session, choice_mods, record_id};
use dlpack_core::addons::SlotKind;
use dlpack_core::context::{self, Context};
use dlpack_core::exact;
use dlpack_core::ps::{self, eq_ci, prop, str_of};
use dlpack_core::state::{SolOffer, Window};
use dlpack_words::tf;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

const FOLDER: &str = "game-folder.txt";
const PICKS: &str = "last-picks.json";

/// The game folder picked in an earlier start, while the game is still there.
pub fn folder(dir: &Path) -> Option<PathBuf> {
    let text = ps::read_text(&dir.join(FOLDER))?;
    let game = PathBuf::from(text.trim());
    (game.is_absolute() && context::is_game_folder(&game)).then_some(game)
}

/// Remembers a picked folder. The one the app finds by itself needs no note: that search also finds the game again
/// when Steam has moved it.
fn keep_folder(dir: &Path, game: &Path, found: Option<PathBuf>) {
    let file = dir.join(FOLDER);
    if found.is_some_and(|f| eq_ci(&ps::show(&f), &ps::show(game))) {
        let _ = std::fs::remove_file(file);
    } else if let Some(text) = game.to_str() {
        let _ = std::fs::create_dir_all(dir);
        let _ = std::fs::write(file, text);
    }
}

/// Why a picked folder is not the game's.
pub fn why_not(picked: &Path) -> String {
    let name = picked
        .file_name()
        .map_or_else(|| ps::show(picked), |n| n.to_string_lossy().into_owned());
    if ps::pj(picked, "game/citadel").is_dir() {
        // what an uninstalled game leaves behind: the mods
        tf!(
            "The game's files are missing in \"{name}\". Install Deadlock in Steam first.",
            name = name
        )
    } else {
        tf!(
            "\"{name}\" is not Deadlock's folder: there is no game\\citadel in it.",
            name = name
        )
    }
}

/// Which install is in the game. The record says what was picked, so two installs can write the same one: the time
/// it was written tells them apart.
fn install_id(ctx: &Context) -> String {
    let written = ctx
        .citadel
        .join("deadlockpack_install.json")
        .metadata()
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |t| t.as_millis());
    format!("{}-{written}", record_id(ctx))
}

fn pack_mods_there(ctx: &Context) -> bool {
    ctx.scan.slots.iter().any(|s| s.kind == SlotKind::Pack)
}

/// The picks right after an install, as they are noted. `found` reads an addons folder without any of the pack's mods
/// as one that lost them; here it is what was picked.
pub(crate) fn noted(ctx: &Context, mut picks: Choices) -> Choices {
    // the player's own mods are theirs, whatever happens to the pack
    picks.skins.clear();
    if !pack_mods_there(ctx) {
        picks.mods.values_mut().for_each(|on| *on = false);
        picks.low = "off".into();
        if picks.light == "brighter" {
            picks.light = "game".into();
        }
    }
    picks
}

impl Session {
    pub(crate) fn kept_in(&self) -> Option<PathBuf> {
        Some(self.state_file()?.parent()?.to_path_buf())
    }

    /// The folder picked in an earlier start, else the one Steam knows.
    pub(crate) fn find_game(&self) -> Option<PathBuf> {
        self.kept_in()
            .and_then(|d| folder(&d))
            .or_else(|| pc::find_game(self.env.steam_path.as_deref()))
    }

    pub(crate) fn remember_folder(&self, game: &Path) {
        if let Some(dir) = self.kept_in() {
            keep_folder(&dir, game, pc::find_game(self.env.steam_path.as_deref()));
        }
    }

    /// Keeps what is picked and not installed for the next start, in the page's own shape. None: nothing is.
    pub fn keep_picks(&self, picks: Option<&Value>) {
        let (Some(dir), Some(ctx)) = (self.kept_in(), &self.ctx) else {
            return;
        };
        let file = dir.join(PICKS);
        match picks.filter(|p| p.is_object()) {
            Some(picks) => {
                let note =
                    json!({ "game": ps::show(&ctx.game_path), "install": install_id(ctx), "picks": picks });
                let _ = std::fs::create_dir_all(&dir);
                let _ = std::fs::write(file, note.to_string());
            }
            None => {
                let _ = std::fs::remove_file(file);
            }
        }
    }

    /// The picks kept from the last start. Not after any install since then, whoever made it, and not for another
    /// game folder: they were made on top of what was in the game.
    pub(crate) fn last_picks(&self, ctx: &Context) -> Option<Value> {
        let text = ps::read_text(&self.kept_in()?.join(PICKS))?;
        let mut note: Value = serde_json::from_str(&text).ok()?;
        let fits = eq_ci(&str_of(prop(&note, "game")), &ps::show(&ctx.game_path))
            && str_of(prop(&note, "install")) == install_id(ctx);
        let mut picks = note.get_mut("picks")?.take();
        self.renamed(&mut picks);
        (fits && picks.is_object()).then_some(picks)
    }

    /// What the last install made with this app put into the game, all of it.
    fn last_install(&self, ctx: &Context) -> Option<Choices> {
        let state = self.state();
        if ctx.first_install || str_of(prop(&state, "record")) != record_id(ctx) {
            return None;
        }
        serde_json::from_value(prop(&state, "last")?.clone()).ok()
    }

    /// The pack was installed here, but the game loads none of its mods. "gameinfo": Valve's gameinfo.gi is back, as
    /// after a game update or Steam's file check. "mods": they are gone from the addons folder. "": neither.
    pub(crate) fn dropped(&self, ctx: &Context) -> &'static str {
        if ctx.first_install {
            ""
        } else if ctx.gameinfo_is_stock {
            "gameinfo"
        } else if !pack_mods_there(ctx)
            && self
                .last_install(ctx)
                .is_some_and(|c| c.mods.values().any(|on| *on))
        {
            // without the notes nobody can tell whether there were any
            "mods"
        } else {
            ""
        }
    }

    /// Where the game has dropped the pack, or was given none of its mods, the picks can't all be read from it: what
    /// the files don't say comes from the notes of the last install. Without notes the pack's own values stay.
    pub(crate) fn put_back(&self, ctx: &Context, w: &Window, p: &mut Choices) {
        let Some(last) = self.last_install(ctx) else {
            return;
        };
        if ctx.gameinfo_is_stock {
            if (0.1..=10.0).contains(&last.fov) {
                p.fov = last.fov;
            }
            if ["auto", "-1", "0", "4"].contains(&last.cpu.as_str()) {
                p.cpu = last.cpu;
            }
            // a value of the player's own ("keep") went with the file. An exact one is a pick, while the pack
            // still has a stretch for it
            let exact = exact::of(&self.pack.manifest, "farz").and_then(|s| s.picked(&last.farz));
            if last.farz == "default" || exact.is_some() {
                p.farz = last.farz;
            }
        }
        if pack_mods_there(ctx) {
            return;
        }
        for (name, on) in &mut p.mods {
            *on = last.mods.get(name).copied().unwrap_or(*on);
        }
        let rows = choice_mods(&self.pack.manifest);
        let offered = |row: &str, id: &str| {
            rows.iter().filter(|r| r.id == row).any(|r| {
                r.options
                    .iter()
                    .any(|o| str_of(prop(o, "id")) == id && id != "off")
            })
        };
        if offered("flash", &last.flash) {
            p.flash = last.flash;
        }
        if offered("thick", &last.thick) {
            p.thick = last.thick;
        }
        if offered("voice", &last.voice.to_string()) {
            p.voice = last.voice;
        }
        for (name, id) in last.options {
            if offered(&format!("opt:{name}"), &id) {
                p.options.insert(name, id);
            }
        }
        for (now, was, all) in [
            (&mut p.low, last.low, &["on", "off"][..]),
            (&mut p.snow, last.snow, &["off", "ground", "falling"]),
        ] {
            if all.contains(&was.as_str()) {
                *now = was;
            }
        }
        match last.light.as_str() {
            "game" | "brighter" if p.light != "sol" => p.light = last.light,
            "sol" if w.sol == SolOffer::Enabled => {
                p.light = last.light;
                if w.sol_versions.contains(&last.solv) {
                    p.solv = last.solv;
                }
                p.solc = last.solc;
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("dlp-keep-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn game(at: &Path) -> PathBuf {
        std::fs::create_dir_all(at.join("game/citadel")).unwrap();
        std::fs::write(at.join("game/citadel/gameinfo.gi"), "x").unwrap();
        at.to_path_buf()
    }

    #[test]
    fn a_picked_folder_is_remembered_while_the_game_is_there() {
        let root = temp("folder");
        let (a, b) = (game(&root.join("a")), game(&root.join("Игры").join("b")));
        assert_eq!(folder(&root), None);
        keep_folder(&root, &b, Some(a.clone()));
        assert_eq!(folder(&root), Some(b.clone()));
        std::fs::remove_file(b.join("game/citadel/gameinfo.gi")).unwrap();
        assert_eq!(folder(&root), None);
        game(&b);
        // the one that is found anyway needs no note, and ends an older one
        keep_folder(&root, &a, Some(a.clone()));
        assert!(!root.join(FOLDER).exists());
        std::fs::write(root.join(FOLDER), "a").unwrap();
        assert_eq!(folder(&root), None);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn says_why_a_folder_is_not_the_games() {
        let root = temp("why");
        assert!(why_not(&root).ends_with(r"is not Deadlock's folder: there is no game\citadel in it."));
        let left = root.join("Deadlock");
        std::fs::create_dir_all(left.join("game/citadel/addons")).unwrap();
        assert_eq!(
            why_not(&left),
            "The game's files are missing in \"Deadlock\". Install Deadlock in Steam first."
        );
        std::fs::remove_dir_all(root).unwrap();
    }
}
