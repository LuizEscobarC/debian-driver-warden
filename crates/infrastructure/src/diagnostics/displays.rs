use std::env;
use std::fs;
use std::path::Path;

use application::ports::Source;
use domain::diagnostics::{Displays, DrmConnector, X11Output, X11State};
use domain::shared::Session;

use super::session;
use crate::files;
use crate::process::Process;

const REVERSE_PRIME_COMMAND: &str = "setprovideroutputsource NVIDIA-G0";

#[derive(Debug, Default)]
pub struct DrmXrandrSource {
    process: Process,
}

impl DrmXrandrSource {
    fn connector_driver(connector: &Path) -> String {
        fs::canonicalize(connector)
            .ok()
            .and_then(|real| fs::canonicalize(real.join("../device/driver")).ok())
            .map(|driver| files::name_of(&driver))
            .unwrap_or_default()
    }

    fn connectors() -> Vec<DrmConnector> {
        files::entries("/sys/class/drm", "card")
            .into_iter()
            .filter(|path| files::name_of(path).contains('-'))
            .filter_map(|path| {
                let status = files::read(path.join("status"))?;
                Some(DrmConnector {
                    name: files::name_of(&path),
                    driver: Self::connector_driver(&path),
                    connected: status == "connected",
                })
            })
            .collect()
    }

    fn outputs(query: &str) -> Vec<X11Output> {
        query
            .lines()
            .filter(|line| line.contains(" connected") || line.contains(" disconnected"))
            .map(|line| X11Output {
                name: line.split_whitespace().next().unwrap_or_default().to_owned(),
                connected: line.contains(" connected"),
                description: line.to_owned(),
            })
            .collect()
    }

    fn reverse_prime_autostart() -> bool {
        let autostart = env::var("HOME").map(|home| format!("{home}/.config/autostart")).unwrap_or_default();
        files::entries(autostart, "")
            .iter()
            .filter_map(files::read)
            .any(|content| content.contains(REVERSE_PRIME_COMMAND))
    }

    fn x11(&self) -> Option<X11State> {
        let query = self.process.run("xrandr", &["--query"]).filter(|o| o.success)?;
        Some(X11State {
            providers: self.process.lines("xrandr", &["--listproviders"]),
            outputs: Self::outputs(&query.stdout),
            reverse_prime_autostart: Self::reverse_prime_autostart(),
        })
    }
}

impl Source for DrmXrandrSource {
    type Fact = Displays;

    fn collect(&self) -> Displays {
        let current = session::current();
        Displays {
            connectors: Self::connectors(),
            session: current,
            x11: (current == Session::X11).then(|| self.x11()).flatten(),
        }
    }
}
