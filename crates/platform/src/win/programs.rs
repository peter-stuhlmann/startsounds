//! Programs the user can pick: processes with a visible main window, or a chosen `.exe`.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::c_void;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use soundstarter_core::model::Program;
use soundstarter_core::ports::PortError;
use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::Storage::FileSystem::{
    GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW,
};
use windows::Win32::System::Threading::PROCESS_QUERY_LIMITED_INFORMATION;
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GW_OWNER, GetWindow, GetWindowTextLengthW, GetWindowThreadProcessId,
    IsWindowVisible,
};
use windows::core::{BOOL, PCWSTR};

use super::processes::{image_path as image_path_of, open_process};
use crate::text::{file_name, file_stem, from_wide_nul, has_extension, non_empty};

/// Programs that currently show a window, sorted by name, without SoundStarter itself.
pub fn running_programs() -> Vec<Program> {
    let own = std::process::id();
    let mut programs = BTreeMap::new();
    for pid in window_owner_pids().into_iter().filter(|&pid| pid != own) {
        if let Some(path) = image_path(pid) {
            let program = program_from_exe(&path);
            programs.entry(program.id.clone()).or_insert(program);
        }
    }
    let mut list: Vec<Program> = programs.into_values().collect();
    list.sort_by_key(|program| program.display_name.to_lowercase());
    list
}

/// The program behind an `.exe` file chosen by the user.
///
/// # Errors
/// When `path` is not an `.exe` file.
pub fn program_from_path(path: &Path) -> Result<Program, PortError> {
    if !has_extension(path, "exe") {
        return Err(PortError("Bitte eine Programmdatei (.exe) wählen.".into()));
    }
    Ok(program_from_exe(path))
}

fn program_from_exe(path: &Path) -> Program {
    let display_name = file_description(path).unwrap_or_else(|| file_stem(path));
    Program { id: file_name(path).to_lowercase(), display_name }
}

/// Process ids owning a visible, unowned, titled top-level window.
fn window_owner_pids() -> BTreeSet<u32> {
    let mut pids = BTreeSet::new();
    // SAFETY: the callback only runs during this call and receives a pointer to `pids`,
    // which outlives it.
    let result = unsafe { EnumWindows(Some(collect_window_owner), LPARAM(&raw mut pids as isize)) };
    if let Err(error) = result {
        log::warn!("Fenster konnten nicht aufgezählt werden: {error}");
    }
    pids
}

unsafe extern "system" fn collect_window_owner(window: HWND, pids: LPARAM) -> BOOL {
    // SAFETY: `pids` is the `BTreeSet` passed by `window_owner_pids`, alive for the whole
    // enumeration; the window functions accept any window handle.
    unsafe {
        let pids = &mut *(pids.0 as *mut BTreeSet<u32>);
        let is_main_window = IsWindowVisible(window).as_bool()
            && GetWindow(window, GW_OWNER).is_err()
            && GetWindowTextLengthW(window) > 0;
        if is_main_window {
            let mut pid = 0;
            GetWindowThreadProcessId(window, Some(&raw mut pid));
            pids.insert(pid);
        }
    }
    BOOL::from(true)
}

/// Full path of the executable of `pid`, if the process can be queried.
fn image_path(pid: u32) -> Option<PathBuf> {
    image_path_of(&open_process(pid, PROCESS_QUERY_LIMITED_INFORMATION)?)
}

/// Version resource key of the file description for a language/code page pair.
fn description_key(language: u16, code_page: u16) -> Vec<u16> {
    format!("\\StringFileInfo\\{language:04x}{code_page:04x}\\FileDescription\0")
        .encode_utf16()
        .collect()
}

/// The "file description" from the version resource, e.g. "Microsoft Word".
fn file_description(path: &Path) -> Option<String> {
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    let file = PCWSTR(wide.as_ptr());
    // SAFETY: `file` is NUL-terminated; the data buffer has the size the API asked for,
    // and pointers returned by `VerQueryValueW` point into that buffer with the given length.
    unsafe {
        let size = GetFileVersionInfoSizeW(file, None);
        if size == 0 {
            return None;
        }
        // The buffer only guarantees byte alignment, so every value is read unaligned.
        let mut data = vec![0u8; usize::try_from(size).ok()?];
        GetFileVersionInfoW(file, None, size, data.as_mut_ptr().cast()).ok()?;
        let block = data.as_ptr().cast::<c_void>();

        let mut pointer: *mut c_void = std::ptr::null_mut();
        let mut length = 0u32;
        let translation: Vec<u16> = "\\VarFileInfo\\Translation\0".encode_utf16().collect();
        let (language, code_page) = if VerQueryValueW(
            block,
            PCWSTR(translation.as_ptr()),
            &raw mut pointer,
            &raw mut length,
        )
        .as_bool()
            && length >= 4
        {
            let pair = pointer.cast::<u16>();
            (pair.read_unaligned(), pair.add(1).read_unaligned())
        } else {
            (0x0409, 0x04b0)
        };

        let key = description_key(language, code_page);
        if !VerQueryValueW(block, PCWSTR(key.as_ptr()), &raw mut pointer, &raw mut length).as_bool()
        {
            return None;
        }
        let start = pointer.cast::<u16>();
        let text: Vec<u16> =
            (0..usize::try_from(length).ok()?).map(|i| start.add(i).read_unaligned()).collect();
        non_empty(&from_wide_nul(&text))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn system_exe(name: &str) -> PathBuf {
        let root = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
        PathBuf::from(root).join("System32").join(name)
    }

    #[test]
    fn builds_the_description_key() {
        assert_eq!(
            String::from_utf16(&description_key(0x0407, 0x04b0)).unwrap(),
            "\\StringFileInfo\\040704b0\\FileDescription\0"
        );
    }

    #[test]
    fn reads_the_file_description_of_system_programs() {
        let program = program_from_path(&system_exe("notepad.exe")).unwrap();
        assert_eq!(program.id, "notepad.exe");
        assert!(!program.display_name.is_empty());
        assert_ne!(program.display_name, "notepad", "description should come from the resource");
    }

    #[test]
    fn falls_back_to_the_file_name_without_version_info() {
        let dir = tempfile::tempdir().unwrap();
        let fake = dir.path().join("Tool.EXE");
        std::fs::write(&fake, b"MZ").unwrap();
        assert_eq!(
            program_from_path(&fake).unwrap(),
            Program { id: "tool.exe".into(), display_name: "Tool".into() }
        );
    }

    #[test]
    fn rejects_files_that_are_not_programs() {
        let error = program_from_path(Path::new("C:/Musik/song.mp3")).unwrap_err();
        assert_eq!(error.0, "Bitte eine Programmdatei (.exe) wählen.");
    }

    #[test]
    fn lists_windowed_programs_without_itself_or_duplicates() {
        let programs = running_programs();
        let ids: BTreeSet<&str> = programs.iter().map(|program| program.id.as_str()).collect();
        assert_eq!(ids.len(), programs.len());
        let own = file_name(&std::env::current_exe().unwrap()).to_lowercase();
        assert!(!ids.contains(own.as_str()));
        assert!(image_path(u32::MAX).is_none());
    }
}
