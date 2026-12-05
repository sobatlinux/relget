use std::cmp::Ordering;
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::error::{RelgetError, Result};

/// RPM epoch-version-release.
///
/// Ordering follows RPM rules: numeric epoch, then `rpmvercmp` on the version,
/// then `rpmvercmp` on the release.
#[derive(Debug, Clone)]
pub struct Evr {
    pub epoch: u64,
    pub version: String,
    pub release: Option<String>,
}

impl Evr {
    pub fn parse(value: &str) -> Result<Self> {
        let value = value.trim();
        if value.is_empty() {
            return Err(RelgetError::Resolution("empty EVR".into()));
        }

        let (epoch, rest) = match value.split_once(':') {
            Some((epoch, rest)) => {
                let epoch = epoch.parse::<u64>().map_err(|_| {
                    RelgetError::Resolution(format!("invalid epoch in EVR `{value}`"))
                })?;
                (epoch, rest)
            }
            None => (0, value),
        };

        let (version, release) = match rest.rsplit_once('-') {
            Some((version, release)) if !release.is_empty() => {
                (version.to_owned(), Some(release.to_owned()))
            }
            _ => (rest.to_owned(), None),
        };

        if version.is_empty() {
            return Err(RelgetError::Resolution(format!(
                "missing version in EVR `{value}`"
            )));
        }

        Ok(Self {
            epoch,
            version,
            release,
        })
    }
}

impl PartialEq for Evr {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for Evr {}

impl PartialOrd for Evr {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Evr {
    fn cmp(&self, other: &Self) -> Ordering {
        self.epoch
            .cmp(&other.epoch)
            .then_with(|| rpmvercmp(&self.version, &other.version))
            .then_with(|| {
                rpmvercmp(
                    self.release.as_deref().unwrap_or(""),
                    other.release.as_deref().unwrap_or(""),
                )
            })
    }
}

impl fmt::Display for Evr {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.epoch == 0 {
            write!(formatter, "{}", self.version)?;
        } else {
            write!(formatter, "{}:{}", self.epoch, self.version)?;
        }
        if let Some(release) = &self.release {
            write!(formatter, "-{release}")?;
        }
        Ok(())
    }
}

/// The result of comparing a candidate package with the installed one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UpdateStatus {
    NotInstalled,
    UpToDate,
    UpdateAvailable,
    /// The installed state could not be determined (for example, the package
    /// name is unknown and the RPM header could not be read).
    Unknown,
}

pub fn update_status(installed: Option<&Evr>, candidate: &Evr) -> UpdateStatus {
    match installed {
        None => UpdateStatus::NotInstalled,
        Some(installed) if candidate > installed => UpdateStatus::UpdateAvailable,
        Some(_) => UpdateStatus::UpToDate,
    }
}

/// Compare two RPM version strings using the `rpmvercmp` algorithm.
///
/// Handles separators, numeric/alphabetic segment changes, leading zeros, and
/// `~` prerelease ordering. `^` is treated as a separator, which gives the
/// expected "after base, before next segment" ordering for the common case.
pub fn rpmvercmp(left: &str, right: &str) -> Ordering {
    if left == right {
        return Ordering::Equal;
    }

    let a = left.as_bytes();
    let b = right.as_bytes();
    let mut i = 0;
    let mut j = 0;

    while i < a.len() || j < b.len() {
        while i < a.len() && !a[i].is_ascii_alphanumeric() && a[i] != b'~' {
            i += 1;
        }
        while j < b.len() && !b[j].is_ascii_alphanumeric() && b[j] != b'~' {
            j += 1;
        }

        let a_tilde = i < a.len() && a[i] == b'~';
        let b_tilde = j < b.len() && b[j] == b'~';
        if a_tilde || b_tilde {
            if a_tilde && b_tilde {
                i += 1;
                j += 1;
                continue;
            }
            return if a_tilde {
                Ordering::Less
            } else {
                Ordering::Greater
            };
        }

        if i >= a.len() || j >= b.len() {
            break;
        }

        let a_digit = a[i].is_ascii_digit();
        let b_digit = b[j].is_ascii_digit();
        if a_digit != b_digit {
            return if a_digit {
                Ordering::Greater
            } else {
                Ordering::Less
            };
        }

        let a_start = i;
        if a_digit {
            while i < a.len() && a[i].is_ascii_digit() {
                i += 1;
            }
        } else {
            while i < a.len() && a[i].is_ascii_alphabetic() {
                i += 1;
            }
        }

        let b_start = j;
        if a_digit {
            while j < b.len() && b[j].is_ascii_digit() {
                j += 1;
            }
        } else {
            while j < b.len() && b[j].is_ascii_alphabetic() {
                j += 1;
            }
        }

        let a_segment = &a[a_start..i];
        let b_segment = &b[b_start..j];
        let ordering = if a_digit {
            let a_trimmed = trim_leading_zeros(a_segment);
            let b_trimmed = trim_leading_zeros(b_segment);
            a_trimmed
                .len()
                .cmp(&b_trimmed.len())
                .then_with(|| a_trimmed.cmp(b_trimmed))
        } else {
            a_segment.cmp(b_segment)
        };

        if ordering != Ordering::Equal {
            return ordering;
        }
    }

    if i < a.len() && a[i] == b'~' {
        return Ordering::Less;
    }
    if j < b.len() && b[j] == b'~' {
        return Ordering::Greater;
    }

    if i < a.len() {
        Ordering::Greater
    } else if j < b.len() {
        Ordering::Less
    } else {
        Ordering::Equal
    }
}

