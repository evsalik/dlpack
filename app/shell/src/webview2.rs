//! Whether the loader can find the WebView2 runtime. It looks where this looks. When it finds nothing there, it goes on
//! to search among Windows packages, and that search has crashed a PC whose runtime was broken: so the window asks
//! here first and leaves the loader alone when the answer is no.

use std::path::Path;

/// `registered`: what Windows lists as the runtime's folder, for all users and for this one.
pub fn usable(registered: impl IntoIterator<Item = Option<String>>) -> bool {
    registered.into_iter().flatten().any(|folder| {
        !folder.is_empty()
            && Path::new(&folder)
                .join("EBWebView/x64/EmbeddedBrowserWebView.dll")
                .is_file()
    })
}

#[cfg(test)]
mod tests {
    use super::usable;

    fn folder(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("dlp-webview2-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn listed(dir: &std::path::Path) -> Option<String> {
        Some(dir.to_str().unwrap().to_owned())
    }

    fn whole(name: &str) -> std::path::PathBuf {
        let dir = folder(name);
        std::fs::create_dir_all(dir.join("EBWebView/x64")).unwrap();
        std::fs::write(dir.join("EBWebView/x64/EmbeddedBrowserWebView.dll"), b"x").unwrap();
        dir
    }

    #[test]
    fn listed_and_there() {
        let dir = whole("there");
        assert!(usable([listed(&dir), None]));
        assert!(usable([None, listed(&dir)]));
    }

    #[test]
    fn listed_as_installed_files_gone() {
        let empty = folder("empty");
        assert!(!usable([listed(&empty), None]));
        assert!(!usable([listed(&empty.join("never-made")), Some(String::new())]));
        // one broken entry does not hide a good one
        assert!(usable([listed(&empty), listed(&whole("second"))]));
    }

    #[test]
    fn not_listed() {
        assert!(!usable([None, None]));
    }
}
