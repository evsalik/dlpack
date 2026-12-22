# DeadlockPack

A mod and config pack for Deadlock, and a small Windows app that installs it.

## Download and run

1. Open [Releases](../../releases). Take `DeadlockPack.exe` from the newest release whose tag starts with `app-v`.
2. Run it. There is nothing to set up and the pack is already inside.
3. Close Deadlock, pick what you want, and press Install.

The app starts from what is in your game now. If it cannot find Deadlock, choose the folder yourself.

## Windows warnings

The exe is not signed, so Windows may show "Windows protected your PC" and say that Microsoft Defender SmartScreen prevented an unrecognized app from starting. Click **More info**, then **Run anyway**. Only do this for a file you downloaded from this page. If Smart App Control is on, Windows can block the app with no "Run anyway" button.

The app needs the Microsoft Edge WebView2 Runtime. Windows 11 has it, and so does an up to date Windows 10. If it is missing, the app says so and gives the download link.

## Updates

The app and the pack have their own version numbers. The app checks GitHub for both when it starts, and when you press the round arrow.

- A new app version is downloaded and put in place by itself, then shows what changed. If you are already using the window, it asks you to restart.
- A new pack is downloaded by itself, but it only goes into your game when you press Install.

Without a connection the app works with the pack it already has.

## Backups

Before an install changes your files, they are copied to `Documents\DeadlockPack backup`, one folder per install. `HOW TO RESTORE.txt` in that folder says how to put them back.

## What is in this repository

| Folder | What is in it |
|---|---|
| `app/` | The installer app |
| `pack/` | The mods, configs and manifest the pack is made of |

## Credits

The config builds on the work of bigego, shintt and congracia, with settings from Sqooky and Pidjan. Several mods and the FPS figures shown in the app come from CompLock. FPS figures were not measured on your PC.

[Project Sol](https://github.com/Mesh82023/Deadlock-Project-Sol) is by Mesh82023. It is optional, and the app downloads it (about 1 GB) from its author's page.

Mods in `pack/` belong to their authors.
