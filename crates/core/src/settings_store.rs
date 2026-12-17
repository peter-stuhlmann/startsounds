//! Settings and mute journal as JSON files, written atomically.

use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::model::Settings;
use crate::ports::{MuteJournal, SettingsStore};
use crate::process::ProgramId;
use crate::validation::validate;

/// Result of loading the settings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Loaded {
    pub settings: Settings,
    /// The file did not exist or was replaced by defaults and should be written.
    pub needs_save: bool,
    /// Set when a broken file was replaced by defaults.
    pub warning: Option<LoadWarning>,
}

/// Why the stored settings could not be used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoadWarning {
    pub reason: String,
    /// Where the broken file was moved, if moving worked.
    pub backup: Option<PathBuf>,
}

/// Writes `bytes` to a sibling temporary file, flushes it to disk and renames
/// it over `path`, so a crash leaves either the old or the new content.
///
/// # Errors
/// When the folder cannot be created or the file cannot be written or renamed.
pub fn write_atomically(path: &Path, bytes: &[u8]) -> io::Result<()> {
    // A bare file name has an empty parent, for which `create_dir_all` does nothing.
    fs::create_dir_all(path.parent().unwrap_or(Path::new("")))?;
    let mut temporary = path.as_os_str().to_owned();
    temporary.push(".tmp");
    let mut file = File::create(&temporary)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    drop(file);
    fs::rename(&temporary, path)
}

/// Deletes `path`; a file that is already gone counts as success.
fn remove_if_present(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

fn unix_seconds() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs()
}

/// [`SettingsStore`] backed by one JSON file.
#[derive(Debug, Clone)]
pub struct FileSettingsStore {
    path: PathBuf,
    timestamp: fn() -> u64,
}

impl FileSettingsStore {
    /// Uses the settings file at `path`.
    pub fn new(path: PathBuf) -> Self {
        Self { path, timestamp: unix_seconds }
    }

    fn parse(text: &str) -> Result<Settings, String> {
        let settings: Settings = serde_json::from_str(text).map_err(|error| error.to_string())?;
        validate(&settings).map_err(|error| error.to_string())?;
        Ok(settings)
    }

    fn recover(&self, reason: String) -> Loaded {
        let backup =
            self.path.with_file_name(format!("settings.broken-{}.json", (self.timestamp)()));
        let backup = fs::rename(&self.path, &backup).is_ok().then_some(backup);
        log::warn!("Einstellungen unbrauchbar ({reason}), Sicherung: {backup:?}");
        Loaded {
            settings: Settings::first_run(),
            // Without a backup, saving would destroy the only copy of the
            // user's settings; leave the file alone until they save themselves.
            needs_save: backup.is_some(),
            warning: Some(LoadWarning { reason, backup }),
        }
    }
}

impl SettingsStore for FileSettingsStore {
    fn load(&self) -> Loaded {
        match fs::read_to_string(&self.path) {
            Ok(text) => match Self::parse(&text) {
                Ok(settings) => Loaded { settings, needs_save: false, warning: None },
                Err(reason) => self.recover(reason),
            },
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                Loaded { settings: Settings::first_run(), needs_save: true, warning: None }
            }
            Err(error) => self.recover(error.to_string()),
        }
    }

    fn save(&self, settings: &Settings) -> io::Result<()> {
        let json = serde_json::to_vec_pretty(settings).map_err(io::Error::other)?;
        write_atomically(&self.path, &json)
    }
}

/// [`MuteJournal`] backed by one JSON file that exists only while something
/// is muted or still has to be unmuted.
#[derive(Debug, Clone)]
pub struct FileMuteJournal {
    path: PathBuf,
}

impl FileMuteJournal {
    /// Uses the journal file at `path`.
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }
}

impl MuteJournal for FileMuteJournal {
    fn load(&self) -> BTreeSet<ProgramId> {
        fs::read_to_string(&self.path)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    fn save(&self, programs: &BTreeSet<ProgramId>) -> io::Result<()> {
        if programs.is_empty() {
            return remove_if_present(&self.path);
        }
        let json = serde_json::to_vec(programs).map_err(io::Error::other)?;
        write_atomically(&self.path, &json)
    }
}

#[cfg(test)]
mod tests {
    use tempfile::TempDir;

    use super::*;

    fn store() -> (TempDir, FileSettingsStore, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config").join("settings.json");
        (dir, FileSettingsStore::new(path.clone()), path)
    }

    fn backups(dir: &Path) -> Vec<PathBuf> {
        fs::read_dir(dir)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| {
                path.file_name().unwrap().to_string_lossy().starts_with("settings.broken-")
            })
            .collect()
    }

