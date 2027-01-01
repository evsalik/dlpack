# DeadlockPack

A curated list of mods and configs for Deadlock, with a Windows app that installs them.

Most of the mods are made by other people: see [Credits](#credits).

### [Download DeadlockPack.exe](../../releases/latest/download/DeadlockPack.exe)

Windows 10 and 11 · [What's new in the pack](pack/CHANGELOG.txt) · [What's new in the app](app/CHANGELOG.txt)

<p align="center">
  <img src="docs/app.webp" width="640" alt="The app: previews of the settings and mods before and after, an install and an undo">
</p>

## What's in the pack

Textures are softer and there is less glow than in the game's own look. **Balanced** under Graphics is sharper.

### More FPS

| | What it does | FPS |
|---|---|---|
| **Tuned settings** | The game's config files | about +33% |
| **Sound update cap** | Works out sound positions less often | +12% |
| **Particle Pruning** | Abilities keep their shapes and warnings, without the glow, smoke and sparks | +11% |
| **HUD++** | A simpler HUD, see below | +8% |
| **Brighter lighting** | Brighter, flatter light on the map | +2.1% |
| **Low detail map** | Simpler walls and roads, dark billboards | +2% |

About **+76%** together: 374 FPS instead of 212. The slowest moments (1% lows) gain about 54%.

### Improved HUD

**HUD++** is CompLock's HUD: ult cooldowns, team souls and buff timers at the top, your own cooldowns in seconds, and a clean minimap with timers. **Flat HP bars** put a large HP number over every hero: white for your team, yellow for enemies.

- **Bigger damage numbers**: a third bigger, clear of the crosshair.
- **Hero icons on the minimap** (the game's own size at first): smaller or larger.
- **Alive counter**: shows "4 v 3" for a moment when a hero dies or respawns.
- **No air move indicator**: hides the small pips next to the stamina bar.
- **Souls missing** (off at first): the souls you still need for your next quickbuy item.
- **Parry seconds** (off at first): the seconds left on your own parry.
- **Bhop timing and strafe guide** by wouwei (off at first): grades your hops and shows how to steer an air strafe.

### Fights

- **Headshot-only hit flash**: body hits don't flash, so a flash always means a headshot.
- **Thicker outlines**: 1x, 1.5x or 2x. DirectX 11 only.
- **No camera shake** from abilities and bosses, and **no blur** behind menus.
- **Smooth soul orb glow**: orbs keep their glow above 60 FPS.
- **Vindicta scope**: a plain round scope with thin lines.
- **Two map fixes**: teleporters you can see through from behind, and proper lights on Sinner's Sacrifice machines.

### Map

- **Lighting**: the game's own, Brighter with lighter walls and shadows, or Project Sol.
- **Low detail map**: simpler walls and roads, dark billboards.
- **Snow**: none, on the ground, or falling too. With Project Sol it stays on the ground.

### Network

Two connection settings. Both default to **Normal**.

- **Enemy movement**: how evenly others move on your screen.
  - **Exact**: you see enemies about 18 ms sooner, but a late or lost update can show as a small hop.
  - **Smooth**: you see them about 16 ms later. For when enemies still hop on Normal.
- **Your inputs**: how early your keys and aim go to the server.
  - **Fastest**: what you do counts about 19 ms sooner, but a late input can get lost and pull you back.
  - **Safest**: it counts about 16 ms later. For when you get pulled back on Normal.

### Previews

The eye beside a setting's name shows the game before and after.

### Optional

- **No music, quieter guns**, **Quake kill sounds** and **quieter hero voices**.
- **Project Sol**, a daytime map in three colour strengths, about 1 GB more to download.
- **4:3 menu fixes**, for playing in 4:3 or 5:4.
- **Graphics**: resolution, field of view, sharper textures, and switches that bring back details the pack hides, contact shadows among them.

## Install

1. [Download](../../releases/latest/download/DeadlockPack.exe) and run it. Windows may say it doesn't know the app: press **More info**, then **Run anyway**. The first start fetches the mods (about 20 MB).
2. Pick what you want, or keep what is recommended. **Start clean** also takes out the config and commands you had from before.
3. Press **Install**. If Deadlock is open, the app waits until you close it.

<details>
<summary><b>Is this allowed? Can I get banned?</b></summary>

Valve has made no official statement about Deadlock mods. We know of no ban for mods like these. The pack changes looks, sounds and settings. It doesn't aim for you or show enemies through walls.
</details>

## Your setup

- **Only my changes**, in "Full list": what you set differently from recommended, and what it costs in FPS.
- **Your own mods** are shown by name, with what they change. Click a name to write your own. They stay on unless one would not work.

<details>
<summary><b>Windows says "Windows protected your PC"</b></summary>

The app is not signed, so Windows doesn't know it. Click **More info**, then **Run anyway**. Only do this for a file you downloaded from this page. If Smart App Control is on, Windows can block the app with no "Run anyway" button.
</details>

<details>
<summary><b>Updates</b></summary>

The app updates itself and downloads new mods when it starts. New mods go into your game only when you press Install. An app of version 1.x updates to 2.0 the same way, and keeps your picks and backups. If 2.0 can't open its window on your PC, your old version comes back by itself. If a game update has switched the pack off, the app says so: press Install to put it back.
</details>

<details>
<summary><b>Undo or remove it</b></summary>

Press the app's name at the top of the window:

- **Undo the last install** puts your game back to how it was before that install.
- **Remove everything** takes the whole pack out. Your own mods stay unless you say otherwise, and those an install switched off come back.

Backups are in `Documents\DeadlockPack backup`, one folder per install. If the app can't undo an install, follow `HOW TO RESTORE.txt` in that folder.
</details>

<details>
<summary><b>Share your setup with a friend</b></summary>

Open "Full list" and press "Copy setup". Your friend presses "Paste setup" there and sees what would change before using it.
</details>

## Credits

- Config: builds on bigego, shintt and congracia, with settings from Sqooky and Pidjan.
- [CompLock](https://deadlockconfig.com/) by jcStani and HoppCX: several of the mods, and the FPS tests.
- [Project Sol](https://github.com/Mesh82023/Deadlock-Project-Sol) by Mesh82023, downloaded from its author's page.
- Brighter lighting by BreadRollius, HP bars by jcStani, soul orb glow by laund_, teleporters by Mixboat, Sinner's Sacrifice lights by HoppCX. Souls missing is based on Improved Quickbuy by luxus.

**Licence:** our own code is [MIT](LICENSE), our own mods, pictures and texts are [CC BY 4.0](LICENSE-CC-BY-4.0). Other people's mods and files keep their own terms: see [what is whose](THIRD-PARTY.md). When you share something of ours, credit **dlpack** and link to this page.

---

[Build the app](app/README.md) · [Publish changes](docs/releasing.md)
