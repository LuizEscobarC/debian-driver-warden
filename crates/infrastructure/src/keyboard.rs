use std::fs;

use application::OperationalError;
use application::ports::{KeyboardLighting, Source};
use domain::keyboard::{KeyboardBacklight, RgbColor};

use crate::files;
use crate::process::Process;

const ZONES: &str = "/sys/devices/platform/alienware-wmi/rgb_zones";
const LED_NAME: &str = "alienware::global_brightness";
const RULE: &str = "/etc/udev/rules.d/90-governance-keyboard.rules";

fn parse_zone(text: &str) -> Option<RgbColor> {
    let mut channels = text.split(',').filter_map(|part| part.split(':').nth(1)?.trim().parse::<u8>().ok());
    Some(RgbColor { red: channels.next()?, green: channels.next()?, blue: channels.next()? })
}

fn rule(color: RgbColor) -> String {
    let level = color.zone_level();
    format!(
        "ACTION==\"add\", SUBSYSTEM==\"leds\", KERNEL==\"{LED_NAME}\", ATTR{{brightness}}=\"15\", RUN+=\"/bin/sh -c 'for z in {ZONES}/zone*; do echo {level} > $$z; done'\"\n"
    )
}

#[derive(Debug, Default)]
pub struct KeyboardSource;

impl Source for KeyboardSource {
    type Fact = KeyboardBacklight;

    fn collect(&self) -> KeyboardBacklight {
        KeyboardBacklight {
            zones: files::entries(ZONES, "zone").iter().filter_map(|zone| parse_zone(&files::read(zone)?)).collect(),
        }
    }
}

#[derive(Debug, Default)]
pub struct UdevKeyboardLighting {
    process: Process,
}

impl UdevKeyboardLighting {
    fn udevadm(&self, args: &[&str]) -> Result<(), OperationalError> {
        match self.process.run("udevadm", args) {
            Some(output) if output.success => Ok(()),
            Some(output) => Err(OperationalError::new(output.stderr.trim())),
            None => Err(OperationalError::new("could not run udevadm")),
        }
    }
}

impl KeyboardLighting for UdevKeyboardLighting {
    fn persist(&self, color: RgbColor) -> Result<(), OperationalError> {
        fs::write(RULE, rule(color)).map_err(|error| OperationalError::new(format!("could not write {RULE}: {error}")))?;
        self.udevadm(&["control", "--reload"])?;
        let led = format!("/sys/class/leds/{LED_NAME}");
        self.udevadm(&["trigger", "--action=add", "--settle", &led])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_zone_format_of_the_driver() {
        assert_eq!(parse_zone("red: 255, green: 0, blue: 0"), Some(RgbColor::RED));
        assert_eq!(parse_zone("garbage"), None);
    }

    #[test]
    fn rule_applies_the_color_when_the_led_appears() {
        let text = rule(RgbColor::RED);
        assert!(text.starts_with("ACTION==\"add\", SUBSYSTEM==\"leds\""));
        assert!(text.contains("echo 0f0000 > $$z"));
    }
}
