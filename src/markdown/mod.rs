//! Markdown parsing and HTML generation, independent of any UI toolkit.

mod render;

pub use render::markdown_to_safe_html;
