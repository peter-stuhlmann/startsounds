//! System-wide shortcuts for "stop sound" and "quiet mode on/off".

use std::sync::{Mutex, MutexGuard, PoisonError};

use soundstarter_core::engine::Command;
use soundstarter_core::model::Hotkeys;
use tauri_plugin_global_shortcut::Shortcut;

/// What a shortcut does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    StopSound,
    ToggleQuiet,
}

impl Action {
    /// The engine command this action sends.
    pub fn command(self) -> Command {
        match self {
            Self::StopSound => Command::StopSound,
            Self::ToggleQuiet => Command::ToggleQuietMode,
        }
    }

    /// Name of the action as the settings window shows it.
    fn label(self) -> &'static str {
        match self {
            Self::StopSound => "Sound stoppen",
            Self::ToggleQuiet => "Ruhemodus an/aus",
        }
    }
}

/// Why shortcuts could not be applied. Messages are shown to the user.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum HotkeyError {
    #[error("Das Tastenkürzel für „{0}“ ist ungültig.")]
    Invalid(&'static str),
    #[error("Beide Aktionen haben dasselbe Tastenkürzel. Bitte zwei verschiedene wählen.")]
    Duplicate,
    #[error("Das Tastenkürzel für „{0}“ ist schon von einem anderen Programm belegt.")]
    Unavailable(&'static str),
}

impl HotkeyError {
    /// Stable machine-readable code for the settings window.
    pub fn code(&self) -> &'static str {
        match self {
            Self::Invalid(_) | Self::Duplicate => "hotkey_invalid",
            Self::Unavailable(_) => "hotkey_unavailable",
        }
    }
}

/// A parsed shortcut and its action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Binding {
    pub action: Action,
    pub shortcut: Shortcut,
}

/// Parses the configured shortcuts; actions without one are left out.
///
/// # Errors
/// When a shortcut cannot be parsed or both actions share one.
pub fn bindings(hotkeys: &Hotkeys) -> Result<Vec<Binding>, HotkeyError> {
    let configured =
        [(Action::StopSound, &hotkeys.stop_sound), (Action::ToggleQuiet, &hotkeys.toggle_quiet)];
    let mut parsed: Vec<Binding> = Vec::with_capacity(configured.len());
    for (action, text) in configured {
        let Some(text) = text else { continue };
        let shortcut: Shortcut = text.parse().map_err(|_| HotkeyError::Invalid(action.label()))?;
        if parsed.iter().any(|binding| binding.shortcut.id() == shortcut.id()) {
            return Err(HotkeyError::Duplicate);
        }
        parsed.push(Binding { action, shortcut });
    }
    Ok(parsed)
}

/// The action of a pressed shortcut, if it is one of ours.
pub fn action_for(bindings: &[Binding], pressed: &Shortcut) -> Option<Action> {
    bindings
        .iter()
        .find(|binding| binding.shortcut.id() == pressed.id())
        .map(|binding| binding.action)
}

/// Registers shortcuts with the system.
pub trait ShortcutBackend {
    /// # Errors
    /// When the system refuses the shortcut, e.g. because another program holds it.
    fn register(&self, shortcut: Shortcut) -> Result<(), String>;

    /// # Errors
    /// When the system refuses to release the shortcut.
    fn unregister(&self, shortcut: Shortcut) -> Result<(), String>;
}

/// The shortcuts registered with the system.
pub struct HotkeyRegistry {
    /// `false` where the system has no global shortcuts, e.g. on Wayland.
    supported: bool,
    /// Serialises changes, so the shortcut handler never waits for a registration.
    changes: Mutex<()>,
    active: Mutex<Vec<Binding>>,
}

impl HotkeyRegistry {
    pub fn new(supported: bool) -> Self {
        Self { supported, changes: Mutex::new(()), active: Mutex::new(Vec::new()) }
    }

    /// The action of a pressed shortcut, if it is one of ours.
    pub fn action_for(&self, pressed: &Shortcut) -> Option<Action> {
        action_for(&self.active(), pressed)
    }

    fn active(&self) -> MutexGuard<'_, Vec<Binding>> {
        self.active.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Replaces the registered shortcuts. If one cannot be registered, the previous ones
    /// are registered again.
    ///
    /// # Errors
    /// Invalid or duplicate shortcuts, or one that another program holds.
    pub fn apply(
        &self,
        backend: &dyn ShortcutBackend,
        hotkeys: &Hotkeys,
    ) -> Result<(), HotkeyError> {
        let wanted = bindings(hotkeys)?;
        if !self.supported {
            return Ok(());
        }
        let _change = self.changes.lock().unwrap_or_else(PoisonError::into_inner);
        let previous = self.active().clone();
        if previous == wanted {
            return Ok(());
        }
        unregister(backend, &previous);
        if let Err(error) = register(backend, &wanted) {
            if register(backend, &previous).is_err() {
                log::warn!("Die bisherigen Tastenkürzel ließen sich nicht wiederherstellen");
                self.active().clear();
            }
            return Err(error);
        }
        *self.active() = wanted;
        Ok(())
    }
}

