use std::io::{Read, Write};
use std::net::TcpListener;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use relget_core::domain::{SelectionPolicy, SourceConfig, TrackedApp};
use relget_core::state::State;

struct TestEnv {
    directory: tempfile::TempDir,
}

impl TestEnv {
    fn new() -> Self {
        Self {
            directory: tempfile::tempdir().unwrap(),
        }
    }

    fn command(&self) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_relget"));
        command
            .env("XDG_DATA_HOME", self.directory.path().join("data"))
            .env("XDG_CONFIG_HOME", self.directory.path().join("config"))
            .env("XDG_CACHE_HOME", self.directory.path().join("cache"))
            .env_remove("GITHUB_TOKEN")
            .env_remove("RELGET_DNF5")
            .env_remove("RELGET_DNF5_ESCALATE");
        command
    }

    fn database(&self) -> PathBuf {
        self.directory
            .path()
            .join("data")
            .join("relget")
            .join("relget.db")
    }
}

fn run(command: &mut Command) -> Output {
    command.output().expect("relget should run")
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).trim().to_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).trim().to_owned()
}

fn supported_host() -> bool {
    let os_release = std::fs::read_to_string("/etc/os-release").unwrap_or_default();
    let is_fedora = os_release.lines().any(|line| {
        line.trim() == "ID=fedora" || line.trim().starts_with("ID_LIKE=") && line.contains("fedora")
    });
    let has_tools = ["dnf5", "rpm"].iter().all(|tool| {
        Command::new(tool)
            .arg("--version")
            .output()
            .map(|output| output.status.success())
            .unwrap_or(false)
    });

    is_fedora && has_tools && !std::path::Path::new("/run/ostree-booted").exists()
}

fn host_arch() -> String {
    let machine = String::from_utf8(
        Command::new("uname")
            .arg("-m")
            .output()
            .expect("uname")
            .stdout,
    )
    .expect("utf8");
    match machine.trim() {
        "amd64" => "x86_64".into(),
        "arm64" => "aarch64".into(),
        other => other.into(),
    }
}

fn tagged_release_fixture(tag: &str, base_url: &str) -> String {
    let arch = host_arch();
    let version = tag.strip_prefix('v').unwrap_or(tag);
    format!(
        r#"{{
    "tag_name": "{tag}",
    "name": "{version}",
    "published_at": "2026-05-01T00:00:00Z",
    "draft": false,
    "prerelease": false,
    "assets": [
      {{
        "name": "tool-{version}-1.{arch}.rpm",
        "browser_download_url": "{base_url}/tool-{version}-1.{arch}.rpm",
        "size": 123456,
        "digest": "sha256:deadbeef"
      }}
    ]
}}"#,
        tag = tag,
        version = version,
        arch = arch,
        base_url = base_url
    )
}

fn releases_fixture(tag: &str, base_url: &str) -> String {
    let arch = host_arch();
    let version = tag.strip_prefix('v').unwrap_or(tag);
    format!(
        r#"[
  {{
    "tag_name": "{tag}",
    "name": "{version}",
    "published_at": "2026-05-01T00:00:00Z",
    "draft": false,
    "prerelease": false,
    "assets": [
      {{
        "name": "tool-{version}-1.{arch}.rpm",
        "browser_download_url": "{base_url}/tool-{version}-1.{arch}.rpm",
        "size": 123456,
        "digest": "sha256:deadbeef"
      }},
      {{
        "name": "tool-{version}-1.aarch64.rpm",
        "browser_download_url": "{base_url}/tool-{version}-1.aarch64.rpm",
        "size": 123457
      }}
    ]
  }},
  {{
    "tag_name": "v0.9.0-rc1",
    "name": "0.9.0-rc1",
    "published_at": "2026-04-01T00:00:00Z",
    "draft": false,
    "prerelease": true,
    "assets": []
  }}
]"#,
        tag = tag,
        version = version,
        arch = arch,
        base_url = base_url
    )
}

fn seed_installed_app(env: &TestEnv, id: &str, package: &str) {
    let mut state = State::open(env.database()).expect("open db");
    state
        .insert_app(&TrackedApp {
            id: id.into(),
            source: SourceConfig::github("owner", "repo"),
            policy: SelectionPolicy::default(),
            package_name: Some(package.into()),
            installed_evr: Some("0.1.0-1".into()),
            upstream_version: None,
            candidate_evr: None,
            last_checked_at: None,
            etag: None,
        })
        .expect("seed app");
}

