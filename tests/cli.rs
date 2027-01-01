//! Exercise the compiled CLI through its standard streams and exit codes.

#![cfg(feature = "cli")]

use std::io::Write;
use std::process::{Command, Output, Stdio};

use serde_json::{Value, json};

const BIN: &str = env!("CARGO_BIN_EXE_luhncalc");

/// Run the binary with a small input fixture and close stdin before waiting.
fn run(args: &[&str], input: &[u8], code: i32) -> Output {
    let mut child = Command::new(BIN)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("failed to start luhncalc");

    // Fixtures fit in a pipe, so writing before reading cannot fill both pipes.
    let mut stdin = child.stdin.take().unwrap();
    stdin.write_all(input).unwrap();
    drop(stdin);

    let output = child.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(code), "{args:?}: {output:?}");
    output
}

/// Check both streams byte for byte, including trailing newlines.
fn check(args: &[&str], input: &[u8], code: i32, stdout: &[u8], stderr: &[u8]) {
    let output = run(args, input, code);
    assert_eq!(output.stdout, stdout, "{args:?}: {output:?}");
    assert_eq!(output.stderr, stderr, "{args:?}: {output:?}");
}

/// Parse one JSON object per line and reject stray diagnostics or blank lines.
fn records(args: &[&str], input: &[u8], code: i32) -> Vec<Value> {
    let output = run(args, input, code);
    assert!(output.stderr.is_empty(), "{output:?}");
    output
        .stdout
        .strip_suffix(b"\n")
        .expect("missing final newline")
        .split(|&byte| byte == b'\n')
        .map(|line| {
            let value: Value = serde_json::from_slice(line).expect("invalid JSON line");
            assert!(value.is_object(), "{value}");
            value
        })
        .collect()
}

/// Expose all public flags through help without depending on line wrapping.
#[test]
fn help_lists_supported_flags() {
    let output = run(&["--help"], b"", 0);
    assert!(output.stderr.is_empty());
    let help = String::from_utf8(output.stdout).unwrap();
    for flag in [
        "--validate",
        "--check-digit",
        "--append",
        "--quiet",
        "--json",
        "--fail-fast",
    ] {
        assert!(help.contains(flag), "missing {flag}");
    }
}

/// Keep the reported version in sync with the package manifest.
#[test]
fn version_matches_package() {
    check(
        &["--version"],
        b"",
        0,
        concat!("luhncalc ", env!("CARGO_PKG_VERSION"), "\n").as_bytes(),
        b"",
    );
}

/// Send usage errors to stderr even when JSON output was requested.
#[test]
fn rejects_missing_arguments_and_conflicting_flags() {
    for args in [
        &[][..],
        &["--unknown", "0"],
        &["-va", "0"],
        &["-q", "0"],
        &["-vqj", "0"],
        &["--fail-fast", "0"],
    ] {
        let output = run(args, b"", 2);
        assert!(output.stdout.is_empty(), "{args:?}");
        assert!(!output.stderr.is_empty(), "{args:?}");
    }
}

/// Preserve the original analysis format for a well-formed invalid checksum.
#[test]
fn preserves_legacy_analysis_output() {
    check(
        &["1234567890"],
        b"",
        0,
        b"Sequence:\t1234567890\nValid sequence:\tfalse\nNext digit:\t3\n",
        b"",
    );
}

/// Preserve exit code one only for legacy single-argument input errors.
#[test]
fn distinguishes_legacy_and_explicit_input_errors() {
    let error = b"Error: digit sequence must contain only ASCII digits\n";
    check(&["abc"], b"", 1, b"", error);
    check(&["-v", "abc"], b"", 2, b"", error);
}

/// Use the exit code to distinguish the two validation outcomes.
#[test]
fn validation_reports_checksum_status() {
    check(&["--validate", "79927398713"], b"", 0, b"true\n", b"");
    check(&["-v", "79927398714"], b"", 1, b"false\n", b"");
}

/// Preserve leading zeros when appending the calculated digit.
#[test]
fn calculation_preserves_leading_zeros() {
    check(&["--check-digit", "001"], b"", 0, b"8\n", b"");
    check(&["--append", "001"], b"", 0, b"0018\n", b"");
}

