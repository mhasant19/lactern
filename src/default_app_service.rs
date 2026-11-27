//! Registering markrust as the user's default Markdown application.
//!
//! Packages may not change a user's MIME defaults, so the app offers it
//! itself (banner on first launch, menu item afterwards). The setting goes to
//! the user's `~/.config/mimeapps.list` through GIO, exactly as if it had been
//! chosen in Files → Properties → Open With.

use anyhow::{Context, Result};
use gtk::gio;
use gtk::prelude::*;

use crate::APP_ID;

const MARKDOWN_TYPES: [&str; 2] = ["text/markdown", "text/x-markdown"];

/// The installed desktop entry, looked up among the registered Markdown
/// handlers; `None` when running from a source tree without one installed,
/// in which case there is nothing to make default.
fn app_info() -> Option<gio::AppInfo> {
    let desktop_id = format!("{APP_ID}.desktop");

    gio::AppInfo::all_for_type(MARKDOWN_TYPES[0])
        .into_iter()
        .find(|info| info.id().is_some_and(|id| id == desktop_id))
}

/// True if markrust is installed but not the default handler for Markdown.
pub fn can_become_default() -> bool {
    let Some(ours) = app_info() else { return false };

    let current = gio::AppInfo::default_for_type(MARKDOWN_TYPES[0], false);
    current.is_none_or(|current| current.id() != ours.id())
}

/// Makes markrust the default for every Markdown MIME type.
pub fn make_default() -> Result<()> {
    let info = app_info().context("markrust's desktop entry is not installed")?;

    for mime in MARKDOWN_TYPES {
        info.set_as_default_for_type(mime)
            .with_context(|| format!("could not make markrust the default for {mime}"))?;
    }

    log::info!("markrust is now the default application for {MARKDOWN_TYPES:?}");
    Ok(())
}
