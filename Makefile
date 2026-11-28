# Developer and packaging entry points for lectern.
# Every target is a thin wrapper around cargo or standard install tools so the
# same commands work locally, in CI and for distro packagers (DESTDIR/PREFIX).

APP_ID      = io.github.mhasant19.Lectern
PREFIX     ?= /usr/local
BINDIR      = $(DESTDIR)$(PREFIX)/bin
DATADIR     = $(DESTDIR)$(PREFIX)/share

# Pinned web dependencies. Bump these, run `make vendor`, and commit the result.
KATEX_VERSION   = 0.19.1
MERMAID_VERSION = 12.3.0
VENDOR_DIR      = web/vendor

.PHONY: run build test lint fmt deb install uninstall vendor vendor-verify check-pdf clean

run:
	cargo run -- $(ARGS)

build:
	cargo build --release --locked

test:
	cargo test --locked

lint:
	cargo clippy --all-targets --locked -- -D warnings

fmt:
	cargo fmt

deb:
	cargo deb --locked

# Manual install. Also makes lectern the installing user's default Markdown
# app (skipped when DESTDIR is set, i.e. when building a distro package).
install: build
	install -Dm755 target/release/lectern $(BINDIR)/lectern
	install -Dm644 data/$(APP_ID).desktop $(DATADIR)/applications/$(APP_ID).desktop
	install -Dm644 data/$(APP_ID).metainfo.xml $(DATADIR)/metainfo/$(APP_ID).metainfo.xml
	install -Dm644 data/icons/hicolor/scalable/apps/$(APP_ID).svg $(DATADIR)/icons/hicolor/scalable/apps/$(APP_ID).svg
	install -Dm644 data/icons/hicolor/symbolic/apps/$(APP_ID)-symbolic.svg $(DATADIR)/icons/hicolor/symbolic/apps/$(APP_ID)-symbolic.svg
	@if [ -z "$(DESTDIR)" ]; then \
		gtk-update-icon-cache -qtf $(DATADIR)/icons/hicolor || true; \
		update-desktop-database -q $(DATADIR)/applications || true; \
		xdg-mime default $(APP_ID).desktop text/markdown text/x-markdown; \
	fi

uninstall:
	rm -f $(BINDIR)/lectern
	rm -f $(DATADIR)/applications/$(APP_ID).desktop
	rm -f $(DATADIR)/metainfo/$(APP_ID).metainfo.xml
	rm -f $(DATADIR)/icons/hicolor/scalable/apps/$(APP_ID).svg
	rm -f $(DATADIR)/icons/hicolor/symbolic/apps/$(APP_ID)-symbolic.svg

# Re-download the pinned KaTeX and Mermaid builds from npm and record their
# checksums. The output is committed so normal builds need no Node or network.
vendor:
	@tmp=$$(mktemp -d) && trap 'rm -rf "$$tmp"' EXIT && \
	cd "$$tmp" && \
	npm pack --silent katex@$(KATEX_VERSION) mermaid@$(MERMAID_VERSION) >/dev/null && \
	mkdir katex mermaid && \
	tar xzf katex-$(KATEX_VERSION).tgz -C katex && \
	tar xzf mermaid-$(MERMAID_VERSION).tgz -C mermaid && \
	cd "$(CURDIR)" && rm -rf $(VENDOR_DIR) && \
	mkdir -p $(VENDOR_DIR)/katex/fonts $(VENDOR_DIR)/mermaid && \
	cp "$$tmp"/katex/package/dist/katex.min.js "$$tmp"/katex/package/dist/katex.min.css $(VENDOR_DIR)/katex/ && \
	cp "$$tmp"/katex/package/dist/fonts/*.woff2 $(VENDOR_DIR)/katex/fonts/ && \
	cp "$$tmp"/katex/package/LICENSE $(VENDOR_DIR)/katex/LICENSE && \
	cp "$$tmp"/mermaid/package/dist/mermaid.min.js $(VENDOR_DIR)/mermaid/ && \
	cp "$$tmp"/mermaid/package/LICENSE $(VENDOR_DIR)/mermaid/LICENSE
	cd $(VENDOR_DIR) && find . -type f ! -name SHA256SUMS | sort | xargs sha256sum > SHA256SUMS

vendor-verify:
	cd $(VENDOR_DIR) && sha256sum --quiet -c SHA256SUMS

# Export the kitchen-sink sample and prove fonts are embedded, text (math,
# diagram labels, CJK) is extractable, the page size is A4 and the font size
# setting changes the output. Exports use their own settings folders under
# target/check-pdf (cleared by `cargo clean`), so the user's saved PDF
# defaults never affect the result.
CHECK_DIR = target/check-pdf

check-pdf:
	mkdir -p $(CHECK_DIR)/default/lectern $(CHECK_DIR)/large/lectern
	printf '[pdf]\n' > $(CHECK_DIR)/default/lectern/settings.ini
	printf '[pdf]\nfont_size_pt=18\n' > $(CHECK_DIR)/large/lectern/settings.ini
	XDG_CONFIG_HOME=$(CURDIR)/$(CHECK_DIR)/default cargo run --release -- --export-pdf samples/kitchen-sink.pdf samples/kitchen-sink.md
	pdffonts samples/kitchen-sink.pdf | awk 'NR>2 && $$(NF-4)!="yes" {print "not embedded: " $$0; bad=1} END {exit bad}'
	pdftotext samples/kitchen-sink.pdf - | grep -qF 'Decision' || (echo "mermaid label missing" && exit 1)
	pdftotext samples/kitchen-sink.pdf - | grep -qF '漢字' || (echo "CJK text missing" && exit 1)
	pdftotext samples/kitchen-sink.pdf - | grep -qF '∑' || (echo "math symbol missing" && exit 1)
	pdfinfo samples/kitchen-sink.pdf | grep -q '595.* x 841\|595.* x 842' || (echo "page is not A4" && exit 1)
	XDG_CONFIG_HOME=$(CURDIR)/$(CHECK_DIR)/large cargo run --release -q -- --export-pdf $(CHECK_DIR)/large.pdf samples/kitchen-sink.md
	normal=$$(pdfinfo samples/kitchen-sink.pdf | awk '/^Pages/ {print $$2}'); \
	large=$$(pdfinfo $(CHECK_DIR)/large.pdf | awk '/^Pages/ {print $$2}'); \
	test "$$large" -gt "$$normal" || (echo "font size had no effect ($$normal vs $$large pages)" && exit 1)
	@echo "PDF checks passed"

clean:
	cargo clean
	rm -f samples/*.pdf
