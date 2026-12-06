use std::fmt;
use std::path::{Path, PathBuf};
use std::process::Output;

use crate::command::{self, StreamedOutput};
use crate::error::{RelgetError, Result};
use crate::progress::Progress;
use crate::rpm::{self, RpmPackage, SignatureStatus, VerificationReport};
use crate::version::{update_status, Evr, UpdateStatus};

const DNF5: &str = "dnf5";

/// How the package-manager operation is authorized.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Escalation {
    /// CLI path: password prompt through sudo.
    Sudo,
    /// GUI path: system polkit agent through pkexec.
    Pkexec,
    /// Tests or an explicitly unprivileged adapter.
    None,
}

/// What an install plan will do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlanAction {
    Install,
    Upgrade,
    UpToDate,
}

impl fmt::Display for PlanAction {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Install => write!(formatter, "install"),
            Self::Upgrade => write!(formatter, "upgrade"),
            Self::UpToDate => write!(formatter, "up to date"),
        }
    }
}

/// A proposed package operation, shown to the user before confirmation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallPlan {
    pub action: PlanAction,
    pub package: RpmPackage,
    pub verification: VerificationReport,
    pub preview: String,
    pub rpm_path: PathBuf,
}

impl fmt::Display for InstallPlan {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(
            formatter,
            "{} {} {} ({})",
            self.action, self.package.name, self.package.evr, self.package.arch
        )?;
        writeln!(
            formatter,
            "  checksum: {}",
            match self.verification.checksum_matches {
                Some(true) => "matches published digest",
                Some(false) => "MISMATCH",
                None => "not published",
            }
        )?;
        writeln!(
            formatter,
            "  signature: {}",
            signature_label(&self.verification.signature)
        )?;
        for warning in self.verification.warnings() {
            writeln!(formatter, "  warning: {warning}")?;
        }
        if !self.preview.is_empty() {
            writeln!(formatter)?;
            write!(formatter, "{}", self.preview)?;
        }
        Ok(())
    }
}

/// Result of a successful installation or upgrade.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallOutcome {
    pub action: PlanAction,
    pub package: RpmPackage,
    pub transaction_id: Option<String>,
}

/// Result of a successful removal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemovalOutcome {
    pub package: String,
    pub transaction_id: Option<String>,
}

/// Thin wrapper around the host `dnf5`, with escalation and test injection.
pub struct Dnf5 {
    program: String,
    escalation: Escalation,
    env: Vec<(String, String)>,
}

impl Dnf5 {
    /// The real adapter. Escalates only mutating operations.
    ///
    /// `RELGET_DNF5` can point at an alternative binary and
    /// `RELGET_DNF5_ESCALATE=0` disables escalation; both exist for tests.
    pub fn system(escalation: Escalation) -> Self {
        let escalation = match std::env::var("RELGET_DNF5_ESCALATE").as_deref() {
            Ok("0") => Escalation::None,
            _ => escalation,
        };
        let program = std::env::var("RELGET_DNF5").unwrap_or_else(|_| {
            if escalation == Escalation::Pkexec {
                "/usr/bin/dnf5".to_owned()
            } else {
                DNF5.to_owned()
            }
        });

        Self {
            program,
            escalation,
            env: Vec::new(),
        }
    }

    /// Run an injected `dnf5` found on `path`, without escalation.
    pub fn for_tests(path: &Path) -> Self {
        Self {
            program: DNF5.into(),
            escalation: Escalation::None,
            env: vec![("PATH".into(), path.display().to_string())],
        }
    }

    /// Decide the command and argument vector for an operation.
    fn command_spec(&self, args: &[&str], privileged: bool) -> (String, Vec<String>) {
        let prefix = if privileged {
            match self.escalation {
                Escalation::Sudo => Some("sudo"),
                Escalation::Pkexec => Some("pkexec"),
                Escalation::None => None,
            }
        } else {
            None
        };

        if let Some(prefix) = prefix {
            let mut argv = Vec::with_capacity(args.len() + 1);
            argv.push(self.program.clone());
            argv.extend(args.iter().map(|arg| (*arg).to_owned()));
            (prefix.to_owned(), argv)
        } else {
            (
                self.program.clone(),
                args.iter().map(|arg| (*arg).to_owned()).collect(),
            )
        }
    }

    fn ensure_not_root_for_escalation(&self) -> Result<()> {
        if self.escalation == Escalation::Sudo {
            command::ensure_not_root()?;
        }
        Ok(())
    }

