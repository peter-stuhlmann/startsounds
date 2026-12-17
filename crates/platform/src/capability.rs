//! Pure decisions about what the current system supports.

/// Oldest macOS version with Core Audio process taps.
pub const MACOS_MUTE_MINIMUM: (isize, isize) = (14, 2);

/// Whether global hotkeys can be registered. Wayland sessions do not allow it; there the
/// user binds the command line switches in the system settings instead.
pub fn global_hotkeys_supported(session_type: Option<&str>, wayland_display: Option<&str>) -> bool {
    let wayland = session_type.is_some_and(|kind| kind.eq_ignore_ascii_case("wayland"))
        || wayland_display.is_some_and(|display| !display.is_empty());
    !wayland
}

/// Why muting is unavailable on this macOS version, if it is.
pub fn macos_mute_unavailable_reason(major: isize, minor: isize) -> Option<String> {
    ((major, minor) < MACOS_MUTE_MINIMUM)
        .then(|| "Stummschalten braucht macOS 14.2 oder neuer.".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hotkeys_work_everywhere_but_wayland() {
        assert!(global_hotkeys_supported(None, None));
        assert!(global_hotkeys_supported(Some("x11"), None));
        assert!(global_hotkeys_supported(Some("x11"), Some("")));
        assert!(!global_hotkeys_supported(Some("Wayland"), None));
        assert!(!global_hotkeys_supported(None, Some("wayland-0")));
    }

    #[test]
    fn macos_muting_needs_14_2() {
        assert!(macos_mute_unavailable_reason(13, 6).is_some());
        assert_eq!(
            macos_mute_unavailable_reason(14, 1).as_deref(),
            Some("Stummschalten braucht macOS 14.2 oder neuer.")
        );
        assert_eq!(macos_mute_unavailable_reason(14, 2), None);
        assert_eq!(macos_mute_unavailable_reason(15, 0), None);
    }
}
