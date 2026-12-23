//! GitHub through its command line tool, gh, run in the dlpack folder.
use crate::git::works;
use crate::ship::{Hub, Pr, State, Status};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub struct Gh {
    repo: PathBuf,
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

/// What `gh pr view --json state,mergeStateStatus,statusCheckRollup` says.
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
    }
}

impl Gh {
    pub fn new(repo: &Path) -> Gh {
        Gh {
            repo: repo.to_path_buf(),
        }
    }

    fn run(&self, args: &[&str]) -> Result<String, String> {
        let program = find_program()
            .ok_or("GitHub's command line tool (gh) was not found. Install it, then run: gh auth login")?;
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
}

impl Hub for Gh {
    fn ready(&self) -> Result<(), String> {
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

    fn auto_merge(&self, number: u64, head: &str) -> Result<(), String> {
        let number = number.to_string();
        let args = [
            "pr",
            "merge",
            &number,
            "--merge",
            "--auto",
            "--match-head-commit",
            head,
        ];
        self.run(&args).map(|_| ())
    }

    fn status(&self, number: u64) -> Result<Status, String> {
        let fields = "state,mergeStateStatus,statusCheckRollup";
        Ok(status_of(&self.json(&[
            "pr",
            "view",
            &number.to_string(),
            "--json",
            fields,
        ])?))
    }

    fn close(&self, number: u64) -> Result<(), String> {
        self.run(&["pr", "close", &number.to_string(), "--delete-branch"])
            .map(|_| ())
    }

    fn pause(&self) {
        std::thread::sleep(std::time::Duration::from_secs(20));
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
            &json!({"state": "OPEN", "mergeStateStatus": "BEHIND", "statusCheckRollup": [
            {"name": "app lint and tests", "status": "COMPLETED", "conclusion": "FAILURE", "detailsUrl": "u2"}]}),
        );
        assert!(s.behind);
        assert_eq!(s.failed, Some(("app lint and tests".into(), "u2".into())));
        assert!(status_of(&json!({"state": "MERGED"})).state == State::Merged);
    }
}