    fn run(&self, args: &[&str], privileged: bool) -> Result<Output> {
        let (program, argv) = self.command_spec(args, privileged);
        let argv: Vec<&str> = argv.iter().map(String::as_str).collect();
        let envs: Vec<(&str, &str)> = self
            .env
            .iter()
            .map(|(key, value)| (key.as_str(), value.as_str()))
            .collect();
        command::run_with_env(&program, &argv, &envs)
    }

    fn run_streaming(
        &self,
        args: &[&str],
        privileged: bool,
        progress: &mut dyn Progress,
    ) -> Result<StreamedOutput> {
        let (program, argv) = self.command_spec(args, privileged);
        let argv: Vec<&str> = argv.iter().map(String::as_str).collect();
        let envs: Vec<(&str, &str)> = self
            .env
            .iter()
            .map(|(key, value)| (key.as_str(), value.as_str()))
            .collect();

        command::run_streaming(&program, &argv, &envs, &mut |line| {
            progress.transaction_line(line);
        })
    }

    /// Preview installing a local RPM. Never privileged and never changes state.
    pub fn preview_install(&self, path: &Path) -> Result<String> {
        let path = path
            .to_str()
            .ok_or_else(|| RelgetError::Resolution("RPM path is not valid UTF-8".into()))?;
        self.preview(&["install", "--assumeno", path])
    }

    /// Preview removing a package by name.
    pub fn preview_remove(&self, package: &str) -> Result<String> {
        let output = self.run(&["remove", "--assumeno", package], false)?;
        let text = combine(&output);

        if text.to_ascii_lowercase().contains("no packages to remove") {
            return Err(RelgetError::Resolution(format!(
                "package `{package}` is not installed"
            )));
        }

        if !preview_ok(&text) {
            return Err(RelgetError::PackageManager(format!(
                "dnf5 preview failed: {}",
                tail(&text, 12)
            )));
        }

        Ok(trim_preview(&text))
    }

    fn preview(&self, args: &[&str]) -> Result<String> {
        let output = self.run(args, false)?;
        let text = combine(&output);

        if !preview_ok(&text) {
            return Err(RelgetError::PackageManager(format!(
                "dnf5 preview failed: {}",
                tail(&text, 12)
            )));
        }

        Ok(trim_preview(&text))
    }

    /// Install or upgrade the package described by `plan`.
    ///
    /// `confirmed` is the real safety gate; callers obtain it from the user.
    /// Local package signature checking is disabled for dnf5 because relget
    /// reports it separately and must never import keys automatically.
    pub fn execute(
        &self,
        plan: &InstallPlan,
        confirmed: bool,
        progress: &mut dyn Progress,
    ) -> Result<InstallOutcome> {
        if !confirmed {
            return Err(RelgetError::Usage("installation was not confirmed".into()));
        }
        if plan.action == PlanAction::UpToDate {
            return Err(RelgetError::Resolution(
                "package is already up to date".into(),
            ));
        }

        self.ensure_not_root_for_escalation()?;

        let path = plan
            .rpm_path
            .to_str()
            .ok_or_else(|| RelgetError::Resolution("RPM path is not valid UTF-8".into()))?;
        let output = self.run_streaming(
            &["-y", "--setopt=localpkg_gpgcheck=0", "install", path],
            true,
            progress,
        )?;

        if !output.status.success() {
            return Err(RelgetError::PackageManager(format!(
                "dnf5 install failed: {}",
                tail(&combine_streamed(&output), 12)
            )));
        }

        Ok(InstallOutcome {
            action: plan.action,
            package: plan.package.clone(),
            transaction_id: parse_transaction_id(&combine_streamed(&output)),
        })
    }

    /// Remove a package by name after confirmation.
    pub fn remove(
        &self,
        package: &str,
        confirmed: bool,
        progress: &mut dyn Progress,
    ) -> Result<RemovalOutcome> {
        if !confirmed {
            return Err(RelgetError::Usage("removal was not confirmed".into()));
        }

        self.preview_remove(package)?;
        self.ensure_not_root_for_escalation()?;

        let output = self.run_streaming(&["-y", "remove", package], true, progress)?;
        if !output.status.success() {
            return Err(RelgetError::PackageManager(format!(
                "dnf5 remove failed: {}",
                tail(&combine_streamed(&output), 12)
            )));
        }

        Ok(RemovalOutcome {
            package: package.to_owned(),
            transaction_id: parse_transaction_id(&combine_streamed(&output)),
        })
    }
}

