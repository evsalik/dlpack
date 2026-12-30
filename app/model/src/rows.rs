//! The rows the window starts from, and uses where the pack says nothing.

use crate::pack::{Estimate, Group, Mod, Opt, Pack, Rec, Setting, Topic};
use crate::val::Val;
use std::collections::BTreeMap;

fn opt(id: impl Into<Val>, label: &str, tip: &str) -> Opt {
    Opt {
        id: id.into(),
        label: label.to_string(),
        tip: tip.to_string(),
        fps: None,
        cost: None,
        measured: false,
        end: false,
    }
}

/// A choice with a figure of the window's own, for a pack that says nothing of it.
fn gain(id: impl Into<Val>, label: &str, tip: &str, fps: &str) -> Opt {
    Opt {
        fps: Some(fps.to_string()),
        ..opt(id, label, tip)
    }
}

fn row(id: &str, topic: Topic, name: &str, about: &str, opts: Vec<Opt>) -> Setting {
    Setting {
        id: id.to_string(),
        topic,
        group: None,
        mod_name: None,
        name: name.to_string(),
        about: about.to_string(),
        more: None,
        start: Val::text(""),
        rec: Rec::None,
        stock: None,
        opts,
        only: None,
        needs: None,
        toggle: false,
        old: false,
        fine: false,
        explained: false,
        generic: false,
        see: None,
        cost: 0.0,
        fps: None,
        detail: false,
        exact: None,
    }
}

impl Setting {
    fn start(mut self, v: impl Into<Val>) -> Setting {
        self.start = v.into();
        self
    }

    /// Recommended, and what a first install starts with unless `start` says otherwise afterwards.
    fn rec(mut self, v: impl Into<Val>) -> Setting {
        let v = v.into();
        self.start = v.clone();
        self.rec = Rec::Is(v);
        self
    }

    fn stock(mut self, v: impl Into<Val>) -> Setting {
        self.stock = Some(v.into());
        self
    }

    fn of_mod(mut self, name: &str) -> Setting {
        self.mod_name = Some(name.to_string());
        self.group = Some(Group::Qol);
        self
    }

    fn kind(mut self, group: Group) -> Setting {
        self.group = Some(group);
        self
    }

    fn only_sol(mut self) -> Setting {
        self.only = Some(("light".to_string(), "sol".to_string()));
        self
    }

    fn fine(mut self) -> Setting {
        self.fine = true;
        self
    }

    fn toggle(mut self) -> Setting {
        self.toggle = true;
        self
    }
}

