use application::ports::Source;
use domain::diagnostics::Audio;

use crate::files;
use crate::process::Process;

#[derive(Debug, Default)]
pub struct AlsaPipewireSource {
    process: Process,
}

impl AlsaPipewireSource {
    fn default_sink(&self) -> Option<String> {
        self.process
            .text("wpctl", &["inspect", "@DEFAULT_AUDIO_SINK@"])
            .lines()
            .find(|line| line.contains("node.description"))
            .and_then(|line| line.split('"').nth(1))
            .map(str::to_owned)
    }

    fn pipewire(&self) -> Vec<String> {
        let status = self.process.text("wpctl", &["status"]);
        status
            .lines()
            .skip_while(|line| !line.starts_with("Audio"))
            .take_while(|line| !line.starts_with("Video"))
            .filter(|line| line.contains("Sinks") || line.contains("Sources") || line.contains('*'))
            .map(str::to_owned)
            .collect()
    }
}

impl Source for AlsaPipewireSource {
    type Fact = Audio;

    fn collect(&self) -> Audio {
        let cards: Vec<String> = files::read("/proc/asound/cards").unwrap_or_default().lines().map(str::to_owned).collect();
        let card_count = cards
            .iter()
            .filter(|line| line.trim_start().split_whitespace().next().is_some_and(|n| n.parse::<u32>().is_ok()))
            .count();
        let has_wpctl = self.process.is_installed("wpctl");
        Audio {
            cards,
            card_count,
            default_sink: has_wpctl.then(|| self.default_sink()).flatten(),
            pipewire: if has_wpctl { self.pipewire() } else { Vec::new() },
        }
    }
}
