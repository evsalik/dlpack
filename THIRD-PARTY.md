# What is whose

This project's two licences cover only what was made for it:

| Licence | Covers |
|---|---|
| [MIT](LICENSE) | The code: `app/` and `.github/`, scripts and tests included. Not the files in the tables below |
| [CC BY 4.0](LICENSE-CC-BY-4.0) | Our own mods, settings values, pictures, README, docs, changelogs and release lists |

Everything listed below belongs to other people and stays under their terms. Neither licence covers it, and passing it on needs whatever its author requires.

Deadlock and its files belong to Valve. Most mods are edited game files: what is Valve's in them stays Valve's, and where one of our mods is listed as ours, that means our changes to the game file, not the file itself. The pictures in `docs/` show Valve's game with other people's mods; CC BY covers only our part in them. This project is not affiliated with Valve.

## Mods in `pack/`

"None stated" means that we found no licence from the author. It is not a licence to reuse.

| File | What | Author and source | Licence |
|---|---|---|---|
| `addons/pak01` | Bigger damage numbers, built on HUD++'s stylesheet | HoppCX and jcStani, [CompLock](https://deadlockconfig.com/) | None stated |
| `addons/pak02` | HUD++, with a small map fix of ours | HoppCX and jcStani, CompLock | None stated |
| `addons/pak03`, `width/pak03_*` | Thicker outlines, three widths | CompLock | None stated |
| `addons/pak04`, `snow/pak04_ground` | Low detail map and its snow file | jcStani, CompLock | None stated |
| `addons/pak05` | Brighter lighting | BreadRollius, part of CompLock | None stated |
| `addons/pak06` | No camera shake | Suyile, [GameBanana 735742](https://gamebanana.com/mods/735742) | [CC BY-NC-ND 4.0](https://creativecommons.org/licenses/by-nc-nd/4.0/) |
| `addons/pak07` | 4:3 menu fixes, changed | bytenode, [GameBanana 693388](https://gamebanana.com/mods/693388) | CC BY-NC-ND 4.0 |
| `addons/pak09` | Smooth soul orb glow, merged with Particle Pruning's effect | laund_, [GameBanana 750917](https://gamebanana.com/mods/750917), and CompLock | CC BY-NC-ND 4.0 (laund_); none stated (CompLock) |
| `addons/pak10` | Flat HP bars | jcStani, CompLock's HP bar builder | None stated |
| `addons/pak13` | Particle Pruning | HoppCX and jcStani, CompLock | None stated |
| `addons/pak14` | Souls missing for Quickbuy, cut from Improved Quickbuy | luxus, [improved-quickbuy](https://github.com/luxus/improved-quickbuy) | [MIT](licenses/MIT-luxus-improved-quickbuy.txt) |
| `addons/pak15` | Sound update cap | HoppCX, CompLock | None stated |
| `addons/pak17` | Bhop timing and strafe guide, unchanged | wouwei, [GameBanana 737150](https://gamebanana.com/mods/737150) | CC BY-NC-ND 4.0 |
| `addons/pak25` | Vindicta scope, changed | juuhadg, [GameBanana 702533](https://gamebanana.com/mods/702533) | CC BY-NC-ND 4.0 |
| `addons/pak26` | Sinner's Sacrifice lights fix | HoppCX | None stated |
| `addons/pak27` | Clean teleporter wall | Mixboat, [GameBanana 725147](https://gamebanana.com/mods/725147) | CC BY-NC-ND 4.0 |
| `addons/pak96` | No music, quieter guns, changed | jcStani, CompLock | None stated |
| `addons/pak97` | No UI blur (Blur Disabler) | Sqooky, [GitHub](https://github.com/Sqooky/Sqooky-configs-or-Optimizationlock) | [GPL-3.0](licenses/GPL-3.0.txt) |
| `addons/pak99` | Quake kill sounds; the sounds are from Quake | zanddb, [GameBanana 90613](https://gamebanana.com/sounds/90613) | CC BY-NC-ND 4.0 on the page |
| `maps/sol_own`, `sol_richer`, `sol_vibrant` | Project Sol's files, as they are or with changed colours | Mesh82023, [Project Sol](https://github.com/Mesh82023/Deadlock-Project-Sol) | None stated for the maps. Sol's MIT licence covers only its installer |
| `maps/sol_lowdetail` | Low detail materials for Project Sol | CompLock and Project Sol | None stated |

The Project Sol maps themselves are not in this repository. The app downloads them from their author.

Ours (`addons/pak11` no air move indicator, `pak12` alive counter, `pak16` parry seconds, `pak28` and `voice/` hero voice volume, `pak08` and `flash/` headshot-only hit flash) are changes to Valve's files. The headshot flash uses values from Pidjan's [QoL and config](https://gamebanana.com/mods/758690), under [MIT](licenses/MIT-pidjan.txt).

## Config files

| File | Made from | Licence |
|---|---|---|
| `pack/gameinfo.gi` | Valve's file, in the version of bigego11, shintt and congracia ([GameBanana 730862](https://gamebanana.com/mods/730862)), with lines from [Sqooky](https://github.com/Sqooky/Sqooky-configs-or-Optimizationlock), CompLock and Pidjan, and changes of ours | CC BY-NC-ND 4.0 (bigego11 and others), GPL-3.0 (Sqooky), MIT (Pidjan), none stated (CompLock) |
| `pack/autoexec.cfg` | The same authors' autoexec, with changes of ours | As above |
| `app/core/src/valve/gameinfo.gi` | Valve's own file, kept so that the app can put it back | Valve's |

## Inside the app

| What | Licence |
|---|---|
| Archivo font (`app/shell/ui/fonts/archivo.woff2`), Copyright 2020 The Archivo Project Authors | [SIL Open Font License 1.1](app/shell/ui/licences/OFL-Archivo.txt) |
| Golos Text font, its Cyrillic letters inside the font files of app 2.x (`app/window/kit/fonts/`), Copyright 2019 The Golos Text Project Authors | [SIL Open Font License 1.1](app/window/kit/fonts/OFL.txt) |
| Rust crates, and Microsoft's WebView2 loader | Each its own, mostly MIT or Apache-2.0: [list and notices](app/shell/ui/licences/Rust-crates.txt) |
| GPUI's Windows backend, a changed copy (app 2.0, `app/window/vendor/`) | Apache-2.0, Zed Industries, [GPUI](https://github.com/zed-industries/gpui) |
| GPUI and the other crates of app 2.0 | Each its own: list and notices in `app/window/licences/` |
| Rust's standard library | MIT or Apache-2.0, [rust-lang/rust](https://github.com/rust-lang/rust) |

Builds made from this version on carry both notice files inside `DeadlockPack.exe`. The MPL-2.0 crates are used unchanged, and their source is on [crates.io](https://crates.io/). When `app/Cargo.lock` changes, the crate list has to be brought up to date.

The FPS figures of single mods are measured and published by CompLock.
