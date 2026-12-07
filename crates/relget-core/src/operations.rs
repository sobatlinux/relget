use serde::Serialize;

use crate::asset::select_asset;
use crate::dnf::{self, Dnf5, Escalation, InstallOutcome, InstallPlan, RemovalOutcome};
use crate::domain::{
    validate_tag_selector, Asset, AssetMetadata, HostProfile, InstallRecord, Release,
    SelectionPolicy, SourceConfig, TrackedApp,
};
use crate::download;
use crate::error::{RelgetError, Result};
use crate::host;
use crate::lock::StateLock;
use crate::paths::Paths;
use crate::progress::Progress;
use crate::rpm;
use crate::selection::select_release;
use crate::source::github::{parse_app_ref, GitHubClient};
use crate::state::State;
use crate::util::now_rfc3339;
use crate::version::{update_status, Evr, UpdateStatus};

/// A snapshot of one tracked app for a frontend.
#[derive(Debug, Clone, Serialize)]
pub struct AppSnapshot {
    pub app: TrackedApp,
    pub installed_version: Option<String>,
    pub status: UpdateStatus,
}

/// Result of checking one app.
#[derive(Debug, Clone, Serialize)]
pub struct CheckReport {
    pub id: String,
    pub source: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tag: Option<String>,
    pub upstream_version: String,
    pub installed_version: Option<String>,
    pub status: UpdateStatus,
    pub asset: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub warning: Option<String>,
}

/// A resolved release and asset, before downloading.
#[derive(Debug, Clone)]
pub struct ResolveReport {
    pub app: TrackedApp,
    pub release: Release,
    pub asset: Asset,
}

/// A downloaded and planned install, ready for confirmation.
#[derive(Debug, Clone)]
pub struct PreparedInstall {
    pub app: TrackedApp,
    pub plan: InstallPlan,
    pub asset_name: String,
    pub used_cache: bool,
    pub digest_changed: bool,
}

/// Shared operations used by the CLI and GUI.
pub struct Operations {
    state: State,
    paths: Paths,
    profile: HostProfile,
    client: GitHubClient,
    dnf: Dnf5,
}

impl Operations {
    /// Open a session: validate the host, acquire the state lock, and connect.
    pub fn open(paths: Paths, escalation: Escalation) -> Result<Self> {
        let profile = host::detect_host()?;
        profile.ensure_supported()?;
        host::require_tools()?;
        paths.ensure()?;

        let state = State::open(paths.db_path())?;
        let client = GitHubClient::from_env()?;
        let dnf = Dnf5::system(escalation);

        Ok(Self {
            state,
            paths,
            profile,
            client,
            dnf,
        })
    }

    fn lock(&self) -> Result<StateLock> {
        StateLock::acquire(self.paths.lock_path())
    }

    pub fn add_source(&mut self, input: &str, policy: SelectionPolicy) -> Result<TrackedApp> {
        let (source, inline_tag) = parse_app_ref(input)?;
        let mut policy = policy;
        policy.tag = merge_policy_tag(policy.tag.take(), inline_tag)?;
        if let Some(tag) = policy.tag.as_deref() {
            validate_tag_selector(tag)?;
        }
        let _lock = self.lock()?;

        if let Some(existing) = self
            .state
            .find_app_by_source_and_tag(&source, policy.tag.as_deref())?
        {
            return Err(RelgetError::Usage(format!(
                "{} is already tracked as {}",
                tracked_name(&source, policy.tag.as_deref()),
                existing.id
            )));
        }

        let app = new_app(source, policy);
        self.state.insert_app(&app)?;
        Ok(app)
    }

    pub fn list(&self) -> Result<Vec<AppSnapshot>> {
        let mut snapshots = Vec::new();

        for app in self.state.list_apps()? {
            let installed = installed_version(&app)?;
            let status = status_for(&app, installed.as_deref());
            snapshots.push(AppSnapshot {
                app,
                installed_version: installed,
                status,
            });
        }

        Ok(snapshots)
    }

