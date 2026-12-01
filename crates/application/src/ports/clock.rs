pub trait Clock {
    fn date_time(&self) -> String;
    fn iso_8601(&self) -> String;
    fn stamp(&self) -> String;
}
