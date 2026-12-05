use std::io::Write;
use std::path::Path;

use sha2::{Digest, Sha256};

use crate::command;
use crate::error::{RelgetError, Result};
use crate::version::Evr;

const QUERY_FORMAT: &str = "%{NAME}\t%{EPOCH}\t%{VERSION}\t%{RELEASE}\t%{ARCH}\n";

/// Metadata read from an RPM file or the installed package database.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RpmPackage {
    pub name: String,
    pub evr: Evr,
    pub arch: String,
}

/// Outcome of `rpm --checksig`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SignatureStatus {
    /// Signature present and trusted.
    Ok,
    /// Signature present but the signing key is not imported.
    UnknownKey,
    /// No signature; digests only.
    Unsigned,
    /// Signature present but invalid, or the check could not run.
    Failed { detail: String },
}

impl SignatureStatus {
    pub fn is_trusted(&self) -> bool {
        matches!(self, Self::Ok)
    }
}

/// Verification details for a downloaded RPM.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerificationReport {
    pub sha256: String,
    pub expected_sha256: Option<String>,
    pub checksum_matches: Option<bool>,
    pub signature: SignatureStatus,
}

impl VerificationReport {
    /// Refuse installation when a published digest does not match.
    pub fn require_checksum(&self) -> Result<()> {
        if self.checksum_matches == Some(false) {
            return Err(RelgetError::Resolution(format!(
                "checksum mismatch: expected {}, computed {}",
                self.expected_sha256.as_deref().unwrap_or("(none)"),
                self.sha256
            )));
        }
        Ok(())
    }

    /// Human-readable warnings shown in the install plan.
    pub fn warnings(&self) -> Vec<String> {
        let mut warnings = Vec::new();

        if self.checksum_matches == Some(false) {
            warnings.push("checksum does not match the published digest".into());
        }

        match &self.signature {
            SignatureStatus::Ok => {}
            SignatureStatus::UnknownKey => {
                warnings.push("signature key is not imported (NOKEY)".into());
            }
            SignatureStatus::Unsigned => {
                warnings.push("package is not signed; only digests were verified".into());
            }
            SignatureStatus::Failed { detail } => {
                warnings.push(format!("signature check failed: {detail}"));
            }
        }

        warnings
    }
}

/// Read metadata from a local RPM file.
pub fn query_rpm_file(path: &Path) -> Result<RpmPackage> {
    let path = path
        .to_str()
        .ok_or_else(|| RelgetError::Resolution("RPM path is not valid UTF-8".into()))?;
    let output = command::run("rpm", &["-qp", "--qf", QUERY_FORMAT, path])?;

    if !output.status.success() {
        return Err(RelgetError::PackageManager(format!(
            "rpm -qp failed: {}",
            command::stderr(&output)
        )));
    }

    parse_package_line(&command::stdout(&output))
}

/// Read metadata from a partial RPM prefix (headers only).
///
/// `rpm -qp` does not need the payload, so a bounded prefix is enough. Never
/// run signature verification on a prefix: payload digests are expected to be
/// incomplete.
pub fn query_prefix(bytes: &[u8]) -> Result<RpmPackage> {
    let mut file = tempfile::Builder::new()
        .prefix("relget-header-")
        .suffix(".rpm")
        .tempfile()?;
    file.write_all(bytes)?;
    file.flush()?;

    query_rpm_file(file.path())
}

/// Read metadata for an installed package, or `None` when it is not installed.
pub fn query_installed(name: &str) -> Result<Option<RpmPackage>> {
    let output = command::run("rpm", &["-q", "--qf", QUERY_FORMAT, name])?;

    if !output.status.success() {
        return Ok(None);
    }

    parse_package_line(&command::stdout(&output)).map(Some)
}

