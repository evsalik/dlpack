# The screen walk

Two testers of the real window live here: `walk.py` compares pictures of the screens, below, and `fuzz.py`
presses, drags and types in it: [The random one](#the-random-one).

Starts the real window, takes it through its screens at 100, 125, 150 and 200 %, checks the text on every
screen and compares a picture of each with the one kept in `refs/`. About 40 s on 4 cores once the program is
built.

```
python3 -I app/window/walk/walk.py                builds the program, walks, compares
python3 -I app/window/walk/walk.py --accept       keeps the new pictures where they differ
python3 -I app/window/walk/walk.py --exe <path>   a program that is built already (--features dlpack-shell/test-server)
```

Linux only. It needs `xvfb`, `mesa-vulkan-drivers`, `libx11-6` and Pillow (`python3-pil`), besides what
building the window needs.

It ends with 0 when all is good, 1 when a picture differs or a rule is broken, 2 when the walk could not be
done (the program ended, refused a step, or a screen did not come). What it found is in
`app/window/target/walk/report.txt`.

## When a look is changed on purpose

1. Run it. `target/walk/review/` holds one picture for each screen that differs: kept, now, and the
   difference in pink.
2. Look at them. `--accept` copies the new pictures to `refs/`; commit them with the change.
3. Send the review folder with the change, for whoever reviews it.

Two branches that change looks will both change pictures. After a rebase take either side's pictures, run the
walk again and `--accept`.

## The screens

The first start (without and with mods of the player's own), "Start clean" switched over, Map, Graphics in its
three parts, Network, Sound, Mods (its three kinds and "What they do"), Your mods (also with very long names,
and with the pointer on every line), Full list, "Only my changes", the versions panel, a pasted text that is no
setup, install and the finished screen, undo and removal with their questions, a second start, and the states
of trouble: no game found, an install that cannot write, Deadlock running.

The practice games are made by the script, under `/tmp/dlpack-walk`. The app's version and changelog are
fixed for the walk (`--news`, only with `--test`), and so are the pack's, so that a release alone changes no
picture. A change of the pack's mods, names or figures does change pictures, as it changes what a player sees.

## The rules, which need no kept picture

The window notes every line of text it draws (`kit/src/boxes.rs`, on with `--test` only). On every screen:

- **cut**: words wider or higher than their room, or shortened with "…".
- **outside**: words that go over the side, top or bottom of their box or of the window.
- **overlap**: two lines of text on each other.
- **contrast**: less than 3 to 1 against what is behind.

A fault that is known and waits for its fix stands in `allowed.txt`.

## What it does not see

- Windows: the font rendering, the window's frame, corners and shadow, the taskbar, scaling set by Windows,
  a second screen, Windows' own message boxes and folder picker. These are Linux pictures.
- A real graphics card: drawing is done by the processor here.
- A real mouse and the keyboard, a download, an update of the pack or the app: those are `fuzz.py`'s. Here the
  app is sent what a click would send.
- Movement: the clock stands still and every picture is taken at rest. Smoothness, speed, start time.
- The pictures of the settings (the eye on a row): they come with a published pack.
- Narrator and other screen readers.
- A screen too low for the window, so its scrolling.
- Text the window does not draw as a line of its own kind: what is inside the number boxes of field of view and
  size, and a name while it is typed.
- Signs, switches and plates are only compared by picture; the rules are about text.

# The random one

`fuzz.py` uses the real window the way hands do: every click, pull, wheel notch and key goes through the X
server. After each step it holds what must always be true.

```
python3 -I app/window/walk/fuzz.py                      the short run, two minutes once it is built
python3 -I app/window/walk/fuzz.py --long               for a release, about 15 minutes
python3 -I app/window/walk/fuzz.py --only undo          the written cases with this in their name
python3 -I app/window/walk/fuzz.py --seed 4711          one random run again
python3 -I app/window/walk/fuzz.py --replay fault.json  the steps of a fault again
```

Linux only. On top of the walk's needs: `libxtst6`, `xclip`. Ends with 0, 1 (a rule is broken) or 2 (it could
not be done). `app/window/target/fuzz-out/` holds the report, and for each fault its steps and the program's log.

A random run is made from its number, so the same number does the same again. What an install does at the same
moment is the one thing no number fixes. So a fault is also written down as steps, made as few as still
repeat it.

A fault that waits for its fix stands in `known.txt`. When it is gone the run says STALE: take the line out
with the fix.

| | Short: every change | Long: a release |
|---|---|---|
| Written cases (`cases.py`) | all but the slowest | all |
| Every control of every screen pressed twice, Tab through every screen | a quarter of the screens, on one PC | all screens, on all PCs |
| Random runs, new numbers every time | in what is left of the time | about half of the time |
| What was never reached is listed | no | yes, as UNSEEN |

## What must always be true

- **ended, hang, panic, closed**: the program runs and answers; its log has no crash; it closes only when the
  X or a button that said "Close" before the first press was pressed.
- **text-…, name**: the walk's rules for words, on every screen that is come to. A name of the player's own that
  is cut on its row stands whole at the foot.
- **window, drag**: the window keeps its place and its width, and fits the screen; it is pulled by all of its
  title bar and by nothing else, and pulling it presses nothing.
- **tab, dead**: Tab goes through every stop and shows where it is; every control does something.
- **count, limits, lit**: "N changes" is what the tabs and the rows say; numbers stay in their limits; Install is
  lit when, and only when, there is something to install.
- **files, install, undo, removal, lost, cut**: the game's files change only by an install, an undo or a removal.
  After an install they are, byte for byte, what the program without a window makes of the same picks on a second
  copy of that PC. After an undo they are what they were. No file of the player's own is ever gone. An install that
  is cut off is whole one way or the other at the next start.

## The PCs (`pcs.py`)

Never had the pack (`new`), one skin (`skin`), all kinds of own mods and one in two files (`own`), a pack mod put in
by hand (`hand`), low graphics with a small render scale (`weak`), a 4:3 picture (`narrow`), own commands and
values (`config`), this pack or an older one installed (`had`, `older`), no number left for a mod (`full`), files that
are no mods (`broken`), names around the width of a row and of one long word (`names`), no Deadlock (`none`). All are
practice folders under `/tmp/dlpack-fuzz`. GitHub is a server on this PC that can be slow, gone, empty, damaged, cut
off halfway, or offer a new pack or app.

## What it does not see

- Windows: its mouse messages, moving by the title bar there, scaling that changes while the window is open, a
  second screen, the taskbar, the folder picker, a virus scanner that holds a file, a write-protected game folder.
- The app's own update on Windows. Here a small script plays the new version.
- Smoothness and speed; what a real graphics card draws; pictures under the eyes, which come with a published pack.
- Project Sol's real maps: small ones stand in for the 2 GB.
- Whether the words are right. It knows that a name is cut, not that a sentence is wrong.
