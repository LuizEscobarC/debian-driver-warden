use std::fmt;
use std::str::FromStr;

use crate::diagnostics::Assessable;
use crate::shared::{Assessment, Finding};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RgbColor {
    pub red: u8,
    pub green: u8,
    pub blue: u8,
}

impl RgbColor {
    pub const RED: Self = Self { red: 255, green: 0, blue: 0 };

    pub fn zone_level(self) -> Self {
        Self { red: self.red >> 4, green: self.green >> 4, blue: self.blue >> 4 }
    }

    pub fn is_black(self) -> bool {
        self.red == 0 && self.green == 0 && self.blue == 0
    }
}

impl fmt::Display for RgbColor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:02x}{:02x}{:02x}", self.red, self.green, self.blue)
    }
}

impl FromStr for RgbColor {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let invalid = || format!("invalid color `{text}`: use six hexadecimal digits, such as ff0000");
        if text.len() != 6 || !text.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err(invalid());
        }
        let value = u32::from_str_radix(text, 16).map_err(|_| invalid())?;
        let [_, red, green, blue] = value.to_be_bytes();
        Ok(Self { red, green, blue })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyboardBacklight {
    pub zones: Vec<RgbColor>,
}

impl KeyboardBacklight {
    pub fn is_present(&self) -> bool {
        !self.zones.is_empty()
    }

    pub fn is_dark(&self) -> bool {
        self.is_present() && self.zones.iter().all(|zone| zone.is_black())
    }

    pub fn shows(&self, color: RgbColor) -> bool {
        self.is_present() && self.zones.iter().all(|zone| *zone == color.zone_level())
    }

    pub fn summary(&self) -> String {
        let colors: Vec<String> = self.zones.iter().map(ToString::to_string).collect();
        format!("zones: {}", colors.join(", "))
    }
}

impl Assessable for KeyboardBacklight {
    fn assess(&self) -> Assessment {
        if !self.is_present() {
            return Assessment::empty();
        }
        let finding = if self.is_dark() {
            Finding::warning(
                "Keyboard backlight",
                "Every RGB zone is black, so the keyboard stays dark. Run `governance keyboard` to set a color",
            )
        } else {
            Finding::ok("Keyboard backlight", self.summary())
        };
        Assessment::of("Input").with_evidence("Keyboard backlight", vec![self.summary()]).with_finding(finding)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::Severity;

    #[test]
    fn parses_and_prints_a_hex_color() {
        assert_eq!("FF0000".parse(), Ok(RgbColor::RED));
        assert_eq!(RgbColor::RED.to_string(), "ff0000");
    }

    #[test]
    fn rejects_anything_but_six_hex_digits() {
        assert!("red".parse::<RgbColor>().is_err());
        assert!("ff00".parse::<RgbColor>().is_err());
        assert!("+f0000".parse::<RgbColor>().is_err());
        assert!("ff0000; reboot".parse::<RgbColor>().is_err());
    }

    #[test]
    fn the_driver_keeps_four_bits_per_channel() {
        assert_eq!(RgbColor::RED.zone_level(), RgbColor { red: 15, green: 0, blue: 0 });
        assert_eq!("80ff10".parse::<RgbColor>().unwrap().zone_level().to_string(), "080f01");
    }

    #[test]
    fn black_zones_are_a_warning() {
        let black = RgbColor { red: 0, green: 0, blue: 0 };
        let backlight = KeyboardBacklight { zones: vec![black, black] };
        assert!(backlight.is_dark());
        assert_eq!(backlight.assess().findings()[0].severity(), Severity::Warning);
    }

    #[test]
    fn lit_zones_are_ok() {
        let backlight = KeyboardBacklight { zones: vec![RgbColor { red: 15, green: 0, blue: 0 }] };
        assert!(backlight.shows(RgbColor::RED));
        assert_eq!(backlight.assess().findings()[0].severity(), Severity::Ok);
    }

    #[test]
    fn machines_without_zones_report_nothing() {
        let backlight = KeyboardBacklight { zones: Vec::new() };
        assert!(!backlight.is_dark());
        assert!(backlight.assess().findings().is_empty());
    }
}
