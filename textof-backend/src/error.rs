//! Error types shared by the TEXTOF backend.

use std::path::{Path, PathBuf};

use thiserror::Error;

/// Everything that can go wrong while managing assets or rendering a document.
#[derive(Debug, Error)]
pub enum TextofError {
    /// The operating system did not provide a per-user data directory.
    #[error(
        "could not find a per-user data directory; set TEXTOF_ASSETS_DIR to choose one explicitly"
    )]
    DataDirUnavailable,

    /// A filesystem operation failed.
    #[error("failed to {action} `{path}`: {source}")]
    Io {
        /// Short description of the failed operation.
        action: &'static str,
        /// File or directory involved in the operation.
        path: PathBuf,
        /// Underlying filesystem error.
        #[source]
        source: std::io::Error,
    },

    /// A requested style is not installed in the assets directory.
    #[error("style `{0}` not found; run `textof-cli --health` to list installed styles")]
    StyleNotFound(String),

    /// A style name contains characters that could escape the assets directory.
    #[error("invalid style name `{0}`: use only ASCII letters, digits, `-` and `_`")]
    InvalidStyleName(String),

    /// A required asset is missing after the embedded assets were installed.
    #[error("required asset `{0}` is missing from the assets directory")]
    MissingAsset(String),

    /// Markdown could not be parsed or serialized to HTML.
    #[error("failed to parse or render Markdown: {0}")]
    Render(String),
}

impl TextofError {
    /// Builds a [`TextofError::Io`] with a human-readable action and path.
    pub(crate) fn io(path: &Path, action: &'static str, source: std::io::Error) -> Self {
        Self::Io {
            action,
            path: path.to_path_buf(),
            source,
        }
    }
}

/// Result alias used across the backend.
pub type Result<T> = std::result::Result<T, TextofError>;
