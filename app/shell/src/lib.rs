//! Deadlock Pack's window, apart from the window itself: what it shows and what it can ask for.
//! src/main.rs puts a Tauri window on top of it.

#[allow(dead_code)]
mod changelog;
pub mod pack;
#[allow(dead_code)]
mod pc;
pub mod run;
pub mod setup;
pub mod update;

use std::path::{Path, PathBuf};

/// The folder for what the app downloads: the practice folder, else %LOCALAPPDATA%\DeadlockPack.
pub fn store(sandbox: Option<&Path>) -> Option<update::Store> {
    let dir = match sandbox {
        Some(dir) => std::path::absolute(dir).ok()?,
        None => {
            PathBuf::from(std::env::var_os("LOCALAPPDATA").filter(|v| !v.is_empty())?).join("DeadlockPack")
        }
    };
    Some(update::Store::new(dir))
}

/// The pack to start with: the one inside the program, else a folder next to it, unless a newer one has been
/// downloaded since.
pub fn pack_dir(store: Option<&update::Store>) -> Result<PathBuf, String> {
    let own = match store {
        Some(store) => pack::Pack::unpack(&store.packs()),
        None => Ok(None),
    };
    let own = match own {
        Ok(Some(dir)) => Some(dir),
        Ok(None) => pack::Pack::find(),
        // a downloaded pack can still be used
        Err(e) => {
            let downloaded = store.and_then(|s| s.newer_pack("0.0.0"));
            return downloaded.ok_or(e);
        }
    };
    let version = own
        .as_ref()
        .and_then(|d| pack::Pack::load(d).ok())
        .map(|p| p.version);
    let downloaded = store.and_then(|s| s.newer_pack(version.as_deref().unwrap_or("0.0.0")));
    downloaded.or(own).ok_or_else(|| "No pack was found.".to_string())
}
