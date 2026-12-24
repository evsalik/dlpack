//! What the headline says while an install runs: one short line for each step, in order, without a number in it.
//! A small made-up Project Sol, no network. Needs a pack, see common/mod.rs.
mod common;
use common::{need_pack, server::temp, unpack_zip, zip_bytes};
use dlpack_core::download::{Downloader, Response};
use dlpack_core::install::{self, Event, Options as InstallOptions, Outcome};
use dlpack_core::maps::map_signature;
use dlpack_shell::run::Step;
use dlpack_shell::setup::{Choices, MARKER, Options, Session};
use serde_json::{Value, json};
use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// The longest text there is. The room beside the button is 352 px; whether a new text fits has to be seen in the window.
const LONGEST: usize = 28;

fn put(path: &Path, bytes: impl AsRef<[u8]>) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, bytes).unwrap();
}

/// A version 1 VPK with nothing in its list and `len` bytes behind it.
fn map_bytes(fill: u8, len: usize) -> Vec<u8> {
    let mut out = Vec::new();
    for word in [0x55aa_1234u32, 1, 1] {
        out.extend(word.to_le_bytes());
    }
    out.push(0);
    out.resize(13 + len, fill);
    out
}

/// Sends the zip in small pieces that take their time (ms), so that the install reports several times.
struct Slow(Vec<u8>, u64);

struct Pieces<'a>(&'a [u8], u64);

impl Read for Pieces<'_> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        std::thread::sleep(Duration::from_millis(self.1));
        let n = self.0.len().min(buf.len()).min(30_000);
        buf[..n].copy_from_slice(&self.0[..n]);
        self.0 = &self.0[n..];
        Ok(n)
    }
}

impl Downloader for Slow {
    fn get(&self, _: &str, from: u64) -> Result<Response<'_>, String> {
        Ok(Response {
            partial: from > 0,
            body: Box::new(Pieces(&self.0[from as usize..], self.1)),
        })
    }
}

struct Pc {
    root: PathBuf,
    pack: PathBuf,
    zip: Vec<u8>,
}

impl Drop for Pc {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

impl Pc {
    fn new() -> Pc {
        let root = temp("progress");
        let citadel = root.join("game/game/citadel");
        put(&root.join(MARKER), "");
        put(
            &citadel.join("gameinfo.gi"),
            "\"GameInfo\"\r\n{\r\n\tgame\t\t\"citadel\"\r\n\tFileSystem\r\n\t{\r\n\t\tSearchPaths\r\n\t\t{\r\n\t\t\tGame\t\t\t\tcitadel\r\n\t\t\tGame\t\t\t\tcore\r\n\t\t}\r\n\t}\r\n\tConVars\r\n\t{\r\n\t\t\"fps_max\"\t\t\"400\"\r\n\t}\r\n}\r\n",
        );
        for dir in ["cfg", "addons"] {
            std::fs::create_dir_all(citadel.join(dir)).unwrap();
        }
        put(
            &root.join("steam/userdata/1001/1422450/local/cfg/video.txt"),
            "\"video.cfg\"\r\n{\r\n\t\"setting.knowndevice\"\t\t\"1\"\r\n\t\"setting.defaultres\"\t\t\"2560\"\r\n\t\"setting.defaultresheight\"\t\t\"1440\"\r\n}\r\n",
        );

        let pack = unpack_zip(zip_bytes().unwrap(), &root.join("new")).unwrap();
        let file = pack.join("manifest.json");
        let text = std::fs::read_to_string(&file).unwrap();
        let mut manifest: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).unwrap();
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let stored =
            zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
        let maps = manifest["sol"]["maps"].as_array_mut().unwrap();
        for (i, map) in maps.iter_mut().enumerate() {
            let id = map["id"].as_str().unwrap().to_string();
            let valve = citadel.join(format!("maps/{id}.vpk"));
            put(&valve, [i as u8; 100]);
            let bytes = map_bytes(i as u8, 100_000);
            let sol = root.join("sol").join(&id);
            put(&sol, &bytes);
            // the signature of a file below 1 MB starts with the MD5 of all of it
            map["md5"] = json!(map_signature(&sol).unwrap().split('_').next().unwrap());
            map["bytes"] = json!(bytes.len());
            map["signature"] = json!(map_signature(&valve).unwrap());
            map.as_object_mut().unwrap().remove("buildInfo");
            zip.start_file(map["zipPath"].as_str().unwrap(), stored).unwrap();
            zip.write_all(&bytes).unwrap();
        }
        let zip = zip.finish().unwrap().into_inner();
        manifest["sol"]["zipBytes"] = json!(zip.len());
        std::fs::write(&file, manifest.to_string()).unwrap();
        Pc { root, pack, zip }
    }

    /// Installs with `pick` changed in what the window shows, and gives the headlines in order.
    fn install(&self, pick: impl FnOnce(&mut Choices), works: bool) -> Vec<String> {
        self.install_at(130, pick, works).0
    }

