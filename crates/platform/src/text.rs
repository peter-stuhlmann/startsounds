//! Small string helpers shared by the platform adapters.

use std::path::Path;

/// Decodes a NUL-terminated UTF-16 buffer (as filled in by Win32 APIs).
pub fn from_wide_nul(buffer: &[u16]) -> String {
    let end = buffer.iter().position(|&unit| unit == 0).unwrap_or(buffer.len());
    String::from_utf16_lossy(&buffer[..end])
}

/// The file name of `path`, or an empty string.
pub fn file_name(path: &Path) -> String {
    path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default()
}

/// The file name of `path` without its extension, or an empty string.
pub fn file_stem(path: &Path) -> String {
    path.file_stem().map(|stem| stem.to_string_lossy().into_owned()).unwrap_or_default()
}

/// Whether `path` has the extension `wanted` (case-insensitive).
pub fn has_extension(path: &Path, wanted: &str) -> bool {
    path.extension().is_some_and(|extension| extension.eq_ignore_ascii_case(wanted))
}

/// Trims `text` and returns it unless it is empty.
pub fn non_empty(text: &str) -> Option<String> {
    let trimmed = text.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_wide_strings_up_to_the_terminator() {
        let mut buffer = [0u16; 8];
        for (slot, unit) in buffer.iter_mut().zip("Wörd".encode_utf16()) {
            *slot = unit;
        }
        assert_eq!(from_wide_nul(&buffer), "Wörd");
        let full: Vec<u16> = "abc".encode_utf16().collect();
        assert_eq!(from_wide_nul(&full), "abc");
    }

    #[test]
    fn splits_paths() {
        let path = Path::new("C:/Programme/Microsoft/WINWORD.EXE");
        assert_eq!(file_name(path), "WINWORD.EXE");
        assert_eq!(file_stem(path), "WINWORD");
        assert!(has_extension(path, "exe"));
        assert!(!has_extension(path, "app"));
        assert!(!has_extension(Path::new("noext"), "exe"));
        assert_eq!(file_name(Path::new("/")), "");
        assert_eq!(file_stem(Path::new("/")), "");
    }

    #[test]
    fn non_empty_trims() {
        assert_eq!(non_empty("  Word "), Some("Word".into()));
        assert_eq!(non_empty("   "), None);
    }
}
