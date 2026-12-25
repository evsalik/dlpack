//! Where the Project Sol release comes from. The install takes a `Downloader`, so tests need no network.
use std::error::Error;
use std::io::{self, Read};
use std::time::Duration;

pub struct Response<'a> {
    /// The server answered the range request with the rest of the file (status 206).
    pub partial: bool,
    pub body: Box<dyn Read + 'a>,
}

/// The server closed the connection before it had sent what it announced. Windows PowerShell 5.1 does not see that
/// as a failure: the script's read just ends, and it logs and reports no error. A connection that is reset, a time-out
/// and a refused request are errors there too.
pub fn ended_early(e: &io::Error) -> bool {
    let mut cause: Option<&(dyn Error + 'static)> = Some(e);
    while let Some(c) = cause {
        cause = match c.downcast_ref::<io::Error>() {
            Some(io) if io.kind() == io::ErrorKind::UnexpectedEof => return true,
            // (the source of an io::Error leaves out the error it wraps)
            Some(io) => io.get_ref().map(|inner| inner as &(dyn Error + 'static)),
            None => c.source(),
        };
    }
    false
}

pub trait Downloader {
    /// Asks for `url`; with `from` above 0, for the bytes from that position on. An error is a failed request,
    /// including an answer that is not a success.
    fn get(&self, url: &str, from: u64) -> Result<Response<'_>, String>;

    /// [`get`](Self::get) from the start, given up when the whole answer is not there within `time`.
    fn get_within(&self, url: &str, time: Duration) -> Result<Response<'_>, String> {
        let _ = time;
        self.get(url, 0)
    }

    /// The wait before the next try after a broken download.
    fn pause(&self, time: Duration) {
        std::thread::sleep(time);
    }
}

/// HTTPS with the system's proxy settings and certificate store. 30 s to connect, 60 s without data ends a try,
/// as in the script (L2301-2304).
#[cfg(feature = "http")]
pub struct HttpDownloader;

#[cfg(feature = "http")]
impl Downloader for HttpDownloader {
    fn get(&self, url: &str, from: u64) -> Result<Response<'_>, String> {
        self.ask(url, from, None)
    }

    fn get_within(&self, url: &str, time: Duration) -> Result<Response<'_>, String> {
        self.ask(url, 0, Some(time))
    }
}

#[cfg(feature = "http")]
impl HttpDownloader {
    fn ask(&self, url: &str, from: u64, time: Option<Duration>) -> Result<Response<'_>, String> {
        // the causes too: "error sending request" alone says nothing
        fn all(e: reqwest::Error) -> String {
            let mut text = e.to_string();
            let mut cause: Option<&dyn std::error::Error> = std::error::Error::source(&e);
            while let Some(c) = cause {
                text = format!("{text}: {c}");
                cause = c.source();
            }
            text
        }
        // one client for every request: the mods are many small files, and a kept connection saves a new TLS
        // handshake and another read of the certificate store for each
        static CLIENT: std::sync::OnceLock<reqwest::blocking::Client> = std::sync::OnceLock::new();
        let client = match CLIENT.get() {
            Some(client) => client,
            None => {
                let built = reqwest::blocking::Client::builder()
                    .user_agent("DeadlockPack-Installer")
                    // as the script's: HTTP/2 would report a cut download in another way
                    .http1_only()
                    .connect_timeout(Duration::from_secs(30))
                    .timeout(Duration::from_secs(60))
                    // not so long that a server has dropped an idle one meanwhile
                    .pool_idle_timeout(Duration::from_secs(15))
                    .build()
                    .map_err(all)?;
                CLIENT.get_or_init(|| built)
            }
        };
        let mut request = client.get(url);
        if let Some(kind) = accept(url) {
            request = request.header(reqwest::header::ACCEPT, kind);
        }
        if from > 0 {
            request = request.header(reqwest::header::RANGE, format!("bytes={from}-"));
        }
        if let Some(time) = time {
            request = request.timeout(time);
        }
        let response = request.send().map_err(all)?;
        let status = response.status();
        if !status.is_success() {
            return Err(format!(
                "The remote server returned an error: ({}) {}.",
                status.as_u16(),
                status.canonical_reason().unwrap_or("")
            ));
        }
        Ok(Response {
            partial: status.as_u16() == 206,
            body: Box::new(response),
        })
    }
}

/// What to ask an address for: GitHub's API answers with a file itself, not a description of it, when asked so.
#[cfg(feature = "http")]
fn accept(url: &str) -> Option<&'static str> {
    url.starts_with("https://api.github.com/")
        .then_some("application/vnd.github.raw+json")
}

