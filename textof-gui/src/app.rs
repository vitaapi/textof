//! Minimal TEXTOF desktop editor.
//!
//! The window has a `File` menu, a `Settings` menu, and one highlighted
//! multiline text editor. It starts in Russian; `Settings -> Language`
//! switches the interface and the browser preview to English or back. The
//! editor opens with the bilingual showcase from `examples/showcase.md`;
//! `File -> New` resets to the short starter template. File dialogs and disk
//! I/O run on a background thread so the UI keeps repainting while a native
//! dialog is open.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::Duration;

use eframe::egui;
use textof_backend::{DEFAULT_STYLE, document_title, gather_into_html, parse_title_page};

use crate::highlight;
use crate::language::{Language, Text};
use crate::settings::{EditorFont, EditorScheme, Settings};

/// Default name proposed by the save dialog for an untitled document.
const NEW_FILE_NAME: &str = "Textof-Untitled.md";

/// How often a running background task is checked for a result, in milliseconds.
const TASK_POLL_MS: u64 = 100;

/// Starting content of a new in-memory document.
///
/// It doubles as a quick reference for the CommonMark syntax the renderer
/// understands.
const NEW_FILE_TEMPLATE: &str = r#"# Untitled document

Start writing here. TEXTOF renders GitHub Flavored Markdown.

## A CommonMark example

A paragraph can be **bold**, *italic*, `inline code`, or a
[link](https://commonmark.org).

- A bulleted list
- With a second item
  - and a nested item

1. A numbered list
2. With a second item

> A block quote.

```rust
fn main() {
    println!("Hello, Markdown!");
}
```

| Column A | Column B |
|----------|----------|
| value    | value    |

- [x] A completed task
- [ ] An open task
"#;

/// Document shown when the application starts.
///
/// The bilingual showcase is embedded at compile time, so startup works from
/// any working directory and does not require the repository beside the binary.
const STARTUP_DOCUMENT: &str = include_str!("../../examples/showcase.md");

/// Result of a background file operation.
enum FileResult {
    /// `None` means the user cancelled or the file could not be read.
    Opened(Option<(PathBuf, String)>),
    /// `None` means the user cancelled or the file could not be written.
    Written(Option<PathBuf>),
    /// The current document was rendered and sent to the default browser.
    Previewed,
}

/// One poll of a background task.
enum TaskOutcome<T> {
    /// The task has not finished yet.
    Pending,
    /// The task finished and produced a value.
    Completed(T),
    /// The worker thread exited without sending a value.
    Disconnected,
}

/// A background task whose result the UI polls once per frame.
struct Task<T> {
    receiver: Option<Receiver<T>>,
}

impl<T> Default for Task<T> {
    fn default() -> Self {
        Self { receiver: None }
    }
}

impl<T: Send + 'static> Task<T> {
    /// Runs `work` on a worker thread unless a task is already running.
    fn spawn(&mut self, ctx: &egui::Context, work: impl FnOnce() -> T + Send + 'static) {
        if self.receiver.is_some() {
            return;
        }

        let ctx = ctx.clone();
        let (tx, rx) = mpsc::channel();
        self.receiver = Some(rx);

        std::thread::spawn(move || {
            let _ = tx.send(work());
            ctx.request_repaint();
        });
    }

    /// Returns `true` while the worker is still running.
    fn is_running(&self) -> bool {
        self.receiver.is_some()
    }

    /// Checks for a result without blocking the UI thread.
    fn poll(&mut self, ctx: &egui::Context) -> TaskOutcome<T> {
        let Some(receiver) = self.receiver.take() else {
            return TaskOutcome::Pending;
        };

        match receiver.try_recv() {
            Ok(value) => TaskOutcome::Completed(value),
            Err(TryRecvError::Empty) => {
                // Put the receiver back so the next frame can check again, and
                // keep repainting so the window does not look frozen while a
                // native dialog is open.
                self.receiver = Some(receiver);
                ctx.request_repaint_after(Duration::from_millis(TASK_POLL_MS));
                TaskOutcome::Pending
            }
            Err(TryRecvError::Disconnected) => TaskOutcome::Disconnected,
        }
    }
}

/// One entry in the `File` menu.
#[derive(Clone, Copy)]
enum FileAction {
    New,
    Open,
    Save,
}

