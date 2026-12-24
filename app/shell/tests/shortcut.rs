//! The entry in the Start menu: when it is made, mended, left alone and removed. On Windows also the shortcut itself,
//! read back through Windows, in a folder in the temp folder or, with DLP_TEST_START_MENU set, in the real Start menu.
mod common;
use common::server::temp;
use dlpack_shell::shortcut::{
    Act, Drive, Entry, Menu, Start, StartMenu, after_install, judge, refused, remove_from, shown,
};
use dlpack_shell::update::Store;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

const EXE: &str = r"A:\People\Jo\Downloads\DeadlockPack.exe";

#[test]
fn what_the_entry_starts_says_whose_it_is() {
    let is = |target: &str, there| judge(Some(Path::new(target)), there, Path::new(EXE));
    assert_eq!(judge(None, false, Path::new(EXE)), Entry::Missing);
    assert_eq!(is(EXE, true), Entry::Here);
    assert_eq!(is(r"a:\people\jo\downloads\deadlockpack.EXE", true), Entry::Here);
    assert_eq!(is(r"B:\Games\DeadlockPack.exe", true), Entry::Copy);
    assert_eq!(is(r"B:\Games\DeadlockPack (1).exe", true), Entry::Copy);
    assert_eq!(is(r"B:\Games\DeadlockPack.exe", false), Entry::Gone);
    assert_eq!(is(r"B:\Games\Renamed.exe", false), Entry::Gone);
    assert_eq!(is(r"B:\DeadlockPack\notes.exe", true), Entry::Other);
    // a shortcut to an app from the Store has no path
    assert_eq!(is("", false), Entry::Other);
    // what an update puts aside is no program to keep, also while it is still there
    assert_eq!(is(r"B:\Games\DeadlockPack.4711.old", true), Entry::Gone);
    assert_eq!(is(r"B:\Games\DeadlockPack.4711.new", true), Entry::Gone);
    assert_eq!(is(r"B:\Games\DeadlockPack.old", true), Entry::Other);
}

#[test]
fn only_the_first_install_makes_it() {
    assert_eq!(after_install(Entry::Missing, false), Act::Make);
    assert_eq!(after_install(Entry::Gone, false), Act::Make);
    assert_eq!(after_install(Entry::Here, false), Act::Remember);
    assert_eq!(after_install(Entry::Copy, false), Act::Remember);
    assert_eq!(after_install(Entry::Other, false), Act::Leave);
    for entry in [
        Entry::Missing,
        Entry::Here,
        Entry::Copy,
        Entry::Gone,
        Entry::Other,
    ] {
        assert_eq!(after_install(entry, true), Act::Leave, "{entry:?}");
    }
}

#[test]
fn the_page_only_hears_of_an_entry_that_is_the_apps() {
    assert_eq!(shown(Entry::Missing), Some("out"));
    assert_eq!(shown(Entry::Here), Some("in"));
    assert_eq!(shown(Entry::Copy), Some("in"));
    assert_eq!(shown(Entry::Gone), Some("in"));
    assert_eq!(shown(Entry::Other), None);
}

fn start(exe: &str) -> Start {
    Start {
        exe: exe.into(),
        real: exe.into(),
        store: Some(r"A:\People\Jo\AppData\Local\DeadlockPack".into()),
        temp: vec![
            r"A:\People\Jo\AppData\Local\Temp\".into(),
            r"C:\Windows\Temp".into(),
        ],
        drive: Drive::Fixed,
        practice: false,
        bench: false,
        trial: false,
    }
}

#[test]
fn places_that_may_have_an_entry() {
    for exe in [
        EXE,
        r"A:\People\Jo\Desktop\DeadlockPack (2).exe",
        r"A:\People\Jo\OneDrive\Игры\DeadlockPack.exe",
        r"A:\People\Jo\AppData\Local\Temporary\DeadlockPack.exe",
        r"A:\People\Jo\AppData\Local\DeadlockPack.exe",
        r"B:\my old.new things\DeadlockPack.exe",
    ] {
        assert_eq!(refused(&start(exe)), None, "{exe}");
    }
}

