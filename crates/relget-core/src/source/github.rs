use reqwest::blocking::Client;
use reqwest::header::{ACCEPT, AUTHORIZATION, IF_NONE_MATCH};
use reqwest::StatusCode;
use serde::Deserialize;

use crate::domain::{Asset, Release, SourceConfig};
use crate::error::{RelgetError, Result};

const DEFAULT_BASE_URL: &str = "https://api.github.com";
const API_VERSION: &str = "2022-11-28";
const PER_PAGE: u32 = 30;

/// Result of one upstream fetch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FetchedReleases {
    pub releases: Vec<Release>,
    pub etag: Option<String>,
    /// True when the server answered `304 Not Modified`.
    pub not_modified: bool,
}

/// Client for the GitHub releases REST API.
pub struct GitHubClient {
    http: Client,
    token: Option<String>,
    base_url: String,
}

impl GitHubClient {
    pub fn new(token: Option<String>) -> Result<Self> {
        Self::with_base_url(DEFAULT_BASE_URL, token)
    }

    /// Build a client from the environment.
    ///
    /// `GITHUB_TOKEN` is optional. `RELGET_GITHUB_API` overrides the API root
    /// (used by tests); it defaults to `https://api.github.com`.
    pub fn from_env() -> Result<Self> {
        let token = std::env::var("GITHUB_TOKEN")
            .ok()
            .map(|value| value.trim().to_owned())
            .filter(|value| !value.is_empty());
        let base_url =
            std::env::var("RELGET_GITHUB_API").unwrap_or_else(|_| DEFAULT_BASE_URL.to_owned());
        Self::with_base_url(&base_url, token)
    }

    /// Build a client pointed at a custom API root (used by tests).
    pub fn with_base_url(base_url: &str, token: Option<String>) -> Result<Self> {
        let http = Client::builder()
            .user_agent(format!("relget/{}", crate::VERSION))
            .timeout(std::time::Duration::from_secs(30))
            .build()
            .map_err(|error| {
                RelgetError::Resolution(format!("cannot build HTTP client: {error}"))
            })?;

        Ok(Self {
            http,
            token,
            base_url: base_url.trim_end_matches('/').to_owned(),
        })
    }

    /// Fetch the first page of releases, optionally conditioned on `etag`.
    pub fn fetch_releases(
        &self,
        source: &SourceConfig,
        etag: Option<&str>,
    ) -> Result<FetchedReleases> {
        let (owner, repo) = match source {
            SourceConfig::GitHub { owner, repo } => (owner, repo),
        };

        let url = format!(
            "{}/repos/{owner}/{repo}/releases?per_page={PER_PAGE}",
            self.base_url
        );

        let mut request = self
            .http
            .get(&url)
            .header(ACCEPT, "application/vnd.github+json")
            .header("X-GitHub-Api-Version", API_VERSION);

        if let Some(token) = &self.token {
            request = request.header(AUTHORIZATION, format!("Bearer {token}"));
        }
        if let Some(etag) = etag {
            request = request.header(IF_NONE_MATCH, etag);
        }

        let response = request
            .send()
            .map_err(|error| RelgetError::Resolution(format!("GitHub request failed: {error}")))?;

        let status = response.status();
        if status == StatusCode::NOT_MODIFIED {
            return Ok(FetchedReleases {
                releases: Vec::new(),
                etag: etag.map(str::to_owned),
                not_modified: true,
            });
        }

        let response_etag = header_string(&response, "etag");
        let remaining = header_string(&response, "x-ratelimit-remaining")
            .and_then(|value| value.parse::<u64>().ok());
        let body = response.text().map_err(|error| {
            RelgetError::Resolution(format!("cannot read GitHub response: {error}"))
        })?;

        if matches!(
            status,
            StatusCode::FORBIDDEN | StatusCode::TOO_MANY_REQUESTS
        ) && (remaining == Some(0) || body.to_ascii_lowercase().contains("rate limit"))
        {
            return Err(RelgetError::RateLimited(
                "GitHub rejected the request; set GITHUB_TOKEN or wait before retrying".into(),
            ));
        }

        if !status.is_success() {
            return Err(RelgetError::Resolution(format!(
                "GitHub returned HTTP {status} for {owner}/{repo}: {}",
                first_line(&body)
            )));
        }

        Ok(FetchedReleases {
            releases: parse_releases(&body)?,
            etag: response_etag,
            not_modified: false,
        })
    }
}

/// Parse a GitHub repository reference (`owner/repo`, `github:owner/repo`,
/// or a github.com URL).
pub fn parse_repo_ref(input: &str) -> Result<SourceConfig> {
    let input = input.trim();
    if input.is_empty() {
        return Err(RelgetError::Usage("empty source".into()));
    }

    let input = input.strip_prefix("github:").unwrap_or(input);
    let input = input
        .strip_prefix("https://github.com/")
        .or_else(|| input.strip_prefix("http://github.com/"))
        .unwrap_or(input);
    let input = input.trim_end_matches('/');

    let mut parts = input.split('/');
    let owner = parts.next().unwrap_or("");
    let repo = parts.next().unwrap_or("");

    if owner.trim().is_empty() || repo.trim().is_empty() {
        return Err(RelgetError::Usage(format!(
            "expected a GitHub repository as `owner/repo`, got `{input}`"
        )));
    }
    if owner.chars().any(char::is_whitespace) || repo.chars().any(char::is_whitespace) {
        return Err(RelgetError::Usage(format!(
            "GitHub owner/repository must not contain whitespace: `{input}`"
        )));
    }

    let repo = repo.trim_end_matches(".git");
    Ok(SourceConfig::github(owner.trim(), repo))
}

