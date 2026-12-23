# Chisel

- [Project Identity](#project-identity)
- [Usage](#usage)
  - [Exit Codes](#exit-codes)
- [Contributing](#contributing)

## Project Identity

Chisel is intended to be an independent, game system-agnostic tool for validating structured data and evaluating expressions against contextual data. It exposes its functionalities through a CLI, and is intended to be consumable by external applications.

Chisel is built with the VTT [Azurite](https://github.com/AzuriteVTT/azurite-vtt) in mind.

## Usage

```sh
# Validate a data file against a JSON Schema (human-readable output)
chisel validate --schema schema.json data.json

# Machine-readable output
chisel validate --format json --schema schema.json data.json
```

`--format` (`-f`) accepts `text` (default) or `json` and may be given before or
after the subcommand.

## Exit codes

The CLI exits with one of the following codes:

| Code | Meaning                              |
| ---- | ------------------------------------ |
| 0    | Success                              |
| 1    | Data failed validation               |
| 2    | Invalid command-line arguments       |
| 3    | Schema could not be compiled         |
| 4    | I/O error reading a file             |
| 5    | File could not be parsed as JSON     |

## Contributing

See [`CONTRIBUTING.md`](CONTRIBUTING.md) for development setup, the formatting
convention, and exit codes.
