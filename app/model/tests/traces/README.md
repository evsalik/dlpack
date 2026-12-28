# The page's own runs

Every line of the files here is one run of the window as it was a web page (app 1.3.2, `app/shell/ui/app`): the real `app.js`
with the real `host.js`, run under node with jsdom, a pretend engine behind `invoke` and a clock that only moves
when the run says so. `tests/runs.rs` puts the same steps into the model and compares after every one. The model
must show the same words and ask the engine for the same things at the same moment.

They are the lasting proof that the port says what the page said. **Never make them anew from the Rust.** When a
sentence is meant to change, change the trace by hand in the same commit and say so in its message.

## What a file holds

One file an area, `<area>.jsonl.gz`: packed with gzip, a line a run. They are packed because the setup codes in
them look like keys to the check for secrets, as in `app/setup-code/tests`. To read one:
`zcat start.jsonl.gz | grep '^{"name":"start-plain"' | python3 -m json.tool`.

```
{ "name": "start-plain",
  "world": { "about": {..}, "setup": {..}, "startMenu": "in", "year": 2026 },
  "steps": [ { "note": "press Install", "t": 2000, "acts": [..], "main": {..}, "fx": [..] }, .. ] }
```

- `world`: what the engine answers at the start: `about`, the `setup` (null: no mods on this PC yet), the Start
  menu entry, and the year on the calendar.
- `t`: the time of the step, ms since the window opened. What the model asked to happen later (`Effect::After`)
  and is due by then happens first.
- `acts`: what goes into the model, as the JSON of an `Act` (`"go"`, `{"link": "plan"}`,
  `{"installed": {"run": "$run", ..}}`) or a click on the rows (`{"toggle": "full"}`,
  `{"pick": {"id": "light", "value": "game"}}`, `{"flip": id}`, `{"mod": name}`, `{"skin": name}`,
  `{"own": "fps"}`). `"$run"` and `"$look"` stand for the number the model's last effect carried.
- `main`: what the page showed after the step, read from its elements into the JSON that `MainView` serialises
  to. Texts are pieces: neighbouring texts are one piece, there is no space at the edges of a text block, and a
  link's place among the words is kept.
- `fx`: what the page asked of the engine in this step, by the name of the call in host.js (`install`, `keep`,
  `check`, `gameClosed`, ...). `usePack` is host.js taking a downloaded pack into use by itself.

## What the runs are named after

`start-*`: the start, the first download, an install, the words of every state. `full-*`: "Full list", the FPS
total, the finished screen. `memory-*`: picks kept and recalled, "Use everything recommended", a pasted setup.
`update-*`: everything said about updates, the versions panel, the game folder. `back-*`: undo, "Remove
everything", the clean-up of old backups. `smoke`: the window as it comes up.

## Where the page and the window differ on purpose

- The page counted the 600 ms a step's name stays from the moment it was loaded, so a step within the first 600 ms
  kept the heading of the state before. The model names the first step at once. The runs press Install later
  than that.
- The page eased the bar to its place and counted the big figure up. The runs have the bar and the figure where
  they end: how things move is the window's.
- "Close" on the finished screen takes a press only after a second without one, so that clicks on "Install" don't
  close the app. The run that presses it (`start-done`) does so a second later (`tests/installed.rs`).
- Fourteen things the window says better than the page did. Where a run showed the page's words, the run was changed
  by hand, sentence by sentence (the runs named in brackets); the others have a test of their own:
  1. A newer pack that arrives on the finished screen does not change the pack that screen names
     (`update-done`, `update-pack-waits`).
  2. "Drop them" while a shared setup is in use ends "Picked. Now press Install" and "Put mine back"
     (`tests/start.rs`).
  3. A first install of a pack without any figure, and not a measured one, says "FPS is as before" without "+0%"
     (`src/flow/full/tests.rs`). The page of 1.3.3 says so, too.
  4. No "Updated: Pack ..." when the pack is the one in the game and the only mod it changed is switched off
     (`full-updated-off`).
  5. A downloaded pack that was installed is no longer said to be downloaded (`tests/start.rs`).
  6. When a newer version comes out during a download, the title bar names it (`update-downloading`).
  7. "Nothing freed" with a capital letter (`back-clean`, `back-clean-away`).
  8. Undoing an install that only changed picks says "Your game is as it was before", not "Your game has pack
     ... again" (`back-comes`).
  9. An own mod that was switched off and went to the backup with this install is named on the finished screen
     ("HUD (3 files) in the backup"). The page had read the own mods anew by then and never named one
     (`full-done-change`).
  10. Low detail map switched off, or Lighting at "Game default", counts as a change from recommended: in the
     line under the heading, in "Your picks" and for "Use everything recommended", which puts the mod back. The
     page counted neither (runs in `full` and `memory`; `tests/changes.rs`).
  11. After an install, Install is greyed out until something is picked that the game does not have. The page
     offered it again at once (the step after "Change something" in `back`, `full` and `start`;
     `tests/installed.rs`). `back-done` installs the same picks again twice to get on with what it is about: it
     says "reinstall" before each, which forgets the install before. Where the window finds a game that holds
      all that is picked, the button is a grey "Install again" that works (`parity/as_page.rs`), and "same FPS as
      now" is not said (`parity/trace.rs`).
  12. The line under the heading counts the player's own mods where it said "recommended settings": "17 mods,
      and 2 of your own stay" (runs in `full` and `memory`; `tests/changes.rs`).
  13. "Your old files are in the backup" is "Open backup", a plate with the folder's sign. On the finished screen
     the order is "Change something", "Undo this install", "Open backup", and what the install wants the player to
     know has a line of its own above them; after a removal the way on stands before "Open backup" (the runs in
     `back`, `full`, `start` and `update` were changed by hand).
  14. An optional mod (marked neither way and left out of a first install, such as "Kill sounds") that is switched
     on counts as a change from recommended, and "Put everything back" (the page's "Use everything recommended")
     takes it out. The page did neither
     (runs in `full` and `memory`; `tests/changes.rs`).
  15. "Full list" has no lines "Config files" and "Backup" any more (taken out of the runs in `full`, `memory` and
      `start`). With the pack in the game it keeps what stays behind "Show it"; the runs look at it shown
      (`parity/as_page.rs`, `tests/fold.rs`).
  15. The Hideout fix is listed with the must-have fixes, not with the map (`tests/kinds.rs`;
     `tests/parity/as_page.rs` puts it back for the runs).
  16. "All on" and "All off" are gone. The runs' `"groupall"` is a click on every mod of the open kind that stands
     otherwise (`tests/parity/replay.rs`).
  17. There is no row for Project Sol's version: the pack offers the newest release only. Its chips and its pick were
     taken out of the runs in `memory` by hand, with one change less to count where the run had picked the old one.

"Only my changes" is newer than the page: its panel of the changes from recommended is "Full list" with that
switch on. `tests/parity/as_page.rs` says what the window shows the page's way before the two are compared (two
lists of lines in the pack's order, "Use everything recommended" for "Put everything back", no switch, categories,
figures or "Take me there"), so the runs keep the page's words. Where the page left an empty panel standing, the window shows the whole
list.

## Undo and removal

"Close" waits the same second after an undo or a removal, where "Undo" or "Remove" stood. The run that presses it there
(`back-steps`) does so a second later (`tests/installed.rs`).
