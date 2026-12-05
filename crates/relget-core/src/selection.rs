use crate::domain::{Release, SelectionPolicy};
use crate::error::{RelgetError, Result};

/// Choose the release to track according to the app's policy.
///
/// Default policy is the newest non-prerelease release by publication time.
/// Drafts are never selected. Ties are broken deterministically by tag.
pub fn select_release<'a>(
    releases: &'a [Release],
    policy: &SelectionPolicy,
) -> Result<&'a Release> {
    let mut candidates: Vec<&Release> = releases
        .iter()
        .filter(|release| release.is_selectable())
        .filter(|release| policy.prereleases || !release.prerelease)
        .collect();

    if candidates.is_empty() {
        return Err(RelgetError::Resolution(
            "no eligible releases found".into(),
        ));
    }

    candidates.sort_by(|left, right| {
        published_at(right)
            .cmp(published_at(left))
            .then_with(|| right.tag.cmp(&left.tag))
    });

    Ok(candidates[0])
}

fn published_at(release: &Release) -> &str {
    release.published_at.as_deref().unwrap_or("")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::source::github::parse_releases;

    const FIXTURE: &str = include_str!("../tests/fixtures/github_releases.json");

    fn releases() -> Vec<Release> {
        parse_releases(FIXTURE).unwrap()
    }

    #[test]
    fn newest_stable_is_selected_by_default() {
        let releases = releases();
        let selected = select_release(&releases, &SelectionPolicy::default()).unwrap();

        assert_eq!(selected.tag, "v2.1.0");
        assert!(!selected.prerelease);
    }

    #[test]
    fn newest_release_including_prereleases_when_enabled() {
        let releases = releases();
        let policy = SelectionPolicy {
            prereleases: true,
            ..SelectionPolicy::default()
        };
        let selected = select_release(&releases, &policy).unwrap();

        assert_eq!(selected.tag, "v2.2.0-rc1");
        assert!(selected.prerelease);
    }

    #[test]
    fn empty_release_list_is_an_error() {
        let error = select_release(&[], &SelectionPolicy::default()).unwrap_err();
        assert!(matches!(error, RelgetError::Resolution(_)));
    }

    #[test]
    fn only_prereleases_without_opt_in_is_an_error() {
        let releases: Vec<Release> = releases()
            .into_iter()
            .filter(|release| release.prerelease)
            .collect();

        let error = select_release(&releases, &SelectionPolicy::default()).unwrap_err();
        assert!(matches!(error, RelgetError::Resolution(_)));
    }
}
