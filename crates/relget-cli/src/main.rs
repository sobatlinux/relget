use std::io::{self, IsTerminal, Write};
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use serde::Serialize;
use serde_json::json;

use relget_core::asset::select_asset;
use relget_core::cache::{clean as clean_cache, inspect as inspect_cache, CacheReport};
use relget_core::dnf::{self, Dnf5, PlanAction};
use relget_core::domain::{
    Asset, AssetMetadata, HostProfile, InstallRecord, SelectionPolicy, SourceConfig, TrackedApp,
};
use relget_core::download;
use relget_core::error::{RelgetError, Result};
use relget_core::host;
use relget_core::lock::StateLock;
use relget_core::paths::Paths;
use relget_core::progress::{NoProgress, Progress};
use relget_core::rpm;
use relget_core::selection::select_release;
use relget_core::source::github::GitHubClient;
use relget_core::state::State;
use relget_core::util::now_rfc3339;
use relget_core::version::{update_status, Evr, UpdateStatus};

#[derive(Parser)]
#[command(
    name = "relget",
    version,
    about = "Track upstream GitHub releases and install the matching Fedora RPM through dnf5"
)]
struct Cli {
    #[command(subcommand)]
    command: CliCommand,
}

#[derive(Subcommand)]
enum CliCommand {
    /// Track a GitHub repository
    Add {
        /// GitHub repository (`owner/repo`, `github:owner/repo`, or a github.com URL)
        source: String,
        /// Regex matching exactly one asset name
        #[arg(long)]
        asset: Option<String>,
        /// Allow prerelease versions
        #[arg(long)]
        prerelease: bool,
        #[arg(long)]
        json: bool,
    },
    /// Add a source if needed, then install or upgrade it
    Install {
        /// GitHub repository or an already-tracked app
        target: String,
        /// Regex matching exactly one asset (only when adding a new source)
        #[arg(long)]
        asset: Option<String>,
        /// Allow prerelease versions (only when adding a new source)
        #[arg(long)]
        prerelease: bool,
        /// Do not ask for confirmation
        #[arg(long)]
        yes: bool,
        #[arg(long)]
        json: bool,
    },
    /// List tracked applications
    List {
        #[arg(long)]
        json: bool,
    },
    /// Show the release and RPM asset that would be used
    Resolve {
        app: String,
        #[arg(long)]
        json: bool,
    },
    /// Check tracked applications for upstream updates
    Check {
        app: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// Install or upgrade tracked applications
    Upgrade {
        app: Option<String>,
        /// Do not ask for confirmation
        #[arg(long)]
        yes: bool,
        #[arg(long)]
        json: bool,
    },
    /// Uninstall an application and forget it
    Remove {
        app: String,
        /// Do not ask for confirmation
        #[arg(long)]
        yes: bool,
        #[arg(long)]
        json: bool,
    },
    /// Inspect or clean the downloaded RPM cache
    Cache {
        #[command(subcommand)]
        action: CacheAction,
    },
    /// Stop tracking an application without uninstalling it
    Untrack { app: String },
}

#[derive(Subcommand)]
enum CacheAction {
    /// Show cached file count and size
    List {
        #[arg(long)]
        json: bool,
    },
    /// Remove cached RPM and partial-download files
    Clean {
        #[arg(long)]
        json: bool,
    },
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::from(error.exit_code() as u8)
        }
    }
}

fn run() -> Result<()> {
    let cli = Cli::parse();

    let profile = host::detect_host()?;
    profile.ensure_supported()?;
    host::require_tools()?;

    let paths = Paths::resolve()?;
    paths.ensure()?;

    let _lock = StateLock::acquire(paths.lock_path())?;
    let mut state = State::open(paths.db_path())?;

    match cli.command {
        CliCommand::Add {
            source,
            asset,
            prerelease,
            json: as_json,
        } => add(&mut state, &source, asset, prerelease, as_json),
        CliCommand::Install {
            target,
            asset,
            prerelease,
            yes,
            json: as_json,
        } => install(
            &mut state, &paths, &profile, &target, asset, prerelease, yes, as_json,
        ),
        CliCommand::List { json: as_json } => list(&state, as_json),
        CliCommand::Resolve { app, json: as_json } => resolve(&state, &profile, &app, as_json),
        CliCommand::Check { app, json: as_json } => {
            check(&mut state, &profile, app.as_deref(), as_json)
        }
        CliCommand::Upgrade {
            app,
            yes,
            json: as_json,
        } => upgrade(&mut state, &paths, &profile, app.as_deref(), yes, as_json),
        CliCommand::Remove {
            app,
            yes,
            json: as_json,
        } => remove(&mut state, &app, yes, as_json),
        CliCommand::Cache { action } => cache_command(&paths, action),
        CliCommand::Untrack { app } => untrack(&mut state, &app),
    }
}

