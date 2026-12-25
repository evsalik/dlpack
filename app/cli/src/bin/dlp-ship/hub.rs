//! GitHub through its command line tool, gh, run in the dlpack folder.
use crate::git::{Git, works};
use crate::ship::{Hub, Pr, State, Status};
use serde_json::Value;
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub struct Gh {
    repo: PathBuf,
    /// The gh to run, when it is not to be looked for.
    program: Option<PathBuf>,
    /// The pull request to merge once its checks pass, and the commit it must still be at.
    armed: RefCell<Option<(u64, String)>>,
}

/// The address git commits with here. A merge made on GitHub gets the account's own address unless it is named,
/// so it must be GitHub's no-reply one.
fn address(repo: &Path) -> Result<String, String> {
    let ident = Git::new(repo)?.run(&["var", "GIT_AUTHOR_IDENT"])?;
    ident
        .split_once('<')
        .and_then(|(_, rest)| rest.split_once('>'))
        .map(|(mail, _)| mail.to_string())
        .filter(|mail| mail.ends_with("@users.noreply.github.com"))
        .ok_or_else(|| {
            "git would commit with a real e-mail address here. Set your GitHub no-reply address first: git config \
             user.email <number>+<name>@users.noreply.github.com"
                .into()
        })
}

/// Whether GitHub would merge it now: open, every check it asks for passed, and still at the commit that was armed.
fn can_merge(v: &Value, head: &str) -> bool {
    let s = status_of(v);
    s.state == State::Open
        && s.failed.is_none()
        && s.head == head
        && matches!(v["mergeStateStatus"].as_str(), Some("CLEAN" | "HAS_HOOKS"))
}

/// DLP_GH, gh on the PATH, or a gh in one of the usual folders.
fn find_program() -> Option<PathBuf> {
    if let Some(named) = std::env::var_os("DLP_GH") {
        return Some(named.into());
    }
    let mut tries = vec![PathBuf::from("gh")];
    let var = |name: &str| std::env::var_os(name).map(PathBuf::from);
    for dir in ["ProgramFiles", "ProgramFiles(x86)"]
        .iter()
        .filter_map(|n| var(n))
    {
        tries.push(dir.join("GitHub CLI").join("gh.exe"));
    }
    if let Some(dir) = var("LOCALAPPDATA") {
        tries.push(dir.join("Programs").join("GitHub CLI").join("gh.exe"));
    }
    // a portable gh under the user's own tools folder
    if let Some(tools) = var("USERPROFILE").map(|d| d.join("tools")) {
        let inside = std::fs::read_dir(&tools)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path());
        for dir in std::iter::once(tools.clone()).chain(inside) {
            tries.push(dir.join("gh.exe"));
            tries.push(dir.join("bin").join("gh.exe"));
        }
    }
    tries.into_iter().find(|p| works(p))
}

fn state(v: &Value) -> State {
    match v["state"].as_str() {
        Some("MERGED") => State::Merged,
        Some("CLOSED") => State::Closed,
        _ => State::Open,
    }
}

/// What `gh pr view --json state,mergeStateStatus,statusCheckRollup,headRefOid` says.
fn status_of(v: &Value) -> Status {
    const BAD: [&str; 6] = [
        "FAILURE",
        "ERROR",
        "CANCELLED",
        "TIMED_OUT",
        "STARTUP_FAILURE",
        "ACTION_REQUIRED",
    ];
    // a check run has name, conclusion and detailsUrl; an older kind of status has context, state and targetUrl
    let either = |c: &Value, a: &str, b: &str| {
        c[a].as_str()
            .or_else(|| c[b].as_str())
            .unwrap_or_default()
            .to_string()
    };
    let failed = v["statusCheckRollup"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|c| BAD.contains(&either(c, "conclusion", "state").as_str()))
        .map(|c| (either(c, "name", "context"), either(c, "detailsUrl", "targetUrl")));
    Status {
        state: state(v),
        behind: matches!(v["mergeStateStatus"].as_str(), Some("BEHIND" | "DIRTY")),
        failed,
        head: v["headRefOid"].as_str().unwrap_or_default().to_string(),
    }
}

impl Gh {
    pub fn new(repo: &Path) -> Gh {
        Gh {
            repo: repo.to_path_buf(),
            program: None,
            armed: RefCell::default(),
        }
    }

    fn run(&self, args: &[&str]) -> Result<String, String> {
        let program =
            self.program.clone().or_else(find_program).ok_or(
                "GitHub's command line tool (gh) was not found. Install it, then run: gh auth login",
            )?;
        let out = Command::new(program)
            .args(args)
            .current_dir(&self.repo)
            .env("GH_PROMPT_DISABLED", "1")
            .stdin(Stdio::null())
            .output()
            .map_err(|e| format!("gh did not start: {e}"))?;
        if !out.status.success() {
            let said = String::from_utf8_lossy(&out.stderr);
            return Err(format!("gh {} {} failed: {}", args[0], args[1], said.trim()));
        }
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    }

    fn json(&self, args: &[&str]) -> Result<Value, String> {
        serde_json::from_str(&self.run(args)?).map_err(|e| format!("gh gave an odd answer: {e}"))
    }

    fn view(&self, number: u64) -> Result<Value, String> {
        let fields = "state,mergeStateStatus,statusCheckRollup,headRefOid";
        self.json(&["pr", "view", &number.to_string(), "--json", fields])
    }
}

