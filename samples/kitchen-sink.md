---
title: Front matter is hidden
---

# markrust kitchen sink

Every feature the preview and PDF export must handle, in one file.

## Text

**Bold**, *italic*, ~~strike~~, `inline code`, <kbd>Ctrl</kbd>+<kbd>E</kbd>, a [link](https://gnome.org) and an autolink https://example.org.
Footnote reference[^note].

Unicode: café, naïve, Ελληνικά, Русский, العربية, 漢字かなカナ, 한국어, emoji 🎉🚀.

> A blockquote with **markup**.

## Lists

1. First
2. Second
   - Nested
- [x] Done task
- [ ] Open task

## Table

| Feature | Status | Notes |
|:--------|:------:|------:|
| Math    | ✅     | KaTeX |
| Mermaid | ✅     | SVG   |

## Code

```rust
fn main() {
    println!("Hello, markrust!");
}
```

## Math

Inline: $e^{i\pi} + 1 = 0$ and $`\alpha + \beta`$.

$$
\sum_{n=1}^{\infty} \frac{1}{n^2} = \frac{\pi^2}{6}
$$

```math
\int_0^1 x^2 \, dx = \frac{1}{3}
```

## Diagrams

```mermaid
flowchart TD
    A[Start] --> B{Decision}
    B -->|yes| C[Render]
    B -->|no| D[Edit]
```

```mermaid
sequenceDiagram
    Editor->>Preview: update(html)
    Preview-->>Editor: ready
```

## Image

![relative image](images/square.svg)

<details><summary>Raw HTML details</summary>Allowed by the sanitizer.</details>

<script>document.body.innerHTML = "sanitizer failed"</script>

[^note]: Footnotes render at the bottom.