fn cache_command(paths: &Paths, action: CacheAction) -> Result<()> {
    match action {
        CacheAction::List { json } => {
            let report = inspect_cache(&paths.rpm_cache_dir())?;
            print_cache_report(&report, json, "cached")
        }
        CacheAction::Clean { json } => {
            let report = clean_cache(&paths.rpm_cache_dir())?;
            print_cache_report(&report, json, "removed")
        }
    }
}

fn print_cache_report(report: &CacheReport, json: bool, label: &str) -> Result<()> {
    if json {
        return print_json(report);
    }

    println!(
        "{label} {} files, {}",
        report.files,
        human_size(report.bytes)
    );
    Ok(())
}

fn add(
    state: &mut State,
    input: &str,
    asset_override: Option<String>,
    prereleases: bool,
    as_json: bool,
) -> Result<()> {
    let source = parse_github_source(input)?;

    if let Some(existing) = state.find_app_by_source(&source)? {
        return Err(RelgetError::Usage(format!(
            "{} is already tracked as {}",
            source.slug(),
            existing.id
        )));
    }

    let app = new_app(source, asset_override, prereleases);
    state.insert_app(&app)?;
    let id = app.id;

    if as_json {
        print_json(&json!({ "id": id, "tracked": true }))
    } else {
        println!("tracked {id}");
        println!("next: relget resolve {id}");
        println!("      relget upgrade {id}");
        Ok(())
    }
}

fn new_app(source: SourceConfig, asset_override: Option<String>, prereleases: bool) -> TrackedApp {
    let id = format!("{}:{}", source.kind(), source.slug());

    TrackedApp {
        id,
        source,
        policy: SelectionPolicy {
            prereleases,
            asset_override,
            ..SelectionPolicy::default()
        },
        package_name: None,
        installed_evr: None,
        upstream_version: None,
        candidate_evr: None,
        last_checked_at: None,
        etag: None,
    }
}

#[allow(clippy::too_many_arguments)]
fn install(
    state: &mut State,
    paths: &Paths,
    profile: &HostProfile,
    target: &str,
    asset_override: Option<String>,
    prereleases: bool,
    yes: bool,
    json: bool,
) -> Result<()> {
    let (app, created) = match lookup_app(state, target)? {
        Some(app) => {
            if asset_override.is_some() || prereleases {
                eprintln!(
                    "note: {} is already tracked; ignoring --asset/--prerelease",
                    app.id
                );
            }
            (app, false)
        }
        None => {
            let source = parse_github_source(target)?;
            match state.find_app_by_source(&source)? {
                Some(app) => (app, false),
                None => {
                    let app = new_app(source, asset_override, prereleases);
                    state.insert_app(&app)?;
                    (app, true)
                }
            }
        }
    };

    let mut progress = progress_for(json);

    match install_app(state, paths, profile, &app, yes, &mut *progress, json) {
        Ok(result) => {
            if created && matches!(&result, UpgradeResult::Skipped { .. }) {
                state.delete_app(&app.id)?;
                if !json {
                    println!("not installed; removed tracking for {}", app.id);
                }
            }

            if json {
                print_json(&upgrade_outcome(&app.id, &result))
            } else {
                Ok(())
            }
        }
        Err(error) => {
            if created {
                let _ = state.delete_app(&app.id);
                eprintln!(
                    "note: removed tracking for {} because the install did not complete",
                    app.id
                );
            }
            Err(error)
        }
    }
}

