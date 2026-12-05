use std::io::{Read, Write};
use std::path::Path;

use reqwest::header::RANGE;

use crate::error::{RelgetError, Result};
use crate::progress::{NoProgress, Progress};

/// Download `url` to `destination` with no progress reporting.
pub fn download(url: &str, destination: &Path) -> Result<u64> {
    download_with_progress(url, destination, None, &mut NoProgress)
}

/// Download `url` to `destination`, reporting progress in 64 KiB chunks.
///
/// Writes through a `.part` file and renames on success. `expected_total` is
/// used when the response does not provide a content length.
pub fn download_with_progress(
    url: &str,
    destination: &Path,
    expected_total: Option<u64>,
    progress: &mut dyn Progress,
) -> Result<u64> {
    let client = reqwest::blocking::Client::builder()
        .user_agent(format!("relget/{}", crate::VERSION))
        .timeout(std::time::Duration::from_secs(300))
        .build()
        .map_err(|error| RelgetError::Resolution(format!("cannot build HTTP client: {error}")))?;

    let mut response = client
        .get(url)
        .send()
        .map_err(|error| RelgetError::Resolution(format!("download failed: {error}")))?;

    if !response.status().is_success() {
        return Err(RelgetError::Resolution(format!(
            "download failed with HTTP {}",
            response.status()
        )));
    }

    let total = response.content_length().or(expected_total);

    if let Some(parent) = destination.parent() {
        std::fs::create_dir_all(parent)?;
    }

    let temporary = destination.with_extension("part");
    let result = (|| -> Result<u64> {
        let mut file = std::fs::File::create(&temporary)?;
        let mut downloaded = 0u64;
        let mut buffer = [0u8; 64 * 1024];

        loop {
            let read = response.read(&mut buffer).map_err(|error| {
                RelgetError::Resolution(format!("download read failed: {error}"))
            })?;
            if read == 0 {
                break;
            }
            file.write_all(&buffer[..read])?;
            downloaded += read as u64;
            progress.download(downloaded, total);
        }

        progress.download(downloaded, total);
        file.flush()?;
        drop(file);
        std::fs::rename(&temporary, destination)?;
        Ok(downloaded)
    })();

    if result.is_err() {
        let _ = std::fs::remove_file(&temporary);
    }

    result
}