fn settings() -> Vec<Setting> {
    use Topic::{Graphics, Map, Mods, Sound};
    let voices = "Voice lines and pain sounds only. Pings stay as they are.";
    vec![
        // two mods that are a choice instead of a switch
        row(
            "flash",
            Mods,
            "Headshot-only hit flash",
            "Body hits never flash, headshots do.",
            vec![
                opt("off", "Off", "The game's own hit flashes."),
                opt(
                    "full",
                    "Whole body",
                    "A headshot turns the whole enemy yellow for 0.3 s.",
                ),
                opt(
                    "classic",
                    "Classic",
                    "A headshot gives the game's orange burst at the hit spot, at half size.",
                ),
            ],
        )
        .of_mod("Headshot-only hit flash")
        .rec("classic")
        .stock("off"),
        row(
            "thick",
            Mods,
            "Outline width",
            "Colour: in the game, Accessibility > Custom UI colors.",
            vec![
                opt("off", "Off", "The game's own outlines."),
                opt("1", "1x", "About twice the game's own width. DX11 only."),
                opt(
                    "1.5",
                    "1.5x",
                    "Almost three times the game's own width. DX11 only.",
                ),
                opt(
                    "2",
                    "2x",
                    "About four times the game's own width, softer edges. DX11 only.",
                ),
            ],
        )
        .of_mod("Thicker outlines")
        .rec("1")
        .stock("off"),
        row(
            "light",
            Map,
            "Lighting",
            "How the streets are lit.",
            vec![
                opt("game", "Game default", "Valve's own lighting."),
                gain(
                    "brighter",
                    "Brighter",
                    "CompLock's brighter, clearer map lighting.",
                    "+2.1%",
                ),
                opt(
                    "sol",
                    "Project Sol",
                    "Daytime maps by Mesh82023. 1 GB, once. FPS not measured.",
                ),
            ],
        )
        .start("brighter"),
        Setting {
            explained: true,
            ..row(
                "solc",
                Map,
                "Sol colours",
                "How strong the map's colours are. The textures stay the same.",
                vec![
                    opt("today", "Sol's own", "The colours as Sol's author made them."),
                    opt("richer", "Richer", "Halfway between Sol's own and Vibrant."),
                    opt(
                        "vibrant",
                        "Vibrant",
                        "The most colour, with slightly darker greys.",
                    ),
                ],
            )
            .rec("today")
            .only_sol()
        },
        Setting {
            old: true,
            fps: Some("+1.4%".to_string()),
            ..row(
                "low",
                Map,
                "Low detail map",
                "Simpler textures on the map, with the same shapes.",
                vec![
                    opt(
                        "on",
                        "On",
                        "Simpler textures on the map. The shapes stay the same.",
                    ),
                    opt("off", "Off", "The game's full map textures."),
                ],
            )
            .start("on")
            .stock("off")
            .toggle()
        },
        Setting {
            needs: Some("low".to_string()),
            ..row(
                "snow",
                Map,
                "Snow",
                "How much snow there is on the map.",
                vec![
                    opt("off", "None", "No snow at all."),
                    opt(
                        "ground",
                        "On the ground",
                        "Plain snow, without sparkle or footprints.",
                    ),
                    opt(
                        "falling",
                        "Snow + falling",
                        "Ground snow plus the game's falling flakes.",
                    ),
                ],
            )
            .rec("ground")
        },
        row(
            "hide",
            Mods,
            "Hideout fix",
            "Fixes the lights in the first Hideout after launch.",
            vec![
                opt(
                    "on",
                    "On",
                    "Normal lights and sky in the first Hideout after launch.",
                ),
                opt("off", "Off", "Turn it off if you lose FPS."),
            ],
        )
        .rec("on")
        .toggle()
        .kind(Group::Fix)
        .fine(),
        row(
            "res",
            Graphics,
            "Resolution",
            "The picture size the game runs at.",
            vec![
                opt(
                    "keep",
                    "Keep yours",
                    "The resolution and refresh rate you play at now.",
                ),
                opt("1920x1080", "1920×1080", "16:9."),
                opt("1440x1080", "1440×1080", "4:3, stretched to the full screen."),
                opt("custom", "Custom", "Type any size."),
            ],
        )
        .start("keep"),
        Setting {
            rec: Rec::Range(1.9, 2.5),
            ..row("fov", Graphics, "Field of view", "Higher shows more.", vec![]).start(2.4)
        },
        row(
            "preset",
            Graphics,
            "Preset",
            "How sharp the game looks. Too soft for you? Try Balanced.",
            vec![
                opt("comp", "Competitive", "Most FPS, least video memory."),
                opt(
                    "bal",
                    "Balanced",
                    "Sharper skins and distant floors. More video memory.",
                ),
                opt(
                    "qual",
                    "Quality",
                    "Sharpest picture, richer light. The most video memory.",
                ),
            ],
        )
        .rec("comp"),
        row(
            "textures",
            Graphics,
            "Texture resolution (mip bias)",
            "Lower is sharper. 4 uses the least video memory.",
            vec![
                opt(
                    4,
                    "4 lowest",
                    "Softest skins, props and signs. Least video memory.",
                ),
                opt(3, "3", "A bit sharper, still below the game's Low."),
                opt(2, "2", "The game's Low. Skins and signs clearly sharper."),
                opt(1, "1", "The game's Medium. Much more video memory."),
                opt(
                    0,
                    "0 highest",
                    "Sharpest. Some 8 GB cards lose FPS after about 20 minutes.",
                ),
            ],
        )
        .rec(4)
        .fine(),
        row(
            "filter",
            Graphics,
            "Filtering",
            "How sharp floors and walls stay at a distance.",
            vec![
                opt("bi", "Bilinear", "Floors and walls blur far away."),
                opt("a4", "4x", "Distant floors and walls stay sharper."),
                gain("a16", "16x", "Sharpest at an angle.", "~-1%"),
            ],
        )
        .rec("bi")
        .fine(),
        row(
            "shader",
            Graphics,
            "Shader detail",
            "How detailed light and reflections are.",
            vec![
                opt("low", "Low", "The simplest light on surfaces."),
                gain("med", "Medium", "Better light and reflections.", "~-2%"),
                gain(
                    "high",
                    "High",
                    "Adds area lights and reflections on rough surfaces.",
                    "~-4%",
                ),
            ],
        )
        .rec("low")
        .fine(),
        row(
            "cpu",
            Graphics,
            "Processor type",
            "Leave it on Auto. No effect has been proven.",
            vec![
                opt(
                    "auto",
                    "Auto",
                    "Picks the right one for the processor in this PC.",
                ),
                opt(
                    "-1",
                    "Older Intel",
                    "thread_pool_option -1. For Intel before the 12th gen.",
                ),
                opt(
                    "0",
                    "Newer Intel",
                    "thread_pool_option 0. For Intel 12th to 14th gen and Core Ultra.",
                ),
                opt("4", "AMD", "thread_pool_option 4. For AMD processors."),
            ],
        )
        .rec("auto")
        .fine(),
        row(
            "farz",
            Graphics,
            "Draw distance",
            "How far away the game still draws.",
            vec![
                gain("6000", "6000", "The far skyline is not drawn.", ""),
                opt("default", "Game's own", "Everything is drawn, however far."),
            ],
        )
        .rec("6000")
        .fine(),
        row(
            "voice",
            Sound,
            "Hero voices",
            "Voice lines and pain sounds. Pings stay as they are.",
            vec![
                opt(25, "25%", voices),
                opt(50, "50%", voices),
                opt(75, "75%", voices),
                opt(100, "100%", "Valve's own volume."),
            ],
        )
        .start(100)
        .stock(100),
        row(
            "bind",
            Sound,
            "IAD (instant air dash) keybind",
            "Mouse wheel down does an instant air dash and bhop.",
            vec![
                opt(
                    "on",
                    "On",
                    "One notch down on the mouse wheel does an instant air dash and bhop.",
                ),
                opt("off", "Off", "Your mouse wheel stays as you have it."),
            ],
        )
        .start("off")
        .toggle(),
    ]
}

