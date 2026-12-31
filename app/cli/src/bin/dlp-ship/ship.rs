//! Publishing through a pull request: main takes nothing else. The change is made on a branch ship/... in a folder
//! of its own, so the dlpack folder stays on main, with every hand edit, until GitHub has merged it.
//!
//! A pull request is never closed from here. Its branch is named after what is changed (ship/orbs, ship/configs),
//! so the next run for the same thing finds it and pushes to it. Every push holds main as it is plus this change,
//! which keeps the version numbers right however many tries it takes.
use crate::edit;
use crate::git::Git;
use crate::index::{self, Index};
use crate::previews::{self, Looks};
use crate::publish::{self, Change, Job};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum State {
    Open,
    Merged,
    Closed,
}

pub struct Pr {
    pub number: u64,
    pub url: String,
    pub state: State,
}

pub struct Status {
    pub state: State,
    /// main has moved on: the branch must take it in first.
    pub behind: bool,
    /// The name and address of a check that failed.
    pub failed: Option<(String, String)>,
    /// The commit all this is about.
    pub head: String,
}

/// GitHub, as far as publishing needs it.
pub trait Hub {
    /// Whether it can be used at all, before anything is changed.
    fn ready(&self) -> Result<(), String>;
    /// The newest pull request from `branch`.
    fn find(&self, branch: &str) -> Result<Option<Pr>, String>;
    fn create(&self, branch: &str, title: &str, body: &str) -> Result<(), String>;
    /// Merge it once the checks pass, as long as `head` is still its newest commit.
    fn auto_merge(&self, number: u64, head: &str) -> Result<(), String>;
    fn status(&self, number: u64) -> Result<Status, String>;
    /// Between two looks.
    fn pause(&self);
    /// How many looks before giving up.
    fn patience(&self) -> u32 {
        LOOKS
    }
}

/// How many looks before giving up: 30 minutes, at 5 seconds apart.
pub const LOOKS: u32 = 360;

pub enum What<'a> {
    /// The job and its notes, tidied.
    Change(&'a Job, &'a [String]),
    /// New lists, with this --min-app and --looks.
    Reindex(Option<&'a str>, Option<Looks>),
    /// New setting pictures, or rows of them taken off.
    Pictures(&'a previews::Set),
}

impl What<'_> {
    fn noun(&self) -> &'static str {
        match self {
            What::Change(job, _) if !matches!(job.change, Change::Config) => "The mod",
            _ => "The change",
        }
    }

    fn min_app(&self) -> Option<&str> {
        match self {
            What::Change(job, _) => job.min_app.as_deref(),
            What::Reindex(min_app, _) => *min_app,
            What::Pictures(_) => None,
        }
    }
}

/// A file under pack/ changed by hand: None when it was deleted.
struct Edit {
    path: String,
    bytes: Option<Vec<u8>>,
}

fn edits(git: &Git) -> Result<Vec<Edit>, String> {
    let changed = git.run(&["diff", "--name-only", "--no-renames", "-z", "HEAD", "--", "pack"])?;
    let new = git.run(&["ls-files", "--others", "--exclude-standard", "-z", "--", "pack"])?;
    Ok(changed
        .split('\0')
        .chain(new.split('\0'))
        .filter(|p| !p.is_empty())
        .map(|p| Edit {
            path: p.to_string(),
            bytes: std::fs::read(git.repo.join(p)).ok(),
        })
        .collect())
}

fn short(name: &str) -> String {
    edit::slug(name).chars().take(30).collect()
}

/// A few letters of the exact name, for two that shorten to one ("Red dot", "Red-dot").
fn exact(name: &str) -> String {
    let sha = Sha256::digest(name.trim().to_lowercase());
    sha.iter().take(3).map(|b| format!("{b:02x}")).collect()
}