/// Determine the plan action from the installed and candidate EVRs.
pub fn action_for(installed: Option<&Evr>, candidate: &Evr) -> PlanAction {
    match update_status(installed, candidate) {
        UpdateStatus::NotInstalled => PlanAction::Install,
        UpdateStatus::UpToDate => PlanAction::UpToDate,
        UpdateStatus::UpdateAvailable => PlanAction::Upgrade,
        // update_status never returns Unknown; it is used by discovery, not planning.
        UpdateStatus::Unknown => PlanAction::UpToDate,
    }
}

/// Build an install plan for a downloaded RPM.
pub fn install_plan(path: &Path, expected_digest: Option<&str>, dnf: &Dnf5) -> Result<InstallPlan> {
    let package = rpm::query_rpm_file(path)?;
    let verification = rpm::verify_rpm(path, expected_digest)?;
    verification.require_checksum()?;

    let installed = rpm::query_installed(&package.name)?;
    let action = action_for(installed.as_ref().map(|package| &package.evr), &package.evr);

    let preview = if action == PlanAction::UpToDate {
        String::new()
    } else {
        dnf.preview_install(path)?
    };

    Ok(InstallPlan {
        action,
        package,
        verification,
        preview,
        rpm_path: path.to_path_buf(),
    })
}

fn signature_label(status: &SignatureStatus) -> &'static str {
    match status {
        SignatureStatus::Ok => "verified",
        SignatureStatus::UnknownKey => "unknown key (NOKEY)",
        SignatureStatus::Unsigned => "unsigned",
        SignatureStatus::Failed { .. } => "check failed",
    }
}

fn combine(output: &Output) -> String {
    format!("{}\n{}", command::stdout(output), command::stderr(output))
        .trim()
        .to_owned()
}

fn combine_streamed(output: &StreamedOutput) -> String {
    format!("{}\n{}", output.stdout, output.stderr)
        .trim()
        .to_owned()
}

fn preview_ok(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();

    let failed = [
        "failed to access",
        "nothing provides",
        "no match for argument",
        "problem:",
    ]
    .iter()
    .any(|marker| lower.contains(marker));

    if failed {
        return false;
    }

    [
        "transaction summary",
        "nothing to do",
        "operation aborted by the user",
        "installing:",
        "removing:",
    ]
    .iter()
    .any(|marker| lower.contains(marker))
}

fn trim_preview(text: &str) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let start = lines
        .iter()
        .position(|line| {
            let line = line.trim_start();
            line.starts_with("Package ")
                || line.starts_with("Transaction Summary:")
                || line.starts_with("Nothing to do")
                || line.starts_with("Installing:")
                || line.starts_with("Removing:")
                || line.starts_with("Operation aborted")
        })
        .unwrap_or(0);

    lines[start..].join("\n").trim().to_owned()
}

fn tail(text: &str, lines: usize) -> String {
    let collected: Vec<&str> = text.lines().collect();
    let start = collected.len().saturating_sub(lines);
    collected[start..].join("\n")
}