/// Hero icons on the minimap: the game's own setting, with the sizes seen in the game. The row is only there where
/// the engine says where it stands, and the pack's lists recommend nothing for it.
pub(crate) fn hero_icons() -> Setting {
    let mut d = row(
        "heroicons",
        Topic::Mods,
        "Hero icons on the minimap",
        "How large the heroes are on the minimap. The game's own setting.",
        vec![
            opt(
                "game",
                "Game's own",
                "Nothing is written: your setting in the game counts.",
            ),
            opt(
                "small",
                "Smaller",
                "Others 5.5 instead of the game's 7, you 10 instead of 12.",
            ),
            opt(
                "large",
                "Larger",
                "Others 9 instead of the game's 7, you 14 instead of 12.",
            ),
        ],
    )
    .start("game");
    d.group = Some(Group::Qol);
    d
}

fn mods() -> Vec<Mod> {
    use Group::{Fix, Fps, Qol};
    let m = |name: &str, group: Group, tip: &str, fps: &str, old: bool| Mod {
        name: name.to_string(),
        group,
        tip: tip.to_string(),
        fps: fps.to_string(),
        old,
        tab: Topic::Mods,
        about: String::new(),
        start: true,
        rec: Some(true),
        at: Vec::new(),
    };
    let extra = |name: &str, tip: &str| Mod {
        start: false,
        rec: None,
        ..m(name, Qol, tip, "", false)
    };
    vec![
        m(
            "Sound update cap",
            Fps,
            "Less work for the processor. You can't hear it.",
            "+9.7%",
            false,
        ),
        m(
            "HUD++",
            Fps,
            "A cleaner HUD with cooldowns and timers. Costs less FPS.",
            "+7.9%",
            true,
        ),
        m(
            "Particle Pruning",
            Fps,
            "Warnings stay; glow, smoke and sparks go.",
            "+7.7%",
            true,
        ),
        m(
            "Flat HP bars",
            Fps,
            "Flat bars, yellow for enemies, with a large HP number.",
            "~+1%",
            false,
        ),
        m(
            "Bigger damage numbers",
            Fix,
            "A third bigger, and clear of the crosshair and HP bars.",
            "",
            false,
        ),
        m(
            "Smooth soul orb glow",
            Fix,
            "The glow stays visible at high FPS.",
            "",
            false,
        ),
        m(
            "Vindicta scope",
            Fix,
            "A plain round scope with thin crosshair lines.",
            "",
            false,
        ),
        m(
            "Clean teleporter wall",
            Fix,
            "A simpler teleporter model.",
            "",
            false,
        ),
        m(
            "Sinner's Sacrifice lights fix",
            Fix,
            "Fixes the lights on Sinner's Sacrifice machines.",
            "",
            false,
        ),
        m(
            "Headshot-only hit flash",
            Qol,
            "Body hits never flash, headshots do.",
            "",
            false,
        ),
        m(
            "Thicker outlines",
            Qol,
            "Thicker outlines around heroes. No effect with Vulkan.",
            "",
            false,
        ),
        m(
            "Alive counter (R6 style)",
            Qol,
            "Shows \"4 v 3\" for 4 s when a hero dies or respawns.",
            "",
            false,
        ),
        m(
            "No camera shake",
            Qol,
            "No screen shake from abilities, bosses and objectives.",
            "",
            false,
        ),
        m(
            "No UI blur",
            Qol,
            "No blur behind menus and HUD, which can cut stutter.",
            "",
            false,
        ),
        m(
            "No air move indicator",
            Qol,
            "Hides the air jump and dash pips by the stamina bar.",
            "",
            false,
        ),
        extra(
            "No music, quieter guns",
            "No music, quieter deaths, and your own gun a bit quieter.",
        ),
        extra("Kill sounds", "The Quake announcer calls your kill streaks."),
        Mod {
            at: vec!["4:3".to_string(), "5:4".to_string()],
            ..m(
                "4:3 menu fixes",
                Qol,
                "For 4:3 screens: makes the menus fit.",
                "",
                false,
            )
        },
    ]
}

