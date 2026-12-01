use super::Assessable;
use crate::shared::{Assessment, Finding};

const HEALTH_REPLACE_BELOW: u64 = 60;
const HEALTH_WORN_BELOW: u64 = 80;
const CRITICAL_TEMPERATURE: i32 = 95;
const HIGH_TEMPERATURE: i32 = 85;
const INVALID_READING: i32 = 127;

#[derive(Debug, Clone)]
pub struct InternalBattery {
    pub name: String,
    pub status: String,
    pub charge: Option<u8>,
    pub full_capacity: Option<u64>,
    pub design_capacity: Option<u64>,
    pub cycles: Option<u32>,
}

impl InternalBattery {
    pub fn health(&self) -> Option<u64> {
        match (self.full_capacity, self.design_capacity) {
            (Some(full), Some(design)) if design > 0 => Some(full * 100 / design),
            _ => None,
        }
    }

    fn cycles_text(&self) -> String {
        self.cycles.map_or_else(|| "?".to_owned(), |c| c.to_string())
    }

    fn assess(&self) -> Option<Finding> {
        let health = self.health()?;
        let cycles = self.cycles_text();
        Some(if health < HEALTH_REPLACE_BELOW {
            Finding::warning("Battery", format!("Health {health}% of design capacity ({cycles} cycles): consider replacing"))
        } else if health < HEALTH_WORN_BELOW {
            Finding::info("Battery", format!("Health {health}% of design capacity ({cycles} cycles): normal wear"))
        } else {
            Finding::ok("Battery", format!("Health {health}% ({cycles} cycles)"))
        })
    }
}

#[derive(Debug, Clone)]
pub struct Sensor {
    pub source: String,
    pub label: String,
    pub celsius: i32,
}

impl Sensor {
    fn is_valid(&self) -> bool {
        self.celsius < INVALID_READING
    }
}

#[derive(Debug, Clone)]
pub struct Fan {
    pub source: String,
    pub name: String,
    pub rpm: u32,
}

#[derive(Debug, Clone, Default)]
pub struct Power {
    pub batteries: Vec<InternalBattery>,
    pub on_ac: bool,
    pub platform_profile: String,
    pub cpu_governor: String,
    pub sensors: Vec<Sensor>,
    pub fans: Vec<Fan>,
}

impl Power {
    fn readings(&self) -> Vec<String> {
        let mut lines: Vec<String> = self
            .sensors
            .iter()
            .map(|s| format!("{} {}: {}°C", s.source, s.label, s.celsius))
            .chain(self.fans.iter().map(|f| format!("{} {}: {} RPM", f.source, f.name, f.rpm)))
            .collect();
        lines.sort();
        lines.dedup();
        lines
    }

    fn assess_temperature(&self) -> Option<Finding> {
        let hottest = self.sensors.iter().filter(|s| s.is_valid()).max_by_key(|s| s.celsius)?;
        let (celsius, source) = (hottest.celsius, &hottest.source);
        Some(if celsius >= CRITICAL_TEMPERATURE {
            Finding::failure("Temperature", format!("{celsius}°C on {source}: throttling risk. Clean fans/thermal paste"))
        } else if celsius >= HIGH_TEMPERATURE {
            Finding::warning("Temperature", format!("{celsius}°C on {source} (high; check fans if the machine is idle)"))
        } else {
            Finding::ok("Temperature", format!("Max {celsius}°C ({source})"))
        })
    }

    fn assess_fans(&self) -> Option<Finding> {
        if self.fans.is_empty() {
            return None;
        }
        let mut speeds: Vec<u32> = self.fans.iter().map(|f| f.rpm).collect();
        speeds.sort_unstable();
        speeds.dedup();
        let text: Vec<String> = speeds.iter().map(u32::to_string).collect();
        Some(Finding::info("Fans", format!("{} fan reading(s): {} RPM", self.fans.len(), text.join("/"))))
    }
}

impl Assessable for Power {
    fn assess(&self) -> Assessment {
        let mut assessment = Assessment::of("Power and temperature");
        for battery in &self.batteries {
            assessment.add_evidence(
                format!("Battery ({})", battery.name),
                [
                    format!(
                        "Status:   {} · charge {}%",
                        battery.status,
                        battery.charge.map_or_else(|| "?".to_owned(), |c| c.to_string())
                    ),
                    format!("On AC:    {}", if self.on_ac { "yes" } else { "no" }),
                    format!("Cycles:   {}", battery.cycles_text()),
                    format!("Profile:  {} · governor {}", self.platform_profile, self.cpu_governor),
                ],
            );
            assessment.add_optional(battery.assess());
        }
        assessment.add_evidence("Sensors", self.readings());
        assessment.add_optional(self.assess_temperature());
        assessment.add_optional(self.assess_fans());
        assessment
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::Severity;

    fn battery(full: u64, design: u64) -> InternalBattery {
        InternalBattery {
            name: "BAT0".into(),
            status: "Charging".into(),
            charge: Some(50),
            full_capacity: Some(full),
            design_capacity: Some(design),
            cycles: Some(103),
        }
    }

    #[test]
    fn computes_battery_health() {
        assert_eq!(battery(3_494_000, 4_815_000).health(), Some(72));
    }

    #[test]
    fn normal_wear_is_informational() {
        assert_eq!(battery(72, 100).assess().map(|f| f.severity()), Some(Severity::Info));
    }

    #[test]
    fn critical_temperature_is_a_failure_and_invalid_readings_are_ignored() {
        let power = Power {
            sensors: vec![
                Sensor { source: "coretemp".into(), label: "Core 0".into(), celsius: 96 },
                Sensor { source: "x".into(), label: "y".into(), celsius: 127 },
            ],
            ..Power::default()
        };
        let finding = power.assess_temperature().expect("temperature");
        assert_eq!(finding.severity(), Severity::Failure);
        assert!(finding.message().contains("coretemp"));
    }
}
