//! Reading and writing Markdown files on disk.

use std::path::Path;

use anyhow::{Context, Result};
use gtk::gio;
use gtk::prelude::*;

/// Contents of a file as read from disk.
pub struct LoadedDocument {
    pub text: String,
    /// True when the file was not valid UTF-8 and invalid bytes were replaced
    /// with U+FFFD. Saving such a document would rewrite those bytes, so the
    /// user is warned.
    pub had_invalid_utf8: bool,
}

/// Reads a Markdown file. Invalid UTF-8 is decoded lossily rather than
/// refused, so a stray Latin-1 byte does not make a file unreadable.
pub fn load(path: &Path) -> Result<LoadedDocument> {
    let bytes =
        std::fs::read(path).with_context(|| format!("could not read {}", path.display()))?;
    let had_invalid_utf8 = std::str::from_utf8(&bytes).is_err();
    let text = String::from_utf8_lossy(&bytes).into_owned();

    log::info!(
        "loaded {} ({} bytes, valid UTF-8: {})",
        path.display(),
        bytes.len(),
        !had_invalid_utf8
    );
    Ok(LoadedDocument {
        text,
        had_invalid_utf8,
    })
}

/// Writes `text` to `path` atomically: GIO writes a temporary file in the same
/// directory and renames it over the original, so a crash or full disk while
/// saving can never leave a truncated document behind.
pub fn save(path: &Path, text: &str) -> Result<()> {
    gio::File::for_path(path)
        .replace_contents(
            text.as_bytes(),
            None,
            false,
            gio::FileCreateFlags::NONE,
            None::<&gio::Cancellable>,
        )
        .with_context(|| format!("could not save {}", path.display()))?;

    log::info!("saved {} ({} bytes)", path.display(), text.len());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_then_load_round_trips_unicode() {
        let path = std::env::temp_dir().join(format!("markrust-test-{}.md", std::process::id()));
        let text = "# Título\n\n漢字 🎉 $\\alpha$\n";

        save(&path, text).unwrap();
        let loaded = load(&path).unwrap();
        std::fs::remove_file(&path).unwrap();

        assert_eq!(loaded.text, text);
        assert!(!loaded.had_invalid_utf8);
    }

    #[test]
    fn load_flags_invalid_utf8_instead_of_failing() {
        let path = std::env::temp_dir().join(format!("markrust-latin1-{}.md", std::process::id()));
        std::fs::write(&path, b"caf\xe9").unwrap();

        let loaded = load(&path).unwrap();
        std::fs::remove_file(&path).unwrap();

        assert_eq!(loaded.text, "caf\u{FFFD}");
        assert!(loaded.had_invalid_utf8);
    }
}
