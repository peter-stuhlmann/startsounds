//! System-wide shortcuts through the global-shortcut plugin.

use tauri::{AppHandle, Runtime};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut};

use crate::hotkeys::ShortcutBackend;

/// Reaches the plugin only when a shortcut changes, so systems without global shortcuts,
/// where the plugin is not loaded, never touch it.
pub struct Shortcuts<'a, R: Runtime>(pub &'a AppHandle<R>);

impl<R: Runtime> ShortcutBackend for Shortcuts<'_, R> {
    fn register(&self, shortcut: Shortcut) -> Result<(), String> {
        self.0.global_shortcut().register(shortcut).map_err(|error| error.to_string())
    }

    fn unregister(&self, shortcut: Shortcut) -> Result<(), String> {
        self.0.global_shortcut().unregister(shortcut).map_err(|error| error.to_string())
    }
}
