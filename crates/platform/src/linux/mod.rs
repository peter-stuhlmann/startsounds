//! Linux adapters: `/proc` scanning, PulseAudio/PipeWire stream muting, graphical
//! processes as program list.

mod muter;
mod processes;
mod programs;

use soundstarter_core::model::{Capabilities, Platform};
use soundstarter_core::ports::{Muter, ProcessMonitor};

use crate::capability::global_hotkeys_supported;

pub use muter::PulseMuter;
pub use processes::ProcMonitor;
pub use programs::{program_from_path, running_programs};

/// What this Linux session supports.
pub fn capabilities() -> Capabilities {
    let can_mute = PulseMuter::new().is_available();
    let session_type = std::env::var("XDG_SESSION_TYPE").ok();
    let wayland_display = std::env::var("WAYLAND_DISPLAY").ok();
    Capabilities {
        platform: Platform::Linux,
        can_mute,
        mute_unavailable_reason: (!can_mute)
            .then(|| "Es läuft kein PulseAudio- oder PipeWire-Tondienst.".to_owned()),
        global_hotkeys: global_hotkeys_supported(
            session_type.as_deref(),
            wayland_display.as_deref(),
        ),
    }
}

/// Process monitor for the engine thread.
pub fn create_monitor() -> Box<dyn ProcessMonitor> {
    Box::new(ProcMonitor::new())
}

/// Muter for the engine thread.
pub fn create_muter() -> Box<dyn Muter> {
    Box::new(PulseMuter::new())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn factories_and_capabilities() {
        assert!(create_monitor().snapshot().is_ok_and(|processes| !processes.is_empty()));
        let capabilities = capabilities();
        assert_eq!(capabilities.platform, Platform::Linux);
        assert_eq!(capabilities.can_mute, create_muter().is_available());
        assert_eq!(capabilities.can_mute, capabilities.mute_unavailable_reason.is_none());
    }
}
