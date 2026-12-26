//! The window: one Tauri 2 webview with the page in ui/, and the commands the page calls.
use crate::Args;
use dlpack_core::download::{Downloader, HttpDownloader};
use dlpack_shell::Mods;
use dlpack_shell::back::{self, Cleaned, GoingBack};
use dlpack_shell::details;
use dlpack_shell::fetch::{self, Fetch};
use dlpack_shell::pack;
use dlpack_shell::run::{self, Reply, Step};
use dlpack_shell::setup::{Choices, Session, Setup};
use dlpack_shell::shortcut::{self, StartMenu};
use dlpack_shell::trouble::{self, Places};
use dlpack_shell::update::{self, Store, SwapError, Update};
use dlpack_shell::wait::{self, Waits};
use dlpack_shell::window::{self, Moved, START_HEIGHT, Screen, WIDTH};
use serde::Serialize;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::ipc::Channel;
use tauri::webview::NewWindowResponse;
use tauri::window::Color;
use tauri::{
    AppHandle, LogicalSize, Manager, PhysicalPosition, PhysicalSize, Theme, Webview, WebviewUrl,
    WebviewWindow, WebviewWindowBuilder, WindowEvent,
};

const TITLE: &str = "Deadlock Pack";
const VERSION: &str = env!("CARGO_PKG_VERSION");
/// The builds for review never replace themselves: what is downloaded would not be a practice build.
const APP_UPDATES: bool = !run::PRACTICE_ONLY || cfg!(feature = "test-server");

/// What the commands share. The session is made once there is a pack to read.
#[derive(Clone)]
struct Shared {
    mods: Arc<Mods>,
    installing: Arc<AtomicBool>,
    checking: Arc<AtomicBool>,
    /// None where this start of the app leaves the Start menu alone.
    menu: Option<Arc<StartMenu>>,
}

/// The command line, as far as the window needs it.
struct Start {
    open: Option<String>,
    /// Draws the window as at a larger Windows scaling, to try the layout there.
    scale: f64,
    /// Where downloads go. None with --pack: that pack is the one, and nothing is looked for.
    store: Option<Store>,
    /// Set in a new version: the old one waits for this file.
    drawn: Option<PathBuf>,
    /// That file was written.
    told: AtomicBool,
    at: Option<(i32, i32)>,
    /// Windows rounds the window and draws its edge.
    framed: AtomicBool,
}

struct Bench {
    file: Option<PathBuf>,
    started: Instant,
    /// When the page first painted, before it had any data.
    page_ms: AtomicU64,
}

fn network() -> Box<dyn Downloader + Send + Sync> {
    #[cfg(feature = "test-server")]
    if let Ok(server) = std::env::var("DLP_UPDATE_SERVER") {
        return Box::new(Redirected(update::Redirect {
            inner: HttpDownloader,
            server,
        }));
    }
    Box::new(HttpDownloader)
}

#[cfg(feature = "test-server")]
struct Redirected(update::Redirect<HttpDownloader>);

#[cfg(feature = "test-server")]
impl Downloader for Redirected {
    fn get(&self, url: &str, from: u64) -> Result<dlpack_core::download::Response<'_>, String> {
        self.0.get(url, from)
    }

    fn get_within(&self, url: &str, time: Duration) -> Result<dlpack_core::download::Response<'_>, String> {
        self.0.get_within(url, time)
    }

    fn pause(&self, time: Duration) {
        self.0.pause(time);
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct About {
    version: &'static str,
    app_news: Vec<pack::Entry>,
    /// The version the player updated from, when this is the first start of a newer one.
    updated_from: String,
    /// What was picked when the app restarted into this version.
    picks: Option<Value>,
    /// Windows draws the window's edge: the page leaves its own out.
    framed: bool,
}

/// What the page needs about the app itself, once, before it draws.
#[tauri::command]
fn about(start: StartState<'_>) -> About {
    let store = start.store.as_ref();
    About {
        version: VERSION,
        app_news: update::app_news(),
        updated_from: store.map(|s| s.updated_from(VERSION)).unwrap_or_default(),
        picks: store.and_then(|s| {
            let file = s.dir.join("picks.json");
            let picks = std::fs::read(&file).ok();
            let _ = std::fs::remove_file(&file);
            // only the version that was restarted into gets them
            picks
                .filter(|_| start.drawn.is_some())
                .and_then(|b| serde_json::from_slice(&b).ok())
        }),
        framed: start.framed.load(Ordering::SeqCst),
    }
}

#[tauri::command]
fn seen(start: StartState<'_>) {
    if let Some(store) = &start.store {
        store.seen(VERSION);
    }
}

/// Looks for a new app and new mods, and downloads them. `asked`: the player pressed the button.
#[tauri::command]
async fn check(
    shared: tauri::State<'_, Shared>,
    start: StartState<'_>,
    events: Channel<Update>,
    asked: Option<bool>,
) -> Result<(), String> {
    let Some(store) = start.store.clone() else {
        return Ok(());
    };
    if shared.checking.swap(true, Ordering::SeqCst) {
        return Ok(());
    }
    let mods = shared.mods.clone();
    let done = tauri::async_runtime::spawn_blocking(move || {
        let have = update::Have {
            app: VERSION,
            mods: mods.shown_serial(),
            app_updates: APP_UPDATES,
        };
        let asked = asked.unwrap_or(false);
        let at = Places::downloads(Some(&store));
        update::check_with(&store, network().as_ref(), &have, asked, &mut |u| {
            let _ = events.send(trouble::update(u, &at));
        });
    })
    .await
    .map_err(|e| e.to_string());
    shared.checking.store(false, Ordering::SeqCst);
    done
}

/// Fetches the mods on a PC that has none that work.
#[tauri::command]
async fn fetch(shared: tauri::State<'_, Shared>, events: Channel<Fetch>) -> Result<(), String> {
    let mods = shared.mods.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let at = Places::downloads(mods.store.as_ref());
        mods.fetch(network().as_ref(), VERSION, Duration::ZERO, &mut |e| {
            let _ = events.send(trouble::fetch(e, &at));
        });
    })
    .await
    .map_err(|e| e.to_string())
}