/// Run `rpm --checksig` and classify the result. Never imports keys.
pub fn check_signature(path: &Path) -> Result<SignatureStatus> {
    let path = path
        .to_str()
        .ok_or_else(|| RelgetError::Resolution("RPM path is not valid UTF-8".into()))?;
    let output = command::run("rpm", &["--checksig", "-v", path])?;
    let combined = format!("{}\n{}", command::stdout(&output), command::stderr(&output));

    Ok(classify_signature(&combined, output.status.success()))
}

/// SHA-256 of a file, lowercase hex.
pub fn sha256_file(path: &Path) -> Result<String> {
    let mut file = std::fs::File::open(path)?;
    let mut hasher = Sha256::new();
    std::io::copy(&mut file, &mut hasher)?;
    Ok(format!("{:x}", hasher.finalize()))
}

/// Compute the local digest and compare it with the source's published digest.
pub fn verify_rpm(path: &Path, expected_digest: Option<&str>) -> Result<VerificationReport> {
    let sha256 = sha256_file(path)?;
    let expected_sha256 = expected_digest.map(normalize_digest).transpose()?;
    let checksum_matches = expected_sha256
        .as_ref()
        .map(|expected| expected.eq_ignore_ascii_case(&sha256));
    let signature = check_signature(path)?;

    Ok(VerificationReport {
        sha256,
        expected_sha256,
        checksum_matches,
        signature,
    })
}

/// True when a package with the same EVR now has a different digest.
pub fn digest_changed(previous_sha256: Option<&str>, current_sha256: &str) -> bool {
    previous_sha256.is_some_and(|previous| !previous.eq_ignore_ascii_case(current_sha256))
}

fn normalize_digest(digest: &str) -> Result<String> {
    let (algorithm, value) = match digest.split_once(':') {
        Some((algorithm, value)) => (algorithm, value),
        None => ("sha256", digest),
    };

    if !algorithm.eq_ignore_ascii_case("sha256") {
        return Err(RelgetError::Resolution(format!(
            "unsupported digest algorithm `{algorithm}`; only sha256 is supported"
        )));
    }
    if value.is_empty() {
        return Err(RelgetError::Resolution("empty digest value".into()));
    }

    Ok(value.to_ascii_lowercase())
}

fn parse_package_line(line: &str) -> Result<RpmPackage> {
    let mut fields = line.trim().split('\t');
    let name = fields
        .next()
        .filter(|value| !value.is_empty())
        .ok_or_else(|| RelgetError::PackageManager("rpm returned no package name".into()))?;
    let epoch = fields
        .next()
        .ok_or_else(|| RelgetError::PackageManager("rpm returned no epoch".into()))?;
    let version = fields
        .next()
        .ok_or_else(|| RelgetError::PackageManager("rpm returned no version".into()))?;
    let release = fields
        .next()
        .ok_or_else(|| RelgetError::PackageManager("rpm returned no release".into()))?;
    let arch = fields
        .next()
        .ok_or_else(|| RelgetError::PackageManager("rpm returned no architecture".into()))?;

    let epoch = if epoch == "(none)" {
        0
    } else {
        epoch.parse::<u64>().map_err(|_| {
            RelgetError::PackageManager(format!("invalid epoch from rpm: `{epoch}`"))
        })?
    };
    let release = if release == "(none)" {
        None
    } else {
        Some(release.to_owned())
    };

    Ok(RpmPackage {
        name: name.to_owned(),
        evr: Evr {
            epoch,
            version: version.to_owned(),
            release,
        },
        arch: arch.to_owned(),
    })
}