    pub fn check(&mut self, needle: Option<&str>) -> Result<Vec<CheckReport>> {
        let apps = match needle {
            Some(needle) => vec![self.find_app(needle)?],
            None => self.state.list_apps()?,
        };
        let mut results = Vec::new();

        for app in apps {
            let fetched = self.fetch_releases(&app)?;
            let release = select_release(&fetched.releases, &app.policy)?;
            let asset = select_asset(release, &self.profile, &app.policy)?;
            let now = now_rfc3339();

            {
                let _lock = self.lock()?;
                if fetched.not_modified {
                    self.state.touch_checked(&app.id, &now)?;
                } else {
                    self.state.save_releases(
                        &app.id,
                        &fetched.releases,
                        fetched.etag.as_deref(),
                        &now,
                        Some(release.version()),
                    )?;
                }
            }

            let (metadata, warning) = match self.read_asset_metadata(&app, asset) {
                Ok(metadata) => (Some(metadata), None),
                Err(error) => (
                    None,
                    Some(format!(
                        "could not read RPM metadata: {error}; using the release tag (approximate)"
                    )),
                ),
            };

            let package_name = app.package_name.clone().or_else(|| {
                metadata
                    .as_ref()
                    .map(|metadata| metadata.package_name.clone())
            });
            let candidate_evr = metadata
                .as_ref()
                .map(|metadata| metadata.evr.clone())
                .or_else(|| {
                    Evr::parse(release.version())
                        .ok()
                        .map(|evr| evr.to_string())
                });

            let installed = match package_name.as_deref() {
                Some(name) => rpm::query_installed(name)?,
                None => None,
            };
            let installed_evr = installed.as_ref().map(|package| package.evr.to_string());

            let status = if package_name.is_none() {
                UpdateStatus::Unknown
            } else if let Some(installed) = &installed {
                match candidate_evr.as_deref() {
                    Some(candidate) => update_status(Some(&installed.evr), &Evr::parse(candidate)?),
                    None => UpdateStatus::Unknown,
                }
            } else {
                UpdateStatus::NotInstalled
            };

            {
                let _lock = self.lock()?;
                self.state.update_detection(
                    &app.id,
                    package_name.as_deref(),
                    installed_evr.as_deref(),
                    candidate_evr.as_deref(),
                )?;
            }

            results.push(CheckReport {
                id: app.id.clone(),
                source: app.source.slug(),
                tag: app.policy.tag.clone(),
                upstream_version: release.version().to_owned(),
                installed_version: installed_evr,
                status,
                asset: asset.name.clone(),
                warning,
            });
        }

        Ok(results)
    }

    pub fn resolve(&mut self, needle: &str) -> Result<ResolveReport> {
        let app = self.find_app(needle)?;
        let fetched = self.fetch_releases(&app)?;
        let release = select_release(&fetched.releases, &app.policy)?.clone();
        let asset = select_asset(&release, &self.profile, &app.policy)?.clone();

        Ok(ResolveReport {
            app,
            release,
            asset,
        })
    }

    pub fn prepare_install(
        &mut self,
        needle: &str,
        progress: &mut dyn Progress,
    ) -> Result<PreparedInstall> {
        let app = self.find_app(needle)?;
        let fetched = self.fetch_releases(&app)?;
        let release = select_release(&fetched.releases, &app.policy)?;
        let asset = select_asset(release, &self.profile, &app.policy)?;
        let now = now_rfc3339();

        {
            let _lock = self.lock()?;
            if fetched.not_modified {
                self.state.touch_checked(&app.id, &now)?;
            } else {
                self.state.save_releases(
                    &app.id,
                    &fetched.releases,
                    fetched.etag.as_deref(),
                    &now,
                    Some(release.version()),
                )?;
            }
        }

        let destination = self.paths.rpm_cache_dir().join(safe_file_name(&asset.name));
        let used_cache = cached_asset_matches(&destination, asset.digest.as_deref());

        if !used_cache {
            let total = if asset.size > 0 {
                Some(asset.size)
            } else {
                None
            };
            download::download_with_progress(&asset.url, &destination, total, progress)?;
        }

        let plan = dnf::install_plan(&destination, asset.digest.as_deref(), &self.dnf)?;

        let previous = self
            .state
            .previous_sha256(&app.id, &plan.package.evr.to_string())?;
        let digest_changed = rpm::digest_changed(previous.as_deref(), &plan.verification.sha256);

        let installed = rpm::query_installed(&plan.package.name)?;
        let installed_evr = installed.as_ref().map(|package| package.evr.to_string());
        {
            let _lock = self.lock()?;
            self.state.update_detection(
                &app.id,
                Some(&plan.package.name),
                installed_evr.as_deref(),
                Some(&plan.package.evr.to_string()),
            )?;
        }

        Ok(PreparedInstall {
            app,
            plan,
            asset_name: asset.name.clone(),
            used_cache,
            digest_changed,
        })
    }

