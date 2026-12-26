//! Every screen of the window, one line each.

mod flows;
mod lists;
mod settings;
mod standin;

use std::collections::BTreeMap;

use dlpack_engine::Ask;
use dlpack_kit::gpui::{App, Window};
use dlpack_model::View;
use dlpack_model::view::Panel;
use dlpack_settings::Peek;

use crate::screen::{Coming, Drawn, Screen, Send};

/// The screens by their place in the window.
pub struct Screens {
    head: Box<dyn Screen>,
    panels: BTreeMap<Panel, Box<dyn Screen>>,
    /// Draws a panel nobody has built yet.
    missing: Box<dyn Screen>,
}

impl Screens {
    /// **A new screen is one line here.** A panel that has no line is drawn by the stand-in.
    pub fn all(_cx: &mut App) -> Screens {
        // the head, then the panels: `screens.panel(Panel::Mods, mods::Mods);`
        let mut screens = Screens::new(flows::Head::default());
        for panel in Panel::TABS {
            screens.panel(panel, settings::Settings::default());
        }
        screens.panel(Panel::Done, flows::Panel::default());
        screens.panel(Panel::Ask, flows::Panel::default());
        screens.panel(Panel::Went, flows::Panel::default());
        screens.panel(Panel::Intro, flows::Intro::default());
        let lists = lists::Lists::default();
        screens.panel(Panel::Full, lists.clone());
        screens.panel(Panel::Plan, lists.clone());
        screens.panel(Panel::Paste, lists.clone());
        screens.panel(Panel::Changes, lists.clone());
        screens.panel(Panel::News, lists.clone());
        screens.panel(Panel::About, lists);
        screens
    }

    pub fn new(head: impl Screen) -> Screens {
        Screens {
            head: Box::new(head),
            panels: BTreeMap::new(),
            missing: Box::new(standin::Panel::default()),
        }
    }

    /// The screen that draws this panel. One screen may draw several panels: give it a line for each.
    pub fn panel(&mut self, panel: Panel, screen: impl Screen) {
        self.panels.insert(panel, Box::new(screen));
    }

    pub fn draw_head(&mut self, view: &View, send: &Send, window: &mut Window, cx: &mut App) -> Drawn {
        self.head.draw(view, send, window, cx)
    }

    pub fn draw_panel(
        &mut self,
        panel: Panel,
        view: &View,
        coming: Coming,
        send: &Send,
        window: &mut Window,
        cx: &mut App,
    ) -> Drawn {
        let screen = self.panels.get_mut(&panel).unwrap_or(&mut self.missing);
        screen.coming(coming);
        screen.draw(view, send, window, cx)
    }

    /// The setting whose picture was open in this panel when it was drawn.
    pub fn peek(&self, panel: Panel) -> Option<Peek> {
        self.panels.get(&panel).and_then(|screen| screen.peek())
    }

    /// Escape goes to the open panel. True when it shut something there.
    pub fn escape(&mut self, view: &View, send: &Send, window: &mut Window, cx: &mut App) -> bool {
        let panel = open_panel(view).and_then(|panel| self.panels.get_mut(&panel));
        panel.is_some_and(|screen| screen.escape(view, send, window, cx))
    }

    /// True when a screen took it.
    pub fn ask(&mut self, ask: &Ask, window: &mut Window, cx: &mut App) -> bool {
        let screens = std::iter::once(&mut self.head).chain(self.panels.values_mut());
        // every screen hears it, also after one has taken it: a cue may be for several
        screens.fold(false, |took, screen| screen.ask(ask, window, cx) | took)
    }
}

/// The panel that is open in this view, if any.
pub fn open_panel(view: &View) -> Option<Panel> {
    let rows = view.rows.as_ref().map(|rows| rows.panel);
    let text = view.main.panel.as_ref().map(|text| text.panel);
    // the introduction stands where no other panel does
    let intro = view.intro.as_ref().map(|_| Panel::Intro);
    rows.or(text).or(intro)
}
