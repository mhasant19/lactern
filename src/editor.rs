//! The Markdown source editor (GtkSourceView 5).
//!
//! The buffer is the single source of truth for the document text and its
//! modified flag; the window reads both from here rather than keeping copies.

use gtk::prelude::*;
use sourceview5::prelude::*;

#[derive(Clone)]
pub struct Editor {
    scroller: gtk::ScrolledWindow,
    buffer: sourceview5::Buffer,
}

impl Editor {
    pub fn new() -> Self {
        let language = sourceview5::LanguageManager::default().language("markdown");
        let buffer = sourceview5::Buffer::builder()
            .highlight_syntax(true)
            .build();
        buffer.set_language(language.as_ref());

        let view = sourceview5::View::builder()
            .buffer(&buffer)
            .monospace(true)
            .wrap_mode(gtk::WrapMode::WordChar)
            .show_line_numbers(true)
            .highlight_current_line(true)
            .auto_indent(true)
            .insert_spaces_instead_of_tabs(true)
            .tab_width(4)
            .top_margin(12)
            .bottom_margin(12)
            .left_margin(8)
            .right_margin(12)
            .build();

        let scroller = gtk::ScrolledWindow::builder()
            .child(&view)
            .hexpand(true)
            .vexpand(true)
            .build();

        Self { scroller, buffer }
    }

    pub fn widget(&self) -> &gtk::ScrolledWindow {
        &self.scroller
    }

    pub fn text(&self) -> String {
        let (start, end) = self.buffer.bounds();
        self.buffer.text(&start, &end, true).into()
    }

    /// Replaces the content without creating an undo step and marks it unmodified.
    pub fn load_text(&self, text: &str) {
        self.buffer.begin_irreversible_action();
        self.buffer.set_text(text);
        self.buffer.end_irreversible_action();
        self.buffer.place_cursor(&self.buffer.start_iter());
        self.buffer.set_modified(false);
    }

    pub fn is_modified(&self) -> bool {
        self.buffer.is_modified()
    }

    pub fn mark_saved(&self) {
        self.buffer.set_modified(false);
    }

    pub fn focus(&self) {
        if let Some(view) = self.scroller.child() {
            view.grab_focus();
        }
    }

    /// Follows the libadwaita light/dark style with GtkSourceView's matching schemes.
    pub fn set_dark(&self, dark: bool) {
        let name = if dark { "Adwaita-dark" } else { "Adwaita" };
        let scheme = sourceview5::StyleSchemeManager::default().scheme(name);
        self.buffer.set_style_scheme(scheme.as_ref());
    }

    pub fn connect_changed(&self, callback: impl Fn() + 'static) {
        self.buffer.connect_changed(move |_| callback());
    }

    pub fn connect_modified_changed(&self, callback: impl Fn(bool) + 'static) {
        self.buffer
            .connect_modified_changed(move |buffer| callback(buffer.is_modified()));
    }

    /// Reports the scroll position as a fraction (0 = top, 1 = bottom).
    pub fn connect_scrolled(&self, callback: impl Fn(f64) + 'static) {
        self.scroller
            .vadjustment()
            .connect_value_changed(move |adjustment| {
                let range = adjustment.upper() - adjustment.page_size() - adjustment.lower();
                if range > 0.0 {
                    callback((adjustment.value() - adjustment.lower()) / range);
                }
            });
    }
}