    pub fn execute_install(
        &mut self,
        prepared: &PreparedInstall,
        progress: &mut dyn Progress,
    ) -> Result<InstallOutcome> {
        let outcome = self.dnf.execute(&prepared.plan, true, progress)?;

        let _lock = self.lock()?;
        self.state.record_install(&InstallRecord {
            app_id: prepared.app.id.clone(),
            package_name: outcome.package.name.clone(),
            evr: outcome.package.evr.to_string(),
            rpm_path: prepared.plan.rpm_path.to_str().map(str::to_owned),
            transaction_id: outcome.transaction_id.clone(),
            sha256: prepared.plan.verification.sha256.clone(),
            installed_at: now_rfc3339(),
        })?;

        Ok(outcome)
    }

    pub fn remove(&mut self, needle: &str, progress: &mut dyn Progress) -> Result<RemovalOutcome> {
        let app = self.find_app(needle)?;
        let Some(package) = app.package_name.clone() else {
            return Err(RelgetError::Usage(format!(
                "{} has no recorded package; use untrack instead",
                app.id
            )));
        };

        let outcome = self.dnf.remove(&package, true, progress)?;
        {
            let _lock = self.lock()?;
            self.state.delete_app(&app.id)?;
        }
        Ok(outcome)
    }

    pub fn untrack(&mut self, needle: &str) -> Result<TrackedApp> {
        let app = self.find_app(needle)?;
        let _lock = self.lock()?;
        self.state.delete_app(&app.id)?;
        Ok(app)
    }

    pub fn find_app(&self, needle: &str) -> Result<TrackedApp> {
        if let Some(app) = self.state.get_app(needle)? {
            return Ok(app);
        }

        let prefixed = format!("github:{needle}");
        if let Some(app) = self.state.get_app(&prefixed)? {
            return Ok(app);
        }

        if let Ok((source, tag)) = parse_app_ref(needle) {
            if let Some(app) = self
                .state
                .find_app_by_source_and_tag(&source, tag.as_deref())?
            {
                return Ok(app);
            }

            let tags: Vec<String> = self
                .state
                .list_apps()?
                .into_iter()
                .filter(|app| app.source == source)
                .filter_map(|app| app.policy.tag)
                .collect();
            if !tags.is_empty() {
                return Err(RelgetError::Usage(format!(
                    "no tracked application matches `{needle}`; tracked tags: {}",
                    tags.join(", ")
                )));
            }
        }

        for app in self.state.list_apps()? {
            if app.display_name() == needle || format!("github:{}", app.display_name()) == needle {
                return Ok(app);
            }
        }

        Err(RelgetError::Usage(format!(
            "no tracked application matches `{needle}`"
        )))
    }

    fn fetch_releases(&self, app: &TrackedApp) -> Result<Fetched> {
        let fetched = match app.policy.tag.as_deref() {
            Some(selector) if selector.ends_with('*') => {
                let prefix = selector.trim_end_matches('*');
                self.client
                    .fetch_release_prefix(&app.source, prefix, app.etag.as_deref())?
            }
            Some(tag) => self
                .client
                .fetch_release_by_tag(&app.source, tag, app.etag.as_deref())?,
            None => self
                .client
                .fetch_releases(&app.source, app.etag.as_deref())?,
        };

        if fetched.not_modified {
            let cached = self.state.load_releases(&app.id)?;
            if cached.is_empty() {
                return Err(RelgetError::Resolution(
                    "GitHub returned not-modified but there are no cached releases".into(),
                ));
            }
            return Ok(Fetched {
                releases: cached,
                etag: app.etag.clone(),
                not_modified: true,
            });
        }

        Ok(Fetched {
            releases: fetched.releases,
            etag: fetched.etag,
            not_modified: false,
        })
    }