/// Suppress validation results while preserving malformed-input diagnostics.
#[test]
fn quiet_validation_preserves_errors() {
    check(&["-vq", "0"], b"", 0, b"", b"");
    check(&["-vq", "1"], b"", 1, b"", b"");
    check(
        &["-vq", "-"],
        b"0\nabc\n",
        2,
        b"",
        b"Error: line 2: digit sequence must contain only ASCII digits\n",
    );
}

/// Accept CRLF and process a final line without a newline.
#[test]
fn processes_mixed_line_endings() {
    check(&["-v", "-"], b"0\r\n1\n0", 1, b"true\nfalse\ntrue\n", b"");
}

/// Keep output aligned and give malformed input precedence over checksum failures.
#[test]
fn continues_after_empty_line() {
    check(
        &["-v", "-"],
        b"0\n\n1\n",
        2,
        b"true\nerror\nfalse\n",
        b"Error: line 2: digit sequence cannot be empty\n",
    );
}

/// Distinguish immediate EOF from a single empty sequence.
#[test]
fn rejects_empty_stdin() {
    check(&["-"], b"", 2, b"", b"Error: standard input is empty\n");
    assert_eq!(
        records(&["-j", "-"], b"", 2),
        [json!({"error":"empty_input"})]
    );
    assert_eq!(
        records(&["-j", "-"], b"\n", 2),
        [json!({"line":1,"error":"empty_sequence"})]
    );
}

/// Stop after printing the first invalid checksum.
#[test]
fn fail_fast_preserves_first_failure() {
    check(&["-vf", "-"], b"0\n1\nabc\n", 1, b"true\nfalse\n", b"");
}

/// Feed actual append output into a second process for quiet validation.
#[test]
fn appended_sequences_pass_quiet_validation() {
    let appended = run(&["-a", "-"], b"001\n19\n7992739871\n", 0);
    assert!(appended.stderr.is_empty());
    assert_eq!(appended.stdout, b"0018\n190\n79927398713\n");
    check(&["-vq", "-"], &appended.stdout, 0, b"", b"");
}

/// Verify the exact JSON fields and types for each operation.
#[test]
fn json_supports_all_operations() {
    assert_eq!(
        records(&["--json", "001"], b"", 0),
        [json!({"sequence":"001","valid":false,"next_check_digit":"8"})]
    );
    assert_eq!(
        records(&["-jv", "001"], b"", 1),
        [json!({"sequence":"001","valid":false})]
    );
    assert_eq!(
        records(&["-jc", "001"], b"", 0),
        [json!({"sequence":"001","next_check_digit":"8"})]
    );
    assert_eq!(
        records(&["-ja", "001"], b"", 0),
        [json!({"sequence":"001","next_check_digit":"8","result":"0018"})]
    );
}

/// Report malformed arguments as a single JSON error without a line number.
#[test]
fn json_reports_input_errors_on_stdout() {
    assert_eq!(
        records(&["-j", "abc"], b"", 2),
        [json!({"error":"non_ascii_digit"})]
    );
}

/// Keep record numbering intact when stdin contains invalid UTF-8.
#[test]
fn json_lines_recovers_after_invalid_bytes() {
    assert_eq!(
        records(&["-jv", "-"], b"0\r\n\xff\n1", 2),
        [
            json!({"line":1,"sequence":"0","valid":true}),
            json!({"line":2,"error":"non_ascii_digit"}),
            json!({"line":3,"sequence":"1","valid":false}),
        ]
    );
}

/// Emit the failing record before stopping JSON Lines processing.
#[test]
fn json_fail_fast_includes_error_record() {
    assert_eq!(
        records(&["-jaf", "-"], b"001\nabc\n0\n", 2),
        [
            json!({"line":1,"sequence":"001","next_check_digit":"8","result":"0018"}),
            json!({"line":2,"error":"non_ascii_digit"}),
        ]
    );
}

/// Detect a deferred stdout failure on Linux when the output buffer is flushed.
#[cfg(target_os = "linux")]
#[test]
fn stdout_failure_returns_io_error() {
    let full = std::fs::OpenOptions::new()
        .write(true)
        .open("/dev/full")
        .unwrap();
    let output = Command::new(BIN)
        .args(["-a", "0"])
        .stdout(full)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(3), "{output:?}");
    assert!(!output.stderr.is_empty());
}
