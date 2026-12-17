//! Connects the engine thread to the app: system notifications, window events and the tray.

use serde::Serialize;
use soundstarter_core::model::Settings;
use soundstarter_core::notice::Notice;
use soundstarter_core::ports::{Notifier, Observer};
use tauri::{AppHandle, Emitter, Manager, Runtime};
use tauri_plugin_notification::NotificationExt;

use crate::shell::tray_menu;
use crate::tray::{TrayModel, TrayStatus};

/// Event with the new settings as payload.
pub const SETTINGS_CHANGED: &str = "settings-changed";
/// Event with `{ playing }` as payload.
pub const PLAYBACK_CHANGED: &str = "playback-changed";

#[derive(Debug, Clone, Copy, Serialize)]
struct PlaybackChanged {
    playing: bool,
}

/// Shows notices as system notifications.
pub struct TauriNotifier<R: Runtime> {
    app: AppHandle<R>,
}

impl<R: Runtime> TauriNotifier<R> {
    pub fn new(app: AppHandle<R>) -> Self {
        Self { app }
    }
}

impl<R: Runtime> Notifier for TauriNotifier<R> {
    fn notify(&self, notice: &Notice) {
        let shown =
            self.app.notification().builder().title(notice.title()).body(notice.body()).show();
        if let Err(error) = shown {
            log::warn!("Hinweis nicht angezeigt: {error}");
        }
    }
}

/// Tells the settings window and the tray about changes.
pub struct TauriObserver<R: Runtime> {
    app: AppHandle<R>,
}

impl<R: Runtime> TauriObserver<R> {
    pub fn new(app: AppHandle<R>) -> Self {
        Self { app }
    }

    fn emit(&self, event: &str, payload: impl Serialize + Clone) {
        if let Err(error) = self.app.emit(event, payload) {
            log::warn!("Ereignis {event} nicht gesendet: {error}");
        }
    }

    /// Updates the tray on the main thread, so the engine thread never waits for it.
    fn refresh_tray(&self, model: TrayModel) {
        let app = self.app.clone();
        let scheduled = self.app.run_on_main_thread(move || {
            if let Err(error) = tray_menu::update(&app, &model) {
                log::warn!("Symbol im Infobereich nicht aktualisiert: {error}");
            }
        });
        if let Err(error) = scheduled {
            log::warn!("Aktualisierung des Infobereichs nicht geplant: {error}");
        }
    }
}

impl<R: Runtime> Observer for TauriObserver<R> {
    fn settings_changed(&self, settings: &Settings) {
        self.emit(SETTINGS_CHANGED, settings);
        self.refresh_tray(self.app.state::<TrayStatus>().with_settings(settings));
    }

    fn playback_changed(&self, playing: bool) {
        self.emit(PLAYBACK_CHANGED, PlaybackChanged { playing });
        self.refresh_tray(self.app.state::<TrayStatus>().with_playing(playing));
    }
}
