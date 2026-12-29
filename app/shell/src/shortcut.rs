//! The entry "Deadlock Pack" in the player's own Start menu, so that Windows' search finds the app. The program is
//! one file wherever the player saved it, and nothing else on the PC says where that is.
//!
//! The first install that works makes the entry, once: a player who takes it out is not asked again and doesn't
//! find it back. When the program was moved, its next start points the entry to the new place. What is decided is
//! decided here and tested on any system; [`lnk`] only reads and writes the shortcut.
use crate::update::Store;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

pub const NAME: &str = "Deadlock Pack";
/// What Windows shows when the mouse rests on the entry.
pub const ABOUT: &str = "Mods and settings for Deadlock";
/// Windows starts nothing with a longer path, and a shortcut can't hold one.
const LONGEST: usize = 259;

/// The place the entry is kept in: the Start menu, or a pretend one in the tests.
pub trait Menu: Send + Sync {
    /// The program the entry starts. None: there is no entry.
    fn target(&self) -> Result<Option<PathBuf>, String>;
    /// Makes the entry, or points the one that is there to `exe`.
    fn write(&self, exe: &Path) -> Result<(), String>;
    fn delete(&self) -> Result<(), String>;
}

/// What the entry is to this copy of the app.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Entry {
    Missing,
    /// It starts this copy.
    Here,
    /// It starts another copy, which is there.
    Copy,
    /// What it started is gone: the program was moved or deleted.
    Gone,
    /// Something else with the same name. It is not the app's to change.
    Other,
}

fn text(path: &Path) -> String {
    path.to_string_lossy().replace('/', "\\").to_lowercase()
}

fn name(path: &Path) -> String {
    let path = text(path);
    path.rsplit('\\').next().unwrap_or_default().to_string()
}

/// A program an update has put aside or not put in place yet, as update.rs names them: DeadlockPack.<id>.old
fn passing(path: &Path) -> bool {
    let name = name(path);
    let id = name.strip_suffix(".old").or_else(|| name.strip_suffix(".new"));
    id.and_then(|n| n.rsplit_once('.'))
        .is_some_and(|(_, id)| !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()))
}

/// `there`: the file `target` exists.
pub fn judge(target: Option<&Path>, there: bool, exe: &Path) -> Entry {
    let Some(target) = target else {
        return Entry::Missing;
    };
    // an entry without a path starts something that is no file, such as an app from the Store
    if target.as_os_str().is_empty() {
        return Entry::Other;
    }
    if !there || passing(target) {
        return Entry::Gone;
    }
    if text(target) == text(exe) {
        return Entry::Here;
    }
    // a browser saves a second download as "DeadlockPack (1).exe"; the program for Linux has no ending
    let name = name(target);
    if name.starts_with("deadlockpack") && (name.ends_with(".exe") || !name.contains('.')) {
        Entry::Copy
    } else {
        Entry::Other
    }
}

/// What an install that worked does about the entry.
#[derive(Debug, PartialEq)]
pub enum Act {
    Make,
    /// It is there already: only remembered, so that it isn't made again after the player took it out.
    Remember,
    Leave,
}

/// `made`: the app has made the entry before, or has seen it.
pub fn after_install(entry: Entry, made: bool) -> Act {
    match entry {
        _ if made => Act::Leave,
        Entry::Missing | Entry::Gone => Act::Make,
        Entry::Here | Entry::Copy => Act::Remember,
        Entry::Other => Act::Leave,
    }
}

/// For the page: "in", "out", or None where the app has no say.
pub fn shown(entry: Entry) -> Option<&'static str> {
    match entry {
        Entry::Missing => Some("out"),
        Entry::Here | Entry::Copy | Entry::Gone => Some("in"),
        Entry::Other => None,
    }
}

/// The kind of drive the program is on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Drive {
    Fixed,
    Removable,
    Network,
    Disc,
}

