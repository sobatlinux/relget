use std::io::{BufRead, BufReader};
use std::process::{Command, ExitStatus, Output, Stdio};
use std::sync::mpsc;

use crate::error::{RelgetError, Result};

/// Run an external command with a stable, non-interactive environment.
pub fn run(program: &str, args: &[&str]) -> Result<Output> {
    run_with_env(program, args, &[])
}

/// Run a command with extra environment variables.
///
/// `LC_ALL`/`LANG` are forced to `C` after the caller's variables so output is
/// stable. Stdin is not inherited, so tools cannot block on a prompt.
pub fn run_with_env(program: &str, args: &[&str], envs: &[(&str, &str)]) -> Result<Output> {
    Command::new(program)
        .args(args)
        .envs(envs.iter().copied())
        .env("LC_ALL", "C")
        .env("LANG", "C")
        .output()
        .map_err(|error| RelgetError::PackageManager(format!("cannot run {program}: {error}")))
}

pub fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).trim().to_owned()
}

pub fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).trim().to_owned()
}

/// Captured output from a streamed command.
#[derive(Debug)]
pub struct StreamedOutput {
    pub status: ExitStatus,
    pub stdout: String,
    pub stderr: String,
}

enum StreamKind {
    Stdout,
    Stderr,
}

/// Run a command while forwarding each output line to `on_line`.
///
/// Both pipes are drained concurrently so a chatty child cannot deadlock.
pub fn run_streaming(
    program: &str,
    args: &[&str],
    envs: &[(&str, &str)],
    on_line: &mut dyn FnMut(&str),
) -> Result<StreamedOutput> {
    let mut command = Command::new(program);
    command
        .args(args)
        .envs(envs.iter().copied())
        .env("LC_ALL", "C")
        .env("LANG", "C")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let mut child = command
        .spawn()
        .map_err(|error| RelgetError::PackageManager(format!("cannot run {program}: {error}")))?;

    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| RelgetError::PackageManager("cannot capture child stdout".into()))?;
    let stderr = child
        .stderr
        .take()
        .ok_or_else(|| RelgetError::PackageManager("cannot capture child stderr".into()))?;

    let (sender, receiver) = mpsc::channel();
    let stdout_sender = sender.clone();

    let stdout_handle = std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines() {
            let Ok(line) = line else { break };
            if stdout_sender.send((StreamKind::Stdout, line)).is_err() {
                break;
            }
        }
    });
    let stderr_handle = std::thread::spawn(move || {
        for line in BufReader::new(stderr).lines() {
            let Ok(line) = line else { break };
            if sender.send((StreamKind::Stderr, line)).is_err() {
                break;
            }
        }
    });

    let mut stdout_text = String::new();
    let mut stderr_text = String::new();

    for (kind, line) in receiver {
        on_line(&line);
        match kind {
            StreamKind::Stdout => {
                stdout_text.push_str(&line);
                stdout_text.push('\n');
            }
            StreamKind::Stderr => {
                stderr_text.push_str(&line);
                stderr_text.push('\n');
            }
        }
    }

    let status = child.wait().map_err(|error| {
        RelgetError::PackageManager(format!("cannot wait for {program}: {error}"))
    })?;
    let _ = stdout_handle.join();
    let _ = stderr_handle.join();

    Ok(StreamedOutput {
        status,
        stdout: stdout_text.trim_end().to_owned(),
        stderr: stderr_text.trim_end().to_owned(),
    })
}

/// Run a command and require a successful exit, returning trimmed stdout.
pub fn run_checked(program: &str, args: &[&str]) -> Result<String> {
    let output = run(program, args)?;
    if !output.status.success() {
        return Err(RelgetError::PackageManager(format!(
            "{program} {} failed: {}",
            args.join(" "),
            stderr(&output)
        )));
    }
    Ok(stdout(&output))
}

/// Refuse to run the tool itself as root; only package operations escalate.
pub fn root_guard(euid: u32) -> Result<()> {
    if euid == 0 {
        return Err(RelgetError::Usage(
            "run relget as your normal user; it escalates only the package-manager operation"
                .into(),
        ));
    }
    Ok(())
}

pub fn ensure_not_root() -> Result<()> {
    // SAFETY: geteuid has no preconditions and cannot fail.
    root_guard(unsafe { libc::geteuid() } as u32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn script(directory: &std::path::Path, name: &str, body: &str) {
        let path = directory.join(name);
        std::fs::write(&path, body).unwrap();
        let mut permissions = std::fs::metadata(&path).unwrap().permissions();
        permissions.set_mode(0o755);
        std::fs::set_permissions(&path, permissions).unwrap();
    }

    #[test]
    fn forces_c_locale_and_captures_output() {
        let temp = tempfile::tempdir().unwrap();
        script(
            temp.path(),
            "fake",
            "#!/bin/sh\necho \"LC_ALL=$LC_ALL\"\necho err >&2\nexit 3\n",
        );
        let path = temp.path().to_str().unwrap();

        let output = run_with_env("fake", &[], &[("PATH", path)]).unwrap();

        assert_eq!(output.status.code(), Some(3));
        assert!(stdout(&output).contains("LC_ALL=C"));
        assert_eq!(stderr(&output), "err");
    }

    #[test]
    fn stdin_is_closed_so_tools_cannot_prompt() {
        let temp = tempfile::tempdir().unwrap();
        script(
            temp.path(),
            "fake",
            "#!/bin/sh\nif read line; then echo got-input; exit 9; fi\necho no-input\nexit 0\n",
        );
        let path = temp.path().to_str().unwrap();

        let output = run_with_env("fake", &[], &[("PATH", path)]).unwrap();

        assert!(output.status.success());
        assert_eq!(stdout(&output), "no-input");
    }

    #[test]
    fn root_guard_rejects_uid_zero_only() {
        assert!(root_guard(0).is_err());
        assert!(root_guard(1000).is_ok());
    }

    #[test]
    fn streaming_forwards_both_pipes_and_preserves_status() {
        let temp = tempfile::tempdir().unwrap();
        script(
            temp.path(),
            "fake",
            "#!/bin/sh\necho out1\necho err1 >&2\necho out2\nexit 3\n",
        );
        let path = temp.path().to_str().unwrap();
        let mut lines = Vec::new();

        let output = run_streaming("fake", &[], &[("PATH", path)], &mut |line| {
            lines.push(line.to_owned());
        })
        .unwrap();

        assert_eq!(output.status.code(), Some(3));
        assert!(output.stdout.contains("out1"));
        assert!(output.stdout.contains("out2"));
        assert_eq!(output.stderr, "err1");
        assert!(lines.iter().any(|line| line == "out1"));
        assert!(lines.iter().any(|line| line == "err1"));
    }
}
