# TEXTOF

TEXTOF converts Markdown into clean, styled, self-contained HTML documents. It
is meant for documentation, reports, and other text-heavy work that would
otherwise end up in an office suite.

The project contains a command-line converter and a desktop editor:

- **`textof-cli`** — render one Markdown file from the terminal.
- **`textof-gui`** — edit Markdown with syntax highlighting, configurable fonts
  and colors, and an **Open in browser** preview that renders the current
  document to a temporary HTML file.
- **`textof-backend`** — shared comrak renderer, page assembly, asset manager,
  and error types.

## Features

- GitHub Flavored Markdown through [comrak](https://github.com/kivikakk/comrak):
  tables, task lists, strikethrough, autolinks, footnotes, description lists,
  sub/superscript, and raw HTML.
- Self-contained HTML output: CSS is embedded into the document, so one file is
  enough to share, print, or archive.
- CSS styles selected by name: `gost-2017`, `school-project`, `github`, and
  `dark` are installed on first use. Adding another style is just dropping a
  `.css` file into the assets directory.
- Paginated HTML: a line containing only `---` starts a new page, each page is
  an A4-like sheet, headings generate a table of contents, and every page after
  the title page is numbered.
- Mermaid charts: a fenced ` ```mermaid ` block becomes an image served by
  [mermaid.ink](https://mermaid.ink), with no local JavaScript runtime needed.
- Built-in template and style sheets compiled into the binary, so a fresh
  installation works offline.
- A responsive editor: file dialogs and disk I/O run on worker threads, and the
  editor highlights Markdown as you type.
- Explicit error handling with actionable messages and documented exit codes.

## Workspace layout

```text
textof/
├── Cargo.toml
├── docs/
│   └── SPEC.md               # historical project brief
├── examples/
│   ├── pages.md              # pagination and title-page sample
│   └── showcase.md           # bilingual tour of every supported construct
├── textof-backend/
│   ├── assets/               # embedded template, paginator, and CSS styles
│   └── src/
│       ├── assets.rs         # discovery, refresh, health checks
│       ├── error.rs          # TextofError and Result
│       ├── lib.rs
│       ├── render.rs         # Markdown -> HTML and page assembly
│       ├── title_page.rs     # front-matter title page parsing
│       └── tests/
├── textof-cli/
│   └── src/main.rs
└── textof-gui/
    └── src/
        ├── app.rs            # window, menus, file tasks, editor
        ├── highlight.rs      # Markdown syntax highlighting
        ├── language.rs       # interface strings and language selection
        ├── main.rs
        ├── settings.rs       # themes, fonts, and editor palettes
        └── tests/
```

## Requirements

- Rust 1.88 or newer (edition 2024 plus let-chains).
- Linux, macOS, or Windows. The GUI uses `eframe`/`egui` and an OpenGL or
  WebGL-capable graphics stack.
- For the GUI file dialogs on Linux, an XDG desktop portal implementation is
  recommended (`xdg-desktop-portal` plus the portal for your desktop).

## Quick start

Build everything:

```shell
cargo build --workspace
```

For a compact optimized build:

```shell
cargo build --release --workspace
```

The release profile favours binary size (`opt-level = "s"`, thin LTO, one
codegen unit) but keeps the default unwinding panic strategy and function
symbols, so a crash in a background task is contained and its backtrace stays
readable.

### CLI

```shell
# Render input.md to input.html using the default style
cargo run -p textof-cli -- input.md

# Choose a style, a document language, and an output path
cargo run -p textof-cli -- input.md --style gost-2017 --lang en --output output.html

# Inspect the installation and list installed styles (does not install anything)
cargo run -p textof-cli -- --health
```

Flags:

| Flag | Description |
|---|---|
| `--style <STYLE>` | Style name from the assets directory. Default: `gost-2017`. |
| `--lang <LANG>` | Document language for the `<html lang>` attribute and the contents heading. Default: `ru`. |
| `--output <FILE>` | Output HTML file. Default: the input name with `.html`. |
| `--health` | Inspect the template and styles without changing the installation. |

Conversions exit with code `1` when they fail. A health check that completes but
finds a broken setup exits with code `2`.

### GUI

```shell
cargo run -p textof-gui
```

The window has a menu bar, one highlighted Markdown editor, and no embedded
preview pane. The interface opens in Russian and can be switched to English in
**Настройки → Язык** (or **Settings → Language** after switching). Menu names
below are given in English. The editor starts with the bilingual
[`examples/showcase.md`](examples/showcase.md) tour; **File → New** replaces it
with the short CommonMark starter template.

- **File** — **New** (starts an in-memory document with a CommonMark example),
  **Open**, and **Save**. Saving an untitled document asks for a path; opening,
  saving, and file dialogs run on a background thread so the window stays
  responsive.
- **Open in browser** — renders the current buffer with the default style and
  the selected language into a temporary HTML file, then opens that file in the
  default browser.
- **Settings** — **Language** (Russian or English; it also selects the browser
  preview language), **App scale** (75–200%, applied when you press **Apply**),
  **Font** (a searchable list of installed system fonts, with built-in
  Monospace and Proportional first), **Font size** (10–52 pt), **App theme**
  (System, Light, or Dark, applied to the whole window), and **Editor colors**
  (Follow app theme, Light, Dark, Sepia, or Solarized Dark).

Installed fonts are discovered with `fontdb` the first time the font picker is
opened, on a background thread. The chosen font file is loaded into egui on
demand, so only fonts you actually pick use extra memory.

The **App scale** menu keeps an explicit **Apply** button: the slider changes
the pending value, but the window is not resized until you confirm it.

Editor colors are independent of the app theme, so the menus can stay light
while the editor is dark, and vice versa.

## How rendering works

`textof-backend` parses Markdown with comrak, applies GFM options, rewrites
Mermaid code blocks into `<figure><img …></figure>` fragments, and embeds the
chosen style sheet into the HTML template. The result is a complete document:

```text
Markdown + style CSS + template.html  ->  one self-contained .html file
```

### Pages, title page, and contents

The generated document is split into A4-like pages by
`textof-backend/src/render.rs`:

- A line containing only `---`, surrounded by blank lines and outside fenced
  code blocks, starts a new page. The separator itself is not rendered, and a
  setext heading underline such as `Title` followed by `---` is left alone.
- A leading `---` block becomes the title page. It is always the first page,
  counted as page 1, but its number is not printed. Recognised keys are
  `author`, `student`, `supervisor`, `place`, `conference` (also
  `conference name` or `conference_name`), and `topic`; other keys are ignored.
  English keys always work. With `--lang ru` the localised keys `автор`,
  `ученик`, `руководитель`, `место`, `конференция`, and `тема` work too. Repeat
  `author`, `student`, or `supervisor` to print several lines; other repeated
  keys keep the last value. Field values accept inline Markdown such as
  emphasis, links, and inline code; raw HTML is escaped.
- Headings generate a table of contents with links and page numbers. When the
  document has at least one heading, the contents page is inserted directly
  after the title page. Its heading follows the document language: `ru`
  (the default) uses `Содержание`, `en` uses `Contents`, and unknown languages
  fall back to English.
- Every page after the title page gets a footer number. The same visible footer
  is printed, so the numbers in an opened document and its PDF agree.
- Content taller than one sheet continues onto additional sheets. The generated
  HTML carries a small inline script
  (`textof-backend/assets/paginator.js`) that moves the overflow, renumbers the
  page footers, and corrects the contents page numbers. The split sheets are
  also what the browser prints, so the contents and the PDF stay in agreement.
  Without JavaScript a sheet simply grows and printing still uses the browser's
  native pagination.

```markdown
---
author: Ivan Petrov
author: Anna Petrova
place: Moscow
conference: RustConf 2026
topic: Markdown to HTML
---

# Introduction

First page of content.

---

# Methods

Second page of content.
```

[`examples/pages.md`](examples/pages.md) is a complete pagination sample.
[`examples/showcase.md`](examples/showcase.md) is the bilingual tour shown at
GUI startup; it covers headings, inline formatting, lists, tables, footnotes,
code blocks, raw HTML, math, and the Mermaid diagram types.

### Charts

Use a fenced code block with the `mermaid` info string:

````markdown
```mermaid
graph LR
    Markdown --> TEXTOF --> HTML
```
````

The generated HTML points at `https://mermaid.ink/svg/<base64>`. Rendering the
chart therefore requires network access in the browser; the Markdown itself is
still converted offline.

### HTML template

The template lives in the assets directory and supports these placeholders:

| Placeholder | Replaced with |
|---|---|
| `{{lang}}` | Document language (`--lang`; default `ru`). |
| `{{generator}}` | `TEXTOF <version>`. |
| `{{title}}` | Escaped document title. |
| `{{style_name}}` | Escaped style name. |
| `{{css}}` | Full contents of the selected style sheet. |
| `{{content}}` | Rendered Markdown body. |

The template wraps the generated pages in
`<main class="textof-pages" id="textof-root">`. Each generated page keeps its
own `.textof-document` wrapper for the style sheet's typography and padding.

### Styles

Built-in document styles:

| Style | Description |
|---|---|
| `gost-2017` | GOST 7.32-inspired reports with Times New Roman 14 pt, 1.5 spacing, and 30/15/20/20 mm margins. |
| `school-project` | School No. 556 research project requirements: 30/10/20/20 mm margins, 1.25 cm paragraph indent, centred section headings, and GOST-style tables and figures. |
| `github` | GitHub-flavoured documentation for README files and online reports. |
| `dark` | Low-light documentation for reading and presenting. |

`school-project` also provides optional helper classes for title pages,
structural headings, table and figure captions, appendices, bibliographies,
and explicit page breaks; see the comment at the top of the style sheet.

A style is a plain CSS file in the assets directory. Its name is the file stem:

```text
~/.local/share/textof/assets/report.css  ->  --style report
```

Style sheets control the typography and the text area inside each generated
sheet. The sheet itself (A4 size, background, shadow, and page margins) belongs
to the built-in page layout, so a style should not set `width` or `margin` on
`.textof-document`, and should not set `@page` margins. The `.textof-document`
padding is used for both the screen sheet and the printed page, so screen and
print share one text area:

```css
.textof-document { padding: 20mm 15mm; }
.textof-document h1 { color: #1f4e79; }
```

Only ASCII letters, digits, `-`, and `_` are accepted in style names. This
prevents path traversal outside the assets directory.

## Assets

TEXTOF stores user-editable assets in the platform data directory:

| Platform | Default location |
|---|---|
| Linux | `~/.local/share/textof/assets/` |
| macOS | `~/Library/Application Support/textof/assets/` |
| Windows | `%APPDATA%\textof\assets\` |

The directory is created automatically before the first render. The built-in
template and style sheets are refreshed from the binary whenever their content
changes, so a missing or edited copy of a built-in file is restored on the next
render. Custom styles (any other `.css` file) are never touched.

`--health` is read-only: it reports missing files instead of installing them, so
a broken installation can be diagnosed.

Set `TEXTOF_ASSETS_DIR` to override the assets directory; this is useful for
portable installs and tests.

## Error handling

All fallible backend functions return `textof_backend::Result<T>`, backed by
`TextofError`. The enum distinguishes:

- missing platform data directories;
- filesystem failures with the affected path and operation;
- unknown or unsafe style names;
- missing templates or styles;
- Markdown rendering failures.

The CLI prints errors to stderr and uses non-zero exit codes. The GUI currently
prints file-operation failures to stderr; there is no status bar or error
surface yet.

## Development

```shell
cargo fmt --all
cargo test --workspace
cargo clippy --workspace --all-targets
```

Tests cover GFM rendering, Mermaid rewriting, title extraction, HTML escaping,
page splitting and numbering, front-matter parsing, style-name validation, the
embedded asset catalogue, health-check behavior, GUI font loading, Markdown
highlighting, editor palettes, and background-task polling.

## Roadmap

- A preview pane and HTML export in the GUI.
- Extensions/plugins for additional diagram and scheme renderers.
- More built-in document styles.
- Preview zoom controls and split-page capture for very long documents.
