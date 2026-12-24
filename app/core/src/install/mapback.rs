//! Project Sol's maps when an install or a removal is undone. A map is about 1 GB, so none is copied: what the backup
//! keeps is what made the map different from Sol's own file (a few MB). Sol's own file is made again from the map
//! that is in the game now, or from the saved download, and its MD5 is checked before anything is replaced.
use super::swap::{Change, Want};
use super::{digest, fsops, journal, sol};
use crate::maps::{self, MapClass, MapRow};
use crate::ps::{self, eq_ci, pj};
use crate::vpk::{self, CopyError};
use serde_json::{Value, json};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

/// What a map file was before.
#[derive(Clone, Debug, PartialEq)]
pub enum MapWas {
    /// Another mod's: the copy, below the backup folder, and its SHA-256.
    Copy(String, String),
    Sol {
        /// Sol's own file.
        md5: String,
        size: u64,
        /// What the installer had written over it: position and bytes in hex.
        pieces: Vec<(u64, String)>,
        /// What it had added at the end: a file below the backup folder and its SHA-256.
        tail: Option<(String, String)>,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct MapNote {
    pub path: PathBuf,
    pub was: Option<MapWas>,
    /// How long the file was before and is right after. `None`: it was not there.
    pub long: Option<u64>,
    pub now: Option<u64>,
}

fn text(v: &Value, key: &str) -> String {
    ps::str_of(ps::prop(v, key))
}

fn long(v: &Value, key: &str) -> u64 {
    ps::long_of(ps::prop(v, key)).unwrap_or(0).max(0) as u64
}

impl MapWas {
    /// Sol's, but nobody can say which one.
    pub fn lost() -> MapWas {
        MapWas::Sol {
            md5: String::new(),
            size: 0,
            pieces: Vec::new(),
            tail: None,
        }
    }
}

impl MapNote {
    pub fn to_json(&self) -> Value {
        let file = |(copy, sha): &(String, String)| json!({ "copy": copy, "sha": sha });
        let was = match &self.was {
            None => Value::Null,
            Some(MapWas::Copy(copy, sha)) => json!({ "copy": copy, "sha": sha }),
            Some(MapWas::Sol {
                md5,
                size,
                pieces,
                tail,
            }) => json!({
                "md5": md5, "size": size, "tail": tail.as_ref().map(file),
                "pieces": pieces.iter().map(|(pos, hex)| json!({ "pos": pos, "hex": hex })).collect::<Vec<_>>(),
            }),
        };
        json!({ "path": ps::show(&self.path), "was": was, "long": self.long, "now": self.now })
    }

    pub fn length(&self) -> Option<u64> {
        self.path.metadata().ok().filter(|m| m.is_file()).map(|m| m.len())
    }

    pub fn from_json(v: &Value) -> Option<MapNote> {
        let file = |v: &Value| (text(v, "copy"), text(v, "sha"));
        let was = ps::prop(v, "was").filter(|w| w.is_object()).map(|w| {
            if ps::prop(w, "copy").is_some() {
                let (copy, sha) = file(w);
                return MapWas::Copy(copy, sha);
            }
            MapWas::Sol {
                md5: text(w, "md5"),
                size: long(w, "size"),
                pieces: ps::list(ps::prop(w, "pieces"))
                    .into_iter()
                    .map(|p| (long(p, "pos"), text(p, "hex")))
                    .collect(),
                tail: ps::prop(w, "tail").filter(|t| t.is_object()).map(file),
            }
        });
        Some(MapNote {
            path: PathBuf::from(text(v, "path")),
            was,
            long: ps::prop(v, "long").and_then(Value::as_u64),
            now: ps::prop(v, "now").and_then(Value::as_u64),
        })
    }
}

/// What the installer's record says about a map: Sol's own MD5 and size, and the bytes it replaced.
fn entry<'a>(record: Option<&'a Value>, id: &str) -> Option<&'a Value> {
    ps::prop(ps::prop(record?, "maps")?, id).filter(|e| ps::truthy(Some(e)))
}

fn replaced(entry: Option<&Value>) -> Result<Vec<(u64, Vec<u8>)>, String> {
    ps::list(entry.and_then(|e| ps::prop(e, "records")))
        .into_iter()
        .map(|r| Ok((long(r, "pos"), sol::unhex(&text(r, "old"))?)))
        .collect()
}