/// What is being changed, as the branch's name, and a mark of exactly what was given for it. The same command gives
/// the same mark.
fn branch_of(git: &Git, what: &What, edits: &[Edit]) -> Result<(String, String), String> {
    let mut parts: Vec<Vec<u8>> = vec![what.min_app().unwrap_or_default().into()];
    let mut add = |part: &[u8]| parts.push(part.to_vec());
    let file = |f: &Path| std::fs::read(f).map_err(|e| format!("{}: {e}", f.display()));
    let slug = match what {
        What::Reindex(_, looks) => {
            add(format!("{looks:?}").as_bytes());
            add(git.run(&["rev-parse", "origin/main:pack"])?.as_bytes());
            "index".to_string()
        }
        What::Pictures(set) => {
            add(&previews::mark(git, set)?);
            let name = set.name();
            format!("previews-{}-{}", short(&name), exact(&name))
        }
        What::Change(job, notes) => {
            add(format!("{:?}", job.looks).as_bytes());
            notes.iter().for_each(|n| add(n.as_bytes()));
            let fps = &job.fps;
            for figure in [&fps.average, &fps.low, &fps.source, &fps.build] {
                add(figure.as_deref().unwrap_or("\0").as_bytes());
            }
            match &job.change {
                Change::Mod {
                    which,
                    file: f,
                    variant,
                } => {
                    let text = git.bytes(&["show", "origin/main:pack/manifest.json"])?;
                    let manifest: Value =
                        serde_json::from_slice(text.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&text))
                            .map_err(|e| format!("manifest.json: {e}"))?;
                    let at = edit::find(&manifest, which)?;
                    let name = edit::mods(&manifest)?[at]["name"].as_str().unwrap_or_default();
                    add(name.as_bytes());
                    add(&file(f)?);
                    let pak = edit::mods(&manifest)?[at]["file"].as_str().unwrap_or_default();
                    let mut slug = format!("{}-{}", pak.trim_end_matches("_dir.vpk"), short(name));
                    if let Some((id, names)) = variant {
                        for part in [
                            Some(id),
                            names.label.as_ref(),
                            names.tip.as_ref(),
                            names.base_label.as_ref(),
                        ] {
                            add(part.map_or("\0", |p| p.as_str()).as_bytes());
                        }
                        slug = format!("{slug}-{}", short(id));
                    }
                    slug
                }
                Change::New { new, file: f } => {
                    for part in [&new.name, &new.category, &new.short] {
                        add(part.as_bytes());
                    }
                    add(new.tab.as_deref().unwrap_or("\0").as_bytes());
                    add(&file(f)?);
                    format!("new-{}-{}", short(&new.name), exact(&new.name))
                }
                Change::Config => {
                    add(format!("{:?}", job.bump).as_bytes());
                    for e in edits {
                        add(e.path.as_bytes());
                        add(e.bytes.as_deref().unwrap_or(b"\0deleted"));
                    }
                    "configs".to_string()
                }
            }
        }
    };
    let mut sha = Sha256::new();
    for part in parts {
        sha.update((part.len() as u64).to_le_bytes());
        sha.update(part);
    }
    let mark: String = sha.finalize().iter().map(|b| format!("{b:02x}")).collect();
    Ok((format!("ship/{slug}"), mark))
}

/// A second working folder on a branch of its own, gone again when dropped.
struct Work<'a> {
    home: &'a Git,
    git: Git,
    dir: PathBuf,
}

