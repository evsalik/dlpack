//! Replacing a set of files as one step: afterwards either all of them are new or all are as they were. Everything
//! new is written beside its place first, under another name, then the files change places by renaming, which takes
//! moments. A list on the disk says how far it got, so a run that was cut off (no power, the program ended) is put
//! right at the next start: see `recover`.
use super::{digest, fsops, fsops::settle, journal};
use crate::ps;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

const NEW: &str = ".dlp_new";
const OLD: &str = ".dlp_old";

/// Writes a file's new content at the path it is given.
pub type Make<'a> = Box<dyn Fn(&Path, &mut dyn FnMut(u64)) -> Result<(), String> + 'a>;

pub enum Want<'a> {
    Gone,
    Bytes(Vec<u8>),
    /// A copy, and the SHA-256 it must have.
    Copy(PathBuf, String),
    Make(Make<'a>),
}

/// The name of the backup folder whose undo.json is about this run, and whether the run undoes it (else it makes it).
pub type Run<'a> = (&'a str, bool);

pub struct Change<'a> {
    pub path: PathBuf,
    pub want: Want<'a>,
}

/// Why it did not work. No `problems`: everything is as it was before.
#[derive(Debug)]
pub struct Broken {
    pub why: String,
    pub problems: Vec<String>,
}

fn beside(path: &Path, end: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(end);
    PathBuf::from(name)
}

/// Lies beside the backups while files are changing places. Each PC that shares the folder has its own.
fn list_in(root: &Path) -> PathBuf {
    root.join(match journal::this_pc().as_str() {
        "" => "unfinished.json".into(),
        pc => format!("unfinished {pc}.json"),
    })
}

/// The list under the name it has while it is written.
pub(super) fn half_written(root: &Path) -> PathBuf {
    beside(&list_in(root), NEW)
}

/// To know a file again. Reading a map of 1 GB would take too long: its length has to do. `known`: its SHA-256, when
/// it was just read.
fn mark(path: &Path, known: Option<String>) -> Option<String> {
    let long = fsops::length(path).ok().filter(|_| path.is_file())?;
    if long > 64 << 20 {
        return Some(format!("{long} bytes"));
    }
    known.or_else(|| journal::sha(path).ok()?)
}

fn delete(path: &Path) -> Result<(), String> {
    if path.is_file() {
        fsops::remove(path)?;
    }
    Ok(())
}

/// Renames within a folder, whatever the file's attributes are.
fn rename(from: &Path, to: &Path) -> Result<(), String> {
    fsops::step("move", from)?;
    std::fs::rename(from, to).map_err(|e| fsops::explain(from, e))
}

/// Written before the first new file is: should the run be cut off before the list of the change is there, `recover`
/// knows which files it made. An app that does not know this list takes it for a change that had not begun.
fn note_staging(root: &Path, changes: &[Change]) -> Result<(), String> {
    let files: Vec<_> = changes
        .iter()
        .filter(|c| !matches!(c.want, Want::Gone))
        .map(|c| json!({ "path": ps::show(&c.path) }))
        .collect();
    fsops::step("staging", root)?;
    write_list(root, &json!({ "staging": true, "files": files }))
}

fn write_list(root: &Path, note: &Value) -> Result<(), String> {
    let list = list_in(root);
    let temp = beside(&list, NEW);
    fsops::make_dir(root)?;
    std::fs::write(&temp, note.to_string()).map_err(|e| fsops::explain(&temp, e))?;
    settle(&temp)?;
    std::fs::rename(&temp, &list).map_err(|e| fsops::explain(&list, e))
}

/// The inner error: the list is there, but nobody knows whether it is on the disk already.
/// `marks`: of the new files that wait beside their places, while there are any.
fn note(
    root: &Path,
    done: bool,
    changes: &[Change],
    marks: &[Option<String>],
    run: Option<Run>,
) -> Result<Result<(), String>, String> {
    let files: Vec<Value> = changes
        .iter()
        .enumerate()
        .map(|(i, c)| {
            json!({
                "path": ps::show(&c.path), "old": c.path.is_file() || beside(&c.path, OLD).is_file(),
                "new": !matches!(c.want, Want::Gone), "mark": marks.get(i),
            })
        })
        .collect();
    let list = list_in(root);
    fsops::step("list", &list)?;
    write_list(
        root,
        &json!({ "done": done, "files": files, "backup": run.map(|r| r.0), "undoes": run.is_some_and(|r| r.1) }),
    )?;
    Ok(fsops::step("listed", &list).and_then(|()| settle(&list)))
}

