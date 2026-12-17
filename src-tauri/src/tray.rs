//! What the icon in the notification area (menu bar on macOS) shows, and what its menu does.
//! [`crate::shell::tray_menu`] turns this into the real icon.

use std::sync::{Mutex, PoisonError};

use soundstarter_core::engine::Command;
use soundstarter_core::model::Settings;

use crate::reaction::Reaction;

const QUIET_ID: &str = "quiet";
const STOP_ID: &str = "stop";
const SETTINGS_ID: &str = "settings";
const QUIT_ID: &str = "quit";
const PROFILE_PREFIX: &str = "profile:";

// The macOS menu bar recolours black template images; elsewhere the icon keeps its colours.
#[cfg(target_os = "macos")]
const ICON: &[u8] = include_bytes!("../icons/tray-template.png");
#[cfg(target_os = "macos")]
const ICON_QUIET: &[u8] = include_bytes!("../icons/tray-quiet-template.png");
#[cfg(not(target_os = "macos"))]
const ICON: &[u8] = include_bytes!("../icons/tray.png");
#[cfg(not(target_os = "macos"))]
const ICON_QUIET: &[u8] = include_bytes!("../icons/tray-quiet.png");

/// What the tray shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrayModel {
    pub quiet: bool,
    pub playing: bool,
    pub active_profile: String,
    /// `(id, name)` in the order of the settings.
    pub profiles: Vec<(String, String)>,
}

/// One entry of the tray menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MenuEntry {
    Item { id: String, label: String, enabled: bool },
    Check { id: String, label: String, checked: bool },
    Submenu { label: String, entries: Vec<MenuEntry> },
    Separator,
}

impl MenuEntry {
    fn item(id: &str, label: &str, enabled: bool) -> Self {
        Self::Item { id: id.into(), label: label.into(), enabled }
    }

    fn check(id: impl Into<String>, label: impl Into<String>, checked: bool) -> Self {
        Self::Check { id: id.into(), label: label.into(), checked }
    }
}

impl TrayModel {
    pub fn new(settings: &Settings, playing: bool) -> Self {
        Self {
            quiet: settings.quiet_mode,
            playing,
            active_profile: settings.active_profile_id.clone(),
            profiles: settings.profiles.iter().map(|p| (p.id.clone(), p.name.clone())).collect(),
        }
    }

    fn active_profile_name(&self) -> Option<&str> {
        self.profiles
            .iter()
            .find(|(id, _)| *id == self.active_profile)
            .map(|(_, name)| name.as_str())
    }

    /// Hover text: names the profile and whether quiet mode is on.
    pub fn tooltip(&self) -> String {
        let mut parts = vec![String::from("SoundStarter")];
        if let Some(name) = self.active_profile_name() {
            parts.push(format!("Profil „{name}“"));
        }
        if self.quiet {
            parts.push(String::from("Ruhemodus an"));
        }
        parts.join(" – ")
    }

    /// The PNG for the current state.
    pub fn icon(&self) -> &'static [u8] {
        if self.quiet { ICON_QUIET } else { ICON }
    }

    /// Whether the menu has to be built anew to show `next`; otherwise its entries keep
    /// their places and only change state, which leaves an open menu open.
    pub fn needs_new_menu(&self, next: &TrayModel) -> bool {
        self.profiles != next.profiles
    }

    /// The menu, top to bottom.
    pub fn menu(&self) -> Vec<MenuEntry> {
        let profiles = self
            .profiles
            .iter()
            .map(|(id, name)| {
                MenuEntry::check(format!("{PROFILE_PREFIX}{id}"), name, *id == self.active_profile)
            })
            .collect();
        vec![
            MenuEntry::check(QUIET_ID, "Ruhemodus", self.quiet),
            MenuEntry::item(STOP_ID, "Sound stoppen", self.playing),
            MenuEntry::Submenu { label: "Profil".into(), entries: profiles },
            MenuEntry::Separator,
            MenuEntry::item(SETTINGS_ID, "Einstellungen …", true),
            MenuEntry::item(QUIT_ID, "Beenden", true),
        ]
    }
}

/// The tray model shared by the engine thread and the app.
pub struct TrayStatus {
    model: Mutex<TrayModel>,
}

impl TrayStatus {
    pub fn new(settings: &Settings) -> Self {
        Self { model: Mutex::new(TrayModel::new(settings, false)) }
    }

    /// Takes over new settings and returns the resulting model.
    pub fn with_settings(&self, settings: &Settings) -> TrayModel {
        self.change(|model| *model = TrayModel::new(settings, model.playing))
    }

    /// Takes over the playback state and returns the resulting model.
    pub fn with_playing(&self, playing: bool) -> TrayModel {
        self.change(|model| model.playing = playing)
    }

