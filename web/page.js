// Preview runtime. Rust calls the functions on `window.markrust`; this script
// typesets math (KaTeX) and diagrams (Mermaid) inside the sanitized HTML and
// reports back through the `ready` script message handler once the page is
// fully laid out. PDF export waits for that message, which is what guarantees
// diagrams and fonts are complete before printing.
"use strict";

(() => {
  const root = () => document.getElementById("doc");

  // Rendering is async (Mermaid, font loading). Each update gets a number and
  // only the newest one may report "ready", so a slow render started before a
  // later keystroke can never announce stale content.
  let generation = 0;
  let lastHtml = "";
  let dark = false;

  // Replaces the document with `html` (already sanitized by Rust) and renders it.
  async function update(html) {
    lastHtml = html;
    const current = ++generation;
    const scrollY = window.scrollY;

    root().innerHTML = html;
    typesetMath();
    await renderDiagrams();
    await document.fonts.ready;

    if (current !== generation) return;
    window.scrollTo(0, scrollY);
    notifyReady(current);
  }

  // Switches light/dark styling. Mermaid bakes colours into its SVG, so the
  // diagrams are re-rendered from the last HTML.
  function setTheme(isDark) {
    if (dark === isDark) return notifyReady(generation);
    dark = isDark;
    document.documentElement.classList.toggle("dark", dark);
    update(lastHtml);
  }

  // Keeps the preview roughly aligned with the editor while typing.
  // ponytail: proportional scroll sync; drifts on documents with tall
  // diagrams. Upgrade path: map editor lines to heading offsets.
  function scrollToFraction(fraction) {
    const max = document.documentElement.scrollHeight - window.innerHeight;
    window.scrollTo(0, Math.max(0, max * fraction));
  }

  // Renders every comrak math node with KaTeX. Display math written as a
  // ```math fence arrives as <pre><code>; the <pre> is replaced so the
  // formula is not styled as a code block.
  function typesetMath() {
    for (const node of root().querySelectorAll("[data-math-style]")) {
      const displayMode = node.dataset.mathStyle === "display";
      const target = displayMode ? blockTarget(node) : node;
      katex.render(node.textContent, target, {
        displayMode,
        throwOnError: false,
        output: "htmlAndMathml",
      });
    }
  }

  // Replaces ```mermaid fences with Mermaid containers and renders them.
  // htmlLabels=false makes labels plain SVG <text> instead of HTML inside
  // <foreignObject>, which is what keeps them intact in exported PDFs.
  async function renderDiagrams() {
    const nodes = [];
    for (const code of root().querySelectorAll("pre > code.language-mermaid")) {
      const container = document.createElement("div");
      container.className = "mermaid";
      container.textContent = code.textContent;
      code.parentElement.replaceWith(container);
      nodes.push(container);
    }
    if (nodes.length === 0) return;

    mermaid.initialize({
      startOnLoad: false,
      securityLevel: "strict",
      theme: dark ? "dark" : "default",
      htmlLabels: false,
      flowchart: { htmlLabels: false },
    });
    await mermaid.run({ nodes, suppressErrors: true });
  }

  // Swaps a math node inside <pre> for a <div> so KaTeX renders into a block.
  function blockTarget(node) {
    const pre = node.parentElement;
    if (pre?.tagName !== "PRE") return node;
    const div = document.createElement("div");
    pre.replaceWith(div);
    return div;
  }

  function notifyReady(current) {
    window.webkit?.messageHandlers?.ready?.postMessage(current);
  }

  // In-page anchors (#heading, footnotes) would otherwise resolve against
  // <base> and navigate away, so they scroll here instead. All other links
  // reach the Rust navigation policy.
  document.addEventListener("click", (event) => {
    const link = event.target.closest?.('a[href^="#"]');
    if (!link) return;
    event.preventDefault();
    const id = decodeURIComponent(link.getAttribute("href").slice(1));
    document.getElementById(id)?.scrollIntoView({ behavior: "smooth" });
  });

  window.markrust = { update, setTheme, scrollToFraction };
})();
