//! What reaches the window in Russian from words the program makes up at run time, which the test of the tables
//! can't see. One test, so that the language it sets is nobody else's.
use dlpack_core::own::describe;
use dlpack_shell::own::Shown;
use dlpack_shell::own_words;
use dlpack_shell::trouble::{self, Places};
use dlpack_words::{Lang, set};

/// No English word is left: Latin letters only in names that stay.
fn russian(line: &str, names: &[&str]) {
    let mut rest = line.to_string();
    for name in names.iter().chain(&[
        "HUD",
        "Deadlock",
        "Steam",
        "GitHub",
        "GameBanana",
        "pak05",
        "gameinfo.gi",
        "Valve",
        "addons",
        "video.txt",
    ]) {
        rest = rest.replace(name, "");
    }
    assert!(!rest.chars().any(|c| c.is_ascii_alphabetic()), "{line}");
}

#[test]
fn what_is_put_together_at_run_time_is_russian() {
    set(Lang::Ru);
    let venator = "models/heroes/venator/a.vmdl_c";
    let mods: &[&[&str]] = &[
        &[venator],
        &[
            venator,
            "particles/abilities/venator/c.vpcf_c",
            "models/heroes/venator/gun/b.vmdl_c",
        ],
        &["models/heroes/abrams/a"],
        &["particles/abilities/haze/a"],
        &["models/heroes/haze/a", "models/heroes/lash/a"],
        &[
            "models/heroes/haze/a",
            "models/heroes/lash/a",
            "models/heroes/abrams/a",
        ],
        &["panorama/x"],
        &["panorama/unit_status/x"],
        &["panorama/minimap/x", "panorama/crosshair/x"],
        &[
            "panorama/minimap/x",
            "panorama/crosshair/x",
            "panorama/scoreboard/x",
        ],
        &["panorama/x", "sounds/x"],
        &["sounds/x"],
        &["sounds/music/x"],
        &["particles/x"],
        &["materials/x"],
        &["maps/x"],
        &["scripts/x"],
        &["resource/x", "other/x"],
        &["other/x"],
        &[],
    ];
    let names = ["Venator", "Abrams", "Haze", "Lash"];
    for paths in mods {
        let d = describe(paths.iter().copied());
        let does = if d.does.is_empty() {
            d.kinds.clone()
        } else {
            d.does.clone()
        };
        let about = if does.is_empty() {
            "pak05".to_string()
        } else {
            format!("{does}, pak05")
        };
        let shown = own_words::shown(Shown {
            title: d.title,
            about,
            source: "none",
        });
        russian(&shown.title, &names);
        russian(&shown.about, &names);
        for first in [
            format!("From GameBanana. {}, pak05", d.kinds),
            format!("Several mods in one. By Somebody. {}, pak05", d.kinds),
            format!("{}. No name in the file, pak05", d.does),
        ] {
            if d.does.is_empty() {
                continue;
            }
            let shown = own_words::shown(Shown {
                title: String::new(),
                about: first,
                source: "list",
            });
            russian(&shown.about, &["Venator", "Abrams", "Haze", "Lash", "Somebody"]);
        }
    }
    for raw in [
        "The list of mods on GitHub is damaged.",
        "No connection to GitHub.",
        "Stopped.",
        "The note about it in the backup is damaged.",
        "Keybinds you have changed since then stay.",
        "A game update has put Valve's own gameinfo.gi back. It stays.",
        "A video.txt stays as it is: the copy of yours in the backup can't be read.",
        "Not all of your graphics settings from before the pack are back in the game. The backup has them.",
        "The game picks its graphics settings anew at the next start: there was no backup of yours from before the pack.",
        "The game picks its graphics settings anew at the next start: it had none before the pack.",
        "Your graphics settings from before the pack are back. A Steam account that had none of its own then has none again.",
        "A Steam account that had no graphics settings of its own before the pack has none again.",
        "Your own mods stay in the addons folder, but the game does not load them now.",
        "Project Sol's maps stay as they are. They have changed since then.",
        "Project Sol's maps don't come back. The backup is incomplete.",
        "A map of another mod stays in addons\\maps.",
        dlpack_core::install::back::OFF_BACK,
        dlpack_core::install::back::OFF_MOVED,
        dlpack_core::install::back::OFF_LOST,
        "Something nobody has heard of (7).",
    ] {
        russian(&trouble::say(raw, &Places::default()), &["Project Sol"]);
    }
}