fn seed_app_without_package(env: &TestEnv, id: &str) {
    let mut state = State::open(env.database()).expect("open db");
    state
        .insert_app(&TrackedApp {
            id: id.into(),
            source: SourceConfig::github("owner", "repo"),
            policy: SelectionPolicy::default(),
            package_name: None,
            installed_evr: None,
            upstream_version: None,
            candidate_evr: None,
            last_checked_at: None,
            etag: None,
        })
        .expect("seed app");
}

#[test]
fn tagged_apps_are_independent_and_untrackable() {
    if !supported_host() {
        eprintln!("skipping: not a supported Fedora host");
        return;
    }

    let env = TestEnv::new();

    let output = run(env.command().args(["add", "github:owner/repo#auth-v4"]));
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(stdout(&output).contains("github:owner/repo#auth-v4"));

    let output = run(env.command().args(["add", "github:owner/repo#photos-v1"]));
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(stdout(&output).contains("github:owner/repo#photos-v1"));

    let output = run(env
        .command()
        .args(["add", "owner/repo", "--tag", "photos-v2"]));
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(stdout(&output).contains("github:owner/repo#photos-v2"));

    let output = run(env.command().args(["add", "owner/repo#auth-v4*"]));
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(stdout(&output).contains("github:owner/repo#auth-v4*"));

    let output = run(env.command().args(["add", "github:owner/repo#auth-v4"]));
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).contains("already tracked"));

    let output = run(env.command().args(["list"]));
    assert!(output.status.success(), "{}", stderr(&output));
    let text = stdout(&output);
    assert!(text.contains("owner/repo#auth-v4"), "{text}");
    assert!(text.contains("owner/repo#photos-v1"), "{text}");
    assert!(text.contains("owner/repo#photos-v2"), "{text}");
    assert!(text.contains("owner/repo#auth-v4*"), "{text}");

    let output = run(env.command().args(["untrack", "github:owner/repo#auth-v4"]));
    assert!(output.status.success(), "{}", stderr(&output));

    let output = run(env.command().args(["list"]));
    let text = stdout(&output);
    assert!(
        !text
            .lines()
            .any(|line| line.split_whitespace().next() == Some("owner/repo#auth-v4")),
        "{text}"
    );
    assert!(text.contains("owner/repo#photos-v1"), "{text}");
}

#[test]
fn resolves_an_exact_release_tag() {
    if !supported_host() {
        eprintln!("skipping: not a supported Fedora host");
        return;
    }

    let env = TestEnv::new();
    let server =
        MockServer::start_with(|url| vec![Response::ok(tagged_release_fixture("auth-v4", url))]);

    let output = run(env.command().args(["add", "github:owner/repo#auth-v4"]));
    assert!(output.status.success(), "{}", stderr(&output));

    let output = run(env.command().env("RELGET_GITHUB_API", &server.url).args([
        "resolve",
        "github:owner/repo#auth-v4",
        "--json",
    ]));
    assert!(output.status.success(), "{}", stderr(&output));

    let value: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(value["release"]["tag"], "auth-v4");
    assert_eq!(value["app"], "github:owner/repo#auth-v4");
    let asset = value["asset"]["name"].as_str().unwrap();
    assert!(asset.starts_with("tool-auth-v4-1."), "{asset}");
}

#[test]
fn resolves_a_tag_prefix() {
    if !supported_host() {
        eprintln!("skipping: not a supported Fedora host");
        return;
    }

    let env = TestEnv::new();
    let server = MockServer::start_with(|url| vec![Response::ok(releases_fixture("v9.0.0", url))]);

    let output = run(env.command().args(["add", "github:owner/repo#v9*"]));
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(stdout(&output).contains("github:owner/repo#v9*"));

    let output = run(env.command().env("RELGET_GITHUB_API", &server.url).args([
        "resolve",
        "github:owner/repo#v9*",
        "--json",
    ]));
    assert!(output.status.success(), "{}", stderr(&output));

    let value: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(value["release"]["tag"], "v9.0.0");
    assert_eq!(value["app"], "github:owner/repo#v9*");
}