/// Switches to the downloaded mods. The page reads the setup again afterwards.
#[tauri::command]
async fn use_pack(shared: tauri::State<'_, Shared>) -> Result<(), String> {
    let mods = shared.mods.clone();
    tauri::async_runtime::spawn_blocking(move || mods.use_newer().map_err(|e| trouble::unread(&mods, &e)))
        .await
        .map_err(|e| e.to_string())?
}

/// Puts the downloaded version in place and starts it; this one ends once the new window is up.
#[tauri::command]
async fn restart(
    app: AppHandle,
    window: WebviewWindow,
    shared: tauri::State<'_, Shared>,
    start: StartState<'_>,
    picks: Value,
) -> Result<(), String> {
    let Some(store) = start.store.clone().filter(|_| APP_UPDATES) else {
        return Err("This build does not replace itself.".into());
    };
    // no install may run, or start, while the program is replaced
    if shared.installing.swap(true, Ordering::SeqCst) {
        return Err("An install is running.".into());
    }
    let at = window.outer_position().ok().map(|p| (p.x, p.y));
    let done = tauri::async_runtime::spawn_blocking(move || {
        let _lock = run::lock().map_err(|r| r.why)?;
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let file = store.dir.join("picks.json");
        let _ = std::fs::write(&file, picks.to_string());
        update::start_new(&store, &exe, VERSION, at).map_err(|e| {
            let _ = std::fs::remove_file(&file);
            match e {
                SwapError::Place(why) => why,
                SwapError::Start(why) => {
                    // the page shows it now, not at the next check
                    let _ = store.change(|m| m.report = None);
                    why
                }
            }
        })
    })
    .await
    .map_err(|e| e.to_string())
    .and_then(|r| r);
    match done {
        Ok(()) => app.exit(0),
        Err(_) => shared.installing.store(false, Ordering::SeqCst),
    }
    done.map_err(|e| trouble::update_text(&e, &Places::default()))
}

/// Before the window: a version downloaded last time takes over now. True when it did.
fn start_waiting_update(start: &Start) -> bool {
    let Some(store) = start.store.as_ref().filter(|_| APP_UPDATES) else {
        return false;
    };
    // a new version started by an old one is already the one to run
    if start.drawn.is_some() {
        return false;
    }
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    update::tidy(store, &exe);
    if store.staged_app(VERSION).is_none() {
        return false;
    }
    let Ok(_lock) = run::lock() else { return false };
    match update::start_new(store, &exe, VERSION, None) {
        Ok(()) => true,
        Err(SwapError::Start(_)) => false, // reported at the next check
        Err(SwapError::Place(why)) => {
            let _ = store.change(|m| m.report = Some(why));
            false
        }
    }
}

/// Runs `work` off the window's thread: it reads and hashes files. None: there is no pack to read yet.
async fn blocking<T: Send + 'static>(
    shared: &Shared,
    work: impl FnOnce(&mut Session) -> T + Send + 'static,
) -> Result<Option<T>, String> {
    let mods = shared.mods.clone();
    tauri::async_runtime::spawn_blocking(move || mods.with(work))
        .await
        .map_err(|e| e.to_string())?
}

