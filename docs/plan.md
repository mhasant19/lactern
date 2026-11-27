# markrust: plan

> **Status (2026-11-27):** milestones 2–6 and the deb part of 7 are done; see [architecture.md](architecture.md) for what was built. Changes from this plan:
> - The preview reports completion through the promise returned by `markrust.update` (`call_async_javascript_function`) instead of a script message handler.
> - There is no narrow-window breakpoint and no shortcuts window yet; the shortcuts are in tooltips and the README.
> - The deb has no post-install script, because dpkg triggers already refresh the desktop and icon caches.
> - Still open: rpm and AppImage packaging, and the AppImage spike.

A native GNOME Markdown viewer and editor written in Rust with **gtk4-rs + libadwaita + WebKitGTK 6**.
Files open rendered in view mode. A button or Ctrl+E switches to edit mode, which shows the source next to a live preview. It renders Mermaid diagrams and math, and exports clean PDFs (A4 by default, other page sizes available). It ships as .deb, .rpm, AppImage, or a manual build, and registers itself as the default Markdown app as well as an "Open With" entry.

---

## 1. Key decisions

| Concern | Choice | Why |
|---|---|---|
| UI toolkit | **gtk4-rs + libadwaita-rs** (`adw::Application`, `AdwToolbarView`, `AdwHeaderBar`, `AdwToastOverlay`, `AdwDialog`) | Real Adwaita widgets, so dark mode, accent colour, rounded corners, and adaptive layout come for free. |
| Preview | **WebKitGTK 6** (`webkit6` crate) `WebView` | The only practical engine on Linux that runs KaTeX + Mermaid and prints vector PDF. |
| Editor | **GtkSourceView 5** (`sourceview5` crate), `markdown` language, `Adwaita` / `Adwaita-dark` style schemes | A native editor: undo, search, line numbers, and spaces-for-tabs. It matches the theme automatically. |
| Markdown → HTML | **`comrak`** (GFM, tables, task lists, footnotes, `math_dollars`, front matter) | Fast and spec-compliant. It marks math spans so JS only has to typeset them. |
| Sanitising | **`ammonia`** on comrak output | `.md` files are untrusted input. Raw HTML must not be able to run scripts. |
| Math | **KaTeX**, vendored JS/CSS/fonts embedded in the binary | Works offline. Local fonts mean no missing glyphs (tofu) in the PDF. |
| Diagrams | **Mermaid**, vendored, `htmlLabels: false` | Labels become pure SVG `<text>` instead of `<foreignObject>`, which is the main cause of broken diagrams in PDFs. |
| Asset/file serving | Custom URI scheme **`markrust://`** registered on the `WebContext` | `/_assets/*` is served from bytes compiled into the binary, and everything else is resolved relative to the open document's directory only. Relative images work and the rest of the filesystem stays out of reach. |
| PDF export | **`webkit6::PrintOperation`** with `gtk::PrintSettings` (`output-file-format=pdf`, `output-uri`) and `gtk::PageSetup`, calling `print()` with no dialog | Vector PDF from the same engine that drew the screen, with embedded fonts and selectable text. |
| Settings | **`glib::KeyFile`** at `~/.config/markrust/settings.ini` | Holds the PDF defaults and "asked about default app". GSettings would need a compiled schema installed system-wide, which complicates the AppImage and manual install. |
| UI definition | Plain Rust builders, no Blueprint | Only one window and one dialog, so this avoids an extra build tool. |

**App ID:** `io.github.mhasant19.Markrust`.

**Minimum target:** libadwaita ≥ 1.5 (`AdwDialog`, `AdwAlertDialog`) and WebKitGTK 6 ≥ 2.42. That means Ubuntu 24.04+, Debian 13+, and Fedora 40+.

---

## 2. Layout

