# DeadlockPack

A mod and config pack for Deadlock, and a small Windows app that installs it.

## Download and run

1. Open [Releases](../../releases). Take `DeadlockPack.exe` from the newest release whose tag starts with `app-v`.
2. Run it. There is nothing to set up. The first start downloads the mods (about 20 MB).
3. Close Deadlock, pick what you want, and press Install.

The app starts from what is in your game now. If it cannot find Deadlock, choose the folder yourself.

## Windows warnings

The exe is not signed, so Windows may show "Windows protected your PC" and say that Microsoft Defender SmartScreen prevented an unrecognized app from starting. Click **More info**, then **Run anyway**. Only do this for a file you downloaded from this page. If Smart App Control is on, Windows can block the app with no "Run anyway" button.

Works on Windows 10 and 11. The window needs Microsoft Edge WebView2, which Windows normally already has. If it's missing, the app offers the download, or get it [from Microsoft](https://developer.microsoft.com/microsoft-edge/webview2/).

## Updates

The app and the pack are updated separately and have version numbers of their own: the app 1.0.0 and up, the pack 6.5.0 and up. The app checks GitHub for both when it starts, and when you press the round arrow. GitHub can take a few minutes to show a change at start; the arrow asks for the newest.

The first releases of the app were numbered 7.0.0-beta. They update to the current app by themselves.

- A new app version is downloaded and put in place by itself, then shows what changed. If you are already using the window, it asks you to restart.
- New mods are downloaded by themselves, only the files that changed, but they only go into your game when you press Install.

Without a connection the app works with the mods it already has. Only the very first start needs one.

## Backups

Before an install changes your files, they are copied to `Documents\DeadlockPack backup`, one folder per install. `HOW TO RESTORE.txt` in that folder says how to put them back.

## What is in this repository

| Folder | What is in it |
|---|---|
| `app/` | The installer app |
| `pack/` | The mods (gzipped), configs and manifest the pack is made of |
| `mods.json` | The list of the pack's files the app downloads, written by `dlp-ship` |
| `release.json` | The app's newest version, written by `dlp-ship` |
| `app.json` | The same for the 7.0.0-beta.3 app, written by `dlp-ship` |

## Publishing a change to the pack

`dlp-ship.exe` does it, from a clone of this repository that can push, with git and the GitHub CLI (`gh`) signed in. Never edit `mods.json` by hand.

- A new version of a mod: drag the new `.vpk` onto `dlp-ship.exe`, pick the mod, say what changed, confirm.
- A new mod, or a new choice for one: the same, then pick `n`, or `+` after the mod.
- Edited configs (`gameinfo.gi`, `autoexec.cfg`, `video.txt`, `manifest.json`): save them in `pack/`, then double-click `dlp-ship.exe`.

It checks the pack, commits it on a branch of its own, opens a pull request and waits for the checks, which take about ten minutes. The pull request merges by itself when they pass, and the app sees the change within about five minutes. If a check fails, nothing goes out and `dlp-ship` names the check. `dlp-ship --help` lists the flags for scripts.

## Releasing a new app

`main` takes changes only through a pull request, the app's source included.

1. Set the version in `app/shell/Cargo.toml` and add its entry at the top of `app/CHANGELOG.txt`.
2. Once that is on `main`, build `DeadlockPack.exe` from it (see [app/README.md](app/README.md)).
3. Run `dlp-ship --release <path to DeadlockPack.exe>`. It writes `release.json` and `app.json` with the file's size and SHA256, and commits nothing.
4. Make the release with the tag `app-v<version>` and upload the exe as `DeadlockPack.exe`.
5. Then put `release.json` and `app.json` on `main` through a pull request. In this order no app is told about a file that is not there yet.

## Credits

The config builds on the work of bigego, shintt and congracia, with settings from Sqooky and Pidjan. Several mods and the FPS figures shown in the app come from CompLock. FPS figures were not measured on your PC.

[Project Sol](https://github.com/Mesh82023/Deadlock-Project-Sol) is by Mesh82023. It is optional, and the app downloads it (about 1 GB) from its author's page.

Mods in `pack/` belong to their authors.
