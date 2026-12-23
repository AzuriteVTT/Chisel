//! Command-line interface for the `chisel` validator.

mod errors;

use crate::errors::{ChiselExitCode, JsonLoadError};
use chisel::{HasDiagnostics, ToJson, ValidationError, ValidationOutcome};
use clap::{Parser, Subcommand, ValueEnum};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// Parsed command-line arguments.
#[derive(Debug, Parser)]
#[command(version, about, long_about)]
struct Args {
    /// The subcommand to run.
    #[command(subcommand)]
    command: Commands,
    /// The format of the output.
    #[arg(short, long, value_enum, global=true, default_value_t = OutputFormat::Text)]
    format: OutputFormat,
}

/// The available subcommands.
#[derive(Debug, Subcommand)]
pub enum Commands {
    /// Validate a JSON data file against a JSON Schema.
    Validate {
        /// Path to the JSON Schema file.
        #[arg(short, long)]
        schema: PathBuf,
        /// Path to the JSON data file to validate.
        data: PathBuf,
    },
}

/// How results are printed.
#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum OutputFormat {
    /// Human-readable text (with diagnostics on `stderr` for failures).
    Text,
    /// Machine-readable JSON (printed on `stdout`).
    Json,
}

/// Opens and parses a JSON file, mapping I/O and parse failures to
/// `JsonLoadError`.
///
/// # Parameters
///
/// - `path`: [`impl AsRef<Path>`] - The path to the JSON file to load.
fn load_json(path: impl AsRef<Path>) -> Result<Value, JsonLoadError> {
    let path = path.as_ref();
    // let file = File::open(path).map_err(|source| JsonLoadError::new_io(path, source))?;
    // let json = serde_json::from_reader(file).map_err(|source| JsonLoadError::new_parse(path, source))?;
    let bytes = fs::read(path).map_err(|e| JsonLoadError::new_io(path, e))?;
    let json = serde_json::from_slice(&bytes).map_err(|e| JsonLoadError::new_parse(path, e))?;
    Ok(json)
}

/// Prints a validation report in the requested format.
///
/// Successful text output and JSON responses are written to `stdout`; human-
/// readable failure diagnostics are written to `stderr`.
///
/// # Parameters
///
/// - `report`: `&(impl `[`HasDiagnostics`]` + `[`ToJson`]`)` - The validation result to print.
/// - `format`: [`OutputFormat`] - How the report should be rendered.
/// - `summary`: `impl AsRef<str>` - A short human-readable summary.
/// - `code`: [`ChiselExitCode`] - The process exit code to return.
///
/// # Returns
/// 
/// The supplied [`ChiselExitCode`].
fn print_report(
    report: &(impl HasDiagnostics + ToJson),
    format: OutputFormat,
    summary: impl AsRef<str>,
    code: ChiselExitCode,
) -> ChiselExitCode {
    let summary = summary.as_ref();
    match format {
        OutputFormat::Json => println!("{:#}", report.to_value()),
        OutputFormat::Text => match code {
            ChiselExitCode::Success => println!("{summary}"),
            _ => {
                eprintln!("{summary}");
                for diagnostic in report.diagnostics() {
                    eprintln!("  {diagnostic}");
                }
            }
        },
    }

    code
}

fn print_load_error(error: &JsonLoadError, format: OutputFormat) -> ChiselExitCode {
    match format {
        OutputFormat::Json => println!("{:#}", error.to_value()),
        OutputFormat::Text => eprintln!("{error}"),
    }
    error.exit_code()
}

/// Loads the schema and data, validates, and prints the resulting report.
///
/// # Parameters
///
/// - `schema`: [`impl AsRef<Path>`] - The path to the JSON Schema file.
/// - `data`: [`impl AsRef<Path>`] - The path to the JSON data file to validate.
/// - `format`: [`OutputFormat`] - How the report should be rendered.
fn run_validate(
    schema: impl AsRef<Path>,
    data: impl AsRef<Path>,
    format: OutputFormat,
) -> ChiselExitCode {
    let (schema, data) = (schema.as_ref(), data.as_ref());
    let s = match load_json(schema) {
        Ok(s) => s,
        Err(e) => return print_load_error(&e, format),
    };
    let d = match load_json(data) {
        Ok(s) => s,
        Err(e) => return print_load_error(&e, format),
    };
    match chisel::validate(&d, &s) {
        Ok(report @ ValidationOutcome::Valid) => print_report(
            &report,
            format,
            "Validation successful",
            ChiselExitCode::Success,
        ),
        Ok(report @ ValidationOutcome::InvalidData { .. }) => {
            print_report(&report, format, "Invalid data", ChiselExitCode::InvalidData)
        }
        Err(report @ ValidationError::InvalidSchema { .. }) => print_report(
            &report,
            format,
            "Invalid schema",
            ChiselExitCode::InvalidSchema,
        ),
    }
}

fn main() -> ExitCode {
    // Replace the default panic handler with friendlier output.
    human_panic::setup_panic!();

    let args = Args::parse();
    match args.command {
        Commands::Validate { schema, data } => run_validate(schema, data, args.format).into(),
    }
}
