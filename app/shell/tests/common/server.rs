//! A server on this PC that plays GitHub, and what is published on it.
use dlpack_core::download::HttpDownloader;
use dlpack_shell::update::{self, Redirect};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap};
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Serves `files` by path; anything else is a 404.
#[derive(Clone)]
pub struct Server {
    pub base: String,
    files: Arc<Mutex<HashMap<String, Vec<u8>>>>,
    /// Paths that are cut off half way, and how many more times.
    cuts: Arc<Mutex<HashMap<String, u32>>>,
    /// Paths that are answered with this status, and those that answer late.
    refused: Arc<Mutex<HashMap<String, &'static str>>>,
    late: Arc<Mutex<HashMap<String, Duration>>>,
    pub asked: Arc<Mutex<Vec<String>>>,
}

impl Server {
    pub fn new() -> Server {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let server = Server {
            base: format!("http://{}/", listener.local_addr().unwrap()),
            files: Arc::default(),
            cuts: Arc::default(),
            refused: Arc::default(),
            late: Arc::default(),
            asked: Arc::default(),
        };
        let at = server.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let at = at.clone();
                std::thread::spawn(move || at.answer(stream.unwrap()));
            }
        });
        server
    }

    fn answer(&self, mut s: std::net::TcpStream) {
        let lines: Vec<String> = BufReader::new(s.try_clone().unwrap())
            .lines()
            .map_while(Result::ok)
            .take_while(|l| !l.is_empty())
            .collect();
        let Some(path) = lines.first().and_then(|l| l.split(' ').nth(1)) else {
            return;
        };
        let path = path[1..].to_string();
        self.asked.lock().unwrap().push(path.clone());
        let body = self.files.lock().unwrap().get(&path).cloned();
        let wait = self.late.lock().unwrap().get(&path).copied();
        if let Some(wait) = wait {
            std::thread::sleep(wait);
        }
        let refused = self.refused.lock().unwrap().get(&path).copied();
        let (status, body) = match body {
            _ if refused.is_some() => (refused.unwrap(), Vec::new()),
            Some(b) => ("200 OK", b),
            None => ("404 Not Found", Vec::new()),
        };
        let head = format!(
            "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        );
        let cut = self.cuts.lock().unwrap().get_mut(&path).is_some_and(|n| {
            let left = *n > 0;
            *n = n.saturating_sub(1);
            left
        });
        let _ = s.write_all(head.as_bytes());
        let _ = s.write_all(&body[..if cut { body.len() / 2 } else { body.len() }]);
    }

    pub fn put(&self, path: &str, bytes: impl Into<Vec<u8>>) {
        self.files.lock().unwrap().insert(path.into(), bytes.into());
    }

    pub fn get(&self, path: &str) -> Option<Vec<u8>> {
        self.files.lock().unwrap().get(path).cloned()
    }

    pub fn remove(&self, path: &str) {
        self.files.lock().unwrap().remove(path);
    }

    /// `path` is answered with `status`, as the API does past its hourly limit.
    pub fn refuse(&self, path: &str, status: &'static str) {
        self.refused.lock().unwrap().insert(path.into(), status);
    }

    /// `path` is answered only after `wait`.
    pub fn delay(&self, path: &str, wait: Duration) {
        self.late.lock().unwrap().insert(path.into(), wait);
    }

    /// Answers for `path` are cut off half way, `times` times.
    pub fn cut(&self, path: &str, times: u32) {
        self.cuts.lock().unwrap().insert(path.into(), times);
    }

    /// The paths asked for since the last call.
    pub fn take_asked(&self) -> Vec<String> {
        std::mem::take(&mut self.asked.lock().unwrap())
    }

    pub fn net(&self) -> Redirect<HttpDownloader> {
        Redirect {
            inner: HttpDownloader,
            server: self.base.clone(),
        }
    }

    /// Publishes `bytes` as a release file and lists it in `list` under `key`.
    pub fn release(&self, list: &str, key: &str, version: &str, bytes: &[u8], extra: &str) {
        let tag = format!("v{version}/file-{version}.bin");
        self.put(&format!("releases/{tag}"), bytes);
        self.list(list, key, &entry(version, &tag, bytes.len(), &sha(bytes), extra));
    }

    pub fn list(&self, list: &str, key: &str, entry: &str) {
        let other = if key == "beta" { "stable" } else { "beta" };
        self.put(
            &format!("raw/{list}"),
            format!("{{\"schema\":1,\"{other}\":null,\"{key}\":{entry}}}"),
        );
    }

    /// Publishes a pack the way dlp-ship does: the files in a commit of their own (mod files gzipped, a big one
    /// with its head beside it) and mods.json naming it. The commit is made from the serial.
    pub fn publish(&self, files: &BTreeMap<String, Vec<u8>>, serial: u64, extra: &str) {
        self.put("raw/mods.json", self.publish_files(files, serial, extra));
    }

    /// The files of `publish`, and the list's text without putting it up.
    pub fn publish_files(&self, files: &BTreeMap<String, Vec<u8>>, serial: u64, extra: &str) -> String {
        let commit = commit(serial);
        let manifest: serde_json::Value = serde_json::from_slice(&files["manifest.json"]).unwrap();
        let version = manifest["version"]
            .as_str()
            .unwrap()
            .split(' ')
            .next()
            .unwrap()
            .to_string();
        let mut entries = Vec::new();
        for (path, bytes) in files {
            let url = format!("commit/{commit}/pack/{path}");
            let mut e = serde_json::json!({"path": path, "size": bytes.len(), "sha256": sha(bytes)});
            if path.ends_with(".vpk") {
                let gz = gzip(bytes);
                e["gz"] = serde_json::json!({"size": gz.len(), "sha256": sha(&gz)});
                self.put(&format!("{url}.gz"), gz);
                if bytes.len() > TREE_OVER {
                    let head = head_of(bytes);
                    let gz = gzip(head);
                    e["tree"] = serde_json::json!({"size": head.len(), "sha256": sha(head),
                        "gz": {"size": gz.len(), "sha256": sha(&gz)}});
                    self.put(&format!("{url}.tree.gz"), gz);
                }
            } else {
                self.put(&url, bytes.clone());
            }
            entries.push(e);
        }
        let entries = serde_json::to_string(&entries).unwrap();
        format!(
            "{{\"schema\":1,\"serial\":{serial},\"commit\":\"{commit}\",\"pack\":\"{version}\"{extra},\"files\":{entries}}}"
        )
    }

    /// Publishes pictures the way dlp-ship does: each in the commit made from the serial, and previews.json naming
    /// them in this order.
    pub fn publish_previews(&self, files: &[(&str, &[u8])], serial: u64) {
        self.put("raw/previews.json", self.publish_preview_files(files, serial));
    }

    /// The files of `publish_previews`, and the list's text without putting it up.
    pub fn publish_preview_files(&self, files: &[(&str, &[u8])], serial: u64) -> String {
        let commit = commit(serial);
        let mut entries = Vec::new();
        for (path, bytes) in files {
            self.put(&format!("commit/{commit}/previews/{path}"), *bytes);
            entries.push(
                serde_json::json!({"path": path, "size": bytes.len(), "sha256": sha(bytes),
                "build": 6956, "with": {"addons/pak05_dir.vpk": sha(b"the mod it was taken with")}}),
            );
        }
        serde_json::json!({"schema": 1, "serial": serial, "commit": commit, "files": entries}).to_string()
    }
}

/// Mod files larger than this have their head beside them.
pub const TREE_OVER: usize = 256 * 1024;

pub fn commit(serial: u64) -> String {
    format!("{serial:08x}{}", "c".repeat(32))
}

pub fn head_of(vpk: &[u8]) -> &[u8] {
    let u32_at = |i: usize| u32::from_le_bytes(vpk[i..i + 4].try_into().unwrap());
    let head = if u32_at(4) == 2 { 28 } else { 12 };
    &vpk[..head + u32_at(8) as usize]
}

pub fn gzip(bytes: &[u8]) -> Vec<u8> {
    let mut w = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    w.write_all(bytes).unwrap();
    w.finish().unwrap()
}

pub fn entry(version: &str, tag: &str, size: usize, sha256: &str, extra: &str) -> String {
    format!(
        "{{\"version\":\"{version}\",\"date\":\"2026-12-22\",\"file\":\"x\",\"url\":\"{}{tag}\",\"size\":{size},\"sha256\":\"{sha256}\"{extra}}}",
        update::RELEASE_BASE
    )
}

pub fn sha(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

pub fn temp(tag: &str) -> PathBuf {
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("dlp-test-{}-{n}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}