/// This start of the app, as far as it decides whether there can be an entry.
#[derive(Clone)]
pub struct Start {
    pub exe: PathBuf,
    /// The same file by its real path: the two differ behind a link, a short name or a letter given to a folder.
    pub real: PathBuf,
    /// The app's own folder for downloads. None with --pack.
    pub store: Option<PathBuf>,
    pub temp: Vec<PathBuf>,
    pub drive: Drive,
    pub practice: bool,
    pub bench: bool,
    /// A development build or one for checking.
    pub trial: bool,
}

/// Why this start of the app leaves the Start menu alone. None: it may have its entry.
pub fn refused(start: &Start) -> Option<&'static str> {
    let inside = |dir: &Path| {
        let dir = format!("{}\\", text(dir).trim_end_matches('\\'));
        dir.len() > 1
            && [&start.exe, &start.real]
                .iter()
                .any(|p| text(p).starts_with(&dir))
    };
    let network = |p: &Path| text(p).starts_with("\\\\");
    if start.trial {
        return Some("this build is not one for playing");
    }
    if start.practice {
        return Some("a practice folder is in use");
    }
    if start.bench {
        return Some("the start is only being timed");
    }
    let Some(store) = &start.store else {
        return Some("the pack was named on the command line");
    };
    if start.drive == Drive::Network || network(&start.exe) || network(&start.real) {
        return Some("the program is on another PC");
    }
    if start.drive != Drive::Fixed {
        return Some("the program is on a drive that is not always there");
    }
    // opened straight from a zip: Windows deletes the unpacked copy
    if start.temp.iter().any(|t| inside(t)) {
        return Some("the program is in a temporary folder");
    }
    if inside(store) || passing(&start.exe) {
        return Some("the program is a download of an update");
    }
    if start.exe.to_string_lossy().encode_utf16().count() > LONGEST {
        return Some("the program's path is too long for a shortcut");
    }
    None
}

/// The Start menu as the running program sees it.
pub struct StartMenu {
    menu: Box<dyn Menu>,
    exe: PathBuf,
    store: Store,
    /// The start's look at the entry and what the page asks for run on threads of their own.
    turn: Mutex<()>,
}

impl StartMenu {
    /// `exe` is the path this program was started by. Windows keeps to it when an update renames the running file.
    pub fn new(menu: Box<dyn Menu>, exe: PathBuf, store: Store) -> StartMenu {
        StartMenu {
            menu,
            exe,
            store,
            turn: Mutex::new(()),
        }
    }

    fn turn(&self) -> MutexGuard<'_, ()> {
        self.turn.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn entry(&self) -> Result<Entry, String> {
        look(self.menu.as_ref(), &self.exe)
    }

    fn remember(&self) {
        let _ = self.store.change(|m| m.start_menu = true);
    }

    /// After an install that worked. A failure goes into the install log and is tried again after the next one.
    pub fn installed(&self, log: &Path) {
        let _turn = self.turn();
        if self.store.memory().start_menu {
            return;
        }
        let done = self.entry().and_then(|entry| match after_install(entry, false) {
            Act::Make => self.menu.write(&self.exe).map(|()| true),
            Act::Remember => Ok(true),
            Act::Leave => Ok(false),
        });
        match done {
            Ok(true) => self.remember(),
            Ok(false) => {}
            Err(why) => {
                let _ = std::fs::OpenOptions::new()
                    .append(true)
                    .create(true)
                    .open(log)
                    .and_then(|mut f| write!(f, "  no entry in the Start menu: {why}\r\n"));
            }
        }
    }

    /// At every start: an entry that lost its program gets this one. True when it did. `alone` gives nothing while
    /// another copy installs or replaces its program: then that program is only gone for a moment.
    pub fn started<L>(&self, alone: impl FnOnce() -> Option<L>) -> Result<bool, String> {
        let _turn = self.turn();
        if self.entry()? != Entry::Gone {
            return Ok(false);
        }
        let Some(_alone) = alone() else {
            return Ok(false);
        };
        if self.entry()? != Entry::Gone {
            return Ok(false);
        }
        self.menu.write(&self.exe).map(|()| true)
    }

