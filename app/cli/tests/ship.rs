//! dlp-ship from end to end: a small made-up pack in a clone with a remote on this PC. All of it with --no-push:
//! publishing through a pull request is tested inside the program (ship_tests.rs), with a stand-in for GitHub.
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::Command;

struct Repo {
    root: PathBuf,
    dir: PathBuf,
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

/// A VPK with one file in it.
fn vpk(path: &str, data: &[u8]) -> Vec<u8> {
    let (dir, file) = path.rsplit_once('/').unwrap();
    let (name, ext) = file.rsplit_once('.').unwrap();
    let mut tree = Vec::new();
    for s in [ext, dir, name] {
        tree.extend(s.bytes());
        tree.push(0);
    }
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

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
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

impl Repo {
    fn new(name: &str) -> Repo {
        let root = std::env::temp_dir().join(format!("dlp ship {name} {}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (remote, dir) = (root.join("remote.git"), root.join("my clone"));
        std::fs::create_dir_all(&remote).unwrap();
        git(&remote, &["init", "-q", "--bare", "-b", "main"]);
        std::fs::create_dir_all(&dir).unwrap();
        git(&dir, &["init", "-q", "-b", "main"]);
        git(&dir, &["config", "user.name", "tester"]);
        git(&dir, &["config", "user.email", "tester@example.invalid"]);
        let repo = Repo { root, dir };
        repo.write(".gitattributes", "* -text\n");
        let manifest = json!({ "version": "1.0.0 (2026-01-01)", "categories": [{ "id": "qol", "name": "QoL" }], "mods": [
            { "file": "pak01_dir.vpk", "name": "Orbs", "description": "Orbs glow.", "default": true,
              "category": "qol", "version": 1 },
            { "file": "pak03_dir.vpk", "name": "Outlines", "description": "Thick.", "default": true,
              "category": "qol", "version": 1, "widthVariants": { "2x": "width/pak03_2x.vpk" },
              "choice": { "name": "Outline width", "about": "a", "rec": "1.5", "base": "1.5", "off": true, "options": [
                  { "id": "off", "label": "Off", "tip": "" }, { "id": "1.5", "label": "1.5x", "tip": "" },
                  { "id": "2", "label": "2x", "tip": "" } ] } } ] });
        repo.write(
            "pack/manifest.json",
            &serde_json::to_string_pretty(&manifest).unwrap(),
        );
        for f in ["gameinfo.gi", "video.txt", "autoexec.cfg", "basecrc.txt"] {
            repo.write(&format!("pack/{f}"), "text\r\n");
        }
        repo.write("pack/CHANGELOG.txt", "1.0.0 (1 Jan)\n- first\n");
        std::fs::create_dir_all(repo.dir.join("pack/addons")).unwrap();
        std::fs::create_dir_all(repo.dir.join("pack/width")).unwrap();
        std::fs::write(
            repo.dir.join("pack/addons/pak01_dir.vpk"),
            vpk("a/orb.txt", b"one"),
        )
        .unwrap();
        std::fs::write(
            repo.dir.join("pack/addons/pak03_dir.vpk"),
            vpk("a/line.txt", b"1.5"),
        )
        .unwrap();
        std::fs::write(
            repo.dir.join("pack/width/pak03_2x.vpk"),
            vpk("a/line.txt", b"2.0"),
        )
        .unwrap();
        assert!(repo.ship(&["--compress"]).0);
        git(&repo.dir, &["add", "-A"]);
        git(&repo.dir, &["commit", "-qm", "pack"]);
        git(&repo.dir, &["remote", "add", "origin", remote.to_str().unwrap()]);
        git(&repo.dir, &["push", "-q", "-u", "origin", "main"]);
        repo.ok(&["--reindex"]);
        repo
    }

    fn write(&self, path: &str, text: &str) {
        let file = self.dir.join(path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    }

    /// A new .vpk in a folder with a space and a quote in its name, as a dragged file may be.
    fn new_file(&self, name: &str, data: &[u8]) -> String {
        let dir = self.root.join("Player's new mods");
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join(name);
        std::fs::write(&file, vpk("a/new.txt", data)).unwrap();
        file.to_str().unwrap().to_string()
    }

    /// A folder with these pictures ("thick/off"), all of this size.
    fn shots(&self, folder: &str, size: (u32, u32), names: &[&str]) -> String {
        let dir = self.root.join(folder);
        for name in names {
            let file = dir.join(format!("{name}.png"));
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            let mut encoder = png::Encoder::new(std::fs::File::create(file).unwrap(), size.0, size.1);
            encoder.set_color(png::ColorType::Rgb);
            encoder
                .add_text_chunk("Software".into(), "a made-up program".into())
                .unwrap();
            let shade = name.len() as u8 * 9;
            let data = vec![shade; (size.0 * size.1 * 3) as usize];
            encoder.write_header().unwrap().write_image_data(&data).unwrap();
        }
        dir.to_str().unwrap().to_string()
    }

    /// previews.json as committed.
    fn previews(&self) -> Value {
        serde_json::from_str(&git(&self.dir, &["show", "HEAD:previews.json"])).unwrap()
    }

    fn check_says(&self, why: &str) {
        let (ok, said) = self.ship(&["--check"]);
        assert!(!ok && said.contains(why), "should say {why:?}: {said}");
    }

    fn ship(&self, args: &[&str]) -> (bool, String) {
        let out = Command::new(env!("CARGO_BIN_EXE_dlp-ship"))
            .arg("--repo")
            .arg(&self.dir)
            .arg("--no-push")
            .args(args)
            .env("GIT_COMMITTER_DATE", "2026-12-04T00:30:00+0100")
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&out.stdout) + String::from_utf8_lossy(&out.stderr);
        (out.status.success(), said.into_owned())
    }

    fn ok(&self, args: &[&str]) -> String {
        let (ok, said) = self.ship(args);
        assert!(ok, "{args:?}: {said}");
        said
    }

    /// Refused, with nothing committed, nothing left changed and nothing pushed.
    fn refused(&self, args: &[&str], why: &str) {
        let before = (
            self.head(),
            self.published_head(),
            git(&self.dir, &["status", "--porcelain"]),
        );
        let (ok, said) = self.ship(args);
        assert!(!ok && said.contains(why), "{args:?} should say {why:?}: {said}");
        let after = (
            self.head(),
            self.published_head(),
            git(&self.dir, &["status", "--porcelain"]),
        );
        assert_eq!(before, after, "{args:?}");
    }

    fn head(&self) -> String {
        git(&self.dir, &["rev-parse", "HEAD"])
    }

    fn published_head(&self) -> String {
        git(&self.root.join("remote.git"), &["rev-parse", "main"])
    }

    /// mods.json as committed.
    fn index(&self) -> Value {
        serde_json::from_str(&git(&self.dir, &["show", "HEAD:mods.json"])).unwrap()
    }

    fn manifest(&self) -> Value {
        serde_json::from_slice(&std::fs::read(self.dir.join("pack/manifest.json")).unwrap()).unwrap()
    }

    /// The committed index lists this path, from a commit that has it.
    fn listed(&self, path: &str) -> Value {
        let index = self.index();
        let entry = index["files"]
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["path"] == path)
            .unwrap_or_else(|| panic!("{path} is not in {index}"))
            .clone();
        let stored = if entry.get("gz").is_some() {
            format!("{path}.gz")
        } else {
            path.to_string()
        };
        let commit = index["commit"].as_str().unwrap();
        git(&self.dir, &["cat-file", "-e", &format!("{commit}:pack/{stored}")]);
        entry
    }
}

#[test]
fn publishing_a_mod_a_choice_and_a_config() {
    let repo = Repo::new("publish");
    assert_eq!(repo.index()["serial"], 1);
    repo.ok(&["--check"]);

    // a new mod, big enough to get its list of contents
    let big = repo.new_file(
        "big \"new\" one.vpk".replace('"', "'").as_str(),
        &vec![5u8; 300 * 1024],
    );
    repo.ok(&[
        "--new",
        "Big one",
        "--category",
        "qol",
        "--short",
        "Is big.",
        "--file",
        &big,
        "--note",
        "New",
    ]);
    let entry = repo.listed("addons/pak14_dir.vpk");
    assert!(entry["tree"]["size"].as_u64().unwrap() < 100);
    // the app reads what is in the mod from the list alone, before the file is there
    let list = repo.root.join("list.vpk");
    let gz = std::fs::File::open(repo.dir.join("pack/addons/pak14_dir.vpk.tree.gz")).unwrap();
    std::io::copy(
        &mut flate2::read::GzDecoder::new(gz),
        &mut std::fs::File::create(&list).unwrap(),
    )
    .unwrap();
    let inside = dlpack_core::vpk::read(&list, None).unwrap();
    assert!(inside.keys().any(|p| p == "a/new.txt"));
    assert_eq!(repo.index()["serial"], 2);
    assert_eq!(repo.manifest()["mods"][2]["version"], 1);

    // a changed mod
    let orb = repo.new_file("orb.vpk", b"two");
    repo.ok(&[
        "--mod",
        "orbs",
        "--file",
        &orb,
        "--note",
        "Brighter",
        "--note",
        "- Smoother",
    ]);
    let m = repo.manifest();
    assert_eq!(m["mods"][0]["version"], 2);
    assert_eq!(
        m["mods"][0]["changes"][0]["lines"],
        json!(["Brighter", "Smoother"])
    );
    repo.listed("addons/pak01_dir.vpk");

    // with a measured figure; the next publish without one keeps it
    for (bytes, figure) in [
        (
            b"3rd",
            &[
                "--fps",
                "+7.9%",
                "--fps-low",
                "8.1",
                "--fps-source",
                "Theirs",
                "--fps-build",
                "6938",
            ][..],
        ),
        (b"4th", &[][..]),
    ] {
        let orb = repo.new_file("orb.vpk", bytes);
        let mut args = vec!["--mod", "Orbs", "--file", &orb, "--note", "Faster"];
        args.extend_from_slice(figure);
        repo.ok(&args);
        let m = repo.manifest();
        assert_eq!(
            m["mods"][0]["gain"],
            json!({"average": 7.9, "low": 8.1, "source": "Theirs", "build": 6938})
        );
        assert_eq!(m["mods"][0]["fps"], "+7.9%");
    }

    // a new choice
    let width = repo.new_file("wide.vpk", b"3.0");
    repo.ok(&[
        "--mod",
        "Outlines",
        "--variant",
        "3x",
        "--label",
        "3x",
        "--tip",
        "Wide.",
        "--file",
        &width,
        "--note",
        "3x",
    ]);
    repo.listed("width/pak03_3x.vpk");
    assert_eq!(repo.manifest()["mods"][1]["choice"]["options"][3]["id"], "3");

    // edited configs
    repo.write("pack/video.txt", "new text\r\n");
    let before = repo.listed("video.txt");
    repo.refused(&["--config", "--note", "Other video settings"], "--bump");
    repo.ok(&["--config", "--bump", "patch", "--note", "Other video settings"]);
    assert_ne!(repo.listed("video.txt"), before);
    let log = std::fs::read_to_string(repo.dir.join("pack/CHANGELOG.txt")).unwrap();
    // a new mod and a new choice each raised the minor number, the rest the patch
    assert!(
        log.starts_with(
            "1.2.1 (4 Dec)\n- Other video settings\n\n1.2.0 (4 Dec)\n- Outlines: 3x\n\n1.1.3 (4 Dec)\n"
        ),
        "{log}"
    );
    assert!(log.contains("\n1.1.1 (4 Dec)\n- Orbs: Brighter\n- Orbs: Smoother\n\n1.1.0 (4 Dec)\n- Big one: New\n\n1.0.0 (1 Jan)\n"), "{log}");
    assert_eq!(repo.manifest()["version"], "1.2.1 (2026-12-04)");
    assert_eq!(repo.index()["pack"], "1.2.1");
    assert_eq!(repo.index()["serial"], 7);
    repo.ok(&["--check"]);
}

#[test]
fn refusals_leave_everything_as_it_was() {
    let repo = Repo::new("refuse");
    let orb = repo.new_file("orb.vpk", b"two");
    repo.refused(&["--mod", "Orbs", "--file", &orb], "Say what changed");
    repo.refused(
        &["--mod", "Orbs", "--file", &orb, "--bump", "minor", "--note", "x"],
        "--bump goes with --config",
    );
    repo.refused(&["--config", "--bump", "major", "--note", "x"], "patch or minor");
    repo.refused(
        &["--mod", "Orbs", "--file", &orb, "--note", "  "],
        "Say what changed",
    );
    repo.refused(
        &["--mod", "No such", "--file", &orb, "--note", "x"],
        "no mod called",
    );
    let same = repo.new_file("same.vpk", b"ignored");
    std::fs::write(&same, vpk("a/orb.txt", b"one")).unwrap();
    repo.refused(&["--mod", "Orbs", "--file", &same, "--note", "x"], "the same as");
    std::fs::write(&same, b"not a pak").unwrap();
    repo.refused(&["--mod", "Orbs", "--file", &same, "--note", "x"], "not a VPK");
    repo.refused(&["--config", "--note", "x"], "Nothing in pack/ has changed");
    // a choice that cannot be: found after the manifest was read
    repo.refused(
        &[
            "--mod",
            "Outlines",
            "--variant",
            "9",
            "--file",
            &orb,
            "--note",
            "x",
        ],
        "needs a name",
    );
    repo.write("pack/autoexec.cfg", "edited by hand\r\n");
    repo.refused(&["--mod", "Orbs", "--file", &orb, "--note", "x"], "made by hand");
    // a config change that breaks the pack is taken back, and the edit stays
    repo.write("pack/manifest.json", "{ \"version\": \"1.0\", \"mods\": [] }");
    repo.refused(&["--config", "--note", "x"], "lists no mods");
}

#[test]
fn check_catches_what_was_not_published_with_it() {
    let repo = Repo::new("check");
    repo.write("pack/video.txt", "by hand\r\n");
    git(&repo.dir, &["commit", "-qam", "by hand"]);
    let (ok, said) = repo.ship(&["--check"]);
    assert!(
        !ok && said.contains("pack/ changed after mods.json was written"),
        "{said}"
    );
    repo.ok(&["--reindex"]);
    repo.ok(&["--check"]);

    // an index edited by hand
    let mut index = repo.index();
    index["files"][1]["size"] = json!(1);
    repo.write("mods.json", &index.to_string());
    git(&repo.dir, &["commit", "-qam", "hand edited index"]);
    let (ok, said) = repo.ship(&["--check"]);
    assert!(!ok && said.contains("does not match the files"), "{said}");

    // taking a publish back must not take the number back: apps ignore a lower one
    repo.ok(&["--reindex"]);
    let serial = repo.index()["serial"].as_u64().unwrap();
    git(&repo.dir, &["revert", "--no-edit", "HEAD"]);
    let (ok, said) = repo.ship(&["--check"]);
    assert!(!ok && said.contains("serial"), "{said}");
    repo.ok(&["--reindex"]);
    assert_eq!(repo.index()["serial"].as_u64().unwrap(), serial + 1);
    repo.ok(&["--check"]);

    // nor does squashing every commit into one
    git(&repo.dir, &["checkout", "-q", "--orphan", "squashed"]);
    git(&repo.dir, &["commit", "-qm", "all"]);
    git(&repo.dir, &["branch", "-q", "-M", "main"]);
    repo.ok(&["--reindex"]);
    let text = git(&repo.dir, &["show", "HEAD:mods.json"]);
    let index: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(index["serial"].as_u64().unwrap(), serial + 2);
}

#[test]
fn a_dropped_file_is_asked_about() {
    use std::io::Write;
    let repo = Repo::new("asked");
    let orb = repo.new_file("orb.vpk", b"two");
    let mut child = Command::new(env!("CARGO_BIN_EXE_dlp-ship"))
        .arg("--repo")
        .arg(&repo.dir)
        .arg("--no-push")
        .arg(&orb)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    // mod 1, its own file, a new figure (a typo first), its 1% low, source and build, one line of changes, yes,
    // close
    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"1\n\nfast\n+2.5%\n\nTheirs\n6938\nBetter orbs\n\ny\n\n")
        .unwrap();
    let out = child.wait_with_output().unwrap();
    let said = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success() && said.contains("Committed, not pushed."),
        "{said}"
    );
    // the new number is shown before he confirms
    assert!(said.contains("as pack 1.0.1 (now 1.0.0)? (y/n)"), "{said}");
    assert_eq!(
        repo.manifest()["mods"][0]["changes"][0]["lines"],
        json!(["Better orbs"])
    );
    assert_eq!(
        repo.manifest()["mods"][0]["gain"],
        json!({"average": 2.5, "source": "Theirs", "build": 6938})
    );
}

#[test]
fn edited_files_are_asked_which_number() {
    use std::io::Write;
    let repo = Repo::new("which");
    repo.write("pack/video.txt", "new text\r\n");
    let mut child = Command::new(env!("CARGO_BIN_EXE_dlp-ship"))
        .arg("--repo")
        .arg(&repo.dir)
        .arg("--no-push")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    // publish them, one line of changes, a wrong answer and then the minor number, yes, close
    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"y\nNew video settings\n\n3\n2\ny\n\n")
        .unwrap();
    let out = child.wait_with_output().unwrap();
    let said = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success(), "{said}");
    for part in ["1  1.0.1", "2  1.1.0", "as pack 1.1.0 (now 1.0.0)?"] {
        assert!(said.contains(part), "{said}");
    }
    assert_eq!(repo.index()["pack"], "1.1.0");
}

