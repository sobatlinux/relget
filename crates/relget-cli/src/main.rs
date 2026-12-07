use std::io::{self, IsTerminal, Write};
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use serde::Serialize;
use serde_json::json;

use relget_core::cache::{clean as clean_cache, inspect as inspect_cache, CacheReport};
use relget_core::dnf::{Escalation, PlanAction};
use relget_core::domain::{SelectionPolicy, TrackedApp};
use relget_core::error::{RelgetError, Result};
use relget_core::operations::Operations;
use relget_core::paths::Paths;
use relget_core::progress::{NoProgress, Progress};
use relget_core::source::github::parse_app_ref;
use relget_core::version::UpdateStatus;

mod output;

use output::{color_enabled, short_timestamp, status_style, Cell, Fields, Style, Table};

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
        /// GitHub repository (`owner/repo`, `github:owner/repo`, a github.com URL, or `owner/repo#selector`)
        source: String,
        /// Regex matching exactly one asset name
        #[arg(long)]
        asset: Option<String>,
        /// Exact tag or a prefix ending in `*` (quote values containing `#` or `*`)
        #[arg(long)]
        tag: Option<String>,
        /// Allow prerelease versions
        #[arg(long)]
        prerelease: bool,
        #[arg(long)]
        json: bool,
    },
    /// Add a source if needed, then install or upgrade it
    Install {
        /// GitHub repository or an already-tracked app (`owner/repo#selector` must be quoted)
        target: String,
        /// Regex matching exactly one asset (only when adding a new source)
        #[arg(long)]
        asset: Option<String>,
        /// Exact tag or a prefix ending in `*` (only when adding a new source; quote `*`)
        #[arg(long)]
        tag: Option<String>,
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
    let paths = Paths::resolve()?;

    match cli.command {
        CliCommand::Cache { action } => {
            paths.ensure()?;
            cache_command(&paths, action)
        }
        command => {
            let mut operations = Operations::open(paths, Escalation::Sudo)?;
            dispatch(&mut operations, command)
        }
    }
}

fn dispatch(operations: &mut Operations, command: CliCommand) -> Result<()> {
    match command {
        CliCommand::Add {
            source,
            asset,
            tag,
            prerelease,
            json: as_json,
        } => add(operations, &source, asset, tag, prerelease, as_json),
        CliCommand::Install {
            target,
            asset,
            tag,
            prerelease,
            yes,
            json: as_json,
        } => install(operations, &target, asset, tag, prerelease, yes, as_json),
        CliCommand::List { json: as_json } => list(operations, as_json),
        CliCommand::Resolve { app, json: as_json } => resolve(operations, &app, as_json),
        CliCommand::Check { app, json: as_json } => check(operations, app.as_deref(), as_json),
        CliCommand::Upgrade {
            app,
            yes,
            json: as_json,
        } => upgrade(operations, app.as_deref(), yes, as_json),
        CliCommand::Remove {
            app,
            yes,
            json: as_json,
        } => remove(operations, &app, yes, as_json),
        CliCommand::Cache { .. } => unreachable!("cache is handled before opening operations"),
        CliCommand::Untrack { app } => untrack(operations, &app),
    }
}

fn cache_command(paths: &Paths, action: CacheAction) -> Result<()> {
    match action {
        CacheAction::List { json } => {
            let report = inspect_cache(&paths.rpm_cache_dir())?;
            print_cache_report(&report, json, "list")
        }
        CacheAction::Clean { json } => {
            let report = clean_cache(&paths.rpm_cache_dir())?;
            print_cache_report(&report, json, "clean")
        }
    }
}

fn print_cache_report(report: &CacheReport, json: bool, label: &str) -> Result<()> {
    if json {
        return print_json(report);
    }

    let mut fields = Fields::new();
    fields.field("Action", label);
    fields.field("Files", report.files.to_string());
    fields.field("Size", human_size(report.bytes));
    print!("{}", fields.render(color_enabled()));
    Ok(())
}