fn stage(change: &Change, on: &mut dyn FnMut(u64)) -> Result<(), String> {
    let temp = beside(&change.path, NEW);
    if matches!(change.want, Want::Gone) {
        return Ok(());
    }
    if let Some(dir) = change.path.parent() {
        fsops::make_dir(dir)?;
    }
    delete(&temp)?;
    match &change.want {
        Want::Gone => {}
        Want::Bytes(bytes) => {
            fsops::step("write", &temp)?;
            std::fs::write(&temp, bytes).map_err(|e| fsops::explain(&temp, e))?;
        }
        Want::Copy(from, _) => {
            fsops::copy(from, &temp)?;
            // (the copy keeps the time and attributes)
            fsops::clear_read_only(&temp)?;
        }
        Want::Make(make) => make(&temp, on)?,
    }
    Ok(())
}

/// A copy is what it must be, and the new file is on the disk. The answer is its mark. `copy`: of which file it is
/// one, and the SHA-256 it must have.
fn check((temp, copy): &(PathBuf, Option<(&Path, &str)>)) -> Result<Option<String>, String> {
    let mut known = None;
    if let Some((from, sha)) = copy {
        let is = digest::hex(&digest::sha256(temp)?);
        if !is.eq_ignore_ascii_case(sha) {
            return Err(format!("{} is damaged.", from.display()));
        }
        known = Some(is);
    }
    if temp.is_file() {
        settle(temp)?;
    }
    Ok(mark(temp, known))
}

/// The new file is as write-protected as the one it is for.
fn protect(change: &Change) -> Result<(), String> {
    // players write-protect their video.txt: it stays so
    let like = if let Want::Copy(from, _) = &change.want {
        from
    } else {
        &change.path
    };
    if !matches!(change.want, Want::Gone) && fsops::read_only(like) {
        let temp = beside(&change.path, NEW);
        fsops::set_read_only(&temp, true).map_err(|e| fsops::explain(&temp, e))?;
    }
    Ok(())
}

/// Every file to the content that is wanted for it. `root` is the backup folder, where the list of an unfinished run
/// lies. `on` hears how many bytes of a `Make` are written.
/// `still` is asked right before the first file moves: an error stops it there, with nothing changed.
pub fn apply(
    root: &Path,
    changes: &[Change],
    on: &mut dyn FnMut(&Path, u64),
    still: &dyn Fn() -> Result<(), String>,
    run: Option<Run>,
) -> Result<(), Broken> {
    // of the files that have changed places, or were about to: whether nothing was there before
    let mut fresh = Vec::new();
    let result = (|| {
        note_staging(root, changes)?;
        for c in changes {
            // (also without one in its place: it would go at the end, as if this run had put it there)
            if c.path.parent().is_some_and(|d| d.ends_with("maps")) {
                keep_old_map(root, &c.path)?;
            }
            // left over from a run that `recover` could not finish: the file itself is still there
            if c.path.is_file() {
                delete(&beside(&c.path, OLD))?;
            }
            stage(c, &mut |n| on(&c.path, n))?;
        }
        let new: Vec<_> = changes
            .iter()
            .map(|c| match &c.want {
                Want::Copy(from, sha) => (beside(&c.path, NEW), Some((from.as_path(), sha.as_str()))),
                _ => (beside(&c.path, NEW), None),
            })
            .collect();
        let marks = super::by_side(&new, check)
            .into_iter()
            .collect::<Result<Vec<_>, _>>()?;
        for c in changes {
            protect(c)?;
        }
        note(root, false, changes, &marks, run)??;
        still()?;
        for c in changes {
            fresh.push(!c.path.is_file());
            if c.path.is_file() {
                rename(&c.path, &beside(&c.path, OLD))?;
            }
            if !matches!(c.want, Want::Gone) {
                rename(&beside(&c.path, NEW), &c.path)?;
            }
        }
        // the game can be on another disk than the list, which must not say more than is true there
        let moved: Vec<PathBuf> = changes
            .iter()
            .map(|c| match c.want {
                Want::Gone => beside(&c.path, OLD),
                _ => c.path.clone(),
            })
            .collect();
        fsops::settle_all(&moved)?;
        note(root, true, changes, &[], run)
    })();
    if let Err(why) = &result {
        let mut problems = Vec::new();
        for (i, c) in changes.iter().enumerate().rev() {
            let back = fresh.get(i).map_or(Ok(()), |fresh| put_back(&c.path, *fresh));
            if let Err(e) = back.and_then(|()| delete(&beside(&c.path, NEW))) {
                problems.push(e);
            }
        }
        // the list stays when something could not be put back: the next start tries again
        if problems.is_empty() {
            let _ = delete(&list_in(root));
        }
        return Err(Broken {
            why: why.clone(),
            problems,
        });
    }
    // every file has changed places and the list says so. If that is not surely on the disk, the old files wait for
    // `recover`
    if result.is_ok_and(|flushed| flushed.is_ok())
        && changes.iter().all(|c| delete(&beside(&c.path, OLD)).is_ok())
    {
        let _ = delete(&list_in(root));
    }
    Ok(())
}

