use crate::diagnostics::Assessable;
use crate::shared::{Assessment, Finding};

pub const PERFORMANCE: &str = "performance";
const HOT_CELSIUS: i32 = 90;
const LOW_FAN_LOAD_PERCENT: u32 = 75;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FanReading {
    pub name: String,
    pub peak_rpm: u32,
    pub max_rpm: Option<u32>,
}

impl FanReading {
    pub fn load_percent(&self) -> Option<u32> {
        self.max_rpm.filter(|max| *max > 0).map(|max| self.peak_rpm * 100 / max)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlatformProfile {
    pub current: String,
    pub choices: Vec<String>,
}

impl PlatformProfile {
    fn offers_performance(&self) -> bool {
        self.choices.iter().any(|c| c == PERFORMANCE)
    }

    fn is_performance(&self) -> bool {
        self.current == PERFORMANCE
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ThermalVerdict {
    Healthy,
    AlreadyPerformance,
    FansNotRamping { peak_celsius: i32, fan_load_percent: u32 },
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThermalSample {
    pub peak_celsius: i32,
    pub fans: Vec<FanReading>,
    pub profile: Option<PlatformProfile>,
    pub seconds: u32,
}

impl ThermalSample {
    pub fn fan_load_percent(&self) -> Option<u32> {
        self.fans.iter().filter_map(FanReading::load_percent).max()
    }

    pub fn verdict(&self) -> ThermalVerdict {
        let (Some(profile), Some(load)) = (&self.profile, self.fan_load_percent()) else {
            return ThermalVerdict::Unknown;
        };
        if profile.is_performance() {
            return ThermalVerdict::AlreadyPerformance;
        }
        if profile.offers_performance() && self.peak_celsius >= HOT_CELSIUS && load < LOW_FAN_LOAD_PERCENT {
            return ThermalVerdict::FansNotRamping { peak_celsius: self.peak_celsius, fan_load_percent: load };
        }
        ThermalVerdict::Healthy
    }

    pub fn needs_performance_profile(&self) -> bool {
        matches!(self.verdict(), ThermalVerdict::FansNotRamping { .. })
    }

    pub fn summary(&self) -> String {
        let profile = self.profile.as_ref().map_or("unknown", |p| p.current.as_str());
        let load = self.fan_load_percent().map_or_else(|| "?".to_owned(), |l| format!("{l}%"));
        format!("profile {profile}: peak {}°C, fans at {load} of max over {}s", self.peak_celsius, self.seconds)
    }

    fn lines(&self) -> Vec<String> {
        let mut lines = vec![self.summary()];
        lines.extend(self.fans.iter().map(|fan| {
            format!(
                "{}: peak {} RPM of {}",
                fan.name,
                fan.peak_rpm,
                fan.max_rpm.map_or_else(|| "?".to_owned(), |m| format!("{m} RPM"))
            )
        }));
        if let Some(profile) = &self.profile {
            lines.push(format!("available profiles: {}", profile.choices.join(", ")));
        }
        lines
    }
}

impl Assessable for ThermalSample {
    fn assess(&self) -> Assessment {
        if self.fans.is_empty() {
            return Assessment::empty();
        }
        let finding = match self.verdict() {
            ThermalVerdict::FansNotRamping { peak_celsius, fan_load_percent } => Finding::warning(
                "Thermal profile",
                format!(
                    "Fans held at {fan_load_percent}% while the CPU peaked at {peak_celsius}°C: the firmware is not ramping them up in this profile. Run `governance thermal` to switch to `{PERFORMANCE}`"
                ),
            ),
            ThermalVerdict::AlreadyPerformance => {
                Finding::ok("Thermal profile", format!("`{PERFORMANCE}` profile active; {}", self.summary()))
            }
            ThermalVerdict::Healthy => Finding::ok("Thermal profile", self.summary()),
            ThermalVerdict::Unknown => Finding::info("Thermal profile", "No platform profile or fan limits exposed"),
        };
        Assessment::of("Cooling").with_evidence("Fans and thermal profile", self.lines()).with_finding(finding)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ThermalOutcome {
    NothingToDo(ThermalSample),
    Declined(ThermalSample),
    Switched { before: ThermalSample, after: ThermalSample },
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::Severity;

    fn sample(peak: i32, rpm: u32, current: &str) -> ThermalSample {
        ThermalSample {
            peak_celsius: peak,
            fans: vec![FanReading { name: "CPU Fan".into(), peak_rpm: rpm, max_rpm: Some(3700) }],
            profile: Some(PlatformProfile {
                current: current.into(),
                choices: vec!["cool".into(), "quiet".into(), "balanced".into(), "performance".into()],
            }),
            seconds: 8,
        }
    }

    #[test]
    fn hot_cpu_with_slow_fans_in_balanced_needs_performance() {
        let measured = sample(97, 1500, "balanced");
        assert_eq!(measured.verdict(), ThermalVerdict::FansNotRamping { peak_celsius: 97, fan_load_percent: 40 });
        assert_eq!(measured.assess().findings()[0].severity(), Severity::Warning);
    }

    #[test]
    fn readings_from_this_laptop_at_its_thermal_limit_need_performance() {
        assert!(sample(100, 1910, "balanced").needs_performance_profile());
    }

    #[test]
    fn hot_cpu_with_fast_fans_is_healthy() {
        assert_eq!(sample(95, 3000, "balanced").verdict(), ThermalVerdict::Healthy);
    }

    #[test]
    fn cool_cpu_is_healthy_even_with_slow_fans() {
        assert_eq!(sample(70, 1400, "balanced").verdict(), ThermalVerdict::Healthy);
    }

    #[test]
    fn performance_profile_is_not_flagged() {
        assert_eq!(sample(97, 1500, "performance").verdict(), ThermalVerdict::AlreadyPerformance);
    }

    #[test]
    fn without_a_performance_choice_nothing_is_suggested() {
        let mut measured = sample(97, 1500, "balanced");
        measured.profile = Some(PlatformProfile { current: "balanced".into(), choices: vec!["balanced".into()] });
        assert_eq!(measured.verdict(), ThermalVerdict::Healthy);
    }

    #[test]
    fn without_fan_limits_the_verdict_is_unknown() {
        let mut measured = sample(97, 1500, "balanced");
        measured.fans[0].max_rpm = None;
        assert_eq!(measured.verdict(), ThermalVerdict::Unknown);
    }
}
