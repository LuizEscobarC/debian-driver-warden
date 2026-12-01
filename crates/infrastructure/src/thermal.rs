use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

use application::OperationalError;
use application::ports::{PowerProfiles, Source};
use domain::thermal::{FanReading, PlatformProfile, ThermalSample};

use crate::files;
use crate::process::Process;

const MILLIDEGREES_PER_DEGREE: i32 = 1000;
const INVALID_READING: i32 = 127;
const PROFILE: &str = "/sys/firmware/acpi/platform_profile";
const PROFILE_CHOICES: &str = "/sys/firmware/acpi/platform_profile_choices";

#[derive(Debug, Clone)]
struct Fan {
    name: String,
    input: PathBuf,
    max_rpm: Option<u32>,
}

#[derive(Debug)]
pub struct ThermalSource {
    samples: u32,
    interval: Duration,
}

impl ThermalSource {
    pub fn new(samples: u32, interval: Duration) -> Self {
        Self { samples: samples.max(1), interval }
    }

    fn hwmons() -> Vec<PathBuf> {
        files::entries("/sys/class/hwmon", "hwmon")
    }

    fn fans() -> Vec<Fan> {
        let all: Vec<Fan> = Self::hwmons()
            .iter()
            .flat_map(|hwmon| {
                let source = files::read(hwmon.join("name")).unwrap_or_default();
                files::entries(hwmon, "fan")
                    .into_iter()
                    .filter(|p| files::name_of(p).ends_with("_input"))
                    .map(move |input| {
                        let stem = files::name_of(&input).replace("_input", "");
                        Fan {
                            name: files::read(hwmon.join(format!("{stem}_label")))
                                .unwrap_or_else(|| format!("{source} {stem}")),
                            max_rpm: files::read_number(hwmon.join(format!("{stem}_max"))),
                            input,
                        }
                    })
            })
            .collect();
        let with_limits: Vec<Fan> = all.iter().filter(|f| f.max_rpm.is_some()).cloned().collect();
        if with_limits.is_empty() { all } else { with_limits }
    }

    fn hottest() -> i32 {
        let hwmon_inputs = Self::hwmons().into_iter().flat_map(|hwmon| {
            files::entries(&hwmon, "temp").into_iter().filter(|p| files::name_of(p).ends_with("_input"))
        });
        let zones = files::entries("/sys/class/thermal", "thermal_zone").into_iter().map(|z| z.join("temp"));
        hwmon_inputs
            .chain(zones)
            .filter_map(|path| files::read_number::<i32>(&path))
            .map(|millidegrees| millidegrees / MILLIDEGREES_PER_DEGREE)
            .filter(|celsius| *celsius < INVALID_READING)
            .max()
            .unwrap_or(0)
    }

    fn rpm(path: &Path) -> u32 {
        files::read_number(path).unwrap_or(0)
    }

    fn profile() -> Option<PlatformProfile> {
        Some(PlatformProfile {
            current: files::read(PROFILE)?,
            choices: files::read(PROFILE_CHOICES)?.split_whitespace().map(str::to_owned).collect(),
        })
    }
}

impl Source for ThermalSource {
    type Fact = ThermalSample;

    fn collect(&self) -> ThermalSample {
        let fans = Self::fans();
        let mut peak_celsius = 0;
        let mut peaks = vec![0u32; fans.len()];
        for round in 0..self.samples {
            if round > 0 {
                thread::sleep(self.interval);
            }
            peak_celsius = peak_celsius.max(Self::hottest());
            for (peak, fan) in peaks.iter_mut().zip(&fans) {
                *peak = (*peak).max(Self::rpm(&fan.input));
            }
        }
        let seconds = u32::try_from(self.interval.as_secs() * u64::from(self.samples - 1)).unwrap_or(0);
        ThermalSample {
            peak_celsius,
            fans: fans
                .into_iter()
                .zip(peaks)
                .map(|(fan, peak_rpm)| FanReading { name: fan.name, peak_rpm, max_rpm: fan.max_rpm })
                .collect(),
            profile: Self::profile(),
            seconds,
        }
    }
}

#[derive(Debug, Default)]
pub struct PowerProfilesCtl {
    process: Process,
}

impl PowerProfiles for PowerProfilesCtl {
    fn activate(&self, profile: &str) -> Result<(), OperationalError> {
        if !self.process.is_installed("powerprofilesctl") {
            return Err(OperationalError::new("powerprofilesctl not found (install power-profiles-daemon)"));
        }
        match self.process.run("powerprofilesctl", &["set", profile]) {
            Some(output) if output.success => Ok(()),
            Some(output) => Err(OperationalError::new(output.stderr.trim())),
            None => Err(OperationalError::new("could not run powerprofilesctl")),
        }
    }
}
