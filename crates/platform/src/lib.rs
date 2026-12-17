//! Operating system adapters of SoundStarter.
//!
//! Every supported system provides the same functions (see the re-exports below); the
//! modules without a `cfg` hold pure helpers that are compiled and tested everywhere.

pub mod app_bundle;
pub mod audio;
pub mod capability;
pub mod procfs;
pub mod text;

#[cfg(test)]
mod test_support;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(windows)]
mod win;

#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
compile_error!("SoundStarter unterstützt Windows, macOS und Linux.");

#[cfg(target_os = "linux")]
use linux as os;
#[cfg(target_os = "macos")]
use macos as os;
#[cfg(windows)]
use win as os;

pub use os::{capabilities, create_monitor, create_muter, program_from_path, running_programs};
