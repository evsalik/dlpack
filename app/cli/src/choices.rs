//! choices.json applied to the window the way clicks would be. A choice for a control that is disabled, hidden or
//! not there does nothing. The order matters and follows the comparison's script side.
use dlpack_core::ps::{CiMap, eq_ci, list, prop, str_of, truthy};
use dlpack_core::state::{ResPick, SolOffer, Window};
use dlpack_core::{quality, variants};
use serde_json::Value;

fn get<'a>(v: &'a Value, key: &str) -> Option<&'a Value> {
    prop(v, key).filter(|x| !x.is_null())
}

fn text(v: &Value, key: &str) -> Option<String> {
    get(v, key).map(|x| str_of(Some(x))).filter(|s| !s.is_empty())
}

/// "all", "none", "flip" or a map of names to switches.
fn switches(spec: Option<&Value>, targets: &mut CiMap<bool>) {
    let Some(spec) = spec else { return };
    let names: Vec<String> = targets.keys().map(str::to_string).collect();
    for name in names {
        let now = targets.get(&name).copied().unwrap_or(false);
        let new = match spec {
            Value::String(s) if eq_ci(s, "all") => true,
            Value::String(s) if eq_ci(s, "none") => false,
            Value::String(s) if eq_ci(s, "flip") => !now,
            Value::String(_) => now,
            _ => prop(spec, &name).map_or(now, |v| truthy(Some(v))),
        };
        targets.insert(&name, new);
    }
}

fn set_all(window: &mut Window, on: bool) {
    let files: Vec<String> = window.listed.iter().map(|m| m.file.clone()).collect();
    for f in files {
        tick(window, &f, on);
    }
}

fn tick(window: &mut Window, file: &str, on: bool) {
    let has = window.ticked.contains(file);
    if on && !has {
        window.ticked.insert(file, ());
    } else if !on && has {
        window.ticked = window
            .ticked
            .keys()
            .filter(|k| !eq_ci(k, file))
            .map(|k| (k, ()))
            .collect();
    }
}

