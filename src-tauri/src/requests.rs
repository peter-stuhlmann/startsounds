//! What the settings window asks for, independent of Tauri. The commands in
//! [`crate::shell::commands`] only forward to these functions.

use std::fmt::Display;

use serde::Serialize;
use soundstarter_core::model::{BuiltinSound, BuiltinSoundInfo, Settings};
use soundstarter_core::ports::PortError;
use soundstarter_core::runtime::{RequestError, RuntimeHandle};

use crate::hotkeys::{HotkeyError, HotkeyRegistry, ShortcutBackend};

/// A failed command as the settings window receives it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CommandError {
    pub code: &'static str,
    pub message: String,
}

impl CommandError {
    fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self { code, message: message.into() }
    }

    /// The program file could not be read.
    pub fn unknown_program(error: PortError) -> Self {
        Self::new("unknown_program", error.0)
    }

    /// The autostart entry could not be read or changed.
    pub fn autostart(error: impl Display) -> Self {
        Self::new("autostart_failed", format!("Der Autostart ließ sich nicht ändern ({error})."))
    }
}

impl From<RequestError> for CommandError {
    fn from(error: RequestError) -> Self {
        Self::new(error.code(), error.to_string())
    }
}

impl From<HotkeyError> for CommandError {
    fn from(error: HotkeyError) -> Self {
        Self::new(error.code(), error.to_string())
    }
}

/// Saves new settings. The shortcuts are applied first, so one that another program
/// holds leaves the previous settings in place.
///
/// # Errors
/// Invalid settings, unavailable shortcuts, or a failed save.
pub fn save_settings(
    runtime: &RuntimeHandle,
    hotkeys: &HotkeyRegistry,
    backend: &dyn ShortcutBackend,
    settings: Settings,
) -> Result<(), CommandError> {
    let previous = runtime.settings()?.hotkeys;
    hotkeys.apply(backend, &settings.hotkeys)?;
    if let Err(error) = runtime.save_settings(settings) {
        if let Err(restore) = hotkeys.apply(backend, &previous) {
            log::warn!("Bisherige Tastenkürzel nicht wiederhergestellt: {restore}");
        }
        return Err(error.into());
    }
    Ok(())
}

