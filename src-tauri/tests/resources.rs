//! The bundled resources match what the app expects.

use std::fs;
use std::path::Path;

use soundstarter_core::model::BuiltinSound;

#[test]
fn every_builtin_sound_is_bundled_as_wav() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("resources").join("sounds");
    for sound in BuiltinSound::ALL {
        let bytes = fs::read(dir.join(sound.file_name())).expect("sound file exists");
        assert_eq!(&bytes[0..4], b"RIFF", "{sound:?}");
        assert_eq!(&bytes[8..12], b"WAVE", "{sound:?}");
        assert!(bytes.len() > 44_100, "{sound:?} lasts at least half a second");
    }
}