#[cfg(all(test, feature = "http"))]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;

    #[test]
    fn only_github_s_api_is_asked_for_the_raw_file() {
        let api = "https://api.github.com/repos/evsalik/dlpack/contents/mods.json";
        assert_eq!(accept(api), Some("application/vnd.github.raw+json"));
        assert_eq!(
            accept("https://raw.githubusercontent.com/evsalik/dlpack/main/mods.json"),
            None
        );
    }

    #[test]
    fn asks_for_a_range_and_follows_a_redirect() {
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", server.local_addr().unwrap());
        let moved = base.clone();
        let thread = std::thread::spawn(move || {
            let mut seen = Vec::new();
            for _ in 0..3 {
                let (mut s, _) = server.accept().unwrap();
                let lines: Vec<String> = BufReader::new(s.try_clone().unwrap())
                    .lines()
                    .map(Result::unwrap)
                    .take_while(|l| !l.is_empty())
                    .collect();
                let path = lines[0].split(' ').nth(1).unwrap().to_string();
                let range = lines
                    .iter()
                    .find_map(|l| l.to_lowercase().strip_prefix("range: ").map(str::to_string));
                let answer = match path.as_str() {
                    "/a" => format!(
                        "HTTP/1.1 302 Found\r\nLocation: {moved}/b\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                    ),
                    "/b" => {
                        "HTTP/1.1 206 Partial Content\r\nContent-Length: 2\r\nConnection: close\r\n\r\nlo"
                            .to_string()
                    }
                    _ => {
                        "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_string()
                    }
                };
                s.write_all(answer.as_bytes()).unwrap();
                seen.push((path, range));
            }
            seen
        });
        let mut got = HttpDownloader.get(&format!("{base}/a"), 3).unwrap();
        let mut text = String::new();
        got.body.read_to_string(&mut text).unwrap();
        assert_eq!((got.partial, text.as_str()), (true, "lo"));
        drop(got);
        assert_eq!(
            HttpDownloader.get(&format!("{base}/c"), 0).err().unwrap(),
            "The remote server returned an error: (404) Not Found."
        );
        let range = Some("bytes=3-".to_string());
        assert_eq!(
            thread.join().unwrap(),
            [
                ("/a".to_string(), range.clone()),
                ("/b".to_string(), range),
                ("/c".to_string(), None)
            ]
        );
    }

    #[test]
    fn a_time_limit_covers_the_body_too() {
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/a", server.local_addr().unwrap());
        std::thread::spawn(move || {
            let (mut s, _) = server.accept().unwrap();
            let _ = BufReader::new(s.try_clone().unwrap())
                .lines()
                .map(Result::unwrap)
                .take_while(|l| !l.is_empty())
                .count();
            s.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 10\r\nConnection: close\r\n\r\nhalf")
                .unwrap();
            std::thread::sleep(std::time::Duration::from_secs(30));
        });
        let started = std::time::Instant::now();
        let mut got = HttpDownloader
            .get_within(&url, std::time::Duration::from_secs(1))
            .unwrap();
        assert!(got.body.read_to_end(&mut Vec::new()).is_err());
        assert!(started.elapsed() < std::time::Duration::from_secs(10));
    }

    #[test]
    fn knows_a_body_the_server_cut_short_from_other_failures() {
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/a", server.local_addr().unwrap());
        let thread = std::thread::spawn(move || {
            let (mut s, _) = server.accept().unwrap();
            let request = BufReader::new(s.try_clone().unwrap())
                .lines()
                .map(Result::unwrap)
                .take_while(|l| !l.is_empty())
                .count();
            s.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 10\r\nConnection: close\r\n\r\nhalf")
                .unwrap();
            s.shutdown(std::net::Shutdown::Write).unwrap();
            // until the other side closes, so that what was sent is not thrown away with a reset
            let _ = std::io::Read::read_to_end(&mut s, &mut Vec::new());
            request
        });
        let mut got = HttpDownloader.get(&url, 0).unwrap();
        let mut bytes = Vec::new();
        let error = got.body.read_to_end(&mut bytes).unwrap_err();
        assert_eq!(bytes, b"half");
        assert!(ended_early(&error), "{error:?}");
        drop(got);
        assert!(thread.join().unwrap() > 0);
        for kind in [
            io::ErrorKind::ConnectionReset,
            io::ErrorKind::TimedOut,
            io::ErrorKind::Other,
        ] {
            assert!(!ended_early(&io::Error::new(kind, "x")));
        }
        assert!(ended_early(&io::Error::other(io::Error::from(
            io::ErrorKind::UnexpectedEof
        ))));
    }
}
