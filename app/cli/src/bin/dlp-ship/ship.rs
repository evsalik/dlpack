//! Publishing through a pull request: main takes nothing else. The change is made on a branch ship/... in a folder
//! of its own, so the dlpack folder stays on main, with every hand edit, until GitHub has merged it.
use crate::edit;
use crate::git::Git;
use crate::index::{self, Index};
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
}

/// GitHub, as far as publishing needs it.
pub trait Hub {
    /// Whether it can be used at all, before anything is changed.
    fn ready(&self) -> Result<(), String>;
    /// The newest pull request from `branch`.
    fn find(&self, branch: &str) -> Result<Option<Pr>, String>;
    fn create(&self, branch: &str, title: &str, body: &str) -> Result<(), String>;
    /// Merge it by itself once the checks pass, as long as `head` is still its newest commit.
    fn auto_merge(&self, number: u64, head: &str) -> Result<(), String>;
    fn status(&self, number: u64) -> Result<Status, String>;
    /// Closes it and deletes its branch.
    fn close(&self, number: u64) -> Result<(), String>;
    /// Between two looks.
    fn pause(&self);
}

/// How many looks before giving up: 30 minutes, at 20 seconds apart.
pub const LOOKS: u32 = 90;

pub enum What<'a> {
    /// The job and its notes, tidied.
    Change(&'a Job, &'a [String]),
    /// A new mods.json, with this --min-app.
    Reindex(Option<&'a str>),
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
            What::Reindex(min_app) => *min_app,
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
    let slug: String = name
        .to_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    slug.chars().take(30).collect()
}