#[test]
fn add_list_and_untrack_round_trip() {
    if !supported_host() {
        eprintln!("skipping: not a supported Fedora host");
        return;
    }

    let env = TestEnv::new();

    let output = run(env.command().args(["add", "github:owner/repo"]));
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(stdout(&output).contains("tracked"));
    assert!(stdout(&output).contains("github:owner/repo"));

    let output = run(env.command().args(["add", "owner/repo"]));
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).contains("already tracked"));

    let output = run(env.command().args(["add", "owner"]));
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).contains("expected a GitHub repository"));

    let output = run(env.command().args(["list", "--json"]));
    assert!(output.status.success(), "{}", stderr(&output));
    let apps: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(apps.as_array().unwrap().len(), 1);
    assert_eq!(apps[0]["id"], "github:owner/repo");
    assert_eq!(apps[0]["status"], "unknown");

    let output = run(env.command().args(["untrack", "owner/repo"]));
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(stdout(&output).contains("untracked"));

    let output = run(env.command().args(["list", "--json"]));
    let apps: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert!(apps.as_array().unwrap().is_empty());
}

#[test]
fn refuses_non_fedora_before_creating_state() {
    let env = TestEnv::new();
    let os_release = env.directory.path().join("os-release");
    std::fs::write(&os_release, "ID=ubuntu\n").unwrap();

    let output = run(env
        .command()
        .env("RELGET_OS_RELEASE", &os_release)
        .args(["add", "github:owner/repo"]));

    assert_eq!(output.status.code(), Some(3));
    assert!(stderr(&output).contains("not Fedora"));
    assert!(!env.database().exists());
}

#[test]
fn refuses_rpm_ostree_hosts_before_creating_state() {
    let env = TestEnv::new();
    let os_release = env.directory.path().join("os-release");
    std::fs::write(&os_release, "ID=fedora\n").unwrap();

    let output = run(env
        .command()
        .env("RELGET_OS_RELEASE", &os_release)
        .env("RELGET_OSTREE", "1")
        .args(["add", "github:owner/repo"]));

    assert_eq!(output.status.code(), Some(3));
    assert!(stderr(&output).contains("RPM-OSTree"));
    assert!(!env.database().exists());
}

#[test]
fn resolve_json_reports_the_selected_asset_without_installing() {
    if !supported_host() {
        eprintln!("skipping: not a supported Fedora host");
        return;
    }

    let env = TestEnv::new();
    let server = MockServer::start_with(|url| vec![Response::ok(releases_fixture("v9.0.0", url))]);

    let output = run(env.command().args(["add", "github:owner/repo"]));
    assert!(output.status.success(), "{}", stderr(&output));

    let output = run(env.command().env("RELGET_GITHUB_API", &server.url).args([
        "resolve",
        "github:owner/repo",
        "--json",
    ]));
    assert!(output.status.success(), "{}", stderr(&output));

    let value: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    let asset = value["asset"]["name"].as_str().unwrap();
    assert!(asset.starts_with("tool-9.0.0-1."), "{asset}");
    assert!(asset.ends_with(".rpm"), "{asset}");
    assert_eq!(value["release"]["tag"], "v9.0.0");
}

#[test]
fn check_reports_update_available_against_an_installed_package() {
    if !supported_host() {
        eprintln!("skipping: not a supported Fedora host");
        return;
    }

    let env = TestEnv::new();
    seed_installed_app(&env, "github:owner/repo", "bash");
    let server = MockServer::start_with(|url| {
        vec![
            Response::ok(releases_fixture("v9.0.0", url)),
            Response::status(500, "no header"),
        ]
    });

    let output = run(env.command().env("RELGET_GITHUB_API", &server.url).args([
        "check",
        "github:owner/repo",
        "--json",
    ]));
    assert!(output.status.success(), "{}", stderr(&output));

    let value: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(value[0]["id"], "github:owner/repo");
    assert_eq!(value[0]["status"], "update_available");
    assert_eq!(value[0]["upstream_version"], "9.0.0");
    assert!(value[0]["installed_version"].is_string());

    let output = run(env.command().args(["list"]));
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(stdout(&output).contains("update available"));
}

