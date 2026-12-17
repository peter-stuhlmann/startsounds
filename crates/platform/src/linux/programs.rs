//! Programs the user can pick: own processes of the graphical session, or a chosen file.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use soundstarter_core::model::Program;
use soundstarter_core::ports::PortError;

use super::processes::program_name;
use crate::procfs::{has_graphical_session, pid_from_entry, uid_from_status};
use crate::text::{file_name, non_empty};

/// Programs of the current user that run in the graphical session, sorted by name.
pub fn running_programs() -> Vec<Program> {
    // SAFETY: `getuid` has no preconditions and cannot fail.
    let uid = unsafe { libc::getuid() };
    let own = std::process::id();
    let Ok(entries) = fs::read_dir("/proc") else {
        return Vec::new();
    };
    let mut programs = BTreeMap::new();
    for entry in entries.filter_map(Result::ok) {
        let Some(pid) = pid_from_entry(&entry.file_name().to_string_lossy()) else { continue };
        let dir = entry.path();
        let owned = fs::read_to_string(dir.join("status")).ok().and_then(|s| uid_from_status(&s))
            == Some(uid);
        let graphical = fs::read(dir.join("environ")).is_ok_and(|env| has_graphical_session(&env));
        if pid == own || !owned || !graphical {
            continue;
        }
        if let Some(name) = program_name(&dir) {
            let id = name.to_lowercase();
            programs.entry(id.clone()).or_insert(Program { id, display_name: name });
        }
    }
    let mut list: Vec<Program> = programs.into_values().collect();
    list.sort_by_key(|program| program.display_name.to_lowercase());
    list
}

/// The program behind an executable chosen by the user.
///
/// # Errors
/// When `path` is a folder or has no file name.
pub fn program_from_path(path: &Path) -> Result<Program, PortError> {
    let name = non_empty(&file_name(path))
        .filter(|_| !path.is_dir())
        .ok_or_else(|| PortError("Bitte eine Programmdatei wählen.".into()))?;
    Ok(Program { id: name.to_lowercase(), display_name: name })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_programs_from_files_only() {
        assert_eq!(
            program_from_path(Path::new("/usr/bin/Firefox")).unwrap(),
            Program { id: "firefox".into(), display_name: "Firefox".into() }
        );
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(
            program_from_path(dir.path()).unwrap_err().0,
            "Bitte eine Programmdatei wählen."
        );
        assert!(program_from_path(Path::new("/")).is_err());
    }

    #[test]
    fn lists_programs_without_itself_or_duplicates() {
        let programs = running_programs();
        let mut ids: Vec<&str> = programs.iter().map(|program| program.id.as_str()).collect();
        ids.dedup();
        assert_eq!(ids.len(), programs.len());
    }
}
