//! Core library for TEXTOF.
//!
//! `textof-backend` turns Markdown into a complete, styled HTML document. It
//! also owns the user's asset directory, which contains the HTML wrapper
//! template and the selectable CSS styles.
//!
//! # Quick start
//!
//! ```no_run
//! use std::path::Path;
//! use textof_backend::convert_file;
//!
//! let result = convert_file(
//!     Path::new("report.md"),
//!     None,
//!     Some("gost-2017"),
//!     Some("ru"),
//! )?;
//! println!("wrote {}", result.output.display());
//! # Ok::<(), textof_backend::TextofError>(())
//! ```

#![forbid(unsafe_code)]

pub mod assets;
pub mod error;
pub mod render;
pub mod title_page;

pub use assets::{
    DEFAULT_STYLE, HealthReport, StyleInfo, available_styles, ensure_assets, health_check,
    load_style_css, load_template, normalize_style_name,
};
pub use error::{Result, TextofError};
pub use render::{
    ConvertResult, DEFAULT_LANG, GENERATOR, MERMAID_ENDPOINT, convert_file, document_title,
    gather_into_html, render_markdown, write_html_file,
};
pub use title_page::{TitlePage, parse_title_page};
