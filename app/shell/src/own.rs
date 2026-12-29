//! What the player's own mods are called. The name shown is the first of: what the player typed, what GameBanana
//! calls the file (the saved list of modnames.rs), what the mod file says of itself, a description made from its file
//! list. It is only shown: the picks know a mod by the name the
//! page gave it (`Skin::name`), and no name found here goes into a key.
//!
//! own-mods.json, beside last-picks.json, keeps the typed names by the CRC32 and size of the whole mod file, so a
//! name stays with its mod when an install moves it to another number. `seen` saves reading a file twice.
use crate::modnames::ModNames;
use crate::own_words;
use crate::setup::Session;
use dlpack_core::addons::{Slot, SlotKind};
use dlpack_core::context::Context;
use dlpack_core::ps::eq_ci;
use dlpack_core::{own, vpk};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

const FILE: &str = "own-mods.json";
/// An `addoninfo.txt` longer than this is not one.
const INFO_LIMIT: usize = 64 * 1024;
/// The longest name the player can give.
const TYPED: usize = 60;

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
struct Seen {
    size: u64,
    /// When it was last written, ms.
    time: u64,
    crc: String,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
#[serde(default)]
struct Kept {
    schema: u64,
    /// "<crc>-<size>" -> name.
    typed: BTreeMap<String, String>,
    /// "pakNN_dir.vpk" -> what was read of it.
    seen: BTreeMap<String, Seen>,
}

/// How a mod is shown.
#[derive(Serialize, Debug, Clone, PartialEq, Default)]
pub struct Shown {
    pub title: String,
    /// The line under the name.
    pub about: String,
    /// "typed", "list", "inside" or "none".
    pub source: &'static str,
}

/// A mod of the player's own and how it is shown now.
#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Named {
    /// The name the picks know it by.
    pub key: String,
    #[serde(flatten)]
    pub shown: Shown,
}

fn load(dir: Option<&Path>) -> Kept {
    let read = || serde_json::from_slice::<Kept>(&std::fs::read(dir?.join(FILE)).ok()?).ok();
    read().filter(|k| k.schema == 1).unwrap_or(Kept {
        schema: 1,
        ..Kept::default()
    })
}

fn save(dir: &Path, kept: &Kept) {
    let Ok(text) = serde_json::to_vec(kept) else {
        return;
    };
    let new = dir.join(format!("{FILE}.new"));
    let _ = std::fs::create_dir_all(dir);
    if std::fs::write(&new, text).is_ok() {
        let _ = std::fs::rename(&new, dir.join(FILE));
    }
}

/// The `_dir.vpk` of a slot.
fn dir_file(slot: &Slot) -> Option<PathBuf> {
    slot.files
        .iter()
        .rfind(|f| f.name.to_ascii_lowercase().ends_with("_dir.vpk"))
        .map(|f| f.path.clone())
}

/// Size and time of writing, ms.
fn stamp(file: &Path) -> Option<(u64, u64)> {
    let meta = file.metadata().ok()?;
    let time = meta.modified().ok()?.duration_since(UNIX_EPOCH).ok()?;
    Some((meta.len(), time.as_millis() as u64))
}

/// The CRC32 of a whole file, read in pieces.
fn crc(file: &Path) -> Option<String> {
    let mut f = std::fs::File::open(file).ok()?;
    let mut sum = crc32fast::Hasher::new();
    let mut piece = vec![0u8; 1 << 20];
    loop {
        match f.read(&mut piece) {
            Ok(0) => return Some(format!("{:08x}", sum.finalize())),
            Ok(n) => sum.update(&piece[..n]),
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(_) => return None,
        }
    }
}

impl Kept {
    /// The CRC32 of a file that has not been written since it was read. A file an install has moved to another
    /// number keeps its size and time.
    fn known(&self, name: &str, stamp: (u64, u64)) -> Option<&str> {
        let same = |s: &&Seen| (s.size, s.time) == stamp;
        self.seen
            .get(name)
            .filter(same)
            .or_else(|| self.seen.values().find(same))
            .map(|s| s.crc.as_str())
    }

    /// The CRC32 and size of a slot's file, if it has been read.
    fn sum_of(&self, slot: &Slot) -> Option<(&str, u64)> {
        let stamp = stamp(&dir_file(slot)?)?;
        Some((self.known(&slot.name, stamp)?, stamp.0))
    }

    fn typed_for(&self, slot: &Slot) -> Option<&str> {
        let (crc, size) = self.sum_of(slot)?;
        self.typed.get(&format!("{crc}-{size}")).map(String::as_str)
    }
}

fn pak(slot: &Slot) -> &str {
    slot.name.trim_end_matches("_dir.vpk")
}

/// "{first}, {pak}", or the number alone.
fn line(first: &str, slot: &Slot) -> String {
    if first.is_empty() {
        pak(slot).to_string()
    } else {
        format!("{first}, {}", pak(slot))
    }
}

/// How a mod is shown when the player has typed nothing. `listed`: what the list of names calls it.
fn found(slot: &Slot, listed: Option<&str>) -> Shown {
    let described = own::describe(slot.paths.keys().filter(|_| slot.readable));
    if let Some(title) = listed {
        return Shown {
            title: title.to_string(),
            about: line(&format!("From GameBanana. {}", described.kinds), slot),
            source: "list",
        };
    }
    let about = dir_file(slot)
        .and_then(|f| vpk::read_entry(&f, "addoninfo.txt", INFO_LIMIT).ok().flatten())
        .map(|bytes| own::about(&bytes))
        .unwrap_or_default();
    let several = if about.merged { "Several mods in one. " } else { "" };
    if !about.title.is_empty() {
        let kinds = &described.kinds;
        let said = if about.author.is_empty() {
            kinds.clone()
        } else {
            format!("By {}. {kinds}", about.author)
        };
        return Shown {
            title: about.title,
            about: format!("{several}{}", line(&said, slot)),
            source: "inside",
        };
    }
    let said = if !slot.readable || described.hero {
        described.does.clone()
    } else if described.does.is_empty() {
        "No name in the file".to_string()
    } else {
        format!("{}. No name in the file", described.does)
    };
    Shown {
        title: described.title,
        about: format!("{several}{}", line(&said, slot)),
        source: "none",
    }
}

