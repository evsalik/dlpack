//! dlp-ship: publishes a change to the pack. Started without a job it asks; with flags it runs by itself.
//! The app downloads what mods.json lists, from the commit mods.json names.
mod ask;
mod edit;
mod git;
mod hub;
mod index;
mod pack;
mod picture;
mod previews;
mod publish;
mod release;
mod rows;
mod ship;
#[cfg(test)]
mod ship_tests;

use edit::{Bump, Fps, Label, NewMod};
use git::Git;
use previews::{Looks, Off};
use publish::{Change, Job};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const USAGE: &str = "dlp-ship publishes a change to the pack.

Double-click it, or drag the new .vpk onto it, and answer the questions. Or give the job:

  dlp-ship --mod \"HUD++\" --file new.vpk --note \"What changed\"
  dlp-ship --mod \"Thicker outlines\" --variant 3x --label 3x --file w.vpk --note \"New width\"
  dlp-ship --new \"Name\" --category fps|fixes|qol --short \"What it does\" --file new.vpk --note \"New\"
  dlp-ship --config --bump patch --note \"What changed\"   the files you edited in pack/

The pack's number goes up by itself: a changed mod is a patch (6.5.0 to 6.5.1), a new mod or choice is a minor
one (6.6.0). For your own edits say which: --bump patch or --bump minor (left out when you set the number in
manifest.json yourself).

A new FPS figure for the mod (left out: it keeps the one it has):
  --fps +7.9% --fps-low +8.1% --fps-build 6938 --fps-source \"Who measured it, on what\"
  --fps ~+1% is an estimate, --fps 0 takes the figure away

When the setting pictures of the app show what changes, it asks whether that looks different in the game now. In a
script say it yourself:
  --looks same        the pictures stay
  --looks different   they go until there are new ones

Also: --note can be given more than once. --tab map|graphics|sound  --tip \"...\"
--base-label \"...\"  --min-app 1.1.0  --repo <folder>  --no-push (commit only, no pull request)
--check (mods.json and previews.json match pack/ and previews/)
--reindex (new lists for the pack and the pictures as committed)  --compress

The setting pictures, taken in the game on that build:

  dlp-ship previews <folder> --build 6956     the folder holds <row>/<choice>.png, such as light/game.png
  dlp-ship previews --drop snow               takes a row's pictures off (--drop all: every row's)

The pictures of a row take the place of all it had. They are 1280x720, fov/3.png alone is 1792x1008. The app shows a
row's pictures when there is one of the game's own choice (off, for a switch) and one more.

A change goes to GitHub as a pull request and is live once its checks pass (usually a few minutes). That needs
gh, signed in (gh auth login). If a check fails, the pull request stays open: run dlp-ship again for the same
mod and the fix goes into it.

A new version of the app (nothing is committed or pushed; both files go to main through a pull request):

  dlp-ship --release path\\to\\DeadlockPack.exe   writes release.json and app.json for that build";

#[derive(Default)]
struct Args {
    repo: Option<PathBuf>,
    mod_: Option<String>,
    file: Option<PathBuf>,
    variant: Option<String>,
    label: Label,
    notes: Vec<String>,
    new: Option<String>,
    add: NewMod,
    fps: Fps,
    config: bool,
    bump: Option<Bump>,
    min_app: Option<String>,
    no_push: bool,
    check: bool,
    reindex: bool,
    compress: bool,
    release: Option<PathBuf>,
    looks: Option<Looks>,
    /// `dlp-ship previews`, its folder of pictures, the game build they were taken on and the rows to take off.
    previews: bool,
    pictures: Option<PathBuf>,
    build: Option<u32>,
    off: Off,
    /// A file dropped onto the program.
    dropped: Option<PathBuf>,
}

impl Args {
    fn has_job(&self) -> bool {
        self.mod_.is_some()
            || self.new.is_some()
            || self.file.is_some()
            || self.config
            || self.check
            || self.reindex
            || self.compress
            || self.release.is_some()
            || self.previews
    }

