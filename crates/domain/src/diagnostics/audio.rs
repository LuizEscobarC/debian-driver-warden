use super::Assessable;
use crate::shared::{Assessment, Finding};

#[derive(Debug, Clone, Default)]
pub struct Audio {
    pub cards: Vec<String>,
    pub card_count: usize,
    pub default_sink: Option<String>,
    pub pipewire: Vec<String>,
}

impl Assessable for Audio {
    fn assess(&self) -> Assessment {
        let mut assessment = Assessment::of("Audio").with_evidence("Sound cards (ALSA)", self.cards.iter().cloned());
        if !self.pipewire.is_empty() {
            assessment.add_evidence("PipeWire (defaults marked with *)", self.pipewire.iter().cloned());
        }
        assessment.add(if self.card_count == 0 {
            Finding::failure("Audio", "No sound card detected")
        } else {
            Finding::ok(
                "Audio",
                format!(
                    "{} card(s); default output: {}",
                    self.card_count,
                    self.default_sink.as_deref().unwrap_or("?")
                ),
            )
        });
        assessment
    }
}
