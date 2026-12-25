//! Command-line interface for the `chisel` validator.

mod errors;

use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;

use chisel::{
    HasDiagnostics, ToJson, ValidationContext, ValidationError, ValidationOutcome,
    ValidationRequest,
};
use clap::{ArgGroup, Parser, Subcommand, ValueEnum};
use serde_json::Value;
use url::Url;

use crate::errors::{ChiselExitCode, JsonLoadError};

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
    #[command(
        // Exactly one of "--schema_file" and "--schema_json" is required
        group(
            ArgGroup::new("schema_source")
                .required(true)
                .multiple(false)
                .args(["schema_file", "schema_json"])
        ),
        // Exactly one of "--data_file" and "--data_json" is required
        group(
            ArgGroup::new("data_source")
                .required(true)
                .multiple(false)
                .args(["data_file", "data_json"])
        )
    )]
    Validate {
        /// Path to the JSON Schema file.
        #[arg(long)]
        schema_file: Option<PathBuf>,
        /// A JSON Schema supplied directly.
        #[arg(long)]
        schema_json: Option<String>,
        /// Path to the JSON data file.
        #[arg(long)]
        data_file: Option<PathBuf>,
        /// JSON data supplied directly.
        #[arg(long)]
        data_json: Option<String>,
        /// Base URI to resolve reference paths against.
        #[arg(long)]
        base_uri: Option<String>,
    },
}

pub enum InputSource {
    File(PathBuf),
    Json(String),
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
fn load_json(input: &InputSource) -> Result<Value, JsonLoadError> {
    match input {
        InputSource::File(path) => {
            let bytes = fs::read(path).map_err(|e| JsonLoadError::io(path, e))?;
            let json =
                serde_json::from_slice(&bytes).map_err(|e| JsonLoadError::file_parse(path, e))?;
            Ok(json)
        },
        InputSource::Json(text) => serde_json::from_str(text).map_err(JsonLoadError::inline_parse),
    }
}

fn print_load_error(error: &JsonLoadError, format: OutputFormat) -> ChiselExitCode {
    match format {
        OutputFormat::Json => println!("{:#}", error.to_value()),
        OutputFormat::Text => eprintln!("{error}"),
    }
    error.exit_code()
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
            },
        },
    }

    code
}

fn select_source(file: Option<PathBuf>, json: Option<String>) -> Option<InputSource> {
    match (file, json) {
        // clap should prevent both flags from being invoked before reaching this function, but
        // we'll leave this little guard here as extra security
        (Some(path), None) => Some(InputSource::File(path)),
        (None, Some(payload)) => Some(InputSource::Json(payload)),
        _ => None,
    }
}

fn resolve_context(
    schema: &InputSource,
    base_uri: Option<&str>,
) -> Result<ValidationContext, JsonLoadError> {
    if let Some(uri) = base_uri {
        let url = Url::parse(uri)
            .map_err(|source| JsonLoadError::invalid_uri(uri.to_string(), source))?;
        return Ok(ValidationContext::builder()
            .base_uri(url.to_string())
            .build());
    }

    let context = match schema {
        InputSource::Json(_) => ValidationContext::default(),
        InputSource::File(path) => {
            let absolute = std::path::absolute(path)
                .map_err(|e| JsonLoadError::base_uri(path, e.to_string()))?;
            let uri = Url::from_file_path(&absolute).map_err(|_| {
                JsonLoadError::base_uri(path, "Could not convert path to file URI".into())
            })?;

            ValidationContext::builder()
                .base_uri(uri.to_string())
                .build()
        },
    };
    Ok(context)
}

/// Loads the schema and data, validates, and prints the resulting report.
///
/// # Parameters
///
/// - `schema`: [`InputSource`] - The source of the JSON Schema.
/// - `data`: [`InputSource`] - The source of the JSON data.
/// - `base_uri`: `Option<String>` - An explicit base URI overriding automatic base URI derivation.
/// - `format`: [`OutputFormat`] - How the report should be rendered.
fn run_validate(
    schema: InputSource,
    data: InputSource,
    base_uri: Option<String>,
    format: OutputFormat,
) -> ChiselExitCode {
    let validation_request = ValidationRequest::builder()
        .schema(match load_json(&schema) {
            Ok(s) => s,
            Err(e) => return print_load_error(&e, format),
        })
        .data(match load_json(&data) {
            Ok(s) => s,
            Err(e) => return print_load_error(&e, format),
        })
        .context(match resolve_context(&schema, base_uri.as_deref()) {
            Ok(ctx) => ctx,
            Err(e) => return print_load_error(&e, format),
        })
        .build();

    match validation_request.validate() {
        Ok(report @ ValidationOutcome::Valid) => print_report(
            &report,
            format,
            "Validation successful",
            ChiselExitCode::Success,
        ),
        Ok(report @ ValidationOutcome::InvalidData { .. }) => {
            print_report(&report, format, "Invalid data", ChiselExitCode::InvalidData)
        },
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
        Commands::Validate {
            schema_file,
            schema_json,
            data_file,
            data_json,
            base_uri,
        } => {
            let schema = select_source(schema_file, schema_json);
            let data = select_source(data_file, data_json);

            match (schema, data) {
                (Some(schema), Some(data)) => {
                    run_validate(schema, data, base_uri, args.format).into()
                },
                _ => ChiselExitCode::InvalidArguments.into(),
            }
        },
    }
}