/// Parse and normalize a GitHub releases JSON body. Drafts are dropped.
pub fn parse_releases(body: &str) -> Result<Vec<Release>> {
    let raw: Vec<GhRelease> = serde_json::from_str(body)?;
    Ok(raw
        .into_iter()
        .filter(|release| !release.draft)
        .map(Release::from)
        .collect())
}

/// In-memory cache for one repository's releases.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReleaseCache {
    pub releases: Vec<Release>,
    pub etag: Option<String>,
}

impl ReleaseCache {
    /// Refresh the cache. Returns `true` when a new payload replaced the cache.
    pub fn refresh(&mut self, client: &GitHubClient, source: &SourceConfig) -> Result<bool> {
        let fetched = client.fetch_releases(source, self.etag.as_deref())?;
        if fetched.not_modified {
            return Ok(false);
        }

        self.releases = fetched.releases;
        self.etag = fetched.etag;
        Ok(true)
    }
}

fn header_string(response: &reqwest::blocking::Response, name: &str) -> Option<String> {
    response
        .headers()
        .get(name)
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned)
}

fn first_line(body: &str) -> &str {
    body.lines().next().unwrap_or("").trim()
}

#[derive(Debug, Deserialize)]
struct GhRelease {
    tag_name: String,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    published_at: Option<String>,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<GhAsset>,
}

#[derive(Debug, Deserialize)]
struct GhAsset {
    name: String,
    browser_download_url: String,
    #[serde(default)]
    size: u64,
    #[serde(default)]
    digest: Option<String>,
}