/// The MD5 of Sol's own file under the map in the game, "" when nothing tells.
fn own_md5(row: &MapRow, length: u64, record: Option<&Value>) -> String {
    match entry(record, &row.id).filter(|e| long(e, "bytes") == length) {
        Some(e) => text(e, "origMd5"),
        None if row.class == MapClass::Sol => text(&row.map, "md5"),
        None => String::new(),
    }
}

/// Keeps what makes the map in `file` different from Sol's own. `record` is the installer's record from the same
/// time. Nothing in the game changes.
pub fn keep(dir: &Path, row: &MapRow, file: &Path, record: Option<&Value>) -> Result<MapWas, String> {
    let leaf = format!("{}.vpk", row.id);
    let copy = pj(dir, &format!("game\\citadel\\addons\\maps\\{leaf}"));
    if let Some(sha) = journal::sha(&copy)? {
        return Ok(MapWas::Copy(journal::inside(dir, &copy), sha));
    }
    let fail = |e| fsops::explain(file, e);
    let length = fsops::length(file)?;
    let Some(entry) = entry(record, &row.id).filter(|e| long(e, "bytes") == length) else {
        let md5 = own_md5(row, length, record);
        return Ok(MapWas::Sol {
            md5,
            size: length,
            pieces: Vec::new(),
            tail: None,
        });
    };
    let size = long(entry, "origBytes").min(length);
    let mut from = File::open(file).map_err(fail)?;
    let mut pieces = Vec::new();
    for (pos, old) in replaced(Some(entry))? {
        let mut now = vec![0; old.len()];
        from.seek(SeekFrom::Start(pos))
            .and_then(|_| from.read_exact(&mut now))
            .map_err(fail)?;
        pieces.push((pos, digest::hex(&now)));
    }
    let mut tail = None;
    if length > size {
        let to = pj(dir, &format!("maps\\{}.tail", row.id));
        fsops::make_dir(&dir.join("maps"))?;
        fsops::step("write", &to)?;
        from.seek(SeekFrom::Start(size)).map_err(fail)?;
        let mut out = File::create(&to).map_err(|e| fsops::explain(&to, e))?;
        std::io::copy(&mut from, &mut out)
            .and_then(|_| out.sync_all())
            .map_err(|e| fsops::explain(&to, e))?;
        tail = Some((journal::inside(dir, &to), journal::sha(&to)?.unwrap_or_default()));
    }
    Ok(MapWas::Sol {
        md5: text(entry, "origMd5"),
        size,
        pieces,
        tail,
    })
}

/// Where Sol's own file with some MD5 can be had.
enum Source {
    /// The map in the game, with these bytes put back.
    Game(Vec<(u64, Vec<u8>)>),
    /// The saved download, and the path in it.
    Zip(PathBuf, String),
}

pub struct Places<'a> {
    pub citadel: &'a Path,
    pub manifest: &'a Value,
    pub cache_dirs: &'a [PathBuf],
}