#[test]
fn places_that_never_get_one() {
    let long = format!(r"A:\{}\DeadlockPack.exe", "ä".repeat(240));
    for exe in [
        // straight from a zip, by Explorer and by 7-Zip
        r"A:\People\Jo\AppData\Local\Temp\Temp1_DeadlockPack.zip\DeadlockPack.exe",
        r"a:\people\jo\appdata\local\temp\7zO4C1\DeadlockPack.exe",
        r"C:\Windows\Temp\DeadlockPack.exe",
        r"\\NAS\games\DeadlockPack.exe",
        r"A:\People\Jo\AppData\Local\DeadlockPack\app\DeadlockPack-1.3.0.exe",
        r"A:\People\Jo\Downloads\DeadlockPack.4711.old",
        &long,
    ] {
        assert!(refused(&start(exe)).is_some(), "{exe}");
    }
    // the longest path Windows takes still works
    let just = format!(r"A:\{}\DeadlockPack.exe", "ä".repeat(239));
    assert_eq!(just.encode_utf16().count(), 259);
    assert_eq!(refused(&start(&just)), None);

    let but = |edit: &dyn Fn(&mut Start)| {
        let mut s = start(EXE);
        edit(&mut s);
        refused(&s)
    };
    assert!(but(&|s| s.practice = true).is_some());
    assert!(but(&|s| s.bench = true).is_some());
    assert!(but(&|s| s.trial = true).is_some());
    assert!(but(&|s| s.store = None).is_some());
    for drive in [Drive::Network, Drive::Removable, Drive::Disc] {
        assert!(but(&|s| s.drive = drive).is_some(), "{drive:?}");
    }
    // the real place counts too, whatever name leads there
    assert!(but(&|s| s.real = r"\\NAS\games\DeadlockPack.exe".into()).is_some());
    assert!(but(&|s| s.real = r"A:\People\Jo\AppData\Local\Temp\x\DeadlockPack.exe".into()).is_some());
    // an unknown temp folder is not everywhere
    assert_eq!(but(&|s| s.temp = vec!["".into()]), None);
}

/// A Start menu in memory that counts what is written.
#[derive(Default, Clone)]
struct Pretend(Arc<Mutex<(Option<PathBuf>, usize, bool)>>);

impl Pretend {
    fn at(&self) -> Option<PathBuf> {
        self.0.lock().unwrap().0.clone()
    }
    fn put(&self, target: Option<&Path>) {
        self.0.lock().unwrap().0 = target.map(Path::to_path_buf);
    }
    fn writes(&self) -> usize {
        self.0.lock().unwrap().1
    }
    fn locked(&self, on: bool) {
        self.0.lock().unwrap().2 = on;
    }
    fn change(&self, to: Option<&Path>) -> Result<(), String> {
        let mut now = self.0.lock().unwrap();
        if now.2 {
            return Err("Access is denied.".into());
        }
        *now = (to.map(Path::to_path_buf), now.1 + 1, false);
        Ok(())
    }
}

impl Menu for Pretend {
    fn target(&self) -> Result<Option<PathBuf>, String> {
        Ok(self.at())
    }
    fn write(&self, exe: &Path) -> Result<(), String> {
        self.change(Some(exe))
    }
    fn delete(&self) -> Result<(), String> {
        self.change(None)
    }
}

struct Pc {
    dir: PathBuf,
    pretend: Pretend,
}

impl Pc {
    fn new(name: &str) -> Pc {
        Pc {
            dir: temp(name),
            pretend: Pretend::default(),
        }
    }
    /// A copy of the program on this PC.
    fn copy(&self, at: &str) -> PathBuf {
        let exe = self.dir.join(at);
        std::fs::create_dir_all(exe.parent().unwrap()).unwrap();
        std::fs::write(&exe, "program").unwrap();
        exe
    }
    fn start(&self, exe: &Path) -> StartMenu {
        let store = Store::new(self.dir.join("store"));
        StartMenu::new(Box::new(self.pretend.clone()), exe.to_path_buf(), store)
    }
    fn log(&self) -> PathBuf {
        self.dir.join("install-log.txt")
    }
}

fn alone() -> Option<()> {
    Some(())
}

#[test]
fn it_is_made_once_and_stays_out_when_the_player_deletes_it() {
    let pc = Pc::new("menu-once");
    let exe = pc.copy("DeadlockPack.exe");
    let app = pc.start(&exe);
    assert_eq!(app.started(alone), Ok(false));
    assert_eq!((app.state(), pc.pretend.writes()), (Some("out"), 0));
    app.installed(&pc.log());
    assert_eq!(pc.pretend.at(), Some(exe.clone()));
    assert_eq!(app.state(), Some("in"));
    app.installed(&pc.log());
    assert_eq!(pc.pretend.writes(), 1);
    // deleted in the Start menu itself
    pc.pretend.put(None);
    let app = pc.start(&exe);
    assert_eq!(app.started(alone), Ok(false));
    app.installed(&pc.log());
    assert_eq!((pc.pretend.at(), app.state()), (None, Some("out")));
    // asked for in the app
    assert_eq!(app.set(true), Ok(Some("in")));
    assert_eq!(pc.pretend.at(), Some(exe));
    assert!(!pc.log().exists());
}

