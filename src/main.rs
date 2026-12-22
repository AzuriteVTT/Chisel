use {
    clap::{Parser, Subcommand},
    serde_json::Value,
    std::{
        fs::File,
        path::{Path, PathBuf},
        process::ExitCode,
    },
};

#[derive(Debug, Parser)]
#[command(version, about, long_about)]
struct Args {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Debug, Subcommand)]
pub enum Commands {
    Validate {
        #[arg(short, long)]
        schema: PathBuf,
        data: PathBuf,
    },
}

fn run_validate(schema: impl AsRef<Path>, data: impl AsRef<Path>) -> ExitCode {
    let (schema, data) = (schema.as_ref(), data.as_ref());
    let sf = match File::open(schema) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("Unable to open {}: {e}", schema.display());
            return ExitCode::from(2);
        }
    };
    let df = match File::open(data) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("Unable to open {}: {e}", data.display());
            return ExitCode::from(2);
        }
    };
    let s: Value = match serde_json::from_reader(sf) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("Unable to convert schema to JSON: {e}");
            return ExitCode::from(1);
        }
    };
    let d: Value = match serde_json::from_reader(df) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("Unable to convert data to JSON: {e}");
            return ExitCode::from(1);
        }
    };
    match chisel::validate(&d, &s) {
        Ok(chisel::ValidationOutcome::Valid) => return ExitCode::SUCCESS,
        Ok(chisel::ValidationOutcome::InvalidData { diagnostics })
        | Err(chisel::ValidationError::InvalidSchema { diagnostics }) => {
            eprintln!("{diagnostics:?}");
            return ExitCode::from(2);
        }
    }
}

fn main() -> ExitCode {
    let args = Args::parse();
    match args.command {
        Commands::Validate { schema, data } => run_validate(schema, data),
    }
}
