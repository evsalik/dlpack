//! Replacing a set of files as one step: afterwards either all of them are new or all are as they were. Everything
//! new is written beside its place first, under another name, then the files change places by renaming, which takes
//! moments. A list on the disk says how far it got, so a run that was cut off (no power, the program ended) is put
//! right at the next start: see `recover`.
use super::{digest, fsops};
use crate::ps;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

/// Lies beside the backups while files are changing places.
const LIST: &str = "unfinished.json";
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

/// On the disk, not only in its memory: a list or a file that is lost with the power would be no help.
fn settle(path: &Path) -> Result<(), String> {
    std::fs::File::options()
        .write(true)
        .open(path)
        .and_then(|f| f.sync_all())
        .map_err(|e| fsops::explain(path, e))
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

fn note(root: &Path, done: bool, changes: &[Change]) -> Result<(), String> {
    let files: Vec<Value> = changes
        .iter()
        .map(|c| json!({ "path": ps::show(&c.path), "new": !matches!(c.want, Want::Gone), "old": c.path.is_file() || beside(&c.path, OLD).is_file() }))
        .collect();
    let list = root.join(LIST);
    let temp = beside(&list, NEW);
    fsops::make_dir(root)?;
    fsops::step("list", &list)?;
    std::fs::write(&temp, json!({ "done": done, "files": files }).to_string())
        .map_err(|e| fsops::explain(&temp, e))?;
    settle(&temp)?;
    std::fs::rename(&temp, &list).map_err(|e| fsops::explain(&list, e))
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
        Want::Copy(from, sha) => {
            fsops::copy(from, &temp)?;
            // the copy keeps the time and attributes; a read-only one can't be settled
            fsops::clear_read_only(&temp)?;
            if !digest::hex(&digest::sha256(&temp)?).eq_ignore_ascii_case(sha) {
                return Err(format!("{} is damaged.", from.display()));
            }
        }
        Want::Make(make) => make(&temp, on)?,
    }
    settle(&temp)?;
    // players write-protect their video.txt: it stays so
    let like = if let Want::Copy(from, _) = &change.want {
        from
    } else {
        &change.path
    };
    if fsops::read_only(like) {
        fsops::set_read_only(&temp, true).map_err(|e| fsops::explain(&temp, e))?;
    }
    Ok(())
}

/// Every file to the content that is wanted for it. `root` is the backup folder, where the list of an unfinished run
/// lies. `on` hears how many bytes of a `Make` are written.
pub fn apply(root: &Path, changes: &[Change], on: &mut dyn FnMut(&Path, u64)) -> Result<(), Broken> {
    // of the files that have changed places, or were about to: whether nothing was there before
    let mut fresh = Vec::new();
    let result = (|| {
        for c in changes {
            // left over from a run that `recover` could not finish: the file itself is still there
            if c.path.is_file() {
                delete(&beside(&c.path, OLD))?;
            }
            stage(c, &mut |n| on(&c.path, n))?;
        }
        note(root, false, changes)?;
        for c in changes {
            fresh.push(!c.path.is_file());
            if c.path.is_file() {
                rename(&c.path, &beside(&c.path, OLD))?;
            }
            if !matches!(c.want, Want::Gone) {
                rename(&beside(&c.path, NEW), &c.path)?;
            }
        }
        note(root, true, changes)
    })();
    if let Err(why) = result {
        let mut problems = Vec::new();
        for (i, c) in changes.iter().enumerate().rev() {
            let back = fresh.get(i).map_or(Ok(()), |fresh| put_back(&c.path, *fresh));
            if let Err(e) = back.and_then(|()| delete(&beside(&c.path, NEW))) {
                problems.push(e);
            }
        }
        // the list stays when something could not be put back: the next start tries again
        if problems.is_empty() {
            let _ = delete(&root.join(LIST));
        }
        return Err(Broken { why, problems });
    }
    if changes.iter().all(|c| delete(&beside(&c.path, OLD)).is_ok()) {
        let _ = delete(&root.join(LIST));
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
    root.join(LIST).is_file()
}

/// Finishes a run of `apply` that was cut off: back to how everything was, or, when all files had changed places
/// already, forward. True when there was one. Never while an install or another run is under way.
pub fn recover(root: &Path) -> Result<bool, String> {
    let list = root.join(LIST);
    let _ = delete(&beside(&list, NEW));
    let Some(text) = ps::read_text(&list) else {
        return Ok(false);
    };
    let note: Value = serde_json::from_str(&text).unwrap_or_default();
    let done = ps::truthy(ps::prop(&note, "done"));
    let files = ps::list(ps::prop(&note, "files"));
    // a game on a drive that is not there now: the list waits for it
    for f in files.iter().filter(|f| ps::truthy(ps::prop(f, "old"))) {
        let path = PathBuf::from(ps::str_of(ps::prop(f, "path")));
        if !path.parent().is_some_and(Path::is_dir) {
            return Err(format!("{} can't be reached.", path.display()));
        }
    }
    for f in files.into_iter().rev() {
        let path = PathBuf::from(ps::str_of(ps::prop(f, "path")));
        let is = |key: &str| ps::truthy(ps::prop(f, key));
        if !done {
            put_back(&path, is("new") && !is("old"))?;
        }
        delete(&beside(&path, NEW))?;
        delete(&beside(&path, OLD))?;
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
            apply(&self.root.join("backup"), &self.changes(), &mut |_, _| {})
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
                    recover(&t.root.join("backup")).unwrap();
                    assert_eq!(files(&t.game()), t.after(), "step {n}");
                }
            }
            assert!(files(&t.root.join("backup")).is_empty(), "step {n}");
        }
        assert!(failures > 8, "{failures}");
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
            let finished = recover(&t.root.join("backup")).unwrap();
            let mut now = files(&t.game());
            if !finished {
                // it had only written beside the files so far
                now.retain(|p, _| !ps::show(p).ends_with(NEW));
            }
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
        hooks::set(|what, p| {
            assert!(what != "move" || !p.ends_with("d"), "the program ends");
            Ok(())
        });
        assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| t.run())).is_err());
        hooks::clear();
        let away = t.root.join("away");
        std::fs::rename(t.game(), &away).unwrap();
        assert!(
            recover(&t.root.join("backup"))
                .unwrap_err()
                .ends_with("can't be reached.")
        );
        std::fs::rename(&away, t.game()).unwrap();
        assert!(recover(&t.root.join("backup")).unwrap());
        assert_eq!(files(&t.game()), before);
    }

    #[test]
    fn a_damaged_copy_changes_nothing() {
        let t = Try::new("damaged");
        let before = files(&t.game());
        let changes = t.changes();
        std::fs::write(t.root.join("copy"), "NEW a").unwrap();
        let broken = apply(&t.root.join("backup"), &changes, &mut |_, _| {}).unwrap_err();
        assert!(broken.why.ends_with("is damaged."), "{}", broken.why);
        assert_eq!(files(&t.game()), before);
    }
}
