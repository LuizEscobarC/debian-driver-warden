#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolEvent {
    pub session: Option<String>,
    pub command: Option<String>,
    pub description: Option<String>,
    pub interrupted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditEntry {
    pub timestamp: String,
    pub user: String,
    pub event: ToolEvent,
}
