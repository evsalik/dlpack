//! result.json: the plan, the window's starting state and the marks on the mods.
use dlpack_core::context::Context;
use dlpack_core::env::Env;
use dlpack_core::model::ModEntry;
use dlpack_core::plan::Plan;
use dlpack_core::ps::{self, eq_ci, prop, str_of};
use dlpack_core::state::{Tags, Window};
use dlpack_core::{quality, variants};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::path::Path;

pub fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02X}")).collect()
}

fn full(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

/// Relative to the pack, with "/"; the full path when it is not below it.
fn in_pack(p: &Path, pack: &Path) -> String {
    match p.strip_prefix(pack) {
        Ok(rel) => rel
            .components()
            .map(|c| c.as_os_str().to_string_lossy().into_owned())
            .collect::<Vec<_>>()
            .join("/"),
        Err(_) => full(p),
    }
}

fn folded(s: &str) -> String {
    s.to_uppercase()
}

pub fn defaults(w: &Window, manifest: &Value) -> Value {
    let (res_mode, width, height) = w.resolution();
    let keep_foreign: Map<String, Value> = w
        .keep_foreign
        .iter()
        .map(|(k, v)| (k.to_string(), json!(v)))
        .collect();
    let rows: Vec<Value> = w
        .rows
        .iter()
        .map(|r| json!({"id": r.id, "mine": r.mine, "pack": r.pack, "keep": w.keep_mine.get(&r.id).copied().unwrap_or(false)}))
        .collect();
    let quality: Map<String, Value> = quality::controls(manifest)
        .iter()
        .map(|c| {
            let id = str_of(prop(c, "id"));
            let pick = w.quality.get(&id).cloned().unwrap_or_default();
            (id, json!(pick))
        })
        .collect();
    let preset = quality::preset(manifest, &w.quality).map(|p| str_of(prop(p, "id")));
    json!({
        "mods": w.ticked_mods().iter().map(|m| m.file.clone()).collect::<Vec<_>>(),
        "keepForeign": keep_foreign,
        "keepMine": rows,
        "resolution": {"mode": res_mode, "width": width, "height": height},
        "aspect": {"mode": w.ar_mode, "custom": w.ar_custom},
        "bind": w.bind_on,
        "threadPool": w.tp_mode,
        "farz": w.farz_mode,
        "mapext": w.mapext_mode,
        "voice": w.voice_pct,
        "lowDetail": w.low_detail,
        "lighting": w.lighting,
        "solVersion": w.sol_version,
        "solColor": w.sol_color.clone().unwrap_or_else(|| "today".into()),
        "snow": w.snow_mode,
        "flash": w.flash_mode,
        "hideoutFix": w.hideout_fix,
        "outlineWidth": w.outline_width,
        "quality": quality,
        "preset": preset,
        "offered": {
            "resolutionKeep": w.current_res.is_some(),
            "farzKeep": w.farz_keep.is_some(),
            "mapextKeep": w.mapext_keep.is_some(),
            "projectSol": w.sol.as_str(),
            "qualityYours": w.quality_yours,
        },
    })
}

fn mod_entry(m: &ModEntry, pack: &Path) -> Value {
    let built = variants::is_built(m);
    let source = if built {
        ps::pj(&pack.join("addons"), &m.file)
    } else {
        variants::mod_source(m, pack)
    };
    let hash = source.is_file().then(|| {
        let bytes = if built {
            variants::build_map_mod(m, pack).ok()
        } else {
            std::fs::read(&source).ok()
        };
        bytes.map(|b| sha256(&b))
    });
    json!({
        "file": m.file,
        "name": m.name,
        "source": in_pack(&source, pack),
        "built": built,
        "sha256": hash.flatten(),
        "voicePct": m.voice_pct,
        "snowMode": variants::snow_mode(m),
        "flashMode": variants::flash_mode(m),
        "solDrop": !m.sol_drop.is_empty(),
    })
}

fn map(plan: &Plan, pack: &Path) -> Value {
    let mp = &plan.map;
    let maps: Vec<Value> = mp
        .maps
        .iter()
        .map(|x| {
            json!({
                "id": x.row.id,
                "name": x.row.name,
                "target": full(&x.row.target),
                "exists": x.row.exists,
                "class": x.row.class.as_str(),
                "valveOk": x.row.valve_ok,
                "action": x.action.as_str(),
                "want": x.want,
                "patches": x.patches.iter().map(|p| in_pack(p, pack)).collect::<Vec<_>>(),
            })
        })
        .collect();
    json!({
        "picked": mp.picked,
        "changes": mp.changes,
        "download": mp.download,
        "cached": mp.cached.as_deref().map(full),
        "bytes": mp.bytes,
        "ownRecord": mp.own_record.as_deref().map(full),
        "version": mp.sol.as_ref().map(|s| str_of(prop(s, "version"))),
        "color": mp.color.as_ref().map(|c| c.id.clone()),
        "maps": maps,
    })
}

/// Two messages end in a system error text, which the script words differently.
fn message(text: &str) -> String {
    for head in [
        "Could not check whether the mods are older than your game: ",
        "Could not read the addons folder: ",
    ] {
        if text.starts_with(head) {
            return format!("{head}<error>");
        }
    }
    text.to_string()
}

pub fn result(
    ctx: &Context,
    manifest: &Value,
    env: &Env,
    plan: &Plan,
    defaults: Value,
    tags: &Tags,
) -> Value {
    let pack = env.pack_dir.as_path();
    let mut notes: Vec<String> = plan.notes.iter().map(|n| message(n)).collect();
    notes.sort();
    let mut remove: Vec<String> = plan.addons.remove.iter().map(|p| full(p)).collect();
    remove.sort_by_key(|s| folded(s));
    let mut moves: Vec<(String, String)> = plan
        .addons
        .moves
        .iter()
        .map(|m| (full(&m.from), full(&m.to)))
        .collect();
    moves.sort_by_key(|m| folded(&m.0));
    let foreign: Vec<Value> = plan
        .addons
        .foreign
        .iter()
        .map(|f| {
            let mut files: Vec<String> = f.files.iter().map(|x| x.name.clone()).collect();
            files.sort_by_key(|s| folded(s));
            json!({
                "name": f.name, "slot": f.slot, "newSlot": f.new_slot, "label": f.label, "keep": f.keep, "files": files,
                "conflicts": f.conflicts.iter().map(|c| json!({"mod": c.file, "name": c.name, "count": c.count, "yoursWins": c.yours_wins})).collect::<Vec<_>>(),
            })
        })
        .collect();
    let graphics: Map<String, Value> = quality::controls(manifest)
        .iter()
        .map(|c| {
            let id = str_of(prop(c, "id"));
            let pick = plan.graphics.get(&id).cloned().unwrap_or_default();
            (id, json!(pick))
        })
        .collect();
    let mod_tags: Map<String, Value> = tags
        .mods
        .iter()
        .map(|(file, marks)| {
            (
                file.clone(),
                marks
                    .iter()
                    .map(|t| json!({"text": t.text, "tip": t.tip}))
                    .collect(),
            )
        })
        .collect();
    // one entry for each of the player's mods the scan found, in the scan's order
    let foreign_tags: Map<String, Value> = ctx
        .scan
        .slots
        .iter()
        .filter_map(|g| tags.foreign.iter().find(|(n, _)| eq_ci(n, &g.name)))
        .map(|(n, t)| {
            let (text, tip) = if t.shown {
                (t.text.clone(), t.tip.clone())
            } else {
                Default::default()
            };
            (n.clone(), json!({"shown": t.shown, "text": text, "tip": tip}))
        })
        .collect();
    json!({
        "format": 1,
        "errors": plan.errors.iter().map(|e| message(e)).collect::<Vec<_>>(),
        "notes": notes,
        "review": plan.review,
        "summary": plan.summary,
        "status": plan.status,
        "videoTargets": plan.video_targets.iter().map(|p| full(p)).collect::<Vec<_>>(),
        "addonRemove": remove,
        "addonMoves": moves.iter().map(|(f, t)| json!({"from": f, "to": t})).collect::<Vec<_>>(),
        "packCopies": plan.addons.pack_copies.iter().map(|c| json!({"name": c.name, "mod": c.mod_name, "what": c.what})).collect::<Vec<_>>(),
        "foreign": foreign,
        "others": plan.addons.others,
        "mods": plan.mods.iter().map(|m| mod_entry(m, pack)).collect::<Vec<_>>(),
        "lighting": plan.lighting,
        "lowDetail": plan.low_detail,
        "map": map(plan, pack),
        "settingsCarry": plan.carry.iter().map(|c| json!({"source": full(&c.source), "target": full(&c.target), "name": c.name})).collect::<Vec<_>>(),
        "texts": {"refresh": plan.refresh_text, "voice": plan.voice_text, "snow": plan.snow_text, "flash": plan.flash_text, "light": plan.light_text},
        "choices": {"graphics": graphics, "hideoutFix": plan.hideout_fix, "outlineWidth": plan.outline_width},
        "defaults": defaults,
        "tags": {"mods": mod_tags, "foreign": foreign_tags},
    })
}
