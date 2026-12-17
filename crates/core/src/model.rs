//! Settings data model. Serialized as camelCase JSON, shared with the settings window.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// Version of the settings file format written by this build.
pub const SCHEMA_VERSION: u32 = 1;

/// Default hotkey that stops the current sound.
pub const DEFAULT_STOP_HOTKEY: &str = "CommandOrControl+Alt+Shift+S";

/// Default hotkey that toggles quiet mode.
pub const DEFAULT_QUIET_HOTKEY: &str = "CommandOrControl+Alt+Shift+R";

/// Everything the user can configure.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub schema_version: u32,
    pub active_profile_id: String,
    pub quiet_mode: bool,
    pub hotkeys: Hotkeys,
    pub profiles: Vec<Profile>,
}

impl Settings {
    /// Settings used on the very first start: two empty profiles, default hotkeys.
    pub fn first_run() -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            active_profile_id: "buero".to_owned(),
            quiet_mode: false,
            hotkeys: Hotkeys {
                stop_sound: Some(DEFAULT_STOP_HOTKEY.to_owned()),
                toggle_quiet: Some(DEFAULT_QUIET_HOTKEY.to_owned()),
            },
            profiles: vec![
                Profile::empty("buero", "Büro"),
                Profile::empty("feierabend", "Feierabend"),
            ],
        }
    }

    /// The profile whose rules are currently applied.
    pub fn active_profile(&self) -> Option<&Profile> {
        self.profile(&self.active_profile_id)
    }

    /// Looks up a profile by id.
    pub fn profile(&self, id: &str) -> Option<&Profile> {
        self.profiles.iter().find(|profile| profile.id == id)
    }
}

/// Global keyboard shortcuts in Tauri accelerator syntax, `None` when unassigned.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Hotkeys {
    pub stop_sound: Option<String>,
    pub toggle_quiet: Option<String>,
}

/// A named set of rules, e.g. "Büro" or "Feierabend".
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    pub id: String,
    pub name: String,
    pub rules: Vec<Rule>,
}

impl Profile {
    fn empty(id: &str, name: &str) -> Self {
        Self { id: id.to_owned(), name: name.to_owned(), rules: Vec::new() }
    }
}

/// What happens when one program starts or exits.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Rule {
    pub id: String,
    pub program: Program,
    pub on_start: Option<SoundSpec>,
    pub on_exit: Option<SoundSpec>,
    pub mute_while_playing: bool,
}

/// A program as the user sees it, plus the identifier used to recognise its processes.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Program {
    /// Executable name (Windows, Linux) or bundle identifier (macOS).
    pub id: String,
    pub display_name: String,
}

/// A sound and how to play it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SoundSpec {
    pub source: SoundSource,
    /// 0–100, perceived loudness.
    pub volume_percent: u8,
    /// 0 plays the whole file.
    pub max_seconds: u16,
}

/// Where the audio comes from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum SoundSource {
    Builtin { id: BuiltinSound },
    File { path: PathBuf },
}

/// Sounds shipped with the app.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BuiltinSound {
    Fanfare,
    Tada,
    Ding,
    Levelup,
    Powerdown,
    Boing,
}

impl BuiltinSound {
    /// All shipped sounds in display order.
    pub const ALL: [Self; 6] =
        [Self::Fanfare, Self::Tada, Self::Ding, Self::Levelup, Self::Powerdown, Self::Boing];

    /// Name shown in the settings window.
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Fanfare => "Fanfare",
            Self::Tada => "Ta-da!",
            Self::Ding => "Ding",
            Self::Levelup => "Level-up",
            Self::Powerdown => "Power-down",
            Self::Boing => "Boing",
        }
    }

    /// File name inside the bundled sounds folder.
    pub fn file_name(self) -> &'static str {
        match self {
            Self::Fanfare => "fanfare.wav",
            Self::Tada => "tada.wav",
            Self::Ding => "ding.wav",
            Self::Levelup => "levelup.wav",
            Self::Powerdown => "powerdown.wav",
            Self::Boing => "boing.wav",
        }
    }
}

/// Entry of `list_builtin_sounds`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BuiltinSoundInfo {
    pub id: BuiltinSound,
    pub name: &'static str,
}

impl From<BuiltinSound> for BuiltinSoundInfo {
    fn from(sound: BuiltinSound) -> Self {
        Self { id: sound, name: sound.display_name() }
    }
}

/// Operating system family.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Platform {
    Windows,
    Macos,
    Linux,
}

