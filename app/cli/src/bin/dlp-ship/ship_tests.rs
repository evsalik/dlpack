//! Publishing through a pull request, against a stand-in for GitHub that merges in a repository on this PC.
use crate::edit::{Bump, Label, NewMod};
use crate::git::Git;
use crate::pack;
use crate::picture;
use crate::previews::{self, Looks, Off};
use crate::publish::{self, Change, Job};
use crate::ship::{Hub, Pr, State, Status};
use serde_json::{Value, json};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args([
            "-c",
            "user.name=tester",
            "-c",
            "user.email=tester@example.invalid",
        ])
        .args(args)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// A VPK with one file in it.
fn vpk(data: &[u8]) -> Vec<u8> {
    let mut tree = b"txt\0a\0new\0".to_vec();
    tree.extend([1, 2, 3, 4]);
    tree.extend(0u16.to_le_bytes());
    tree.extend(0x7FFFu16.to_le_bytes());
    tree.extend(0u32.to_le_bytes());
    tree.extend((data.len() as u32).to_le_bytes());
    tree.extend(0xFFFFu16.to_le_bytes());
    tree.extend([0, 0, 0]);
    let mut out = 0x55AA_1234u32.to_le_bytes().to_vec();
    out.extend(1u32.to_le_bytes());
    out.extend((tree.len() as u32).to_le_bytes());
    out.extend(tree);
    out.extend(data);
    out
}

const PATIENCE: u32 = 20;

/// What the checks on GitHub say.
#[derive(Clone, Copy, PartialEq)]
enum Checks {
    Pass,
    Fail,
    Running,
}

/// What somebody does to an open pull request's branch on GitHub.
#[derive(Clone, Copy, Debug, PartialEq)]
enum ByHand {
    /// A commit of their own.
    Commit,
    /// "Update branch": main merged into it.
    Update,
    /// "Update with rebase": its commits made again on main.
    Rebase,
}

const BY_HAND: [ByHand; 3] = [ByHand::Commit, ByHand::Update, ByHand::Rebase];

struct FakeHub {
    /// The bare repository, and a clone of it that does the merging.
    remote: PathBuf,
    merger: PathBuf,
    checks: Cell<Checks>,
    /// Every pull request: its branch and state. The number is the place in the list, from 1.
    prs: RefCell<Vec<(String, State)>>,
    auto: RefCell<Option<String>>,
    looks: Cell<u32>,
    /// The commits a check has failed on: GitHub does not run them again by itself.
    failed: RefCell<BTreeSet<String>>,
    /// After a push GitHub can show the commit before it for a few looks: that commit, and how many.
    lag: RefCell<(String, u32)>,
    /// Another change reaches main just before the next look, and a branch behind main fails its checks (two
    /// mods.json with one number).
    main_moves: Cell<bool>,
    /// A branch that reaches main just before the next look.
    arrives: RefCell<Option<String>>,
    /// The commit each merged pull request was at, which GitHub goes on saying of it.
    merged: RefCell<BTreeMap<u64, String>>,
    /// Somebody presses Merge just after the next look-up that finds an open pull request.
    pressed: Cell<bool>,
    /// Merges are squashed: main gets one new commit, and none of the branch's.
    squash: Cell<bool>,
    /// GitHub answers no look at a pull request.
    silent: Cell<bool>,
    /// Somebody does this to the pull request and squash merges it, just before the next look at it.
    by_hand: Cell<Option<ByHand>>,
    /// A commit somebody merges while dlp-ship is between bringing its folder up to date and pushing: the pull
    /// request is merged there, without what is pushed.
    late: RefCell<Option<String>>,
}

impl FakeHub {
    fn on(&self, args: &[&str]) -> String {
        git(&self.merger, args)
    }

    fn branch(&self, number: u64) -> String {
        self.prs.borrow()[number as usize - 1].0.clone()
    }

    fn up_to_date(&self, branch: &str) -> bool {
        self.on(&["fetch", "-q", "--prune", "origin"]);
        self.on(&["rev-list", "--count", &format!("origin/{branch}..origin/main")]) == "0"
    }

    /// What GitHub does once the checks pass: a merge commit on main.
    fn merge(&self, number: u64) {
        let branch = self.branch(number);
        self.on(&["fetch", "-q", "origin"]);
        self.merge_at(number, &self.on(&["rev-parse", &format!("origin/{branch}")]));
    }

    fn merge_at(&self, number: u64, head: &str) {
        self.on(&["checkout", "-q", "-B", "main", "origin/main"]);
        if self.squash.get() {
            self.on(&["merge", "-q", "--squash", head]);
            self.on(&["commit", "-qm", "squashed"]);
        } else {
            self.on(&["merge", "-q", "--no-ff", "--no-edit", head]);
        }
        self.on(&["push", "-q", "origin", "main"]);
        // GitHub keeps the commit a pull request was merged at under this name
        git(
            &self.remote,
            &["update-ref", &format!("refs/pull/{number}/head"), head],
        );
        self.prs.borrow_mut()[number as usize - 1].1 = State::Merged;
        self.merged.borrow_mut().insert(number, head.to_string());
    }

    /// Somebody changes an open pull request's branch on GitHub, then presses "Squash and merge".
    fn squash_after(&self, number: u64, by_hand: ByHand) {
        let branch = self.branch(number);
        let commit = |path: &str| {
            std::fs::write(self.merger.join(path), "by hand\n").unwrap();
            self.on(&["add", "-A"]);
            self.on(&["commit", "-qm", path]);
        };
        self.on(&["fetch", "-q", "origin"]);
        if by_hand != ByHand::Commit {
            // "Update branch" is offered once main has moved on
            self.on(&["checkout", "-q", "-B", "main", "origin/main"]);
            commit("elsewhere.txt");
            self.on(&["push", "-q", "origin", "main"]);
        }
        self.on(&["checkout", "-q", "-B", "work", &format!("origin/{branch}")]);
        match by_hand {
            ByHand::Commit => commit("notes.txt"),
            ByHand::Update => drop(self.on(&["merge", "-q", "--no-edit", "main"])),
            ByHand::Rebase => drop(self.on(&["rebase", "-q", "main"])),
        }
        self.on(&["push", "-q", "--force", "origin", &format!("work:{branch}")]);
        self.squash.set(true);
        self.merge(number);
    }
}