#[test]
fn check_detects_an_installed_package_from_the_rpm_header() {
    if !supported_host() {
        eprintln!("skipping: not a supported Fedora host");
        return;
    }

    let Some(rpm_path) = find_cached_installed_rpm_same_version() else {
        eprintln!("skipping: no cached rpm matching an installed version");
        return;
    };

    let full_bytes = std::fs::read(&rpm_path).unwrap();
    let full_size = full_bytes.len();
    let prefix = full_bytes[..full_bytes.len().min(64 * 1024)].to_vec();
    let expected = relget_core::rpm::query_rpm_file(&rpm_path).unwrap();
    let expected_name = expected.name.clone();
    let expected_evr = expected.evr.to_string();
    let arch = host_arch();

    let server = MockServer::start_with(move |url| {
        let body = format!(
            r#"[
  {{
    "tag_name": "v999.0.0",
    "name": "999.0.0",
    "published_at": "2026-05-01T00:00:00Z",
    "draft": false,
    "prerelease": false,
    "assets": [
      {{
        "name": "tool-999.0.0-1.{arch}.rpm",
        "browser_download_url": "{url}/tool.rpm",
        "size": {full_size}
      }}
    ]
  }}
]"#
        );
        vec![Response::ok(body), Response::bytes(prefix)]
    });

    let env = TestEnv::new();
    seed_app_without_package(&env, "github:owner/repo");

    let output = run(env.command().env("RELGET_GITHUB_API", &server.url).args([
        "check",
        "github:owner/repo",
        "--json",
    ]));
    assert!(output.status.success(), "{}", stderr(&output));

    let value: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(value[0]["status"], "up_to_date");
    assert_eq!(
        value[0]["installed_version"].as_str(),
        Some(expected_evr.as_str())
    );

    let state = State::open(env.database()).unwrap();
    let app = state.get_app("github:owner/repo").unwrap().unwrap();
    assert_eq!(app.package_name.as_deref(), Some(expected_name.as_str()));
    assert_eq!(app.candidate_evr.as_deref(), Some(expected_evr.as_str()));
}

#[test]
fn check_reports_unknown_when_the_header_cannot_be_read() {
    if !supported_host() {
        eprintln!("skipping: not a supported Fedora host");
        return;
    }

    let env = TestEnv::new();
    seed_app_without_package(&env, "github:owner/repo");
    let arch = host_arch();
    let server = MockServer::start_with(move |url| {
        let body = format!(
            r#"[
  {{
    "tag_name": "v9.0.0",
    "name": "9.0.0",
    "published_at": "2026-05-01T00:00:00Z",
    "draft": false,
    "prerelease": false,
    "assets": [
      {{
        "name": "tool-9.0.0-1.{arch}.rpm",
        "browser_download_url": "{url}/tool.rpm",
        "size": 123456
      }}
    ]
  }}
]"#
        );
        vec![Response::ok(body), Response::status(500, "no header")]
    });

    let output = run(env.command().env("RELGET_GITHUB_API", &server.url).args([
        "check",
        "github:owner/repo",
        "--json",
    ]));
    assert!(output.status.success(), "{}", stderr(&output));

    let value: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(value[0]["status"], "unknown");
    assert!(stderr(&output).contains("approximate"));
}

#[test]
fn check_reuses_the_cached_releases_on_not_modified() {
    if !supported_host() {
        eprintln!("skipping: not a supported Fedora host");
        return;
    }

    let env = TestEnv::new();
    seed_installed_app(&env, "github:owner/repo", "bash");
    let server = MockServer::start_with(|url| {
        vec![
            Response::ok(releases_fixture("v9.0.0", url)).with_header("etag", "\"v1\""),
            Response::status(500, "no header"),
            Response::not_modified(),
            Response::status(500, "no header"),
        ]
    });

    for _ in 0..2 {
        let output = run(env
            .command()
            .env("RELGET_GITHUB_API", &server.url)
            .args(["check", "github:owner/repo"]));
        assert!(output.status.success(), "{}", stderr(&output));
        assert!(stdout(&output).contains("9.0.0"));
    }
}