pub fn apply(w: &mut Window, manifest: &Value, c: &Value) {
    match get(c, "mods") {
        Some(Value::String(s)) if eq_ci(s, "all") => set_all(w, true),
        Some(Value::String(s)) if eq_ci(s, "none") => set_all(w, false),
        Some(spec @ Value::Object(_)) => {
            let listed: Vec<String> = w.listed.iter().map(|m| m.file.clone()).collect();
            for (key, on) in [("tick", true), ("untick", false)] {
                for name in list(prop(spec, key)) {
                    let name = str_of(Some(name));
                    if let Some(f) = listed.iter().find(|f| eq_ci(f, &name)) {
                        tick(w, f, on);
                    }
                }
            }
        }
        _ => {}
    }
    switches(get(c, "keepForeign"), &mut w.keep_foreign);
    switches(get(c, "keepMine"), &mut w.keep_mine);

    if let Some(res) = get(c, "resolution") {
        match text(res, "mode").unwrap_or_default().to_lowercase().as_str() {
            "keep" if w.current_res.is_some() => w.res = ResPick::Keep,
            "preset" => {
                let (width, height) = (
                    text(res, "width").unwrap_or_default(),
                    text(res, "height").unwrap_or_default(),
                );
                for (i, (pw, ph)) in w.res_presets.iter().enumerate() {
                    if eq_ci(pw, &width) && eq_ci(ph, &height) {
                        w.res = ResPick::Preset(i);
                    }
                }
            }
            "custom" => {
                w.res = ResPick::Custom;
                if let Some(v) = get(res, "width") {
                    w.res_w = str_of(Some(v));
                }
                if let Some(v) = get(res, "height") {
                    w.res_h = str_of(Some(v));
                }
            }
            _ => {}
        }
    }
    if let Some(ar) = get(c, "aspect") {
        let mode = text(ar, "mode").unwrap_or_default().to_lowercase();
        if matches!(mode.as_str(), "keep" | "pack" | "custom") {
            if mode == "custom"
                && let Some(v) = get(ar, "custom")
            {
                w.ar_custom = str_of(Some(v));
            }
            w.ar_mode = mode;
        }
    }
    if let Some(v) = get(c, "bind") {
        w.bind_on = truthy(Some(v));
    }
    if let Some(v) = text(c, "threadPool")
        && ["auto", "-1", "0", "4"].iter().any(|x| eq_ci(x, &v))
    {
        w.tp_mode = v.to_lowercase();
    }
    for key in ["farz", "mapext"] {
        let Some(v) = text(c, key).map(|v| v.to_lowercase()) else {
            continue;
        };
        let offered = if key == "farz" {
            w.farz_keep.is_some()
        } else {
            w.mapext_keep.is_some()
        };
        if matches!(v.as_str(), "rec" | "off") || (v == "keep" && offered) {
            if key == "farz" {
                w.farz_mode = v;
            } else {
                w.mapext_mode = v;
            }
        }
    }
    if let Some(v) = text(c, "voice")
        && let Some(pct) = [100u32, 75, 50, 25].into_iter().find(|p| p.to_string() == v)
    {
        w.voice_pct = pct;
    }
    if let Some(v) = get(c, "lowDetail") {
        w.low_detail = truthy(Some(v));
    }
    if let Some(v) = text(c, "lighting").map(|v| v.to_lowercase())
        && (matches!(v.as_str(), "brighter" | "game") || (v == "sol" && w.sol == SolOffer::Enabled))
    {
        w.lighting = v;
    }
    if let Some(v) = get(c, "hideoutFix") {
        w.hideout_fix = truthy(Some(v));
    }

    // what is enabled or shown now depends on the choices above
    if let Some(v) = text(c, "snow").map(|v| v.to_lowercase())
        && w.low_detail
        && matches!(v.as_str(), "none" | "ground" | "all")
    {
        w.snow_mode = v;
    }
    if let Some(v) = text(c, "flash").map(|v| v.to_lowercase())
        && w.flash_enabled(manifest)
        && matches!(v.as_str(), "full" | "classic")
        && variants::flash_mod(manifest).is_some()
    {
        w.flash_mode = v;
    }
    // only while the outline mod is ticked
    if let Some(v) = text(c, "outlineWidth").map(|v| v.to_lowercase())
        && w.width_enabled(manifest)
        && matches!(v.as_str(), "1x" | "1.5x" | "2x")
    {
        w.outline_width = v;
    }
    if eq_ci(&w.lighting, "sol") {
        if let Some(v) = text(c, "solVersion")
            && let Some(found) = w.sol_versions.iter().find(|x| eq_ci(x, &v))
        {
            w.sol_version = Some(found.clone());
        }
        if let Some(v) = text(c, "solColor")
            && let Some(found) = dlpack_core::maps::sol_colors(manifest)
                .iter()
                .map(|x| str_of(prop(x, "id")))
                .find(|x| eq_ci(x, &v))
        {
            w.sol_color = Some(found);
        }
    }

    let controls = quality::controls(manifest);
    let pick = |w: &mut Window, control: &str, position: &str| {
        let Some(c) = controls.iter().find(|c| eq_ci(&str_of(prop(c, "id")), control)) else {
            return;
        };
        let id = str_of(prop(c, "id"));
        let offered = quality::positions(c)
            .iter()
            .map(|p| str_of(prop(p, "id")))
            .find(|p| eq_ci(p, position));
        let yours = eq_ci(position, "yours") && w.quality_yours.iter().any(|x| eq_ci(x, &id));
        if let Some(p) = offered.or_else(|| yours.then(|| "yours".to_string())) {
            w.quality.insert(&id, p);
        }
    };
    if let Some(v) = text(c, "qualityPreset") {
        for preset in quality::presets(manifest)
            .iter()
            .filter(|p| eq_ci(&str_of(prop(p, "id")), &v))
        {
            for (control, position) in prop(preset, "picks")
                .and_then(Value::as_object)
                .into_iter()
                .flatten()
            {
                pick(w, control, &str_of(Some(position)));
            }
        }
    }
    for (control, position) in get(c, "quality").and_then(Value::as_object).into_iter().flatten() {
        pick(w, control, &str_of(Some(position)));
    }
}
