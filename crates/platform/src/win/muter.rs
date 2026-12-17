//! Mutes other programs through their Core Audio sessions (the per-app entries of the
//! Windows volume mixer).
//!
//! Windows remembers the mute of a program whose session ends while muted and applies it
//! to the program's next session. [`Muter::restore`] reports such sessions, so the
//! runtime can unmute the program when it runs again.

use soundstarter_core::ports::{Muter, PortError, Restored};
use soundstarter_core::process::ProgramId;
use windows::Win32::Media::Audio::{
    AudioSessionStateExpired, DEVICE_STATE_ACTIVE, IAudioSessionControl2, IAudioSessionManager2,
    IMMDeviceEnumerator, ISimpleAudioVolume, MMDeviceEnumerator, eRender,
};
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
};
use windows::core::Interface;

/// Keeps COM initialised on the current thread for as long as it lives.
struct ComApartment {
    initialised: bool,
}

impl ComApartment {
    fn enter() -> Self {
        // SAFETY: initialises COM for this thread; balanced by `CoUninitialize` in `drop`.
        let result = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        Self { initialised: result.is_ok() }
    }
}

impl Drop for ComApartment {
    fn drop(&mut self) {
        if self.initialised {
            // SAFETY: balances the successful `CoInitializeEx` of `enter` on the same thread.
            unsafe { CoUninitialize() };
        }
    }
}

/// One audio session: the process it belongs to, its state and its mute switch.
struct Session {
    pid: u32,
    control: IAudioSessionControl2,
    volume: ISimpleAudioVolume,
}

impl Session {
    fn is_muted(&self) -> bool {
        // SAFETY: COM call on a live interface obtained on this thread.
        unsafe { self.volume.GetMute() }.is_ok_and(windows::core::BOOL::as_bool)
    }

    /// The session has no streams left, usually because its process ended.
    fn has_ended(&self) -> bool {
        // SAFETY: COM call on a live interface obtained on this thread.
        unsafe { self.control.GetState() }.is_ok_and(|state| state == AudioSessionStateExpired)
    }

    fn set_muted(&self, muted: bool) -> Result<(), PortError> {
        // SAFETY: COM call on a live interface; a null event context is allowed.
        unsafe { self.volume.SetMute(muted, std::ptr::null()) }.map_err(|error| port_error(&error))
    }
}

/// [`Muter`] for Windows. Must be created and used on the same thread.
pub struct SessionMuter {
    /// Sessions muted since the first [`Muter::mute`] of the current sound.
    muted: Vec<Session>,
    available: bool,
    // Declared last so the COM interfaces above are released before COM is shut down.
    _com: ComApartment,
}

impl SessionMuter {
    /// Initialises COM on the calling thread and checks that Core Audio is reachable.
    pub fn new() -> Self {
        let com = ComApartment::enter();
        let available = device_enumerator().is_ok();
        Self { muted: Vec::new(), available, _com: com }
    }
}

impl Default for SessionMuter {
    fn default() -> Self {
        Self::new()
    }
}

fn device_enumerator() -> windows::core::Result<IMMDeviceEnumerator> {
    // SAFETY: standard COM activation of the system device enumerator.
    unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }
}

/// The live audio sessions of `pids` on all active output devices. Devices or sessions
/// that cannot be queried are skipped.
fn sessions_of(pids: &[u32]) -> Result<Vec<Session>, PortError> {
    if pids.is_empty() {
        return Ok(Vec::new());
    }
    let error = |error: windows::core::Error| port_error(&error);
    let enumerator = device_enumerator().map_err(error)?;
    // SAFETY: COM calls on live interfaces; every returned interface is reference counted.
    unsafe {
        let devices = enumerator.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE).map_err(error)?;
        let mut found = Vec::new();
        for index in 0..devices.GetCount().map_err(error)? {
            let Ok(device) = devices.Item(index) else { continue };
            let Ok(manager) = device.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) else {
                continue;
            };
            let Ok(list) = manager.GetSessionEnumerator() else { continue };
            for position in 0..list.GetCount().map_err(error)? {
                let Ok(control) = list.GetSession(position) else { continue };
                let Ok(control) = control.cast::<IAudioSessionControl2>() else { continue };
                let Ok(pid) = control.GetProcessId() else { continue };
                if !pids.contains(&pid) {
                    continue;
                }
                let Ok(volume) = control.cast::<ISimpleAudioVolume>() else { continue };
                let session = Session { pid, control, volume };
                if !session.has_ended() {
                    found.push(session);
                }
            }
        }
        Ok(found)
    }
}