    /// What is given that does not go together.
    fn odd(&self) -> Result<(), String> {
        let no = |why: &str| Err(why.to_string());
        if self.previews {
            let other = self.mod_.is_some()
                || self.new.is_some()
                || self.file.is_some()
                || self.dropped.is_some()
                || self.release.is_some()
                || !self.notes.is_empty()
                || self.config
                || self.check
                || self.reindex
                || self.compress
                || self.looks.is_some();
            return match (&self.pictures, self.build) {
                _ if other => no("previews goes alone, with a folder and --build, or with --drop."),
                (Some(_), None) => no("Say which game build the pictures were taken on: --build 6956."),
                (None, Some(_)) => no("--build goes with a folder: dlp-ship previews <folder> --build 6956."),
                (None, None) if !self.off.all && self.off.rows.is_empty() => {
                    no("Give the folder with the pictures: dlp-ship previews <folder> --build 6956.")
                }
                _ => Ok(()),
            };
        }
        if self.build.is_some() || self.off.all || !self.off.rows.is_empty() {
            return no("--build and --drop go with previews: dlp-ship previews <folder> --build 6956.");
        }
        if self.looks.is_some() && (self.check || self.compress || self.release.is_some()) {
            return no("--looks goes with a change to the pack, or with --reindex.");
        }
        Ok(())
    }
}

fn parse(args: impl Iterator<Item = std::ffi::OsString>) -> Result<Args, String> {
    let mut a = Args::default();
    let mut it = args;
    while let Some(flag) = it.next() {
        let name = flag.to_string_lossy().into_owned();
        let mut value = || it.next().ok_or(format!("{name} needs a value."));
        let mut text = || {
            value()?
                .into_string()
                .map_err(|_| format!("{name}: that text cannot be read."))
        };
        match name.as_str() {
            "--repo" => a.repo = Some(value()?.into()),
            "--file" => a.file = Some(value()?.into()),
            "--release" => a.release = Some(value()?.into()),
            "--mod" => a.mod_ = Some(text()?),
            "--variant" => a.variant = Some(text()?),
            "--label" => a.label.label = Some(text()?),
            "--tip" => a.label.tip = Some(text()?),
            "--base-label" => a.label.base_label = Some(text()?),
            "--note" => a.notes.push(text()?),
            "--new" => a.new = Some(text()?),
            "--category" => a.add.category = text()?,
            "--short" => a.add.short = text()?,
            "--fps" => a.fps.average = Some(text()?),
            "--fps-low" => a.fps.low = Some(text()?),
            "--fps-source" => a.fps.source = Some(text()?),
            "--fps-build" => a.fps.build = Some(text()?),
            "--tab" => a.add.tab = Some(text()?),
            "--min-app" => {
                let v = text()?;
                if v.split(['.', '-'])
                    .take(3)
                    .filter(|p| p.parse::<u32>().is_ok())
                    .count()
                    != 3
                {
                    return Err(format!("--min-app is a version like 1.1.0, not {v}."));
                }
                a.min_app = Some(v);
            }
            "--config" => a.config = true,
            "--bump" => {
                a.bump = Some(match text()?.as_str() {
                    "patch" => Bump::Patch,
                    "minor" => Bump::Minor,
                    other => return Err(format!("--bump is patch or minor, not {other}.")),
                });
            }
            "--looks" => {
                a.looks = Some(match text()?.as_str() {
                    "same" => Looks::Same,
                    "different" => Looks::Different,
                    other => return Err(format!("--looks is same or different, not {other}.")),
                });
            }
            "--build" => {
                let v = text()?;
                let number = v.parse().ok().filter(|n| *n > 0);
                a.build = Some(number.ok_or(format!("--build is the game's number, like 6956, not {v}."))?);
            }
            "--drop" => match text()?.as_str() {
                "all" => a.off.all = true,
                row => a.off.rows.push(row.to_string()),
            },
            "previews" if !a.previews => a.previews = true,
            "--no-push" => a.no_push = true,
            "--check" => a.check = true,
            "--reindex" => a.reindex = true,
            "--compress" => a.compress = true,
            "--help" | "-h" | "/?" => return Err(USAGE.into()),
            _ if name.to_lowercase().ends_with(".vpk") => a.dropped = Some(flag.clone().into()),
            _ if a.previews && a.pictures.is_none() && !name.starts_with('-') => {
                a.pictures = Some(flag.clone().into());
            }
            _ => return Err(format!("Unknown: {name}\n\n{USAGE}")),
        }
    }
    a.odd()?;
    Ok(a)
}

