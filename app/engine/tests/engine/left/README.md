# What apps 1.3.0, 1.3.1 and 1.3.2 left

`left.json.gz` holds three made-up PCs, one a version. Every file on them was written by the released program of that
version, none by hand: a first install with downloaded mods, a newer pack installed, undone and installed again, a
shared setup used and put back, then picks that are not installed. The mods are stand-ins, a line of text each.

```
{ "blobs": [ "text" or [bytes], .. ],
  "versions": { "1.3.0": {
    "pc": { "AppData/Local/DeadlockPack/memory.json": [ blob, changed at in ms ], .. },
    "empty": [ folders with nothing in them ],
    "handoverPc": { files that are different once that version starts a newer app },
    "expect": { what that version said when it was started once more: "setup", "goingBack", "page" } } } }
```

- The texts name the PC's place, `/srv/ann/pc`. The test puts its own there.
- `last-picks.json` counts only while the install record in the game has the time it had, so the times are part of it.
- The file is packed because its checksums look like keys to the check for secrets, as in `app/model/tests/traces`.

## On Windows: apps 1.2.1 and 1.3.2

`windows.json.gz` has the same form and holds two PCs in Windows form, with `\` in every path. The released code of
those versions ran as a Windows program under Wine, without its window (its own `headless.rs` in place of
`desktop.rs`), and its own page in Chrome picked and installed: a first install with two own mods, then a newer pack
with other picks and one own mod put into the backup. 1.3.2 also undid that and installed once more. Then picks that
are not installed.

- The PC is a practice folder, `B:\Ann\PC`: on Windows the documents folder can't be moved for a test. In JSON the
  place stands with its `\` doubled.
- `handoverPc` is what is different once that version has downloaded a newer app. `picks.json` in it is the one file
  that the app's window writes itself. It was written for it, from what the page handed over for the restart.
- `expect.goingBack` is what 1.3.2 says can be undone, on the PC of 1.2.1 too, which knew no undo. `expect.undone` is
  what 1.3.2's own undo made of its PC: the setup after it, and the checksum of every file of the game and of Steam.

## After a removal, a game update, and a change that was cut off

`states.json.gz` has the same form and holds more PCs of 1.3.2, by what happened there. Each began as the one in
`left.json.gz`. The released program then removed the pack, or was killed at a chosen step of an install, an undo or a
removal; for the game update Valve's own gameinfo.gi was put into the game. `expect.setup` and `expect.goingBack` are
what 1.3.2 said when it was started there, `expect.game` the checksums of the game's and Steam's files after that
start, which puts right what was cut off, and `expect.undone` the same after its undo (null: nothing to undo).

**Never change a file in here**, only add what another version left.