/// The mods behind the three rows that are no mod's choice.
pub(crate) fn row_mods() -> BTreeMap<String, String> {
    [
        ("low", "Low detail map"),
        ("light", "Brighter lighting"),
        ("voice", "Voice lines"),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v.to_string()))
    .collect()
}

/// Deadlock's own value among the choices of a row that only the pack knows, by the pack's id of the row.
/// The pack's manifest has the values themselves; `tests/stock.rs` holds them against Deadlock's.
pub(crate) fn stock(see: &str) -> Option<Val> {
    let value = match see {
        "enemies" | "inputs" => "normal",
        "far" | "heroes" | "effects" | "glow" | "shadows" => "on",
        _ => return None,
    };
    Some(Val::text(value))
}

/// Where the figures come from, for a pack that doesn't say.
const SOURCE: &str = "From CompLock's tests and our estimate for the settings, not measured on this PC";

impl Pack {
    /// The window's own rows and mods, with nothing known about any pack or PC.
    pub fn built_in() -> Pack {
        Pack {
            settings: settings(),
            mods: mods(),
            estimate: Estimate {
                base: 12.0,
                farz: 2.0,
                ext: 1.0,
            },
            overlap: 0.0,
            figures: Vec::new(),
            elsewhere: Vec::new(),
            source: SOURCE.to_string(),
            measured: false,
            skins: Vec::new(),
            row_mod: row_mods(),
            renamed: Vec::new(),
            sol_colors: Vec::new(),
            sol_stale: false,
            sol_snow_stays: false,
            fps_limit: None,
            vsync: false,
            render_scale: None,
            version: String::new(),
            pack: String::new(),
            pack_in_game: String::new(),
            fps_now: None,
            newer: false,
            practice: false,
            path: String::new(),
            backup: String::new(),
        }
    }
}
