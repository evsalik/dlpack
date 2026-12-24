# DeadlockPack

A mod and config pack for Deadlock, and a small Windows app that installs it. The pack is a competitive setup for visual clarity and FPS. You pick what goes in, and your own skin mods can stay.

<p>
  <img src="docs/app-mods.png" width="49%" align="top" alt="The app before the first install, open at the Mods tab with the mods that give more FPS, and about how much more FPS all picks give together">
  <img src="docs/app-done.png" width="49%" align="top" alt="The finished screen: about 52% more FPS than the plain game, what each part adds, and a link that undoes the install">
</p>

## Download and run

1. Download [DeadlockPack.exe](../../releases/latest/download/DeadlockPack.exe) from the [latest release](../../releases/latest).
2. Run it. There is nothing to set up. The first start downloads the mods (about 20 MB).
3. Pick what you want and press Install. If Deadlock is open, the app waits until you close it.

The app starts from what is in your game now, and keeps picks you have not installed yet. If it cannot find Deadlock, choose the folder yourself. The app remembers it.

The first install puts the app in the Start menu, so Windows search finds it. To give a friend your setup, open "Full list" and press "Copy setup". They press "Paste setup" there and see what would change before they use it.

## Windows warnings

The exe is not signed, so Windows may show "Windows protected your PC" and say that Microsoft Defender SmartScreen prevented an unrecognized app from starting. Click **More info**, then **Run anyway**. Only do this for a file you downloaded from this page. If Smart App Control is on, Windows can block the app with no "Run anyway" button.

Works on Windows 10 and 11. The window needs Microsoft Edge WebView2, which Windows normally already has. If it is missing, the app offers to open [Microsoft's download page](https://developer.microsoft.com/microsoft-edge/webview2/).

## Updates

The app and the pack have version numbers of their own and are updated separately. The app checks GitHub for both when it starts, and when you press the round arrow. At start, GitHub can take a few minutes to show a change. The arrow asks for the newest.

- A new app version is downloaded and put in place by itself, then shows what changed. If you are already using the window, it asks you to restart.
- New mods are downloaded by themselves, only the files that changed, but they only go into your game when you press Install.

If a game update has switched the pack off, the app says so when you open it. Press Install to put it back.

Without a connection the app works with the mods it already has. Only the first start, and the first install of Project Sol, need one.

## Backups

Before an install changes your files, they are copied to `Documents\DeadlockPack backup`, one folder per install. If an install fails, the app puts them back.

Press the app's name at the top of the window for these:

- **Undo the last install** puts your game back to how it was before that install. It works for installs made with app 1.3.0 or later. Right after an install, "Undo this install" at the foot of the window does the same.
- **Remove everything** takes the whole pack out. Your own graphics settings and autoexec.cfg from before the pack come back, if a backup has them. Your own mods stay unless you say otherwise. A copy is made first, so this can be undone too.
- **Clean up** deletes old backups. The first and the newest ones stay.

If the app cannot undo an install, follow `HOW TO RESTORE.txt` in that install's folder.

## Credits

The config builds on the work of bigego, shintt and congracia, with settings from Sqooky and Pidjan. Several mods come from CompLock. The FPS figures in the app come from CompLock's tests and, where there is no test, from our own estimates. None was measured on your PC.

[Project Sol](https://github.com/Mesh82023/Deadlock-Project-Sol) is by Mesh82023. It is an optional set of daytime maps, and the app downloads it (about 1 GB) from its author's page.

Mods in `pack/` belong to their authors.

---

Building the app: [app/README.md](app/README.md). Publishing changes: [docs/releasing.md](docs/releasing.md).
