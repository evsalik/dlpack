# The kit

The parts every screen of the window is drawn with, so that a switch, a button or a tab looks and moves the
same on all of them. The looks and the movements are those of the 1.3.x page, measured there and rebuilt
here; the numbers behind the movements are in `app/motion` (`dlpack-motion`), which this crate hands on as
`dlpack_kit::motion`.

`cargo run --example gallery` opens a window with all of it: the Mods page drawn with sample data, and with
`--extras` the parts that page did not have, `--buttons` every button in every state, `--exact` every state
of a picked choice that opens a slider under its row. The gallery is also the example to copy from
(`examples/gallery/main.rs`).

**The names below are fixed.** Screens are written against them at the same time by several people. A new
part is added; a name that is here does not change its meaning.

## How a screen uses it

```rust
use dlpack_kit::{Kit, KitOptions, Key, Column, SwitchRow, FootLine, root, col, z, BASE};

// once, before the first window
Kit::install(cx, KitOptions::default())?;

// in the window's view
fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
    let kit = Kit::of(cx);
    kit.frame(window);                        // first: moves everything on, asks for the next picture

    let rows = Column::new().row(
        SwitchRow::FULL_HEIGHT,
        SwitchRow::new("particles", "Fewer particles")
            .on(self.particles)               // say what is true now; the kit moves there
            .gain("+12% FPS")
            .hint("Fewer sparks and less smoke in fights.")
            .on_flip(cx.listener(|this, on: &bool, _, cx| {
                this.particles = *on;
                cx.notify();
            })),
    );
    root(window, cx)                          // the outermost element: keys, focus, Tab
        .size_full()
        .bg(col(BASE))
        .child(rows)
        .child(FootLine::new(32.0))
}
```

Eight rules, and the reasons for them:

1. **Say what is true now.** No part is told to "animate". A screen passes its state (`.on(true)`,
   `.picked(2)`, `.open(Some(1))`) every time it draws, and the kit moves from where the part is to where it
   should be. Turning round half way, and going at once after a key, come with that.
2. **Every length is `z(px of the design)`**, never `px(..)`. The design is the 560 px wide page at 100 %.
3. **Ids differ across the whole window.** A part is remembered between two pictures by its element id
   (`Key::new(&id)`). Two parts with one id share one movement. A movement a screen asks for itself gets a
   key of its own from a name, `Key::from("dim")`; such a key never meets an element's.
4. **Keys are instant.** After any key every change happens at once and without movement, until the pointer is
   pressed again; `Kit::keys()` says so for a screen's own movements. The focus ring shows only while the
   player walks with Tab or the arrows (`Kit::walking()`), never after a click.
5. **Rows go into a `Column`**, or are placed by `top`, and are not simply stacked. GPUI rounds every height
   to whole screen pixels before laying out, so stacked rows drift: at 125 % eight rows of 42 px end 4 screen
   pixels short of the height the screen worked out for its window.
6. **The screen works out its own height** from the heights given here (`SwitchRow::FULL_HEIGHT`,
   `Unroll::room`, `GentlePanel::room`, `FootLine::room`, `Column::height`) and sizes the window by it. The
   kit never sizes a window.
7. **Every part on the screen is drawn in every picture**, so no part of the window may be a cached view. The
   kit forgets what was not drawn in the last picture: a row that comes back is in its place at once, and
   nothing stays lit that the pointer never left.
8. **A part is pressed a little beyond what is drawn of it, and no pixel belongs to two** (`src/areas.rs`), so
   that a player need not aim: two tabs share the gap between them, a tab takes 16 px beside it at most; a choice
   takes the height of its row; a row goes as far as its light; a slider as high as its row and 8 px past its
   ends; a button 4 px beside its plate and 8 px over and under it. What a part can't know of its neighbour the
   screen tells it: a button in a text with buttons on two lines takes `.among(top, &tops)`, tabs with a button
   behind them `.within(width)`, an eye before choices `.free(px)`. Two parts on one pixel are looked for by the
   screen walk (`../walk`) and, with every drawer and picture open, in `../program/src/presses.rs`.

Handlers have the shape `Fn(&T, &mut Window, &mut App)`, so `cx.listener(|this, value, window, cx| ..)` fits
all of them.

## The names

### Setting up

