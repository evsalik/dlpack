# A modified copy of GPUI's gpui_platform_windows

This folder is the crate `gpui_platform_windows` of [GPUI](https://github.com/zed-industries/gpui) by Zed Industries,
taken at commit `cdd4e3f8a47e338e8a0f0142f8072668e9612cc6` and changed. It stays under GPUI's licence, Apache-2.0
([LICENSE-APACHE](LICENSE-APACHE)), not under this project's licence.

| File | Changed |
|---|---|
| `src/vsync.rs` | The clock waits for the screen's vertical blank, `DwmFlush` only when no screen is found |
| `src/platform.rs` | The clock's thread runs at high priority |
| `src/window_drag.rs` (new), `src/window/events.rs`, `src/window.rs`, `src/gpui_platform_windows.rs` | A window whose move begins some way after its press is brought back under the pointer first |
| `src/clipboard.rs`, `src/destination_list.rs`, `src/window.rs` | The test parts are taken out |
| `Cargo.toml` | Stands by itself instead of taking its values from GPUI's workspace |
| `tests/`, `src/window/tests/` | Not copied |

Every other file is as GPUI has it. Why, and how to move to another GPUI: [../../README.md](../../README.md), "Which GPUI".