#[test]
fn a_built_app_is_announced_in_both_lists() {
    let repo = Repo::new("release");
    let changelog = "1.0.0-beta.4 (22 Dec)\n- Its own numbers.\n\n7.0.0-beta.3 (22 Dec)\n- First.\n";
    repo.write("app/CHANGELOG.txt", changelog);
    repo.write(
        "app/shell/Cargo.toml",
        "[package]\nname = \"dlpack-shell\"\nversion = \"1.0.0-beta.4\"\n",
    );
    let exe = repo.root.join("DeadlockPack.exe");
    // a build of something else
    std::fs::write(&exe, "MZ 7.0.0-beta.3").unwrap();
    let (ok, said) = repo.ship(&["--release", exe.to_str().unwrap()]);
    assert!(
        !ok && said.contains("not the app built from this folder"),
        "{said}"
    );
    assert!(!repo.dir.join("release.json").exists() && !repo.dir.join("app.json").exists());

    // the real program is tens of megabytes
    let mut bytes = format!("MZ code {changelog} more code").into_bytes();
    bytes.resize(40 << 20, 0);
    std::fs::write(&exe, &bytes).unwrap();
    let head = repo.head();
    repo.ok(&["--release", exe.to_str().unwrap()]);
    assert_eq!(repo.head(), head, "nothing is committed");
    let read = |name: &str| -> Value {
        serde_json::from_slice(&std::fs::read(repo.dir.join(name)).unwrap()).unwrap()
    };
    let url = "https://github.com/evsalik/dlpack/releases/download/app-v1.0.0-beta.4/DeadlockPack.exe";
    let (app, release) = (read("app.json"), read("release.json"));
    for (list, version) in [(&app, "7.0.0-beta.4"), (&release, "1.0.0-beta.4")] {
        assert_eq!(list["schema"], 1);
        assert_eq!(list["stable"], Value::Null);
        assert_eq!(list["beta"]["version"], version);
        assert_eq!(list["beta"]["url"], url);
        assert_eq!(list["beta"]["size"], bytes.len());
        assert_eq!(list["beta"]["sha256"].as_str().unwrap().len(), 64);
        assert_eq!(list["beta"]["date"].as_str().unwrap().len(), 10);
    }
}

