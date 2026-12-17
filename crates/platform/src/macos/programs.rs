//! Programs the user can pick: regular (Dock) apps that run, or a chosen `.app`.

use std::collections::BTreeMap;
use std::path::Path;

use objc2_app_kit::{NSApplicationActivationPolicy, NSWorkspace};
use soundstarter_core::model::Program;
use soundstarter_core::ports::PortError;

use crate::app_bundle::program_from_app_bundle;
use crate::text::non_empty;

/// Running regular apps (those with a Dock icon), sorted by name, without SoundStarter.
pub fn running_programs() -> Vec<Program> {
    let own = std::process::id();
    let mut programs = BTreeMap::new();
    for app in &NSWorkspace::sharedWorkspace().runningApplications() {
        let is_own = u32::try_from(app.processIdentifier()).is_ok_and(|pid| pid == own);
        if is_own || app.activationPolicy() != NSApplicationActivationPolicy::Regular {
            continue;
        }
        let Some(bundle_id) = app.bundleIdentifier().map(|id| id.to_string()) else { continue };
        let id = bundle_id.to_lowercase();
        let display_name = app
            .localizedName()
            .and_then(|name| non_empty(&name.to_string()))
            .unwrap_or_else(|| bundle_id.clone());
        programs.entry(id.clone()).or_insert(Program { id, display_name });
    }
    let mut list: Vec<Program> = programs.into_values().collect();
    list.sort_by_key(|program| program.display_name.to_lowercase());
    list
}

/// The program behind an app bundle chosen by the user.
///
/// # Errors
/// When `path` is not a readable app bundle.
pub fn program_from_path(path: &Path) -> Result<Program, PortError> {
    program_from_app_bundle(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_running_apps_without_duplicates() {
        let programs = running_programs();
        let mut ids: Vec<&str> = programs.iter().map(|program| program.id.as_str()).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), programs.len());
        assert!(program_from_path(Path::new("/nope.txt")).is_err());
    }
}
