//! Which pictures are held: those the last drawing asked for, and nothing else.

use std::collections::HashMap;
use std::sync::Arc;

use gpui::RenderImage;

use crate::Pixels;

/// A picture that was asked for, as it stands now.
#[derive(Clone, PartialEq, Eq)]
pub enum Shown {
    /// It is being read. The window is drawn anew when it is there.
    Coming,
    Here(Arc<RenderImage>),
    /// There is none, or it could not be read.
    None,
}

impl std::fmt::Debug for Shown {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Shown::Coming => f.write_str("Coming"),
            Shown::Here(picture) => write!(f, "Here({:?})", picture.id),
            Shown::None => f.write_str("None"),
        }
    }
}

/// `T` is the work that reads a picture: let go of, it stops.
struct Page<T> {
    asked: bool,
    /// For which pixels it was read, or for which it was found that there is none.
    here: Option<(Pixels, Option<Arc<RenderImage>>)>,
    coming: Option<(Pixels, T)>,
}

type Name = (String, String);

/// The pictures by row and choice.
pub struct Book<T> {
    pages: HashMap<Name, Page<T>>,
    /// Taken out, but perhaps still on the screen while something fades over it.
    leaving: Vec<Arc<RenderImage>>,
}

impl<T> Default for Book<T> {
    fn default() -> Self {
        Self {
            pages: HashMap::new(),
            leaving: Vec::new(),
        }
    }
}

impl<T> Book<T> {
    /// The picture of a choice. `read` starts the reading if that is needed. While it is read anew
    /// for another size the one there is stays.
    pub fn ask(&mut self, row: &str, choice: &str, size: Pixels, read: impl FnOnce() -> T) -> Shown {
        let page = self
            .pages
            .entry((row.into(), choice.into()))
            .or_insert_with(|| Page {
                asked: true,
                here: None,
                coming: None,
            });
        page.asked = true;
        let fits = page.here.as_ref().is_some_and(|(is, _)| *is == size);
        if fits {
            page.coming = None;
        } else if page.coming.as_ref().is_none_or(|(is, _)| *is != size) {
            page.coming = Some((size, read()));
        }
        match &page.here {
            Some((_, Some(picture))) => Shown::Here(picture.clone()),
            Some((_, None)) if fits => Shown::None,
            _ => Shown::Coming,
        }
    }

    /// It has been read. True if somebody still waits for it.
    pub fn came(&mut self, row: &str, choice: &str, size: Pixels, picture: Option<Arc<RenderImage>>) -> bool {
        let page = self.pages.get_mut(&(row.into(), choice.into()));
        let waits = |page: &&mut Page<T>| page.coming.as_ref().is_some_and(|(is, _)| *is == size);
        let Some(page) = page.filter(waits) else {
            return false;
        };
        page.coming = None;
        if let Some((_, Some(old))) = page.here.replace((size, picture)) {
            self.leaving.push(old);
        }
        true
    }

    /// Before each drawing: what the last one did not ask for goes. Returns the pictures nobody
    /// holds any more, to be taken off the graphics card.
    pub fn turn(&mut self) -> Vec<Arc<RenderImage>> {
        let leaving = &mut self.leaving;
        self.pages.retain(|_, page| {
            let stays = std::mem::take(&mut page.asked);
            if !stays && let Some((_, Some(picture))) = page.here.take() {
                leaving.push(picture);
            }
            stays
        });
        self.leaving
            .extract_if(.., |picture| Arc::strong_count(picture) == 1)
            .collect()
    }

    /// Whether there are any pictures at all.
    pub fn is_empty(&self) -> bool {
        self.pages.is_empty() && self.leaving.is_empty()
    }

    /// Whether the next [`Book::turn`] has something to let go of.
    pub fn untidy(&self) -> bool {
        !self.leaving.is_empty() || self.pages.values().any(|page| !page.asked)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    const SMALL: Pixels = (504, 284);
    const LARGE: Pixels = (756, 425);

    fn shot() -> Arc<RenderImage> {
        let frame = gpui::ImageFrame::from_bgra(1, 1, vec![0; 4], Default::default()).unwrap();
        Arc::new(RenderImage::from_frames([frame]))
    }

    #[test]
    fn a_picture_is_read_once() {
        let mut book = Book::<()>::default();
        let reads = Cell::new(0);
        let ask = |book: &mut Book<()>| {
            book.turn();
            book.ask("light", "sol", SMALL, || reads.set(reads.get() + 1))
        };
        assert_eq!(ask(&mut book), Shown::Coming);
        assert_eq!(ask(&mut book), Shown::Coming);
        let picture = shot();
        assert!(book.came("light", "sol", SMALL, Some(picture.clone())));
        assert_eq!(ask(&mut book), Shown::Here(picture));
        assert_eq!(reads.get(), 1);
    }

    #[test]
    fn a_missing_one_is_not_looked_for_at_every_drawing() {
        let mut book = Book::<()>::default();
        book.ask("light", "sol", SMALL, || ());
        assert!(book.came("light", "sol", SMALL, None));
        book.turn();
        assert_eq!(book.ask("light", "sol", SMALL, || panic!()), Shown::None);
        // but when its row is opened again
        book.turn();
        book.turn();
        assert_eq!(book.ask("light", "sol", SMALL, || ()), Shown::Coming);
    }

    #[test]
    fn what_is_not_drawn_any_more_goes_once_it_has_faded() {
        let mut book = Book::<()>::default();
        book.ask("light", "sol", SMALL, || ());
        book.came("light", "sol", SMALL, Some(shot()));
        let Shown::Here(on_screen) = book.ask("light", "sol", SMALL, || panic!()) else {
            panic!()
        };
        assert!(!book.untidy() && book.turn().is_empty());
        // not asked for, but something fades over it
        assert!(book.untidy() && book.turn().is_empty());
        assert!(book.untidy());
        let id = on_screen.id;
        drop(on_screen);
        let gone = book.turn();
        assert!(gone.len() == 1 && gone[0].id == id);
        assert!(book.is_empty() && !book.untidy());
    }

    #[test]
    fn reading_stops_when_nobody_waits() {
        let work = Arc::new(());
        let mut book = Book::default();
        book.ask("light", "sol", SMALL, || work.clone());
        book.turn();
        assert_eq!(Arc::strong_count(&work), 2);
        book.turn();
        assert_eq!(Arc::strong_count(&work), 1);
        assert!(!book.came("light", "sol", SMALL, Some(shot())));
    }

    #[test]
    fn on_another_screen_the_old_one_stays_until_the_new_one_is_there() {
        let mut book = Book::<()>::default();
        let (small, large) = (shot(), shot());
        book.ask("light", "sol", SMALL, || ());
        book.came("light", "sol", SMALL, Some(small.clone()));
        assert_eq!(book.ask("light", "sol", LARGE, || ()), Shown::Here(small.clone()));
        // one for a size that nobody wants any more
        assert!(!book.came("light", "sol", (1, 1), Some(shot())));
        assert!(book.came("light", "sol", LARGE, Some(large.clone())));
        assert_eq!(book.ask("light", "sol", LARGE, || panic!()), Shown::Here(large));
        drop(small);
        assert_eq!(book.turn().len(), 1);
    }
}
