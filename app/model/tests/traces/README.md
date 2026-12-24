# The page's own runs

Every line of the files here is one run of the window as it was a web page (app 1.3.0, `app/shell/ui/app`): the real `app.js`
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
- The page eased the bar to its place, waited 180 ms before the finished screen and counted the big figure up.
  The runs have the bar and the figure where they end, and the finished screen at once: how things move is the
  window's.
