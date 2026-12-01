use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OperationalError(String);

impl OperationalError {
    pub fn new(message: impl Into<String>) -> Self {
        Self(message.into())
    }
}

impl fmt::Display for OperationalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for OperationalError {}
