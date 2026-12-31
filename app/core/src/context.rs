//! What is on this PC and what is in the pack (Get-Context, L2481-2625).
use crate::addons::{self, PackModPaths, Scan};
use crate::env::{Cpu, Env};
use crate::exact;
use crate::gameinfo;
use crate::maps::{self, MapContext};
use crate::ps::{self, CiMap, eq_ci, list, prop, str_of};
use crate::quality;
use crate::valve;
use crate::video::{self, Values};
use regex_lite::Regex;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::time::SystemTime;

pub const APP_ID: &str = "1422450";

static USRLOCAL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?im)^\s*"?UserSettingsPathID"?\s+"?USRLOCAL"?"#).expect("regex"));
static SETTINGS_FILE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^(user_(keys|convars)_\d+_slot\d+|machine_convars)\.vcfg(_lastclouded)?$")
        .expect("regex")
});

/// A keybind or settings file to copy into a Steam account's folder.
#[derive(Debug, Clone, PartialEq)]
pub struct Carry {
    pub source: PathBuf,
    pub target: PathBuf,
    pub name: String,
}

#[derive(Debug, Clone)]
pub struct ThreadPool {
    pub value: &'static str,
    pub reason: &'static str,
}

#[derive(Clone)]
pub struct Context {
    /// As given; the review text prints it.
    pub game_path: PathBuf,
    pub citadel: PathBuf,
    pub addons_dir: PathBuf,
    pub gameinfo_path: PathBuf,
    pub video_path: PathBuf,
    pub autoexec_path: PathBuf,
    pub userdata_videos: Vec<PathBuf>,
    pub pack_gameinfo: String,
    pub pack_video: String,
    pub pack_autoexec: String,
    pub user_gameinfo: Option<String>,
    pub gameinfo_is_stock: bool,
    /// No sign that the pack was ever installed here.
    pub first_install: bool,
    /// This is the PC as a first install that starts clean takes it: see [`Context::clean`].
    pub clean_start: bool,
    /// Files read byte for byte because they are not UTF-8.
    pub byte_files: Vec<PathBuf>,
    pub user_autoexec: Option<String>,
    pub settings_in_game_folder: bool,
    pub user_video: Option<String>,
    pub user_video_source: Option<PathBuf>,
    pub install_record: Option<Value>,
    pub user_gi: CiMap<String>,
    pub pack_gi: CiMap<String>,
    pub user_video_values: Values,
    pub pack_video_values: Values,
    pub card_mismatch: bool,
    pub cpu: Option<Cpu>,
    pub thread_pool: Option<ThreadPool>,
    pub pack_thread_pool: Option<String>,
    pub stale: CiMap<usize>,
    pub stale_error: Option<String>,
    pub maps: MapContext,
    pub carry: Vec<Carry>,
    pub pack_paths: PackModPaths,
    pub scan: Scan,
    pub scan_error: Option<String>,
    /// Files of the setup that are there and cannot be read (another program holds them). The script cannot open
    /// the game folder then; treating one as not there would plan over the player's settings.
    pub unreadable: Vec<String>,
}

impl Context {
    /// The PC as a first install that starts clean takes it: Valve's gameinfo.gi, of which only the version stamp is
    /// read, and no autoexec.cfg. An install then writes what it would write into a plain game. Everything else is as
    /// read: video.txt, the keybind files, the mods.
    pub fn clean(&self) -> Context {
        let mut c = self.clone();
        c.clean_start = true;
        c.user_autoexec = None;
        c.gameinfo_is_stock = true;
        c.user_gi = gameinfo::values(
            self.user_gameinfo.as_deref(),
            &["GameInfo/PGIVersion".to_string()],
        );
        // nothing of these two files is carried over, so neither is how they were encoded
        c.byte_files
            .retain(|p| *p != self.gameinfo_path && *p != self.autoexec_path);
        c
    }

    /// The bytes an install writes for `text` at `path`.
    pub fn encode(&self, path: &Path, text: &str) -> Vec<u8> {
        let wanted = path.to_string_lossy();
        ps::encode(
            text,
            self.byte_files
                .iter()
                .any(|p| eq_ci(&p.to_string_lossy(), &wanted)),
        )
    }
}

