# The panels with settings

Map, Graphics, Network, Sound and keys, Mods and Your mods, drawn with the kit (`../kit`) from the model's
`RowsPanel` (`app/model`). No logic is in here: which rows there are, what they say and what a click does is
decided in the model. The looks are those of the 1.3.x page.

`cargo run --example panels -- --panel graphics` opens one panel in a window of its own, on the made-up PC of
the model's tests. Its clicks go to a real model, so everything in it works. `examples/panels.rs` lists what
else it takes; `--pictures` gives its rows an eye and made-up pictures.

## How a window uses it

```rust
let drawn = dlpack_settings::panel(view.rows.as_ref()?, send.clone(), window, cx);
// drawn.element is 560 px of the design wide and drawn.height high

// after an action the model can ask for the keyboard: Effect::FocusRow, Effect::FocusSize
dlpack_settings::focus(&effect, window, cx);

// Escape, before anything else in the window hears it: true if it shut a picture. With a drawer open it
// takes nothing: the model shuts the drawer and asks for the focus on its row (Effect::FocusRow)
dlpack_settings::escape(rows, &send, window, cx);

// the pictures under the rows: once, and then first in every drawing
Album::install(cx, source);
Album::of(cx).unwrap().frame(window, cx);
```

`send` is `Rc<dyn Fn(Action, &mut Window, &mut App)>`. The height runs from the panel's top edge to the
window's foot, with the 14 px above the first row and the foot line. The grey behind the panel is the window's.
The height changes at once when rows come or go, and picture by picture while "What they do" or the picture of
a setting opens. When one picture shuts because another opens, the height stays the same.
`Drawn::peek` says where the row with the open picture will be once it is open, so that a window too low for the
panel can bring both into sight while the picture opens.

## Where what is

| File | What |
|---|---|
| `lib.rs` | A panel put together: what is above the rows, the rows, the foot line. `focus` |
| `row.rs` | What all rows have in common: id, notes, hint, how a new row drops in |
| `switch.rs`, `choice.rs`, `slide.rs`, `size.rs`, `words.rs` | One file for each kind of row: a switch; words to choose from; the voices and the field of view; the two boxes under "Custom" and why a number was refused; links, headings and notes |
| `tune.rs` | The drawer under a row with a proven stretch of numbers: the slider, its labels and box, the light row and drawer share, opened by a key the knob has the keyboard |
| `mods.rs` | The Mods panel: the bar with the kinds of mod, half rows side by side, "What they do" |
| `picture.rs` | The eye behind a name, the picture it opens under the row, what is read for it and when |
| `foot.rs`, `fit.rs` | The foot line and its room; names too long for their row |
| `whole_names.rs` | Tests: no row with an eye has its name cut, measured with the kit's fonts |

A new row of the model needs nothing here as long as it is one of these kinds.

## What is not as on the page

- A row whose choices have a small gain ("+2.1% FPS") was 43 px high there, because of how a browser stacks
  text of two sizes. Here every such row is 42 px, as the others.
- What is selected in a box has a grey light, not the browser's blue.
- A name too long for its row ends in an ellipsis, and the foot line says the whole. There it ran over several
  lines.

## Pictures

A row with `RowView::eye` has an eye behind its name; half rows never do. The model says which row is open and
what is left and right. Pictures come from `../pictures`: they are read when the pointer or the keyboard comes to
an eye, held while their row is open or shuts, and let go of then. A picture that is still being read leaves its
side dark and fades in. A picture shuts without a jump also when its row is hidden or its eye goes.