impl FileAction {
    /// The `File` menu, in display order.
    const ALL: [Self; 3] = [Self::New, Self::Open, Self::Save];

    /// Localized button label.
    fn label(self, text: &Text) -> &'static str {
        match self {
            Self::New => text.new,
            Self::Open => text.open,
            Self::Save => text.save,
        }
    }

    /// Runs the action on the application.
    fn run(self, app: &mut TextofApp) {
        match self {
            Self::New => app.create(),
            Self::Open => app.open(),
            Self::Save => app.save(),
        }
    }
}

/// A font family entry available on the system.
struct InstalledFont {
    name: String,
    id: fontdb::ID,
    monospaced: bool,
}

/// Installed fonts and the database needed to load their bytes.
struct FontCatalog {
    db: fontdb::Database,
    families: Vec<InstalledFont>,
}

/// Loading state of the installed-font catalog.
enum CatalogState {
    NotLoaded,
    Loading,
    Ready(FontCatalog),
    Failed,
}

/// Application state:
/// - the current file path;
/// - the text being edited;
/// - the user's settings.
pub struct TextofApp {
    ctx: egui::Context,
    path: Option<PathBuf>,
    editor_text: String,
    file_task: Task<FileResult>,
    settings: Settings,
    font_catalog: CatalogState,
    font_task: Task<FontCatalog>,
    loaded_fonts: HashSet<String>,
    font_picker_open: bool,
    font_picker_query: String,
}

impl TextofApp {
    /// Called once by eframe before the first frame.
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let settings = Settings::default();
        settings.apply_app_theme(&cc.egui_ctx);
        settings.apply_app_scale(&cc.egui_ctx);

