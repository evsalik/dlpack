//! The Map card (L1672-1925), saved Project Sol downloads (L2014-2134) and Project Sol's versions (L2899-2962).
//! Everything here only reads.
use crate::model::ModEntry;
use crate::ps::{self, eq_ci};
use crate::variants::snow_mod;
use md5::{Digest, Md5};
use serde_json::Value;
use sha2::Sha256;
use std::borrow::Cow;
use std::io::Read;
use std::path::{Path, PathBuf};

fn text(v: &Value, name: &str) -> String {
    ps::str_of(ps::prop(v, name))
}

fn long(v: &Value, name: &str) -> i64 {
    ps::long_of(ps::prop(v, name)).unwrap_or(0)
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02X}")).collect()
}

fn sha256_of(path: &Path) -> Option<String> {
    let mut f = std::fs::File::open(path).ok().filter(|_| path.is_file())?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 16];
    loop {
        match f.read(&mut buf).ok()? {
            0 => return Some(hex(&h.finalize())),
            n => h.update(&buf[..n]),
        }
    }
}

/// `Test-MapMod` (L1672): picked on the Map card, not in the mod list.
pub fn is_map_mod(m: &ModEntry) -> bool {
    m.group.as_deref().is_some_and(|g| eq_ci(g, "map"))
}

/// `Get-LightingMod` (L1683): Brighter lighting.
pub fn lighting_mod(manifest: &Value) -> Option<ModEntry> {
    ModEntry::all(manifest)
        .into_iter()
        .find(|m| ps::truthy(ps::prop(&m.raw, "lighting")))
}

/// `Get-Sol` (L1689).
pub fn sol(manifest: &Value) -> Option<&Value> {
    ps::prop(manifest, "sol").filter(|s| ps::truthy(Some(s)))
}

/// `Add-MapMods` (L1695): the list without map mods, then the Low detail map when on and Brighter when picked.
pub fn add_map_mods(mods: &[ModEntry], manifest: &Value, low_detail: bool, lighting: &str) -> Vec<ModEntry> {
    let mut out: Vec<ModEntry> = mods.iter().filter(|m| !is_map_mod(m)).cloned().collect();
    let (snow, light) = (snow_mod(manifest), lighting_mod(manifest));
    for m in ModEntry::all(manifest).into_iter().filter(is_map_mod) {
        if snow.as_ref().is_some_and(|s| eq_ci(&s.file, &m.file)) {
            if low_detail {
                out.push(m);
            }
        } else if light.as_ref().is_some_and(|l| eq_ci(&l.file, &m.file)) && eq_ci(lighting, "brighter") {
            out.push(m);
        }
    }
    out
}

/// `Get-MapSignature` (L1710): MD5 of the first 1 MB, "_", the file size.
pub fn map_signature(path: &Path) -> std::io::Result<String> {
    let f = std::fs::File::open(path)?;
    let len = f.metadata()?.len();
    let mut head = Vec::new();
    f.take(1 << 20).read_to_end(&mut head)?;
    Ok(format!("{}_{len}", hex(&Md5::digest(&head)).to_lowercase()))
}

/// `Get-LowDetailHash` (L1730): SHA256 of pack\maps\sol_lowdetail.vpk, "" when there is none.
pub fn low_detail_hash(manifest: &Value, pack_dir: &Path) -> String {
    sol(manifest)
        .and_then(|s| sha256_of(&ps::pj(pack_dir, &text(s, "lowDetail"))))
        .unwrap_or_default()
}

/// Whether the pack never puts Project Sol in without snow on the ground.
pub fn sol_snow_stays(manifest: &Value) -> bool {
    sol(manifest).is_some_and(|s| ps::truthy(ps::prop(s, "snowStays")))
}

/// `Get-SolColors` (L1743).
pub fn sol_colors(manifest: &Value) -> Vec<&Value> {
    ps::list(sol(manifest).and_then(|s| ps::prop(s, "colors")))
}

#[derive(Clone, Debug, PartialEq)]
pub struct ColorPatch {
    pub id: String,
    pub name: String,
    /// The small VPK with the post-processing file of these colours; `None` for Sol's file as it is.
    pub path: Option<PathBuf>,
    /// Its SHA256, "" when the file is missing.
    pub hash: String,
}

/// `Get-SolColorPatch` (L1750).
pub fn sol_color_patch(manifest: &Value, pack_dir: &Path, id: &str) -> ColorPatch {
    let found = sol_colors(manifest)
        .into_iter()
        .find(|c| eq_ci(&text(c, "id"), id));
    match found.filter(|c| ps::truthy(ps::prop(c, "file"))) {
        Some(c) => {
            let path = ps::pj(pack_dir, &text(c, "file"));
            let hash = sha256_of(&path).unwrap_or_default();
            ColorPatch {
                id: text(c, "id"),
                name: text(c, "name"),
                path: Some(path),
                hash,
            }
        }
        None => ColorPatch {
            id: "today".into(),
            name: "Today".into(),
            path: None,
            hash: String::new(),
        },
    }
}

