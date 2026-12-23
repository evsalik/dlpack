//! Publishing through a pull request, against a stand-in for GitHub that merges in a repository on this PC.
use crate::git::Git;
use crate::pack;
use crate::publish::{self, Change, Job};
use crate::ship::{Hub, LOOKS, Pr, State, Status};
use serde_json::json;
use std::cell::{Cell, RefCell};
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

/// What the checks on GitHub say.
#[derive(Clone, Copy, PartialEq)]
enum Checks {
    Pass,
    Fail,
    Running,
}

struct FakeHub {
    /// The bare repository, and a clone of it that does the merging.
    remote: PathBuf,
    merger: PathBuf,
    checks: Cell<Checks>,
    /// Every pull request: its branch and state. The number is the place in the list, from 1.
    prs: RefCell<Vec<(String, State)>>,
    auto: RefCell<Option<String>>,
    looks: Cell<u32>,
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
        self.on(&["checkout", "-q", "-B", "main", "origin/main"]);
        self.on(&["merge", "-q", "--no-ff", "--no-edit", &format!("origin/{branch}")]);
        self.on(&["push", "-q", "origin", "main"]);
        self.prs.borrow_mut()[number as usize - 1].1 = State::Merged;
    }
}

impl Hub for FakeHub {
    fn ready(&self) -> Result<(), String> {
        Ok(())
    }

    fn find(&self, branch: &str) -> Result<Option<Pr>, String> {
        let prs = self.prs.borrow();
        Ok(prs.iter().rposition(|p| p.0 == branch).map(|i| Pr {
            number: i as u64 + 1,
            url: format!("https://example.invalid/pull/{}", i + 1),
            state: prs[i].1,
        }))
    }

    fn create(&self, branch: &str, _title: &str, _body: &str) -> Result<(), String> {
        self.prs.borrow_mut().push((branch.to_string(), State::Open));
        Ok(())
    }

    fn auto_merge(&self, _number: u64, head: &str) -> Result<(), String> {
        *self.auto.borrow_mut() = Some(head.to_string());
        Ok(())
    }

    fn status(&self, number: u64) -> Result<Status, String> {
        let branch = self.branch(number);
        let behind = !self.up_to_date(&branch);
        let armed = self.auto.borrow().as_deref() == Some(&*git(&self.remote, &["rev-parse", &branch]));
        if !behind && armed && self.checks.get() == Checks::Pass {
            self.merge(number);
        }
        Ok(Status {
            state: self.prs.borrow()[number as usize - 1].1,
            behind,
            failed: (self.checks.get() == Checks::Fail).then(|| {
                (
                    "app lint and tests".into(),
                    "https://example.invalid/run/7".into(),
                )
            }),
        })
    }

    fn close(&self, number: u64) -> Result<(), String> {
        git(&self.remote, &["branch", "-q", "-D", &self.branch(number)]);
        self.prs.borrow_mut()[number as usize - 1].1 = State::Closed;
        Ok(())
    }

    fn pause(&self) {
        self.looks.set(self.looks.get() + 1);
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
        let manifest = json!({ "version": "1.0 (1 Jan)", "categories": [{ "id": "qol", "name": "QoL" }], "mods": [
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
        write("pack/CHANGELOG.txt", b"1.0 (1 Jan)\n- first\n");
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
fn a_failed_check_publishes_nothing() {
    let repo = Repo::new("failed");
    let before = repo.remote(&["rev-parse", "main"]);
    repo.hub.checks.set(Checks::Fail);
    let said = repo.publish(&repo.mod_job("Orbs", b"a new orb")).unwrap_err();
    for part in ["app lint and tests", "https://example.invalid/run/7", "NOT live"] {
        assert!(said.contains(part), "{said}");
    }
    assert_eq!(repo.remote(&["rev-parse", "main"]), before);
    assert_eq!(git(&repo.dir, &["rev-parse", "HEAD"]), before);
    assert_eq!(repo.hub.prs.borrow()[0].1, State::Closed);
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
    assert_eq!(repo.hub.looks.get(), LOOKS);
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
    repo.in_order();
    repo.no_branches_left();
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
    repo.no_branches_left();

    repo.hub.checks.set(Checks::Running);
    repo.publish(&job).unwrap_err();
    intact();
    repo.hub.checks.set(Checks::Pass);
    repo.publish(&job).unwrap();
    intact();
    assert_eq!(repo.remote(&["show", "main:pack/video.txt"]), "by hand");
    assert_eq!(repo.remote(&["show", "main:pack/extra.cfg"]), "new");
    assert_eq!(git(&repo.dir, &["status", "--porcelain"]), "");
    repo.in_order();
    repo.no_branches_left();
}

#[test]
fn a_new_list_goes_through_a_pull_request_too() {
    let repo = Repo::new("reindex");
    let index = publish::reindex(&repo.git, None, true, &repo.hub).unwrap();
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
