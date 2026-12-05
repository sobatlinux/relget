use regex::Regex;

use crate::domain::{Asset, HostProfile, Release, SelectionPolicy};
use crate::error::{RelgetError, Result};

/// Pick the RPM asset for the host and policy.
///
/// An explicit override is applied first. Otherwise candidates must be RPMs,
/// match the host architecture (or be `noarch`), and not be source, debug, or
/// foreign-distribution builds.
pub fn select_asset<'a>(
    release: &'a Release,
    host: &HostProfile,
    policy: &SelectionPolicy,
) -> Result<&'a Asset> {
    if let Some(pattern) = &policy.asset_override {
        return select_with_override(release, pattern);
    }

    select_heuristic(release, &host.arch)
}

fn select_with_override<'a>(release: &'a Release, pattern: &str) -> Result<&'a Asset> {
    let regex = Regex::new(pattern)
        .map_err(|error| RelgetError::Usage(format!("invalid asset override regex: {error}")))?;

    let matches: Vec<&Asset> = release
        .assets
        .iter()
        .filter(|asset| regex.is_match(&asset.name))
        .collect();

    match matches.as_slice() {
        [asset] => {
            if !is_rpm(&asset.name) {
                return Err(RelgetError::Resolution(format!(
                    "asset override `{pattern}` selected a non-RPM asset: {}",
                    asset.name
                )));
            }
            Ok(asset)
        }
        [] => Err(RelgetError::Resolution(format!(
            "asset override `{pattern}` matched no assets; available: {}",
            available(&release.assets)
        ))),
        many => Err(RelgetError::Resolution(format!(
            "asset override `{pattern}` matched {} assets ({}); make it more specific",
            many.len(),
            many.iter()
                .map(|asset| asset.name.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        ))),
    }
}

fn select_heuristic<'a>(release: &'a Release, host_arch: &str) -> Result<&'a Asset> {
    let mut candidates: Vec<&Asset> = release
        .assets
        .iter()
        .filter(|asset| is_candidate(&asset.name, host_arch))
        .collect();

    if candidates.is_empty() {
        return Err(RelgetError::Resolution(format!(
            "no Fedora-compatible RPM found for {host_arch}; available: {}",
            available(&release.assets)
        )));
    }

    candidates.sort_by(|left, right| {
        distro_rank(&left.name)
            .cmp(&distro_rank(&right.name))
            .then_with(|| left.name.cmp(&right.name))
    });

    Ok(candidates[0])
}

fn is_candidate(name: &str, host_arch: &str) -> bool {
    is_rpm(name)
        && !is_source_package(name)
        && !is_debug_package(name)
        && !is_foreign_distro(name)
        && matches_arch(name, host_arch)
}

fn is_rpm(name: &str) -> bool {
    name.to_ascii_lowercase().ends_with(".rpm")
}

fn is_source_package(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.ends_with(".src.rpm") || lower.ends_with(".nosrc.rpm")
}

fn is_debug_package(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.contains("-debuginfo") || lower.contains("-debugsource")
}

fn is_foreign_distro(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    if ["rhel", "centos", "suse", "opensuse"]
        .iter()
        .any(|marker| lower.contains(marker))
    {
        return true;
    }

    let has_el_token = tokens(&lower).any(|token| {
        token.len() > 2
            && token.starts_with("el")
            && token[2..].chars().all(|character| character.is_ascii_digit())
    });
    has_el_token
}

fn matches_arch(name: &str, host_arch: &str) -> bool {
    let host_arch = host_arch.to_ascii_lowercase();
    let lower = name.to_ascii_lowercase();

    contains_arch(&lower, &host_arch)
        || contains_arch(&lower, "noarch")
        || arch_aliases(&host_arch)
            .iter()
            .any(|alias| contains_arch(&lower, alias))
}

/// Vendor RPMs often use Debian-style architecture names.
fn arch_aliases(host_arch: &str) -> &'static [&'static str] {
    match host_arch {
        "x86_64" => &["amd64", "x64"],
        "aarch64" => &["arm64"],
        _ => &[],
    }
}