    fn read_asset_metadata(&mut self, app: &TrackedApp, asset: &Asset) -> Result<AssetMetadata> {
        if let Some(metadata) = self.state.load_asset_metadata(&app.id, asset)? {
            return Ok(metadata);
        }

        let bytes = download::fetch_prefix(&asset.url, 256 * 1024)?;
        let package = match rpm::query_prefix(&bytes) {
            Ok(package) => package,
            Err(_) => {
                let larger = download::fetch_prefix(&asset.url, 1024 * 1024)?;
                rpm::query_prefix(&larger)?
            }
        };

        let metadata = AssetMetadata {
            package_name: package.name,
            evr: package.evr.to_string(),
            arch: package.arch,
            asset_size: asset.size,
            asset_digest: asset.digest.clone(),
            fetched_at: now_rfc3339(),
        };
        {
            let _lock = self.lock()?;
            self.state.save_asset_metadata(&app.id, asset, &metadata)?;
        }

        Ok(metadata)
    }
}

struct Fetched {
    releases: Vec<Release>,
    etag: Option<String>,
    not_modified: bool,
}

fn new_app(source: SourceConfig, policy: SelectionPolicy) -> TrackedApp {
    let id = match policy.tag.as_deref() {
        Some(tag) => format!("{}:{}#{}", source.kind(), source.slug(), tag),
        None => format!("{}:{}", source.kind(), source.slug()),
    };

    TrackedApp {
        id,
        source,
        policy,
        package_name: None,
        installed_evr: None,
        upstream_version: None,
        candidate_evr: None,
        last_checked_at: None,
        etag: None,
    }
}

fn merge_policy_tag(
    policy_tag: Option<String>,
    inline_tag: Option<String>,
) -> Result<Option<String>> {
    match (policy_tag, inline_tag) {
        (Some(left), Some(right)) if left != right => Err(RelgetError::Usage(format!(
            "conflicting release tags `{left}` and `{right}`"
        ))),
        (Some(tag), _) | (None, Some(tag)) => Ok(Some(tag)),
        (None, None) => Ok(None),
    }
}

fn tracked_name(source: &SourceConfig, tag: Option<&str>) -> String {
    match tag {
        Some(tag) => format!("{}#{tag}", source.slug()),
        None => source.slug(),
    }
}

fn installed_version(app: &TrackedApp) -> Result<Option<String>> {
    let Some(name) = &app.package_name else {
        return Ok(None);
    };
    Ok(rpm::query_installed(name)?.map(|package| package.evr.to_string()))
}

fn status_for(app: &TrackedApp, installed: Option<&str>) -> UpdateStatus {
    let Some(installed) = installed else {
        return if app.package_name.is_none() {
            UpdateStatus::Unknown
        } else {
            UpdateStatus::NotInstalled
        };
    };

    let Some(candidate) = app.candidate_evr.as_deref() else {
        return UpdateStatus::Unknown;
    };
    let (Ok(candidate), Ok(installed)) = (Evr::parse(candidate), Evr::parse(installed)) else {
        return UpdateStatus::Unknown;
    };

    update_status(Some(&installed), &candidate)
}

fn safe_file_name(name: &str) -> String {
    let base = name.rsplit('/').next().unwrap_or("").trim();
    if base.is_empty() || base == "." || base == ".." {
        "package.rpm".into()
    } else {
        base.to_owned()
    }
}

