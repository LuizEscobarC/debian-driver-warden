#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Schedule {
    calendar: String,
    after_boot: String,
    randomized_delay: String,
}

impl Schedule {
    pub fn weekly() -> Self {
        Self {
            calendar: "Mon *-*-* 10:00".to_owned(),
            after_boot: "15min".to_owned(),
            randomized_delay: "10min".to_owned(),
        }
    }

    pub fn calendar(&self) -> &str {
        &self.calendar
    }

    pub fn after_boot(&self) -> &str {
        &self.after_boot
    }

    pub fn randomized_delay(&self) -> &str {
        &self.randomized_delay
    }
}