| Name | What |
|---|---|
| `Kit::install(cx, KitOptions { zoom, stopped_clock })` | Once. Loads the fonts. `zoom` draws everything larger; `stopped_clock` is for pictures of one moment |
| `Kit::of(cx)` | The kit, anywhere |
| `kit.frame(window)` | First line of the root view's `render` |
| `root(window, cx)` | The outermost element of the window |
| `z(v)`, `zoom()` | A length of the design as a GPUI length; the factor |
| `thing.at(top)`, `spot(x, y, thing)` | Puts a thing at its true place under the top of what it stands in. GPUI rounds each `z(..)` by itself, so places in one another lose up to 2 px of the screen at 125 %; these are added up exactly and rounded once, as in Chrome. For every place that is not 0. Call it last: what comes back takes no children any more |
| `tall(v)` | A height that goes with `at`: for what has an edge or a colour. Only right after it stands `at` its place |
| `at_corner(up)` | The window's whole content: what all true places are counted from |
| `screen()`, `dots(n)` | The display's scaling of the window being drawn; a length of so many of the screen's own pixels |
| `Key`, `Key::new(&id)`, `key.part(n)`, `Key::from("name")` | What a part or a movement is known by |
| `kit.advance(ms)` | Moves a stopped clock on, in 4 ms steps |
| `kit.stop()`, `kit.run()`, `kit.stopped()` | Stops a running clock where it stands, lets it run on from there, says whether it stands |

### Text and colours

| Name | What |
|---|---|
| `Type` | A text style: `HEADING` 26/32, `BODY` 15/22, `NAME` 15/22 medium, `BUTTON` 15/22 heavy, `SMALL` 13/22, `NOTE` 13/18, `NOTE_STRONG`, `NOTE_TIGHT` 13/16, `NOTE_TIGHT_STRONG`, `FIGURE` 60/58 narrow |
| `ty.even()`, `ty.pressed(share)`, `ty.baseline()` | Figures of one width; the size under a press; where the baseline is |
| `text(words, ty, colour)` | One line, never wraps |
| `wrapped(words, ty, colour)` | Wraps in its parent's width, by GPUI's own rule |
| `figure(words, ty, colour, spacing)` | The big figure with its letters closer together |
| `kit.width(window, words, ty)` | Width of a line in px of the design |
| `kit.wrap(window, words, ty, width)`, `wrap_words(..)` | Lines broken as the page broke explanations: no word alone on the last line |
| `ARCHIVO_400` .. `ARCHIVO_650_NARROW` | The font families, should a screen need one directly |
| `BASE`, `PANEL`, `FILL`, `WELL`, `INK`, `MID`, `LINE`, `ACCENT`, `ACCENT_UP`, `ON_ACCENT`, `ACCENT_INK`, `WARNING`, `KNOB_OFF`, `WHITE`, `PRESSED`, `GREY` | The colours |
| `col(hex)`, `col_a(hex, alpha)`, `mix(a, b, share)`, `thinned(colour, share)` | Colours for GPUI |
| `contrast(a, b)` | How well words in one colour can be read on the other: WCAG's 1 to 21, for the tests |
| `Fade::new(share, behind)`, `Fade::none()`, `fade.solid(c)`, `fade.ink(c)` | **Group fade**: every part takes `.fade(fade)` and a whole group goes faint as one, without parts showing through each other |

### Parts

