//! What the player gets when the window cannot open: a message box of Windows in place of nothing at all.
//!
//! GPUI draws with Direct3D 11. A PC without a graphics card or driver is no reason to fail: Windows lists its
//! own software adapter there, and GPUI takes it. The window cannot open when that is missing or refuses too,
//! or when something between the program and Windows is broken. GPUI then does one of three things, none of
//! which the player would see:
//!
//! - it panics on this program's first thread before the program gets its turn ("failed to initialize graphics"),
//!   or later while the window is built, where Windows' calls lie in between and the panic cannot be caught:
//!   so [`watch`] listens for panics;
//! - it panics on the thread that waits for the screen, and the window stays empty ("Device lost");
//! - it returns an error when the window is asked for: [`tell`].
//!
//! All of them end here until the first picture is on the screen ([`up`]): the cause goes to the log of the
//! installs, the player gets the box, and the program ends with [`EXIT`]. When an older version started this one
//! after an update there is no box: that version sees this one end, takes its place back at once and says so in
//! its own window. A box would only keep it waiting.
//!
//! `DLP_NO_WINDOW` makes a healthy PC fail ([`Pretend`]).

use std::panic::PanicHookInfo;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use dlpack_engine::{Engine, VERSION};
use dlpack_words::{t, tf};

/// What the program ends with when no window opened. 2 is a `--view` file that cannot be read.
pub const EXIT: i32 = 3;

/// App 1.3, which draws with WebView2, and the pack's zip are both there.
#[cfg(windows)]
const RELEASES: &str = "https://github.com/evsalik/dlpack/releases";

/// As many of GPUI's last lines go to the log with the cause.
const HEARD: usize = 12;

static UP: AtomicBool = AtomicBool::new(false);
static ENDING: AtomicBool = AtomicBool::new(false);
static ENGINE: OnceLock<Option<Arc<Engine>>> = OnceLock::new();
static GPUI: Heard = Heard(Mutex::new(Vec::new()));

/// Before GPUI is asked for anything. `engine` None: there is no log to write to (`--view`).
pub fn watch(engine: Option<Arc<Engine>>) {
    let _ = ENGINE.set(engine);
    if log::set_logger(&GPUI).is_ok() {
        log::set_max_level(log::LevelFilter::Info);
    }
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info: &PanicHookInfo| {
        before(info);
        if !UP.load(Ordering::SeqCst) && of_the_window(std::thread::current().name()) {
            tell(info.payload_as_str().unwrap_or("no reason given"));
        }
    }));
}

/// The first picture is on the screen. From now on a failure is not this module's.
pub fn up() {
    if !UP.swap(true, Ordering::SeqCst) {
        log::set_max_level(log::LevelFilter::Off);
    }
}

/// Without these threads there is no window: the program's first one, and the one of GPUI that waits for the
/// screen. The engine's threads catch what goes wrong on them and tell the window.
fn of_the_window(thread: Option<&str>) -> bool {
    matches!(thread, Some("main" | "VSyncProvider"))
}

/// Says that no window opened, and why, and ends the program.
pub fn tell(cause: &str) -> ! {
    if ENDING.swap(true, Ordering::SeqCst) {
        // another thread is at it, and ends the program when the player has read the box
        loop {
            std::thread::park();
        }
    }
    eprintln!("no window: {cause}");
    let engine = ENGINE.get().and_then(Option::as_ref);
    let mut why = vec![format!("App {VERSION} could not open its window: {cause}")];
    why.append(&mut GPUI.0.lock().unwrap_or_else(|p| p.into_inner()));
    let logged = engine.is_some_and(|engine| engine.no_window(&why));
    let old_waits = engine.is_some_and(|engine| engine.old_version_waits());
    if let Some(text) = message(cause, old_waits, logged) {
        // on a thread of its own: a box handles the messages of its thread's windows while it is open, and the
        // window that failed is in the middle of something
        let _ = std::thread::spawn(move || imp::ask(&text)).join();
    }
    std::process::exit(EXIT);
}

/// The text of the box. None: nobody is there to read one, or the old version speaks for this one.
fn message(cause: &str, old_waits: bool, logged: bool) -> Option<String> {
    // GPUI's words where the program runs without a desktop, as a service or over SSH: a box would wait for ever
    if old_waits || cause.contains("window station is not interactive") {
        return None;
    }
    let graphics = ["initialize graphics", "DirectX", "Device lost"]
        .iter()
        .any(|word| cause.contains(word));
    let what = if graphics {
        t(
            "Deadlock Pack could not open its window, because Windows could not start Direct3D 11 on this PC.\n\n\
             Update the graphics driver, restart the PC and start the app again.",
        )
    } else {
        t("Deadlock Pack could not open its window.\n\nRestart the PC and start the app again.")
    };
    let log = if logged {
        t("\n\nThe reason is in install-log.txt, in the folder \"DeadlockPack backup\" in Documents.")
    } else {
        ""
    };
    Some(tf!(
        "{what}\n\nIf that does not help, the releases page has app 1.3, which draws its window in another way, \
         and the pack as a zip for installing by hand.{log}\n\nOpen the releases page?",
        what = what,
        log = log
    ))
}

/// GPUI says which graphics card it tries and why Windows refused each one only in its log, not in the error.
struct Heard(Mutex<Vec<String>>);

impl log::Log for Heard {
    fn enabled(&self, of: &log::Metadata) -> bool {
        of.target().starts_with("gpui")
    }

    fn log(&self, record: &log::Record) {
        if self.enabled(record.metadata()) {
            let mut lines = self.0.lock().unwrap_or_else(|p| p.into_inner());
            if lines.len() == HEARD {
                lines.remove(0);
            }
            lines.push(format!(
                "GPUI {}: {}",
                record.level(),
                clean(&record.args().to_string())
            ));
        }
    }

