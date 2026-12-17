//! Command-line flags, read on the first launch and on later launches, which the
//! single-instance plugin forwards to the running app.

use soundstarter_core::engine::Command;

use crate::reaction::Reaction;

/// Flag the autostart entry passes, so the app starts without a window.
pub const AUTOSTART_FLAG: &str = "--autostart";

/// What a launch asks the app to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Request {
    /// Show the settings window: a plain launch or `--settings`.
    OpenSettings,
    /// Keep running in the background without a window: `--autostart`.
    Background,
    /// Stop the sound that is playing: `--stop`.
    StopSound,
    /// Switch quiet mode on or off: `--toggle-quiet`.
    ToggleQuiet,
}

impl Request {
    /// What the app does for this request.
    pub fn reaction(self) -> Reaction {
        match self {
            Self::OpenSettings => Reaction::OpenSettings,
            Self::Background => Reaction::Nothing,
            Self::StopSound => Reaction::Engine(Command::StopSound),
            Self::ToggleQuiet => Reaction::Engine(Command::ToggleQuietMode),
        }
    }
}

/// Reads the flags of a launch. The first argument is the program path and is skipped.
/// Unknown arguments are ignored, since some systems add their own, and the last known
/// flag wins.
pub fn parse<I, S>(args: I) -> Request
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    args.into_iter()
        .skip(1)
        .filter_map(|arg| flag(arg.as_ref()))
        .last()
        .unwrap_or(Request::OpenSettings)
}

fn flag(arg: &str) -> Option<Request> {
    match arg {
        "--settings" => Some(Request::OpenSettings),
        AUTOSTART_FLAG => Some(Request::Background),
        "--stop" => Some(Request::StopSound),
        "--toggle-quiet" => Some(Request::ToggleQuiet),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plain_launch_opens_the_settings() {
        assert_eq!(parse(["soundstarter"]), Request::OpenSettings);
        assert_eq!(parse(Vec::<String>::new()), Request::OpenSettings);
    }

    #[test]
    fn known_flags_map_to_requests() {
        assert_eq!(parse(["app", "--settings"]), Request::OpenSettings);
        assert_eq!(parse(["app", "--autostart"]), Request::Background);
        assert_eq!(parse(["app", "--stop"]), Request::StopSound);
        assert_eq!(parse(["app", "--toggle-quiet"]), Request::ToggleQuiet);
    }

    #[test]
    fn the_program_path_is_never_a_flag() {
        assert_eq!(parse(["--stop"]), Request::OpenSettings);
    }

    #[test]
    fn requests_map_to_reactions() {
        assert_eq!(Request::OpenSettings.reaction(), Reaction::OpenSettings);
        assert_eq!(Request::Background.reaction(), Reaction::Nothing);
        assert_eq!(Request::StopSound.reaction(), Reaction::Engine(Command::StopSound));
        assert_eq!(Request::ToggleQuiet.reaction(), Reaction::Engine(Command::ToggleQuietMode));
    }

    #[test]
    fn unknown_arguments_are_ignored_and_the_last_flag_wins() {
        assert_eq!(parse(["app", "-psn_0_12345", "--stop", "extra"]), Request::StopSound);
        assert_eq!(parse(["app", "--stop", "--toggle-quiet"]), Request::ToggleQuiet);
    }
}
