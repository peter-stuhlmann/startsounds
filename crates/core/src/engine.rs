//! The decision maker: a pure state machine that turns inputs into effects.

use std::time::Duration;

use crate::model::{Settings, SoundSource, SoundSpec};
use crate::process::{ProcessInfo, ProgramId, ProgramTracker, ProgramTransition};
use crate::timeline::{Timeline, perceptual_amplitude};

/// Identifies one playback.
pub type PlaybackId = u64;

/// How often a running playback is checked (natural end, newly opened audio streams).
pub const PLAYBACK_CHECK: Duration = Duration::from_millis(250);

/// Why a sound plays.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    /// Triggered by a program starting or exiting.
    Rule,
    /// Started from the settings window.
    Test,
}

/// Something that happened.
#[derive(Debug, Clone, PartialEq)]
pub enum Input {
    /// Full list of running processes.
    Snapshot(Vec<ProcessInfo>),
    /// Time passed.
    Tick,
    /// The player finished a playback on its own.
    PlaybackEnded(PlaybackId),
    /// The user asked for something.
    Command(Command),
}

/// User requests from the tray menu, hotkeys, command line or settings window.
#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    StopSound,
    SetQuietMode(bool),
    ToggleQuietMode,
    SetActiveProfile(String),
    /// Must be validated before it is sent.
    ReplaceSettings(Settings),
    TestSound(SoundSpec),
}

/// Something the runtime has to carry out.
#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    Play {
        id: PlaybackId,
        source: SoundSource,
        amplitude: f32,
        origin: Origin,
    },
    SetGain {
        id: PlaybackId,
        gain: f32,
    },
    Stop {
        id: PlaybackId,
    },
    /// Mute these processes; repeated while the sound plays to catch new audio streams.
    Mute {
        program: ProgramId,
        pids: Vec<u32>,
    },
    RestoreMute,
    PersistSettings,
    SettingsChanged,
    PlaybackChanged {
        playing: bool,
    },
}

#[derive(Debug)]
struct Playback {
    id: PlaybackId,
    origin: Origin,
    timeline: Timeline,
    mute: Option<ProgramId>,
    /// When the mute is refreshed next.
    next_check: Duration,
}

/// Holds settings, running programs and playbacks, and decides what to do.
#[derive(Debug)]
pub struct Engine {
    settings: Settings,
    can_mute: bool,
    tracker: ProgramTracker,
    current: Option<Playback>,
    fading: Vec<Playback>,
    last_id: PlaybackId,
}

impl Engine {
    /// `can_mute` tells whether the platform can mute other programs.
    pub fn new(settings: Settings, can_mute: bool) -> Self {
        Self {
            settings,
            can_mute,
            tracker: ProgramTracker::new(),
            current: None,
            fading: Vec::new(),
            last_id: 0,
        }
    }

    /// The settings in effect.
    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// Whether a sound is playing (fading leftovers do not count).
    pub fn is_playing(&self) -> bool {
        self.current.is_some()
    }

    /// Running processes of `program`, including the processes they started.
    pub fn process_tree(&self, program: &ProgramId) -> Vec<u32> {
        self.tracker.process_tree(program)
    }

    /// Processes one input at time `now` and returns the effects to carry out, in order.
    pub fn handle(&mut self, input: Input, now: Duration) -> Vec<Effect> {
        match input {
            Input::Snapshot(snapshot) => self.on_snapshot(snapshot, now),
            Input::Tick => self.on_tick(now),
            Input::PlaybackEnded(id) => self.on_playback_ended(id),
            Input::Command(command) => self.on_command(command, now),
        }
    }

    /// When the engine needs the next [`Input::Tick`], if at all.
    pub fn next_wakeup(&self, now: Duration) -> Option<Duration> {
        let fades =
            self.fading.iter().chain(&self.current).filter_map(|p| p.timeline.next_change(now));
        let check = self.current.as_ref().map(|playback| playback.next_check);
        fades.chain(check).min()
    }

    /// Stops everything immediately, e.g. when the app quits.
    pub fn shutdown(&mut self) -> Vec<Effect> {
        let restore = self.current.as_ref().is_some_and(|playback| playback.mute.is_some());
        let mut effects: Vec<Effect> = self
            .current
            .take()
            .into_iter()
            .chain(self.fading.drain(..))
            .map(|playback| Effect::Stop { id: playback.id })
            .collect();
        if restore {
            effects.push(Effect::RestoreMute);
        }
        effects
    }