/// `Get-InstalledSolColor` (L1762): the colours the installed Sol maps carry, else "today".
pub fn installed_sol_color(state: Option<&MapState>, manifest: &Value, pack_dir: &Path) -> String {
    for r in state.map(|s| s.maps.as_slice()).unwrap_or_default() {
        if r.class != MapClass::Ours || r.patch.is_empty() {
            continue;
        }
        let Some(colour) = r.patch.split('+').nth(1) else {
            continue;
        };
        for c in sol_colors(manifest) {
            let p = sol_color_patch(manifest, pack_dir, &text(c, "id"));
            // "earlier": the files these colours had in older packs, so that an update keeps the pick
            let earlier = ps::list(ps::prop(c, "earlier"));
            if (!p.hash.is_empty() && eq_ci(&p.hash, colour))
                || earlier.into_iter().any(|e| eq_ci(&text(e, "sha256"), colour))
            {
                return text(c, "id");
            }
        }
    }
    "today".into()
}

/// `Get-MapRecordPath` (L1778).
pub fn map_record_path(citadel_dir: &Path) -> PathBuf {
    citadel_dir.join("deadlockpack_maps.json")
}

/// `Read-MapRecord` (L1783): `None` when there is none or it is not JSON.
pub fn read_map_record(citadel_dir: &Path) -> Option<Value> {
    serde_json::from_str(&ps::read_text(&map_record_path(citadel_dir))?).ok()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MapClass {
    None,
    /// Sol's own file as Sol ships it.
    Sol,
    /// Written by the installer for this Sol version.
    Ours,
    /// Written by the installer for another Sol version.
    Old,
    /// Another mod's map.
    Foreign,
}

impl MapClass {
    pub fn as_str(self) -> &'static str {
        match self {
            MapClass::None => "none",
            MapClass::Sol => "sol",
            MapClass::Ours => "ours",
            MapClass::Old => "old",
            MapClass::Foreign => "foreign",
        }
    }
    /// sol, ours or old.
    pub fn is_sol(self) -> bool {
        matches!(self, MapClass::Sol | MapClass::Ours | MapClass::Old)
    }
}

#[derive(Clone, Debug)]
pub struct MapRow {
    pub id: String,
    pub name: String,
    /// The manifest's entry in sol.maps.
    pub map: Value,
    /// addons\maps\<id>.vpk
    pub target: PathBuf,
    pub exists: bool,
    pub bytes: u64,
    pub class: MapClass,
    /// For "ours": the patch hashes the file carries.
    pub patch: String,
    /// For "ours": the record's entry.
    pub rec: Option<Value>,
    /// Valve's own map is the one this Sol version was made for.
    pub valve_ok: bool,
}

#[derive(Clone, Debug, Default)]
pub struct MapState {
    pub sol: Option<Value>,
    pub maps: Vec<MapRow>,
    pub installed: bool,
    pub available: bool,
    /// Names of the maps Valve has changed or that are missing or unreadable.
    pub outdated: Vec<String>,
    pub valve_missing: Vec<String>,
    /// project_sol_install.json, when there is one.
    pub sol_own_record: Option<PathBuf>,
    pub found: bool,
}

/// `Get-MapState` (L1790). An error is a map record the script would stop on (an entry without its fields).
pub fn map_state(citadel_dir: &Path, addons_dir: &Path, manifest: &Value) -> Result<MapState, String> {
    let Some(sol) = sol(manifest) else {
        return Ok(MapState::default());
    };
    let rec = read_map_record(citadel_dir);
    let records = rec
        .as_ref()
        .and_then(|r| ps::prop(r, "maps"))
        .filter(|m| ps::truthy(Some(m)));
    let mut st = MapState {
        sol: Some(sol.clone()),
        installed: true,
        available: true,
        ..Default::default()
    };
    for m in ps::list(ps::prop(sol, "maps")) {
        let id = text(m, "id");
        let target = ps::pj(addons_dir, &format!("maps\\{id}.vpk"));
        let valve = ps::pj(citadel_dir, &format!("maps\\{id}.vpk"));
        let mut row = MapRow {
            name: text(m, "name"),
            map: m.clone(),
            target,
            exists: false,
            bytes: 0,
            class: MapClass::None,
            patch: String::new(),
            rec: None,
            valve_ok: false,
            id,
        };
        if valve.is_file() {
            row.valve_ok = map_signature(&valve).is_ok_and(|s| eq_ci(&s, &text(m, "signature")));
            if !row.valve_ok {
                st.outdated.push(row.name.clone());
            }
        } else {
            st.valve_missing.push(row.name.clone());
        }
        if row.target.is_file() {
            row.exists = true;
            row.bytes = row.target.metadata().map_err(|e| e.to_string())?.len();
            let r = records
                .and_then(|a| ps::prop(a, &row.id))
                .filter(|r| ps::truthy(Some(r)));
            let field = |name: &str| {
                r.and_then(|r| ps::prop(r, name)).ok_or_else(|| {
                    format!(
                        "deadlockpack_maps.json: the entry for {} has no \"{name}\"",
                        row.id
                    )
                })
            };
            let rec_bytes = match r {
                Some(_) => Some(ps::long_of(Some(field("bytes")?)).ok_or_else(|| {
                    format!("deadlockpack_maps.json: \"bytes\" of {} is not a number", row.id)
                })?),
                None => None,
            };
            if rec_bytes == Some(row.bytes as i64) {
                if eq_ci(&ps::str_of(Some(field("origMd5")?)), &text(m, "md5")) {
                    row.class = MapClass::Ours;
                    row.patch = ps::str_of(Some(field("patch")?));
                    row.rec = r.cloned();
                } else {
                    row.class = MapClass::Old;
                }
            } else if row.bytes as i64 == long(m, "bytes") {
                row.class = MapClass::Sol;
            } else {
                row.class = MapClass::Foreign;
            }
        }
        st.available &= row.valve_ok;
        st.installed &= matches!(row.class, MapClass::Sol | MapClass::Ours);
        st.found |= row.class.is_sol();
        st.maps.push(row);
    }
    st.sol_own_record = Some(citadel_dir.join("project_sol_install.json")).filter(|p| p.is_file());
    Ok(st)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MapAction {
    /// Nothing to do.
    Leave,
    /// Already right.
    Keep,
    /// Written from the release zip.
    Zip,
    /// Written from the map file already there.
    Rebuild,
    /// Sol's map is taken out.
    Remove,
}

impl MapAction {
    pub fn as_str(self) -> &'static str {
        match self {
            MapAction::Leave => "leave",
            MapAction::Keep => "keep",
            MapAction::Zip => "zip",
            MapAction::Rebuild => "rebuild",
            MapAction::Remove => "remove",
        }
    }
}