impl<'a> Work<'a> {
    fn new(home: &'a Git, branch: &str, from: &str) -> Result<Work<'a>, String> {
        static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("dlp-ship-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        home.run(&["worktree", "prune"])?;
        let path = dir.to_string_lossy().into_owned();
        home.run(&[
            "worktree",
            "add",
            "-q",
            "--force",
            "--no-track",
            "-B",
            branch,
            &path,
            from,
        ])?;
        Ok(Work {
            git: home.at(&dir),
            home,
            dir,
        })
    }

    fn head(&self) -> Result<String, String> {
        self.git.run(&["rev-parse", "HEAD"])
    }
}

impl Drop for Work<'_> {
    fn drop(&mut self) {
        let path = self.dir.to_string_lossy().into_owned();
        if !self.home.yes(&["worktree", "remove", "--force", &path]) {
            let _ = std::fs::remove_dir_all(&self.dir);
            let _ = self.home.run(&["worktree", "prune"]);
        }
    }
}

/// The folder is on main, or goes back to it from a branch of dlp-ship's.
fn on_main(git: &Git) -> Result<(), String> {
    let branch = git.run(&["rev-parse", "--abbrev-ref", "HEAD"])?;
    if branch.starts_with("ship/") {
        git.run(&["switch", "-q", "main"])?;
    }
    Ok(())
}

/// main as GitHub has it: the branch is made from it, so anything only this folder has would not be published.
fn sync(git: &Git) -> Result<(), String> {
    publish::up_to_date(git)?;
    if git.run(&["rev-list", "--count", "origin/main..HEAD"])? != "0" {
        return Err(
            "This folder has commits that GitHub does not have. main only takes pull requests: move \
                    them to a branch of their own, or undo them, then try again."
                .into(),
        );
    }
    Ok(())
}

/// What this PC noted of a pull request it has not seen merged.
struct Note {
    /// The mark of the change it pushed.
    change: String,
    /// The commit it pushed.
    pushed: String,
}

fn note_of(git: &Git, branch: &str) -> Result<PathBuf, String> {
    let dir = git.run(&["rev-parse", "--absolute-git-dir"])?;
    Ok(Path::new(&dir).join(format!("dlp-ship-pending-{}", branch.replace('/', "-"))))
}

fn read_note(git: &Git, branch: &str) -> Option<Note> {
    let text = std::fs::read_to_string(note_of(git, branch).ok()?).ok()?;
    let (change, pushed) = text.split_once('\n')?;
    Some(Note {
        change: change.into(),
        pushed: pushed.trim().into(),
    })
}

fn write_note(git: &Git, branch: &str, note: &Note) -> Result<(), String> {
    std::fs::write(
        note_of(git, branch)?,
        format!("{}\n{}\n", note.change, note.pushed),
    )
    .map_err(|e| e.to_string())
}

/// What dlp-ship writes, and nothing else does.
const OURS: [&str; 4] = ["pack", index::NAME, previews::DIR, previews::NAME];

/// Whether someone else has changed the pack or the setting pictures on the branch since this PC pushed `pushed`.
fn changed_on_github(git: &Git, branch: &str, note: Option<&Note>) -> bool {
    let theirs = format!("origin/{branch}");
    let made = ["pack", previews::DIR, previews::NAME];
    note.is_some_and(|n| !git.yes(&[&["diff", "--quiet", &n.pushed, &theirs, "--"][..], &made].concat()))
}

fn forget(git: &Git, branch: &str) {
    if let Ok(note) = note_of(git, branch) {
        let _ = std::fs::remove_file(note);
    }
    git.yes(&["branch", "-q", "-D", branch]);
}

/// Whether GitHub merged what one of these commits holds. It says "merged" just as well of a pull request that
/// someone merged before a push had reached it. `head` is the commit pull request `number` was merged at.
fn merged_with(git: &Git, number: u64, ours: &[String], head: &str) -> Result<bool, String> {
    if ours.iter().any(|c| c == head) {
        return Ok(true);
    }
    // squashed on GitHub, main holds none of the branch's commits. The one the pull request was merged at still
    // does, if somebody only added to the branch there
    let pull = format!("refs/pull/{number}/head");
    git.run(&["fetch", "-q", "origin", "main", &pull])?;
    Ok(ours.iter().any(|c| {
        ["origin/main", head]
            .iter()
            .any(|at| git.yes(&["merge-base", "--is-ancestor", c, at]))
            // "Update with rebase" on GitHub gives the same change a new commit
            || git
                .run(&["cherry", head, c, &format!("{c}^")])
                .is_ok_and(|said| said.starts_with('-'))
    }))
}

/// GitHub has merged it: the folder is brought up to date.
fn landed(git: &Git, what: &What, branch: &str, edits: &[Edit]) -> Result<Index, String> {
    git.run(&["fetch", "-q", "origin", "main"])?;
    // the hand edits that were published make way for the same files from GitHub; newer edits stay
    for e in edits {
        if std::fs::read(git.repo.join(&e.path)).ok() != e.bytes {
            continue;
        }
        if git.yes(&["cat-file", "-e", &format!("HEAD:{}", e.path)]) {
            git.run(&["checkout", "-q", "HEAD", "--", &e.path])?;
        } else {
            git.run(&["rm", "-q", "--cached", "--ignore-unmatch", "--", &e.path])?;
            let _ = std::fs::remove_file(git.repo.join(&e.path));
        }
    }
    let index = index::parse(&git.bytes(&["show", &format!("origin/main:{}", index::NAME)])?)?;
    println!("\nGitHub merged it. {} is live.", what.noun());
    if let Err(e) = publish::up_to_date(git) {
        println!("This folder could not be brought up to date ({e}). Run: git pull");
    }
    // GitHub may have deleted its copy of the branch already
    git.yes(&["push", "-q", "origin", "--delete", branch]);
    forget(git, branch);
    Ok(index)
}

/// Brings the branch of an open pull request up to date with main, as GitHub asks before it merges: the change is
/// made again on main as it is now, so it gets the number after main's. Gives the branch's new commit.
fn catch_up(wait: &Waiting) -> Result<Option<String>, Stop> {
    let Waiting {
        git,
        hub,
        what,
        edits,
        branch,
        number,
        ..
    } = *wait;
    git.run(&["fetch", "-q", "origin", "main", branch])
        .map_err(Stop::Later)?;
    let theirs = format!("origin/{branch}");
    if git.yes(&["merge-base", "--is-ancestor", "origin/main", &theirs]) {
        return Ok(None); // GitHub's answer was from before the last push
    }
    let note = read_note(git, branch);
    if changed_on_github(git, branch, note.as_ref()) {
        return Err(Stop::Stuck(
            "main has moved on, and the pack or its pictures were also changed on GitHub in this pull request. \
             Bring it up to date there."
                .into(),
        ));
    }
    let (_, change) = branch_of(git, what, edits).map_err(Stop::Stuck)?;
    if note.is_some_and(|n| n.change != change) {
        return Err(Stop::Stuck(match what {
            What::Pictures(_) => {
                "main has moved on, and the pack now has other files than the ones these pictures show. Look at \
                 them in the game, take them again if they differ, then run dlp-ship again."
            }
            _ => "main has moved on, and the file you gave has changed since. Run dlp-ship again with it.",
        }
        .into()));
    }
    println!("  main has moved on: making the change again on top of it.");
    let pushed = push(git, what, edits, branch, &theirs).map_err(Stop::Stuck)?;
    write_note(
        git,
        branch,
        &Note {
            change,
            pushed: pushed.head.clone(),
        },
    )
    .map_err(Stop::Later)?;
    hub.auto_merge(number, &pushed.head).map_err(Stop::Later)?;
    Ok(Some(pushed.head))
}

enum Stop {
    /// Still open when the time was up.
    TimeUp,
    /// It will not be merged as it is: it stays open for the fix.
    Stuck(String),
    /// Someone closed it.
    Closed,
    /// Someone merged it before what was pushed had reached it.
    Without,
    /// Did not work this time, and may the next.
    Later(String),
}

/// An open pull request that is being waited for.
#[derive(Clone, Copy)]
struct Waiting<'a> {
    git: &'a Git,
    hub: &'a dyn Hub,
    what: &'a What<'a>,
    edits: &'a [Edit],
    branch: &'a str,
    number: u64,
    /// The commits that carry this change: GitHub must have merged one of them.
    ours: &'a [String],
    /// The commit a push has just replaced: GitHub may still answer about it for a moment.
    before: Option<&'a str>,
}

