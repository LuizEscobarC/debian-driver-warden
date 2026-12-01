use super::Assessable;
use crate::shared::{Assessment, Finding};

const NON_INPUT_DEVICES: [&str; 5] = ["hdmi", "pcm=", "headphone", "video bus", "pc speaker"];
const CRITICAL_LEVELS: [&str; 2] = ["Low", "Critical"];

#[derive(Debug, Clone)]
pub struct PeripheralBattery {
    pub name: String,
    pub level: String,
    pub capacity: Option<u8>,
}

impl PeripheralBattery {
    fn assess(&self) -> Finding {
        let subject = format!("Battery {}", self.name);
        if CRITICAL_LEVELS.contains(&self.level.as_str()) {
            Finding::warning(
                subject,
                format!("Level {}: replace the battery (top cause of wireless keyboard/mouse lag)", self.level),
            )
        } else {
            let capacity = self.capacity.map(|c| format!("{c}% ")).unwrap_or_default();
            Finding::ok(subject, format!("Level {capacity}{}", self.level))
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct Input {
    pub devices: Vec<String>,
    pub batteries: Vec<PeripheralBattery>,
}

impl Input {
    fn relevant(&self) -> impl Iterator<Item = &String> {
        self.devices.iter().filter(|name| {
            let lower = name.to_lowercase();
            !NON_INPUT_DEVICES.iter().any(|term| lower.contains(term))
        })
    }

    fn touchpad(&self) -> Option<&String> {
        self.devices.iter().find(|name| name.to_lowercase().contains("touchpad"))
    }
}

impl Assessable for Input {
    fn assess(&self) -> Assessment {
        let mut assessment = Assessment::of("Input").with_evidence("Input devices", self.relevant().cloned());
        assessment.add_optional(self.touchpad().map(|name| Finding::ok("Touchpad", name.clone())));
        self.batteries.iter().for_each(|battery| assessment.add(battery.assess()));
        assessment
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::Severity;

    #[test]
    fn low_battery_is_a_warning() {
        let input = Input {
            devices: vec![],
            batteries: vec![PeripheralBattery { name: "Keyboard".into(), level: "Low".into(), capacity: None }],
        };
        assert_eq!(input.assess().findings()[0].severity(), Severity::Warning);
    }

    #[test]
    fn audio_jacks_are_not_listed() {
        let input = Input {
            devices: vec!["HDA NVidia HDMI/DP,pcm=3".into(), "Logitech Wireless Mouse".into()],
            batteries: vec![],
        };
        assert_eq!(input.relevant().count(), 1);
    }
}