/// Match an architecture token at a non-alphanumeric boundary.
///
/// Unlike the general tokenizer this keeps `_` inside the match, so `x86_64`
/// is found whole while `_amd64` still counts as a boundary.
fn contains_arch(text: &str, arch: &str) -> bool {
    if arch.is_empty() {
        return false;
    }

    let bytes = text.as_bytes();
    let mut start = 0;

    while let Some(index) = text[start..].find(arch) {
        let absolute = start + index;
        let before_ok =
            absolute == 0 || !bytes[absolute - 1].is_ascii_alphanumeric();
        let after = absolute + arch.len();
        let after_ok = after == bytes.len() || !bytes[after].is_ascii_alphanumeric();

        if before_ok && after_ok {
            return true;
        }

        start = absolute + 1;
    }

    false
}

fn distro_rank(name: &str) -> u8 {
    let lower = name.to_ascii_lowercase();
    let fedora_tagged = lower.contains("fedora")
        || tokens(&lower).any(|token| {
            token.len() > 2
                && token.starts_with("fc")
                && token[2..].chars().all(|character| character.is_ascii_digit())
        });

    if fedora_tagged {
        0
    } else {
        1
    }
}

/// Split a filename into alphanumeric tokens.
fn tokens(text: &str) -> impl Iterator<Item = &str> {
    text.split(|character: char| !character.is_ascii_alphanumeric())
        .filter(|token| !token.is_empty())
}

