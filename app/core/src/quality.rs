//! Your settings and the Graphics card (L2627-2897): personal rows, the install record, the manifest's "quality"
//! controls and what each pick writes.
use crate::context::Context;
use crate::exact::{self, Stretch};
use crate::gameinfo;
use crate::ps::{self, CiMap, eq_ci, list, prop, str_of, truthy};
use crate::video::Values;
use regex_lite::Regex;
use serde_json::Value;

/// One personal setting whose value on this PC differs from the pack's.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    /// "gi|name" or "video|key".
    pub id: String,
    pub file: &'static str,
    pub name: String,
    pub mine: String,
    pub pack: String,
    pub keep_by_default: bool,
}

fn names_in(v: &Value, key: &str) -> Vec<String> {
    list(prop(v, key)).into_iter().map(|x| str_of(Some(x))).collect()
}

/// Get-PersonalRows (L2627).
pub fn personal_rows(ctx: &Context, manifest: &Value) -> Vec<Row> {
    let mut rows = Vec::new();
    for name in names_in(manifest, "gameinfoPersonal") {
        let (Some(mine), Some(pack)) = (ctx.user_gi.get(&name), ctx.pack_gi.get(&name)) else {
            continue;
        };
        if ps::same_value(mine, pack) {
            continue;
        }
        rows.push(Row {
            id: format!("gi|{name}"),
            file: "gameinfo.gi",
            mine: mine.clone(),
            pack: pack.clone(),
            name,
            keep_by_default: !ctx.gameinfo_is_stock,
        });
    }
    // videoPersonal is always kept by default; the menu's picture settings only on an update.
    for (list_name, keep) in [("videoPersonal", true), ("videoMenuKept", !ctx.first_install)] {
        for key in names_in(manifest, list_name) {
            let (Some(mine), Some(pack)) = (ctx.user_video_values.get(&key), ctx.pack_video_values.get(&key))
            else {
                continue;
            };
            if ps::same_value(mine, pack) {
                continue;
            }
            rows.push(Row {
                id: format!("video|{key}"),
                file: "video.txt",
                mine: mine.into(),
                pack: pack.into(),
                name: key,
                keep_by_default: keep,
            });
        }
    }
    rows
}

/// A value of the install record, or null.
pub fn record<'a>(ctx: Option<&'a Context>, name: &str) -> Option<&'a Value> {
    prop(ctx?.install_record.as_ref()?, name).filter(|v| !v.is_null())
}

/// `Get-WidthPick`: the width picked at the last install, else 1.5x. Not read from the installed file: packs up to
/// 5.5.0 installed the 1x file as their only one. A first install starts with the recommended width.
pub fn width_pick(ctx: Option<&Context>, manifest: &Value) -> String {
    if ctx.is_some_and(|c| c.first_install) {
        return crate::variants::recommended_width(manifest);
    }
    let last = str_of(record(ctx, "outlineWidth"));
    let offered = !last.is_empty()
        && crate::variants::width_mod(manifest).is_some_and(|m| {
            prop(&m.raw, "widthVariants")
                .and_then(|v| prop(v, &last))
                .is_some()
        });
    if offered { last } else { "1.5x".into() }
}

/// Get-HideoutFixPick (L2702).
pub fn hideout_fix_pick(ctx: Option<&Context>) -> bool {
    !truthy(record(ctx, "hideoutFixOff"))
}

pub fn controls(manifest: &Value) -> Vec<&Value> {
    match prop(manifest, "quality") {
        Some(q) if truthy(Some(q)) => list(prop(q, "controls")),
        _ => Vec::new(),
    }
}

pub fn presets(manifest: &Value) -> Vec<&Value> {
    prop(manifest, "quality")
        .map(|q| list(prop(q, "presets")))
        .unwrap_or_default()
}

/// What the pack's own config gained in FPS when a line of it changed: each has a `name`, `fps`, and in `was` the
/// lines of gameinfo.gi as the packs before had them, by name.
pub fn config_gains(manifest: &Value) -> Vec<&Value> {
    ps::list(prop(manifest, "configGains"))
}

