//! File operations that behave like the cmdlets the script uses, and the test-only failure hook.
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Another program holds the file (Windows' sharing and lock violations).
fn held(e: &io::Error) -> bool {
    cfg!(windows) && matches!(e.raw_os_error(), Some(32 | 33))
}

/// A message for a failed file operation, worded as the script's runtime words it where that is known.
pub fn explain(path: &Path, e: io::Error) -> String {
    if held(&e) {
        return format!(
            "The process cannot access the file '{}' because it is being used by another process.",
            path.display()
        );
    }
    // (.NET says the same when a folder is where a file should be written)
    if e.kind() == io::ErrorKind::PermissionDenied
        || (e.kind() == io::ErrorKind::IsADirectory && path.is_dir())
    {
        format!("Access to the path '{}' is denied.", path.display())
    } else {
        format!("{}: {e}", path.display())
    }
}

/// Called before every step that changes the disk. Does nothing unless the library is built for the tests.
pub fn step(_what: &str, _path: &Path) -> Result<(), String> {
    #[cfg(any(test, feature = "test-hooks"))]
    super::hooks::run(_what, _path)?;
    Ok(())
}

pub fn read_only(path: &Path) -> bool {
    fs::metadata(path).is_ok_and(|m| m.permissions().readonly())
}

pub fn set_read_only(path: &Path, on: bool) -> io::Result<()> {
    // (a step of its own: the program can end while a file's write protection is off)
    step(if on { "lock" } else { "unlock" }, path).map_err(io::Error::other)?;
    mark(path, on)
}

/// `set_read_only` without a step: for `settle`, which runs on several threads.
fn mark(path: &Path, on: bool) -> io::Result<()> {
    let mut p = fs::metadata(path)?.permissions();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        // only the owner's write bit, as .NET does
        let mode = p.mode();
        p.set_mode(if on { mode & !0o222 } else { mode | 0o200 });
    }
    #[cfg(not(unix))]
    p.set_readonly(on);
    fs::set_permissions(path, p)
}

/// The hidden or system attribute (Windows only).
#[allow(unused_variables)]
fn hidden(path: &Path) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        fs::metadata(path).is_ok_and(|m| m.file_attributes() & (2 | 4) != 0)
    }
    #[cfg(not(windows))]
    false
}

#[cfg(windows)]
fn unhide(path: &Path) {
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::fs::MetadataExt;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn SetFileAttributesW(name: *const u16, attributes: u32) -> i32;
    }
    if let Ok(m) = fs::metadata(path) {
        let name: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
        // SAFETY: `name` ends in NUL and lives for the whole call.
        unsafe { SetFileAttributesW(name.as_ptr(), m.file_attributes() & !(1 | 2)) };
    }
}

#[cfg(not(windows))]
fn unhide(_: &Path) {}

/// A second try on a file that refused a change, with its write protection and its hiding off. The protection is
/// back on when the change is refused once more.
fn unprotected<T>(path: &Path, change: impl FnOnce() -> io::Result<T>) -> io::Result<T> {
    // (asked first: taking the hiding off takes the write protection with it)
    let locked = read_only(path);
    unhide(path);
    let _ = set_read_only(path, false);
    change().inspect_err(|_| relock(path, locked))
}

/// The write protection back on a file it was taken off for a change that then did not go.
pub fn relock(path: &Path, locked: bool) {
    if locked {
        let _ = set_read_only(path, true);
    }
}

/// `Clear-ReadOnly` (L3808).
pub fn clear_read_only(path: &Path) -> Result<(), String> {
    if path.is_file() && read_only(path) {
        set_read_only(path, false).map_err(|e| explain(path, e))?;
    }
    Ok(())
}

/// `Remove-Item -LiteralPath $p -Force` on a file.
pub fn remove(path: &Path) -> Result<(), String> {
    step("remove", path)?;
    let locked = read_only(path);
    if locked {
        let _ = set_read_only(path, false);
    }
    fs::remove_file(path).map_err(|e| {
        // (a file that stays keeps its write protection)
        relock(path, locked);
        explain(path, e)
    })
}