#[derive(Clone, Debug)]
pub struct MapStep {
    pub row: MapRow,
    pub action: MapAction,
    /// What goes into the map on top of Sol's own: hashes joined by "+".
    pub want: String,
    /// The VPKs written into the map.
    pub patches: Vec<PathBuf>,
}

#[derive(Clone, Debug, Default)]
pub struct MapPlan {
    pub picked: bool,
    pub maps: Vec<MapStep>,
    pub download: bool,
    /// The saved zip, when a download is needed and one is there.
    pub cached: Option<PathBuf>,
    pub own_record: Option<PathBuf>,
    pub errors: Vec<String>,
    pub notes: Vec<String>,
    pub changes: bool,
    /// Bytes of the maps that get written.
    pub bytes: i64,
    pub sol: Option<Value>,
    pub color: Option<ColorPatch>,
}

/// `Get-MapPlan` (L1851): what happens to Project Sol's map files. `manifest` and `state` are the ones for the
/// wanted Sol version (see `sol_context`); `cache_dirs` is `Env::sol_cache_dirs`.
pub fn map_plan(
    state: Option<&MapState>,
    manifest: &Value,
    pack_dir: &Path,
    cache_dirs: &[PathBuf],
    lighting: &str,
    low_detail: bool,
    color: &str,
) -> MapPlan {
    let sol = sol(manifest);
    let mut out = MapPlan {
        picked: eq_ci(lighting, "sol"),
        sol: sol.cloned(),
        ..Default::default()
    };
    let (Some(sol), Some(ms)) = (sol, state) else {
        if out.picked {
            out.errors.push("This pack has no Project Sol entry.".into());
        }
        return out;
    };
    let mut want = String::new();
    let mut patches = Vec::new();
    if low_detail {
        want = low_detail_hash(manifest, pack_dir);
        if !want.is_empty() {
            patches.push(ps::pj(pack_dir, &text(sol, "lowDetail")));
        } else if out.picked {
            out.errors.push(format!(
                "pack\\{} is missing from the bundle.",
                text(sol, "lowDetail")
            ));
        }
    }
    let colour = sol_color_patch(manifest, pack_dir, color);
    if let Some(path) = &colour.path {
        if !colour.hash.is_empty() {
            want += &format!("+{}", colour.hash);
            patches.push(path.clone());
        } else if out.picked {
            let leaf = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            out.errors
                .push(format!("The colour file {leaf} is missing from the bundle."));
        }
    }
    out.color = Some(colour);
    for r in &ms.maps {
        let mut a = MapAction::Leave;
        if out.picked {
            let can_rebuild = r.class == MapClass::Sol
                || (r.class == MapClass::Ours
                    && r.rec.as_ref().is_some_and(|x| ps::prop(x, "records").is_some()));
            a = if (r.class == MapClass::Sol && want.is_empty())
                || (r.class == MapClass::Ours && eq_ci(&r.patch, &want))
            {
                MapAction::Keep
            } else if can_rebuild {
                MapAction::Rebuild
            } else {
                MapAction::Zip
            };
        } else if r.class.is_sol() {
            a = MapAction::Remove;
        }
        if matches!(a, MapAction::Zip | MapAction::Rebuild) {
            out.bytes += long(&r.map, "bytes");
        }
        out.maps.push(MapStep {
            row: r.clone(),
            action: a,
            want: want.clone(),
            patches: patches.clone(),
        });
    }
    out.download = out.maps.iter().any(|s| s.action == MapAction::Zip);
    if out.download {
        out.cached = find_sol_zip(sol, cache_dirs);
    }
    out.changes = out
        .maps
        .iter()
        .any(|s| matches!(s.action, MapAction::Zip | MapAction::Rebuild | MapAction::Remove));
    if ms.sol_own_record.is_some() && (out.picked || out.maps.iter().any(|s| s.action == MapAction::Remove)) {
        out.own_record = ms.sol_own_record.clone();
        out.changes = true;
    }
    if out.picked {
        for name in &ms.valve_missing {
            out.errors.push(format!("Valve's own {name} map file is missing. Verify Deadlock's files in Steam, then start the installer again."));
        }
        if ms.valve_missing.is_empty() && !ms.outdated.is_empty() {
            let list = ms.outdated.join(" and ");
            let version = text(sol, "version");
            if out.download {
                out.errors.push(format!("Project Sol {version} was made for Valve's {list} as it was before the last game update, so it would not match the game. Pick another lighting until Sol is updated."));
            } else {
                out.notes.push(format!("Valve has changed {list} since Project Sol {version} was made, so the installed Sol map may not match the game until Sol is updated. Pick Brighter or Game default to take it out."));
            }
        }
    }
    out
}

