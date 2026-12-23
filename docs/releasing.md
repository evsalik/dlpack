# Publishing and releasing

`main` takes changes only through a pull request, the app's source included.

## What is in this repository

| Folder or file | What is in it |
|---|---|
| `app/` | The installer app |
| `pack/` | The mods (gzipped), configs and manifest the pack is made of |
| `mods.json` | The list of the pack's files the app downloads, written by `dlp-ship` |
| `release.json` | The app's newest version, written by `dlp-ship` |
| `app.json` | The same program listed as 7.0.0-beta.4, which is how the 7.0.0-beta.3 app updates to it. Written by `dlp-ship` |
| `pack.json` | The newest pack zip, read by the 7.0.0-beta.3 app |

## Publishing a change to the pack

`dlp-ship.exe` does it, from a clone of this repository that can push, with git and the GitHub CLI (`gh`) signed in. Never edit `mods.json` by hand.

- A new version of a mod: drag the new `.vpk` onto `dlp-ship.exe`, pick the mod, say what changed, confirm.
- A new mod, or a new choice for one: the same, then pick `n`, or `+` after the mod.
- Edited configs (`gameinfo.gi`, `autoexec.cfg`, `video.txt`, `manifest.json`): save them in `pack/`, then double-click `dlp-ship.exe`.

It checks the pack, commits it on a branch of its own, opens a pull request and waits for the checks, which take about ten minutes. The pull request merges by itself when they pass, and the app sees the change within about five minutes. If a check fails, `dlp-ship` names it and closes the pull request, and nothing goes out. `dlp-ship --help` lists the flags for scripts.

## Pack version numbers

- A changed mod gets a new number of its own, and the pack's number goes up by a patch, for example from 6.5.0 to 6.5.1.
- New mods or options raise the minor number, for example to 6.6.0.

`dlp-ship` does not raise the pack's number by itself yet. Change `version` in `pack/manifest.json` and publish it as a config change.

A single changed mod reaches players through the app and needs no release page. A pack release on GitHub (tag `pack-<version>`, with the zip) is a normal release, not a pre-release, and is never marked "Latest". "Latest" stays on the app, which is where the download link in the README goes.

## Releasing a new app

1. Set the version in `app/shell/Cargo.toml` and add its entry at the top of `app/CHANGELOG.txt`.
2. Once that is on `main`, build `DeadlockPack.exe` from it (see [app/README.md](../app/README.md)).
3. Run `dlp-ship --release <path to DeadlockPack.exe>`. It writes `release.json` and `app.json` with the file's size and SHA256, and commits nothing.
4. Make the release with the tag `app-v<version>`, and upload the exe as `DeadlockPack.exe` with `DeadlockPack.exe.sha256` beside it. It is a full release marked "Latest", not a pre-release.
5. Then put `release.json` and `app.json` on `main` through a pull request. In this order no app is told about a file that is not there yet.

Never put a test build into `release.json`: the app has no beta channel, so everyone would be offered it.
