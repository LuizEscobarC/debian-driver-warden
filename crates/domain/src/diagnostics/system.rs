use super::Assessable;
use crate::shared::{Assessment, Session};

#[derive(Debug, Clone)]
pub struct SystemIdentity {
    pub debian: String,
    pub kernel: String,
    pub model: String,
    pub bios: String,
    pub cpu: String,
    pub microcode: String,
    pub memory: String,
    pub session: Session,
    pub desktop: String,
    pub tpm: Option<String>,
}

impl Assessable for SystemIdentity {
    fn assess(&self) -> Assessment {
        let tpm = self
            .tpm
            .as_ref()
            .map_or_else(|| "absent".to_owned(), |version| format!("version {version}"));
        Assessment::of("System").with_evidence(
            "Identity",
            [
                format!("Debian:    {}", self.debian),
                format!("Kernel:    {}", self.kernel),
                format!("Model:     {}", self.model),
                format!("BIOS:      {}", self.bios),
                format!("CPU:       {}", self.cpu),
                format!("Microcode: {}", self.microcode),
                format!("Memory:    {}", self.memory),
                format!("Session:   {} / {}", self.session, self.desktop),
                format!("TPM:       {tpm}"),
            ],
        )
    }
}