/// `Get-SolZipCandidates` (L2014): files in the cache folders with the name and size of the release zip.
pub fn sol_zip_candidates(sol: &Value, cache_dirs: &[PathBuf]) -> Vec<PathBuf> {
    let (name, size) = (text(sol, "zipName"), long(sol, "zipBytes"));
    cache_dirs
        .iter()
        .map(|d| ps::pj(d, &name))
        .filter(|p| p.metadata().is_ok_and(|m| m.is_file() && m.len() as i64 == size))
        .collect()
}

/// `Get-SolZipEntry` (L2084): by its path, else the entry with the same path from "files/" on. Gives the index.
pub fn sol_zip_entry<R: Read + std::io::Seek>(zip: &mut zip::ZipArchive<R>, path: &str) -> Option<usize> {
    if let Some(i) = zip.index_for_name(path) {
        return Some(i);
    }
    let tail = &path[path.find("files/")?..];
    let under = ps::fold(&format!("/{tail}"));
    (0..zip.len()).find(|&i| {
        zip.name_for_index(i).and_then(Result::ok).is_some_and(|n| {
            let n = n.replace('\\', "/");
            eq_ci(&n, tail) || ps::fold(&n).ends_with(&under)
        })
    })
}

/// `Test-SolZip` (L2028): is this the release zip of the version the pack pins? The error is the reason it is not.
pub fn test_sol_zip(sol: &Value, path: &Path) -> Result<(), String> {
    let unreadable = |e: String| format!("it is not a zip file that can be read ({e})");
    let file = std::fs::File::open(path).map_err(|e| unreadable(e.to_string()))?;
    let mut zip =
        zip::ZipArchive::new(std::io::BufReader::new(file)).map_err(|e| unreadable(e.to_string()))?;
    let want = text(sol, "build");
    for m in ps::list(ps::prop(sol, "maps")) {
        let name = text(m, "name");
        let zip_path = text(m, "zipPath");
        let i = sol_zip_entry(&mut zip, &zip_path).ok_or_else(|| format!("it has no {zip_path}"))?;
        let len = zip.by_index_raw(i).map_err(|e| e.to_string())?.size();
        let bytes = long(m, "bytes");
        if len as i64 != bytes {
            return Err(format!(
                "its {name} map is {len} bytes, this pack expects {bytes}"
            ));
        }
        if !ps::truthy(ps::prop(m, "buildInfo")) {
            continue;
        }
        let info_path = text(m, "buildInfo");
        let i = sol_zip_entry(&mut zip, &info_path).ok_or_else(|| format!("it has no {info_path}"))?;
        let mut raw = Vec::new();
        zip.by_index(i)
            .map_err(|e| e.to_string())?
            .take(1 << 20)
            .read_to_end(&mut raw)
            .map_err(|e| e.to_string())?;
        let info: Value = serde_json::from_str(&ps::decode(&raw)).unwrap_or(Value::Null);
        if !ps::truthy(Some(&info)) {
            return Err(format!("{info_path} in it cannot be read"));
        }
        let build = text(&info, "build_name");
        if !want.is_empty() && !build.starts_with(&want) {
            return Err(format!(
                "its {name} map is build \"{build}\", this pack expects \"{want}\""
            ));
        }
        let md5 = text(&info, "md5");
        if md5.to_uppercase() != text(m, "md5").to_uppercase() {
            return Err(format!(
                "its {name} map has MD5 {md5}, this pack expects {}",
                text(m, "md5")
            ));
        }
        if ps::prop(&info, "size_bytes").is_some() && long(&info, "size_bytes") != bytes {
            return Err(format!(
                "its build info gives the {name} map {} bytes, this pack expects {bytes}",
                long(&info, "size_bytes")
            ));
        }
    }
    Ok(())
}

/// `Find-SolZip` (L2068): a saved download of this version that passes `test_sol_zip`.
pub fn find_sol_zip(sol: &Value, cache_dirs: &[PathBuf]) -> Option<PathBuf> {
    sol_zip_candidates(sol, cache_dirs)
        .into_iter()
        .find(|p| test_sol_zip(sol, p).is_ok())
}

/// `Get-FreeBytes` (L2128): free space for the caller on the drive of `path`, -1 when it cannot be told (and on
/// anything but Windows).
pub fn free_bytes(path: &Path) -> i64 {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetDiskFreeSpaceExW(
                dir: *const u16,
                available: *mut u64,
                total: *mut u64,
                free: *mut u64,
            ) -> i32;
        }
        let Ok(full) = std::path::absolute(path) else {
            return -1;
        };
        let Some(std::path::Component::Prefix(prefix)) = full.components().next() else {
            return -1;
        };
        if !matches!(
            prefix.kind(),
            std::path::Prefix::Disk(_) | std::path::Prefix::VerbatimDisk(_)
        ) {
            return -1;
        }
        let root: Vec<u16> = prefix
            .as_os_str()
            .encode_wide()
            .chain([b'\\' as u16, 0])
            .collect();
        let mut available = 0u64;
        // SAFETY: `root` ends in NUL, `available` is a valid place for the answer, the others may be null.
        let ok = unsafe {
            GetDiskFreeSpaceExW(
                root.as_ptr(),
                &mut available,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            )
        };
        if ok != 0 { available as i64 } else { -1 }
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        -1
    }
}