/// The rows of the window that are no control and can have figures in the manifest's `measured.rows`, with the
/// choices a figure can be for. "brighter" is not among them: that is a mod with a figure of its own.
pub const MEASURED_ROWS: [(&str, &[&str]); 3] = [
    ("snow", &["off", "ground", "falling"]),
    ("hide", &["on", "off"]),
    ("light", &["game", "sol"]),
];

pub fn text(v: &Value, key: &str) -> String {
    str_of(prop(v, key))
}

pub fn positions(control: &Value) -> Vec<&Value> {
    list(prop(control, "positions"))
}

/// `adds` of a control: lines of it that the pack's gameinfo.gi does not have. A choice that needs such a line puts it
/// in; on a choice with null there it is not written.
pub fn adds(control: &Value) -> Vec<String> {
    names_in(control, "adds")
}

/// Whether the control is a row of values in the part "Detail" of Graphics.
pub fn is_detail(control: &Value) -> bool {
    text(control, "part") == "detail"
}

/// The line that a line of `adds` is put behind: one the pack always has.
const BEHIND: &str = "r_aspectratio";

/// Get-QualityNames (L2715): the names some positions write into "video", "gameinfo" or "autoexec".
pub fn names(positions: &[&Value], part: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for pos in positions {
        if let Some(o) = prop(pos, part).and_then(Value::as_object) {
            for k in o.keys() {
                if !out.contains(k) {
                    out.push(k.clone());
                }
            }
        }
    }
    out
}

fn value_of(pos: &Value, part: &str, name: &str) -> String {
    str_of(prop(pos, part).and_then(|p| prop(p, name)))
}

fn is_video(name: &str) -> bool {
    ps::lower_inv(name).starts_with("setting.")
}

/// Get-QualityProblems (L2727): what is wrong with the manifest's sections.
pub fn problems(manifest: &Value, pack_gameinfo: &str) -> Vec<String> {
    let mut out = Vec::new();
    let entries = gameinfo::entries(pack_gameinfo);
    if let Some(h) = prop(manifest, "hideoutFix") {
        for name in names_in(h, "gameinfoOff") {
            if gameinfo::select(&entries, &name).is_empty() {
                out.push(format!("hideoutFix: pack gameinfo.gi has no line for {name}"));
            }
        }
    }
    let mut ids: CiMap<Vec<String>> = CiMap::new();
    for c in controls(manifest) {
        let cid = text(c, "id");
        let pos_ids: Vec<String> = positions(c).iter().map(|p| text(p, "id")).collect();
        let default = text(c, "default");
        if !pos_ids.iter().any(|p| eq_ci(p, &default)) {
            out.push(format!(
                "control {cid}: its default '{default}' is not one of its positions"
            ));
        }
        ids.insert(cid.clone(), pos_ids);
        let joined = |ps_: &[&Value], part: &str| {
            let mut n = names(ps_, part);
            n.sort_by_key(|s| ps::fold(s));
            ps::fold(&n.join(","))
        };
        for part in ["video", "gameinfo", "autoexec"] {
            let all = joined(&positions(c), part);
            for pos in positions(c) {
                if joined(&[pos], part) != all {
                    out.push(format!(
                        "control {cid}, position {}: its {part} names differ from the other positions'",
                        text(pos, "id")
                    ));
                }
            }
        }
        for name in names(&positions(c), "gameinfo") {
            let added = adds(c).iter().any(|a| eq_ci(a, &name));
            if !added && gameinfo::select(&entries, &name).is_empty() {
                out.push(format!("control {cid}: pack gameinfo.gi has no line for {name}"));
            }
        }
        for name in names_in(c, "match") {
            let part = if is_video(&name) { "video" } else { "gameinfo" };
            if !names(&positions(c), part).iter().any(|n| eq_ci(n, &name)) {
                out.push(format!(
                    "control {cid}: its match {name} is not one of the values it writes"
                ));
            }
        }
    }
    for pr in presets(manifest) {
        for (name, value) in prop(pr, "picks").and_then(Value::as_object).into_iter().flatten() {
            let value = str_of(Some(value));
            if !ids.get(name).is_some_and(|v| v.iter().any(|p| eq_ci(p, &value))) {
                out.push(format!(
                    "preset {}: {name} '{value}' does not exist",
                    text(pr, "id")
                ));
            }
        }
    }
    out
}

