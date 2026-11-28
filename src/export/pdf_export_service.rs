//! PDF export through WebKitGTK's own printing.
//!
//! Printing the WebView (instead of converting HTML with another tool) means
//! the PDF is produced by the same engine that drew the preview: vector text
//! with embedded fonts, KaTeX glyphs and Mermaid SVG exactly as on screen.
//! GTK's "Print to File" backend writes the PDF without showing a dialog.

use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

use anyhow::{Result, anyhow};
use gtk::glib;
use webkit6::WebView;
use webkit6::prelude::*;

/// Receives the outcome of one export.
type ExportCallback = Box<dyn FnOnce(Result<()>)>;

/// Paper sizes offered in the export dialog, in display order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Paper {
    #[default]
    A4,
    Letter,
    Legal,
    A3,
    A5,
}

impl Paper {
    pub const ALL: [Paper; 5] = [Paper::A4, Paper::Letter, Paper::Legal, Paper::A3, Paper::A5];

    pub fn label(self) -> &'static str {
        match self {
            Paper::A4 => "A4",
            Paper::Letter => "US Letter",
            Paper::Legal => "US Legal",
            Paper::A3 => "A3",
            Paper::A5 => "A5",
        }
    }

    /// PWG/GTK paper name; also the value stored in the settings file.
    pub fn gtk_name(self) -> &'static str {
        match self {
            Paper::A4 => "iso_a4",
            Paper::Letter => "na_letter",
            Paper::Legal => "na_legal",
            Paper::A3 => "iso_a3",
            Paper::A5 => "iso_a5",
        }
    }

    pub fn from_gtk_name(name: &str) -> Option<Paper> {
        Paper::ALL
            .into_iter()
            .find(|paper| paper.gtk_name() == name)
    }
}

/// Allowed range for the body font size of exported PDFs, in points.
pub const FONT_SIZE_RANGE_PT: (f64, f64) = (6.0, 24.0);

/// Page layout for an export.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PdfOptions {
    pub paper: Paper,
    pub landscape: bool,
    pub margin_mm: f64,
    /// Body text size in points. Headings, code and math are sized relative
    /// to it, so they scale with it; Mermaid diagrams keep their own size.
    pub font_size_pt: f64,
}

impl Default for PdfOptions {
    fn default() -> Self {
        Self {
            paper: Paper::A4,
            landscape: false,
            margin_mm: 18.0,
            font_size_pt: 11.0,
        }
    }
}

/// Prints the WebView's current content to `target` as PDF and calls `done`
/// with the outcome. The caller must make sure the preview finished rendering
/// first (see `Preview::when_ready`).
pub fn export(
    view: &WebView,
    options: PdfOptions,
    target: &Path,
    done: impl FnOnce(Result<()>) + 'static,
) {
    log::info!("exporting PDF to {} with {options:?}", target.display());

    // The size only affects print styles, so it is applied just before
    // printing and does not change the on-screen preview.
    let size = format!("{}pt", options.font_size_pt);
    let args = glib::VariantDict::new(None);
    args.insert("size", size.as_str());

    let print_view = view.clone();
    let target = target.to_path_buf();
    view.call_async_javascript_function(
        "document.documentElement.style.setProperty('--print-font-size', size)",
        Some(&args.end()),
        None,
        None,
        None::<&gtk::gio::Cancellable>,
        move |result| match result {
            Ok(_) => print(&print_view, options, &target, done),
            Err(error) => done(Err(anyhow!("could not apply the PDF font size: {error}"))),
        },
    );
}

/// Runs the print operation once the print styles are in place.
fn print(
    view: &WebView,
    options: PdfOptions,
    target: &Path,
    done: impl FnOnce(Result<()>) + 'static,
) {
    let operation = webkit6::PrintOperation::new(view);
    operation.set_page_setup(&page_setup(options));
    operation.set_print_settings(&print_settings(target, options));

    // `finished` follows `failed` too, so the callback is taken by whichever
    // signal fires first and the other one becomes a no-op.
    let done: Rc<RefCell<Option<ExportCallback>>> = Rc::new(RefCell::new(Some(Box::new(done))));
    let target_name = target.display().to_string();

    let on_failed = done.clone();
    operation.connect_failed(move |_, error| {
        if let Some(done) = on_failed.take() {
            done(Err(anyhow!("printing to {target_name} failed: {error}")));
        }
    });
    let finished_target = target.display().to_string();
    operation.connect_finished(move |_| {
        if let Some(done) = done.take() {
            log::info!("exported PDF to {finished_target}");
            done(Ok(()));
        }
    });

    operation.print();
}

fn page_setup(options: PdfOptions) -> gtk::PageSetup {
    let setup = gtk::PageSetup::new();
    setup.set_paper_size(&gtk::PaperSize::new(Some(options.paper.gtk_name())));

    let orientation = match options.landscape {
        true => gtk::PageOrientation::Landscape,
        false => gtk::PageOrientation::Portrait,
    };
    setup.set_orientation(orientation);

    let margin = options.margin_mm;
    setup.set_top_margin(margin, gtk::Unit::Mm);
    setup.set_bottom_margin(margin, gtk::Unit::Mm);
    setup.set_left_margin(margin, gtk::Unit::Mm);
    setup.set_right_margin(margin, gtk::Unit::Mm);

    setup
}

/// Targets GTK's file print backend, which writes PDF to `output-uri`.
fn print_settings(target: &Path, options: PdfOptions) -> gtk::PrintSettings {
    let settings = gtk::PrintSettings::new();
    settings.set_printer("Print to File");
    settings.set(gtk::PRINT_SETTINGS_OUTPUT_FILE_FORMAT, Some("pdf"));

    let uri = glib::filename_to_uri(target, None).expect("export target is an absolute path");
    settings.set(gtk::PRINT_SETTINGS_OUTPUT_URI, Some(&uri));

    settings.set_paper_size(&gtk::PaperSize::new(Some(options.paper.gtk_name())));
    settings.set_orientation(match options.landscape {
        true => gtk::PageOrientation::Landscape,
        false => gtk::PageOrientation::Portrait,
    });

    settings
}
