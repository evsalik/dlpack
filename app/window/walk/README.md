# The screen walk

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
setup, install and the finished screen, undo and removal with their questions, a second start, the states of
trouble: no game found, an install that cannot write, Deadlock running, and a value that is highly not
recommended: in "Only my changes", in the question before an install, and there once the recommended value was
taken after all.

The practice games are made by the script, under `/tmp/dlpack-walk`. The app's version and changelog are
fixed for the walk (`--news`, only with `--test`), and so are the pack's, so that a release alone changes no
picture. A change of the pack's mods, names or figures does change pictures, as it changes what a player sees.
The value that is highly not recommended comes from a second pack, which the script makes from the first.

## The rules, which need no kept picture

The window notes every line of text it draws (`kit/src/boxes.rs`, on with `--test` only). On every screen:

- **cut**: words wider or higher than their room, or shortened with "…".
- **outside**: words that go over the side, top or bottom of their box or of the window.
- **overlap**: two lines of text on each other.
- **contrast**: less than 3 to 1 against what is behind.
- **orange**: a word, sign, switch or button in a warm colour. Orange is only for the word that warns of a value
  that is highly not recommended, and only while it does: a screen says how often (`shot(..., warns=1)`).
- **press**: two parts that answer the pointer on the same pixel of the screen. Most answer a little beyond what is
  drawn of them (`kit/src/areas.rs`). What lies on a row (a choice, the name of a mod) lies on it whole.

The scene `pressed` shows what no picture is kept of: open sliders, a size and a name while they are typed.

A fault that is known and waits for its fix stands in `allowed.txt`.

## What it does not see

- Windows: the font rendering, the window's frame, corners and shadow, the taskbar, scaling set by Windows,
  a second screen, Windows' own message boxes and folder picker. These are Linux pictures.
- A real graphics card: drawing is done by the processor here.
- A real mouse: no click, drag, wheel, or moving the window by its title bar. The pointer is only put over the
  lines of two screens. Buttons are not clicked; the walk sends the app what a click would send.
- The keyboard: Tab, Escape, the focus ring, typing into a box, Ctrl+V.
- Movement: the clock stands still and every picture is taken at rest. Smoothness, speed, start time.
- The pictures of the settings (the eye on a row): they come with a published pack. That nothing else answers
  where an eye does is looked at in `program/src/presses.rs`.
- Narrator and other screen readers.
- A download, an update of the pack or the app, a pack arriving in the open window.
- A screen too low for the window, so its scrolling.
- Text the window does not draw as a line of its own kind: what is inside the number boxes of field of view and
  size, and a name while it is typed.
- Signs, switches and plates are only compared by picture; the rules but "orange" and "press" are about text.
