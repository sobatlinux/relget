use std::io;
use std::path::Path;

use crate::error::{RelgetError, Result};

/// Download `url` to `destination`, writing through a temporary file first.
pub fn download(url: &str, destination: &Path) -> Result<u64> {
    let client = reqwest::blocking::Client::builder()
        .user_agent(format!("relget/{}", crate::VERSION))
        .timeout(std::time::Duration::from_secs(300))
        .build()
        .map_err(|error| RelgetError::Resolution(format!("cannot build HTTP client: {error}")))?;

    let mut response = client
        .get(url)
        .send()
        .map_err(|error| RelgetError::Resolution(format!("download failed: {error}")))?;

    if !response.status().is_success() {
        return Err(RelgetError::Resolution(format!(
            "download failed with HTTP {}",
            response.status()
        )));
    }

    if let Some(parent) = destination.parent() {
        std::fs::create_dir_all(parent)?;
    }

    let temporary = destination.with_extension("part");
    {
        let mut file = std::fs::File::create(&temporary)?;
        io::copy(&mut response, &mut file)?;
    }
    std::fs::rename(&temporary, destination)?;

    Ok(std::fs::metadata(destination)?.len())
}