        Self {
            // A cloned `Context` is a thread-safe handle. The worker threads
            // use it to wake the UI when a file operation finishes.
            ctx: cc.egui_ctx.clone(),
            path: None,
            editor_text: STARTUP_DOCUMENT.to_owned(),
            file_task: Task::default(),
            settings,
            font_catalog: CatalogState::NotLoaded,
            font_task: Task::default(),
            loaded_fonts: HashSet::new(),
            font_picker_open: false,
            font_picker_query: String::new(),
        }
    }

    // --- File operations ---

    /// Replaces the editor with a new in-memory document.
    ///
    /// Nothing is written to disk until the user saves it, so canceling the
    /// save dialog cannot leave an empty file behind.
    fn create(&mut self) {
        self.path = None;
        self.editor_text = NEW_FILE_TEMPLATE.to_owned();
    }

    /// Asks for a file and reads it on a worker thread.
    fn open(&mut self) {
        self.file_task.spawn(&self.ctx, || {
            let Some(path) = rfd::FileDialog::new().pick_file() else {
                return FileResult::Opened(None);
            };

            match std::fs::read_to_string(&path) {
                Ok(text) => FileResult::Opened(Some((path, text))),
                Err(error) => {
                    eprintln!("textof: failed to open {}: {error}", path.display());
                    FileResult::Opened(None)
                }
            }
        });
    }

    /// Saves to the current path, asking for one the first time.
    fn save(&mut self) {
        let path = self.path.clone();
        let text = self.editor_text.clone();

        self.file_task.spawn(&self.ctx, move || {
            let Some(path) = path.or_else(|| {
                rfd::FileDialog::new()
                    .set_file_name(NEW_FILE_NAME)
                    .save_file()
            }) else {
                return FileResult::Written(None);
            };

            match write_atomic(&path, &text) {
                Ok(()) => FileResult::Written(Some(path)),
                Err(error) => {
                    eprintln!("textof: failed to save {}: {error}", path.display());
                    FileResult::Written(None)
                }
            }
        });
    }

    /// Renders the current document and opens the HTML in the default browser.
    ///
    /// Rendering happens on the worker thread because it reads assets and an
    /// external browser may take a moment to start.
    fn open_in_browser(&mut self) {
        let markdown = self.editor_text.clone();
        let language = self.settings.language;

        self.file_task.spawn(&self.ctx, move || {
            if let Err(error) = preview_in_browser(&markdown, language) {
                eprintln!("textof: failed to open the browser preview: {error}");
            }
            FileResult::Previewed
        });
    }

    /// Applies a finished background file operation, if there is one.
    fn poll_file_task(&mut self) {
        match self.file_task.poll(&self.ctx) {
            TaskOutcome::Completed(FileResult::Opened(Some((path, text)))) => {
                self.path = Some(path);
                self.editor_text = text;
            }
            TaskOutcome::Completed(FileResult::Written(Some(path))) => self.path = Some(path),
            TaskOutcome::Completed(_) | TaskOutcome::Pending | TaskOutcome::Disconnected => {}
        }
    }

    // --- Font operations ---

    /// Starts loading the installed-font catalog if it is not already loading.
    ///
    /// A failed scan is retried the next time the font picker is opened.
    fn start_font_scan(&mut self) {
        if !matches!(
            self.font_catalog,
            CatalogState::NotLoaded | CatalogState::Failed
        ) {
            return;
        }

        self.font_catalog = CatalogState::Loading;
        self.font_task.spawn(&self.ctx, scan_installed_fonts);
    }

    /// Applies a finished font scan, if there is one.
    fn poll_font_task(&mut self) {
        match self.font_task.poll(&self.ctx) {
            TaskOutcome::Completed(catalog) => self.font_catalog = CatalogState::Ready(catalog),
            TaskOutcome::Disconnected => self.font_catalog = CatalogState::Failed,
            TaskOutcome::Pending => {}
        }
    }

    /// Registers an installed font with egui so it can be used as a family.
    ///
    /// Returns `false` when the catalog is not ready or the face cannot be
    /// read, so the caller can leave the current selection unchanged.
    fn register_font(&mut self, name: &str) -> bool {
        if self.loaded_fonts.contains(name) {
            return true;
        }

        let CatalogState::Ready(catalog) = &self.font_catalog else {
            return false;
        };

        let Some(font) = catalog.families.iter().find(|font| font.name == name) else {
            return false;
        };

        let Some(data) = catalog.db.with_face_data(font.id, |data, index| {
            egui::FontData::from_blob(Arc::new(data.to_vec()), index)
        }) else {
            eprintln!("textof: failed to read installed font {name}");
            return false;
        };

        self.ctx.add_font(egui::FontInsert::new(
            &format!("textof-installed::{name}"),
            data,
            vec![egui::InsertFontFamily {
                family: egui::FontFamily::Name(name.into()),
                priority: egui::FontPriority::Highest,
            }],
        ));
        self.loaded_fonts.insert(name.to_owned());
        true
    }

    /// Selects an editor font, loading it first if it is an installed family.
    fn set_font(&mut self, font: EditorFont) {
        if let EditorFont::Installed(name) = &font
            && !self.register_font(name)
        {
            return;
        }

        self.settings.font = font;
        self.ctx.request_repaint();
    }

    // --- Font picker ---

    /// Draws the popup that lists installed fonts.
    fn font_picker(&mut self, ctx: &egui::Context) {
        if !self.font_picker_open {
            return;
        }

        let mut open = self.font_picker_open;
        let mut chosen_font = None;

        egui::Window::new(self.settings.language.text().font_picker_title)
            .open(&mut open)
            .default_size([380.0, 480.0])
            .resizable(true)
            .collapsible(false)
            .show(ctx, |ui| self.font_picker_ui(ui, &mut chosen_font));

        self.font_picker_open = open;

        if let Some(font) = chosen_font {
            self.set_font(font);
        }
    }

    /// Draws the contents of the font picker window.
    fn font_picker_ui(&mut self, ui: &mut egui::Ui, chosen_font: &mut Option<EditorFont>) {
        self.font_picker_search_ui(ui);
        ui.add_space(6.0);
        self.font_picker_builtin_fonts_ui(ui, chosen_font);
        ui.separator();
        self.font_picker_installed_fonts_ui(ui, chosen_font);
        ui.separator();
        ui.label(
            egui::RichText::new(self.settings.language.text().font_picker_hint)
                .small()
                .color(ui.visuals().weak_text_color()),
        );
    }

    /// Draws the search field for installed fonts.
    fn font_picker_search_ui(&mut self, ui: &mut egui::Ui) {
        ui.add(
            egui::TextEdit::singleline(&mut self.font_picker_query)
                .hint_text(self.settings.language.text().search_fonts_hint)
                .desired_width(f32::INFINITY),
        );
    }

    /// Draws the built-in font choices.
    fn font_picker_builtin_fonts_ui(
        &self,
        ui: &mut egui::Ui,
        chosen_font: &mut Option<EditorFont>,
    ) {
        let text = self.settings.language.text();

        ui.label(
            egui::RichText::new(text.built_in)
                .small()
                .color(ui.visuals().weak_text_color()),
        );

        for font in [EditorFont::Monospace, EditorFont::Proportional] {
            let selected = self.settings.font == font;
            if ui
                .selectable_label(selected, font.label(self.settings.language))
                .clicked()
            {
                *chosen_font = Some(font);
            }
        }
    }

    /// Draws the installed-font list, or a loading/error status.
    fn font_picker_installed_fonts_ui(
        &self,
        ui: &mut egui::Ui,
        chosen_font: &mut Option<EditorFont>,
    ) {
        let text = self.settings.language.text();

        match &self.font_catalog {
            CatalogState::NotLoaded | CatalogState::Loading => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(text.scanning_fonts);
                });
            }
            CatalogState::Failed => {
                ui.label(text.font_scan_failed);
            }
            CatalogState::Ready(catalog) => {
                self.font_picker_catalog_ui(ui, catalog, chosen_font);
            }
        }
    }

    /// Draws the searchable list of installed font families.
    fn font_picker_catalog_ui(
        &self,
        ui: &mut egui::Ui,
        catalog: &FontCatalog,
        chosen_font: &mut Option<EditorFont>,
    ) {
        let query = self.font_picker_query.trim().to_lowercase();
        let matches: Vec<&InstalledFont> = catalog
            .families
            .iter()
            .filter(|font| query.is_empty() || font.name.to_lowercase().contains(&query))
            .collect();

        let text = self.settings.language.text();
        let total = catalog.families.len();
        if query.is_empty() {
            ui.label(format!("{}: {total}", text.installed_families));
        } else {
            ui.label(format!(
                "{}: {} / {total}",
                text.matching_families,
                matches.len()
            ));
        }

        let row_height = ui.spacing().interact_size.y;
        egui::ScrollArea::vertical()
            .max_height(340.0)
            .auto_shrink([false, false])
            .show_rows(ui, row_height, matches.len(), |ui, range| {
                for font in &matches[range] {
                    let selected = matches!(
                        &self.settings.font,
                        EditorFont::Installed(name) if name == &font.name
                    );
                    let mut label = font.name.clone();
                    if font.monospaced {
                        label.push_str(text.mono_suffix);
                    }
                    if ui.selectable_label(selected, label).clicked() {
                        *chosen_font = Some(EditorFont::Installed(font.name.clone()));
                    }
                }
            });
    }

    // --- Toolbar ---

    /// Draws the top bar: the `File` and `Settings` menus and the preview button.
    fn toolbar(&mut self, ui: &mut egui::Ui) {
        // One background file operation at a time. Disabling the menu entries
        // and the preview button while it runs prevents a second dialog from
        // being silently ignored and keeps a slow Open from replacing a
        // document that New or Save created in the meantime.
        let busy = self.file_task.is_running();
        let text = self.settings.language.text();

        egui::MenuBar::new().ui(ui, |ui| {
            ui.menu_button(text.file, |ui| {
                for action in FileAction::ALL {
                    if ui
                        .add_enabled(!busy, egui::Button::new(action.label(text)))
                        .clicked()
                    {
                        action.run(self);
                        ui.close();
                    }
                }
            });

            ui.menu_button(text.settings, |ui| self.settings_menu(ui));

            ui.separator();
            if ui
                .add_enabled(!busy, egui::Button::new(text.open_in_browser))
                .clicked()
            {
                self.open_in_browser();
            }
        });
    }

    // --- Settings ---

    /// Draws the entries of the `Settings` menu.
    fn settings_menu(&mut self, ui: &mut egui::Ui) {
        let text = self.settings.language.text();
        let language = self.settings.language;

        ui.menu_button(format!("{}: {}", text.language, language.label()), |ui| {
            for option in Language::ALL {
                if ui.radio(language == option, option.label()).clicked() {
                    self.settings.language = option;
                    ui.close();
                }
            }
        });

        ui.menu_button(
            format!("{}: {:.0}%", text.app_scale, self.ctx.zoom_factor() * 100.0),
            |ui| {
                ui.spacing_mut().slider_width = 140.0;
                ui.add(
                    egui::Slider::new(&mut self.settings.app_scale, 0.75..=2.0)
                        .step_by(0.05)
                        .custom_formatter(|scale, _| format!("{:.0}%", scale * 100.0))
                        .custom_parser(|text| {
                            text.trim()
                                .trim_end_matches('%')
                                .parse::<f64>()
                                .ok()
                                .map(|percent| percent / 100.0)
                        }),
                );

                if ui.button(text.apply).clicked() {
                    self.settings.apply_app_scale(&self.ctx);
                }
            },
        );

        if ui
            .button(format!(
                "{}: {}…",
                text.font,
                self.settings.font.label(language)
            ))
            .clicked()
        {
            self.font_picker_open = true;
            self.start_font_scan();
            ui.close();
        }

        ui.menu_button(
            format!("{}: {:.0}", text.font_size, self.settings.font_size),
            |ui| {
                ui.spacing_mut().slider_width = 140.0;
                ui.add(
                    egui::Slider::new(&mut self.settings.font_size, 10.0..=52.0)
                        .integer()
                        .suffix(" pt"),
                );
            },
        );

        ui.menu_button(
            format!(
                "{}: {}",
                text.app_theme,
                theme_label(self.settings.app_theme, language)
            ),
            |ui| {
                for theme in [
                    egui::ThemePreference::System,
                    egui::ThemePreference::Light,
                    egui::ThemePreference::Dark,
                ] {
                    if ui
                        .radio(
                            self.settings.app_theme == theme,
                            theme_label(theme, language),
                        )
                        .clicked()
                    {
                        self.settings.app_theme = theme;
                        self.settings.apply_app_theme(&self.ctx);
                        ui.close();
                    }
                }
            },
        );

        ui.menu_button(
            format!(
                "{}: {}",
                text.editor_colors,
                self.settings.scheme.label(language)
            ),
            |ui| {
                for scheme in EditorScheme::ALL {
                    if ui
                        .radio(self.settings.scheme == scheme, scheme.label(language))
                        .clicked()
                    {
                        self.settings.scheme = scheme;
                        ui.close();
                    }
                }
            },
        );
    }

    // --- Editor ---

    /// Draws the editor, filling the available space with the selected font
    /// and colors.
    fn editor(&mut self, ui: &mut egui::Ui) {
        let available = ui.available_size();
        let font_id = self.settings.font_id();
        let colors = self.settings.palette(ui);

        let mut layouter = |ui: &egui::Ui, buf: &dyn egui::TextBuffer, wrap_width: f32| {
            highlight::layout(ui, buf.as_str(), wrap_width, &font_id, colors)
        };

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                // Scope editor chrome (selection, cursor, hint text) to the
                // chosen palette without changing the rest of the window.
                let visuals = ui.visuals_mut();
                visuals.override_text_color = Some(colors.foreground);
                visuals.weak_text_color = None;
                visuals.selection.bg_fill = colors.selection;
                visuals.selection.stroke = egui::Stroke::new(1.0, colors.foreground);
                visuals.text_cursor.stroke = egui::Stroke::new(2.0, colors.cursor);
                visuals.extreme_bg_color = colors.background;
                visuals.code_bg_color = colors.code_bg;

                ui.add(
                    egui::TextEdit::multiline(&mut self.editor_text)
                        .code_editor()
                        .font(font_id.clone())
                        .desired_width(f32::INFINITY)
                        .min_size(available)
                        .background_color(colors.background)
                        .text_color(colors.foreground)
                        .layouter(&mut layouter)
                        .hint_text(
                            egui::RichText::new(self.settings.language.text().editor_hint)
                                .font(font_id.clone()),
                        ),
                );
            });
    }
}