#[test]
fn the_first_final_app_takes_the_betas_place_and_beta_3_still_gets_there() {
    let repo = Repo::new("final");
    let exe = repo.root.join("DeadlockPack.exe");
    let build = |version: &str| {
        let changelog = format!("{version} (23 Dec)\n- Something.\n");
        repo.write("app/CHANGELOG.txt", &changelog);
        repo.write(
            "app/shell/Cargo.toml",
            &format!("[package]\nname = \"dlpack-shell\"\nversion = \"{version}\"\n"),
        );
        std::fs::write(&exe, format!("MZ code {changelog} more code")).unwrap();
        repo.ok(&["--release", exe.to_str().unwrap()]);
    };
    let read = |name: &str| -> Value {
        serde_json::from_slice(&std::fs::read(repo.dir.join(name)).unwrap()).unwrap()
    };
    let url = |version: &str| {
        format!("https://github.com/evsalik/dlpack/releases/download/app-v{version}/DeadlockPack.exe")
    };

    // as main stands: a beta and no stable version
    build("1.0.0-beta.4");
    build("1.0.0");
    let release = read("release.json");
    assert_eq!(release["stable"]["version"], "1.0.0");
    assert_eq!(release["stable"]["url"], url("1.0.0"));
    assert_eq!(release["beta"], Value::Null);
    // 7.0.0-beta.3 takes the higher SemVer number, so the list it reads never says 1.0.0
    let bridge = read("app.json");
    assert_eq!(bridge["stable"], Value::Null);
    assert_eq!(bridge["beta"]["version"], "7.0.0-beta.4");
    assert_eq!(bridge["beta"]["url"], url("1.0.0"));
    assert_eq!(bridge["beta"]["sha256"], release["stable"]["sha256"]);

    // the next beta goes beside the final version
    build("1.1.0-beta.1");
    let release = read("release.json");
    assert_eq!(release["stable"]["version"], "1.0.0");
    assert_eq!(release["beta"]["version"], "1.1.0-beta.1");
}