impl Hub for FakeHub {
    fn ready(&self) -> Result<(), String> {
        Ok(())
    }

    fn find(&self, branch: &str) -> Result<Option<Pr>, String> {
        let prs = self.prs.borrow();
        let found = prs.iter().rposition(|p| p.0 == branch).map(|i| Pr {
            number: i as u64 + 1,
            url: format!("https://example.invalid/pull/{}", i + 1),
            state: prs[i].1,
        });
        drop(prs);
        if let Some(open) = found.as_ref().filter(|p| p.state == State::Open)
            && self.pressed.replace(false)
        {
            self.merge(open.number);
        }
        Ok(found)
    }

    fn create(&self, branch: &str, _title: &str, _body: &str) -> Result<(), String> {
        self.prs.borrow_mut().push((branch.to_string(), State::Open));
        Ok(())
    }

    fn auto_merge(&self, number: u64, head: &str) -> Result<(), String> {
        if let Some(early) = self.late.take() {
            self.on(&["fetch", "-q", "origin"]);
            self.merge_at(number, &early);
        }
        *self.auto.borrow_mut() = Some(head.to_string());
        Ok(())
    }

    fn status(&self, number: u64) -> Result<Status, String> {
        if self.silent.get() {
            return Err("no answer".into());
        }
        if self.prs.borrow()[number as usize - 1].1 == State::Open
            && let Some(by_hand) = self.by_hand.take()
        {
            self.squash_after(number, by_hand);
        }
        let branch = self.branch(number);
        let state = self.prs.borrow()[number as usize - 1].1;
        let red = || {
            Some((
                "app lint and tests".into(),
                "https://example.invalid/run/7".into(),
            ))
        };
        if state != State::Open {
            return Ok(Status {
                state,
                behind: false,
                failed: None,
                head: self.merged.borrow().get(&number).cloned().unwrap_or_default(),
            });
        }
        let moved = self.main_moves.replace(false);
        if moved {
            self.on(&["fetch", "-q", "origin"]);
            self.on(&["checkout", "-q", "-B", "main", "origin/main"]);
            self.on(&["commit", "-q", "--allow-empty", "-m", "meanwhile"]);
            self.on(&["push", "-q", "origin", "main"]);
        }
        if let Some(other) = self.arrives.take() {
            self.on(&["fetch", "-q", "origin"]);
            self.on(&["push", "-q", "origin", &format!("origin/{other}:refs/heads/main")]);
        }
        let behind = !self.up_to_date(&branch);
        let head = git(&self.remote, &["rev-parse", &branch]);
        let mut lag = self.lag.borrow_mut();
        if lag.1 > 0 && lag.0 != head {
            lag.1 -= 1;
            return Ok(Status {
                state,
                behind,
                failed: red(),
                head: lag.0.clone(),
            });
        }
        if self.checks.get() == Checks::Fail {
            self.failed.borrow_mut().insert(head.clone());
        }
        if moved {
            self.failed.borrow_mut().insert(head.clone());
        }
        let failed = self.failed.borrow().contains(&head);
        let armed = self.auto.borrow().as_deref() == Some(&*head);
        if !behind && armed && !failed && self.checks.get() == Checks::Pass {
            self.merge(number);
        }
        Ok(Status {
            state: self.prs.borrow()[number as usize - 1].1,
            behind,
            failed: failed.then(red).flatten(),
            head,
        })
    }

    fn pause(&self) {
        self.looks.set(self.looks.get() + 1);
    }

    // every look runs git, so a test that waits until dlp-ship gives up takes only a few
    fn patience(&self) -> u32 {
        PATIENCE
    }
}

struct Repo {
    root: PathBuf,
    dir: PathBuf,
    hub: FakeHub,
    git: Git,
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

impl Repo {
    fn new(name: &str) -> Repo {
        let root = std::env::temp_dir().join(format!("dlp ship pr {name} {}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (remote, dir, merger) = (
            root.join("remote.git"),
            root.join("my clone"),
            root.join("merger"),
        );
        std::fs::create_dir_all(&remote).unwrap();
        git(&remote, &["init", "-q", "--bare", "-b", "main"]);
        std::fs::create_dir_all(dir.join("pack/addons")).unwrap();
        git(&dir, &["init", "-q", "-b", "main"]);
        git(&dir, &["config", "user.name", "tester"]);
        git(&dir, &["config", "user.email", "tester@example.invalid"]);
        let manifest = json!({ "version": "1.0.0 (2026-01-01)", "categories": [{ "id": "qol", "name": "QoL" }], "mods": [
            { "file": "pak01_dir.vpk", "name": "Orbs", "description": "Orbs glow.", "default": true,
              "category": "qol", "version": 1 },
            { "file": "pak02_dir.vpk", "name": "HUD++", "description": "A HUD.", "default": true,
              "category": "qol", "version": 1 } ] });
        let write = |path: &str, bytes: &[u8]| std::fs::write(dir.join(path), bytes).unwrap();
        write(".gitattributes", b"* -text\n");
        write(
            "pack/manifest.json",
            serde_json::to_string_pretty(&manifest).unwrap().as_bytes(),
        );
        for f in ["gameinfo.gi", "video.txt", "autoexec.cfg", "basecrc.txt"] {
            write(&format!("pack/{f}"), b"text\r\n");
        }
        write("pack/CHANGELOG.txt", b"1.0.0 (1 Jan)\n- first\n");
        write("pack/addons/pak01_dir.vpk", &vpk(b"orbs"));
        write("pack/addons/pak02_dir.vpk", &vpk(b"hud"));
        pack::compress(&dir.join("pack")).unwrap();
        git(&dir, &["add", "-A"]);
        git(&dir, &["commit", "-qm", "pack"]);
        let tools = Git::new(&dir).unwrap();
        publish::commit_index(&tools, None).unwrap();
        git(&dir, &["remote", "add", "origin", remote.to_str().unwrap()]);
        git(&dir, &["push", "-q", "-u", "origin", "main"]);
        git(&root, &["clone", "-q", remote.to_str().unwrap(), "merger"]);
        git(&merger, &["config", "user.name", "github"]);
        git(&merger, &["config", "user.email", "github@example.invalid"]);
        let hub = FakeHub {
            remote,
            merger,
            checks: Cell::new(Checks::Pass),
            prs: RefCell::default(),
            auto: RefCell::default(),
            looks: Cell::new(0),
            failed: RefCell::default(),
            lag: RefCell::default(),
            main_moves: Cell::new(false),
            arrives: RefCell::default(),
            merged: RefCell::default(),
            pressed: Cell::new(false),
            squash: Cell::new(false),
            silent: Cell::new(false),
            by_hand: Cell::new(None),
            late: RefCell::default(),
        };
        Repo {
            git: tools,
            root,
            dir,
            hub,
        }
    }

    fn job(&self, change: Change) -> Job {
        Job {
            change,
            fps: Default::default(),
            notes: vec!["Better".into()],
            min_app: None,
            bump: Some(Bump::Patch),
            looks: None,
            push: true,
        }
    }

    fn mod_job(&self, which: &str, data: &[u8]) -> Job {
        let file = self.root.join(format!("{which}.vpk"));
        std::fs::write(&file, vpk(data)).unwrap();
        self.job(Change::Mod {
            which: which.into(),
            file,
            variant: None,
        })
    }

    fn publish(&self, job: &Job) -> Result<u64, String> {
        publish::publish(&self.git, job, &self.hub).map(|i| i.serial)
    }

    /// Publishes these pictures, each "row/choice".
    fn pictures(&self, folder: &str, names: &[&str]) -> Result<previews::List, String> {
        let dir = self.root.join(folder);
        for name in names {
            let file = dir.join(format!("{name}.png"));
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, picture::tests::png((1280, 720))).unwrap();
        }
        previews::publish(&self.git, Some((&dir, 6956)), Off::default(), true, &self.hub)
    }

