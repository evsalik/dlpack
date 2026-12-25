# The program

`DeadlockPack`, the app's window. It opens the window, owns the desk between the window and the installer
(`dlpack-engine`) and draws the model's `View`. No logic is in here: what a click does is decided in
`app/model`, what is written to the PC in `app/engine`.

```
cargo run -p dlpack-window -- --sandbox <a practice folder> --pack <the pack's folder>
cargo run -p dlpack-window -- --view <a View as JSON>
```

`src/args.rs` lists the whole command line.

## What draws what

| Part | Where in the window (px of the design, 560 wide) | Drawn by |
|---|---|---|
| Title bar: name and version, the line about updates, round arrow, minimise, close | 0 to 36 | the window (`src/title.rs`) |
| Head: heading, the line under it, FPS total, big button | from 36, as high as it says (70 with one line under the heading) | a screen |
| Tabs | 14 under the head, 48 high, only while `view.main.tabs` | the window |
| Panel | under the tabs; 24 under the head where there are no tabs. As high as it says | a screen for each of the fourteen `Panel`s |

The window's height is the sum: with a panel open it ends where the panel ends, without one 8 under the
tabs, without tabs 28 under the head. The window follows that height by itself, picture by picture.

## Adding a screen

A screen is **one file** in `src/screens/` and **one line** in `src/screens.rs`.

The file holds a type with the trait `Screen` (`src/screen.rs`):

```rust
pub struct Mods;

impl Screen for Mods {
    fn draw(&mut self, view: &View, send: &Send, window: &mut Window, cx: &mut App) -> Drawn {
        let rows = view.rows.as_ref().expect("the open panel has rows");
        // ... draw `rows` with the kit ...
        Drawn { height, element: panel.into_any_element() }
    }
}
```

The line, in `Screens::all`:

```rust
screens.panel(Panel::Mods, mods::Mods);
```

and for the head `Screens::new(head::Head)` in the same place. A screen that draws several panels gets a
line for each. A panel without a line is drawn by the stand-in (`screens/standin.rs`), which names the panel
and what the view holds for it.

The file may hold the whole screen, or only hand on to a crate of its own in `app/window` (then that crate
is added to the workspace's members and to this crate's dependencies).

### Which part of the view

- The head is drawn in every picture and reads `view.main`: `state`, `waits`, `back`, `heading`, `sub`,
  `total`, `button`.
- A panel is drawn while it is the open one. The five with settings (`Panel::TABS`) read `view.rows`, which
  is then `Some` and has that panel's rows. The nine of text read `view.main.panel` (its `blocks`) and
  `view.main.hint` for the foot line.
- `screens::open_panel(view)` says which panel is open.

### What it gives back

`Drawn { height, element }`: the element is 560 px of the design wide and `height` high. The screen places
its own content in it, the 28 px at both sides and a panel's 14 px at the top included; the window draws only
the panel's grey behind it. The height may change picture by picture while something rolls (rule 6 of the
kit). A screen never sizes the window.

### How it sends an action

`send` is `Rc<dyn Fn(Action, &mut Window, &mut App)>`. Clone it into a handler of the kit and call it:

```rust
let send = send.clone();
SwitchRow::new(("mods-row", n), row.name.clone())
    .on_flip(move |_, window, cx| send(Action::Mod(name.clone()), window, cx))
```

A link in a text is `Action::Flow(Act::Link(link))`, the big button `Action::Flow(Act::Go)`. The window hands
the action to the desk and draws the new view; a screen keeps nothing of its own that the view holds.

It is a plain type so that a screen's crate can name it without depending on this one.

### How a panel comes in

The window knows which panel was open before and tells the open panel's screen before every picture, with
`Screen::coming(Coming)`. Keep it and draw by it:

```rust
fn coming(&mut self, coming: Coming) {
    self.coming = coming;
}
// in draw, for the nth row or block that is shown, from 0:
let (share, right, down) = self.coming.at(n);   // Fade::new(share, PANEL), and that far off its place
```

- `Coming::Beside { ms, side }`: another tab was open, or the Full list. The whole panel slides in as one
  piece from the side its tab lies on, 10 px in 200 ms.
- `Coming::Below { ms }`: nothing of the tab line was open. The rows come down 4 px one after another, 20 ms
  apart, the sixth and all after it with the fifth.
- `Coming::There`: it is there. Also at once after a key, and 300 ms after it opened.

The line at the foot is no row and does not come in. A row that appears later, under another one, is the
screen's own (`kit.since_change`); the window says nothing about it. A screen that leaves `coming` out is
simply there. `screens/lists.rs` hands it on as it is, `screens/settings.rs` as a function of the row's number.

### Asks

