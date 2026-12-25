//! A made-up PC in a temp folder: a game folder and Steam's, and the practice marker, so that nothing outside of it
//! is ever written. And what a window's thread would have: an engine for that PC.
use crate::common::{self, zip_bytes};
use dlpack_engine::{Engine, Start};
use dlpack_shell::setup::{MARKER, Options};
use dlpack_shell::shortcut::{Menu, StartMenu};
use dlpack_shell::update::Store;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

pub use crate::common::server::temp;

const STOCK_GI: &str = "\"GameInfo\"\r\n{\r\n\tgame\t\t\"citadel\"\r\n\tFileSystem\r\n\t{\r\n\t\tSearchPaths\r\n\t\t{\r\n\t\t\tGame\t\t\t\tcitadel\r\n\t\t\tGame\t\t\t\tcore\r\n\t\t}\r\n\t}\r\n\tEngine2\r\n\t{\r\n\t\t\"UserSettingsPathID\"\t\t\"USRLOCAL\"\r\n\t}\r\n\tConVars\r\n\t{\r\n\t\t\"fps_max\"\t\t\"400\"\r\n\t}\r\n}\r\n";

const VIDEO: [(&str, &str); 10] = [
    ("Version", "20"),
    ("setting.knowndevice", "1"),
    ("setting.defaultres", "3840"),
    ("setting.defaultresheight", "2160"),
    ("setting.refreshrate_numerator", "144000"),
    ("setting.refreshrate_denominator", "1001"),
    ("setting.fullscreen", "1"),
    ("setting.fps_max", "0"),
    ("setting.r_texture_stream_mip_bias", "4"),
    ("setting.r_citadel_shader_quality", "0"),
];

/// The repository's pack, unpacked once for all tests.
pub fn pack_dir() -> PathBuf {
    static DIR: OnceLock<PathBuf> = OnceLock::new();
    DIR.get_or_init(|| common::unpack_zip(zip_bytes().unwrap(), &temp("pack")).unwrap())
        .clone()
}

/// Installs share one lock file, so the tests that install take turns.
pub fn turn() -> MutexGuard<'static, ()> {
    static ONE: Mutex<()> = Mutex::new(());
    ONE.lock().unwrap_or_else(|p| p.into_inner())
}

pub fn put(path: &Path, bytes: impl AsRef<[u8]>) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, bytes).unwrap();
}

/// Looks again and again until it is so. The end is only there for what never comes: a slow PC takes its time.
pub fn soon(what: &str, mut so: impl FnMut() -> bool) {
    let end = Instant::now() + Duration::from_secs(60);
    while !so() {
        assert!(Instant::now() < end, "waited for: {what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

pub struct Pc {
    pub root: PathBuf,
}

/// With a pack in it, a PC takes a few hundred MB.
impl Drop for Pc {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

impl Pc {
    pub fn new(tag: &str) -> Pc {
        let root = temp(tag);
        put(&root.join(MARKER), "");
        put(&root.join("game/game/citadel/gameinfo.gi"), STOCK_GI);
        for dir in ["cfg", "addons"] {
            std::fs::create_dir_all(root.join("game/game/citadel").join(dir)).unwrap();
        }
        let lines: String = VIDEO
            .iter()
            .map(|(k, v)| format!("\t\"{k}\"\t\t\"{v}\"\r\n"))
            .collect();
        let video = root.join("steam/userdata/1001/1422450/local/cfg/video.txt");
        put(&video, format!("\"video.cfg\"\r\n{{\r\n{lines}}}\r\n"));
        Pc { root }
    }

    fn options(&self) -> Options {
        Options {
            sandbox: Some(self.root.clone()),
            ..Options::default()
        }
    }

    /// The app as it starts with the mods it has downloaded, or without any.
    pub fn start(&self) -> Start {
        Start {
            options: self.options(),
            ..Start::default()
        }
    }

    /// The app with the repository's pack, as --pack gives it.
    pub fn with_pack(&self) -> Engine {
        Engine::new(Start {
            pack: Some(pack_dir()),
            ..self.start()
        })
        .with_game(|| false)
    }

    /// Every file of the game and of Steam.
    pub fn files(&self) -> BTreeMap<PathBuf, Vec<u8>> {
        fn walk(dir: &Path, out: &mut BTreeMap<PathBuf, Vec<u8>>) {
            for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
                if entry.path().is_dir() {
                    walk(&entry.path(), out);
                } else {
                    out.insert(entry.path(), std::fs::read(entry.path()).unwrap());
                }
            }
        }
        let mut out = BTreeMap::new();
        walk(&self.root.join("game"), &mut out);
        walk(&self.root.join("steam"), &mut out);
        out
    }

    /// Where the app keeps its notes and downloads.
    pub fn store(&self) -> Store {
        Store::new(self.root.clone())
    }

    /// A Start menu that is a folder of this PC, for the program `app.exe` in it.
    pub fn menu(&self) -> StartMenu {
        let exe = self.root.join("app.exe");
        put(&exe, "MZ");
        StartMenu::new(Box::new(Pretend(self.menu_entry())), exe, self.store())
    }

    /// The same, and to look into it takes as long as `wait` does.
    pub fn slow_menu(&self, wait: impl Fn() + Send + Sync + 'static) -> StartMenu {
        let slow = Slow(Pretend(self.menu_entry()), Box::new(wait));
        StartMenu::new(Box::new(slow), self.root.join("app.exe"), self.store())
    }

    pub fn menu_entry(&self) -> PathBuf {
        self.root.join("Deadlock Pack.txt")
    }
}

/// A text file with the program's path in it, in place of a shortcut.
struct Pretend(PathBuf);

impl Menu for Pretend {
    fn target(&self) -> Result<Option<PathBuf>, String> {
        Ok(std::fs::read_to_string(&self.0).ok().map(PathBuf::from))
    }

    fn write(&self, exe: &Path) -> Result<(), String> {
        std::fs::write(&self.0, exe.to_string_lossy().as_bytes()).map_err(|e| e.to_string())
    }

    fn delete(&self) -> Result<(), String> {
        std::fs::remove_file(&self.0).map_err(|e| e.to_string())
    }
}

struct Slow(Pretend, Box<dyn Fn() + Send + Sync>);

impl Menu for Slow {
    fn target(&self) -> Result<Option<PathBuf>, String> {
        (self.1)();
        self.0.target()
    }

    fn write(&self, exe: &Path) -> Result<(), String> {
        self.0.write(exe)
    }

    fn delete(&self) -> Result<(), String> {
        self.0.delete()
    }
}