fn wait(at: &Waiting) -> Result<(), Stop> {
    println!(
        "Waiting for GitHub's checks. A change to the pack takes a few minutes, a change to the app up to 10."
    );
    let mut ours = at.ours.to_vec();
    let mut before = at.before.map(str::to_string);
    for look in 1..=at.hub.patience() {
        at.hub.pause();
        match at.hub.status(at.number) {
            Err(e) => println!("  GitHub did not answer: {e}"),
            Ok(s) if s.state == State::Merged => match merged_with(at.git, at.number, &ours, &s.head) {
                Ok(true) => return Ok(()),
                Ok(false) => return Err(Stop::Without),
                Err(e) => println!("  {e}"),
            },
            Ok(s) if s.state == State::Closed => return Err(Stop::Closed),
            Ok(s) if before.as_ref() == Some(&s.head) => {}
            Ok(s) => {
                // behind first: a check can fail only because main moved, and then the change is made again
                if s.behind {
                    match catch_up(at) {
                        Ok(Some(pushed)) => {
                            ours.push(pushed);
                            before = Some(s.head);
                            continue;
                        }
                        Ok(None) => {}
                        Err(Stop::Later(e)) => println!("  {e}"),
                        Err(stop) => return Err(stop),
                    }
                }
                if let Some((check, url)) = s.failed {
                    return Err(Stop::Stuck(format!("The check \"{check}\" failed: {url}")));
                }
            }
        }
        if look % 12 == 0 {
            println!("  still waiting ({} min)", look / 12);
        }
    }
    Err(Stop::TimeUp)
}