/// Read at most `max_bytes` from the start of `url`.
///
/// Sends a `Range` request but does not depend on the server honoring it:
/// a `200` response is truncated locally to the same cap.
pub fn fetch_prefix(url: &str, max_bytes: usize) -> Result<Vec<u8>> {
    if max_bytes == 0 {
        return Err(RelgetError::Resolution(
            "prefix size must be greater than zero".into(),
        ));
    }

    let client = reqwest::blocking::Client::builder()
        .user_agent(format!("relget/{}", crate::VERSION))
        .timeout(std::time::Duration::from_secs(60))
        .build()
        .map_err(|error| RelgetError::Resolution(format!("cannot build HTTP client: {error}")))?;

    let response = client
        .get(url)
        .header(RANGE, format!("bytes=0-{}", max_bytes - 1))
        .send()
        .map_err(|error| RelgetError::Resolution(format!("prefix fetch failed: {error}")))?;

    if !response.status().is_success() {
        return Err(RelgetError::Resolution(format!(
            "prefix fetch failed with HTTP {}",
            response.status()
        )));
    }

    let mut buffer = Vec::with_capacity(max_bytes.min(64 * 1024));
    let mut limited = response.take(max_bytes as u64);
    limited
        .read_to_end(&mut buffer)
        .map_err(|error| RelgetError::Resolution(format!("cannot read prefix: {error}")))?;

    Ok(buffer)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::net::TcpListener;
    use std::sync::{Arc, Mutex};

    #[derive(Default)]
    struct Recorder {
        downloads: Vec<(u64, Option<u64>)>,
    }

    impl Progress for Recorder {
        fn download(&mut self, downloaded: u64, total: Option<u64>) {
            self.downloads.push((downloaded, total));
        }

        fn transaction_line(&mut self, _line: &str) {}
    }

    struct MockServer {
        url: String,
        request: Arc<Mutex<String>>,
    }

    impl MockServer {
        fn start(status: u16, body: &'static [u8]) -> Self {
            Self::start_with_length(status, body, true)
        }

        fn start_without_length(status: u16, body: &'static [u8]) -> Self {
            Self::start_with_length(status, body, false)
        }

        fn start_with_length(status: u16, body: &'static [u8], content_length: bool) -> Self {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let address = listener.local_addr().unwrap();
            let request = Arc::new(Mutex::new(String::new()));
            let recorded = Arc::clone(&request);

            std::thread::spawn(move || {
                let (mut stream, _) = listener.accept().unwrap();
                let mut buffer = [0u8; 4096];
                let read = stream.read(&mut buffer).unwrap();
                *recorded.lock().unwrap() = String::from_utf8_lossy(&buffer[..read]).into_owned();

                let reason = match status {
                    200 => "OK",
                    206 => "Partial Content",
                    500 => "Internal Server Error",
                    _ => "Error",
                };
                let mut head = format!("HTTP/1.1 {status} {reason}\r\n");
                if content_length {
                    head.push_str(&format!("Content-Length: {}\r\n", body.len()));
                }
                head.push_str("Connection: close\r\n\r\n");
                stream.write_all(head.as_bytes()).unwrap();
                stream.write_all(body).unwrap();
                stream.flush().unwrap();
            });

            Self {
                url: format!("http://{address}"),
                request,
            }
        }

        fn request(&self) -> String {
            self.request.lock().unwrap().clone()
        }
    }

    #[test]
    fn requests_a_range_and_caps_the_read() {
        let server = MockServer::start(200, b"0123456789");

        let bytes = fetch_prefix(&server.url, 4).unwrap();

        assert_eq!(bytes, b"0123");
        assert!(server
            .request()
            .to_ascii_lowercase()
            .contains("range: bytes=0-3"));
    }

    #[test]
    fn accepts_partial_content() {
        let server = MockServer::start(206, b"abcd");

        assert_eq!(fetch_prefix(&server.url, 8).unwrap(), b"abcd");
    }

    #[test]
    fn rejects_error_status() {
        let server = MockServer::start(500, b"boom");

        assert!(fetch_prefix(&server.url, 8).is_err());
    }

    #[test]
    fn rejects_zero_size() {
        assert!(fetch_prefix("http://127.0.0.1:1", 0).is_err());
    }

    #[test]
    fn download_reports_a_known_total_and_writes_the_file() {
        let temp = tempfile::tempdir().unwrap();
        let destination = temp.path().join("payload.rpm");
        let server = MockServer::start(200, b"0123456789");
        let mut progress = Recorder::default();

        let written =
            download_with_progress(&server.url, &destination, Some(10), &mut progress).unwrap();

        assert_eq!(written, 10);
        assert_eq!(std::fs::read(&destination).unwrap(), b"0123456789");
        assert!(progress
            .downloads
            .iter()
            .any(|(downloaded, total)| *downloaded == 10 && *total == Some(10)));
    }

    #[test]
    fn download_works_without_a_total() {
        let temp = tempfile::tempdir().unwrap();
        let destination = temp.path().join("payload.rpm");
        let server = MockServer::start_without_length(200, b"abcdef");
        let mut progress = Recorder::default();

        download_with_progress(&server.url, &destination, None, &mut progress).unwrap();

        assert!(progress.downloads.iter().all(|(_, total)| total.is_none()));
        assert!(progress
            .downloads
            .iter()
            .any(|(downloaded, _)| *downloaded == 6));
        assert_eq!(std::fs::read(&destination).unwrap(), b"abcdef");
    }
}
