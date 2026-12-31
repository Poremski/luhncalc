//! Unit tests for command-line application logic.

use super::*;
use serde_json::{Value, json};
use std::io::Cursor;

/// Process a positional argument using in-memory output buffers.
fn run_single(arguments: &[&str]) -> (ExitCode, Vec<u8>, Vec<u8>) {
    let args = Args::try_parse_from(arguments.iter().copied()).unwrap();

    args.validate_options().unwrap();

    let mut output = Vec::new();
    let mut errors = Vec::new();
    let mut status = Status::Success;

    process_sequence(
        &mut output,
        &mut errors,
        &args,
        args.sequence.as_bytes(),
        None,
        &mut status,
    )
    .unwrap();

    (status.exit_code(&args), output, errors)
}

/// Process standard input using in-memory input and output buffers.
fn run_stream(arguments: &[&str], input: &[u8]) -> (ExitCode, Vec<u8>, Vec<u8>) {
    let args = Args::try_parse_from(arguments.iter().copied()).unwrap();

    args.validate_options().unwrap();

    let mut reader = Cursor::new(input);
    let mut output = Vec::new();
    let mut errors = Vec::new();
    let mut status = Status::Success;

    process_stream(&mut reader, &mut output, &mut errors, &args, &mut status).unwrap();

    (status.exit_code(&args), output, errors)
}

/// Full analysis must succeed for a well-formed invalid checksum.
#[test]
fn analysis_succeeds_for_invalid_checksum() {
    let (status, output, errors) = run_single(&["luhncalc", "1234567890"]);

    assert_eq!(status, ExitCode::SUCCESS);

    assert_eq!(
        output,
        b"Sequence:\t1234567890\nValid sequence:\tfalse\nNext digit:\t3\n"
    );

    assert!(errors.is_empty());
}

/// Explicit validation must succeed for valid sequences.
#[test]
fn validation_succeeds_for_valid_sequences() {
    let (status, output, errors) = run_single(&["luhncalc", "-v", "12345678903"]);

    assert_eq!(status, ExitCode::SUCCESS);
    assert_eq!(output, b"true\n");
    assert!(errors.is_empty());
}

/// Explicit validation must fail for invalid checksums.
#[test]
fn validation_fails_for_invalid_checksums() {
    let (status, output, errors) = run_single(&["luhncalc", "-v", "1234567890"]);

    assert_eq!(status, ExitCode::FAILURE);
    assert_eq!(output, b"false\n");
    assert!(errors.is_empty());
}

/// Calculation operations must ignore checksum validity.
#[test]
fn calculation_operations_ignore_checksum_validity() {
    for operation in ["-c", "-a"] {
        for sequence in ["1234567890", "12345678903"] {
            let (status, _, errors) = run_single(&["luhncalc", operation, sequence]);

            assert_eq!(status, ExitCode::SUCCESS);
            assert!(errors.is_empty());
        }
    }
}

/// Preserve the legacy exit status for malformed arguments.
#[test]
fn preserves_legacy_input_error_exit_code() {
    let (status, output, errors) = run_single(&["luhncalc", "12ABC"]);

    assert_eq!(status, ExitCode::FAILURE);
    assert!(output.is_empty());

    assert_eq!(
        errors,
        b"Error: digit sequence must contain only ASCII digits\n"
    );
}

/// Explicit operations must report malformed input separately.
#[test]
fn explicit_operations_return_input_error() {
    for operation in ["-v", "-c", "-a"] {
        let (status, output, errors) = run_single(&["luhncalc", operation, "12ABC"]);

        assert_eq!(status, ExitCode::from(EXIT_INVALID_INPUT));
        assert!(output.is_empty());
        assert!(!errors.is_empty());
    }
}

/// Quiet mode must suppress successful validation output.
#[test]
fn quiet_validation_succeeds_for_valid_sequences() {
    let (status, output, errors) = run_single(&["luhncalc", "-vq", "12345678903"]);

    assert_eq!(status, ExitCode::SUCCESS);
    assert!(output.is_empty());
    assert!(errors.is_empty());
}

