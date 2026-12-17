//! The process list via `EnumProcesses`: one cheap call per poll (about 0.1 ms with 700
//! processes, against 30 ms for a Toolhelp snapshot), details only for new processes.

use std::collections::hash_map::Entry;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use soundstarter_core::ports::{PortError, ProcessMonitor};
use soundstarter_core::process::ProcessInfo;
use windows::Wdk::System::Threading::{NtQueryInformationProcess, ProcessBasicInformation};
use windows::Win32::Foundation::WAIT_OBJECT_0;
use windows::Win32::System::ProcessStatus::K32EnumProcesses;
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_ACCESS_RIGHTS, PROCESS_BASIC_INFORMATION, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, QueryFullProcessImageNameW,
    WaitForSingleObject,
};
use windows::core::PWSTR;

use super::handle::OwnedHandle;
use crate::text::{file_name, from_wide_nul};

const INITIAL_CAPACITY: usize = 1024;

/// How many more polls a process that could not be inspected is tried again: it may have
/// been caught while still starting.
const RETRIES: u8 = 3;

/// [`ProcessMonitor`] that lists process ids on every call and reads name and parent only
/// for processes it has not seen before.
///
/// It keeps a handle to every tracked process: Windows cannot give the id of a process to
/// a new one while a handle is open, so a reused id is never mistaken for the old program,
/// and waiting on the handle tells when the process has ended.
#[derive(Default)]
pub struct ProcessListMonitor {
    known: HashMap<u32, Known>,
    ids: Vec<u32>,
}

enum Known {
    Running {
        info: ProcessInfo,
        handle: OwnedHandle,
    },
    /// A system process that cannot be opened, or one that has already ended but is still
    /// held by someone else. Tried again on the next polls, then skipped until its id
    /// disappears.
    Skipped {
        retries_left: u8,
    },
}

impl ProcessMonitor for ProcessListMonitor {
    fn snapshot(&mut self) -> Result<Vec<ProcessInfo>, PortError> {
        let ids = process_ids(&mut self.ids)?;
        let listed: HashSet<u32> = ids.iter().copied().collect();
        self.known.retain(|pid, known| match known {
            Known::Running { handle, .. } => !has_exited(handle),
            Known::Skipped { .. } => listed.contains(pid),
        });
        for &pid in ids {
            match self.known.entry(pid) {
                Entry::Vacant(slot) => {
                    slot.insert(inspect(pid, RETRIES));
                }
                Entry::Occupied(mut slot) => {
                    if let Known::Skipped { retries_left } = *slot.get()
                        && retries_left > 0
                    {
                        slot.insert(inspect(pid, retries_left - 1));
                    }
                }
            }
        }
        Ok(self
            .known
            .values()
            .filter_map(|known| match known {
                Known::Running { info, .. } => Some(info.clone()),
                Known::Skipped { .. } => None,
            })
            .collect())
    }
}

/// Ids of all running processes. `buffer` is reused and grows until the list fits.
fn process_ids(buffer: &mut Vec<u32>) -> Result<&[u32], PortError> {
    if buffer.is_empty() {
        buffer.resize(INITIAL_CAPACITY, 0);
    }
    loop {
        let capacity = u32::try_from(size_of_val(buffer.as_slice())).unwrap_or(u32::MAX);
        let mut needed = 0;
        // SAFETY: the pointer and the byte length describe `buffer`.
        unsafe { K32EnumProcesses(buffer.as_mut_ptr(), capacity, &raw mut needed) }
            .ok()
            .map_err(PortError::from_display)?;
        if needed < capacity {
            let count = usize::try_from(needed).unwrap_or(usize::MAX) / size_of::<u32>();
            return Ok(&buffer[..count]);
        }
        buffer.resize(buffer.len() * 2, 0);
    }
}

/// Reads name and parent of a process; on failure it is skipped with `retries_left`.
fn inspect(pid: u32, retries_left: u8) -> Known {
    let running = || {
        let handle = open_process(pid, PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE)?;
        if has_exited(&handle) {
            return None;
        }
        let path = image_path(&handle)?;
        let info = ProcessInfo::new(pid, parent_pid(&handle), &file_name(&path));
        Some(Known::Running { info, handle })
    };
    running().unwrap_or(Known::Skipped { retries_left })
}

