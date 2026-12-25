# Deadlock Pack app

The Windows app that installs the pack, written in Rust. From version 2.0 it draws its window itself, with GPUI.

| Folder | What is in it |
|---|---|
| `core/` | The installer itself: reading the PC, the plan, backup, install and restore |
| `setup-code/` | The share code ("DLP1..."): a setup as one text and back. Its format never changes: such texts are in chats |
| `window/` | The app's window and the program that is released. A workspace of its own, see [window/README.md](window/README.md) |
| `model/`, `motion/` | What the window shows and what a press does; how things move |
| `engine/` | The window asks this for everything the installer does |
| `shell/` | Around the installer: updates, downloads, setting pictures. `ui/` is the page of app 1.3 |
| `cli/` | `dlp-ship`, which publishes changes to the pack, and `dlp-plan`, for testing the installer |

The app's version is in `shell/Cargo.toml` and nowhere else. `CHANGELOG.txt` holds the app's changes; its top entry
is for that version. The numbers start at 1.0.0; 7.0.0-beta.1 to 4 were the app's earlier numbers and count as older.

A release is announced with `dlp-ship --release <exe>` (steps in [docs/releasing.md](../docs/releasing.md#releasing-a-new-app)).
The app reads `release.json`. `app.json` is only read by 7.0.0-beta.3: it lists the same program as 7.0.0-beta.4,
and the program answers beta.3's updater with that number.

## Build

The program holds no mods: it downloads the files `../mods.json` lists into `%LOCALAPPDATA%\DeadlockPack`. During
development, a `pack` folder next to the program is used instead. The app keeps its notes in the same `DeadlockPack` folder:
`state.json` (the last install), `game-folder.txt` and `last-picks.json` (picks not installed yet).

`shell/src/previews.rs` fetches the pictures of the settings, which `../previews.json` lists, into `previews` in that
folder. The window shows them behind the eye beside a setting.

Every install and every removal makes a folder in `Documents\DeadlockPack backup`, with an `undo.json` that lists each
file it changed, before and after. After an undo the file is called `undone.json`. A file the pack writes for the first
time must be known to `core/src/install/backup.rs` and to `removal` in `core/src/install/back.rs`, or "Remove
everything" leaves it behind.

Before an install changes its first file it writes `installing <PC>.json` beside those folders, and deletes it when it
has ended. One that is still there at the next start means the install was cut off, and every file goes back from the
backup (`core/src/install/cut.rs`). Whatever is in doubt stays as it is: when a copy that is needed is missing or
damaged nothing is changed, and the list gets the time into its name. What is back is noted in the list at once, so
that a later start leaves it alone when some other file had to wait. `install-log.txt` says what was done.

`core/src/valve/gameinfo.gi` is Valve's own file, for "Remove everything" on a PC where no backup holds one. The app
finds in Steam's list of the game's files whether it is still the right one, so a game update that leaves this file
alone needs no new app. When Valve changes it, replace the file and start `GAMEINFO_BUILDS` beside it anew.

Errors from `core/` get their words for the player in `shell/src/trouble.rs`.

The released program is built from `window/`, on Linux, for Windows. It needs mingw-w64, the `x86_64-pc-windows-gnu`
target, the Rust named in `window/rust-toolchain.toml` and GPUI's compiled shaders
([window/README.md](window/README.md#build)):

    cd window
    GPUI_SHADERS_DIR=<folder> cargo build --release --target x86_64-pc-windows-gnu -p dlpack-window

The program is `window/target/x86_64-pc-windows-gnu/release/DeadlockPack.exe`. For a build that is handed out, set
`RUSTFLAGS="--remap-path-prefix=..."` for the cargo, rustup and source folders, so that no folder names of the building
PC end up in it.

The page of app 1.3 still builds with `cargo build --release -p dlpack-shell`; no new version is released from it.

The feature `practice-only` builds a program whose Install works only on a made-up game folder (`--sandbox`).

`dlp-ship` is built the same way: `cargo build --release -p dlp-plan --bin dlp-ship`.

## Test

    cargo test --workspace
    cd window && cargo test --workspace

The window's tests unpack the repository's `pack` folder. `dlp-ship --check` verifies that `mods.json` matches it.
