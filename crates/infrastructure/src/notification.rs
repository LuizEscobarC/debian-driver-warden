use application::ports::Notifier;

use crate::process::Process;

#[derive(Debug, Default)]
pub struct DesktopNotifier {
    process: Process,
}

impl Notifier for DesktopNotifier {
    fn notify(&self, title: &str, message: &str) {
        if self.process.is_installed("notify-send") {
            self.process.run("notify-send", &["-u", "normal", title, message]);
        }
    }
}
