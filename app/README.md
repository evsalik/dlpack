# Deadlock Pack app

The Windows app that installs the pack: Rust, with a Tauri window.

| Folder | What is in it |
|---|---|
| `core/` | The installer itself: reading the PC, the plan, backup, install and restore |
| `setup-code/` | The share code ("DLP1..."): a setup as one text and back. Its format never changes: such texts are in chats |
| `shell/` | The window (`ui/`) and the program around the installer |
| `engine/` | The window of 2.0 asks this for everything the installer does: plain calls, without a window or a page |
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
folder. No window shows them yet, so nothing calls it.

Every install and every removal makes a folder in `Documents\DeadlockPack backup`, with an `undo.json` that lists each
file it changed, before and after. After an undo the file is called `undone.json`. A file the pack writes for the first
time must be known to `core/src/install/backup.rs` and to `removal` in `core/src/install/back.rs`, or "Remove
everything" leaves it behind.

`core/src/valve/gameinfo.gi` is Valve's own file, for "Remove everything" on a PC where no backup holds one. The app
finds in Steam's list of the game's files whether it is still the right one, so a game update that leaves this file
alone needs no new app. When Valve changes it, replace the file and start `GAMEINFO_BUILDS` beside it anew.

Errors from `core/` get their words for the player in `shell/src/trouble.rs`.

On Windows:

    cargo build --release -p dlpack-shell

On Linux, for Windows (needs mingw-w64 and the `x86_64-pc-windows-gnu` target):

    cargo fetch
    cargo build --release -p dlpack-shell --target x86_64-pc-windows-gnu --features static-loader

For a build that is handed out, set `RUSTFLAGS="--remap-path-prefix=..."` for the cargo, rustup and source folders,
so that no folder names of the building PC end up in the program.

The feature `practice-only` builds a program whose Install works only on a made-up game folder (`--sandbox`).

`dlp-ship` is built the same way: `cargo build --release -p dlp-plan --bin dlp-ship`.

## Test

    cargo test --workspace

The window's tests unpack the repository's `pack` folder. `dlp-ship --check` verifies that `mods.json` matches it.