/// Test-DeadlockPath (L289).
pub fn is_game_folder(path: &Path) -> bool {
    let c = ps::pj(path, "game/citadel");
    c.join("gameinfo.gi").is_file() || c.join("pak01_dir.vpk").is_file()
}

/// Get-SteamLibraries and Find-DeadlockPath (L272-321), without the search of every drive.
pub fn find_game(steam: &Path) -> Option<PathBuf> {
    let mut libs = vec![steam.to_path_buf()];
    if let Some(vdf) = ps::read_text(&ps::pj(steam, "steamapps/libraryfolders.vdf")) {
        static PATH: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#""path"\s+"([^"]+)""#).expect("regex"));
        libs.extend(
            PATH.captures_iter(&vdf)
                .map(|m| PathBuf::from(m[1].replace(r"\\", r"\"))),
        );
    }
    static DIR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#""installdir"\s+"([^"]+)""#).expect("regex"));
    libs.iter().find_map(|lib| {
        let acf = ps::read_text(&ps::pj(lib, &format!("steamapps/appmanifest_{APP_ID}.acf")))?;
        let dir = DIR
            .captures(&acf)
            .map_or_else(|| "Deadlock".to_string(), |m| m[1].to_string());
        let candidate = ps::pj(lib, "steamapps/common").join(dir);
        is_game_folder(&candidate).then_some(candidate)
    })
}

fn hidden(path: &Path) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        path.metadata().is_ok_and(|m| m.file_attributes() & 2 != 0)
    }
    #[cfg(not(windows))]
    {
        path.file_name()
            .is_some_and(|n| n.to_string_lossy().starts_with('.'))
    }
}

/// Get-UserDataVideoPaths (L323): one video.txt per Steam account that has Deadlock data.
fn userdata_videos(steam: Option<&Path>) -> Vec<PathBuf> {
    let Some(steam) = steam else { return Vec::new() };
    ps::dir_items(&steam.join("userdata"))
        .unwrap_or_default()
        .into_iter()
        .filter(|a| a.is_dir && !hidden(&a.path))
        .map(|a| a.path.join(APP_ID))
        .filter(|app| app.is_dir())
        .map(|app| ps::pj(&app, "local/cfg/video.txt"))
        .collect()
}

/// Get-ThreadPoolChoice (L385).
pub fn thread_pool_choice(manufacturer: &str, name: &str) -> Option<ThreadPool> {
    static AMD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)AuthenticAMD|\bAMD\b").expect("regex"));
    static INTEL: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i)GenuineIntel|\bIntel\b").expect("regex"));
    static HYBRID: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)\b1[234]th Gen\b|\bCore\(TM\) Ultra\b|\bCore Ultra\b").expect("regex")
    });
    let text = format!("{manufacturer} {name}");
    if AMD.is_match(&text) {
        return Some(ThreadPool {
            value: "4",
            reason: "AMD processor",
        });
    }
    if INTEL.is_match(&text) {
        return Some(if HYBRID.is_match(name) {
            ThreadPool {
                value: "0",
                reason: "Intel with performance + efficiency cores (12th-14th gen or Core Ultra)",
            }
        } else {
            ThreadPool {
                value: "-1",
                reason: "older Intel processor, Valve's default",
            }
        });
    }
    None
}

/// Get-Manifest (L2462). Fails when the file is missing or damaged.
pub fn load_manifest(pack_dir: &Path) -> Result<Value, String> {
    let text = ps::read_text(&pack_dir.join("manifest.json"))
        .filter(|t| !t.is_empty())
        .ok_or("pack\\manifest.json is missing. The bundle is incomplete.")?;
    let manifest: Value = serde_json::from_str(&text).map_err(|e| format!("pack\\manifest.json: {e}"))?;
    if let Some(gi) = ps::read_text(&pack_dir.join("gameinfo.gi")).filter(|t| !t.is_empty()) {
        let bad = quality::problems(&manifest, &gi);
        if !bad.is_empty() {
            return Err(format!(
                "pack\\manifest.json, graphics settings: {}. The bundle is damaged or incomplete.",
                bad.join("; ")
            ));
        }
    }
    Ok(manifest)
}