type StartState<'a> = tauri::State<'a, Arc<Start>>;

/// Null on a PC that has nothing to read yet: the page then calls `fetch`.
#[tauri::command]
async fn setup(shared: tauri::State<'_, Shared>) -> Result<Option<Setup>, String> {
    let read = blocking(&shared, |s| s.setup(VERSION)).await;
    read.map_err(|e| trouble::unread(&shared.mods, &e))
}

/// What "Copy details" puts on the clipboard. `said` is what the window says.
#[tauri::command]
async fn details(shared: tauri::State<'_, Shared>, said: String) -> Result<String, String> {
    let mods = shared.mods.clone();
    tauri::async_runtime::spawn_blocking(move || details::text(&mods, &said))
        .await
        .map_err(|e| e.to_string())
}

/// The panel named on the command line, if any.
#[tauri::command]
fn opening(start: StartState<'_>) -> Option<String> {
    start.open.clone()
}

/// Runs what changes the game: one at a time, whatever the page does, and the window stays open meanwhile.
async fn changing<T: Send + 'static>(
    shared: &Shared,
    work: impl FnOnce(&mut Session) -> T + Send + 'static,
    crashed: impl FnOnce(&str) -> T,
) -> Result<T, String> {
    if shared.installing.swap(true, Ordering::SeqCst) {
        return Err("An install is already running.".into());
    }
    let done = blocking(shared, work).await;
    shared.installing.store(false, Ordering::SeqCst);
    match done {
        Ok(done) => done.ok_or_else(|| "The mods are not here yet.".to_string()),
        Err(e) => Ok(crashed(&e)),
    }
}

#[tauri::command]
async fn install(
    shared: tauri::State<'_, Shared>,
    choices: Choices,
    steps: Channel<Step>,
) -> Result<Reply, String> {
    let menu = shared.menu.clone();
    let work = move |s: &mut Session| {
        let reply = run::install(s, &choices, &mut |step| {
            let _ = steps.send(step);
        });
        if let Some(menu) = menu.filter(|_| reply.ok) {
            menu.installed(&s.env.backup_root.join(run::LOG_NAME));
        }
        reply
    };
    changing(&shared, work, run::broke_off).await
}

/// What can be undone, taken out and cleaned up.
#[tauri::command]
async fn going_back(shared: tauri::State<'_, Shared>) -> Result<Option<GoingBack>, String> {
    blocking(&shared, back::going_back).await
}

#[tauri::command]
async fn undo(shared: tauri::State<'_, Shared>, steps: Channel<Step>) -> Result<Reply, String> {
    let work = move |s: &mut Session| {
        back::undo(s, &mut |step| {
            let _ = steps.send(step);
        })
    };
    changing(&shared, work, back::broke_off).await
}

/// `own`: the player's own mods stay.
#[tauri::command]
async fn remove(shared: tauri::State<'_, Shared>, own: bool, steps: Channel<Step>) -> Result<Reply, String> {
    let work = move |s: &mut Session| {
        back::remove(s, own, &mut |step| {
            let _ = steps.send(step);
        })
    };
    changing(&shared, work, back::broke_off).await
}

#[tauri::command]
async fn clean_backups(shared: tauri::State<'_, Shared>, names: Vec<String>) -> Result<Cleaned, String> {
    let left = names.len();
    changing(
        &shared,
        move |s| back::clean(s, &names),
        |e| back::not_cleaned(left, trouble::clean_broke_off(e)),
    )
    .await
}

/// Only after the player has pressed the link for it.
#[tauri::command]
async fn steam_check(shared: tauri::State<'_, Shared>) -> Result<(), String> {
    blocking(&shared, |s| back::steam_check(s))
        .await?
        .unwrap_or(Ok(()))
}

#[tauri::command]
async fn game_running() -> Result<bool, String> {
    tauri::async_runtime::spawn_blocking(wait::game_running)
        .await
        .map_err(|e| e.to_string())
}

