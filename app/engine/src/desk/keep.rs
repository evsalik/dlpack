//! Picks that are not in the game yet are kept for the next start: a moment after the last change, so that a slider
//! writes once. Closing, installing and another folder don't wait for that moment.
use super::Desk;
use serde_json::{Map, Value};

/// So long is it quiet before the picks are written, ms.
const QUIET: u64 = 400;

pub(super) struct Unkept {
    pub at: u64,
    /// None: there are none any more, the file goes.
    picks: Option<Value>,
}

impl Desk {
    pub(super) fn keep(&mut self, mut picks: Option<Value>) {
        // an own mod is known by its name here, and another one may have that name next time
        let own = picks
            .as_ref()
            .and_then(|p| p.get("skins"))
            .and_then(Value::as_object);
        let files = own.map(|own| {
            let named = self.model.pack.skins.iter().filter(|k| own.contains_key(&k.name));
            named
                .map(|k| (k.name.clone(), Value::from(k.file.as_str())))
                .collect::<Map<_, _>>()
        });
        if let (Some(Value::Object(picks)), Some(files)) = (&mut picks, files) {
            picks.insert("files".into(), files.into());
        }
        let at = self.now() + QUIET;
        self.unkept = Some(Unkept { at, picks });
    }

    /// Writes what is not written yet, before anything that is asked for from now on.
    pub(super) fn flush(&mut self) {
        let Some(Unkept { picks, .. }) = self.unkept.take() else {
            return;
        };
        let engine = self.engine.clone();
        self.line.push(move || {
            let _ = engine.keep_picks(picks.as_ref());
        });
    }
}
