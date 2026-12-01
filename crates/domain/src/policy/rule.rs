use super::PolicyContext;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    reason: String,
}

impl Block {
    pub fn new(reason: impl Into<String>) -> Self {
        Self { reason: reason.into() }
    }

    pub fn reason(&self) -> &str {
        &self.reason
    }
}

pub trait Rule: Send + Sync + std::fmt::Debug {
    fn evaluate(&self, command: &str, context: &PolicyContext) -> Option<Block>;
}