/// Returns when the game is closed: true, or false when `stop_waiting` called wait `turn` off. The window can be
/// closed meanwhile, nothing is being written: `installing` stays off, and the wait ends with the program.
#[tauri::command]
async fn wait_for_game(waits: tauri::State<'_, Arc<Waits>>, turn: u64) -> Result<bool, String> {
    let waits = waits.inner().clone();
    tauri::async_runtime::spawn_blocking(move || waits.closed(turn, wait::EVERY, &wait::game_running))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn stop_waiting(waits: tauri::State<'_, Arc<Waits>>, turn: u64) {
    waits.stop(turn);
}

/// Whether the app is in the Start menu: "in", "out", or null where the page has nothing to offer.
#[tauri::command]
async fn start_menu(shared: tauri::State<'_, Shared>) -> Result<Option<&'static str>, String> {
    let Some(menu) = shared.menu.clone() else {
        return Ok(None);
    };
    tauri::async_runtime::spawn_blocking(move || menu.state())
        .await
        .map_err(|e| e.to_string())
}

/// Puts the app into the Start menu or takes it out. Gives what is so afterwards.
#[tauri::command]
async fn set_start_menu(shared: tauri::State<'_, Shared>, on: bool) -> Result<Option<&'static str>, String> {
    let Some(menu) = shared.menu.clone() else {
        return Ok(None);
    };
    tauri::async_runtime::spawn_blocking(move || menu.set(on))
        .await
        .map_err(|e| e.to_string())?
}

/// Shows the folder picker and reads the picked folder. False when it was closed without a pick.
#[tauri::command]
async fn choose_folder(window: WebviewWindow, shared: tauri::State<'_, Shared>) -> Result<bool, String> {
    if shared.installing.load(Ordering::SeqCst) {
        return Ok(false);
    }
    let Some(from) = blocking(&shared, |s| s.game.clone()).await? else {
        return Ok(false);
    };
    let Some(picked) = pick_folder(window, from).await else {
        return Ok(false);
    };
    blocking(&shared, move |s| s.choose(&picked))
        .await?
        .unwrap_or(Ok(()))?;
    Ok(true)
}

/// Keeps the picks that are not installed yet for the next start. Null: there are none.
#[tauri::command]
async fn keep_picks(shared: tauri::State<'_, Shared>, picks: Option<Value>) -> Result<(), String> {
    blocking(&shared, move |s| s.keep_picks(picks.as_ref()))
        .await
        .map(|_| ())
}

/// Opens the backup folder or the install log, whichever the finished screen links to.
#[tauri::command]
async fn open_path(shared: tauri::State<'_, Shared>, which: String) -> Result<(), String> {
    let Some(backup) = blocking(&shared, |s| s.env.backup_root.clone()).await? else {
        return Ok(());
    };
    let path = match which.as_str() {
        "backup" => backup,
        "log" => backup.join(run::LOG_NAME),
        _ => return Ok(()),
    };
    #[cfg(windows)]
    if path.exists() {
        let system = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_default());
        let program = if path.is_dir() {
            system.join("explorer.exe")
        } else {
            system.join(r"System32\notepad.exe")
        };
        std::process::Command::new(program)
            .arg(path)
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    #[cfg(not(windows))]
    let _ = path;
    Ok(())
}

#[cfg(windows)]
async fn pick_folder(window: WebviewWindow, start: Option<PathBuf>) -> Option<PathBuf> {
    let mut dialog = rfd::AsyncFileDialog::new()
        .set_title("Pick the Deadlock folder (the one that contains the \"game\" folder)")
        .set_parent(&window);
    if let Some(dir) = start {
        dialog = dialog.set_directory(dir);
    }
    dialog.pick_folder().await.map(|f| f.path().to_path_buf())
}

#[cfg(not(windows))]
async fn pick_folder(_: WebviewWindow, _: Option<PathBuf>) -> Option<PathBuf> {
    std::env::var_os("DLP_PICK").map(PathBuf::from)
}

/// Where the window was moved up from, so that it can go back.
#[derive(Default)]
struct Home(Mutex<Moved>);

/// Makes the window as tall as the page needs, and keeps it on the screen. While rows open this runs once a frame
/// (the page has one such call under way at a time), so what has not changed is left alone.
#[tauri::command]
fn fit_height(
    window: WebviewWindow,
    moved: tauri::State<'_, Home>,
    start: StartState<'_>,
    height: f64,
) -> Result<(), String> {
    if !height.is_finite() {
        return Ok(());
    }
    let error = |e: tauri::Error| e.to_string();
    let scale = window.scale_factor().map_err(error)?;
    let monitor = window.current_monitor().map_err(error)?;
    let area = monitor.map(|m| *m.work_area());
    let tallest = area.map_or(2000.0, |a| f64::from(a.size.height) / scale);
    let height = (height * start.scale).clamp(120.0, tallest.max(120.0));
    let size: PhysicalSize<u32> = LogicalSize::new(WIDTH * start.scale, height).to_physical(scale);
    let inner = window.inner_size().map_err(error)?;
    let mut place = None;
    if let Some(area) = area {
        // Any frame Windows keeps around the page counts towards the height on the screen.
        let frame = window
            .outer_size()
            .map_err(error)?
            .height
            .saturating_sub(inner.height);
        let at = window.outer_position().map_err(error)?;
        let bottom = area.position.y + area.size.height as i32;
        let mut moved = moved.0.lock().unwrap_or_else(|e| e.into_inner());
        let tall = (size.height + frame) as i32;
        let y = window::top_for(at.y, tall, area.position.y, bottom, &mut moved);
        place = (y != at.y).then_some((PhysicalPosition::new(at.x, y), y > at.y));
    }
    let go = |to: PhysicalPosition<i32>| window.set_position(to).map_err(error);
    // Going down it moves first, going up it is resized first: so nothing under it shows in between.
    if let Some((to, true)) = place {
        go(to)?;
    }
    if size != inner {
        window.set_size(size).map_err(error)?;
    }
    if let Some((to, false)) = place {
        go(to)?;
    }
    Ok(())
}

#[tauri::command]
fn minimise(window: WebviewWindow) {
    let _ = window.minimize();
}

#[tauri::command]
fn close(window: WebviewWindow) {
    let _ = window.close();
}

/// Time since Windows created the process, which includes loading the program.
#[cfg(windows)]
fn since_start(_: Instant) -> Duration {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentProcess() -> isize;
        fn GetProcessTimes(
            process: isize,
            created: *mut u64,
            exited: *mut u64,
            kernel: *mut u64,
            user: *mut u64,
        ) -> i32;
        fn GetSystemTimePreciseAsFileTime(now: *mut u64);
    }
    let (mut created, mut exited, mut kernel, mut user, mut now) = (0u64, 0u64, 0u64, 0u64, 0u64);
    // SAFETY: each pointer is to a local u64, which has the size of a FILETIME.
    unsafe {
        GetSystemTimePreciseAsFileTime(&mut now);
        GetProcessTimes(
            GetCurrentProcess(),
            &mut created,
            &mut exited,
            &mut kernel,
            &mut user,
        );
    }
    // FILETIME counts in units of 100 ns.
    Duration::from_nanos(now.saturating_sub(created).saturating_mul(100))
}

#[cfg(not(windows))]
fn since_start(started: Instant) -> Duration {
    started.elapsed()
}

/// The page reports that it has painted: "page" before it has data, "ready" with the whole window drawn.
#[tauri::command]
fn painted(
    app: AppHandle,
    bench: tauri::State<'_, Bench>,
    shared: tauri::State<'_, Shared>,
    start: StartState<'_>,
    stage: String,
) {
    // A new version tells the old one that its window is up. With no mods on this PC yet (the first start after
    // 7.0.0-beta.3) that is as soon as the page is there: the download must not be what the old one waits for.
    let up = stage == "ready" || (stage == "page" && shared.mods.nothing_to_read());
    if up
        && let Some(file) = &start.drawn
        && !start.told.swap(true, Ordering::SeqCst)
    {
        let answer = start.store.as_ref().map(|s| s.drawn_answer(file, VERSION));
        update::drawn(file, answer.as_deref().unwrap_or(VERSION));
    }
    // nothing is installing this early, so old sets can go
    if stage == "ready"
        && let (Some(store), Ok(_lock)) = (&start.store, run::lock())
    {
        fetch::tidy(store, shared.mods.in_use().as_deref());
    }
    // the program may have been moved since the last start
    if stage == "ready"
        && let Some(menu) = shared.menu.clone()
    {
        tauri::async_runtime::spawn_blocking(move || menu.started(|| run::lock().ok()));
    }
    let Some(file) = &bench.file else { return };
    let ms = since_start(bench.started).as_millis() as u64;
    if stage == "page" {
        bench.page_ms.store(ms, Ordering::SeqCst);
        return;
    }
    let _ = std::fs::write(
        file,
        format!(
            "page_ms={}\npainted_ms={ms}\n",
            bench.page_ms.load(Ordering::SeqCst)
        ),
    );
    app.exit(0);
}

/// A message box for when there is no window to show a problem in.
fn fail(bench: Option<&Path>, text: &str) -> ! {
    if let Some(file) = bench {
        let _ = std::fs::write(file, format!("failed={text}\n"));
    } else {
        #[cfg(windows)]
        rfd::MessageDialog::new()
            .set_title(TITLE)
            .set_level(rfd::MessageLevel::Error)
            .set_description(text)
            .show();
        eprintln!("{text}");
    }
    std::process::exit(1);
}

/// Microsoft's page for the runtime the window is drawn with.
#[cfg(windows)]
const WEBVIEW2_PAGE: &str = "https://developer.microsoft.com/microsoft-edge/webview2/";

/// A PC without WebView2: a question instead of an address to type off.
#[cfg(windows)]
fn no_webview(bench: Option<&Path>) -> ! {
    let text = "This app needs Microsoft Edge WebView2, which is missing on this PC. \
                Open Microsoft's download page?";
    if let Some(file) = bench {
        let _ = std::fs::write(file, format!("failed={text}\n"));
    } else {
        let answer = rfd::MessageDialog::new()
            .set_title(TITLE)
            .set_level(rfd::MessageLevel::Error)
            .set_description(text)
            .set_buttons(rfd::MessageButtons::YesNo)
            .show();
        if answer == rfd::MessageDialogResult::Yes {
            // Explorer hands an address to the default browser.
            let system = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_default());
            let _ = std::process::Command::new(system.join("explorer.exe"))
                .arg(WEBVIEW2_PAGE)
                .spawn();
        }
    }
    std::process::exit(1);
}

/// The folders Windows lists for the runtime, as the loader reads them: for all users (in the 32-bit part of the
/// registry), then for this one.
#[cfg(windows)]
fn registered_webview() -> [Option<String>; 2] {
    use windows_registry::{CURRENT_USER, LOCAL_MACHINE};
    // the number is WebView2 itself, the released channel
    const APP: &str = r"Microsoft\EdgeUpdate\ClientState\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}";
    [
        (LOCAL_MACHINE, r"SOFTWARE\WOW6432Node"),
        (CURRENT_USER, "SOFTWARE"),
    ]
    .map(|(hive, software)| {
        hive.open(format!(r"{software}\{APP}"))
            .and_then(|key| key.get_string("EBWebView"))
            .ok()
    })
}

/// The colour behind the page.
fn background() -> Color {
    let [r, g, b] = window::BACKGROUND;
    // a build for checking can paint it loud, to make a frame in which the window is ahead of the page visible
    #[cfg(feature = "practice-only")]
    if std::env::var_os("DLP_LOUD_BACKGROUND").is_some() {
        return Color(255, 0, 255, 255);
    }
    Color(r, g, b, 255)
}

#[cfg(windows)]
#[link(name = "dwmapi")]
unsafe extern "system" {
    fn DwmSetWindowAttribute(window: isize, attribute: u32, value: *const u32, size: u32) -> i32;
    fn DwmExtendFrameIntoClientArea(window: isize, margins: *const [i32; 4]) -> i32;
}

/// One of the window's looks that Windows keeps as a number. False when this Windows does not know it.
#[cfg(windows)]
fn set_look(window: isize, attribute: u32, value: u32) -> bool {
    // SAFETY: the attributes used here are read from a u32, and one this Windows doesn't know is refused.
    unsafe { DwmSetWindowAttribute(window, attribute, &value, size_of::<u32>() as u32) >= 0 }
}

/// Windows has a colour's bytes the other way round: 0x00BBGGRR.
#[cfg(windows)]
fn colorref([r, g, b]: [u8; 3]) -> u32 {
    u32::from_le_bytes([r, g, b, 0])
}

/// Asks Windows 11 for its round corners and gives the edge it draws along them the page's colour. Windows does both
/// itself, at any scaling and at every height, so the page is not asked for anything while the window grows. The
/// shadow every round window has there comes with it. False on Windows 10: the window is square there and the page
/// draws the edge.
#[cfg(windows)]
fn round_corners(window: &WebviewWindow) -> bool {
    const CORNER_PREFERENCE: u32 = 33;
    const ROUND: u32 = 2;
    const BORDER_COLOR: u32 = 34;
    // a build for checking can leave the window square, to compare the two
    #[cfg(feature = "practice-only")]
    if std::env::var_os("DLP_SQUARE").is_some() {
        return false;
    }
    let Ok(handle) = window.hwnd() else { return false };
    let handle = handle.0 as isize;
    set_look(handle, CORNER_PREFERENCE, ROUND) && set_look(handle, BORDER_COLOR, colorref(window::EDGE))
}

/// Takes the style that gives a window its buttons away, for good: Tauri sets it again whenever it shows the window.
/// Minimising from the taskbar and Alt+F4 don't need it. Only the menu behind Alt+Space goes with it.
#[cfg(windows)]
fn no_buttons(window: isize) {
    const STYLE: i32 = -16;
    const SYSTEM_MENU: u32 = 0x0008_0000;
    type Proc = unsafe extern "system" fn(isize, u32, usize, isize, usize, usize) -> isize;
    #[link(name = "comctl32")]
    unsafe extern "system" {
        fn SetWindowSubclass(window: isize, call: Proc, id: usize, data: usize) -> i32;
        fn DefSubclassProc(window: isize, message: u32, w: usize, l: isize) -> isize;
    }
    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetWindowLongW(window: isize, index: i32) -> i32;
        fn SetWindowLongW(window: isize, index: i32, value: i32) -> i32;
    }
    unsafe extern "system" fn call(
        window: isize,
        message: u32,
        w: usize,
        l: isize,
        _: usize,
        _: usize,
    ) -> isize {
        const STYLE_CHANGING: u32 = 0x7c;
        // SAFETY: with this message Windows passes the old and the new style, two u32, and reads the new one back.
        unsafe {
            if message == STYLE_CHANGING && w as i32 == STYLE {
                (*(l as *mut [u32; 2]))[1] &= !SYSTEM_MENU;
            }
            DefSubclassProc(window, message, w, l)
        }
    }
    // SAFETY: called on the window's own thread, and `call` lives as long as the program. Setting the style, even to
    // what it is, sends the message above.
    unsafe {
        if SetWindowSubclass(window, call, 0x6c70, 0) != 0 {
            SetWindowLongW(window, STYLE, GetWindowLongW(window, STYLE));
        }
    }
}