/// Quiet mode must preserve invalid checksum status.
#[test]
fn quiet_validation_fails_for_invalid_checksums() {
    let (status, output, errors) = run_single(&["luhncalc", "-vq", "1234567890"]);

    assert_eq!(status, ExitCode::FAILURE);
    assert!(output.is_empty());
    assert!(errors.is_empty());
}

/// Quiet mode must preserve diagnostic messages.
#[test]
fn quiet_validation_rejects_malformed_input() {
    let (status, output, errors) = run_single(&["luhncalc", "-vq", "12ABC"]);

    assert_eq!(status, ExitCode::from(EXIT_INVALID_INPUT));
    assert!(output.is_empty());
    assert!(!errors.is_empty());
}

/// Validate multiple valid sequences.
#[test]
fn validates_multiple_sequences() {
    let (status, output, errors) = run_stream(
        &["luhncalc", "-v", "-"],
        b"12345678903\n79927398713\n0000000000\n",
    );

    assert_eq!(status, ExitCode::SUCCESS);
    assert_eq!(output, b"true\ntrue\ntrue\n");
    assert!(errors.is_empty());
}

/// Preserve invalid checksum status across subsequent valid lines.
#[test]
fn preserves_failure_status_after_valid_sequences() {
    let (status, output, errors) = run_stream(
        &["luhncalc", "-v", "-"],
        b"12345678903\n1234567890\n79927398713\n",
    );

    assert_eq!(status, ExitCode::FAILURE);
    assert_eq!(output, b"true\nfalse\ntrue\n");
    assert!(errors.is_empty());
}

/// Calculate check digits for multiple sequences.
#[test]
fn calculates_multiple_check_digits() {
    let (status, output, errors) =
        run_stream(&["luhncalc", "-c", "-"], b"1234567890\n7992739871\n19\n");

    assert_eq!(status, ExitCode::SUCCESS);
    assert_eq!(output, b"3\n3\n0\n");
    assert!(errors.is_empty());
}

/// Append check digits to multiple sequences.
#[test]
fn appends_multiple_check_digits() {
    let (status, output, errors) =
        run_stream(&["luhncalc", "-a", "-"], b"1234567890\n7992739871\n19\n");

    assert_eq!(status, ExitCode::SUCCESS);
    assert_eq!(output, b"12345678903\n79927398713\n190\n");
    assert!(errors.is_empty());
}

/// Separate full analysis results with a blank line.
#[test]
fn separates_analysis_blocks() {
    let (status, output, errors) = run_stream(&["luhncalc", "-"], b"1234567890\n12345678903\n");

    assert_eq!(status, ExitCode::SUCCESS);

    assert_eq!(
        output,
        b"Sequence:\t1234567890\nValid sequence:\tfalse\nNext digit:\t3\n\
              \nSequence:\t12345678903\nValid sequence:\ttrue\nNext digit:\t1\n"
    );

    assert!(errors.is_empty());
}

/// Continue processing after malformed input.
#[test]
fn continues_after_invalid_input() {
    let (status, output, errors) = run_stream(
        &["luhncalc", "-v", "-"],
        b"12345678903\n12ABC\n79927398713\n",
    );

    assert_eq!(status, ExitCode::from(EXIT_INVALID_INPUT));
    assert_eq!(output, b"true\nerror\ntrue\n");

    assert_eq!(
        errors,
        b"Error: line 2: digit sequence must contain only ASCII digits\n"
    );
}

/// Prioritize malformed input over invalid checksums.
#[test]
fn input_errors_take_precedence_over_invalid_checksums() {
    for input in [&b"1234567890\nABC\n"[..], &b"ABC\n1234567890\n"[..]] {
        let (status, _, _) = run_stream(&["luhncalc", "-v", "-"], input);

        assert_eq!(status, ExitCode::from(EXIT_INVALID_INPUT));
    }
}

/// Report empty lines while preserving the number of records.
#[test]
fn reports_empty_lines() {
    let (status, output, errors) = run_stream(&["luhncalc", "-v", "-"], b"0\n\n0\n");

    assert_eq!(status, ExitCode::from(EXIT_INVALID_INPUT));
    assert_eq!(output, b"true\nerror\ntrue\n");

    assert_eq!(errors, b"Error: line 2: digit sequence cannot be empty\n");
}

