use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::Duration;

use waydriver::{CompositorRuntime, PointerButton, Session, SessionConfig};
use waydriver_capture_mutter::MutterCapture;
use waydriver_compositor_mutter::MutterCompositor;
use waydriver_input_mutter::MutterInput;

const FAKE_DNF: &str = "#!/bin/sh\ncase \"$*\" in\n  *install*--assumeno*) echo 'Transaction Summary:'; echo ' Installing: 1 package'; exit 1 ;;\n  *remove*--assumeno*) echo 'Transaction Summary:'; echo ' Removing: 1 package'; exit 1 ;;\n  *install*) sleep 2; echo 'Transaction ID: 42'; exit 0 ;;\n  *remove*) sleep 1; echo 'Transaction ID: 43'; exit 0 ;;\n  *) exit 0 ;;\nesac\n";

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
    let arch = host_arch();

    let listener = TcpListener::bind("127.0.0.1:0")?;
    let address = listener.local_addr()?;
    let base_url = format!("http://{address}");
    let releases_main = releases_json(&base_url, &arch, full_size, &digest, "tool", "/tool.rpm");
    let releases_cancel =
        releases_json(&base_url, &arch, full_size, &digest, "cancel", "/tool.rpm");
    let releases_fail = releases_json(&base_url, &arch, full_size, &digest, "fail", "/fail.rpm");
    let tagged_release = tagged_release_json(&base_url, &arch, full_size, &digest, "auth-v4");
    let prefix = full_bytes[..full_bytes.len().min(64 * 1024)].to_vec();
    let responses = vec![
        tagged_release.into_bytes(),
        prefix,
        releases_main.clone().into_bytes(),
        full_bytes.clone(),
        releases_cancel.into_bytes(),
        full_bytes.clone(),
        releases_fail.into_bytes(),
        b"not an rpm".to_vec(),
        releases_main.clone().into_bytes(),
        vec![0u8; 256 * 1024],
        vec![0u8; 1024 * 1024],
        releases_main.into_bytes(),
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

    let session = start_session(
        &runner,
        extra_env.clone(),
        None,
        Some(PathBuf::from("/tmp/opencode/relget-gui-test.webm")),
    )
    .await?;

    if let Err(error) = session
        .locate("//Label[@name='No applications tracked']")
        .with_timeout(Duration::from_secs(20))
        .wait_for_present()
        .await
    {
        eprintln!("empty state wait failed: {error}");
        let tree = session.dump_tree().await?;
        std::fs::write("/tmp/opencode/relget-empty-fail-tree.txt", &tree)?;
        let png = session.take_screenshot().await?;
        std::fs::write("/tmp/opencode/relget-empty-fail.png", png)?;
        return Err(error.into());
    }
    println!("empty state visible");

    // Tagged app: Track Only with a release tag, then check through the tag endpoint.
    session
        .locate("//Button[@name='Add repository']")
        .click()
        .await?;
    session
        .locate("//ListItem[contains(@name,'GitHub Repository')]")
        .click()
        .await?;
    session.type_text("github:owner/tagged").await?;
    session
        .locate("//Dialog//ListItem[contains(@name,'Release Tag')]")
        .click()
        .await?;
    session.type_text("auth-v4").await?;
    session
        .locate("//Button[@name='Track Only']")
        .pointer_click(PointerButton::Left)
        .await?;
    session
        .locate("//ListItem[contains(@name,'owner/tagged#auth-v4')]")
        .with_timeout(Duration::from_secs(15))
        .wait_for_enabled()
        .await?;
    session
        .locate("//ListItem[contains(@name,'owner/tagged#auth-v4')]")
        .click()
        .await?;
    session
        .locate("//Label[@name='github:owner/tagged#auth-v4']")
        .with_timeout(Duration::from_secs(10))
        .wait_for_present()
        .await?;
    let tagged_png = session.take_screenshot().await?;
    std::fs::write("/tmp/opencode/relget-tagged.png", tagged_png)?;
    session
        .locate("//ListItem[@name='Check for Updates']")
        .with_timeout(Duration::from_secs(10))
        .wait_for_enabled()
        .await?;
    session
        .locate("//ListItem[@name='Check for Updates']")
        .scroll_into_view()
        .await?;
    session
        .locate("//ListItem[@name='Check for Updates']")
        .click()
        .await?;
    session
        .locate("//Label[@name='not installed']")
        .with_timeout(Duration::from_secs(30))
        .wait_for_present()
        .await?;
    let check_toast = session
        .locate("//Label[@name='Check complete']")
        .with_timeout(Duration::from_secs(15));
    check_toast.wait_for_present().await?;
    check_toast.wait_for_hidden().await?;
    drop(check_toast);
    session
        .locate("//ListItem[@name='Stop Tracking']")
        .scroll_into_view()
        .await?;
    session
        .locate("//ListItem[@name='Stop Tracking']")
        .click()
        .await?;
    session
        .locate("//AlertDialog//Button[@name='Stop Tracking']")
        .pointer_click(PointerButton::Left)
        .await?;
    session
        .locate("//Label[@name='No applications tracked']")
        .with_timeout(Duration::from_secs(30))
        .wait_for_present()
        .await?;
    println!("tagged app checked and stopped");

    // Track Only path: search, menus, duplicate/invalid errors, and Stop Tracking.
    session
        .locate("//Button[@name='Add repository']")
        .click()
        .await?;
    session
        .locate("//ListItem[contains(@name,'GitHub Repository')]")
        .click()
        .await?;
    session.type_text("github:owner/track").await?;
    session
        .locate("//Button[@name='Track Only']")
        .pointer_click(PointerButton::Left)
        .await?;
    session
        .locate("//ListItem[contains(@name,'owner/track')]")
        .with_timeout(Duration::from_secs(15))
        .wait_for_enabled()
        .await?;
    println!("track only source added");

    session.press_chord("Ctrl+f").await?;
    session.type_text("zzz").await?;
    session
        .locate("//Label[@name='No matching applications']")
        .with_timeout(Duration::from_secs(10))
        .wait_for_present()
        .await?;
    session.press_chord("Escape").await?;
    session
        .locate("//ListItem[contains(@name,'owner/track')]")
        .wait_for_visible()
        .await?;
    println!("search filter works");

    session.press_chord("Ctrl+question").await?;
    session
        .locate("//Dialog//Label[@name='Keyboard Shortcuts']")
        .with_timeout(Duration::from_secs(10))
        .wait_for_present()
        .await?;
    session.press_chord("Escape").await?;
    println!("shortcuts dialog opens");

    session
        .locate("//Button[@name='Main menu']")
        .first()
        .click()
        .await?;
    let main_menu_png = session.take_screenshot().await?;
    std::fs::write("/tmp/opencode/relget-main-menu.png", main_menu_png)?;
    session.press_chord("Escape").await?;
    println!("main menu opens");

    session
        .locate("//Button[@name='Add repository']")
        .click()
        .await?;
    session
        .locate("//ListItem[contains(@name,'GitHub Repository')]")
        .click()
        .await?;
    session.type_text("github:owner/track").await?;
    session
        .locate("//Button[@name='Track Only']")
        .pointer_click(PointerButton::Left)
        .await?;
    session
        .locate("//Label[contains(@name,'already tracked')]")
        .with_timeout(Duration::from_secs(10))
        .wait_for_present()
        .await?;
    session
        .locate("//Button[@name='Cancel']")
        .pointer_click(PointerButton::Left)
        .await?;
    session
        .locate("//Dialog//Label[@name='Install Application']")
        .wait_for_hidden()
        .await?;
    println!("duplicate rejected");

    session
        .locate("//Button[@name='Add repository']")
        .click()
        .await?;
    session
        .locate("//ListItem[contains(@name,'GitHub Repository')]")
        .click()
        .await?;
    session.type_text("owner").await?;
    session
        .locate("//Dialog//Button[@name='Install']")
        .pointer_click(PointerButton::Left)
        .await?;
    session
        .locate("//Label[contains(@name,'expected a GitHub repository')]")
        .with_timeout(Duration::from_secs(10))
        .wait_for_present()
        .await?;
    session
        .locate("//Button[@name='Cancel']")
        .pointer_click(PointerButton::Left)
        .await?;
    session
        .locate("//Dialog//Label[@name='Install Application']")
        .wait_for_hidden()
        .await?;
    println!("invalid rejected");

    session
        .locate("//ListItem[contains(@name,'owner/track')]")
        .click()
        .await?;
    session
        .locate("//ListItem[@name='Stop Tracking']")
        .with_timeout(Duration::from_secs(10))
        .wait_for_enabled()
        .await?;
    session
        .locate("//ListItem[@name='Stop Tracking']")
        .scroll_into_view()
        .await?;
    session
        .locate("//ListItem[@name='Stop Tracking']")
        .click()
        .await?;
    if let Err(error) = session
        .locate("//AlertDialog//Button[@name='Stop Tracking']")
        .with_timeout(Duration::from_secs(10))
        .wait_for_enabled()
        .await
    {
        eprintln!("stop tracking wait failed: {error}");
        let tree = session.dump_tree().await?;
        std::fs::write("/tmp/opencode/relget-stop-fail-tree.txt", &tree)?;
        let png = session.take_screenshot().await?;
        std::fs::write("/tmp/opencode/relget-stop-fail.png", png)?;
        return Err(error.into());
    }
    session
        .locate("//AlertDialog//Button[@name='Stop Tracking']")
        .pointer_click(PointerButton::Left)
        .await?;
    session
        .locate("//Label[@name='No applications tracked']")
        .with_timeout(Duration::from_secs(30))
        .wait_for_present()
        .await?;
    println!("stop tracking works");

    // Direct install from the add dialog.
    session
        .locate("//Button[@name='Add repository']")
        .click()
        .await?;
    session
        .locate("//ListItem[contains(@name,'GitHub Repository')]")
        .click()
        .await?;
    session.type_text("github:owner/repo").await?;
    let add_png = session.take_screenshot().await?;
    std::fs::write("/tmp/opencode/relget-add-dialog.png", add_png)?;
    session.press_keysym(0xff0d).await?;
    session
        .locate("//Dialog")
        .with_timeout(Duration::from_secs(10))
        .wait_for_present()
        .await?;
    let preparing_png = session.take_screenshot().await?;
    std::fs::write("/tmp/opencode/relget-preparing.png", preparing_png)?;
    if let Err(error) = session
        .locate("//Dialog//Button[@name='Install']")
        .with_timeout(Duration::from_secs(30))
        .wait_for_enabled()
        .await
    {
        eprintln!("wait failed: {error}");
        let tree = session.dump_tree().await?;
        for line in tree.lines() {
            if line.contains("Dialog role")
                || line.contains("Button role")
                || line.contains("Label role")
            {
                eprintln!("{line}");
            }
        }
        return Err(error.into());
    }
    println!("plan ready without check");
    for label in ["Checksum", "Signature", "Transaction Preview"] {
        session
            .locate(&format!("//Dialog//ListItem[@name='{label}']"))
            .with_timeout(Duration::from_secs(10))
            .wait_for_present()
            .await?;
    }
    session
        .locate("//Dialog//Label[@name='Ready to install']")
        .wait_for_present()
        .await?;
    let plan_png = session.take_screenshot().await?;
    std::fs::write("/tmp/opencode/relget-plan.png", plan_png)?;
    session
        .locate("//Dialog//Button[@name='Install']")
        .with_timeout(Duration::from_secs(15))
        .pointer_click(PointerButton::Left)
        .await?;
    session
        .locate("//Dialog//Label[contains(@name,'Waiting for system authorization')]")
        .with_timeout(Duration::from_secs(10))
        .wait_for_present()
        .await?;
    let executing_png = session.take_screenshot().await?;
    std::fs::write("/tmp/opencode/relget-executing.png", executing_png)?;
    tokio::time::sleep(Duration::from_millis(400)).await;
    let executing_second_png = session.take_screenshot().await?;
    std::fs::write("/tmp/opencode/relget-executing-2.png", executing_second_png)?;

    let installed_toast = session
        .locate("//Label[contains(@name,'Installed ')]")
        .with_timeout(Duration::from_secs(30));
    installed_toast.wait_for_present().await?;
    installed_toast.wait_for_hidden().await?;
    drop(installed_toast);
    println!("install recorded");

    session
        .locate("//ListItem[@name='Remove Application']")
        .with_timeout(Duration::from_secs(10))
        .wait_for_enabled()
        .await?;
    session
        .locate("//ListItem[@name='Remove Application']")
        .scroll_into_view()
        .await?;
    session
        .locate("//ListItem[@name='Remove Application']")
        .click()
        .await?;
    session
        .locate("//AlertDialog//Button[@name='Remove']")
        .with_timeout(Duration::from_secs(10))
        .wait_for_enabled()
        .await?;
    session
        .locate("//AlertDialog//Button[@name='Remove']")
        .pointer_click(PointerButton::Left)
        .await?;
    session
        .locate("//Dialog//Label[contains(@name,'Waiting for system authorization')]")
        .with_timeout(Duration::from_secs(10))
        .wait_for_present()
        .await?;
    let removing_png = session.take_screenshot().await?;
    std::fs::write("/tmp/opencode/relget-removing.png", removing_png)?;
    session
        .locate("//Label[@name='No applications tracked']")
        .with_timeout(Duration::from_secs(30))
        .wait_for_present()
        .await?;

    println!("remove completed; empty state visible (expected {expected_evr})");

    // Cancelling a new install removes the newly added source.
    session
        .locate("//Button[@name='Add repository']")
        .click()
        .await?;
    session
        .locate("//ListItem[contains(@name,'GitHub Repository')]")
        .click()
        .await?;
    session.type_text("github:owner/cancel").await?;
    session
        .locate("//Dialog//Button[@name='Install']")
        .pointer_click(PointerButton::Left)
        .await?;
    session
        .locate("//Dialog//Button[@name='Install']")
        .with_timeout(Duration::from_secs(30))
        .wait_for_enabled()
        .await?;
    session
        .locate("//Dialog//Button[@name='Cancel']")
        .pointer_click(PointerButton::Left)
        .await?;
    session
        .locate("//Label[@name='No applications tracked']")
        .with_timeout(Duration::from_secs(30))
        .wait_for_present()
        .await?;
    println!("new source cancel removed");

    // A failed new install removes the newly added source and reports it.
    session
        .locate("//Button[@name='Add repository']")
        .click()
        .await?;
    session
        .locate("//ListItem[contains(@name,'GitHub Repository')]")
        .click()
        .await?;
    session.type_text("github:owner/fail").await?;
    session
        .locate("//Dialog//Button[@name='Install']")
        .pointer_click(PointerButton::Left)
        .await?;
    session
        .locate("//AlertDialog//Label[contains(@name,'new source was removed')]")
        .with_timeout(Duration::from_secs(30))
        .wait_for_present()
        .await?;
    session
        .locate("//AlertDialog//Button[@name='Close']")
        .pointer_click(PointerButton::Left)
        .await?;
    session
        .locate("//Label[@name='No applications tracked']")
        .with_timeout(Duration::from_secs(30))
        .wait_for_present()
        .await?;
    println!("new source failure removed");

    session
        .locate("//Button[@name='Add repository']")
        .click()
        .await?;
    session
        .locate("//ListItem[contains(@name,'GitHub Repository')]")
        .click()
        .await?;
    session.type_text("github:owner/warn").await?;
    session
        .locate("//Button[@name='Track Only']")
        .pointer_click(PointerButton::Left)
        .await?;
    session
        .locate("//ListItem[contains(@name,'owner/warn')]")
        .with_timeout(Duration::from_secs(15))
        .wait_for_enabled()
        .await?;
    session
        .locate("//ListItem[contains(@name,'owner/warn')]")
        .click()
        .await?;
    session
        .locate("//ListItem[@name='Check for Updates']")
        .with_timeout(Duration::from_secs(10))
        .wait_for_enabled()
        .await?;
    session
        .locate("//ListItem[@name='Check for Updates']")
        .scroll_into_view()
        .await?;
    session
        .locate("//ListItem[@name='Check for Updates']")
        .click()
        .await?;
    let warning = session
        .locate("//Label[contains(@name,'could not read RPM metadata')]")
        .with_timeout(Duration::from_secs(30));
    if let Err(error) = warning.wait_for_present().await {
        eprintln!("warning wait failed: {error}");
        let tree = session.dump_tree().await?;
        std::fs::write("/tmp/opencode/relget-warning-fail-tree.txt", &tree)?;
        let png = session.take_screenshot().await?;
        std::fs::write("/tmp/opencode/relget-warning-fail.png", png)?;
        return Err(error.into());
    }
    let dismiss = session.locate("//Button[@name='Dismiss']");
    let dismiss_matches = dismiss.inspect_all().await?;
    let dismiss_index = dismiss_matches
        .iter()
        .position(|info| {
            info.states.iter().any(|state| state == "showing")
                && info.bounds.map(|rect| rect.y < 200).unwrap_or(false)
        })
        .unwrap_or(0);
    dismiss
        .nth(dismiss_index)
        .pointer_click(PointerButton::Left)
        .await?;
    drop(dismiss);
    warning.wait_for_hidden().await?;
    drop(warning);
    println!("warning banner shown and dismissed");

    // Install on an already-tracked source reuses it; cancelling keeps tracking.
    session
        .locate("//Button[@name='Add repository']")
        .click()
        .await?;
    session
        .locate("//ListItem[contains(@name,'GitHub Repository')]")
        .click()
        .await?;
    session.type_text("github:owner/warn").await?;
    session
        .locate("//Dialog//Button[@name='Install']")
        .pointer_click(PointerButton::Left)
        .await?;
    session
        .locate("//Dialog//Button[@name='Install']")
        .with_timeout(Duration::from_secs(30))
        .wait_for_enabled()
        .await?;
    session
        .locate("//Dialog//Button[@name='Cancel']")
        .pointer_click(PointerButton::Left)
        .await?;
    session
        .locate("//ListItem[contains(@name,'owner/warn')]")
        .with_timeout(Duration::from_secs(15))
        .wait_for_visible()
        .await?;
    println!("existing source reused and survives cancel");

    let png = session.take_screenshot().await?;
    std::fs::write("/tmp/opencode/relget-gui-test.png", png)?;

    Arc::try_unwrap(session)
        .map_err(|_| "session still shared")?
        .kill()
        .await?;

    let session = start_session(
        &runner,
        extra_env,
        Some("600x700"),
        Some(PathBuf::from("/tmp/opencode/relget-gui-narrow.webm")),
    )
    .await?;

    session
        .locate("//Label[@name='No applications tracked']")
        .wait_for_present()
        .await?;
    session
        .locate("//Button[@name='Add repository']")
        .click()
        .await?;
    session
        .locate("//ListItem[contains(@name,'GitHub Repository')]")
        .click()
        .await?;
    session.type_text("github:narrow/repo").await?;
    session
        .locate("//Button[@name='Track Only']")
        .pointer_click(PointerButton::Left)
        .await?;
    session
        .locate("//ListItem[contains(@name,'narrow/repo')]")
        .with_timeout(Duration::from_secs(15))
        .wait_for_enabled()
        .await?;
    session
        .locate("//ListItem[contains(@name,'narrow/repo')]")
        .click()
        .await?;
    if let Err(error) = session
        .locate("//Label[@name='github:narrow/repo']")
        .with_timeout(Duration::from_secs(10))
        .wait_for_present()
        .await
    {
        eprintln!("narrow detail wait failed: {error}");
        let tree = session.dump_tree().await?;
        std::fs::write("/tmp/opencode/relget-narrow-fail-tree.txt", &tree)?;
        let png = session.take_screenshot().await?;
        std::fs::write("/tmp/opencode/relget-narrow-fail.png", png)?;
        return Err(error.into());
    }
    session
        .locate("//ListItem[contains(@name,'narrow/repo')]")
        .wait_for_hidden()
        .await?;
    let narrow_png = session.take_screenshot().await?;
    std::fs::write("/tmp/opencode/relget-gui-narrow.png", narrow_png)?;

    let back = session.locate("//Button[@name='Back']");
    if back.count().await? > 0 {
        back.click().await?;
        drop(back);
        session
            .locate("//ListItem[contains(@name,'narrow/repo')]")
            .wait_for_visible()
            .await?;
        println!("narrow back navigation works");
    } else {
        drop(back);
    }
    println!("narrow layout works");

    Arc::try_unwrap(session)
        .map_err(|_| "narrow session still shared")?
        .kill()
        .await?;

    println!("GUI E2E PASS");
    Ok(())
}