/// What the current system supports, shown in the settings window.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Capabilities {
    pub platform: Platform,
    pub can_mute: bool,
    pub mute_unavailable_reason: Option<String>,
    pub global_hotkeys: bool,
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn sample_rule() -> Rule {
        Rule {
            id: "r1".into(),
            program: Program { id: "ms-teams.exe".into(), display_name: "Microsoft Teams".into() },
            on_start: Some(SoundSpec {
                source: SoundSource::Builtin { id: BuiltinSound::Fanfare },
                volume_percent: 80,
                max_seconds: 15,
            }),
            on_exit: Some(SoundSpec {
                source: SoundSource::File { path: PathBuf::from("C:/Sounds/bye.mp3") },
                volume_percent: 50,
                max_seconds: 0,
            }),
            mute_while_playing: true,
        }
    }

    #[test]
    fn first_run_has_two_profiles_and_default_hotkeys() {
        let settings = Settings::first_run();
        assert_eq!(settings.schema_version, SCHEMA_VERSION);
        assert_eq!(settings.active_profile().map(|p| p.name.as_str()), Some("Büro"));
        assert_eq!(settings.profile("feierabend").map(|p| p.name.as_str()), Some("Feierabend"));
        assert_eq!(settings.hotkeys.stop_sound.as_deref(), Some(DEFAULT_STOP_HOTKEY));
        assert_eq!(settings.hotkeys.toggle_quiet.as_deref(), Some(DEFAULT_QUIET_HOTKEY));
        assert!(!settings.quiet_mode);
    }

    #[test]
    fn unknown_profile_is_none() {
        assert!(Settings::first_run().profile("nope").is_none());
    }

    #[test]
    fn serializes_to_the_documented_contract() {
        let mut settings = Settings::first_run();
        settings.profiles[0].rules.push(sample_rule());
        let value = serde_json::to_value(&settings).unwrap();
        assert_eq!(
            value,
            json!({
                "schemaVersion": 1,
                "activeProfileId": "buero",
                "quietMode": false,
                "hotkeys": {
                    "stopSound": "CommandOrControl+Alt+Shift+S",
                    "toggleQuiet": "CommandOrControl+Alt+Shift+R"
                },
                "profiles": [
                    {
                        "id": "buero",
                        "name": "Büro",
                        "rules": [{
                            "id": "r1",
                            "program": { "id": "ms-teams.exe", "displayName": "Microsoft Teams" },
                            "onStart": {
                                "source": { "kind": "builtin", "id": "fanfare" },
                                "volumePercent": 80,
                                "maxSeconds": 15
                            },
                            "onExit": {
                                "source": { "kind": "file", "path": "C:/Sounds/bye.mp3" },
                                "volumePercent": 50,
                                "maxSeconds": 0
                            },
                            "muteWhilePlaying": true
                        }]
                    },
                    { "id": "feierabend", "name": "Feierabend", "rules": [] }
                ]
            })
        );
        let back: Settings = serde_json::from_value(value).unwrap();
        assert_eq!(back, settings);
    }

    #[test]
    fn builtin_sounds_have_names_and_files() {
        let expected = [
            ("fanfare", "Fanfare", "fanfare.wav"),
            ("tada", "Ta-da!", "tada.wav"),
            ("ding", "Ding", "ding.wav"),
            ("levelup", "Level-up", "levelup.wav"),
            ("powerdown", "Power-down", "powerdown.wav"),
            ("boing", "Boing", "boing.wav"),
        ];
        for (sound, (id, name, file)) in BuiltinSound::ALL.into_iter().zip(expected) {
            assert_eq!(serde_json::to_value(sound).unwrap(), json!(id));
            assert_eq!(sound.display_name(), name);
            assert_eq!(sound.file_name(), file);
            assert_eq!(
                serde_json::to_value(BuiltinSoundInfo::from(sound)).unwrap(),
                json!({ "id": id, "name": name })
            );
        }
    }

    #[test]
    fn capabilities_serialize_in_camel_case() {
        let capabilities = Capabilities {
            platform: Platform::Macos,
            can_mute: false,
            mute_unavailable_reason: Some("macOS 14.2 nötig".into()),
            global_hotkeys: true,
        };
        assert_eq!(
            serde_json::to_value(capabilities).unwrap(),
            json!({
                "platform": "macos",
                "canMute": false,
                "muteUnavailableReason": "macOS 14.2 nötig",
                "globalHotkeys": true
            })
        );
        assert_eq!(serde_json::to_value(Platform::Windows).unwrap(), json!("windows"));
        assert_eq!(serde_json::to_value(Platform::Linux).unwrap(), json!("linux"));
    }
}
