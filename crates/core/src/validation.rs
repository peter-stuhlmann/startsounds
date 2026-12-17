//! Rules a settings document must satisfy before it is applied or saved.

use std::collections::HashSet;

use crate::model::{SCHEMA_VERSION, Settings, SoundSource, SoundSpec};
use crate::process::ProgramId;

/// Longest allowed profile name, in characters.
pub const MAX_PROFILE_NAME_CHARS: usize = 40;

/// Highest allowed volume in percent.
pub const MAX_VOLUME_PERCENT: u8 = 100;

/// Longest allowed playback limit in seconds.
pub const MAX_SECONDS_LIMIT: u16 = 600;

/// Why a settings document was rejected. Messages are shown to the user.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ValidationError {
    #[error("Diese Version der Einstellungen ({0}) wird nicht unterstützt.")]
    UnsupportedSchema(u32),
    #[error("Es muss mindestens ein Profil geben.")]
    NoProfiles,
    #[error("Das aktive Profil existiert nicht.")]
    UnknownActiveProfile,
    #[error("Eine Kennung ist leer.")]
    EmptyId,
    #[error("Die Kennung „{0}“ ist doppelt vergeben.")]
    DuplicateId(String),
    #[error("Profilnamen dürfen nicht leer sein.")]
    EmptyProfileName,
    #[error("Der Profilname „{0}“ ist zu lang (höchstens 40 Zeichen).")]
    ProfileNameTooLong(String),
    #[error("Eine Regel hat kein Programm.")]
    EmptyProgram,
    #[error("„{program}“ ist im Profil „{profile}“ doppelt eingetragen.")]
    DuplicateProgram { profile: String, program: String },
    #[error("Die Lautstärke muss zwischen 0 und 100 % liegen.")]
    VolumeOutOfRange,
    #[error("Die maximale Dauer muss zwischen 0 und 600 Sekunden liegen.")]
    MaxSecondsOutOfRange,
    #[error("Für eine Sounddatei fehlt der Pfad.")]
    EmptySoundPath,
    #[error("Ein Tastenkürzel ist leer.")]
    EmptyHotkey,
}

/// Checks every rule of the design (§6). Returns the first violation found.
///
/// # Errors
/// The first [`ValidationError`] encountered.
pub fn validate(settings: &Settings) -> Result<(), ValidationError> {
    if settings.schema_version != SCHEMA_VERSION {
        return Err(ValidationError::UnsupportedSchema(settings.schema_version));
    }
    if settings.profiles.is_empty() {
        return Err(ValidationError::NoProfiles);
    }
    if settings.active_profile().is_none() {
        return Err(ValidationError::UnknownActiveProfile);
    }
    validate_hotkeys(settings)?;

    let mut ids = HashSet::new();
    for profile in &settings.profiles {
        register_id(&mut ids, &profile.id)?;
        validate_profile_name(&profile.name)?;
        let mut programs = HashSet::new();
        for rule in &profile.rules {
            register_id(&mut ids, &rule.id)?;
            let program = ProgramId::new(&rule.program.id);
            if program.as_str().is_empty() {
                return Err(ValidationError::EmptyProgram);
            }
            if !programs.insert(program) {
                return Err(ValidationError::DuplicateProgram {
                    profile: profile.name.clone(),
                    program: rule.program.display_name.clone(),
                });
            }
            for sound in rule.on_start.iter().chain(&rule.on_exit) {
                validate_sound(sound)?;
            }
        }
    }
    Ok(())
}

fn validate_hotkeys(settings: &Settings) -> Result<(), ValidationError> {
    let hotkeys = [&settings.hotkeys.stop_sound, &settings.hotkeys.toggle_quiet];
    if hotkeys.into_iter().flatten().any(|hotkey| hotkey.trim().is_empty()) {
        return Err(ValidationError::EmptyHotkey);
    }
    Ok(())
}

fn register_id<'a>(ids: &mut HashSet<&'a str>, id: &'a str) -> Result<(), ValidationError> {
    if id.trim().is_empty() {
        return Err(ValidationError::EmptyId);
    }
    if !ids.insert(id) {
        return Err(ValidationError::DuplicateId(id.to_owned()));
    }
    Ok(())
}

fn validate_profile_name(name: &str) -> Result<(), ValidationError> {
    if name.trim().is_empty() {
        return Err(ValidationError::EmptyProfileName);
    }
    if name.chars().count() > MAX_PROFILE_NAME_CHARS {
        return Err(ValidationError::ProfileNameTooLong(name.to_owned()));
    }
    Ok(())
}

