use std::fs;

use application::OperationalError;
use application::ports::{Clock, DebianRepositories};

use crate::clock::LocalClock;

const SOURCES_LIST: &str = "/etc/apt/sources.list";
const RESTRICTED_SUFFIX: &str = " main non-free-firmware";
const COMPLETE_SUFFIX: &str = " main contrib non-free non-free-firmware";

#[derive(Debug, Default)]
pub struct SourcesListRepositories;

impl SourcesListRepositories {
    pub fn with_non_free(sources: &str) -> String {
        sources
            .lines()
            .map(|line| {
                if line.starts_with("deb") && line.contains("debian") && line.ends_with(RESTRICTED_SUFFIX) {
                    format!("{}{COMPLETE_SUFFIX}", &line[..line.len() - RESTRICTED_SUFFIX.len()])
                } else {
                    line.to_owned()
                }
            })
            .collect::<Vec<_>>()
            .join("\n")
            + "\n"
    }
}

impl DebianRepositories for SourcesListRepositories {
    fn enable_non_free_components(&self) -> Result<String, OperationalError> {
        let error = |e: std::io::Error| OperationalError::new(format!("{SOURCES_LIST}: {e}"));
        let original = fs::read_to_string(SOURCES_LIST).map_err(error)?;
        let backup = format!("{SOURCES_LIST}.bak-{}", LocalClock.stamp());
        fs::write(&backup, &original).map_err(error)?;
        fs::write(SOURCES_LIST, Self::with_non_free(&original)).map_err(error)?;
        Ok(format!("components added (backup at {backup})"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adds_contrib_and_non_free_to_debian_lines_only() {
        let sources = "deb http://deb.debian.org/debian/ trixie main non-free-firmware\ndeb https://repo.example trixie main\n";
        let updated = SourcesListRepositories::with_non_free(sources);
        assert!(updated.contains("trixie main contrib non-free non-free-firmware"));
        assert!(updated.contains("https://repo.example trixie main\n"));
    }
}