    /// The pictures main lists, each with the paths in its `with`.
    fn listed(&self) -> Vec<(String, Vec<String>)> {
        let list: Value = serde_json::from_str(&self.remote(&["show", "main:previews.json"])).unwrap();
        let commit = list["commit"].as_str().unwrap();
        let files = list["files"].as_array().unwrap().iter();
        files
            .map(|f| {
                let path = f["path"].as_str().unwrap().to_string();
                self.remote(&["cat-file", "-e", &format!("{commit}:previews/{path}")]);
                (path, f["with"].as_object().unwrap().keys().cloned().collect())
            })
            .collect()
    }

    fn remote(&self, args: &[&str]) -> String {
        git(&self.hub.remote, args)
    }

    /// The unpacked size of a mod as main has it: enough to tell the versions apart.
    fn on_main(&self, pak: &str) -> usize {
        let out = Command::new("git")
            .arg("-C")
            .arg(&self.hub.remote)
            .args(["show", &format!("main:pack/addons/{pak}.gz")])
            .output()
            .unwrap();
        pack::gunzip(pak, &out.stdout).unwrap().len()
    }

    fn manifest(&self) -> Value {
        serde_json::from_str(&self.remote(&["show", "main:pack/manifest.json"])).unwrap()
    }

    /// The pack's number as main has it, without the date.
    fn number(&self) -> String {
        pack::version(&self.manifest())
    }

    fn changelog(&self) -> String {
        self.remote(&["show", "main:pack/CHANGELOG.txt"])
    }

    /// Somebody presses Merge on what the branch holds now, while the next run is already publishing.
    fn merge_late(&self, branch: &str) {
        let head = self.remote(&["rev-parse", branch]);
        self.hub.late.replace(Some(head));
    }