fn parse_transaction_id(text: &str) -> Option<String> {
    text.lines().find_map(|line| {
        let (label, value) = line.split_once(':')?;
        if !label.trim().eq_ignore_ascii_case("transaction id") {
            return None;
        }
        let value = value.trim().trim_start_matches('#').trim();
        if value.is_empty() {
            None
        } else {
            Some(value.to_owned())
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::progress::NoProgress;
    use std::os::unix::fs::PermissionsExt;

    fn script(directory: &Path, name: &str, body: &str) {
        let path = directory.join(name);
        std::fs::write(&path, body).unwrap();
        let mut permissions = std::fs::metadata(&path).unwrap().permissions();
        permissions.set_mode(0o755);
        std::fs::set_permissions(&path, permissions).unwrap();
    }

    fn evr(value: &str) -> Evr {
        Evr::parse(value).unwrap()
    }

    fn package() -> RpmPackage {
        RpmPackage {
            name: "tool".into(),
            evr: evr("2.0-1"),
            arch: "x86_64".into(),
        }
    }

    fn verification(signature: SignatureStatus) -> VerificationReport {
        VerificationReport {
            sha256: "abc".into(),
            expected_sha256: None,
            checksum_matches: None,
            signature,
        }
    }

    fn plan(action: PlanAction, path: PathBuf) -> InstallPlan {
        InstallPlan {
            action,
            package: package(),
            verification: verification(SignatureStatus::Ok),
            preview: "Transaction Summary:\n Installing: 1 package".into(),
            rpm_path: path,
        }
    }

    #[test]
    fn action_is_derived_from_rpm_version_order() {
        assert_eq!(action_for(None, &evr("1.0-1")), PlanAction::Install);
        assert_eq!(
            action_for(Some(&evr("1.0-1")), &evr("2.0-1")),
            PlanAction::Upgrade
        );
        assert_eq!(
            action_for(Some(&evr("2.0-1")), &evr("2.0-1")),
            PlanAction::UpToDate
        );
        assert_eq!(
            action_for(Some(&evr("3.0-1")), &evr("2.0-1")),
            PlanAction::UpToDate
        );
    }

    #[test]
    fn plan_renders_verification_warnings_and_preview() {
        let plan = InstallPlan {
            verification: verification(SignatureStatus::UnknownKey),
            ..plan(PlanAction::Install, PathBuf::from("/tmp/tool.rpm"))
        };

        let rendered = plan.to_string();

        assert!(rendered.contains("install tool 2.0-1 (x86_64)"));
        assert!(rendered.contains("unknown key (NOKEY)"));
        assert!(rendered.contains("Transaction Summary"));
    }

    #[test]
    fn preview_accepts_aborted_transactions_and_rejects_access_errors() {
        assert!(preview_ok("Transaction Summary:\n Installing: 1 package"));
        assert!(preview_ok("Operation aborted by the user."));
        assert!(preview_ok("Nothing to do."));
        assert!(!preview_ok(
            "Failed to access RPM \"/tmp/x.rpm\": No such file or directory"
        ));
        assert!(!preview_ok("Problem 1: nothing provides libfoo"));
    }

    #[test]
    fn preview_trimming_drops_repository_noise() {
        let text = "Updating and loading repositories:\n repo 100%\nRepositories loaded.\nPackage Arch Version\n\nTransaction Summary:\n Installing: 1 package\nOperation aborted by the user.";

        let trimmed = trim_preview(text);

        assert!(trimmed.starts_with("Package Arch Version"));
        assert!(!trimmed.contains("Updating and loading repositories"));
    }

    #[test]
    fn parses_transaction_ids() {
        assert_eq!(
            parse_transaction_id("Transaction ID: 42\n"),
            Some("42".into())
        );
        assert_eq!(parse_transaction_id("transaction id: #7"), Some("7".into()));
        assert_eq!(parse_transaction_id("no id here"), None);
    }

    #[test]
    fn privilege_is_applied_only_to_mutating_commands() {
        let dnf = Dnf5::system(Escalation::Sudo);

        let (program, argv) = dnf.command_spec(&["install", "x.rpm"], true);
        assert_eq!(program, "sudo");
        assert_eq!(argv, vec!["dnf5", "install", "x.rpm"]);

        let (program, argv) = dnf.command_spec(&["install", "--assumeno", "x.rpm"], false);
        assert_eq!(program, "dnf5");
        assert_eq!(argv, vec!["install", "--assumeno", "x.rpm"]);

        let pkexec = Dnf5::system(Escalation::Pkexec);
        let (program, argv) = pkexec.command_spec(&["install", "x.rpm"], true);
        assert_eq!(program, "pkexec");
        assert_eq!(argv, vec!["/usr/bin/dnf5", "install", "x.rpm"]);
    }

    #[test]
    fn execute_requires_confirmation_and_does_not_run_a_command() {
        let temp = tempfile::tempdir().unwrap();
        let marker = temp.path().join("ran");
        script(
            temp.path(),
            "dnf5",
            &format!("#!/bin/sh\ntouch {}\nexit 0\n", marker.display()),
        );
        let dnf = Dnf5::for_tests(temp.path());

        let error = dnf
            .execute(
                &plan(PlanAction::Install, temp.path().join("x.rpm")),
                false,
                &mut NoProgress,
            )
            .unwrap_err();

        assert!(matches!(error, RelgetError::Usage(_)));
        assert!(!marker.exists());
    }

    #[test]
    fn execute_runs_dnf5_and_returns_the_transaction_id() {
        let temp = tempfile::tempdir().unwrap();
        script(
            temp.path(),
            "dnf5",
            "#!/bin/sh\necho \"Transaction Summary:\"\necho \" Installing: 1 package\"\necho \"Transaction ID: 42\"\nexit 0\n",
        );
        let dnf = Dnf5::for_tests(temp.path());

        let outcome = dnf
            .execute(
                &plan(PlanAction::Install, temp.path().join("x.rpm")),
                true,
                &mut NoProgress,
            )
            .unwrap();

        assert_eq!(outcome.package.name, "tool");
        assert_eq!(outcome.transaction_id, Some("42".into()));
    }

    #[derive(Default)]
    struct LineRecorder {
        lines: Vec<String>,
    }

    impl Progress for LineRecorder {
        fn download(&mut self, _downloaded: u64, _total: Option<u64>) {}

        fn transaction_line(&mut self, line: &str) {
            self.lines.push(line.to_owned());
        }
    }

    #[test]
    fn execute_forwards_transaction_lines_to_progress() {
        let temp = tempfile::tempdir().unwrap();
        script(
            temp.path(),
            "dnf5",
            "#!/bin/sh\necho 'Transaction Summary:'\necho ' Installing: 1 package'\necho 'Transaction ID: 42'\nexit 0\n",
        );
        let dnf = Dnf5::for_tests(temp.path());
        let mut recorder = LineRecorder::default();

        dnf.execute(
            &plan(PlanAction::Install, temp.path().join("x.rpm")),
            true,
            &mut recorder,
        )
        .unwrap();

        assert!(recorder
            .lines
            .iter()
            .any(|line| line.contains("Transaction Summary")));
        assert!(recorder
            .lines
            .iter()
            .any(|line| line.contains("Installing")));
    }

    #[test]
    fn execute_reports_failures_without_an_outcome() {
        let temp = tempfile::tempdir().unwrap();
        script(
            temp.path(),
            "dnf5",
            "#!/bin/sh\necho \"Error: transaction failed\" >&2\nexit 1\n",
        );
        let dnf = Dnf5::for_tests(temp.path());

        let error = dnf
            .execute(
                &plan(PlanAction::Install, temp.path().join("x.rpm")),
                true,
                &mut NoProgress,
            )
            .unwrap_err();

        assert!(matches!(error, RelgetError::PackageManager(_)));
        assert!(error.to_string().contains("transaction failed"));
    }

    #[test]
    fn preview_rejects_unreadable_rpms() {
        let temp = tempfile::tempdir().unwrap();
        script(
            temp.path(),
            "dnf5",
            "#!/bin/sh\necho \"Failed to access RPM \\\"/tmp/x.rpm\\\": No such file or directory\"\nexit 1\n",
        );
        let dnf = Dnf5::for_tests(temp.path());

        let error = dnf.preview_install(&temp.path().join("x.rpm")).unwrap_err();

        assert!(matches!(error, RelgetError::PackageManager(_)));
    }

    #[test]
    fn remove_uses_a_preview_and_reports_success() {
        let temp = tempfile::tempdir().unwrap();
        script(
            temp.path(),
            "dnf5",
            "#!/bin/sh\ncase \"$*\" in\n  *--assumeno*) echo \"Transaction Summary:\"; echo \" Removing: 1 package\"; exit 1 ;;\n  *) echo \"Transaction ID: 7\"; exit 0 ;;\nesac\n",
        );
        let dnf = Dnf5::for_tests(temp.path());

        let outcome = dnf.remove("tool", true, &mut NoProgress).unwrap();

        assert_eq!(outcome.package, "tool");
        assert_eq!(outcome.transaction_id, Some("7".into()));
    }

    #[test]
    fn remove_rejects_packages_that_are_not_installed() {
        let temp = tempfile::tempdir().unwrap();
        script(
            temp.path(),
            "dnf5",
            "#!/bin/sh\necho \"No packages to remove for argument: tool\"\necho \"Nothing to do.\"\nexit 0\n",
        );
        let dnf = Dnf5::for_tests(temp.path());

        let error = dnf.remove("tool", true, &mut NoProgress).unwrap_err();

        assert!(matches!(error, RelgetError::Resolution(_)));
    }

    #[test]
    fn remove_requires_confirmation() {
        let temp = tempfile::tempdir().unwrap();
        let marker = temp.path().join("ran");
        script(
            temp.path(),
            "dnf5",
            &format!("#!/bin/sh\ntouch {}\nexit 0\n", marker.display()),
        );
        let dnf = Dnf5::for_tests(temp.path());

        let error = dnf.remove("tool", false, &mut NoProgress).unwrap_err();

        assert!(matches!(error, RelgetError::Usage(_)));
        assert!(!marker.exists());
    }
}
