# Publishing and releasing

`main` takes changes only through a pull request, the app's source included.

## What is in this repository

| Folder or file | What is in it |
|---|---|
| `app/` | The installer app |
| `pack/` | The mods (gzipped), configs and manifest the pack is made of |
| `mods.json` | The list of the pack's files the app downloads, written by `dlp-ship` |
| `previews/` | The setting pictures: what a choice looks like in the game |
| `previews.json` | The list of these pictures, written by `dlp-ship`. Never in `mods.json`: apps up to 1.3.0 would call that list damaged |
| `release.json` | The app's newest version, written by `dlp-ship` |
| `app.json` | The same program listed as 7.0.0-beta.4, which is how the 7.0.0-beta.3 app updates to it. Written by `dlp-ship` |
| `pack.json` | A pack zip for the 7.0.0-beta.3 app. Stays at 6.5.0, see [below](#packjson) |

## Publishing a change to the pack

`dlp-ship.exe` does it, from a clone of this repository that can push, with git and the GitHub CLI (`gh`) signed in. Never edit `mods.json`, `previews.json` or anything in `previews/` by hand.

- A new version of a mod: drag the new `.vpk` onto `dlp-ship.exe`, pick the mod, say what changed, confirm.
- A new mod, or a new choice for one: the same, then pick `n`, or `+` after the mod.
- Edited configs (`gameinfo.gi`, `autoexec.cfg`, `video.txt`, `manifest.json`): save them in `pack/`, then double-click `dlp-ship.exe` and say which number the pack gets.

What `manifest.json` says about recommendations and switches, read by app 1.2.1 and newer (older apps go by `default` alone, so such a pack needs the flag `--min-app 1.2.1`):

| Where | Key | Meaning |
|---|---|---|
| a mod | `default` | On or off after a first install. An update never changes a player's switch |
| a mod | `recommended: false` | Nothing is recommended: no mark, and "Use everything recommended" leaves it alone. Without the key, `default` is also the recommendation |
| a mod | `recommendedAt: ["4:3", "5:4"]` | Recommended, and on after a first install, only at these picture shapes |
| `choice` | `rec` | What a first install starts with, and the recommended choice unless the mod says `recommended: false` |
| `rows` | `"fov": {"recommended": [1.9, 2.5]}`, `"res": {"recommended": false}` | The same for the rows that are no mod: a range, or nothing. The app shows the mods' `description` only in a pack that has `rows` |
| `quality.controls` | `"switch": true` | An on/off switch, which the app shows by itself under Graphics, "Show more". It needs an `id`, a `name`, a `tip`, the two positions `off` and `on`, and `off` as its `default`. None of its lines may be in `gameinfoPersonal`: those stay as the player has them, so the switch could never be turned off again |
| `quality.controls` | `"tab": "network"` | A row of choices, which app 2.1.0 and newer show by themselves on the Network tab, in the pack's order. It needs an `id`, a `name`, a `tip` and two positions or more, each with an `id`, a `label` and a `tip`. The `tip`s always stand under the row. `default` is what a first install starts with and what is recommended |
| `quality.controls` | `was: {"cl_async_usercmd_send": "true"}` | When a `default` changes: what the packs before this control wrote. Whoever has exactly that and never had the control moves to the new default; any other value stays the player's own. A control with one position and neither `switch` nor `tab` does this for a line without showing it |
| `sol` | `colorsAbout` | The line that explains the Sol colours row |
| `sol.colors` | `earlier: [{"sha256": "..."}]` | The files these colours had before. The app knows a player's colours only by the file, so **whoever changes a colour's file adds the old file's SHA-256 here**, or an update puts these players back on Sol's own colours |

Every FPS figure the app shows comes from `manifest.json` too. This is for app 1.3.1 and newer: older apps have some figures built in and add others up differently, so a pack that uses the new keys needs the flag `--min-app 1.3.1`. All figures are percentages, and they multiply. A 0 with `"fpsKind": "measured"` made no difference, and the app says so. No figure means that nobody knows. `dlp-ship --fps 0` takes a mod's figure away, so a measured 0 is written into the file by hand.

| Where | Key | Meaning |
|---|---|---|
| a mod | `fps`, `fpsKind`, `gain` | The text of its row, whether it was measured (`"measured"`) or is an estimate (`"est"`), and the numbers the total counts with. A measured `"0"` has no `gain` |
| `tested` | `config`, `estimate`, `measured`, `mods` | Newer measured figures, read by app 2.0 and newer only. The keys outside it stay, so app 1.3 counts its totals as before. `estimate`, `measured` and `mods` (by file name) take the place of the ones outside; `config` is what the settings give by themselves. Change `config` and `estimate.base` together |
| a position in `quality.controls` | `fps: "-4"`, `fpsKind` | What this choice does to the FPS against the pack's own. Without `"fpsKind": "measured"` it is an estimate, and the app writes "about" in front. A switch gets `fps` only where somebody measured it |
| `estimate` | `base`, `farz`, `ext` | The pack's settings against the plain game, and the draw distance (the last two together) |
| `estimate` | `low` | The settings' part of the 1% lows. The app then shows the 1% low of the whole pack after an install |
| `measured` | `about` | One line on who measured, and on what. It stands under the total. Without it the app names CompLock's tests |
| `measured` | `rows: {"snow": {"off": "2"}}` | Measured figures for `snow` (`off`, `ground`, `falling`), `hide` (the Hideout fix: `on`, `off`) and `light` (`game`, `sol`). `snow` and `hide` are against the pack's own choice, `light` is against the game's own lighting: with Project Sol the app takes "Brighter lighting" and its gain out by itself |

When the pack's own config gets faster, say so in `configGains`, or an update tells players "FPS is as before". From app 1.3.2 on, whoever still has the old line sees the gain with a row of its own; older apps ignore it:

```json
"configGains": [{ "name": "No particle limit", "fps": "18.4", "was": { "cl_particle_max_count": "800" } }]
```

- `was` has the lines of `gameinfo.gi` as the pack before had them. The app looks for them in the player's game, not for a version: with any other value it promises nothing. `dlp-ship` refuses an entry whose old value is still in the pack, and lines of which a player's own value can stay.
- The gain is a part of `estimate.base`, never on top of it: the total stays the pack's.
- A new test that only corrects a figure is no gain and does not belong here.
- An entry can go once hardly anybody comes from a pack that old.

`dlp-ship` shows the pack's new number before you confirm. Then it checks the pack, commits it on a branch of its own, opens a pull request and waits for the checks, which usually take two to three minutes for a change to the pack ([why](#what-the-checks-run)). `dlp-ship` merges the pull request when they pass, with your no-reply address on the merge commit, so leave it open until it says the change is live. The app sees the change within about five minutes. `dlp-ship --help` lists the flags for scripts.

### Does it look different now?

Each setting picture remembers which files of the pack it shows. When one of them changes, `dlp-ship` asks "Does it look different now?" (in a script: `--looks same` or `--looks different`). Look at it in the game before you answer.

- **No:** the pictures stay.
- **Yes:** all pictures of that setting go, and the app shows none there until you publish new ones.

A setting also loses its pictures by itself when the pack no longer has the mod or choice they show.

### What the checks run

The job "app lint and tests" looks at what the pull request changes (`.github/ci.py`):

| Changed | What runs | About |
|---|---|---|
| `pack/`, `mods.json`, `previews/`, `previews.json` | The test programs and `dlp-ship --check` that `main` last saved for this `app/`. Nothing is compiled. | 2 to 3 minutes |
| Only `release.json`, `app.json`, `docs/`, `README.md` | The two lists are checked against the program on the release page. | 1 minute |
| Anything else | fmt, clippy, all tests, `dlp-ship --check` | 5 to 8 minutes |

When the change reaches the window of app 2.0 (`app/window/`, or a part of `app/` it is built from: everything but `app/cli/`), the job also runs fmt, clippy and the tests of `app/window/`, with the Rust version named in `app/window/rust-toolchain.toml`. The window's dependencies are saved apart from the others. With nothing saved they compile first, which takes several minutes more.

The keys-and-passwords job runs beside it every time.

A run on `main` saves what it built, and a run every three days fills that again. If there is nothing saved (just after the app changed, while `main` is still running), a change to the pack compiles first and takes about five minutes.

### When a check fails

`dlp-ship` names the check and leaves the pull request open. Nothing goes out, and your files stay as they were. Fix the cause, then run `dlp-ship` again for the same mod (or the same new mod, choice or configs): the fix is pushed to that pull request. Run it with nothing changed and the checks just run again, which is enough when GitHub itself had a problem.

- Each push holds `main` as it is plus your change, so the numbers go up once however many tries it takes.
- A fix someone else pushes to the pull request outside `pack/` and `previews/` stays. If they changed something in there, `dlp-ship` leaves the branch alone until you give it something new, which then takes that change's place.
- The check for keys and passwords reads every commit on every branch. A real finding keeps failing, on other pull requests too, until it is added to `.secrets.baseline` (when it is harmless) or the branch is deleted (when it is not).

## Publishing setting pictures

    dlp-ship previews <folder> --build 6956

`--build` is the game's build they were taken on. The folder holds one folder for each setting, with a PNG for each choice, such as `light/game.png`, `light/brighter.png` and `light/sol.png`:

| Setting | Folder | Pictures |
|---|---|---|
| Lighting | `light` | `game`, `brighter`, `sol` |
| Low detail map | `low` | `off`, `on` |
| Field of view | `fov` | `3`. The app cuts all smaller numbers out of it |
| Sol colours | `solc` | `today`, `richer`, `vibrant` |
| Snow | `snow` | `off`, `ground`, `falling` |
| Outline width | `thick` | `off`, `1`, `1.5`, `2` |
| A switch from `quality.controls` | `see-<id>`, such as `see-far` | `off`, `on` |
| Draw distance | `farz` | `6000`, `default` |
| Preset | `preset` | `comp`, `bal`, `qual` |
| Texture resolution | `textures` | `4`, `3`, `2`, `1`, `0` |
| Filtering | `filter` | `bi`, `a4`, `a16` |
| Shader detail | `shader` | `low`, `med`, `high` |
| A mod with a switch | `mod-<its name>`: small letters, one `-` for everything else, such as `mod-flat-hp-bars` | `off`, `on` |
| A mod with several choices | `mod-<its name>`, written the same way. The headshot flash is `flash` | `off` and one for each choice, named by the choice's `id`. Apps from 2.5 |

- A PNG is exactly 1280x720, and `fov/3.png` 1792x1008. Nothing is scaled. Only the picture itself goes out, as WebP: texts and marks in the PNG stay behind.
- A setting needs the picture of the plain game's choice and one more (`fov` needs `3` alone). A choice may be left out.
- The new pictures take the place of **all** the setting had. Settings that are not in the folder stay as they are.
- Take them with the pack as it is on `main`: the list notes the files `main` has at that moment.
- `dlp-ship previews --drop snow` takes a setting's pictures off, `--drop all` every one.
- Only pictures from the game. A folder or file called "stand-in" is refused.
- The line over a picture opens in the middle. Where the thing to see is near an edge, `line.json` beside the folders says where it starts instead, in percent from the left, a whole number from 10 to 90, by folder: `{"mod-hud--2": 72, "mod-souls-missing-for-quickbuy": 57}`. It goes with the pictures: new pictures of a setting without it start in the middle again. Apps up to 2.3 read past it. This needs a `dlp-ship.exe` built from the source that knows it, as an older one drops it from the list.

The pictures go to `main` through a pull request like everything else, and the pack's number does not change.

### More than one place

A setting can be shown in two or three places of the game, and the words in the picture's corner switch between them. The first place's pictures are in the setting's own folder, the others' in `<folder>--2` and `<folder>--3`, and `places.json` beside the folders names them:

    {"light": ["Street", "Dark corner"]}

    light/game.png       light/brighter.png
    light--2/game.png    light--2/brighter.png

- Two or three names, different, 20 letters at most, in English.
- Every further place has every choice the first one has.
- The field of view is shown in one place.
- The places come and go together: new pictures of a setting replace all of them, and `--drop light` takes all of them off.

Apps up to 2.2 show the first place only. Publish places only once the app that reads them is released, with a `dlp-ship` built from that source.

## Pack version numbers

`dlp-ship` writes the number and the date into `pack/manifest.json` and `mods.json`, and adds your notes at the top of `pack/CHANGELOG.txt`.

- A changed mod gets a new number of its own, and the pack's number goes up by a patch, for example from 6.5.0 to 6.5.1.
- New mods or options raise the minor number, for example to 6.6.0.
- Edited configs: you say which (`--bump patch` or `--bump minor` in a script). A number you set yourself in `manifest.json` is kept.

A single changed mod reaches players through the app and needs no release page. A pack release on GitHub (tag `pack-<version>`, with the zip) is a normal release, not a pre-release, and is never marked "Latest". "Latest" stays on the app, which is where the download link in the README goes.

## pack.json

Only the 7.0.0-beta.3 app reads it, and only when it cannot update itself first: on every check it looks at `app.json`, and a newer app there is downloaded before it looks at any pack. So `pack.json` can stay at 6.5.0. Keep the file, and keep the `pack-6.5.0` release it points to.

## Releasing a new app

1. Set the version in `app/shell/Cargo.toml` (both `Cargo.lock` files follow) and add its entry at the top of `app/CHANGELOG.txt`, with the day: `1.2.1 (24 Dec)`. Check that the README, its FPS figures and its pictures (`docs/app-*.png` for the app, `docs/pack-*.jpg` for the pack) still match.
2. Once that is on `main`, the [random tester](../app/window/tester/README.md) runs on that commit by itself (Actions, "random tester"). When it is green, build `DeadlockPack.exe` from that commit (see [app/README.md](../app/README.md)). After big changes to the window, run the longer one first ("Run workflow" there, with `long`).
3. Run `dlp-ship --release <path to DeadlockPack.exe>`. It writes `release.json` and `app.json` with the file's size and SHA256, and commits nothing.
4. Make the release with the tag `app-v<version>`, and upload the exe as `DeadlockPack.exe` with `DeadlockPack.exe.sha256` beside it. It is a full release marked "Latest", not a pre-release.
5. Then put `release.json` and `app.json` on `main` through a pull request. In this order no app is told about a file that is not there yet.

Never put a test build into `release.json`: the app has no beta channel, so everyone would be offered it.
