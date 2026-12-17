//! The commands the settings window calls. They forward to [`crate::requests`] and run
//! anything that may block off the main thread.

use std::path::PathBuf;

use soundstarter_core::engine::Command;
use soundstarter_core::model::{BuiltinSoundInfo, Capabilities, Program, Settings, SoundSpec};
use soundstarter_core::runtime::RequestError;
use tauri::{AppHandle, Manager, Runtime, State};
use tauri_plugin_autostart::ManagerExt;

use crate::requests::{self, CommandError};
use crate::shell::AppState;
use crate::shell::shortcuts::Shortcuts;

type CommandResult<T> = Result<T, CommandError>;

/// Runs blocking work on the blocking thread pool.
async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
) -> CommandResult<T> {
    tauri::async_runtime::spawn_blocking(work).await.map_err(|_| RequestError::Unavailable.into())
}

#[tauri::command]
pub async fn get_settings(state: State<'_, AppState>) -> CommandResult<Settings> {
    let runtime = state.runtime.clone();
    Ok(blocking(move || runtime.settings()).await??)
}

#[tauri::command]
pub async fn save_settings<R: Runtime>(app: AppHandle<R>, settings: Settings) -> CommandResult<()> {
    blocking(move || {
        let state = app.state::<AppState>();
        requests::save_settings(&state.runtime, &state.hotkeys, &Shortcuts(&app), settings)
    })
    .await?
}

#[tauri::command]
#[allow(clippy::needless_pass_by_value, reason = "Tauri passes managed state by value")]
pub fn get_capabilities(state: State<'_, AppState>) -> Capabilities {
    state.capabilities.clone()
}

#[tauri::command]
pub fn list_builtin_sounds() -> Vec<BuiltinSoundInfo> {
    requests::builtin_sounds()
}

#[tauri::command]
pub async fn list_running_programs() -> CommandResult<Vec<Program>> {
    blocking(soundstarter_platform::running_programs).await
}

#[tauri::command]
pub async fn program_from_path(path: PathBuf) -> CommandResult<Program> {
    blocking(move || soundstarter_platform::program_from_path(&path))
        .await?
        .map_err(CommandError::unknown_program)
}

#[tauri::command]
pub async fn test_sound(state: State<'_, AppState>, sound: SoundSpec) -> CommandResult<()> {
    let runtime = state.runtime.clone();
    Ok(blocking(move || runtime.test_sound(sound)).await??)
}

#[tauri::command]
#[allow(clippy::needless_pass_by_value, reason = "Tauri passes managed state by value")]
pub fn stop_sound(state: State<'_, AppState>) {
    state.runtime.send(Command::StopSound);
}

#[tauri::command]
pub async fn get_autostart<R: Runtime>(app: AppHandle<R>) -> CommandResult<bool> {
    blocking(move || app.autolaunch().is_enabled()).await?.map_err(CommandError::autostart)
}

#[tauri::command]
pub async fn set_autostart<R: Runtime>(app: AppHandle<R>, enabled: bool) -> CommandResult<()> {
    blocking(move || {
        let autostart = app.autolaunch();
        if enabled { autostart.enable() } else { autostart.disable() }
    })
    .await?
    .map_err(CommandError::autostart)
}
