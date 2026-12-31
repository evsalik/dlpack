//! The C# VPK helper (L686-1031): reading a file list, building a copy with entries dropped and added (`filter`
//! returns the bytes), and copying and patching Project Sol's maps on disk.
use crate::ps::{CiMap, CiSet, eq_ci, fold, trim};
use md5::{Digest, Md5};
use std::collections::{HashMap, HashSet};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;

const MAGIC: u32 = 0x55AA_1234;

fn u16_at(b: &[u8], p: usize) -> u16 {
    u16::from_le_bytes([b[p], b[p + 1]])
}

fn u32_at(b: &[u8], p: usize) -> u32 {
    u32::from_le_bytes([b[p], b[p + 1], b[p + 2], b[p + 3]])
}

fn label(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn cut_off(label: &str) -> String {
    format!("{label}: the file list is cut off")
}

/// The bytes at `pos` up to a zero.
fn bytes<'a>(b: &'a [u8], pos: &mut usize) -> Result<&'a [u8], String> {
    let rest = b.get(*pos..).ok_or("VPK file list is cut off")?;
    let n = rest
        .iter()
        .position(|&c| c == 0)
        .ok_or("VPK file list is cut off")?;
    *pos += n + 1;
    Ok(&rest[..n])
}

/// A zero-terminated UTF-8 string at `pos`.
fn string<'a>(b: &'a [u8], pos: &mut usize) -> Result<std::borrow::Cow<'a, str>, String> {
    bytes(b, pos).map(String::from_utf8_lossy)
}

/// The path an entry stands for: dir/file.ext, where dir " " is the root.
fn entry_name(ext: &str, dir: &str, file: &str) -> String {
    let (d, e) = (trim(dir), trim(ext));
    let slash = if d.is_empty() { "" } else { "/" };
    let dot = if e.is_empty() { "" } else { "." };
    [d, slash, file, dot, e].concat()
}

/// Every entry of the tree between `pos` and `end`: (ext, dir, file, position of the 18-byte record).
fn walk(
    b: &[u8],
    pos: usize,
    end: usize,
    label: &str,
    entry: impl FnMut(&str, &str, &str, usize) -> Result<(), String>,
) -> Result<(), String> {
    walk_into(b, pos, end, label, |_| true, entry)
}

/// `walk` that passes over the files of a folder that `enter` says no to.
fn walk_into(
    b: &[u8],
    mut pos: usize,
    end: usize,
    label: &str,
    mut enter: impl FnMut(&str) -> bool,
    mut entry: impl FnMut(&str, &str, &str, usize) -> Result<(), String>,
) -> Result<(), String> {
    while pos < end {
        let ext = string(b, &mut pos)?;
        if ext.is_empty() {
            break;
        }
        loop {
            let dir = string(b, &mut pos)?;
            if dir.is_empty() {
                break;
            }
            let inside = enter(&dir);
            loop {
                let file = bytes(b, &mut pos)?;
                if file.is_empty() {
                    break;
                }
                if pos + 18 > end {
                    return Err(cut_off(label));
                }
                if inside {
                    entry(&ext, &dir, &String::from_utf8_lossy(file), pos)?;
                }
                pos += 18 + u16_at(b, pos + 4) as usize;
            }
        }
    }
    Ok(())
}

/// The paths that are looked for in a list. The game's own names 160,000 files, nearly all of them in folders that
/// hold none of these.
struct Wanted {
    paths: HashSet<String>,
    /// Every folder on the way to one of them, "" for none.
    dirs: HashSet<String>,
}

impl Wanted {
    fn new(paths: &[&str]) -> Wanted {
        let paths: HashSet<String> = paths.iter().map(|p| fold(p)).collect();
        let ends = |p: &str| p.match_indices('/').map(|(i, _)| i).collect::<Vec<_>>();
        let mut dirs: HashSet<String> = paths
            .iter()
            .flat_map(|p| ends(p).into_iter().map(|i| p[..i].to_string()))
            .collect();
        dirs.insert(String::new());
        Wanted { paths, dirs }
    }

    /// Can a file in this folder be one of them?
    fn near(&self, dir: &str) -> bool {
        self.dirs.contains(&fold(trim(dir)))
    }

    fn has(&self, name: &str) -> bool {
        self.paths.contains(&fold(name))
    }
}

/// `Vpk.Read` (L698): path -> CRC32 of a VPK directory file, or of the `wanted` paths only. Case does not count,
/// the order is the file list's and the last of two equal paths wins. Only the header and the list are read.
/// The tree of a VPK as it is written: extension, then folder, then the files.
type ByExtension<'a, 'b> = Vec<(&'a str, Vec<(&'a str, Vec<&'a Item<'b>>)>)>;

