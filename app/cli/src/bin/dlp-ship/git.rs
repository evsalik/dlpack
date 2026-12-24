//! The git on this PC, run on the repository being published.
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub struct Git {
    program: PathBuf,
    pub repo: PathBuf,
}

pub fn works(program: &Path) -> bool {
    Command::new(program)
        .arg("--version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

/// DLP_GIT, git on the PATH, or a git in one of the usual folders.
fn find() -> Option<PathBuf> {
    if let Some(named) = std::env::var_os("DLP_GIT") {
        return Some(named.into());
    }
    let mut tries = vec![PathBuf::from("git")];
    let var = |name: &str| std::env::var_os(name).map(PathBuf::from);
    if let Some(dir) = var("ProgramFiles") {
        tries.push(dir.join("Git").join("cmd").join("git.exe"));
    }
    if let Some(dir) = var("LOCALAPPDATA") {
        tries.push(dir.join("Programs").join("Git").join("cmd").join("git.exe"));
    }
    // a portable git under the user's own tools folder
    if let Some(tools) = var("USERPROFILE").map(|d| d.join("tools")) {
        tries.push(tools.join("cmd").join("git.exe"));
        for entry in std::fs::read_dir(&tools).into_iter().flatten().flatten() {
            tries.push(entry.path().join("cmd").join("git.exe"));
        }
    }
    tries.into_iter().find(|p| works(p))
}

impl Git {
    pub fn new(repo: &Path) -> Result<Git, String> {
        let program = find().ok_or("git was not found on this PC.")?;
        Ok(Git {
            program,
            repo: repo.to_path_buf(),
        })
    }

    /// The same git on another working folder of the repository.
    pub fn at(&self, dir: &Path) -> Git {
        Git {
            program: self.program.clone(),
            repo: dir.to_path_buf(),
        }
    }

    fn command(&self) -> Command {
        let mut c = Command::new(&self.program);
        c.arg("-C")
            .arg(&self.repo)
            .args(["-c", "commit.gpgsign=false", "-c", "core.quotepath=false"]);
        c
    }

    /// Runs git and gives what it printed. An error carries what git said.
    pub fn bytes(&self, args: &[&str]) -> Result<Vec<u8>, String> {
        let out = self
            .command()
            .args(args)
            .output()
            .map_err(|e| format!("git did not start: {e}"))?;
        if !out.status.success() {
            let said = String::from_utf8_lossy(&out.stderr);
            return Err(format!("git {} failed: {}", args[0], said.trim()));
        }
        Ok(out.stdout)
    }

    pub fn run(&self, args: &[&str]) -> Result<String, String> {
        let out = self.bytes(args)?;
        Ok(String::from_utf8_lossy(&out).trim_end().to_string())
    }

    /// Whether git answers yes (ends with 0).
    pub fn yes(&self, args: &[&str]) -> bool {
        self.command()
            .args(args)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
    }

    /// Git with its output shown, for pull and push: they can take a while and ask for a password.
    pub fn shown(&self, args: &[&str]) -> Result<(), String> {
        let status = self
            .command()
            .args(args)
            .status()
            .map_err(|e| format!("git did not start: {e}"))?;
        status
            .success()
            .then_some(())
            .ok_or_else(|| format!("git {} failed.", args[0]))
    }

    /// Today on this PC, as git dates a commit: "2026-12-23" and "23 Dec".
    pub fn today(&self) -> Result<(String, String), String> {
        // a commit that no branch holds, made for its date alone
        let commit = self.run(&["commit-tree", "HEAD^{tree}", "-m", "date"])?;
        let said = self.run(&[
            "show",
            "-s",
            "--date=format:%Y-%m-%d/%d %b",
            "--format=%cd",
            &commit,
        ])?;
        let (date, day) = said.split_once('/').ok_or("git gave an odd date.")?;
        Ok((date.into(), day.trim_start_matches('0').into()))
    }

    /// What `folder` holds in `commit`, as git's own number for it. None: it is not there.
    pub fn tree(&self, commit: &str, folder: &str) -> Option<String> {
        self.run(&["rev-parse", "--verify", "-q", &format!("{commit}:{folder}")])
            .ok()
    }

    /// The commit a list names for `folder`: the newest one that changed it.
    pub fn pin(&self, folder: &str) -> Result<String, String> {
        let commit = self.run(&["log", "-1", "--format=%H", "--", folder])?;
        // after a merge of two changes, that commit may hold only one of them
        if commit.is_empty() || self.tree(&commit, folder) != self.tree("HEAD", folder) {
            return self.run(&["rev-parse", "HEAD"]);
        }
        Ok(commit)
    }

    /// Whether this is the full name of a commit that the newest one is built on.
    pub fn in_history(&self, commit: &str) -> bool {
        commit.len() == 40
            && commit.chars().all(|c| c.is_ascii_hexdigit())
            && self.yes(&["cat-file", "-e", &format!("{commit}^{{commit}}")])
            && self.yes(&["merge-base", "--is-ancestor", commit, "HEAD"])
    }

    /// The bytes of every file under `folder` in `commit`, by their path below that folder.
    pub fn files(&self, commit: &str, folder: &str) -> Result<Vec<(String, Vec<u8>)>, String> {
        let list = self.bytes(&["ls-tree", "-r", "-z", "--full-tree", commit, "--", folder])?;
        let mut entries = Vec::new();
        for line in list.split(|b| *b == 0).filter(|l| !l.is_empty()) {
            let line = String::from_utf8_lossy(line);
            let (info, path) = line.split_once('\t').ok_or("git ls-tree gave an odd line.")?;
            let oid = info.split(' ').nth(2).ok_or("git ls-tree gave an odd line.")?;
            let path = path.strip_prefix(folder).and_then(|p| p.strip_prefix('/'));
            entries.push((oid.to_string(), path.unwrap_or_default().to_string()));
        }
        let mut child = self
            .command()
            .args(["cat-file", "--batch"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|e| format!("git did not start: {e}"))?;
        let ask: String = entries.iter().map(|(oid, _)| format!("{oid}\n")).collect();
        let mut stdin = child.stdin.take().ok_or("git has no input.")?;
        let writer = std::thread::spawn(move || stdin.write_all(ask.as_bytes()));
        let out = child.wait_with_output().map_err(|e| e.to_string())?;
        let _ = writer.join();
        let mut at = 0;
        let mut files = Vec::new();
        for (_, path) in entries {
            let cut = || "git cat-file gave less than asked.".to_string();
            let rest = out.stdout.get(at..).ok_or_else(cut)?;
            let end = rest.iter().position(|b| *b == b'\n').ok_or_else(cut)?;
            let head = String::from_utf8_lossy(&rest[..end]);
            let size: usize = head
                .rsplit(' ')
                .next()
                .and_then(|n| n.parse().ok())
                .ok_or_else(cut)?;
            let body = rest.get(end + 1..end + 1 + size).ok_or_else(cut)?;
            files.push((path, body.to_vec()));
            at += end + 1 + size + 1;
        }
        Ok(files)
    }
}