    fn on_snapshot(&mut self, snapshot: Vec<ProcessInfo>, now: Duration) -> Vec<Effect> {
        let transitions = self.tracker.update(snapshot);
        let chosen = transitions.iter().rev().find_map(|transition| self.sound_for(transition));
        chosen.map(|(sound, mute)| self.start(sound, Origin::Rule, mute, now)).unwrap_or_default()
    }

    fn sound_for(&self, transition: &ProgramTransition) -> Option<(SoundSpec, Option<ProgramId>)> {
        if self.settings.quiet_mode {
            return None;
        }
        let (program, started) = match transition {
            ProgramTransition::Started(program) => (program, true),
            ProgramTransition::Exited(program) => (program, false),
        };
        let rule = self
            .settings
            .active_profile()?
            .rules
            .iter()
            .find(|rule| ProgramId::new(&rule.program.id) == *program)?;
        if started {
            let mute = (rule.mute_while_playing && self.can_mute).then(|| program.clone());
            rule.on_start.clone().map(|sound| (sound, mute))
        } else {
            rule.on_exit.clone().map(|sound| (sound, None))
        }
    }

    fn start(
        &mut self,
        sound: SoundSpec,
        origin: Origin,
        mute: Option<ProgramId>,
        now: Duration,
    ) -> Vec<Effect> {
        let was_playing = self.is_playing();
        let mut effects = self.fade_out_current(now);
        self.last_id += 1;
        let id = self.last_id;
        if let Some(program) = &mute {
            effects.push(Effect::Mute {
                program: program.clone(),
                pids: self.tracker.process_tree(program),
            });
        }
        effects.push(Effect::Play {
            id,
            source: sound.source,
            amplitude: perceptual_amplitude(sound.volume_percent),
            origin,
        });
        self.current = Some(Playback {
            id,
            origin,
            timeline: Timeline::new(now, sound.max_seconds),
            mute,
            next_check: now + PLAYBACK_CHECK,
        });
        if !was_playing {
            effects.push(Effect::PlaybackChanged { playing: true });
        }
        effects
    }

    /// Moves the current playback to the fading list and releases its mute.
    fn fade_out_current(&mut self, now: Duration) -> Vec<Effect> {
        let Some(mut playback) = self.current.take() else {
            return Vec::new();
        };
        playback.timeline.request_stop(now);
        let effects =
            if playback.mute.take().is_some() { vec![Effect::RestoreMute] } else { Vec::new() };
        self.fading.push(playback);
        effects
    }

    fn stop_current(&mut self, now: Duration) -> Vec<Effect> {
        if !self.is_playing() {
            return Vec::new();
        }
        let mut effects = self.fade_out_current(now);
        effects.push(Effect::PlaybackChanged { playing: false });
        effects
    }

    /// What ends with a sound that has finished playing.
    fn finished(playback: &Playback) -> Vec<Effect> {
        let mut effects = Vec::new();
        if playback.mute.is_some() {
            effects.push(Effect::RestoreMute);
        }
        effects.push(Effect::PlaybackChanged { playing: false });
        effects
    }

    fn on_tick(&mut self, now: Duration) -> Vec<Effect> {
        let mut effects = self.tick_fading(now);
        let Some(playback) = self.current.as_mut() else {
            return effects;
        };
        if playback.timeline.is_over(now) {
            effects.push(Effect::Stop { id: playback.id });
            effects.extend(Self::finished(playback));
            self.current = None;
            return effects;
        }
        if playback.timeline.is_fading(now) {
            effects.push(Effect::SetGain { id: playback.id, gain: playback.timeline.gain(now) });
        }
        if now >= playback.next_check {
            playback.next_check = now + PLAYBACK_CHECK;
            if let Some(program) = &playback.mute {
                effects.push(Effect::Mute {
                    program: program.clone(),
                    pids: self.tracker.process_tree(program),
                });
            }
        }
        effects
    }

    /// Updates the gain of replaced sounds and stops those that have faded out.
    fn tick_fading(&mut self, now: Duration) -> Vec<Effect> {
        let (over, fading): (Vec<_>, Vec<_>) =
            self.fading.drain(..).partition(|playback| playback.timeline.is_over(now));
        let stops = over.iter().map(|playback| Effect::Stop { id: playback.id });
        let gains = fading
            .iter()
            .map(|playback| Effect::SetGain { id: playback.id, gain: playback.timeline.gain(now) });
        let effects = stops.chain(gains).collect();
        self.fading = fading;
        effects
    }

