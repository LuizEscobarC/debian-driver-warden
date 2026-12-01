use std::env;
use std::os::unix::fs::chown;
use std::path::{Path, PathBuf};

use crate::files;
use crate::process::Process;

const INVOKING_USER_VARIABLES: [&str; 2] = ["PKEXEC_UID", "SUDO_UID"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TargetUser {
    pub name: String,
    pub uid: u32,
    pub gid: u32,
    pub home: PathBuf,
    pub shell: String,
    pub elevated: bool,
}

impl TargetUser {
    fn effective_uid() -> Option<u32> {
        files::read("/proc/self/status")?
            .lines()
            .find(|line| line.starts_with("Uid:"))?
            .split_whitespace()
            .nth(2)?
            .parse()
            .ok()
    }

    pub fn parse_passwd(entry: &str, elevated: bool) -> Option<Self> {
        let fields: Vec<&str> = entry.trim().split(':').collect();
        Some(Self {
            name: fields.first()?.to_string(),
            uid: fields.get(2)?.parse().ok()?,
            gid: fields.get(3)?.parse().ok()?,
            home: PathBuf::from(fields.get(5)?),
            shell: fields.get(6)?.to_string(),
            elevated,
        })
    }

    pub fn resolve() -> Option<Self> {
        let invoking = INVOKING_USER_VARIABLES.iter().find_map(|name| env::var(name).ok()?.parse::<u32>().ok());
        let uid = invoking.or_else(Self::effective_uid)?;
        let elevated = invoking.is_some() || uid == 0;
        Self::parse_passwd(&Process.text("getent", &["passwd", &uid.to_string()]), elevated)
    }

    pub fn path(&self, relative: &str) -> PathBuf {
        match relative.strip_prefix("~/") {
            Some(rest) => self.home.join(rest),
            None => PathBuf::from(relative),
        }
    }

    pub fn display(&self, path: &Path) -> String {
        path.strip_prefix(&self.home)
            .map(|rest| format!("~/{}", rest.display()))
            .unwrap_or_else(|_| path.display().to_string())
    }

    pub fn hand_over(&self, path: &Path) {
        if self.elevated {
            let _ = chown(path, Some(self.uid), Some(self.gid));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn user() -> TargetUser {
        TargetUser::parse_passwd("dev:x:1000:1000:Dev,,,:/home/dev:/bin/bash", true).expect("passwd")
    }

    #[test]
    fn parses_a_passwd_entry() {
        let user = user();
        assert_eq!((user.uid, user.gid), (1000, 1000));
        assert_eq!(user.home, PathBuf::from("/home/dev"));
        assert_eq!(user.shell, "/bin/bash");
    }

    #[test]
    fn expands_and_hides_the_home_directory() {
        let user = user();
        assert_eq!(user.path("~/.ssh"), PathBuf::from("/home/dev/.ssh"));
        assert_eq!(user.display(Path::new("/home/dev/.ssh/config")), "~/.ssh/config");
    }
}
