# DeadlockPack

A curated list of mods and configs for Deadlock, picked for more FPS and clearer fights. One small Windows app installs them, and you choose what goes in.

Most of the mods are made by other people: see [Credits](#credits).

### [Download DeadlockPack.exe](../../releases/latest/download/DeadlockPack.exe)

Windows 10 and 11 · [What's new in the pack](pack/CHANGELOG.txt) · [What's new in the app](app/CHANGELOG.txt)

Your files are copied first. One press takes everything out again.

![The same moment of a fight twice: with the game's own effects, large flames cover the street. With Particle Pruning the flames are gone and the ring of the ability stays](docs/pack-fight.jpg)

<sub>Our own screenshots, taken in a replay with textures and shaders turned up.</sub>

## What's in the pack

The game looks plainer with it: softer textures and less glow. Want it sharper? Pick **Balanced** under Graphics.

### More FPS

| | What it does | FPS |
|---|---|---|
| **Tuned settings** | The game's config files, set for FPS and a clear picture | about +33% |
| **Sound update cap** | Works out sound positions less often. You can't hear it | +12% |
| **Particle Pruning** | Abilities keep their shapes and warnings, without the glow, smoke and sparks | +11% |
| **HUD++** | A cleaner HUD that costs less, see below | +8% |
| **Brighter lighting** | Brighter, flatter light on the map | +2.1% |
| **Low detail map** | Simpler walls and roads, dark billboards | +2% |

About **+76%** together: 374 FPS instead of 212. The slowest moments (1% lows) gain about 54%.

### Improved HUD

![HUD++: ult cooldowns, team souls and buff timers at the top, your own cooldowns in seconds, and a clean minimap with timers](docs/pack-hud.jpg)

**HUD++** is CompLock's cleaner HUD. **Flat HP bars** put a large HP number over every hero: white for your team, yellow for enemies.

![The same moment twice: the game's own HP bars without a number, and flat white bars with the numbers 1,856 and 2,736 over them](docs/pack-bars.jpg)

- **Bigger damage numbers**: a third bigger, clear of the crosshair.
- **Alive counter**: shows "4 v 3" for a moment when a hero dies or respawns.
- **No air move indicator**: hides the small pips next to the stamina bar.
- **Souls missing** (off at first): the souls you still need for your next quickbuy item.
- **Parry seconds** (off at first): the seconds left on your own parry.
- **Bhop timing and strafe guide** by wouwei (off at first): grades your hops and shows how to steer an air strafe.

### Clearer fights

- **Headshot-only hit flash**: body hits don't flash, so a flash always means a headshot.
- **Thicker outlines**: 1x, 1.5x or 2x. DirectX 11 only.
- **No camera shake** from abilities and bosses, and **no blur** behind menus.
- **Smooth soul orb glow**: orbs keep their glow above 60 FPS.
- **Vindicta scope**: a plain round scope with thin lines.
- **Two map fixes**: teleporters you can see through from behind, and proper lights on Sinner's Sacrifice machines.

### Map

![The same street three times: the game's own look, Brighter lighting with lighter walls and shadows, and Low detail map with dark billboards](docs/pack-map.jpg)

Use one or both, or neither. You also choose the snow:

![The same street three times: no snow, snow on the ground, and falling snow too](docs/pack-snow.jpg)

With Project Sol the snow always stays on the ground: its light is made for snowy maps.

### Network

<img src="docs/app-network.png" width="49%" align="right" alt="The app's Network tab: Enemy movement with Exact, Normal and Smooth, and Your inputs with Fastest, Normal and Safest, each with a line on what the picked choice does">

Two settings for your connection. Both start on **Normal**, so nothing changes until you move one.

- **Enemy movement**: how evenly others move on your screen.
  - **Exact**: you see enemies about 18 ms sooner, but a late or lost update can show as a small hop.
  - **Smooth**: you see them about 16 ms later. It may help if they still hop on Normal.
- **Your inputs**: how early your keys and aim go to the server.
  - **Fastest**: what you do counts about 19 ms sooner, but a late input can get lost and pull you back.
  - **Safest**: it counts about 16 ms later. It may help if you get pulled back.

<br clear="right">

### See it before you pick

A setting with an eye beside its name shows the game before and after. Drag the line to compare.

<img src="docs/app-preview.png" width="49%" alt="The app with the eye of a setting opened: two pictures of the same place in the game, split by a line that can be dragged">

### Optional

- **No music, quieter guns**, **Quake kill sounds** and **quieter hero voices**.
- **Project Sol**, a daytime map in three colour strengths, about 1 GB more to download. Its author is still fixing it for the game's newest map.
- **4:3 menu fixes**, for playing in 4:3 or 5:4.
- **Graphics**: resolution, field of view, sharper textures, and switches that bring back details the pack hides, contact shadows among them.

## Install

<p>
  <img src="docs/app-start.png" width="49%" align="top" alt="The first start: what the pack makes faster, clearer and fixes, the Start clean switch, and the Install button">
  <img src="docs/app-done.png" width="49%" align="top" alt="The finished screen: about 76% more FPS than without the pack, what each part adds, and buttons to change something, undo the install or open the backup">
</p>

1. [Download](../../releases/latest/download/DeadlockPack.exe) and run it. Windows may say it doesn't know the app: press **More info**, then **Run anyway**. The first start fetches the mods (about 20 MB).
2. Pick what you want, or keep what is recommended. **Start clean** also takes out the config and commands you had from before.
3. Press **Install**. If Deadlock is open, the app waits until you close it.

<details>
<summary><b>Is this allowed? Can I get banned?</b></summary>

Valve has made no official statement about Deadlock mods. We know of no ban for mods like these. The pack changes looks, sounds and settings. It doesn't aim for you or show enemies through walls.
</details>

## Your setup

<p>
  <img src="docs/app-mods.png" width="32%" align="top" alt="The Mods tab with the mods that give more FPS, a line on what each does, and its FPS">
  <img src="docs/app-changes.png" width="32%" align="top" alt="The Full list with Only my changes on: each change from recommended, what it costs in FPS, and Take me there under each category">
  <img src="docs/app-yours.png" width="32%" align="top" alt="The Your mods tab with a HUD mod and a Vindicta skin, each with a line on what it changes">
</p>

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
- **Remove everything** takes the whole pack out. Your own mods stay unless you say otherwise.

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

**Licence:** our own code is [MIT](LICENSE), our own mods, pictures and texts are [CC BY 4.0](LICENSE-CC-BY-4.0). Other people's mods and files keep their own terms: see [what is whose](THIRD-PARTY.md).

---

[Build the app](app/README.md) · [Publish changes](docs/releasing.md)