    fn on_playback_ended(&mut self, id: PlaybackId) -> Vec<Effect> {
        if let Some(playback) = self.current.take_if(|playback| playback.id == id) {
            return Self::finished(&playback);
        }
        self.fading.retain(|playback| playback.id != id);
        Vec::new()
    }

    fn on_command(&mut self, command: Command, now: Duration) -> Vec<Effect> {
        match command {
            Command::StopSound => self.stop_current(now),
            Command::SetQuietMode(quiet) => self.set_quiet_mode(quiet, now),
            Command::ToggleQuietMode => self.set_quiet_mode(!self.settings.quiet_mode, now),
            Command::SetActiveProfile(id) => self.set_active_profile(id),
            Command::ReplaceSettings(settings) => self.replace_settings(settings, now),
            Command::TestSound(sound) => self.start(sound, Origin::Test, None, now),
        }
    }

    fn set_quiet_mode(&mut self, quiet: bool, now: Duration) -> Vec<Effect> {
        let mut settings = self.settings.clone();
        settings.quiet_mode = quiet;
        self.replace_settings(settings, now)
    }

    fn set_active_profile(&mut self, id: String) -> Vec<Effect> {
        if id == self.settings.active_profile_id || self.settings.profile(&id).is_none() {
            return Vec::new();
        }
        self.settings.active_profile_id = id;
        vec![Effect::PersistSettings, Effect::SettingsChanged]
    }

