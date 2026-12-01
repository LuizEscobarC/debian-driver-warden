use std::fs;
use std::path::{Path, PathBuf};

use application::ports::{Clock, Notifier};
use application::use_cases::Diagnosis;
use infrastructure::clock::LocalClock;
use infrastructure::notification::DesktopNotifier;

use crate::cli::{AnalyzeOptions, ReportTarget};
use crate::{composition, markdown};

const FIRST_RUN_NOTE: &str = "First analysis on record: the next runs will report what was fixed since this one.";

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

fn print_changes(diagnosis: &Diagnosis) {
    match &diagnosis.changes {
        Some(comparison) => markdown::change_lines(comparison).iter().for_each(|line| println!("{line}")),
        None => println!("{FIRST_RUN_NOTE}"),
    }
}

fn notify(diagnosis: &Diagnosis) {
    let status = diagnosis.report.status();
    let fixed = diagnosis.changes.as_ref().map_or(0, |c| c.fixed().len());
    if !status.is_up_to_date() || fixed > 0 {
        DesktopNotifier::default().notify(
            "Debian governance",
            &format!("{} · fixed since last analysis: {fixed}", markdown::status_line(status)),
        );
    }
}

pub fn run(options: &AnalyzeOptions) -> i32 {
    let diagnosis = match composition::tracked_analysis().execute() {
        Ok(diagnosis) => diagnosis,
        Err(error) => {
            eprintln!("could not store the analysis snapshot: {error}");
            return 1;
        }
    };
    let status = diagnosis.report.status();
    let content = markdown::render(&diagnosis.report, diagnosis.changes.as_ref());
    match destination(&options.target) {
        None => println!("{content}"),
        Some(path) => match save(&path, &content) {
            Ok(()) => {
                println!("{} — report at {}", markdown::status_line(status), path.display());
                print_changes(&diagnosis);
            }
            Err(error) => {
                eprintln!("could not write {}: {error}", path.display());
                return 1;
            }
        },
    }
    if options.notify {
        notify(&diagnosis);
    }
    status.exit_code()
}
