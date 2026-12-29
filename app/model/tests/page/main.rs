//! What the window shows and what a click does, checked without a window. These are the checks that ran against the
//! page in a browser until 1.3.x, one file here per set there; each test names the part of the set it comes from.
//! Boxes, colours and movement are not in here, they need a window.
//!
//! `cargo test -p dlpack-model --test page`, one set: `... --test page advice::`.
//! A test that waits for a part of the model is ignored with the reason; `-- --include-ignored` runs those, too.
//! "after parity": the page had it wrong and the window is to do better, once it does everything else like the page.
//! Their names start with after_parity_, so `-- --include-ignored --skip after_parity` leaves them out.

mod page;
mod pc;

mod advice;
mod e2e;
mod e2e_errors;
mod e2e_gain;
mod e2e_joined;
mod e2e_packs;
mod e2e_settings;
mod e2e_share;
mod e2e_wait;
mod errors;
mod extras;
mod finished;
mod foot;
mod gain;
mod goback;
mod joined;
mod main_set;
mod movement;
mod progress;
mod renamed;
mod render_scale;
mod share;
mod share_code;
mod small;
mod spacing;
mod startmenu;
mod states;
mod steady;
mod switches;
mod tabs;
mod three;
mod updates;
mod wait;