| Name | What it is | Size in the design |
|---|---|---|
| `SwitchRow::new(id, name)` | A row that is a switch: `.on()`, `.gain()`, `.note()`, `.after_name()`, `.explanation(lines, opened)`, `.hint()`, `.waiting()`, `.fade()`, `.on_flip()`. `.lit(true)`, as in the two other rows below: lit as under the pointer, for a moment, when the player was led to it | 504 x 42 |
| `SwitchRow` with `.half()` | Two beside one another, `HALF_GAP` apart; notes go under the name | 236 x 48 |
| `Switch::new(key)` | The switch alone | 34 x 20 |
| `Note::plain(..)`, `Note::strong(..)` | "partly outdated", "New"; `.hint()` for a foot line of its own |  |
| `Plates::new(id)` | Choices on a plate that glides: `.choice()`, `.picked()`, `.recommended()`, `.in_game()`, `.on_pick()`. `.on_tune()` for a picked choice that opens something: an arrow behind its words (`Plates::ARROW_ROOM` wider), a lighter plate under the pointer, a press or Enter or Space on it; `.tuning(open)` turns the arrow. `.picked(None)` has no plate. One Tab stop, arrows move | 32 high; with small words in a choice as high as the page's line of two sizes made it (33 at 100 %): `.tall()` |
| `Choice::new(label).small("+4%")` | One choice; `.even()` for figures of one width, for a number that changes; `.hint()` for a foot line of its own while it is pointed at |  |
| `ChoiceRow::new(id, name, plates)` | A name with choices at the right | 504 x 42, higher with its choices: `.tall()`. `.unlit(true)` where the screen lights it together with what stands under it |
| `Slider::new(id, places)` | A knob on a track: `.share(0.0..1.0)` or `.at(place)`, `.best(Some(Best::At(share)))` for a dot in the accent or `Best::Range(from, to)` for a line under it, `.in_game(share)` for the ring, `.on_slide()` with the place, `.hint()`. One Tab stop; arrows, Page up and down, Home and End move it. `.width()`; `.apart(0.72)` for a last place that is a stop of its own at the right end (`.share_of(place)` for the marks); `.labels([Label::new(place, words)])` under the track with a tick at their places, `.unnamed()` for the first to go where they come too close, `.labels_hidden()`; `.page(10)`; `.on_digit()` | 190 x 24, `LABELED_HEIGHT` 45 with labels |
| `SliderRow::new(id, name, slider)` | A name with a slider at the right: `.value("75%")` or `.end(element, width)` behind it, `.note()`, `.after_name()`, `.hint()` | 504 x 42 |
| `NumberBox::new(id, text)` | A box one types into. `.width()`, `.escape_reverts()`, `NumberBox::type_into(&id, text, window, cx)`. It shows `text` until it is typed in, then what is typed: `.on_type()` with all of it at every change, `.on_done()` when it is left or Enter is pressed and it is another text. `.hint()`. To put the cursor into it: `kit.focus_handle(Key::new(&id), cx).focus(window, cx)`, which selects everything | 56 x 32 |
| `NumberPair::new(first, second)` | Two boxes as one field, "1920 × 1080" | `NumberPair::width(window, cx)` x 32 |
| `Eye::new(id, label)` | The eye behind a row's name, for `.after_name(eye, Eye::WIDTH)`: `.open()`, `.waiting()`, `.free(px)` before choices, `.on_press()`. It keeps its press to itself, the row does not flip. `label` is for screen readers | 32 x 28, pressed on 44 x 42 |
| `Tabs::thick(id)` | The main tabs, 2 px line: `.tab()`, `.open()`, `.spread()`, `.on_pick()`. Both kinds of tabs answer when the mouse button goes down, and not to the second press of a double click. Everything else answers when it is let go | 48 high |
| `Tabs::thin(id)` | The groups under them, 1 px line, `.rule(left, width)` for the grey line, `.within(width)` where a button stands behind them. One Tab stop, arrows go round | 38 high |
| `Tabs::key(id, nth)` | The key of one tab, for `kit.focus_handle(..)`: the keyboard comes back to a tab |  |
| `Tab::new(name).dot(Dot::New).tip("..")`, `Dot::{None, Ink, New}` | A tab, its dot, its tooltip |  |
| `Link::new(id, words)` | **A button** on one line: `.ty()`, `.lit()`, `.among()` other buttons of its text, `.coming()` for a number in it that counts on, `.hint()`, `.on_click()`, and `.look(Look)`: `Look::Does(sign)` is a plate that does something, `Look::Goes` words with `>` that lead somewhere, `Look::Unfolds` words with `v` that unfold something (`^` while `.opens(Some(true))`). `Sign::{Copy, Paste, Folder, Undo, Bin}` only on those five things. `.on_base()` under the heading and in the title bar, `.off(true)` greyed, `.min_width()` the room of the words, `.middle()` words in the middle of a wider plate. It takes its words and `Look::extra()` in the layout and one line of height; the plate reaches over the lines above and below. Places that break lines add `extra()` and measure with `Link::words_type` | words + 20 / 38 / 12 / 16 x its line |
| `FootLine::new(room)` | The line under the rows: the hint of what is pointed at, else the key of the marks (`.key(Mark::Bar, "Recommended")`, or `.keys(marks, ..)` for several with one meaning) | `FootLine::room(..)` |
| `Mark::{Bar, Dot, Box, Ball}`, `mark(mark, fade)` | The small signs the foot line explains |  |
| `GentlePanel::new(id, height)` | **Something that opens and shuts gently**: `.open()`, `.behind()`, `.content(\|reveal\| ..)`; `GentlePanel::room(..)`, `::growth(..)` | its height when open |
| `GamePicture::new(id, name, Side::new(picture, words))` | **The game as a setting makes it look**, for a `GentlePanel` (5 px above it, 10 below). `.against(side)` puts the other side right of a line that follows the pointer, also outside the window, and the arrow keys, Home and End; without it there is one picture that answers nothing. `.beside(words)`: words at the right without a picture. `.closer(3.0 / fov)` cuts a field of view out of the widest picture, by the same factor in width and height, as the game does. `.alpha(reveal.alpha)`. A side without a picture yet is dark; the picture fades in when it comes, and over the one before when it changes. Give pictures in the frame's own screen pixels: the graphics card does not shrink them well | 504 x `GamePicture::height(window)` |
| `coming(row_key, on, half, fade, cx)` | The small running ring behind the name of what is still being downloaded, for `.after_name(..)`. It fades when the thing has come and keeps its room | 11 across |
| `tip(words)` | A tooltip for GPUI's `.tooltip(..)` |  |
| `Column::new().row(height, element)` | Rows under one another that do not drift |  |

