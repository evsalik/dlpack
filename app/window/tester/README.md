# The random tester

It uses the window the way a player might: real mouse and keys in the real window on made-up PCs, with a made-up
GitHub. It clicks, double clicks, holds, drags, turns the wheel, types into every box, pulls every slider, changes the
window's size and scale, cuts the power and takes the net away. After every step it checks what must always be true.
Nothing of this PC's game or app is touched.

The made-up GitHub also has the setting pictures of the repository, so the eyes and the compare line are pressed and
dragged too, in the runs where the pack comes from there (the app fetches pictures only then).

## Run it

Linux, with Python 3, Rust and:

    sudo apt install xvfb xclip libxtst6 mesa-vulkan-drivers python3-pil libxcb1-dev libxcb-xkb-dev libxkbcommon-dev libxkbcommon-x11-dev libfontconfig-dev libssl-dev pkg-config

Then, from the repository:

    python3 -I app/window/tester/fuzz.py                     the written cases and random runs, 2 minutes
    python3 -I app/window/tester/fuzz.py --release           for every release
    python3 -I app/window/tester/fuzz.py --release --long    the longer one
    python3 -I app/window/tester/fuzz.py --minutes 120       random runs until the time is over

It builds what it needs first (`app/window/target/fuzz`). On GitHub the same runs as "random tester" (Actions) when a
release raises the version, and by hand with the switch `long`.

`--release` runs the same things every time: the written cases, every control on every screen reached by the ways of
`cases.py` (a screen that can't be reached is a fault), and random runs with fixed numbers. Some of the written cases
change every setting and restart the window, and install every choice of every setting once. `--long` adds more PCs,
many more numbers and every way in Russian.

## What must always be true

- The program does not crash, end by itself, hang or keep moving, and its window stays on the screen.
- A press does something, and Tab goes through the controls that are there.
- No text is cut, lies over another or outside its box, or is too faint to read.
- What a slider or a box shows is what is picked. A typed number lands on a step, or the box says why not.
- After an install, the game holds what was picked. After an undo or a removal, it holds what it held before, file for
  file; a change that was cut off is never left halfway.
- Nothing is left in the temp folder or beside a file.
- After a restart with the game as it was, what was set and not installed is still set, and the names given to own mods
  are still there.
- Every key the window holds about what is picked has its own rule in `oracle.py` for what an install writes, or
  stands in `NOTHING_WRITTEN` there with the reason. A key in neither fails the run, so a new setting gets its rule
  before it is released.
- The question before a marked value comes when such a value would newly go in, and only then.

## A fault

The report (`app/window/target/fuzz-out/report.txt`) names the rule that broke, the PC, and the fewest steps that
still break it:

    python3 -I app/window/tester/fuzz.py --replay app/window/target/fuzz-out/fault-1.json
    python3 -I app/window/tester/fuzz.py --seed 1007          one random run again, with the same number

A fault that is waiting for its repair goes into `known.txt`, so that the run stays green until then. When the repair is
in, `--release` says that the line is stale: take it out. A line that begins with `~` need not show on every machine
(how faint a word is depends on how it is drawn), and is never called stale.

## Add a case

A new screen or control is found by the crawl by itself. What a player does on purpose goes into `cases.py`, one line of
steps: its comment at the top says how. A new way to a screen goes into `ROUTES` there.

`play.py` holds the steps and the rules, `oracle.py` the tester's own reading of the rules of the app, `pcs.py` the
made-up PCs, packs and GitHub. The PC of the kind `all` has own mods and own settings and no pack yet, so that every
setting can be changed on it.

## What it can't see

It runs the Linux build of the same code, so not what only Windows does: the window's frame and its dragging by
Windows, a change of the screen's scale while it is open, input methods, locked files and the other habits of the
Windows file system. The test on a real Windows stays.