fn install_app(
    state: &mut State,
    paths: &Paths,
    profile: &HostProfile,
    app: &TrackedApp,
    yes: bool,
    progress: &mut dyn Progress,
    quiet: bool,
) -> Result<UpgradeResult> {
    let client = GitHubClient::from_env()?;
    let dnf = Dnf5::system();
    upgrade_one(
        state, paths, profile, &client, &dnf, app, yes, progress, quiet,
    )
}

fn progress_for(json: bool) -> Box<dyn Progress> {
    if json {
        Box::new(NoProgress)
    } else {
        Box::new(StderrProgress::new())
    }
}

struct StderrProgress {
    interactive: bool,
    last_percent: Option<u64>,
    last_bytes: u64,
    finished: bool,
}

impl StderrProgress {
    fn new() -> Self {
        Self {
            interactive: io::stderr().is_terminal(),
            last_percent: None,
            last_bytes: 0,
            finished: false,
        }
    }
}

impl Progress for StderrProgress {
    fn download(&mut self, downloaded: u64, total: Option<u64>) {
        if self.finished {
            return;
        }

        if let Some(total) = total.filter(|total| *total > 0) {
            let percent = (downloaded.saturating_mul(100) / total).min(100);

            if self.interactive {
                if self.last_percent != Some(percent) || downloaded >= total {
                    eprint!(
                        "\r  download {percent:>3}% ({} / {})",
                        human_size(downloaded),
                        human_size(total)
                    );
                    self.last_percent = Some(percent);
                }
                if downloaded >= total {
                    eprintln!();
                    self.finished = true;
                }
            } else {
                let step = percent / 10;
                if self.last_percent != Some(step) || downloaded >= total {
                    eprintln!(
                        "  download {percent:>3}% ({} / {})",
                        human_size(downloaded),
                        human_size(total)
                    );
                    self.last_percent = Some(step);
                }
                if downloaded >= total {
                    self.finished = true;
                }
            }
        } else if self.last_bytes == 0 || downloaded.saturating_sub(self.last_bytes) >= 1024 * 1024
        {
            eprintln!("  downloaded {}", human_size(downloaded));
            self.last_bytes = downloaded;
        }
    }

    fn transaction_line(&mut self, line: &str) {
        eprintln!("{line}");
    }
}

#[derive(Serialize)]
struct AppView {
    id: String,
    source: String,
    upstream_version: Option<String>,
    installed_version: Option<String>,
    last_checked_at: Option<String>,
    status: String,
}

fn list(state: &State, as_json: bool) -> Result<()> {
    let mut views = Vec::new();

    for app in state.list_apps()? {
        let installed = installed_version(&app)?;
        let status = status_for(&app, installed.as_deref());
        views.push(AppView {
            id: app.id.clone(),
            source: app.source.slug(),
            upstream_version: app.upstream_version.clone(),
            installed_version: installed,
            last_checked_at: app.last_checked_at.clone(),
            status,
        });
    }

    if as_json {
        return print_json(&views);
    }

    if views.is_empty() {
        println!("no tracked applications");
        return Ok(());
    }

    for view in views {
        let installed = view
            .installed_version
            .as_deref()
            .unwrap_or(if view.status == "unknown" {
                "unknown"
            } else {
                "not installed"
            });
        println!(
            "{}  {}  upstream {}  installed {}  checked {}",
            view.id,
            view.status,
            view.upstream_version.as_deref().unwrap_or("unknown"),
            installed,
            view.last_checked_at.as_deref().unwrap_or("never")
        );
    }

    Ok(())
}

fn resolve(state: &State, profile: &HostProfile, needle: &str, as_json: bool) -> Result<()> {
    let app = find_app(state, needle)?;
    let client = GitHubClient::from_env()?;
    let fetched = fetch_releases(&client, state, &app)?;
    let release = select_release(&fetched.releases, &app.policy)?;
    let asset = select_asset(release, profile, &app.policy)?;

    if as_json {
        return print_json(&json!({
            "app": app.id,
            "release": release,
            "asset": asset,
        }));
    }

    println!("app:     {}", app.id);
    println!(
        "release: {} ({})",
        release.tag,
        release.published_at.as_deref().unwrap_or("unknown date")
    );
    println!("asset:   {}", asset.name);
    println!("url:     {}", asset.url);
    println!("size:    {}", human_size(asset.size));
    println!(
        "digest:  {}",
        if asset.digest.is_some() {
            "published"
        } else {
            "not published"
        }
    );

    Ok(())
}

