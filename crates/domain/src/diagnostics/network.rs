use super::Assessable;
use crate::shared::{Assessment, Finding};

const WEAK_SIGNAL: u32 = 40;
const FIVE_GHZ_BAND_START_MHZ: u32 = 5000;

#[derive(Debug, Clone, Copy)]
pub struct WifiConnection {
    pub frequency_mhz: u32,
    pub signal: u32,
}

impl WifiConnection {
    fn on_2_4_ghz(&self) -> bool {
        self.frequency_mhz < FIVE_GHZ_BAND_START_MHZ
    }

    fn band(&self) -> &'static str {
        if self.on_2_4_ghz() { "2.4 GHz" } else { "5/6 GHz" }
    }
}

#[derive(Debug, Clone, Default)]
pub struct Network {
    pub interfaces: Vec<String>,
    pub wifi: Option<WifiConnection>,
    pub hard_blocked_radios: Vec<String>,
    pub manager_available: bool,
}

impl Network {
    fn assess_wifi(&self, assessment: &mut Assessment) {
        let Some(wifi) = self.wifi else {
            assessment.add(Finding::info("Wi-Fi", "No active Wi-Fi connection"));
            return;
        };
        assessment.add(if wifi.signal < WEAK_SIGNAL {
            Finding::warning("Wi-Fi", format!("Connected on {} with weak signal ({}%)", wifi.band(), wifi.signal))
        } else {
            Finding::ok("Wi-Fi", format!("Connected on {}, signal {}%", wifi.band(), wifi.signal))
        });
        if wifi.on_2_4_ghz() {
            assessment.add(Finding::info(
                "Wi-Fi 2.4 GHz",
                "Same band as wireless receivers and Bluetooth: may cause keyboard/mouse lag",
            ));
        }
    }
}

impl Assessable for Network {
    fn assess(&self) -> Assessment {
        let mut assessment = Assessment::of("Network");
        if self.manager_available {
            assessment.add_evidence("Interfaces", self.interfaces.iter().cloned());
            self.assess_wifi(&mut assessment);
        }
        self.hard_blocked_radios.iter().for_each(|radio| {
            assessment.add(Finding::warning("Radio", format!("{radio} blocked by hardware switch/BIOS (hard block)")))
        });
        assessment
    }
}
