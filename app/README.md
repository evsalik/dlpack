# Deadlock Pack app

The Windows app that installs the pack: Rust, with a Tauri window.

| Folder | What is in it |
|---|---|
| `core/` | The installer itself: reading the PC, the plan, backup, install and restore |
| `shell/` | The window (`ui/`) and the program around the installer |
| `cli/` | `dlp-plan`, a command line tool for testing the installer |

The app's version is in `shell/Cargo.toml` and nowhere else. `CHANGELOG.txt` holds the app's changes; its top entry
is for that version.

## Build

`DLP_PACK_ZIP` names the pack that goes inside the program: a zip holding `<version>/CHANGELOG.txt` and
`<version>/pack/`. Without it the program looks for a `pack` folder next to itself.

On Windows:

    cargo build --release -p dlpack-shell

On Linux, for Windows (needs mingw-w64 and the `x86_64-pc-windows-gnu` target):

    cargo fetch
    cargo build --release -p dlpack-shell --target x86_64-pc-windows-gnu --features static-loader

For a build that is handed out, set `RUSTFLAGS="--remap-path-prefix=..."` for the cargo, rustup and source folders,
so that no folder names of the building PC end up in the program.

The feature `practice-only` builds a program whose Install works only on a made-up game folder (`--sandbox`).

## Test

    cargo test --workspace

The window's tests zip the repository's `pack` folder, or take the zip named by `DLP_TEST_PACK_ZIP`.