#[test]
fn upgrade_and_remove_round_trip_with_an_injected_dnf5() {
    if !supported_host() {
        eprintln!("skipping: not a supported Fedora host");
        return;
    }

    let Some(server) = rpm_server() else {
        eprintln!("skipping: no cached, not-installed rpm found");
        return;
    };

    let env = TestEnv::new();
    let dnf = write_fake_dnf(&env, FULL_DNF_SCRIPT);

    let output = run(env.command().args(["add", "github:owner/repo"]));
    assert!(output.status.success(), "{}", stderr(&output));

    let output = run(env
        .command()
        .env("RELGET_GITHUB_API", &server.url)
        .env("RELGET_DNF5", &dnf)
        .env("RELGET_DNF5_ESCALATE", "0")
        .args(["upgrade", "github:owner/repo", "--yes"]));
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(
        stdout(&output).contains("TRANSACTION"),
        "{}",
        stdout(&output)
    );

    {
        let state = State::open(env.database()).unwrap();
        let app = state.get_app("github:owner/repo").unwrap().unwrap();
        assert!(app.package_name.is_some());
        assert!(app.installed_evr.is_some());
    }

    let output = run(env
        .command()
        .env("RELGET_DNF5", &dnf)
        .env("RELGET_DNF5_ESCALATE", "0")
        .args(["remove", "github:owner/repo", "--yes"]));
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(stdout(&output).contains("removed"), "{}", stdout(&output));

    let state = State::open(env.database()).unwrap();
    assert!(state.get_app("github:owner/repo").unwrap().is_none());
}

#[test]
fn install_success_tracks_the_new_source() {
    if !supported_host() {
        eprintln!("skipping: not a supported Fedora host");
        return;
    }

    let Some(server) = rpm_server() else {
        eprintln!("skipping: no cached, not-installed rpm found");
        return;
    };
    let env = TestEnv::new();
    let dnf = write_fake_dnf(&env, FULL_DNF_SCRIPT);

    let output = run(env
        .command()
        .env("RELGET_GITHUB_API", &server.url)
        .env("RELGET_DNF5", &dnf)
        .env("RELGET_DNF5_ESCALATE", "0")
        .args(["install", "github:owner/repo", "--yes"]));
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(stdout(&output).contains("installed"), "{}", stdout(&output));
    assert!(
        stderr(&output).contains("download") || stderr(&output).contains("Transaction ID"),
        "expected progress on stderr: {}",
        stderr(&output)
    );

    let state = State::open(env.database()).unwrap();
    let app = state.get_app("github:owner/repo").unwrap().unwrap();
    assert!(app.package_name.is_some());
    assert!(app.installed_evr.is_some());
}

#[test]
fn install_json_emits_one_clean_object() {
    if !supported_host() {
        eprintln!("skipping: not a supported Fedora host");
        return;
    }

    let Some(server) = rpm_server() else {
        eprintln!("skipping: no cached, not-installed rpm found");
        return;
    };
    let env = TestEnv::new();
    let dnf = write_fake_dnf(&env, FULL_DNF_SCRIPT);

    let output = run(env
        .command()
        .env("RELGET_GITHUB_API", &server.url)
        .env("RELGET_DNF5", &dnf)
        .env("RELGET_DNF5_ESCALATE", "0")
        .args(["install", "github:owner/repo", "--json", "--yes"]));
    assert!(output.status.success(), "{}", stderr(&output));

    let text = stdout(&output);
    let value: serde_json::Value = serde_json::from_str(&text).expect("stdout must be JSON");
    assert_eq!(value["id"], "github:owner/repo");
    assert_eq!(value["action"], "installed");
    assert!(value["package"].is_string());
    assert!(value["evr"].is_string());
    assert!(!text.contains("download"));
    assert!(!text.contains("Transaction"));
}

