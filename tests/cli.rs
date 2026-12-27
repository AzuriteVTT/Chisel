use std::fs;
use std::path::{Path, PathBuf};

use assert_cmd::Command;
use assert_cmd::assert::Assert;
use assert_cmd::cargo::cargo_bin_cmd;
use bon::builder;
use serde_json::{Value, json};
use tempfile::{TempDir, tempdir};
use url::Url;

fn schema_dir_paths() -> (TempDir, PathBuf, PathBuf) {
    let dir = tempdir().unwrap();
    let schema = dir.path().join("schema.json");
    let data = dir.path().join("data.json");
    (dir, schema, data)
}

fn write_temp_files(
    schema_contents: impl AsRef<str>,
    data_contents: impl AsRef<str>,
) -> (TempDir, PathBuf, PathBuf) {
    let (dir, schema, data) = schema_dir_paths();
    fs::write(&schema, schema_contents.as_ref()).unwrap();
    fs::write(&data, data_contents.as_ref()).unwrap();

    (dir, schema, data)
}

// Builds the following CLI command:
// chisel validate --format <format> --schema-file <schema_path> <data_path>
#[builder]
fn cmd(
    schema_path: impl AsRef<Path>,
    data_path: impl AsRef<Path>,
    format: Option<&str>,
) -> Command {
    let mut cmd = cargo_bin_cmd!("chisel");
    cmd.arg("validate");

    if let Some(format) = format {
        cmd.arg("--format").arg(format);
    }

    cmd.arg("--schema-file")
        .arg(schema_path.as_ref())
        .arg("--data-file")
        .arg(data_path.as_ref());

    cmd
}

fn json_response(result: &Assert) -> Value {
    serde_json::from_slice(&result.get_output().stdout)
        .expect("Expected a valid JSON response from Chisel")
}