    pub fn state(&self) -> Option<&'static str> {
        let _turn = self.turn();
        self.entry().ok().and_then(shown)
    }

    /// The player wants it in the menu, or out of it. Either way an install doesn't decide that any more.
    pub fn set(&self, on: bool) -> Result<Option<&'static str>, String> {
        let _turn = self.turn();
        if !on {
            remove_from(self.menu.as_ref(), &self.exe)?;
        } else if matches!(self.entry()?, Entry::Missing | Entry::Gone) {
            self.menu.write(&self.exe)?;
        }
        self.remember();
        self.entry().map(shown)
    }
}

fn look(menu: &dyn Menu, exe: &Path) -> Result<Entry, String> {
    let target = menu.target()?;
    // a file that Windows won't let us look at is there
    let there = target.as_ref().is_some_and(|t| t.try_exists().unwrap_or(true));
    Ok(judge(target.as_deref(), there, exe))
}

/// Takes the entry out if it is the app's. False: there was none.
pub fn remove_from(menu: &dyn Menu, exe: &Path) -> Result<bool, String> {
    match look(menu, exe)? {
        Entry::Missing | Entry::Other => Ok(false),
        Entry::Here | Entry::Copy | Entry::Gone => menu.delete().map(|()| true),
    }
}

/// For when the app goes: takes its entry out of this player's Start menu, from wherever the program runs. False:
/// there was none of the app's. It touches nothing else and remembers nothing, so an app that comes back starts
/// afresh. With a practice folder the caller must not ask for it; builds for checking never touch the menu.
pub fn remove() -> Result<bool, String> {
    #[cfg(windows)]
    if !TRIAL {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        return remove_from(&lnk::Shortcut::of_this_player()?, &exe);
    }
    Ok(false)
}

#[cfg(windows)]
const TRIAL: bool = crate::run::PRACTICE_ONLY || cfg!(debug_assertions);

/// The Start menu for this start of the app, or None where it is left alone (see [`refused`]).
#[cfg_attr(not(windows), allow(unused_variables))]
pub fn of_this_start(store: Option<&Store>, practice: bool, bench: bool) -> Option<StartMenu> {
    #[cfg(windows)]
    {
        let start = lnk::start(store, practice, bench)?;
        if refused(&start).is_none() {
            let menu = Box::new(lnk::Shortcut::of_this_player().ok()?);
            return Some(StartMenu::new(menu, start.exe, store?.clone()));
        }
    }
    None
}

/// The part only Windows can do: where the folder is, and the shortcut in it.
#[cfg(windows)]
pub mod lnk {
    use super::{ABOUT, Drive, Menu, NAME, Start, TRIAL};
    use crate::update::Store;
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;
    use std::path::{Path, PathBuf};
    use windows::Win32::Storage::FileSystem::GetDriveTypeW;
    use windows::Win32::System::Com::{
        CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoCreateInstance,
        CoInitializeEx, CoTaskMemFree, CoUninitialize, IPersistFile, STGM_READ, STGM_READWRITE,
    };
    use windows::Win32::UI::Shell::{
        FOLDERID_Programs, IShellLinkW, KF_FLAG_DONT_VERIFY, SHGetKnownFolderPath, ShellLink,
    };
    use windows::core::{HSTRING, Interface, Result};

    /// COM on this thread for as long as this lives. A thread that already has it in the other mode is used as it
    /// is: a shortcut works in both.
    struct Com(bool);

