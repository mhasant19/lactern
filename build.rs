//! Embeds the app's assets into the binary:
//!
//! 1. The icons listed in `data/resources.gresource.xml`, compiled into a
//!    GResource bundle, so the app icon shows even when running uninstalled.
//! 2. Every file under `web/`, described below.
//!
//! Generates `$OUT_DIR/web_assets.rs`, a sorted `&[(path, bytes)]` table that
//! the `lectern://app/` scheme handler serves from. Embedding (instead of
//! installing files under /usr/share) keeps the deb, the AppImage and a plain
//! `cargo run` identical and means the preview can never load a mismatched
//! asset version.

use std::fs;
use std::path::{Path, PathBuf};

fn main() {
    glib_build_tools::compile_resources(
        &["data"],
        "data/resources.gresource.xml",
        "lectern.gresource",
    );

    let web_dir = Path::new("web");
    println!("cargo::rerun-if-changed=web");

    let mut files = Vec::new();
    collect_files(web_dir, &mut files);
    files.sort();

    let mut table = String::from("&[\n");
    for file in &files {
        let key = file.strip_prefix(web_dir).unwrap().to_string_lossy();

        // Resolved against CARGO_MANIFEST_DIR when the crate compiles, not
        // written as an absolute path here: cargo does not rerun this script
        // when the project folder moves, so a baked-in path would go stale.
        table.push_str(&format!(
            "    ({key:?}, include_bytes!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/web/{key}\")).as_slice()),\n"
        ));
    }
    table.push(']');

    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("web_assets.rs");
    fs::write(out, table).unwrap();
}

/// Recursively lists regular files, skipping the vendor checksum manifest.
fn collect_files(dir: &Path, files: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();

        if path.is_dir() {
            collect_files(&path, files);
        } else if path.file_name().is_some_and(|name| name != "SHA256SUMS") {
            files.push(path);
        }
    }
}
