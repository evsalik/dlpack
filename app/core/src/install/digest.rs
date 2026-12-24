//! Hashes of files, read in pieces (the maps are large).
use super::fsops;
use sha2::Digest;
use std::io::Read;
use std::path::Path;

/// A file that cannot be read, in the words of Get-FileHash, which the script hashes with. Windows PowerShell 5.1
/// puts its own sentence before the reason; PowerShell 7 does not.
fn unreadable(path: &Path, e: std::io::Error) -> String {
    let why = fsops::explain(path, e);
    if super::powershell7() {
        why
    } else {
        format!("The file '{}' cannot be read: {why}", path.display())
    }
}

fn hash<D: Digest>(path: &Path) -> Result<Vec<u8>, String> {
    let mut f = std::fs::File::open(path).map_err(|e| unreadable(path, e))?;
    let mut h = D::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        match f.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => h.update(&buf[..n]),
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(e) => return Err(unreadable(path, e)),
        }
    }
    Ok(h.finalize().to_vec())
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02X}")).collect()
}

pub fn sha256_of(bytes: &[u8]) -> Vec<u8> {
    sha2::Sha256::digest(bytes).to_vec()
}

pub fn sha256(path: &Path) -> Result<Vec<u8>, String> {
    hash::<sha2::Sha256>(path)
}

/// `Get-FileMd5` (L2519): upper case.
pub fn md5(path: &Path) -> Result<String, String> {
    hash::<md5::Md5>(path).map(|h| hex(&h))
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use std::os::windows::fs::OpenOptionsExt;

    #[test]
    fn a_held_file_cannot_be_read_in_the_words_of_windows_powershell() {
        let file = std::env::temp_dir().join(format!("dlp-hash-{}.txt", std::process::id()));
        std::fs::write(&file, "a").unwrap();
        let held = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(&file)
            .unwrap();
        let says = format!(
            "The file '{0}' cannot be read: The process cannot access the file '{0}' because it is being used by another process.",
            file.display()
        );
        assert_eq!(sha256(&file).unwrap_err(), says);
        assert_eq!(super::super::backup::same_file(&file, &file).unwrap_err(), says);
        drop(held);
        std::fs::remove_file(file).unwrap();
    }
}