/// Where a Graphics control stands: a position id, "=n" for a number on its stretch, or "yours" for values the pack
/// does not offer.
#[derive(Debug, Clone, PartialEq)]
pub struct Pick {
    pub id: String,
    pub text: Option<String>,
}

/// Get-QualityPick (L2766): where a control starts, so that installing again keeps what is there.
pub fn pick(ctx: Option<&Context>, manifest: &Value, control: &Value) -> Pick {
    let mut pick = Pick {
        id: text(control, "default"),
        text: None,
    };
    let Some(ctx) = ctx else { return pick };
    let cid = text(control, "id");
    let stretch = exact::of(manifest, &cid);
    let graphics = record(Some(ctx), "graphics").filter(|g| truthy(Some(g)));
    if ctx.gameinfo_is_stock {
        if let Some(last) = graphics.and_then(|g| prop(g, &cid)) {
            let last = str_of(Some(last));
            // the position a number counts as where the game's menu is asked
            let mut near = None;
            if positions(control).iter().any(|p| eq_ci(&text(p, "id"), &last)) {
                pick.id = last;
            } else if let Some(s) = &stretch
                && let Some(n) = s.picked(&last)
                && s.named(n).is_none()
            {
                near = s.nearest(n, &pick.id).map(str::to_string);
                pick.id = last;
            }
            // a game update leaves video.txt alone: a choice made in the game's menu since the last install wins
            for name in names_in(control, "match") {
                if !is_video(&name) {
                    continue;
                }
                let Some(menu) = ctx.user_video_values.get(&name) else {
                    continue;
                };
                let with: Vec<String> = positions(control)
                    .into_iter()
                    .filter(|p| {
                        prop(p, "video").is_some() && ps::same_value(&value_of(p, "video", &name), menu)
                    })
                    .map(|p| text(p, "id"))
                    .collect();
                let now = near.as_ref().unwrap_or(&pick.id);
                if let Some(first) = with.first()
                    && !with.iter().any(|id| eq_ci(id, now))
                {
                    pick.id = first.clone();
                }
            }
        }
        return pick;
    }
    // needsCard: these values count only when the last install had the Graphics card.
    if truthy(prop(control, "needsCard")) && graphics.is_none() {
        return pick;
    }
    let mut mine = Values::default();
    for name in names_in(control, "match") {
        if is_video(&name) {
            if let Some(v) = ctx.user_video_values.get(&name) {
                mine.set(name, v);
            }
        } else if let Some(v) = ctx.user_gi.get(&name) {
            mine.set(name, v.clone());
        }
    }
    if before_control(control, graphics, &mine) && !mine.is_empty() {
        return pick;
    }
    // before "yours": a number on the stretch is a value the app can set
    if let Some(s) = &stretch
        && let Some(n) = own_in_game(ctx, control, s)
    {
        pick.id = format!("={}", exact::text(n));
        return pick;
    }
    if mine.is_empty() {
        return pick;
    }
    for pos in positions(control) {
        let same = mine.iter().all(|(name, v)| {
            ps::same_value(
                &value_of(pos, if is_video(name) { "video" } else { "gameinfo" }, name),
                v,
            )
        });
        if same {
            pick.id = text(pos, "id");
            return pick;
        }
    }
    pick.id = "yours".into();
    pick.text = Some(mine.iter().map(|(_, v)| v).collect::<Vec<_>>().join(", "));
    pick
}