/// Reject a completely empty input stream.
#[test]
fn rejects_empty_stream() {
    let (status, output, errors) = run_stream(&["luhncalc", "-v", "-"], b"");

    assert_eq!(status, ExitCode::from(EXIT_INVALID_INPUT));
    assert!(output.is_empty());
    assert_eq!(errors, b"Error: standard input is empty\n");
}

/// Support Windows line endings.
#[test]
fn supports_crlf_line_endings() {
    let (status, output, errors) =
        run_stream(&["luhncalc", "-v", "-"], b"12345678903\r\n79927398713\r\n");

    assert_eq!(status, ExitCode::SUCCESS);
    assert_eq!(output, b"true\ntrue\n");
    assert!(errors.is_empty());
}

/// Process an unterminated final line.
#[test]
fn processes_final_line_without_newline() {
    let (status, output, errors) =
        run_stream(&["luhncalc", "-v", "-"], b"12345678903\n79927398713");

    assert_eq!(status, ExitCode::SUCCESS);
    assert_eq!(output, b"true\ntrue\n");
    assert!(errors.is_empty());
}

/// Reject invalid UTF-8 as malformed ASCII input.
#[test]
fn rejects_invalid_utf8() {
    let (status, output, errors) = run_stream(&["luhncalc", "-v", "-"], b"123\xff456\n0\n");

    assert_eq!(status, ExitCode::from(EXIT_INVALID_INPUT));
    assert_eq!(output, b"error\ntrue\n");

    assert_eq!(
        errors,
        b"Error: line 1: digit sequence must contain only ASCII digits\n"
    );
}

/// Suppress all normal output during quiet batch validation.
#[test]
fn quiet_stream_validation_suppresses_output() {
    let (status, output, errors) =
        run_stream(&["luhncalc", "-vq", "-"], b"12345678903\n1234567890\n");

    assert_eq!(status, ExitCode::FAILURE);
    assert!(output.is_empty());
    assert!(errors.is_empty());
}

/// Preserve errors during quiet batch validation.
#[test]
fn quiet_stream_reports_input_errors() {
    let (status, output, errors) = run_stream(&["luhncalc", "-vq", "-"], b"0\nABC\n0\n");

    assert_eq!(status, ExitCode::from(EXIT_INVALID_INPUT));
    assert!(output.is_empty());

    assert_eq!(
        errors,
        b"Error: line 2: digit sequence must contain only ASCII digits\n"
    );
}

/// Process sequences spanning multiple algorithm blocks.
#[test]
fn processes_long_sequences() {
    let mut input = vec![b'9'; 1_000_000];
    input.push(b'\n');

    let (status, output, errors) = run_stream(&["luhncalc", "-v", "-"], &input);

    assert_eq!(status, ExitCode::SUCCESS);
    assert_eq!(output, b"true\n");
    assert!(errors.is_empty());
}

/// Ensure processing outcomes are ordered by severity.
#[test]
fn status_ordering_reflects_severity() {
    assert!(Status::Success < Status::InvalidChecksum);
    assert!(Status::InvalidChecksum < Status::InvalidInput);
}

/// Propagate output writer failures.
#[test]
fn propagates_output_errors() {
    let mut reader = Cursor::new(b"12345678903\n");
    let mut output = &mut [0u8; 1][..];
    let mut errors = Vec::new();
    let mut status = Status::Success;

    let result = process_stream(
        &mut reader,
        &mut output,
        &mut errors,
        &Args::try_parse_from(["luhncalc", "-v", "-"]).unwrap(),
        &mut status,
    );

    assert!(result.is_err());
}

/// Stop at the first invalid checksum during validation.
#[test]
fn fail_fast_stops_at_invalid_checksum() {
    let (status, output, errors) = run_stream(
        &["luhncalc", "-vf", "-"],
        b"12345678903\n1234567890\n79927398713\n",
    );

    assert_eq!(status, ExitCode::FAILURE);
    assert_eq!(output, b"true\nfalse\n");
    assert!(errors.is_empty());
}