fn validate_sound(sound: &SoundSpec) -> Result<(), ValidationError> {
    if sound.volume_percent > MAX_VOLUME_PERCENT {
        return Err(ValidationError::VolumeOutOfRange);
    }
    if sound.max_seconds > MAX_SECONDS_LIMIT {
        return Err(ValidationError::MaxSecondsOutOfRange);
    }
    if let SoundSource::File { path } = &sound.source
        && path.as_os_str().is_empty()
    {
        return Err(ValidationError::EmptySoundPath);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::model::{BuiltinSound, Program, Rule};

    fn sound() -> SoundSpec {
        SoundSpec {
            source: SoundSource::Builtin { id: BuiltinSound::Ding },
            volume_percent: 100,
            max_seconds: 600,
        }
    }

    fn rule(id: &str, program: &str) -> Rule {
        Rule {
            id: id.into(),
            program: Program { id: program.into(), display_name: program.to_uppercase() },
            on_start: Some(sound()),
            on_exit: None,
            mute_while_playing: false,
        }
    }

    fn valid() -> Settings {
        let mut settings = Settings::first_run();
        settings.profiles[0].rules = vec![rule("r1", "word.exe"), rule("r2", "teams.exe")];
        settings.profiles[1].rules = vec![rule("r3", "word.exe")];
        settings
    }

    fn rejected(change: impl FnOnce(&mut Settings)) -> ValidationError {
        let mut settings = valid();
        change(&mut settings);
        validate(&settings).unwrap_err()
    }

    #[test]
    fn accepts_valid_settings_and_first_run() {
        assert_eq!(validate(&valid()), Ok(()));
        assert_eq!(validate(&Settings::first_run()), Ok(()));
    }

    #[test]
    fn accepts_unassigned_hotkeys_and_file_sounds() {
        let mut settings = valid();
        settings.hotkeys.stop_sound = None;
        settings.profiles[0].rules[0].on_exit =
            Some(SoundSpec { source: SoundSource::File { path: "a.mp3".into() }, ..sound() });
        assert_eq!(validate(&settings), Ok(()));
    }

    #[test]
    fn rejects_unknown_schema() {
        assert_eq!(rejected(|s| s.schema_version = 2), ValidationError::UnsupportedSchema(2));
    }

    #[test]
    fn rejects_missing_profiles() {
        assert_eq!(rejected(|s| s.profiles.clear()), ValidationError::NoProfiles);
    }

    #[test]
    fn rejects_unknown_active_profile() {
        assert_eq!(
            rejected(|s| s.active_profile_id = "x".into()),
            ValidationError::UnknownActiveProfile
        );
    }

    #[test]
    fn rejects_blank_hotkey() {
        assert_eq!(
            rejected(|s| s.hotkeys.toggle_quiet = Some("  ".into())),
            ValidationError::EmptyHotkey
        );
    }

    #[test]
    fn rejects_empty_and_duplicate_ids() {
        assert_eq!(rejected(|s| s.profiles[1].rules[0].id = " ".into()), ValidationError::EmptyId);
        assert_eq!(
            rejected(|s| s.profiles[1].rules[0].id = "buero".into()),
            ValidationError::DuplicateId("buero".into())
        );
        assert_eq!(
            rejected(|s| s.profiles[1].id = "buero".into()),
            ValidationError::DuplicateId("buero".into())
        );
    }

    #[test]
    fn rejects_bad_profile_names() {
        assert_eq!(
            rejected(|s| s.profiles[0].name = " ".into()),
            ValidationError::EmptyProfileName
        );
        let long = "x".repeat(MAX_PROFILE_NAME_CHARS + 1);
        assert_eq!(
            rejected(|s| s.profiles[0].name.clone_from(&long)),
            ValidationError::ProfileNameTooLong(long)
        );
        let umlauts = "ä".repeat(MAX_PROFILE_NAME_CHARS);
        let mut settings = valid();
        settings.profiles[0].name = umlauts;
        assert_eq!(validate(&settings), Ok(()));
    }

    #[test]
    fn rejects_rule_without_program() {
        assert_eq!(
            rejected(|s| s.profiles[0].rules[0].program.id = "  ".into()),
            ValidationError::EmptyProgram
        );
    }

    #[test]
    fn rejects_same_program_twice_in_a_profile_ignoring_case() {
        assert_eq!(
            rejected(|s| s.profiles[0].rules[1].program.id = "WORD.EXE".into()),
            ValidationError::DuplicateProgram {
                profile: "Büro".into(),
                program: "TEAMS.EXE".into()
            }
        );
    }

    #[test]
    fn rejects_out_of_range_sounds() {
        assert_eq!(
            rejected(|s| s.profiles[0].rules[0].on_start =
                Some(SoundSpec { volume_percent: 101, ..sound() })),
            ValidationError::VolumeOutOfRange
        );
        assert_eq!(
            rejected(|s| s.profiles[0].rules[0].on_exit =
                Some(SoundSpec { max_seconds: 601, ..sound() })),
            ValidationError::MaxSecondsOutOfRange
        );
        assert_eq!(
            rejected(|s| {
                s.profiles[0].rules[0].on_start = Some(SoundSpec {
                    source: SoundSource::File { path: PathBuf::new() },
                    ..sound()
                });
            }),
            ValidationError::EmptySoundPath
        );
    }

    #[test]
    fn messages_are_german_sentences() {
        let message =
            ValidationError::DuplicateProgram { profile: "Büro".into(), program: "Teams".into() }
                .to_string();
        assert_eq!(message, "„Teams“ ist im Profil „Büro“ doppelt eingetragen.");
        assert_eq!(ValidationError::NoProfiles.to_string(), "Es muss mindestens ein Profil geben.");
    }
}