pub fn read(path: &Path, wanted: Option<&[&str]>) -> Result<CiMap<u32>, String> {
    let name = label(path);
    let fail = |e: std::io::Error| format!("{name}: {e}");
    let mut f = std::fs::File::open(path).map_err(fail)?;
    let len = f.metadata().map_err(fail)?.len();
    let mut b = vec![0u8; 12];
    if f.read_exact(&mut b).is_err() || u32_at(&b, 0) != MAGIC {
        return Err(format!("{name} is not a VPK file"));
    }
    let head: u64 = if u32_at(&b, 4) == 2 { 28 } else { 12 };
    let total = head + u32_at(&b, 8) as u64;
    if total > len {
        return Err(cut_off(&name));
    }
    b.resize(total as usize, 0);
    f.read_exact(&mut b[12..]).map_err(|_| cut_off(&name))?;
    let want = wanted.map(Wanted::new);
    let mut out = CiMap::new();
    let near = |dir: &str| want.as_ref().is_none_or(|w| w.near(dir));
    walk_into(&b, head as usize, b.len(), &name, near, |ext, dir, file, pos| {
        let n = entry_name(ext, dir, file);
        if want.as_ref().is_none_or(|w| w.has(&n)) {
            out.insert(n, u32_at(&b, pos));
        }
        Ok(())
    })?;
    Ok(out)
}

/// The bytes of one file packed in a VPK, by its path (case does not count): what stands in the list itself and what
/// stands behind it, in this file or in a numbered part beside it. None: there is no such file, it is longer than
/// `limit`, it is not all there, or its bytes are not the ones the list was made for.
pub fn read_entry(path: &Path, name: &str, limit: usize) -> Result<Option<Vec<u8>>, String> {
    let file = label(path);
    let fail = |e: std::io::Error| format!("{file}: {e}");
    let mut f = std::fs::File::open(path).map_err(fail)?;
    let len = f.metadata().map_err(fail)?.len();
    let mut b = vec![0u8; 12];
    if f.read_exact(&mut b).is_err() || u32_at(&b, 0) != MAGIC {
        return Err(format!("{file} is not a VPK file"));
    }
    let head: u64 = if u32_at(&b, 4) == 2 { 28 } else { 12 };
    let total = head + u32_at(&b, 8) as u64;
    if total > len {
        return Err(cut_off(&file));
    }
    b.resize(total as usize, 0);
    f.read_exact(&mut b[12..]).map_err(|_| cut_off(&file))?;
    let mut found = None;
    walk(&b, head as usize, b.len(), &file, |ext, dir, entry, pos| {
        if eq_ci(&entry_name(ext, dir, entry), name) {
            found = Some(pos);
        }
        Ok(())
    })?;
    let Some(pos) = found else {
        return Ok(None);
    };
    let preload = u16_at(&b, pos + 4) as usize;
    let (archive, offset, length) = (
        u16_at(&b, pos + 6),
        u32_at(&b, pos + 8),
        u32_at(&b, pos + 12) as usize,
    );
    let Some(mut out) = b.get(pos + 18..pos + 18 + preload).map(<[u8]>::to_vec) else {
        return Ok(None);
    };
    if preload.saturating_add(length) > limit {
        return Ok(None);
    }
    if length > 0 {
        let (mut from, start) = if archive == 0x7FFF {
            (f, total + u64::from(offset))
        } else {
            let part = file
                .to_ascii_lowercase()
                .strip_suffix("_dir.vpk")
                .map(|stem| path.with_file_name(format!("{}_{archive:03}.vpk", &file[..stem.len()])));
            let Some(Ok(part)) = part.map(std::fs::File::open) else {
                return Ok(None);
            };
            (part, u64::from(offset))
        };
        let at = out.len();
        out.resize(at + length, 0);
        if from.seek(SeekFrom::Start(start)).is_err() || from.read_exact(&mut out[at..]).is_err() {
            return Ok(None);
        }
    }
    Ok((crc32fast::hash(&out) == u32_at(&b, pos)).then_some(out))
}

struct Item<'a> {
    name: String,
    ext: String,
    dir: String,
    file: String,
    /// The 18-byte record and its preload.
    rec: &'a [u8],
    /// The data, when it is in this file (archive 0x7FFF).
    body: Option<&'a [u8]>,
}

struct Parsed<'a> {
    version: u32,
    md5_size: u32,
    items: Vec<Item<'a>>,
}

/// `Vpk.Entries` (L813): a whole VPK with embedded data.
fn entries<'a>(f: &'a [u8], label: &str) -> Result<Parsed<'a>, String> {
    if f.len() < 12 || u32_at(f, 0) != MAGIC {
        return Err(format!("{label} is not a VPK file"));
    }
    let version = u32_at(f, 4);
    let head = if version == 2 { 28 } else { 12 };
    let data_start = head + u32_at(f, 8) as usize;
    if data_start > f.len() {
        return Err(cut_off(label));
    }
    let md5_size = if version == 2 { u32_at(f, 20) } else { 0 };
    let mut items = Vec::new();
    walk(f, head, data_start, label, |ext, dir, file, pos| {
        let preload = u16_at(f, pos + 4) as usize;
        let rec = f.get(pos..pos + 18 + preload).ok_or_else(|| cut_off(label))?;
        let body = if u16_at(f, pos + 6) == 0x7FFF {
            let start = data_start as u64 + u32_at(f, pos + 8) as u64;
            let end = start + u32_at(f, pos + 12) as u64;
            if end > f.len() as u64 {
                return Err(format!("{label}: file data is cut off"));
            }
            Some(&f[start as usize..end as usize])
        } else {
            None
        };
        items.push(Item {
            name: entry_name(ext, dir, file),
            ext: ext.into(),
            dir: dir.into(),
            file: file.into(),
            rec,
            body,
        });
        Ok(())
    })?;
    Ok(Parsed {
        version,
        md5_size,
        items,
    })
}

