//! Reads this PC the way Install.ps1 does: Get-SteamPath, Get-PcGpuIds, Get-CpuInfo, Test-GameRunning,
//! Get-SolCacheDirs and the backup folder. Nothing here writes.
use dlpack_core::context;
use dlpack_core::env::{Cpu, Env};
use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// What the library is told about this PC. `pack_dir` must be a full path: one of the download folders sits next
/// to it, as it sits next to Install.bat. Backups go to the user's Documents, not beside the program.
pub fn env(pack_dir: &Path) -> Env {
    let root = pack_dir.parent().unwrap_or(pack_dir);
    let temp = std::env::temp_dir();
    Env {
        pack_dir: pack_dir.to_path_buf(),
        backup_root: backups(),
        steam_path: steam_path(),
        gpu_ids: gpu_ids(),
        cpu: cpu(),
        game_running: game_running(),
        sol_cache_dirs: sol_cache_dirs(
            std::env::var_os("DLP_SOL_CACHE"),
            std::env::var_os("LOCALAPPDATA"),
            root,
            &temp,
        ),
        temp_dir: temp,
    }
}

/// Where the installs keep their backups and their log.
pub fn backups() -> PathBuf {
    documents().join("DeadlockPack backup")
}

/// The user's Documents folder, wherever Windows has it (OneDrive moves it, for one).
#[cfg(windows)]
fn documents() -> PathBuf {
    let key = windows_registry::CURRENT_USER
        .open(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Shell Folders");
    let found = key
        .and_then(|k| k.get_string("Personal"))
        .ok()
        .filter(|v| !v.is_empty())
        .map(PathBuf::from);
    found.unwrap_or_else(|| {
        PathBuf::from(std::env::var_os("USERPROFILE").unwrap_or_default()).join("Documents")
    })
}

#[cfg(not(windows))]
fn documents() -> PathBuf {
    PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join("Documents")
}

/// Get-SolCacheDirs (L1985). Only listed here: nothing is created or downloaded.
fn sol_cache_dirs(
    replace: Option<OsString>,
    local: Option<OsString>,
    root: &Path,
    temp: &Path,
) -> Vec<PathBuf> {
    let set = |v: Option<OsString>| v.filter(|v| !v.is_empty()).map(PathBuf::from);
    let mut dirs = Vec::new();
    dirs.extend(set(replace).or_else(|| set(local).map(|l| l.join("DeadlockPack").join("cache"))));
    dirs.push(root.join("download"));
    dirs.push(temp.join("DeadlockPack-download"));
    dirs
}

/// The game folder for what the player pointed at: the folder itself, its `game` folder or `game\citadel`.
pub fn normalise(dir: &Path) -> Option<PathBuf> {
    let mut d = std::path::absolute(dir).unwrap_or_else(|_| dir.to_path_buf());
    for _ in 0..3 {
        if context::is_game_folder(&d) {
            return Some(d);
        }
        if !d.pop() {
            break;
        }
    }
    None
}

/// Find-DeadlockPath (L297): Steam's libraries first, then the usual places on every fixed drive.
pub fn find_game(steam: Option<&Path>) -> Option<PathBuf> {
    steam.and_then(context::find_game).or_else(|| {
        const PLACES: [&str; 6] = [
            r"Program Files (x86)\Steam",
            r"Program Files\Steam",
            "Steam",
            "SteamLibrary",
            r"Games\Steam",
            r"Games\SteamLibrary",
        ];
        fixed_drives()
            .iter()
            .flat_map(|drive| {
                PLACES
                    .iter()
                    .map(move |p| drive.join(p).join(r"steamapps\common\Deadlock"))
            })
            .find(|d| context::is_game_folder(d))
    })
}

/// "vendor:device" in decimal from a hardware id such as `pci\ven_10de&dev_2705`, the way video.txt writes it.
#[cfg_attr(not(windows), allow(dead_code))]
fn gpu_id(source: &str) -> Option<String> {
    let s = source.to_ascii_lowercase();
    let hex = |t: &str| {
        t.get(..4)
            .filter(|h| h.bytes().all(|b| b.is_ascii_hexdigit()))
            .and_then(|h| u32::from_str_radix(h, 16).ok())
    };
    s.match_indices("ven_").find_map(|(at, _)| {
        let rest = &s[at + 4..];
        let vendor = hex(rest)?;
        let device = hex(rest.get(4..)?.strip_prefix("&dev_")?)?;
        Some(format!("{vendor}:{device}"))
    })
}

#[cfg(windows)]
fn steam_path() -> Option<PathBuf> {
    use windows_registry::{CURRENT_USER, LOCAL_MACHINE};
    let keys = [
        (CURRENT_USER, r"Software\Valve\Steam"),
        (LOCAL_MACHINE, r"SOFTWARE\WOW6432Node\Valve\Steam"),
        (LOCAL_MACHINE, r"SOFTWARE\Valve\Steam"),
    ];
    for (root, path) in keys {
        let Ok(key) = root.open(path) else { continue };
        for name in ["SteamPath", "InstallPath"] {
            let Ok(value) = key.get_string(name) else {
                continue;
            };
            let candidate = PathBuf::from(value.replace('/', r"\"));
            if !value.is_empty() && candidate.exists() {
                return Some(candidate);
            }
        }
    }
    None
}

/// The display adapter class in the registry. The script asks WMI when this gives nothing; this app does not,
/// and an empty list only means that no graphics card line is dropped.
#[cfg(windows)]
fn gpu_ids() -> Vec<String> {
    use windows_registry::LOCAL_MACHINE;
    const CLASS: &str = r"SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}";
    let mut ids = Vec::new();
    let Ok(class) = LOCAL_MACHINE.open(CLASS) else {
        return ids;
    };
    let Ok(names) = class.keys() else { return ids };
    for name in names.filter(|n| n.len() == 4 && n.bytes().all(|b| b.is_ascii_digit())) {
        let id = class
            .open(&name)
            .and_then(|k| k.get_string("MatchingDeviceId"))
            .ok()
            .and_then(|s| gpu_id(&s));
        if let Some(id) = id
            && !ids.contains(&id)
        {
            ids.push(id);
        }
    }
    ids
}

#[cfg(windows)]
fn cpu() -> Option<Cpu> {
    let key = windows_registry::LOCAL_MACHINE
        .open(r"HARDWARE\DESCRIPTION\System\CentralProcessor\0")
        .ok()?;
    let name = key
        .get_string("ProcessorNameString")
        .ok()
        .filter(|n| !n.is_empty())?;
    let manufacturer = key.get_string("VendorIdentifier").unwrap_or_default();
    Some(Cpu {
        manufacturer: manufacturer.trim().to_string(),
        name: name.trim().to_string(),
    })
}

#[cfg(windows)]
fn game_running() -> bool {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    // The full path, so that a file of the same name next to the app is never started.
    let system = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into()));
    let out = std::process::Command::new(system.join(r"System32\tasklist.exe"))
        .args(["/FO", "CSV", "/NH"])
        .creation_flags(CREATE_NO_WINDOW)
        .output();
    out.map(|o| {
        let t = String::from_utf8_lossy(&o.stdout).to_lowercase();
        t.contains("\"deadlock.exe\"") || t.contains("\"project8.exe\"")
    })
    .unwrap_or(false)
}

#[cfg(windows)]
fn fixed_drives() -> Vec<PathBuf> {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetDriveTypeW(root: *const u16) -> u32;
    }
    const DRIVE_FIXED: u32 = 3;
    (b'A'..=b'Z')
        .filter(|&letter| {
            let root: [u16; 4] = [u16::from(letter), u16::from(b':'), u16::from(b'\\'), 0];
            // SAFETY: `root` ends in NUL and lives for the whole call.
            unsafe { GetDriveTypeW(root.as_ptr()) == DRIVE_FIXED }
        })
        .map(|letter| PathBuf::from(format!("{}:\\", char::from(letter))))
        .collect()
}

