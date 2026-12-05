use std::path::{Path, PathBuf};
use std::process::Command;

use relget_core::rpm::{
    check_signature, query_installed, query_prefix, query_rpm_file, verify_rpm,
};

fn rpm_available() -> bool {
    Command::new("rpm")
        .arg("--version")
        .output()
        .map(|output| output.status.success())
        .unwrap_or(false)
}

#[test]
fn queries_installed_packages_on_the_host() {
    if !rpm_available() {
        eprintln!("skipping: rpm is not available");
        return;
    }

    let package = query_installed("bash")
        .expect("query should run")
        .expect("bash should be installed on a Fedora host");

    assert_eq!(package.name, "bash");
    assert!(!package.evr.version.is_empty());
    assert!(!package.arch.is_empty());
}

#[test]
fn queries_and_verifies_a_real_rpm_file() {
    if !rpm_available() {
        eprintln!("skipping: rpm is not available");
        return;
    }

    let Some(path) = find_cached_rpm() else {
        eprintln!("skipping: no cached rpm found");
        return;
    };

    let package = query_rpm_file(&path).expect("rpm -qp should parse");
    assert!(!package.name.is_empty());
    assert!(!package.evr.version.is_empty());

    let report = verify_rpm(&path, None).expect("verification should run");
    assert_eq!(report.sha256.len(), 64);

    let signature = check_signature(&path).expect("checksig should run");
    eprintln!("signature status for {}: {signature:?}", path.display());
}

#[test]
fn parses_a_real_rpm_prefix() {
    if !rpm_available() {
        eprintln!("skipping: rpm is not available");
        return;
    }

    let Some(path) = find_cached_rpm() else {
        eprintln!("skipping: no cached rpm found");
        return;
    };

    let bytes = std::fs::read(&path).expect("read cached rpm");
    let prefix = &bytes[..bytes.len().min(64 * 1024)];
    let package = query_prefix(prefix).expect("a 64 KiB prefix should parse");

    assert!(!package.name.is_empty());
    assert!(!package.evr.version.is_empty());
    assert!(query_prefix(b"this is not an rpm").is_err());
}

fn find_cached_rpm() -> Option<PathBuf> {
    for root in ["/var/cache/libdnf5", "/var/cache/dnf"] {
        if let Some(path) = walk(Path::new(root), 0) {
            return Some(path);
        }
    }
    None
}

fn walk(directory: &Path, depth: usize) -> Option<PathBuf> {
    if depth > 6 {
        return None;
    }

    for entry in std::fs::read_dir(directory).ok()?.flatten() {
        let path = entry.path();
        let file_type = entry.file_type().ok()?;

        if file_type.is_dir() {
            if let Some(found) = walk(&path, depth + 1) {
                return Some(found);
            }
        } else if path.extension().is_some_and(|extension| extension == "rpm") {
            return Some(path);
        }
    }

    None
}
