//! On Windows the program gets its icon, its manifest and its version details here. They are the released
//! app's own files in `app/shell`; nothing of GPUI's is built in beside them (see `Cargo.toml`).

use std::path::{Path, PathBuf};

const NAME: &str = "Deadlock Pack";
const PUBLISHER: &str = "Deadlock Pack";

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if env("CARGO_CFG_TARGET_OS") != "windows" {
        return;
    }
    // everything in one folder: the .rc file then needs plain names only, and no path has to be escaped
    let shell = Path::new("../../shell");
    let out = PathBuf::from(env("OUT_DIR"));
    for (from, to) in [("app.manifest", "app.manifest"), ("icons/icon.ico", "icon.ico")] {
        let from = shell.join(from);
        println!("cargo:rerun-if-changed={}", from.display());
        std::fs::copy(&from, out.join(to)).unwrap_or_else(|e| panic!("{}: {e}", from.display()));
    }
    let rc = out.join("app.rc");
    std::fs::write(&rc, resources()).unwrap_or_else(|e| panic!("{}: {e}", rc.display()));
    embed_resource::compile(&rc, embed_resource::NONE)
        .manifest_required()
        .expect("the icon, manifest and version details could not be built in");
}

fn env(name: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| panic!("{name} is not set"))
}

fn read(file: &Path) -> String {
    println!("cargo:rerun-if-changed={}", file.display());
    std::fs::read_to_string(file).unwrap_or_else(|e| panic!("{}: {e}", file.display()))
}

/// The app's version, which is written in one place only: this crate has no number of its own that counts.
fn version(manifest: &str) -> String {
    manifest
        .lines()
        .find_map(|line| line.strip_prefix("version = \"")?.strip_suffix('"'))
        .expect("app/shell/Cargo.toml names no version")
        .to_string()
}

/// The icon has to be number 1: GPUI looks for that one when it opens a window. 24 is a manifest, and the
/// manifest of a program is number 1 too. LANGUAGE 9, 1 is English (1033), 0x4b0 is Unicode.
fn resources() -> String {
    let version = version(&read(Path::new("../../shell/Cargo.toml")));
    // Windows wants four whole numbers: what stands behind a dash is only in the text
    let numbers = version.split('-').next().unwrap_or_default().replace('.', ",") + ",0";
    format!(
        r#"LANGUAGE 9, 1
1 ICON "icon.ico"
1 24 "app.manifest"
1 VERSIONINFO
FILEVERSION {numbers}
PRODUCTVERSION {numbers}
FILEFLAGSMASK 0x3f
FILEFLAGS 0x0
FILEOS 0x40004
FILETYPE 0x1
FILESUBTYPE 0x0
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "000004b0"
    BEGIN
      VALUE "CompanyName", "{PUBLISHER}"
      VALUE "FileDescription", "{NAME}"
      VALUE "FileVersion", "{version}"
      VALUE "ProductName", "{NAME}"
      VALUE "ProductVersion", "{version}"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x0, 0x4b0
  END
END
"#
    )
}
