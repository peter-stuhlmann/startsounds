//! Pure parsers for Linux `/proc` files and PulseAudio stream lists. They live outside the
//! Linux module so they are tested on every system.

use std::path::Path;

use crate::text::{file_name, non_empty};

/// Process id from a `/proc` directory entry name.
pub fn pid_from_entry(name: &str) -> Option<u32> {
    name.parse().ok()
}

/// Parent process id from `/proc/<pid>/stat` (`pid (comm) state ppid …`). The command
/// name may contain spaces and parentheses, so parsing starts after the last `)`.
pub fn parent_pid_from_stat(stat: &str) -> Option<u32> {
    let rest = &stat[stat.rfind(')')? + 1..];
    rest.split_whitespace().nth(1)?.parse().ok().filter(|&parent| parent != 0)
}

/// Program name from the target of `/proc/<pid>/exe`.
pub fn program_name_from_exe(target: &Path) -> Option<String> {
    let name = file_name(target);
    non_empty(name.strip_suffix(" (deleted)").unwrap_or(&name))
}

/// Real user id from `/proc/<pid>/status`.
pub fn uid_from_status(status: &str) -> Option<u32> {
    status
        .lines()
        .find_map(|line| line.strip_prefix("Uid:"))?
        .split_whitespace()
        .next()?
        .parse()
        .ok()
}

/// Whether a NUL-separated environment block belongs to a graphical session.
pub fn has_graphical_session(environment: &[u8]) -> bool {
    environment
        .split(|&byte| byte == 0)
        .any(|entry| entry.starts_with(b"DISPLAY=") || entry.starts_with(b"WAYLAND_DISPLAY="))
}

/// A playback stream of the sound server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stream {
    pub index: u32,
    pub pid: Option<u32>,
    pub muted: bool,
}

/// Unmuted streams that belong to `pids`.
pub fn streams_to_mute(streams: &[Stream], pids: &[u32]) -> Vec<u32> {
    select(streams, pids, false)
}

/// Muted streams that belong to `pids`.
pub fn streams_to_unmute(streams: &[Stream], pids: &[u32]) -> Vec<u32> {
    select(streams, pids, true)
}

/// Whether any stream belongs to `pids`.
pub fn has_stream_of(streams: &[Stream], pids: &[u32]) -> bool {
    streams.iter().any(|stream| belongs_to(stream, pids))
}

/// The `indices` that still name a stream; the others have ended.
pub fn still_present(streams: &[Stream], indices: &[u32]) -> Vec<u32> {
    indices.iter().copied().filter(|&index| streams.iter().any(|s| s.index == index)).collect()
}

fn belongs_to(stream: &Stream, pids: &[u32]) -> bool {
    stream.pid.is_some_and(|pid| pids.contains(&pid))
}

fn select(streams: &[Stream], pids: &[u32], muted: bool) -> Vec<u32> {
    streams
        .iter()
        .filter(|stream| stream.muted == muted && belongs_to(stream, pids))
        .map(|stream| stream.index)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_pids_from_entries() {
        assert_eq!(pid_from_entry("4242"), Some(4242));
        assert_eq!(pid_from_entry("self"), None);
    }

    #[test]
    fn parses_parent_pids_even_with_odd_command_names() {
        assert_eq!(parent_pid_from_stat("123 (bash) S 99 123 123 0"), Some(99));
        assert_eq!(parent_pid_from_stat("7 (Web Content (x)) R 1 7"), Some(1));
        assert_eq!(parent_pid_from_stat("1 (systemd) S 0 1 1"), None);
        assert_eq!(parent_pid_from_stat("garbage"), None);
        assert_eq!(parent_pid_from_stat("5 (x) S"), None);
    }

    #[test]
    fn strips_deleted_marker_from_exe_targets() {
        assert_eq!(program_name_from_exe(Path::new("/usr/bin/firefox")), Some("firefox".into()));
        assert_eq!(
            program_name_from_exe(Path::new("/opt/app/gimp (deleted)")),
            Some("gimp".into())
        );
        assert_eq!(program_name_from_exe(Path::new("/")), None);
    }

    #[test]
    fn reads_the_real_uid() {
        assert_eq!(uid_from_status("Name:\tbash\nUid:\t1000\t1000\t1000\t1000\n"), Some(1000));
        assert_eq!(uid_from_status("Name:\tbash\n"), None);
    }

    #[test]
    fn detects_graphical_sessions() {
        assert!(has_graphical_session(b"HOME=/home/a\0DISPLAY=:0\0"));
        assert!(has_graphical_session(b"WAYLAND_DISPLAY=wayland-0\0"));
        assert!(!has_graphical_session(b"HOME=/root\0XDISPLAY=1\0"));
    }

    #[test]
    fn selects_streams_by_pid_and_state() {
        let streams = [
            Stream { index: 1, pid: Some(10), muted: false },
            Stream { index: 2, pid: Some(10), muted: true },
            Stream { index: 3, pid: Some(11), muted: false },
            Stream { index: 4, pid: None, muted: false },
        ];
        assert_eq!(streams_to_mute(&streams, &[10]), vec![1]);
        assert_eq!(streams_to_unmute(&streams, &[10, 11]), vec![2]);
        assert!(streams_to_mute(&streams, &[]).is_empty());
        assert!(has_stream_of(&streams, &[11]));
        assert!(!has_stream_of(&streams, &[12]));
        assert_eq!(still_present(&streams, &[4, 9, 1]), vec![4, 1]);
    }
}