/// The number the game has, where it is on the stretch and no named choice's.
fn own_in_game(ctx: &Context, control: &Value, s: &Stretch) -> Option<f64> {
    let n = match &s.add {
        None => s.in_game(&ctx.user_gi)?,
        // the line has the value of a named stop, the second one what the number is past it
        Some((second, base)) => {
            let there = ctx.user_gi.get(&s.line)?;
            let past = ctx.user_gi.get(second)?.trim().parse::<f64>().ok()? - base;
            let stops = positions(control);
            s.at.iter().find_map(|(choice, at)| {
                let stop = stops.iter().find(|p| eq_ci(&text(p, "id"), choice))?;
                let n = at + past;
                let fits = ps::same_value(&value_of(stop, "gameinfo", &s.line), there)
                    && s.below(n).is_some_and(|b| eq_ci(b.0, choice));
                (fits && s.on_step(n)).then_some(n)
            })?
        }
    };
    s.named(n).is_none().then_some(n)
}

/// Whether the game has only what packs wrote before they had this control (its `was`: values of gameinfo.gi by name).
/// That was nobody's pick, so the control's default counts. Once an install knew the control, the same values are one.
fn before_control(control: &Value, graphics: Option<&Value>, mine: &Values) -> bool {
    let Some(was) = prop(control, "was").filter(|w| w.is_object()) else {
        return false;
    };
    !knows(graphics, control)
        && mine
            .iter()
            .all(|(name, v)| prop(was, name).is_some_and(|w| ps::same_value(&str_of(Some(w)), v)))
}

/// Whether the last install had this control, so that where it stands is a pick.
pub fn knew(ctx: &Context, control: &Value) -> bool {
    knows(record(Some(ctx), "graphics"), control)
}

fn knows(graphics: Option<&Value>, control: &Value) -> bool {
    graphics.and_then(|g| prop(g, &text(control, "id"))).is_some()
}

fn label(control: &Value, id: &str, own: Option<&str>, unit: &str) -> String {
    if let Some(n) = id.strip_prefix('=') {
        return format!("{n} {unit}").trim_end().to_string();
    }
    if eq_ci(id, "yours") {
        return format!("yours ({})", own.unwrap_or_default());
    }
    positions(control)
        .iter()
        .find(|p| eq_ci(&text(p, "id"), id))
        .map_or_else(|| id.to_string(), |p| text(p, "label"))
}

/// Get-QualityPreset (L2813): the preset whose picks are all what is picked now.
pub fn preset<'a>(manifest: &'a Value, picks: &CiMap<String>) -> Option<&'a Value> {
    if picks.is_empty() || controls(manifest).is_empty() {
        return None;
    }
    presets(manifest).into_iter().find(|pr| {
        prop(pr, "picks")
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
            .all(|(name, v)| eq_ci(picks.get(name).map_or("", |s| s), &str_of(Some(v))))
    })
}

/// What the picks write.
#[derive(Default)]
pub struct Writes {
    pub video: Values,
    pub set: CiMap<String>,
    pub off: Vec<String>,
    /// `None`: the line in the pack's autoexec block is switched off.
    pub auto: CiMap<Option<String>>,
    pub review: Vec<String>,
    pub picks: CiMap<String>,
    pub short: Vec<String>,
    /// Lines an own value needs that the pack's gameinfo.gi does not have: (behind the line of, name, value).
    pub new_lines: Vec<(String, String, String)>,
    /// What the log of the install should say.
    pub log: Vec<String>,
}