#[test]
fn remove_json_emits_an_object() {
    if !supported_host() {
        eprintln!("skipping: not a supported Fedora host");
        return;
    }

    let Some(server) = rpm_server() else {
        eprintln!("skipping: no cached, not-installed rpm found");
        return;
    };
    let env = TestEnv::new();
    let dnf = write_fake_dnf(&env, FULL_DNF_SCRIPT);

    let output = run(env
        .command()
        .env("RELGET_GITHUB_API", &server.url)
        .env("RELGET_DNF5", &dnf)
        .env("RELGET_DNF5_ESCALATE", "0")
        .args(["install", "github:owner/repo", "--json", "--yes"]));
    assert!(output.status.success(), "{}", stderr(&output));

    let output = run(env
        .command()
        .env("RELGET_DNF5", &dnf)
        .env("RELGET_DNF5_ESCALATE", "0")
        .args(["remove", "github:owner/repo", "--json", "--yes"]));
    assert!(output.status.success(), "{}", stderr(&output));

    let value: serde_json::Value =
        serde_json::from_str(&stdout(&output)).expect("stdout must be JSON");
    assert_eq!(value["id"], "github:owner/repo");
    assert_eq!(value["action"], "removed");
    assert!(value["package"].is_string());

    let output = run(env.command().args(["list", "--json"]));
    let apps: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert!(apps.as_array().unwrap().is_empty());
}

#[test]
fn json_prompts_go_to_stderr_and_declining_emits_json() {
    if !supported_host() {
        eprintln!("skipping: not a supported Fedora host");
        return;
    }

    let env = TestEnv::new();
    seed_installed_app(&env, "github:owner/repo", "bash");

    let output = run(env
        .command()
        .args(["remove", "github:owner/repo", "--json"]));
    assert!(output.status.success(), "{}", stderr(&output));

    let value: serde_json::Value =
        serde_json::from_str(&stdout(&output)).expect("stdout must be JSON");
    assert_eq!(value["action"], "skipped");
    assert!(stderr(&output).contains("[y/N]"));
}

#[test]
fn upgrade_partial_json_emits_completed_outcomes() {
    if !supported_host() {
        eprintln!("skipping: not a supported Fedora host");
        return;
    }

    let Some(server) = rpm_server_for(2) else {
        eprintln!("skipping: no cached, not-installed rpm found");
        return;
    };
    let env = TestEnv::new();
    seed_app_without_package(&env, "github:owner/one");
    seed_app_without_package(&env, "github:owner/two");
    let dnf = write_fake_dnf(&env, PARTIAL_DNF_SCRIPT);
    let counter = env.directory.path().join("installed-once");

    let output = run(env
        .command()
        .env("RELGET_GITHUB_API", &server.url)
        .env("RELGET_DNF5", &dnf)
        .env("RELGET_DNF5_ESCALATE", "0")
        .env("RELGET_TEST_COUNTER", &counter)
        .args(["upgrade", "--json", "--yes"]));

    assert_eq!(output.status.code(), Some(6), "{}", stderr(&output));
    let value: serde_json::Value =
        serde_json::from_str(&stdout(&output)).expect("stdout must be JSON");
    let outcomes = value.as_array().unwrap();
    assert_eq!(outcomes.len(), 1);
    assert_eq!(outcomes[0]["action"], "installed");
    assert!(stderr(&output).contains("failed"));
}

#[test]
fn cache_json_lists_and_cleans() {
    if !supported_host() {
        eprintln!("skipping: not a supported Fedora host");
        return;
    }

    let env = TestEnv::new();
    let cache_dir = env.directory.path().join("cache/relget/rpms");
    std::fs::create_dir_all(&cache_dir).unwrap();
    std::fs::write(cache_dir.join("tool.rpm"), b"abc").unwrap();

    let output = run(env.command().args(["cache", "list", "--json"]));
    assert!(output.status.success(), "{}", stderr(&output));
    let value: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(value["files"], 1);
    assert_eq!(value["bytes"], 3);

    let output = run(env.command().args(["cache", "clean", "--json"]));
    assert!(output.status.success(), "{}", stderr(&output));
    let value: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(value["files"], 1);
    assert_eq!(value["bytes"], 3);
    assert!(!cache_dir.join("tool.rpm").exists());
}

#[test]
fn install_decline_rolls_back_the_new_source() {
    if !supported_host() {
        eprintln!("skipping: not a supported Fedora host");
        return;
    }

    let Some(server) = rpm_server() else {
        eprintln!("skipping: no cached, not-installed rpm found");
        return;
    };
    let env = TestEnv::new();
    let dnf = write_fake_dnf(&env, PREVIEW_ONLY_DNF_SCRIPT);

    let output = run(env
        .command()
        .env("RELGET_GITHUB_API", &server.url)
        .env("RELGET_DNF5", &dnf)
        .env("RELGET_DNF5_ESCALATE", "0")
        .args(["install", "github:owner/repo"]));
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(
        stdout(&output).contains("removed tracking"),
        "{}",
        stdout(&output)
    );

    let list = run(env.command().args(["list", "--json"]));
    let apps: serde_json::Value = serde_json::from_str(&stdout(&list)).unwrap();
    assert!(apps.as_array().unwrap().is_empty());
}

