//! Command-line interface for the `chisel` validator.

use std::fs;
use std::io::{self, Read};
use std::path::PathBuf;
use std::process::ExitCode;

use chisel::{
    DocumentOrigin, HasDiagnostics, JsonDocument, JsonError, SchemaDiscoveryError, ToJson,
    ValidationError, ValidationInput, ValidationOutcome, ValidationRequest,
    ValidationRequestContext,
};
use clap::{ArgGroup, Parser, Subcommand, ValueEnum};
use serde_json::{Value, json};
use url::Url;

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
enum Commands {
    #[command(
        group(
            ArgGroup::new("schema_source")
                .multiple(false)
                .args(["schema_file", "schema_json"])
        ),
        // Exactly one of "--data_file" and "--data_json" is required
        group(
            ArgGroup::new("data_source")
                .required(true)
                .multiple(false)
                .args(["data_file", "data_json", "stdin"])
        )
    )]
    Validate {
        /// Read an entire validation request from standard input.
        #[arg(
            long,
            conflicts_with_all = [
                "schema_file",
                "schema_json",
                "base_uri",
                "base_uri_schema",
                "base_uri_data",
            ]
        )]
        stdin: bool,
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
        /// Overrides both schema and data base URIs.
        #[arg(long, conflicts_with_all = ["base_uri_schema", "base_uri_data"])]
        base_uri: Option<String>,
        /// Overrides the schema's base URI.
        #[arg(long)]
        base_uri_schema: Option<String>,
        /// Overrides the data's base URI.
        #[arg(long)]
        base_uri_data: Option<String>,
    },
}

enum InputSource {
    File(PathBuf),
    Json(String),
}

/// How results are printed.
#[derive(Debug, Clone, Copy, ValueEnum)]
enum OutputFormat {
    /// Human-readable text (with diagnostics on `stderr` for failures).
    Text,
    /// Machine-readable JSON (printed on `stdout`).
    Json,
}

#[derive(Debug, thiserror::Error)]
enum StdinRequestError {
    #[error("base_uri cannot be combined with base_uri_schema or base_uri_data")]
    ConflictingBaseUris,