/// Get-QualityWrites (L2825).
pub fn writes(ctx: &Context, manifest: &Value, picks: &CiMap<String>) -> Writes {
    let mut w = Writes::default();
    for c in controls(manifest) {
        let cid = text(c, "id");
        let mut id = text(c, "default");
        if let Some(p) = picks.get(&cid).filter(|p| !p.is_empty()) {
            id = p.clone();
        }
        let now = pick(Some(ctx), manifest, c);
        if eq_ci(&id, "yours") && !eq_ci(&now.id, "yours") {
            id = now.id.clone();
        }
        // "=n": a named choice's number is that choice; else its nearest one with the number over it
        let stretch = exact::of(manifest, &cid);
        let mut own = None;
        let mut near = None;
        if id.starts_with('=') {
            if let Some((s, n)) = stretch.as_ref().and_then(|s| Some((s, s.picked(&id)?))) {
                if let Some(choice) = s.named(n) {
                    id = choice.to_string();
                } else {
                    near = s.nearest(n, &text(c, "default")).map(str::to_string);
                    // the lines that go with it are never the game's own, which stands last among the choices
                    let own_game = positions(c).last().map(|p| text(p, "id")).unwrap_or_default();
                    if is_detail(c) && near.as_deref() == Some(own_game.as_str()) {
                        let mut rest = s.clone();
                        rest.at.retain(|a| !eq_ci(&a.0, &own_game));
                        near = rest.nearest(n, &text(c, "default")).map(str::to_string);
                    }
                    if near.is_some() {
                        own = Some(n);
                        id = format!("={}", exact::text(n));
                    }
                }
            }
            if id.starts_with('=') && own.is_none() {
                let fallback = text(c, "default");
                w.log.push(format!(
                    "{cid}: {} is not on the pack's stretch, so the default ({fallback}) is written.",
                    &id[1..]
                ));
                id = fallback;
            }
        }
        let (mut video_text, mut gi_text) = (Vec::new(), Vec::new());
        if eq_ci(&id, "yours") {
            // their own lines, written back as they are
            for name in names(&positions(c), "video") {
                if let Some(v) = ctx.user_video_values.get(&name) {
                    video_text.push(format!("{name} {v}"));
                    w.video.set(name, v);
                }
            }
            for name in names(&positions(c), "gameinfo") {
                if let Some(v) = ctx.user_gi.get(&name) {
                    gi_text.push(format!("{name} {v}"));
                    w.set.insert(name, v.clone());
                } else {
                    gi_text.push(format!("{name} off"));
                    w.off.push(name);
                }
            }
            for name in names(&positions(c), "autoexec") {
                w.auto.insert(name, None);
            }
        } else {
            let wanted = near.as_ref().unwrap_or(&id).clone();
            let mut pos = positions(c).into_iter().find(|p| eq_ci(&text(p, "id"), &wanted));
            if pos.is_none() {
                id = text(c, "default");
                pos = positions(c).into_iter().find(|p| eq_ci(&text(p, "id"), &id));
            }
            let one: Vec<&Value> = pos.into_iter().collect();
            if let Some(pos) = pos {
                for name in names(&one, "video") {
                    let v = value_of(pos, "video", &name);
                    video_text.push(format!("{name} {v}"));
                    w.video.set(name, v);
                }
                for name in names(&one, "gameinfo") {
                    if prop(pos, "gameinfo")
                        .and_then(|g| prop(g, &name))
                        .is_none_or(Value::is_null)
                    {
                        gi_text.push(format!("{name} off"));
                        w.off.push(name);
                    } else {
                        let v = value_of(pos, "gameinfo", &name);
                        gi_text.push(format!("{name} {v}"));
                        w.set.insert(name, v);
                    }
                }
                for name in names(&one, "autoexec") {
                    let v = value_of(pos, "autoexec", &name);
                    w.auto.insert(name, Some(v));
                }
            }
            if let (Some(n), Some(s)) = (own, &stretch) {
                for (name, value) in write_own(&mut w, c, s, n) {
                    let key = format!("{name} ");
                    gi_text.retain(|t| !t.starts_with(&key));
                    gi_text.push(format!("{name} {value}"));
                    w.off.retain(|off| !eq_ci(off, &name));
                    w.set.insert(name, value);
                }
            }
        }
        for name in adds(c) {
            if let Some(value) = w.set.get(&name) {
                w.new_lines.push((BEHIND.into(), name, value.clone()));
            }
        }
        w.picks.insert(cid, id.clone());
        let unit = stretch.as_ref().map_or("", |s| s.unit.as_str());
        let shown = label(c, &id, now.text.as_deref(), unit);
        let was = if !ctx.gameinfo_is_stock && !eq_ci(&now.id, &id) {
            format!("   (was {})", label(c, &now.id, now.text.as_deref(), unit))
        } else {
            String::new()
        };
        let name = text(c, "name");
        w.short.push(format!("{name} {shown}"));
        w.review.push(format!("  {name:<16} {shown}{was}"));
        if !video_text.is_empty() {
            w.review.push(format!(
                "                   video.txt:   {}",
                video_text.join(", ")
            ));
        }
        if !gi_text.is_empty() {
            w.review
                .push(format!("                   gameinfo.gi: {}", gi_text.join(", ")));
        }
    }
    w
}

