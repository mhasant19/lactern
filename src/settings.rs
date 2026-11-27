//! User preferences persisted in `~/.config/markrust/settings.ini`.
//!
//! A GKeyFile is used instead of GSettings because GSettings needs a compiled
//! schema installed system-wide, which a plain `cargo run` or an AppImage
//! cannot provide. A missing or damaged file simply yields the defaults.

use std::path::PathBuf;

use anyhow::{Context, Result};
use gtk::glib;

use crate::export::{Paper, PdfOptions};

const PDF_GROUP: &str = "pdf";
const APP_GROUP: &str = "app";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Settings {
    /// Defaults pre-selected in the PDF export dialog.
    pub pdf: PdfOptions,
    /// Whether the "make markrust the default Markdown app" banner has been
    /// shown once; it is not shown again so the user is never nagged.
    pub default_app_prompt_shown: bool,
}

impl Settings {
    /// Loads settings, falling back to defaults for anything missing.
    pub fn load() -> Self {
        let file = glib::KeyFile::new();
        if let Err(error) = file.load_from_file(path(), glib::KeyFileFlags::NONE) {
            log::debug!("using default settings: {error}");
            return Self::default();
        }

        let defaults = PdfOptions::default();
        let paper = file
            .string(PDF_GROUP, "paper")
            .ok()
            .and_then(|name| Paper::from_gtk_name(&name));

        Self {
            pdf: PdfOptions {
                paper: paper.unwrap_or(defaults.paper),
                landscape: file
                    .boolean(PDF_GROUP, "landscape")
                    .unwrap_or(defaults.landscape),
                margin_mm: file
                    .double(PDF_GROUP, "margin_mm")
                    .unwrap_or(defaults.margin_mm),
            },
            default_app_prompt_shown: file
                .boolean(APP_GROUP, "default_app_prompt_shown")
                .unwrap_or(false),
        }
    }

    pub fn save(&self) -> Result<()> {
        let file = glib::KeyFile::new();
        file.set_string(PDF_GROUP, "paper", self.pdf.paper.gtk_name());
        file.set_boolean(PDF_GROUP, "landscape", self.pdf.landscape);
        file.set_double(PDF_GROUP, "margin_mm", self.pdf.margin_mm);
        file.set_boolean(
            APP_GROUP,
            "default_app_prompt_shown",
            self.default_app_prompt_shown,
        );

        let path = path();
        std::fs::create_dir_all(path.parent().expect("settings path has a parent"))?;
        file.save_to_file(&path)
            .with_context(|| format!("could not save {}", path.display()))?;

        log::info!("saved settings to {}", path.display());
        Ok(())
    }
}

fn path() -> PathBuf {
    glib::user_config_dir()
        .join("markrust")
        .join("settings.ini")
}
