//! SoundStarter app: tray icon, settings window and the engine thread.
//!
//! The modules at this level decide; [`shell`] only connects them to Tauri and the system.

mod cli;
mod hotkeys;
mod reaction;
mod requests;
mod shell;
mod tray;

pub use shell::run;
