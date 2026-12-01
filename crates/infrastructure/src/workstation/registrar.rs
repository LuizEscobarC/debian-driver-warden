use std::fs;
use std::os::unix::fs::PermissionsExt;

use application::OperationalError;
use application::ports::RepositoryRegistrar;
use domain::workstation::Repository;

use crate::process::Process;

const WORLD_READABLE: u32 = 0o644;

#[derive(Debug, Default)]
pub struct FingerprintedRepositoryRegistrar {
    process: Process,
}

impl FingerprintedRepositoryRegistrar {
    pub fn normalize(fingerprint: &str) -> String {
        fingerprint.chars().filter(|c| !c.is_whitespace()).collect::<String>().to_uppercase()
    }

    fn primary_fingerprint(&self, key_file: &str) -> Option<String> {
        self.process
            .lines("gpg", &["--show-keys", "--with-colons", key_file])
            .iter()
            .find(|line| line.starts_with("fpr:"))
            .and_then(|line| line.split(':').nth(9).map(Self::normalize))
    }

    fn fail(message: String) -> OperationalError {
        OperationalError::new(message)
    }
}

impl RepositoryRegistrar for FingerprintedRepositoryRegistrar {
    fn register(&self, repository: &Repository) -> Result<String, OperationalError> {
        let workspace = std::env::temp_dir().join(format!("warden-key-{}-{}", repository.name, std::process::id()));
        fs::create_dir_all(&workspace).map_err(|e| Self::fail(e.to_string()))?;
        let key_file = workspace.join("key.asc").display().to_string();
        let downloaded = self.process.succeeds("curl", &["-fsSL", &repository.key_url, "-o", &key_file]);
        let fingerprint = downloaded.then(|| self.primary_fingerprint(&key_file)).flatten();
        let result = match fingerprint {
            None => Err(Self::fail(format!("could not download or read the key from {}", repository.key_url))),
            Some(found) if found != Self::normalize(&repository.fingerprint) => Err(Self::fail(format!(
                "UNEXPECTED key fingerprint {found} (expected {}): repository not added",
                repository.fingerprint
            ))),
            Some(found) => self.install(repository, &key_file, &found),
        };
        let _ = fs::remove_dir_all(&workspace);
        result
    }
}

impl FingerprintedRepositoryRegistrar {
    fn install(&self, repository: &Repository, key_file: &str, fingerprint: &str) -> Result<String, OperationalError> {
        let dearmored = self
            .process
            .run("gpg", &["--dearmor", "--yes", "-o", &repository.keyring, key_file])
            .is_some_and(|o| o.success);
        if !dearmored {
            return Err(Self::fail(format!("could not write the keyring {}", repository.keyring)));
        }
        fs::set_permissions(&repository.keyring, fs::Permissions::from_mode(WORLD_READABLE))
            .and_then(|()| fs::write(&repository.list_file, format!("{}\n", repository.source_line)))
            .map_err(|e| Self::fail(format!("{}: {e}", repository.list_file)))?;
        Ok(format!("{} added ({} → key {fingerprint} verified)", repository.name, repository.list_file))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_fingerprints_for_comparison() {
        assert_eq!(
            FingerprintedRepositoryRegistrar::normalize("b97b 0afc aa1a"),
            FingerprintedRepositoryRegistrar::normalize("B97B0AFCAA1A")
        );
    }
}
