//! Everything that talks to Tauri and the system directly. It holds no decisions of its own:
//! those live in the modules next to `shell`, where they are tested.

mod bridge;
mod commands;
mod shortcuts;
mod tray_menu;
mod window;

use std::error::Error;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::thread::JoinHandle;

use soundstarter_core::model::{Capabilities, Settings};
use soundstarter_core::notice::Notice;
use soundstarter_core::ports::{MonotonicClock, Notifier};
use soundstarter_core::runtime::{self, Joined, Ports, RuntimeHandle};
use soundstarter_core::settings_store::{FileMuteJournal, FileSettingsStore};
use soundstarter_core::sounds::SoundLibrary;
use soundstarter_platform::audio::RodioPlayer;
use tauri::plugin::TauriPlugin;
use tauri::{App, AppHandle, Manager, RunEvent, Runtime};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};
use tauri_plugin_global_shortcut::{Shortcut, ShortcutEvent, ShortcutState};
use tauri_plugin_log::{RotationStrategy, Target, TargetKind, TimezoneStrategy};

use self::bridge::{TauriNotifier, TauriObserver};
use self::shortcuts::Shortcuts;
use crate::cli::{self, Request};
use crate::hotkeys::HotkeyRegistry;
use crate::reaction::Reaction;
use crate::tray::TrayStatus;

const SETTINGS_FILE: &str = "settings.json";
const MUTE_JOURNAL_FILE: &str = "mute-journal.json";
const LOG_FILE: &str = "soundstarter";
const MAX_LOG_BYTES: u128 = 1_000_000;

/// What the commands and handlers share.
pub struct AppState {
    pub runtime: RuntimeHandle,
    pub capabilities: Capabilities,
    pub hotkeys: HotkeyRegistry,
    engine: Mutex<Option<JoinHandle<()>>>,
}

/// Starts the app and blocks until it ends.
///
/// # Errors
/// When the app cannot be set up.
pub fn run() -> tauri::Result<()> {
    let capabilities = soundstarter_platform::capabilities();
    // `args` would panic on a path that is not valid Unicode; flags always are.
    let launch = cli::parse(std::env::args_os().map(|arg| arg.to_string_lossy().into_owned()));
    let mut builder = tauri::Builder::default()
        // Must come first, so a second launch hands over before anything else starts.
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            react(app, cli::parse(args).reaction());
        }))
        .plugin(log_plugin())
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            Some(vec![cli::AUTOSTART_FLAG]),
        ))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init());
    // The plugin fails to start where the system has no global shortcuts.
    if capabilities.global_hotkeys {
        builder = builder
            .plugin(tauri_plugin_global_shortcut::Builder::new().with_handler(on_shortcut).build());
    }
    let app = builder
        .invoke_handler(tauri::generate_handler![
            commands::get_settings,
            commands::save_settings,
            commands::get_capabilities,
            commands::list_builtin_sounds,
            commands::list_running_programs,
            commands::program_from_path,
            commands::test_sound,
            commands::stop_sound,
            commands::get_autostart,
            commands::set_autostart,
        ])
        .setup(move |app| setup(app, capabilities, launch))
        .build(tauri::generate_context!())?;
    app.run(on_event);
    Ok(())
}

fn log_plugin<R: Runtime>() -> TauriPlugin<R> {
    let mut builder = tauri_plugin_log::Builder::new()
        .clear_targets()
        .target(Target::new(TargetKind::LogDir { file_name: Some(LOG_FILE.into()) }))
        .level(log::LevelFilter::Info)
        .max_file_size(MAX_LOG_BYTES)
        .rotation_strategy(RotationStrategy::KeepOne)
        .timezone_strategy(TimezoneStrategy::UseLocal);
    if cfg!(debug_assertions) {
        builder = builder.target(Target::new(TargetKind::Stdout));
    }
    builder.build()
}

