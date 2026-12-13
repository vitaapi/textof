//! Tests for Markdown construct detection.

use super::*;

#[test]
fn detects_headings_and_markers() {
    assert_eq!(heading_level("# Title"), Some(1));
    assert_eq!(heading_level("###### Six"), Some(6));
    assert_eq!(heading_level("#NoSpace"), None);
    assert_eq!(heading_level("####### Seven"), None);
    assert_eq!(
        heading_level("#\n"),
        Some(1),
        "an empty ATX heading is valid"
    );
    assert_eq!(heading_level("#\r\n"), Some(1));

    assert_eq!(list_marker_len("- item"), Some(2));
    assert_eq!(list_marker_len("12. item"), Some(4));
    assert_eq!(list_marker_len("word"), None);
}

#[test]
fn detects_fences_and_thematic_breaks() {
    assert!(Fence::open("```rust").is_some());
    assert!(Fence::open("~~~").is_some());
    assert!(Fence::open("code `inline`").is_none());
    assert!(Fence::open("    ```").is_none());
    assert!(Fence::open("``` `code`").is_none());

    assert!(is_thematic_break("---"));
    assert!(is_thematic_break(" *** "));
    assert!(!is_thematic_break("--"));
}

#[test]
fn closing_fences_match_the_opener() {
    let fence = Fence::open("````").expect("four backticks should open a fence");

    assert!(!fence.closes("```"));
    assert!(fence.closes("`````"));
    assert!(!fence.closes("```` text"));
}

#[test]
fn finds_delimited_inline_text() {
    assert_eq!(delimited("`code` rest", "`"), Some(("code", 6)));
    assert_eq!(delimited("**bold** rest", "**"), Some(("bold", 8)));
    assert_eq!(delimited("plain", "**"), None);
}

#[test]
fn colors_only_the_heading_marker_after_indentation() {
    let ctx = egui::Context::default();
    let font = FontId::monospace(14.0);
    let mut result = None;

    let output = ctx.run_ui(egui::RawInput::default(), |ui| {
        let colors = crate::settings::Settings::default().palette(ui);
        let galley = layout(ui, "  # Title\n", f32::INFINITY, &font, colors);
        let sections = galley
            .job
            .sections
            .iter()
            .map(|section| {
                let range = section.byte_range.start.0..section.byte_range.end.0;
                (galley.job.text[range].to_owned(), section.format.color)
            })
            .collect::<Vec<_>>();
        result = Some((sections, colors));
    });
    output.drop_without_applying_deltas();

    let (sections, colors) = result.expect("layout should produce text sections");
    assert!(sections.contains(&("  ".to_owned(), colors.foreground)));
    assert!(sections.contains(&("#".to_owned(), colors.marker)));
    assert!(sections.contains(&(" Title\n".to_owned(), colors.heading)));
}

#[test]
fn leaves_four_space_indented_code_plain() {
    let ctx = egui::Context::default();
    let font = FontId::monospace(14.0);
    let mut result = None;

    let output = ctx.run_ui(egui::RawInput::default(), |ui| {
        let colors = crate::settings::Settings::default().palette(ui);
        let galley = layout(ui, "    # code\n", f32::INFINITY, &font, colors);
        let sections = galley
            .job
            .sections
            .iter()
            .map(|section| {
                let range = section.byte_range.start.0..section.byte_range.end.0;
                (galley.job.text[range].to_owned(), section.format.color)
            })
            .collect::<Vec<_>>();
        result = Some((sections, colors));
    });
    output.drop_without_applying_deltas();

    let (sections, colors) = result.expect("layout should produce text sections");
    assert_eq!(
        sections,
        vec![("    # code\n".to_owned(), colors.foreground)]
    );
}