fn is_repo(dir: &Path) -> bool {
    dir.join("pack").join("manifest.json").is_file() && dir.join(".git").exists()
}

/// The repository: --repo, else around the program or the current folder, else the one used last time, else asked.
fn find_repo(given: Option<PathBuf>, may_ask: bool) -> Result<PathBuf, String> {
    let not = |d: &Path| format!("{} is not the dlpack folder.", d.display());
    if let Some(dir) = given {
        return if is_repo(&dir) { Ok(dir) } else { Err(not(&dir)) };
    }
    let exe = std::env::current_exe().ok();
    let beside = exe.as_deref().and_then(Path::parent);
    let cwd = std::env::current_dir().ok();
    let around = beside
        .into_iter()
        .chain(cwd.as_deref())
        .flat_map(Path::ancestors)
        .find(|d| is_repo(d));
    if let Some(dir) = around {
        return Ok(dir.to_path_buf());
    }
    let memory = beside.map(|d| d.join("dlp-ship.repo.txt"));
    let last = memory
        .as_ref()
        .and_then(|m| std::fs::read_to_string(m).ok())
        .map(|t| PathBuf::from(t.trim()));
    if let Some(dir) = last.filter(|d| is_repo(d)) {
        return Ok(dir);
    }
    if !may_ask {
        return Err("Say where the dlpack folder is (--repo <folder>).".into());
    }
    let dir = ask::dragged(&ask::line(
        "Drag the dlpack folder onto this window, then press Enter:",
    )?);
    if !is_repo(&dir) {
        return Err(not(&dir));
    }
    if let Some(m) = memory {
        let _ = std::fs::write(m, dir.to_string_lossy().as_bytes());
    }
    Ok(dir)
}

fn after(pushed: bool) -> &'static str {
    if pushed {
        "Published. Apps see it within about 5 minutes."
    } else {
        "Committed, not pushed."
    }
}

fn published(index: &index::Index, pushed: bool) {
    let download: u64 = index
        .files
        .iter()
        .map(|f| f.gz.as_ref().map_or(f.size, |g| g.size))
        .sum();
    println!(
        "\nIndex {} for pack {}: {} files, {:.1} MB in all.\n{}",
        index.serial,
        index.pack,
        index.files.len(),
        download as f64 / 1e6,
        after(pushed)
    );
}

fn job_from(mut args: Args) -> Result<Job, String> {
    let change = if args.config {
        if args.mod_.is_some() || args.new.is_some() || args.file.is_some() {
            return Err("--config goes alone: it publishes the files edited in pack/.".into());
        }
        Change::Config
    } else {
        let file = args
            .file
            .take()
            .or_else(|| args.dropped.take())
            .ok_or("Give the new file (--file).")?;
        match (args.new.take(), args.mod_.take()) {
            (Some(name), None) => Change::New {
                new: NewMod { name, ..args.add },
                file,
            },
            (None, Some(which)) => Change::Mod {
                which,
                file,
                variant: args.variant.take().map(|id| (id, args.label.clone())),
            },
            _ => return Err("Say which mod (--mod \"Name\"), or --new \"Name\" for a new one.".into()),
        }
    };
    let fps = args.fps;
    if matches!(change, Change::Config)
        && [&fps.average, &fps.low, &fps.source, &fps.build]
            .iter()
            .any(|v| v.is_some())
    {
        return Err("--fps goes with --mod or --new. In a --config change, edit manifest.json.".into());
    }
    if !matches!(change, Change::Config) && args.bump.is_some() {
        return Err("--bump goes with --config. A mod's change picks its own number.".into());
    }
    Ok(Job {
        change,
        fps,
        notes: args.notes,
        min_app: args.min_app,
        bump: args.bump,
        looks: args.looks,
        push: !args.no_push,
    })
}