    fn flush(&self) {}
}

/// GPUI can hand on more of a text of Windows than there is of it.
fn clean(line: &str) -> &str {
    line.split('\0').next().unwrap_or_default()
}

/// `DLP_NO_WINDOW`, for trying this out on a PC where nothing is wrong. An environment variable and not a word of
/// the command line, because an older version hands it on to the one it starts without knowing it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Pretend {
    /// `graphics`: a panic with GPUI's words, at the place where it starts Direct3D.
    Graphics,
    /// `session`: GPUI is told to open its windows on another desktop than this one, which it refuses itself.
    Session,
}

impl Pretend {
    pub fn asked() -> Option<Pretend> {
        Pretend::read(std::env::var("DLP_NO_WINDOW").ok().as_deref())
    }

    fn read(value: Option<&str>) -> Option<Pretend> {
        match value? {
            "graphics" => Some(Pretend::Graphics),
            "session" => Some(Pretend::Session),
            _ => None,
        }
    }
}

#[cfg(windows)]
mod imp {
    use std::path::PathBuf;

    #[link(name = "user32")]
    unsafe extern "system" {
        fn MessageBoxW(owner: isize, text: *const u16, title: *const u16, kind: u32) -> i32;
    }

    const MB_YESNO: u32 = 0x0000_0004;
    const MB_ICONERROR: u32 = 0x0000_0010;
    const MB_SETFOREGROUND: u32 = 0x0001_0000;
    const IDYES: i32 = 6;

    pub fn ask(text: &str) {
        let wide = |text: &str| text.encode_utf16().chain([0]).collect::<Vec<u16>>();
        let (text, title) = (wide(text), wide("Deadlock Pack"));
        let kind = MB_YESNO | MB_ICONERROR | MB_SETFOREGROUND;
        // SAFETY: two texts that end with a zero and outlive the call, and no owner.
        if unsafe { MessageBoxW(0, text.as_ptr(), title.as_ptr(), kind) } == IDYES {
            // Explorer hands an address to the default browser
            let system = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_default());
            let _ = std::process::Command::new(system.join("explorer.exe"))
                .arg(super::RELEASES)
                .spawn();
        }
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn ask(text: &str) {
        eprintln!("{text}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // what GPUI says at the pinned commit, word for word
    const NO_DEVICE: &str = "failed to initialize graphics: Creating DirectX devices: Getting DXGI adapter: \
                             The object was not found. (0x887A0002)";
    const NO_TARGET: &str = "Creating DirectX renderer: Creating DirectComposition: Access is denied.";
    const LOST: &str = "Device lost: Failed to recover from lost DirectX device after multiple attempts";
    const NO_DESKTOP: &str = "cannot open windows: this process's window station is not interactive, so it \
                              can't show windows";
    const OTHER: &str = "the kit's fonts: no such font";

    #[test]
    fn no_graphics_sends_the_player_to_the_driver() {
        for cause in [NO_DEVICE, NO_TARGET, LOST] {
            let text = message(cause, false, true).unwrap();
            assert!(
                text.contains("Direct3D 11") && text.contains("graphics driver"),
                "{text}"
            );
        }
    }

    #[test]
    fn another_cause_does_not_blame_the_driver() {
        let text = message(OTHER, false, true).unwrap();
        assert!(!text.contains("Direct3D") && !text.contains("driver"), "{text}");
        assert!(text.contains("Restart the PC"), "{text}");
    }

    #[test]
    fn every_message_has_a_way_on_and_never_the_raw_cause() {
        for cause in [NO_DEVICE, OTHER] {
            let text = message(cause, false, true).unwrap();
            assert!(text.ends_with("Open the releases page?"), "{text}");
            assert!(!text.contains(cause) && !text.contains("0x"), "{text}");
        }
    }

    #[test]
    fn the_log_is_named_only_when_the_cause_is_in_it() {
        assert!(
            message(NO_DEVICE, false, true)
                .unwrap()
                .contains("install-log.txt")
        );
        assert!(
            !message(NO_DEVICE, false, false)
                .unwrap()
                .contains("install-log.txt")
        );
    }

    #[test]
    fn the_old_version_tells_the_player_when_one_waits() {
        assert_eq!(message(NO_DEVICE, true, true), None);
        assert_eq!(message(OTHER, true, true), None);
    }

    #[test]
    fn a_box_nobody_can_see_is_not_opened() {
        assert_eq!(message(NO_DESKTOP, false, true), None);
    }

    #[test]
    fn only_the_windows_own_threads_can_end_the_app() {
        assert!(of_the_window(Some("main")));
        assert!(of_the_window(Some("VSyncProvider")));
        // the engine's threads catch their own and tell the window
        assert!(!of_the_window(None));
        assert!(!of_the_window(Some("worker")));
    }

    #[test]
    fn what_windows_left_behind_a_text_stays_out_of_the_log() {
        // the name of the graphics card comes with the rest of its 128 characters
        assert_eq!(clean("Using GPU: Sample 1\0\0\u{1}rest"), "Using GPU: Sample 1");
        assert_eq!(
            clean("Not implemented. (0x80004001)"),
            "Not implemented. (0x80004001)"
        );
    }

    #[test]
    fn a_failure_is_only_made_when_it_is_asked_for() {
        assert_eq!(Pretend::read(None), None);
        assert_eq!(Pretend::read(Some("")), None);
        assert_eq!(Pretend::read(Some("graphics")), Some(Pretend::Graphics));
        assert_eq!(Pretend::read(Some("session")), Some(Pretend::Session));
    }
}
