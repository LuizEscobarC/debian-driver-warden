use application::ports::Clock;
use chrono::{Local, SecondsFormat};

#[derive(Debug, Default, Clone, Copy)]
pub struct LocalClock;

impl Clock for LocalClock {
    fn date_time(&self) -> String {
        Local::now().format("%Y-%m-%d %H:%M").to_string()
    }

    fn iso_8601(&self) -> String {
        Local::now().to_rfc3339_opts(SecondsFormat::Secs, false)
    }

    fn stamp(&self) -> String {
        Local::now().format("%Y%m%d-%H%M%S").to_string()
    }
}
