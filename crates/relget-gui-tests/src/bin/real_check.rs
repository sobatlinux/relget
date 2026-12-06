use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use waydriver::{CompositorRuntime, Session, SessionConfig};
use waydriver_capture_mutter::MutterCapture;
use waydriver_compositor_mutter::MutterCompositor;
use waydriver_input_mutter::MutterInput;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let gui = manifest
        .join("../../target/debug/relget-gui")
        .canonicalize()?;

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
                command: gui.to_string_lossy().into_owned(),
                args: Vec::new(),
                cwd: None,
                app_name: "relget".into(),
                video_output: Some(PathBuf::from("/tmp/opencode/relget-real-check.webm")),
                video_bitrate: None,
                video_fps: None,
                prewarm_visual: false,
                visual_region_tuning: Default::default(),
                visual_text_tuning: Default::default(),
                visual_click_tuning: Default::default(),
                gsettings_isolated: false,
                xdg_isolated: false,
                extra_env: vec![("RUST_BACKTRACE".into(), "1".into())],
                capture_external_effects: false,
            },
        )
        .await?,
    );

    session
        .locate("//ListItem[contains(@name,'Euro-Office/DesktopEditors')]")
        .with_timeout(Duration::from_secs(30))
        .wait_for_present()
        .await?;
    session
        .locate("//ListItem[contains(@name,'Euro-Office/DesktopEditors')]")
        .click()
        .await?;
    println!("selected real EuroOffice entry");

    session.press_chord("Ctrl+Shift+r").await?;
    session
        .locate("//Label[contains(@name,'Check complete')]")
        .with_timeout(Duration::from_secs(180))
        .wait_for_present()
        .await?;
    println!("real check completed");

    let tree = session.dump_tree().await?;
    for line in tree.lines() {
        if line.contains("role=\"label\"")
            && (line.contains("up to date")
                || line.contains("update available")
                || line.contains("not installed")
                || line.contains("unknown"))
        {
            println!("{line}");
        }
    }

    let png = session.take_screenshot().await?;
    std::fs::write("/tmp/opencode/relget-real-check.png", png)?;

    Arc::try_unwrap(session)
        .map_err(|_| "session still shared")?
        .kill()
        .await?;

    println!("REAL CHECK PASS");
    Ok(())
}
