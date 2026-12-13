//! CLI for textof.

use std::path::PathBuf;
use std::process::ExitCode;

use clap::Parser;
use textof_backend::{
    ConvertResult, DEFAULT_LANG, HealthReport, Result, convert_file, health_check,
};

/// Exit code used when the command itself failed, for example because an input
/// file could not be read.
const EXIT_FAILURE: u8 = 1;

/// Exit code used when the health check found a broken setup.
const EXIT_PROBLEM: u8 = 2;

const LONG_ABOUT: &str = r#"Converts Markdown into a styled, self-contained HTML
document. Assets are installed into the user data directory automatically."#;

/// Convert Markdown into a styled HTML document.
#[derive(Debug, Parser)]
#[command(
    name = "textof-cli",
    version,
    about = "Converts Markdown into a styled, self-contained HTML document",
    long_about = LONG_ABOUT,
)]
struct Cli {
    /// Markdown (input) file to convert.
    #[arg(value_name = "INPUT", required_unless_present = "health")]
    input: Option<PathBuf>,

    /// Style name from the assets directory (for example `gost-2017`).
    #[arg(short, long, value_name = "STYLE")]
    style: Option<String>,

    /// Document language for the `lang` attribute and contents heading.
    #[arg(long, value_name = "LANG", default_value = DEFAULT_LANG)]
    lang: String,

    /// Output HTML file. Defaults to the input name with an `.html` extension.
    #[arg(short, long, value_name = "FILE")]
    output: Option<PathBuf>,

    /// Check the local assets installation and list available styles.
    #[arg(long)]
    health: bool,
}

/// Executes the parsed command.
fn run(cli: Cli) -> Result<ExitCode> {
    if cli.health {
        return Ok(if print_health()? {
            ExitCode::SUCCESS
        } else {
            ExitCode::from(EXIT_PROBLEM)
        });
    }

    let input = cli
        .input
        .expect("clap requires an input unless --health is given");

    let result = convert_file(
        &input,
        cli.output.as_deref(),
        cli.style.as_deref(),
        Some(&cli.lang),
    )?;
    print_conversion(&result);

    Ok(ExitCode::SUCCESS)
}

/// Prints the result of a successful conversion.
fn print_conversion(result: &ConvertResult) {
    println!(
        "Rendered {} -> {}",
        result.input.display(),
        result.output.display()
    );
    println!("  style: {}", result.style);
    println!("  size:  {}", format_bytes(result.bytes));
}

/// Prints a health report and returns whether the installation is healthy.
fn print_health() -> Result<bool> {
    let report = health_check()?;
    print_health_report(&report);
    Ok(report.is_healthy())
}

/// Formats a [`HealthReport`] for humans.
fn print_health_report(report: &HealthReport) {
    println!("Assets directory: {}", report.assets_dir.display());
    println!(
        "Template:\t{}",
        if report.template_exists {
            "exists"
        } else {
            "MISSING"
        }
    );

    println!(
        "Styles\t{}",
        if report.styles.is_empty() {
            "None".to_owned()
        } else {
            format!("({})", report.styles.len())
        }
    );
    if !report.styles.is_empty() {
        for style in &report.styles {
            println!(
                "  - {:<20} {:>10}  {}",
                style.name,
                format_bytes(style.size_bytes),
                style.path.display()
            );
        }
    }

    if !report.missing_embedded_assets.is_empty() {
        println!("Missing embedded assets:");
        for asset in &report.missing_embedded_assets {
            println!("  - {asset}");
        }
    }

    println!(
        "Status:\t{}",
        if report.is_healthy() {
            "healthy"
        } else {
            "UNHEALTHY"
        }
    );
}

/// Formats a byte count using binary units.
fn format_bytes(bytes: u64) -> String {
    const KIB: f64 = 1024.0;
    const MIB: f64 = 1024.0 * 1024.0;

    let bytes = bytes as f64;
    if bytes >= MIB {
        format!("{:.1} MiB", bytes / MIB)
    } else if bytes >= KIB {
        format!("{:.1} KiB", bytes / KIB)
    } else {
        format!("{bytes:.0} B")
    }
}

fn main() -> ExitCode {
    let cli = Cli::parse();

    match run(cli) {
        Ok(exit_code) => exit_code,
        Err(error) => {
            eprintln!("textof: error: {error}");
            ExitCode::from(EXIT_FAILURE)
        }
    }
}
