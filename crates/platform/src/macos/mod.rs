//! macOS adapters: `NSWorkspace` launch/terminate notifications, Core Audio process taps for
//! muting, running apps as program list.

mod muter;
mod processes;
mod programs;

use objc2_foundation::NSProcessInfo;
use soundstarter_core::model::{Capabilities, Platform};
use soundstarter_core::ports::{Muter, NullMuter, ProcessMonitor};

use crate::capability::macos_mute_unavailable_reason;

pub use muter::TapMuter;
pub use processes::WorkspaceMonitor;
pub use programs::{program_from_path, running_programs};

/// What this Mac supports: muting needs macOS 14.2 (process taps).
pub fn capabilities() -> Capabilities {
    let version = NSProcessInfo::processInfo().operatingSystemVersion();
    let reason = macos_mute_unavailable_reason(version.majorVersion, version.minorVersion);
    Capabilities {
        platform: Platform::Macos,
        can_mute: reason.is_none(),
        mute_unavailable_reason: reason,
        global_hotkeys: true,
    }
}

/// Process monitor for the engine thread.
pub fn create_monitor() -> Box<dyn ProcessMonitor> {
    Box::new(WorkspaceMonitor::new())
}

/// Muter for the engine thread.
pub fn create_muter() -> Box<dyn Muter> {
    if capabilities().can_mute { Box::new(TapMuter::default()) } else { Box::new(NullMuter) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn factories_and_capabilities() {
        let capabilities = capabilities();
        assert_eq!(capabilities.platform, Platform::Macos);
        assert_eq!(create_muter().is_available(), capabilities.can_mute);
        assert!(create_monitor().snapshot().is_ok());
    }
}
