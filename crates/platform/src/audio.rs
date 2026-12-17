//! Audio playback with rodio. The output device is only open while something plays.

use std::collections::HashMap;
use std::fs::File;
use std::path::Path;
use std::time::{Duration, Instant};

use rodio::{Decoder, DeviceSinkBuilder, MixerDeviceSink};
use soundstarter_core::engine::PlaybackId;
use soundstarter_core::ports::{Player, PortError};

/// How long a playback may stand still before its output device counts as gone.
const STALL_LIMIT: Duration = Duration::from_secs(3);

/// Notices an output device that stopped taking audio, such as unplugged headphones: the
/// playback position then freezes and the playback would never end (nor its mute).
#[derive(Debug, Clone, Copy)]
struct Watchdog {
    position: Duration,
    moved_at: Instant,
}

impl Watchdog {
    fn new(now: Instant) -> Self {
        Self { position: Duration::ZERO, moved_at: now }
    }

    /// Records the playback position; returns whether it stood still for [`STALL_LIMIT`].
    fn is_stalled(&mut self, position: Duration, now: Instant) -> bool {
        if position != self.position {
            self.position = position;
            self.moved_at = now;
        }
        now.saturating_duration_since(self.moved_at) >= STALL_LIMIT
    }
}

struct Active {
    player: rodio::Player,
    amplitude: f32,
    watchdog: Watchdog,
}

/// [`Player`] backed by the system's default output device.
#[derive(Default)]
pub struct RodioPlayer {
    device: Option<MixerDeviceSink>,
    playbacks: HashMap<PlaybackId, Active>,
}

impl RodioPlayer {
    /// A player that has not opened the output device yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// Whether the output device is currently open.
    pub fn is_device_open(&self) -> bool {
        self.device.is_some()
    }

    fn device(&mut self) -> Result<&MixerDeviceSink, PortError> {
        if self.device.is_none() {
            let mut device = DeviceSinkBuilder::open_default_sink()
                .map_err(|error| PortError(format!("Kein Audiogerät verfügbar ({error})")))?;
            device.log_on_drop(false);
            self.device = Some(device);
        }
        self.device.as_ref().ok_or_else(|| PortError("Kein Audiogerät verfügbar".into()))
    }

    fn release_device_if_idle(&mut self) {
        if self.playbacks.is_empty() {
            self.device = None;
        }
    }
}

impl Player for RodioPlayer {
    fn play(&mut self, id: PlaybackId, file: &Path, amplitude: f32) -> Result<(), PortError> {
        let reader = File::open(file).map_err(PortError::from_display)?;
        let source = Decoder::try_from(reader)
            .map_err(|error| PortError(format!("Format wird nicht unterstützt ({error})")))?;
        let player = rodio::Player::connect_new(self.device()?.mixer());
        player.set_volume(amplitude);
        player.append(source);
        let watchdog = Watchdog::new(Instant::now());
        self.playbacks.insert(id, Active { player, amplitude, watchdog });
        Ok(())
    }

    fn set_gain(&mut self, id: PlaybackId, gain: f32) {
        if let Some(active) = self.playbacks.get(&id) {
            active.player.set_volume(active.amplitude * gain);
        }
    }

    fn stop(&mut self, id: PlaybackId) {
        if let Some(active) = self.playbacks.remove(&id) {
            active.player.stop();
        }
        self.release_device_if_idle();
    }

    fn take_finished(&mut self) -> Vec<PlaybackId> {
        let now = Instant::now();
        let stalled = self.playbacks.values_mut().any(|active| {
            !active.player.empty() && active.watchdog.is_stalled(active.player.get_pos(), now)
        });
        if stalled {
            // Every playback shares the dead device; the next one opens the new default.
            log::warn!("Das Audiogerät nimmt keinen Ton mehr an; Wiedergabe beendet");
            let all = self.playbacks.drain().map(|(id, _)| id).collect();
            self.device = None;
            return all;
        }
        let finished: Vec<PlaybackId> = self
            .playbacks
            .iter()
            .filter(|(_, active)| active.player.empty())
            .map(|(id, _)| *id)
            .collect();
        for id in &finished {
            self.playbacks.remove(id);
        }
        if !finished.is_empty() {
            self.release_device_if_idle();
        }
        finished
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn watchdog_notices_a_position_that_stands_still() {
        let start = Instant::now();
        let at = |millis| start + Duration::from_millis(millis);
        let mut watchdog = Watchdog::new(start);
        assert!(!watchdog.is_stalled(Duration::ZERO, at(2_000)));
        assert!(!watchdog.is_stalled(Duration::from_millis(10), at(2_500)));
        assert!(!watchdog.is_stalled(Duration::from_millis(10), at(5_499)));
        assert!(watchdog.is_stalled(Duration::from_millis(10), at(5_500)));
        assert!(!watchdog.is_stalled(Duration::from_millis(20), at(5_600)), "moving again");
        assert!(!watchdog.is_stalled(Duration::from_millis(20), start), "clock went back");
    }

    #[test]
    fn missing_and_undecodable_files_fail_without_opening_the_device() {
        let dir = tempfile::tempdir().unwrap();
        let mut player = RodioPlayer::new();
        let missing = player.play(1, &dir.path().join("missing.wav"), 1.0).unwrap_err();
        assert!(!missing.0.is_empty());
        let garbage = dir.path().join("garbage.mp3");
        std::fs::write(&garbage, b"definitely not audio").unwrap();
        let undecodable = player.play(2, &garbage, 1.0).unwrap_err();
        assert!(undecodable.0.starts_with("Format wird nicht unterstützt"), "{undecodable}");
        assert!(!player.is_device_open());
        assert!(player.take_finished().is_empty());
    }

    #[test]
    fn unknown_ids_are_ignored() {
        let mut player = RodioPlayer::new();
        player.set_gain(7, 0.5);
        player.stop(7);
        assert!(!player.is_device_open());
    }

    /// Plays silence on the real output device. Machines without audio output (CI)
    /// take the error path instead.
    #[test]
    fn plays_fades_and_releases_the_device() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("silence.wav");
        std::fs::write(&file, crate::test_support::silent_wav(800)).unwrap();
        let mut player = RodioPlayer::new();
        if let Err(error) = player.play(1, &file, 0.0) {
            assert!(error.0.starts_with("Kein Audiogerät"), "{error}");
            return;
        }
        assert!(player.is_device_open());
        player.play(2, &file, 0.0).unwrap();
        player.set_gain(1, 0.5);
        player.stop(2);
        assert!(player.is_device_open(), "playback 1 still needs the device");
        let deadline = Instant::now() + Duration::from_secs(5);
        let mut finished = Vec::new();
        while finished.is_empty() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(20));
            finished = player.take_finished();
        }
        assert_eq!(finished, vec![1]);
        assert!(!player.is_device_open());
    }
}