async fn start_session(
    runner: &Path,
    extra_env: Vec<(String, String)>,
    resolution: Option<&str>,
    video: Option<PathBuf>,
) -> Result<Arc<Session>, Box<dyn std::error::Error>> {
    let mut compositor = MutterCompositor::new();
    compositor.start(resolution, None).await?;
    let state = compositor.state().expect("state after start");
    let input = MutterInput::new(state.clone());
    let capture = MutterCapture::new(state);

    let session = Session::start(
        Box::new(compositor),
        Box::new(input),
        Box::new(capture),
        SessionConfig {
            command: runner.to_string_lossy().into_owned(),
            args: Vec::new(),
            cwd: None,
            app_name: "relget".into(),
            video_output: video,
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
    .await?;

    Ok(Arc::new(session))
}

fn releases_json(
    base_url: &str,
    arch: &str,
    size: u64,
    digest: &str,
    asset_prefix: &str,
    download_path: &str,
) -> String {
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
        "name": "{asset_prefix}-9.0.0-1.{arch}.rpm",
        "browser_download_url": "{base_url}{download_path}",
        "size": {size},
        "digest": "sha256:{digest}"
      }}
    ]
  }}
]"#
    )
}

fn tagged_release_json(base_url: &str, arch: &str, size: u64, digest: &str, tag: &str) -> String {
    format!(
        r#"{{
    "tag_name": "{tag}",
    "name": "{tag}",
    "published_at": "2026-05-01T00:00:00Z",
    "draft": false,
    "prerelease": false,
    "assets": [
      {{
        "name": "tool-{tag}-1.{arch}.rpm",
        "browser_download_url": "{base_url}/tool.rpm",
        "size": {size},
        "digest": "sha256:{digest}"
      }}
    ]
}}"#
    )
}

fn serve(listener: TcpListener, responses: Vec<Vec<u8>>) {
    for body in responses {
        let Ok((mut stream, _)) = listener.accept() else {
            return;
        };
        let mut request = [0u8; 8192];
        let _ = stream.read(&mut request);
        std::thread::sleep(Duration::from_millis(250));
        if body.len() > 512 * 1024 {
            std::thread::sleep(Duration::from_millis(600));
        }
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