    impl Com {
        fn start() -> Com {
            // SAFETY: undone by drop, on the same thread because Com is only ever a local variable.
            Com(unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) }.is_ok())
        }
    }

    impl Drop for Com {
        fn drop(&mut self) {
            if self.0 {
                // SAFETY: belongs to the call in start(), which worked.
                unsafe { CoUninitialize() }
            }
        }
    }

    /// One .lnk file.
    pub struct Shortcut {
        pub file: PathBuf,
    }

    impl Shortcut {
        pub fn of_this_player() -> std::result::Result<Shortcut, String> {
            // SAFETY: Windows allocates the text and leaves it to us to free.
            let dir = unsafe {
                let text = SHGetKnownFolderPath(&FOLDERID_Programs, KF_FLAG_DONT_VERIFY, None)
                    .map_err(|e| e.to_string())?;
                let dir = PathBuf::from(OsString::from_wide(text.as_wide()));
                CoTaskMemFree(Some(text.0.cast()));
                dir
            };
            Ok(Shortcut {
                file: dir.join(format!("{NAME}.lnk")),
            })
        }

        fn read(&self) -> Result<PathBuf> {
            let _com = Com::start();
            let mut path = [0u16; 1024];
            // SAFETY: COM is there until the end of this function, and the buffer's length goes with it.
            unsafe {
                let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
                link.cast::<IPersistFile>()?
                    .Load(&HSTRING::from(self.file.as_path()), STGM_READ)?;
                link.GetPath(&mut path, std::ptr::null_mut(), 0)?;
            }
            let end = path.iter().position(|c| *c == 0).unwrap_or(path.len());
            Ok(OsString::from_wide(&path[..end]).into())
        }

        fn save(&self, exe: &Path) -> Result<()> {
            let _com = Com::start();
            let (file, exe_text) = (HSTRING::from(self.file.as_path()), HSTRING::from(exe));
            // SAFETY: as in read(); every text outlives the call it is given to.
            unsafe {
                let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
                let saved = link.cast::<IPersistFile>()?;
                // what the player has set on it (a key, arguments) stays
                if self.file.exists() {
                    saved.Load(&file, STGM_READWRITE)?;
                }
                link.SetPath(&exe_text)?;
                link.SetWorkingDirectory(&HSTRING::from(exe.parent().unwrap_or(exe)))?;
                link.SetIconLocation(&exe_text, 0)?;
                link.SetDescription(&HSTRING::from(dlpack_words::t(ABOUT)))?;
                saved.Save(&file, true)
            }
        }
    }

    impl Menu for Shortcut {
        fn target(&self) -> std::result::Result<Option<PathBuf>, String> {
            match self.file.try_exists() {
                Ok(false) => Ok(None),
                Ok(true) => self.read().map(Some).map_err(|e| e.to_string()),
                Err(e) => Err(e.to_string()),
            }
        }

        fn write(&self, exe: &Path) -> std::result::Result<(), String> {
            if let Some(dir) = self.file.parent() {
                std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
            }
            self.save(exe).map_err(|e| e.to_string())
        }

        fn delete(&self) -> std::result::Result<(), String> {
            std::fs::remove_file(&self.file).map_err(|e| e.to_string())
        }
    }

    /// Without the \\?\ that Windows puts before a real path, and \\server for a share.
    fn plain(path: PathBuf) -> PathBuf {
        let text = path.to_string_lossy();
        match text.strip_prefix(r"\\?\UNC\") {
            Some(share) => format!(r"\\{share}").into(),
            None => text.strip_prefix(r"\\?\").map(PathBuf::from).unwrap_or(path),
        }
    }

    /// What there is to know about this start. None: Windows doesn't say where the program is.
    pub fn start(store: Option<&Store>, practice: bool, bench: bool) -> Option<Start> {
        let real = |path: &Path| std::fs::canonicalize(path).map(plain).ok();
        let exe = plain(std::env::current_exe().ok()?);
        let temp = std::env::temp_dir();
        let system = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_default()).join("Temp");
        let root: PathBuf = exe.components().take(2).collect();
        // SAFETY: the text outlives the call.
        let drive = match unsafe { GetDriveTypeW(&HSTRING::from(root.as_path())) } {
            2 => Drive::Removable,
            4 => Drive::Network,
            5 | 6 => Drive::Disc,
            _ => Drive::Fixed,
        };
        Some(Start {
            real: real(&exe).unwrap_or_else(|| exe.clone()),
            exe,
            store: store.map(|s| s.dir.clone()),
            temp: real(&temp).into_iter().chain([temp, system]).collect(),
            drive,
            practice,
            bench,
            trial: TRIAL,
        })
    }
}