pub fn uses_userdata_settings(gameinfo: Option<&str>) -> bool {
    gameinfo.is_some_and(|t| USRLOCAL.is_match(t))
}

fn modified(path: &Path) -> Option<SystemTime> {
    path.metadata().and_then(|m| m.modified()).ok()
}

/// Get-SettingsCarryOver (L2433): files in game\citadel\cfg newer than the Steam folder's copy.
fn settings_carry(pack_gameinfo: &str, citadel: &Path, videos: &[PathBuf]) -> Vec<Carry> {
    let mut out = Vec::new();
    if !uses_userdata_settings(Some(pack_gameinfo)) {
        return out;
    }
    let files: Vec<_> = ps::dir_items(&citadel.join("cfg"))
        .unwrap_or_default()
        .into_iter()
        .filter(|f| !f.is_dir && SETTINGS_FILE.is_match(&f.name))
        .collect();
    for video in videos {
        let Some(user_cfg) = video.parent() else { continue };
        for f in &files {
            let target = user_cfg.join(&f.name);
            let newer = !target.is_file() || modified(&target) < modified(&f.path);
            if newer {
                out.push(Carry {
                    source: f.path.clone(),
                    target,
                    name: f.name.clone(),
                });
            }
        }
    }
    out
}

fn pair(values: &CiMap<String>, name: &str) -> Option<String> {
    values.get(name).cloned()
}