/// Registers all bindings or none.
fn register(backend: &dyn ShortcutBackend, bindings: &[Binding]) -> Result<(), HotkeyError> {
    for (index, binding) in bindings.iter().enumerate() {
        if let Err(error) = backend.register(binding.shortcut) {
            log::warn!("Tastenkürzel {} nicht registriert: {error}", binding.shortcut);
            unregister(backend, &bindings[..index]);
            return Err(HotkeyError::Unavailable(binding.action.label()));
        }
    }
    Ok(())
}

fn unregister(backend: &dyn ShortcutBackend, bindings: &[Binding]) {
    for binding in bindings {
        if let Err(error) = backend.unregister(binding.shortcut) {
            log::warn!("Tastenkürzel {} nicht freigegeben: {error}", binding.shortcut);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use soundstarter_core::model::{DEFAULT_QUIET_HOTKEY, DEFAULT_STOP_HOTKEY};

    use super::*;

    fn hotkeys(stop: Option<&str>, quiet: Option<&str>) -> Hotkeys {
        Hotkeys { stop_sound: stop.map(Into::into), toggle_quiet: quiet.map(Into::into) }
    }

    #[test]
    fn default_shortcuts_parse() {
        let parsed = bindings(&hotkeys(Some(DEFAULT_STOP_HOTKEY), Some(DEFAULT_QUIET_HOTKEY)))
            .expect("defaults are valid");
        let actions: Vec<Action> = parsed.iter().map(|binding| binding.action).collect();
        assert_eq!(actions, [Action::StopSound, Action::ToggleQuiet]);
    }

    #[test]
    fn missing_shortcuts_are_left_out() {
        assert_eq!(bindings(&hotkeys(None, None)), Ok(Vec::new()));
        let parsed = bindings(&hotkeys(None, Some("Alt+F9"))).expect("valid");
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].action, Action::ToggleQuiet);
    }

    #[test]
    fn invalid_shortcuts_name_their_action() {
        let error = bindings(&hotkeys(Some("Strg+Nix"), None)).expect_err("invalid");
        assert_eq!(error, HotkeyError::Invalid("Sound stoppen"));
        assert_eq!(error.code(), "hotkey_invalid");
        assert_eq!(error.to_string(), "Das Tastenkürzel für „Sound stoppen“ ist ungültig.");
    }

    #[test]
    fn the_same_shortcut_twice_is_rejected() {
        let error =
            bindings(&hotkeys(Some("Alt+Shift+S"), Some("Shift+Alt+S"))).expect_err("duplicate");
        assert_eq!(error, HotkeyError::Duplicate);
        assert_eq!(error.code(), "hotkey_invalid");
    }

    #[test]
    fn unavailable_shortcuts_have_their_own_code() {
        let error = HotkeyError::Unavailable(Action::ToggleQuiet.label());
        assert_eq!(error.code(), "hotkey_unavailable");
        assert!(error.to_string().contains("Ruhemodus an/aus"));
    }

    #[test]
    fn pressed_shortcuts_map_to_actions() {
        let parsed = bindings(&hotkeys(Some("Alt+F8"), Some("Alt+F9"))).expect("valid");
        let pressed: Shortcut = "Alt+F9".parse().expect("valid");
        let other: Shortcut = "Alt+F10".parse().expect("valid");
        assert_eq!(action_for(&parsed, &pressed), Some(Action::ToggleQuiet));
        assert_eq!(action_for(&parsed, &other), None);
    }

    #[test]
    fn actions_send_engine_commands() {
        assert_eq!(Action::StopSound.command(), Command::StopSound);
        assert_eq!(Action::ToggleQuiet.command(), Command::ToggleQuietMode);
    }

    /// Records registrations; refuses the shortcuts in `taken`.
    #[derive(Default)]
    struct FakeBackend {
        taken: Vec<Shortcut>,
        stuck: Vec<Shortcut>,
        registered: RefCell<Vec<Shortcut>>,
    }

    impl FakeBackend {
        fn refusing(taken: &[&str]) -> Self {
            Self { taken: taken.iter().map(|text| shortcut(text)).collect(), ..Self::default() }
        }

        fn registered(&self) -> Vec<Shortcut> {
            self.registered.borrow().clone()
        }
    }

    impl ShortcutBackend for FakeBackend {
        fn register(&self, shortcut: Shortcut) -> Result<(), String> {
            if self.taken.contains(&shortcut) {
                return Err("belegt".into());
            }
            self.registered.borrow_mut().push(shortcut);
            Ok(())
        }

        fn unregister(&self, shortcut: Shortcut) -> Result<(), String> {
            if self.stuck.contains(&shortcut) {
                return Err("klemmt".into());
            }
            self.registered.borrow_mut().retain(|registered| *registered != shortcut);
            Ok(())
        }
    }

    fn shortcut(text: &str) -> Shortcut {
        text.parse().expect("valid shortcut")
    }

    #[test]
    fn applying_registers_the_shortcuts() {
        let backend = FakeBackend::default();
        let registry = HotkeyRegistry::new(true);
        registry.apply(&backend, &hotkeys(Some("Alt+F8"), Some("Alt+F9"))).expect("free");
        assert_eq!(backend.registered(), [shortcut("Alt+F8"), shortcut("Alt+F9")]);
        assert_eq!(registry.action_for(&shortcut("Alt+F8")), Some(Action::StopSound));
    }

    #[test]
    fn applying_the_same_shortcuts_again_changes_nothing() {
        let backend = FakeBackend::default();
        let registry = HotkeyRegistry::new(true);
        let wanted = hotkeys(Some("Alt+F8"), None);
        registry.apply(&backend, &wanted).expect("free");
        backend.registered.borrow_mut().clear();
        registry.apply(&backend, &wanted).expect("unchanged");
        assert!(backend.registered().is_empty());
    }

    #[test]
    fn changing_a_shortcut_releases_the_old_one() {
        let backend = FakeBackend::default();
        let registry = HotkeyRegistry::new(true);
        registry.apply(&backend, &hotkeys(Some("Alt+F8"), None)).expect("free");
        registry.apply(&backend, &hotkeys(Some("Alt+F7"), None)).expect("free");
        assert_eq!(backend.registered(), [shortcut("Alt+F7")]);
        assert_eq!(registry.action_for(&shortcut("Alt+F8")), None);
    }

    #[test]
    fn a_taken_shortcut_restores_the_previous_ones() {
        let backend = FakeBackend::refusing(&["Alt+F9"]);
        let registry = HotkeyRegistry::new(true);
        registry.apply(&backend, &hotkeys(Some("Alt+F8"), None)).expect("free");
        let error =
            registry.apply(&backend, &hotkeys(Some("Alt+F7"), Some("Alt+F9"))).expect_err("taken");
        assert_eq!(error, HotkeyError::Unavailable("Ruhemodus an/aus"));
        assert_eq!(backend.registered(), [shortcut("Alt+F8")]);
        assert_eq!(registry.action_for(&shortcut("Alt+F8")), Some(Action::StopSound));
    }

    #[test]
    fn when_nothing_can_be_restored_no_shortcut_stays_active() {
        let backend = FakeBackend::default();
        let registry = HotkeyRegistry::new(true);
        registry.apply(&backend, &hotkeys(Some("Alt+F8"), None)).expect("free");
        let refusing = FakeBackend::refusing(&["Alt+F8", "Alt+F9"]);
        registry.apply(&refusing, &hotkeys(Some("Alt+F9"), None)).expect_err("taken");
        assert_eq!(registry.action_for(&shortcut("Alt+F8")), None);
    }

    #[test]
    fn release_failures_are_only_logged() {
        let backend = FakeBackend { stuck: vec![shortcut("Alt+F8")], ..FakeBackend::default() };
        let registry = HotkeyRegistry::new(true);
        registry.apply(&backend, &hotkeys(Some("Alt+F8"), None)).expect("free");
        registry.apply(&backend, &hotkeys(None, None)).expect("released or not");
        assert_eq!(registry.action_for(&shortcut("Alt+F8")), None);
    }

    #[test]
    fn without_system_support_shortcuts_are_only_checked() {
        let backend = FakeBackend::default();
        let registry = HotkeyRegistry::new(false);
        registry.apply(&backend, &hotkeys(Some("Alt+F8"), None)).expect("valid");
        assert!(backend.registered().is_empty());
        assert_eq!(
            registry.apply(&backend, &hotkeys(Some("Quatsch"), None)),
            Err(HotkeyError::Invalid("Sound stoppen"))
        );
    }

    #[test]
    fn an_empty_registry_knows_no_shortcut() {
        let registry = HotkeyRegistry::new(true);
        let pressed: Shortcut = "Alt+F9".parse().expect("valid");
        assert_eq!(registry.action_for(&pressed), None);
    }
}