fn setup(app: &mut App, capabilities: Capabilities, launch: Request) -> Result<(), Box<dyn Error>> {
    #[cfg(target_os = "macos")]
    app.set_activation_policy(tauri::ActivationPolicy::Accessory);

    log::info!("SoundStarter {} startet", app.package_info().version);
    let handle = app.handle().clone();
    let config_dir = app.path().app_config_dir()?;
    let sounds_dir = app.path().resource_dir()?.join("sounds");
    let first_run = !config_dir.join(SETTINGS_FILE).exists();

    // The engine thread reports to the tray as soon as it runs.
    app.manage(TrayStatus::new(&Settings::first_run()));
    let (runtime, engine) = runtime::spawn({
        let handle = handle.clone();
        move || ports(handle, &config_dir, sounds_dir)
    })?;
    let settings = runtime.settings().unwrap_or_else(|error| {
        log::error!("Einstellungen nicht geladen: {error}");
        Settings::first_run()
    });

    let hotkeys = HotkeyRegistry::new(capabilities.global_hotkeys);
    if let Err(error) = hotkeys.apply(&Shortcuts(&handle), &settings.hotkeys) {
        log::warn!("Tastenkürzel nicht aktiv: {error}");
        let notice = Notice::HotkeysInactive { reason: error.to_string() };
        TauriNotifier::new(handle.clone()).notify(&notice);
    }
    app.manage(AppState { runtime, capabilities, hotkeys, engine: Mutex::new(Some(engine)) });

    let model = app.state::<TrayStatus>().with_settings(&settings);
    tray_menu::create(&handle, &model, react)?;

    // Only installed builds register themselves, never a development build.
    if first_run
        && !cfg!(debug_assertions)
        && let Err(error) = app.autolaunch().enable()
    {
        log::warn!("Autostart nicht eingerichtet: {error}");
    }
    react(&handle, launch.reaction());
    Ok(())
}

/// The engine's connections to the system; runs on the engine thread.
fn ports<R: Runtime>(app: AppHandle<R>, config_dir: &Path, sounds_dir: PathBuf) -> Ports {
    Ports {
        clock: Box::new(MonotonicClock::new()),
        monitor: soundstarter_platform::create_monitor(),
        player: Box::new(RodioPlayer::new()),
        muter: soundstarter_platform::create_muter(),
        resolver: Box::new(SoundLibrary::new(sounds_dir)),
        store: Box::new(FileSettingsStore::new(config_dir.join(SETTINGS_FILE))),
        journal: Box::new(FileMuteJournal::new(config_dir.join(MUTE_JOURNAL_FILE))),
        notifier: Box::new(TauriNotifier::new(app.clone())),
        observer: Box::new(TauriObserver::new(app)),
    }
}

fn react<R: Runtime>(app: &AppHandle<R>, reaction: Reaction) {
    match reaction {
        Reaction::Engine(command) => match app.try_state::<AppState>() {
            Some(state) => state.runtime.send(command),
            None => log::warn!("Befehl vor dem Start verworfen: {command:?}"),
        },
        Reaction::OpenSettings => window::show_settings(app),
        Reaction::Quit => app.exit(0),
        Reaction::Nothing => {}
    }
}

fn on_shortcut<R: Runtime>(app: &AppHandle<R>, shortcut: &Shortcut, event: ShortcutEvent) {
    if event.state != ShortcutState::Pressed {
        return;
    }
    let action = app.try_state::<AppState>().and_then(|state| state.hotkeys.action_for(shortcut));
    if let Some(action) = action {
        react(app, Reaction::Engine(action.command()));
    }
}

fn on_event<R: Runtime>(app: &AppHandle<R>, event: RunEvent) {
    match event {
        // The last window was closed: keep running in the tray.
        RunEvent::ExitRequested { code: None, api, .. } => api.prevent_exit(),
        RunEvent::Exit => stop_engine(app),
        _ => {}
    }
}

/// Stops the sound, restores muted programs and waits a little for the engine thread.
fn stop_engine<R: Runtime>(app: &AppHandle<R>) {
    let Some(state) = app.try_state::<AppState>() else { return };
    state.runtime.shutdown();
    let engine = state.engine.lock().unwrap_or_else(PoisonError::into_inner).take();
    let Some(engine) = engine else { return };
    match runtime::join_within(engine, runtime::SHUTDOWN_TIMEOUT) {
        Joined::Finished => {}
        Joined::Panicked => log::error!("Engine-Thread ist abgestürzt"),
        Joined::TimedOut => log::error!("Engine-Thread hängt; SoundStarter endet trotzdem"),
    }
}
