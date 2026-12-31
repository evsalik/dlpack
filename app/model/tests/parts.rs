//! The three parts of the Graphics tab: which row is in which, what the line above them says, and what stays
//! as it was. One part is on the screen at a time.

use dlpack_model::view::{PartTab, RowKey, RowsPanel};
use dlpack_model::{Action, GraphicsPart, Model, Panel, Setup, Val};
use serde_json::{Value, json};

use GraphicsPart::{Detail, Main, More};

fn model(change: impl Fn(&mut Value)) -> Model {
    let mut setup: Value = serde_json::from_str(include_str!("setups/installed-1080.json")).unwrap();
    change(&mut setup);
    let setup: Setup = serde_json::from_value(setup).unwrap();
    let mut model = Model::new();
    model.apply(Action::Load {
        setup: Box::new(setup),
        picks: None,
    });
    model
}

#[test]
fn the_word_about_an_old_sol_stands_only_while_sol_is_picked() {
    let mut m = model(|s| s["solStale"] = json!(true));
    m.apply(Action::Toggle(Panel::Map));
    let shown = |m: &Model| {
        rows(m)
            .rows
            .into_iter()
            .find(|r| r.key == RowKey::SolNote)
            .unwrap()
            .shown
    };
    m.apply(pick("light", "game"));
    assert!(!shown(&m));
    m.apply(pick("light", "sol"));
    assert!(shown(&m));
}

fn graphics() -> Model {
    let mut m = model(|_| {});
    m.apply(Action::Toggle(Panel::Graphics));
    m
}

fn pick(id: &str, value: impl Into<Val>) -> Action {
    Action::Pick {
        id: id.to_string(),
        value: value.into(),
    }
}

fn rows(m: &Model) -> RowsPanel {
    m.view().rows.expect("a tab with rows is open")
}

/// The ids of the rows that can be seen, from the top down.
fn seen(m: &Model) -> Vec<String> {
    let shown = rows(m).rows.into_iter().filter(|r| r.shown);
    shown
        .map(|r| match r.key {
            RowKey::Setting(id) => id,
            RowKey::Own(id) => format!("own {id}"),
            RowKey::Mod(name) => format!("mod {name}"),
            other => panic!("a row that is not a setting: {other:?}"),
        })
        .collect()
}

fn tabs(m: &Model) -> Vec<PartTab> {
    rows(m).parts.expect("a line of parts").tabs
}

/// Which parts carry the white dot.
fn dotted(m: &Model) -> Vec<GraphicsPart> {
    tabs(m).into_iter().filter(|t| t.mine).map(|t| t.part).collect()
}

#[test]
fn the_line_names_three_parts_and_main_is_open() {
    let line: Vec<(GraphicsPart, String, bool)> = tabs(&graphics())
        .into_iter()
        .map(|t| (t.part, t.label, t.open))
        .collect();
    let want = [
        (Main, "Main", true),
        (Detail, "Detail", false),
        (More, "Show more (costs FPS)", false),
    ];
    assert_eq!(line, want.map(|(p, l, o)| (p, l.to_string(), o)));
}

#[test]
fn every_row_is_in_its_part_in_the_order_it_had() {
    let mut m = graphics();
    assert_eq!(seen(&m), ["res", "fov", "preset"]);
    m.apply(Action::Part(Detail));
    assert_eq!(seen(&m), ["textures", "filter", "shader", "cpu", "farz"]);
    m.apply(Action::Part(More));
    assert_eq!(seen(&m), ["see-far", "see-heroes", "see-effects", "see-glow"]);
}

/// The window slides a row in by the list it is in, so the list holds all of them whatever part is open.
#[test]
fn the_list_holds_the_rows_of_every_part() {
    let mut m = graphics();
    let keys = |m: &Model| rows(m).rows.into_iter().map(|r| r.key).collect::<Vec<_>>();
    let main = keys(&m);
    assert_eq!(main.len(), 12);
    m.apply(Action::Part(More));
    assert_eq!(keys(&m), main);
}

