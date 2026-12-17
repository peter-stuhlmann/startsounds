//! What the app does in response to a launch flag, a tray click or a shortcut.

use soundstarter_core::engine::Command;

#[derive(Debug, Clone, PartialEq)]
pub enum Reaction {
    /// Hand a command to the engine thread.
    Engine(Command),
    OpenSettings,
    Quit,
    Nothing,
}
