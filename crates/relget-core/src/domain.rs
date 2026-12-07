use serde::{Deserialize, Serialize};

use crate::error::{RelgetError, Result};

/// A source of upstream releases.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SourceConfig {
    /// A GitHub repository, e.g. `owner/repo`.
    GitHub { owner: String, repo: String },
}

impl SourceConfig {
    pub fn github(owner: impl Into<String>, repo: impl Into<String>) -> Self {
        Self::GitHub {
            owner: owner.into(),
            repo: repo.into(),
        }
    }

    pub fn kind(&self) -> &'static str {
        match self {
            Self::GitHub { .. } => "github",
        }
    }

    /// Human-readable `owner/repo` slug.
    pub fn slug(&self) -> String {
        match self {
            Self::GitHub { owner, repo } => format!("{owner}/{repo}"),
        }
    }
}

/// How the tracked release is chosen from the upstream feed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReleaseStrategy {
    /// Newest release by publication time, optionally including prereleases.
    #[default]
    NewestByDate,
}

/// Per-application rules for release and asset selection.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SelectionPolicy {
    /// Whether prerelease versions may be selected.
    #[serde(default)]
    pub prereleases: bool,
    /// Optional exact release tag, or a prefix selector ending in `*`.
    #[serde(default)]
    pub tag: Option<String>,
    /// Optional regex that must match exactly one asset.
    #[serde(default)]
    pub asset_override: Option<String>,
    #[serde(default)]
    pub strategy: ReleaseStrategy,
}

impl SelectionPolicy {
    /// The prefix for a trailing-`*` selector.
    pub fn tag_prefix(&self) -> Option<&str> {
        self.tag.as_deref().and_then(|tag| tag.strip_suffix('*'))
    }

    pub fn is_tag_prefix(&self) -> bool {
        self.tag_prefix().is_some()
    }
}

/// Validate an exact tag or a trailing-`*` prefix selector.
pub fn validate_tag_selector(selector: &str) -> Result<()> {
    if selector.is_empty() {
        return Err(RelgetError::Usage("release tag must not be empty".into()));
    }
    if selector.chars().any(char::is_whitespace) {
        return Err(RelgetError::Usage(format!(
            "release tag must not contain whitespace: `{selector}`"
        )));
    }

    let stars = selector.matches('*').count();
    if stars == 0 {
        return Ok(());
    }
    if stars > 1 || !selector.ends_with('*') {
        return Err(RelgetError::Usage(format!(
            "tag selector `{selector}` may only use a single trailing `*`"
        )));
    }
    if selector.len() == 1 {
        return Err(RelgetError::Usage(
            "tag prefix before `*` must not be empty".into(),
        ));
    }

    Ok(())
}

/// A downloadable artifact attached to a release.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Asset {
    pub name: String,
    pub url: String,
    #[serde(default)]
    pub size: u64,
    /// Digest as published by the source, e.g. `sha256:...`.
    #[serde(default)]
    pub digest: Option<String>,
}

/// Metadata read from an RPM header without downloading the payload.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AssetMetadata {
    pub package_name: String,
    /// `epoch:version-release`.
    pub evr: String,
    pub arch: String,
    pub asset_size: u64,
    #[serde(default)]
    pub asset_digest: Option<String>,
    pub fetched_at: String,
}

/// A normalized upstream release.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Release {
    pub tag: String,
    #[serde(default)]
    pub name: Option<String>,
    /// RFC 3339 publication timestamp, when available.
    #[serde(default)]
    pub published_at: Option<String>,
    #[serde(default)]
    pub draft: bool,
    #[serde(default)]
    pub prerelease: bool,
    #[serde(default)]
    pub assets: Vec<Asset>,
}

impl Release {
    /// Version shown to the user, with a leading `v` removed.
    pub fn version(&self) -> &str {
        self.tag.strip_prefix('v').unwrap_or(&self.tag)
    }

    /// Whether the release may be selected at all.
    pub fn is_selectable(&self) -> bool {
        !self.draft
    }
}

/// Observed facts about the machine relget is running on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostProfile {
    /// `ID` from `/etc/os-release`.
    pub os_id: String,
    /// `ID_LIKE` from `/etc/os-release`.
    #[serde(default)]
    pub os_like: Vec<String>,
    /// Normalized machine architecture, e.g. `x86_64`.
    pub arch: String,
    /// True when booted into an RPM-OSTree/Atomic image.
    #[serde(default)]
    pub rpm_ostree: bool,
}

impl HostProfile {
    pub fn is_fedora(&self) -> bool {
        self.os_id.eq_ignore_ascii_case("fedora")
            || self
                .os_like
                .iter()
                .any(|family| family.eq_ignore_ascii_case("fedora"))
    }

