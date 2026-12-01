use std::env;
use std::path::{Path, PathBuf};

const MARKER: &str = "CLAUDE.md";

pub fn root() -> PathBuf {
    env::var_os("CLAUDE_PROJECT_DIR")
        .map(PathBuf::from)
        .or_else(|| env::current_exe().ok().and_then(|exe| ancestor_with_marker(&exe)))
        .or_else(|| env::current_dir().ok().and_then(|dir| ancestor_with_marker(&dir)))
        .unwrap_or_else(|| PathBuf::from("."))
}

fn ancestor_with_marker(start: &Path) -> Option<PathBuf> {
    start
        .ancestors()
        .find(|directory| directory.join(MARKER).is_file() && directory.join("Cargo.toml").is_file())
        .map(Path::to_path_buf)
}

pub fn reports() -> PathBuf {
    root().join("reports")
}

pub fn audit_log() -> PathBuf {
    root().join(".claude/logs/audit.jsonl")
}

pub fn latest_snapshot() -> PathBuf {
    reports().join("latest-snapshot.json")
}

pub fn workstation_manifest() -> PathBuf {
    root().join("config/workstation.json")
}
