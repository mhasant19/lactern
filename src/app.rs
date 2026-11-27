//! Application lifecycle: command line, opening files, app-wide actions.
//!
//! Usage:
//!   markrust [FILE…]                         open each file in its own window
//!   markrust --export-pdf OUT.pdf FILE.md    render FILE.md to OUT.pdf and exit
//!
//! The export mode uses the saved PDF defaults (A4 unless changed) and exists
//! so PDF output can be checked from scripts (`make check-pdf`).

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use adw::prelude::*;
use gtk::{gio, glib};

use crate::APP_ID;
use crate::settings::Settings;
use crate::window::MarkrustWindow;

pub fn run() -> glib::ExitCode {
    let app = adw::Application::builder()
        .application_id(APP_ID)
        .flags(gio::ApplicationFlags::HANDLES_OPEN)
        .build();

    let export_target: Rc<RefCell<Option<PathBuf>>> = Rc::default();
    add_command_line_options(&app, export_target.clone());

    app.connect_activate(|app| MarkrustWindow::new(app).present());
    app.connect_open(move |app, files, _| on_open(app, files, &export_target));
    app.connect_startup(add_app_actions);

    app.run()
}

fn add_command_line_options(app: &adw::Application, export_target: Rc<RefCell<Option<PathBuf>>>) {
    app.add_main_option(
        "export-pdf",
        glib::Char::from(0),
        glib::OptionFlags::NONE,
        glib::OptionArg::Filename,
        "Export the given Markdown file to this PDF path and exit",
        Some("OUT.pdf"),
    );

    app.connect_handle_local_options(move |app, options| {
        let target: Option<PathBuf> = options.lookup("export-pdf").ok().flatten();
        if let Some(target) = target {
            // Export runs in this process, never forwarded to a running instance.
            app.set_flags(app.flags() | gio::ApplicationFlags::NON_UNIQUE);
            *export_target.borrow_mut() = std::path::absolute(target).ok();
        }
        std::ops::ControlFlow::Continue(())
    });
}

fn on_open(
    app: &adw::Application,
    files: &[gio::File],
    export_target: &Rc<RefCell<Option<PathBuf>>>,
) {
    let paths: Vec<PathBuf> = files.iter().filter_map(|file| file.path()).collect();

    match export_target.take() {
        Some(target) => export_and_quit(app, &paths, target),
        None => {
            for path in &paths {
                MarkrustWindow::open_in_new_window(app, path);
            }
        }
    }
}

fn export_and_quit(app: &adw::Application, paths: &[PathBuf], target: PathBuf) {
    let [source] = paths else {
        log::error!("--export-pdf needs exactly one Markdown file");
        return;
    };

    // The window stays open until printing ends; this hold keeps the app
    // alive meanwhile and is released before quitting.
    let hold = app.hold();
    let window = MarkrustWindow::open_in_new_window(app, source);
    let app = app.clone();

    window.export_pdf(Settings::load().pdf, target.clone(), move |result| {
        match result {
            Ok(()) => log::info!("wrote {}", target.display()),
            Err(error) => {
                log::error!("{error:#}");
                eprintln!("markrust: {error:#}");
                std::process::exit(1);
            }
        }
        drop(hold);
        app.quit();
    });
}

fn add_app_actions(app: &adw::Application) {
    let quit = gio::ActionEntry::builder("quit")
        .activate(|app: &adw::Application, _, _| app.quit())
        .build();
    let about = gio::ActionEntry::builder("about")
        .activate(|app: &adw::Application, _, _| show_about(app))
        .build();

    app.add_action_entries([quit, about]);
    app.set_accels_for_action("app.quit", &["<Control>q"]);
}

fn show_about(app: &adw::Application) {
    let dialog = adw::AboutDialog::builder()
        .application_name("Markrust")
        .application_icon(APP_ID)
        .version(env!("CARGO_PKG_VERSION"))
        .developer_name("mhasant19")
        .license_type(gtk::License::Gpl30)
        .comments("View, edit and export Markdown with math and diagrams")
        .build();

    dialog.present(app.active_window().as_ref());
}