#[derive(Serialize)]
struct CheckResult {
    id: String,
    source: String,
    upstream_version: String,
    installed_version: Option<String>,
    status: UpdateStatus,
    asset: String,
}

fn read_asset_metadata(
    state: &mut State,
    app: &TrackedApp,
    asset: &Asset,
) -> Result<AssetMetadata> {
    if let Some(metadata) = state.load_asset_metadata(&app.id, asset)? {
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
    state.save_asset_metadata(&app.id, asset, &metadata)?;

    Ok(metadata)
}

fn check(
    state: &mut State,
    profile: &HostProfile,
    needle: Option<&str>,
    as_json: bool,
) -> Result<()> {
    let apps = select_apps(state, needle)?;

    if apps.is_empty() {
        if as_json {
            return print_json(&Vec::<CheckResult>::new());
        }
        println!("no tracked applications");
        return Ok(());
    }

    let client = GitHubClient::from_env()?;
    let mut results = Vec::new();

    for app in apps {
        let fetched = fetch_releases(&client, state, &app)?;
        let release = select_release(&fetched.releases, &app.policy)?;
        let asset = select_asset(release, profile, &app.policy)?;
        let now = now_rfc3339();

        if fetched.not_modified {
            state.touch_checked(&app.id, &now)?;
        } else {
            state.save_releases(
                &app.id,
                &fetched.releases,
                fetched.etag.as_deref(),
                &now,
                Some(release.version()),
            )?;
        }

        let metadata = match read_asset_metadata(state, &app, asset) {
            Ok(metadata) => Some(metadata),
            Err(error) => {
                eprintln!(
                    "warning: {}: could not read RPM metadata: {error}; using the release tag (approximate)",
                    app.id
                );
                None
            }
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

        state.update_detection(
            &app.id,
            package_name.as_deref(),
            installed_evr.as_deref(),
            candidate_evr.as_deref(),
        )?;

        results.push(CheckResult {
            id: app.id.clone(),
            source: app.source.slug(),
            upstream_version: release.version().to_owned(),
            installed_version: installed_evr,
            status,
            asset: asset.name.clone(),
        });
    }

    if as_json {
        return print_json(&results);
    }

    for result in results {
        let status = match result.status {
            UpdateStatus::NotInstalled => "not installed",
            UpdateStatus::UpToDate => "up to date",
            UpdateStatus::UpdateAvailable => "update available",
            UpdateStatus::Unknown => "unknown",
        };
        println!(
            "{}  {}  upstream {}  installed {}",
            result.id,
            status,
            result.upstream_version,
            result
                .installed_version
                .as_deref()
                .unwrap_or("not installed")
        );
    }

    Ok(())
}

fn upgrade(
    state: &mut State,
    paths: &Paths,
    profile: &HostProfile,
    needle: Option<&str>,
    yes: bool,
    json: bool,
) -> Result<()> {
    let apps = select_apps(state, needle)?;

    if apps.is_empty() {
        if json {
            return print_json(&Vec::<MutationOutcome>::new());
        }
        println!("no tracked applications");
        return Ok(());
    }

    let client = GitHubClient::from_env()?;
    let dnf = Dnf5::system();
    let mut progress = progress_for(json);
    let mut outcomes = Vec::new();
    let mut failures = 0;

    for app in apps {
        match upgrade_one(
            state,
            paths,
            profile,
            &client,
            &dnf,
            &app,
            yes,
            &mut *progress,
            json,
        ) {
            Ok(result) => outcomes.push(upgrade_outcome(&app.id, &result)),
            Err(error) => {
                eprintln!("error: {}: {error}", app.id);
                failures += 1;
            }
        }
    }

    if json {
        print_json(&outcomes)?;
    }

    if failures > 0 {
        return Err(RelgetError::PackageManager(format!(
            "{failures} application(s) failed"
        )));
    }

    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum UpgradeResult {
    Installed {
        action: PlanAction,
        package: String,
        evr: String,
        transaction_id: Option<String>,
    },
    UpToDate {
        package: String,
        evr: String,
    },
    Skipped {
        package: String,
        evr: String,
    },
}

#[derive(Serialize)]
struct MutationOutcome {
    id: String,
    action: String,
    package: Option<String>,
    evr: Option<String>,
    transaction_id: Option<String>,
}

fn upgrade_outcome(id: &str, result: &UpgradeResult) -> MutationOutcome {
    match result {
        UpgradeResult::Installed {
            action,
            package,
            evr,
            transaction_id,
        } => MutationOutcome {
            id: id.to_owned(),
            action: match action {
                PlanAction::Install => "installed",
                PlanAction::Upgrade => "upgraded",
                PlanAction::UpToDate => "up_to_date",
            }
            .to_owned(),
            package: Some(package.clone()),
            evr: Some(evr.clone()),
            transaction_id: transaction_id.clone(),
        },
        UpgradeResult::UpToDate { package, evr } => MutationOutcome {
            id: id.to_owned(),
            action: "up_to_date".into(),
            package: Some(package.clone()),
            evr: Some(evr.clone()),
            transaction_id: None,
        },
        UpgradeResult::Skipped { package, evr } => MutationOutcome {
            id: id.to_owned(),
            action: "skipped".into(),
            package: Some(package.clone()),
            evr: Some(evr.clone()),
            transaction_id: None,
        },
    }
}

#[allow(clippy::too_many_arguments)]
fn upgrade_one(
    state: &mut State,
    paths: &Paths,
    profile: &HostProfile,
    client: &GitHubClient,
    dnf: &Dnf5,
    app: &TrackedApp,
    yes: bool,
    progress: &mut dyn Progress,
    quiet: bool,
) -> Result<UpgradeResult> {
    let fetched = fetch_releases(client, state, app)?;
    let release = select_release(&fetched.releases, &app.policy)?;
    let asset = select_asset(release, profile, &app.policy)?;
    let now = now_rfc3339();

    if fetched.not_modified {
        state.touch_checked(&app.id, &now)?;
    } else {
        state.save_releases(
            &app.id,
            &fetched.releases,
            fetched.etag.as_deref(),
            &now,
            Some(release.version()),
        )?;
    }

    let destination = paths.rpm_cache_dir().join(safe_file_name(&asset.name));
    if cached_asset_matches(&destination, asset.digest.as_deref()) {
        if !quiet {
            println!("{}: using cached {}", app.id, destination.display());
        }
    } else {
        if !quiet {
            println!("{}: downloading {}", app.id, asset.name);
        }
        let total = if asset.size > 0 {
            Some(asset.size)
        } else {
            None
        };
        download::download_with_progress(&asset.url, &destination, total, progress)?;
    }

    let plan = dnf::install_plan(&destination, asset.digest.as_deref(), dnf)?;
    if plan.action == PlanAction::UpToDate {
        if !quiet {
            println!("{}: already up to date ({})", app.id, plan.package.evr);
        }
        return Ok(UpgradeResult::UpToDate {
            package: plan.package.name,
            evr: plan.package.evr.to_string(),
        });
    }

    let previous = state.previous_sha256(&app.id, &plan.package.evr.to_string())?;
    if rpm::digest_changed(previous.as_deref(), &plan.verification.sha256) {
        eprintln!(
            "warning: {} {} has a different digest than the previously installed build",
            app.id, plan.package.evr
        );
    }

    if !quiet {
        println!("{plan}");
    }

    if !yes
        && !confirm(&format!(
            "Proceed with {} {}? [y/N] ",
            plan.action, plan.package.evr
        ))?
    {
        if !quiet {
            println!("{}: skipped", app.id);
        }
        return Ok(UpgradeResult::Skipped {
            package: plan.package.name,
            evr: plan.package.evr.to_string(),
        });
    }

    let outcome = dnf.execute(&plan, true, progress)?;
    state.record_install(&InstallRecord {
        app_id: app.id.clone(),
        package_name: outcome.package.name.clone(),
        evr: outcome.package.evr.to_string(),
        rpm_path: destination.to_str().map(str::to_owned),
        transaction_id: outcome.transaction_id.clone(),
        sha256: plan.verification.sha256.clone(),
        installed_at: now_rfc3339(),
    })?;
    if !quiet {
        println!(
            "{}: {} {} complete",
            app.id, outcome.action, outcome.package.evr
        );
    }

    Ok(UpgradeResult::Installed {
        action: outcome.action,
        package: outcome.package.name,
        evr: outcome.package.evr.to_string(),
        transaction_id: outcome.transaction_id,
    })
}

fn remove(state: &mut State, needle: &str, yes: bool, json: bool) -> Result<()> {
    let app = find_app(state, needle)?;
    let Some(package) = app.package_name.clone() else {
        return Err(RelgetError::Usage(format!(
            "{} has no recorded package; use `relget untrack {}`",
            app.id, app.id
        )));
    };

    if !json {
        println!("remove {} ({package})", app.id);
    }

    if !yes && !confirm(&format!("Uninstall {package}? [y/N] "))? {
        if json {
            return print_json(&json!({ "id": app.id, "action": "skipped" }));
        }
        println!("skipped");
        return Ok(());
    }

    let mut progress = progress_for(json);
    let outcome = Dnf5::system().remove(&package, true, &mut *progress)?;
    state.delete_app(&app.id)?;

    if json {
        return print_json(&MutationOutcome {
            id: app.id,
            action: "removed".into(),
            package: Some(package),
            evr: app.installed_evr,
            transaction_id: outcome.transaction_id,
        });
    }

    println!(
        "removed {package} (transaction {})",
        outcome.transaction_id.as_deref().unwrap_or("unknown")
    );
    println!("forgot {}", app.id);
    Ok(())
}

fn untrack(state: &mut State, needle: &str) -> Result<()> {
    let app = find_app(state, needle)?;
    state.delete_app(&app.id)?;
    println!("forgot {} (package left installed)", app.id);
    Ok(())
}

struct Fetched {
    releases: Vec<relget_core::domain::Release>,
    etag: Option<String>,
    not_modified: bool,
}

fn fetch_releases(client: &GitHubClient, state: &State, app: &TrackedApp) -> Result<Fetched> {
    let fetched = client.fetch_releases(&app.source, app.etag.as_deref())?;

    if fetched.not_modified {
        let cached = state.load_releases(&app.id)?;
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

fn select_apps(state: &State, needle: Option<&str>) -> Result<Vec<TrackedApp>> {
    match needle {
        Some(needle) => Ok(vec![find_app(state, needle)?]),
        None => state.list_apps(),
    }
}

fn lookup_app(state: &State, needle: &str) -> Result<Option<TrackedApp>> {
    if let Some(app) = state.get_app(needle)? {
        return Ok(Some(app));
    }

    let prefixed = format!("github:{needle}");
    if let Some(app) = state.get_app(&prefixed)? {
        return Ok(Some(app));
    }

    if let Ok(source) = parse_github_source(needle) {
        if let Some(app) = state.find_app_by_source(&source)? {
            return Ok(Some(app));
        }
    }

    for app in state.list_apps()? {
        if app.source.slug() == needle {
            return Ok(Some(app));
        }
    }

    Ok(None)
}

fn find_app(state: &State, needle: &str) -> Result<TrackedApp> {
    lookup_app(state, needle)?
        .ok_or_else(|| RelgetError::Usage(format!("no tracked application matches `{needle}`")))
}

fn installed_version(app: &TrackedApp) -> Result<Option<String>> {
    let Some(name) = &app.package_name else {
        return Ok(None);
    };
    Ok(rpm::query_installed(name)?.map(|package| package.evr.to_string()))
}

fn status_for(app: &TrackedApp, installed: Option<&str>) -> String {
    let Some(installed) = installed else {
        return if app.package_name.is_none() {
            "unknown".into()
        } else {
            "not installed".into()
        };
    };

    let Some(candidate) = app.candidate_evr.as_deref() else {
        return "unknown".into();
    };
    let (Ok(candidate), Ok(installed_evr)) = (Evr::parse(candidate), Evr::parse(installed)) else {
        return "unknown".into();
    };

    match update_status(Some(&installed_evr), &candidate) {
        UpdateStatus::NotInstalled => "not installed".into(),
        UpdateStatus::UpToDate => "up to date".into(),
        UpdateStatus::UpdateAvailable => "update available".into(),
        UpdateStatus::Unknown => "unknown".into(),
    }
}

fn parse_github_source(input: &str) -> Result<SourceConfig> {
    let input = input.trim();
    if input.is_empty() {
        return Err(RelgetError::Usage("empty source".into()));
    }

    let input = input.strip_prefix("github:").unwrap_or(input);
    let input = input
        .strip_prefix("https://github.com/")
        .or_else(|| input.strip_prefix("http://github.com/"))
        .unwrap_or(input);
    let input = input.trim_end_matches('/');

    let mut parts = input.split('/');
    let owner = parts.next().unwrap_or("");
    let repo = parts.next().unwrap_or("");

    if owner.trim().is_empty() || repo.trim().is_empty() {
        return Err(RelgetError::Usage(format!(
            "expected a GitHub repository as `owner/repo`, got `{input}`"
        )));
    }
    if owner.chars().any(char::is_whitespace) || repo.chars().any(char::is_whitespace) {
        return Err(RelgetError::Usage(format!(
            "GitHub owner/repository must not contain whitespace: `{input}`"
        )));
    }

    let repo = repo.trim_end_matches(".git");
    Ok(SourceConfig::github(owner.trim(), repo))
}

fn confirm(prompt: &str) -> Result<bool> {
    eprint!("{prompt}");
    io::stderr().flush()?;

    let mut line = String::new();
    io::stdin().read_line(&mut line)?;

    Ok(matches!(
        line.trim().to_ascii_lowercase().as_str(),
        "y" | "yes"
    ))
}

fn print_json<T: Serialize>(value: &T) -> Result<()> {
    println!("{}", serde_json::to_string_pretty(value)?);
    Ok(())
}

fn human_size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KiB", "MiB", "GiB", "TiB"];

    if bytes < 1024 {
        return format!("{bytes} B");
    }

    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }

    format!("{value:.1} {}", UNITS[unit])
}

fn safe_file_name(name: &str) -> String {
    let base = name.rsplit('/').next().unwrap_or("").trim();
    if base.is_empty() || base == "." || base == ".." {
        "package.rpm".into()
    } else {
        base.to_owned()
    }
}

/// Reuse a cached RPM only when the source published a digest that matches it.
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

    #[test]
    fn parses_github_references() {
        for input in [
            "owner/repo",
            "github:owner/repo",
            "https://github.com/owner/repo",
            "https://github.com/owner/repo.git",
            "https://github.com/owner/repo/",
        ] {
            let source = parse_github_source(input).unwrap();
            assert_eq!(source, SourceConfig::github("owner", "repo"), "{input}");
        }
    }

    #[test]
    fn rejects_malformed_github_references() {
        assert!(parse_github_source("").is_err());
        assert!(parse_github_source("owner").is_err());
        assert!(parse_github_source("owner/").is_err());
        assert!(parse_github_source("owner /repo").is_err());
    }

    #[test]
    fn sizes_are_human_readable() {
        assert_eq!(human_size(12), "12 B");
        assert_eq!(human_size(2048), "2.0 KiB");
        assert_eq!(human_size(5 * 1024 * 1024), "5.0 MiB");
    }

    #[test]
    fn asset_names_cannot_escape_the_cache_directory() {
        assert_eq!(safe_file_name("../../etc/passwd"), "passwd");
        assert_eq!(safe_file_name("tool.rpm"), "tool.rpm");
        assert_eq!(safe_file_name(".."), "package.rpm");
    }

    #[test]
    fn cache_reuse_requires_a_matching_published_digest() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("tool.rpm");
        std::fs::write(&path, b"hello").unwrap();
        let digest = relget_core::rpm::sha256_file(&path).unwrap();
        let matching = format!("sha256:{digest}");

        assert!(cached_asset_matches(&path, Some(&matching)));
        assert!(!cached_asset_matches(&path, Some("sha256:deadbeef")));
        assert!(!cached_asset_matches(&path, None));
        assert!(!cached_asset_matches(
            &temp.path().join("missing"),
            Some(&matching)
        ));
    }
}
