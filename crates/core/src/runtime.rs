//! The engine thread: waits for messages or deadlines and carries out effects through the ports.

use std::collections::{BTreeSet, HashSet};
use std::io;
use std::ops::ControlFlow;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::engine::{Command, Effect, Engine, Input, Origin, PlaybackId};
use crate::model::{Settings, SoundSource, SoundSpec};
use crate::notice::Notice;
use crate::ports::{
    Clock, MuteJournal, Muter, Notifier, Observer, Player, ProcessMonitor, Restored, SettingsStore,
    SoundResolver,
};
use crate::process::ProgramId;
use crate::validation::{ValidationError, validate};

/// How often the process list is read.
pub const POLL_INTERVAL: Duration = Duration::from_secs(1);

/// How long a caller waits for the engine thread to answer.
pub const REPLY_TIMEOUT: Duration = Duration::from_secs(5);

/// How long quitting waits for the engine thread to stop sounds and restore mutes.
pub const SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(2);

/// Everything the runtime talks to.
pub struct Ports {
    pub clock: Box<dyn Clock>,
    pub monitor: Box<dyn ProcessMonitor>,
    pub player: Box<dyn Player>,
    pub muter: Box<dyn Muter>,
    pub resolver: Box<dyn SoundResolver>,
    pub store: Box<dyn SettingsStore>,
    pub journal: Box<dyn MuteJournal>,
    pub notifier: Box<dyn Notifier>,
    pub observer: Box<dyn Observer>,
}

/// Why a request from the settings window failed. Messages are shown to the user.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RequestError {
    #[error(transparent)]
    Invalid(#[from] ValidationError),
    #[error("Die Einstellungen konnten nicht gespeichert werden: {0}")]
    Storage(String),
    #[error("Der Sound konnte nicht abgespielt werden: {0}")]
    Playback(String),
    #[error("SoundStarter antwortet gerade nicht.")]
    Unavailable,
}

impl RequestError {
    /// Stable machine-readable code for the settings window.
    pub fn code(&self) -> &'static str {
        match self {
            Self::Invalid(_) => "invalid_settings",
            Self::Storage(_) => "storage_failed",
            Self::Playback(_) => "playback_failed",
            Self::Unavailable => "unavailable",
        }
    }
}

/// A message for the engine thread.
#[derive(Debug)]
pub enum Message {
    Command(Command),
    GetSettings(Sender<Settings>),
    SaveSettings(Settings, Sender<Result<(), RequestError>>),
    TestSound(SoundSpec, Sender<Result<(), RequestError>>),
    Shutdown,
}

/// Cheap, cloneable access to a running engine thread.
#[derive(Debug, Clone)]
pub struct RuntimeHandle {
    inbox: Sender<Message>,
}

impl RuntimeHandle {
    /// Wraps the sending side of a runtime inbox.
    pub fn new(inbox: Sender<Message>) -> Self {
        Self { inbox }
    }

    /// Fire-and-forget command (tray menu, hotkeys, command line).
    pub fn send(&self, command: Command) {
        self.post(Message::Command(command));
    }

    /// The settings in effect.
    ///
    /// # Errors
    /// [`RequestError::Unavailable`] when the engine thread does not answer.
    pub fn settings(&self) -> Result<Settings, RequestError> {
        self.request(Message::GetSettings)
    }

    /// Validates, applies and saves new settings.
    ///
    /// # Errors
    /// Validation, storage or availability problems.
    pub fn save_settings(&self, settings: Settings) -> Result<(), RequestError> {
        self.request(|reply| Message::SaveSettings(settings, reply))?
    }

    /// Plays a sound right away, even in quiet mode.
    ///
    /// # Errors
    /// Playback or availability problems.
    pub fn test_sound(&self, sound: SoundSpec) -> Result<(), RequestError> {
        self.request(|reply| Message::TestSound(sound, reply))?
    }

    /// Asks the engine thread to stop everything and end.
    pub fn shutdown(&self) {
        self.post(Message::Shutdown);
    }

    fn post(&self, message: Message) {
        if self.inbox.send(message).is_err() {
            log::warn!("Engine-Thread läuft nicht mehr");
        }
    }

    fn request<T>(&self, make: impl FnOnce(Sender<T>) -> Message) -> Result<T, RequestError> {
        let (reply, answer) = mpsc::channel();
        self.inbox.send(make(reply)).map_err(|_| RequestError::Unavailable)?;
        answer.recv_timeout(REPLY_TIMEOUT).map_err(|_| RequestError::Unavailable)
    }
}