/// The lines of an own value `n`, over those of the nearest position.
fn write_own(w: &mut Writes, control: &Value, s: &Stretch, n: f64) -> Vec<(String, String)> {
    let Some((second, base)) = &s.add else {
        return vec![(s.line.clone(), s.in_file(n))];
    };
    let Some((choice, at)) = s.below(n) else {
        return Vec::new();
    };
    let stop = positions(control)
        .into_iter()
        .find(|p| eq_ci(&text(p, "id"), choice));
    let first = stop.map_or_else(String::new, |p| value_of(p, "gameinfo", &s.line));
    let rest = exact::text(base + n - at);
    w.new_lines.push((s.line.clone(), second.clone(), rest.clone()));
    vec![(s.line.clone(), first), (second.clone(), rest)]
}

/// Set-CfgValues (L2877): the pack's cfg with some console variables given another value, or switched off.
pub fn set_cfg_values(cfg: &str, values: &CiMap<Option<String>>) -> String {
    if cfg.is_empty() || values.is_empty() {
        return cfg.to_string();
    }
    let rules: Vec<(Regex, Option<&String>)> = values
        .iter()
        .map(|(name, v)| {
            (
                Regex::new(&format!(
                    r#"(?i)^(\s*{}\s+)("?[^\s"/]+"?)"#,
                    regex_lite::escape(name)
                ))
                .expect("regex"),
                v.as_ref(),
            )
        })
        .collect();
    let mut lines: Vec<String> = cfg.split('\n').map(str::to_string).collect();
    for line in &mut lines {
        for (rx, value) in &rules {
            let Some(m) = rx.captures(line) else { continue };
            *line = match value {
                None => format!("// {line}"),
                Some(v) => format!("{}{}{}", &m[1], v, &line[m.get(0).map_or(0, |a| a.end())..]),
            };
        }
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// Another maker's config loads its mods and may say nothing about a setting the app writes.
    #[test]
    fn a_setting_a_foreign_config_says_nothing_about_starts_at_the_default() {
        let root = std::env::temp_dir().join(format!("dlpack-picks-{}", std::process::id()));
        let game = root.join("game");
        std::fs::create_dir_all(game.join("game/citadel")).unwrap();
        let manifest = json!({"quality": {"controls": [{"id": "enemies", "default": "normal", "match": ["cl_buffer"],
            "positions": [{"id": "exact", "gameinfo": {"cl_buffer": "0"}}, {"id": "normal", "gameinfo": {"cl_buffer": "1"}},
                          {"id": "smooth", "gameinfo": {"cl_buffer": "2"}}]}]}});
        let env = crate::env::Env {
            pack_dir: root.join("pack"),
            backup_root: root.join("backups"),
            steam_path: None,
            gpu_ids: Vec::new(),
            cpu: None,
            game_running: false,
            sol_cache_dirs: Vec::new(),
            temp_dir: root.clone(),
        };
        let with = |lines: &str| {
            let text = format!(
                "\"GameInfo\"\n{{\n\tFileSystem\n\t{{\n\t\tSearchPaths\n\t\t{{\n\t\t\tGame citadel/addons\n\t\t\tGame citadel\n\t\t}}\n\t}}\n\tConVars\n\t{{\n{lines}\t}}\n}}\n"
            );
            std::fs::write(game.join("game/citadel/gameinfo.gi"), text).unwrap();
            let ctx = crate::context::read(&game, &manifest, &env);
            pick(Some(&ctx), &manifest, controls(&manifest)[0]).id
        };
        assert_eq!(with(""), "normal");
        assert_eq!(with("\t\t\"cl_buffer\" \"2\"\n"), "smooth");
        assert_eq!(with("\t\t\"cl_buffer\" \"7\"\n"), "yours");
        std::fs::remove_dir_all(root).unwrap();
    }
}
