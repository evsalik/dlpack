//! The questions dlp-ship asks when it is started without a job (double-click, or a file dropped on it).
use crate::edit::{self, Bump, Fps, Label, NewMod};
use crate::git::Git;
use crate::pack::{self, text};
use crate::previews::{self, Looks};
use crate::publish::{self, Change, Job};
use serde_json::Value;
use std::io::Write;
use std::path::PathBuf;

pub fn line(question: &str) -> Result<String, String> {
    print!("{question} ");
    let _ = std::io::stdout().flush();
    let mut answer = String::new();
    let n = std::io::stdin()
        .read_line(&mut answer)
        .map_err(|e| e.to_string())?;
    if n == 0 {
        return Err("Stopped. Nothing was published.".into());
    }
    Ok(answer.trim().trim_start_matches('\u{feff}').to_string())
}

/// A path as a file dragged onto the window arrives: in quotes, or as PowerShell writes it.
pub fn dragged(answer: &str) -> PathBuf {
    let mut s = answer.trim();
    s = s.strip_prefix("& ").unwrap_or(s).trim();
    for q in ['"', '\''] {
        if let Some(inner) = s.strip_prefix(q).and_then(|r| r.strip_suffix(q)) {
            return PathBuf::from(if q == '\'' {
                inner.replace("''", "'")
            } else {
                inner.to_string()
            });
        }
    }
    PathBuf::from(s)
}

fn notes() -> Result<Vec<String>, String> {
    println!("\nWhat changed? One line for each change, an empty line when done.");
    let mut notes = Vec::new();
    loop {
        let n = line("  -")?;
        if !n.is_empty() {
            notes.push(n);
        } else if !notes.is_empty() {
            return Ok(notes);
        } else {
            println!("  Players see this, so at least one line.");
        }
    }
}

fn file(preset: Option<PathBuf>) -> Result<PathBuf, String> {
    if let Some(f) = preset {
        return Ok(f);
    }
    loop {
        let f = dragged(&line("\nDrag the new .vpk onto this window, then press Enter:")?);
        if f.is_file() {
            return Ok(f);
        }
        println!("  There is no file {}.", f.display());
    }
}

fn optional(question: &str) -> Result<Option<String>, String> {
    Ok(Some(line(question)?).filter(|a| !a.is_empty()))
}

fn required(question: &str) -> Result<String, String> {
    loop {
        if let Some(a) = optional(question)? {
            return Ok(a);
        }
    }
}

fn new_mod(manifest: &Value) -> Result<NewMod, String> {
    let name = required("\nThe new mod's name:")?;
    let short = required("One line that says what it does:")?;
    let categories: Vec<(&str, &str)> = pack::list(manifest, "categories")
        .iter()
        .map(|c| (text(c, "id"), text(c, "name")))
        .collect();
    let menu: Vec<String> = categories
        .iter()
        .enumerate()
        .map(|(i, c)| format!("{} {}", i + 1, c.1))
        .collect();
    let category = loop {
        let a = line(&format!("Which group? {}:", menu.join(", ")))?;
        let by_number = a
            .parse::<usize>()
            .ok()
            .and_then(|n| categories.get(n.wrapping_sub(1)));
        if let Some(c) = by_number.or_else(|| categories.iter().find(|c| c.0 == a)) {
            break c.0.to_string();
        }
    };
    Ok(NewMod {
        name,
        category,
        short,
        tab: None,
    })
}

/// A figure that can be read, or none.
fn number(question: &str) -> Result<Option<(String, bool)>, String> {
    loop {
        let Some(a) = optional(question)? else {
            return Ok(None);
        };
        match edit::percent(&a) {
            Ok((n, estimate)) => return Ok(Some((a, !estimate && n != 0.0))),
            Err(e) => println!("  {e}"),
        }
    }
}

