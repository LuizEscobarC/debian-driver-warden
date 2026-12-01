use application::ports::Source;
use domain::diagnostics::Camera;

use crate::files;
use crate::process::Process;

#[derive(Debug, Default)]
pub struct Video4LinuxSource {
    process: Process,
}

impl Source for Video4LinuxSource {
    type Fact = Camera;

    fn collect(&self) -> Camera {
        let usb = self.process.text("lsusb", &[]).to_lowercase();
        let mut video_devices: Vec<String> = files::entries("/sys/class/video4linux", "video")
            .iter()
            .filter_map(|device| files::read(device.join("name")))
            .collect();
        video_devices.dedup();
        Camera { detected_on_usb: usb.contains("webcam") || usb.contains("camera"), video_devices }
    }
}