/// What publishes it after all, once the pull request has been merged without it.
fn after_early_merge(what: &What) -> String {
    let again = "Run the same command again: it makes a new pull request.";
    let What::Change(job, _) = what else {
        return again.into();
    };
    match &job.change {
        Change::Mod { .. } => again.into(),
        // the pack has the new mod by now
        Change::New { new, .. } => format!(
            "\"{0}\" is in the pack now as it was then, so give your file to it: --mod \"{0}\" in place of --new, \
             or pick it from the list.",
            new.name.trim()
        ),
        // main has the earlier edits now, and git does not pull over the newer ones
        Change::Config => {
            "Before you run it again, move the files you edited somewhere else, run: git checkout -- \
                           pack  and  git pull, then make your edits again."
                .into()
        }
    }
}

/// Waits for the pull request and tells how it ended.
fn finish(at: &Waiting, pr: &Pr) -> Result<Index, String> {
    let noun = at.what.noun();
    match wait(at) {
        Ok(()) => landed(at.git, at.what, at.branch, at.edits),
        Err(Stop::TimeUp | Stop::Later(_)) => Err(format!(
            "GitHub is still checking it: {}\n{noun} is NOT live yet. Run the same command again to wait for it: it \
             picks up this pull request.",
            pr.url
        )),
        Err(Stop::Closed) => {
            forget(at.git, at.branch);
            Err(format!(
                "The pull request was closed on GitHub.\n{noun} is NOT live. Your files are as they were."
            ))
        }
        Err(Stop::Without) => {
            forget(at.git, at.branch);
            Err(format!(
                "Someone merged the pull request before what you gave had reached it: {}\n{noun} is NOT live: \
                 GitHub has only what the pull request held before. Your files are as they were. {}",
                pr.url,
                after_early_merge(at.what)
            ))
        }
        Err(Stop::Stuck(why)) => Err(format!(
            "{why}\n{noun} is NOT live. The pull request stays open: {}\nYour files are as they were. Once it is \
             fixed, run dlp-ship again for it: the fix goes into this pull request. Run with nothing changed, the \
             checks just run again.",
            pr.url
        )),
    }
}

/// Makes the change on the branch: main as it is, and this change. Gives the pull request's title and text.
fn prepare(work: &Work, what: &What, edits: &[Edit]) -> Result<(String, String), String> {
    let git = &work.git;
    let main_index = index::parse(&git.bytes(&["show", &format!("origin/main:{}", index::NAME)])?)?;
    let said = match what {
        What::Change(job, notes) => {
            for e in edits {
                // the folder's own main is what was edited: what GitHub changed since must not be written over
                let at = |rev: &str| {
                    work.home
                        .run(&["rev-parse", "--verify", "-q", &format!("{rev}:{}", e.path)])
                        .ok()
                };
                let theirs = work
                    .home
                    .bytes(&["show", &format!("origin/main:{}", e.path)])
                    .ok();
                if at("HEAD") != at("origin/main") && theirs != e.bytes {
                    return Err(format!(
                        "main has changed {0} since you edited it. Put a copy of your file aside, run: git checkout -- \
                         {0}  and  git pull, then make your edit again.",
                        e.path
                    ));
                }
                let file = git.repo.join(&e.path);
                let done = match &e.bytes {
                    Some(bytes) => std::fs::create_dir_all(file.parent().unwrap_or(&file))
                        .and_then(|()| std::fs::write(&file, bytes)),
                    None => std::fs::remove_file(&file),
                };
                done.map_err(|err| format!("{}: {err}", e.path))?;
            }
            publish::commit_change(git, job, notes)?
        }
        What::Reindex(min_app, looks) => {
            let min_app = Some(min_app.unwrap_or(&main_index.min_app));
            let (index, pictures) = publish::commit_lists(git, min_app, *looks)?;
            let body = format!("A new mods.json for the pack as it is.\n\n{pictures}");
            (format!("index {}", index.serial), body.trim_end().into())
        }
        What::Pictures(set) => previews::commit_set(git, set)?,
    };
    Ok(said)
}