const SIZE: (u32, u32) = (1280, 720);
const THICK: [&str; 3] = ["thick/off", "thick/1.5", "thick/2"];

#[test]
fn pictures_are_listed_with_the_files_they_show() {
    let repo = Repo::new("pictures");
    let shots = repo.shots("shots", SIZE, &THICK);
    // notes beside the pictures are no mistake
    std::fs::write(repo.root.join("shots/thick/notes.txt"), "tick 5").unwrap();
    let said = repo.ok(&["previews", &shots, "--build", "6956"]);
    for part in [
        "thick",
        "(new)",
        "Picture list 1: 3 pictures",
        "Committed, not pushed.",
    ] {
        assert!(said.contains(part), "{said}");
    }
    let list = repo.previews();
    assert_eq!((&list["schema"], &list["serial"]), (&json!(1), &json!(1)));
    let index = repo.index();
    let sha = |path: &str| {
        let files = index["files"].as_array().unwrap();
        files.iter().find(|f| f["path"] == path).unwrap()["sha256"].clone()
    };
    let with = [
        json!({}),
        json!({ "addons/pak03_dir.vpk": sha("addons/pak03_dir.vpk") }),
        json!({ "width/pak03_2x.vpk": sha("width/pak03_2x.vpk") }),
    ];
    for ((f, name), with) in list["files"].as_array().unwrap().iter().zip(THICK).zip(with) {
        assert_eq!(f["path"], format!("{name}.webp"));
        assert_eq!((&f["build"], &f["with"]), (&json!(6956), &with));
        let bytes = std::fs::read(repo.dir.join("previews").join(format!("{name}.webp"))).unwrap();
        assert_eq!(f["size"], bytes.len());
        assert!(!bytes.windows(4).any(|w| w == b"made"));
    }
    let commit = list["commit"].as_str().unwrap();
    git(
        &repo.dir,
        &["cat-file", "-e", &format!("{commit}:previews/thick/2.webp")],
    );
    // mods.json never names them: older apps would call it damaged
    assert!(!index.to_string().contains("webp"));
    assert!(repo.ok(&["--check"]).contains("list 1, 3 pictures"));
    repo.refused(
        &["previews", &shots, "--build", "6956"],
        "exactly these pictures already",
    );

    // fewer steps the next time: the row is taken over whole
    let less = repo.shots("less", SIZE, &THICK[..2]);
    repo.ok(&["previews", &less, "--build", "6960"]);
    assert_eq!(repo.previews()["files"].as_array().unwrap().len(), 2);
    assert!(!repo.dir.join("previews/thick/2.webp").exists());
    let wide = repo.shots("wide", (1792, 1008), &["fov/3"]);
    repo.ok(&["previews", &wide, "--build", "6960", "--drop", "thick"]);
    let list = repo.previews();
    assert_eq!(
        (&list["serial"], &list["files"][0]["path"]),
        (&json!(3), &json!("fov/3.webp"))
    );
    let title = || git(&repo.dir, &["log", "-1", "--format=%s", "--", "previews"]);
    assert_eq!(title(), "previews: fov; thick off");
    repo.ok(&["previews", "--drop", "all"]);
    assert_eq!(title(), "previews: all off");
    assert_eq!(repo.previews()["files"], json!([]));
    repo.ok(&["--check"]);
}

