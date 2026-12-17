//! Platform-independent core of SoundStarter.
//!
//! The [`engine::Engine`] decides what happens (pure, no I/O); the [`runtime::Runtime`]
//! runs it on its own thread and carries out its effects through the traits in [`ports`].

pub mod engine;
pub mod model;
pub mod notice;
pub mod ports;
pub mod process;
pub mod runtime;
pub mod settings_store;
pub mod sounds;
pub mod timeline;
pub mod validation;