/// Lets Windows 11 fill the window behind the page. When the window grows, Windows draws its edge at the new size at
/// once, but shows what the program paints inside, its background too, a picture or two later: until then the desktop
/// is seen through the new part. The window's frame is drawn together with the edge, so it is stretched behind the
/// whole page, in the colour of the background. That is done before the window is first shown, so it has this one
/// colour from its first picture on. The frame's own buttons would be seen until the page is there, so it gets none.
#[cfg(windows)]
fn fill_frame(window: &WebviewWindow) {
    const CAPTION_COLOR: u32 = 35;
    const WHOLE_WINDOW: [i32; 4] = [-1; 4];
    let Ok(handle) = window.hwnd() else { return };
    let handle = handle.0 as isize;
    let Color(r, g, b, _) = background();
    // SAFETY: the four margins are read during the call.
    if !set_look(handle, CAPTION_COLOR, colorref([r, g, b]))
        || unsafe { DwmExtendFrameIntoClientArea(handle, &WHOLE_WINDOW) } < 0
    {
        return;
    }
    no_buttons(handle);
    // where the program's own background is black, the frame is seen as it is: Windows adds the two colours up there
    let _ = AsRef::<Webview>::as_ref(window)
        .window()
        .set_background_color(Some(Color(0, 0, 0, 255)));
}

