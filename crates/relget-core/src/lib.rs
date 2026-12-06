//! Core library for `relget`.
//!
//! The core is frontend-agnostic: it owns upstream release resolution, the
//! application registry and state, and the dnf5/rpm adapter. The CLI and the
//! future GUI are thin frontends over these types.

pub mod asset;
pub mod cache;
pub mod command;
pub mod dnf;
pub mod domain;
pub mod download;
pub mod error;
pub mod host;
pub mod lock;
pub mod operations;
pub mod paths;
pub mod progress;
pub mod rpm;
pub mod selection;
pub mod source;
pub mod state;
pub mod util;
pub mod version;

pub use error::{RelgetError, Result};

/// Version of the core library, shared by all frontends.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