fn port_error(error: &windows::core::Error) -> PortError {
    PortError(format!("Windows-Audio meldet einen Fehler ({error})."))
}

impl Muter for SessionMuter {
    fn is_available(&self) -> bool {
        self.available
    }

    /// Sessions that are muted already belong to the user (or to an older mute the
    /// runtime lifts later) and are left alone.
    fn mute(&mut self, _program: &ProgramId, pids: &[u32]) -> Result<(), PortError> {
        for session in sessions_of(pids)? {
            if !session.is_muted() {
                session.set_muted(true)?;
                self.muted.push(session);
            }
        }
        Ok(())
    }

    fn restore(&mut self) -> Result<Restored, PortError> {
        let mut restored = Restored::All;
        let mut first_error = None;
        for session in self.muted.drain(..) {
            if session.has_ended() {
                log::info!("Tonkanal von Prozess {} endete stummgeschaltet", session.pid);
                restored = Restored::SomeEnded;
            } else if let Err(error) = session.set_muted(false) {
                first_error.get_or_insert(error);
            }
        }
        first_error.map_or(Ok(restored), Err)
    }

    fn unmute(&mut self, pids: &[u32]) -> Result<bool, PortError> {
        let sessions = sessions_of(pids)?;
        for session in sessions.iter().filter(|session| session.is_muted()) {
            session.set_muted(false)?;
        }
        Ok(!sessions.is_empty())
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use soundstarter_core::ports::Player;

    use super::*;
    use crate::audio::RodioPlayer;

    fn own() -> [u32; 1] {
        [std::process::id()]
    }

    fn own_session() -> Session {
        sessions_of(&own()).unwrap().into_iter().next().unwrap()
    }

    /// Opens an audio session in this test process (playing silence) and runs every
    /// scenario on it in order, as all tests of a process share that session. Skips on
    /// machines without audio output.
    #[test]
    fn mutes_restores_and_unmutes_its_own_session() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("silence.wav");
        std::fs::write(&file, crate::test_support::silent_wav(24_000)).unwrap();
        let mut player = RodioPlayer::new();
        if player.play(1, &file, 0.0).is_err() {
            return;
        }
        std::thread::sleep(Duration::from_millis(200));
        let mut muter = SessionMuter::new();
        assert!(muter.is_available());
        let program = ProgramId::new("test.exe");

        muter.mute(&program, &own()).unwrap();
        assert!(own_session().is_muted());
        muter.mute(&program, &own()).unwrap();
        assert_eq!(muter.muted.len(), 1, "already muted sessions are not muted twice");
        assert_eq!(muter.restore(), Ok(Restored::All));
        assert!(!own_session().is_muted());

        own_session().set_muted(true).unwrap();
        muter.mute(&program, &own()).unwrap();
        assert!(muter.muted.is_empty(), "a mute that was there before is left alone");
        assert_eq!(muter.restore(), Ok(Restored::All));
        assert!(own_session().is_muted());

        assert_eq!(muter.unmute(&own()), Ok(true));
        assert!(!own_session().is_muted());
        assert_eq!(muter.unmute(&own()), Ok(true), "unmuting twice is fine");
        assert_eq!(muter.unmute(&[]), Ok(false));
        assert_eq!(muter.unmute(&[u32::MAX]), Ok(false));
        player.stop(1);
    }
}
