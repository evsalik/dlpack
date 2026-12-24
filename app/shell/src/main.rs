//! Deadlock Pack Installer: the program. It fetches the mods, reads the PC and shows the window.
//!
//! --pack <dir>      a pack folder to use instead of the downloaded mods (nothing is fetched)
//! --game <dir>      the Deadlock folder (default: found through Steam)
//! --sandbox <dir>   a practice folder (game\ and steam\ inside): nothing outside it is written
//! --bench <file>    write how long the window took to appear, then close
//! --open <what>     a panel to open once the window is up
//! --scale <factor>  draw as at a larger Windows scaling
//! --remove-shortcut takes the app's entry out of the Start menu and ends, without a window (0: it is out)
//!
//! An update adds, for the new version: --drawn <file> (where to say the window is up) and --at x,y (where to open).
#![windows_subsystem = "windows"]

use dlpack_shell::setup::Options;
use std::path::PathBuf;
use std::time::Instant;

#[cfg(window)]
mod desktop;
#[cfg(not(window))]
mod headless;
#[cfg(all(feature = "static-loader", windows, target_env = "gnu"))]
mod loader;

#[cfg_attr(not(window), allow(dead_code))]
pub struct Args {
    pub options: Options,
    pub pack: Option<PathBuf>,
    pub bench: Option<PathBuf>,
    pub open: Option<String>,
    pub scale: f64,
    pub drawn: Option<PathBuf>,
    pub at: Option<(i32, i32)>,
}

fn args() -> Args {
    let mut a = Args {
        options: Options::default(),
        pack: None,
        bench: None,
        open: None,
        scale: 1.0,
        drawn: None,
        at: None,
    };
    let mut it = std::env::args_os().skip(1);
    while let Some(flag) = it.next() {
        let mut value = || it.next().map(PathBuf::from);
        match flag.to_string_lossy().as_ref() {
            "--pack" => a.pack = value(),
            "--game" => a.options.game = value(),
            "--sandbox" => a.options.sandbox = value(),
            "--bench" => a.bench = value(),
            "--drawn" => a.drawn = value(),
            "--at" => {
                a.at = value().and_then(|v| {
                    let (x, y) = v.to_str()?.split_once(',')?;
                    Some((x.parse().ok()?, y.parse().ok()?))
                })
            }
            "--open" => {
                a.open = value()
                    .map(|v| v.display().to_string())
                    .filter(|v| v.len() < 16 && v.chars().all(|c| c.is_ascii_lowercase()))
            }
            "--scale" => {
                a.scale = value()
                    .and_then(|v| v.to_str().and_then(|v| v.parse().ok()))
                    .filter(|v: &f64| (1.0..=2.0).contains(v))
                    .unwrap_or(1.0)
            }
            _ => {}
        }
    }
    a
}

fn main() {
    let started = Instant::now();
    if std::env::args_os().any(|a| a == "--remove-shortcut") {
        let practice = args().options.sandbox.is_some();
        let done = practice || dlpack_shell::shortcut::remove().is_ok();
        std::process::exit(i32::from(!done));
    }
    #[cfg(window)]
    desktop::run(args(), started);
    #[cfg(not(window))]
    {
        let _ = started;
        headless::run(args());
    }
}