/// Starts the engine thread. `make_ports` runs on that thread, so audio and COM objects
/// that must stay on one thread can be created there.
///
/// # Errors
/// When the thread cannot be spawned.
pub fn spawn<F>(make_ports: F) -> io::Result<(RuntimeHandle, JoinHandle<()>)>
where
    F: FnOnce() -> Ports + Send + 'static,
{
    let (inbox, messages) = mpsc::channel();
    let thread = thread::Builder::new()
        .name("soundstarter-engine".into())
        .spawn(move || Runtime::start(make_ports()).run(&messages))?;
    Ok((RuntimeHandle::new(inbox), thread))
}

/// How a thread ended, see [`join_within`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Joined {
    Finished,
    Panicked,
    /// Still running; it was left behind.
    TimedOut,
}

/// Waits up to `limit` for `thread` to end. A thread that hangs is left behind, so quitting
/// never blocks for good.
pub fn join_within(thread: JoinHandle<()>, limit: Duration) -> Joined {
    let deadline = Instant::now() + limit;
    while !thread.is_finished() {
        if Instant::now() >= deadline {
            return Joined::TimedOut;
        }
        thread::sleep(Duration::from_millis(5));
    }
    if thread.join().is_ok() { Joined::Finished } else { Joined::Panicked }
}

#[derive(Debug, Default)]
struct Outcome {
    playback_error: Option<String>,
    storage_error: Option<String>,
}

impl Outcome {
    fn merge(&mut self, other: Self) {
        self.playback_error = self.playback_error.take().or(other.playback_error);
        self.storage_error = self.storage_error.take().or(other.storage_error);
    }
}

/// The program muted while the current sound plays.
#[derive(Debug)]
struct Muting {
    program: ProgramId,
    /// Whether this mute put the program on the unmute list. A program that was already
    /// there may carry an older mute, which [`Runtime::release_leftovers`] lifts later.
    listed_by_us: bool,
}

/// Owns the engine and the ports; runs on the engine thread.
pub struct Runtime {
    engine: Engine,
    ports: Ports,
    next_poll: Duration,
    muting: Option<Muting>,
    /// Programs that may still be muted by SoundStarter, mirrored in the journal.
    unmute_pending: BTreeSet<ProgramId>,
    reported_files: HashSet<PathBuf>,
    mute_failure_reported: bool,
}

impl Runtime {
    /// Loads the settings and the mutes a crash may have left, and takes the baseline
    /// snapshot, which already unmutes those programs if they run.
    pub fn start(ports: Ports) -> Self {
        let unmute_pending = ports.journal.load();
        if !unmute_pending.is_empty() {
            log::info!("Noch stummgeschaltet von früher: {unmute_pending:?}");
        }
        let loaded = ports.store.load();
        if let Some(warning) = loaded.warning {
            ports.notifier.notify(&Notice::SettingsRecovered {
                backup: warning.backup,
                reason: warning.reason,
            });
        }
        if loaded.needs_save
            && let Err(error) = ports.store.save(&loaded.settings)
        {
            log::warn!("Einstellungen konnten nicht angelegt werden: {error}");
        }
        let engine = Engine::new(loaded.settings, ports.muter.is_available());
        let mut runtime = Self {
            engine,
            ports,
            next_poll: Duration::ZERO,
            muting: None,
            unmute_pending,
            reported_files: HashSet::new(),
            mute_failure_reported: false,
        };
        runtime.poll(runtime.now());
        runtime
    }

    /// Processes messages and deadlines until [`Message::Shutdown`] or until every sender is gone.
    pub fn run(mut self, messages: &Receiver<Message>) {
        loop {
            match messages.recv_timeout(self.time_until_wake()) {
                Ok(message) => {
                    if self.on_message(message).is_break() {
                        break;
                    }
                }
                Err(RecvTimeoutError::Disconnected) => break,
                Err(RecvTimeoutError::Timeout) => {}
            }
            self.on_wake();
        }
        let effects = self.engine.shutdown();
        let now = self.now();
        self.execute(effects, now);
    }

    fn now(&self) -> Duration {
        self.ports.clock.now()
    }

    fn time_until_wake(&self) -> Duration {
        let now = self.now();
        let wake = self.engine.next_wakeup(now).map_or(self.next_poll, |at| at.min(self.next_poll));
        wake.saturating_sub(now)
    }

    fn on_wake(&mut self) {
        let now = self.now();
        for id in self.ports.player.take_finished() {
            self.dispatch(Input::PlaybackEnded(id), now);
        }
        if now >= self.next_poll {
            self.poll(now);
        }
        self.dispatch(Input::Tick, now);
    }

    fn poll(&mut self, now: Duration) {
        match self.ports.monitor.snapshot() {
            Ok(snapshot) => {
                self.dispatch(Input::Snapshot(snapshot), now);
                self.release_leftovers();
            }
            Err(error) => log::warn!("Prozessliste nicht lesbar: {error}"),
        }
        self.next_poll = now + POLL_INTERVAL;
    }

