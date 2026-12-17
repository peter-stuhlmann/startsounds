//! Gain over time for one playback: end fade for the playback limit and quick stop fades.

use std::time::Duration;

/// Fade length when a sound is stopped or replaced.
pub const STOP_FADE: Duration = Duration::from_millis(150);

/// Longest fade at the end of a limited playback.
pub const MAX_END_FADE: Duration = Duration::from_secs(2);

/// Interval between gain updates while fading.
pub const FADE_STEP: Duration = Duration::from_millis(50);

/// Maps a volume in percent to an amplitude factor that sounds evenly spaced.
pub fn perceptual_amplitude(volume_percent: u8) -> f32 {
    let linear = f32::from(volume_percent.min(100)) / 100.0;
    linear * linear
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Fade {
    start: Duration,
    length: Duration,
    from: f32,
}

impl Fade {
    fn end(self) -> Duration {
        self.start + self.length
    }

    fn gain(self, now: Duration) -> f32 {
        if now <= self.start {
            return self.from;
        }
        let progress =
            (now.saturating_sub(self.start).as_secs_f32() / self.length.as_secs_f32()).min(1.0);
        let remaining = 1.0 - progress;
        self.from * remaining * remaining
    }
}

/// Timing of one playback. All times are offsets from a common clock origin.
#[derive(Debug, Clone, PartialEq)]
pub struct Timeline {
    end_fade: Option<Fade>,
    stop_fade: Option<Fade>,
}

impl Timeline {
    /// A playback starting at `started`; `max_seconds == 0` means unlimited.
    pub fn new(started: Duration, max_seconds: u16) -> Self {
        let end_fade = (max_seconds > 0).then(|| {
            let limit = Duration::from_secs(u64::from(max_seconds));
            let length = MAX_END_FADE.min(limit / 2);
            Fade { start: (started + limit).saturating_sub(length), length, from: 1.0 }
        });
        Self { end_fade, stop_fade: None }
    }

    fn active_fade(&self) -> Option<Fade> {
        self.stop_fade.or(self.end_fade)
    }

    /// Gain factor (0–1) at `now`.
    pub fn gain(&self, now: Duration) -> f32 {
        self.active_fade().map_or(1.0, |fade| fade.gain(now))
    }

    /// Starts a quick fade-out at `now`, unless the playback ends sooner anyway.
    pub fn request_stop(&mut self, now: Duration) {
        let stop = Fade { start: now, length: STOP_FADE, from: self.gain(now) };
        let ends_sooner =
            self.active_fade().is_some_and(|fade| fade.start <= now && fade.end() <= stop.end());
        if !ends_sooner {
            self.stop_fade = Some(stop);
        }
    }

    /// Whether the gain is changing at `now`.
    pub fn is_fading(&self, now: Duration) -> bool {
        self.active_fade().is_some_and(|fade| fade.start <= now && now < fade.end())
    }

    /// Whether the playback has faded out completely.
    pub fn is_over(&self, now: Duration) -> bool {
        self.active_fade().is_some_and(|fade| now >= fade.end())
    }

    /// When the gain changes next, if ever.
    pub fn next_change(&self, now: Duration) -> Option<Duration> {
        self.active_fade().map(|fade| {
            if now < fade.start { fade.start } else { (now + FADE_STEP).min(fade.end()) }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn ms(millis: u64) -> Duration {
        Duration::from_millis(millis)
    }

    fn assert_close(actual: f32, expected: f32) {
        assert!((actual - expected).abs() < 1e-4, "{actual} != {expected}");
    }

    #[test]
    fn perceptual_amplitude_is_quadratic_and_clamped() {
        assert_close(perceptual_amplitude(0), 0.0);
        assert_close(perceptual_amplitude(50), 0.25);
        assert_close(perceptual_amplitude(100), 1.0);
        assert_close(perceptual_amplitude(200), 1.0);
    }

    #[test]
    fn unlimited_playback_never_fades() {
        let timeline = Timeline::new(ms(1000), 0);
        assert_close(timeline.gain(ms(999_999)), 1.0);
        assert!(!timeline.is_fading(ms(5000)));
        assert!(!timeline.is_over(ms(999_999)));
        assert_eq!(timeline.next_change(ms(5000)), None);
    }

    #[test]
    fn limited_playback_fades_during_the_last_two_seconds() {
        let timeline = Timeline::new(ms(1000), 15);
        assert_close(timeline.gain(ms(13_999)), 1.0);
        assert_eq!(timeline.next_change(ms(2000)), Some(ms(14_000)));
        assert!(!timeline.is_fading(ms(13_999)));
        assert!(timeline.is_fading(ms(14_000)));
        assert_close(timeline.gain(ms(15_000)), 0.25);
        assert_eq!(timeline.next_change(ms(15_000)), Some(ms(15_050)));
        assert_eq!(timeline.next_change(ms(15_990)), Some(ms(16_000)));
        assert!(!timeline.is_over(ms(15_999)));
        assert!(timeline.is_over(ms(16_000)));
        assert_close(timeline.gain(ms(17_000)), 0.0);
        assert!(!timeline.is_fading(ms(16_000)));
    }

    #[test]
    fn short_limits_fade_over_half_the_duration() {
        let timeline = Timeline::new(ms(0), 1);
        assert!(timeline.is_fading(ms(500)));
        assert_close(timeline.gain(ms(750)), 0.25);
        assert!(timeline.is_over(ms(1000)));
    }

    #[test]
    fn stop_fades_quickly_from_the_current_gain() {
        let mut timeline = Timeline::new(ms(0), 0);
        timeline.request_stop(ms(1000));
        assert_close(timeline.gain(ms(1000)), 1.0);
        assert!(timeline.is_fading(ms(1000)));
        assert_close(timeline.gain(ms(1075)), 0.25);
        assert!(timeline.is_over(ms(1150)));
    }

    #[test]
    fn stop_during_end_fade_starts_from_the_faded_gain() {
        let mut timeline = Timeline::new(ms(0), 10);
        timeline.request_stop(ms(8000) + ms(1000));
        assert_close(timeline.gain(ms(9000)), 0.25);
        assert_close(timeline.gain(ms(9075)), 0.0625);
        assert!(timeline.is_over(ms(9150)));
    }

    #[test]
    fn stop_is_ignored_when_the_end_fade_finishes_sooner() {
        let mut timeline = Timeline::new(ms(0), 10);
        let before = timeline.clone();
        timeline.request_stop(ms(9900));
        assert_eq!(timeline, before);
    }

    #[test]
    fn stop_before_the_end_fade_replaces_it() {
        let mut timeline = Timeline::new(ms(0), 10);
        timeline.request_stop(ms(1000));
        assert!(timeline.is_over(ms(1150)));
        assert_eq!(timeline.next_change(ms(500)), Some(ms(1000)));
    }
}