    #[error("Invalid validation request: {0}")]
    InvalidRequest(#[source] serde_json::Error),

    #[error("Unable to parse validation request: {0}")]
    Parse(#[source] serde_json::Error),

    #[error(transparent)]
    Preparation(#[from] JsonError),

    #[error("Unable to read stdin: {0}")]
    Read(#[source] std::io::Error),
}

impl ToJson for StdinRequestError {
    fn to_value(&self) -> Value {
        match self {
            Self::ConflictingBaseUris => json!({
                "status": "invalid_request",
                "kind": "conflicting_base_uris",
                "message": self.to_string(),
            }),
            Self::InvalidRequest(_) => json!({
                "status": "invalid_request",
                "kind": "invalid_structure",
                "message": self.to_string(),
            }),
            Self::Parse(_) => json!({
                "status": "stdin_parse_error",
                "message": self.to_string(),
            }),
            Self::Read(_) => json!({
                "status": "stdin_read_error",
                "message": self.to_string(),
            }),
            Self::Preparation(error) => error.to_value(),
        }
    }
}

/// Process exit codes used by the Chisel CLI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
enum ChiselExitCode {
    /// The operation completed successfully.
    Success = 0,
    /// The data failed validation against its schema.
    InvalidData = 1,
    /// Reserved for invalid command-line arguments.
    InvalidArguments = 2,
    /// The supplied JSON Schema could not be compiled.
    InvalidSchema = 3,
    /// A required I/O operation could not be completed.
    IoError = 4,
    /// The supplied file could not be parsed as JSON.
    JsonParseError = 5,
    /// The supplied context could not form a valid base URI.
    InvalidBaseUri = 6,
    /// A schema could not be supplied or discovered for the data.
    NoDiscoveredSchema = 7,
    /// The supplied validation request is structurally or semantically invalid.
    InvalidRequest = 8,
}

impl From<ChiselExitCode> for ExitCode {
    fn from(value: ChiselExitCode) -> Self { Self::from(value as u8) }
}

impl From<&JsonError> for ChiselExitCode {
    fn from(error: &JsonError) -> Self {
        match error {
            JsonError::Io(_) => Self::IoError,
            JsonError::Parse(_) => Self::JsonParseError,
            JsonError::BaseUri(_) => Self::InvalidBaseUri,
            JsonError::SchemaDiscovery(_) => Self::NoDiscoveredSchema,
        }
    }
}

impl From<&StdinRequestError> for ChiselExitCode {
    fn from(error: &StdinRequestError) -> Self {
        match error {
            StdinRequestError::Read(_) => Self::IoError,
            StdinRequestError::Parse(_) => Self::JsonParseError,
            StdinRequestError::InvalidRequest(_) | StdinRequestError::ConflictingBaseUris => {
                Self::InvalidRequest
            },
            StdinRequestError::Preparation(error) => error.into(),
        }
    }
}

fn execute_validation(request: &ValidationRequest, format: OutputFormat) -> ChiselExitCode {
    match request.validate() {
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

/// Opens and parses a JSON file, mapping I/O and parse failures to
/// [`JsonError`].
fn load_json(input: &InputSource) -> Result<JsonDocument, JsonError> {
    match input {
        InputSource::File(path) => {
            let bytes = fs::read(path).map_err(|e| JsonError::io(path, e))?;
            let json =
                serde_json::from_slice(&bytes).map_err(|e| JsonError::file_parse(path, e))?;
            Ok(JsonDocument::builder()
                .contents(json)
                .origin(DocumentOrigin::File(path.to_path_buf()))
                .build())
        },
        InputSource::Json(text) => {
            let contents: Value = serde_json::from_str(text).map_err(JsonError::inline_parse)?;
            Ok(JsonDocument::from(contents))
        },
    }
}

fn print_error(
    error: &(impl ToJson + std::fmt::Display),
    format: OutputFormat,
    code: ChiselExitCode,
) -> ChiselExitCode {
    match format {
        OutputFormat::Json => println!("{:#}", error.to_value()),
        OutputFormat::Text => eprintln!("{error}"),
    }
    code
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
    document: &JsonDocument,
    base_uri: Option<&str>,
) -> Result<ValidationRequestContext, JsonError> {
    Ok(ValidationRequestContext {
        base_uri: resolve_base_uri(document, base_uri)?.map(|uri| uri.to_string()),
    })
}

fn resolve_base_uri(
    document: &JsonDocument,
    base_uri: Option<&str>,
) -> Result<Option<Url>, JsonError> {
    Ok(match base_uri {
        Some(uri) => Some(Url::parse(uri).map_err(|source| JsonError::invalid_uri(uri, source))?),
        None => match &document.origin {
            DocumentOrigin::Inline => None,
            DocumentOrigin::Uri(uri) => Some(
                Url::parse(uri).map_err(|source| JsonError::invalid_uri(uri.as_str(), source))?,
            ),
            DocumentOrigin::File(path) => {
                let absolute = std::path::absolute(path)
                    .map_err(|source| JsonError::base_uri_path(path, source))?;
                Some(Url::from_file_path(&absolute).map_err(|_| JsonError::base_uri_file(path))?)
            },
        },
    })
}

fn resolve_schema_uri(data: &JsonDocument, base_uri_data: Option<&str>) -> Result<Url, JsonError> {
    let declared = data
        .declared_schema()?
        .ok_or(SchemaDiscoveryError::MissingSchema)?;

    match Url::parse(declared) {
        Ok(url) => Ok(url),
        Err(url::ParseError::RelativeUrlWithoutBase) => {
            let base = resolve_base_uri(data, base_uri_data)?.ok_or_else(|| {
                SchemaDiscoveryError::MissingBaseUri {
                    uri: declared.to_string(),
                }
            })?;

            Ok(base
                .join(declared)
                .map_err(|source| SchemaDiscoveryError::InvalidSchemaUri {
                    uri: declared.to_string(),
                    source,
                })?)
        },
        Err(source) => Err(SchemaDiscoveryError::InvalidSchemaUri {
            uri: declared.to_string(),
            source,
        }
        .into()),
    }
}

fn load_schema_uri(uri: &Url) -> Result<JsonDocument, JsonError> {
    // Deny the URI if either:
    // 1. it is not a file (doesn't have the `file://` scheme);
    // 2. if the URI points somewhere not on the host machine;
    // 3. has any queries; or
    // 4. has any fragments
    //
    // TODO: handle all of the above
    if uri.scheme() != "file"
        || !matches!(uri.host_str(), None | Some("localhost"))
        || uri.query().is_some()
        || uri.fragment().is_some()
    {
        return Err(SchemaDiscoveryError::NonFilePathUri {
            uri: uri.to_string(),
        }
        .into());
    }

    let path = uri
        .to_file_path()
        .map_err(|_| SchemaDiscoveryError::NonFilePathUri {
            uri: uri.to_string(),
        })?;

    load_json(&InputSource::File(path))
}

fn prepare_input(input: ValidationInput) -> Result<ValidationRequest, StdinRequestError> {
    let ctx = input.context;

    if ctx.base_uri.is_some() && (ctx.base_uri_schema.is_some() || ctx.base_uri_data.is_some()) {
        return Err(StdinRequestError::ConflictingBaseUris);
    }

    let base_uri_schema = ctx.base_uri_schema.as_deref().or(ctx.base_uri.as_deref());
    let base_uri_data = ctx.base_uri_data.as_deref().or(ctx.base_uri.as_deref());
    let schema = input.schema.map(JsonDocument::from);
    let data = JsonDocument::from(input.data);

    Ok(prepare_documents(
        schema,
        data,
        base_uri_schema,
        base_uri_data,
    )?)
}

/// Loads the schema and data, resolves the base URI, and builds a validation request.
fn prepare_request(
    schema: Option<&InputSource>,
    data: &InputSource,
    base_uri_schema: Option<&str>,
    base_uri_data: Option<&str>,
) -> Result<ValidationRequest, JsonError> {
    let data = load_json(data)?;
    let schema = schema.map(load_json).transpose()?;
    prepare_documents(schema, data, base_uri_schema, base_uri_data)
}

fn prepare_documents(
    schema: Option<JsonDocument>,
    data: JsonDocument,
    base_uri_schema: Option<&str>,
    base_uri_data: Option<&str>,
) -> Result<ValidationRequest, JsonError> {
    let document = match schema {
        Some(doc) => doc,
        None => load_schema_uri(&resolve_schema_uri(&data, base_uri_data)?)?,
    };

    let context = resolve_context(&document, base_uri_schema)?;

    Ok(ValidationRequest::builder()
        .schema(document.contents)
        .data(data.contents)
        .context(context)
        .build())
}

fn read_validation_input() -> Result<ValidationInput, StdinRequestError> {
    let mut bytes = Vec::new();

    io::stdin()
        .lock()
        .read_to_end(&mut bytes)
        .map_err(StdinRequestError::Read)?;

    let json: Value = serde_json::from_slice(&bytes).map_err(StdinRequestError::Parse)?;

    let input = serde_json::from_value(json).map_err(StdinRequestError::InvalidRequest)?;

    Ok(input)
}

fn run_stdin(format: OutputFormat) -> ChiselExitCode {
    let request = match read_validation_input().and_then(prepare_input) {
        Ok(req) => req,
        Err(error) => return print_error(&error, format, (&error).into()),
    };

    execute_validation(&request, format)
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
    schema: Option<InputSource>,
    data: InputSource,
    base_uri_schema: Option<&str>,
    base_uri_data: Option<&str>,
    format: OutputFormat,
) -> ChiselExitCode {
    let request = match prepare_request(schema.as_ref(), &data, base_uri_schema, base_uri_data) {
        Ok(req) => req,
        Err(error) => return print_error(&error, format, (&error).into()),
    };

    execute_validation(&request, format)
}

fn main() -> ExitCode {
    // Replace the default panic handler with friendlier output.
    human_panic::setup_panic!();

    let args = Args::parse();
    match args.command {
        Commands::Validate {
            stdin,
            schema_file,
            schema_json,
            data_file,
            data_json,
            base_uri,
            base_uri_data,
            base_uri_schema,
        } => {
            if stdin {
                return run_stdin(args.format).into();
            }

            let schema = select_source(schema_file, schema_json);
            let Some(data) = select_source(data_file, data_json) else {
                return ChiselExitCode::InvalidArguments.into();
            };
            let base_uri_schema = base_uri_schema.as_deref().or(base_uri.as_deref());
            let base_uri_data = base_uri_data.as_deref().or(base_uri.as_deref());

            run_validate(schema, data, base_uri_schema, base_uri_data, args.format).into()
        },
    }
}

#[cfg(test)]
mod tests {
    use url::Url;

    use crate::load_schema_uri;

    #[test]
    fn load_local_schema_uri() {
        let dir = tempfile::tempdir().expect("Temporary directory creation should succeed");
        let path = dir.path().join("schema.json");

        std::fs::write(&path, r#"{"type": "integer"}"#)
            .unwrap_or_else(|e| panic!("Write to temporary file at {path:?} should succeed: {e}"));

        let uri = Url::from_file_path(&path)
            .unwrap_or_else(|_| panic!("Creation of URL from {path:?} should succeed"));
        let doc = load_schema_uri(&uri).unwrap_or_else(|e| {
            panic!("Should be able to create JsonDocument from file at {path:?}: {e}")
        });

        assert_eq!(doc.contents, serde_json::json!({"type": "integer"}));
    }
}
