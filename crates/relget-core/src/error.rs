/// Exit codes used by the CLI. Kept stable so scripts can branch on failures.
pub mod exit {
    pub const OK: i32 = 0;
    pub const GENERAL: i32 = 1;
    pub const USAGE: i32 = 2;
    pub const UNSUPPORTED_HOST: i32 = 3;
    pub const RATE_LIMITED: i32 = 4;
    pub const RESOLUTION: i32 = 5;
    pub const PACKAGE_MANAGER: i32 = 6;
}

/// Errors surfaced by the core and translated to exit codes by the CLI.
#[derive(Debug, thiserror::Error)]
pub enum RelgetError {
    #[error("{0}")]
    Usage(String),

    #[error("unsupported host: {0}")]
    UnsupportedHost(String),

    #[error("GitHub rate limit reached: {0}")]
    RateLimited(String),

    #[error("release resolution failed: {0}")]
    Resolution(String),

    #[error("package manager failed: {0}")]
    PackageManager(String),

    #[error("state error: {0}")]
    State(String),

    #[error(transparent)]
    Io(#[from] std::io::Error),

    #[error(transparent)]
    Database(#[from] rusqlite::Error),

    #[error(transparent)]
    Json(#[from] serde_json::Error),
}

impl RelgetError {
    pub fn exit_code(&self) -> i32 {
        match self {
            Self::Usage(_) => exit::USAGE,
            Self::UnsupportedHost(_) => exit::UNSUPPORTED_HOST,
            Self::RateLimited(_) => exit::RATE_LIMITED,
            Self::Resolution(_) => exit::RESOLUTION,
            Self::PackageManager(_) => exit::PACKAGE_MANAGER,
            Self::State(_) | Self::Io(_) | Self::Database(_) | Self::Json(_) => exit::GENERAL,
        }
    }
}

pub type Result<T> = std::result::Result<T, RelgetError>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exit_codes_are_distinct_per_error_class() {
        let cases = [
            (RelgetError::Usage("bad flag".into()), exit::USAGE),
            (
                RelgetError::UnsupportedHost("not fedora".into()),
                exit::UNSUPPORTED_HOST,
            ),
            (
                RelgetError::RateLimited("50/50".into()),
                exit::RATE_LIMITED,
            ),
            (
                RelgetError::Resolution("no rpm".into()),
                exit::RESOLUTION,
            ),
            (
                RelgetError::PackageManager("dnf failed".into()),
                exit::PACKAGE_MANAGER,
            ),
            (RelgetError::State("db".into()), exit::GENERAL),
            (
                RelgetError::Io(std::io::Error::other("io")),
                exit::GENERAL,
            ),
            (
                RelgetError::Json(serde_json::from_str::<serde_json::Value>("{").unwrap_err()),
                exit::GENERAL,
            ),
        ];

        for (error, expected) in cases {
            assert_eq!(error.exit_code(), expected, "unexpected code for {error}");
        }
    }

    #[test]
    fn error_classes_have_distinct_codes() {
        let codes = [
            exit::USAGE,
            exit::UNSUPPORTED_HOST,
            exit::RATE_LIMITED,
            exit::RESOLUTION,
            exit::PACKAGE_MANAGER,
        ];
        for (index, left) in codes.iter().enumerate() {
            for right in &codes[index + 1..] {
                assert_ne!(left, right);
            }
        }
    }
}