#[test]
fn taken_out_in_the_app_it_stays_out() {
    let pc = Pc::new("menu-out");
    let exe = pc.copy("DeadlockPack.exe");
    pc.pretend.put(Some(&exe));
    let app = pc.start(&exe);
    assert_eq!(app.set(false), Ok(Some("out")));
    assert_eq!(app.set(false), Ok(Some("out")), "a second press");
    app.installed(&pc.log());
    assert_eq!(pc.pretend.at(), None);
}

#[test]
fn a_moved_program_takes_the_entry_along() {
    let pc = Pc::new("menu-moved");
    let old = pc.copy("Downloads/DeadlockPack.exe");
    pc.start(&old).installed(&pc.log());
    let new = pc.dir.join("DeadlockPack.exe");
    std::fs::rename(&old, &new).unwrap();
    let app = pc.start(&new);
    // another copy is replacing its program right now: it may be back in a moment
    assert_eq!(app.started(|| None::<()>), Ok(false));
    assert_eq!(pc.pretend.at(), Some(old.clone()));
    // it came back while this copy waited for its turn
    let back = || {
        std::fs::write(&old, "program").unwrap();
        Some(())
    };
    assert_eq!(app.started(back), Ok(false));
    assert_eq!(pc.pretend.at(), Some(old.clone()));
    std::fs::remove_file(&old).unwrap();
    assert_eq!(app.started(alone), Ok(true));
    assert_eq!(pc.pretend.at(), Some(new));
    assert_eq!(app.started(alone), Ok(false));
}

#[test]
fn another_copy_that_is_there_keeps_the_entry() {
    let pc = Pc::new("menu-copies");
    let first = pc.copy("a/DeadlockPack.exe");
    let second = pc.copy("b/DeadlockPack (1).exe");
    pc.pretend.put(Some(&first));
    let app = pc.start(&second);
    assert_eq!(app.started(alone), Ok(false));
    app.installed(&pc.log());
    assert_eq!((pc.pretend.at(), pc.pretend.writes()), (Some(first), 0));
    // it was seen, so it is not made again after the player deletes it
    pc.pretend.put(None);
    app.installed(&pc.log());
    assert_eq!(pc.pretend.at(), None);
}

#[test]
fn an_entry_of_something_else_is_never_touched() {
    let pc = Pc::new("menu-other");
    let exe = pc.copy("DeadlockPack.exe");
    let other = pc.copy("Another.exe");
    pc.pretend.put(Some(&other));
    let app = pc.start(&exe);
    assert_eq!(app.started(alone), Ok(false));
    app.installed(&pc.log());
    assert_eq!(app.set(false), Ok(None));
    assert_eq!(app.set(true), Ok(None));
    assert_eq!(remove_from(&pc.pretend, &exe), Ok(false));
    assert_eq!((pc.pretend.at(), pc.pretend.writes()), (Some(other), 0));
}

#[test]
fn a_failure_is_noted_in_the_log_and_tried_again() {
    let pc = Pc::new("menu-failed");
    let exe = pc.copy("DeadlockPack.exe");
    let app = pc.start(&exe);
    std::fs::write(pc.log(), "2026-12-24 10:00:00  installed\r\n").unwrap();
    pc.pretend.locked(true);
    app.installed(&pc.log());
    assert_eq!(
        std::fs::read_to_string(pc.log()).unwrap(),
        "2026-12-24 10:00:00  installed\r\n  no entry in the Start menu: Access is denied.\r\n"
    );
    assert_eq!(app.set(true), Err("Access is denied.".into()));
    pc.pretend.locked(false);
    app.installed(&pc.log());
    assert_eq!(pc.pretend.at(), Some(exe));
}