fn add(
    operations: &mut Operations,
    input: &str,
    asset_override: Option<String>,
    tag: Option<String>,
    prereleases: bool,
    as_json: bool,
) -> Result<()> {
    let policy = SelectionPolicy {
        prereleases,
        tag,
        asset_override,
        ..SelectionPolicy::default()
    };
    let app = operations.add_source(input, policy)?;

    if as_json {
        print_json(&json!({ "id": app.id, "tracked": true }))
    } else {
        let mut fields = Fields::new();
        fields.field("Application", app.display_name());
        fields.styled("Status", "tracked", Style::Green);
        print!("{}", fields.render(color_enabled()));
        println!("next: relget resolve '{}'", app.id);
        println!("      relget install '{}'", app.id);
        Ok(())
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

fn list(operations: &Operations, as_json: bool) -> Result<()> {
    let snapshots = operations.list()?;

    if as_json {
        let views: Vec<AppView> = snapshots
            .into_iter()
            .map(|snapshot| AppView {
                id: snapshot.app.id.clone(),
                source: snapshot.app.source.slug(),
                upstream_version: snapshot.app.upstream_version.clone(),
                installed_version: snapshot.installed_version,
                last_checked_at: snapshot.app.last_checked_at.clone(),
                status: status_label(snapshot.status).to_owned(),
            })
            .collect();
        return print_json(&views);
    }

    if snapshots.is_empty() {
        println!("no tracked applications");
        return Ok(());
    }

    let mut table = Table::new(&["Application", "Status", "Upstream", "Installed", "Checked"]);
    for snapshot in snapshots {
        let installed = match snapshot.installed_version.as_deref() {
            Some(version) => version,
            None if snapshot.status == UpdateStatus::Unknown => "unknown",
            None => "not installed",
        };
        table.row(vec![
            Cell::new(snapshot.app.display_name()),
            Cell::styled(status_label(snapshot.status), status_style(snapshot.status)),
            Cell::new(
                snapshot
                    .app
                    .upstream_version
                    .as_deref()
                    .unwrap_or("unknown"),
            ),
            Cell::new(installed),
            Cell::new(short_timestamp(snapshot.app.last_checked_at.as_deref())),
        ]);
    }
    print!("{}", table.render(color_enabled()));

    Ok(())
}

fn resolve(operations: &mut Operations, needle: &str, as_json: bool) -> Result<()> {
    let report = operations.resolve(needle)?;

    if as_json {
        return print_json(&json!({
            "app": report.app.id,
            "release": report.release,
            "asset": report.asset,
        }));
    }

    let mut fields = Fields::new();
    fields.field("Application", report.app.display_name());
    fields.field(
        "Release",
        format!(
            "{} ({})",
            report.release.tag,
            report
                .release
                .published_at
                .as_deref()
                .unwrap_or("unknown date")
        ),
    );
    fields.field("Asset", report.asset.name.clone());
    fields.field("URL", report.asset.url.clone());
    fields.field("Size", human_size(report.asset.size));
    fields.field(
        "Digest",
        if report.asset.digest.is_some() {
            "published"
        } else {
            "not published"
        },
    );
    print!("{}", fields.render(color_enabled()));

    Ok(())
}

fn check(operations: &mut Operations, needle: Option<&str>, as_json: bool) -> Result<()> {
    let results = operations.check(needle)?;

    for result in &results {
        if let Some(warning) = &result.warning {
            eprintln!("warning: {}: {warning}", result.id);
        }
    }

    if as_json {
        return print_json(&results);
    }

    if results.is_empty() {
        println!("no tracked applications");
        return Ok(());
    }

    let mut table = Table::new(&["Application", "Status", "Upstream", "Installed", "Asset"]);
    for result in results {
        let installed = match result.installed_version.as_deref() {
            Some(version) => version,
            None if result.status == UpdateStatus::Unknown => "unknown",
            None => "not installed",
        };
        table.row(vec![
            Cell::new(display_name(&result.source, result.tag.as_deref())),
            Cell::styled(status_label(result.status), status_style(result.status)),
            Cell::new(result.upstream_version),
            Cell::new(installed),
            Cell::new(result.asset),
        ]);
    }
    print!("{}", table.render(color_enabled()));

    Ok(())
}

fn upgrade(
    operations: &mut Operations,
    needle: Option<&str>,
    yes: bool,
    as_json: bool,
) -> Result<()> {
    let apps = match needle {
        Some(needle) => vec![operations.find_app(needle)?],
        None => operations
            .list()?
            .into_iter()
            .map(|snapshot| snapshot.app)
            .collect(),
    };

    if apps.is_empty() {
        if as_json {
            return print_json(&Vec::<MutationOutcome>::new());
        }
        println!("no tracked applications");
        return Ok(());
    }

    let mut progress = progress_for(as_json);
    let mut outcomes = Vec::new();
    let mut rows = Vec::new();
    let mut failures = 0;

    for app in apps {
        let display = app.display_name();
        match prepare_and_install(operations, &app, yes, &mut *progress, as_json) {
            Ok(result) => {
                let outcome = upgrade_outcome(&app.id, &result);
                rows.push((display, outcome.clone()));
                outcomes.push(outcome);
            }
            Err(error) => {
                eprintln!("error: {}: {error}", app.id);
                failures += 1;
            }
        }
    }

    if as_json {
        print_json(&outcomes)?;
    } else if !rows.is_empty() {
        print_mutation_table(&rows);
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

#[derive(Serialize, Clone)]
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

fn prepare_and_install(
    operations: &mut Operations,
    app: &TrackedApp,
    yes: bool,
    progress: &mut dyn Progress,
    quiet: bool,
) -> Result<UpgradeResult> {
    if !quiet {
        println!("{}: preparing", app.id);
    }

    let prepared = operations.prepare_install(&app.id, progress)?;

    if !quiet {
        if prepared.used_cache {
            println!(
                "{}: using cached {}",
                app.id,
                prepared.plan.rpm_path.display()
            );
        } else {
            println!("{}: downloaded {}", app.id, prepared.asset_name);
        }
    }

    if prepared.digest_changed {
        eprintln!(
            "warning: {} {} has a different digest than the previously installed build",
            app.id, prepared.plan.package.evr
        );
    }

    if prepared.plan.action == PlanAction::UpToDate {
        return Ok(UpgradeResult::UpToDate {
            package: prepared.plan.package.name,
            evr: prepared.plan.package.evr.to_string(),
        });
    }

    if !quiet {
        println!("{}", prepared.plan);
    }

    if !yes
        && !confirm(&format!(
            "Proceed with {} {}? [y/N] ",
            prepared.plan.action, prepared.plan.package.evr
        ))?
    {
        if !quiet {
            println!("{}: skipped", app.id);
        }
        return Ok(UpgradeResult::Skipped {
            package: prepared.plan.package.name,
            evr: prepared.plan.package.evr.to_string(),
        });
    }

    let outcome = operations.execute_install(&prepared, progress)?;

    Ok(UpgradeResult::Installed {
        action: outcome.action,
        package: outcome.package.name,
        evr: outcome.package.evr.to_string(),
        transaction_id: outcome.transaction_id,
    })
}

fn install(
    operations: &mut Operations,
    target: &str,
    asset_override: Option<String>,
    tag: Option<String>,
    prereleases: bool,
    yes: bool,
    as_json: bool,
) -> Result<()> {
    if let (Some(inline), Some(flag)) = (
        parse_app_ref(target).ok().and_then(|(_, tag)| tag),
        tag.as_deref(),
    ) {
        if inline != flag {
            return Err(RelgetError::Usage(format!(
                "conflicting release tags `{inline}` and `{flag}`"
            )));
        }
    }

    let lookup = if target.contains('#') {
        target.to_owned()
    } else if let Some(tag) = tag.as_deref() {
        format!("{target}#{tag}")
    } else {
        target.to_owned()
    };

    let (app, created) = match operations.find_app(&lookup) {
        Ok(app) => {
            if asset_override.is_some() || prereleases {
                eprintln!(
                    "note: {} is already tracked; ignoring --asset/--prerelease",
                    app.id
                );
            }
            (app, false)
        }
        Err(_) => {
            let policy = SelectionPolicy {
                prereleases,
                tag,
                asset_override,
                ..SelectionPolicy::default()
            };
            let app = operations.add_source(target, policy)?;
            (app, true)
        }
    };

    let mut progress = progress_for(as_json);

    match prepare_and_install(operations, &app, yes, &mut *progress, as_json) {
        Ok(result) => {
            if created && matches!(&result, UpgradeResult::Skipped { .. }) {
                operations.untrack(&app.id)?;
            }

            if as_json {
                print_json(&upgrade_outcome(&app.id, &result))
            } else {
                let outcome = upgrade_outcome(&app.id, &result);
                print!(
                    "{}",
                    mutation_fields(&app.display_name(), &outcome).render(color_enabled())
                );
                if created && matches!(&result, UpgradeResult::Skipped { .. }) {
                    println!("not installed; removed tracking for {}", app.id);
                }
                Ok(())
            }
        }
        Err(error) => {
            if created {
                let _ = operations.untrack(&app.id);
                eprintln!(
                    "note: removed tracking for {} because the install did not complete",
                    app.id
                );
            }
            Err(error)
        }
    }
}

fn remove(operations: &mut Operations, needle: &str, yes: bool, as_json: bool) -> Result<()> {
    let app = operations.find_app(needle)?;
    let Some(package) = app.package_name.clone() else {
        return Err(RelgetError::Usage(format!(
            "{} has no recorded package; use `relget untrack {}`",
            app.id, app.id
        )));
    };

    if !as_json {
        println!("remove {} ({package})", app.id);
    }

    if !yes && !confirm(&format!("Uninstall {package}? [y/N] "))? {
        if as_json {
            return print_json(&json!({ "id": app.id, "action": "skipped" }));
        }
        let mut fields = Fields::new();
        fields.field("Application", app.display_name());
        fields.styled("Action", "skipped", Style::Dim);
        fields.field("Package", package);
        print!("{}", fields.render(color_enabled()));
        return Ok(());
    }

    let mut progress = progress_for(as_json);
    let outcome = operations.remove(&app.id, &mut *progress)?;

    let report = MutationOutcome {
        id: app.id.clone(),
        action: "removed".into(),
        package: Some(package),
        evr: app.installed_evr.clone(),
        transaction_id: outcome.transaction_id,
    };

    if as_json {
        return print_json(&report);
    }

    print!(
        "{}",
        mutation_fields(&app.display_name(), &report).render(color_enabled())
    );
    Ok(())
}

fn untrack(operations: &mut Operations, needle: &str) -> Result<()> {
    let app = operations.untrack(needle)?;
    let mut fields = Fields::new();
    fields.field("Application", app.display_name());
    fields.styled("Action", "untracked", Style::Green);
    fields.field("Package", "left installed");
    print!("{}", fields.render(color_enabled()));
    Ok(())
}

fn display_name(source: &str, tag: Option<&str>) -> String {
    match tag {
        Some(tag) => format!("{source}#{tag}"),
        None => source.to_owned(),
    }
}

fn action_label(action: &str) -> &str {
    match action {
        "up_to_date" => "up to date",
        other => other,
    }
}

fn action_style(action: &str) -> Style {
    match action {
        "installed" | "upgraded" | "removed" | "up_to_date" => Style::Green,
        _ => Style::Dim,
    }
}

fn mutation_fields(display: &str, outcome: &MutationOutcome) -> Fields {
    let mut fields = Fields::new();
    fields.field("Application", display);
    fields.styled(
        "Action",
        action_label(&outcome.action),
        action_style(&outcome.action),
    );
    fields.field("Package", outcome.package.as_deref().unwrap_or("-"));
    fields.field("Version", outcome.evr.as_deref().unwrap_or("-"));
    if let Some(transaction) = outcome.transaction_id.as_deref() {
        fields.field("Transaction", transaction);
    }
    fields
}

fn print_mutation_table(rows: &[(String, MutationOutcome)]) {
    let mut table = Table::new(&["Application", "Action", "Package", "Version", "Transaction"]);
    for (display, outcome) in rows {
        table.row(vec![
            Cell::new(display.clone()),
            Cell::styled(action_label(&outcome.action), action_style(&outcome.action)),
            Cell::new(outcome.package.as_deref().unwrap_or("-")),
            Cell::new(outcome.evr.as_deref().unwrap_or("-")),
            Cell::new(outcome.transaction_id.as_deref().unwrap_or("-")),
        ]);
    }
    print!("{}", table.render(color_enabled()));
}

fn status_label(status: UpdateStatus) -> &'static str {
    match status {
        UpdateStatus::NotInstalled => "not installed",
        UpdateStatus::UpToDate => "up to date",
        UpdateStatus::UpdateAvailable => "update available",
        UpdateStatus::Unknown => "unknown",
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_are_human_readable() {
        assert_eq!(human_size(12), "12 B");
        assert_eq!(human_size(2048), "2.0 KiB");
        assert_eq!(human_size(5 * 1024 * 1024), "5.0 MiB");
    }

    #[test]
    fn status_labels_cover_every_state() {
        assert_eq!(status_label(UpdateStatus::NotInstalled), "not installed");
        assert_eq!(status_label(UpdateStatus::UpToDate), "up to date");
        assert_eq!(
            status_label(UpdateStatus::UpdateAvailable),
            "update available"
        );
        assert_eq!(status_label(UpdateStatus::Unknown), "unknown");
    }
}