fn available(assets: &[Asset]) -> String {
    if assets.is_empty() {
        "no assets".to_owned()
    } else {
        assets
            .iter()
            .map(|asset| asset.name.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn host(arch: &str) -> HostProfile {
        HostProfile {
            os_id: "fedora".into(),
            os_like: Vec::new(),
            arch: arch.into(),
            rpm_ostree: false,
        }
    }

    fn release(names: &[&str]) -> Release {
        Release {
            tag: "v1.0.0".into(),
            name: None,
            published_at: None,
            draft: false,
            prerelease: false,
            assets: names
                .iter()
                .map(|name| Asset {
                    name: (*name).to_owned(),
                    url: format!("https://example.com/{name}"),
                    size: 1,
                    digest: None,
                })
                .collect(),
        }
    }

    fn policy() -> SelectionPolicy {
        SelectionPolicy::default()
    }

    #[test]
    fn selects_the_host_architecture_and_ignores_others() {
        let release = release(&[
            "tool-1.0.0-1.aarch64.rpm",
            "tool-1.0.0-1.src.rpm",
            "tool-1.0.0-1.x86_64.rpm",
            "tool-debuginfo-1.0.0-1.x86_64.rpm",
            "tool-debugsource-1.0.0-1.x86_64.rpm",
        ]);

        let selected = select_asset(&release, &host("x86_64"), &policy()).unwrap();

        assert_eq!(selected.name, "tool-1.0.0-1.x86_64.rpm");
    }

    #[test]
    fn accepts_noarch_when_no_arch_specific_rpm_exists() {
        let release = release(&["tool-data-1.0.0-1.noarch.rpm"]);
        let selected = select_asset(&release, &host("x86_64"), &policy()).unwrap();

        assert_eq!(selected.name, "tool-data-1.0.0-1.noarch.rpm");
    }

    #[test]
    fn accepts_vendor_architecture_aliases() {
        let rpm = release(&["gh_2.62.0_linux_amd64.rpm"]);
        let selected = select_asset(&rpm, &host("x86_64"), &policy()).unwrap();
        assert_eq!(selected.name, "gh_2.62.0_linux_amd64.rpm");

        let rpm = release(&["tool_linux_arm64.rpm"]);
        let selected = select_asset(&rpm, &host("aarch64"), &policy()).unwrap();
        assert_eq!(selected.name, "tool_linux_arm64.rpm");
    }

    #[test]
    fn selects_aarch64_on_aarch64_hosts() {
        let release = release(&[
            "tool-1.0.0-1.x86_64.rpm",
            "tool-1.0.0-1.aarch64.rpm",
        ]);
        let selected = select_asset(&release, &host("aarch64"), &policy()).unwrap();

        assert_eq!(selected.name, "tool-1.0.0-1.aarch64.rpm");
    }

    #[test]
    fn rejects_foreign_distribution_builds() {
        let release = release(&[
            "tool-1.0.0-1.el9.x86_64.rpm",
            "tool-1.0.0-1.suse.x86_64.rpm",
        ]);

        let error = select_asset(&release, &host("x86_64"), &policy()).unwrap_err();

        let message = error.to_string();
        assert!(message.contains("el9"));
        assert!(message.contains("suse"));
    }

    #[test]
    fn prefers_fedora_tagged_then_generic_then_lexicographic() {
        let assets = [
            "tool-1.0.0-1.x86_64.rpm",
            "tool-1.0.0-1.fc41.x86_64.rpm",
        ];
        let forward = release(&assets);
        let first = select_asset(&forward, &host("x86_64"), &policy())
            .unwrap()
            .name
            .clone();
        assert_eq!(first, "tool-1.0.0-1.fc41.x86_64.rpm");

        let reversed_assets = [assets[1], assets[0]];
        let reversed = release(&reversed_assets);
        let second = select_asset(&reversed, &host("x86_64"), &policy())
            .unwrap()
            .name
            .clone();
        assert_eq!(second, first);
    }

    #[test]
    fn tie_break_is_stable_for_same_rank() {
        let assets = [
            "tool-1.0.0-1.x86_64.rpm",
            "another-tool-1.0.0-1.x86_64.rpm",
        ];
        let forward = release(&assets);
        let first = select_asset(&forward, &host("x86_64"), &policy())
            .unwrap()
            .name
            .clone();

        let reversed_assets = [assets[1], assets[0]];
        let reversed = release(&reversed_assets);
        let second = select_asset(&reversed, &host("x86_64"), &policy())
            .unwrap()
            .name
            .clone();

        assert_eq!(first, second);
        assert_eq!(first, "another-tool-1.0.0-1.x86_64.rpm");
    }

    #[test]
    fn override_selects_one_asset_regardless_of_host_arch() {
        let release = release(&[
            "tool-1.0.0-1.x86_64.rpm",
            "tool-1.0.0-1.aarch64.rpm",
        ]);
        let policy = SelectionPolicy {
            asset_override: Some("aarch64".into()),
            ..SelectionPolicy::default()
        };

        let selected = select_asset(&release, &host("x86_64"), &policy).unwrap();

        assert_eq!(selected.name, "tool-1.0.0-1.aarch64.rpm");
    }

    #[test]
    fn override_with_no_match_lists_available_assets() {
        let release = release(&["tool-1.0.0-1.x86_64.rpm"]);
        let policy = SelectionPolicy {
            asset_override: Some("s390x".into()),
            ..SelectionPolicy::default()
        };

        let error = select_asset(&release, &host("x86_64"), &policy).unwrap_err();

        assert!(error.to_string().contains("tool-1.0.0-1.x86_64.rpm"));
    }

    #[test]
    fn override_with_multiple_matches_is_an_error() {
        let release = release(&[
            "tool-1.0.0-1.x86_64.rpm",
            "tool-1.0.0-2.x86_64.rpm",
        ]);
        let policy = SelectionPolicy {
            asset_override: Some("tool".into()),
            ..SelectionPolicy::default()
        };

        let error = select_asset(&release, &host("x86_64"), &policy).unwrap_err();

        assert!(error.to_string().contains("matched 2 assets"));
    }

    #[test]
    fn invalid_override_regex_is_a_usage_error() {
        let release = release(&["tool-1.0.0-1.x86_64.rpm"]);
        let policy = SelectionPolicy {
            asset_override: Some("[".into()),
            ..SelectionPolicy::default()
        };

        let error = select_asset(&release, &host("x86_64"), &policy).unwrap_err();

        assert!(matches!(error, RelgetError::Usage(_)));
    }
}