#[test]
fn an_update_changes_nothing_about_it() {
    let pc = Pc::new("menu-update");
    let exe = pc.copy("DeadlockPack.exe");
    pc.start(&exe).installed(&pc.log());
    // what swap_and_start does while the old program runs
    std::fs::rename(&exe, pc.dir.join("DeadlockPack.4711.old")).unwrap();
    pc.copy("DeadlockPack.exe");
    assert_eq!(pc.start(&exe).started(alone), Ok(false));
    assert_eq!(pc.pretend.at(), Some(exe));
    assert_eq!(pc.pretend.writes(), 1);
}

#[test]
fn removing_the_app_removes_its_entry_and_remembers_nothing() {
    let pc = Pc::new("menu-remove");
    let exe = pc.copy("DeadlockPack.exe");
    assert_eq!(remove_from(&pc.pretend, &exe), Ok(false));
    for target in [
        exe.clone(),
        pc.copy("b/DeadlockPack.exe"),
        pc.dir.join("gone.exe"),
    ] {
        pc.pretend.put(Some(&target));
        assert_eq!(remove_from(&pc.pretend, &exe), Ok(true), "{target:?}");
        assert_eq!(pc.pretend.at(), None);
    }
    assert!(!pc.dir.join("store").exists());
}

/// The shortcut itself, read back by Windows (or wine) and not by the app's own code.
#[cfg(windows)]
mod lnk {
    use super::*;
    use dlpack_shell::shortcut::{ABOUT, lnk::Shortcut};
    use windows::Win32::System::Com::{
        CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
        IPersistFile, STGM_READ, STGM_READWRITE,
    };
    use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
    use windows::core::{HSTRING, Interface};

    fn text(b: &[u16]) -> String {
        String::from_utf16(&b[..b.iter().position(|c| *c == 0).unwrap()]).unwrap()
    }