impl Hub for Gh {
    fn ready(&self) -> Result<(), String> {
        address(&self.repo)?;
        self.run(&["auth", "status"]).map(|_| ()).map_err(|e| {
            if e.starts_with("gh auth status failed") {
                format!("gh is not signed in. Run: gh auth login\n{e}")
            } else {
                e
            }
        })
    }

    fn find(&self, branch: &str) -> Result<Option<Pr>, String> {
        let list = self.json(&[
            "pr",
            "list",
            "--head",
            branch,
            "--state",
            "all",
            "--limit",
            "1",
            "--json",
            "number,url,state",
        ])?;
        Ok(list.get(0).and_then(|v| {
            Some(Pr {
                number: v["number"].as_u64()?,
                url: v["url"].as_str()?.to_string(),
                state: state(v),
            })
        }))
    }

    fn create(&self, branch: &str, title: &str, body: &str) -> Result<(), String> {
        let args = [
            "pr", "create", "--base", "main", "--head", branch, "--title", title, "--body", body,
        ];
        self.run(&args).map(|_| ())
    }

    // Not `gh pr merge --auto`: GitHub takes no author address with it, and would pick the account's own for the
    // merge commit. So the pull request is merged from `status`, while this program waits.
    fn auto_merge(&self, number: u64, head: &str) -> Result<(), String> {
        *self.armed.borrow_mut() = Some((number, head.to_string()));
        Ok(())
    }

    fn status(&self, number: u64) -> Result<Status, String> {
        let v = self.view(number)?;
        let armed = self.armed.borrow().clone();
        let Some((_, head)) = armed.filter(|(n, head)| *n == number && can_merge(&v, head)) else {
            return Ok(status_of(&v));
        };
        let mail = address(&self.repo)?;
        self.run(&[
            "pr",
            "merge",
            &number.to_string(),
            "--merge",
            "--author-email",
            &mail,
            "--match-head-commit",
            &head,
        ])?;
        Ok(status_of(&self.view(number)?))
    }

    fn pause(&self) {
        std::thread::sleep(std::time::Duration::from_secs(5));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn what_gh_says_about_a_pull_request() {
        let s = status_of(
            &json!({"state": "OPEN", "mergeStateStatus": "BLOCKED", "statusCheckRollup": [
            {"name": "keys", "status": "COMPLETED", "conclusion": "SUCCESS", "detailsUrl": "u1"},
            {"name": "app lint and tests", "status": "IN_PROGRESS", "conclusion": "", "detailsUrl": "u2"}]}),
        );
        assert!(s.state == State::Open && !s.behind && s.failed.is_none());
        let s = status_of(
            &json!({"state": "OPEN", "mergeStateStatus": "BEHIND", "headRefOid": "abc", "statusCheckRollup": [
            {"name": "app lint and tests", "status": "COMPLETED", "conclusion": "FAILURE", "detailsUrl": "u2"}]}),
        );
        assert!(s.behind);
        assert_eq!(s.head, "abc");
        assert_eq!(s.failed, Some(("app lint and tests".into(), "u2".into())));
        assert!(status_of(&json!({"state": "MERGED"})).state == State::Merged);
    }

    #[test]
    fn merged_only_when_github_would_and_still_at_that_commit() {
        let v = |state: &str, merge: &str, head: &str| json!({"state": state, "mergeStateStatus": merge, "headRefOid": head});
        assert!(can_merge(&v("OPEN", "CLEAN", "abc"), "abc"));
        for merge in ["BLOCKED", "BEHIND", "DIRTY", "UNKNOWN", "UNSTABLE"] {
            assert!(!can_merge(&v("OPEN", merge, "abc"), "abc"), "{merge}");
        }
        assert!(!can_merge(&v("OPEN", "CLEAN", "def"), "abc"));
        assert!(!can_merge(&v("MERGED", "CLEAN", "abc"), "abc"));
    }

    /// A gh that writes down what it is asked and says the pull request is ready.
    #[cfg(unix)]
    #[test]
    fn the_merge_names_the_address_git_commits_with() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("dlp-ship-hub-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let git = Git::new(&dir).unwrap();
        git.run(&["init", "-q"]).unwrap();
        git.run(&["config", "user.name", "tester"]).unwrap();
        let gh = dir.join("gh");
        let script = "#!/bin/sh\necho \"$@\" >> asked\n\
            echo '{\"state\":\"OPEN\",\"mergeStateStatus\":\"CLEAN\",\"headRefOid\":\"abc\"}'\n";
        std::fs::write(&gh, script).unwrap();
        std::fs::set_permissions(&gh, std::fs::Permissions::from_mode(0o755)).unwrap();
        let hub = Gh {
            program: Some(gh),
            ..Gh::new(&dir)
        };
        let asked = || std::fs::read_to_string(dir.join("asked")).unwrap_or_default();

        git.run(&["config", "user.email", "tester@example.invalid"])
            .unwrap();
        assert!(hub.ready().unwrap_err().contains("no-reply"));
        assert_eq!(asked(), "");

        let mail = "1+tester@users.noreply.github.com";
        git.run(&["config", "user.email", mail]).unwrap();
        hub.status(7).unwrap();
        assert!(!asked().contains("pr merge"), "merged before it was asked to");
        hub.auto_merge(7, "abc").unwrap();
        hub.status(7).unwrap();
        let merge = format!("pr merge 7 --merge --author-email {mail} --match-head-commit abc\n");
        assert!(asked().contains(&merge), "{}", asked());
        assert!(!asked().contains("--auto"));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
