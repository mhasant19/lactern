//! The `markrust://` URI scheme that feeds the preview WebView.
//!
//! - `markrust://app/<path>` serves the page shell, scripts, styles and fonts
//!   compiled into the binary by `build.rs`.
//! - `markrust://doc/<path>` serves files relative to the open document's
//!   directory, so `![](images/a.png)` works, while anything outside that
//!   directory (`../`, absolute paths, symlinks leading out) is refused.
//!
//! The WebView never gets `file://` access, so this handler is the only way
//! the preview can read from disk.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use anyhow::{Context, Result, anyhow, ensure};
use gtk::{gio, glib};
use webkit6::{URISchemeRequest, WebContext};

pub const SCHEME: &str = "markrust";
pub const PAGE_URI: &str = "markrust://app/page.html";

/// Files under `web/`, keyed by their path relative to `web/` and sorted.
static WEB_ASSETS: &[(&str, &[u8])] = include!(concat!(env!("OUT_DIR"), "/web_assets.rs"));

/// Directory of the document shown in the preview; `None` before a file is open.
pub type DocumentDir = Rc<RefCell<Option<PathBuf>>>;

/// Registers the scheme on `context`. Must be called once per context,
/// before any WebView using it loads a `markrust://` URI.
pub fn register(context: &WebContext, document_dir: DocumentDir) {
    context.register_uri_scheme(SCHEME, move |request| {
        respond(request, &document_dir);
    });

    // Lets pages from the scheme use fonts/images across the app/doc hosts.
    let security = context
        .security_manager()
        .expect("web context has a security manager");
    security.register_uri_scheme_as_secure(SCHEME);
    security.register_uri_scheme_as_cors_enabled(SCHEME);
}

/// Entry point for every request: the single place where scheme errors are
/// logged and turned into a WebKit load error.
fn respond(request: &URISchemeRequest, document_dir: &DocumentDir) {
    let uri = request.uri().unwrap_or_default();

    let result = load(&uri, document_dir);
    match result {
        Ok((bytes, content_type)) => {
            let length = bytes.len() as i64;
            let stream = gio::MemoryInputStream::from_bytes(&bytes);
            request.finish(&stream, length, Some(&content_type));
        }
        Err(error) => {
            log::warn!("preview could not load {uri}: {error:#}");
            let mut error = glib::Error::new(gio::IOErrorEnum::NotFound, &format!("{error:#}"));
            request.finish_error(&mut error);
        }
    }
}

/// Resolves a `markrust://` URI to its bytes and MIME type.
fn load(uri: &str, document_dir: &DocumentDir) -> Result<(glib::Bytes, String)> {
    // GLib decodes percent-escapes in the parsed components.
    let parsed = glib::Uri::parse(uri, glib::UriFlags::NONE)?;
    let path = parsed.path().trim_start_matches('/').to_owned();

    let bytes = match parsed.host().as_deref() {
        Some("app") => glib::Bytes::from_static(find_asset(&path)?),
        Some("doc") => {
            let dir = document_dir
                .borrow()
                .clone()
                .context("no document is open")?;
            let file = resolve_document_file(&dir, &path)?;
            glib::Bytes::from_owned(std::fs::read(&file)?)
        }
        _ => return Err(anyhow!("unknown host")),
    };

    let (content_type, _uncertain) = gio::content_type_guess(Some(&path), Some(bytes.as_ref()));
    Ok((bytes, content_type.to_string()))
}

fn find_asset(path: &str) -> Result<&'static [u8]> {
    let index = WEB_ASSETS
        .binary_search_by(|(key, _)| (*key).cmp(path))
        .map_err(|_| anyhow!("no bundled asset {path}"))?;

    Ok(WEB_ASSETS[index].1)
}

/// Joins `relative` onto `dir` and refuses results that escape `dir` after
/// resolving `..` and symlinks.
fn resolve_document_file(dir: &Path, relative: &str) -> Result<PathBuf> {
    let root = dir.canonicalize()?;
    let file = root.join(relative).canonicalize()?;

    ensure!(
        file.starts_with(&root),
        "{relative} is outside the document directory"
    );
    ensure!(file.is_file(), "{relative} is not a file");

    Ok(file)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serves_files_next_to_the_document() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("samples");

        let file = resolve_document_file(&dir, "images/square.svg").unwrap();

        assert!(file.ends_with("samples/images/square.svg"));
    }

    #[test]
    fn refuses_paths_outside_the_document_directory() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("samples");

        assert!(resolve_document_file(&dir, "../Cargo.toml").is_err());
        assert!(resolve_document_file(&dir, "/etc/passwd").is_err());
    }

    #[test]
    fn bundles_the_page_and_its_dependencies() {
        for asset in [
            "page.html",
            "page.js",
            "vendor/katex/katex.min.js",
            "vendor/mermaid/mermaid.min.js",
        ] {
            assert!(find_asset(asset).is_ok(), "{asset} is not embedded");
        }
    }
}