```
AdwApplicationWindow
└─ AdwToastOverlay
   └─ AdwToolbarView
      ├─ AdwHeaderBar
      │    title: AdwWindowTitle (file name / directory)
      │    start: [Open]
      │    end:   [≡ menu: Export PDF…, Keyboard Shortcuts, About] [✎ Edit toggle]
      ├─ AdwBanner  "Make markrust your default Markdown app?" [Make Default]
      └─ GtkPaned (horizontal)
           start: GtkScrolledWindow → sourceview5::View   (hidden in view mode)
           end:   webkit6::WebView                         (always)
```

- **View mode:** only the WebView is shown, at full width.
- **Edit mode** (Ctrl+E or `document-edit-symbolic` toggle): the editor appears on the left and the live preview on the right, split 50/50. Edits re-render after a 150 ms debounce through `glib::timeout_add_local_once`. The new HTML is swapped in with `evaluate_javascript("markrust.update(<json>)")` rather than `load_html`, so the preview keeps its scroll position and doesn't flicker. The preview scroll follows the editor's top visible heading.
- Below 700 px width (`AdwBreakpoint`), edit mode shows only the editor and gets a "Preview" toggle.
- An unsaved-changes dot appears in the title. Closing a modified document shows an `AdwAlertDialog` with Save, Discard, and Cancel.
- Dark mode: `adw::StyleManager::is_dark` → GtkSourceView scheme, a WebView `<html class="dark">` class, and the Mermaid theme. PDF output is always light.

**Shortcuts:** Ctrl+O open, Ctrl+S save, Ctrl+E toggle edit, Ctrl+Shift+E export PDF, Ctrl+W close, Ctrl+Q quit, Ctrl+plus/minus/0 zoom (WebView `zoom_level`), Ctrl+? shortcuts window.

---

## 3. Project structure

```
Cargo.toml
build.rs                 compile data/resources.gresource.xml (icons, CSS)
src/
  main.rs                adw::Application, HANDLES_OPEN, actions, accels
  window.rs              widgets, mode toggle, open/save, close guard
  render.rs              comrak + ammonia → HTML fragment  (pure, unit-tested)
  scheme.rs              markrust:// handler (embedded assets + doc-relative files)
  pdf.rs                 export dialog + PrintOperation
  settings.rs            KeyFile load/save
  default_app.rs         check/set default handler for text/markdown
web/                     embedded with include_bytes!
  page.html              shell: <meta charset=utf-8>, CSS, scripts, <main id=doc>
  page.js                markrust.update(html): set DOM → KaTeX → mermaid.run() → fonts.ready → signal "ready"
  page.css               reading typography (Adwaita Sans / Cantarell, Adwaita Mono), light/dark
  print.css              @media print rules
  vendor/katex/…         katex.min.js, katex.min.css, fonts/*.woff2
  vendor/mermaid.min.js
data/
  io.github.mhasant19.Markrust.desktop
  io.github.mhasant19.Markrust.metainfo.xml
  icons/hicolor/scalable/apps/io.github.mhasant19.Markrust.svg
  icons/hicolor/symbolic/apps/io.github.mhasant19.Markrust-symbolic.svg
samples/kitchen-sink.md  test document for every feature
Makefile
```

Vendored JS is pinned and fetched by `make vendor`, which downloads exact versions from npm and checks them against stored SHA-256 sums. The files are committed, so a normal build needs no Node and no network.

---

## 4. Rendering flow

1. Files → Open With / double-click, `markrust file.md`, or Ctrl+O → `adw::Application::open` → read the file as UTF-8. Invalid UTF-8 is decoded lossily and a toast warns about it.
2. `render::to_html(&str) -> String`: comrak, then ammonia. The ammonia allowlist keeps the classes comrak uses for math and code languages and allows relative `img src`.
3. The WebView loads `markrust://doc/_assets/page.html` once. The document's base path is set to `markrust://doc/`, which maps to the document's directory.
4. `page.js`: set `innerHTML` → `katex.render` on each math node → `mermaid.run({ nodes })` → `await document.fonts.ready` → post `ready` through a `UserContentManager` script message handler.
5. Navigation policy (`decide-policy`): links are never followed inside the WebView. `http(s)`/`mailto` links open with `gtk::UriLauncher`. Links to other `.md` files open in markrust. Anchor links scroll the page.
6. WebView hardening: JS is allowed only for the bundled scripts (strict CSP in `page.html`), there are no plugins, and `allow_file_access_from_file_urls` is off.

