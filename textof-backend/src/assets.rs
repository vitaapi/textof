//! Assets installation and health check.
//!
//! `textof` keeps HTML template and user-selectable CSS styles in the user's
//! data directory, normally:
//! - `~/.local/share/textof/assets/` on Linux;
//! - `~/Library/Application Support/textof/assets` on macOS;
//! - `C:\Users\user\AppData\Roaming\textof\assets` on Windows.
//!
//! Assets can be edited locally, but the built-in template and styles are
//! compiled into the binary with `include_str!`, so a fresh installation works
//! offline and can always repair missing or stale built-in files.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use crate::error::{Result, TextofError};

/// Environment variable that overrides the platform data directory.
///
/// This is mainly useful for tests, portable installations, and people who
/// keep their documents on a different disk.
pub const TEXTOF_ASSETS_DIR: &str = "TEXTOF_ASSETS_DIR";

/// Default CSS style
pub const DEFAULT_STYLE: &str = "gost-2017";

/// File name of the HTML wrapper template.
pub(crate) const TEMPLATE_FILE: &str = "template.html";

/// File extension used by style sheets in the assets directory.
pub(crate) const STYLE_EXTENSION: &str = "css";

/// Assets compiled into the binary.
///
/// These are installed on first use and refreshed when the compiled copy
/// changes. Styles under other names are custom and left untouched.
const EMBEDDED_ASSETS: &[(&str, &str)] = &[
    (TEMPLATE_FILE, include_str!("../assets/template.html")),
    ("gost-2017.css", include_str!("../assets/gost-2017.css")),
    (
        "school-project.css",
        include_str!("../assets/school-project.css"),
    ),
    ("github.css", include_str!("../assets/github.css")),
    ("dark.css", include_str!("../assets/dark.css")),
];

/// Information about one installed style sheet.
#[derive(Debug, Clone)]
pub struct StyleInfo {
    /// Style name without the `.css` extension, suitable for `--style`.
    pub name: String,
    /// Absolute path of the style sheet.
    pub path: PathBuf,
    /// File size in bytes.
    pub size_bytes: u64,
}

/// Result of checking the local asset installation.
#[derive(Debug, Clone)]
pub struct HealthReport {
    /// Directory with templates and styles.
    pub assets_dir: PathBuf,
    /// Whether HTML template exists.
    pub template_exists: bool,
    /// Installed style sheets, sorted by name.
    pub styles: Vec<StyleInfo>,
    /// Embedded assets that are absent from the assets directory.
    pub missing_embedded_assets: Vec<&'static str>,
}

impl HealthReport {
    /// Returns `true` when the template and at least one style are installed and
    /// every embedded asset is present.
    pub fn is_healthy(&self) -> bool {
        self.template_exists && !self.styles.is_empty() && self.missing_embedded_assets.is_empty()
    }
}

/// Resolves the directory with template and style sheets.
///
/// The [`TEXTOF_ASSETS_DIR`] environment variable is used when it is non-empty.
/// Otherwise the platform data directory plus `textof/assets` is used, e.g.
/// - `~/.local/share/textof/assets` on Linux;
/// - `~/Library/Application Support/textof/assets` on macOS;
/// - `C:\Users\user\AppData\Roaming\textof\assets` on Windows.
pub fn assets_dir() -> Result<PathBuf> {
    if let Some(dir) = env::var_os(TEXTOF_ASSETS_DIR)
        && !dir.is_empty()
    {
        return Ok(PathBuf::from(dir));
    }

    let data_dir = dirs::data_dir().ok_or(TextofError::DataDirUnavailable)?;
    Ok(data_dir.join("textof").join("assets"))
}

/// Creates the assets directory if it does not exist and returns its path.
pub fn ensure_assets_dir() -> Result<PathBuf> {
    let dir = assets_dir()?;
    // Creates parents as needed and is a no-op when the directory exists.
    fs::create_dir_all(&dir)
        .map_err(|source| TextofError::io(&dir, "create assets directory", source))?;
    Ok(dir)
}

/// Rewrites embedded assets whose installed copy differs from the binary.
///
/// The compiled files are authoritative, so a changed template or style sheet
/// is never masked by an old file left in the data directory. Styles under
/// other names are untouched. Returns the number of files that were written.
fn refresh_embedded_assets_in(dir: &Path) -> Result<usize> {
    let mut written = 0;

    for (name, contents) in EMBEDDED_ASSETS {
        let path = dir.join(name);
        if fs::read_to_string(&path).ok().as_deref() != Some(*contents) {
            fs::write(&path, contents)
                .map_err(|source| TextofError::io(&path, "write asset", source))?;
            written += 1;
        }
    }

    Ok(written)
}