    #[test]
    fn missing_file_gives_first_run_settings_to_save() {
        let (_dir, store, _path) = store();
        assert_eq!(
            store.load(),
            Loaded { settings: Settings::first_run(), needs_save: true, warning: None }
        );
    }

    #[test]
    fn saved_settings_load_back_unchanged() {
        let (_dir, store, path) = store();
        let mut settings = Settings::first_run();
        settings.quiet_mode = true;
        store.save(&settings).unwrap();
        assert!(!path.with_extension("json.tmp").exists());
        assert_eq!(store.load(), Loaded { settings, needs_save: false, warning: None });
    }

    #[test]
    fn corrupt_file_is_backed_up_and_replaced_by_defaults() {
        let (_dir, store, path) = store();
        write_atomically(&path, b"{ kaputt").unwrap();
        let loaded = store.load();
        assert_eq!(loaded.settings, Settings::first_run());
        assert!(loaded.needs_save);
        let warning = loaded.warning.unwrap();
        assert!(warning.reason.contains("key must be a string"), "{}", warning.reason);
        let backup = warning.backup.unwrap();
        assert_eq!(fs::read_to_string(backup).unwrap(), "{ kaputt");
        assert!(!path.exists());
    }

    #[test]
    fn invalid_settings_are_treated_as_corrupt() {
        let (_dir, store, path) = store();
        let mut settings = Settings::first_run();
        settings.schema_version = 99;
        write_atomically(&path, &serde_json::to_vec(&settings).unwrap()).unwrap();
        let warning = store.load().warning.unwrap();
        assert_eq!(warning.reason, "Diese Version der Einstellungen (99) wird nicht unterstützt.");
        assert_eq!(backups(path.parent().unwrap()).len(), 1);
    }

    #[test]
    fn unreadable_path_is_backed_up_too() {
        let (_dir, store, path) = store();
        fs::create_dir_all(&path).unwrap();
        let loaded = store.load();
        assert!(loaded.warning.unwrap().backup.is_some());
        assert!(!path.exists());
    }

    #[test]
    fn failed_backup_is_reported_without_path() {
        let (_dir, store, path) = store();
        let store = FileSettingsStore { timestamp: || 42, ..store };
        write_atomically(&path, b"broken").unwrap();
        let occupied = path.with_file_name("settings.broken-42.json");
        fs::create_dir(&occupied).unwrap();
        fs::write(occupied.join("keep.txt"), b"x").unwrap();
        let loaded = store.load();
        assert!(!loaded.needs_save, "the only copy must not be overwritten");
        assert_eq!(loaded.warning.map(|warning| warning.backup), Some(None));
        assert_eq!(fs::read(&path).unwrap(), b"broken");
    }

    #[test]
    fn save_fails_when_the_folder_cannot_be_created() {
        let (dir, _store, _path) = store();
        let blocker = dir.path().join("blocker");
        fs::write(&blocker, b"file").unwrap();
        let store = FileSettingsStore::new(blocker.join("settings.json"));
        assert!(store.save(&Settings::first_run()).is_err());
    }

    #[test]
    fn write_atomically_replaces_the_content() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("plain.txt");
        fs::write(&path, b"old").unwrap();
        write_atomically(&path, b"ok").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"ok");
        assert!(!dir.path().join("plain.txt.tmp").exists());
    }

    #[test]
    fn write_atomically_fails_when_the_temporary_file_is_blocked() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("plain.txt");
        fs::create_dir(dir.path().join("plain.txt.tmp")).unwrap();
        assert!(write_atomically(&path, b"ok").is_err());
        assert!(!path.exists());
    }

    #[test]
    fn journal_saves_loads_and_removes_its_record() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("muted.json");
        let journal = FileMuteJournal::new(path.clone());
        assert!(journal.load().is_empty());
        journal.save(&BTreeSet::new()).unwrap();
        assert!(!path.exists());

        let programs: BTreeSet<_> =
            [ProgramId::new("Word.exe"), ProgramId::new("teams.exe")].into();
        journal.save(&programs).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), r#"["teams.exe","word.exe"]"#);
        assert_eq!(journal.load(), programs);

        journal.save(&BTreeSet::new()).unwrap();
        assert!(!path.exists());
    }

    #[test]
    fn journal_ignores_garbage_and_reports_write_failures() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("muted.json");
        fs::write(&path, b"[3, 7]").unwrap();
        let journal = FileMuteJournal::new(path.clone());
        assert!(journal.load().is_empty());

        fs::remove_file(&path).unwrap();
        fs::create_dir(&path).unwrap();
        assert!(journal.save(&BTreeSet::new()).is_err());
        assert!(journal.save(&[ProgramId::new("a")].into()).is_err());
    }
}
