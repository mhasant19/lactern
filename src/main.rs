//! markrust: a GNOME Markdown viewer and editor.
//!
//! Module map (see docs/architecture.md):
//! - `markdown`  Markdown → sanitized HTML (no GTK)
//! - `preview`   WebKitGTK view and its `markrust://` scheme
//! - `editor`    GtkSourceView editor
//! - `document`  reading/writing files
//! - `export`    PDF export dialog and printing
//! - `window`    one document window; `app` the application around them

mod app;
mod default_app_service;
mod document;
mod editor;
mod export;
mod markdown;
mod preview;
mod settings;
mod window;

/// Application ID; also the desktop file, icon and D-Bus name.
pub const APP_ID: &str = "io.github.mhasant19.Markrust";

fn main() -> gtk::glib::ExitCode {
    init_logging();
    app::run()
}

/// Global logger (`RUST_LOG=debug` for more detail) and a panic hook that
/// routes panics through it, so every failure ends up in one log stream.
fn init_logging() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();

    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        log::error!("panic: {info}");
        default_hook(info);
    }));
}
