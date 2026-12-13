# TEXTOF GUI

A minimal desktop Markdown editor built with `eframe`/`egui`.

It contains:

- a top bar with a **File** menu (**New**, **Open**, **Save**), a **Settings**
  menu, and an **Open in browser** button
- one multiline text editor with Markdown syntax highlighting
- a searchable font picker and editor color schemes
- a language switch for the whole interface

The interface opens in Russian (**Файл**, **Настройки**, …). Choosing
**Настройки → Язык → English** translates the menus, settings entries, font
picker, and editor hint immediately.

At startup the editor shows the bilingual
[`examples/showcase.md`](../examples/showcase.md) tour, which is embedded into
the binary and covers every structure the renderer supports. Choosing
**File → New** replaces it with a small CommonMark starter template; nothing is
written to disk until you save. **Open in browser** renders the current buffer
with the default style and the selected language into a temporary HTML file,
then opens that file with the platform's default browser. The language selection
also drives the preview's `<html lang>` and contents heading, so switching to
English produces `Contents` instead of `Содержание`. The temporary file is
reused for the lifetime of the process, so refreshing the browser shows the
latest render.

File picking uses native dialogs from `rfd`; reading and writing uses
`std::fs`. Dialogs, disk I/O, and browser previews run on a worker thread, so
the window stays responsive while a picker or browser is opening.

The **Settings** menu controls:

- **Language** — Russian (default) or English; menu labels, hints, and the
  browser preview follow it
- **App theme** — System, Light, or Dark
- **App scale** — 75–200%, applied to the whole window when you press **Apply**
- **Font** — opens a searchable list of installed system fonts; click one to apply it
  (built-in Monospace and Proportional are always listed first)
- **Font size** — 10–52 pt
- **Editor colors** — follow the app theme, or Light/Dark/Sepia/Solarized Dark

Installed fonts are discovered with `fontdb` the first time the font window is
opened, on a background thread. The chosen font file is loaded into egui on
demand, so only fonts you actually pick use extra memory.

The editor highlights Markdown as you type: headings, fenced code, block
quotes, lists, thematic breaks, inline code, bold, italic, strikethrough, and
links. Colors come from the selected editor scheme, which can follow the app's
light/dark visuals or use a fixed palette.

## Run

```sh
cargo run -p textof-gui
```

## Structure

- `src/main.rs` — creates the window and runs the eframe event loop.
- `src/app.rs` — `TextofApp` state, background file/font I/O, browser preview, and the editor UI.
- `src/highlight.rs` — Markdown highlighter that builds the editor's `LayoutJob`.
- `src/language.rs` — interface language enum and the translated strings.
- `src/settings.rs` — font, font size, editor palettes, app theme, app scale, and language.
- `src/tests/` — unit tests for the app, highlighter, language, and settings.

## eframe note

This repository pins `eframe 0.37`, which uses the newer entry point:

```rust
fn ui(&mut self, root: &mut egui::Ui, _frame: &mut eframe::Frame)
```

Panels are added to the root `Ui`:

```rust
egui::Panel::top("toolbar").show(root, |ui| { /* ... */ });
egui::CentralPanel::default().show(root, |ui| { /* ... */ });
```

Older tutorials often show `App::update(ctx, ...)` with `TopBottomPanel` and
`SidePanel`; the concepts are the same, but the API differs.
