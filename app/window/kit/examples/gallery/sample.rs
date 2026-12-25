//! Sample data for the gallery: the Mods page of somebody who has the pack, as the 1.3.x page
//! showed it, so that the gallery can be laid over pictures of that page.

pub struct Mod {
    pub name: &'static str,
    pub gain: &'static str,
    pub note: &'static str,
    pub new: bool,
    pub on: bool,
    /// What "What they do" says under the name.
    pub what: &'static str,
    /// Foot line while pointing at the row.
    pub about: &'static str,
}

pub struct Choice {
    pub name: &'static str,
    pub options: &'static [&'static str],
    pub picked: usize,
    pub recommended: usize,
    pub in_game: usize,
    pub what: &'static str,
    pub about: &'static str,
}

pub struct Group {
    pub title: &'static str,
    /// More FPS has full-width rows; the others two columns.
    pub full: bool,
    pub fresh: bool,
    pub choices: &'static [Choice],
    pub mods: &'static [Mod],
}

pub const TABS: [(&str, u8); 6] = [
    ("Map", 2),
    ("Graphics", 1),
    ("Sound and keys", 0),
    ("Mods", 2),
    ("Your mods", 0),
    ("Full list", 0),
];
pub const MODS_TAB: usize = 3;

pub const GROUPS: [Group; 3] = [
    Group {
        title: "More FPS",
        full: true,
        fresh: false,
        choices: &[],
        mods: &[
            Mod {
                name: "Sound update cap",
                gain: "+9.7% FPS",
                note: "",
                new: false,
                on: true,
                what: "Updates positional sound less often. Not audible.",
                about: "The game works out where every playing sound comes from on every frame, around 80 at once in a team fight. This does it about 60 times a second for each sound, which saves processor time. New sounds still start at once.",
            },
            Mod {
                name: "HUD++",
                gain: "+7.9% FPS",
                note: "partly outdated",
                new: false,
                on: true,
                what: "CompLock's faster HUD, with 4:3 fixes.",
                about: "CompLock's cleaner HUD: cooldowns in seconds, team souls, boss timers, a clean minimap and one running damage total per target. The top bar, lower HUD and minimap redraw 30 times a second, which saves FPS. It has its own settings panel.",
            },
            Mod {
                name: "Particle Pruning",
                gain: "+7.7% FPS",
                note: "partly outdated",
                new: false,
                on: true,
                what: "Warnings stay; glow, smoke and sparks go.",
                about: "CompLock's lighter effects: abilities, items and explosions keep their shapes and warnings, but lose glow, smoke, sparks and flashes. The map loses fog, steam and street light glow. Tracers and hits are the game's own, without blood and debris on heroes.",
            },
            Mod {
                name: "Flat HP bars",
                gain: "about +1% FPS",
                note: "",
                new: false,
                on: true,
                what: "Flat bars, yellow for enemies, with a large HP number.",
                about: "jcStani's flat health bars for heroes, yellow for enemies, with a large HP number. Names, stamina pips, the kill streak flame and the Assassinate text are left out, so there is less over each head. Troopers and bosses keep the game's own bars.",
            },
        ],
    },
    Group {
        title: "Must-have fixes",
        full: false,
        fresh: true,
        choices: &[],
        mods: &[
            Mod {
                name: "Bigger damage numbers",
                gain: "",
                note: "",
                new: false,
                on: true,
                what: "A third bigger, and clear of the crosshair and HP bars.",
                about: "The running damage totals are a third bigger (24 px instead of 18) and sit about 32 px higher, clear of the crosshair and the enemy's HP bar. Nothing else about the numbers changes.",
            },
            Mod {
                name: "Smooth soul orb glow",
                gain: "",
                note: "",
                new: false,
                on: true,
                what: "The glow stays visible at high FPS.",
                about: "Above 60 FPS the game fades out the glow around soul orbs. This keeps it visible at any frame rate and updates it every frame, so orbs stay easy to spot. It is laund_'s Highfps Souls Outline fix, made to work with Particle Pruning.",
            },
            Mod {
                name: "Vindicta scope",
                gain: "",
                note: "",
                new: true,
                on: true,
                what: "A plain round scope with thin crosshair lines.",
                about: "Gives Vindicta a plain round scope with thin crosshair lines. The charge ring of Assassinate moves down and to the left, off the crosshair. Other abilities keep their rings where they are. New in the pack.",
            },
            Mod {
                name: "Clean teleporter wall",
                gain: "",
                note: "",
                new: false,
                on: true,
                what: "A simpler teleporter model.",
                about: "A simpler model for the teleporters, by Mixboat. Their decorations are see-through from behind, so they don't block your view.",
            },
            Mod {
                name: "Sinner's Sacrifice lights fix",
                gain: "",
                note: "",
                new: false,
                on: true,
                what: "Fixes the lights on Sinner's Sacrifice machines.",
                about: "With low detail settings like this pack's, the lights on the Sinner's Sacrifice machines can shrink to small triangles. This puts them right, with HoppCX's version of the model. No FPS change.",
            },
        ],
    },
    Group {
        title: "Quality of life",
        full: false,
        fresh: true,
        choices: &[
            Choice {
                name: "Headshot-only hit flash",
                options: &["Off", "Whole body", "Classic"],
                picked: 2,
                recommended: 2,
                in_game: 2,
                what: "Body hits never flash, headshots do.",
                about: "Body hits no longer light up the enemy, so a flash always means a headshot. Classic is the game's orange burst at the hit spot, at half size. Whole body turns the enemy yellow for 0.3 s, as in Pidjan's QoL Lock.",
            },
            Choice {
                name: "Outline width",
                options: &["Off", "1x", "1.5x", "2x"],
                picked: 1,
                recommended: 1,
                in_game: 1,
                what: "Thicker outlines. DX11 only.",
                about: "Makes the outlines the game already draws thicker, so heroes stand out more. 1x is CompLock's original, wider ones have softer edges. DX11 only: with Vulkan nothing changes. Colour: in the game, Accessibility > Custom UI colors.",
            },
        ],
        mods: &[
            Mod {
                name: "Alive counter (R6 style)",
                gain: "",
                note: "",
                new: false,
                on: true,
                what: "Shows \"4 v 3\" for 4 s when a hero dies or respawns.",
                about: "The moment a hero dies or respawns, shows how many are alive on each side under the clock, such as \"4 v 3\" with your team first. It stays for 4 s, also in the middle of a fight. Players who left the match don't count.",
            },
            Mod {
                name: "No camera shake",
                gain: "",
                note: "",
                new: false,
                on: true,
                what: "No screen shake from abilities, bosses and objectives.",
                about: "Takes out 29 screen shakes: hero abilities such as Dynamo's Singularity and Lash's Ground Strike, and the deaths of the big bosses. The abilities themselves look the same, only the shaking is gone.",
            },
            Mod {
                name: "No UI blur",
                gain: "",
                note: "",
                new: false,
                on: true,
                what: "No blur behind menus and HUD, which can cut stutter.",
                about: "Turns off the blur the game draws behind menus and HUD panels (Sqooky's Blur Disabler). What is behind them stays sharp, and opening them can stutter less. In a fight nothing changes.",
            },
            Mod {
                name: "No air move indicator",
                gain: "",
                note: "",
                new: true,
                on: true,
                what: "Hides the air jump and dash pips by the stamina bar.",
                about: "Hides the small air jump and dash pips next to the stamina bar, which came with build 6871. The stamina bar stays, and your moves work as before. New in the pack.",
            },
            Mod {
                name: "No music, quieter guns",
                gain: "",
                note: "",
                new: false,
                on: true,
                what: "No music, quieter deaths, your own gun 5 dB quieter.",
                about: "No music in the menu, the Hideout or a match. Death sounds are quieter and your own gun is 5 dB quieter, so other sounds stand out more. Pausing, the end of a match and opening the shop are silent too. The short sounds for objectives stay.",
            },
            Mod {
                name: "Kill sounds",
                gain: "",
                note: "",
                new: false,
                on: true,
                what: "Quake kill sounds.",
                about: "The Quake announcer, in a female voice, calls first blood and kill streaks instead of the game's own sounds. Nothing on the screen changes.",
            },
            Mod {
                name: "4:3 menu fixes",
                gain: "",
                note: "",
                new: false,
                on: true,
                what: "Builds editor, draft, profile, Watch page, scoreboard.",
                about: "Refits the builds editor, item draft, profile, Watch page and post-game scoreboard to narrow screens. It only touches the game's 4:3 layout, so at 16:9 it changes nothing.",
            },
        ],
    },
];