impl From<GhRelease> for Release {
    fn from(raw: GhRelease) -> Self {
        Self {
            tag: raw.tag_name,
            name: raw.name,
            published_at: raw.published_at,
            draft: raw.draft,
            prerelease: raw.prerelease,
            assets: raw
                .assets
                .into_iter()
                .map(|asset| Asset {
                    name: asset.name,
                    url: asset.browser_download_url,
                    size: asset.size,
                    digest: asset.digest,
                })
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE: &str = include_str!("../../tests/fixtures/github_releases.json");

    fn source() -> SourceConfig {
        SourceConfig::github("owner", "repo")
    }

    #[test]
    fn parses_github_repository_references() {
        for input in [
            "owner/repo",
            "github:owner/repo",
            "https://github.com/owner/repo",
            "https://github.com/owner/repo.git",
            "https://github.com/owner/repo/",
        ] {
            assert_eq!(
                parse_repo_ref(input).unwrap(),
                SourceConfig::github("owner", "repo"),
                "{input}"
            );
        }
    }

    #[test]
    fn rejects_malformed_github_references() {
        assert!(parse_repo_ref("").is_err());
        assert!(parse_repo_ref("owner").is_err());
        assert!(parse_repo_ref("owner /repo").is_err());
    }

    #[test]
    fn normalizes_releases_and_drops_drafts() {
        let releases = parse_releases(FIXTURE).unwrap();

        assert_eq!(releases.len(), 2);
        assert_eq!(releases[0].tag, "v2.1.0");
        assert!(!releases[0].prerelease);
        assert_eq!(
            releases[0].published_at.as_deref(),
            Some("2026-03-01T10:00:00Z")
        );
        assert_eq!(releases[0].assets.len(), 2);
        assert_eq!(releases[0].assets[0].size, 222);
        assert_eq!(releases[0].assets[0].digest.as_deref(), Some("sha256:aaa"));
        assert_eq!(releases[0].assets[1].digest, None);

        assert_eq!(releases[1].tag, "v2.2.0-rc1");
        assert!(releases[1].prerelease);
    }

    #[test]
    fn fetches_with_token_and_etag_headers() {
        let server =
            MockServer::start(vec![MockResponse::ok(FIXTURE).with_header("etag", "\"v1\"")]);
        let client = GitHubClient::with_base_url(server.url(), Some("secret".into())).unwrap();

        let fetched = client.fetch_releases(&source(), None).unwrap();

        assert!(!fetched.not_modified);
        assert_eq!(fetched.etag.as_deref(), Some("\"v1\""));
        assert_eq!(fetched.releases.len(), 2);

        let request = server.requests()[0].to_ascii_lowercase();
        assert!(request.contains("get /repos/owner/repo/releases?per_page=30"));
        assert!(request.contains("authorization: bearer secret"));
        assert!(request.contains("user-agent: relget/"));
    }

    #[test]
    fn reuses_cache_on_not_modified() {
        let server = MockServer::start(vec![
            MockResponse::ok(FIXTURE).with_header("etag", "\"abc\""),
            MockResponse::not_modified(),
        ]);
        let client = GitHubClient::with_base_url(server.url(), None).unwrap();
        let mut cache = ReleaseCache::default();

        assert!(cache.refresh(&client, &source()).unwrap());
        let cached_releases = cache.releases.clone();
        let cached_etag = cache.etag.clone();

        assert!(!cache.refresh(&client, &source()).unwrap());
        assert_eq!(cache.releases, cached_releases);
        assert_eq!(cache.etag, cached_etag);

        let requests = server.requests();
        assert!(requests[1]
            .to_ascii_lowercase()
            .contains("if-none-match: \"abc\""));
    }

    #[test]
    fn rate_limit_error_preserves_the_cache() {
        let server = MockServer::start(vec![MockResponse::status(
            403,
            r#"{"message":"API rate limit exceeded"}"#,
        )
        .with_header("x-ratelimit-remaining", "0")]);
        let client = GitHubClient::with_base_url(server.url(), None).unwrap();
        let mut cache = ReleaseCache {
            releases: parse_releases(FIXTURE).unwrap(),
            etag: Some("\"abc\"".into()),
        };
        let before = cache.clone();

        let error = cache.refresh(&client, &source()).unwrap_err();

        assert!(matches!(error, RelgetError::RateLimited(_)));
        assert_eq!(cache, before);
    }

    #[test]
    fn connection_failure_is_a_resolution_error() {
        let client = GitHubClient::with_base_url("http://127.0.0.1:1", None).unwrap();

        let error = client.fetch_releases(&source(), None).unwrap_err();

        assert!(matches!(error, RelgetError::Resolution(_)));
    }

    #[test]
    fn network_failure_preserves_the_cache() {
        let client = GitHubClient::with_base_url("http://127.0.0.1:1", None).unwrap();
        let mut cache = ReleaseCache {
            releases: parse_releases(FIXTURE).unwrap(),
            etag: Some("\"abc\"".into()),
        };
        let before = cache.clone();

        assert!(cache.refresh(&client, &source()).is_err());
        assert_eq!(cache, before);
    }

    #[test]
    fn reports_other_http_failures_as_resolution_errors() {
        let server = MockServer::start(vec![MockResponse::status(404, "not found")]);
        let client = GitHubClient::with_base_url(server.url(), None).unwrap();

        let error = client.fetch_releases(&source(), None).unwrap_err();

        assert!(matches!(error, RelgetError::Resolution(_)));
    }

    // -- minimal local HTTP server used by the tests above -----------------

    struct MockResponse {
        status: u16,
        headers: Vec<(&'static str, String)>,
        body: String,
    }

    impl MockResponse {
        fn ok(body: &str) -> Self {
            Self {
                status: 200,
                headers: vec![("content-type", "application/json".into())],
                body: body.to_owned(),
            }
        }

        fn not_modified() -> Self {
            Self {
                status: 304,
                headers: Vec::new(),
                body: String::new(),
            }
        }

        fn status(status: u16, body: &str) -> Self {
            Self {
                status,
                headers: vec![("content-type", "application/json".into())],
                body: body.to_owned(),
            }
        }

        fn with_header(mut self, name: &'static str, value: &str) -> Self {
            self.headers.push((name, value.to_owned()));
            self
        }
    }

    struct MockServer {
        url: String,
        requests: std::sync::Arc<std::sync::Mutex<Vec<String>>>,
    }

    impl MockServer {
        fn start(responses: Vec<MockResponse>) -> Self {
            use std::io::{Read, Write};
            use std::net::TcpListener;

            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let address = listener.local_addr().unwrap();
            let requests = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
            let recorded = std::sync::Arc::clone(&requests);

            std::thread::spawn(move || {
                for response in responses {
                    let (mut stream, _) = listener.accept().unwrap();
                    let mut buffer = [0u8; 8192];
                    let read = stream.read(&mut buffer).unwrap();
                    recorded
                        .lock()
                        .unwrap()
                        .push(String::from_utf8_lossy(&buffer[..read]).into_owned());

                    let reason = match response.status {
                        200 => "OK",
                        304 => "Not Modified",
                        403 => "Forbidden",
                        404 => "Not Found",
                        _ => "Error",
                    };
                    let mut head = format!("HTTP/1.1 {} {reason}\r\n", response.status);
                    for (name, value) in &response.headers {
                        head.push_str(&format!("{name}: {value}\r\n"));
                    }
                    head.push_str(&format!(
                        "Content-Length: {}\r\nConnection: close\r\n\r\n",
                        response.body.len()
                    ));
                    stream.write_all(head.as_bytes()).unwrap();
                    stream.write_all(response.body.as_bytes()).unwrap();
                    stream.flush().unwrap();
                }
            });

            Self {
                url: format!("http://{address}"),
                requests,
            }
        }

        fn url(&self) -> &str {
            &self.url
        }

        fn requests(&self) -> Vec<String> {
            self.requests.lock().unwrap().clone()
        }
    }
}
