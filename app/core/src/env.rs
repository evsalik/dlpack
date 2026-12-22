//! What the script asks Windows for. The app fills it from the registry; tests fill it from a file.
use std::path::PathBuf;

#[derive(Clone, Debug, Default)]
pub struct Cpu {
    pub manufacturer: String,
    pub name: String,
}

#[derive(Clone, Debug, Default)]
pub struct Env {
    /// The `pack` folder.
    pub pack_dir: PathBuf,
    /// Where backups would go ($script:BackupRoot).
    pub backup_root: PathBuf,
    pub steam_path: Option<PathBuf>,
    /// "vendor:device" in decimal.
    pub gpu_ids: Vec<String>,
    pub cpu: Option<Cpu>,
    pub game_running: bool,
    /// Folders a saved Project Sol download may be in, in search order (Get-SolCacheDirs, L1985).
    pub sol_cache_dirs: Vec<PathBuf>,
    /// The temp folder, where a rebuilt map mod is written before an install.
    pub temp_dir: PathBuf,
}
