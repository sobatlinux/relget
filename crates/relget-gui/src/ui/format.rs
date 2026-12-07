use relget_core::dnf::PlanAction;
use relget_core::rpm::SignatureStatus;
use relget_core::version::UpdateStatus;

pub fn status_label(status: UpdateStatus) -> &'static str {
    match status {
        UpdateStatus::NotInstalled => "not installed",
        UpdateStatus::UpToDate => "up to date",
        UpdateStatus::UpdateAvailable => "update available",
        UpdateStatus::Unknown => "unknown",
    }
}

pub fn row_status_label(status: UpdateStatus) -> &'static str {
    match status {
        UpdateStatus::NotInstalled => "Not installed",
        UpdateStatus::UpToDate => "Up to date",
        UpdateStatus::UpdateAvailable => "Update available",
        UpdateStatus::Unknown => "Unknown",
    }
}

pub fn row_summary(
    status: UpdateStatus,
    upstream: Option<&str>,
    installed: Option<&str>,
    candidate: Option<&str>,
) -> String {
    let version = match status {
        UpdateStatus::UpToDate => installed.or(upstream),
        UpdateStatus::UpdateAvailable => upstream.or(candidate),
        UpdateStatus::NotInstalled => candidate.or(upstream),
        UpdateStatus::Unknown => upstream,
    };

    match version {
        Some(version) => format!("{} ({version})", row_status_label(status)),
        None => row_status_label(status).to_owned(),
    }
}

pub fn value_or<'a>(value: Option<&'a str>, fallback: &'a str) -> &'a str {
    value.unwrap_or(fallback)
}

pub fn plan_action_label(action: PlanAction) -> &'static str {
    match action {
        PlanAction::Install => "Install",
        PlanAction::Upgrade => "Upgrade",
        PlanAction::UpToDate => "Up to date",
    }
}

pub fn checksum_label(matches: Option<bool>) -> &'static str {
    match matches {
        Some(true) => "matches published digest",
        Some(false) => "does not match published digest",
        None => "no published digest",
    }
}

pub fn signature_label(status: &SignatureStatus) -> String {
    match status {
        SignatureStatus::Ok => "verified".into(),
        SignatureStatus::UnknownKey => "unknown key (NOKEY)".into(),
        SignatureStatus::Unsigned => "unsigned".into(),
        SignatureStatus::Failed { detail } => format!("check failed: {detail}"),
    }
}

pub fn cache_label(used_cache: bool) -> &'static str {
    if used_cache {
        "using cached download"
    } else {
        "downloaded now"
    }
}

pub fn filter_matches(search_text: &str, query: &str) -> bool {
    let query = query.trim().to_lowercase();
    query.is_empty() || search_text.to_lowercase().contains(&query)
}

pub fn aggregate_warnings(warnings: &[String]) -> Option<String> {
    match warnings {
        [] => None,
        [only] => Some(only.clone()),
        _ => Some(format!(
            "{} warnings. Latest: {}",
            warnings.len(),
            warnings.last().expect("non-empty")
        )),
    }
}

pub fn human_size(bytes: u64) -> String {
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
    fn status_labels_cover_every_state() {
        assert_eq!(status_label(UpdateStatus::NotInstalled), "not installed");
        assert_eq!(status_label(UpdateStatus::UpToDate), "up to date");
        assert_eq!(
            status_label(UpdateStatus::UpdateAvailable),
            "update available"
        );
        assert_eq!(status_label(UpdateStatus::Unknown), "unknown");
    }

    #[test]
    fn row_summaries_use_the_relevant_version() {
        assert_eq!(
            row_summary(UpdateStatus::UpToDate, Some("9.3.8"), Some("9.3.8"), None),
            "Up to date (9.3.8)"
        );
        assert_eq!(
            row_summary(
                UpdateStatus::UpdateAvailable,
                Some("9.4.0"),
                Some("9.3.8"),
                Some("9.4.0-1"),
            ),
            "Update available (9.4.0)"
        );
        assert_eq!(
            row_summary(
                UpdateStatus::NotInstalled,
                Some("9.4.0"),
                None,
                Some("9.4.0-1"),
            ),
            "Not installed (9.4.0-1)"
        );
        assert_eq!(
            row_summary(UpdateStatus::Unknown, Some("9.4.0"), None, None),
            "Unknown (9.4.0)"
        );
        assert_eq!(
            row_summary(UpdateStatus::Unknown, None, None, None),
            "Unknown"
        );
    }

    #[test]
    fn sizes_are_human_readable() {
        assert_eq!(human_size(12), "12 B");
        assert_eq!(human_size(2048), "2.0 KiB");
        assert_eq!(human_size(5 * 1024 * 1024), "5.0 MiB");
    }

    #[test]
    fn missing_values_use_explicit_fallbacks() {
        assert_eq!(value_or(None, "unknown"), "unknown");
        assert_eq!(value_or(None, "not installed"), "not installed");
        assert_eq!(value_or(Some("9.0.0"), "unknown"), "9.0.0");
    }

    #[test]
    fn filters_are_case_insensitive_and_trimmed() {
        let text = "github:owner/repo tool 9.0.0";
        assert!(filter_matches(text, ""));
        assert!(filter_matches(text, "  OWNER "));
        assert!(filter_matches(text, "tool"));
        assert!(!filter_matches(text, "other"));
    }

    #[test]
    fn warnings_aggregate_with_a_count() {
        assert_eq!(aggregate_warnings(&[]), None);
        assert_eq!(aggregate_warnings(&["one".into()]), Some("one".to_string()));
        assert_eq!(
            aggregate_warnings(&["one".into(), "two".into()]),
            Some("2 warnings. Latest: two".to_string())
        );
    }

    #[test]
    fn plan_labels_describe_verification() {
        assert_eq!(plan_action_label(PlanAction::Install), "Install");
        assert_eq!(plan_action_label(PlanAction::Upgrade), "Upgrade");
        assert_eq!(plan_action_label(PlanAction::UpToDate), "Up to date");
        assert_eq!(checksum_label(Some(true)), "matches published digest");
        assert_eq!(
            checksum_label(Some(false)),
            "does not match published digest"
        );
        assert_eq!(checksum_label(None), "no published digest");
        assert_eq!(signature_label(&SignatureStatus::Ok), "verified");
        assert_eq!(
            signature_label(&SignatureStatus::UnknownKey),
            "unknown key (NOKEY)"
        );
        assert_eq!(
            signature_label(&SignatureStatus::Failed {
                detail: "bad".into()
            }),
            "check failed: bad"
        );
        assert_eq!(cache_label(true), "using cached download");
        assert_eq!(cache_label(false), "downloaded now");
    }
}
