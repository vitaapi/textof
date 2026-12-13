//! Interface language and every string the window displays.
//!
//! One setting does two jobs: it localizes the menus, dialogs, and hints, and
//! it selects the document language for the browser preview, so the preview's
//! `<html lang>` and contents heading follow the interface. Russian is the
//! default, matching the rest of TEXTOF.

/// Languages supported by the desktop interface.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language {
    /// Russian, the default.
    Russian,
    /// English.
    English,
}

impl Language {
    /// Options shown in the language menu, default first.
    pub const ALL: [Self; 2] = [Self::Russian, Self::English];

    /// Language code passed to `textof-backend` when rendering.
    pub fn code(self) -> &'static str {
        match self {
            Self::Russian => "ru",
            Self::English => "en",
        }
    }

    /// Name of the language written in that language.
    pub fn label(self) -> &'static str {
        match self {
            Self::Russian => "Русский",
            Self::English => "English",
        }
    }

    /// All interface strings for this language.
    pub fn text(self) -> &'static Text {
        match self {
            Self::Russian => &RUSSIAN,
            Self::English => &ENGLISH,
        }
    }
}

/// Every string displayed by the desktop window.
///
/// Labels used with a value (`Font: …`, `App scale: …`) hold only the label, so
/// the caller can format the value once for both languages.
#[derive(Debug, PartialEq, Eq)]
pub struct Text {
    // Toolbar and File menu.
    pub file: &'static str,
    pub new: &'static str,
    pub open: &'static str,
    pub save: &'static str,
    pub settings: &'static str,
    pub open_in_browser: &'static str,
    pub editor_hint: &'static str,

    // Settings menu.
    pub language: &'static str,
    pub app_scale: &'static str,
    pub apply: &'static str,
    pub font: &'static str,
    pub font_size: &'static str,
    pub app_theme: &'static str,
    pub editor_colors: &'static str,
    pub system: &'static str,
    pub light: &'static str,
    pub dark: &'static str,
    pub follow_app_theme: &'static str,
    pub sepia: &'static str,
    pub solarized_dark: &'static str,

    // Font picker.
    pub font_picker_title: &'static str,
    pub search_fonts_hint: &'static str,
    pub built_in: &'static str,
    pub scanning_fonts: &'static str,
    pub font_scan_failed: &'static str,
    pub installed_families: &'static str,
    pub matching_families: &'static str,
    pub font_picker_hint: &'static str,
    pub mono_suffix: &'static str,
    pub monospace: &'static str,
    pub proportional: &'static str,

    // Browser preview.
    pub preview_title: &'static str,
}

static RUSSIAN: Text = Text {
    file: "Файл",
    new: "Создать",
    open: "Открыть",
    save: "Сохранить",
    settings: "Настройки",
    open_in_browser: "Открыть в браузере",
    editor_hint: "Откройте файл или начните печатать…",

    language: "Язык",
    app_scale: "Масштаб",
    apply: "Применить",
    font: "Шрифт",
    font_size: "Размер шрифта",
    app_theme: "Тема приложения",
    editor_colors: "Цвета редактора",
    system: "Системная",
    light: "Светлая",
    dark: "Тёмная",
    follow_app_theme: "Как в приложении",
    sepia: "Сепия",
    solarized_dark: "Solarized Dark",

    font_picker_title: "Выбор шрифта",
    search_fonts_hint: "Поиск установленных шрифтов…",
    built_in: "Встроенные",
    scanning_fonts: "Поиск установленных шрифтов…",
    font_scan_failed: "Не удалось прочитать установленные шрифты.",
    installed_families: "Установленных семейств",
    matching_families: "Найдено семейств",
    font_picker_hint: "Выберите шрифт, который используется в редакторе",
    mono_suffix: "  -  моно",
    monospace: "Моноширинный",
    proportional: "Пропорциональный",

    preview_title: "Предпросмотр TEXTOF",
};

static ENGLISH: Text = Text {
    file: "File",
    new: "New",
    open: "Open",
    save: "Save",
    settings: "Settings",
    open_in_browser: "Open in browser",
    editor_hint: "Open a file or start typing…",

    language: "Language",
    app_scale: "App scale",
    apply: "Apply",
    font: "Font",
    font_size: "Font size",
    app_theme: "App theme",
    editor_colors: "Editor colors",
    system: "System",
    light: "Light",
    dark: "Dark",
    follow_app_theme: "Follow app theme",
    sepia: "Sepia",
    solarized_dark: "Solarized Dark",

    font_picker_title: "Font picker",
    search_fonts_hint: "Search installed fonts…",
    built_in: "Built-in",
    scanning_fonts: "Scanning installed fonts…",
    font_scan_failed: "Could not read the installed fonts.",
    installed_families: "Installed families",
    matching_families: "Matching families",
    font_picker_hint: "Choose the font which is used in the editor",
    mono_suffix: "  -  mono",
    monospace: "Monospace",
    proportional: "Proportional",

    preview_title: "TEXTOF Preview",
};

#[cfg(test)]
#[path = "tests/language.rs"]
mod tests;