/// The sounds that come with the app.
pub fn builtin_sounds() -> Vec<BuiltinSoundInfo> {
    BuiltinSound::ALL.into_iter().map(BuiltinSoundInfo::from).collect()
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::sync::mpsc;
    use std::thread;

    use soundstarter_core::model::Hotkeys;
    use soundstarter_core::runtime::Message;
    use soundstarter_core::validation::ValidationError;
    use tauri_plugin_global_shortcut::Shortcut;

    use super::*;

    /// Answers like the engine thread: first the settings request with `current`,
    /// then the save with `save`.
    fn engine(current: Settings, save: Result<(), RequestError>) -> RuntimeHandle {
        let (inbox, messages) = mpsc::channel();
        thread::spawn(move || {
            if let Ok(Message::GetSettings(reply)) = messages.recv() {
                drop(reply.send(current));
            }
            if let Ok(Message::SaveSettings(_, reply)) = messages.recv() {
                drop(reply.send(save));
            }
        });
        RuntimeHandle::new(inbox)
    }

    /// An engine thread that has ended.
    fn stopped_engine() -> RuntimeHandle {
        let (inbox, _) = mpsc::channel();
        RuntimeHandle::new(inbox)
    }

    #[derive(Default)]
    struct Shortcuts {
        taken: Vec<Shortcut>,
        registered: RefCell<Vec<Shortcut>>,
    }

    impl ShortcutBackend for Shortcuts {
        fn register(&self, shortcut: Shortcut) -> Result<(), String> {
            if self.taken.contains(&shortcut) {
                return Err("belegt".into());
            }
            self.registered.borrow_mut().push(shortcut);
            Ok(())
        }

        fn unregister(&self, shortcut: Shortcut) -> Result<(), String> {
            self.registered.borrow_mut().retain(|registered| *registered != shortcut);
            Ok(())
        }
    }

    fn with_hotkeys(stop: &str) -> Settings {
        let mut settings = Settings::first_run();
        settings.hotkeys = Hotkeys { stop_sound: Some(stop.into()), toggle_quiet: None };
        settings
    }

    fn shortcut(text: &str) -> Shortcut {
        text.parse().expect("valid shortcut")
    }

    #[test]
    fn saving_applies_the_new_shortcuts() {
        let runtime = engine(with_hotkeys("Alt+F8"), Ok(()));
        let shortcuts = Shortcuts::default();
        let registry = HotkeyRegistry::new(true);
        save_settings(&runtime, &registry, &shortcuts, with_hotkeys("Alt+F7")).expect("saved");
        assert_eq!(*shortcuts.registered.borrow(), [shortcut("Alt+F7")]);
    }

    #[test]
    fn a_failed_save_restores_the_previous_shortcuts() {
        let refused = RequestError::Invalid(ValidationError::NoProfiles);
        let runtime = engine(with_hotkeys("Alt+F8"), Err(refused.clone()));
        let shortcuts = Shortcuts::default();
        let registry = HotkeyRegistry::new(true);
        let error = save_settings(&runtime, &registry, &shortcuts, with_hotkeys("Alt+F7"))
            .expect_err("refused");
        assert_eq!(error, CommandError::from(refused));
        assert_eq!(*shortcuts.registered.borrow(), [shortcut("Alt+F8")]);
    }

    #[test]
    fn a_failed_restore_is_only_logged() {
        let runtime = engine(with_hotkeys("Alt+F8"), Err(RequestError::Storage("voll".into())));
        let shortcuts = Shortcuts { taken: vec![shortcut("Alt+F8")], ..Shortcuts::default() };
        let registry = HotkeyRegistry::new(true);
        let error = save_settings(&runtime, &registry, &shortcuts, with_hotkeys("Alt+F7"))
            .expect_err("storage");
        assert_eq!(error.code, "storage_failed");
        // The old shortcut is gone, so the new one stays usable.
        assert_eq!(*shortcuts.registered.borrow(), [shortcut("Alt+F7")]);
    }

    #[test]
    fn a_taken_shortcut_keeps_the_old_settings() {
        let runtime = engine(with_hotkeys("Alt+F8"), Ok(()));
        let shortcuts = Shortcuts { taken: vec![shortcut("Alt+F7")], ..Shortcuts::default() };
        let registry = HotkeyRegistry::new(true);
        let error = save_settings(&runtime, &registry, &shortcuts, with_hotkeys("Alt+F7"))
            .expect_err("taken");
        assert_eq!(error.code, "hotkey_unavailable");
    }

    #[test]
    fn an_unavailable_engine_is_reported() {
        let registry = HotkeyRegistry::new(true);
        let error = save_settings(
            &stopped_engine(),
            &registry,
            &Shortcuts::default(),
            Settings::first_run(),
        )
        .expect_err("unavailable");
        assert_eq!(error.code, "unavailable");
        assert_eq!(error.message, "SoundStarter antwortet gerade nicht.");
    }

    #[test]
    fn program_and_autostart_errors_explain_the_cause() {
        let program = CommandError::unknown_program(PortError("Bitte ein Programm wählen.".into()));
        assert_eq!(program, CommandError::new("unknown_program", "Bitte ein Programm wählen."));
        let autostart = CommandError::autostart("kein Zugriff");
        assert_eq!(autostart.code, "autostart_failed");
        assert_eq!(autostart.message, "Der Autostart ließ sich nicht ändern (kein Zugriff).");
    }

    #[test]
    fn errors_serialize_as_code_and_message() {
        let json = serde_json::to_value(CommandError::new("x", "y")).expect("serializable");
        assert_eq!(json, serde_json::json!({ "code": "x", "message": "y" }));
    }

    #[test]
    fn all_builtin_sounds_are_listed() {
        let sounds = builtin_sounds();
        assert_eq!(sounds.len(), BuiltinSound::ALL.len());
        assert_eq!(sounds[0].name, "Fanfare");
    }
}
