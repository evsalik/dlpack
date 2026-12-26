# The window of app 2.0

App 2.0 draws its window with [GPUI](https://github.com/zed-industries/gpui) instead of WebView2. This folder
is a Rust workspace of its own, beside the one in `app/`: GPUI needs Rust 1.100, the 1.3.x line is released
with 1.97, and GPUI's crates stay out of that line's `Cargo.lock`. `rust-toolchain.toml` here picks the Rust.

| Crate | What |
|---|---|
| `kit` (`dlpack-kit`) | The parts every screen is drawn with. `cargo run --example gallery` shows them |
| `text` (`dlpack-text`) | The model's blocks of text: labels with lists, small headings, links. Its tests hold every word against the 1.3.x page |
| `lists` (`dlpack-lists`) | The panels made of that text. `cargo run -p dlpack-lists --example lists` shows them with samples |
| `flows` (`dlpack-flows`) | The head with its big button in every state, and the panels of an install: finished, the questions, what stands there afterwards |
| `pictures` (`dlpack-pictures`) | Reads the pictures of the settings, shrinks them to the pixels of their place and holds only those on the screen |
| `program` (`dlpack-window`) | The app itself: opens the window, owns the desk, draws the model's view. `program/README.md` says how a screen is added |

The window's font is Archivo, under the SIL Open Font License 1.1: the font files and the licence's text are in
`kit/fonts/`.

The exe carries the notices of other people's work: the font's licence and `licences/Rust-crates.txt`, every crate
it is built from with its licence files. After a change of `Cargo.lock` run `python3 .github/crates.py write` (from
the repository's root, on Linux); `python3 .github/crates.py check` fails while the list is out of date.

## Which GPUI

| | |
|---|---|
| Source | `https://github.com/zed-industries/gpui`, branch `main` |
| Commit | `cdd4e3f8a47e338e8a0f0142f8072668e9612cc6` (24 Dec 2026) |
| Says it is version | 0.3.0 (the published 0.3.0 of 9 Dec 2026 is older and is **not** this) |
| Rust | 1.100.1 |
| Where it is written | three lines in `Cargo.toml` here, and `Cargo.lock` |

**Why a commit of main and not the published 0.3.0.** Both were measured on Windows 11 at 150 % and 187.5 %
scaling with the same test window. The published 0.3.0 redraws at every screen refresh while nothing moves:
3 % of a processor core at rest, against 0.3 % for this commit, which is what app 1.3.0 needs. This commit
also has the fixes for an empty first picture, a window that opens a few pixels off, Windows 11's border over
the top edge, and missing kerning.

**It is a commit, never a branch name.** GPUI is young and renames things between versions; a build must not
change because GPUI's main moved.

### The Windows part is a copy with three changes

On Windows GPUI woke its drawing with `DwmFlush`, which returns at uneven moments while a window presents
through DirectComposition. Two pictures then fell into one refresh of the screen and the first was never
shown: on a 165 Hz screen a moving switch showed a new picture in 61 % of the refreshes, where app 1.3.3
shows 99 %. So `vendor/gpui_platform_windows` is GPUI's crate of that name at the commit above (without its
tests, and without the test parts of three files that name sample folders), and `Cargo.toml` here puts it in the place of GPUI's own. Three things are changed in it:

| File | What | Measured |
|---|---|---|
| `src/vsync.rs` | the clock waits for the screen's vertical blank (`IDXGIOutput::WaitForVBlank`), `DwmFlush` only when no screen is found | a switch 97 %, a choice plate 92 % |
| `src/platform.rs` | the clock's thread runs at high priority | 98 % and 95 %, no late picture |
| `src/window_drag.rs`, `src/window/events.rs` | a move of the window that begins some way after its press (the name in the title bar waits for 4 px, or the app was busy) first brings the window back under the pointer | it ended 10 to 20 px behind the pointer, now 0 (Wine) |

Starting GPUI without DirectComposition (`GPUI_DISABLE_DIRECT_COMPOSITION`) also shows every picture, but
leaves black strips while the window grows, so it is not used. The copy is under GPUI's licence, Apache-2.0
(`vendor/gpui_platform_windows/LICENSE-APACHE`). When moving to another GPUI, copy the crate anew and make
the three changes again; when GPUI no longer needs them, remove the folder and the `[patch]` lines.

### The kept copy

The source of that commit is kept as `gpui-cdd4e3f8.tar.gz` with the project's build notes, outside this
repository (8 MB; it is not part of the app).

```
sha256  d96fba254ba749f9ae4795e3d09778d88b2b39b3e91b6984db24fe0b4607eb44
made by git archive --format=tar --prefix=gpui-cdd4e3f8/ cdd4e3f8a47e338e8a0f0142f8072668e9612cc6 | gzip -n -9
```

To build from the copy when GitHub no longer has the commit, unpack it and add to `Cargo.toml` here:

```toml
[patch."https://github.com/zed-industries/gpui"]
gpui = { path = "<unpacked>/crates/gpui" }
gpui_platform = { path = "<unpacked>/crates/gpui_platform" }
gpui_platform_windows = { path = "<unpacked>/crates/gpui_platform_windows" }
```

Every other crate is named with its checksum in `Cargo.lock`. Three of them are not from crates.io but from
forks on GitHub, also pinned by commit there: `async-task`, `font-kit`, `xim-rs`.

### Moving to another GPUI

1. Read `release_notes/breaking/` of GPUI between the two commits.
2. Change the commit in the three lines of `Cargo.toml`, then `cargo update -p gpui`.
3. Make the Windows shaders again: they belong to one GPUI commit, and a release build with the wrong ones
   is refused.
4. `cargo test`, the gallery's pictures, and the window test on a real Windows PC (text, the window's edge
   while it grows, processor use at rest) before any release.
5. `program/src/no_window.rs` knows GPUI's words for a window that cannot open, and the name of its thread that
   waits for the screen: look whether they are still the same (`connect_initially`, `check_can_show_windows` and
   `begin_vsync_thread` in GPUI's Windows `platform.rs`).
6. Keep a copy of the new source, and write commit, date and checksum into the table above.

## Build

Linux needs `libxcb1-dev libxkbcommon-dev libxkbcommon-x11-dev libfontconfig-dev libwayland-dev` and, to open
a window without a graphics card, `mesa-vulkan-drivers`.

```
cargo build
cargo test
cargo run -p dlpack-kit --example gallery
```

The Windows exe is built on Linux for `x86_64-pc-windows-gnu`. A release build needs GPUI's compiled shaders
in a folder named by `GPUI_SHADERS_DIR`; a debug build for Windows compiles with empty ones and cannot draw.

On Windows a program takes `gpui_platform_windows` without its `windows-manifest` feature, never
`gpui_platform`: that one brings GPUI's own manifest into the exe as a second one, and the app's long paths
setting is lost.
