//! Unit tests for JSON and JSON Lines output formatting.

use super::*;
use serde_json::{Value, json};

/// Parse one newline-terminated object and reject additional or blank lines.
fn parse_record(bytes: &[u8]) -> Value {
    let record = bytes.strip_suffix(b"\n").expect("missing final newline");
    assert!(!record.contains(&b'\n'));
    let value: Value = serde_json::from_slice(record).unwrap();
    assert!(value.is_object());
    value
}

/// Format a validated sequence using the selected operation.
fn render(operation: Operation, sequence: &[u8], line: Option<u64>) -> Value {
    let mut output = Vec::new();
    let analysis = luhncalc::analyze_bytes(sequence).unwrap();
    write_result(&mut output, operation, sequence, analysis, line).unwrap();
    parse_record(&output)
}

/// Verify that analysis returns a boolean and a string check digit.
#[test]
fn writes_full_analysis() {
    assert_eq!(
        render(Operation::Analyze, b"1234567890", None),
        json!({"sequence": "1234567890", "valid": false, "next_check_digit": "3"})
    );
}

/// Verify both checksum outcomes without extra analysis fields.
#[test]
fn writes_validation_as_boolean() {
    for (sequence, valid) in [("79927398713", true), ("79927398714", false)] {
        assert_eq!(
            render(Operation::Validate, sequence.as_bytes(), None),
            json!({"sequence": sequence, "valid": valid})
        );
    }
}

/// Preserve a zero check digit as a string.
#[test]
fn writes_zero_check_digit_as_string() {
    assert_eq!(
        render(Operation::CheckDigit, b"19", None),
        json!({"sequence": "19", "next_check_digit": "0"})
    );
}

/// Preserve leading zeros in both the original and extended sequence.
#[test]
fn append_preserves_leading_zeros() {
    assert_eq!(
        render(Operation::Append, b"007992739871", None),
        json!({"sequence": "007992739871", "next_check_digit": "3", "result": "0079927398713"})
    );
}

/// Preserve the full unsigned line number as a JSON number.
#[test]
fn writes_numeric_line_number() {
    assert_eq!(
        render(Operation::Validate, b"0", Some(u64::MAX)),
        json!({"line": u64::MAX, "sequence": "0", "valid": true})
    );
}

/// Verify stable error codes with and without a line number.
#[test]
fn writes_sequence_error_codes() {
    for (error, code) in [
        (DigitSequenceError::Empty, "empty_sequence"),
        (DigitSequenceError::NonAsciiDigit, "non_ascii_digit"),
    ] {
        for line in [None, Some(42)] {
            let mut output = Vec::new();
            write_error(&mut output, &error, line).unwrap();
            let mut expected = json!({"error": code});
            if let Some(number) = line {
                expected["line"] = json!(number);
            }
            assert_eq!(parse_record(&output), expected);
        }
    }
}

/// Distinguish an empty stream from an empty first line.
#[test]
fn writes_empty_input_without_line_number() {
    let mut output = Vec::new();
    write_empty_input(&mut output).unwrap();
    assert_eq!(parse_record(&output), json!({"error": "empty_input"}));
}

/// Propagate write failures even after a partial record has been written.
#[test]
fn propagates_write_errors() {
    let analysis = luhncalc::analyze_bytes(b"0").unwrap();
    let mut buffer = [0u8; 12];
    let error = write_result(
        &mut &mut buffer[..],
        Operation::Append,
        b"0",
        analysis,
        None,
    )
    .unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::WriteZero);
    assert!(write_error(&mut &mut buffer[..], &DigitSequenceError::Empty, None).is_err());
    assert!(write_empty_input(&mut &mut buffer[..]).is_err());
}