#[test]
fn install_failure_rolls_back_the_new_source() {
    if !supported_host() {
        eprintln!("skipping: not a supported Fedora host");
        return;
    }

    let env = TestEnv::new();

    let output = run(env
        .command()
        .env("RELGET_GITHUB_API", "http://127.0.0.1:1")
        .args(["install", "github:owner/repo", "--json", "--yes"]));
    assert_eq!(output.status.code(), Some(5));
    assert!(
        stderr(&output).contains("removed tracking"),
        "{}",
        stderr(&output)
    );
    assert!(stdout(&output).is_empty());

    let list = run(env.command().args(["list", "--json"]));
    let apps: serde_json::Value = serde_json::from_str(&stdout(&list)).unwrap();
    assert!(apps.as_array().unwrap().is_empty());
}

const FULL_DNF_SCRIPT: &str = "#!/bin/sh\ncase \"$*\" in\n  *install*--assumeno*) echo 'Transaction Summary:'; echo ' Installing: 1 package'; exit 1 ;;\n  *remove*--assumeno*) echo 'Transaction Summary:'; echo ' Removing: 1 package'; exit 1 ;;\n  *install*) echo 'Transaction ID: 42'; exit 0 ;;\n  *remove*) echo 'Transaction ID: 43'; exit 0 ;;\n  *) exit 0 ;;\nesac\n";

const PARTIAL_DNF_SCRIPT: &str = "#!/bin/sh\ncase \"$*\" in\n  *--assumeno*) echo 'Transaction Summary:'; echo ' Installing: 1 package'; exit 1 ;;\n  *install*)\n    if [ -f \"$RELGET_TEST_COUNTER\" ]; then echo 'second install failed' >&2; exit 1; fi\n    : > \"$RELGET_TEST_COUNTER\"\n    echo 'Transaction ID: 42'\n    exit 0 ;;\n  *) exit 0 ;;\nesac\n";

const PREVIEW_ONLY_DNF_SCRIPT: &str =
    "#!/bin/sh\necho 'Transaction Summary:'; echo ' Installing: 1 package'; exit 1\n";

fn write_fake_dnf(env: &TestEnv, body: &str) -> PathBuf {
    let bin = env.directory.path().join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    let dnf = bin.join("dnf5");
    write_script(&dnf, body);
    dnf
}

fn rpm_server() -> Option<MockServer> {
    rpm_server_for(1)
}

fn rpm_server_for(apps: usize) -> Option<MockServer> {
    let rpm_path = find_cached_rpm_not_installed()?;
    let rpm_bytes = std::fs::read(&rpm_path).ok()?;
    let digest = relget_core::rpm::sha256_file(&rpm_path).ok()?;
    let size = rpm_bytes.len();
    let arch = host_arch();

    Some(MockServer::start_with(move |url| {
        let body = format!(
            r#"[
  {{
    "tag_name": "v9.0.0",
    "name": "9.0.0",
    "published_at": "2026-05-01T00:00:00Z",
    "draft": false,
    "prerelease": false,
    "assets": [
      {{
        "name": "tool-9.0.0-1.{arch}.rpm",
        "browser_download_url": "{url}/tool.rpm",
        "size": {size},
        "digest": "sha256:{digest}"
      }}
    ]
  }}
]"#
        );

        let mut responses = Vec::with_capacity(apps * 2);
        for _ in 0..apps {
            responses.push(Response::ok(body.clone()));
            responses.push(Response::bytes(rpm_bytes.clone()));
        }
        responses
    }))
}

fn write_script(path: &Path, body: &str) {
    std::fs::write(path, body).unwrap();
    let mut permissions = std::fs::metadata(path).unwrap().permissions();
    permissions.set_mode(0o755);
    std::fs::set_permissions(path, permissions).unwrap();
}

