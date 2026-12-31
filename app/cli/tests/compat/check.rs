//! Every state worth planning, and what has to hold in each.
use super::world::{Pack, vpk};
use dlpack_core::env::{Cpu, Env};
use dlpack_core::ps;
use dlpack_core::state::{ResPick, Window};
use dlpack_core::{context, gameinfo, maps, plan, quality, variants};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};

const EXPECTED: &str = include_str!("expected.json");
const VALVE_GAMEINFO: &str = include_str!("../../../core/src/valve/gameinfo.gi");

/// What a plan would write, one line per thing.
type Shot = BTreeMap<String, String>;

struct Choice {
    control: String,
    label: String,
    set: Box<dyn Fn(&mut Window)>,
}

/// The paths a VPK holds, and what each of its compiled files points to.
#[derive(Default)]
struct Contents {
    paths: BTreeSet<String>,
    refs: BTreeSet<String>,
}

struct World<'a> {
    pack: &'a Pack,
    manifest: Value,
    game: PathBuf,
    env: Env,
    cache: HashMap<String, std::rc::Rc<Contents>>,
    expected: Value,
    used: BTreeSet<String>,
    /// What is wrong, by what it is about: the first state that showed it speaks for all.
    found: BTreeMap<String, String>,
}

fn u32_at(b: &[u8], p: usize) -> usize {
    b.get(p..p + 4)
        .map_or(0, |s| u32::from_le_bytes(s.try_into().unwrap()) as usize)
}

/// External resources of one compiled file: its reference block, and the s2r:// names in its data.
fn references(d: &[u8], out: &mut BTreeSet<String>) {
    let first = 8 + u32_at(d, 8);
    for i in 0..u32_at(d, 12).min(64) {
        let at = first + i * 12;
        let start = at + 4 + u32_at(d, at + 4);
        let Some(block) = d.get(start..start + u32_at(d, at + 8)) else {
            continue;
        };
        let mut add = |s: &[u8]| {
            let s = String::from_utf8_lossy(s).to_lowercase();
            out.insert(format!("{}_c", s.strip_suffix("_c").unwrap_or(&s)));
        };
        match d.get(at..at + 4) {
            Some(b"RERL") => {
                for n in 0..u32_at(block, 4) {
                    let entry = u32_at(block, 0) + n * 16 + 8;
                    if let Some(s) = block.get(entry + u32_at(block, entry)..) {
                        add(s.split(|c| *c == 0).next().unwrap_or_default());
                    }
                }
            }
            Some(b"DATA") => {
                for (at, _) in block.windows(6).enumerate().filter(|(_, w)| w == b"s2r://") {
                    let name: Vec<u8> = block[at + 6..]
                        .iter()
                        .copied()
                        .take_while(|c| c.is_ascii_alphanumeric() || b"_-./".contains(c))
                        .collect();
                    if name.contains(&b'.') {
                        add(&name);
                    }
                }
            }
            _ => {}
        }
    }
}

fn contents(b: &[u8]) -> Contents {
    let mut out = Contents::default();
    let mut p = if u32_at(b, 4) == 1 { 12 } else { 28 };
    let data = p + u32_at(b, 8);
    let text = |p: &mut usize| {
        let n = b[*p..].iter().position(|c| *c == 0).unwrap();
        let s = String::from_utf8_lossy(&b[*p..*p + n]).to_lowercase();
        *p += n + 1;
        s
    };
    loop {
        let ext = text(&mut p);
        if ext.is_empty() {
            break;
        }
        loop {
            let dir = text(&mut p);
            if dir.is_empty() {
                break;
            }
            loop {
                let name = text(&mut p);
                if name.is_empty() {
                    break;
                }
                let preload = usize::from(u16::from_le_bytes([b[p + 4], b[p + 5]]));
                let inside = u16::from_le_bytes([b[p + 6], b[p + 7]]) == 0x7fff;
                let (at, len) = (data + u32_at(b, p + 8), u32_at(b, p + 12));
                p += 18;
                let mut bytes = b[p..p + preload].to_vec();
                if inside {
                    bytes.extend_from_slice(&b[at..at + len]);
                }
                p += preload;
                let path = if dir == " " {
                    format!("{name}.{ext}")
                } else {
                    format!("{dir}/{name}.{ext}")
                };
                if ext.ends_with("_c") {
                    references(&bytes, &mut out.refs);
                }
                out.paths.insert(path);
            }
        }
    }
    // notes about the mod itself, which the game never reads
    for note in ["addoninfo.txt", "modinfo.json", "readme.txt"] {
        out.paths.remove(note);
    }
    out
}

