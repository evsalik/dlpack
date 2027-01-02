//! The engine's calls that answer quickly, one after the other.
use super::leave::Busy;
use super::{Ask, Desk, News, Post, pictures};
use crate::Engine;
use dlpack_model::flow::{Act, Cleaned, Folder};
use dlpack_model::{Action, Effect};
use dlpack_shell::trouble;
use std::path::PathBuf;
use std::sync::Arc;

/// Reads the own mods' names on the thread this runs on.
pub(super) fn read_own_names(engine: &Engine, post: &Post) {
    if let Ok(names) = engine.own_names()
        && !names.is_empty()
    {
        post.action(Action::OwnNames(names));
    }
}

impl Desk {
    /// Reads the own mods' files after everything that was asked for before: never beside an install.
    pub(super) fn read_names(&self) {
        self.queue(|engine, post| read_own_names(engine, post));
    }

    /// Has `work` done after everything that was asked for before.
    pub(super) fn queue(&self, work: impl FnOnce(&Arc<Engine>, &Post) + Send + 'static) {
        let (engine, post) = (self.engine.clone(), self.post.clone());
        self.line.push(move || work(&engine, &post));
    }

    /// The same for what changes the game: until it is done the window stays open. `work` gives the answer.
    pub(super) fn queue_change(&self, work: impl FnOnce(&Engine, &Post) -> Act + Send + 'static) {
        let busy = Busy::new(&self.changes);
        self.queue(move |engine, post| {
            engine.hold_pictures(true);
            let done = work(engine, post);
            engine.hold_pictures(false);
            // whoever hears of it may close the window
            drop(busy);
            post.act(done);
            // an install may have moved own mods to other numbers
            read_own_names(engine, post);
            let (engine, post) = (engine.clone(), post.clone());
            std::thread::spawn(move || pictures::fetch(&engine, &post));
        });
    }

    pub(super) fn answer(&self, effect: Effect) {
        match effect {
            Effect::Seen => self.queue(|engine, _| engine.seen()),
            Effect::KeepName { file, text } => self.queue(move |engine, post| {
                if let Ok(names) = engine.keep_name(&file, &text) {
                    post.action(Action::OwnNames(names));
                }
            }),
            Effect::Open(place) => self.queue(move |engine, _| {
                let _ = engine.open(place);
            }),
            Effect::GoingBack { look } => self.queue(move |engine, post| {
                let back = engine.going_back().ok().flatten().map(Box::new);
                post.act(Act::Back { look, back });
            }),
            Effect::ChooseFolder => self.queue(|engine, post| match engine.game() {
                // while something is written to the game it stays where it is, and without a pack there is no
                // folder yet
                Ok(Some(from)) if !engine.changing() => post.send(News::Ask(Ask::PickFolder(from))),
                Ok(_) => post.act(Act::Folder(Folder::None)),
                Err(why) => post.act(Act::Folder(Folder::Wrong(trouble::in_words(&why)))),
            }),
            Effect::Clean(names) => self.queue_change(move |engine, _| {
                let cleaned = engine.clean_backups(&names);
                Act::Cleaned(cleaned.unwrap_or_else(|why| Cleaned {
                    left: names.len(),
                    why,
                    ..Cleaned::default()
                }))
            }),
            Effect::Screens => self.queue(|_, post| {
                post.act(Act::Screens(dlpack_shell::screens::screens()));
            }),
            Effect::SteamCheck => self.queue(|engine, post| {
                post.act(Act::SteamChecked(engine.steam_check().err().unwrap_or_default()));
            }),
            Effect::SetStartMenu(on) => self.queue(move |engine, post| {
                let state = engine.set_start_menu(on);
                let refused = state.is_err();
                let state = state.unwrap_or_default();
                post.act(Act::StartMenu { state, refused });
            }),
            Effect::Details { what, said } => self.queue(move |engine, post| match engine.details(&said) {
                Ok(text) => post.send(News::Ask(Ask::Copy { what, text })),
                Err(_) => post.act(Act::Copied { what, ok: false }),
            }),
            _ => {}
        }
    }

    /// Answers [`Ask::PickFolder`]: what the player chose in Windows' own window, None for nothing.
    pub fn picked(&mut self, folder: Option<PathBuf>) {
        let Some(folder) = folder else {
            return self.apply(Action::Flow(Act::Folder(Folder::None)));
        };
        self.queue(move |engine, post| {
            let setup = engine.choose_folder(&folder).and_then(|()| engine.setup());
            post.act(Act::Folder(match setup {
                Ok(Some(setup)) => Folder::Read(Box::new(setup)),
                Ok(None) => Folder::None,
                Err(why) => Folder::Wrong(trouble::in_words(&why)),
            }));
        });
    }
}