// Away from Windows the app is only built to try it out. DLP_STEAM names a Steam folder to read.
#[cfg(not(windows))]
fn steam_path() -> Option<PathBuf> {
    std::env::var_os("DLP_STEAM")
        .map(PathBuf::from)
        .filter(|p| p.is_dir())
}

#[cfg(not(windows))]
fn gpu_ids() -> Vec<String> {
    Vec::new()
}

#[cfg(not(windows))]
fn cpu() -> Option<Cpu> {
    None
}

#[cfg(not(windows))]
fn game_running() -> bool {
    false
}

#[cfg(not(windows))]
fn fixed_drives() -> Vec<PathBuf> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_hardware_ids() {
        assert_eq!(gpu_id(r"pci\ven_10de&dev_2705").as_deref(), Some("4318:9989"));
        assert_eq!(
            gpu_id(r"PCI\VEN_1002&DEV_744C&SUBSYS_0").as_deref(),
            Some("4098:29772")
        );
        assert_eq!(gpu_id(r"root\basicdisplay"), None);
        assert_eq!(gpu_id("ven_10d"), None);
        assert_eq!(gpu_id("ven_10de&dev_27"), None);
    }

    #[test]
    fn download_folders_in_the_scripts_order() {
        let (root, temp) = (Path::new("app"), Path::new("tmp"));
        let last = [root.join("download"), temp.join("DeadlockPack-download")];
        let dirs = sol_cache_dirs(None, Some("local".into()), root, temp);
        assert_eq!(
            dirs,
            [
                PathBuf::from("local").join("DeadlockPack").join("cache"),
                last[0].clone(),
                last[1].clone()
            ]
        );
        assert_eq!(
            sol_cache_dirs(Some("own".into()), Some("local".into()), root, temp)[0],
            PathBuf::from("own")
        );
        assert_eq!(sol_cache_dirs(None, None, root, temp), last);
    }
}