fn short(file: &str) -> String {
    file.replace("_dir.vpk", "")
}

impl World<'_> {
    fn file(&mut self, path: &Path) -> std::rc::Rc<Contents> {
        let key = path.to_string_lossy().into_owned();
        self.cache
            .entry(key)
            .or_insert_with(|| {
                std::rc::Rc::new(std::fs::read(path).map(|b| contents(&b)).unwrap_or_default())
            })
            .clone()
    }

    /// An entry of expected.json that names these, marked as used.
    fn expected(&mut self, list: &str, a: (&str, &str), b: (&str, &str), path: &str) -> Option<Value> {
        let entry = self.expected[list].as_array()?.iter().find(|e| {
            let named =
                (e[a.0] == a.1 && e[b.0] == b.1) || (list == "same_file" && e[a.0] == b.1 && e[b.0] == a.1);
            named && path.starts_with(e["path"].as_str().unwrap_or_default())
        })?;
        let entry = entry.clone();
        self.used.insert(format!("{list} {entry}"));
        Some(entry)
    }

    fn context(&self) -> context::Context {
        context::read(&self.game, &self.manifest, &self.env)
    }

    fn note(&mut self, about: String, text: String) {
        self.found.entry(about).or_insert(text);
    }

    fn all_found(&self) -> Vec<String> {
        self.found.values().cloned().collect()
    }

    /// The plan for the window as it is after these choices.
    fn plan(&self, ctx: &context::Context, choices: &[&Choice]) -> Result<plan::Plan, String> {
        let mut w = Window::new(ctx, &self.manifest, &self.pack.dir());
        for c in choices {
            (c.set)(&mut w);
        }
        for keep in w.keep_foreign.keys().map(str::to_string).collect::<Vec<_>>() {
            w.keep_foreign.insert(&keep, true);
        }
        Ok(plan::build(
            ctx,
            &self.manifest,
            &w.state(&self.manifest)?,
            &self.env,
        ))
    }

    fn shot(&self, p: &plan::Plan) -> Shot {
        let mut s = Shot::new();
        for m in &p.mods {
            let src = variants::mod_source(m, &self.pack.dir());
            let src = src
                .strip_prefix(self.pack.dir())
                .unwrap_or(&src)
                .display()
                .to_string();
            let built = if variants::is_built(m) {
                format!(
                    " snow={} sol_drop={}",
                    variants::snow_mode(m),
                    !m.sol_drop.is_empty()
                )
            } else {
                String::new()
            };
            s.insert(format!("mod {}", m.file), src + &built);
        }
        for e in gameinfo::entries(&p.gameinfo)
            .into_iter()
            .filter(|e| !e.commented)
        {
            s.entry(format!("gameinfo {}/{}", e.path, e.key))
                .and_modify(|v| {
                    v.push('|');
                    v.push_str(&e.value);
                })
                .or_insert(e.value);
        }
        for line in p.video.lines() {
            let q: Vec<&str> = line.split('"').collect();
            if q.len() >= 5 {
                s.insert(format!("video {}", q[1]), q[3].into());
            }
        }
        for line in p
            .autoexec
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with("//"))
        {
            s.insert(format!("autoexec {line}"), "on".into());
        }
        for step in &p.map.maps {
            s.insert(
                format!("map {}", step.row.id),
                format!("{:?} {}", step.action, step.want),
            );
        }
        s
    }

    /// The installed files of a plan: the addons by number, and what goes into the maps.
    fn installed(&mut self, p: &plan::Plan) -> Vec<(String, std::rc::Rc<Contents>)> {
        let mut out = Vec::new();
        for m in &p.mods {
            let c = if variants::is_built(m) {
                let key = format!("built {} {} {}", m.file, variants::snow_mode(m), m.sol_drop.len());
                if !self.cache.contains_key(&key) {
                    let c = match variants::build_map_mod(m, &self.pack.dir()) {
                        Ok(bytes) => contents(&bytes),
                        Err(e) => {
                            self.note(
                                format!("build {}", m.file),
                                format!("PLAN ERROR {}: {e}", short(&m.file)),
                            );
                            Contents::default()
                        }
                    };
                    self.cache.insert(key.clone(), c.into());
                }
                self.cache[&key].clone()
            } else {
                self.file(&variants::mod_source(m, &self.pack.dir()))
            };
            out.push((short(&m.file), c));
        }
        let patches: BTreeSet<PathBuf> = p.map.maps.iter().flat_map(|s| s.patches.clone()).collect();
        if p.map.picked {
            for path in patches {
                let name = path
                    .file_stem()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned();
                let c = self.file(&path);
                out.push((format!("map:{name}"), c));
            }
        }
        out
    }

    /// What has to hold in any one state.
    fn check(&mut self, ctx: &context::Context, choices: &[&Choice]) -> Option<Shot> {
        let state = choices
            .iter()
            .map(|c| c.label.as_str())
            .collect::<Vec<_>>()
            .join(" + ");
        let p = match self.plan(ctx, choices) {
            Ok(p) => p,
            Err(e) => {
                self.note(format!("state {e}"), format!("PLAN ERROR [{state}]: {e}"));
                return None;
            }
        };
        for e in &p.errors {
            self.note(format!("plan {e}"), format!("PLAN ERROR [{state}]: {e}"));
        }
        let files = self.installed(&p);
        for (i, (a, ca)) in files.iter().enumerate() {
            for (b, cb) in &files[i + 1..] {
                let unexplained: Vec<&String> = ca
                    .paths
                    .intersection(&cb.paths)
                    .filter(|path| {
                        self.expected("same_file", ("first", a), ("second", b), path)
                            .is_none()
                    })
                    .collect();
                if let Some(path) = unexplained.first() {
                    let n = unexplained.len() - 1;
                    let mut pair = [a.as_str(), b.as_str()];
                    pair.sort_unstable();
                    // the game takes the lower number
                    let text = format!(
                        "SAME FILE {}_dir.vpk + {}_dir.vpk: {path} and {n} more ({} wins), first seen in [{state}]",
                        pair[0], pair[1], pair[0]
                    );
                    self.note(format!("same {pair:?}"), text);
                }
            }
        }
        let here: BTreeSet<&str> = files.iter().map(|f| f.0.as_str()).collect();
        for e in self.expected["reaches"].as_array().cloned().unwrap_or_default() {
            let (from, to) = (e["from"].as_str().unwrap(), e["to"].as_str().unwrap());
            if e["needs"] == true && here.contains(from) && !here.contains(to) {
                self.note(
                    format!("needs {from} {to}"),
                    format!("NEEDS {from} -> {to}: {to} is not installed in [{state}]"),
                );
            }
        }
        Some(self.shot(&p))
    }

    /// Which mods' files point into which other mod's files, over every variant the pack ships.
    fn reaches(&mut self) {
        let mut all: Vec<(String, std::rc::Rc<Contents>)> = Vec::new();
        let dir = self.pack.dir();
        for m in self.manifest["mods"].as_array().cloned().unwrap_or_default() {
            let file = m["file"].as_str().unwrap_or_default().to_string();
            let mut sources = vec![format!("addons/{file}")];
            for table in ["variants", "flashVariants", "widthVariants", "choiceVariants"] {
                sources.extend(
                    m[table]
                        .as_object()
                        .into_iter()
                        .flatten()
                        .filter_map(|(_, v)| v.as_str().map(str::to_string)),
                );
            }
            for s in sources {
                let c = self.file(&ps::pj(&dir, &s));
                all.push((short(&file), c));
            }
        }
        let sol = &self.manifest["sol"];
        let patches: Vec<String> = std::iter::once(&sol["lowDetail"])
            .chain(sol["colors"].as_array().into_iter().flatten().map(|c| &c["file"]))
            .filter_map(|v| v.as_str().map(str::to_string))
            .collect();
        for s in patches {
            let path = ps::pj(&dir, &s);
            let name = path
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            let c = self.file(&path);
            all.push((format!("map:{name}"), c));
        }
        for (from, c) in &all {
            let own: BTreeSet<&String> = all
                .iter()
                .filter(|x| &x.0 == from)
                .flat_map(|x| &x.1.paths)
                .collect();
            for r in c.refs.iter().filter(|r| !own.contains(r)) {
                for (to, _) in all.iter().filter(|(to, o)| to != from && o.paths.contains(r)) {
                    if self.expected("reaches", ("from", from), ("to", to), r).is_none() {
                        let text = format!(
                            "REACHES {from}_dir.vpk -> {to}_dir.vpk: {r}. Say in expected.json whether {from} needs {to} or only meets it"
                        );
                        self.note(format!("reaches {from} {to}"), text);
                    }
                }
            }
        }
    }

    /// Lines that two controls write: whichever comes later in the pack's list silently wins.
    fn lines(&mut self) {
        let mut writers: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for c in quality::controls(&self.manifest) {
            for part in ["gameinfo", "video", "autoexec"] {
                for name in quality::names(&quality::positions(c), part) {
                    writers
                        .entry(format!("{part} {name}").to_lowercase())
                        .or_default()
                        .insert(format!("quality {}", quality::text(c, "id")));
                }
            }
        }
        for (name, by) in writers.into_iter().filter(|x| x.1.len() > 1) {
            self.note(
                format!("line {name}"),
                format!("ONE LINE, {name}: written by {by:?}"),
            );
        }
    }

    /// The player's own mods, below, above and on the pack's numbers.
    fn own_mods(&mut self, choices: &[&Choice]) {
        let addons = self.game.join("game/citadel/addons");
        let number = |file: &str| file.get(3..5).and_then(|n| n.parse::<i32>().ok()).unwrap_or(-1);
        let mods: Vec<String> = self.manifest["mods"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|m| m["file"].as_str().map(str::to_string))
            .collect();
        let pack_numbers: BTreeSet<i32> = mods.iter().map(|m| number(m)).collect();
        let one_of_each: Vec<String> = mods
            .iter()
            .filter_map(|m| {
                self.file(&self.pack.dir().join("addons").join(m))
                    .paths
                    .first()
                    .cloned()
            })
            .collect();
        let own = |extra: &[String]| {
            let mut names: Vec<String> = (0..3 * one_of_each.len())
                .map(|n| format!("sounds/mine/{n}.vsnd_c"))
                .collect();
            names.extend_from_slice(extra);
            vpk(&names
                .iter()
                .map(|n| (n.as_str(), b"mine".as_slice()))
                .collect::<Vec<_>>())
        };
        let free_low = (1..40).find(|n| !pack_numbers.contains(n)).unwrap_or(39);
        let mut places: Vec<Vec<i32>> = pack_numbers.iter().map(|n| vec![*n]).collect();
        places.push(vec![free_low]);
        places.push(vec![98]);
        // the range a moved mod goes to is full, and one more has to move
        places.push((40..=49).chain(pack_numbers.first().copied()).collect());
        for place in places {
            let _ = std::fs::remove_dir_all(&addons);
            std::fs::create_dir_all(&addons).unwrap();
            for n in &place {
                std::fs::write(addons.join(format!("pak{n:02}_dir.vpk")), own(&one_of_each)).unwrap();
            }
            let ctx = self.context();
            let Ok(p) = self.plan(&ctx, choices) else { continue };
            let chosen: Vec<&str> = p.mods.iter().map(|m| m.file.as_str()).collect();
            let mut taken = BTreeSet::new();
            for n in &place {
                let name = format!("pak{n:02}_dir.vpk");
                let Some(f) = p.addons.foreign.iter().find(|f| f.name == name && f.keep) else {
                    self.note(
                        format!("own {n}"),
                        format!("OWN MOD on {n}: the plan does not keep it"),
                    );
                    continue;
                };
                if pack_numbers.contains(&f.new_slot) || !taken.insert(f.new_slot) {
                    self.note(
                        format!("own slot {n}"),
                        format!("OWN MOD on {n}: moved to {}, which is taken", f.new_slot),
                    );
                }
                for file in &chosen {
                    let theirs = self.file(&self.pack.dir().join("addons").join(file));
                    let shares = one_of_each.iter().any(|x| theirs.paths.contains(x));
                    let said = f.conflicts.iter().find(|c| &c.file == file);
                    if shares && said.is_none_or(|c| c.yours_wins != (f.new_slot < number(file))) {
                        let text = format!(
                            "OWN MOD on {n}: its meeting with {} is not listed, or the winner is wrong",
                            short(file)
                        );
                        self.note(format!("own meet {file}"), text);
                    }
                }
            }
        }
        let _ = std::fs::remove_dir_all(&addons);
    }
}