### For a screen reader

Every part above says itself what it is, what it is called, how it stands and what can be done to it. What a
screen has to add:

| Name | What |
|---|---|
| `words(id, "..")` | Reads the texts a screen draws, which are only pictures of letters: one for a whole sentence, as a child of a box with a place (`relative` or `absolute`). `.heading()`; `.told()` for what is read out by itself when it comes or changes |
| `.called(name)` | The whole name where the one on the screen was cut (`SwitchRow`, `ChoiceRow`), and the name of what shows none: `Tabs`, `NumberBox`, `Plates` and `Slider` outside a row |
| `.described("..")` | What is said after name and value: "recommended, in your game now" (`Choice`, `Slider`, `NumberBox`) |
| `Link` with `.opens(Some(open))` | It opens and shuts something |
| `Slider` with `.ends(1.6, 3.0)`, `.value("2.1")` | The numbers at its ends, and the value outside a row |
| `Reader` for a part of one's own | `.reached(&handle)`, `.pressed_by_reader(f)`, `.opened_by_reader(open, f)`, `.moved_by_reader(f)`, on an element with `.role(..)` and `.aria_label(..)`. Without these GPUI clicks into the middle of its box, which may be out of sight |
| `said(["a", "b"])` | "a, b" |

`tests/reader.rs` shows how to ask what a reader is told.

### For a part a screen makes itself

| Name | What |
|---|---|
| `Touch::touch(key, cx)`, `.touch_with_hint(key, hint, cx)` | Makes an element report pointer over and pressed |
| `Touch::touch_alone(key, hint, cx)` | The same for a part that lies on another one (a button in a row): what is under it does not hear the press. Never stop the press yourself after `touch`: the part itself would not hear it either |
| `kit.hovered(key)`, `kit.pressed(key)` | Ask for them |
| `kit.park(window)` | Another page was put under the pointer: until it moves or is pressed it points at nothing, or a row would light up that the player did not point at |
| `dots(around(px))` | How far around it such a part is pressed: whole pixels of the screen, which two neighbours never share |
| `press_share(&kit, key)` | **Press to 97 %**: 0 to 1, for `Brush::pressed_box` and `Type::pressed` |
| `stop(key, window, cx)` -> `Stop { handle, ring }`, `ring(radius, gap)` | A Tab stop, and the focus ring when it should show |
| `rings_watched(inside)`, `kit.ring_drawn()` | For the part of a window that scrolls: which stop inside had the ring in the last picture, and where in the window |
| `kit.fade(key, to)`, `kit.fade_keys(key, to)`, `kit.tween(key, to, ms, curve, at_once)` | A value that goes to where it should be: 150 ms; the same but at once after a key; any time and curve |
| `kit.strip(key, left, right)` | Two edges that travel elastically, as the plate and the lines do |
| `kit.gentle(key, open)`, `kit.unroll(key, open, lines)` | The spring of one thing, and of rows that open one after another |
| `kit.make_room(key)` | Shuts one because another of the same height opens in the same picture: nothing below them moves |
| `kit.since_change(key, what)` | Milliseconds since a value changed, for rows that come in (`motion::arrived`) |
| `kit.turn(ms)` | How far something that never stops is on its way round. The window is drawn all the time meanwhile |
| `kit.since_turn(key, turn)` | Milliseconds since something came for the `turn`th time, after a key as well: for what plays once |
| `kit.hint()`, `kit.set_hint(..)`, `kit.set_hint_now(..)`, `kit.clear_hint()` | What the foot line says |
| `kit.keys()`, `kit.walking()`, `kit.moving()`, `kit.rolling()`, `kit.now()` | The state of keys and movement |
| `painted(\|brush\| ..)`, `Brush` | An element drawn by hand: `rounded` (glides), `boxed`, `outline` (on whole screen pixels), `level_line`, `foot_of_box`, `pressed_box`, `whole` |
| `rounded(..)`, `foot_of_box(..)`, `stroke(..)` | The same shapes as GPUI paths |
| `row_light(..)`, `row_light_strength(..)`, `explanation(..)` | The light on a row under the pointer and the uncovered explanation, for a row that is neither of the two above |
| `motion::*` | Curves, times, elastic edges, springs: `Bez`, `Tween`, `Elastic`, `Spring`, `Gentle`, `Unroll`, `reveal`, `arrived`, `FADE_MS`, `PRESS_MS` and the rest |