impl Places<'_> {
    /// The saved download that holds the map with this MD5, when its version was made for the map Valve has now.
    fn zip(&self, id: &str, md5: &str) -> Result<Source, String> {
        let gone = || "Their download is not saved any more.".to_string();
        for version in maps::sol_version_ids(self.manifest) {
            let manifest = maps::select_sol_version(self.manifest, &version);
            let Some(sol) = maps::sol(&manifest) else { continue };
            let Some(map) = ps::list(ps::prop(sol, "maps"))
                .into_iter()
                .find(|m| eq_ci(&text(m, "id"), id) && eq_ci(&text(m, "md5"), md5))
            else {
                continue;
            };
            let valve = pj(self.citadel, &format!("maps\\{id}.vpk"));
            if !maps::map_signature(&valve).is_ok_and(|s| eq_ci(&s, &text(map, "signature"))) {
                return Err("A game update has changed these maps since then.".into());
            }
            let zip = maps::find_sol_zip(sol, self.cache_dirs).ok_or_else(gone)?;
            return Ok(Source::Zip(zip, text(map, "zipPath")));
        }
        Err(gone())
    }

    /// Can the maps in the game be made again from the saved download once they are out?
    pub fn saved(&self, rows: &[MapRow]) -> bool {
        let record = maps::read_map_record(self.citadel);
        rows.iter()
            .all(|r| self.zip(&r.id, &own_md5(r, r.bytes, record.as_ref())).is_ok())
    }

    /// The changes that bring the maps back, all or none, and how many bytes they write. The error says why not.
    pub fn back(&self, dir: &Path, notes: &[MapNote]) -> Result<(Vec<Change<'static>>, u64), String> {
        let other = || "They have changed since then.".to_string();
        let record = maps::read_map_record(self.citadel);
        let mut out = Vec::new();
        let mut room = 0;
        for n in notes {
            let have = n.length();
            if have.is_some() && have != n.now {
                return Err(other());
            }
            let want = match &n.was {
                None if have.is_none() => continue,
                None => Want::Gone,
                Some(MapWas::Copy(copy, sha)) => {
                    let copy = dir.join(copy);
                    if !copy.is_file() {
                        return Err("Their copy is missing in the backup.".into());
                    }
                    room += fsops::length(&copy)?;
                    Want::Copy(copy, sha.clone())
                }
                Some(MapWas::Sol {
                    md5,
                    size,
                    pieces,
                    tail,
                }) => {
                    let id = id_of(&n.path);
                    let here = have.and(entry(record.as_ref(), &id));
                    let source = match here.filter(|e| !md5.is_empty() && eq_ci(&text(e, "origMd5"), md5)) {
                        Some(e) if Some(long(e, "bytes")) == have => Source::Game(replaced(Some(e))?),
                        _ => self.zip(&id, md5)?,
                    };
                    let tail = tail.as_ref().map(|(copy, sha)| (dir.join(copy), sha.clone()));
                    if tail.as_ref().is_some_and(|(t, _)| !t.is_file()) {
                        return Err("The backup is incomplete.".into());
                    }
                    room += size;
                    let made = Made {
                        path: n.path.clone(),
                        source,
                        md5: md5.clone(),
                        size: *size,
                        pieces: pieces.clone(),
                        tail,
                    };
                    Want::Make(Box::new(move |to, on| made.write(to, on)))
                }
            };
            out.push(Change {
                path: n.path.clone(),
                want,
            });
        }
        let free = maps::free_bytes(self.citadel);
        if room > 0 && free >= 0 && (free as u64) < room + (64 << 20) {
            return Err(format!(
                "They need {} GB of free space.",
                sol::grouped(room as f64 / 1e9, 1)
            ));
        }
        Ok((out, room))
    }
}

fn id_of(path: &Path) -> String {
    path.file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default()
}

struct Made {
    path: PathBuf,
    source: Source,
    md5: String,
    size: u64,
    pieces: Vec<(u64, String)>,
    tail: Option<(PathBuf, String)>,
}

impl Made {
    fn write(&self, to: &Path, on: &mut dyn FnMut(u64)) -> Result<(), String> {
        let fail = |e: std::io::Error| fsops::explain(to, e);
        fsops::step("write", to)?;
        let mut copy = |from: &mut dyn Read, restore: &[(u64, Vec<u8>)]| {
            vpk::copy_original(from, to, self.size, restore, on).map_err(|e| match e {
                CopyError::Damaged(why) | CopyError::Other(why) => why,
            })
        };
        let md5 = match &self.source {
            Source::Game(replaced) => {
                let mut from = File::open(&self.path).map_err(|e| fsops::explain(&self.path, e))?;
                copy(&mut from, replaced)?
            }
            Source::Zip(zip, inside) => {
                let file = File::open(zip).map_err(|e| fsops::explain(zip, e))?;
                let bad = |e: String| format!("{}: {e}", zip.display());
                let mut z =
                    zip::ZipArchive::new(std::io::BufReader::new(file)).map_err(|e| bad(e.to_string()))?;
                let i =
                    maps::sol_zip_entry(&mut z, inside).ok_or_else(|| bad(format!("it has no {inside}")))?;
                copy(&mut z.by_index(i).map_err(|e| bad(e.to_string()))?, &[])?
            }
        };
        if !eq_ci(&md5, &self.md5) {
            return Err(format!("Project Sol's {} is damaged.", id_of(&self.path)));
        }
        let mut out = File::options().write(true).open(to).map_err(fail)?;
        for (pos, hex) in &self.pieces {
            let bytes = sol::unhex(hex)?;
            out.seek(SeekFrom::Start(*pos))
                .and_then(|_| out.write_all(&bytes))
                .map_err(fail)?;
        }
        if let Some((tail, sha)) = &self.tail {
            if journal::sha(tail)?.as_ref() != Some(sha) {
                return Err(format!("{} is damaged.", tail.display()));
            }
            let mut from = File::open(tail).map_err(|e| fsops::explain(tail, e))?;
            out.seek(SeekFrom::End(0)).map_err(fail)?;
            std::io::copy(&mut from, &mut out).map_err(fail)?;
        }
        Ok(())
    }
}
