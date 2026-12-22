//! The window: one Tauri 2 webview with the page in ui/, and the commands the page calls.
use crate::Args;
use dlpack_core::download::{Downloader, HttpDownloader};
use dlpack_shell::run::{self, Reply, Step};
use dlpack_shell::setup::{Choices, Session, Setup};
use dlpack_shell::update::{self, Store, SwapError, Update};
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
    AppHandle, LogicalSize, Manager, PhysicalPosition, Theme, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder, WindowEvent,
};

const TITLE: &str = "Deadlock Pack";
const VERSION: &str = env!("CARGO_PKG_VERSION");
/// The builds for review never replace themselves: what is downloaded would not be a practice build.
const APP_UPDATES: bool = !run::PRACTICE_ONLY || cfg!(feature = "test-server");
/// The design's width, and its height before anything is opened.
const WIDTH: f64 = 560.0;
const START_HEIGHT: f64 = 176.0;

/// What the commands share. The session is made on the first request.
#[derive(Clone)]
struct Shared {
    session: Arc<Mutex<Option<Session>>>,
    installing: Arc<AtomicBool>,
    checking: Arc<AtomicBool>,
}

/// The command line, as far as the window needs it.
struct Start {
    options: dlpack_shell::setup::Options,
    pack: Option<PathBuf>,
    open: Option<String>,
    /// Draws the window as at a larger Windows scaling, to try the layout there.
    scale: f64,
    /// Where downloads go. None with --pack: that pack is the one, and nothing is looked for.
    store: Option<Store>,
    /// Set in a new version: the old one waits for this file.
    drawn: Option<PathBuf>,
    at: Option<(i32, i32)>,
}

struct Bench {
    file: Option<PathBuf>,
    started: Instant,
    /// When the page first painted, before it had any data.
    page_ms: AtomicU64,
}

/// The pack on the command line, else the newest of the one inside the program and the downloaded one.
fn pack_dir(start: &Start) -> Result<PathBuf, String> {
    match &start.pack {
        Some(dir) => Ok(dir.clone()),
        None => dlpack_shell::pack_dir(start.store.as_ref()),
    }
}

fn network() -> Box<dyn Downloader + Send> {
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
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct About {
    version: &'static str,
    app_news: Vec<(String, Vec<String>)>,
    /// The version the player updated from, when this is the first start of a newer one.
    updated_from: String,
    /// What was picked when the app restarted into this version.
    picks: Option<Value>,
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
    }
}

#[tauri::command]
fn seen(start: StartState<'_>) {
    if let Some(store) = &start.store {
        store.seen(VERSION);
    }
}

/// Looks for a new app and a new pack, and downloads them.
#[tauri::command]
async fn check(
    shared: tauri::State<'_, Shared>,
    start: StartState<'_>,
    events: Channel<Update>,
) -> Result<(), String> {
    let Some(store) = start.store.clone() else {
        return Ok(());
    };
    if shared.checking.swap(true, Ordering::SeqCst) {
        return Ok(());
    }
    let pack = blocking(&shared, start.inner().clone(), |s| s.pack.version.clone()).await;
    let done = match pack {
        Ok(pack) => tauri::async_runtime::spawn_blocking(move || {
            let have = update::Have {
                app: VERSION,
                pack: &pack,
                app_updates: APP_UPDATES,
            };
            update::check(&store, network().as_ref(), &have, &mut |u| {
                let _ = events.send(u);
            });
        })
        .await
        .map_err(|e| e.to_string()),
        Err(e) => Err(e),
    };
    shared.checking.store(false, Ordering::SeqCst);
    done
}