/// `Get-SolVersionIds` (L2899): the default version first.
pub fn sol_version_ids(manifest: &Value) -> Vec<String> {
    let Some(sol) = sol(manifest) else {
        return Vec::new();
    };
    std::iter::once(text(sol, "version"))
        .chain(
            ps::list(ps::prop(sol, "otherVersions"))
                .into_iter()
                .map(|v| text(v, "version")),
        )
        .collect()
}

/// Sets a member of a JSON object, replacing one with the same name in another case.
fn set(o: &mut Value, name: &str, value: Value) {
    if let Some(o) = o.as_object_mut() {
        let key = o
            .keys()
            .find(|k| eq_ci(k, name))
            .cloned()
            .unwrap_or_else(|| name.to_string());
        o.insert(key, value);
    }
}

/// `Select-SolVersion` (L2909): the manifest with "sol" describing one of its versions. The manifest itself
/// (borrowed) for the default or an unknown version.
pub fn select_sol_version<'a>(manifest: &'a Value, version: &str) -> Cow<'a, Value> {
    let same = Cow::Borrowed(manifest);
    let Some(sol) = sol(manifest) else { return same };
    if version.is_empty() || eq_ci(version, &text(sol, "version")) {
        return same;
    }
    let Some(v) = ps::list(ps::prop(sol, "otherVersions"))
        .into_iter()
        .find(|v| eq_ci(&text(v, "version"), version))
    else {
        return same;
    };
    let md5s = |maps: Option<&Value>| {
        ps::list(maps)
            .into_iter()
            .map(|m| text(m, "md5"))
            .collect::<Vec<_>>()
    };
    let mut new = sol.clone();
    for (name, value) in v.as_object().into_iter().flatten() {
        if !eq_ci(name, "maps") {
            set(&mut new, name, value.clone());
        }
    }
    let theirs = ps::list(ps::prop(v, "maps"));
    if let Some(maps) = new.get_mut("maps").and_then(Value::as_array_mut) {
        for m in maps {
            if let Some(own) = theirs.iter().find(|o| eq_ci(&text(o, "id"), &text(m, "id"))) {
                set(m, "md5", text(own, "md5").into());
                set(m, "bytes", long(own, "bytes").into());
            }
        }
    }
    // The default version's maps count as older ones now.
    let mine = md5s(ps::prop(&new, "maps"));
    let older: Vec<Value> = ps::list(ps::prop(sol, "olderMd5"))
        .into_iter()
        .map(|x| ps::str_of(Some(x)))
        .chain(md5s(ps::prop(sol, "maps")))
        .filter(|h| !mine.iter().any(|x| eq_ci(x, h)))
        .map(Value::from)
        .collect();
    set(&mut new, "olderMd5", older.into());
    set(
        &mut new,
        "keepZips",
        Value::Array(vec![text(sol, "zipName").into()]),
    );
    let mut copy = manifest.clone();
    set(&mut copy, "sol", new);
    Cow::Owned(copy)
}

/// `Get-InstalledSolVersion` (L2934): the version with the most maps on this PC; the default wins a tie.
pub fn installed_sol_version(states: &[(String, MapState)], default: &str) -> Option<String> {
    let (first, rest): (Vec<_>, Vec<_>) = states.iter().partition(|(v, _)| eq_ci(v, default));
    let mut best = None;
    let mut most = 0;
    for (v, st) in first.into_iter().chain(rest) {
        let n = st
            .maps
            .iter()
            .filter(|r| matches!(r.class, MapClass::Sol | MapClass::Ours))
            .count();
        if n > most {
            (best, most) = (Some(v.clone()), n);
        }
    }
    best
}

/// True when a Sol map that is in the game was not built for the game's current map: Deadlock changed that map
/// since (its signature is not the manifest's). The installed version counts, else the pack's default one.
pub fn installed_sol_stale(ctx: &MapContext) -> bool {
    let state = ctx
        .installed
        .as_ref()
        .and_then(|v| ctx.states.iter().find(|(x, _)| eq_ci(x, v)))
        .map(|(_, s)| s)
        .or(ctx.state.as_ref());
    state.is_some_and(|s| {
        s.maps
            .iter()
            // a map the game does not have at all says nothing about the Sol one
            .any(|r| r.class.is_sol() && !r.valve_ok && !s.valve_missing.contains(&r.name))
    })
}

/// What `Get-Context` learns about the maps (L2576-2594).
#[derive(Clone, Debug, Default)]
pub struct MapContext {
    /// The default version's state; `None` when it could not be read.
    pub state: Option<MapState>,
    /// One state per Sol version.
    pub states: Vec<(String, MapState)>,
    /// The Sol version installed now.
    pub installed: Option<String>,
    pub error: Option<String>,
}

pub fn read_maps(citadel_dir: &Path, addons_dir: &Path, manifest: &Value) -> MapContext {
    let mut c = MapContext::default();
    c.error = fill_maps(&mut c, citadel_dir, addons_dir, manifest).err();
    c
}

fn fill_maps(
    c: &mut MapContext,
    citadel_dir: &Path,
    addons_dir: &Path,
    manifest: &Value,
) -> Result<(), String> {
    let Some(sol) = sol(manifest) else {
        c.state = Some(map_state(citadel_dir, addons_dir, manifest)?);
        return Ok(());
    };
    for v in sol_version_ids(manifest) {
        let st = map_state(citadel_dir, addons_dir, &select_sol_version(manifest, &v))?;
        c.states.push((v, st));
    }
    let default = text(sol, "version");
    c.state = c
        .states
        .iter()
        .find(|(v, _)| eq_ci(v, &default))
        .map(|(_, s)| s.clone());
    c.installed = installed_sol_version(&c.states, &default);
    Ok(())
}

