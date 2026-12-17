//! Mutes playback streams of other programs through the PulseAudio protocol, which
//! PipeWire also speaks.
//!
//! The sound server remembers the mute of a program whose stream ends while muted and
//! applies it to the program's next stream. [`Muter::restore`] reports such streams, so
//! the runtime can unmute the program when it runs again.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use libpulse_binding::callbacks::ListResult;
use libpulse_binding::context::{Context, FlagSet, State};
use libpulse_binding::mainloop::standard::{IterateResult, Mainloop};
use libpulse_binding::operation::{Operation, State as OperationState};
use libpulse_binding::proplist::{Proplist, properties};
use soundstarter_core::ports::{Muter, PortError, Restored};
use soundstarter_core::process::ProgramId;

use crate::procfs::{Stream, has_stream_of, still_present, streams_to_mute, streams_to_unmute};

fn unreachable_server() -> PortError {
    PortError("Der Tondienst (PulseAudio/PipeWire) ist nicht erreichbar.".into())
}

/// A blocking connection to the sound server.
struct Connection {
    // Declared first so the context is dropped before the main loop it runs on.
    context: Context,
    mainloop: Mainloop,
}

impl Connection {
    fn open() -> Result<Self, PortError> {
        let mut proplist = Proplist::new().ok_or_else(unreachable_server)?;
        proplist
            .set_str(properties::APPLICATION_NAME, "SoundStarter")
            .map_err(|()| unreachable_server())?;
        let mut mainloop = Mainloop::new().ok_or_else(unreachable_server)?;
        let mut context = Context::new_with_proplist(&mainloop, "SoundStarter", &proplist)
            .ok_or_else(unreachable_server)?;
        context.connect(None, FlagSet::NOAUTOSPAWN, None).map_err(|_| unreachable_server())?;
        loop {
            iterate(&mut mainloop)?;
            match context.get_state() {
                State::Ready => return Ok(Self { context, mainloop }),
                State::Failed | State::Terminated => return Err(unreachable_server()),
                _ => {}
            }
        }
    }

    fn wait<F: ?Sized>(&mut self, operation: &Operation<F>) -> Result<(), PortError> {
        loop {
            iterate(&mut self.mainloop)?;
            match operation.get_state() {
                OperationState::Done => return Ok(()),
                OperationState::Cancelled => return Err(unreachable_server()),
                OperationState::Running => {}
            }
        }
    }

    fn streams(&mut self) -> Result<Vec<Stream>, PortError> {
        let found = Rc::new(RefCell::new(Vec::new()));
        let sink = Rc::clone(&found);
        let operation = self.context.introspect().get_sink_input_info_list(move |result| {
            if let ListResult::Item(info) = result {
                let pid = info
                    .proplist
                    .get_str(properties::APPLICATION_PROCESS_ID)
                    .and_then(|text| text.parse().ok());
                sink.borrow_mut().push(Stream { index: info.index, pid, muted: info.mute });
            }
        });
        self.wait(&operation)?;
        Ok(found.take())
    }

    /// Returns whether the server accepted; it refuses for a stream that just ended.
    fn set_muted(&mut self, index: u32, muted: bool) -> Result<bool, PortError> {
        let accepted = Rc::new(Cell::new(false));
        let answer = Rc::clone(&accepted);
        let operation = self.context.introspect().set_sink_input_mute(
            index,
            muted,
            Some(Box::new(move |success| answer.set(success))),
        );
        self.wait(&operation)?;
        Ok(accepted.get())
    }
}

impl Drop for Connection {
    fn drop(&mut self) {
        self.context.disconnect();
    }
}

fn iterate(mainloop: &mut Mainloop) -> Result<(), PortError> {
    match mainloop.iterate(true) {
        IterateResult::Success(_) => Ok(()),
        IterateResult::Quit(_) | IterateResult::Err(_) => Err(unreachable_server()),
    }
}

/// Runs `action` on the connection in `slot`, connecting first if needed. Drops the
/// connection when the action fails, so the next call reconnects (the sound server may
/// have restarted).
fn with_connection<T>(
    slot: &mut Option<Connection>,
    action: impl FnOnce(&mut Connection) -> Result<T, PortError>,
) -> Result<T, PortError> {
    let connection = match slot {
        Some(connection) => connection,
        None => slot.insert(Connection::open()?),
    };
    let result = action(connection);
    if result.is_err() {
        *slot = None;
    }
    result
}

/// [`Muter`] for Linux.
pub struct PulseMuter {
    connection: Option<Connection>,
    /// Streams muted since the first [`Muter::mute`] of the current sound.
    muted: Vec<u32>,
}

impl PulseMuter {
    /// Connects to the sound server if one is running.
    pub fn new() -> Self {
        Self { connection: Connection::open().ok(), muted: Vec::new() }
    }
}

impl Default for PulseMuter {
    fn default() -> Self {
        Self::new()
    }
}

impl Muter for PulseMuter {
    fn is_available(&self) -> bool {
        self.connection.is_some()
    }