    fn on_message(&mut self, message: Message) -> ControlFlow<()> {
        let now = self.now();
        match message {
            Message::Command(command) => {
                self.dispatch(Input::Command(command), now);
            }
            Message::GetSettings(reply) => {
                // A caller that gave up waiting is not an error.
                let _ = reply.send(self.engine.settings().clone());
            }
            Message::SaveSettings(settings, reply) => {
                let result = validate(&settings).map_err(RequestError::from).and_then(|()| {
                    let outcome =
                        self.dispatch(Input::Command(Command::ReplaceSettings(settings)), now);
                    outcome.storage_error.map_or(Ok(()), |error| Err(RequestError::Storage(error)))
                });
                let _ = reply.send(result);
            }
            Message::TestSound(sound, reply) => {
                let outcome = self.dispatch(Input::Command(Command::TestSound(sound)), now);
                let result = outcome
                    .playback_error
                    .map_or(Ok(()), |error| Err(RequestError::Playback(error)));
                let _ = reply.send(result);
            }
            Message::Shutdown => return ControlFlow::Break(()),
        }
        ControlFlow::Continue(())
    }

    fn dispatch(&mut self, input: Input, now: Duration) -> Outcome {
        let effects = self.engine.handle(input, now);
        self.execute(effects, now)
    }

    /// Carries out `effects` in order. Playbacks that fail to start are reported back to the
    /// engine afterwards, so a batch always completes before its follow-ups.
    fn execute(&mut self, effects: Vec<Effect>, now: Duration) -> Outcome {
        let mut outcome = Outcome::default();
        let mut failed = Vec::new();
        for effect in effects {
            match effect {
                Effect::Play { id, source, amplitude, origin } => {
                    if let Err(reason) = self.play(id, &source, amplitude, origin) {
                        outcome.playback_error = Some(reason);
                        failed.push(id);
                    }
                }
                Effect::SetGain { id, gain } => self.ports.player.set_gain(id, gain),
                Effect::Stop { id } => self.ports.player.stop(id),
                Effect::Mute { program, pids } => self.mute(&program, &pids),
                Effect::RestoreMute => self.restore_mute(),
                Effect::PersistSettings => {
                    if let Err(error) = self.ports.store.save(self.engine.settings()) {
                        let reason = error.to_string();
                        self.ports.notifier.notify(&Notice::SaveFailed { reason: reason.clone() });
                        outcome.storage_error = Some(reason);
                    }
                }
                Effect::SettingsChanged => {
                    self.ports.observer.settings_changed(self.engine.settings());
                }
                Effect::PlaybackChanged { playing } => {
                    self.ports.observer.playback_changed(playing);
                }
            }
        }
        for id in failed {
            let follow_up = self.dispatch(Input::PlaybackEnded(id), now);
            outcome.merge(follow_up);
        }
        outcome
    }

    fn play(
        &mut self,
        id: PlaybackId,
        source: &SoundSource,
        amplitude: f32,
        origin: Origin,
    ) -> Result<(), String> {
        let file = self.ports.resolver.resolve(source);
        log::info!("Spiele {}", file.display());
        self.ports.player.play(id, &file, amplitude).map_err(|error| {
            let reason = error.to_string();
            log::warn!("Wiedergabe von {} fehlgeschlagen: {reason}", file.display());
            if origin == Origin::Rule && self.reported_files.insert(file.clone()) {
                self.ports
                    .notifier
                    .notify(&Notice::PlaybackFailed { file, reason: reason.clone() });
            }
            reason
        })
    }

    fn mute(&mut self, program: &ProgramId, pids: &[u32]) {
        if self.muting.is_none() {
            // Journal first: if SoundStarter dies after muting, the next start unmutes.
            let listed_by_us = self.unmute_pending.insert(program.clone());
            if listed_by_us {
                self.save_journal();
            }
            self.muting = Some(Muting { program: program.clone(), listed_by_us });
        }
        if let Err(error) = self.ports.muter.mute(program, pids) {
            log::warn!("Stummschalten von {program} fehlgeschlagen: {error}");
            if !self.mute_failure_reported {
                self.mute_failure_reported = true;
                self.ports.notifier.notify(&Notice::MuteFailed { reason: error.to_string() });
            }
        }
    }

    fn restore_mute(&mut self) {
        let result = self.ports.muter.restore();
        let Some(Muting { program, listed_by_us }) = self.muting.take() else {
            return;
        };
        match result {
            Ok(Restored::All) => {
                if listed_by_us {
                    self.unmute_pending.remove(&program);
                    self.save_journal();
                }
            }
            // The program stays listed and is unmuted when it runs again.
            Ok(Restored::SomeEnded) => {
                log::info!("{program} wurde stumm beendet; wird beim nächsten Start laut");
            }
            Err(error) => log::warn!("Ton von {program} nicht wieder eingeschaltet: {error}"),
        }
    }