/// The mod's FPS figure. `old`: the mod as it is, when it is in the pack already.
fn figure(old: Option<&Value>) -> Result<Fps, String> {
    let keep = match old {
        Some(_) => "Enter: keep the figure it has",
        None => "Enter for none",
    };
    let question =
        format!("\nFPS figure: measured average like +7.9, estimate like ~+1, 0 for none ({keep}):");
    let mut fps = Fps::default();
    let Some((average, measured)) = number(&question)? else {
        return Ok(fps);
    };
    fps.average = Some(average);
    if !measured {
        return Ok(fps);
    }
    fps.low = number("The measured 1% lows, in percent (Enter for none):")?.map(|n| n.0);
    let source = old.and_then(|m| m.get("gain")).map_or("", |g| text(g, "source"));
    fps.source = optional(&if source.is_empty() {
        "Who measured it, and on what (Enter for none):".to_string()
    } else {
        format!("Who measured it, and on what (Enter: {source}):")
    })?;
    fps.build = loop {
        let a = optional("The game build it was measured on (Enter for none):")?;
        if a.as_deref().is_none_or(|b| b.parse::<u64>().is_ok()) {
            break a;
        }
        println!("  A number like 6938.");
    };
    Ok(fps)
}

/// Which file of the mod: its own, one of its choices, or a new choice.
fn variant(m: &Value) -> Result<Option<(String, Label)>, String> {
    let key = edit::variant_list(m);
    let ids: Vec<String> = m
        .get(key)
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .map(|(k, _)| k.clone())
        .collect();
    let answer = if ids.is_empty() {
        line("\nPress Enter to replace the mod's file, or type + to add it as a new choice:")?
    } else {
        println!("\nWhich file?  Enter = the main one");
        for (i, id) in ids.iter().enumerate() {
            println!("  {}  {id}", i + 1);
        }
        println!("  +  a new choice");
        line(">")?
    };
    if answer.is_empty() {
        return Ok(None);
    }
    if let Some(id) = answer
        .parse::<usize>()
        .ok()
        .and_then(|n| ids.get(n.wrapping_sub(1)))
    {
        return Ok(Some((id.clone(), Label::default())));
    }
    if answer != "+" {
        return Err("That is not one of the choices. Nothing was published.".into());
    }
    let id = required("A short id for it (like 3x, 10 or bright):")?;
    let label = Some(required("Its name on the button:")?);
    let tip = optional("One line that explains it (Enter for none):")?;
    let base_label = match m.get("choice") {
        Some(_) => None,
        None => optional("And the name for the file the mod has now (Enter for Standard):")?,
    };
    Ok(Some((
        id,
        Label {
            label,
            tip,
            base_label,
        },
    )))
}

