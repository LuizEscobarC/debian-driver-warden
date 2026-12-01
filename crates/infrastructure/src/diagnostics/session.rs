use std::env;

use domain::shared::Session;

pub fn current() -> Session {
    Session::detect(
        env::var("XDG_SESSION_TYPE").ok().as_deref(),
        env::var_os("WAYLAND_DISPLAY").is_some(),
        env::var_os("DISPLAY").is_some(),
    )
}

pub fn kernel_release() -> String {
    crate::files::read("/proc/sys/kernel/osrelease").unwrap_or_default()
}