/// The file as it was before it changed places. `fresh`: nothing was there before.
fn put_back(path: &Path, fresh: bool) -> Result<(), String> {
    let (old, new) = (beside(path, OLD), beside(path, NEW));
    if old.is_file() {
        delete(path)?;
        return rename(&old, path);
    }
    // the new file is in place once it has left its first name
    if fresh && !new.is_file() {
        return delete(path);
    }
    Ok(())
}

/// Is there one to finish?
pub fn unfinished(root: &Path) -> bool {
    list_in(root).is_file()
}

/// A map that waits, from a run that nobody finished. Maps are not copied before they change places, so it can be the
/// only one there is: it gets a name that nothing deletes.
pub(super) fn keep_old_map(root: &Path, path: &Path) -> Result<(), String> {
    let old = beside(path, OLD);
    if !old.is_file() {
        return Ok(());
    }
    let to = std::iter::once(".dlp_kept".to_string())
        .chain((2..).map(|n| format!(".dlp_kept {n}")))
        .map(|end| beside(path, &end))
        .find(|to| !to.exists())
        .unwrap_or_default();
    rename(&old, &to)?;
    let text = format!(
        "{} waited there from an earlier time. It is kept as {}.",
        old.display(),
        to.display()
    );
    super::cut::log(root, &text);
    Ok(())
}

/// The same file in a folder of `set_aside` already: it was held when it should have gone.
fn kept_already(root: &Path, path: &Path) -> Option<PathBuf> {
    let leaf = path.file_name()?.to_string_lossy().into_owned();
    let long = fsops::length(path).ok()?;
    std::fs::read_dir(root)
        .ok()?
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with("kept_"))
        .filter_map(|e| std::fs::read_dir(e.path()).ok())
        .flat_map(|dir| dir.flatten().map(|e| e.path()))
        .filter(|p| {
            p.file_name()
                .is_some_and(|n| n.to_string_lossy().ends_with(&leaf))
        })
        .filter(|p| fsops::length(p).is_ok_and(|l| l == long))
        .find(|p| super::backup::same_file(p, path).unwrap_or(false))
}

/// A file that somebody else has put here since goes to a folder of its own beside the backups. The answer is where.
pub(super) fn set_aside(root: &Path, path: &Path) -> Result<PathBuf, String> {
    if let Some(kept) = kept_already(root, path) {
        return delete(path).map(|()| kept);
    }
    let dir = root.join(format!("kept_{}", super::clock::stamp()));
    fsops::make_dir(&dir)?;
    let leaf = path.file_name().unwrap_or_default().to_string_lossy();
    let to = std::iter::once(leaf.to_string())
        .chain((2..).map(|n| format!("{n} {leaf}")))
        .map(|name| dir.join(name))
        .find(|to| !to.exists())
        .unwrap_or_default();
    fsops::copy(path, &to)?;
    settle(&to)?;
    if !super::backup::same_file(&to, path)? {
        return Err(format!(
            "The copy of {} is not the same as the file.",
            path.display()
        ));
    }
    delete(path).map(|()| to)
}

pub fn below(path: &Path, dir: &Path) -> bool {
    let (path, dir) = (ps::show(path).to_lowercase(), ps::show(dir).to_lowercase());
    path.strip_prefix(&dir)
        .is_some_and(|p| p.starts_with(['\\', '/']))
}