/// The branch of a change. The same command gives the same name, so it finds the pull request it made before.
fn branch_of(git: &Git, what: &What, edits: &[Edit]) -> Result<String, String> {
    let mut parts: Vec<Vec<u8>> = vec![what.min_app().unwrap_or_default().into()];
    let mut add = |part: &[u8]| parts.push(part.to_vec());
    let file = |f: &Path| std::fs::read(f).map_err(|e| format!("{}: {e}", f.display()));
    let slug = match what {
        What::Reindex(_) => {
            add(git.run(&["rev-parse", "origin/main:pack"])?.as_bytes());
            "index".to_string()
        }
        What::Change(job, notes) => {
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
                    if let Some((id, names)) = variant {
                        for part in [
                            Some(id),
                            names.label.as_ref(),
                            names.tip.as_ref(),
                            names.base_label.as_ref(),
                        ] {
                            add(part.map_or("\0", |p| p.as_str()).as_bytes());
                        }
                    }
                    short(name)
                }
                Change::New { new, file: f } => {
                    for part in [&new.name, &new.category, &new.short] {
                        add(part.as_bytes());
                    }
                    add(new.tab.as_deref().unwrap_or("\0").as_bytes());
                    add(&file(f)?);
                    short(&new.name)
                }
                Change::Config => {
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
    let hash: String = sha
        .finalize()
        .iter()
        .take(4)
        .map(|b| format!("{b:02x}"))
        .collect();
    Ok(format!("ship/{slug}-{hash}"))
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

/// Where it is noted that a pull request of this PC is still being waited for.
fn note_of(git: &Git, branch: &str) -> Result<PathBuf, String> {
    let dir = git.run(&["rev-parse", "--absolute-git-dir"])?;
    Ok(Path::new(&dir).join(format!("dlp-ship-pending-{}", branch.replace('/', "-"))))
}

fn forget(git: &Git, branch: &str) {
    if let Ok(note) = note_of(git, branch) {
        let _ = std::fs::remove_file(note);
    }
    git.yes(&["branch", "-q", "-D", branch]);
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

/// Takes main into the branch, as GitHub asks before it merges. False: the two changes do not fit together.
fn catch_up(
    git: &Git,
    hub: &dyn Hub,
    branch: &str,
    number: u64,
    min_app: Option<&str>,
) -> Result<bool, String> {
    git.run(&["fetch", "-q", "origin", "main", branch])?;
    let theirs = format!("origin/{branch}");
    if git.yes(&["merge-base", "--is-ancestor", "origin/main", &theirs]) {
        return Ok(true); // GitHub's answer was from before the last push
    }
    println!("  main has moved on: taking it into the pull request.");
    let work = Work::new(git, branch, &theirs)?;
    let mut clashed = false;
    if work
        .git
        .run(&["merge", "-q", "--no-edit", "origin/main"])
        .is_err()
    {
        // two publishes always meet in mods.json, which is written anew below
        if work.git.run(&["diff", "--name-only", "--diff-filter=U"])? != index::NAME {
            return Ok(false);
        }
        work.git.run(&["checkout", "-q", "--theirs", "--", index::NAME])?;
        work.git.run(&["add", "--", index::NAME])?;
        work.git.run(&["commit", "-q", "--no-edit"])?;
        clashed = true;
    }
    let index = index::parse(&work.git.bytes(&["show", &format!("HEAD:{}", index::NAME)])?)?;
    let pinned = work.git.run(&["rev-parse", &format!("{}:pack", index.commit)]);
    if clashed || pinned.ok() != Some(work.git.run(&["rev-parse", "HEAD:pack"])?) {
        publish::commit_index(&work.git, min_app)?;
    }
    work.git.shown(&["push", "-q", "origin", branch])?;
    hub.auto_merge(number, &work.head()?)?;
    Ok(true)
}

enum Stop {
    /// Still open when the time was up.
    Waiting,
    /// It will not be merged.
    Dead(String),
}

fn wait(git: &Git, hub: &dyn Hub, branch: &str, number: u64, min_app: Option<&str>) -> Result<(), Stop> {
    println!("Waiting for GitHub's checks. They take about 10 minutes.");
    for look in 1..=LOOKS {
        hub.pause();
        match hub.status(number) {
            Err(e) => println!("  GitHub did not answer: {e}"),
            Ok(s) if s.state == State::Merged => return Ok(()),
            Ok(s) if s.state == State::Closed => {
                return Err(Stop::Dead("The pull request was closed on GitHub.".into()));
            }
            Ok(Status {
                failed: Some((check, url)),
                ..
            }) => return Err(Stop::Dead(format!("The check \"{check}\" failed: {url}"))),
            Ok(s) if s.behind => match catch_up(git, hub, branch, number, min_app) {
                Ok(true) => {}
                Ok(false) => {
                    return Err(Stop::Dead(
                        "Another change on GitHub touches the same files. Run the command again.".into(),
                    ));
                }
                Err(e) => println!("  {e}"),
            },
            Ok(_) => {}
        }
        if look % 6 == 0 {
            println!("  still waiting ({} min)", look / 3);
        }
    }
    Err(Stop::Waiting)
}

/// Waits for the pull request and tells how it ended.
fn finish(
    git: &Git,
    hub: &dyn Hub,
    what: &What,
    branch: &str,
    pr: &Pr,
    edits: &[Edit],
) -> Result<Index, String> {
    match wait(git, hub, branch, pr.number, what.min_app()) {
        Ok(()) => landed(git, what, branch, edits),
        Err(Stop::Waiting) => Err(format!(
            "GitHub is still checking it: {}\n{} is NOT live yet. Run the same command again to wait for it: it \
             picks up this pull request.",
            pr.url,
            what.noun()
        )),
        Err(Stop::Dead(why)) => {
            let closed = hub.close(pr.number);
            forget(git, branch);
            let closed = match closed {
                Ok(()) => "The pull request was closed.".to_string(),
                Err(e) => format!("Close the pull request by hand ({e}): {}", pr.url),
            };
            Err(format!(
                "{why}\n{closed} {} is NOT live. Your files are as they were.",
                what.noun()
            ))
        }
    }
}

/// Makes the change on its branch and pushes it. Gives the pull request's title and text.
fn prepare(work: &Work, what: &What, edits: &[Edit]) -> Result<(String, String), String> {
    let said = match what {
        What::Change(job, notes) => {
            for e in edits {
                let file = work.git.repo.join(&e.path);
                let done = match &e.bytes {
                    Some(bytes) => std::fs::create_dir_all(file.parent().unwrap_or(&file))
                        .and_then(|()| std::fs::write(&file, bytes)),
                    None => std::fs::remove_file(&file),
                };
                done.map_err(|err| format!("{}: {err}", e.path))?;
            }
            publish::commit_change(&work.git, job, notes)?
        }
        What::Reindex(min_app) => {
            let index = publish::commit_index(&work.git, *min_app)?;
            (
                format!("index {}", index.serial),
                "A new mods.json for the pack as it is.".into(),
            )
        }
    };
    Ok(said)
}

pub fn ship(git: &Git, what: &What, hub: &dyn Hub) -> Result<Index, String> {
    let nothing = |e: String| format!("{e}\nNothing was published.");
    hub.ready().map_err(nothing)?;
    on_main(git).map_err(nothing)?;
    git.run(&["fetch", "-q", "origin", "main"]).map_err(nothing)?;
    let edits = edits(git)?;
    let dirty = publish::dirty(git)?;
    match what {
        What::Change(job, _) => publish::allowed(&job.change, &dirty)?,
        What::Reindex(_) if !dirty.is_empty() => {
            return Err(format!("pack/ has changes that are not committed:\n{dirty}"));
        }
        What::Reindex(_) => {}
    }
    let branch = branch_of(git, what, &edits)?;
    let note = note_of(git, &branch)?;
    match hub.find(&branch).map_err(nothing)? {
        Some(pr) if pr.state == State::Open => {
            println!("This change already has a pull request: {}", pr.url);
            git.run(&["fetch", "-q", "origin", &branch])?;
            let head = git.run(&["rev-parse", &format!("origin/{branch}")])?;
            // it may be set already
            let _ = hub.auto_merge(pr.number, &head);
            std::fs::write(&note, head).map_err(|e| e.to_string())?;
            return finish(git, hub, what, &branch, &pr, &edits);
        }
        Some(pr) if pr.state == State::Merged && note.is_file() => {
            return landed(git, what, &branch, &edits);
        }
        _ => {}
    }
    sync(git).map_err(nothing)?;

    let work = Work::new(git, &branch, "origin/main").map_err(nothing)?;
    let made = prepare(&work, what, &edits).and_then(|(title, body)| {
        // a branch of this name without an open pull request is a leftover of an earlier try
        work.git
            .shown(&["push", "-q", "--force", "origin", &branch])
            .map_err(nothing)?;
        hub.create(&branch, &title, &body).map_err(nothing)?;
        let pr = hub
            .find(&branch)?
            .filter(|p| p.state == State::Open)
            .ok_or("GitHub does not show the pull request that was just made. Run the same command again.")?;
        println!("Pull request: {}", pr.url);
        Ok((pr, work.head()?))
    });
    drop(work);
    let (pr, head) = match made {
        Ok(m) => m,
        Err(e) => {
            git.yes(&["branch", "-q", "-D", &branch]);
            return Err(e);
        }
    };
    std::fs::write(&note, &head).map_err(|e| e.to_string())?;
    if let Err(e) = hub.auto_merge(pr.number, &head) {
        let _ = hub.close(pr.number);
        forget(git, &branch);
        return Err(nothing(format!("GitHub would not merge it by itself: {e}")));
    }
    finish(git, hub, what, &branch, &pr, &edits)
}