/// Every control the window has, each with the values that are not where a first install starts.
fn choices(w: &Window, manifest: &Value) -> Vec<Choice> {
    let mut out: Vec<Choice> = Vec::new();
    let mut add = |control: &str, value: &str, set: Box<dyn Fn(&mut Window)>| {
        out.push(Choice {
            control: control.into(),
            label: format!("{control}={value}"),
            set,
        });
    };
    for m in &w.listed {
        let (file, on) = (m.file.clone(), !w.ticked.contains(&m.file));
        add(
            &short(&m.file),
            if on { "on" } else { "off" },
            Box::new(move |w| {
                if on {
                    w.ticked.insert(&file, ());
                } else {
                    w.ticked = w.ticked.keys().filter(|k| *k != file).map(|k| (k, ())).collect();
                }
            }),
        );
        for id in variants::variant_keys(m, "choiceVariants")
            .into_iter()
            .chain(std::iter::once(variants::base_choice(m)))
        {
            if m.raw["choiceVariants"].is_object() && w.options.get(&m.file) != Some(&id) {
                let (file, value) = (m.file.clone(), id.clone());
                add(
                    &format!("{} choice", short(&m.file)),
                    &id,
                    Box::new(move |w| {
                        w.options.insert(&file, value.clone());
                    }),
                );
            }
        }
    }
    if let Some(m) = variants::flash_mod(manifest) {
        for v in std::iter::once("full".to_string()).chain(variants::variant_keys(&m, "flashVariants")) {
            if v != w.flash_mode {
                add("flash", &v.clone(), Box::new(move |w| w.flash_mode = v.clone()));
            }
        }
    }
    if let Some(m) = variants::width_mod(manifest) {
        for v in std::iter::once("1.5x".to_string()).chain(variants::variant_keys(&m, "widthVariants")) {
            if v != w.outline_width {
                add(
                    "width",
                    &v.clone(),
                    Box::new(move |w| w.outline_width = v.clone()),
                );
            }
        }
    }
    if let Some(m) = variants::voice_mod(manifest) {
        for v in variants::voice_pcts(&m) {
            add("voice", &v.to_string(), Box::new(move |w| w.voice_pct = v));
        }
    }
    add("lowDetail", "off", Box::new(|w| w.low_detail = false));
    for v in ["none", "ground", "all"] {
        if v != w.snow_mode {
            add("snow", v, Box::new(move |w| w.snow_mode = v.into()));
        }
    }
    for v in ["brighter", "game"] {
        if v != w.lighting {
            add("lighting", v, Box::new(move |w| w.lighting = v.into()));
        }
    }
    if maps::sol(manifest).is_some() {
        for c in maps::sol_colors(manifest) {
            let id = c["id"].as_str().unwrap_or_default().to_string();
            add(
                "lighting",
                &format!("sol {id}"),
                Box::new(move |w| {
                    w.lighting = "sol".into();
                    w.sol_color = Some(id.clone());
                }),
            );
        }
    }
    add("hideoutFix", "flip", {
        let to = !w.hideout_fix;
        Box::new(move |w| w.hideout_fix = to)
    });
    for c in quality::controls(manifest) {
        let id = quality::text(c, "id");
        for p in quality::positions(c) {
            let v = quality::text(p, "id");
            if w.quality.get(&id) != Some(&v) {
                let (id, v2) = (id.clone(), v.clone());
                add(
                    &format!("quality {id}"),
                    &v,
                    Box::new(move |w| {
                        w.quality.insert(&id, v2.clone());
                    }),
                );
            }
        }
    }
    add("farz", "off", Box::new(|w| w.farz_mode = "off".into()));
    add("mapext", "off", Box::new(|w| w.mapext_mode = "off".into()));
    add("bind", "on", Box::new(|w| w.bind_on = true));
    for v in ["small", "large"] {
        add("icons", v, Box::new(move |w| w.icons = v.into()));
    }
    for v in ["-1", "0", "4"] {
        add("threads", v, Box::new(move |w| w.tp_mode = v.into()));
    }
    for i in 0..w.res_presets.len() {
        add(
            "resolution",
            &i.to_string(),
            Box::new(move |w| w.res = ResPick::Preset(i)),
        );
    }
    out
}