/// Takes main into the work folder. Where the two meet in what dlp-ship writes, main's are taken: it is made
/// again.
fn take_main(git: &Git) -> Result<(), String> {
    if git.run(&["merge", "-q", "--no-edit", "origin/main"]).is_ok() {
        return Ok(());
    }
    let clashes = git.run(&["diff", "--name-only", "--diff-filter=U"])?;
    let ours = |p: &str| OURS.contains(&p.split('/').next().unwrap_or(p));
    if clashes.is_empty() || !clashes.lines().all(ours) {
        return Err(
            "The pull request and main have changed the same files outside pack/ and previews/.".into(),
        );
    }
    main_pack(git)?;
    git.run(&["commit", "-q", "--no-edit"]).map(|_| ())
}

/// The pack, the setting pictures and both lists as main has them, staged.
fn main_pack(git: &Git) -> Result<(), String> {
    for path in OURS {
        git.run(&["rm", "-rqf", "--ignore-unmatch", "--", path])?;
        // main has no pictures before the first ones are published
        if git.tree("origin/main", path).is_some() {
            git.run(&["checkout", "-q", "origin/main", "--", path])?;
        }
    }
    Ok(())
}

struct Pushed {
    title: String,
    body: String,
    head: String,
}

/// Puts the change on the branch, which starts from `from`, and pushes it. A branch with an open pull request
/// (`from` is that branch) is only added to.
fn push(git: &Git, what: &What, edits: &[Edit], branch: &str, from: &str) -> Result<Pushed, String> {
    let work = Work::new(git, branch, from)?;
    let new = from == "origin/main";
    let made = (|| {
        if !new {
            take_main(&work.git)?;
            // an earlier try is on the branch: start over from main's pack, so that no number goes up twice
            if !work
                .git
                .yes(&[&["diff", "--quiet", "origin/main", "--"][..], &OURS].concat())
            {
                main_pack(&work.git)?;
                work.git.run(&[
                    "commit",
                    "-q",
                    "-m",
                    "pack: back to main's, to make the change again",
                ])?;
            }
        }
        let (title, body) = prepare(&work, what, edits)?;
        // without an open pull request, a branch of this name is a leftover of an earlier one
        let force: &[&str] = if new { &["--force"] } else { &[] };
        let args = [&["push", "-q"], force, &["origin", branch]].concat();
        work.git.shown(&args)?;
        Ok(Pushed {
            title,
            body,
            head: work.head()?,
        })
    })();
    drop(work);
    git.yes(&["branch", "-q", "-D", branch]);
    made
}

/// Edits that are on GitHub's main already (their pull request was merged while nothing was waiting) make way for
/// the same files from there, so that the folder can be brought up to date.
fn settle(git: &Git, edits: &[Edit]) -> Result<(), String> {
    for e in edits {
        if git.bytes(&["show", &format!("origin/main:{}", e.path)]).ok() != e.bytes {
            continue;
        }
        if git.yes(&["cat-file", "-e", &format!("HEAD:{}", e.path)]) {
            git.run(&["checkout", "-q", "HEAD", "--", &e.path])?;
        } else {
            let _ = std::fs::remove_file(git.repo.join(&e.path));
        }
    }
    Ok(())
}