/// Human-readable name for an app theme preference.
fn theme_label(theme: egui::ThemePreference, language: Language) -> &'static str {
    let text = language.text();
    match theme {
        egui::ThemePreference::System => text.system,
        egui::ThemePreference::Light => text.light,
        egui::ThemePreference::Dark => text.dark,
    }
}

/// Renders Markdown to a temporary HTML file and opens it in the browser.
fn preview_in_browser(markdown: &str, language: Language) -> Result<(), String> {
    let title = preview_title(markdown, language);
    let html = gather_into_html(markdown, &title, DEFAULT_STYLE, language.code())
        .map_err(|error| error.to_string())?;
    let path = preview_path();

    write_atomic(&path, &html).map_err(|error| format!("write {}: {error}", path.display()))?;
    open_with_default_app(&path).map_err(|error| format!("open {}: {error}", path.display()))
}

/// Returns the `<title>` used by the browser preview.
fn preview_title(markdown: &str, language: Language) -> String {
    parse_title_page(markdown, language.code())
        .and_then(|page| page.topic)
        .or_else(|| document_title(markdown))
        .unwrap_or_else(|| language.text().preview_title.to_owned())
}

/// Stable per-process path for the generated browser preview.
fn preview_path() -> PathBuf {
    std::env::temp_dir().join(format!("textof-preview-{}.html", std::process::id()))
}