    /// Unmutes listed programs that run again (or still run after a crash), except the
    /// one muted right now. Leaves programs listed until they have an audio stream.
    fn release_leftovers(&mut self) {
        let muting = self.muting.as_ref().map(|muting| &muting.program);
        let released: Vec<ProgramId> = self
            .unmute_pending
            .iter()
            .filter(|program| Some(*program) != muting)
            .filter(|program| {
                let pids = self.engine.process_tree(program);
                !pids.is_empty()
                    && self.ports.muter.unmute(&pids).unwrap_or_else(|error| {
                        log::warn!("Ton von {program} nicht einschaltbar: {error}");
                        false
                    })
            })
            .cloned()
            .collect();
        if released.is_empty() {
            return;
        }
        for program in &released {
            log::info!("Ton von {program} wieder eingeschaltet");
            self.unmute_pending.remove(program);
        }
        self.save_journal();
    }

    fn save_journal(&self) {
        if let Err(error) = self.ports.journal.save(&self.unmute_pending) {
            log::warn!("Mute-Journal nicht schreibbar: {error}");
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::sync::{Arc, Mutex};

    use super::*;
    use crate::model::BuiltinSound;
    use crate::ports::{MonotonicClock, PortError};
    use crate::process::ProcessInfo;
    use crate::settings_store::{LoadWarning, Loaded};
    use crate::sounds::SoundLibrary;

    /// Everything the fakes observed, in order.
    #[derive(Debug, Default)]
    #[allow(clippy::struct_excessive_bools, reason = "test switches")]
    struct World {
        now: Duration,
        processes: Vec<ProcessInfo>,
        monitor_fails: bool,
        events: Vec<String>,
        finished: Vec<PlaybackId>,
        failing_files: Vec<PathBuf>,
        muter_available: bool,
        muter_fails: bool,
        /// A muted stream ends before [`Muter::restore`].
        stream_ends_muted: bool,
        /// [`Muter::unmute`] finds audio streams.
        has_streams: bool,
        stored: Option<Settings>,
        store_fails: bool,
        load_warning: Option<LoadWarning>,
        journal: BTreeSet<ProgramId>,
        journal_fails: bool,
    }

    type Shared = Arc<Mutex<World>>;

    fn log(world: &Shared, event: impl Into<String>) {
        world.lock().unwrap().events.push(event.into());
    }

    struct FakeClock(Shared);
    impl Clock for FakeClock {
        fn now(&self) -> Duration {
            self.0.lock().unwrap().now
        }
    }

    struct FakeMonitor(Shared);
    impl ProcessMonitor for FakeMonitor {
        fn snapshot(&mut self) -> Result<Vec<ProcessInfo>, PortError> {
            let world = self.0.lock().unwrap();
            if world.monitor_fails {
                return Err(PortError("no access".into()));
            }
            Ok(world.processes.clone())
        }
    }

    struct FakePlayer(Shared);
    impl Player for FakePlayer {
        fn play(&mut self, id: PlaybackId, file: &Path, amplitude: f32) -> Result<(), PortError> {
            if self.0.lock().unwrap().failing_files.iter().any(|failing| failing == file) {
                return Err(PortError("unreadable".into()));
            }
            log(&self.0, format!("play {id} {} {amplitude}", file.display()));
            Ok(())
        }
        fn set_gain(&mut self, id: PlaybackId, gain: f32) {
            log(&self.0, format!("gain {id} {gain:.2}"));
        }
        fn stop(&mut self, id: PlaybackId) {
            log(&self.0, format!("stop {id}"));
        }
        fn take_finished(&mut self) -> Vec<PlaybackId> {
            std::mem::take(&mut self.0.lock().unwrap().finished)
        }
    }

    struct FakeMuter(Shared);
    impl Muter for FakeMuter {
        fn is_available(&self) -> bool {
            self.0.lock().unwrap().muter_available
        }
        fn mute(&mut self, program: &ProgramId, pids: &[u32]) -> Result<(), PortError> {
            log(&self.0, format!("mute {program} {pids:?}"));
            if self.0.lock().unwrap().muter_fails {
                Err(PortError("denied".into()))
            } else {
                Ok(())
            }
        }
        fn restore(&mut self) -> Result<Restored, PortError> {
            log(&self.0, "restore");
            let world = self.0.lock().unwrap();
            match (world.muter_fails, world.stream_ends_muted) {
                (true, _) => Err(PortError("denied".into())),
                (false, true) => Ok(Restored::SomeEnded),
                (false, false) => Ok(Restored::All),
            }
        }
        fn unmute(&mut self, pids: &[u32]) -> Result<bool, PortError> {
            log(&self.0, format!("unmute {pids:?}"));
            let world = self.0.lock().unwrap();
            if world.muter_fails { Err(PortError("denied".into())) } else { Ok(world.has_streams) }
        }
    }

    struct FakeStore(Shared);
    impl SettingsStore for FakeStore {
        fn load(&self) -> Loaded {
            let world = self.0.lock().unwrap();
            Loaded {
                settings: world.stored.clone().unwrap_or_else(settings),
                needs_save: world.stored.is_none(),
                warning: world.load_warning.clone(),
            }
        }
        fn save(&self, settings: &Settings) -> io::Result<()> {
            let mut world = self.0.lock().unwrap();
            if world.store_fails {
                return Err(io::Error::other("disk full"));
            }
            world.events.push("save".into());
            world.stored = Some(settings.clone());
            Ok(())
        }
    }

    struct FakeJournal(Shared);
    impl MuteJournal for FakeJournal {
        fn load(&self) -> BTreeSet<ProgramId> {
            self.0.lock().unwrap().journal.clone()
        }
        fn save(&self, programs: &BTreeSet<ProgramId>) -> io::Result<()> {
            let mut world = self.0.lock().unwrap();
            if world.journal_fails {
                return Err(io::Error::other("read-only"));
            }
            let names: Vec<_> = programs.iter().map(ProgramId::as_str).collect();
            world.events.push(format!("journal {names:?}"));
            world.journal.clone_from(programs);
            Ok(())
        }
    }

    struct FakeNotifier(Shared);
    impl Notifier for FakeNotifier {
        fn notify(&self, notice: &Notice) {
            log(&self.0, format!("notify {}", notice.title()));
        }
    }

    struct FakeObserver(Shared);
    impl Observer for FakeObserver {
        fn settings_changed(&self, settings: &Settings) {
            log(&self.0, format!("settings quiet={}", settings.quiet_mode));
        }
        fn playback_changed(&self, playing: bool) {
            log(&self.0, format!("playing={playing}"));
        }
    }

    fn settings() -> Settings {
        let mut settings = Settings::first_run();
        settings.profiles[0].rules.push(crate::model::Rule {
            id: "r1".into(),
            program: crate::model::Program { id: "teams.exe".into(), display_name: "Teams".into() },
            on_start: Some(sound(BuiltinSound::Fanfare)),
            on_exit: Some(SoundSpec {
                source: SoundSource::File { path: "missing.mp3".into() },
                volume_percent: 100,
                max_seconds: 0,
            }),
            mute_while_playing: true,
        });
        settings
    }

    fn sound(id: BuiltinSound) -> SoundSpec {
        SoundSpec { source: SoundSource::Builtin { id }, volume_percent: 100, max_seconds: 0 }
    }

    fn world() -> Shared {
        Arc::new(Mutex::new(World {
            muter_available: true,
            stored: Some(settings()),
            processes: vec![ProcessInfo::new(1, None, "explorer.exe")],
            ..World::default()
        }))
    }

    fn ports(world: &Shared) -> Ports {
        Ports {
            clock: Box::new(FakeClock(world.clone())),
            monitor: Box::new(FakeMonitor(world.clone())),
            player: Box::new(FakePlayer(world.clone())),
            muter: Box::new(FakeMuter(world.clone())),
            resolver: Box::new(SoundLibrary::new(PathBuf::from("res"))),
            store: Box::new(FakeStore(world.clone())),
            journal: Box::new(FakeJournal(world.clone())),
            notifier: Box::new(FakeNotifier(world.clone())),
            observer: Box::new(FakeObserver(world.clone())),
        }
    }

    fn deliver(runtime: &mut Runtime, message: Message) {
        assert!(runtime.on_message(message).is_continue());
    }

    fn events(world: &Shared) -> Vec<String> {
        std::mem::take(&mut world.lock().unwrap().events)
    }

    fn advance(world: &Shared, millis: u64) {
        world.lock().unwrap().now += Duration::from_millis(millis);
    }

    fn fanfare() -> String {
        format!("play 1 {} 1", Path::new("res").join("fanfare.wav").display())
    }

    fn start_teams(world: &Shared, runtime: &mut Runtime) {
        world.lock().unwrap().processes.push(ProcessInfo::new(10, Some(1), "teams.exe"));
        advance(world, 1000);
        runtime.on_wake();
    }

    fn teams() -> ProgramId {
        ProgramId::new("teams.exe")
    }

    fn listed(world: &Shared) -> Vec<ProgramId> {
        world.lock().unwrap().journal.iter().cloned().collect()
    }

    #[test]
    fn start_takes_a_baseline_and_unmutes_programs_a_crash_left_muted() {
        let world = world();
        {
            let mut w = world.lock().unwrap();
            w.journal = [teams(), ProgramId::new("word.exe")].into();
            w.processes.push(ProcessInfo::new(10, Some(1), "teams.exe"));
            w.has_streams = true;
        }
        let runtime = Runtime::start(ports(&world));
        assert_eq!(events(&world), vec!["unmute [10]", r#"journal ["word.exe"]"#]);
        assert_eq!(listed(&world), vec![ProgramId::new("word.exe")]);
        assert_eq!(runtime.time_until_wake(), POLL_INTERVAL);
    }

    #[test]
    fn listed_programs_stay_listed_until_they_have_audio() {
        let world = world();
        {
            let mut w = world.lock().unwrap();
            w.journal = [teams()].into();
            w.processes.push(ProcessInfo::new(10, Some(1), "teams.exe"));
        }
        let mut runtime = Runtime::start(ports(&world));
        assert_eq!(events(&world), vec!["unmute [10]"]);
        world.lock().unwrap().has_streams = true;
        advance(&world, 1000);
        runtime.on_wake();
        assert_eq!(events(&world), vec!["unmute [10]", "journal []"]);
        assert!(listed(&world).is_empty());
    }

    #[test]
    fn failed_unmutes_keep_programs_listed() {
        let world = world();
        {
            let mut w = world.lock().unwrap();
            w.journal = [teams()].into();
            w.processes.push(ProcessInfo::new(10, Some(1), "teams.exe"));
            w.muter_fails = true;
        }
        Runtime::start(ports(&world));
        assert_eq!(events(&world), vec!["unmute [10]"]);
        assert_eq!(listed(&world), vec![teams()]);
    }

    #[test]
    fn a_program_that_ends_muted_is_unmuted_when_it_returns() {
        let world = world();
        world.lock().unwrap().stream_ends_muted = true;
        let mut runtime = Runtime::start(ports(&world));
        start_teams(&world, &mut runtime);
        deliver(&mut runtime, Message::Command(Command::StopSound));
        assert_eq!(events(&world)[4..], ["restore", "playing=false"]);
        assert_eq!(listed(&world), vec![teams()]);

        world.lock().unwrap().has_streams = true;
        advance(&world, 1000);
        runtime.on_wake();
        assert_eq!(events(&world), vec!["unmute [10]", "journal []", "stop 1"]);
    }

    #[test]
    fn an_older_mute_is_lifted_after_the_sound_not_during_it() {
        let world = world();
        {
            let mut w = world.lock().unwrap();
            w.journal = [teams()].into();
            w.has_streams = true;
        }
        let mut runtime = Runtime::start(ports(&world));
        start_teams(&world, &mut runtime);
        assert_eq!(
            events(&world),
            vec!["mute teams.exe [10]".to_owned(), fanfare(), "playing=true".into()]
        );
        advance(&world, 1000);
        runtime.on_wake();
        assert_eq!(events(&world), vec!["mute teams.exe [10]"]);

        deliver(&mut runtime, Message::Command(Command::StopSound));
        assert_eq!(events(&world), vec!["restore", "playing=false"]);
        assert_eq!(listed(&world), vec![teams()], "the older mute is not ours to forget");
        advance(&world, 1000);
        runtime.on_wake();
        assert_eq!(events(&world), vec!["unmute [10]", "journal []", "stop 1"]);
    }

    #[test]
    fn restore_without_a_mute_only_asks_the_muter() {
        let world = world();
        let mut runtime = Runtime::start(ports(&world));
        runtime.execute(vec![Effect::RestoreMute], Duration::ZERO);
        assert_eq!(events(&world), vec!["restore"]);
    }

    #[test]
    fn start_saves_fresh_settings_and_reports_recovered_ones() {
        let world = world();
        {
            let mut w = world.lock().unwrap();
            w.stored = None;
            w.load_warning = Some(LoadWarning { reason: "kaputt".into(), backup: None });
        }
        Runtime::start(ports(&world));
        assert_eq!(events(&world), vec!["notify Einstellungen zurückgesetzt", "save"]);
    }

    #[test]
    fn start_survives_unsaveable_fresh_settings_and_monitor_errors() {
        let world = world();
        {
            let mut w = world.lock().unwrap();
            w.stored = None;
            w.store_fails = true;
            w.monitor_fails = true;
        }
        let runtime = Runtime::start(ports(&world));
        assert!(events(&world).is_empty());
        assert_eq!(runtime.next_poll, POLL_INTERVAL);
    }

    #[test]
    fn program_start_plays_mutes_and_journals_once() {
        let world = world();
        let mut runtime = Runtime::start(ports(&world));
        start_teams(&world, &mut runtime);
        assert_eq!(
            events(&world),
            vec![
                r#"journal ["teams.exe"]"#.to_owned(),
                "mute teams.exe [10]".into(),
                fanfare(),
                "playing=true".into()
            ]
        );
        advance(&world, 250);
        runtime.on_wake();
        assert_eq!(events(&world), vec!["mute teams.exe [10]"]);
        world.lock().unwrap().finished = vec![1];
        advance(&world, 250);
        runtime.on_wake();
        assert_eq!(events(&world), vec!["restore", "journal []", "playing=false"]);
        assert!(listed(&world).is_empty());
    }

    #[test]
    fn mute_failures_are_reported_once_and_journal_failures_logged() {
        let world = world();
        {
            let mut w = world.lock().unwrap();
            w.muter_fails = true;
            w.journal_fails = true;
        }
        let mut runtime = Runtime::start(ports(&world));
        start_teams(&world, &mut runtime);
        assert_eq!(
            events(&world),
            vec![
                "mute teams.exe [10]".to_owned(),
                "notify Stummschalten nicht möglich".into(),
                fanfare(),
                "playing=true".into()
            ]
        );
        advance(&world, 250);
        runtime.on_wake();
        assert_eq!(events(&world), vec!["mute teams.exe [10]"]);
        runtime.dispatch(Input::Command(Command::StopSound), Duration::from_secs(2));
        assert_eq!(events(&world), vec!["restore", "playing=false"]);
    }

    #[test]
    fn failed_rule_sound_is_reported_once_per_file() {
        let world = world();
        world.lock().unwrap().failing_files = vec![PathBuf::from("missing.mp3")];
        let mut runtime = Runtime::start(ports(&world));
        for _ in 0..2 {
            start_teams(&world, &mut runtime);
            world.lock().unwrap().processes.truncate(1);
            advance(&world, 1000);
            runtime.on_wake();
        }
        let notices: Vec<_> =
            events(&world).into_iter().filter(|e| e.starts_with("notify")).collect();
        assert_eq!(notices, vec!["notify Sound konnte nicht abgespielt werden"]);
    }

    #[test]
    fn messages_answer_requests() {
        let world = world();
        let mut runtime = Runtime::start(ports(&world));
        let (reply, answer) = mpsc::channel();
        assert!(runtime.on_message(Message::GetSettings(reply)).is_continue());
        assert_eq!(answer.recv().unwrap(), settings());

        let mut changed = settings();
        changed.quiet_mode = true;
        let (reply, answer) = mpsc::channel();
        deliver(&mut runtime, Message::SaveSettings(changed, reply));
        assert_eq!(answer.recv().unwrap(), Ok(()));
        assert_eq!(events(&world), vec!["save", "settings quiet=true"]);

        let mut invalid = settings();
        invalid.profiles.clear();
        let (reply, answer) = mpsc::channel();
        deliver(&mut runtime, Message::SaveSettings(invalid, reply));
        assert_eq!(answer.recv().unwrap(), Err(RequestError::Invalid(ValidationError::NoProfiles)));

        let (reply, answer) = mpsc::channel();
        deliver(&mut runtime, Message::TestSound(sound(BuiltinSound::Fanfare), reply));
        assert_eq!(answer.recv().unwrap(), Ok(()));
        assert_eq!(events(&world), vec![fanfare(), "playing=true".into()]);

        deliver(&mut runtime, Message::Command(Command::StopSound));
        assert_eq!(events(&world), vec!["playing=false"]);
        assert!(runtime.on_message(Message::Shutdown).is_break());
    }

    #[test]
    fn failed_requests_carry_their_reason() {
        let world = world();
        world.lock().unwrap().failing_files = vec![PathBuf::from("bad.wav")];
        let mut runtime = Runtime::start(ports(&world));
        let bad = SoundSpec {
            source: SoundSource::File { path: "bad.wav".into() },
            ..sound(BuiltinSound::Ding)
        };
        let (reply, answer) = mpsc::channel();
        deliver(&mut runtime, Message::TestSound(bad, reply));
        assert_eq!(answer.recv().unwrap(), Err(RequestError::Playback("unreadable".into())));
        assert_eq!(events(&world), vec!["playing=true", "playing=false"]);

        world.lock().unwrap().store_fails = true;
        let mut changed = settings();
        changed.quiet_mode = true;
        let (reply, answer) = mpsc::channel();
        deliver(&mut runtime, Message::SaveSettings(changed, reply));
        assert_eq!(answer.recv().unwrap(), Err(RequestError::Storage("disk full".into())));
        assert_eq!(
            events(&world),
            vec!["notify Einstellungen nicht gespeichert", "settings quiet=true"]
        );
    }

    #[test]
    fn dropped_reply_channels_are_ignored() {
        let world = world();
        let mut runtime = Runtime::start(ports(&world));
        let (reply, answer) = mpsc::channel();
        drop(answer);
        assert!(runtime.on_message(Message::GetSettings(reply)).is_continue());
    }

    #[test]
    fn wake_ups_follow_fades_and_polls() {
        let world = world();
        let mut runtime = Runtime::start(ports(&world));
        deliver(&mut runtime, Message::Command(Command::TestSound(sound(BuiltinSound::Ding))));
        assert_eq!(runtime.time_until_wake(), Duration::from_millis(250));
        deliver(&mut runtime, Message::Command(Command::StopSound));
        events(&world);
        assert_eq!(runtime.time_until_wake(), Duration::from_millis(50));
        advance(&world, 75);
        runtime.on_wake();
        assert_eq!(events(&world), vec!["gain 1 0.25"]);
        advance(&world, 75);
        runtime.on_wake();
        assert_eq!(events(&world), vec!["stop 1"]);
        assert_eq!(runtime.time_until_wake(), Duration::from_millis(850));
    }

    #[test]
    fn run_loop_handles_messages_until_shutdown_and_cleans_up() {
        let world = world();
        let runtime = Runtime::start(ports(&world));
        let (inbox, messages) = mpsc::channel();
        let handle = RuntimeHandle::new(inbox);
        handle.send(Command::TestSound(sound(BuiltinSound::Ding)));
        handle.shutdown();
        runtime.run(&messages);
        assert_eq!(
            events(&world),
            vec![
                format!("play 1 {} 1", Path::new("res").join("ding.wav").display()),
                "playing=true".into(),
                "stop 1".into(),
            ]
        );
    }

    #[test]
    fn run_loop_ends_when_all_senders_are_gone() {
        let world = world();
        let mut runtime = Runtime::start(ports(&world));
        deliver(&mut runtime, Message::Command(Command::TestSound(sound(BuiltinSound::Ding))));
        events(&world);
        let (inbox, messages) = mpsc::channel::<Message>();
        drop(inbox);
        runtime.run(&messages);
        assert_eq!(events(&world), vec!["stop 1"]);
    }

    #[test]
    fn run_loop_wakes_on_timeouts() {
        let world = world();
        let thread_world = world.clone();
        let (handle, thread) = spawn(move || {
            let mut ports = ports(&thread_world);
            ports.clock = Box::new(MonotonicClock::new());
            ports
        })
        .unwrap();
        handle.send(Command::TestSound(SoundSpec { max_seconds: 1, ..sound(BuiltinSound::Ding) }));
        thread::sleep(Duration::from_millis(1300));
        handle.shutdown();
        thread.join().unwrap();
        let events = events(&world);
        assert!(events.iter().any(|e| e.starts_with("gain 1")), "{events:?}");
        assert!(events.contains(&"stop 1".to_owned()), "{events:?}");
        assert!(events.contains(&"playing=false".to_owned()), "{events:?}");
    }

    #[test]
    fn join_within_tells_how_a_thread_ended() {
        let finished = thread::spawn(|| {});
        assert_eq!(join_within(finished, Duration::from_secs(5)), Joined::Finished);
        let panicked = thread::spawn(|| std::panic::resume_unwind(Box::new("kaputt")));
        assert_eq!(join_within(panicked, Duration::from_secs(5)), Joined::Panicked);
        let (release, blocked) = mpsc::channel::<()>();
        let hanging = thread::spawn(move || {
            let _ = blocked.recv();
        });
        assert_eq!(join_within(hanging, Duration::from_millis(20)), Joined::TimedOut);
        drop(release);
    }

    #[test]
    fn handle_reports_unavailable_engine() {
        let (inbox, messages) = mpsc::channel();
        let handle = RuntimeHandle::new(inbox);
        drop(messages);
        handle.send(Command::StopSound);
        handle.shutdown();
        assert_eq!(handle.settings(), Err(RequestError::Unavailable));
        assert_eq!(handle.save_settings(settings()), Err(RequestError::Unavailable));
        assert_eq!(handle.test_sound(sound(BuiltinSound::Ding)), Err(RequestError::Unavailable));
    }

    #[test]
    fn handle_talks_to_a_spawned_engine() {
        let world = world();
        let thread_world = world.clone();
        let (handle, thread) = spawn(move || ports(&thread_world)).unwrap();
        assert_eq!(handle.settings(), Ok(settings()));
        let mut changed = settings();
        changed.quiet_mode = true;
        assert_eq!(handle.save_settings(changed), Ok(()));
        assert_eq!(handle.test_sound(sound(BuiltinSound::Ding)), Ok(()));
        handle.shutdown();
        thread.join().unwrap();
    }

    #[test]
    fn request_error_codes_and_messages() {
        let cases = [
            (
                RequestError::Invalid(ValidationError::NoProfiles),
                "invalid_settings",
                "Es muss mindestens ein Profil geben.",
            ),
            (
                RequestError::Storage("voll".into()),
                "storage_failed",
                "Die Einstellungen konnten nicht gespeichert werden: voll",
            ),
            (
                RequestError::Playback("weg".into()),
                "playback_failed",
                "Der Sound konnte nicht abgespielt werden: weg",
            ),
            (RequestError::Unavailable, "unavailable", "SoundStarter antwortet gerade nicht."),
        ];
        for (error, code, message) in cases {
            assert_eq!(error.code(), code);
            assert_eq!(error.to_string(), message);
        }
    }
}
