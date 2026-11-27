//! Markdown to safe HTML conversion.
//!
//! Documents opened in markrust are untrusted input: a `.md` file downloaded
//! from anywhere may embed raw HTML. The preview runs JavaScript (KaTeX and
//! Mermaid), so any script smuggled into the document would run with the same
//! privileges. This module therefore always pipes comrak's output through
//! ammonia before it reaches the WebView.
//!
//! The output is an HTML *fragment* (no `<html>`/`<body>`); the preview page
//! inserts it into its own shell and typesets the math/diagram nodes.

use std::sync::LazyLock;

use ammonia::Builder;
use comrak::{Options, markdown_to_html};

/// Comrak options shared by every render. Built once because they never change.
static MARKDOWN_OPTIONS: LazyLock<Options<'static>> = LazyLock::new(markdown_options);

/// Sanitizer policy shared by every render.
static SANITIZER: LazyLock<Builder<'static>> = LazyLock::new(sanitizer);

/// Converts Markdown source into a sanitized HTML fragment.
///
/// Math is emitted as `data-math-style="inline|display"` elements and Mermaid
/// diagrams as `<pre><code class="language-mermaid">` blocks; the preview's
/// JavaScript turns those into typeset output.
pub fn markdown_to_safe_html(source: &str) -> String {
    let unsafe_html = markdown_to_html(source, &MARKDOWN_OPTIONS);

    SANITIZER.clean(&unsafe_html).to_string()
}

/// GitHub-flavoured Markdown plus math and front matter.
fn markdown_options() -> Options<'static> {
    let mut options = Options::default();

    let extension = &mut options.extension;
    extension.strikethrough = true;
    extension.table = true;
    extension.autolink = true;
    extension.tasklist = true;
    extension.footnotes = true;
    extension.header_id_prefix = Some(String::new());
    extension.front_matter_delimiter = Some("---".to_owned());

    // `$x$`, `$$x$$`, multi-line `$$` blocks, `` $`x`$ `` and ```math blocks.
    extension.math_dollars = true;
    extension.math_dollars_block = true;
    extension.math_code = true;

    // Raw HTML is passed through here and stripped down by the sanitizer, so
    // harmless tags such as <details> or <kbd> keep working.
    options.render.r#unsafe = true;

    options
}

/// Ammonia's default policy (no scripts, event handlers, styles or
/// `javascript:` URLs) extended with the markup comrak produces.
fn sanitizer() -> Builder<'static> {
    let mut builder = Builder::default();

    builder
        // Heading anchors and footnotes link to element ids; classes carry the
        // code language (`language-mermaid`) and footnote styling.
        .add_generic_attributes(["id", "class"])
        .add_generic_attributes(["data-math-style", "data-footnotes", "data-footnote-ref"])
        // Task list items are rendered as disabled checkboxes.
        .add_tags(["input"])
        .add_tag_attributes("input", ["type", "checked", "disabled"])
        .add_tag_attributes("a", ["aria-hidden"]);

    builder
}

#[cfg(test)]
mod tests {
    use super::markdown_to_safe_html;

    #[test]
    fn renders_gfm_tables_and_task_lists() {
        let html = markdown_to_safe_html("| a | b |\n|---|---|\n| 1 | 2 |\n\n- [x] done\n");

        assert!(html.contains("<table>"));
        assert!(html.contains("<td>1</td>"));
        assert!(html.contains(r#"type="checkbox""#));
        assert!(html.contains("checked"));
    }

    #[test]
    fn marks_inline_and_display_math_for_katex() {
        let html = markdown_to_safe_html("Inline $a^2$.\n\n$$\n\\sum_i x_i\n$$\n");

        assert!(html.contains(r#"<span data-math-style="inline">a^2</span>"#));
        assert!(html.contains(r#"data-math-style="display""#));
        assert!(html.contains(r"\sum_i x_i"));
    }

    #[test]
    fn keeps_mermaid_blocks_identifiable() {
        let html = markdown_to_safe_html("```mermaid\ngraph TD; A-->B\n```\n");

        assert!(html.contains(r#"<code class="language-mermaid">"#));
        // The arrow must stay escaped text so Mermaid reads the source, not HTML.
        assert!(html.contains("A--&gt;B"));
    }

    #[test]
    fn strips_scripts_and_event_handlers_from_raw_html() {
        let html = markdown_to_safe_html(
            "<script>alert(1)</script>\n\n<img src=\"x.png\" onerror=\"alert(2)\">\n\n[x](javascript:alert(3))\n",
        );

        assert!(!html.contains("<script"));
        assert!(!html.contains("onerror"));
        assert!(!html.contains("javascript:"));
    }

    #[test]
    fn keeps_relative_images_and_heading_anchors() {
        let html = markdown_to_safe_html("# Intro\n\n![diagram](images/a.png)\n");

        assert!(html.contains(r#"src="images/a.png""#));
        assert!(html.contains(r#"id="intro""#));
    }

    #[test]
    fn hides_front_matter() {
        let html = markdown_to_safe_html("---\ntitle: secret\n---\n\nBody\n");

        assert!(!html.contains("secret"));
        assert!(html.contains("Body"));
    }
}
