//! Windows adapters: process list, Core Audio session muting, window-based program list.

mod handle;
mod muter;
mod processes;
mod programs;

use soundstarter_core::model::{Capabilities, Platform};
use soundstarter_core::ports::{Muter, ProcessMonitor};

pub use muter::SessionMuter;
pub use processes::ProcessListMonitor;
pub use programs::{program_from_path, running_programs};

/// What Windows supports: Core Audio sessions and global hotkeys are always there.
pub fn capabilities() -> Capabilities {
    Capabilities {
        platform: Platform::Windows,
        can_mute: true,
        mute_unavailable_reason: None,
        global_hotkeys: true,
    }
}

/// Process monitor for the engine thread.
pub fn create_monitor() -> Box<dyn ProcessMonitor> {
    Box::new(ProcessListMonitor::default())
}

/// Muter for the engine thread; must be created on that thread (COM).
pub fn create_muter() -> Box<dyn Muter> {
    Box::new(SessionMuter::new())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn factories_and_capabilities() {
        assert!(create_muter().is_available());
        assert!(create_monitor().snapshot().is_ok_and(|processes| !processes.is_empty()));
        let capabilities = capabilities();
        assert_eq!(capabilities.platform, Platform::Windows);
        assert!(capabilities.can_mute && capabilities.global_hotkeys);
    }
}
