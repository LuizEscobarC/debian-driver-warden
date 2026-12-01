use super::Assessable;
use crate::shared::{Assessment, Finding, Session};

const NVIDIA_PROVIDER: &str = "NVIDIA-G0";

#[derive(Debug, Clone)]
pub struct DrmConnector {
    pub name: String,
    pub driver: String,
    pub connected: bool,
}

#[derive(Debug, Clone)]
pub struct X11Output {
    pub name: String,
    pub connected: bool,
    pub description: String,
}

#[derive(Debug, Clone)]
pub struct X11State {
    pub providers: Vec<String>,
    pub outputs: Vec<X11Output>,
    pub reverse_prime_autostart: bool,
}

impl X11State {
    fn connected(&self) -> impl Iterator<Item = &X11Output> {
        self.outputs.iter().filter(|o| o.connected)
    }

    fn has_nvidia_provider(&self) -> bool {
        self.providers.iter().any(|p| p.contains(NVIDIA_PROVIDER))
    }
}

#[derive(Debug, Clone)]
pub struct Displays {
    pub connectors: Vec<DrmConnector>,
    pub session: Session,
    pub x11: Option<X11State>,
}

impl Displays {
    fn plugged_in(&self) -> usize {
        self.connectors.iter().filter(|c| c.connected).count()
    }

    fn assess_x11(&self, x11: &X11State, assessment: &mut Assessment) {
        assessment.add_evidence(
            "Displays on X11 (xrandr)",
            x11.providers.iter().cloned().chain(x11.outputs.iter().map(|o| o.description.clone())),
        );
        let plugged_in = self.plugged_in();
        let active = x11.connected().count();
        assessment.add(if plugged_in > active {
            Finding::failure(
                "Displays",
                format!(
                    "{plugged_in} display(s) plugged in but only {active} active in X. Run: xrandr --setprovideroutputsource {NVIDIA_PROVIDER} modesetting && xrandr --auto"
                ),
            )
        } else {
            let names: Vec<&str> = x11.connected().map(|o| o.name.as_str()).collect();
            Finding::ok("Displays", format!("{active} active display(s): {}", names.join(" ")))
        });
        if x11.has_nvidia_provider() {
            assessment.add(if x11.reverse_prime_autostart {
                Finding::ok("Reverse PRIME", "NVIDIA HDMI autostart configured")
            } else {
                Finding::warning(
                    "Reverse PRIME",
                    "No autostart: HDMI (wired to the NVIDIA GPU) will not come back after reboot. See config/nvidia-hdmi.desktop",
                )
            });
        }
    }
}

impl Assessable for Displays {
    fn assess(&self) -> Assessment {
        let mut assessment = Assessment::of("Displays").with_evidence(
            "Video outputs (kernel)",
            self.connectors.iter().map(|c| {
                format!(
                    "{} [{}]: {}",
                    c.name,
                    c.driver,
                    if c.connected { "connected" } else { "disconnected" }
                )
            }),
        );
        match &self.x11 {
            Some(x11) => self.assess_x11(x11, &mut assessment),
            None => assessment.add(Finding::info(
                "Displays",
                format!(
                    "{} display(s) plugged in ({}: xrandr not checked)",
                    self.plugged_in(),
                    self.session
                ),
            )),
        }
        assessment
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::Severity;

    fn connector(name: &str, connected: bool) -> DrmConnector {
        DrmConnector { name: name.into(), driver: "nvidia".into(), connected }
    }

    fn output(name: &str, connected: bool) -> X11Output {
        X11Output { name: name.into(), connected, description: name.into() }
    }

    #[test]
    fn plugged_hdmi_without_picture_is_a_failure() {
        let displays = Displays {
            connectors: vec![connector("card0-eDP-1", true), connector("card1-HDMI-A-1", true)],
            session: Session::X11,
            x11: Some(X11State {
                providers: vec!["name:modesetting".into()],
                outputs: vec![output("eDP-1", true)],
                reverse_prime_autostart: false,
            }),
        };
        assert_eq!(displays.assess().findings()[0].severity(), Severity::Failure);
    }

    #[test]
    fn nvidia_provider_without_autostart_is_a_warning() {
        let displays = Displays {
            connectors: vec![connector("card0-eDP-1", true)],
            session: Session::X11,
            x11: Some(X11State {
                providers: vec!["name:NVIDIA-G0".into()],
                outputs: vec![output("eDP-1", true)],
                reverse_prime_autostart: false,
            }),
        };
        assert_eq!(displays.assess().findings()[1].severity(), Severity::Warning);
    }
}