    /// Someone else commits `path` to a branch on GitHub.
    fn pushed_there(&self, branch: &str, path: &str, text: &str) {
        self.hub.on(&["fetch", "-q", "origin"]);
        self.hub
            .on(&["checkout", "-q", "-B", "work", &format!("origin/{branch}")]);
        let file = self.hub.merger.join(path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
        self.hub.on(&["add", "-A"]);
        self.hub.on(&["commit", "-qm", "by hand"]);
        self.hub.on(&["push", "-q", "origin", &format!("work:{branch}")]);
    }

    fn branches(&self) -> String {
        self.remote(&["branch", "--list", "--format=%(refname:short)", "ship/*"])
    }

    /// The folder is on main, and mods.json and pack/ there belong together.
    fn in_order(&self) {
        assert_eq!(git(&self.dir, &["rev-parse", "--abbrev-ref", "HEAD"]), "main");
        publish::check(&self.git).unwrap();
        assert_eq!(git(&self.dir, &["worktree", "list"]).lines().count(), 1);
    }

    fn no_branches_left(&self) {
        assert_eq!(git(&self.dir, &["branch", "--list", "ship/*"]), "");
        assert_eq!(self.remote(&["branch", "--list", "ship/*"]), "");
    }
}

#[test]
fn a_merged_pull_request_is_a_published_mod() {
    let repo = Repo::new("merged");
    let serial = repo.publish(&repo.mod_job("Orbs", b"a new orb")).unwrap();
    assert_eq!(serial, 2);
    assert_eq!(repo.on_main("pak01_dir.vpk"), vpk(b"a new orb").len());
    assert_eq!(
        git(&repo.dir, &["rev-parse", "HEAD"]),
        repo.remote(&["rev-parse", "main"])
    );
    assert_eq!(git(&repo.dir, &["status", "--porcelain"]), "");
    repo.in_order();
    repo.no_branches_left();
}

#[test]
fn a_failed_check_leaves_the_pull_request_open() {
    let repo = Repo::new("failed");
    let before = repo.remote(&["rev-parse", "main"]);
    repo.hub.checks.set(Checks::Fail);
    let said = repo.publish(&repo.mod_job("Orbs", b"a new orb")).unwrap_err();
    for part in [
        "app lint and tests",
        "https://example.invalid/run/7",
        "https://example.invalid/pull/1",
        "stays open",
        "NOT live",
    ] {
        assert!(said.contains(part), "{said}");
    }
    assert_eq!(repo.remote(&["rev-parse", "main"]), before);
    assert_eq!(git(&repo.dir, &["rev-parse", "HEAD"]), before);
    assert_eq!(repo.hub.prs.borrow()[0].1, State::Open);
    assert_eq!(repo.branches(), "ship/pak01-orbs");
    repo.in_order();
}

#[test]
fn the_next_run_pushes_the_fix_to_the_open_pull_request() {
    let repo = Repo::new("fixed");
    repo.hub.checks.set(Checks::Fail);
    repo.publish(&repo.mod_job("Orbs", b"a broken orb")).unwrap_err();
    let first = repo.remote(&["rev-parse", "ship/pak01-orbs"]);

    repo.hub.checks.set(Checks::Pass);
    // for a moment GitHub still shows the commit that failed
    *repo.hub.lag.borrow_mut() = (first.clone(), 2);
    repo.publish(&repo.mod_job("Orbs", b"a fixed orb, longer"))
        .unwrap();

    assert_eq!(repo.hub.prs.borrow().len(), 1);
    assert_eq!(repo.hub.prs.borrow()[0].1, State::Merged);
    assert_eq!(repo.on_main("pak01_dir.vpk"), vpk(b"a fixed orb, longer").len());
    // added to the pull request, not written over it
    repo.remote(&["merge-base", "--is-ancestor", &first, "main"]);
    // players never had the broken one, so the numbers go up once
    assert_eq!(repo.manifest()["mods"][0]["version"], 2);
    assert_eq!(repo.number(), "1.0.1");
    let log = repo.changelog();
    assert!(
        log.starts_with("1.0.1 (") && log.matches("- Orbs: Better").count() == 1,
        "{log}"
    );
    repo.in_order();
    repo.no_branches_left();
}

#[test]
fn the_same_file_again_runs_the_checks_again() {
    let repo = Repo::new("again");
    let job = repo.mod_job("Orbs", b"a new orb");
    repo.hub.checks.set(Checks::Fail);
    repo.publish(&job).unwrap_err();
    repo.hub.checks.set(Checks::Pass);
    repo.publish(&job).unwrap();
    assert_eq!(repo.hub.prs.borrow().len(), 1);
    assert_eq!(repo.number(), "1.0.1");
    repo.in_order();
    repo.no_branches_left();
}

#[test]
fn a_fix_pushed_to_the_pull_request_on_github_stays() {
    let repo = Repo::new("handfix");
    let job = repo.mod_job("Orbs", b"a new orb");
    repo.hub.checks.set(Checks::Fail);
    repo.publish(&job).unwrap_err();
    repo.pushed_there("ship/pak01-orbs", "app/fix.txt", "fixed");
    repo.hub.checks.set(Checks::Pass);
    repo.publish(&job).unwrap();
    assert_eq!(repo.remote(&["show", "main:app/fix.txt"]), "fixed");
    assert_eq!(repo.on_main("pak01_dir.vpk"), vpk(b"a new orb").len());
    repo.in_order();
    repo.no_branches_left();
}

#[test]
fn another_mod_gets_its_own_pull_request() {
    let repo = Repo::new("other");
    repo.hub.checks.set(Checks::Fail);
    repo.publish(&repo.mod_job("Orbs", b"a broken orb")).unwrap_err();
    repo.hub.checks.set(Checks::Pass);
    repo.publish(&repo.mod_job("HUD++", b"a new HUD")).unwrap();
    assert_eq!(repo.hub.prs.borrow().len(), 2);
    assert_eq!(repo.hub.prs.borrow()[0].1, State::Open);
    assert_eq!(repo.number(), "1.0.1");

    // the fix comes after: it takes in what went out meanwhile and gets the next number
    repo.publish(&repo.mod_job("Orbs", b"a fixed orb")).unwrap();
    assert_eq!(repo.hub.prs.borrow().len(), 2);
    assert_eq!(repo.number(), "1.0.2");
    assert_eq!(repo.on_main("pak02_dir.vpk"), vpk(b"a new HUD").len());
    let log = repo.changelog();
    assert!(log.starts_with("1.0.2 (") && log.contains("\n1.0.1 ("), "{log}");
    repo.in_order();
    repo.no_branches_left();
}

#[test]
fn the_same_command_picks_up_the_pull_request_it_left() {
    let repo = Repo::new("late");
    let job = repo.mod_job("Orbs", b"a new orb");
    repo.hub.checks.set(Checks::Running);
    let said = repo.publish(&job).unwrap_err();
    assert!(
        said.contains("NOT live yet") && said.contains("same command"),
        "{said}"
    );
    assert_eq!(repo.hub.looks.get(), PATIENCE);
    repo.in_order();

    repo.hub.checks.set(Checks::Pass);
    assert_eq!(repo.publish(&job).unwrap(), 2);
    assert_eq!(repo.hub.prs.borrow().len(), 1);
    repo.in_order();
    repo.no_branches_left();

    // GitHub merged it while nothing was waiting
    let job = repo.mod_job("Orbs", b"a third orb");
    repo.hub.checks.set(Checks::Running);
    repo.publish(&job).unwrap_err();
    repo.hub.checks.set(Checks::Pass);
    repo.hub.status(2).unwrap();
    assert_eq!(repo.publish(&job).unwrap(), 3);
    assert_eq!(repo.hub.prs.borrow().len(), 2);
    repo.in_order();
    repo.no_branches_left();
}

#[test]
fn a_check_that_fails_only_because_main_moved_is_not_the_end() {
    let repo = Repo::new("moved");
    repo.hub.main_moves.set(true);
    repo.publish(&repo.mod_job("Orbs", b"a new orb")).unwrap();
    assert_eq!(repo.number(), "1.0.1");
    repo.in_order();
    repo.no_branches_left();
}

#[test]
fn mods_with_like_names_do_not_share_a_pull_request() {
    let repo = Repo::new("like");
    repo.hub.checks.set(Checks::Fail);
    for name in ["Red dot", "Red-dot"] {
        let file = repo.root.join("dot.vpk");
        std::fs::write(&file, vpk(name.as_bytes())).unwrap();
        let new = NewMod {
            name: name.into(),
            category: "qol".into(),
            short: "A dot.".into(),
            tab: None,
        };
        repo.publish(&repo.job(Change::New { new, file })).unwrap_err();
    }
    assert_eq!(repo.hub.prs.borrow().len(), 2);
}

#[test]
fn a_pull_request_that_fell_behind_takes_main_in() {
    let repo = Repo::new("behind");
    let orbs = repo.mod_job("Orbs", b"a new orb");
    repo.hub.checks.set(Checks::Running);
    repo.publish(&orbs).unwrap_err();
    // another mod goes out first; both lists carry the number 2
    repo.hub.checks.set(Checks::Pass);
    assert_eq!(repo.publish(&repo.mod_job("HUD++", b"a new HUD")).unwrap(), 2);
    assert_eq!(repo.publish(&orbs).unwrap(), 3);
    assert_eq!(repo.on_main("pak01_dir.vpk"), vpk(b"a new orb").len());
    assert_eq!(repo.on_main("pak02_dir.vpk"), vpk(b"a new HUD").len());
    assert_eq!(repo.number(), "1.0.2");
    repo.in_order();
    repo.no_branches_left();
}

#[test]
fn a_change_to_pack_made_on_github_is_not_written_over() {
    let repo = Repo::new("theirs");
    let orbs = repo.mod_job("Orbs", b"a new orb");
    repo.hub.checks.set(Checks::Running);
    repo.publish(&orbs).unwrap_err();
    repo.pushed_there("ship/pak01-orbs", "pack/extra.cfg", "theirs");
    let theirs = repo.remote(&["rev-parse", "ship/pak01-orbs"]);
    repo.hub.checks.set(Checks::Pass);
    repo.publish(&repo.mod_job("HUD++", b"a new HUD")).unwrap();

    let said = repo.publish(&orbs).unwrap_err();
    assert!(
        said.contains("changed on GitHub") && said.contains("stays open"),
        "{said}"
    );
    assert_eq!(repo.remote(&["rev-parse", "ship/pak01-orbs"]), theirs);
    assert_eq!(repo.hub.prs.borrow()[0].1, State::Open);
    repo.in_order();
}

#[test]
fn edits_by_hand_are_carried_along_and_never_lost() {
    let repo = Repo::new("config");
    let video = repo.dir.join("pack/video.txt");
    let extra = repo.dir.join("pack/extra.cfg");
    std::fs::write(&video, "by hand\r\n").unwrap();
    std::fs::write(&extra, "new\r\n").unwrap();
    let job = repo.job(Change::Config);
    let intact = || {
        assert_eq!(std::fs::read_to_string(&video).unwrap(), "by hand\r\n");
        assert_eq!(std::fs::read_to_string(&extra).unwrap(), "new\r\n");
    };

    repo.hub.checks.set(Checks::Fail);
    let said = repo.publish(&job).unwrap_err();
    assert!(said.contains("The change is NOT live"), "{said}");
    intact();
    assert_eq!(repo.branches(), "ship/configs");

    repo.hub.checks.set(Checks::Running);
    repo.publish(&job).unwrap_err();
    intact();
    repo.hub.checks.set(Checks::Pass);
    repo.publish(&job).unwrap();
    intact();
    assert_eq!(repo.remote(&["show", "main:pack/video.txt"]), "by hand");
    assert_eq!(repo.remote(&["show", "main:pack/extra.cfg"]), "new");
    assert_eq!(git(&repo.dir, &["status", "--porcelain"]), "");
    assert_eq!(repo.hub.prs.borrow().len(), 1);
    assert_eq!(repo.number(), "1.0.1");
    repo.in_order();
    repo.no_branches_left();
}

#[test]
fn a_config_change_never_takes_back_what_main_got_meanwhile() {
    let repo = Repo::new("clash");
    std::fs::write(repo.dir.join("pack/video.txt"), "mine\r\n").unwrap();
    let job = repo.job(Change::Config);
    repo.hub.checks.set(Checks::Running);
    repo.publish(&job).unwrap_err();
    // another change to the same file reaches main first
    repo.pushed_there("main", "pack/video.txt", "theirs\r\n");
    let main = repo.remote(&["rev-parse", "main"]);
    repo.hub.checks.set(Checks::Pass);
    let said = repo.publish(&job).unwrap_err();
    assert!(
        said.contains("pack/video.txt") && said.contains("stays open"),
        "{said}"
    );
    assert_eq!(repo.remote(&["rev-parse", "main"]), main);
    assert_eq!(
        std::fs::read_to_string(repo.dir.join("pack/video.txt")).unwrap(),
        "mine\r\n"
    );
}

#[test]
fn edits_merged_while_nothing_waited_do_not_block_the_next_ones() {
    let repo = Repo::new("settled");
    std::fs::write(repo.dir.join("pack/video.txt"), "first\r\n").unwrap();
    repo.hub.checks.set(Checks::Running);
    repo.publish(&repo.job(Change::Config)).unwrap_err();
    repo.hub.checks.set(Checks::Pass);
    repo.hub.status(1).unwrap();

    std::fs::write(repo.dir.join("pack/autoexec.cfg"), "second\r\n").unwrap();
    repo.publish(&repo.job(Change::Config)).unwrap();
    assert_eq!(repo.hub.prs.borrow().len(), 2);
    assert_eq!(repo.remote(&["show", "main:pack/video.txt"]), "first");
    assert_eq!(repo.remote(&["show", "main:pack/autoexec.cfg"]), "second");
    assert_eq!(repo.number(), "1.0.2");
    assert_eq!(git(&repo.dir, &["status", "--porcelain"]), "");
    repo.in_order();
}

#[test]
fn a_new_mod_or_choice_raises_the_minor_number() {
    let repo = Repo::new("minor");
    repo.publish(&repo.mod_job("Orbs", b"a new orb")).unwrap();
    assert_eq!(repo.number(), "1.0.1");

    let file = repo.root.join("new.vpk");
    std::fs::write(&file, vpk(b"another")).unwrap();
    let new = NewMod {
        name: "Bright".into(),
        category: "qol".into(),
        short: "Brighter.".into(),
        tab: None,
    };
    repo.publish(&repo.job(Change::New {
        new,
        file: file.clone(),
    }))
    .unwrap();
    assert_eq!(repo.number(), "1.1.0");

    let names = Label {
        label: Some("Loud".into()),
        ..Label::default()
    };
    let choice = |data: &[u8]| {
        std::fs::write(&file, vpk(data)).unwrap();
        repo.job(Change::Mod {
            which: "Orbs".into(),
            file: file.clone(),
            variant: Some(("loud".into(), names.clone())),
        })
    };
    repo.publish(&choice(b"loud")).unwrap();
    assert_eq!(repo.number(), "1.2.0");
    // a new file for a choice it has is a changed mod
    repo.publish(&choice(b"louder")).unwrap();
    assert_eq!(repo.number(), "1.2.1");
    let log = repo.changelog();
    assert!(
        log.starts_with("1.2.1 (") && log.contains("- Bright: Better"),
        "{log}"
    );
    repo.in_order();
    repo.no_branches_left();
}

#[test]
fn a_config_change_takes_the_number_it_is_given() {
    let repo = Repo::new("number");
    let edit = |text: &str| std::fs::write(repo.dir.join("pack/video.txt"), text).unwrap();
    edit("one\r\n");
    let mut job = repo.job(Change::Config);
    job.bump = None;
    let said = repo.publish(&job).unwrap_err();
    assert!(said.contains("--bump"), "{said}");
    assert!(repo.hub.prs.borrow().is_empty());

    job.bump = Some(Bump::Minor);
    repo.publish(&job).unwrap();
    assert_eq!(repo.number(), "1.1.0");

    // a number set by hand in manifest.json is kept
    edit("two\r\n");
    let path = repo.dir.join("pack/manifest.json");
    let text = std::fs::read_to_string(&path)
        .unwrap()
        .replace("1.1.0 (", "2.0.0 (");
    std::fs::write(&path, text).unwrap();
    job.bump = None;
    repo.publish(&job).unwrap();
    assert_eq!(repo.number(), "2.0.0");
    assert!(repo.changelog().starts_with("2.0.0 ("));
    repo.in_order();

    // his own manifest edit, without a number: dlp-ship writes one into it, and the folder still ends up clean
    let text = std::fs::read_to_string(&path)
        .unwrap()
        .replace("A HUD.", "The HUD.");
    std::fs::write(&path, text).unwrap();
    job.bump = Some(Bump::Patch);
    repo.publish(&job).unwrap();
    assert_eq!(repo.number(), "2.0.1");
    assert_eq!(git(&repo.dir, &["status", "--porcelain"]), "");
    repo.in_order();
    repo.no_branches_left();
}

#[test]
fn a_new_list_goes_through_a_pull_request_too() {
    let repo = Repo::new("reindex");
    let index = publish::reindex(&repo.git, None, None, true, &repo.hub).unwrap();
    assert_eq!(index.serial, 2);
    repo.in_order();
    repo.no_branches_left();
}

#[test]
fn commits_that_github_does_not_have_stop_it() {
    let repo = Repo::new("ahead");
    std::fs::write(repo.dir.join("note.txt"), "x").unwrap();
    git(&repo.dir, &["add", "note.txt"]);
    git(&repo.dir, &["commit", "-qm", "local"]);
    let said = repo.publish(&repo.mod_job("Orbs", b"a new orb")).unwrap_err();
    assert!(said.contains("commits that GitHub does not have"), "{said}");
    assert!(repo.hub.prs.borrow().is_empty());
}

/// An open pull request that a failed check has left with a first orb, and the job with a better one. Somebody
/// presses Merge while dlp-ship is publishing that.
fn merged_under_its_feet(name: &str) -> (Repo, Job) {
    let repo = Repo::new(name);
    repo.hub.checks.set(Checks::Fail);
    repo.publish(&repo.mod_job("Orbs", b"a first orb")).unwrap_err();
    repo.hub.checks.set(Checks::Pass);
    let better = repo.mod_job("Orbs", b"a better orb, longer");
    repo.hub.pressed.set(true);
    (repo, better)
}

#[test]
fn merged_before_the_new_file_arrived_is_not_live() {
    for squash in [false, true] {
        let (repo, better) = merged_under_its_feet(&format!("pressed, {squash}"));
        repo.hub.squash.set(squash);
        let said = repo.publish(&better).unwrap_err();
        assert!(
            said.contains("The mod is NOT live") && said.contains("same command"),
            "{said}"
        );
        assert_eq!(repo.on_main("pak01_dir.vpk"), vpk(b"a first orb").len());

        repo.publish(&better).unwrap();
        assert_eq!(repo.on_main("pak01_dir.vpk"), vpk(b"a better orb, longer").len());
        assert_eq!(repo.hub.prs.borrow().len(), 2);
        if !squash {
            repo.in_order();
        }
        repo.no_branches_left();
    }
}

// After that merge the same command cannot do it for these two, so the message says what does.

#[test]
fn newer_edits_merged_too_late_are_told_how_to_publish_them() {
    let repo = Repo::new("edited twice");
    let video = repo.dir.join("pack/video.txt");
    std::fs::write(&video, "first\r\n").unwrap();
    repo.hub.checks.set(Checks::Fail);
    repo.publish(&repo.job(Change::Config)).unwrap_err();
    repo.hub.checks.set(Checks::Pass);
    std::fs::write(&video, "second\r\n").unwrap();
    repo.merge_late("ship/configs");
    let said = repo.publish(&repo.job(Change::Config)).unwrap_err();
    assert!(
        said.contains("The change is NOT live") && said.contains("git checkout -- pack"),
        "{said}"
    );

    // as it says: the edited file moved away, main taken, the edit made again
    std::fs::remove_file(&video).unwrap();
    git(&repo.dir, &["checkout", "-q", "--", "pack"]);
    git(&repo.dir, &["pull", "-q"]);
    std::fs::write(&video, "second\r\n").unwrap();
    repo.publish(&repo.job(Change::Config)).unwrap();
    assert_eq!(repo.remote(&["show", "main:pack/video.txt"]), "second");
    repo.in_order();
}

#[test]
fn a_newer_file_of_a_new_mod_merged_too_late_is_given_to_that_mod() {
    let repo = Repo::new("new twice");
    let new = |which: &str, data: &[u8]| {
        let file = repo.root.join(format!("{which}.vpk"));
        std::fs::write(&file, vpk(data)).unwrap();
        let new = NewMod {
            name: "Bright".into(),
            category: "qol".into(),
            short: "Brighter.".into(),
            tab: None,
        };
        repo.job(Change::New { new, file })
    };
    repo.hub.checks.set(Checks::Fail);
    repo.publish(&new("first", b"a first one")).unwrap_err();
    repo.hub.checks.set(Checks::Pass);
    let newer = b"a newer one, longer";
    let branch = repo.branches();
    repo.merge_late(branch.trim());
    let said = repo.publish(&new("newer", newer)).unwrap_err();
    assert!(
        said.contains("NOT live") && said.contains("--mod \"Bright\""),
        "{said}"
    );

    repo.publish(&repo.mod_job("Bright", newer)).unwrap();
    assert_eq!(repo.on_main("pak14_dir.vpk"), vpk(newer).len());
    repo.in_order();
}

#[test]
fn a_run_that_never_saw_that_merge_does_not_call_it_live_later() {
    let (repo, better) = merged_under_its_feet("unseen");
    // GitHub does not answer, and the run ends without knowing how it went
    repo.hub.silent.set(true);
    let said = repo.publish(&better).unwrap_err();
    assert!(said.contains("NOT live yet"), "{said}");
    repo.hub.silent.set(false);

    repo.publish(&better).unwrap();
    assert_eq!(repo.on_main("pak01_dir.vpk"), vpk(b"a better orb, longer").len());
    assert_eq!(repo.hub.prs.borrow().len(), 2);
    repo.in_order();
    repo.no_branches_left();
}

#[test]
fn squashed_by_hand_is_live_all_the_same() {
    let repo = Repo::new("squashed");
    let job = repo.mod_job("Orbs", b"a new orb");
    repo.hub.checks.set(Checks::Running);
    repo.publish(&job).unwrap_err();
    repo.hub.squash.set(true);
    repo.hub.merge(1);
    // players fetch the files by the commit mods.json names, which GitHub keeps: it is live
    assert_eq!(repo.publish(&job).unwrap(), 2);
    assert_eq!(repo.on_main("pak01_dir.vpk"), vpk(b"a new orb").len());
    assert_eq!(repo.hub.prs.borrow().len(), 1);
    repo.no_branches_left();
}

#[test]
fn squashed_after_main_had_moved_is_live_all_the_same() {
    let repo = Repo::new("moved and squashed");
    repo.hub.main_moves.set(true);
    repo.hub.squash.set(true);
    repo.publish(&repo.mod_job("Orbs", b"a new orb")).unwrap();
    assert_eq!(repo.on_main("pak01_dir.vpk"), vpk(b"a new orb").len());
    assert_eq!(repo.hub.prs.borrow().len(), 1);
    repo.no_branches_left();
}

/// Squashed, main holds none of the commits dlp-ship pushed, and the pull request was at another one.
#[test]
fn changed_by_hand_and_squashed_while_waiting_is_live() {
    for by_hand in BY_HAND {
        let repo = Repo::new(&format!("waiting, {by_hand:?}"));
        repo.hub.by_hand.set(Some(by_hand));
        let done = repo.publish(&repo.mod_job("Orbs", b"a new orb"));
        assert_eq!(done, Ok(2), "{by_hand:?}");
        assert_eq!(repo.on_main("pak01_dir.vpk"), vpk(b"a new orb").len());
        assert_eq!(repo.hub.prs.borrow().len(), 1);
        repo.no_branches_left();
    }
}

#[test]
fn changed_by_hand_and_squashed_while_nothing_waited_is_live() {
    for by_hand in BY_HAND {
        let repo = Repo::new(&format!("not waiting, {by_hand:?}"));
        let job = repo.mod_job("Orbs", b"a new orb");
        repo.hub.checks.set(Checks::Running);
        repo.publish(&job).unwrap_err();
        repo.hub.squash_after(1, by_hand);
        assert_eq!(repo.publish(&job), Ok(2), "{by_hand:?}");
        assert_eq!(repo.on_main("pak01_dir.vpk"), vpk(b"a new orb").len());
        assert_eq!(repo.hub.prs.borrow().len(), 1);
        repo.no_branches_left();
    }
}

/// "Update with rebase" on GitHub: the same change under another commit.
#[test]
fn a_branch_rewritten_on_github_is_live_once_merged() {
    let repo = Repo::new("rewritten");
    let job = repo.mod_job("Orbs", b"a new orb");
    repo.hub.checks.set(Checks::Running);
    repo.publish(&job).unwrap_err();
    repo.hub.on(&["fetch", "-q", "origin"]);
    repo.hub
        .on(&["checkout", "-q", "-B", "work", "origin/ship/pak01-orbs"]);
    repo.hub.on(&["commit", "-q", "--amend", "-m", "rebased"]);
    repo.hub
        .on(&["push", "-q", "--force", "origin", "work:ship/pak01-orbs"]);
    repo.hub.checks.set(Checks::Pass);
    assert_eq!(repo.publish(&job).unwrap(), 2);
    repo.in_order();
    repo.no_branches_left();
}

const HUD: [&str; 2] = ["mod-hud/off", "mod-hud/on"];

#[test]
fn pictures_go_out_and_edits_by_hand_stay_home() {
    let repo = Repo::new("pictures");
    let video = repo.dir.join("pack/video.txt");
    std::fs::write(&video, "not finished\r\n").unwrap();
    let list = repo.pictures("shots", &HUD).unwrap();
    assert_eq!((list.serial, list.files.len()), (1, 2));
    let own = vec!["addons/pak02_dir.vpk".to_string()];
    assert_eq!(
        repo.listed(),
        [
            ("mod-hud/off.webp".into(), vec![]),
            ("mod-hud/on.webp".into(), own)
        ]
    );
    // the pack is as it was, for the players and in the folder
    assert_eq!(repo.number(), "1.0.0");
    assert_eq!(repo.remote(&["show", "main:pack/video.txt"]), "text");
    assert_eq!(std::fs::read_to_string(&video).unwrap(), "not finished\r\n");
    assert_eq!(git(&repo.dir, &["status", "--porcelain"]), "M pack/video.txt");
    repo.no_branches_left();

    let off = Off {
        all: true,
        rows: Vec::new(),
    };
    let list = previews::publish(&repo.git, None, off, true, &repo.hub).unwrap();
    assert_eq!((list.serial, list.files.len()), (2, 0));
    assert!(!repo.dir.join("previews").exists());
    repo.in_order();
}

#[test]
fn rows_published_side_by_side_both_arrive() {
    let repo = Repo::new("two rows");
    repo.hub.checks.set(Checks::Running);
    let hud = || repo.pictures("hud", &HUD);
    hud().unwrap_err();
    repo.hub.checks.set(Checks::Pass);
    // two lists with the number 1, which git cannot merge
    repo.pictures("farz", &["farz/6000", "farz/default"]).unwrap();
    assert_eq!(repo.hub.prs.borrow().len(), 2);
    hud().unwrap();
    assert_eq!(repo.hub.prs.borrow().len(), 2);
    let names: Vec<String> = repo.listed().into_iter().map(|f| f.0).collect();
    assert_eq!(
        names,
        [
            "farz/6000.webp",
            "farz/default.webp",
            "mod-hud/off.webp",
            "mod-hud/on.webp"
        ]
    );
    repo.in_order();
    repo.no_branches_left();
}

#[test]
fn a_changed_mod_asks_whether_its_pictures_still_show_it() {
    let repo = Repo::new("looks");
    repo.pictures("shots", &[&HUD[..], &["farz/6000", "farz/default"]].concat())
        .unwrap();
    // a mod without pictures: nobody is asked, and their list stays
    repo.publish(&repo.mod_job("Orbs", b"a new orb")).unwrap();
    let list = |key: &str| {
        let list: Value = serde_json::from_str(&repo.remote(&["show", "main:previews.json"])).unwrap();
        list[key].clone()
    };
    assert_eq!(list("serial"), 1);

    let mut job = repo.mod_job("HUD++", b"a new HUD");
    let main = repo.remote(&["rev-parse", "main"]);
    let said = repo.publish(&job).unwrap_err();
    assert!(
        said.contains("mod-hud") && said.contains("--looks same") && !said.contains("farz"),
        "{said}"
    );
    assert_eq!(repo.remote(&["rev-parse", "main"]), main);
    assert_eq!(repo.branches(), "");

    let before = list("files");
    job.looks = Some(Looks::Same);
    repo.publish(&job).unwrap();
    let after = list("files");
    assert_eq!(list("serial"), 2);
    assert_eq!(repo.listed().len(), 4);
    let hud = |files: &Value| files.as_array().unwrap().last().unwrap().clone();
    assert_eq!(hud(&before)["sha256"], hud(&after)["sha256"]);
    assert_ne!(hud(&before)["with"], hud(&after)["with"]);
    repo.in_order();

    // the other answer for the same file goes into the pull request that is still open
    let mut job = repo.mod_job("HUD++", b"a quite different HUD");
    job.looks = Some(Looks::Same);
    repo.hub.checks.set(Checks::Running);
    repo.publish(&job).unwrap_err();
    job.looks = Some(Looks::Different);
    repo.publish(&job).unwrap_err();
    repo.hub.checks.set(Checks::Pass);
    repo.publish(&job).unwrap();
    let names: Vec<String> = repo.listed().into_iter().map(|f| f.0).collect();
    assert_eq!(names, ["farz/6000.webp", "farz/default.webp"]);
    assert!(!repo.dir.join("previews/mod-hud").exists());
    repo.in_order();
    repo.no_branches_left();
}

#[test]
fn pictures_of_a_mod_that_changed_meanwhile_wait_for_a_look() {
    let repo = Repo::new("overtaken");
    repo.hub.checks.set(Checks::Running);
    repo.pictures("shots", &HUD).unwrap_err();
    // the change to the mod they show, made elsewhere, reaches main while dlp-ship waits
    git(
        &repo.root,
        &["clone", "-q", repo.hub.remote.to_str().unwrap(), "other"],
    );
    let other = repo.root.join("other");
    git(&other, &["config", "user.name", "tester"]);
    git(&other, &["config", "user.email", "tester@example.invalid"]);
    let mut job = repo.mod_job("HUD++", b"a new HUD");
    job.push = false;
    publish::publish(&Git::new(&other).unwrap(), &job, &repo.hub).unwrap();
    git(&other, &["push", "-q", "origin", "main:later"]);
    *repo.hub.arrives.borrow_mut() = Some("later".into());

    repo.hub.checks.set(Checks::Pass);
    let said = repo.pictures("shots", &HUD).unwrap_err();
    assert!(
        said.contains("Look at them in the game") && said.contains("stays open"),
        "{said}"
    );
    assert_eq!(repo.hub.prs.borrow()[0].1, State::Open);
    assert_eq!(repo.number(), "1.0.1");
    // looked at, and sent again
    repo.pictures("shots", &HUD).unwrap();
    assert_eq!(repo.listed().len(), 2);
    repo.in_order();
    repo.no_branches_left();
}

#[test]
fn a_picture_changed_on_github_is_not_written_over() {
    let repo = Repo::new("their picture");
    repo.hub.checks.set(Checks::Running);
    let hud = || repo.pictures("hud", &HUD);
    hud().unwrap_err();
    let branch = repo.branches();
    repo.pushed_there(&branch, "previews/mod-hud/more.webp", "theirs");
    let theirs = repo.remote(&["rev-parse", &branch]);
    repo.hub.checks.set(Checks::Pass);
    repo.publish(&repo.mod_job("Orbs", b"a new orb")).unwrap();
    let said = hud().unwrap_err();
    assert!(
        said.contains("changed on GitHub") && said.contains("stays open"),
        "{said}"
    );
    assert_eq!(repo.remote(&["rev-parse", &branch]), theirs);
}

#[test]
fn a_new_list_for_a_pack_that_was_changed_without_it() {
    let repo = Repo::new("squashed");
    repo.pictures("shots", &HUD).unwrap();
    // someone merges another HUD by hand, with none of the lists
    let there = &repo.hub.merger;
    repo.hub.on(&["fetch", "-q", "origin"]);
    repo.hub.on(&["checkout", "-q", "-B", "main", "origin/main"]);
    pack::store(&there.join("pack"), "addons/pak02_dir.vpk", &vpk(b"by hand")).unwrap();
    repo.hub.on(&["commit", "-qam", "by hand"]);
    repo.hub.on(&["push", "-q", "origin", "main"]);

    let run = |looks| publish::reindex(&repo.git, None, looks, true, &repo.hub);
    let said = run(None).unwrap_err();
    assert!(said.contains("--looks same"), "{said}");
    assert_eq!(repo.branches(), "");
    run(Some(Looks::Different)).unwrap();
    assert_eq!(repo.listed(), []);
    repo.in_order();
    repo.no_branches_left();
}

/// The oldest app that may take the pack is part of what was asked: a command with another one is not taken for the
/// one whose pull request is still waiting.
#[test]
fn another_minimum_app_is_another_command() {
    let repo = Repo::new("minapp");
    let new_list =
        |min: &str| publish::reindex(&repo.git, Some(min), None, true, &repo.hub).map(|i| i.min_app);
    repo.hub.checks.set(Checks::Running);
    new_list("2.6.0").unwrap_err();
    new_list("2.7.0").unwrap_err();
    repo.hub.checks.set(Checks::Pass);
    assert_eq!(new_list("2.7.0"), Ok("2.7.0".to_string()));
}