/// Finishes a run of `apply` that was cut off: back to how everything was, or, when all files had changed places
/// already, forward. True when there was one (one that had not moved anything yet is only cleared away: false). Never while an install or another run is under way. `game` is the game
/// folder, once it is known: when files are out of reach the list waits for them, unless the game is elsewhere now.
pub fn recover(root: &Path, game: Option<&Path>) -> Result<bool, String> {
    let list = list_in(root);
    let _ = delete(&beside(&list, NEW));
    if !list.is_file() {
        return Ok(false);
    }
    let damaged = || format!("{} can't be read.", list.display());
    let text = ps::read_text(&list).ok_or_else(damaged)?;
    let note: Value = serde_json::from_str(&text).map_err(|_| damaged())?;
    // cut off while the new files were being written: nothing had moved, they only have to go
    if ps::truthy(ps::prop(&note, "staging")) {
        let mut all = true;
        for f in ps::list(ps::prop(&note, "files")) {
            let path = PathBuf::from(ps::str_of(ps::prop(f, "path")));
            all &= delete(&beside(&path, NEW)).is_ok();
        }
        // (one that is held stays on the list, and nobody is kept from anything by it)
        if all {
            delete(&list)?;
        }
        return Ok(false);
    }
    let done = ps::truthy(ps::prop(&note, "done"));
    let files: Vec<(PathBuf, &Value)> = ps::list(ps::prop(&note, "files"))
        .into_iter()
        .map(|f| (PathBuf::from(ps::str_of(ps::prop(f, "path"))), f))
        .collect();
    let is = |f: &Value, key: &str| ps::truthy(ps::prop(f, key));
    let away = files
        .iter()
        .find(|(p, f)| !done && is(f, "old") && !p.parent().is_some_and(Path::is_dir));
    if let Some((path, _)) = away {
        match game.filter(|g| g.is_dir()) {
            None => return Err(format!("{} can't be reached.", path.display())),
            Some(game) if !files.iter().any(|(p, _)| below(p, game)) => {
                let to = beside(&list, &format!(" {}", super::clock::stamp()));
                std::fs::rename(&list, &to).map_err(|e| fsops::explain(&list, e))?;
                return Ok(false);
            }
            Some(_) => {}
        }
    }
    for (path, f) in files.iter().rev() {
        let (new, old) = (beside(path, NEW), beside(path, OLD));
        if !done && path.is_file() {
            let placed = is(f, "new") && !new.is_file();
            let ours = placed && mark(path, None).as_deref() == Some(&ps::str_of(ps::prop(f, "mark")));
            if old.is_file() && !ours {
                set_aside(root, path)?;
            }
            if old.is_file() || (ours && !is(f, "old")) {
                put_back(path, true)?;
            }
        } else if !done {
            put_back(path, false)?;
        }
        delete(&new)?;
        delete(&old)?;
    }
    // a removal that was taken back never happened, and an undo that was finished is done: neither can be undone
    let backup = ps::str_of(ps::prop(&note, "backup"));
    if ps::truthy(ps::prop(&note, "undoes")) == done && journal::is_backup(&backup) {
        let dir = root.join(backup);
        if dir.join(journal::UNDO).is_file() {
            journal::close(&dir)?;
        }
    }
    delete(&list)?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::install::hooks;
    use std::cell::Cell;
    use std::collections::BTreeMap;
    use std::rc::Rc;

    type Files = BTreeMap<PathBuf, Vec<u8>>;

    fn files(dir: &Path) -> Files {
        let mut out = Files::new();
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            if e.path().is_dir() {
                out.extend(files(&e.path()));
            } else {
                out.insert(e.path(), std::fs::read(e.path()).unwrap());
            }
        }
        out
    }

    /// Four files: one replaced, one deleted, one new, one made.
    struct Try {
        root: PathBuf,
    }

    impl Try {
        fn new(tag: &str) -> Try {
            let root = std::env::temp_dir().join(format!("dlp-swap-{}-{tag}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            for (name, text) in [
                ("game/a", "old a"),
                ("game/b", "old b"),
                ("game/d", "old d"),
                ("copy", "new a"),
            ] {
                let p = root.join(name);
                std::fs::create_dir_all(p.parent().unwrap()).unwrap();
                std::fs::write(p, text).unwrap();
            }
            Try { root }
        }
        fn game(&self) -> PathBuf {
            self.root.join("game")
        }
        fn changes(&self) -> Vec<Change<'static>> {
            let game = self.game();
            let sha = digest::hex(&digest::sha256(&self.root.join("copy")).unwrap());
            vec![
                Change {
                    path: game.join("a"),
                    want: Want::Copy(self.root.join("copy"), sha),
                },
                Change {
                    path: game.join("b"),
                    want: Want::Gone,
                },
                Change {
                    path: game.join("sub/c"),
                    want: Want::Bytes(b"new c".to_vec()),
                },
                Change {
                    path: game.join("d"),
                    want: Want::Make(Box::new(|to, _| {
                        std::fs::write(to, "new d").map_err(|e| e.to_string())
                    })),
                },
            ]
        }
        fn run(&self) -> Result<(), Broken> {
            apply(
                &self.root.join("backup"),
                &self.changes(),
                &mut |_, _| {},
                &|| Ok(()),
                None,
            )
        }
        fn after(&self) -> Files {
            [("a", "new a"), ("sub/c", "new c"), ("d", "new d")]
                .map(|(n, t)| (self.game().join(n), t.as_bytes().to_vec()))
                .into()
        }
    }

    impl Drop for Try {
        fn drop(&mut self) {
            hooks::clear();
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }

    /// Fails, or ends the program, at the step with this number. Gives the count of the steps there were.
    fn stop_at(n: usize, end: bool) -> Rc<Cell<usize>> {
        let steps = Rc::new(Cell::new(0));
        let count = steps.clone();
        hooks::set(move |what, path| {
            count.set(count.get() + 1);
            if count.get() != n {
                return Ok(());
            }
            assert!(!end, "the program ends");
            Err(format!("{what} {} failed", path.display()))
        });
        steps
    }

    #[test]
    fn all_files_change_and_nothing_else_is_left() {
        let t = Try::new("all");
        t.run().unwrap();
        assert_eq!(files(&t.game()), t.after());
        assert!(files(&t.root.join("backup")).is_empty());
    }

    #[test]
    fn a_failure_at_any_step_leaves_everything_as_it_was() {
        let mut failures = 0;
        for n in 1.. {
            let t = Try::new("fails");
            let before = files(&t.game());
            let steps = stop_at(n, false);
            let result = t.run();
            hooks::clear();
            if steps.get() < n {
                break;
            }
            match result {
                Err(broken) => {
                    failures += 1;
                    assert_eq!(broken.problems, Vec::<String>::new(), "step {n}: {}", broken.why);
                    assert_eq!(files(&t.game()), before, "step {n}: {}", broken.why);
                }
                // only tidying up was left
                Ok(()) => {
                    recover(&t.root.join("backup"), None).unwrap();
                    assert_eq!(files(&t.game()), t.after(), "step {n}");
                }
            }
            assert!(files(&t.root.join("backup")).is_empty(), "step {n}");
        }
        assert!(failures > 8, "{failures}");
    }

    /// A full disk or a held file: the writing itself fails, with a part of the new file already there.
    #[test]
    fn a_write_that_fails_half_way_leaves_no_new_file_and_no_list() {
        let t = Try::new("half");
        let before = files(&t.game());
        let mut changes = t.changes();
        // the last one, so that the others are all written already
        changes[3].want = Want::Make(Box::new(|to, _| {
            std::fs::write(to, "half").map_err(|e| e.to_string())?;
            Err("There is not enough space on the disk.".into())
        }));
        let broken = apply(&t.root.join("backup"), &changes, &mut |_, _| {}, &|| Ok(()), None).unwrap_err();
        assert_eq!(broken.problems, Vec::<String>::new(), "{}", broken.why);
        assert_eq!(files(&t.game()), before);
        assert!(files(&t.root.join("backup")).is_empty());
    }

    #[test]
    fn a_program_that_ends_at_any_step_is_put_right_at_the_next_start() {
        let (mut back, mut forward) = (0, 0);
        for n in 1.. {
            let t = Try::new("ends");
            let before = files(&t.game());
            let steps = stop_at(n, true);
            let run = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| t.run()));
            hooks::clear();
            if steps.get() < n {
                break;
            }
            assert!(run.is_err());
            // (also when it had only written beside the files so far: nothing of that stays)
            recover(&t.root.join("backup"), None).unwrap();
            let now = files(&t.game());
            if now == before {
                back += 1;
            } else {
                assert_eq!(now, t.after(), "step {n}");
                forward += 1;
            }
            // what was left over is no trouble for the next run
            t.run().unwrap();
            assert_eq!(files(&t.game()), t.after(), "step {n}");
        }
        assert!(back > 8 && forward > 1, "{back} {forward}");
    }

    #[test]
    fn the_list_waits_while_the_game_is_out_of_reach() {
        let t = Try::new("drive");
        let before = files(&t.game());
        cut_off(&t);
        let away = t.root.join("away");
        std::fs::rename(t.game(), &away).unwrap();
        assert!(
            recover(&t.root.join("backup"), None)
                .unwrap_err()
                .ends_with("can't be reached.")
        );
        std::fs::rename(&away, t.game()).unwrap();
        assert!(recover(&t.root.join("backup"), None).unwrap());
        assert_eq!(files(&t.game()), before);
    }

    /// Ends the program before the last of the four files changes places.
    fn cut_off(t: &Try) {
        hooks::set(|what, p| {
            assert!(what != "move" || !p.ends_with("d"), "the program ends");
            Ok(())
        });
        assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| t.run())).is_err());
        hooks::clear();
    }

    #[test]
    fn what_others_wrote_after_the_cut_off_is_kept() {
        let t = Try::new("others");
        let before = files(&t.game());
        cut_off(&t);
        for name in ["a", "b", "sub/c"] {
            std::fs::write(t.game().join(name), format!("Steam's {name}")).unwrap();
        }
        let root = t.root.join("backup");
        assert!(recover(&root, None).unwrap());
        let mut now = files(&t.game());
        // nothing was there before: it stays where it is
        assert_eq!(now.remove(&t.game().join("sub/c")).unwrap(), b"Steam's sub/c");
        assert_eq!(now, before);
        // each goes into a folder named after its second: the two can be in one or in two
        let mut kept: Vec<Vec<u8>> = files(&root).into_values().collect();
        kept.sort();
        assert_eq!(kept, [b"Steam's a", b"Steam's b"]);
    }

    #[test]
    fn a_game_that_has_moved_does_not_stop_the_app_for_good() {
        let t = Try::new("moved");
        cut_off(&t);
        let (root, moved) = (t.root.join("backup"), t.root.join("Games"));
        std::fs::rename(t.game(), &moved).unwrap();
        assert!(recover(&root, None).is_err() && recover(&root, Some(&t.game())).is_err());
        assert!(!recover(&root, Some(&moved)).unwrap());
        assert!(!unfinished(&root) && files(&root).len() == 1);
    }

    #[test]
    fn a_list_that_cannot_be_read_is_not_taken_for_none() {
        let t = Try::new("list");
        cut_off(&t);
        let (root, now) = (t.root.join("backup"), files(&t.game()));
        std::fs::write(list_in(&root), "{").unwrap();
        assert!(recover(&root, None).unwrap_err().ends_with("can't be read."));
        assert!(unfinished(&root) && files(&t.game()) == now);
    }

    #[test]
    fn the_list_and_putting_back_both_fail() {
        let t = Try::new("both");
        let before = files(&t.game());
        // the list says "done" but could not be flushed; then b, which was to go, cannot be put back
        let lists = Cell::new(0);
        hooks::set(move |what, p| {
            if what == "listed" {
                lists.set(lists.get() + 1);
            }
            if lists.get() == 2 && (what == "listed" || (what == "move" && p.ends_with("b.dlp_old"))) {
                return Err("no".into());
            }
            Ok(())
        });
        let result = t.run();
        hooks::clear();
        assert!(result.is_ok());
        assert!(recover(&t.root.join("backup"), None).unwrap());
        let now = files(&t.game());
        assert!(now == before || now == t.after(), "{:?}", now.keys());
    }

    #[test]
    fn a_map_that_waits_beside_one_in_its_place_is_kept() {
        let t = Try::new("waits");
        let map = t.game().join("maps/m.vpk");
        for (end, text) in [
            ("", "new map"),
            (OLD, "the only one"),
            (".dlp_kept", "an older one"),
        ] {
            std::fs::create_dir_all(map.parent().unwrap()).unwrap();
            std::fs::write(beside(&map, end), text).unwrap();
        }
        let gone = Change {
            path: map.clone(),
            want: Want::Gone,
        };
        apply(&t.root.join("backup"), &[gone], &mut |_, _| {}, &|| Ok(()), None).unwrap();
        let read = |end| std::fs::read(beside(&map, end)).unwrap();
        assert!(!map.exists() && !beside(&map, OLD).exists());
        assert_eq!(
            (read(".dlp_kept"), read(".dlp_kept 2")),
            (b"an older one".to_vec(), b"the only one".to_vec())
        );
    }

    #[test]
    fn a_damaged_copy_changes_nothing() {
        let t = Try::new("damaged");
        let before = files(&t.game());
        let changes = t.changes();
        std::fs::write(t.root.join("copy"), "NEW a").unwrap();
        let broken = apply(&t.root.join("backup"), &changes, &mut |_, _| {}, &|| Ok(()), None).unwrap_err();
        assert!(broken.why.ends_with("is damaged."), "{}", broken.why);
        assert_eq!(files(&t.game()), before);
    }

    /// Copies checked side by side: the first of the damaged ones is named, and a write-protected file stays so.
    #[test]
    fn many_copies_are_checked_and_each_keeps_its_place() {
        let t = Try::new("many");
        let from = |i: usize| t.root.join(format!("from {i}"));
        let changes: Vec<Change> = (0..12)
            .map(|i| {
                std::fs::write(from(i), format!("new {i}")).unwrap();
                let sha = digest::hex(&digest::sha256(&from(i)).unwrap());
                fsops::set_read_only(&from(i), i % 3 == 0).unwrap();
                Change {
                    path: t.game().join(format!("many {i}")),
                    want: Want::Copy(from(i), sha),
                }
            })
            .collect();
        let root = t.root.join("backup");
        let go = |still: &dyn Fn() -> Result<(), String>| apply(&root, &changes, &mut |_, _| {}, still, None);
        let before = files(&t.game());
        for i in [4, 7] {
            std::fs::write(from(i), "other").unwrap();
        }
        assert_eq!(
            go(&|| Ok(())).unwrap_err().why,
            format!("{} is damaged.", from(4).display())
        );
        assert_eq!(files(&t.game()), before);
        for i in [4, 7] {
            std::fs::write(from(i), format!("new {i}")).unwrap();
        }
        // when the first file is about to move, the list knows every new one by its hash
        go(&|| {
            let list: Value = serde_json::from_str(&ps::read_text(&list_in(&root)).unwrap()).unwrap();
            let listed = ps::list(ps::prop(&list, "files"));
            assert_eq!(listed.len(), changes.len());
            for (c, f) in changes.iter().zip(listed) {
                assert_eq!(ps::str_of(ps::prop(f, "path")), ps::show(&c.path));
                let sha = digest::hex(&digest::sha256(&beside(&c.path, NEW)).unwrap());
                assert_eq!(ps::str_of(ps::prop(f, "mark")), sha);
            }
            Ok(())
        })
        .unwrap();
        for (i, c) in changes.iter().enumerate() {
            assert_eq!(std::fs::read_to_string(&c.path).unwrap(), format!("new {i}"));
            assert_eq!(fsops::read_only(&c.path), i % 3 == 0);
        }
    }

    /// Ends the program while the new files are being written beside their places: before the list of the change.
    fn cut_while_writing(t: &Try) {
        hooks::set(|what, _| {
            assert!(what != "list", "the program ends");
            Ok(())
        });
        let cut = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| t.run()));
        hooks::clear();
        assert!(cut.is_err());
    }

    #[test]
    fn what_was_written_before_the_first_move_is_cleared_away_and_nothing_else() {
        let t = Try::new("staged");
        let before = files(&t.game());
        // somebody's own files with names like the app's
        let own = ["b.dlp_new", "a.dlp_new.txt", "e.dlp_new"].map(|n| t.game().join(n));
        for path in &own {
            std::fs::write(path, "mine").unwrap();
        }
        cut_while_writing(&t);
        assert!(unfinished(&t.root.join("backup")));
        // nothing had moved: there is no run to finish
        assert!(!recover(&t.root.join("backup"), None).unwrap());
        assert!(!recover(&t.root.join("backup"), None).unwrap());
        assert!(!unfinished(&t.root.join("backup")));
        let mut now = files(&t.game());
        for path in &own {
            assert_eq!(now.remove(path).as_deref(), Some(&b"mine"[..]), "{path:?}");
        }
        assert_eq!(now, before);
    }
}