What only a window can do comes from the desk as `Ask`s. The window does `Copy`, `ReadClipboard`,
`PickFolder` and `Close` itself, and `Focus(Tab(..))`: the keyboard goes back to a panel's tab, or to the
name in the title bar for the versions. `Cue`, `Focus`, `FocusRow` and `FocusSize` go to every screen's
`Screen::ask` before the next picture is drawn; a screen answers true for what was its own.

### Keys

Two keys are the window's own wherever the keyboard stands: Escape (`Act::Escape`, the model knows what it
shuts) and Ctrl+V or Shift+Insert (`Act::Paste` with the clipboard's text). A box for typing comes first: it
stops the keys it takes (`cx.stop_propagation()`).

While the panel scrolls, the arrows up and down, Page Up, Page Down, Home and End move it, unless what has
the focus took the key and stopped it, as a row of choices does with the arrows.

Escape goes to `Screen::escape` of the open panel before anything else in the window hears it: true if something
was open there and has shut, such as the picture of a setting.

The pictures of the settings come from the desk (`Desk::pictures`) and are held by the `Album` of
`../pictures`, which the window tidies first thing in every drawing.

### Rules

The six rules of the kit hold (`kit/README.md`). Besides:

- Element ids begin with the screen's name (`"mods-…"`): ids differ across the whole window.
- A screen may keep what belongs to the window alone and is not in the view: the text in a box while it is
  typed, how far a list is scrolled. Everything else comes from the view, every picture.

## The window on the screen

`lib.rs` opens it, `Frame::fit` keeps it as tall as what is drawn, `win.rs` holds the calls to Windows,
`picker.rs` opens Windows' window for picking a folder, in the game's folder.

- It opens in the middle of the main screen from left to right, its top where a window of 440 px would have
  it in the middle: everything opens downwards from there. After an update it opens where the old version
  stood (`--at x,y`), if a screen is still there.
- Its size and place are those of what is seen of it, as with app 1.3.x. On Windows GPUI leaves Windows' thin
  edge (1 px of the design) around the part the program draws in; the 1.3.x page began under that edge, at
  the corner that is seen. So the window asks Windows for a size by which what is seen is 560 px wide, and
  draws as much further left and up as the edge is thick (`win::edge`): the edge hides the outermost pixels
  of the design, as it did on the page.
- It is never taller than its screen without the taskbar, and never lower than 120 px.
- On a screen too low for the whole panel the window ends at the screen's edge and the panel scrolls
  (`scroll.rs`), as on the 1.3.x page: the title bar, the head and the tabs stay. The wheel, the keys and the
  bar in the right margin follow the rules of the list of versions (`dlpack_text::scroll`), and the bar has
  its look. Another panel begins at its top. A screen states its panel's whole height as always and knows
  nothing of this; a list of its own inside the panel keeps the wheel to itself. What the Tab key comes
  to is brought into sight, as a browser does: the panel moves just as far as it takes, once per stop (the
  kit says where the focus ring was drawn, `rings_watched` and `Kit::ring_drawn`).
  The picture of a setting that opens takes the panel along in the same movement, until its row and all of it
  are seen (`Screen::peek`).
- On Windows a new height and, if needed, a new place are one call that does not take the focus, and the
  picture is drawn before the call returns. The window goes up only as far as it must to stay on the screen
  and comes back as it gets shorter, unless the player moved it meanwhile. Windows' own frame lies behind the
  whole window in the panel's colour, so that what is not drawn yet shows that colour; the corners are round
  on Windows 11, the edge has the page's colour, and Windows' own title buttons are gone. This is the route
  that passed in the test window. The rules themselves are those of app 1.3.x in `dlpack_shell::window`.
- Elsewhere GPUI's own resize is used and the window is not moved.

## When no window opens

GPUI draws with Direct3D 11. Without a graphics card or its driver (a virtual machine, a remote desktop) it
takes the software adapter that Windows has for that, and the window opens, only slower. When that is missing
or refuses too, or something between the program and Windows is broken, `no_window.rs` takes over until the
first picture is on the screen:

- The player gets a message box of Windows: what happened, what to do, and a button to the releases page.
- The cause and GPUI's last lines, with the graphics card in them, go to `install-log.txt` in the backup folder.
- The program ends with code 3.
- After an update (`--drawn`) there is no box and the file is never written. The older version that waits for
  it sees the program end, is back in its place at once and says so itself.
- Where nobody could see a box (a service, SSH) there is only the log and the code.

`DLP_NO_WINDOW=graphics` makes a healthy PC fail with GPUI's words where it starts Direct3D,
`DLP_NO_WINDOW=session` lets GPUI refuse the window itself. It is an environment variable so that an older version
hands it on to the one it starts.

The tests `no_window.rs` and `takes_over.rs` put the real program in the place of an older version, with that
version's own code: once it cannot open its window, once it can. The second needs a screen and says when there
is none: `xvfb-run -a cargo test --test takes_over`. A debug build for Windows cannot draw, so there it takes
`--release`.

## Trying a screen out

- `--view <file>` draws one `View` from a JSON file, with no engine behind it. A press changes nothing; the
  action is printed as JSON.
- `--views <file>` writes every view the window draws into a file, a line of JSON each: run the program on a
  practice folder, press what leads to the state, take the line.
- `--marks <file>` writes when each step of the start and of an install happened, in ms since `main`, a line of JSON each (`dlpack_engine::marks`).
- `--timing <file>` writes when each picture of a movement was made, a line of JSON for each movement. Beside a
  film of the screen it tells a picture that was made too late from one that Windows did not show.
- `--play "act:{\"toggle\":\"mods\"};wait:300;quit"` presses by itself. With `--virtual` the clock stands
  still and `adv:120` moves it, for a picture of one moment.
- With `--view`, the step `view:<file>` of `--play` puts another view in the first one's place: how one
  screen follows another, without an engine.
- `--scale 1.5` draws everything larger.

### Driven from outside: `--test`

With `--test` the program takes its orders from the standard input, one JSON value a line, and says on the
standard output what it shows, one JSON object a line. The words are those of the desk's own
`app/engine/examples/drive.rs`, so that a test written for the desk reads the same against the real window;
`src/pipe.rs` lists them all.

| In | |
|---|---|
| `{"act": <an Action>}` | the player does this: the JSON that `--play` takes after `act:` |
| `{"picked": "<folder>"}` | the answer to the ask `pickFolder`, `null` for none. With `--test` Windows' own window for it does not open |
| `"painted"` | does nothing; the line that comes back says what is on the screen |
| `"view"` | the same, with the whole `View` under `view` |
| `{"clock": "stopped"}`, `{"clock": "running"}` | the clock stands where it is, or runs on from there. `--virtual` starts with a clock that stands |
| `{"adv": <ms>}` | moves a clock that stands |
| `{"wait": <ms>}` | lets real time pass |
| `"rest"` | comes back when nothing moves any more and the window has its size, after 10 s at the latest |
| `"close"` | the window's X |
| `"quit"` | ends the program at once |

Every line in gets one line out, in the order they came, and **only after the picture that shows what the
line did has been on the screen**. The next line is not begun before that, also when all lines are written
at once: a press followed by `{"adv": 120}` gives the picture of exactly 120 ms after the press. A line out:

```json
{"re": 2, "main": {"state": "ready", "heading": "Ready to install"}, "open": "mods", "picks": {}, "asks": [],
 "window": {"width": 840, "height": 684, "x": 860, "y": 40, "scale": 1.5, "design": [560.0, 456.0]},
 "clock": {"now": 1520.0, "stopped": false}, "moving": false, "drawn": true}
```

(`main` and `picks` are cut short here.) `re` is the number of the line it answers, counted from 1. `main`,
`open` and `picks` are what `drive` says; `asks` holds what the desk asked of the window since the line
before. `window` is what the picture was drawn into, in the screen's pixels, and under `design` the size the
window is going for in px of the design; `scale` leads from one to the other. `moving` says whether anything
is still on its way. `drawn` is false if no picture came within two seconds, as with a window that is
minimised: the answer then goes out without one.

A line with `"re": null` comes by itself when the window shows something that no line asked for: the first
picture, each step of an install. A line that cannot be read is answered at once with
`{"re": 3, "error": ".."}`. `"close"` and `"quit"` get no answer if the program ends. When nobody writes any
more, the lines that are left are done and the program ends; without any input it ends after its first picture.

Mods opened, the picture of 120 ms later, then all of it at rest:

```
printf '%s\n' '{"clock":"stopped"}' '{"act":{"toggle":"mods"}}' '{"adv":120}' '{"clock":"running"}' '"rest"' '"view"' \
  | DeadlockPack --test --sandbox <practice folder> --pack <pack folder>
```

Seven lines come back: the first picture with `"re": null`, then one for each line, the last with the whole
view. On Windows the program has no console of its own: start it with both pipes given, as a test's own
process call does, not from a console window.

A practice folder holds `game/`, `steam/` and an empty file `.oracle-sandbox`; the engine's tests make one
in `app/engine/tests/engine/pc.rs`. With this repository's `pack/` as `--pack` the rows and the texts are
the real ones; an install ends with "Nothing was changed", because the mods themselves are not in the
repository.

## Not in it yet

- The program has no manifest and no icon of its own yet: without the manifest Windows stretches it at 150 %.
- The app's manifest and icon. Without a manifest Windows stretches the picture at 150 %.
- Nothing of this has been seen on Windows.