fn find_cached_rpm_not_installed() -> Option<PathBuf> {
    let mut best: Option<(u64, PathBuf)> = None;

    for root in ["/var/cache/libdnf5", "/var/cache/dnf"] {
        collect_rpms(Path::new(root), 0, &mut best);
    }

    best.map(|(_, path)| path)
}

fn collect_rpms(directory: &Path, depth: usize, best: &mut Option<(u64, PathBuf)>) {
    if depth > 6 {
        return;
    }

    let Ok(entries) = std::fs::read_dir(directory) else {
        return;
    };

    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(file_type) = entry.file_type() else {
            continue;
        };

        if file_type.is_dir() {
            collect_rpms(&path, depth + 1, best);
        } else if path.extension().is_some_and(|extension| extension == "rpm") {
            if let Ok(package) = relget_core::rpm::query_rpm_file(&path) {
                if relget_core::rpm::query_installed(&package.name)
                    .ok()
                    .flatten()
                    .is_none()
                {
                    let size = entry
                        .metadata()
                        .map(|metadata| metadata.len())
                        .unwrap_or(u64::MAX);
                    let better = best
                        .as_ref()
                        .map(|(best_size, _)| size < *best_size)
                        .unwrap_or(true);

                    if better {
                        *best = Some((size, path));
                    }
                }
            }
        }
    }
}

fn find_cached_installed_rpm_same_version() -> Option<PathBuf> {
    let mut best: Option<(u64, PathBuf)> = None;

    for root in ["/var/cache/libdnf5", "/var/cache/dnf"] {
        collect_installed_rpms(Path::new(root), 0, &mut best);
    }

    best.map(|(_, path)| path)
}

fn collect_installed_rpms(directory: &Path, depth: usize, best: &mut Option<(u64, PathBuf)>) {
    if depth > 6 {
        return;
    }

    let Ok(entries) = std::fs::read_dir(directory) else {
        return;
    };

    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(file_type) = entry.file_type() else {
            continue;
        };

        if file_type.is_dir() {
            collect_installed_rpms(&path, depth + 1, best);
        } else if path.extension().is_some_and(|extension| extension == "rpm") {
            if let Ok(package) = relget_core::rpm::query_rpm_file(&path) {
                if let Ok(Some(installed)) = relget_core::rpm::query_installed(&package.name) {
                    if package.evr == installed.evr {
                        let size = entry
                            .metadata()
                            .map(|metadata| metadata.len())
                            .unwrap_or(u64::MAX);
                        let better = best
                            .as_ref()
                            .map(|(best_size, _)| size < *best_size)
                            .unwrap_or(true);

                        if better {
                            *best = Some((size, path));
                        }
                    }
                }
            }
        }
    }
}

struct MockServer {
    url: String,
}

impl MockServer {
    fn start_with<F>(build: F) -> Self
    where
        F: FnOnce(&str) -> Vec<Response>,
    {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let url = format!("http://{address}");
        let responses = build(&url);

        std::thread::spawn(move || {
            for response in responses {
                let (mut stream, _) = listener.accept().unwrap();
                let mut buffer = [0u8; 8192];
                let _ = stream.read(&mut buffer);

                let reason = match response.status {
                    200 => "OK",
                    304 => "Not Modified",
                    500 => "Internal Server Error",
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
                stream.write_all(&response.body).unwrap();
                stream.flush().unwrap();
            }
        });

        Self { url }
    }
}

#[derive(Clone)]
struct Response {
    status: u16,
    headers: Vec<(&'static str, String)>,
    body: Vec<u8>,
}

impl Response {
    fn ok(body: String) -> Self {
        Self {
            status: 200,
            headers: vec![("content-type", "application/json".into())],
            body: body.into_bytes(),
        }
    }

    fn status(status: u16, body: &str) -> Self {
        Self {
            status,
            headers: vec![("content-type", "text/plain".into())],
            body: body.as_bytes().to_vec(),
        }
    }

    fn bytes(body: Vec<u8>) -> Self {
        Self {
            status: 200,
            headers: vec![("content-type", "application/octet-stream".into())],
            body,
        }
    }

    fn not_modified() -> Self {
        Self {
            status: 304,
            headers: Vec::new(),
            body: Vec::new(),
        }
    }

    fn with_header(mut self, name: &'static str, value: &str) -> Self {
        self.headers.push((name, value.into()));
        self
    }
}