/// Asks for a job. None: the player of this tool wants to stop.
pub fn job(git: &Git, dropped: Option<PathBuf>, push: bool) -> Result<Option<Job>, String> {
    if push {
        println!("Getting the newest version from GitHub...");
        if let Err(e) = git.shown(&["pull", "--ff-only", "--quiet", "origin", "main"])
            // edits that GitHub merged while nothing was waiting are sorted out when they are published again
            && publish::dirty(git)?.is_empty()
        {
            return Err(e);
        }
    }
    let dir = git.repo.join("pack");
    let manifest = edit::read_manifest(&dir)?;
    let mods = edit::mods(&manifest)?;
    let edited = publish::dirty(git)?;
    let mut fps = Fps::default();
    let change = if !edited.is_empty() && dropped.is_none() {
        println!("\nThese files in pack/ were edited:\n{edited}");
        if !yes("Publish them?")? {
            return Ok(None);
        }
        Change::Config
    } else {
        println!();
        for (i, m) in mods.iter().enumerate() {
            let version = m.get("version").and_then(Value::as_u64).unwrap_or(0);
            println!("  {:>2}  {} (version {version})", i + 1, text(m, "name"));
        }
        println!("   n  a new mod\n   q  quit");
        let which = loop {
            let a = line("\nWhich mod is it?")?;
            match a.to_lowercase().as_str() {
                "q" => return Ok(None),
                "n" => break None,
                _ => {}
            }
            let by_number = a.parse::<usize>().ok().filter(|n| (1..=mods.len()).contains(n));
            match by_number
                .map(|n| n - 1)
                .or_else(|| edit::find(&manifest, &a).ok())
            {
                Some(at) => break Some(at),
                None => println!("  Type a number from the list, n or q."),
            }
        };
        match which {
            None => {
                let new = new_mod(&manifest)?;
                let file = file(dropped)?;
                fps = figure(None)?;
                Change::New { new, file }
            }
            Some(at) => {
                let m = &mods[at];
                let variant = variant(m)?;
                let file = file(dropped)?;
                // the figure is the mod's, not one of its further choices'
                if variant.is_none() {
                    fps = figure(Some(m))?;
                }
                Change::Mod {
                    which: text(m, "name").to_string(),
                    file,
                    variant,
                }
            }
        }
    };
    let notes = notes()?;
    let looks = looks(&previews::in_question(git, &change)?)?;
    let before = publish::committed_number(git)?;
    let bump = match &change {
        Change::Config if pack::version(&manifest) == before => Some(which_number(&before)?),
        _ => None,
    };
    let number = publish::number(&manifest, &before, &change, bump)?;
    let what = match &change {
        Change::Config => "the edited files".to_string(),
        Change::Mod { which, file, variant } => format!(
            "{which}{} from {}",
            variant.as_ref().map_or(String::new(), |v| format!(" ({})", v.0)),
            file.display()
        ),
        Change::New { new, file } => format!("the new mod {} from {}", new.name, file.display()),
    };
    if !yes(&format!("\nPublish {what} as pack {number} (now {before})?"))? {
        return Ok(None);
    }
    Ok(Some(Job {
        change,
        fps,
        notes,
        min_app: None,
        bump,
        looks,
        push,
    }))
}

/// `rows`: the setting pictures that show what is changed.
fn looks(rows: &[String]) -> Result<Option<Looks>, String> {
    if rows.is_empty() {
        return Ok(None);
    }
    println!(
        "\nThe app has pictures that show this, of: {}.\nIf they are out of date, they go until there are new ones.",
        rows.join(", ")
    );
    loop {
        match line("Does it look different now? (y/n)")?.to_lowercase().as_str() {
            "y" | "yes" => return Ok(Some(Looks::Different)),
            "n" | "no" => return Ok(Some(Looks::Same)),
            _ => println!("  Type y or n. Look at it in the game if you are not sure."),
        }
    }
}

fn which_number(before: &str) -> Result<Bump, String> {
    let (patch, minor) = (
        edit::next_number(before, Bump::Patch)?,
        edit::next_number(before, Bump::Minor)?,
    );
    println!(
        "\nWhich number does the pack get?\n  1  {patch}  a fix or a change\n  2  {minor}  something new to pick"
    );
    loop {
        match line(">")?.as_str() {
            "1" => return Ok(Bump::Patch),
            "2" => return Ok(Bump::Minor),
            _ => println!("  Type 1 or 2."),
        }
    }
}

fn yes(question: &str) -> Result<bool, String> {
    Ok(line(&format!("{question} (y/n)"))?
        .to_lowercase()
        .starts_with('y'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dragged_path_loses_its_quotes() {
        for given in [
            r#""C:\Windows\My mods\it's new.vpk""#,
            r#"'C:\Windows\My mods\it''s new.vpk'"#,
            r#"& 'C:\Windows\My mods\it''s new.vpk'"#,
            r#"C:\Windows\My mods\it's new.vpk  "#,
        ] {
            assert_eq!(
                dragged(given),
                PathBuf::from(r"C:\Windows\My mods\it's new.vpk"),
                "{given}"
            );
        }
    }
}