---

## 5. PDF export

**Dialog** (`AdwDialog`, opened from the menu or Ctrl+Shift+E):
- Page size (`AdwComboRow`): **A4 (default)**, Letter, Legal, A3, A5
- Orientation: Portrait / Landscape
- Margins (`AdwSpinRow`, mm): default 18
- "Remember as default" switch, which writes `settings.ini`
- [Export…] opens a `gtk::FileDialog` (save, `*.pdf` filter, defaults to `<docname>.pdf` next to the source)

**Export:** wait for the latest `ready` message, then build `gtk::PageSetup` (`gtk::PaperSize::new(Some("iso_a4"))` etc., orientation, margins in mm) and `gtk::PrintSettings` (`printer = "Print to File"`, `output-file-format = "pdf"`, `output-uri = file://…`), then `PrintOperation::new(&webview)`, `set_page_setup`, `set_print_settings`, `print()`. Show a toast on `finished` or `failed`, with an "Open" button that launches the PDF.

**Why there will be no encoding errors:**
1. Mermaid `htmlLabels: false` gives pure SVG text with no foreignObject.
2. KaTeX fonts are embedded and served locally, and printing waits for `document.fonts.ready`.
3. Printing waits for the `ready` message, so async Mermaid rendering is always finished.
4. All text is UTF-8 end to end (`<meta charset="utf-8">`), with the font stack `"Adwaita Sans", Cantarell, "Noto Sans", "Noto Sans CJK SC", "Noto Color Emoji", sans-serif`.
5. `print.css` hides nothing extra (the WebView only contains the document), forces light colours, puts `break-inside: avoid` on `svg`, `pre`, `.katex-display`, `table`, and `img`, and sets `max-width: 100%` on SVGs and images. Page size and margins come from `PageSetup`, not CSS, so the dialog choice always wins.

**Check:** export `samples/kitchen-sink.md`, then:
- `pdffonts out.pdf`: every font has `emb = yes`.
- `pdftotext out.pdf - | grep -F '∑'`: math, a Mermaid label, and a CJK line all extract.
- `pdfinfo out.pdf`: page size is 595×842 pt for A4.

These checks become a `make check-pdf` target.

---

## 6. Default app and Open With

- **Open With:** the `.desktop` file declares `MimeType=text/markdown;text/x-markdown;` and `Exec=markrust %U`, and the app sets `gio::ApplicationFlags::HANDLES_OPEN`. Every install method installs the `.desktop` file, so markrust is always listed under Open With.
- **Default app:** packages can't safely force a per-user default, and Debian/Fedora policy forbids editing user `mimeapps.list` from maintainer scripts. So:
  1. **First launch:** if `gio::AppInfo::default_for_type("text/markdown")` isn't markrust, show the `AdwBanner`. "Make Default" calls `app_info.set_as_default_for_type("text/markdown")` and `"text/x-markdown"`. The banner is dismissable, and the choice is remembered in `settings.ini`.
  2. **deb/rpm:** the post-install script only runs `update-desktop-database`. The packages don't set a system-wide default, because the system `mimeapps.list` is shared and a package can't own it. The per-user banner sets the actual default.
  3. **`make install`** also runs `xdg-mime default io.github.mhasant19.Markrust.desktop text/markdown text/x-markdown` for the installing user.
  4. The **AppImage** has no install step. The banner covers it, but the default only sticks if the AppImage is integrated (for example by Gear Lever) so a `.desktop` file exists. The README says so.

---

## 7. Packaging

