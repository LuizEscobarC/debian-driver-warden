use std::env;
use std::fs;
use std::path::PathBuf;

use application::OperationalError;
use application::ports::AnalysisScheduler;
use domain::scheduling::Schedule;

use crate::process::Process;

const UNIT: &str = "governance-analysis";

#[derive(Debug)]
pub struct SystemdUserScheduler {
    executable: PathBuf,
    reports: PathBuf,
    process: Process,
}

impl SystemdUserScheduler {
    pub fn new(executable: PathBuf, reports: PathBuf) -> Self {
        Self { executable, reports, process: Process }
    }

    fn unit_directory() -> Result<PathBuf, OperationalError> {
        env::var("HOME")
            .map(|home| PathBuf::from(home).join(".config/systemd/user"))
            .map_err(|_| OperationalError::new("HOME is not set"))
    }

    pub fn service(&self) -> String {
        format!(
            "[Unit]\nDescription=Driver and firmware self-analysis (governance)\nAfter=network-online.target\n\n[Service]\nType=oneshot\nExecStart={} analyze --notify --directory {}\nSuccessExitStatus=1 2\n",
            self.executable.display(),
            self.reports.display()
        )
    }

    pub fn timer(schedule: &Schedule) -> String {
        format!(
            "[Unit]\nDescription=Weekly driver and firmware self-analysis\n\n[Timer]\nOnCalendar={}\nOnBootSec={}\nPersistent=true\nRandomizedDelaySec={}\n\n[Install]\nWantedBy=timers.target\n",
            schedule.calendar(),
            schedule.after_boot(),
            schedule.randomized_delay()
        )
    }

    fn systemctl(&self, args: &[&str]) -> Result<(), OperationalError> {
        let mut full = vec!["--user"];
        full.extend_from_slice(args);
        match self.process.run("systemctl", &full) {
            Some(output) if output.success => Ok(()),
            Some(output) => Err(OperationalError::new(output.stderr.trim())),
            None => Err(OperationalError::new("systemctl not found")),
        }
    }
}

impl AnalysisScheduler for SystemdUserScheduler {
    fn install(&self, schedule: &Schedule) -> Result<Vec<String>, OperationalError> {
        let directory = Self::unit_directory()?;
        let error = |e: std::io::Error| OperationalError::new(e.to_string());
        fs::create_dir_all(&directory).map_err(error)?;
        fs::create_dir_all(&self.reports).map_err(error)?;
        fs::write(directory.join(format!("{UNIT}.service")), self.service()).map_err(error)?;
        fs::write(directory.join(format!("{UNIT}.timer")), Self::timer(schedule)).map_err(error)?;
        self.systemctl(&["daemon-reload"])?;
        self.systemctl(&["enable", "--now", &format!("{UNIT}.timer")])?;
        Ok(self.process.lines("systemctl", &["--user", "list-timers", &format!("{UNIT}.timer"), "--no-pager"]))
    }

    fn remove(&self) -> Result<(), OperationalError> {
        let directory = Self::unit_directory()?;
        let _ = self.systemctl(&["disable", "--now", &format!("{UNIT}.timer")]);
        for extension in ["service", "timer"] {
            let _ = fs::remove_file(directory.join(format!("{UNIT}.{extension}")));
        }
        self.systemctl(&["daemon-reload"])
    }
}
