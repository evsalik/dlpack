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

**Never change a file in here**, only add what another version left.
