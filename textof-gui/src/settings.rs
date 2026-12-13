//! User-adjustable application and editor settings.

use eframe::egui::{self, Color32, FontFamily, FontId};

use crate::language::Language;

/// Font family offered for the editor.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EditorFont {
    /// Fixed-width built-in font (default, best for Markdown source).
    Monospace,
    /// Proportional built-in font.
    Proportional,
    /// A font family installed on the system, by family name.
    Installed(String),
}

impl EditorFont {
    /// Human-readable name shown in the UI for the selected interface language.
    pub fn label(&self, language: Language) -> &str {
        let text = language.text();
        match self {
            Self::Monospace => text.monospace,
            Self::Proportional => text.proportional,
            Self::Installed(name) => name,
        }
    }

    fn family(&self) -> FontFamily {
        match self {
            Self::Monospace => FontFamily::Monospace,
            Self::Proportional => FontFamily::Proportional,
            Self::Installed(name) => FontFamily::Name(name.as_str().into()),
        }
    }
}

/// Color scheme used by the editor pane.
///
/// This is deliberately independent of the app theme: the menu bar can stay
/// light while the editor is dark, and vice versa.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditorScheme {
    FollowAppTheme,
    Light,
    Dark,
    Sepia,
    SolarizedDark,
}

impl EditorScheme {
    /// Options shown in the settings menu.
    pub const ALL: [Self; 5] = [
        Self::FollowAppTheme,
        Self::Light,
        Self::Dark,
        Self::Sepia,
        Self::SolarizedDark,
    ];

    /// Human-readable name shown in the UI for the selected interface language.
    pub fn label(self, language: Language) -> &'static str {
        let text = language.text();
        match self {
            Self::FollowAppTheme => text.follow_app_theme,
            Self::Light => text.light,
            Self::Dark => text.dark,
            Self::Sepia => text.sepia,
            Self::SolarizedDark => text.solarized_dark,
        }
    }
}

/// Resolved editor colors, used by both the highlighter and the editor chrome.
#[derive(Clone, Copy, Debug)]
pub struct EditorPalette {
    pub background: Color32,
    pub foreground: Color32,
    pub marker: Color32,
    pub heading: Color32,
    pub strong: Color32,
    pub link: Color32,
    pub code_fg: Color32,
    pub code_bg: Color32,
    pub selection: Color32,
    pub cursor: Color32,
}

impl EditorPalette {
    /// Derives a palette from the current egui visuals (light or dark).
    fn from_visuals(visuals: &egui::Visuals) -> Self {
        Self {
            background: visuals.text_edit_bg_color(),
            foreground: visuals.text_color(),
            marker: visuals.weak_text_color(),
            heading: visuals.hyperlink_color,
            strong: visuals.strong_text_color(),
            link: visuals.hyperlink_color,
            code_fg: visuals.warn_fg_color,
            code_bg: visuals.code_bg_color,
            selection: visuals.selection.bg_fill,
            cursor: visuals.text_cursor.stroke.color,
        }
    }

    const LIGHT: Self = Self {
        background: Color32::from_rgb(255, 255, 255),
        foreground: Color32::from_rgb(36, 41, 47),
        marker: Color32::from_rgb(140, 149, 159),
        heading: Color32::from_rgb(31, 78, 121),
        strong: Color32::from_rgb(10, 48, 105),
        link: Color32::from_rgb(9, 105, 218),
        code_fg: Color32::from_rgb(149, 56, 0),
        code_bg: Color32::from_rgb(239, 241, 243),
        selection: Color32::from_rgb(182, 215, 255),
        cursor: Color32::from_rgb(9, 105, 218),
    };

    const DARK: Self = Self {
        background: Color32::from_rgb(30, 30, 30),
        foreground: Color32::from_rgb(212, 212, 212),
        marker: Color32::from_rgb(110, 118, 129),
        heading: Color32::from_rgb(122, 170, 255),
        strong: Color32::from_rgb(255, 212, 121),
        link: Color32::from_rgb(108, 182, 255),
        code_fg: Color32::from_rgb(255, 176, 122),
        code_bg: Color32::from_rgb(45, 45, 45),
        selection: Color32::from_rgb(38, 79, 120),
        cursor: Color32::from_rgb(174, 175, 173),
    };

    const SEPIA: Self = Self {
        background: Color32::from_rgb(244, 236, 216),
        foreground: Color32::from_rgb(67, 52, 34),
        marker: Color32::from_rgb(156, 139, 117),
        heading: Color32::from_rgb(122, 75, 30),
        strong: Color32::from_rgb(90, 58, 26),
        link: Color32::from_rgb(31, 95, 139),
        code_fg: Color32::from_rgb(139, 58, 47),
        code_bg: Color32::from_rgb(233, 223, 200),
        selection: Color32::from_rgb(216, 199, 164),
        cursor: Color32::from_rgb(67, 52, 34),
    };

    const SOLARIZED_DARK: Self = Self {
        background: Color32::from_rgb(0, 43, 54),
        foreground: Color32::from_rgb(131, 148, 150),
        marker: Color32::from_rgb(88, 110, 117),
        heading: Color32::from_rgb(181, 137, 0),
        strong: Color32::from_rgb(238, 232, 213),
        link: Color32::from_rgb(38, 139, 210),
        code_fg: Color32::from_rgb(203, 75, 22),
        code_bg: Color32::from_rgb(7, 54, 66),
        selection: Color32::from_rgb(20, 72, 86),
        cursor: Color32::from_rgb(147, 161, 161),
    };
}

/// All user-adjustable settings.
#[derive(Debug)]
pub struct Settings {
    /// Interface language, which also selects the browser preview language.
    pub language: Language,
    pub app_theme: egui::ThemePreference,
    pub app_scale: f32,
    pub font: EditorFont,
    pub font_size: f32,
    pub scheme: EditorScheme,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: Language::Russian,
            app_theme: egui::ThemePreference::System,
            app_scale: 1.0,
            font: EditorFont::Monospace,
            font_size: 14.0,
            scheme: EditorScheme::FollowAppTheme,
        }
    }
}

impl Settings {
    /// Applies the selected app theme to egui's global visuals.
    pub fn apply_app_theme(&self, ctx: &egui::Context) {
        ctx.set_theme(self.app_theme);
    }

    /// Applies the selected app scale to the whole window.
    pub fn apply_app_scale(&self, ctx: &egui::Context) {
        ctx.set_zoom_factor(self.app_scale);
    }

    /// The font used by the editor and its highlighter.
    pub fn font_id(&self) -> FontId {
        FontId::new(self.font_size, self.font.family())
    }

    /// Resolves the editor colors for the given app visuals.
    fn palette_for_visuals(&self, visuals: &egui::Visuals) -> EditorPalette {
        match self.scheme {
            EditorScheme::FollowAppTheme => EditorPalette::from_visuals(visuals),
            EditorScheme::Light => EditorPalette::LIGHT,
            EditorScheme::Dark => EditorPalette::DARK,
            EditorScheme::Sepia => EditorPalette::SEPIA,
            EditorScheme::SolarizedDark => EditorPalette::SOLARIZED_DARK,
        }
    }

    /// Resolves the editor colors for the current app visuals.
    pub fn palette(&self, ui: &egui::Ui) -> EditorPalette {
        self.palette_for_visuals(ui.visuals())
    }
}

#[cfg(test)]
#[path = "tests/settings.rs"]
mod tests;
