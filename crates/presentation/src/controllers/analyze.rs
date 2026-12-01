use std::fs;
use std::path::{Path, PathBuf};

use application::ports::{Clock, Notifier};
use infrastructure::clock::LocalClock;
use infrastructure::notification::DesktopNotifier;

use crate::cli::{AnalyzeOptions, ReportTarget};
use crate::{composition, markdown};

fn destination(target: &ReportTarget) -> Option<PathBuf> {
    match target {
        ReportTarget::Console => None,
        ReportTarget::File(path) => Some(path.clone()),
        ReportTarget::Directory(directory) => Some(directory.join(format!("analysis-{}.md", LocalClock.stamp()))),
    }
}

fn save(path: &Path, content: &str) -> std::io::Result<()> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, content)
}

pub fn run(options: &AnalyzeOptions) -> i32 {
    let report = composition::analyze_system().execute();
    let status = report.status();
    let content = markdown::render(&report);
    match destination(&options.target) {
        None => println!("{content}"),
        Some(path) => match save(&path, &content) {
            Ok(()) => println!("{} — report at {}", markdown::status_line(status), path.display()),
            Err(error) => {
                eprintln!("could not write {}: {error}", path.display());
                return 1;
            }
        },
    }
    if options.notify && !status.is_up_to_date() {
        DesktopNotifier::default().notify(
            "Debian governance",
            &format!("Self-analysis found issues: {}", markdown::status_line(status)),
        );
    }
    status.exit_code()
}
