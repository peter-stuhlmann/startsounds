// No console window on Windows in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::process::ExitCode;

fn main() -> ExitCode {
    match soundstarter_lib::run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            log::error!("SoundStarter konnte nicht starten: {error}");
            ExitCode::FAILURE
        }
    }
}
