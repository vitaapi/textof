//! Tests for asset discovery, validation, and style-name handling.

use super::*;

#[test]
fn normalizes_style_names() {
    assert_eq!(normalize_style_name(" gost-2017 ").unwrap(), "gost-2017");
    assert_eq!(normalize_style_name("dark.css").unwrap(), "dark");
}

#[test]
fn rejects_path_traversal() {
    assert!(normalize_style_name("../secret").is_err());
    assert!(normalize_style_name("foo/bar").is_err());
    assert!(normalize_style_name("").is_err());
    assert!(normalize_style_name("...").is_err());
}

#[test]
fn embedded_assets_are_valid() {
    assert!(!EMBEDDED_ASSETS.is_empty());
    for (name, contents) in EMBEDDED_ASSETS {
        assert!(!name.is_empty());
        assert!(!contents.trim().is_empty());
        assert_eq!(*name, name.trim());
    }
}

#[test]
fn scanning_styles_does_not_create_the_directory() {
    let dir = env::temp_dir().join(format!("textof-health-missing-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);

    let styles = styles_in(&dir).expect("a missing directory is not an error");

    assert!(styles.is_empty());
    assert!(!dir.exists(), "the scan must not create the directory");
}

#[test]
fn refreshes_builtin_assets_and_leaves_custom_styles() {
    let dir = env::temp_dir().join(format!("textof-asset-refresh-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("test directory should be created");
    refresh_embedded_assets_in(&dir).expect("assets should install");

    let custom = dir.join("custom.css");
    fs::write(&custom, "custom style").expect("custom style should be writable");
    fs::write(dir.join(TEMPLATE_FILE), "stale template").expect("template should be writable");

    let written = refresh_embedded_assets_in(&dir).expect("the refresh should work");

    assert_eq!(written, 1, "only the changed built-in is rewritten");
    let template = fs::read_to_string(dir.join(TEMPLATE_FILE)).expect("template readable");
    assert!(template.contains("id=\"textof-root\""));
    assert_eq!(
        fs::read_to_string(&custom).expect("custom style readable"),
        "custom style"
    );

    let written = refresh_embedded_assets_in(&dir).expect("the second refresh should work");
    assert_eq!(written, 0, "matching assets are not rewritten");

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn health_reports_a_fresh_installation_without_creating_it() {
    let dir = env::temp_dir().join(format!("textof-health-fresh-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);

    let report = health_in(&dir).expect("health check should work without a directory");

    assert!(!report.template_exists);
    assert!(report.styles.is_empty());
    assert_eq!(report.missing_embedded_assets.len(), EMBEDDED_ASSETS.len());
    assert!(!report.is_healthy());
    assert!(
        !dir.exists(),
        "the health check must not create the directory"
    );
}

#[test]
fn health_reports_an_installed_directory() {
    let dir = env::temp_dir().join(format!("textof-health-ready-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("test directory should be created");
    refresh_embedded_assets_in(&dir).expect("assets should install");

    let report = health_in(&dir).expect("health check should work");

    assert!(report.template_exists);
    assert_eq!(report.styles.len(), 4);
    assert!(report.missing_embedded_assets.is_empty());
    assert!(report.is_healthy());

    let _ = fs::remove_dir_all(&dir);
}