/// Stop at the first malformed input sequence.
#[test]
fn fail_fast_stops_at_invalid_input() {
    let (status, output, errors) = run_stream(
        &["luhncalc", "-vf", "-"],
        b"12345678903\nABC\n79927398713\n",
    );

    assert_eq!(status, ExitCode::from(EXIT_INVALID_INPUT));
    assert_eq!(output, b"true\nerror\n");

    assert_eq!(
        errors,
        b"Error: line 2: digit sequence must contain only ASCII digits\n"
    );
}

/// Suppress normal output when quiet and fail-fast modes are combined.
#[test]
fn quiet_fail_fast_stops_at_invalid_checksum() {
    let (status, output, errors) = run_stream(
        &["luhncalc", "-vqf", "-"],
        b"12345678903\n1234567890\nABC\n",
    );

    assert_eq!(status, ExitCode::FAILURE);
    assert!(output.is_empty());
    assert!(errors.is_empty());
}

/// Process all valid sequences when fail-fast mode is enabled.
#[test]
fn fail_fast_processes_all_valid_sequences() {
    let (status, output, errors) =
        run_stream(&["luhncalc", "-vf", "-"], b"12345678903\n79927398713\n0\n");

    assert_eq!(status, ExitCode::SUCCESS);
    assert_eq!(output, b"true\ntrue\ntrue\n");
    assert!(errors.is_empty());
}

/// Check digit calculation must ignore invalid checksums.
#[test]
fn fail_fast_check_digit_ignores_invalid_checksums() {
    let (status, output, errors) =
        run_stream(&["luhncalc", "-cf", "-"], b"1234567890\n7992739871\n19\n");

    assert_eq!(status, ExitCode::SUCCESS);
    assert_eq!(output, b"3\n3\n0\n");
    assert!(errors.is_empty());
}

/// Stop appending check digits at the first malformed sequence.
#[test]
fn fail_fast_append_stops_at_invalid_input() {
    let (status, output, errors) =
        run_stream(&["luhncalc", "-af", "-"], b"1234567890\nABC\n7992739871\n");

    assert_eq!(status, ExitCode::from(EXIT_INVALID_INPUT));
    assert_eq!(output, b"12345678903\nerror\n");
    assert!(!errors.is_empty());
}

/// Stop at an empty input line.
#[test]
fn fail_fast_stops_at_empty_line() {
    let (status, output, errors) = run_stream(&["luhncalc", "-vf", "-"], b"0\n\n0\n");

    assert_eq!(status, ExitCode::from(EXIT_INVALID_INPUT));
    assert_eq!(output, b"true\nerror\n");

    assert_eq!(errors, b"Error: line 2: digit sequence cannot be empty\n");
}

/// Return the first failure status without examining subsequent lines.
#[test]
fn fail_fast_preserves_first_failure_status() {
    let (status, output, errors) = run_stream(&["luhncalc", "-vf", "-"], b"1234567890\nABC\n");

    assert_eq!(status, ExitCode::FAILURE);
    assert_eq!(output, b"false\n");
    assert!(errors.is_empty());
}

/// Parse each output line independently and reject missing or blank records.
fn json_records(output: &[u8]) -> Vec<Value> {
    let records = output.strip_suffix(b"\n").expect("missing final newline");
    records
        .split(|&byte| byte == b'\n')
        .map(|line| serde_json::from_slice(line).expect("invalid JSON record"))
        .collect()
}

/// Return a complete analysis without treating an invalid checksum as an error.
#[test]
fn json_analysis_succeeds_for_invalid_checksum() {
    let (status, output, errors) = run_single(&["luhncalc", "--json", "1234567890"]);
    assert_eq!(status, ExitCode::SUCCESS);
    assert!(errors.is_empty());
    assert_eq!(
        json_records(&output),
        [json!({"sequence":"1234567890","valid":false,"next_check_digit":"3"})]
    );
}

/// Preserve validation exit codes for JSON output.
#[test]
fn json_validation_preserves_exit_codes() {
    for (input, valid, expected) in [
        ("0", true, ExitCode::SUCCESS),
        ("1", false, ExitCode::FAILURE),
    ] {
        let (status, output, errors) = run_single(&["luhncalc", "-jv", input]);
        assert_eq!(status, expected);
        assert!(errors.is_empty());
        assert_eq!(
            json_records(&output),
            [json!({"sequence":input,"valid":valid})]
        );
    }
}