    /// The same with a download that takes `ms` for each piece. Gives also the time left at each download step.
    fn install_at(
        &self,
        ms: u64,
        pick: impl FnOnce(&mut Choices),
        works: bool,
    ) -> (Vec<String>, Vec<Option<u32>>) {
        let options = Options {
            sandbox: Some(self.root.clone()),
            ..Options::default()
        };
        let session = Session::new(options, self.pack.clone()).unwrap();
        let mut choices: Choices = serde_json::from_value(session.setup("test").choices).unwrap();
        pick(&mut choices);
        let (_, plan) = session.plan(&choices).unwrap();
        let (mut said, mut shares, mut lefts) = (Vec::<String>::new(), Vec::new(), Vec::new());
        let options = InstallOptions {
            downloader: &Slow(self.zip.clone(), ms),
            game_running: &|| false,
            log_path: None,
        };
        let outcome = install::install(
            session.ctx.as_ref().unwrap(),
            &session.pack.manifest,
            &plan,
            &session.env,
            &options,
            &mut |e| {
                let text = match e {
                    Event::Status(text) => text,
                    Event::Progress { text, percent, left } => {
                        shares.push(percent);
                        let downloads = text == "Downloading Project Sol...";
                        assert!(left.is_none() || downloads, "time left at {text}");
                        if downloads {
                            lefts.push(left);
                        }
                        text
                    }
                };
                let text = text.trim_end_matches('.');
                assert!(
                    !text.contains(|c: char| c.is_ascii_digit()),
                    "a number in: {text}"
                );
                assert!(text.chars().count() <= LONGEST, "too long for one line: {text}");
                if said.last().is_none_or(|last| last != text) {
                    said.push(text.into());
                }
            },
        );
        match outcome {
            Outcome::Finished(f) => assert_eq!(f.failed, !works, "{:?}", f.error),
            other => panic!("{other:?}"),
        }
        assert!(
            shares.windows(2).all(|w| w[0] <= w[1]),
            "the bar went back: {shares:?}"
        );
        assert_eq!(shares.last(), Some(&100.0));
        (said, lefts)
    }
}

const BEFORE: [&str; 3] = [
    "Backing up your files",
    "Installing the mods",
    "Writing your settings",
];
const AFTER: [&str; 2] = ["Checking the installed files", "Cleaning up"];
const MAPS: [&str; 2] = ["Writing Sol's Midtown map", "Writing Sol's Hideout map"];

#[test]
fn every_step_has_one_headline_that_stays_still() {
    need_pack!();
    let pc = Pc::new();
    let all = |start: &[&'static str], maps: &[&'static str]| [start, &BEFORE, maps, &AFTER].concat();
    let light = |v: &'static str| move |c: &mut Choices| c.light = v.into();

    assert_eq!(pc.install(light("brighter"), true), all(&[], &[]), "without Sol");
    let first = pc.install(light("sol"), true);
    assert_eq!(first, all(&["Downloading Project Sol"], &MAPS), "downloaded");
    let colours = pc.install(|c| c.solc = "vibrant".into(), true);
    assert_eq!(colours, all(&[], &MAPS), "other colours");
    let out = pc.install(light("brighter"), true);
    assert_eq!(out, all(&[], &["Removing Sol's maps"]), "taken out");
    let saved = pc.install(light("sol"), true);
    assert_eq!(
        saved,
        all(&["Checking Project Sol"], &MAPS),
        "from the saved download"
    );
}

#[test]
fn a_failed_install_says_that_it_puts_the_files_back() {
    need_pack!();
    let pc = Pc::new();
    // a folder where the game's settings file belongs
    std::fs::create_dir_all(pc.root.join("game/game/citadel/cfg/autoexec.cfg/x")).unwrap();
    let said = pc.install(|_| {}, false);
    assert_eq!(said.last().unwrap(), "Putting your files back", "{said:?}");
}

#[test]
fn a_long_download_says_how_long_it_still_takes() {
    need_pack!();
    let pc = Pc::new();
    let (said, lefts) = pc.install_at(2600, |c| c.light = "sol".into(), true);
    assert_eq!(said[0], "Downloading Project Sol");
    // nothing in the first ten seconds, then whole minutes; the numbers themselves are tested in time_left.rs
    assert_eq!(lefts[0], None, "{lefts:?}");
    assert!(lefts.contains(&Some(0)), "{lefts:?}");
    assert!(lefts.iter().all(|l| l.is_none_or(|n| n == 0)), "{lefts:?}");
}

#[test]
fn the_window_is_told_the_time_left_only_when_there_is_one() {
    let step = |left| Step {
        name: "x".into(),
        share: 0.5,
        left,
    };
    let sent = |left| serde_json::to_value(step(left)).unwrap();
    assert_eq!(sent(Some(0)), json!({"name": "x", "share": 0.5, "left": 0}));
    assert_eq!(sent(None), json!({"name": "x", "share": 0.5}));
}