    fn replace_settings(&mut self, settings: Settings, now: Duration) -> Vec<Effect> {
        if settings == self.settings {
            return Vec::new();
        }
        let quiet_turned_on = settings.quiet_mode && !self.settings.quiet_mode;
        self.settings = settings;
        let mut effects = vec![Effect::PersistSettings, Effect::SettingsChanged];
        let rule_sound_playing =
            self.current.as_ref().is_some_and(|playback| playback.origin == Origin::Rule);
        if quiet_turned_on && rule_sound_playing {
            effects.extend(self.stop_current(now));
        }
        effects
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::model::{BuiltinSound, Program, Rule};

    const fn ms(millis: u64) -> Duration {
        Duration::from_millis(millis)
    }

    fn sound(id: BuiltinSound, max_seconds: u16) -> SoundSpec {
        SoundSpec { source: SoundSource::Builtin { id }, volume_percent: 100, max_seconds }
    }

    fn rule(
        program: &str,
        on_start: Option<SoundSpec>,
        on_exit: Option<SoundSpec>,
        mute: bool,
    ) -> Rule {
        Rule {
            id: format!("rule-{program}"),
            program: Program { id: program.to_uppercase(), display_name: program.into() },
            on_start,
            on_exit,
            mute_while_playing: mute,
        }
    }

    fn settings() -> Settings {
        let mut settings = Settings::first_run();
        settings.profiles[0].rules = vec![
            rule(
                "teams.exe",
                Some(sound(BuiltinSound::Fanfare, 0)),
                Some(sound(BuiltinSound::Powerdown, 0)),
                true,
            ),
            rule("word.exe", Some(sound(BuiltinSound::Ding, 10)), None, false),
            rule("paint.exe", None, None, false),
        ];
        settings.profiles[1].rules =
            vec![rule("word.exe", Some(sound(BuiltinSound::Boing, 0)), None, false)];
        settings
    }

    fn engine(can_mute: bool) -> Engine {
        let mut engine = Engine::new(settings(), can_mute);
        assert!(engine.handle(Input::Snapshot(base()), ms(0)).is_empty());
        engine
    }

    fn base() -> Vec<ProcessInfo> {
        vec![ProcessInfo::new(1, None, "explorer.exe")]
    }

    fn with(programs: &[(u32, Option<u32>, &str)]) -> Vec<ProcessInfo> {
        let mut snapshot = base();
        snapshot.extend(
            programs.iter().map(|(pid, parent, name)| ProcessInfo::new(*pid, *parent, name)),
        );
        snapshot
    }

    fn play(id: PlaybackId, sound: BuiltinSound, origin: Origin) -> Effect {
        Effect::Play { id, source: SoundSource::Builtin { id: sound }, amplitude: 1.0, origin }
    }

    fn command(engine: &mut Engine, command: Command, now: Duration) -> Vec<Effect> {
        engine.handle(Input::Command(command), now)
    }

    #[test]
    fn start_sound_plays_and_mutes_the_program_tree() {
        let mut engine = engine(true);
        let effects = engine.handle(
            Input::Snapshot(with(&[(10, Some(1), "Teams.exe"), (11, Some(10), "webview.exe")])),
            ms(1000),
        );
        assert_eq!(
            effects,
            vec![
                Effect::Mute { program: ProgramId::new("teams.exe"), pids: vec![10, 11] },
                play(1, BuiltinSound::Fanfare, Origin::Rule),
                Effect::PlaybackChanged { playing: true },
            ]
        );
        assert!(engine.is_playing());
        assert_eq!(engine.process_tree(&ProgramId::new("teams.exe")), vec![10, 11]);
        assert!(engine.process_tree(&ProgramId::new("word.exe")).is_empty());
    }

    #[test]
    fn does_not_mute_without_platform_support() {
        let mut engine = engine(false);
        let effects = engine.handle(Input::Snapshot(with(&[(10, Some(1), "teams.exe")])), ms(1000));
        assert_eq!(
            effects,
            vec![
                play(1, BuiltinSound::Fanfare, Origin::Rule),
                Effect::PlaybackChanged { playing: true }
            ]
        );
    }

    #[test]
    fn exit_sound_plays_without_mute() {
        let mut engine = engine(true);
        engine.handle(Input::Snapshot(with(&[(10, None, "teams.exe")])), ms(1000));
        engine.handle(Input::PlaybackEnded(1), ms(2000));
        let effects = engine.handle(Input::Snapshot(base()), ms(3000));
        assert_eq!(
            effects,
            vec![
                play(2, BuiltinSound::Powerdown, Origin::Rule),
                Effect::PlaybackChanged { playing: true }
            ]
        );
    }

    #[test]
    fn programs_without_rules_or_sounds_stay_silent() {
        let mut engine = engine(true);
        assert!(
            engine.handle(Input::Snapshot(with(&[(10, None, "paint.exe")])), ms(1000)).is_empty()
        );
        assert!(
            engine.handle(Input::Snapshot(with(&[(11, None, "word.exe")])), ms(2000)).len() > 1
        );
        assert!(engine.handle(Input::Snapshot(base()), ms(3000)).is_empty());
        assert!(
            engine.handle(Input::Snapshot(with(&[(12, None, "notes.exe")])), ms(4000)).is_empty()
        );
    }

    #[test]
    fn last_trigger_in_a_snapshot_wins() {
        let mut engine = engine(true);
        let effects = engine.handle(
            Input::Snapshot(with(&[(10, None, "teams.exe"), (11, None, "word.exe")])),
            ms(1000),
        );
        assert_eq!(
            effects,
            vec![
                play(1, BuiltinSound::Ding, Origin::Rule),
                Effect::PlaybackChanged { playing: true }
            ]
        );
    }

    #[test]
    fn active_profile_decides_the_sound() {
        let mut engine = engine(true);
        assert_eq!(
            command(&mut engine, Command::SetActiveProfile("feierabend".into()), ms(500)),
            vec![Effect::PersistSettings, Effect::SettingsChanged]
        );
        let effects = engine.handle(Input::Snapshot(with(&[(11, None, "word.exe")])), ms(1000));
        assert_eq!(effects[0], play(1, BuiltinSound::Boing, Origin::Rule));
        assert_eq!(engine.settings().active_profile_id, "feierabend");
    }

    #[test]
    fn unknown_or_unchanged_profile_is_ignored() {
        let mut engine = engine(true);
        assert!(command(&mut engine, Command::SetActiveProfile("nope".into()), ms(0)).is_empty());
        assert!(command(&mut engine, Command::SetActiveProfile("buero".into()), ms(0)).is_empty());
    }

    #[test]
    fn missing_active_profile_means_silence() {
        let mut settings = settings();
        settings.active_profile_id = "gone".into();
        let mut engine = Engine::new(settings, true);
        engine.handle(Input::Snapshot(base()), ms(0));
        assert!(
            engine.handle(Input::Snapshot(with(&[(10, None, "teams.exe")])), ms(1000)).is_empty()
        );
    }

    #[test]
    fn quiet_mode_suppresses_rule_sounds_and_stops_the_current_one() {
        let mut engine = engine(true);
        engine.handle(Input::Snapshot(with(&[(10, None, "teams.exe")])), ms(1000));
        assert_eq!(
            command(&mut engine, Command::ToggleQuietMode, ms(2000)),
            vec![
                Effect::PersistSettings,
                Effect::SettingsChanged,
                Effect::RestoreMute,
                Effect::PlaybackChanged { playing: false },
            ]
        );
        assert!(engine.settings().quiet_mode);
        assert!(
            engine
                .handle(
                    Input::Snapshot(with(&[(10, None, "teams.exe"), (11, None, "word.exe")])),
                    ms(3000)
                )
                .is_empty()
        );
        assert!(command(&mut engine, Command::SetQuietMode(true), ms(4000)).is_empty());
        assert_eq!(
            command(&mut engine, Command::SetQuietMode(false), ms(5000)),
            vec![Effect::PersistSettings, Effect::SettingsChanged]
        );
    }

    #[test]
    fn quiet_mode_keeps_a_test_sound_playing() {
        let mut engine = engine(true);
        command(&mut engine, Command::TestSound(sound(BuiltinSound::Tada, 0)), ms(1000));
        assert_eq!(
            command(&mut engine, Command::SetQuietMode(true), ms(1100)),
            vec![Effect::PersistSettings, Effect::SettingsChanged]
        );
        assert!(engine.is_playing());
    }

    #[test]
    fn quiet_mode_without_playback_only_saves() {
        let mut engine = engine(true);
        assert_eq!(
            command(&mut engine, Command::SetQuietMode(true), ms(1000)),
            vec![Effect::PersistSettings, Effect::SettingsChanged]
        );
    }

    #[test]
    fn test_sound_plays_even_in_quiet_mode_and_replaces_the_current_one() {
        let mut engine = engine(true);
        command(&mut engine, Command::SetQuietMode(true), ms(0));
        let first =
            command(&mut engine, Command::TestSound(sound(BuiltinSound::Tada, 0)), ms(1000));
        assert_eq!(
            first,
            vec![
                play(1, BuiltinSound::Tada, Origin::Test),
                Effect::PlaybackChanged { playing: true }
            ]
        );
        let second =
            command(&mut engine, Command::TestSound(sound(BuiltinSound::Ding, 0)), ms(1100));
        assert_eq!(second, vec![play(2, BuiltinSound::Ding, Origin::Test)]);
    }

    #[test]
    fn replaced_sound_fades_out_and_releases_its_mute() {
        let mut engine = engine(true);
        engine.handle(Input::Snapshot(with(&[(10, None, "teams.exe")])), ms(1000));
        let effects = engine.handle(
            Input::Snapshot(with(&[(10, None, "teams.exe"), (11, None, "word.exe")])),
            ms(2000),
        );
        assert_eq!(effects, vec![Effect::RestoreMute, play(2, BuiltinSound::Ding, Origin::Rule)]);
        assert_eq!(engine.next_wakeup(ms(2000)), Some(ms(2050)));
        let tick = engine.handle(Input::Tick, ms(2075));
        assert_eq!(tick.len(), 1);
        assert!(matches!(tick[0], Effect::SetGain { id: 1, gain } if (gain - 0.25).abs() < 1e-4));
        assert_eq!(engine.handle(Input::Tick, ms(2150)), vec![Effect::Stop { id: 1 }]);
        assert_eq!(engine.next_wakeup(ms(2150)), Some(ms(2250)));
    }

    #[test]
    fn ticks_refresh_the_mute_while_the_start_sound_plays() {
        let mut engine = engine(true);
        engine.handle(Input::Snapshot(with(&[(10, None, "teams.exe")])), ms(1000));
        engine.handle(
            Input::Snapshot(with(&[(10, None, "teams.exe"), (12, Some(10), "helper.exe")])),
            ms(2000),
        );
        assert_eq!(
            engine.handle(Input::Tick, ms(2250)),
            vec![Effect::Mute { program: ProgramId::new("teams.exe"), pids: vec![10, 12] }]
        );
    }

    #[test]
    fn limited_sound_fades_and_stops_by_itself() {
        let mut engine = engine(true);
        engine.handle(Input::Snapshot(with(&[(11, None, "word.exe")])), ms(1000));
        assert_eq!(engine.next_wakeup(ms(1000)), Some(ms(1250)));
        assert!(engine.handle(Input::Tick, ms(5000)).is_empty());
        let fading = engine.handle(Input::Tick, ms(10_000));
        assert!(
            matches!(fading[..], [Effect::SetGain { id: 1, gain }] if (gain - 0.25).abs() < 1e-4)
        );
        assert_eq!(engine.next_wakeup(ms(10_000)), Some(ms(10_050)));
        assert_eq!(
            engine.handle(Input::Tick, ms(11_000)),
            vec![Effect::Stop { id: 1 }, Effect::PlaybackChanged { playing: false }]
        );
        assert!(!engine.is_playing());
        assert_eq!(engine.next_wakeup(ms(11_000)), None);
    }

    #[test]
    fn natural_end_restores_mute_and_reports_idle() {
        let mut engine = engine(true);
        engine.handle(Input::Snapshot(with(&[(10, None, "teams.exe")])), ms(1000));
        assert_eq!(
            engine.handle(Input::PlaybackEnded(1), ms(3000)),
            vec![Effect::RestoreMute, Effect::PlaybackChanged { playing: false }]
        );
        assert!(engine.handle(Input::PlaybackEnded(1), ms(3100)).is_empty());
    }

    #[test]
    fn natural_end_of_a_fading_sound_just_forgets_it() {
        let mut engine = engine(true);
        command(&mut engine, Command::TestSound(sound(BuiltinSound::Tada, 0)), ms(1000));
        command(&mut engine, Command::StopSound, ms(1100));
        assert!(engine.handle(Input::PlaybackEnded(1), ms(1150)).is_empty());
        assert_eq!(engine.next_wakeup(ms(1150)), None);
    }

    #[test]
    fn stop_fades_the_current_sound_and_reports_idle_at_once() {
        let mut engine = engine(true);
        assert!(command(&mut engine, Command::StopSound, ms(0)).is_empty());
        command(&mut engine, Command::TestSound(sound(BuiltinSound::Tada, 0)), ms(1000));
        assert_eq!(
            command(&mut engine, Command::StopSound, ms(1100)),
            vec![Effect::PlaybackChanged { playing: false }]
        );
        assert!(!engine.is_playing());
        assert_eq!(engine.handle(Input::Tick, ms(1250)), vec![Effect::Stop { id: 1 }]);
    }

    #[test]
    fn replacing_settings_saves_and_announces_changes() {
        let mut engine = engine(true);
        assert!(command(&mut engine, Command::ReplaceSettings(settings()), ms(0)).is_empty());
        let mut changed = settings();
        changed.profiles[0].name = "Arbeit".into();
        assert_eq!(
            command(&mut engine, Command::ReplaceSettings(changed.clone()), ms(0)),
            vec![Effect::PersistSettings, Effect::SettingsChanged]
        );
        assert_eq!(engine.settings(), &changed);
    }

    #[test]
    fn replacing_settings_with_quiet_mode_stops_rule_sounds() {
        let mut engine = engine(true);
        engine.handle(Input::Snapshot(with(&[(11, None, "word.exe")])), ms(1000));
        let mut quiet = settings();
        quiet.quiet_mode = true;
        assert_eq!(
            command(&mut engine, Command::ReplaceSettings(quiet), ms(1500)),
            vec![
                Effect::PersistSettings,
                Effect::SettingsChanged,
                Effect::PlaybackChanged { playing: false }
            ]
        );
    }

    #[test]
    fn volume_is_perceptual() {
        let mut engine = engine(true);
        let spec = SoundSpec {
            source: SoundSource::File { path: PathBuf::from("a.mp3") },
            volume_percent: 50,
            max_seconds: 0,
        };
        let effects = command(&mut engine, Command::TestSound(spec), ms(0));
        assert!(
            matches!(&effects[0], Effect::Play { amplitude, .. } if (amplitude - 0.25).abs() < 1e-4)
        );
    }

    #[test]
    fn shutdown_stops_everything_and_restores_mute() {
        let mut engine = engine(true);
        assert!(engine.shutdown().is_empty());
        command(&mut engine, Command::TestSound(sound(BuiltinSound::Tada, 0)), ms(1000));
        engine.handle(Input::Snapshot(with(&[(10, None, "teams.exe")])), ms(1100));
        assert_eq!(
            engine.shutdown(),
            vec![Effect::Stop { id: 2 }, Effect::Stop { id: 1 }, Effect::RestoreMute]
        );
        assert!(!engine.is_playing());
        assert_eq!(engine.next_wakeup(ms(2000)), None);
    }

    #[test]
    fn shutdown_without_mute_only_stops() {
        let mut engine = engine(true);
        command(&mut engine, Command::TestSound(sound(BuiltinSound::Tada, 0)), ms(1000));
        assert_eq!(engine.shutdown(), vec![Effect::Stop { id: 1 }]);
    }
}