/// Switches to the downloaded pack. The page reads the setup again afterwards.
#[tauri::command]
async fn use_pack(shared: tauri::State<'_, Shared>, start: StartState<'_>) -> Result<(), String> {
    let Some(store) = start.store.clone() else {
        return Ok(());
    };
    blocking(&shared, start.inner().clone(), move |s| {
        match store.newer_pack(&s.pack.version) {
            Some(dir) => s.use_pack(&dir),
            None => Ok(()),
        }
    })
    .await?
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
    done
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

/// Runs `work` off the window's thread: it reads and hashes files.
async fn blocking<T: Send + 'static>(
    shared: &Shared,
    start: Arc<Start>,
    work: impl FnOnce(&mut Session) -> T + Send + 'static,
) -> Result<T, String> {
    let session = shared.session.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut held = session.lock().unwrap_or_else(|p| p.into_inner());
        if held.is_none() {
            *held = Some(Session::new(start.options.clone(), pack_dir(&start)?)?);
        }
        match held.as_mut() {
            Some(session) => Ok(work(session)),
            None => Err("The pack is not loaded.".to_string()),
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

type StartState<'a> = tauri::State<'a, Arc<Start>>;

#[tauri::command]
async fn setup(shared: tauri::State<'_, Shared>, start: StartState<'_>) -> Result<Setup, String> {
    let start = start.inner().clone();
    blocking(&shared, start, |s| s.setup(env!("CARGO_PKG_VERSION"))).await
}

/// The panel named on the command line, if any.
#[tauri::command]
fn opening(start: StartState<'_>) -> Option<String> {
    start.open.clone()
}

#[tauri::command]
async fn install(
    shared: tauri::State<'_, Shared>,
    start: StartState<'_>,
    choices: Choices,
    steps: Channel<Step>,
) -> Result<Reply, String> {
    // one at a time, whatever the page does
    if shared.installing.swap(true, Ordering::SeqCst) {
        return Err("An install is already running.".into());
    }
    let start = start.inner().clone();
    let reply = blocking(&shared, start, move |s| {
        run::install(s, &choices, &mut |step| {
            let _ = steps.send(step);
        })
    })
    .await;
    shared.installing.store(false, Ordering::SeqCst);
    reply
}

/// Shows the folder picker and reads the picked folder. False when it was closed without a pick.
#[tauri::command]
async fn choose_folder(
    window: WebviewWindow,
    shared: tauri::State<'_, Shared>,
    start: StartState<'_>,
) -> Result<bool, String> {
    if shared.installing.load(Ordering::SeqCst) {
        return Ok(false);
    }
    let start = start.inner().clone();
    let from = blocking(&shared, start.clone(), |s| s.game.clone()).await?;
    let Some(picked) = pick_folder(window, from).await else {
        return Ok(false);
    };
    blocking(&shared, start, move |s| s.choose(&picked)).await??;
    Ok(true)
}

/// Opens the backup folder or the install log, whichever the finished screen links to.
#[tauri::command]
async fn open_path(
    shared: tauri::State<'_, Shared>,
    start: StartState<'_>,
    which: String,
) -> Result<(), String> {
    let start = start.inner().clone();
    let backup = blocking(&shared, start, |s| s.env.backup_root.clone()).await?;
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

/// Where the window was before it was moved up to fit (first), and where that put it (second).
#[derive(Default)]
struct Moved(Mutex<Option<(i32, i32)>>);

/// Makes the window as tall as the page needs, and keeps it on the screen.
#[tauri::command]
fn fit_height(
    window: WebviewWindow,
    moved: tauri::State<'_, Moved>,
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
    // Any frame Windows keeps around the page counts towards the height on the screen.
    let frame = i64::from(window.outer_size().map_err(error)?.height)
        - i64::from(window.inner_size().map_err(error)?.height);
    window
        .set_size(LogicalSize::new(WIDTH * start.scale, height))
        .map_err(error)?;
    if let Some(area) = area {
        let place = window.outer_position().map_err(error)?;
        let tall = (height * scale).round() as i32 + frame.max(0) as i32;
        let bottom = area.position.y + area.size.height as i32;
        let mut moved = moved.0.lock().unwrap_or_else(|e| e.into_inner());
        // Where the player had it, unless they dragged it since it was moved up.
        let home = match *moved {
            Some((from, to)) if to == place.y => from,
            _ => place.y,
        };
        let y = home.min(bottom - tall).max(area.position.y);
        *moved = (y != home).then_some((home, y));
        if y != place.y {
            window
                .set_position(PhysicalPosition::new(place.x, y))
                .map_err(error)?;
        }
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
fn painted(app: AppHandle, bench: tauri::State<'_, Bench>, start: StartState<'_>, stage: String) {
    if stage == "ready" {
        if let Some(file) = &start.drawn {
            update::drawn(file, VERSION);
        }
        // nothing is installing this early, so old packs can go
        if let (Some(store), Ok(_lock), Ok(used)) = (&start.store, run::lock(), pack_dir(&start)) {
            update::tidy_packs(store, &used);
        }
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

fn open_window(
    app: &tauri::App,
    scale: f64,
    at: Option<(i32, i32)>,
) -> Result<(), Box<dyn std::error::Error>> {
    let builder = WebviewWindowBuilder::new(app, "main", WebviewUrl::App("app/index.html".into()))
        .title(TITLE)
        .inner_size(WIDTH * scale, START_HEIGHT * scale)
        .decorations(false)
        // With a shadow, Windows leaves a white frame around three sides until the window is restored.
        .shadow(false)
        .resizable(false)
        .maximizable(false)
        .center()
        .theme(Some(Theme::Dark))
        .background_color(Color(23, 22, 20, 255))
        // The app's own folder for what WebView2 keeps: %LOCALAPPDATA%\DeadlockPack\webview
        .data_directory(app.path().local_data_dir()?.join("DeadlockPack").join("webview"))
        .zoom_hotkeys_enabled(false)
        .browser_accelerator_keys(cfg!(debug_assertions))
        .general_autofill_enabled(false)
        // Only the app's own page, and no other windows.
        .on_navigation(|url| url.scheme() == "tauri" || url.host_str() == Some("tauri.localhost"))
        .on_new_window(|_, _| NewWindowResponse::Deny);
    let window = builder.build()?;
    // after an update: where the old window is
    if let Some((x, y)) = at {
        window.set_position(PhysicalPosition::new(x, y))?;
        let _ = window.set_focus();
    }
    if scale != 1.0 {
        window.set_zoom(scale)?;
    }
    Ok(())
}

pub fn run(args: Args, started: Instant) {
    // Without the WebView2 runtime there can be no window: say so instead of closing without a word.
    #[cfg(windows)]
    if tauri::webview_version().is_err() {
        fail(
            args.bench.as_deref(),
            "This app needs the Microsoft Edge WebView2 Runtime, which this PC does not have.\n\nInstall it from\nhttps://developer.microsoft.com/microsoft-edge/webview2/\n(\"Evergreen Bootstrapper\"), then start the app again.",
        );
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
    let shared = Shared {
        session: Arc::default(),
        installing: Arc::default(),
        checking: Arc::default(),
    };
    let store = match &args.pack {
        Some(_) => None,
        None => dlpack_shell::store(args.options.sandbox.as_deref()),
    };
    let start = Arc::new(Start {
        options: args.options,
        pack: args.pack,
        open: args.open,
        scale,
        store,
        drawn: args.drawn,
        at: args.at,
    });
    if args.bench.is_none() && start_waiting_update(&start) {
        return;
    }
    let at = start.at;
    let installing = shared.installing.clone();
    let result = tauri::Builder::default()
        .manage(shared)
        .manage(start)
        .manage(Moved::default())
        .manage(Bench {
            file: args.bench,
            started,
            page_ms: AtomicU64::new(0),
        })
        .invoke_handler(tauri::generate_handler![
            setup,
            opening,
            about,
            seen,
            check,
            use_pack,
            restart,
            install,
            choose_folder,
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
            if let Err(e) = open_window(app, scale, at) {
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