    pub fn is_traditional_fedora(&self) -> bool {
        self.is_fedora() && !self.rpm_ostree
    }

    /// Refuse hosts this MVP cannot install on, before any download or change.
    pub fn ensure_supported(&self) -> Result<()> {
        if self.rpm_ostree {
            return Err(RelgetError::UnsupportedHost(
                "RPM-OSTree/Atomic hosts are not supported; relget targets traditional Fedora"
                    .into(),
            ));
        }
        if !self.is_fedora() {
            let host = if self.os_id.is_empty() {
                "this host"
            } else {
                self.os_id.as_str()
            };
            return Err(RelgetError::UnsupportedHost(format!(
                "{host} is not Fedora; relget currently supports traditional Fedora 41+"
            )));
        }
        Ok(())
    }
}

/// A package-tracked application in the user's catalog.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrackedApp {
    pub id: String,
    pub source: SourceConfig,
    #[serde(default)]
    pub policy: SelectionPolicy,
    /// Package name reported by the installed RPM, once known.
    #[serde(default)]
    pub package_name: Option<String>,
    /// Installed `epoch:version-release`, once known.
    #[serde(default)]
    pub installed_evr: Option<String>,
    /// Last upstream version seen during a check.
    #[serde(default)]
    pub upstream_version: Option<String>,
    /// Candidate RPM EVR used for the last exact comparison.
    #[serde(default)]
    pub candidate_evr: Option<String>,
    #[serde(default)]
    pub last_checked_at: Option<String>,
    /// HTTP validator stored for conditional requests.
    #[serde(default)]
    pub etag: Option<String>,
}

impl TrackedApp {
    /// `owner/repo` plus `#tag` when a tag is configured.
    pub fn display_name(&self) -> String {
        match self.policy.tag.as_deref() {
            Some(tag) => format!("{}#{tag}", self.source.slug()),
            None => self.source.slug(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn host(os_id: &str, rpm_ostree: bool) -> HostProfile {
        HostProfile {
            os_id: os_id.into(),
            os_like: Vec::new(),
            arch: "x86_64".into(),
            rpm_ostree,
        }
    }

    #[test]
    fn supported_host_accepts_traditional_fedora() {
        assert!(host("fedora", false).ensure_supported().is_ok());
    }

    #[test]
    fn supported_host_rejects_non_fedora_before_doing_work() {
        let error = host("ubuntu", false).ensure_supported().unwrap_err();
        assert!(matches!(error, RelgetError::UnsupportedHost(_)));
        assert!(error.to_string().contains("not Fedora"));
    }

    #[test]
    fn supported_host_rejects_rpm_ostree() {
        let error = host("fedora", true).ensure_supported().unwrap_err();
        assert!(matches!(error, RelgetError::UnsupportedHost(_)));
        assert!(error.to_string().contains("RPM-OSTree"));
    }

    #[test]
    fn id_like_fedora_is_accepted() {
        let profile = HostProfile {
            os_id: "centos".into(),
            os_like: vec!["rhel".into(), "fedora".into()],
            arch: "x86_64".into(),
            rpm_ostree: false,
        };
        assert!(profile.is_fedora());
    }

    #[test]
    fn validates_exact_and_prefix_tag_selectors() {
        assert!(validate_tag_selector("auth-v4").is_ok());
        assert!(validate_tag_selector("auth-v4*").is_ok());
        assert!(validate_tag_selector("auth-v4.4.27").is_ok());

        assert!(validate_tag_selector("").is_err());
        assert!(validate_tag_selector("*").is_err());
        assert!(validate_tag_selector("auth*v4").is_err());
        assert!(validate_tag_selector("auth**").is_err());
        assert!(validate_tag_selector("auth v4").is_err());
    }

    #[test]
    fn policy_reports_prefix_selectors() {
        let exact = SelectionPolicy {
            tag: Some("auth-v4.4.27".into()),
            ..SelectionPolicy::default()
        };
        assert!(!exact.is_tag_prefix());
        assert_eq!(exact.tag_prefix(), None);

        let prefix = SelectionPolicy {
            tag: Some("auth-v4*".into()),
            ..SelectionPolicy::default()
        };
        assert!(prefix.is_tag_prefix());
        assert_eq!(prefix.tag_prefix(), Some("auth-v4"));
    }
}

/// A recorded package installation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstallRecord {
    pub app_id: String,
    pub package_name: String,
    pub evr: String,
    #[serde(default)]
    pub rpm_path: Option<String>,
    #[serde(default)]
    pub transaction_id: Option<String>,
    pub sha256: String,
    pub installed_at: String,
}
