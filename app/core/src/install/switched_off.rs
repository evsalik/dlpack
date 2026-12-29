//! The player's own mods that an install switched off because they start so (`addons::starts_off`): the install notes
//! them, and "Remove everything" brings them back from its backup. One that the player switched off stays off.
use super::journal::{self, Journal, UNDO};
use super::swap::{Change, Want};
use crate::addons::{self, SlotKind};
use crate::context::Context;
use crate::env::Env;
use crate::model::ModEntry;
use crate::plan::Plan;
use crate::ps::{self, eq_ci, pj};
use serde_json::Value;
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

pub const OFF_BACK: &str = "The mods the install had switched off are back.";
pub const OFF_MOVED: &str = "One of them is under another number now: its own was taken.";
pub const OFF_LOST: &str =
    "A mod the install had switched off could not come back: its backup copy is missing or changed.";

/// The files that the install of `plan` switches off because their mods start so.
pub(super) fn by(ctx: &Context, plan: &Plan) -> Vec<PathBuf> {
    let starts_off = |name: &str| {
        ctx.scan
            .slots
            .iter()
            .any(|s| s.name == name && addons::starts_off(s, !ctx.first_install))
    };
    plan.addons
        .foreign
        .iter()
        .filter(|m| !m.keep && starts_off(&m.name))
        .flat_map(|m| m.files.iter().map(|f| f.path.clone()))
        .collect()
}

/// What comes back at a removal.
#[derive(Default)]
pub(super) struct Off {
    pub files: Vec<Change<'static>>,
    /// How many mods.
    pub mods: usize,
    pub moved: bool,
    pub lost: bool,
}

/// One file of a mod: where it was, its copy and the copy's SHA-256.
struct Kept {
    was: PathBuf,
    copy: PathBuf,
    sha: String,
}

fn leaf(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// What the note of a first install by an app that did not note it says was switched off: the mods in its backup that
/// were the player's own and start so.
fn unnoted(ctx: &Context, manifest: &Value, env: &Env, dir: &Path) -> Vec<String> {
    let addons_dir = pj(dir, "game\\citadel\\addons");
    let scan = addons::scan_addons(&addons_dir, manifest, &env.pack_dir, &ctx.pack_paths).unwrap_or_default();
    scan.slots
        .into_iter()
        .filter(|s| s.kind == SlotKind::Foreign && addons::starts_off(s, false))
        .flat_map(|s| s.files.into_iter().map(|f| f.name))
        .collect()
}

/// The mods that the installs since the pack came into the game switched off, one list of files for each.
fn noted(ctx: &Context, manifest: &Value, env: &Env) -> Vec<Vec<Kept>> {
    let root = &env.backup_root;
    let Some(from) = journal::before_pack(root, &ctx.game_path) else {
        return Vec::new();
    };
    let game = ps::show(&ctx.game_path);
    let mut out = Vec::new();
    for dir in journal::folders(root)
        .into_iter()
        .map(|n| root.join(n))
        .skip_while(|d| *d != from)
    {
        // (one that was undone has put its files back)
        let Some(note) = Journal::read(&dir, UNDO).filter(|j| j.what == "install" && eq_ci(&j.game, &game))
        else {
            continue;
        };
        let off: Vec<String> = match &note.off {
            Some(off) => off.iter().map(|p| leaf(p)).collect(),
            None if note.first => unnoted(ctx, manifest, env, &dir),
            None => Vec::new(),
        };
        let mut mods: BTreeMap<i32, Vec<Kept>> = BTreeMap::new();
        for f in &note.files {
            let name = leaf(&f.path);
            if !off.iter().any(|n| eq_ci(n, &name)) || f.path.parent() != Some(&ctx.addons_dir) {
                continue;
            }
            if let Some((copy, sha)) = &f.was {
                mods.entry(addons::slot_number(&name)).or_default().push(Kept {
                    was: f.path.clone(),
                    copy: pj(&dir, copy),
                    sha: sha.clone(),
                });
            }
        }
        out.extend(mods.into_values());
    }
    out
}

/// What a removal that keeps the player's own mods puts back. `ctx` must be fresh.
pub(super) fn find(ctx: &Context, manifest: &Value, env: &Env) -> Off {
    let mut out = Off::default();
    let mods = noted(ctx, manifest, env);
    if mods.is_empty() {
        return out;
    }
    let pack_slots: HashSet<i32> = ModEntry::all(manifest)
        .iter()
        .map(|m| addons::slot_number(&m.file))
        .collect();
    // what stays in the folder: the player's own mods, and leftover parts on numbers the pack does not use
    let stays: Vec<_> = ctx
        .scan
        .slots
        .iter()
        .filter(|s| match s.kind {
            SlotKind::Pack => false,
            SlotKind::Parts => !pack_slots.contains(&s.slot),
            SlotKind::Foreign => true,
        })
        .collect();
    let mut taken: HashSet<i32> = stays.iter().map(|s| s.slot).collect();
    let there: Vec<&Path> = stays
        .iter()
        .flat_map(|s| s.files.iter().map(|f| f.path.as_path()))
        .collect();
    let mut have: HashSet<String> = journal::shas(&there)
        .into_iter()
        .filter_map(|sha| sha.ok().flatten())
        .collect();
    for files in mods {
        // the player has put it there again, or an earlier install had switched off the same
        if files.iter().all(|f| have.contains(&f.sha)) {
            continue;
        }
        // all of a mod's files or none
        let copies: Vec<&Path> = files.iter().map(|f| f.copy.as_path()).collect();
        let whole = journal::shas(&copies)
            .into_iter()
            .zip(&files)
            .all(|(now, f)| now.is_ok_and(|now| now.as_ref() == Some(&f.sha)));
        if !whole {
            out.lost = true;
            continue;
        }
        let slot = addons::slot_number(&leaf(&files[0].was));
        let new = if taken.contains(&slot) {
            addons::free_slot(slot, &pack_slots, &taken)
        } else {
            Some(slot)
        };
        let Some(new) = new else {
            out.lost = true;
            continue;
        };
        taken.insert(new);
        out.moved |= new != slot;
        out.mods += 1;
        for f in files {
            let path = if new == slot {
                f.was
            } else {
                ctx.addons_dir.join(addons::slot_file_name(new, &leaf(&f.was)))
            };
            have.insert(f.sha.clone());
            out.files.push(Change {
                path,
                want: Want::Copy(f.copy, f.sha),
            });
        }
    }
    out
}
