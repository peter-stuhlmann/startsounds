//! The settings window. It exists only while it is open: closing it frees the web view.

use tauri::{AppHandle, Manager, Runtime, WebviewUrl, WebviewWindowBuilder};

const LABEL: &str = "settings";
const TITLE: &str = "SoundStarter – Einstellungen";

/// Shows the settings window, creating it if needed, and brings it to the front.
pub fn show_settings<R: Runtime>(app: &AppHandle<R>) {
    if let Some(window) = app.get_webview_window(LABEL) {
        let shown =
            window.unminimize().and_then(|()| window.show()).and_then(|()| window.set_focus());
        if let Err(error) = shown {
            log::warn!("Einstellungsfenster nicht in den Vordergrund geholt: {error}");
        }
        return;
    }
    let built = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::default())
        .title(TITLE)
        .inner_size(820.0, 760.0)
        .min_inner_size(480.0, 520.0)
        .center()
        .focused(true)
        .build();
    if let Err(error) = built {
        log::error!("Einstellungsfenster nicht geöffnet: {error}");
    }
}
