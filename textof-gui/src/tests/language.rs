//! Tests for the interface language strings.

use super::*;

#[test]
fn language_codes_match_the_renderer() {
    assert_eq!(Language::Russian.code(), "ru");
    assert_eq!(Language::English.code(), "en");
}

#[test]
fn language_labels_are_written_in_that_language() {
    assert_eq!(Language::Russian.label(), "Русский");
    assert_eq!(Language::English.label(), "English");
}

#[test]
fn every_interface_string_is_filled_in() {
    for language in Language::ALL {
        let text = language.text();
        for (name, value) in [
            ("file", text.file),
            ("new", text.new),
            ("open", text.open),
            ("save", text.save),
            ("settings", text.settings),
            ("open_in_browser", text.open_in_browser),
            ("editor_hint", text.editor_hint),
            ("language", text.language),
            ("app_scale", text.app_scale),
            ("apply", text.apply),
            ("font", text.font),
            ("font_size", text.font_size),
            ("app_theme", text.app_theme),
            ("editor_colors", text.editor_colors),
            ("system", text.system),
            ("light", text.light),
            ("dark", text.dark),
            ("follow_app_theme", text.follow_app_theme),
            ("sepia", text.sepia),
            ("solarized_dark", text.solarized_dark),
            ("font_picker_title", text.font_picker_title),
            ("search_fonts_hint", text.search_fonts_hint),
            ("built_in", text.built_in),
            ("scanning_fonts", text.scanning_fonts),
            ("font_scan_failed", text.font_scan_failed),
            ("installed_families", text.installed_families),
            ("matching_families", text.matching_families),
            ("font_picker_hint", text.font_picker_hint),
            ("mono_suffix", text.mono_suffix),
            ("monospace", text.monospace),
            ("proportional", text.proportional),
            ("preview_title", text.preview_title),
        ] {
            assert!(!value.trim().is_empty(), "{name} is empty for {language:?}");
        }
    }
}

#[test]
fn menus_and_settings_are_translated() {
    let ru = Language::Russian.text();
    let en = Language::English.text();

    assert_eq!(ru.file, "Файл");
    assert_eq!(en.file, "File");
    assert_eq!(ru.new, "Создать");
    assert_eq!(en.new, "New");
    assert_eq!(ru.settings, "Настройки");
    assert_eq!(en.settings, "Settings");
    assert_eq!(ru.open_in_browser, "Открыть в браузере");
    assert_eq!(ru.language, "Язык");
    assert_eq!(en.language, "Language");
    assert_ne!(ru.editor_hint, en.editor_hint);
}

#[test]
fn russian_and_english_tables_are_both_complete() {
    let ru = Language::Russian.text();
    let en = Language::English.text();

    assert_ne!(ru.file, en.file);
    assert_eq!(ru.solarized_dark, en.solarized_dark);
    // The two tables differ, even where a proper name is shared.
    assert_ne!(ru, en);
}
