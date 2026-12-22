use {
    chisel::ToJson,
    clap::{Parser, Subcommand, ValueEnum},
    serde_json::{Value, from_reader},
    std::{
        fs::File,
        path::{Path, PathBuf},
        process::ExitCode,
    },
    thiserror::Error,
};

#[derive(Debug, Parser)]
#[command(version, about, long_about)]
struct Args {
    #[command(subcommand)]
    command: Commands,
    #[arg(short, long, value_enum, global=true, default_value_t = OutputFormat::Text)]
    format: OutputFormat,
}

#[derive(Debug, Subcommand)]
pub enum Commands {
    Validate {
        #[arg(short, long)]
        schema: PathBuf,
        data: PathBuf,
    },
}

#[derive(Debug, Error)]
pub enum JsonLoadError {
    #[error("Unable to open {path}: {source}")]
    IoError {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("Unable to convert {path} to JSON: {source}")]
    ParseError {
        path: PathBuf,
        source: serde_json::Error,
    },
}

impl JsonLoadError {
    fn new_io(path: impl AsRef<Path>, source: std::io::Error) -> Self {
        Self::IoError {
            path: path.as_ref().to_path_buf(),
            source,
        }
    }

    fn new_parse(path: impl AsRef<Path>, source: serde_json::Error) -> Self {
        Self::ParseError {
            path: path.as_ref().to_path_buf(),
            source,
        }
    }
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum OutputFormat {
    Text,
    Json,
}

fn load_json(path: impl AsRef<Path>) -> Result<Value, JsonLoadError> {
    let path = path.as_ref();
    let file = File::open(path).map_err(|source| JsonLoadError::new_io(path, source))?;
    let json = from_reader(file).map_err(|source| JsonLoadError::new_parse(path, source))?;
    Ok(json)
}

fn run_validate(
    schema: impl AsRef<Path>,
    data: impl AsRef<Path>,
    format: OutputFormat,
) -> ExitCode {
    let (schema, data) = (schema.as_ref(), data.as_ref());
    let s = match load_json(schema) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("{e:?}");
            return ExitCode::from(1);
        }
    };
    let d = match load_json(data) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("{e:?}");
            return ExitCode::from(1);
        }
    };
    match chisel::validate(&d, &s) {
        // Ok(chisel::ValidationOutcome::Valid) => ExitCode::SUCCESS,
        Ok(outcome @ chisel::ValidationOutcome::Valid) => {
            println!("{:#}", outcome.to_value());
            ExitCode::SUCCESS
        }
        Ok(outcome @ chisel::ValidationOutcome::InvalidData { .. }) => {
            println!("{:#}", outcome.to_value());
            ExitCode::from(1)
        }
        Err(outcome @ chisel::ValidationError::InvalidSchema { .. }) => {
            println!("{:#}", outcome.to_value());
            ExitCode::from(2)
        }
    }
}

fn main() -> ExitCode {
    human_panic::setup_panic!();

    let args = Args::parse();
    match args.command {
        Commands::Validate { schema, data } => run_validate(schema, data, args.format),
    }
}