/// Opens `path` with the platform's default application.
fn open_with_default_app(path: &Path) -> std::io::Result<()> {
    #[cfg(all(unix, not(target_os = "macos")))]
    let mut command = {
        let mut command = std::process::Command::new("xdg-open");
        command.arg(path);
        command
    };

    #[cfg(target_os = "macos")]
    let mut command = {
        let mut command = std::process::Command::new("open");
        command.arg(path);
        command
    };

    #[cfg(target_os = "windows")]
    let mut command = {
        let mut command = std::process::Command::new("cmd");
        command.args(["/C", "start", ""]).arg(path);
        command
    };

    command.spawn().map(|_| ())
}

/// Writes `text` to `path` through a temporary file in the same directory.
///
/// Renaming the finished file over the destination means an interrupted save
/// cannot truncate the previous document.
fn write_atomic(path: &Path, text: &str) -> std::io::Result<()> {
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy())
        .unwrap_or_default();
    let temporary = parent.join(format!(".{name}.{}.tmp", std::process::id()));

    std::fs::write(&temporary, text)?;

    // Replacing a file through a temporary file would otherwise reset its
    // permissions to the defaults of a newly created file.
    if let Ok(metadata) = std::fs::metadata(path)
        && let Err(error) = std::fs::set_permissions(&temporary, metadata.permissions())
    {
        let _ = std::fs::remove_file(&temporary);
        return Err(error);
    }

    if let Err(error) = std::fs::rename(&temporary, path) {
        let _ = std::fs::remove_file(&temporary);
        return Err(error);
    }

    Ok(())
}

