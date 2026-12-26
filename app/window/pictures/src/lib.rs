//! The pictures of the settings on their way to the screen: read and shrunk away from the window's
//! own thread, held only while they are drawn.
//!
//! ```text
//! Album::install(cx, source)                      once; `source` reads the WebP of a row and a choice
//! album.frame(window, cx)                         first thing in every drawing
//! album.picture("light", "sol", size, window, cx) in every drawing that shows it, or soon will
//! ```

mod book;
mod decode;
mod shrink;

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use gpui::{App, Global, Task, Window};

use book::Book;
pub use book::Shown;
pub use decode::decode;

/// Width and height in pixels of the screen.
pub type Pixels = (u32, u32);

/// Reads the WebP of a row and a choice. It is called on another thread.
pub type Source = Arc<dyn Fn(&str, &str) -> Option<Vec<u8>> + Send + Sync>;

/// The pictures that are on the screen or about to be. One for the program.
#[derive(Clone)]
pub struct Album {
    source: Source,
    book: Rc<RefCell<Book<Task<()>>>>,
}

impl Global for Album {}

impl Album {
    pub fn install(cx: &mut App, source: Source) {
        cx.set_global(Album {
            source,
            book: Rc::default(),
        });
    }

    /// The album of this program, if it has one.
    pub fn of(cx: &App) -> Option<Album> {
        cx.try_global::<Album>().cloned()
    }

    /// First in every drawing: lets go of the pictures the last one did not ask for, here and on the
    /// graphics card.
    pub fn frame(&self, window: &mut Window, cx: &mut App) {
        let gone = self.book.borrow_mut().turn();
        for picture in gone {
            cx.drop_image(picture, Some(window));
        }
        if self.book.borrow().is_empty() {
            return;
        }
        // the last picture of a row that has shut is let go of even if nothing else is drawn anew
        let book = self.book.clone();
        window.on_next_frame(move |window, _| {
            if book.borrow().untidy() {
                window.refresh();
            }
        });
    }

    /// The picture of a choice in `size`, the pixels of its place on the screen. Asking for one that
    /// is not shown yet has it ready in time.
    pub fn picture(&self, row: &str, choice: &str, size: Pixels, window: &Window, cx: &App) -> Shown {
        self.book.borrow_mut().ask(row, choice, size, || {
            let (source, book) = (self.source.clone(), self.book.clone());
            let (row, choice) = (row.to_string(), choice.to_string());
            let reading = cx.background_executor().spawn({
                let (row, choice) = (row.clone(), choice.clone());
                async move { decode(&source(&row, &choice)?, size) }
            });
            window.spawn(cx, async move |cx| {
                let picture = reading.await;
                let _ = cx.update(|window, _| {
                    if book.borrow_mut().came(&row, &choice, size, picture) {
                        window.refresh();
                    }
                });
            })
        })
    }
}