fn run(args: Args) -> Result<(), String> {
    let interactive = !args.has_job();
    let repo = find_repo(args.repo.clone(), interactive)?;
    let repo = std::path::absolute(&repo).map_err(|e| e.to_string())?;
    let git = Git::new(&repo)?;
    let hub = hub::Gh::new(&repo);
    let push = !args.no_push;
    if let Some(exe) = &args.release {
        let version = release::release(&git, exe)?;
        println!(
            "Wrote release.json and app.json for app {version}. Now, in this order:\n\
             1. Upload {} as DeadlockPack.exe to the release with the tag app-v{version}.\n\
             2. Once it downloads, put release.json and app.json on main through a pull request (main takes no\n\
             \x20  direct pushes).",
            exe.display()
        );
        return Ok(());
    }
    if args.check {
        let (index, pictures) = publish::check(&git)?;
        println!(
            "mods.json matches pack/: index {}, {} files.",
            index.serial,
            index.files.len()
        );
        if let Some(list) = pictures {
            println!(
                "previews.json matches previews/ and the pack: list {}, {} pictures.",
                list.serial,
                list.files.len()
            );
        }
        return Ok(());
    }
    if args.previews {
        let folder = args.pictures.as_deref().zip(args.build);
        let list = previews::publish(&git, folder, args.off, push, &hub)?;
        println!(
            "\nPicture list {}: {} pictures.\n{}",
            list.serial,
            list.files.len(),
            after(push)
        );
        return Ok(());
    }
    if args.compress {
        for path in pack::compress(&repo.join("pack"))? {
            println!("compressed pack/{path}");
        }
        return Ok(());
    }
    if args.reindex {
        published(
            &publish::reindex(&git, args.min_app.as_deref(), args.looks, push, &hub)?,
            push,
        );
        return Ok(());
    }
    let job = if interactive {
        println!("Publish a change to the pack\nFolder: {}", repo.display());
        if push {
            // said now, not after all the questions
            ship::Hub::ready(&hub)?;
        }
        match ask::job(&git, args.dropped, push)? {
            Some(job) => job,
            None => {
                println!("Nothing was published.");
                return Ok(());
            }
        }
    } else {
        job_from(args)?
    };
    published(&publish::publish(&git, &job, &hub)?, job.push);
    Ok(())
}

fn main() -> ExitCode {
    let args = match parse(std::env::args_os().skip(1)) {
        Ok(a) => a,
        Err(e) => {
            println!("{e}");
            return ExitCode::FAILURE;
        }
    };
    let interactive = !args.has_job();
    let result = run(args);
    if let Err(e) = &result {
        println!("\n{e}");
    }
    // a double-clicked window would close before it could be read
    if interactive {
        let _ = ask::line("\nPress Enter to close.");
    }
    if result.is_ok() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A command that says what to do is done without a question: each of these says it on its own.
    #[test]
    fn each_job_named_on_its_own_is_a_job() {
        let jobs: [fn(&mut Args); 9] = [
            |a| a.mod_ = Some("Orbs".into()),
            |a| a.new = Some("Big".into()),
            |a| a.file = Some("a.vpk".into()),
            |a| a.config = true,
            |a| a.check = true,
            |a| a.reindex = true,
            |a| a.compress = true,
            |a| a.release = Some("DeadlockPack.exe".into()),
            |a| a.previews = true,
        ];
        for (n, job) in jobs.iter().enumerate() {
            let mut args = Args::default();
            job(&mut args);
            assert!(args.has_job(), "job {n}");
        }
        assert!(!Args::default().has_job());
    }

    /// A mistyped word is said, never taken for a folder of pictures.
    #[test]
    fn a_word_it_does_not_know_is_refused() {
        let said = |words: &[&str]| {
            let words = words.iter().map(std::ffi::OsString::from);
            parse(words).err().unwrap_or_default()
        };
        assert!(said(&["chek"]).starts_with("Unknown: chek"));
        assert!(said(&["previews", "shots", "more", "--build", "6956"]).starts_with("Unknown: more"));
        assert!(said(&["previews", "--bild", "6956"]).starts_with("Unknown: --bild"));
    }
}