/// Opens a process, or `None` for system and protected processes.
pub(super) fn open_process(pid: u32, access: PROCESS_ACCESS_RIGHTS) -> Option<OwnedHandle> {
    // SAFETY: plain Win32 call; on success the new handle is owned by nobody else.
    unsafe { OpenProcess(access, false, pid).ok().map(|handle| OwnedHandle::from_raw(handle)) }
}

fn has_exited(process: &OwnedHandle) -> bool {
    // SAFETY: the handle is valid and was opened with SYNCHRONIZE access.
    unsafe { WaitForSingleObject(process.raw(), 0) == WAIT_OBJECT_0 }
}

/// Full path of the executable of an open process.
pub(super) fn image_path(process: &OwnedHandle) -> Option<PathBuf> {
    let mut buffer = vec![0u16; 1024];
    let mut length = u32::try_from(buffer.len()).ok()?;
    // SAFETY: the handle is valid and `length` is the size of `buffer` in characters.
    unsafe {
        QueryFullProcessImageNameW(
            process.raw(),
            PROCESS_NAME_WIN32,
            PWSTR(buffer.as_mut_ptr()),
            &raw mut length,
        )
    }
    .ok()?;
    Some(PathBuf::from(from_wide_nul(&buffer)))
}

fn parent_pid(process: &OwnedHandle) -> Option<u32> {
    let mut info = PROCESS_BASIC_INFORMATION::default();
    let size = u32::try_from(size_of::<PROCESS_BASIC_INFORMATION>()).ok()?;
    // SAFETY: `info` is a PROCESS_BASIC_INFORMATION of the size passed, and the handle has
    // query access.
    unsafe {
        NtQueryInformationProcess(
            process.raw(),
            ProcessBasicInformation,
            (&raw mut info).cast(),
            size,
            std::ptr::null_mut(),
        )
    }
    .ok()
    .ok()?;
    u32::try_from(info.InheritedFromUniqueProcessId).ok().filter(|&parent| parent != 0)
}

#[cfg(test)]
mod tests {
    use std::process::{Child, Command};

    use soundstarter_core::process::ProgramId;

    use super::*;

    fn spawn_waiting_child() -> Child {
        Command::new("cmd").args(["/C", "ping -n 5 127.0.0.1 >NUL"]).spawn().unwrap()
    }

    #[test]
    fn sees_itself_and_a_freshly_started_child() {
        let own = std::process::id();
        let mut monitor = ProcessListMonitor::default();
        let mut child = spawn_waiting_child();
        let processes = monitor.snapshot().unwrap();
        child.kill().ok();
        child.wait().ok();
        let me = processes.iter().find(|process| process.pid == own).unwrap();
        assert!(crate::text::has_extension(std::path::Path::new(me.program.as_str()), "exe"));
        let spawned = processes.iter().find(|process| process.pid == child.id()).unwrap();
        assert_eq!(spawned.program, ProgramId::new("cmd.exe"));
        assert_eq!(spawned.parent_pid, Some(own));
    }

    #[test]
    fn notices_when_a_process_ends() {
        let mut monitor = ProcessListMonitor::default();
        let mut child = spawn_waiting_child();
        assert!(monitor.snapshot().unwrap().iter().any(|process| process.pid == child.id()));
        child.kill().unwrap();
        child.wait().unwrap();
        assert!(!monitor.snapshot().unwrap().iter().any(|process| process.pid == child.id()));
    }

    #[test]
    fn leaves_out_processes_it_cannot_open_after_a_few_tries() {
        let mut monitor = ProcessListMonitor::default();
        let retries_of_kernel = |monitor: &ProcessListMonitor| match monitor.known.get(&4) {
            Some(Known::Skipped { retries_left }) => *retries_left,
            _ => panic!("the kernel (4) is never accessible"),
        };
        let processes = monitor.snapshot().unwrap();
        // The idle process (0) and the kernel (4) are never accessible.
        assert!(!processes.iter().any(|process| process.pid == 0 || process.pid == 4));
        assert_eq!(retries_of_kernel(&monitor), RETRIES);
        for left in (0..RETRIES).rev() {
            monitor.snapshot().unwrap();
            assert_eq!(retries_of_kernel(&monitor), left);
        }
        monitor.snapshot().unwrap();
        assert_eq!(retries_of_kernel(&monitor), 0);
    }

    #[test]
    fn the_id_buffer_grows_until_all_processes_fit() {
        let mut buffer = vec![0; 1];
        let count = process_ids(&mut buffer).unwrap().len();
        assert!(count > 1);
        assert!(buffer.len() > count);
    }
}