/// Scans the system for installed font families (normal weight and style).
fn scan_installed_fonts() -> FontCatalog {
    let mut db = fontdb::Database::new();
    db.load_system_fonts();

    let mut names = std::collections::BTreeSet::new();
    for face in db.faces() {
        for (family, _) in &face.families {
            names.insert(family.clone());
        }
    }

    let mut families = Vec::with_capacity(names.len());
    for name in names {
        let query = fontdb::Query {
            families: &[fontdb::Family::Name(&name)],
            weight: fontdb::Weight::NORMAL,
            stretch: fontdb::Stretch::Normal,
            style: fontdb::Style::Normal,
        };
        let Some(id) = db.query(&query) else {
            continue;
        };
        let monospaced = db.face(id).is_some_and(|face| face.monospaced);
        families.push(InstalledFont {
            name,
            id,
            monospaced,
        });
    }

    families.sort_by_key(|font| font.name.to_lowercase());

    FontCatalog { db, families }
}

impl eframe::App for TextofApp {
    fn ui(&mut self, root: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.poll_file_task();
        self.poll_font_task();

        egui::Panel::top("toolbar").show(root, |ui| self.toolbar(ui));

        // The editor pane keeps its own background so an editor scheme can
        // differ from the app theme.
        let background = self.settings.palette(root).background;
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(background))
            .show(root, |ui| self.editor(ui));

        // Windows go after panels.
        let ctx = root.ctx().clone();
        self.font_picker(&ctx);
    }
}

#[cfg(test)]
#[path = "tests/app.rs"]
mod tests;