/// `New-Item -ItemType Directory -Force` when the folder is not there.
pub fn make_dir(path: &Path) -> Result<(), String> {
    if path.is_dir() {
        return Ok(());
    }
    step("mkdir", path)?;
    fs::create_dir_all(path).map_err(|e| explain(path, e))
}

/// `Move-Item`: never onto something that is there.
pub fn move_item(from: &Path, to: &Path) -> Result<(), String> {
    step("move", from)?;
    if !from.exists() {
        return Err(format!(
            "Cannot find path '{}' because it does not exist.",
            from.display()
        ));
    }
    if to.exists() {
        return Err("Cannot create a file when that file already exists.".into());
    }
    // (Move-Item does not name the file that is held)
    fs::rename(from, to).map_err(|e| {
        if held(&e) {
            "The process cannot access the file because it is being used by another process.".into()
        } else {
            explain(from, e)
        }
    })
}

/// `Copy-Item -LiteralPath $from -Destination $to -Force`: the copy keeps the time and attributes of the source, a
/// read-only or hidden destination is written anyway, and a folder as destination takes the file into it.
pub fn copy(from: &Path, to: &Path) -> Result<(), String> {
    step("copy", to)?;
    let to: PathBuf = match from.file_name() {
        Some(name) if to.is_dir() => to.join(name),
        _ => to.to_path_buf(),
    };
    if !from.is_file() {
        return Err(format!(
            "Cannot find path '{}' because it does not exist.",
            from.display()
        ));
    }
    // the error names the file at fault: the source when it cannot even be opened
    let failed = |e: io::Error| match fs::File::open(from) {
        Err(source) => explain(from, source),
        Ok(_) => explain(&to, e),
    };
    match fs::copy(from, &to) {
        Ok(_) => {}
        Err(e) if e.kind() == io::ErrorKind::PermissionDenied && to.is_file() => {
            unprotected(&to, || fs::copy(from, &to)).map_err(failed)?;
        }
        Err(e) => return Err(failed(e)),
    }
    // Windows keeps the write protection by itself, Wine (players on Linux) does not.
    if read_only(from) && !read_only(&to) {
        set_read_only(&to, true).map_err(|e| explain(&to, e))?;
    }
    // Windows keeps the time by itself. (Keybind files are compared by time.)
    #[cfg(unix)]
    if let Ok(time) = fs::metadata(from).and_then(|m| m.modified()) {
        fs::File::open(&to)
            .and_then(|f| f.set_modified(time))
            .map_err(|e| explain(&to, e))?;
    }
    Ok(())
}

/// `Write-TextFile` (L236) once the text is bytes: a read-only flag is cleared for the write and put back.
pub fn write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        make_dir(dir)?;
    }
    step("write", path)?;
    let file = path.is_file();
    // .NET cannot overwrite a hidden or system file this way, so the script fails here too.
    if file && hidden(path) {
        return Err(format!("Access to the path '{}' is denied.", path.display()));
    }
    let locked = file && read_only(path);
    if locked {
        set_read_only(path, false).map_err(|e| explain(path, e))?;
    }
    let written = fs::write(path, bytes).map_err(|e| explain(path, e));
    // back on whether the write went or not: another program can hold the file
    if locked {
        set_read_only(path, true).map_err(|e| explain(path, e))?;
    }
    written
}

/// Onto the disk, not only into its memory, so that it is not lost with the power. (A file that another program looks
/// at right now is left to Windows.)
pub fn settle(path: &Path) -> Result<(), String> {
    let locked = read_only(path);
    if locked {
        mark(path, false).map_err(|e| explain(path, e))?;
    }
    let opened = fs::File::options().write(true).open(path);
    // back on at once: the open file may still be written to disk, and the flush, the slow part, runs protected
    if locked {
        mark(path, true).map_err(|e| explain(path, e))?;
    }
    match opened {
        Ok(f) => {
            #[cfg(test)]
            if let Some(look) = AT_FLUSH.get() {
                look(path);
            }
            f.sync_all().map_err(|e| explain(path, e))
        }
        Err(_) => Ok(()),
    }
}