#[test]
fn pictures_that_may_not_ship_change_nothing() {
    let repo = Repo::new("bad pictures");
    let refused = |folder: &str, size, names: &[&str], why: &str| {
        let dir = repo.shots(folder, size, names);
        repo.refused(&["previews", &dir, "--build", "6956"], why);
        dir
    };
    refused("a", (1920, 1080), &THICK, "must be exactly 1280x720");
    refused("b", SIZE, &["fov/3"], "must be exactly 1792x1008");
    refused("c", SIZE, &["thick/off", "thin/on"], "no row \"thin\"");
    refused("d", SIZE, &["thick/off", "thick/2x"], "no choice \"2x\"");
    refused("e", SIZE, &["thick/1.5", "thick/2"], "the picture off is missing");
    refused("f", SIZE, &["thick/off"], "one more choice");
    refused("g", SIZE, &["shots/thick/off"], "one folder deep");
    // in the app, but not in this pack
    refused("h", SIZE, &["thick/off", "thick/1"], "no file for thick/1");
    refused("Stand-in/pictures", SIZE, &THICK, "never published");
    let good = refused("i", SIZE, &[], "i");
    let _ = std::fs::create_dir_all(&good);
    repo.refused(&["previews", &good, "--build", "6956"], "There is no picture in");
    let good = repo.shots("i", SIZE, &THICK);
    std::fs::write(repo.root.join("i/thick/1.webp"), "RIFF").unwrap();
    repo.refused(
        &["previews", &good, "--build", "6956"],
        "only .png files are taken",
    );
    std::fs::remove_file(repo.root.join("i/thick/1.webp")).unwrap();

    // what is asked for is not whole
    repo.refused(&["previews", &good], "--build 6956");
    repo.refused(&["previews", &good, "--build", "new"], "not new");
    repo.refused(&["previews"], "Give the folder");
    repo.refused(&["previews", "--build", "6956"], "goes with a folder");
    repo.refused(&["previews", "--drop", "thin"], "no row \"thin\"");
    repo.refused(
        &["previews", &good, "--build", "6956", "--note", "x"],
        "goes alone",
    );
    repo.refused(&["--drop", "thick"], "go with previews");
    repo.refused(&["--check", "--looks", "same"], "--looks goes with");
    repo.refused(&["--reindex", "--looks", "fine"], "same or different");

    // nothing is written into previews/ by hand
    repo.write("previews/thick/off.webp", "by hand");
    repo.refused(&["previews", &good, "--build", "6956"], "changed by hand");
    let orb = repo.new_file("orb.vpk", b"two");
    repo.refused(
        &["--mod", "Orbs", "--file", &orb, "--note", "x"],
        "changed by hand",
    );
}