/// Get-Context (L2481).
pub fn read(game: &Path, manifest: &Value, env: &Env) -> Context {
    let citadel = ps::pj(game, "game/citadel");
    let addons_dir = citadel.join("addons");
    let gameinfo_path = citadel.join("gameinfo.gi");
    let video_path = ps::pj(&citadel, "cfg/video.txt");
    let autoexec_path = ps::pj(&citadel, "cfg/autoexec.cfg");
    let videos = userdata_videos(env.steam_path.as_deref());
    // the longest part, and nothing else needs its answer: the game's own list of files, held against the pack's
    let stale = {
        let (citadel, pack) = (citadel.clone(), env.pack_dir.clone());
        std::thread::spawn(move || addons::check_stale(&citadel, &pack))
    };

    let pack = |name: &str| ps::read_text(&env.pack_dir.join(name)).unwrap_or_default();
    let (pack_gameinfo, pack_video, pack_autoexec) =
        (pack("gameinfo.gi"), pack("video.txt"), pack("autoexec.cfg"));

    // Files that are not UTF-8 are written back byte for byte.
    let mut byte_files: Vec<PathBuf> = Vec::new();
    let mut read = |p: &Path| {
        let (text, bytes) = ps::read_text_bytes(p)?;
        if bytes {
            byte_files.push(p.to_path_buf());
        }
        Some(text)
    };
    let user_gameinfo = read(&gameinfo_path).filter(|t| !t.is_empty());
    let gameinfo_is_stock = user_gameinfo.as_deref().is_none_or(valve::is_stock);
    let user_autoexec = read(&autoexec_path);
    let settings_in_game_folder =
        user_gameinfo.is_some() && !gameinfo_is_stock && !uses_userdata_settings(user_gameinfo.as_deref());

    // The newest Steam copy is the live video.txt, unless their gameinfo.gi keeps settings in the game folder.
    let mut newest: Option<(Option<SystemTime>, &PathBuf)> = None;
    for p in videos.iter().filter(|p| p.is_file()) {
        let t = modified(p);
        if newest.as_ref().is_none_or(|n| t > n.0) {
            newest = Some((t, p));
        }
    }
    let (mut user_video, mut user_video_source) = (None, None);
    if settings_in_game_folder && video_path.is_file() {
        user_video = read(&video_path);
        user_video_source = Some(video_path.clone());
    } else if let Some((_, p)) = newest {
        user_video = read(p);
        user_video_source = Some(p.clone());
    } else if let Some(legacy) = read(&video_path)
        && video::read(Some(&legacy)).contains("DeviceID")
    {
        user_video = Some(legacy);
        user_video_source = Some(video_path.clone());
    }

    let mut gi_names: Vec<String> = list(prop(manifest, "gameinfoPersonal"))
        .into_iter()
        .map(|x| str_of(Some(x)))
        .collect();
    gi_names.extend(
        [
            "r_aspectratio",
            gameinfo::CAMERA_FOV,
            "r_farz",
            "r_mapextents",
            "thread_pool_option",
            "GameInfo/PGIVersion",
        ]
        .map(String::from),
    );
    for c in quality::controls(manifest) {
        gi_names.extend(quality::names(&quality::positions(c), "gameinfo"));
    }
    gi_names.extend(quality::names(&quality::config_gains(manifest), "was"));
    for entry in exact::entries(manifest) {
        let add = prop(entry, "add").and_then(|a| prop(a, "line"));
        gi_names.extend([prop(entry, "line"), add].map(|line| str_of(line)));
    }
    let install_record: Option<Value> =
        ps::read_text(&citadel.join("deadlockpack_install.json")).and_then(|t| serde_json::from_str(&t).ok());
    let user_gi = gameinfo::values(user_gameinfo.as_deref(), &gi_names);
    let pack_gi = gameinfo::values(Some(&pack_gameinfo), &gi_names);
    let user_video_values = video::read(user_video.as_deref());
    let pack_video_values = video::read(Some(&pack_video));

    // A graphics card that is not in this PC would crash the game, so its lines are left out.
    let mut card_mismatch = false;
    if let (Some(vendor), Some(device)) = (
        user_video_values.get("VendorID"),
        user_video_values.get("DeviceID"),
    ) && !env.gpu_ids.is_empty()
    {
        let id = format!("{vendor}:{device}");
        card_mismatch = !env.gpu_ids.iter().any(|g| eq_ci(g, &id));
    }

    let cpu = env.cpu.clone();
    let thread_pool = cpu
        .as_ref()
        .and_then(|c| thread_pool_choice(&c.manufacturer, &c.name));
    let pack_thread_pool = pair(
        &gameinfo::values(Some(&pack_gameinfo), &["thread_pool_option".to_string()]),
        "thread_pool_option",
    );

    let maps = maps::read_maps(&citadel, &addons_dir, manifest);
    let carry = settings_carry(&pack_gameinfo, &citadel, &videos);
    let record_paths = [
        citadel.join("deadlockpack_install.json"),
        maps::map_record_path(&citadel),
    ];
    let video_read = user_video_source.clone().unwrap_or_else(|| video_path.clone());
    let unreadable: Vec<String> = [
        &gameinfo_path,
        &autoexec_path,
        &video_read,
        &record_paths[0],
        &record_paths[1],
    ]
    .into_iter()
    .filter(|p| p.is_file())
    .filter_map(|p| {
        std::fs::File::open(p)
            .err()
            .map(|e| crate::install::explain(p, e))
    })
    .collect();
    let pack_paths = addons::pack_mod_paths(manifest, &env.pack_dir);
    let (scan, scan_error) = match addons::scan_addons(&addons_dir, manifest, &env.pack_dir, &pack_paths) {
        Ok(s) => (s, None),
        Err(e) => (Scan::default(), Some(e)),
    };

    let (stale, stale_error) = stale
        .join()
        .unwrap_or_else(|crash| std::panic::resume_unwind(crash));

    // The pack was never on this PC: neither of its two marks. Valve's gameinfo.gi says nothing either way: a game
    // update leaves it behind, and a config from somewhere else does not. Mods say nothing either: players have the
    // pack's mods from their makers too, whatever the scan takes them for.
    let first_install = !ps::truthy(install_record.as_ref())
        && !user_autoexec
            .as_deref()
            .unwrap_or_default()
            .contains("// >>> Deadlock pack start");

    Context {
        game_path: game.to_path_buf(),
        citadel,
        addons_dir,
        gameinfo_path,
        video_path,
        autoexec_path,
        userdata_videos: videos,
        pack_gameinfo,
        pack_video,
        pack_autoexec,
        user_gameinfo,
        gameinfo_is_stock,
        first_install,
        clean_start: false,
        byte_files,
        user_autoexec,
        settings_in_game_folder,
        user_video: user_video.filter(|t| !t.is_empty()),
        user_video_source,
        install_record,
        user_gi,
        pack_gi,
        user_video_values,
        pack_video_values,
        card_mismatch,
        cpu,
        thread_pool,
        pack_thread_pool,
        stale,
        stale_error,
        maps,
        carry,
        pack_paths,
        scan,
        scan_error,
        unreadable,
    }
}