fn trim_leading_zeros(segment: &[u8]) -> &[u8] {
    let mut start = 0;
    while start + 1 < segment.len() && segment[start] == b'0' {
        start += 1;
    }
    &segment[start..]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn evr(value: &str) -> Evr {
        Evr::parse(value).unwrap()
    }

    #[test]
    fn parses_epoch_version_and_release() {
        let parsed = evr("1:2.3-4");
        assert_eq!(parsed.epoch, 1);
        assert_eq!(parsed.version, "2.3");
        assert_eq!(parsed.release.as_deref(), Some("4"));
        assert_eq!(parsed.to_string(), "1:2.3-4");

        let parsed = evr("2.3");
        assert_eq!(parsed.epoch, 0);
        assert_eq!(parsed.version, "2.3");
        assert_eq!(parsed.release, None);
        assert_eq!(parsed.to_string(), "2.3");
    }

    #[test]
    fn rejects_invalid_evr_strings() {
        assert!(Evr::parse("").is_err());
        assert!(Evr::parse("x:1.0").is_err());
        assert!(Evr::parse(":").is_err());
    }

    #[test]
    fn epoch_dominates_version_and_release() {
        assert!(evr("1:1.0-1") > evr("2.0-99"));
        assert!(evr("0:2.0") > evr("0:1.0"));
    }

    #[test]
    fn release_is_compared_after_version() {
        assert!(evr("1.0-2") > evr("1.0-1"));
        assert_eq!(evr("1.0-01"), evr("1.0-1"));
    }

    #[test]
    fn leading_zeros_do_not_change_numeric_segments() {
        assert_eq!(evr("1.01"), evr("1.1"));
        assert_eq!(rpmvercmp("1.010", "1.10"), Ordering::Equal);
    }

    #[test]
    fn longer_numeric_segment_is_newer() {
        assert_eq!(rpmvercmp("1.10", "1.9"), Ordering::Greater);
        assert_eq!(rpmvercmp("1.9", "1.10"), Ordering::Less);
        assert_eq!(rpmvercmp("1.0.1", "1.0"), Ordering::Greater);
        assert_eq!(rpmvercmp("1.0", "1.0.1"), Ordering::Less);
    }

    #[test]
    fn tilde_sorts_before_everything() {
        assert_eq!(rpmvercmp("1.0~rc1", "1.0"), Ordering::Less);
        assert_eq!(rpmvercmp("1.0", "1.0~rc1"), Ordering::Greater);
        assert_eq!(rpmvercmp("1.0~rc1", "1.0~rc2"), Ordering::Less);
        assert_eq!(rpmvercmp("1.0~rc10", "1.0~rc2"), Ordering::Greater);
    }

    #[test]
    fn alphabetic_segments_sort_lower_than_numeric() {
        assert_eq!(rpmvercmp("1.0a", "1.0.1"), Ordering::Less);
        assert_eq!(rpmvercmp("1.0.1", "1.0a"), Ordering::Greater);
        assert_eq!(rpmvercmp("1.0a", "1.0b"), Ordering::Less);
        assert_eq!(rpmvercmp("1.0a", "1.0"), Ordering::Greater);
    }

    #[test]
    fn separators_are_ignored() {
        assert_eq!(rpmvercmp("1.0-1", "1.0_1"), Ordering::Equal);
        assert_eq!(rpmvercmp("1.0.0", "1.0-0"), Ordering::Equal);
    }

    #[test]
    fn caret_sorts_after_base_and_before_next_segment() {
        assert_eq!(rpmvercmp("1.0^git1", "1.0"), Ordering::Greater);
        assert_eq!(rpmvercmp("1.0^git1", "1.0.1"), Ordering::Less);
    }

    #[test]
    fn update_status_serializes_snake_case_including_unknown() {
        assert_eq!(
            serde_json::to_string(&UpdateStatus::NotInstalled).unwrap(),
            "\"not_installed\""
        );
        assert_eq!(
            serde_json::to_string(&UpdateStatus::UpToDate).unwrap(),
            "\"up_to_date\""
        );
        assert_eq!(
            serde_json::to_string(&UpdateStatus::UpdateAvailable).unwrap(),
            "\"update_available\""
        );
        assert_eq!(
            serde_json::to_string(&UpdateStatus::Unknown).unwrap(),
            "\"unknown\""
        );
    }

    #[test]
    fn update_status_uses_rpm_ordering() {
        let candidate = evr("1.2.0-1");

        assert_eq!(update_status(None, &candidate), UpdateStatus::NotInstalled);
        assert_eq!(
            update_status(Some(&evr("1.2.0-1")), &candidate),
            UpdateStatus::UpToDate
        );
        assert_eq!(
            update_status(Some(&evr("1.1.0-1")), &candidate),
            UpdateStatus::UpdateAvailable
        );
        assert_eq!(
            update_status(Some(&evr("1.3.0-1")), &candidate),
            UpdateStatus::UpToDate
        );
    }
}