#[test]
fn check_catches_pictures_that_do_not_belong_to_the_list_or_the_pack() {
    let repo = Repo::new("check pictures");
    let shots = repo.shots("shots", SIZE, &THICK);
    repo.ok(&["previews", &shots, "--build", "6956"]);
    let good = repo.head();
    let file = repo.dir.join("previews/thick/2.webp");
    let commit = || git(&repo.dir, &["commit", "-qam", "by hand"]);
    let back = || git(&repo.dir, &["reset", "-q", "--hard", &good]);

    let mut bytes = std::fs::read(&file).unwrap();
    bytes.extend(b"EXIF\x04\0\0\0mark");
    std::fs::write(&file, bytes).unwrap();
    commit();
    repo.check_says("not the picture previews.json lists");
    repo.check_says("behind the picture");
    repo.check_says("previews/ changed after previews.json was written");
    // a new list does not make it good
    repo.refused(&["--reindex"], "behind the picture");
    back();
    std::fs::remove_file(&file).unwrap();
    commit();
    repo.check_says("previews/thick/2.webp is in previews.json, but not there");
    back();
    repo.write("previews/thick/extra.webp", "x");
    git(&repo.dir, &["add", "-A"]);
    commit();
    repo.check_says("previews/thick/extra.webp is not in previews.json");
    back();
    // publishing the same pictures again repairs them, also when the list was made to name the broken one
    std::fs::write(&file, "by hand").unwrap();
    commit();
    let mut list = repo.previews();
    list["commit"] = json!(repo.head());
    repo.write("previews.json", &list.to_string());
    commit();
    repo.check_says("not the picture previews.json lists");
    repo.ok(&["previews", &shots, "--build", "6956"]);
    repo.ok(&["--check"]);
    back();
    // a publish that fails after it took pictures off puts them back
    let more = repo.shots("more", SIZE, &["farz/6000", "farz/default"]);
    repo.ok(&["previews", &more, "--build", "6956"]);
    std::fs::write(repo.dir.join("previews/farz/6000.webp"), "by hand").unwrap();
    commit();
    let line = repo.new_file("line.vpk", b"1.6");
    let change = ["--mod", "Outlines", "--file", &line, "--note", "x"];
    repo.refused(&[&change[..], &["--looks", "different"]].concat(), "not a WebP");
    assert!(repo.dir.join("previews/thick/off.webp").exists());
    back();
    let mut list = repo.previews();
    list["files"].as_array_mut().unwrap().remove(0);
    repo.write("previews.json", &list.to_string());
    commit();
    repo.check_says("the picture off is missing");
    back();
    repo.write("previews.json", "{");
    commit();
    repo.check_says("previews.json is damaged");
    back();

    // a mod that was changed around dlp-ship: the list still names the file it was taken with
    let old = std::fs::read(repo.dir.join("pack/addons/pak01_dir.vpk.gz")).unwrap();
    std::fs::write(repo.dir.join("pack/width/pak03_2x.vpk.gz"), old).unwrap();
    commit();
    repo.check_says("Run dlp-ship and publish the change");
    repo.refused(&["--reindex"], "--looks same");
    repo.ok(&["--reindex", "--looks", "same"]);
    repo.ok(&["--check"]);
    assert_eq!(repo.previews()["files"].as_array().unwrap().len(), 3);

    // taking it back needs a number above the last: apps ignore a lower one
    let serial = repo.previews()["serial"].as_u64().unwrap();
    git(&repo.dir, &["revert", "--no-edit", "HEAD"]);
    repo.check_says("previews.json: the serial must be higher");
    repo.check_says("--reindex --looks same");
    repo.ok(&["--reindex", "--looks", "same"]);
    assert_eq!(repo.previews()["serial"], serial + 1);
    // and so does squashing every commit into one
    git(&repo.dir, &["checkout", "-q", "--orphan", "squashed"]);
    git(&repo.dir, &["commit", "-qm", "all"]);
    git(&repo.dir, &["branch", "-q", "-M", "main"]);
    repo.check_says("previews.json names commit");
    repo.ok(&["--reindex"]);
    assert_eq!(repo.previews()["serial"], serial + 2);
    repo.ok(&["--check"]);
}

#[test]
fn a_change_to_what_pictures_show_is_asked_about() {
    use std::io::Write;
    let repo = Repo::new("looks");
    let shots = repo.shots("shots", SIZE, &THICK);
    repo.ok(&["previews", &shots, "--build", "6956"]);
    let wide = repo.new_file("wide.vpk", b"2.1");
    let change = [
        "--mod",
        "Outlines",
        "--variant",
        "2x",
        "--file",
        &wide,
        "--note",
        "x",
    ];
    repo.refused(&change, "--looks same");
    let answer = |file: &str, answers: &[u8]| {
        let mut child = Command::new(env!("CARGO_BIN_EXE_dlp-ship"))
            .arg("--repo")
            .arg(&repo.dir)
            .arg("--no-push")
            .arg(file)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        child.stdin.take().unwrap().write_all(answers).unwrap();
        let out = child.wait_with_output().unwrap();
        let said = String::from_utf8_lossy(&out.stdout).into_owned();
        assert!(out.status.success() && said.contains("Committed"), "{said}");
        said
    };
    // mod 1 has no pictures: its own file, no figure, one line of changes, yes, close
    let orb = repo.new_file("orb.vpk", b"two");
    let said = answer(&orb, b"1\n\n\nBetter\n\ny\n\n");
    assert!(!said.contains("look different"), "{said}");
    // mod 2 has: its own file, no figure, one line, something unclear, no, yes, close
    let line = repo.new_file("line.vpk", b"1.6");
    let said = answer(&line, b"2\n\n\nCleaner\n\nmaybe\nn\ny\n\n");
    assert!(
        said.contains("of: thick.") && said.matches("Does it look different now?").count() == 2,
        "{said}"
    );
    let list = repo.previews();
    assert_eq!(
        (&list["serial"], list["files"].as_array().unwrap().len()),
        (&json!(2), 3)
    );
    repo.ok(&["--check"]);
    // and now it does
    let line = repo.new_file("line.vpk", b"1.7");
    answer(&line, b"2\n\n\nThicker\n\ny\ny\n\n");
    assert_eq!(repo.previews()["files"], json!([]));
    assert!(!repo.dir.join("previews").exists());
    repo.ok(&["--check"]);
}

