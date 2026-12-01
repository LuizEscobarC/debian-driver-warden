use super::Assessable;
use crate::shared::{Assessment, Finding};

const MAX_ROOT_USAGE: u8 = 90;

#[derive(Debug, Clone)]
pub struct Ssd {
    pub model: String,
    pub firmware: String,
    pub temperature: Option<i32>,
}

impl Ssd {
    fn assess(&self) -> Finding {
        let temperature = self.temperature.map(|t| format!(", {t}°C")).unwrap_or_default();
        Finding::ok(format!("SSD {}", self.model), format!("Firmware {}{temperature}", self.firmware))
    }
}

#[derive(Debug, Clone, Default)]
pub struct Storage {
    pub disks: Vec<String>,
    pub ssds: Vec<Ssd>,
    pub smart_available: bool,
    pub root_usage: Option<u8>,
}

impl Assessable for Storage {
    fn assess(&self) -> Assessment {
        let mut assessment = Assessment::of("Storage").with_evidence("Disks", self.disks.iter().cloned());
        self.ssds.iter().for_each(|ssd| assessment.add(ssd.assess()));
        if !self.smart_available {
            assessment.add(Finding::info(
                "SMART",
                "smartmontools not installed: disk health (wear/sectors) not checked",
            ));
        }
        assessment.add_optional(self.root_usage.map(|usage| {
            if usage > MAX_ROOT_USAGE {
                Finding::failure("Disk", format!("/ at {usage}% usage"))
            } else {
                Finding::ok("Disk", format!("/ at {usage}% usage"))
            }
        }));
        assessment
    }
}
