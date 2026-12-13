//! Tests for font and palette resolution.

use super::*;

#[test]
fn font_id_tracks_family_and_size() {
    let settings = Settings {
        font: EditorFont::Proportional,
        font_size: 18.0,
        ..Default::default()
    };

    assert_eq!(
        settings.font_id(),
        FontId::new(18.0, FontFamily::Proportional)
    );
}

#[test]
fn installed_font_uses_a_named_family() {
    let settings = Settings {
        font: EditorFont::Installed("Arial".to_owned()),
        ..Default::default()
    };

    assert_eq!(
        settings.font_id(),
        FontId::new(14.0, FontFamily::Name("Arial".into()))
    );
}

#[test]
fn default_interface_language_is_russian() {
    assert_eq!(Settings::default().language, Language::Russian);
}

#[test]
fn font_and_scheme_labels_follow_the_interface_language() {
    assert_eq!(
        EditorFont::Monospace.label(Language::Russian),
        "Моноширинный"
    );
    assert_eq!(
        EditorFont::Proportional.label(Language::English),
        "Proportional"
    );

    let installed = EditorFont::Installed("Arial".to_owned());
    assert_eq!(installed.label(Language::Russian), "Arial");

    assert_eq!(EditorScheme::Sepia.label(Language::Russian), "Сепия");
    assert_eq!(EditorScheme::Light.label(Language::English), "Light");
}

#[test]
fn explicit_schemes_ignore_app_visuals() {
    let dark_visuals = egui::Visuals::dark();
    let light_visuals = egui::Visuals::light();

    let follow = Settings {
        scheme: EditorScheme::FollowAppTheme,
        ..Default::default()
    };
    assert_eq!(
        follow.palette_for_visuals(&dark_visuals).background,
        dark_visuals.text_edit_bg_color()
    );
    assert_ne!(
        follow.palette_for_visuals(&dark_visuals).background,
        follow.palette_for_visuals(&light_visuals).background
    );

    let light = Settings {
        scheme: EditorScheme::Light,
        ..Default::default()
    };
    assert_eq!(
        light.palette_for_visuals(&dark_visuals).background,
        EditorPalette::LIGHT.background
    );

    let dark = Settings {
        scheme: EditorScheme::Dark,
        ..Default::default()
    };
    assert_eq!(
        dark.palette_for_visuals(&light_visuals).background,
        EditorPalette::DARK.background
    );
}
