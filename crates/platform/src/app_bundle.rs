//! Reads the identity of a macOS app bundle from its `Info.plist`.

use std::path::Path;

use plist::Value;
use soundstarter_core::model::Program;
use soundstarter_core::ports::PortError;
use soundstarter_core::process::ProgramId;

use crate::text::{file_stem, has_extension, non_empty};

/// The program described by the app bundle at `bundle` (a `.app` folder).
///
/// # Errors
/// When `bundle` is not an app or its `Info.plist` is unreadable or lacks an identifier.
pub fn program_from_app_bundle(bundle: &Path) -> Result<Program, PortError> {
    if !has_extension(bundle, "app") {
        return Err(PortError("Bitte ein Programm (.app) wählen.".into()));
    }
    let info = Value::from_file(bundle.join("Contents").join("Info.plist")).map_err(|error| {
        PortError(format!("Die Programmbeschreibung ist nicht lesbar ({error})."))
    })?;
    let text = |key: &str| {
        info.as_dictionary()
            .and_then(|dictionary| dictionary.get(key))
            .and_then(Value::as_string)
            .and_then(non_empty)
    };
    let id = text("CFBundleIdentifier")
        .ok_or_else(|| PortError("Das Programm hat keine App-Kennung.".into()))?;
    let display_name = text("CFBundleDisplayName")
        .or_else(|| text("CFBundleName"))
        .unwrap_or_else(|| file_stem(bundle));
    Ok(Program { id: id.to_lowercase(), display_name })
}

/// Whether an audio process with `bundle_id` belongs to `program`: the app itself or one
/// of its helpers (`com.example.app.helper`).
pub fn bundle_matches(bundle_id: &str, program: &ProgramId) -> bool {
    let bundle_id = bundle_id.to_lowercase();
    let program = program.as_str();
    !program.is_empty()
        && bundle_id
            .strip_prefix(program)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use super::*;

    fn bundle(dir: &Path, name: &str, entries: &[(&str, &str)]) -> PathBuf {
        let bundle = dir.join(name);
        fs::create_dir_all(bundle.join("Contents")).unwrap();
        let mut dictionary = plist::Dictionary::new();
        for (key, value) in entries {
            dictionary.insert((*key).to_owned(), Value::String((*value).to_owned()));
        }
        Value::Dictionary(dictionary)
            .to_file_xml(bundle.join("Contents").join("Info.plist"))
            .unwrap();
        bundle
    }

    #[test]
    fn prefers_the_display_name() {
        let dir = tempfile::tempdir().unwrap();
        let app = bundle(
            dir.path(),
            "Teams.app",
            &[
                ("CFBundleIdentifier", "com.microsoft.Teams2"),
                ("CFBundleDisplayName", "Microsoft Teams"),
                ("CFBundleName", "Teams"),
            ],
        );
        assert_eq!(
            program_from_app_bundle(&app).unwrap(),
            Program { id: "com.microsoft.teams2".into(), display_name: "Microsoft Teams".into() }
        );
    }

    #[test]
    fn falls_back_to_bundle_name_then_folder_name() {
        let dir = tempfile::tempdir().unwrap();
        let named = bundle(
            dir.path(),
            "A.app",
            &[("CFBundleIdentifier", "x.a"), ("CFBundleName", "Alpha")],
        );
        assert_eq!(program_from_app_bundle(&named).unwrap().display_name, "Alpha");
        let bare =
            bundle(dir.path(), "Beta.app", &[("CFBundleIdentifier", "x.b"), ("CFBundleName", " ")]);
        assert_eq!(program_from_app_bundle(&bare).unwrap().display_name, "Beta");
    }

    #[test]
    fn matches_the_app_and_its_helpers_only() {
        let teams = ProgramId::new("com.microsoft.teams2");
        assert!(bundle_matches("com.microsoft.teams2", &teams));
        assert!(bundle_matches("com.microsoft.Teams2.helper.Renderer", &teams));
        assert!(!bundle_matches("com.microsoft.teams2beta", &teams));
        assert!(!bundle_matches("com.microsoft.word", &teams));
        assert!(!bundle_matches("anything", &ProgramId::new(" ")));
    }

    #[test]
    fn rejects_non_apps_missing_plists_and_missing_identifiers() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(
            program_from_app_bundle(Path::new("/Users/x/song.mp3")).unwrap_err().0,
            "Bitte ein Programm (.app) wählen."
        );
        let error = program_from_app_bundle(&dir.path().join("Missing.app")).unwrap_err();
        assert!(error.0.starts_with("Die Programmbeschreibung ist nicht lesbar"), "{error}");
        let anonymous = bundle(dir.path(), "Anon.app", &[("CFBundleName", "Anon")]);
        assert_eq!(
            program_from_app_bundle(&anonymous).unwrap_err().0,
            "Das Programm hat keine App-Kennung."
        );
    }
}
