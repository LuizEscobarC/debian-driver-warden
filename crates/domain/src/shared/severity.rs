#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Severity {
    Ok,
    Info,
    Warning,
    Failure,
}

impl Severity {
    pub fn is_warning(self) -> bool {
        self == Self::Warning
    }

    pub fn is_failure(self) -> bool {
        self == Self::Failure
    }
}