#[cfg(test)]
thread_local! {
    /// Called right before a file is flushed to the disk, for the test of what holds then.
    pub(super) static AT_FLUSH: std::cell::Cell<Option<fn(&Path)>> = const { std::cell::Cell::new(None) };
}

/// `settle` for several files. They wait for the disk together, not one after the other.
pub fn settle_all<P: AsRef<Path> + Sync>(paths: &[P]) -> Result<(), String> {
    super::by_side(paths, |p| settle(p.as_ref()))
        .into_iter()
        .collect()
}

pub fn length(path: &Path) -> Result<u64, String> {
    fs::metadata(path).map(|m| m.len()).map_err(|e| explain(path, e))
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use std::os::windows::fs::OpenOptionsExt;

    #[test]
    fn a_file_another_program_holds_is_named_in_the_words_of_the_script() {
        let root = std::env::temp_dir().join(format!("dlp-held-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        let (a, b) = (root.join("a.txt"), root.join("b.txt"));
        fs::write(&a, "a").unwrap();
        fs::write(&b, "b").unwrap();
        let says = |p: &Path| {
            format!(
                "The process cannot access the file '{}' because it is being used by another process.",
                p.display()
            )
        };
        // others may read, not write
        let held = fs::OpenOptions::new().read(true).share_mode(1).open(&b).unwrap();
        assert_eq!(write(&b, b"x").unwrap_err(), says(&b));
        assert_eq!(copy(&a, &b).unwrap_err(), says(&b));
        // a move needs the others to share deleting; its message names no file, as Move-Item's
        assert_eq!(
            move_item(&b, &root.join("d.txt")).unwrap_err(),
            "The process cannot access the file because it is being used by another process."
        );
        drop(held);
        // others may not even read: the copy's error names the source, not where it was to go
        let held = fs::OpenOptions::new().read(true).share_mode(0).open(&a).unwrap();
        assert_eq!(copy(&a, &root.join("c.txt")).unwrap_err(), says(&a));
        drop(held);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_second_try_that_is_refused_leaves_the_write_protection_on() {
        let file = std::env::temp_dir().join(format!("dlp-again-{}", std::process::id()));
        fs::write(&file, "a").unwrap();
        set_read_only(&file, true).unwrap();
        let refused = unprotected(&file, || -> io::Result<()> {
            assert!(
                !read_only(&file),
                "the second try is made with the protection off"
            );
            Err(io::ErrorKind::PermissionDenied.into())
        });
        assert!(refused.is_err());
        assert!(read_only(&file), "after a refused second try");
        set_read_only(&file, false).unwrap();
        fs::remove_file(file).unwrap();
    }

    #[test]
    fn a_change_that_is_refused_leaves_the_write_protection_on() {
        let root = std::env::temp_dir().join(format!("dlp-held-on-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        let (a, b) = (root.join("a.txt"), root.join("b.txt"));
        fs::write(&a, "a").unwrap();
        fs::write(&b, "b").unwrap();
        set_read_only(&b, true).unwrap();
        // others may read, nothing else: the protection can still be taken off, the file cannot be changed
        let held = fs::OpenOptions::new().read(true).share_mode(1).open(&b).unwrap();
        assert!(write(&b, b"x").is_err());
        assert!(read_only(&b), "after a refused write");
        assert!(copy(&a, &b).is_err());
        assert!(read_only(&b), "after a refused copy");
        assert!(remove(&b).is_err());
        assert!(read_only(&b), "after a refused removal");
        drop(held);
        assert_eq!(fs::read(&b).unwrap(), b"b");
        set_read_only(&b, false).unwrap();
        fs::remove_dir_all(root).unwrap();
    }
}