    /// Streams that are muted already belong to the user (or to an older mute the
    /// runtime lifts later) and are left alone.
    fn mute(&mut self, _program: &ProgramId, pids: &[u32]) -> Result<(), PortError> {
        let muted = &mut self.muted;
        with_connection(&mut self.connection, |connection| {
            for index in streams_to_mute(&connection.streams()?, pids) {
                if connection.set_muted(index, true)? {
                    muted.push(index);
                }
            }
            Ok(())
        })
    }

    fn restore(&mut self) -> Result<Restored, PortError> {
        let indices = std::mem::take(&mut self.muted);
        if indices.is_empty() {
            return Ok(Restored::All);
        }
        with_connection(&mut self.connection, |connection| {
            let present = still_present(&connection.streams()?, &indices);
            let mut all = present.len() == indices.len();
            for index in present {
                all &= connection.set_muted(index, false)?;
            }
            Ok(if all { Restored::All } else { Restored::SomeEnded })
        })
    }

    fn unmute(&mut self, pids: &[u32]) -> Result<bool, PortError> {
        with_connection(&mut self.connection, |connection| {
            let streams = connection.streams()?;
            for index in streams_to_unmute(&streams, pids) {
                connection.set_muted(index, false)?;
            }
            Ok(has_stream_of(&streams, pids))
        })
    }
}

#[cfg(test)]
mod tests {
    use std::process::{Child, Command};
    use std::time::{Duration, Instant};

    use super::*;

    /// Works with or without a running sound server (CI containers usually have none).
    #[test]
    fn behaves_consistently_with_and_without_a_server() {
        let mut muter = PulseMuter::new();
        let program = ProgramId::new("nothing");
        let result = muter.mute(&program, &[u32::MAX]);
        assert_eq!(result.is_ok(), muter.is_available());
        assert_eq!(muter.restore(), Ok(Restored::All));
        let unmuted = muter.unmute(&[u32::MAX]);
        if muter.is_available() {
            assert_eq!(unmuted, Ok(false));
        } else {
            assert_eq!(result, Err(unreachable_server()));
            assert_eq!(unmuted, Err(unreachable_server()));
        }
    }

    fn stream_of(muter: &mut PulseMuter, pid: u32) -> Option<Stream> {
        with_connection(&mut muter.connection, Connection::streams)
            .unwrap()
            .into_iter()
            .find(|stream| stream.pid == Some(pid))
    }

    fn wait_for(mut condition: impl FnMut() -> bool) -> bool {
        let deadline = Instant::now() + Duration::from_secs(5);
        while Instant::now() < deadline {
            if condition() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        false
    }

    /// Plays silence with `paplay`, if a sound server and `paplay` are there.
    fn silent_player(file: &std::path::Path) -> Option<Child> {
        Command::new("paplay").arg(file).spawn().ok()
    }

    /// Runs against a real sound server when one is available (start one with
    /// `pulseaudio --start` to exercise it); otherwise there is nothing to test, unless
    /// `SOUNDSTARTER_REQUIRE_AUDIO` is set.
    #[test]
    fn mutes_restores_and_unmutes_real_streams() {
        let mut muter = PulseMuter::new();
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("silence.wav");
        std::fs::write(&file, crate::test_support::silent_wav(24_000 * 10)).unwrap();
        let Some(mut child) = muter.is_available().then(|| silent_player(&file)).flatten() else {
            let required = std::env::var_os("SOUNDSTARTER_REQUIRE_AUDIO").is_some();
            assert!(!required, "no sound server or no paplay");
            return;
        };
        let pid = child.id();
        let program = ProgramId::new("paplay");
        assert!(wait_for(|| stream_of(&mut muter, pid).is_some()), "paplay opened no stream");

        muter.mute(&program, &[pid]).unwrap();
        muter.mute(&program, &[pid]).unwrap();
        assert_eq!(muter.muted.len(), 1, "already muted streams are not muted twice");
        assert!(stream_of(&mut muter, pid).unwrap().muted);
        assert_eq!(muter.restore(), Ok(Restored::All));
        assert!(!stream_of(&mut muter, pid).unwrap().muted);

        let index = stream_of(&mut muter, pid).unwrap().index;
        with_connection(&mut muter.connection, |c| c.set_muted(index, true)).unwrap();
        muter.mute(&program, &[pid]).unwrap();
        assert!(muter.muted.is_empty(), "a mute that was there before is left alone");
        assert_eq!(muter.unmute(&[pid]), Ok(true));
        assert!(!stream_of(&mut muter, pid).unwrap().muted);

        muter.mute(&program, &[pid]).unwrap();
        child.kill().unwrap();
        child.wait().unwrap();
        assert!(wait_for(|| stream_of(&mut muter, pid).is_none()), "the stream did not end");
        assert_eq!(muter.restore(), Ok(Restored::SomeEnded));
        assert_eq!(muter.unmute(&[pid]), Ok(false));
    }
}
