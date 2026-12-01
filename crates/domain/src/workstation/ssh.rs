const OWNER_ONLY: u32 = 0o077;
const WRITABLE_BY_OTHERS: u32 = 0o022;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SshEntryKind {
    Directory,
    PrivateFile,
    PublicFile,
}

impl SshEntryKind {
    pub fn classify(name: &str, is_directory: bool) -> Self {
        if is_directory {
            Self::Directory
        } else if name.ends_with(".pub") || name.starts_with("known_hosts") || name == "authorized_keys" || name == "config" {
            Self::PublicFile
        } else {
            Self::PrivateFile
        }
    }

    fn forbidden_bits(self) -> u32 {
        match self {
            Self::Directory | Self::PrivateFile => OWNER_ONLY,
            Self::PublicFile => WRITABLE_BY_OTHERS,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SshEntry {
    pub path: String,
    pub kind: SshEntryKind,
    pub mode: u32,
}

impl SshEntry {
    pub fn is_insecure(&self) -> bool {
        self.mode & self.kind.forbidden_bits() != 0
    }

    pub fn secure_mode(&self) -> u32 {
        self.mode & !self.kind.forbidden_bits()
    }

    pub fn describe(&self) -> String {
        format!("{} {:o} → {:o}", self.path, self.mode, self.secure_mode())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(name: &str, directory: bool, mode: u32) -> SshEntry {
        SshEntry { path: name.into(), kind: SshEntryKind::classify(name, directory), mode }
    }

    #[test]
    fn private_key_readable_by_group_is_insecure() {
        let key = entry("id_ed25519", false, 0o640);
        assert!(key.is_insecure());
        assert_eq!(key.secure_mode(), 0o600);
    }

    #[test]
    fn public_key_readable_by_everyone_is_fine() {
        assert!(!entry("id_ed25519.pub", false, 0o644).is_insecure());
        assert!(!entry("known_hosts.old", false, 0o644).is_insecure());
    }

    #[test]
    fn config_writable_by_group_is_insecure() {
        let config = entry("config", false, 0o664);
        assert!(config.is_insecure());
        assert_eq!(config.secure_mode(), 0o644);
    }

    #[test]
    fn directory_must_be_owner_only() {
        assert!(entry(".ssh", true, 0o755).is_insecure());
        assert_eq!(entry(".ssh", true, 0o755).secure_mode(), 0o700);
    }
}