#[test]
fn pictures_of_places_go_out_with_their_names() {
    let repo = Repo::new("places");
    let names = |folder: &str, text: &str| {
        std::fs::write(repo.root.join(folder).join("places.json"), text).unwrap();
    };
    let three = [
        "thick/off",
        "thick/2",
        "thick--2/off",
        "thick--2/2",
        "thick--3/off",
        "thick--3/2",
    ];
    let shots = repo.shots("shots", SIZE, &three);
    let refused = |why: &str| repo.refused(&["previews", &shots, "--build", "6956"], why);
    refused("its places have no names");
    names("shots", r#"{"thick": ["Street", "Roof"]}"#);
    refused("2 names, and 3 folders");
    names("shots", r#"{"thick": ["Street", "Roof", "Roof"]}"#);
    refused("two places have one name");
    names("shots", r#"{"thick": "Street"}"#);
    refused("places.json does not read");
    names(
        "shots",
        r#"{"thick": ["Street", "Roof", "Cellar"], "snow": ["A", "B"]}"#,
    );
    refused("2 names, and 0 folders");

    let gap = repo.shots(
        "gap",
        SIZE,
        &["thick/off", "thick/2", "thick--3/off", "thick--3/2"],
    );
    names("gap", r#"{"thick": ["Street", "Roof"]}"#);
    repo.refused(&["previews", &gap, "--build", "6956"], "there is no thick--2/");
    let less = repo.shots(
        "less",
        SIZE,
        &["thick/off", "thick/2", "thick/1.5", "thick--2/off", "thick--2/2"],
    );
    names("less", r#"{"thick": ["Street", "Roof"]}"#);
    repo.refused(
        &["previews", &less, "--build", "6956"],
        "it has no 1.5, which thick/ has",
    );

    names("shots", "{\"thick\": [\"Street\", \"Roof\", \"Cellar\"]}");
    let said = repo.ok(&["previews", &shots, "--build", "6956"]);
    assert!(said.contains("places: Street, Roof, Cellar"), "{said}");
    assert!(said.contains("--2/off"), "{said}");
    let list = repo.previews();
    assert_eq!(list["places"], json!({"thick": ["Street", "Roof", "Cellar"]}));
    assert_eq!(list["files"].as_array().unwrap().len(), 6);
    assert_eq!(list["files"][2]["path"], "thick--2/off.webp");
    assert_eq!(list["files"][2]["with"], list["files"][0]["with"]);
    repo.ok(&["--check"]);

    // other names alone are a change
    names("shots", r#"{"thick": ["Street", "Roof", "Stairs"]}"#);
    repo.ok(&["previews", &shots, "--build", "6956"]);
    assert_eq!(repo.previews()["places"]["thick"][2], "Stairs");

    repo.refused(&["previews", "--drop", "thick--2"], "take the setting off");
    // new pictures of one place take the place of all the setting had
    let one = repo.shots("one", SIZE, &["thick/off", "thick/2"]);
    repo.ok(&["previews", &one, "--build", "6956"]);
    let list = repo.previews();
    assert_eq!(list.get("places"), None);
    assert_eq!(list["files"].as_array().unwrap().len(), 2);
    assert!(!repo.dir.join("previews/thick--2").exists());
    repo.ok(&["previews", &shots, "--build", "6956"]);
    repo.ok(&["previews", "--drop", "thick"]);
    assert_eq!(repo.previews()["files"], json!([]));
    assert_eq!(repo.previews().get("places"), None);
    repo.ok(&["--check"]);
}

#[test]
fn where_the_line_starts_goes_out_from_line_json() {
    let repo = Repo::new("line-start");
    let shots = repo.shots("shots", SIZE, &["thick/off", "thick/2"]);
    let say = |text: &str| std::fs::write(repo.root.join("shots").join("line.json"), text).unwrap();
    let refused = |why: &str| repo.refused(&["previews", &shots, "--build", "6956"], why);
    for bad in [r#"{"thick": 9}"#, r#"{"thick": 91}"#] {
        say(bad);
        refused("a whole number from 10 to 90");
    }
    say(r#"{"thick": 57.5}"#);
    refused("line.json does not read");
    say(r#"{"snow": 57}"#);
    refused("no such folder of pictures");

    say(r#"{"thick": 72}"#);
    let said = repo.ok(&["previews", &shots, "--build", "6956"]);
    assert!(said.contains("line starts at 72"), "{said}");
    assert_eq!(repo.previews()["line"], json!({"thick": 72}));
    repo.ok(&["--check"]);
    // another start alone is a change
    say(r#"{"thick": 14}"#);
    repo.ok(&["previews", &shots, "--build", "6956"]);
    assert_eq!(repo.previews()["line"]["thick"], 14);
    // pictures that come without one take the old one with them
    std::fs::remove_file(repo.root.join("shots").join("line.json")).unwrap();
    repo.ok(&["previews", &shots, "--build", "6956"]);
    assert_eq!(repo.previews().get("line"), None);
    say(r#"{"thick": 72}"#);
    repo.ok(&["previews", &shots, "--build", "6956"]);
    repo.ok(&["previews", "--drop", "thick"]);
    assert_eq!(repo.previews().get("line"), None);
    repo.ok(&["--check"]);
}

#[test]
fn a_new_mod_is_asked_about() {
    use std::io::Write;
    let repo = Repo::new("asked-new");
    let big = repo.new_file("big.vpk", b"new");
    let mut child = Command::new(env!("CARGO_BIN_EXE_dlp-ship"))
        .arg("--repo")
        .arg(&repo.dir)
        .arg("--no-push")
        .arg(&big)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    // a new mod, its name, its line, a group there is none of and then the first one, no figure, one line of
    // changes, yes, close
    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"n\nBig two\nIs big too.\nnone such\n1\n\nNew\n\ny\n\n")
        .unwrap();
    let out = child.wait_with_output().unwrap();
    let said = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success() && said.contains("Committed, not pushed."),
        "{said}"
    );
    let manifest = repo.manifest();
    let new = manifest["mods"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["name"] == "Big two")
        .unwrap();
    assert_eq!(
        (new["description"].as_str(), new["category"].as_str()),
        (Some("Is big too."), Some("qol"))
    );
}

#[test]
fn a_folder_that_is_no_clone_is_not_taken_for_the_repository() {
    let repo = Repo::new("notclone");
    let bare = repo.root.join("unzipped");
    std::fs::create_dir_all(bare.join("pack")).unwrap();
    std::fs::write(bare.join("pack/manifest.json"), "{}").unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_dlp-ship"))
        .args(["--repo".as_ref(), bare.as_os_str(), "--check".as_ref()])
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&out.stderr) + String::from_utf8_lossy(&out.stdout);
    assert!(
        !out.status.success() && said.contains("is not the dlpack folder."),
        "{said}"
    );
}

#[test]
fn over_three_places_go_out_with_three_for_older_apps() {
    let repo = Repo::new("more-places");
    let names = |folder: &str, text: &str| {
        std::fs::write(repo.root.join(folder).join("places.json"), text).unwrap();
    };
    let folders = |to: usize| -> Vec<String> {
        (1..=to)
            .flat_map(|n| {
                let row = if n == 1 {
                    "thick".to_string()
                } else {
                    format!("thick--{n}")
                };
                [format!("{row}/off"), format!("{row}/2")]
            })
            .collect()
    };
    let six = folders(6);
    let six: Vec<&str> = six.iter().map(String::as_str).collect();
    let shots = repo.shots("shots", SIZE, &six);
    names("shots", r#"{"thick": ["A", "B", "C", "D", "E", "F"]}"#);
    repo.ok(&["previews", &shots, "--build", "6956"]);
    let list = repo.previews();
    assert_eq!(list["places"], json!({"thick": ["A", "B", "C"]}));
    assert_eq!(list["more"], json!({"thick": ["A", "B", "C", "D", "E", "F"]}));
    assert_eq!(list["files"].as_array().unwrap().len(), 12);
    repo.ok(&["--check"]);

    // a name past the third alone is a change
    names("shots", r#"{"thick": ["A", "B", "C", "D", "E", "G"]}"#);
    repo.ok(&["previews", &shots, "--build", "6956"]);
    assert_eq!(repo.previews()["more"]["thick"][5], "G");

    // three again: nothing of the longer list stays
    let three = folders(3);
    let three: Vec<&str> = three.iter().map(String::as_str).collect();
    let less = repo.shots("less", SIZE, &three);
    names("less", r#"{"thick": ["A", "B", "C"]}"#);
    repo.ok(&["previews", &less, "--build", "6956"]);
    assert_eq!(repo.previews().get("more"), None);
    repo.ok(&["previews", &shots, "--build", "6956"]);
    repo.ok(&["previews", "--drop", "thick"]);
    assert_eq!(repo.previews().get("more"), None);

    let seven = folders(6);
    let seven: Vec<&str> = seven.iter().map(String::as_str).collect();
    let many = repo.shots("many", SIZE, &seven);
    names("many", r#"{"thick": ["A", "B", "C", "D", "E", "F", "G"]}"#);
    repo.refused(&["previews", &many, "--build", "6956"], "two places to six");
}

/// Six places of thick, published from a folder with this name.
fn six_places(repo: &Repo) {
    let names: Vec<String> = (1..=6)
        .flat_map(|n| {
            let row = if n == 1 {
                "thick".into()
            } else {
                format!("thick--{n}")
            };
            [format!("{row}/off"), format!("{row}/2")]
        })
        .collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let shots = repo.shots("shots", SIZE, &names);
    let six = r#"{"thick": ["A", "B", "C", "D", "E", "F"]}"#;
    std::fs::write(repo.root.join("shots/places.json"), six).unwrap();
    repo.ok(&["previews", &shots, "--build", "6956"]);
}

#[test]
fn a_new_list_keeps_the_places_past_the_third() {
    let repo = Repo::new("more-reindex");
    six_places(&repo);
    // squashed into one commit: the list has to be made again
    git(&repo.dir, &["checkout", "-q", "--orphan", "squashed"]);
    git(&repo.dir, &["commit", "-qm", "all"]);
    git(&repo.dir, &["branch", "-q", "-M", "main"]);
    let serial = repo.previews()["serial"].as_u64().unwrap();
    repo.ok(&["--reindex"]);
    let list = repo.previews();
    assert_eq!(list["serial"], serial + 1);
    assert_eq!(list["places"], json!({"thick": ["A", "B", "C"]}));
    assert_eq!(list["more"], json!({"thick": ["A", "B", "C", "D", "E", "F"]}));
    repo.ok(&["--check"]);
}

#[test]
fn check_catches_places_past_the_third_that_disagree_with_the_three() {
    let repo = Repo::new("more-disagree");
    six_places(&repo);
    let mut list = repo.previews();
    list["places"]["thick"][1] = json!("X");
    repo.write("previews.json", &list.to_string());
    git(&repo.dir, &["commit", "-qam", "by hand"]);
    repo.check_says("do not agree");
}
