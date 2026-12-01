use super::Assessable;
use crate::shared::{Assessment, Finding};

#[derive(Debug, Clone, Default)]
pub struct Camera {
    pub detected_on_usb: bool,
    pub video_devices: Vec<String>,
}

impl Assessable for Camera {
    fn assess(&self) -> Assessment {
        if !self.detected_on_usb {
            return Assessment::empty();
        }
        let finding = match self.video_devices.first() {
            Some(name) => Finding::ok("Webcam", format!("{} (uvcvideo)", name.split(':').next().unwrap_or(name))),
            None => Finding::failure("Webcam", "USB camera present but no /dev/video*"),
        };
        Assessment::of("Camera").with_finding(finding)
    }
}