/// What changed from `base`; a line that went away reads as "gone".
fn delta(base: &Shot, now: &Shot) -> Shot {
    let mut d: Shot = now
        .iter()
        .filter(|(k, v)| base.get(*k) != Some(v))
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    d.extend(
        base.keys()
            .filter(|k| !now.contains_key(*k))
            .map(|k| (k.clone(), "gone".into())),
    );
    d
}

fn prepare<'a>(pack: &'a Pack, expected: &str) -> Result<World<'a>, String> {
    let mut manifest = context::load_manifest(&pack.dir())?;
    let game = pack.root.join("game");
    let citadel = game.join("game/citadel");
    let video = pack.root.join("steam/userdata/1001/1422450/local/cfg");
    for d in [
        citadel.join("cfg"),
        citadel.join("addons"),
        citadel.join("maps"),
        video.clone(),
        pack.root.join("tmp"),
    ] {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    let write = |p: PathBuf, text: &str| std::fs::write(p, text).map_err(|e| e.to_string());
    write(citadel.join("gameinfo.gi"), VALVE_GAMEINFO)?;
    write(
        video.join("video.txt"),
        "\"video.cfg\"\r\n{\r\n\t\"Version\"\t\t\"20\"\r\n\t\"VendorID\"\t\t\"4318\"\r\n\t\"DeviceID\"\t\t\"9860\"\r\n\t\"setting.defaultres\"\t\t\"1920\"\r\n\t\"setting.defaultresheight\"\t\t\"1080\"\r\n}\r\n",
    )?;
    // stand-ins for Valve's maps, so that Project Sol can be picked: the manifest learns their signature
    if let Some(list) = manifest["sol"]["maps"].as_array_mut() {
        for m in list {
            let path = citadel
                .join("maps")
                .join(format!("{}.vpk", m["id"].as_str().unwrap_or_default()));
            std::fs::write(&path, b"stand-in").map_err(|e| e.to_string())?;
            m["signature"] = maps::map_signature(&path).map_err(|e| e.to_string())?.into();
        }
    }
    let env = Env {
        pack_dir: pack.dir(),
        backup_root: pack.root.join("backup"),
        steam_path: Some(pack.root.join("steam")),
        gpu_ids: vec!["4318:9860".into()],
        cpu: Some(Cpu {
            manufacturer: "AuthenticAMD".into(),
            name: "AMD Ryzen 7".into(),
        }),
        game_running: false,
        sol_cache_dirs: Vec::new(),
        temp_dir: pack.root.join("tmp"),
    };
    let mut expected: Value = serde_json::from_str(expected).map_err(|e| format!("expected.json: {e}"))?;
    // an entry for a mod or a control this pack does not have yet is not stale
    let have: BTreeSet<String> = manifest["mods"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|m| m["file"].as_str().map(short))
        .collect();
    for list in ["same_file", "reaches"] {
        if let Some(a) = expected[list].as_array_mut() {
            a.retain(|e| {
                ["first", "second", "from", "to"]
                    .iter()
                    .filter_map(|k| e[*k].as_str())
                    .all(|m| m.starts_with("map:") || have.contains(m))
            });
        }
    }
    Ok(World {
        pack,
        manifest,
        game,
        env,
        cache: HashMap::new(),
        expected,
        used: BTreeSet::new(),
        found: BTreeMap::new(),
    })
}