/// The size of a block on a disk. A power cut can leave zeros for blocks that had not reached it.
pub const BLOCK: usize = 512;

/// A VPK with all of its data, as far as that is in the file itself. A wrong checksum alone does not make it half a one
/// (some tools write wrong ones), only together with blocks of zeros where the data should be.
pub fn is_whole(bytes: &[u8]) -> bool {
    let empty = |from: usize, to: usize| {
        let blocks = bytes.chunks(BLOCK).enumerate();
        blocks
            .skip(from / BLOCK)
            .take_while(|(i, _)| i * BLOCK < to)
            .any(|(_, block)| block.iter().all(|&b| b == 0))
    };
    entries(bytes, "").is_ok_and(|p| {
        p.items.iter().all(|item| {
            let Some(body) = item.body.filter(|b| !b.is_empty()) else {
                return true;
            };
            let from = body.as_ptr() as usize - bytes.as_ptr() as usize;
            let mut sum = crc32fast::Hasher::new();
            sum.update(&item.rec[18..]);
            sum.update(body);
            !empty(from, from + body.len()) || sum.finalize() == u32_at(item.rec, 0)
        })
    })
}

/// What `filter` would write.
pub struct Filtered {
    pub data: Vec<u8>,
    /// How many entries of the source were left out or replaced.
    pub dropped: usize,
}

/// `Vpk.Filter` (L738) on bytes: `src` without the `drop` paths and with the entries of `add` (bytes, name) put in
/// or over the same names.
pub fn filter_bytes(
    src: &[u8],
    src_label: &str,
    drop: &[String],
    add: Option<(&[u8], &str)>,
) -> Result<Filtered, String> {
    let mut skip: CiSet = drop.iter().map(|s| (s.as_str(), ())).collect();
    let adds = match add {
        Some((bytes, name)) => entries(bytes, name)?.items,
        None => Vec::new(),
    };
    for a in &adds {
        skip.insert(a.name.clone(), ());
    }
    let all = entries(src, src_label)?;
    let total = all.items.len();
    let mut keep: Vec<Item> = all
        .items
        .into_iter()
        .filter(|e| !skip.contains(&e.name))
        .collect();
    let dropped = total - keep.len();
    keep.extend(adds);

    // Grouped by extension, then folder, both in first-seen order and with case counting.
    let mut exts: ByExtension<'_, '_> = Vec::new();
    let mut ext_at: HashMap<&str, usize> = HashMap::new();
    let mut dir_at: HashMap<(&str, &str), usize> = HashMap::new();
    for e in &keep {
        let x = *ext_at.entry(&e.ext).or_insert_with(|| {
            exts.push((&e.ext, Vec::new()));
            exts.len() - 1
        });
        let d = *dir_at.entry((&e.ext, &e.dir)).or_insert_with(|| {
            exts[x].1.push((&e.dir, Vec::new()));
            exts[x].1.len() - 1
        });
        exts[x].1[d].1.push(e);
    }

    fn put(out: &mut Vec<u8>, s: &str) {
        out.extend_from_slice(s.as_bytes());
        out.push(0);
    }
    let mut tree = Vec::new();
    let mut bodies = Vec::new();
    let mut length = 0;
    for (ext, dirs) in &exts {
        put(&mut tree, ext);
        for (dir, files) in dirs {
            put(&mut tree, dir);
            for e in files {
                let mut rec = e.rec.to_vec();
                if let Some(body) = e.body {
                    rec[8..12].copy_from_slice(&(length as u32).to_le_bytes());
                    length += body.len();
                    bodies.push(body);
                }
                put(&mut tree, &e.file);
                tree.extend_from_slice(&rec);
            }
            tree.push(0);
        }
        tree.push(0);
    }
    tree.push(0);

    let v2 = all.version == 2;
    let sums = v2 && all.md5_size == 48;
    let mut out = Vec::with_capacity(76 + tree.len() + length);
    for v in [MAGIC, if v2 { 2 } else { 1 }, tree.len() as u32] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    if v2 {
        for v in [length as u32, 0, if sums { 48 } else { 0 }, 0] {
            out.extend_from_slice(&v.to_le_bytes());
        }
    }
    out.extend_from_slice(&tree);
    for body in bodies {
        out.extend_from_slice(body);
    }
    if sums {
        out.extend_from_slice(&Md5::digest(&tree));
        out.extend_from_slice(&Md5::digest([]));
        let whole = Md5::digest(&out);
        out.extend_from_slice(&whole);
    }
    Ok(Filtered { data: out, dropped })
}

/// `filter_bytes` on files.
pub fn filter(src: &Path, drop: &[String], add: Option<&Path>) -> Result<Filtered, String> {
    let load = |p: &Path| std::fs::read(p).map_err(|e| format!("{}: {e}", label(p)));
    let added = match add {
        Some(p) => Some((load(p)?, label(p))),
        None => None,
    };
    filter_bytes(
        &load(src)?,
        &label(src),
        drop,
        added.as_ref().map(|(b, n)| (b.as_slice(), n.as_str())),
    )
}