#[test]
fn valid_data_json() {
    let (_dir, schema, data) = write_temp_files(r#"{"type": "integer"}"#, "42");

    let result = cmd()
        .schema_path(&schema)
        .data_path(&data)
        .format("json")
        .call()
        .assert()
        .code(0)
        .stderr("");
    assert_eq!(
        json_response(&result),
        json!({
            "status": "valid",
            "diagnostics": []
        })
    );
}

#[test]
fn invalid_data_json() {
    let (_dir, schema, data) =
        write_temp_files(r#"{"type": "integer"}"#, r#""this is so super awesome""#);

    let result = cmd()
        .schema_path(&schema)
        .data_path(&data)
        .format("json")
        .call()
        .assert()
        .code(1)
        .stderr("");
    let response: Value = json_response(&result);

    let diagnostics = response["diagnostics"].as_array().unwrap();
    assert_eq!(response["status"], "invalid_data");
    assert_eq!(diagnostics.len(), 1);
    assert_eq!(diagnostics[0]["instance_path"], "");
}

#[test]
fn invalid_schema_json() {
    let (_dir, schema, data) = write_temp_files(r#"{"type": 42}"#, "42");

    let result = cmd()
        .schema_path(&schema)
        .data_path(&data)
        .format("json")
        .call()
        .assert()
        .code(3)
        .stderr("");
    let response: Value = json_response(&result);

    assert_eq!(response["status"], "invalid_schema");
    let diagnostics = response["diagnostics"].as_array().unwrap();
    assert_eq!(diagnostics.len(), 1);
    assert!(!diagnostics[0]["message"].as_str().unwrap().is_empty());
}

#[test]
fn missing_schema_json() {
    let (_dir, schema, data) = schema_dir_paths();
    fs::write(&data, "42").unwrap();

    let result = cmd()
        .schema_path(&schema)
        .data_path(&data)
        .format("json")
        .call()
        .assert()
        .code(4)
        .stderr("");
    let response: Value = json_response(&result);

    assert_eq!(response["status"], "json_io_error");
    assert_eq!(response["path"], json!(schema.to_string_lossy()));
}

#[test]
fn missing_data_json() {
    let (_dir, schema, data) = schema_dir_paths();
    fs::write(&schema, r#"{"type": "integer"}"#).unwrap();

    let result = cmd()
        .schema_path(&schema)
        .data_path(&data)
        .format("json")
        .call()
        .assert()
        .code(4)
        .stderr("");
    let response: Value = json_response(&result);

    assert_eq!(response["status"], "json_io_error");
    assert_eq!(response["path"], json!(data.to_string_lossy()));
}

#[test]
fn malformed_schema_json() {
    let (_dir, schema, data) = write_temp_files("{", "42");

    let result = cmd()
        .schema_path(&schema)
        .data_path(&data)
        .format("json")
        .call()
        .assert()
        .code(5)
        .stderr("");
    let response: Value = json_response(&result);

    assert_eq!(response["status"], "json_parse_error");
    assert_eq!(response["path"], json!(schema.to_string_lossy()));
}

#[test]
fn malformed_data_json() {
    let (_dir, schema, data) = write_temp_files(r#"{"type": "integer"}"#, "{");

    let result = cmd()
        .schema_path(&schema)
        .data_path(&data)
        .format("json")
        .call()
        .assert()
        .code(5)
        .stderr("");
    let response: Value = json_response(&result);

    assert_eq!(response["status"], "json_parse_error");
    assert_eq!(response["path"], json!(data.to_string_lossy()));
}

#[test]
fn missing_required_argument() {
    let (_dir, schema, _data) = schema_dir_paths();
    fs::write(&schema, r#"{"type": "integer"}"#).unwrap();

    let result = cargo_bin_cmd!("chisel")
        .arg("validate")
        .arg("--format")
        .arg("json")
        .arg("--schema-file")
        .arg(schema)
        // .args("--data-file")
        // .arg(data)
        .assert()
        .code(2)
        .stdout("");

    let stderr = String::from_utf8_lossy(&result.get_output().stderr);
    assert!(stderr.contains("--data-file"), "{stderr}");
}

#[test]
fn missing_schema_argument() {
    let (_dir, _schema, data) = schema_dir_paths();
    fs::write(&data, "42").unwrap();

    let result = cargo_bin_cmd!("chisel")
        .arg("validate")
        .arg("--format")
        .arg("json")
        .arg("--data-file")
        .arg(data)
        .assert()
        .code(7)
        .stderr("");
    let response = json_response(&result);

    assert_eq!(response["status"], "schema_discovery_error");
    assert_eq!(response["kind"], "missing_schema");
    assert!(!response["message"].as_str().unwrap().is_empty());
}

#[test]
fn discovers_declared_schema() {
    let (_dir, _schema, data) =
        write_temp_files(r#"{"type": "object"}"#, r#"{"$schema": "schema.json"}"#);

    let result = cargo_bin_cmd!("chisel")
        .arg("validate")
        .arg("--format")
        .arg("json")
        .arg("--data-file")
        .arg(data)
        .assert()
        .code(0)
        .stderr("");

    assert_eq!(
        json_response(&result),
        json!({ "status": "valid", "diagnostics": [] })
    );
}

#[test]
fn discovers_declared_schema_with_base_uri() {
    let dir = tempdir().unwrap();
    let schema = dir.path().join("schema.json");
    fs::write(&schema, r#"{"type": "object"}"#).unwrap();
    let base_uri = Url::from_directory_path(dir.path()).unwrap();

    let result = cargo_bin_cmd!("chisel")
        .arg("validate")
        .arg("--format")
        .arg("json")
        .arg("--data-json")
        .arg(r#"{"$schema": "schema.json"}"#)
        .arg("--base-uri")
        .arg(base_uri.as_str())
        .assert()
        .code(0)
        .stderr("");

    assert_eq!(
        json_response(&result),
        json!({
            "status": "valid",
            "diagnostics": []
        })
    );
}

#[test]
fn nested_diagnostic_path_json() {
    let (_dir, schema, data) = write_temp_files(
        r#"{"type": "object", "properties": {"level": {"type": "integer"}}}"#,
        r#"{"level": "two"}"#,
    );

    let result = cmd()
        .schema_path(&schema)
        .data_path(&data)
        .format("json")
        .call()
        .assert()
        .code(1)
        .stderr("");
    let response = json_response(&result);

    assert_eq!(response["status"], "invalid_data");
    let diagnostics = response["diagnostics"].as_array().unwrap();
    assert_eq!(diagnostics.len(), 1);
    assert_eq!(diagnostics[0]["instance_path"], "/level");
}

#[test]
fn valid_data_default_text() {
    let (_dir, schema, data) = write_temp_files(r#"{"type": "integer"}"#, "42");

    let result = cmd()
        .schema_path(&schema)
        .data_path(&data)
        .call()
        .assert()
        .code(0)
        .stderr("");

    let stdout = String::from_utf8_lossy(&result.get_output().stdout);
    assert_eq!(stdout.trim_end(), "Validation successful");
}

#[test]
fn invalid_data_text() {
    let (_dir, schema, data) = write_temp_files(r#"{"type": "integer"}"#, r#""two""#);

    let result = cmd()
        .schema_path(&schema)
        .data_path(&data)
        .call()
        .assert()
        .code(1)
        .stdout("");

    let stderr = String::from_utf8_lossy(&result.get_output().stderr);
    let mut lines = stderr.lines();
    assert_eq!(lines.next(), Some("Invalid data"));
    assert!(
        lines.next().is_some_and(|line| line.contains("(root)")),
        "{stderr}"
    );
}

#[test]
fn missing_data_text() {
    let (_dir, schema, data) = schema_dir_paths();
    fs::write(&schema, r#"{"type": "integer"}"#).unwrap();

    let result = cmd()
        .schema_path(&schema)
        .data_path(&data)
        .call()
        .assert()
        .code(4)
        .stdout("");

    let stderr = String::from_utf8_lossy(&result.get_output().stderr);
    assert!(stderr.starts_with("Unable to read "), "{stderr}");
    assert!(stderr.contains(data.to_string_lossy().as_ref()), "{stderr}");
}

#[test]
fn valid_data_explicit_text() {
    let (_dir, schema, data) = write_temp_files(r#"{"type": "integer"}"#, "42");

    let result = cmd()
        .schema_path(&schema)
        .data_path(&data)
        .format("text")
        .call()
        .assert()
        .code(0)
        .stderr("");

    let stdout = String::from_utf8_lossy(&result.get_output().stdout);
    assert_eq!(stdout.trim_end(), "Validation successful");
}

#[test]
fn global_format_before_subcommand() {
    let (_dir, schema, data) = write_temp_files(r#"{"type": "integer"}"#, "42");

    let result = cargo_bin_cmd!("chisel")
        .args(["--format", "json", "validate", "--schema-file"])
        .arg(&schema)
        .arg("--data-file")
        .arg(&data)
        .assert()
        .code(0)
        .stderr("");

    assert_eq!(
        json_response(&result),
        json!({"status": "valid", "diagnostics": []})
    );
}

#[test]
fn validation_input_sources() {
    let (_dir, schema, data) = write_temp_files(r#"{"type": "integer"}"#, "42");

    for schema_is_file in [true, false] {
        for data_is_file in [true, false] {
            let mut cmd = cargo_bin_cmd!("chisel");

            cmd.args(["validate", "--format", "json"]);

            if schema_is_file {
                cmd.arg("--schema-file").arg(&schema);
            } else {
                cmd.arg("--schema-json").arg(r#"{"type": "integer"}"#);
            }

            if data_is_file {
                cmd.arg("--data-file").arg(&data);
            } else {
                cmd.arg("--data-json").arg("42");
            }

            let result = cmd.assert().code(0).stderr("");

            assert_eq!(
                json_response(&result),
                json!({
                    "status": "valid",
                    "diagnostics": []
                })
            );
        }
    }
}