| Target | Tool | Notes |
|---|---|---|
| `make deb` | **`cargo-deb`** (`[package.metadata.deb]`: assets = binary, desktop, metainfo, icons; `depends = "$auto"`) | `$auto` resolves to `libadwaita-1-0`, `libwebkitgtk-6.0-4`, and `libgtksourceview-5-0` via `dpkg-shlibdeps`. |
| `make rpm` | **`cargo-generate-rpm`** (`[package.metadata.generate-rpm]`, same assets, `auto-req`) | Build on Fedora, or in a Fedora container, for correct requires. |
| `make appimage` | **`linuxdeploy` + `linuxdeploy-plugin-gtk`** + `appimagetool` | ⚠ **Highest-risk item**, see below. |
| `make` / `make install` / `make uninstall` | `cargo build --release` + `install -Dm…` into `PREFIX` (default `/usr/local`), then `gtk-update-icon-cache`, `update-desktop-database`, `xdg-mime default` | Manual build. `DESTDIR` is supported so distro packagers can reuse it. |

**AppImage risk:** WebKitGTK starts helper processes (`WebKitWebProcess`, `WebKitNetworkProcess`) from a path compiled into the library, and sandboxes them with bubblewrap. Bundling it in an AppImage needs those paths redirected, and it breaks often. Plan: run a **spike in milestone 1** that builds a hello-world WebView AppImage and runs it on a clean Ubuntu 24.04 and Fedora VM. If it can't be made reliable, the fallback is an AppImage that bundles everything except WebKitGTK and lists `webkitgtk-6.0` as a host requirement in the README. (Flatpak is the GNOME-native answer to this problem. It is not in scope unless you want it.)

**Build prerequisites on this machine (Ubuntu 26.04)**, none of which are installed yet:
```
sudo apt install libgtk-4-dev libadwaita-1-dev libwebkitgtk-6.0-dev \
                 libgtksourceview-5-dev pkg-config poppler-utils
cargo install cargo-deb cargo-generate-rpm
```
Fedora equivalents: `gtk4-devel libadwaita-devel webkitgtk6.0-devel gtksourceview5-devel`.

---

## 8. Milestones

Each milestone ends with something runnable.

1. **Scaffold + AppImage spike:** `cargo new`, deps (`gtk4`, `libadwaita` with feature `v1_5`, `webkit6`, `sourceview5`, `comrak`, `ammonia`), an empty `AdwApplicationWindow` with a WebView showing "hello", and the AppImage spike. *Check:* the window runs, and the spike result decides the AppImage strategy.
2. **Render pipeline:** `render.rs`, `scheme.rs`, `page.html`/`page.js`, open from argv/Files. *Check:* one `cargo test` file asserting GFM tables, `$x$`/`$$…$$` math spans, mermaid blocks, stripped `<script>`/`onclick`, and kept relative `img`.
3. **Math + Mermaid + theming:** vendored KaTeX/Mermaid, dark mode sync, the `kitchen-sink.md` sample (tables, task lists, code, inline/display math, flowchart/sequence/gantt, CJK, emoji, relative image).
4. **Edit mode:** GtkSourceView, GtkPaned side-by-side live preview, Ctrl+E, atomic save (temp file + rename in the same directory), unsaved guard, breakpoint.
5. **PDF export:** dialog with page size, orientation, and margins, plus `PrintOperation` and `settings.ini`. *Check:* `make check-pdf`, and repeat with Letter/landscape.
6. **Default app:** `.desktop`, metainfo, icons, banner, `xdg-mime` in `make install`. *Check:* on a fresh user, double-clicking `.md` in Files opens markrust after "Make Default", and markrust appears under Open With before that.
7. **Packaging:** cargo-deb, cargo-generate-rpm, AppImage, Makefile. *Check:* install each package in a clean Ubuntu 24.04 / Fedora container or VM, open a `.md` file, and export a PDF.

---

## 9. Out of scope for v1

Tabs or multiple documents in one window (each file opens its own window instead), file sidebar, live reload on external change, custom CSS themes, Flatpak, HTML/DOCX export, spell-check, non-Linux platforms.

## 10. Remaining open questions

1. AppImage: if the spike fails, is "requires host WebKitGTK 6" acceptable, or should Flatpak be added?