    fn with<T>(file: &Path, mode: windows::Win32::System::Com::STGM, work: impl Fn(&IShellLinkW) -> T) -> T {
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().unwrap();
            let out = {
                let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).unwrap();
                let saved = link.cast::<IPersistFile>().unwrap();
                saved.Load(&HSTRING::from(file), mode).unwrap();
                let out = work(&link);
                if mode == STGM_READWRITE {
                    saved.Save(&HSTRING::from(file), true).unwrap();
                }
                out
            };
            CoUninitialize();
            out
        }
    }

    /// Target, working folder, icon and its number, description, arguments.
    fn read(file: &Path) -> [String; 6] {
        with(file, STGM_READ, |link| unsafe {
            let mut b = [[0u16; 1024]; 5];
            let mut n = -1;
            link.GetPath(&mut b[0], std::ptr::null_mut(), 0).unwrap();
            link.GetWorkingDirectory(&mut b[1]).unwrap();
            link.GetIconLocation(&mut b[2], &mut n).unwrap();
            link.GetDescription(&mut b[3]).unwrap();
            link.GetArguments(&mut b[4]).unwrap();
            let [a, c, d, e, f] = b.map(|b| text(&b));
            [a, c, d, n.to_string(), e, f]
        })
    }

    /// wine reads the target from a field without Unicode, though it writes the real one as well. Windows doesn't.
    fn as_read(exe: &Path) -> String {
        let path = exe.to_str().unwrap();
        if Path::new(r"C:\windows\system32\winecfg.exe").exists() {
            return path.replace(|c| c > '\u{ff}', "?");
        }
        path.into()
    }

    fn is_right(file: &Path, exe: &Path, args: &str) {
        let path = exe.to_str().unwrap();
        let dir = exe.parent().unwrap().to_str().unwrap();
        assert_eq!(read(file), [&as_read(exe), dir, path, "0", ABOUT, args]);
        // the file: its header, and the path in it as UTF-16
        let bytes = std::fs::read(file).unwrap();
        let head = b"\x4c\0\0\0\x01\x14\x02\0\0\0\0\0\xc0\0\0\0\0\0\0\x46";
        assert_eq!(&bytes[..20], head);
        let wide: Vec<u8> = path.encode_utf16().flat_map(u16::to_le_bytes).collect();
        assert!(bytes.windows(wide.len()).any(|w| w == wide), "{path}");
    }

    #[test]
    fn windows_reads_back_what_was_written() {
        let mut pc = Pc::new("menu-lnk");
        // Windows may give a short name in the temp folder's path (RUNNER~1) back as the long one
        let real = std::fs::canonicalize(&pc.dir).unwrap();
        pc.dir = real.to_str().unwrap().trim_start_matches(r"\\?\").into();
        let file = match std::env::var_os("DLP_TEST_START_MENU") {
            Some(_) => Shortcut::of_this_player().unwrap().file,
            None => pc.dir.join(r"Start Menu\Programs\Deadlock Pack.lnk"),
        };
        println!("{}", file.display());
        assert!(!file.exists(), "there is an entry already");
        let entry = Shortcut { file: file.clone() };
        assert_eq!(entry.target(), Ok(None));

        let exe = pc.copy(r"Downloads\DeadlockPack.exe");
        let app = |exe: &Path| {
            let store = Store::new(pc.dir.join("store"));
            let menu = Box::new(Shortcut { file: file.clone() });
            StartMenu::new(menu, exe.to_path_buf(), store)
        };
        app(&exe).installed(&pc.log());
        assert!(!pc.log().exists(), "{:?}", std::fs::read_to_string(pc.log()));
        is_right(&file, &exe, "");
        assert_eq!(app(&exe).state(), Some("in"));

        // arguments the player has added stay when the program moves
        with(&file, STGM_READWRITE, |link| unsafe {
            link.SetArguments(&HSTRING::from("--open mods")).unwrap()
        });
        let mut from = exe;
        // the longest path Windows starts a program from
        let base = pc.dir.to_str().unwrap().encode_utf16().count();
        let long = "l".repeat(259 - base - r"\\DeadlockPack.exe".len());
        for to in [
            r"My games\Deadlock Pack (new)\DeadlockPack.exe",
            &format!(r"{long}\DeadlockPack.exe"),
            r"Spiele für Jörg\Игры Дедлок\DeadlockPack (1).exe",
        ] {
            let to = pc.dir.join(to);
            std::fs::create_dir_all(to.parent().unwrap()).unwrap();
            std::fs::rename(&from, &to).unwrap();
            let gone = entry.target().unwrap().unwrap();
            assert_eq!(gone.to_str(), Some(&*as_read(&from)), "gone, and still named");
            assert_eq!(app(&to).started(alone), Ok(true), "{to:?}");
            is_right(&file, &to, "--open mods");
            from = to;
        }
        assert_eq!(app(&from).set(false), Ok(Some("out")));
        assert!(!file.exists());
        assert_eq!(app(&from).set(true), Ok(Some("in")));
        is_right(&file, &from, "");
        assert_eq!(remove_from(&entry, &from), Ok(true));
        assert!(!file.exists());
    }

    #[test]
    fn a_file_that_is_no_shortcut_is_left_alone() {
        let pc = Pc::new("menu-broken");
        let file = pc.dir.join("Deadlock Pack.lnk");
        std::fs::write(&file, "nothing").unwrap();
        let exe = pc.copy("DeadlockPack.exe");
        let app = StartMenu::new(
            Box::new(Shortcut { file: file.clone() }),
            exe,
            Store::new(pc.dir.join("store")),
        );
        assert_eq!(app.state(), None);
        app.installed(&pc.log());
        assert!(app.set(false).is_err() && app.set(true).is_err());
        assert_eq!(std::fs::read(&file).unwrap(), b"nothing");
    }

    #[test]
    fn the_entry_belongs_into_the_players_own_menu() {
        let file = Shortcut::of_this_player().unwrap().file;
        assert!(
            file.ends_with(r"Start Menu\Programs\Deadlock Pack.lnk"),
            "{file:?}"
        );
        assert!(file.starts_with(std::env::var_os("APPDATA").unwrap()), "{file:?}");
    }

    /// What `StartMenu::new` counts on: a program that is renamed while it runs still knows its old path.
    #[test]
    fn a_program_that_was_renamed_keeps_its_path() {
        if let Ok(aside) = std::env::var("DLP_TEST_RENAME") {
            let exe = std::env::current_exe().unwrap();
            std::fs::rename(&exe, aside).unwrap();
            assert_eq!(std::env::current_exe().unwrap(), exe);
            return;
        }
        let pc = Pc::new("menu-renamed");
        let exe = pc.dir.join("DeadlockPack.exe");
        std::fs::copy(std::env::current_exe().unwrap(), &exe).unwrap();
        let aside = pc.dir.join("DeadlockPack.1.old");
        let done = std::process::Command::new(&exe)
            .args(["--exact", "lnk::a_program_that_was_renamed_keeps_its_path"])
            .env("DLP_TEST_RENAME", &aside)
            .status()
            .unwrap();
        assert!(done.success() && aside.exists() && !exe.exists());
    }
}