#[cfg(all(test, windows))]
mod held_tests {
    use super::*;
    use std::os::windows::fs::OpenOptionsExt;

    #[test]
    fn a_settings_file_that_cannot_be_read_is_not_taken_for_a_missing_one() {
        let root = std::env::temp_dir().join(format!("dlp-unreadable-{}", std::process::id()));
        let game = root.join("game folder");
        std::fs::create_dir_all(ps::pj(&game, "game/citadel/cfg")).unwrap();
        let gameinfo = ps::pj(&game, "game/citadel/gameinfo.gi");
        std::fs::write(&gameinfo, "x").unwrap();
        let env = Env {
            pack_dir: root.clone(),
            backup_root: root.clone(),
            steam_path: None,
            gpu_ids: Vec::new(),
            cpu: None,
            game_running: false,
            sol_cache_dirs: Vec::new(),
            temp_dir: root.clone(),
        };
        let manifest = serde_json::json!({});
        assert!(read(&game, &manifest, &env).unreadable.is_empty());
        let held = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(&gameinfo)
            .unwrap();
        let unreadable = read(&game, &manifest, &env).unreadable;
        assert_eq!(unreadable.len(), 1);
        assert!(
            unreadable[0].contains("being used by another process"),
            "{}",
            unreadable[0]
        );
        drop(held);
        std::fs::remove_dir_all(root).unwrap();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn only_settings_newer_than_the_steam_folders_copy_are_carried_over() {
        let root = std::env::temp_dir().join(format!("dlpack-carry-{}", std::process::id()));
        let (citadel, user) = (root.join("citadel"), root.join("userdata"));
        std::fs::create_dir_all(citadel.join("cfg")).unwrap();
        std::fs::create_dir_all(&user).unwrap();
        let at = |p: PathBuf, seconds: u64| {
            std::fs::write(&p, "x").unwrap();
            let time = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000 + seconds);
            std::fs::File::options()
                .write(true)
                .open(&p)
                .unwrap()
                .set_modified(time)
                .unwrap();
        };
        // newer in the game folder, older there, of the same age, only there, and no settings file
        for (name, there, here) in [
            ("machine_convars.vcfg", 20, Some(10)),
            ("user_keys_1_slot0.vcfg", 10, Some(20)),
            ("user_keys_2_slot0.vcfg", 10, Some(10)),
            ("user_convars_1_slot0.vcfg", 10, None),
            ("video.txt", 20, None),
        ] {
            at(citadel.join("cfg").join(name), there);
            if let Some(here) = here {
                at(user.join(name), here);
            }
        }
        let videos = [user.join("video.txt")];
        let mut names: Vec<String> = settings_carry("UserSettingsPathID USRLOCAL", &citadel, &videos)
            .into_iter()
            .map(|c| c.name)
            .collect();
        names.sort();
        assert_eq!(names, ["machine_convars.vcfg", "user_convars_1_slot0.vcfg"]);
        // a game that keeps its settings in the game folder takes nothing across
        assert!(settings_carry("", &citadel, &videos).is_empty());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn every_steam_account_with_the_game_is_found_but_no_hidden_folder() {
        let root = std::env::temp_dir().join(format!("dlpack-accounts-{}", std::process::id()));
        for account in ["1001", "1002", ".trashed"] {
            std::fs::create_dir_all(root.join("userdata").join(account).join(APP_ID)).unwrap();
        }
        // an account that never ran the game
        std::fs::create_dir_all(root.join("userdata/1003")).unwrap();
        // Windows goes by the folder's hidden mark, not by its name
        #[cfg(windows)]
        {
            let marked = std::process::Command::new("attrib")
                .arg("+h")
                .arg(root.join("userdata\\.trashed"))
                .status();
            assert!(marked.unwrap().success());
        }
        let of = |account: &str| {
            ps::pj(
                &root.join("userdata").join(account).join(APP_ID),
                "local/cfg/video.txt",
            )
        };
        let mut found = userdata_videos(Some(&root));
        found.sort();
        assert_eq!(found, [of("1001"), of("1002")]);
        std::fs::remove_dir_all(root).unwrap();
    }
}