fn cached_asset_matches(path: &std::path::Path, expected_digest: Option<&str>) -> bool {
    if !path.is_file() {
        return false;
    }

    let Some(expected) = expected_digest else {
        return false;
    };
    let expected = expected.strip_prefix("sha256:").unwrap_or(expected);

    match rpm::sha256_file(path) {
        Ok(actual) => actual.eq_ignore_ascii_case(expected),
        Err(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_operations() -> Option<(tempfile::TempDir, Operations)> {
        let temp = tempfile::tempdir().ok()?;
        let paths = Paths::new(
            temp.path().join("data"),
            temp.path().join("config"),
            temp.path().join("cache"),
        );
        let operations = Operations::open(paths, Escalation::None).ok()?;
        Some((temp, operations))
    }

    #[test]
    fn adds_lists_finds_and_untracks_a_source() {
        let Some((_temp, mut operations)) = test_operations() else {
            eprintln!("skipping: host cannot run operations");
            return;
        };

        let app = operations
            .add_source("github:owner/repo", SelectionPolicy::default())
            .unwrap();
        assert_eq!(app.id, "github:owner/repo");

        let snapshots = operations.list().unwrap();
        assert_eq!(snapshots.len(), 1);
        assert_eq!(snapshots[0].app.id, app.id);

        assert_eq!(operations.find_app("owner/repo").unwrap().id, app.id);
        assert!(operations
            .add_source("owner/repo", SelectionPolicy::default())
            .is_err());

        let removed = operations.untrack("owner/repo").unwrap();
        assert_eq!(removed.id, app.id);
        assert!(operations.list().unwrap().is_empty());
    }

    #[test]
    fn rejects_malformed_sources() {
        let Some((_temp, mut operations)) = test_operations() else {
            eprintln!("skipping: host cannot run operations");
            return;
        };

        assert!(operations
            .add_source("owner", SelectionPolicy::default())
            .is_err());
    }

    #[test]
    fn adds_multiple_tags_for_the_same_source() {
        let Some((_temp, mut operations)) = test_operations() else {
            eprintln!("skipping: host cannot run operations");
            return;
        };

        let auth = operations
            .add_source("owner/repo#auth-v4", SelectionPolicy::default())
            .unwrap();
        let photos = operations
            .add_source("owner/repo#photos-v1", SelectionPolicy::default())
            .unwrap();

        assert_eq!(auth.id, "github:owner/repo#auth-v4");
        assert_eq!(photos.id, "github:owner/repo#photos-v1");
        assert_eq!(
            operations.find_app("owner/repo#auth-v4").unwrap().id,
            auth.id
        );
        assert_eq!(
            operations
                .find_app("github:owner/repo#photos-v1")
                .unwrap()
                .id,
            photos.id
        );
        assert!(operations
            .add_source("owner/repo#auth-v4", SelectionPolicy::default())
            .is_err());
    }

    #[test]
    fn rejects_conflicting_inline_and_policy_tags() {
        let Some((_temp, mut operations)) = test_operations() else {
            eprintln!("skipping: host cannot run operations");
            return;
        };

        let policy = SelectionPolicy {
            tag: Some("photos-v1".into()),
            ..SelectionPolicy::default()
        };
        let error = operations
            .add_source("owner/repo#auth-v4", policy)
            .unwrap_err();
        assert!(error.to_string().contains("conflicting release tags"));
    }

    #[test]
    fn status_uses_candidate_and_installed_values() {
        let app = TrackedApp {
            id: "github:owner/repo".into(),
            source: SourceConfig::github("owner", "repo"),
            policy: SelectionPolicy::default(),
            package_name: Some("tool".into()),
            installed_evr: Some("1.0-1".into()),
            upstream_version: Some("2.0".into()),
            candidate_evr: Some("2.0-1".into()),
            last_checked_at: None,
            etag: None,
        };

        assert_eq!(
            status_for(&app, Some("1.0-1")),
            UpdateStatus::UpdateAvailable
        );
        assert_eq!(status_for(&app, Some("2.0-1")), UpdateStatus::UpToDate);
        assert_eq!(status_for(&app, None), UpdateStatus::NotInstalled);
        assert_eq!(
            status_for(
                &TrackedApp {
                    package_name: None,
                    ..app.clone()
                },
                None
            ),
            UpdateStatus::Unknown
        );
    }
}
