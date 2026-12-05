use crate::domain::HostProfile;
use crate::error::{RelgetError, Result};

/// Parse `/etc/os-release` contents and `uname -m` output into a host profile.
///
/// Kept pure so the detection rules can be tested without touching the host.
pub fn parse_host(os_release: &str, uname_machine: &str, rpm_ostree: bool) -> HostProfile {
    HostProfile {
        os_id: field(os_release, "ID").unwrap_or_default(),
        os_like: field(os_release, "ID_LIKE")
            .map(|value| value.split_whitespace().map(str::to_owned).collect())
            .unwrap_or_default(),
        arch: normalize_arch(uname_machine),
        rpm_ostree,
    }
}

/// Detect the running host from `/etc/os-release`, `uname -m`, and RPM-OSTree.
///
/// `RELGET_OS_RELEASE` and `RELGET_OSTREE` exist so tests can simulate other
/// hosts without touching the machine.
pub fn detect_host() -> Result<HostProfile> {
    let os_release_path = std::env::var("RELGET_OS_RELEASE")
        .unwrap_or_else(|_| "/etc/os-release".to_owned());
    let os_release = std::fs::read_to_string(os_release_path).unwrap_or_default();
    let machine = std::process::Command::new("uname")
        .arg("-m")
        .output()
        .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_owned())
        .unwrap_or_else(|_| std::env::consts::ARCH.to_owned());
    let rpm_ostree = std::env::var("RELGET_OSTREE")
        .map(|value| value != "0")
        .unwrap_or_else(|_| std::path::Path::new("/run/ostree-booted").exists());

    Ok(parse_host(&os_release, &machine, rpm_ostree))
}

/// Require the tools this MVP shells out to.
pub fn require_tools() -> Result<()> {
    for tool in ["dnf5", "rpm"] {
        let available = std::process::Command::new(tool)
            .arg("--version")
            .output()
            .map(|output| output.status.success())
            .unwrap_or(false);

        if !available {
            return Err(RelgetError::PackageManager(format!(
                "required tool `{tool}` was not found"
            )));
        }
    }
    Ok(())
}

fn field(contents: &str, key: &str) -> Option<String> {
    contents.lines().find_map(|line| {
        let (name, value) = line.split_once('=')?;
        if name.trim() != key {
            return None;
        }
        Some(
            value
                .trim()
                .trim_matches('"')
                .trim_matches('\'')
                .to_owned(),
        )
    })
}

fn normalize_arch(machine: &str) -> String {
    match machine.trim().to_ascii_lowercase().as_str() {
        "amd64" => "x86_64".into(),
        "arm64" => "aarch64".into(),
        other => other.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FEDORA: &str = r#"
NAME="Fedora Linux"
ID=fedora
VERSION_ID=45
"#;

    const UBUNTU: &str = r#"
NAME="Ubuntu"
ID=ubuntu
ID_LIKE=debian
"#;

    #[test]
    fn detects_fedora_x86_64() {
        let host = parse_host(FEDORA, "x86_64", false);
        assert!(host.is_fedora());
        assert!(host.is_traditional_fedora());
        assert_eq!(host.arch, "x86_64");
    }

    #[test]
    fn detects_fedora_aarch64() {
        let host = parse_host(FEDORA, "aarch64", false);
        assert!(host.is_traditional_fedora());
        assert_eq!(host.arch, "aarch64");
    }

    #[test]
    fn normalizes_common_architecture_aliases() {
        assert_eq!(parse_host(FEDORA, "amd64", false).arch, "x86_64");
        assert_eq!(parse_host(FEDORA, "arm64", false).arch, "aarch64");
    }

    #[test]
    fn detects_non_fedora() {
        let host = parse_host(UBUNTU, "x86_64", false);
        assert!(!host.is_fedora());
        assert!(!host.is_traditional_fedora());
    }

    #[test]
    fn detects_rpm_ostree_as_not_traditional() {
        let host = parse_host(FEDORA, "x86_64", true);
        assert!(host.is_fedora());
        assert!(!host.is_traditional_fedora());
    }
}