/// How a mod is shown, with what the player typed for it.
pub(crate) fn shown(slot: &Slot, typed: Option<&str>, listed: Option<&str>) -> Shown {
    match typed {
        Some(title) => {
            let described = own::describe(slot.paths.keys().filter(|_| slot.readable));
            Shown {
                title: title.to_string(),
                about: line(&described.does, slot),
                source: "typed",
            }
        }
        None => found(slot, listed),
    }
}

/// Whether it changes the HUD.
pub(crate) fn hud(slot: &Slot) -> bool {
    own::describe(slot.paths.keys()).hud
}

fn foreign(ctx: &Context) -> impl Iterator<Item = &Slot> {
    ctx.scan.slots.iter().filter(|s| s.kind == SlotKind::Foreign)
}

impl Session {
    /// How every own mod is shown, from what is known already.
    pub(crate) fn own_shown(&self, ctx: &Context) -> Vec<(String, Shown)> {
        let kept = load(self.kept_in().as_deref());
        let listed = self.listed(ctx, &kept);
        foreign(ctx)
            .map(|slot| {
                let title = listed.get(&slot.name).map(String::as_str);
                (slot.name.clone(), shown(slot, kept.typed_for(slot), title))
            })
            .collect()
    }

    /// What the saved list of names calls the own mods that have been read, by "pakNN_dir.vpk". The list is only
    /// opened when there is such a mod.
    fn listed(&self, ctx: &Context, kept: &Kept) -> BTreeMap<String, String> {
        let sums: Vec<(&str, &str)> = foreign(ctx)
            .filter_map(|slot| Some((slot.name.as_str(), kept.sum_of(slot)?.0)))
            .collect();
        let Some(store) = crate::store(self.options.sandbox.as_deref()) else {
            return BTreeMap::new();
        };
        let wanted: BTreeSet<String> = sums.iter().map(|(_, crc)| crc.to_string()).collect();
        let titles = ModNames::new(&store).find(&wanted);
        sums.iter()
            .filter_map(|(name, crc)| Some((name.to_string(), titles.get(*crc)?.clone())))
            .collect()
    }

    /// Reads the own mods that have not been read, and says how each one is shown. Takes a while for big files:
    /// not for the start of the window.
    pub fn own_names(&self) -> Vec<Named> {
        let Some(ctx) = &self.ctx else { return Vec::new() };
        let dir = self.kept_in();
        let mut kept = load(dir.as_deref());
        let before = kept.clone();
        let mut seen = BTreeMap::new();
        for slot in foreign(ctx) {
            let Some(file) = dir_file(slot) else { continue };
            let Some(now) = stamp(&file) else { continue };
            let sum = match kept.seen.get(&slot.name).filter(|s| (s.size, s.time) == now) {
                Some(s) => Some(s.crc.clone()),
                None => crc(&file),
            };
            if let Some(crc) = sum {
                let (size, time) = now;
                seen.insert(slot.name.clone(), Seen { size, time, crc });
            }
        }
        kept.seen = seen;
        if let Some(dir) = &dir
            && kept != before
        {
            save(dir, &kept);
        }
        self.named(ctx, &kept)
    }

    fn named(&self, ctx: &Context, kept: &Kept) -> Vec<Named> {
        let names = crate::setup::skins(ctx);
        let listed = self.listed(ctx, kept);
        foreign(ctx)
            .filter_map(|slot| {
                let (_, skin) = names.iter().find(|(file, _)| eq_ci(file, &slot.name))?;
                Some(Named {
                    key: skin.name.clone(),
                    shown: own_words::shown(shown(
                        slot,
                        kept.typed_for(slot),
                        listed.get(&slot.name).map(String::as_str),
                    )),
                })
            })
            .collect()
    }

    /// Keeps the name the player typed for the mod `pakNN`. An empty one, or the one that was found, takes the
    /// typed name away.
    pub fn keep_name(&self, file: &str, text: &str) -> Vec<Named> {
        let names = self.own_names();
        let (Some(ctx), Some(dir)) = (&self.ctx, self.kept_in()) else {
            return names;
        };
        let mut kept = load(Some(&dir));
        let Some(slot) = foreign(ctx).find(|s| eq_ci(pak(s), file)) else {
            return names;
        };
        let Some(seen) = kept.seen.get(&slot.name) else {
            return names;
        };
        let key = format!("{}-{}", seen.crc, seen.size);
        let text = own::clean(text, TYPED);
        let listed = self.listed(ctx, &kept);
        let title = listed.get(&slot.name).map(String::as_str);
        let found = found(slot, title);
        // as the library has it or as the window says it
        if text.is_empty() || text == found.title || text == own_words::shown(found).title {
            kept.typed.remove(&key);
        } else {
            kept.typed.insert(key, text);
        }
        save(&dir, &kept);
        self.named(ctx, &kept)
    }

    /// "Remove everything": what was read goes, the typed names stay, as the player's mods do.
    pub(crate) fn forget_seen(&self) {
        let Some(dir) = self.kept_in() else { return };
        let mut kept = load(Some(&dir));
        if !kept.seen.is_empty() {
            kept.seen.clear();
            save(&dir, &kept);
        }
    }
}