/// What stopped `copy_original`.
pub enum CopyError {
    /// The source ends early or cannot be unpacked: for a download, the file is damaged.
    Damaged(String),
    Other(String),
}

/// `Vpk.CopyOriginal` (L883): writes the first `count` bytes of `src` to `dst`, with the bytes of each `restore` put
/// back at its position, and gives the upper-case MD5 of what it wrote. `progress` gets the bytes done, at most every
/// 100 ms and once at the end.
pub fn copy_original(
    src: &mut dyn Read,
    dst: &Path,
    count: u64,
    restore: &[(u64, Vec<u8>)],
    progress: &mut dyn FnMut(u64),
) -> Result<String, CopyError> {
    let name = label(dst);
    let fail = |e: std::io::Error| CopyError::Other(format!("{name}: {e}"));
    let mut out = std::fs::File::create(dst).map_err(fail)?;
    let mut md5 = Md5::new();
    let mut buf = vec![0u8; 4 << 20];
    let mut done = 0u64;
    let mut last = std::time::Instant::now();
    while done < count {
        let want = (count - done).min(buf.len() as u64) as usize;
        let n = match src.read(&mut buf[..want]) {
            Ok(0) => return Err(CopyError::Damaged(format!("{name}: the source ends early."))),
            Ok(n) => n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            // an error of the disk carries the system's number; one of the unpacker does not
            Err(e) if e.raw_os_error().is_none() => return Err(CopyError::Damaged(e.to_string())),
            Err(e) => return Err(fail(e)),
        };
        for (pos, bytes) in restore {
            for (j, b) in bytes.iter().enumerate() {
                if let Some(q) = (pos + j as u64).checked_sub(done).filter(|&q| q < n as u64) {
                    buf[q as usize] = *b;
                }
            }
        }
        md5.update(&buf[..n]);
        out.write_all(&buf[..n]).map_err(fail)?;
        done += n as u64;
        if last.elapsed().as_millis() >= 100 {
            last = std::time::Instant::now();
            progress(done);
        }
    }
    progress(done);
    Ok(md5.finalize().iter().map(|b| format!("{b:02X}")).collect())
}

