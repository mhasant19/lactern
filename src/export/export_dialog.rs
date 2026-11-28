//! The "Export PDF" dialog: page size, orientation, margins and font size,
//! then a file chooser for the destination.

use std::path::{Path, PathBuf};

use adw::prelude::*;
use gtk::gio;

use super::{FONT_SIZE_RANGE_PT, Paper, PdfOptions};

/// What the user chose in the dialog.
pub struct ExportRequest {
    pub options: PdfOptions,
    pub target: PathBuf,
    /// "Remember as default" was switched on.
    pub remember: bool,
}

/// Presents the dialog over `parent`, pre-filled with `defaults`. `on_export`
/// runs only if the user confirms both the options and a file name.
pub fn present(
    parent: &impl IsA<gtk::Widget>,
    defaults: PdfOptions,
    source: Option<&Path>,
    on_export: impl Fn(ExportRequest) + 'static,
) {
    let form = Form::new(defaults);

    let export_button = gtk::Button::builder()
        .label("Export…")
        .css_classes(["suggested-action"])
        .build();
    let header = adw::HeaderBar::builder()
        .show_end_title_buttons(true)
        .build();
    header.pack_start(&export_button);

    let page = adw::PreferencesPage::new();
    page.add(&form.group);

    let content = adw::ToolbarView::new();
    content.add_top_bar(&header);
    content.set_content(Some(&page));

    let dialog = adw::Dialog::builder()
        .title("Export PDF")
        .content_width(420)
        .child(&content)
        .build();

    let suggested_name = pdf_file_name(source);
    let initial_folder = source.and_then(Path::parent).map(gio::File::for_path);
    export_button.connect_clicked(export_button_handler(
        &dialog,
        form,
        suggested_name,
        initial_folder,
        on_export,
    ));

    dialog.present(Some(parent));
}

/// Widgets of the options form.
struct Form {
    group: adw::PreferencesGroup,
    paper: adw::ComboRow,
    landscape: adw::SwitchRow,
    margin: adw::SpinRow,
    font_size: adw::SpinRow,
    remember: adw::SwitchRow,
}

impl Form {
    fn new(defaults: PdfOptions) -> Self {
        let labels: Vec<&str> = Paper::ALL.iter().map(|paper| paper.label()).collect();
        let paper = adw::ComboRow::builder()
            .title("Page size")
            .model(&gtk::StringList::new(&labels))
            .selected(
                Paper::ALL
                    .iter()
                    .position(|p| *p == defaults.paper)
                    .unwrap_or(0) as u32,
            )
            .build();

        let landscape = adw::SwitchRow::builder()
            .title("Landscape")
            .active(defaults.landscape)
            .build();
        let margin = adw::SpinRow::with_range(0.0, 50.0, 1.0);
        margin.set_title("Margins (mm)");
        margin.set_value(defaults.margin_mm);

        let (min_pt, max_pt) = FONT_SIZE_RANGE_PT;
        let font_size = adw::SpinRow::with_range(min_pt, max_pt, 0.5);
        font_size.set_title("Font size (pt)");
        font_size.set_subtitle("Body text; headings, code and math scale with it");
        font_size.set_digits(1);
        font_size.set_value(defaults.font_size_pt);

        let remember = adw::SwitchRow::builder()
            .title("Remember as default")
            .build();

        let group = adw::PreferencesGroup::new();
        for row in [
            paper.upcast_ref::<gtk::Widget>(),
            landscape.upcast_ref(),
            margin.upcast_ref(),
            font_size.upcast_ref(),
            remember.upcast_ref(),
        ] {
            group.add(row);
        }

        Self {
            group,
            paper,
            landscape,
            margin,
            font_size,
            remember,
        }
    }

    fn options(&self) -> PdfOptions {
        PdfOptions {
            paper: Paper::ALL[self.paper.selected() as usize],
            landscape: self.landscape.is_active(),
            margin_mm: self.margin.value(),
            font_size_pt: self.font_size.value(),
        }
    }
}

/// Builds the Export button handler: close the options dialog, then ask
/// where to save.
fn export_button_handler(
    dialog: &adw::Dialog,
    form: Form,
    suggested_name: String,
    initial_folder: Option<gio::File>,
    on_export: impl Fn(ExportRequest) + 'static,
) -> impl Fn(&gtk::Button) + 'static {
    let dialog = dialog.clone();
    let on_export = std::rc::Rc::new(on_export);

    move |button| {
        let options = form.options();
        let remember = form.remember.is_active();
        let parent = button.root().and_downcast::<gtk::Window>();
        dialog.close();

        let filter = gtk::FileFilter::new();
        filter.set_name(Some("PDF documents"));
        filter.add_mime_type("application/pdf");
        let filters = gio::ListStore::new::<gtk::FileFilter>();
        filters.append(&filter);

        let chooser = gtk::FileDialog::builder()
            .title("Export PDF")
            .initial_name(suggested_name.as_str())
            .filters(&filters)
            .modal(true)
            .build();
        if let Some(folder) = &initial_folder {
            chooser.set_initial_folder(Some(folder));
        }

        let on_export = on_export.clone();
        chooser.save(parent.as_ref(), None::<&gio::Cancellable>, move |result| {
            // Cancelling the chooser is not an error.
            let Some(target) = result.ok().and_then(|file| file.path()) else {
                return;
            };
            on_export(ExportRequest {
                options,
                target: with_pdf_extension(target),
                remember,
            });
        });
    }
}

/// `notes.md` → `notes.pdf`; untitled documents get `document.pdf`.
fn pdf_file_name(source: Option<&Path>) -> String {
    let stem = source
        .and_then(Path::file_stem)
        .map(|stem| stem.to_string_lossy().into_owned());
    format!("{}.pdf", stem.unwrap_or_else(|| "document".to_owned()))
}

fn with_pdf_extension(path: PathBuf) -> PathBuf {
    let has_pdf_extension = path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("pdf"));
    if has_pdf_extension {
        path
    } else {
        path.with_extension("pdf")
    }
}
