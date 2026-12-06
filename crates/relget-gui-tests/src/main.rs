use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::Duration;

use waydriver::{CompositorRuntime, Session, SessionConfig};
use waydriver_capture_mutter::MutterCapture;
use waydriver_compositor_mutter::MutterCompositor;
use waydriver_input_mutter::MutterInput;

const FAKE_DNF: &str = "#!/bin/sh\ncase \"$*\" in\n  *install*--assumeno*) echo 'Transaction Summary:'; echo ' Installing: 1 package'; exit 1 ;;\n  *remove*--assumeno*) echo 'Transaction Summary:'; echo ' Removing: 1 package'; exit 1 ;;\n  *install*) echo 'Transaction ID: 42'; exit 0 ;;\n  *remove*) echo 'Transaction ID: 43'; exit 0 ;;\n  *) exit 0 ;;\nesac\n";

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let gui = manifest
        .join("../../target/debug/relget-gui")
        .canonicalize()?;

    let rpm_path = find_cached_rpm_not_installed().expect("a cached, not-installed RPM");
    let full_bytes = std::fs::read(&rpm_path)?;
    let digest = relget_core::rpm::sha256_file(&rpm_path)?;
    let package = relget_core::rpm::query_rpm_file(&rpm_path)?;
    let expected_evr = package.evr.to_string();
    let full_size = full_bytes.len() as u64;
    let prefix = full_bytes[..full_bytes.len().min(64 * 1024)].to_vec();
    let arch = host_arch();

    let listener = TcpListener::bind("127.0.0.1:0")?;
    let address = listener.local_addr()?;
    let base_url = format!("http://{address}");
    let releases = releases_json(&base_url, &arch, full_size, &digest);
    let responses = vec![
        releases.clone().into_bytes(),
        prefix,
        releases.into_bytes(),
        full_bytes,
    ];
    std::thread::spawn(move || serve(listener, responses));

    let fake_dir = tempfile::tempdir()?;
    let dnf = fake_dir.path().join("dnf5");
    std::fs::write(&dnf, FAKE_DNF)?;
    make_executable(&dnf)?;

    let log_path = "/tmp/opencode/relget-gui-stderr.log";
    let _ = std::fs::remove_file(log_path);
    let runner = fake_dir.path().join("run-gui.sh");
    std::fs::write(
        &runner,
        format!(
            "#!/bin/sh\nexec \"{}\" 2>>{log_path}\n",
            gui.to_string_lossy()
        ),
    )?;
    make_executable(&runner)?;

    let extra_env = vec![
        ("RELGET_GITHUB_API".into(), base_url),
        ("RELGET_DNF5".into(), dnf.to_string_lossy().into_owned()),
        ("RELGET_DNF5_ESCALATE".into(), "0".into()),
        ("GITHUB_TOKEN".into(), String::new()),
        ("RUST_BACKTRACE".into(), "1".into()),
    ];

    let mut compositor = MutterCompositor::new();
    compositor.start(None, None).await?;
    let state = compositor.state().expect("state after start");
    let input = MutterInput::new(state.clone());
    let capture = MutterCapture::new(state);

    let session = Arc::new(
        Session::start(
            Box::new(compositor),
            Box::new(input),
            Box::new(capture),
            SessionConfig {
                command: runner.to_string_lossy().into_owned(),
                args: Vec::new(),
                cwd: None,
                app_name: "relget".into(),
                video_output: Some(PathBuf::from("/tmp/opencode/relget-gui-test.webm")),
                video_bitrate: None,
                video_fps: None,
                prewarm_visual: false,
                visual_region_tuning: Default::default(),
                visual_text_tuning: Default::default(),
                visual_click_tuning: Default::default(),
                gsettings_isolated: true,
                xdg_isolated: true,
                extra_env,
                capture_external_effects: false,
            },
        )
        .await?,
    );

    session
        .locate("//Label[@name='No applications tracked']")
        .wait_for_present()
        .await?;
    println!("empty state visible");

    session
        .locate("//Button[@name='Add repository']")
        .click()
        .await?;
    session
        .locate("//TextBox[@name='GitHub repository']")
        .set_text("github:owner/repo")
        .await?;
    session.locate("//Button[@name='Add']").click().await?;
    session
        .locate("//Button[@name='Check github:owner/repo']")
        .wait_for_present()
        .await?;
    println!("source added");

    session
        .locate("//Button[@name='Check github:owner/repo']")
        .click()
        .await?;
    session
        .locate("//Label[@name='not installed']")
        .wait_for_present()
        .await?;
    println!("check completed: not installed");

    session
        .locate("//Window[@name='relget']//Button[@name='Install']")
        .with_timeout(Duration::from_secs(15))
        .click()
        .await?;
    if let Err(error) = session
        .locate("//Window[not(@name='relget')]//Button[@name='Install']")
        .with_timeout(Duration::from_secs(30))
        .wait_for_enabled()
        .await
    {
        eprintln!("wait failed: {error}");
        let tree = session.dump_tree().await?;
        for line in tree.lines() {
            if line.contains("Window role")
                || line.contains("Button role")
                || line.contains("Label role")
                || line.contains("TextBox role")
            {
                eprintln!("{line}");
            }
        }
        return Err(error.into());
    }
    println!("plan ready");
    session
        .locate("//Window[not(@name='relget')]//Button[@name='Install']")
        .with_timeout(Duration::from_secs(15))
        .click()
        .await?;

    session
        .locate("//Window[@name='relget']//Button[@name='Remove github:owner/repo']")
        .with_timeout(Duration::from_secs(30))
        .wait_for_enabled()
        .await?;
    println!("install recorded");

    session
        .locate("//Window[@name='relget']//Button[@name='Remove github:owner/repo']")
        .click()
        .await?;
    if let Err(error) = session
        .locate("//Button[@name='Remove']")
        .with_timeout(Duration::from_secs(5))
        .wait_for_enabled()
        .await
    {
        eprintln!("remove wait failed: {error}");
        if let Ok(log) = std::fs::read_to_string(log_path) {
            eprintln!("--- GUI stderr ---\n{log}\n--- end ---");
        }
        let png = session.take_screenshot().await?;
        std::fs::write("/tmp/opencode/relget-remove-fail.png", png)?;
        let tree = session.dump_tree().await?;
        std::fs::write("/tmp/opencode/relget-remove-fail-tree.txt", &tree)?;
        eprintln!("tree length {}", tree.len());
        return Err(error.into());
    }
    session.locate("//Button[@name='Remove']").click().await?;
    session
        .locate("//Label[@name='No applications tracked']")
        .with_timeout(Duration::from_secs(30))
        .wait_for_present()
        .await?;
    println!("remove completed; empty state visible (expected {expected_evr})");

    let png = session.take_screenshot().await?;
    std::fs::write("/tmp/opencode/relget-gui-test.png", png)?;

    Arc::try_unwrap(session)
        .map_err(|_| "session still shared")?
        .kill()
        .await?;

    println!("GUI E2E PASS");
    Ok(())
}

fn releases_json(base_url: &str, arch: &str, size: u64, digest: &str) -> String {
    format!(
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
        "browser_download_url": "{base_url}/tool.rpm",
        "size": {size},
        "digest": "sha256:{digest}"
      }}
    ]
  }}
]"#
    )
}

fn serve(listener: TcpListener, responses: Vec<Vec<u8>>) {
    for body in responses {
        let Ok((mut stream, _)) = listener.accept() else {
            return;
        };
        let mut request = [0u8; 8192];
        let _ = stream.read(&mut request);
        let head = format!(
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        );
        if stream.write_all(head.as_bytes()).is_err() {
            continue;
        }
        let _ = stream.write_all(&body);
        let _ = stream.flush();
    }
}

fn host_arch() -> String {
    let output = Command::new("uname").arg("-m").output().expect("uname");
    let machine = String::from_utf8_lossy(&output.stdout);
    match machine.trim() {
        "amd64" => "x86_64".into(),
        "arm64" => "aarch64".into(),
        other => other.into(),
    }
}

fn make_executable(path: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let mut permissions = std::fs::metadata(path)?.permissions();
    permissions.set_mode(0o755);
    std::fs::set_permissions(path, permissions)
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