## Movement

For a new screen. The numbers are the names of `dlpack_kit::motion`.

1. Say what is true, never "animate": the kit moves it.
2. Use a name from `motion`; a new number needs a reason in a comment. `LIGHT_MS` under the pointer
   (`Kit::light`), `FADE_MS` for colours and dots, `PRESS_MS` for a press, `ARRIVE_MS` and `WORD_MS` for what
   comes in.
3. Anything that changes height rolls by the springs, and nothing sets the window's size by itself. A height
   that jumps glides by itself: the window does that for every screen (`Kit::settle`).
4. It leaves the way it came, faster.
5. No bounce except switch, choice and tab line.
6. After a key: at once.
7. What is held stays under the pointer.
8. Texts never lie over each other on the way.
9. Never wait for a movement before the next click counts.
10. Loops only while work goes on, and linear.

## How the things on the list are done

- **Explanations ("What they do")**: `let unroll = kit.unroll(key, told, rows)`; give each row
  `.explanation(kit.wrap(..), unroll.p(i) as f32)` and add `unroll.room(&rooms)` to the height. The rows open
  one after another, 16 ms apart.
- **A preview that opens gently**: put a `GentlePanel` under the row and add `GentlePanel::room(..)` to the
  height. It uses the same spring as the explanations and never jumps; turned round half way it goes on from
  where it is. Its content is told how far it is open (`reveal.alpha`) and fades with it.
- **Hints**: give rows and links `.hint(..)`, choices and notes too if they have words of their own. Words that
  change while the pointer stays are followed. Put `FootLine` under the rows, and call `kit.clear_hint()` when
  the pointer leaves the panel (`on_hover` of the panel). A foot line never changes its height while the
  pointer moves: `FootLine::room` measures the longest hint once.
- **A link in a row** (the eye that opens a picture): `.after_name(Link::new(..), width)`. A link keeps its
  press to itself, the row does not flip.
- **Rows that need another switch**: `.waiting(true)` dims a row in its place and takes its press away.
- **Rows that come in** after a group change: `kit.since_change(key, group)` and `motion::arrived` give a
  share; pass `Fade::new(share, PANEL)` to the rows and shift them by `(1 - share) * ARRIVE_SLIDE`.

## What to know

- GPUI places every element on whole screen pixels and rounds a half down, where the page rounded it up. At
  150 % and 187.5 % a still shape can therefore sit one screen pixel beside where the page had it. At 100 %
  there is no difference.
- GPUI cannot scale text smoothly. Under a press the box shrinks smoothly and the word in three steps.
- GPUI has no soft mask. An explanation and a gentle panel are covered at their lower edge by the colour
  behind them, fading in: tell a panel that is not on the panel grey its colour with `.behind(..)`.
- A tooltip is placed by GPUI, beside the pointer.
- Text widths are remembered for the life of the program; text that changes all the time (a counter) is
  cheap only if its style has `even()` figures and its width is taken once.

## Pictures and tests

`cargo test` runs the kit's own tests; the movements are tested in `app/motion`. `tests/keys.rs` and
`tests/tune.rs` press keys in windows nobody sees (GPUI's own test platform): copy from there to test a screen's keys.

The gallery takes `--zoom 1.5`, `--at 0,0`, `--group 1..3`, `--told`, `--extras`, `--fields` (sliders and
number boxes, in a window of their own), `--exact`, and for a picture of one
moment `--virtual --play "what,adv:120"` (steps: `what`, `flip:N`, `pick:ROW:N`, `group:N`, `all`, `picture`,
`dim`, `adv:MS`, `wait:MS`, `quit`). On Linux the display's scaling is set with `GPUI_X11_SCALE_FACTOR`.