/// Ensures that the assets directory exists and contains the current built-in
/// assets, returning its path.
fn ensure_assets_ready() -> Result<PathBuf> {
    let dir = ensure_assets_dir()?;
    refresh_embedded_assets_in(&dir)?;
    Ok(dir)
}

/// Makes sure `textof` has a usable set of assets.
pub fn ensure_assets() -> Result<()> {
    ensure_assets_ready().map(|_| ())
}

/// Normalizes a user-supplied style name.
///
/// Surrounding whitespace and an optional `.css` suffix are removed.
/// Only ASCII letters, digits, `-`, and `_` are accepted.
pub fn normalize_style_name(name: &str) -> Result<String> {
    let name = name.trim();
    let name = name.strip_suffix(".css").unwrap_or(name);

    let valid = !name.is_empty()
        && name
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_');

    if valid {
        Ok(name.to_owned())
    } else {
        Err(TextofError::InvalidStyleName(name.to_owned()))
    }
}

/// Lists every style in `dir`, sorted alphabetically.
///
/// A directory that does not exist is reported as an empty list; this is what
/// lets the health check describe a fresh installation without creating it.
fn styles_in(dir: &Path) -> Result<Vec<StyleInfo>> {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(source) => return Err(TextofError::io(dir, "read assets directory", source)),
    };

    let mut styles = Vec::new();

    for entry in entries {
        let entry =
            entry.map_err(|source| TextofError::io(dir, "read assets directory entry", source))?;
        let path = entry.path();

        // Skip directories and non-CSS files.
        if !path.is_file() || path.extension().and_then(|ext| ext.to_str()) != Some(STYLE_EXTENSION)
        {
            continue;
        }

        let Some(name) = path.file_stem().and_then(|stem| stem.to_str()) else {
            continue;
        };

        if name.starts_with('.') {
            continue;
        }

        let size_bytes = entry
            .metadata()
            .map_err(|source| TextofError::io(&path, "read style metadata", source))?
            .len();

        styles.push(StyleInfo {
            name: name.to_owned(),
            path,
            size_bytes,
        });
    }

    styles.sort_by(|left, right| left.name.cmp(&right.name));
    Ok(styles)
}

/// Lists every installed style, sorted alphabetically.
///
/// Missing assets are installed first, so a render never starts with an empty
/// style list on a fresh installation.
pub fn available_styles() -> Result<Vec<StyleInfo>> {
    styles_in(&ensure_assets_ready()?)
}

/// Reads a style sheet from the assets directory.
///
/// # Errors
///
/// Returns [`TextofError::StyleNotFound`] when the style does not exist and
/// [`TextofError::InvalidStyleName`] when the name is not correct.
pub fn load_style_css(style: &str) -> Result<String> {
    let name = normalize_style_name(style)?;
    let path = ensure_assets_ready()?.join(format!("{name}.{STYLE_EXTENSION}"));

    fs::read_to_string(&path).map_err(|source| match source.kind() {
        std::io::ErrorKind::NotFound => TextofError::StyleNotFound(name),
        _ => TextofError::io(&path, "read style", source),
    })
}

/// Reads the HTML wrapper template from the assets directory.
pub fn load_template() -> Result<String> {
    let path = ensure_assets_ready()?.join(TEMPLATE_FILE);

    fs::read_to_string(&path).map_err(|source| match source.kind() {
        std::io::ErrorKind::NotFound => TextofError::MissingAsset(TEMPLATE_FILE.to_owned()),
        _ => TextofError::io(&path, "read HTML template", source),
    })
}

/// Inspects the local assets directory without changing it.
///
/// Unlike [`ensure_assets`], this does not create the directory or install
/// missing files, so the report can describe a broken or fresh installation
/// instead of silently repairing it.
pub fn health_check() -> Result<HealthReport> {
    health_in(&assets_dir()?)
}

/// Builds a health report for one directory without modifying it.
fn health_in(dir: &Path) -> Result<HealthReport> {
    let template_exists = dir.join(TEMPLATE_FILE).is_file();
    let styles = styles_in(dir)?;
    let missing_embedded_assets = EMBEDDED_ASSETS
        .iter()
        .filter_map(|(name, _)| (!dir.join(name).is_file()).then_some(*name))
        .collect();

    Ok(HealthReport {
        assets_dir: dir.to_path_buf(),
        template_exists,
        styles,
        missing_embedded_assets,
    })
}

#[cfg(test)]
#[path = "tests/assets.rs"]
mod tests;
