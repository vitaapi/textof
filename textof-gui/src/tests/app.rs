//! Tests for the application shell and font catalog.

use super::*;

#[test]
fn task_reports_a_completed_value() {
    let ctx = egui::Context::default();
    let (tx, rx) = mpsc::channel();
    let mut task = Task { receiver: Some(rx) };
    tx.send(7_u8).unwrap();

    assert!(matches!(task.poll(&ctx), TaskOutcome::Completed(7)));
    assert!(!task.is_running(), "a finished task should be cleared");
    assert!(task.receiver.is_none(), "a finished task should be cleared");
}

#[test]
fn task_stays_pending_while_the_worker_runs() {
    let ctx = egui::Context::default();
    let (_tx, rx) = mpsc::channel::<u8>();
    let mut task = Task { receiver: Some(rx) };

    assert!(matches!(task.poll(&ctx), TaskOutcome::Pending));
    assert!(task.is_running());
    assert!(task.receiver.is_some(), "the receiver should be kept");
}

#[test]
fn task_reports_a_disconnected_worker() {
    let ctx = egui::Context::default();
    let (tx, rx) = mpsc::channel::<u8>();
    let mut task = Task { receiver: Some(rx) };
    drop(tx);

    assert!(matches!(task.poll(&ctx), TaskOutcome::Disconnected));
    assert!(task.receiver.is_none());
}

#[test]
fn replaces_the_target_file_without_leaving_a_temporary_file() {
    let dir = std::env::temp_dir().join(format!("textof-atomic-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("test directory should be created");
    let path = dir.join("document.md");
    std::fs::write(&path, "old").expect("existing file should be writable");

    write_atomic(&path, "new").expect("the atomic write should succeed");

    assert_eq!(
        std::fs::read_to_string(&path).expect("file should be readable"),
        "new"
    );
    let entries = std::fs::read_dir(&dir)
        .expect("test directory should be readable")
        .count();
    assert_eq!(entries, 1, "the temporary file should be renamed away");

    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn atomic_write_preserves_file_permissions() {
    use std::os::unix::fs::PermissionsExt;

    let dir = std::env::temp_dir().join(format!("textof-atomic-mode-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("test directory should be created");
    let path = dir.join("private.md");
    std::fs::write(&path, "old").expect("existing file should be writable");
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))
        .expect("test file permissions should be set");

    write_atomic(&path, "new").expect("the atomic write should succeed");

    let mode = std::fs::metadata(&path)
        .expect("file should be readable")
        .permissions()
        .mode()
        & 0o777;
    assert_eq!(mode, 0o600, "saving must keep the original permissions");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn new_document_template_shows_common_markdown() {
    assert!(NEW_FILE_TEMPLATE.contains("# "));
    assert!(NEW_FILE_TEMPLATE.contains("**bold**"));
    assert!(NEW_FILE_TEMPLATE.contains("```"));
    assert!(NEW_FILE_TEMPLATE.contains("| Column A |"));
}

#[test]
fn startup_document_is_the_bilingual_showcase() {
    assert!(STARTUP_DOCUMENT.starts_with("---\n"));
    assert!(STARTUP_DOCUMENT.contains("TEXTOF Showcase"));
    assert!(STARTUP_DOCUMENT.contains("Витрина возможностей"));
    assert!(STARTUP_DOCUMENT.contains("```mermaid"));
    assert!(STARTUP_DOCUMENT.contains("| Left / Слева |"));
    assert!(STARTUP_DOCUMENT.contains("[^note]"));
    assert!(STARTUP_DOCUMENT.contains("$`a^2 + b^2 = c^2`$"));
    assert!(STARTUP_DOCUMENT.contains("<details>"));
    assert_ne!(STARTUP_DOCUMENT, NEW_FILE_TEMPLATE);
}

#[test]
fn browser_preview_title_prefers_the_title_page_topic() {
    let markdown = "---\ntopic: Preview report\n---\n\n# Heading\n";

    assert_eq!(preview_title(markdown, Language::Russian), "Preview report");
}

#[test]
fn browser_preview_title_falls_back_to_the_first_heading() {
    assert_eq!(preview_title("# Heading\n", Language::English), "Heading");
}

#[test]
fn browser_preview_title_falls_back_to_a_localized_name() {
    assert_eq!(preview_title("", Language::Russian), "Предпросмотр TEXTOF");
    assert_eq!(preview_title("", Language::English), "TEXTOF Preview");
}

#[test]
fn file_menu_labels_follow_the_interface_language() {
    assert_eq!(FileAction::New.label(Language::Russian.text()), "Создать");
    assert_eq!(FileAction::Open.label(Language::English.text()), "Open");
    assert_eq!(
        FileAction::Save.label(Language::Russian.text()),
        "Сохранить"
    );
}

#[test]
fn browser_preview_uses_a_per_process_html_file() {
    let path = preview_path();

    assert_eq!(path.extension().and_then(|ext| ext.to_str()), Some("html"));
    assert!(
        path.file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.contains(&std::process::id().to_string()))
    );
}

#[test]
fn scans_and_reads_a_font_face() {
    let catalog = scan_installed_fonts();
    let Some(font) = catalog.families.first() else {
        // Minimal environments may have no fonts at all.
        return;
    };

    let bytes = catalog
        .db
        .with_face_data(font.id, |bytes, _index| bytes.len())
        .expect("font face data should be readable");

    assert!(bytes > 0, "font file should not be empty");
}

#[test]
fn registered_font_can_be_laid_out() {
    let catalog = scan_installed_fonts();
    let Some(font) = catalog.families.first() else {
        return;
    };
    let Some(data) = catalog.db.with_face_data(font.id, |bytes, index| {
        egui::FontData::from_blob(Arc::new(bytes.to_vec()), index)
    }) else {
        return;
    };

    let ctx = egui::Context::default();
    let family = egui::FontFamily::Name(font.name.as_str().into());
    ctx.add_font(egui::FontInsert::new(
        "textof-test-font",
        data,
        vec![egui::InsertFontFamily {
            family: family.clone(),
            priority: egui::FontPriority::Highest,
        }],
    ));

    let galley_size = std::cell::Cell::new(egui::Vec2::ZERO);
    let output = ctx.run_ui(egui::RawInput::default(), |ui| {
        let galley = ui.fonts_mut(|fonts| {
            let mut job = egui::text::LayoutJob::default();
            job.append(
                "Hello",
                0.0,
                egui::TextFormat::simple(
                    egui::FontId::new(16.0, family.clone()),
                    egui::Color32::WHITE,
                ),
            );
            fonts.layout_job(job)
        });
        galley_size.set(galley.size());
    });
    output.drop_without_applying_deltas();

    assert!(
        galley_size.get().x > 0.0,
        "font should lay out visible text"
    );
}