#[cfg(not(windows))]
fn fill_frame(_: &WebviewWindow) {}

#[cfg(not(windows))]
fn round_corners(_: &WebviewWindow) -> bool {
    false
}

fn open_window(
    app: &tauri::App,
    scale: f64,
    at: Option<(i32, i32)>,
    #[cfg_attr(not(windows), allow(unused_variables))] bench: Option<&Path>,
) -> Result<(), Box<dyn std::error::Error>> {
    let part = |at: &PhysicalPosition<i32>, size: &PhysicalSize<u32>| Screen {
        x: at.x,
        y: at.y,
        width: size.width as i32,
        height: size.height as i32,
    };
    // after an update: where the old window is, if any of that is on a screen
    let old = at.and_then(|(x, y)| {
        let size = PhysicalSize::new(WIDTH as u32, START_HEIGHT as u32);
        let window = part(&PhysicalPosition::new(x, y), &size);
        let screens = app.available_monitors().ok()?;
        let on = screens
            .iter()
            .find(|m| window::overlaps(window, part(m.position(), m.size())))?;
        Some(((x, y), on.scale_factor()))
    });
    let place = match (old, app.primary_monitor()?) {
        (Some(old), _) => Some(old),
        (None, Some(m)) => {
            let area = part(&m.work_area().position, &m.work_area().size);
            let zoom = m.scale_factor();
            Some((window::opening_place(area, zoom * scale), zoom))
        }
        (None, None) => None,
    };
    let builder = WebviewWindowBuilder::new(app, "main", WebviewUrl::App("app/index.html".into()))
        .title(TITLE)
        .inner_size(WIDTH * scale, START_HEIGHT * scale)
        .decorations(false)
        // With a shadow, Windows leaves a white frame around three sides until the window is restored.
        .shadow(false)
        .resizable(false)
        .maximizable(false)
        // until its corners are round and it is in its place, so that it isn't seen without either first
        .visible(false)
        .theme(Some(Theme::Dark))
        .background_color(background())
        // The app's own folder for what WebView2 keeps: %LOCALAPPDATA%\DeadlockPack\webview
        .data_directory(app.path().local_data_dir()?.join("DeadlockPack").join("webview"))
        .zoom_hotkeys_enabled(false)
        .browser_accelerator_keys(cfg!(debug_assertions))
        .general_autofill_enabled(false)
        // so that pasting doesn't ask: only the app's own page runs in here
        .enable_clipboard_access()
        // Only the app's own page, and no other windows.
        .on_navigation(|url| url.scheme() == "tauri" || url.host_str() == Some("tauri.localhost"))
        .on_new_window(|_, _| NewWindowResponse::Deny);
    let builder = match place {
        Some((at, zoom)) => {
            let at = PhysicalPosition::<i32>::from(at).to_logical::<f64>(zoom);
            builder.position(at.x, at.y)
        }
        None => builder.center(),
    };
    // whatever stops the webview here, the player can only mend it through WebView2
    #[cfg(windows)]
    let window = builder.build().unwrap_or_else(|e| {
        eprintln!("{e}");
        no_webview(bench)
    });
    #[cfg(not(windows))]
    let window = builder.build()?;
    // the page asks for this with `about`, which waits for the window's thread
    let framed = round_corners(&window);
    app.state::<Arc<Start>>().framed.store(framed, Ordering::SeqCst);
    if framed {
        fill_frame(&window);
    }
    // The builder can miss the old window's place by a screen, or when it is partly off the screen.
    if let Some((at, _)) = old {
        window.set_position(PhysicalPosition::<i32>::from(at))?;
    }
    window.show()?;
    if old.is_some() {
        let _ = window.set_focus();
    }
    if scale != 1.0 {
        window.set_zoom(scale)?;
    }
    Ok(())
}

