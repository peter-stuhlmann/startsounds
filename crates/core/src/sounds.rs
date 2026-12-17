//! Resolves sound sources to files.

use std::path::PathBuf;

use crate::model::SoundSource;
use crate::ports::SoundResolver;

/// Built-in sounds live in one folder; user files are used as they are.
#[derive(Debug, Clone)]
pub struct SoundLibrary {
    builtin_dir: PathBuf,
}

impl SoundLibrary {
    /// `builtin_dir` is the folder with the bundled WAV files.
    pub fn new(builtin_dir: PathBuf) -> Self {
        Self { builtin_dir }
    }
}

impl SoundResolver for SoundLibrary {
    fn resolve(&self, source: &SoundSource) -> PathBuf {
        match source {
            SoundSource::Builtin { id } => self.builtin_dir.join(id.file_name()),
            SoundSource::File { path } => path.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::BuiltinSound;

    #[test]
    fn resolves_builtin_and_user_files() {
        let library = SoundLibrary::new(PathBuf::from("res/sounds"));
        assert_eq!(
            library.resolve(&SoundSource::Builtin { id: BuiltinSound::Boing }),
            PathBuf::from("res/sounds").join("boing.wav")
        );
        assert_eq!(
            library.resolve(&SoundSource::File { path: "C:/x.mp3".into() }),
            PathBuf::from("C:/x.mp3")
        );
    }
}