/// Everything wrong with the pack, one line each. Empty: every state that was planned is clean.
pub fn findings(pack: &Pack) -> Vec<String> {
    findings_given(pack, EXPECTED)
}

/// The same, held against another list of what is meant to meet.
pub fn findings_given(pack: &Pack, expected: &str) -> Vec<String> {
    let mut world = match prepare(pack, expected) {
        Ok(w) => w,
        Err(e) => return vec![format!("PLAN ERROR: {e}")],
    };
    let w = &mut world;
    let mut numbers: BTreeMap<String, usize> = BTreeMap::new();
    for m in w.manifest["mods"].as_array().into_iter().flatten() {
        *numbers
            .entry(m["file"].as_str().unwrap_or_default().chars().take(5).collect())
            .or_default() += 1;
    }
    for (n, count) in numbers.into_iter().filter(|x| x.1 > 1) {
        w.note(
            format!("number {n}"),
            format!("ONE NUMBER {n}: {count} mods of the pack are on it"),
        );
    }
    let ctx = w.context();
    let all = choices(&Window::new(&ctx, &w.manifest, &pack.dir()), &w.manifest);
    let Some(base) = w.check(&ctx, &[]) else {
        return w.all_found();
    };
    w.reaches();
    w.lines();

    // every option by itself, then all pairs of two controls: each must do in company what it does alone
    let alone: Vec<Shot> = all
        .iter()
        .map(|c| w.check(&ctx, &[c]).map(|s| delta(&base, &s)).unwrap_or_default())
        .collect();
    let mut pairs = 0;
    for (i, a) in all.iter().enumerate() {
        for (j, b) in all.iter().enumerate().skip(i + 1) {
            if a.control == b.control {
                continue;
            }
            pairs += 1;
            let Some(both) = w.check(&ctx, &[a, b]) else {
                continue;
            };
            let both = delta(&base, &both);
            // a mod switched on and its own choice of file: the choice is meant to decide which file goes in
            if a.control == format!("{} choice", b.control) || b.control == format!("{} choice", a.control) {
                continue;
            }
            let mut wanted = alone[i].clone();
            wanted.extend(alone[j].clone());
            // off: not what each does alone, or both write the line and not the same
            let off: BTreeSet<String> = wanted
                .keys()
                .chain(both.keys())
                .filter(|k| {
                    wanted.get(*k) != both.get(*k)
                        || alone[i]
                            .get(*k)
                            .zip(alone[j].get(*k))
                            .is_some_and(|(x, y)| x != y)
                })
                .cloned()
                .collect();
            for line in off {
                let declared = w.expected["options"].as_array().into_iter().flatten().find(|e| {
                    let (x, y) = (
                        e["a"].as_str().unwrap_or_default(),
                        e["b"].as_str().unwrap_or_default(),
                    );
                    let is = |p: &str, q: &Choice| p == q.control || p == q.label;
                    ((is(x, a) && is(y, b)) || (is(x, b) && is(y, a)))
                        && line.starts_with(e["line"].as_str().unwrap_or_default())
                });
                match declared {
                    Some(e) => {
                        w.used.insert(format!("options {e}"));
                    }
                    None => {
                        let text = format!(
                            "OPTIONS {} + {}: \"{line}\" is {:?}, one by one it would be {:?}",
                            a.label,
                            b.label,
                            both.get(&line),
                            wanted.get(&line)
                        );
                        w.note(format!("options {} {} {line}", a.control, b.control), text);
                    }
                }
            }
        }
    }

    // controls that write the same game files: every combination of them
    let touched: Vec<BTreeSet<String>> = all
        .iter()
        .map(|c| {
            let mut t = BTreeSet::new();
            if let Ok(p) = w.plan(&ctx, &[c]) {
                let now = w.installed(&p);
                if let Ok(p0) = w.plan(&ctx, &[]) {
                    let was = w.installed(&p0);
                    for (name, x) in was.iter().chain(&now) {
                        let other = |list: &[(String, std::rc::Rc<Contents>)]| {
                            list.iter().find(|f| &f.0 == name).map(|f| f.1.clone())
                        };
                        let (a, b) = (other(&was), other(&now));
                        if a.as_ref().map(std::rc::Rc::as_ptr) != b.as_ref().map(std::rc::Rc::as_ptr) {
                            t.extend(x.paths.iter().cloned());
                        }
                    }
                }
            }
            t
        })
        .collect();
    let mut groups: Vec<(BTreeSet<String>, BTreeSet<String>)> = Vec::new(); // controls, paths
    for (c, t) in all.iter().zip(&touched).filter(|x| !x.1.is_empty()) {
        let mut group = (BTreeSet::from([c.control.clone()]), t.clone());
        groups.retain(|g| {
            let meets = !g.1.is_disjoint(&group.1) || !g.0.is_disjoint(&group.0);
            if meets {
                group.0.extend(g.0.iter().cloned());
                group.1.extend(g.1.iter().cloned());
            }
            !meets
        });
        groups.push(group);
    }
    let mut states = 0;
    for (controls, _) in groups.iter().filter(|g| g.0.len() > 2) {
        let lists: Vec<Vec<&Choice>> = controls
            .iter()
            .map(|c| all.iter().filter(|x| &x.control == c).collect())
            .collect();
        let size: usize = lists.iter().map(|l| l.len() + 1).product();
        if size > 50_000 {
            w.note(
                format!("many {controls:?}"),
                format!("TOO MANY combinations ({size}) of {controls:?}"),
            );
            continue;
        }
        for mut n in 0..size {
            let mut pick = Vec::new();
            for l in &lists {
                if let Some(c) = (n % (l.len() + 1)).checked_sub(1) {
                    pick.push(l[c]);
                }
                n /= l.len() + 1;
            }
            states += 1;
            w.check(&ctx, &pick);
        }
    }

    // the player's own mods, against the first-install picks and against everything switched on
    let everything: Vec<&Choice> = all.iter().filter(|c| c.label.ends_with("=on")).collect();
    w.own_mods(&[]);
    w.own_mods(&everything);

    println!(
        "{} options, {pairs} pairs, {states} full combinations; same-file groups: {:?}",
        all.len(),
        groups
            .iter()
            .filter(|g| g.0.len() > 1)
            .map(|g| &g.0)
            .collect::<Vec<_>>()
    );
    for list in ["same_file", "reaches", "options"] {
        for e in w.expected[list].as_array().cloned().unwrap_or_default() {
            if !w.used.contains(&format!("{list} {e}")) {
                w.note(
                    format!("stale {list} {e}"),
                    format!("STALE in expected.json, {list}: {e} no longer happens"),
                );
            }
        }
    }
    world.all_found()
}