    /// The model as it is.
    pub fn current(&self) -> TrayModel {
        self.change(|_| {})
    }

    fn change(&self, apply: impl FnOnce(&mut TrayModel)) -> TrayModel {
        let mut model = self.model.lock().unwrap_or_else(PoisonError::into_inner);
        apply(&mut model);
        model.clone()
    }
}

/// What a click on a menu entry does.
pub fn reaction(menu_id: &str) -> Reaction {
    match menu_id {
        QUIET_ID => Reaction::Engine(Command::ToggleQuietMode),
        STOP_ID => Reaction::Engine(Command::StopSound),
        SETTINGS_ID => Reaction::OpenSettings,
        QUIT_ID => Reaction::Quit,
        other => other
            .strip_prefix(PROFILE_PREFIX)
            .map_or(Reaction::Nothing, |id| Reaction::Engine(Command::SetActiveProfile(id.into()))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model(quiet: bool, playing: bool) -> TrayModel {
        let mut settings = Settings::first_run();
        settings.quiet_mode = quiet;
        TrayModel::new(&settings, playing)
    }

    #[test]
    fn the_model_mirrors_the_settings() {
        let settings = Settings::first_run();
        let model = TrayModel::new(&settings, true);
        assert!(model.playing);
        assert!(!model.quiet);
        assert_eq!(model.active_profile, settings.active_profile_id);
        assert_eq!(
            model.profiles,
            [("buero".into(), "Büro".into()), ("feierabend".into(), "Feierabend".into())]
        );
    }

    #[test]
    fn the_tooltip_names_profile_and_quiet_mode() {
        assert_eq!(model(false, false).tooltip(), "SoundStarter – Profil „Büro“");
        assert_eq!(model(true, false).tooltip(), "SoundStarter – Profil „Büro“ – Ruhemodus an");
    }

    #[test]
    fn the_tooltip_skips_an_unknown_profile() {
        let mut model = model(false, false);
        model.active_profile = "weg".into();
        assert_eq!(model.tooltip(), "SoundStarter");
    }

    #[test]
    fn quiet_mode_has_its_own_icon() {
        assert_eq!(model(false, false).icon(), ICON);
        assert_eq!(model(true, false).icon(), ICON_QUIET);
        assert_ne!(ICON, ICON_QUIET);
        assert!(ICON.starts_with(b"\x89PNG"));
    }

    #[test]
    fn the_menu_reflects_the_state() {
        let menu = model(true, false).menu();
        assert_eq!(
            menu,
            [
                MenuEntry::check("quiet", "Ruhemodus", true),
                MenuEntry::item("stop", "Sound stoppen", false),
                MenuEntry::Submenu {
                    label: "Profil".into(),
                    entries: vec![
                        MenuEntry::check("profile:buero", "Büro", true),
                        MenuEntry::check("profile:feierabend", "Feierabend", false),
                    ],
                },
                MenuEntry::Separator,
                MenuEntry::item("settings", "Einstellungen …", true),
                MenuEntry::item("quit", "Beenden", true),
            ]
        );
        assert_eq!(model(false, true).menu()[1], MenuEntry::item("stop", "Sound stoppen", true));
    }

    #[test]
    fn only_a_new_profile_list_needs_a_new_menu() {
        let shown = model(false, false);
        assert!(!shown.needs_new_menu(&model(true, true)));
        let mut switched = model(false, false);
        switched.active_profile = "feierabend".into();
        assert!(!shown.needs_new_menu(&switched));
        let mut renamed = model(false, false);
        renamed.profiles[0].1 = "Homeoffice".into();
        assert!(shown.needs_new_menu(&renamed));
        let mut fewer = model(false, false);
        fewer.profiles.pop();
        assert!(shown.needs_new_menu(&fewer));
    }

    #[test]
    fn every_menu_entry_has_a_reaction() {
        assert_eq!(reaction("quiet"), Reaction::Engine(Command::ToggleQuietMode));
        assert_eq!(reaction("stop"), Reaction::Engine(Command::StopSound));
        assert_eq!(reaction("settings"), Reaction::OpenSettings);
        assert_eq!(reaction("quit"), Reaction::Quit);
        assert_eq!(
            reaction("profile:feierabend"),
            Reaction::Engine(Command::SetActiveProfile("feierabend".into()))
        );
        assert_eq!(reaction("anderes"), Reaction::Nothing);
    }

    #[test]
    fn the_status_keeps_playback_across_settings_changes() {
        let mut settings = Settings::first_run();
        let status = TrayStatus::new(&settings);
        assert!(status.with_playing(true).playing);
        settings.quiet_mode = true;
        let model = status.with_settings(&settings);
        assert!(model.playing);
        assert!(model.quiet);
        assert_eq!(status.current(), model);
        assert!(!status.with_playing(false).playing);
    }
}