pub fn ship(git: &Git, what: &What, hub: &dyn Hub) -> Result<Index, String> {
    let nothing = |e: String| format!("{e}\nNothing was published.");
    hub.ready().map_err(nothing)?;
    on_main(git).map_err(nothing)?;
    git.run(&["fetch", "-q", "origin", "main"]).map_err(nothing)?;
    // edits by hand in pack/ are none of the pictures' business: they are neither taken along nor cleared away
    let by_hand = || match what {
        What::Pictures(_) => Ok(Vec::new()),
        _ => edits(git),
    };
    let found = by_hand()?;
    let (branch, change) = branch_of(git, what, &found)?;
    let note = read_note(git, &branch);
    let pr = hub.find(&branch).map_err(nothing)?;
    let same = note.as_ref().is_some_and(|n| n.change == change);
    // merged while nothing was waiting; if without the last push, the change is made again below
    if let Some(done) = pr.as_ref().filter(|p| same && p.state == State::Merged) {
        let ours: Vec<String> = note.iter().map(|n| n.pushed.clone()).collect();
        let head = hub.status(done.number).map_err(nothing)?.head;
        if merged_with(git, done.number, &ours, &head).map_err(nothing)? {
            return landed(git, what, &branch, &found);
        }
    }

    settle(git, &found).map_err(nothing)?;
    let edits = by_hand()?;
    let dirty = publish::dirty(git)?;
    match what {
        What::Change(job, _) => publish::allowed(&job.change, &dirty)?,
        What::Reindex(..) if !dirty.is_empty() => {
            return Err(format!("pack/ has changes that are not committed:\n{dirty}"));
        }
        What::Reindex(..) | What::Pictures(_) => {}
    }
    let (_, change) = branch_of(git, what, &edits)?;
    let open = pr.filter(|p| p.state == State::Open);

    // the commit the open pull request is at
    let mut before = None;
    if let Some(pr) = &open {
        git.run(&["fetch", "-q", "origin", &branch]).map_err(nothing)?;
        let head = git.run(&["rev-parse", &format!("origin/{branch}")])?;
        let failed = hub
            .status(pr.number)
            .is_ok_and(|s| s.head == head && s.failed.is_some());
        // nothing new to push: the same command, waiting again (or someone has put a fix there themselves)
        if same && (!failed || changed_on_github(git, &branch, note.as_ref())) {
            println!("This change already has a pull request: {}", pr.url);
            // it may be set already
            let _ = hub.auto_merge(pr.number, &head);
            // what this PC pushed, or what stands there now: it may have been rebased, or fixed, on GitHub
            let ours: Vec<String> = note.iter().map(|n| n.pushed.clone()).chain([head]).collect();
            let at = Waiting {
                git,
                hub,
                what,
                edits: &edits,
                branch: &branch,
                number: pr.number,
                ours: &ours,
                before: None,
            };
            return finish(&at, pr);
        }
        println!(
            "The pull request for this is still open: {}\nWhat you give now goes into it.",
            pr.url
        );
        if changed_on_github(git, &branch, note.as_ref()) {
            println!(
                "Someone also changed this in it on GitHub: what you give now takes that change's place."
            );
        }
        before = Some(head);
    }
    sync(git).map_err(nothing)?;

    let from = match &before {
        Some(_) => format!("origin/{branch}"),
        None => "origin/main".into(),
    };
    let pushed = push(git, what, &edits, &branch, &from).map_err(nothing)?;
    let pr = match open {
        Some(pr) => pr,
        None => {
            hub.create(&branch, &pushed.title, &pushed.body)
                .map_err(nothing)?;
            let pr = hub.find(&branch)?.filter(|p| p.state == State::Open).ok_or(
                "GitHub does not show the pull request that was just made. Run the same command again.",
            )?;
            println!("Pull request: {}", pr.url);
            pr
        }
    };
    write_note(
        git,
        &branch,
        &Note {
            change,
            pushed: pushed.head.clone(),
        },
    )?;
    hub.auto_merge(pr.number, &pushed.head).map_err(|e| {
        format!(
            "It could not be set to merge: {e}\nThe pull request stays open: {}\nRun the same command again.",
            pr.url
        )
    })?;
    let at = Waiting {
        git,
        hub,
        what,
        edits: &edits,
        branch: &branch,
        number: pr.number,
        ours: std::slice::from_ref(&pushed.head),
        before: before.as_deref(),
    };
    finish(&at, &pr)
}
