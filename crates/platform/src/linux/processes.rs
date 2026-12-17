//! Process snapshots from `/proc`. Only processes not seen before are read in detail.

use std::collections::hash_map::Entry;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use soundstarter_core::ports::{PortError, ProcessMonitor};
use soundstarter_core::process::ProcessInfo;

use crate::procfs::{parent_pid_from_stat, pid_from_entry, program_name_from_exe};
use crate::text::non_empty;

/// How many more polls the name of a new process is read again: launchers and wrapper
/// scripts start as one program and then replace themselves with another (`exec`).
const RECHECKS: u8 = 3;

#[derive(Debug)]
struct Known {
    info: ProcessInfo,
    rechecks_left: u8,
}

/// [`ProcessMonitor`] reading `/proc`, caching what it already knows.
#[derive(Debug)]
pub struct ProcMonitor {
    root: PathBuf,
    known: HashMap<u32, Known>,
}

impl ProcMonitor {
    /// Reads the real `/proc`.
    pub fn new() -> Self {
        Self::with_root(PathBuf::from("/proc"))
    }

    fn with_root(root: PathBuf) -> Self {
        Self { root, known: HashMap::new() }
    }
}

impl Default for ProcMonitor {
    fn default() -> Self {
        Self::new()
    }
}

impl ProcessMonitor for ProcMonitor {
    fn snapshot(&mut self) -> Result<Vec<ProcessInfo>, PortError> {
        let pids: HashSet<u32> = fs::read_dir(&self.root)
            .map_err(PortError::from_display)?
            .filter_map(Result::ok)
            .filter_map(|entry| pid_from_entry(&entry.file_name().to_string_lossy()))
            .collect();
        self.known.retain(|pid, _| pids.contains(pid));
        for pid in pids {
            match self.known.entry(pid) {
                Entry::Vacant(slot) => {
                    if let Some(info) = read_process(&self.root.join(pid.to_string()), pid) {
                        slot.insert(Known { info, rechecks_left: RECHECKS });
                    }
                }
                Entry::Occupied(mut slot) => {
                    let known = slot.get_mut();
                    if known.rechecks_left > 0 {
                        known.rechecks_left -= 1;
                        if let Some(name) = program_name(&self.root.join(pid.to_string())) {
                            known.info = ProcessInfo::new(pid, known.info.parent_pid, &name);
                        }
                    }
                }
            }
        }
        Ok(self.known.values().map(|known| known.info.clone()).collect())
    }
}

/// Name and parent of one process, or `None` when it vanished meanwhile.
pub(super) fn read_process(dir: &Path, pid: u32) -> Option<ProcessInfo> {
    let stat = fs::read_to_string(dir.join("stat")).ok()?;
    let name = program_name(dir)?;
    Some(ProcessInfo::new(pid, parent_pid_from_stat(&stat), &name))
}

/// Executable name of the process in `dir`; falls back to `comm` for processes of other
/// users, whose `exe` link cannot be read.
pub(super) fn program_name(dir: &Path) -> Option<String> {
    fs::read_link(dir.join("exe"))
        .ok()
        .and_then(|target| program_name_from_exe(&target))
        .or_else(|| fs::read_to_string(dir.join("comm")).ok().and_then(|comm| non_empty(&comm)))
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::symlink;

    use soundstarter_core::process::ProgramId;

    use super::*;

    fn fake_process(root: &Path, pid: u32, parent: u32, exe: Option<&str>, comm: &str) {
        let dir = root.join(pid.to_string());
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("stat"), format!("{pid} ({comm}) S {parent} 1 1")).unwrap();
        fs::write(dir.join("comm"), format!("{comm}\n")).unwrap();
        if let Some(exe) = exe {
            symlink(exe, dir.join("exe")).unwrap();
        }
    }

    #[test]
    fn reads_new_processes_and_forgets_vanished_ones() {
        let root = tempfile::tempdir().unwrap();
        fake_process(root.path(), 1, 0, Some("/usr/lib/systemd/systemd"), "systemd");
        fake_process(root.path(), 20, 1, None, "gimp-2.10");
        fs::create_dir_all(root.path().join("self")).unwrap();
        fs::create_dir_all(root.path().join("99")).unwrap();
        let mut monitor = ProcMonitor::with_root(root.path().to_path_buf());

        let mut processes = monitor.snapshot().unwrap();
        processes.sort_by_key(|process| process.pid);
        assert_eq!(
            processes,
            vec![ProcessInfo::new(1, None, "systemd"), ProcessInfo::new(20, Some(1), "gimp-2.10")]
        );

        fs::remove_dir_all(root.path().join("20")).unwrap();
        let processes = monitor.snapshot().unwrap();
        assert_eq!(processes.len(), 1);
        assert_eq!(processes[0].program, ProgramId::new("systemd"));
    }

    #[test]
    fn new_processes_that_replace_themselves_are_renamed() {
        let root = tempfile::tempdir().unwrap();
        fake_process(root.path(), 30, 1, Some("/bin/sh"), "sh");
        let exe = root.path().join("30").join("exe");
        let exec = |target: &str| {
            fs::remove_file(&exe).unwrap();
            symlink(target, &exe).unwrap();
        };
        let mut monitor = ProcMonitor::with_root(root.path().to_path_buf());
        let program = |monitor: &mut ProcMonitor| monitor.snapshot().unwrap()[0].program.clone();

        assert_eq!(program(&mut monitor), ProgramId::new("sh"));
        exec("/usr/lib/firefox/firefox");
        assert_eq!(program(&mut monitor), ProgramId::new("firefox"));
        program(&mut monitor);
        fs::remove_file(&exe).unwrap();
        fs::remove_file(root.path().join("30").join("comm")).unwrap();
        assert_eq!(program(&mut monitor), ProgramId::new("firefox"), "unreadable names are kept");
        symlink("/usr/bin/other", &exe).unwrap();
        assert_eq!(
            program(&mut monitor),
            ProgramId::new("firefox"),
            "old processes stay as they are"
        );
    }

    #[test]
    fn missing_proc_is_an_error() {
        let root = tempfile::tempdir().unwrap();
        let mut monitor = ProcMonitor::with_root(root.path().join("missing"));
        assert!(monitor.snapshot().is_err());
    }

    #[test]
    fn sees_itself_in_the_real_proc() {
        let own = std::process::id();
        let processes = ProcMonitor::default().snapshot().unwrap();
        assert!(processes.iter().any(|process| process.pid == own));
    }
}
