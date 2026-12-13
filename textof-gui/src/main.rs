//! TEXTOF desktop application entry point.
//!
//! Run it with:
//!
//! ```text
//! cargo run -p textof-gui
//! ```

#![forbid(unsafe_code)]

mod app;
mod highlight;
mod language;
mod settings;

use eframe::egui;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_app_id("textof")
            .with_title("TEXTOF")
            .with_min_inner_size([680.0, 460.0]),
        ..Default::default()
    };

    eframe::run_native(
        "TEXTOF",
        options,
        Box::new(|cc| Ok(Box::new(app::TextofApp::new(cc)))),
    )
}