/// Report malformed arguments on stdout using the explicit input error code.
#[test]
fn json_rejects_malformed_arguments() {
    for (input, code) in [("", "empty_sequence"), ("12A", "non_ascii_digit")] {
        let (status, output, errors) = run_single(&["luhncalc", "-j", input]);
        assert_eq!(status, ExitCode::from(EXIT_INVALID_INPUT));
        assert!(errors.is_empty());
        assert_eq!(json_records(&output), [json!({"error":code})]);
    }
}

/// Keep analysis records adjacent across CRLF and an unterminated final line.
#[test]
fn json_lines_omits_blank_separators() {
    let (status, output, errors) = run_stream(&["luhncalc", "-j", "-"], b"0\r\n1234567890");
    assert_eq!(status, ExitCode::SUCCESS);
    assert!(errors.is_empty());
    assert_eq!(
        json_records(&output),
        [
            json!({"line":1,"sequence":"0","valid":true,"next_check_digit":"0"}),
            json!({"line":2,"sequence":"1234567890","valid":false,"next_check_digit":"3"}),
        ]
    );
}

/// Keep line numbers aligned and never echo malformed bytes into JSON.
#[test]
fn json_lines_continues_after_malformed_input() {
    let (status, output, errors) = run_stream(&["luhncalc", "-jv", "-"], b"0\n\n\"\\\xff\n1\n0\n");
    assert_eq!(status, ExitCode::from(EXIT_INVALID_INPUT));
    assert!(errors.is_empty());
    assert_eq!(
        json_records(&output),
        [
            json!({"line":1,"sequence":"0","valid":true}),
            json!({"line":2,"error":"empty_sequence"}),
            json!({"line":3,"error":"non_ascii_digit"}),
            json!({"line":4,"sequence":"1","valid":false}),
            json!({"line":5,"sequence":"0","valid":true}),
        ]
    );
}

/// Report empty stdin once without inventing a line number.
#[test]
fn json_lines_rejects_empty_stream() {
    let (status, output, errors) = run_stream(&["luhncalc", "-j", "-"], b"");
    assert_eq!(status, ExitCode::from(EXIT_INVALID_INPUT));
    assert!(errors.is_empty());
    assert_eq!(json_records(&output), [json!({"error":"empty_input"})]);
}

/// Emit the first failed validation and skip subsequent malformed input.
#[test]
fn json_fail_fast_stops_at_invalid_checksum() {
    let (status, output, errors) = run_stream(&["luhncalc", "-jvf", "-"], b"1\nABC\n");
    assert_eq!(status, ExitCode::FAILURE);
    assert!(errors.is_empty());
    assert_eq!(
        json_records(&output),
        [json!({"line":1,"sequence":"1","valid":false})]
    );
}

/// Append a digit regardless of checksum validity and stop on malformed input.
#[test]
fn json_fail_fast_append_stops_at_malformed_input() {
    let (status, output, errors) = run_stream(&["luhncalc", "-jaf", "-"], b"001\nABC\n0\n");
    assert_eq!(status, ExitCode::from(EXIT_INVALID_INPUT));
    assert!(errors.is_empty());
    assert_eq!(
        json_records(&output),
        [
            json!({"line":1,"sequence":"001","next_check_digit":"8","result":"0018"}),
            json!({"line":2,"error":"non_ascii_digit"}),
        ]
    );
}

/// Write one check digit per sequence without validating existing checksums.
#[test]
fn json_lines_calculates_check_digits() {
    let (status, output, errors) = run_stream(&["luhncalc", "-jc", "-"], b"19\n7992739871\n");
    assert_eq!(status, ExitCode::SUCCESS);
    assert!(errors.is_empty());
    assert_eq!(
        json_records(&output),
        [
            json!({"line":1,"sequence":"19","next_check_digit":"0"}),
            json!({"line":2,"sequence":"7992739871","next_check_digit":"3"}),
        ]
    );
}