#[test]
fn a_frame_limit_of_the_players_own_is_in_main() {
    let mut m = model(|setup| {
        setup["choices"]["own"] = json!({"fps": true});
        setup["fpsLimit"] = json!("237");
    });
    m.apply(Action::Toggle(Panel::Graphics));
    assert_eq!(seen(&m), ["res", "fov", "own fps", "preset"]);
}

#[test]
fn the_part_stays_while_another_tab_is_looked_at() {
    let mut m = graphics();
    m.apply(Action::Part(Detail));
    m.apply(Action::Toggle(Panel::Map));
    assert!(rows(&m).parts.is_none(), "only Graphics has parts");
    m.apply(Action::Toggle(Panel::Graphics));
    assert_eq!(seen(&m)[0], "textures");
}

#[test]
fn a_change_puts_a_dot_on_its_part_and_says_what_it_is() {
    let mut m = graphics();
    assert_eq!(dotted(&m), []);
    m.apply(Action::Part(Detail));
    m.apply(pick("textures", 2));
    m.apply(Action::Part(More));
    m.apply(Action::Flip("see-glow".into()));
    assert_eq!(dotted(&m), [Detail, More]);
    let tips: Vec<Vec<String>> = tabs(&m).into_iter().map(|t| t.tip).collect();
    assert_eq!(
        tips,
        [
            vec![],
            vec!["Texture resolution (mip bias): 2".to_string()],
            vec!["Trooper and boss glow: On".to_string()],
        ]
    );
    assert!(seen(&m).contains(&"see-glow".to_string()), "and More stays open");
}

/// Preset sets rows that stand in another part: both say so.
#[test]
fn a_preset_dots_main_and_the_part_it_changed() {
    let mut m = graphics();
    m.apply(pick("preset", "qual"));
    assert_eq!(dotted(&m), [Main, Detail]);
}

#[test]
fn opening_the_tab_does_not_jump_to_the_part_with_a_change() {
    let mut m = model(|_| {});
    m.apply(pick("textures", 2));
    m.apply(Action::Toggle(Panel::Graphics));
    assert_eq!(seen(&m)[0], "res");
    assert_eq!(dotted(&m), [Detail]);
}

#[test]
fn a_pack_without_hidden_things_has_two_parts() {
    let mut m = model(|setup| setup["switches"] = json!([]));
    m.apply(Action::Toggle(Panel::Graphics));
    let parts: Vec<GraphicsPart> = tabs(&m).into_iter().map(|t| t.part).collect();
    assert_eq!(parts, [Main, Detail]);
}

/// The small heading over the switches said what they cost; the name of their part says it now.
#[test]
fn the_name_of_the_part_says_cost_fps_only_while_none_of_them_is_free() {
    let mut m = model(|setup| setup["switches"][1]["fps"] = json!(0));
    m.apply(Action::Toggle(Panel::Graphics));
    assert_eq!(tabs(&m)[2].label, "Show more");
}

#[test]
fn the_foot_keeps_room_for_the_open_part_only() {
    let mut m = graphics();
    let room = |m: &Model| rows(m).foot.room.join("\n");
    assert!(!room(&m).contains("glowing edge"));
    m.apply(Action::Part(More));
    assert!(room(&m).contains("glowing edge"));
}

#[test]
fn another_part_shuts_the_open_picture() {
    let mut m = graphics();
    m.apply(Action::Pictures(
        serde_json::from_value(json!({"preset": ["comp", "bal", "qual"]})).unwrap(),
    ));
    m.apply(Action::Peek(RowKey::Setting("preset".into())));
    assert!(m.ui.peek.is_some());
    m.apply(Action::Part(Detail));
    assert!(m.ui.peek.is_none());
}

#[test]
fn a_part_can_be_written_down() {
    let read: Action = serde_json::from_value(json!({"part": "more"})).unwrap();
    assert_eq!(read, Action::Part(More));
}
