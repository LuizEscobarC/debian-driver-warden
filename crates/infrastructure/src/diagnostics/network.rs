use application::ports::Source;
use domain::diagnostics::{Network, WifiConnection};

use crate::files;
use crate::process::Process;

#[derive(Debug, Default)]
pub struct NetworkManagerSource {
    process: Process,
}

impl NetworkManagerSource {
    pub fn parse_active_wifi(listing: &str) -> Option<WifiConnection> {
        let line = listing.lines().find(|line| line.starts_with("yes:"))?;
        let mut fields = line.rsplitn(3, ':');
        let signal = fields.next()?.trim().parse().ok()?;
        let frequency_mhz = fields.next()?.split_whitespace().next()?.parse().ok()?;
        Some(WifiConnection { frequency_mhz, signal })
    }

    fn hard_blocked_radios() -> Vec<String> {
        files::entries("/sys/class/rfkill", "rfkill")
            .iter()
            .filter(|radio| files::read(radio.join("hard")).as_deref() == Some("1"))
            .filter_map(|radio| files::read(radio.join("type")))
            .collect()
    }
}

impl Source for NetworkManagerSource {
    type Fact = Network;

    fn collect(&self) -> Network {
        let manager_available = self.process.is_installed("nmcli");
        Network {
            interfaces: if manager_available {
                self.process
                    .lines("nmcli", &["-t", "-f", "DEVICE,TYPE,STATE", "device"])
                    .into_iter()
                    .filter(|line| !line.starts_with("lo:"))
                    .collect()
            } else {
                Vec::new()
            },
            wifi: manager_available
                .then(|| {
                    Self::parse_active_wifi(&self.process.text(
                        "nmcli",
                        &["-t", "-f", "ACTIVE,SSID,FREQ,SIGNAL", "dev", "wifi"],
                    ))
                })
                .flatten(),
            hard_blocked_radios: Self::hard_blocked_radios(),
            manager_available,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_active_network_even_with_colons_in_ssid() {
        let wifi = NetworkManagerSource::parse_active_wifi("no:Other:2412 MHz:40\nyes:My\\:Net:5180 MHz:97\n")
            .expect("wifi");
        assert_eq!(wifi.frequency_mhz, 5180);
        assert_eq!(wifi.signal, 97);
    }
}
