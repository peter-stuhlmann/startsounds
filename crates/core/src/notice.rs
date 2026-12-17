//! Messages shown to the user as system notifications.

use std::path::PathBuf;

/// Something the user should know about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Notice {
    PlaybackFailed { file: PathBuf, reason: String },
    SettingsRecovered { backup: Option<PathBuf>, reason: String },
    SaveFailed { reason: String },
    MuteFailed { reason: String },
    HotkeysInactive { reason: String },
}

impl Notice {
    /// Short headline.
    pub fn title(&self) -> &'static str {
        match self {
            Self::PlaybackFailed { .. } => "Sound konnte nicht abgespielt werden",
            Self::SettingsRecovered { .. } => "Einstellungen zurückgesetzt",
            Self::SaveFailed { .. } => "Einstellungen nicht gespeichert",
            Self::MuteFailed { .. } => "Stummschalten nicht möglich",
            Self::HotkeysInactive { .. } => "Tastenkürzel nicht aktiv",
        }
    }

    /// Full sentence(s) with details.
    pub fn body(&self) -> String {
        match self {
            Self::PlaybackFailed { file, reason } => format!("{}: {reason}", file.display()),
            Self::SettingsRecovered { backup: Some(backup), reason } => format!(
                "Die Einstellungsdatei war beschädigt ({reason}). Eine Sicherung liegt unter {}.",
                backup.display()
            ),
            Self::SettingsRecovered { backup: None, reason } => {
                format!("Die Einstellungsdatei war nicht lesbar ({reason}).")
            }
            Self::SaveFailed { reason } => reason.clone(),
            Self::MuteFailed { reason } => {
                format!("{reason} Der Sound wird trotzdem abgespielt.")
            }
            Self::HotkeysInactive { reason } => {
                format!("{reason} In den Einstellungen lässt sich ein anderes wählen.")
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_notice_has_a_title_and_body() {
        let cases = [
            (
                Notice::PlaybackFailed { file: "a.mp3".into(), reason: "fehlt".into() },
                "Sound konnte nicht abgespielt werden",
                "a.mp3: fehlt",
            ),
            (
                Notice::SettingsRecovered { backup: Some("b.json".into()), reason: "x".into() },
                "Einstellungen zurückgesetzt",
                "Die Einstellungsdatei war beschädigt (x). Eine Sicherung liegt unter b.json.",
            ),
            (
                Notice::SettingsRecovered { backup: None, reason: "x".into() },
                "Einstellungen zurückgesetzt",
                "Die Einstellungsdatei war nicht lesbar (x).",
            ),
            (
                Notice::SaveFailed { reason: "voll".into() },
                "Einstellungen nicht gespeichert",
                "voll",
            ),
            (
                Notice::MuteFailed { reason: "Keine Berechtigung.".into() },
                "Stummschalten nicht möglich",
                "Keine Berechtigung. Der Sound wird trotzdem abgespielt.",
            ),
            (
                Notice::HotkeysInactive { reason: "Belegt.".into() },
                "Tastenkürzel nicht aktiv",
                "Belegt. In den Einstellungen lässt sich ein anderes wählen.",
            ),
        ];
        for (notice, title, body) in cases {
            assert_eq!(notice.title(), title);
            assert_eq!(notice.body(), body);
        }
    }
}