fn classify_signature(text: &str, success: bool) -> SignatureStatus {
    let lower = text.to_ascii_lowercase();
    let lines: Vec<&str> = lower.lines().collect();

    if lower.contains("nokey") {
        return SignatureStatus::UnknownKey;
    }
    if lines
        .iter()
        .any(|line| line.contains("bad") || line.contains("not ok") || line.contains("missing"))
    {
        return SignatureStatus::Failed {
            detail: first_line(text),
        };
    }
    // A signed package reports a signature line ending in OK. An unsigned one
    // reports "signature: NOTFOUND" plus digest lines that also contain "OK",
    // so the check has to be line-aware.
    if lines
        .iter()
        .any(|line| line.contains("signature") && line.contains("ok") && !line.contains("notfound"))
    {
        return SignatureStatus::Ok;
    }
    if lines
        .iter()
        .any(|line| line.contains("digest") && line.contains("ok"))
    {
        return SignatureStatus::Unsigned;
    }
    if success {
        SignatureStatus::Unsigned
    } else {
        SignatureStatus::Failed {
            detail: first_line(text),
        }
    }
}

fn first_line(text: &str) -> String {
    text.lines().next().unwrap_or("").trim().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_rpm_query_output() {
        let package = parse_package_line("bash\t(none)\t5.3.15\t2.fc45\tx86_64").unwrap();

        assert_eq!(package.name, "bash");
        assert_eq!(package.evr.epoch, 0);
        assert_eq!(package.evr.version, "5.3.15");
        assert_eq!(package.evr.release.as_deref(), Some("2.fc45"));
        assert_eq!(package.arch, "x86_64");

        let package = parse_package_line("tool\t1\t2.0\t3\tnoarch").unwrap();
        assert_eq!(package.evr.epoch, 1);
    }

    #[test]
    fn rejects_incomplete_rpm_query_output() {
        assert!(parse_package_line("bash\t(none)\t5.3.15").is_err());
        assert!(parse_package_line("").is_err());
    }

    #[test]
    fn classifies_signature_output() {
        let signed = "Header OpenPGP V4 RSA/SHA256 signature, key fingerprint: abc: OK\nPayload SHA256 digest: OK";
        assert_eq!(classify_signature(signed, true), SignatureStatus::Ok);

        let no_key = "Header OpenPGP V4 RSA/SHA256 signature, key ID abc: NOKEY";
        assert_eq!(
            classify_signature(no_key, true),
            SignatureStatus::UnknownKey
        );

        let unsigned = "digests OK";
        assert_eq!(
            classify_signature(unsigned, true),
            SignatureStatus::Unsigned
        );

        let unsigned_with_notfound = "Header OpenPGP DSA signature: NOTFOUND\n\
            Header OpenPGP RSA signature: NOTFOUND\n\
            Header SHA256 digest: OK\n\
            Payload SHA256 digest: OK";
        assert_eq!(
            classify_signature(unsigned_with_notfound, true),
            SignatureStatus::Unsigned
        );

        let bad = "Header SHA256 digest: BAD";
        assert!(matches!(
            classify_signature(bad, false),
            SignatureStatus::Failed { .. }
        ));
    }

    #[test]
    fn digest_normalization_and_change_detection() {
        assert_eq!(normalize_digest("sha256:ABC").unwrap(), "abc");
        assert_eq!(normalize_digest("ABC").unwrap(), "abc");
        assert!(normalize_digest("md5:abc").is_err());

        assert!(!digest_changed(None, "abc"));
        assert!(!digest_changed(Some("ABC"), "abc"));
        assert!(digest_changed(Some("abc"), "def"));
    }

    #[test]
    fn detects_checksum_mismatch_from_a_real_file() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("payload");
        std::fs::write(&path, b"hello").unwrap();

        // sha256("hello") = 2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824
        let report = verify_rpm(
            &path,
            Some("sha256:2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824"),
        )
        .unwrap();
        assert_eq!(report.checksum_matches, Some(true));
        assert!(report.require_checksum().is_ok());

        let report = verify_rpm(&path, Some("sha256:deadbeef")).unwrap();
        assert_eq!(report.checksum_matches, Some(false));
        assert!(report.require_checksum().is_err());
        assert!(report
            .warnings()
            .iter()
            .any(|warning| warning.contains("checksum")));
    }
}