/// `Get-SolContext` (L2947): the manifest and map state for one Sol version.
pub fn sol_context<'a>(
    ctx: &MapContext,
    citadel_dir: &Path,
    addons_dir: &Path,
    manifest: &'a Value,
    version: &str,
) -> (Cow<'a, Value>, Option<MapState>) {
    let m = select_sol_version(manifest, version);
    if matches!(m, Cow::Borrowed(_)) {
        return (m, ctx.state.clone());
    }
    let st = ctx
        .states
        .iter()
        .find(|(v, _)| eq_ci(v, version))
        .map(|(_, s)| s.clone())
        .or_else(|| map_state(citadel_dir, addons_dir, &m).ok());
    (m, st)
}

/// The bytes of one map in a saved Project Sol download.
pub fn read_sol_zip_entry(zip: &Path, path: &str) -> Result<Vec<u8>, String> {
    let file = std::fs::File::open(zip).map_err(|e| e.to_string())?;
    let mut z = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
    let i = sol_zip_entry(&mut z, path).ok_or_else(|| format!("The Project Sol download has no {path}."))?;
    let mut out = Vec::new();
    z.by_index(i)
        .map_err(|e| e.to_string())?
        .read_to_end(&mut out)
        .map_err(|e| e.to_string())?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::io::Write;

    fn root(name: &str) -> PathBuf {
        let r = std::env::temp_dir().join(format!("dlpack-maps-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&r);
        for d in ["pack/maps", "citadel/maps", "citadel/addons/maps", "cache"] {
            std::fs::create_dir_all(ps::pj(&r, d)).unwrap();
        }
        r
    }

    fn manifest(signature: &str) -> Value {
        json!({"sol": {"version": "1.2", "build": "Update 1.2", "zipName": "s.zip", "zipBytes": 0, "lowDetail": "maps/low.vpk", "olderMd5": ["OLD"],
            "maps": [{"id": "dl_midtown", "name": "Midtown", "zipPath": "Sol/files/m.vpk", "buildInfo": "Sol/files/info.json", "md5": "AA", "bytes": 5, "signature": signature}],
            "colors": [{"id": "today", "name": "Today"}, {"id": "vibrant", "name": "Vibrant", "file": "maps/v.vpk"}],
            "otherVersions": [{"version": "1.1", "zipName": "old.zip", "maps": [{"id": "dl_midtown", "md5": "CC", "bytes": 7}]}]}})
    }

    #[test]
    fn selects_a_sol_version() {
        let m = manifest("x");
        assert!(matches!(select_sol_version(&m, "1.2"), Cow::Borrowed(_)));
        assert!(matches!(select_sol_version(&m, "9"), Cow::Borrowed(_)));
        let old = select_sol_version(&m, "1.1");
        assert_eq!(
            old["sol"]["maps"][0],
            json!({"id": "dl_midtown", "name": "Midtown", "zipPath": "Sol/files/m.vpk", "buildInfo": "Sol/files/info.json", "md5": "CC", "bytes": 7, "signature": "x"})
        );
        assert_eq!(old["sol"]["olderMd5"], json!(["OLD", "AA"]));
        assert_eq!(
            (&old["sol"]["keepZips"], &old["sol"]["zipName"]),
            (&json!(["s.zip"]), &json!("old.zip"))
        );
    }

    #[test]
    fn classifies_maps_and_plans() {
        let r = root("plan");
        let (pack, citadel) = (r.join("pack"), r.join("citadel"));
        let addons = citadel.join("addons");
        std::fs::write(ps::pj(&pack, "maps/low.vpk"), b"low").unwrap();
        std::fs::write(ps::pj(&citadel, "maps/dl_midtown.vpk"), b"valve").unwrap();
        let m = manifest(&map_signature(&ps::pj(&citadel, "maps/dl_midtown.vpk")).unwrap());
        let low = low_detail_hash(&m, &pack);
        let target = ps::pj(&addons, "maps/dl_midtown.vpk");
        let plan = |m: &Value, lighting: &str| {
            let st = map_state(&citadel, &addons, m).unwrap();
            let p = map_plan(Some(&st), m, &pack, &[r.join("cache")], lighting, true, "today");
            (st.maps[0].class, p)
        };
        let (class, p) = plan(&m, "sol");
        assert_eq!(
            (class, p.maps[0].action, p.download, p.bytes),
            (MapClass::None, MapAction::Zip, true, 5)
        );
        std::fs::write(&target, b"sol!!").unwrap();
        let (class, p) = plan(&m, "sol");
        assert_eq!(
            (class, p.maps[0].action, p.maps[0].want.clone()),
            (MapClass::Sol, MapAction::Rebuild, low.clone())
        );
        assert_eq!(plan(&m, "game").1.maps[0].action, MapAction::Remove);
        let record =
            json!({"maps": {"DL_Midtown": {"bytes": 5, "origMd5": "aa", "patch": low, "records": []}}});
        std::fs::write(map_record_path(&citadel), record.to_string()).unwrap();
        let (class, p) = plan(&m, "sol");
        assert_eq!(
            (class, p.maps[0].action, p.changes, p.download),
            (MapClass::Ours, MapAction::Keep, false, false)
        );
        // other colours than the ones in the map: it is patched again from the record, or with no record of what
        // was patched (an older app's) Sol's map comes down again
        let repatch = |rec: Value| {
            std::fs::write(
                map_record_path(&citadel),
                json!({"maps": {"DL_Midtown": rec}}).to_string(),
            )
            .unwrap();
            let p = plan(&m, "sol").1;
            (p.maps[0].action, p.download)
        };
        assert_eq!(
            repatch(json!({"bytes": 5, "origMd5": "aa", "patch": "x", "records": []})),
            (MapAction::Rebuild, false)
        );
        assert_eq!(
            repatch(json!({"bytes": 5, "origMd5": "aa", "patch": "x"})),
            (MapAction::Zip, true)
        );
        std::fs::write(map_record_path(&citadel), record.to_string()).unwrap();
        std::fs::write(&target, b"something else").unwrap();
        assert_eq!(plan(&m, "game").0, MapClass::Foreign);
        // Sol's own record goes only when one of Sol's maps does
        std::fs::write(citadel.join("project_sol_install.json"), b"{}").unwrap();
        let p = plan(&m, "game").1;
        assert_eq!((p.own_record, p.changes), (None, false));
        std::fs::remove_file(citadel.join("project_sol_install.json")).unwrap();
        std::fs::write(map_record_path(&citadel), r#"{"maps": {"dl_midtown": {}}}"#).unwrap();
        assert!(map_state(&citadel, &addons, &m).is_err());

        let changed = manifest("other");
        std::fs::remove_file(map_record_path(&citadel)).unwrap();
        let (_, p) = plan(&changed, "sol");
        assert_eq!(
            p.errors,
            [
                "Project Sol 1.2 was made for Valve's Midtown as it was before the last game update, so it would not match the game. Pick another lighting until Sol is updated."
            ]
        );
        std::fs::remove_file(ps::pj(&citadel, "maps/dl_midtown.vpk")).unwrap();
        std::fs::remove_file(ps::pj(&pack, "maps/low.vpk")).unwrap();
        let (_, p) = plan(&changed, "sol");
        assert_eq!(
            p.errors,
            [
                "pack\\maps/low.vpk is missing from the bundle.",
                "Valve's own Midtown map file is missing. Verify Deadlock's files in Steam, then start the installer again."
            ]
        );
        assert_eq!(
            map_plan(None, &json!({}), &pack, &[], "sol", true, "today").errors,
            ["This pack has no Project Sol entry."]
        );
        std::fs::remove_dir_all(r).unwrap();
    }

    #[test]
    fn an_update_keeps_the_picked_colours() {
        let r = root("colours");
        let pack = r.join("pack");
        std::fs::write(ps::pj(&pack, "maps/low.vpk"), b"low").unwrap();
        std::fs::write(ps::pj(&pack, "maps/own.vpk"), b"own").unwrap();
        std::fs::write(ps::pj(&pack, "maps/v.vpk"), b"vibrant 2").unwrap();
        let mut m = manifest("x");
        m["sol"]["colors"][0]["file"] = "maps/own.vpk".into();
        m["sol"]["colors"][1]["earlier"] = json!([{"sha256": "AB12"}]);
        let hash = |id| sol_color_patch(&m, &pack, id).hash;
        let row = |patch: String| MapRow {
            id: "dl_midtown".into(),
            name: "Midtown".into(),
            map: m["sol"]["maps"][0].clone(),
            target: PathBuf::new(),
            exists: true,
            bytes: 5,
            class: MapClass::Ours,
            patch,
            rec: Some(json!({"records": []})),
            valve_ok: true,
        };
        // what the map carries, the colours it stands for, and what an install then does to it
        for (patch, id, action) in [
            ("low+ab12".to_string(), "vibrant", MapAction::Rebuild),
            ("+AB12".into(), "vibrant", MapAction::Rebuild),
            ("low".into(), "today", MapAction::Rebuild),
            (format!("+{}", hash("vibrant")), "vibrant", MapAction::Keep),
            (format!("+{}", hash("today")), "today", MapAction::Keep),
            ("low+unknown".into(), "today", MapAction::Rebuild),
        ] {
            let st = MapState {
                maps: vec![row(patch.clone())],
                ..Default::default()
            };
            assert_eq!(installed_sol_color(Some(&st), &m, &pack), id, "{patch}");
            let p = map_plan(Some(&st), &m, &pack, &[], "sol", false, id);
            assert_eq!((p.maps[0].action, p.download), (action, false), "{patch}");
        }
        std::fs::remove_dir_all(r).unwrap();
    }

    #[test]
    fn checks_a_saved_zip() {
        let r = root("zip");
        let path = r.join("cache/s.zip");
        let write = |build: &str| {
            let mut z = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
            let stored =
                zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
            z.start_file("Renamed/files/m.vpk", stored).unwrap();
            z.write_all(b"12345").unwrap();
            z.start_file("Renamed/files/info.json", stored).unwrap();
            z.write_all(
                json!({"build_name": build, "md5": "aa", "size_bytes": 5})
                    .to_string()
                    .as_bytes(),
            )
            .unwrap();
            z.finish().unwrap();
        };
        write("Update 1.2 RC");
        let mut m = manifest("x");
        assert_eq!(test_sol_zip(&m["sol"], &path), Ok(()));
        assert_eq!(find_sol_zip(&m["sol"], &[r.join("cache")]), None); // the size is not the pinned one
        m["sol"]["zipBytes"] = path.metadata().unwrap().len().into();
        assert_eq!(
            find_sol_zip(&m["sol"], &[r.join("none"), r.join("cache")]),
            Some(path.clone())
        );
        write("Winter");
        assert_eq!(
            test_sol_zip(&m["sol"], &path),
            Err("its Midtown map is build \"Winter\", this pack expects \"Update 1.2\"".into())
        );
        std::fs::remove_dir_all(r).unwrap();
    }

    #[test]
    fn a_maps_signature_is_the_md5_of_its_first_megabyte_and_its_size() {
        let r = root("signature");
        let sign = |bytes: &[u8]| {
            let p = r.join("m.vpk");
            std::fs::write(&p, bytes).unwrap();
            map_signature(&p).unwrap()
        };
        // the sum of "abc" as RFC 1321 gives it
        assert_eq!(sign(b"abc"), "900150983cd24fb0d6963f7d28e17f72_3");
        let mut big = vec![1u8; (1 << 20) + 1];
        let first = sign(&big);
        assert!(
            first.ends_with("_1048577"),
            "{first}: the size is the whole file's, not what was summed"
        );
        big[1 << 20] = 2;
        assert_eq!(sign(&big), first, "past the first megabyte");
        big[(1 << 20) - 1] = 2;
        assert_ne!(sign(&big), first, "the last byte of the first megabyte");
        std::fs::remove_dir_all(r).unwrap();
    }

    #[test]
    fn maps_are_installed_only_when_every_one_is() {
        let r = root("both");
        let citadel = r.join("citadel");
        let addons = citadel.join("addons");
        for id in ["a", "b"] {
            std::fs::write(ps::pj(&citadel, &format!("maps/{id}.vpk")), id.repeat(3)).unwrap();
        }
        let signature = |id: &str| map_signature(&ps::pj(&citadel, &format!("maps/{id}.vpk"))).unwrap();
        let entry = |id: &str| json!({"id": id, "name": id.to_uppercase(), "md5": "AA", "bytes": 5, "signature": signature(id)});
        let m = json!({"sol": {"maps": [entry("a"), entry("b")]}});
        let state = || map_state(&citadel, &addons, &m).unwrap();
        let told = |s: MapState| (s.installed, s.found, s.available);
        assert_eq!(told(state()), (false, false, true));
        std::fs::write(ps::pj(&addons, "maps/b.vpk"), b"sol!!").unwrap();
        assert_eq!(told(state()), (false, true, true), "one of two");
        std::fs::write(ps::pj(&addons, "maps/a.vpk"), b"sol!!").unwrap();
        assert_eq!(told(state()), (true, true, true));
        // Valve changed one of its maps
        std::fs::write(ps::pj(&citadel, "maps/a.vpk"), b"a newer map").unwrap();
        assert_eq!(told(state()), (true, true, false));
        assert_eq!(state().outdated, ["A"]);
        std::fs::remove_dir_all(r).unwrap();
    }

    fn row(class: MapClass, valve_ok: bool) -> MapRow {
        MapRow {
            id: "dl_midtown".into(),
            name: "Midtown".into(),
            map: Value::Null,
            target: PathBuf::new(),
            exists: true,
            bytes: 1,
            class,
            patch: String::new(),
            rec: None,
            valve_ok,
        }
    }

    fn with(classes: &[MapClass]) -> MapState {
        MapState {
            maps: classes.iter().map(|&c| row(c, true)).collect(),
            ..Default::default()
        }
    }

    #[test]
    fn the_installed_sol_version_is_the_one_with_the_most_maps_and_the_default_in_a_tie() {
        use MapClass::{Foreign, None, Old, Ours, Sol};
        let pick = |new: &[MapClass], old: &[MapClass]| {
            let states = [("1.1".to_string(), with(old)), ("1.2".to_string(), with(new))];
            installed_sol_version(&states, "1.2")
        };
        assert_eq!(
            pick(&[None, None], &[Old, Foreign]),
            Option::None,
            "no map of Sol's"
        );
        assert_eq!(pick(&[Sol], &[Ours]).as_deref(), Some("1.2"));
        assert_eq!(pick(&[Sol], &[Ours, Sol]).as_deref(), Some("1.1"));
        assert_eq!(
            pick(&[Old, Old, Old], &[Ours]).as_deref(),
            Some("1.1"),
            "another version's do not count"
        );
    }

    #[test]
    fn sol_is_stale_only_when_a_map_of_sols_no_longer_fits_valves() {
        use MapClass::{Foreign, Ours, Sol};
        let stale = |rows: Vec<MapRow>, missing: &[&str]| {
            let state = MapState {
                maps: rows,
                valve_missing: missing.iter().map(|s| s.to_string()).collect(),
                ..Default::default()
            };
            installed_sol_stale(&MapContext {
                state: Some(state),
                ..Default::default()
            })
        };
        assert!(stale(vec![row(Sol, false)], &[]));
        assert!(!stale(vec![row(Ours, true)], &[]), "it still fits");
        assert!(!stale(vec![row(Foreign, false)], &[]), "not Sol's");
        assert!(
            !stale(vec![row(Sol, false)], &["Midtown"]),
            "the game has no such map"
        );
    }

    /// The download and the backup stop before they fill a drive, so the figure has to be a real one.
    #[cfg(windows)]
    #[test]
    fn the_free_space_of_a_drive_is_told_and_nothing_else_is() {
        assert!(free_bytes(&std::env::temp_dir()) > 1 << 20);
        assert_eq!(free_bytes(Path::new(r"\\server\share\x")), -1, "not a drive");
        assert_eq!(free_bytes(Path::new(r"B:\x")), -1, "no such drive");
        assert_eq!(free_bytes(Path::new("")), -1, "no path at all");
    }
}