/// `Vpk.Patch` (L922) on a version 1 VPK file: the entries `add` also has get its data, appended at the end of the
/// file, and their records point at it. Returns the position and old value of every 18-byte record that changed.
pub fn patch(path: &Path, add: &[u8], add_label: &str) -> Result<Vec<(u64, Vec<u8>)>, String> {
    let name = label(path);
    let fail = |e: std::io::Error| format!("{name}: {e}");
    let adds: CiMap<&[u8]> = {
        let mut m = CiMap::new();
        for item in entries(add, add_label)?.items {
            if let Some(body) = item.body {
                m.insert(item.name, body);
            }
        }
        m
    };
    let mut f = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(path)
        .map_err(fail)?;
    let mut head = [0u8; 12];
    if f.read_exact(&mut head).is_err() || u32_at(&head, 0) != MAGIC {
        return Err(format!("{name} is not a VPK file"));
    }
    if u32_at(&head, 4) != 1 {
        return Err(format!("{name} is not a version 1 VPK"));
    }
    let length = f.metadata().map_err(fail)?.len();
    let size = u32_at(&head, 8) as u64;
    if 12 + size > length {
        return Err("VPK file list is cut off".into());
    }
    let mut tree = vec![0u8; size as usize];
    f.read_exact(&mut tree).map_err(fail)?;
    let mut pending: Vec<(usize, &[u8])> = Vec::new();
    walk(&tree, 0, tree.len(), &name, |ext, dir, file, pos| {
        let entry = entry_name(ext, dir, file);
        if let Some(body) = adds.get(&entry) {
            if u16_at(&tree, pos + 4) != 0 || u16_at(&tree, pos + 6) != 0x7FFF {
                return Err(format!("{entry} in {name} is not stored in the map file itself"));
            }
            pending.push((pos, body));
        }
        Ok(())
    })?;
    let data_start = 12 + size;
    let mut end = length;
    let mut changes = Vec::new();
    f.seek(SeekFrom::Start(end)).map_err(fail)?;
    for (pos, body) in pending {
        let off = u32::try_from(end - data_start)
            .ok()
            .filter(|o| o.checked_add(body.len() as u32).is_some());
        let off = off.ok_or_else(|| format!("{name} would be too big"))?;
        f.write_all(body).map_err(fail)?;
        end += body.len() as u64;
        let mut rec = Vec::with_capacity(18);
        rec.extend_from_slice(&crc32fast::hash(body).to_le_bytes());
        rec.extend_from_slice(&0u16.to_le_bytes());
        rec.extend_from_slice(&0x7FFFu16.to_le_bytes());
        rec.extend_from_slice(&off.to_le_bytes());
        rec.extend_from_slice(&(body.len() as u32).to_le_bytes());
        rec.extend_from_slice(&0xFFFFu16.to_le_bytes());
        changes.push((12 + pos as u64, rec, tree[pos..pos + 18].to_vec()));
    }
    // the new data is written first, then the records that point at it
    f.flush().map_err(fail)?;
    let mut records = Vec::new();
    for (at, rec, old) in changes {
        f.seek(SeekFrom::Start(at)).map_err(fail)?;
        f.write_all(&rec).map_err(fail)?;
        records.push((at, old));
    }
    f.flush().map_err(fail)?;
    Ok(records)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A small VPK with embedded data: entries are (ext, dir, file, preload, data).
    /// Extension, folder, name, the data and the preload bytes.
    type Entry<'a> = (&'a str, &'a str, &'a str, &'a [u8], &'a [u8]);

    pub(crate) fn make(version: u32, sums: bool, entries: &[Entry]) -> Vec<u8> {
        let mut tree = Vec::new();
        let mut data = Vec::new();
        for (ext, dir, file, preload, body) in entries {
            for s in [ext, dir, file] {
                tree.extend_from_slice(s.as_bytes());
                tree.push(0);
            }
            tree.extend_from_slice(&crc32fast::hash(body).to_le_bytes());
            tree.extend_from_slice(&(preload.len() as u16).to_le_bytes());
            tree.extend_from_slice(&0x7FFFu16.to_le_bytes());
            tree.extend_from_slice(&(data.len() as u32).to_le_bytes());
            tree.extend_from_slice(&(body.len() as u32).to_le_bytes());
            tree.extend_from_slice(&0xFFFFu16.to_le_bytes());
            tree.extend_from_slice(preload);
            tree.extend_from_slice(&[0, 0]); // end of files, end of folders
            data.extend_from_slice(body);
        }
        tree.push(0);
        let mut out = Vec::new();
        for v in [MAGIC, version, tree.len() as u32] {
            out.extend_from_slice(&v.to_le_bytes());
        }
        if version == 2 {
            for v in [data.len() as u32, 0, if sums { 48 } else { 0 }, 0] {
                out.extend_from_slice(&v.to_le_bytes());
            }
        }
        out.extend(tree);
        out.extend(data);
        if sums {
            out.extend_from_slice(&[0; 48]);
        }
        out
    }

    fn temp(name: &str, bytes: &[u8]) -> std::path::PathBuf {
        let p = std::env::temp_dir().join(format!("dlpack-vpk-{}-{name}", std::process::id()));
        std::fs::write(&p, bytes).unwrap();
        p
    }

    #[test]
    fn reads_paths_without_regard_to_case_and_the_last_wins() {
        let p = temp(
            "read",
            &make(
                2,
                false,
                &[
                    ("txt", " ", "a", b"", b"1"),
                    ("txt", "d", "B", b"xy", b"2"),
                    ("txt", "D", "b", b"", b"3"),
                ],
            ),
        );
        let r = read(&p, None).unwrap();
        assert_eq!(r.keys().collect::<Vec<_>>(), ["a.txt", "d/B.txt"]);
        assert_eq!(r.get("D/B.TXT"), Some(&crc32fast::hash(b"3")));
        assert_eq!(read(&p, Some(&["A.txt"])).unwrap().len(), 1);
        std::fs::write(&p, b"nonsense here").unwrap();
        assert!(read(&p, None).unwrap_err().ends_with("is not a VPK file"));
        std::fs::remove_file(p).unwrap();
    }

    #[test]
    fn only_the_wanted_paths_are_read_whatever_their_folder_looks_like() {
        let all = [
            ("txt", " ", "root", &b""[..], &b"1"[..]),
            ("txt", " D/e ", "spaces", b"", b"2"),
            ("txt", "d", "e/in the name", b"", b"3"),
            ("txt", " ", "d/e/no folder", b"", b"4"),
            ("txt", "d/ë", "Grün", b"", b"5"),
            ("txt", "d/other", "a", b"", b"6"),
            (" ", "d/e", "no kind", b"", b"7"),
            ("txt", "D/E", "SPACES", b"", b"8"),
        ];
        let p = temp("wanted", &make(2, false, &all));
        let whole = read(&p, None).unwrap();
        let names: Vec<String> = whole.keys().map(str::to_string).collect();
        // each alone, in any case, and all together: what the whole list says of them, and nothing else
        for name in &names {
            for asked in [name.clone(), name.to_uppercase(), name.to_lowercase()] {
                let one = read(&p, Some(&[&asked, "d/nothing.txt", "nothing"])).unwrap();
                assert_eq!(one.keys().collect::<Vec<_>>(), [name.as_str()], "{asked}");
                assert_eq!(one.get(name), whole.get(name), "{asked}");
            }
        }
        let asked: Vec<&str> = names.iter().map(String::as_str).collect();
        let together = read(&p, Some(&asked)).unwrap();
        assert!(together.iter().eq(whole.iter()));
        assert!(read(&p, Some(&[])).unwrap().is_empty());
        std::fs::remove_file(p).unwrap();
    }

    #[test]
    fn one_entry_is_read_from_wherever_its_bytes_are() {
        let body = b"addontitle X".to_vec();
        let p = temp(
            "entry",
            &make(
                2,
                false,
                &[
                    ("txt", "d", "addoninfo", b"", b"in a folder"),
                    ("TXT", " ", "AddonInfo", b"add", &body[3..]),
                    ("txt", " ", "other", b"only the start", b""),
                ],
            ),
        );
        // `make` gives the sum of the part behind the preload; the file has the sum of the whole
        let mut bytes = std::fs::read(&p).unwrap();
        for (name, whole) in [("AddonInfo", &body[..]), ("other", &b"only the start"[..])] {
            let name = format!("{name}\0");
            let at = bytes
                .windows(name.len())
                .position(|w| w == name.as_bytes())
                .unwrap()
                + name.len();
            bytes[at..at + 4].copy_from_slice(&crc32fast::hash(whole).to_le_bytes());
        }
        std::fs::write(&p, &bytes).unwrap();
        assert_eq!(read_entry(&p, "addoninfo.txt", 64), Ok(Some(body.clone())));
        assert_eq!(
            read_entry(&p, "other.txt", 64),
            Ok(Some(b"only the start".to_vec()))
        );
        assert_eq!(read_entry(&p, "missing.txt", 64), Ok(None));
        assert_eq!(read_entry(&p, "addoninfo.txt", 5), Ok(None), "too long");
        assert_eq!(
            read_entry(&p, "addoninfo.txt", 12),
            Ok(Some(body.clone())),
            "just not too long"
        );
        let at = bytes.windows(9).position(|w| w == &body[3..]).unwrap();
        bytes[at] ^= 1;
        std::fs::write(&p, &bytes).unwrap();
        assert_eq!(read_entry(&p, "addoninfo.txt", 64), Ok(None), "wrong sum");
        bytes.truncate(at + 2);
        std::fs::write(&p, &bytes).unwrap();
        assert_eq!(read_entry(&p, "addoninfo.txt", 64), Ok(None), "cut off");
        std::fs::remove_file(p).unwrap();
    }

    #[test]
    fn an_entry_in_a_part_file_is_read_from_beside_it() {
        let dir = std::env::temp_dir().join(format!("dlpack-vpk-part-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let body = b"addontitle Parted";
        let mut bytes = make(2, false, &[("txt", " ", "addoninfo", b"", body)]);
        let at = bytes
            .windows(2)
            .position(|w| w == 0x7FFFu16.to_le_bytes())
            .unwrap();
        bytes[at..at + 2].copy_from_slice(&0u16.to_le_bytes());
        bytes[at + 2..at + 6].copy_from_slice(&3u32.to_le_bytes());
        std::fs::write(dir.join("pak09_dir.vpk"), bytes).unwrap();
        let dir_file = dir.join("pak09_dir.vpk");
        assert_eq!(read_entry(&dir_file, "addoninfo.txt", 64), Ok(None), "no part");
        std::fs::write(dir.join("pak09_000.vpk"), [b"...".as_slice(), body].concat()).unwrap();
        assert_eq!(
            read_entry(&dir_file, "addoninfo.txt", 64),
            Ok(Some(body.to_vec()))
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn filter_drops_adds_and_regroups() {
        let src = make(
            2,
            true,
            &[
                ("txt", "d", "keep", b"pre", b"aaaa"),
                ("vmat", "d", "gone", b"", b"bb"),
                ("txt", "d", "over", b"", b"cc"),
                ("txt", "d", "last", b"", b"dd"),
            ],
        );
        let add = make(1, false, &[("txt", "d", "OVER", b"", b"new")]);
        let f = filter_bytes(&src, "s", &["D/GONE.vmat".into()], Some((&add, "a"))).unwrap();
        assert_eq!(f.dropped, 2);
        let p = entries(&f.data, "out").unwrap();
        assert_eq!((p.version, p.md5_size), (2, 48));
        assert_eq!(
            p.items.iter().map(|e| e.name.as_str()).collect::<Vec<_>>(),
            ["d/keep.txt", "d/last.txt", "d/OVER.txt"]
        );
        assert_eq!(
            p.items.iter().map(|e| e.body.unwrap()).collect::<Vec<_>>(),
            [&b"aaaa"[..], b"dd", b"new"]
        );
        assert_eq!(&p.items[0].rec[18..], b"pre");
        let n = f.data.len();
        assert_eq!(&f.data[n - 16..], &Md5::digest(&f.data[..n - 16])[..]);
        // no MD5 block unless the source had one
        let plain = filter_bytes(&add, "a", &[], None).unwrap();
        assert_eq!(plain.data, add.to_vec());
    }

    /// A mod whose entries are all in the list itself: the file ends where the list ends.
    #[test]
    fn a_list_with_nothing_behind_it_is_not_cut_off() {
        let mut bytes = make(1, false, &[("txt", " ", "a", b"all of it", b"")]);
        let at = bytes.windows(2).position(|w| w == b"a\0").unwrap() + 2;
        bytes[at..at + 4].copy_from_slice(&crc32fast::hash(b"all of it").to_le_bytes());
        let p = temp("nothing-behind", &bytes);
        assert_eq!(read(&p, None).unwrap().keys().collect::<Vec<_>>(), ["a.txt"]);
        assert_eq!(read_entry(&p, "a.txt", 64), Ok(Some(b"all of it".to_vec())));
        // in a numbered part that is not there, but with no byte to fetch from it
        bytes[at + 6..at + 8].copy_from_slice(&5u16.to_le_bytes());
        std::fs::write(&p, &bytes).unwrap();
        assert_eq!(read_entry(&p, "a.txt", 64), Ok(Some(b"all of it".to_vec())));
        bytes.pop();
        std::fs::write(&p, &bytes).unwrap();
        assert!(read(&p, None).unwrap_err().ends_with("the file list is cut off"));
        assert!(
            read_entry(&p, "a.txt", 64)
                .unwrap_err()
                .ends_with("the file list is cut off")
        );
        // the list ends in the middle of the entry's own figures
        let mut short = make(1, false, &[("txt", " ", "a", b"all of it", b"")]);
        let inside = (at - 12 + 5) as u32;
        short[8..12].copy_from_slice(&inside.to_le_bytes());
        std::fs::write(&p, &short).unwrap();
        assert!(read(&p, None).unwrap_err().ends_with("the file list is cut off"));
        std::fs::remove_file(p).unwrap();
    }

    #[test]
    fn a_file_too_short_or_of_another_kind_is_not_a_vpk() {
        for other in [&b"x"[..], b"", b"nonsense that is longer than a header"] {
            let said = filter_bytes(other, "a", &[], None).map(|f| f.dropped);
            assert_eq!(said, Err("a is not a VPK file".to_string()), "{other:?}");
            assert!(!is_whole(other), "{other:?}");
            let p = temp("other-kind", other);
            assert!(
                read_entry(&p, "a.txt", 64)
                    .unwrap_err()
                    .ends_with("is not a VPK file"),
                "{other:?}"
            );
            std::fs::remove_file(p).unwrap();
        }
        // a file with a list and no data of its own is a whole mod; one that lost the end of its list is not
        let listed = make(1, false, &[("txt", " ", "a", b"all of it", b"")]);
        assert!(is_whole(&listed));
        assert!(!is_whole(&listed[..listed.len() - 1]));
        // a version 2 file without sums stays without them
        let bare = make(2, false, &[("txt", "d", "a", b"", b"data")]);
        assert_eq!(
            filter_bytes(&bare, "a", &[], None).unwrap().data.len(),
            bare.len()
        );
    }

    /// Is a mod with a wrong checksum still whole? Only if no whole block of its data came back as zeros: a mod that
    /// is called half is taken out of the game.
    #[test]
    fn only_zeros_where_the_data_should_be_make_a_file_with_a_wrong_sum_half_one() {
        let one = |len: usize| make(1, false, &[("vmat", "d", "a", b"", &vec![7u8; len])]);
        let data_from = one(0).len();
        // the data ends where the second block ends
        let ends_at_a_block = one(2 * BLOCK - data_from);
        assert_eq!(ends_at_a_block.len(), 2 * BLOCK);
        let wrong_sum = |mut bytes: Vec<u8>| {
            bytes[data_from] ^= 1;
            bytes
        };
        let zeros_behind = |mut bytes: Vec<u8>, many: usize| {
            bytes.resize(bytes.len() + many, 0);
            bytes
        };
        assert!(is_whole(&ends_at_a_block));
        assert!(
            is_whole(&wrong_sum(ends_at_a_block.clone())),
            "some tools write wrong sums"
        );
        assert!(
            is_whole(&zeros_behind(wrong_sum(ends_at_a_block.clone()), BLOCK)),
            "zeros behind the data"
        );
        let shorter = one(2 * BLOCK - data_from - 100);
        assert!(
            is_whole(&zeros_behind(wrong_sum(shorter), 100 + 2 * BLOCK)),
            "zeros further back"
        );

        // the second block never reached the disk
        let mut half = ends_at_a_block.clone();
        half[BLOCK..].fill(0);
        assert!(!is_whole(&half));
        // the last block of the data too, with more of the file behind it
        assert!(!is_whole(&zeros_behind(half, BLOCK)));
        // zeros that the list's sum agrees with are what the mod holds
        let empty_texture = make(1, false, &[("vmat", "d", "a", b"", &[0u8; 3 * BLOCK])]);
        assert!(is_whole(&empty_texture));
        // the bytes kept in the list count in the sum too
        let mut kept = make(1, false, &[("vmat", "d", "a", b"head", &[0u8; 3 * BLOCK])]);
        let names = b"vmat\0d\0a\0";
        let at = kept.windows(names.len()).position(|w| w == names).unwrap() + names.len();
        let whole = [&b"head"[..], &[0u8; 3 * BLOCK]].concat();
        kept[at..at + 4].copy_from_slice(&crc32fast::hash(&whole).to_le_bytes());
        assert!(is_whole(&kept));
    }

    /// Project Sol's colours: the new data goes to the end of the map's file and its entry points there.
    #[test]
    fn a_patched_map_holds_the_new_data_and_can_be_put_back() {
        let map = make(
            1,
            false,
            &[
                ("vmat", "m", "floor", b"", b"old floor"),
                ("vmat", "m", "wall", b"", b"old wall"),
            ],
        );
        let add = make(1, false, &[("vmat", "M", "Floor", b"", b"a new, longer floor")]);
        let p = temp("patch", &map);
        let changed = patch(&p, &add, "add").unwrap();
        let patched = std::fs::read(&p).unwrap();
        assert_eq!(patched.len(), map.len() + b"a new, longer floor".len());
        assert_eq!(
            read_entry(&p, "m/floor.vmat", 64),
            Ok(Some(b"a new, longer floor".to_vec()))
        );
        assert_eq!(read_entry(&p, "m/wall.vmat", 64), Ok(Some(b"old wall".to_vec())));
        assert_eq!(changed.len(), 1);
        let (at, old) = &changed[0];
        let at = *at as usize;
        assert_eq!(&map[at..at + 18], &old[..]);
        let mut back = patched[..map.len()].to_vec();
        back[at..at + 18].copy_from_slice(old);
        assert_eq!(back, map);
        // two files at once: each entry points at its own new data
        std::fs::write(&p, &map).unwrap();
        let both = make(
            1,
            false,
            &[
                ("vmat", "m", "floor", b"", b"floor two"),
                ("vmat", "m", "wall", b"", b"a wall of its own"),
            ],
        );
        assert_eq!(patch(&p, &both, "both").unwrap().len(), 2);
        assert_eq!(
            read_entry(&p, "m/floor.vmat", 64),
            Ok(Some(b"floor two".to_vec()))
        );
        assert_eq!(
            read_entry(&p, "m/wall.vmat", 64),
            Ok(Some(b"a wall of its own".to_vec()))
        );
        std::fs::remove_file(p).unwrap();
    }

    #[test]
    fn a_map_that_cannot_be_patched_is_left_as_it_was() {
        let floor = &[("vmat", "m", "floor", &b""[..], &b"old floor"[..])];
        let add = make(1, false, &[("vmat", "m", "floor", b"", b"new floor")]);
        let version_2 = make(2, false, floor);
        let in_the_list = make(1, false, &[("vmat", "m", "floor", b"old", b"floor")]);
        let mut in_a_part = make(1, false, floor);
        let at = in_a_part
            .windows(2)
            .position(|w| w == 0x7FFFu16.to_le_bytes())
            .unwrap();
        in_a_part[at..at + 2].copy_from_slice(&0u16.to_le_bytes());
        let mut cut = make(1, false, floor);
        cut.truncate(20);
        for (bytes, why) in [
            (version_2, "is not a version 1 VPK"),
            (in_the_list, "is not stored in the map file itself"),
            (in_a_part, "is not stored in the map file itself"),
            (cut, "VPK file list is cut off"),
            (b"nothing".to_vec(), "is not a VPK file"),
            (b"nothing that a game could read".to_vec(), "is not a VPK file"),
        ] {
            let p = temp("unpatched", &bytes);
            let said = patch(&p, &add, "add").unwrap_err();
            assert!(said.ends_with(why), "{said}");
            assert_eq!(std::fs::read(&p).unwrap(), bytes, "{why}");
            std::fs::remove_file(p).unwrap();
        }
    }

    /// Hands out what it is told to, one piece a read.
    struct Pieces(Vec<std::io::Result<&'static [u8]>>);

    impl Read for Pieces {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            if self.0.is_empty() {
                return Ok(0);
            }
            let piece = self.0.remove(0)?;
            let n = piece.len().min(buf.len());
            buf[..n].copy_from_slice(&piece[..n]);
            Ok(n)
        }
    }

    #[test]
    fn a_copy_tells_a_damaged_source_from_a_failing_disk() {
        use std::io::{Error, ErrorKind};
        let p = temp("copy", b"");
        let copy = |pieces: Vec<std::io::Result<&'static [u8]>>, count: u64| {
            copy_original(
                &mut Pieces(pieces),
                &p,
                count,
                &[(3, b"xy".to_vec())],
                &mut |_| {},
            )
        };
        // interrupted is asked again, the bytes to put back are put over the source's
        let sum = copy(
            vec![
                Ok(&b"AAAA"[..]),
                Err(Error::from(ErrorKind::Interrupted)),
                Ok(&b"BBBB"[..]),
            ],
            8,
        );
        assert_eq!(std::fs::read(&p).unwrap(), b"AAAxyBBB");
        let md5: String = Md5::digest(b"AAAxyBBB")
            .iter()
            .map(|b| format!("{b:02X}"))
            .collect();
        assert!(matches!(sum, Ok(ref s) if *s == md5));
        assert!(
            matches!(copy(vec![Ok(&b"AAAA"[..])], 8), Err(CopyError::Damaged(_))),
            "ends early"
        );
        // a source with more behind: only as many bytes as asked for are copied
        assert!(copy(vec![Ok(&b"AAAA"[..]), Ok(&b"BBBB"[..])], 6).is_ok());
        assert_eq!(std::fs::read(&p).unwrap(), b"AAAxyB");
        let unpacker = Error::new(ErrorKind::InvalidData, "bad block");
        assert!(matches!(copy(vec![Err(unpacker)], 8), Err(CopyError::Damaged(ref s)) if s == "bad block"));
        let disk = Error::from_raw_os_error(5);
        assert!(matches!(copy(vec![Err(disk)], 8), Err(CopyError::Other(_))));
        std::fs::remove_file(p).unwrap();
    }
}
