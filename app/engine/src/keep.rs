//! The small things around an install: the game's folder, picks kept for the next start, the Start menu entry and the
//! folders the window shows.
use crate::{Engine, caught, same::same};
use dlpack_model::action::Place;
use dlpack_model::setup::OwnName;
use dlpack_shell::run;
use dlpack_shell::shortcut::StartMenu;
use serde_json::Value;
use std::path::{Path, PathBuf};

impl Engine {
    /// The game folder in use, where the folder picker opens. The outer None: there is no pack to read yet, so no
    /// folder can be picked either.
    pub fn game(&self) -> Result<Option<Option<PathBuf>>, String> {
        self.session(|s| s.game.clone())
    }

    /// Another game folder. The error says why it is not the game's.
    pub fn choose_folder(&self, picked: &Path) -> Result<(), String> {
        self.session(|s| s.choose(picked))?.unwrap_or(Ok(()))
    }

    /// Keeps the picks that are not installed yet for the next start. None: there are none.
    pub fn keep_picks(&self, picks: Option<&Value>) -> Result<(), String> {
        self.session(|s| s.keep_picks(picks)).map(|_| ())
    }

    /// Reads the player's own mods that have not been read, and says how each one is shown. Big files take a
    /// while.
    pub fn own_names(&self) -> Result<Vec<OwnName>, String> {
        let names = self.session(|s| s.own_names())?.unwrap_or_default();
        same(&names)
    }

    /// Keeps the name the player typed for the mod `pakNN`, "" for the found one, and says how each is shown then.
    pub fn keep_name(&self, file: &str, text: &str) -> Result<Vec<OwnName>, String> {
        let names = self.session(|s| s.keep_name(file, text))?.unwrap_or_default();
        same(&names)
    }

    /// Whether the app is in the Start menu: "in" or "out". None where the window has nothing to offer.
    pub fn start_menu(&self) -> Result<Option<String>, String> {
        let menu = self.menu.as_ref();
        caught(|| menu.and_then(StartMenu::state).map(str::to_string))
    }

    /// Puts the app into the Start menu or takes it out. Gives what is so afterwards.
    pub fn set_start_menu(&self, on: bool) -> Result<Option<String>, String> {
        let Some(menu) = &self.menu else {
            return Ok(None);
        };
        Ok(caught(|| menu.set(on))??.map(str::to_string))
    }

    /// The backup folder, or the log of the installs in it.
    pub fn place(&self, place: Place) -> Result<Option<PathBuf>, String> {
        let backup = self.session(|s| s.env.backup_root.clone())?;
        Ok(backup.map(|dir| match place {
            Place::Backup => dir,
            Place::Log => dir.join(run::LOG_NAME),
        }))
    }

    /// Shows it in Explorer or Notepad, when it is there.
    pub fn open(&self, place: Place) -> Result<(), String> {
        let Some(path) = self.place(place)?.filter(|p| p.exists()) else {
            return Ok(());
        };
        show(&path)
    }
}

#[cfg(windows)]
fn show(path: &Path) -> Result<(), String> {
    let system = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_default());
    let program = if path.is_dir() {
        system.join("explorer.exe")
    } else {
        system.join(r"System32\notepad.exe")
    };
    let shown = std::process::Command::new(program).arg(path).spawn();
    shown.map(|_| ()).map_err(|e| e.to_string())
}

#[cfg(not(windows))]
fn show(_: &Path) -> Result<(), String> {
    Ok(())
}