pub fn run(args: Args, started: Instant) {
    // Without the WebView2 runtime there can be no window: say so, and offer Microsoft's download page.
    // The order matters: with nothing registered, the loader behind webview_version() must not be called at all.
    #[cfg(windows)]
    if !dlpack_shell::webview2::usable(registered_webview()) || tauri::webview_version().is_err() {
        no_webview(args.bench.as_deref());
    }
    if let Some(file) = args.bench.clone() {
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(60));
            let _ = std::fs::write(
                file,
                "failed=the window did not report that it had painted within 60 s\n",
            );
            std::process::exit(1);
        });
    }
    let bench_file = args.bench.clone();
    let scale = args.scale;
    let mods = Mods::new(args.options, args.pack);
    let menu = shortcut::of_this_start(
        mods.store.as_ref(),
        mods.options.sandbox.is_some(),
        args.bench.is_some(),
    );
    let shared = Shared {
        mods: Arc::new(mods),
        installing: Arc::default(),
        checking: Arc::default(),
        menu: menu.map(Arc::new),
    };
    let start = Arc::new(Start {
        open: args.open,
        scale,
        store: shared.mods.store.clone(),
        drawn: args.drawn,
        told: AtomicBool::new(false),
        at: args.at,
        framed: AtomicBool::new(false),
    });
    if args.bench.is_none() && start_waiting_update(&start) {
        return;
    }
    let at = start.at;
    let installing = shared.installing.clone();
    let result = tauri::Builder::default()
        .manage(shared)
        .manage(start)
        .manage(Home::default())
        .manage(Arc::new(Waits::default()))
        .manage(Bench {
            file: args.bench,
            started,
            page_ms: AtomicU64::new(0),
        })
        .invoke_handler(tauri::generate_handler![
            setup,
            details,
            opening,
            about,
            seen,
            check,
            fetch,
            use_pack,
            restart,
            install,
            going_back,
            undo,
            remove,
            clean_backups,
            steam_check,
            game_running,
            wait_for_game,
            stop_waiting,
            start_menu,
            set_start_menu,
            choose_folder,
            keep_picks,
            open_path,
            fit_height,
            minimise,
            close,
            painted
        ])
        // closing in the middle of an install would leave the game half written
        .on_window_event(move |_, event| {
            if let WindowEvent::CloseRequested { api, .. } = event
                && installing.load(Ordering::SeqCst)
            {
                api.prevent_close();
            }
        })
        .setup(move |app| {
            if let Err(e) = open_window(app, scale, at, bench_file.as_deref()) {
                fail(
                    bench_file.as_deref(),
                    &format!("The window could not be opened: {e}"),
                );
            }
            Ok(())
        })
        .run(tauri::generate_context!());
    if let Err(e) = result {
        fail(None, &format!("The window could not be opened: {e}"));
    }
}
