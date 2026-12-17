//! Boundaries to the outside world. Real implementations live in `soundstarter-platform`
//! and `src-tauri`; tests use fakes.

use std::collections::BTreeSet;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::engine::PlaybackId;
use crate::model::{Settings, SoundSource};
use crate::notice::Notice;
use crate::process::{ProcessInfo, ProgramId};
use crate::settings_store::Loaded;

/// Failure reported by an operating system adapter.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct PortError(pub String);

impl PortError {
    /// Wraps any displayable error.
    pub fn from_display(error: impl std::fmt::Display) -> Self {
        Self(error.to_string())
    }
}

/// Monotonic time since an arbitrary origin.
pub trait Clock {
    fn now(&self) -> Duration;
}

/// [`Clock`] backed by [`Instant`].
#[derive(Debug, Clone, Copy)]
pub struct MonotonicClock {
    origin: Instant,
}

impl MonotonicClock {
    /// A clock whose origin is now.
    pub fn new() -> Self {
        Self { origin: Instant::now() }
    }
}

impl Default for MonotonicClock {
    fn default() -> Self {
        Self::new()
    }
}

impl Clock for MonotonicClock {
    fn now(&self) -> Duration {
        self.origin.elapsed()
    }
}

/// Lists running processes.
pub trait ProcessMonitor {
    /// All processes currently running.
    ///
    /// # Errors
    /// When the operating system refuses the query.
    fn snapshot(&mut self) -> Result<Vec<ProcessInfo>, PortError>;
}

/// Plays audio files; several playbacks may overlap briefly while one fades out.
pub trait Player {
    /// Starts playing `file` at `amplitude` (0–1).
    ///
    /// # Errors
    /// When the file cannot be read or decoded, or there is no audio output.
    fn play(&mut self, id: PlaybackId, file: &Path, amplitude: f32) -> Result<(), PortError>;
    /// Multiplies the playback's amplitude by `gain` (0–1).
    fn set_gain(&mut self, id: PlaybackId, gain: f32);
    /// Stops the playback at once.
    fn stop(&mut self, id: PlaybackId);
    /// Playbacks that reached their natural end since the last call.
    fn take_finished(&mut self) -> Vec<PlaybackId>;
}

/// How a [`Muter::restore`] went.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Restored {
    /// Everything this muter muted is audible again.
    All,
    /// A muted stream ended before it could be unmuted. Windows and PulseAudio remember the
    /// mute per program, so the program may start muted next time.
    SomeEnded,
}

/// Mutes the audio of other programs.
pub trait Muter {
    /// Whether muting works on this system.
    fn is_available(&self) -> bool;
    /// Mutes the audio streams of `pids` (and, where the platform needs it, streams of
    /// `program`). Called repeatedly while a sound plays; must be idempotent and pick up
    /// new streams. Streams that are muted already are left alone.
    ///
    /// # Errors
    /// When the audio system refuses.
    fn mute(&mut self, program: &ProgramId, pids: &[u32]) -> Result<(), PortError>;
    /// Unmutes everything muted since the last restore.
    ///
    /// # Errors
    /// When the audio system refuses.
    fn restore(&mut self) -> Result<Restored, PortError>;
    /// Unmutes every stream of `pids`, for a program whose mute may have outlived its
    /// process or a crash. Returns whether that is done: `false` while `pids` have no
    /// stream yet, as a mute the system remembers only shows on the next one.
    ///
    /// # Errors
    /// When the audio system refuses.
    fn unmute(&mut self, pids: &[u32]) -> Result<bool, PortError>;
}

/// Muter for systems without per-program muting.
#[derive(Debug, Default, Clone, Copy)]
pub struct NullMuter;

impl Muter for NullMuter {
    fn is_available(&self) -> bool {
        false
    }

    fn mute(&mut self, _program: &ProgramId, _pids: &[u32]) -> Result<(), PortError> {
        Ok(())
    }

    fn restore(&mut self) -> Result<Restored, PortError> {
        Ok(Restored::All)
    }

    fn unmute(&mut self, _pids: &[u32]) -> Result<bool, PortError> {
        Ok(true)
    }
}

/// Finds the file behind a [`SoundSource`].
pub trait SoundResolver {
    fn resolve(&self, source: &SoundSource) -> PathBuf;
}

/// Reads and writes the settings document.
pub trait SettingsStore {
    /// Loads the settings, falling back to defaults when needed.
    fn load(&self) -> Loaded;
    /// Saves atomically.
    ///
    /// # Errors
    /// When the file cannot be written.
    fn save(&self, settings: &Settings) -> io::Result<()>;
}

/// Programs SoundStarter may have left muted: the one muted right now, and those whose
/// mute outlived a process or a crash. Kept on disk so audio never stays muted for good.
pub trait MuteJournal {
    /// The programs of the previous run, or none.
    fn load(&self) -> BTreeSet<ProgramId>;
    /// Replaces the stored programs; an empty set removes the journal.
    ///
    /// # Errors
    /// When the journal cannot be written.
    fn save(&self, programs: &BTreeSet<ProgramId>) -> io::Result<()>;
}

/// Shows messages to the user (system notifications).
pub trait Notifier {
    fn notify(&self, notice: &Notice);
}

/// Learns about state changes (tray menu, settings window).
pub trait Observer {
    fn settings_changed(&self, settings: &Settings);
    fn playback_changed(&self, playing: bool);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn null_muter_does_nothing() {
        let mut muter = NullMuter;
        assert!(!muter.is_available());
        assert_eq!(muter.mute(&ProgramId::new("a"), &[1]), Ok(()));
        assert_eq!(muter.restore(), Ok(Restored::All));
        assert_eq!(muter.unmute(&[1]), Ok(true));
    }

    #[test]
    fn port_error_displays_its_message() {
        let error = PortError::from_display(io::Error::other("kaputt"));
        assert_eq!(error.to_string(), "kaputt");
    }

    #[test]
    fn monotonic_clock_moves_forward() {
        let clock = MonotonicClock::default();
        let first = clock.now();
        std::thread::sleep(Duration::from_millis(2));
        assert!(clock.now() > first);
    }
}
