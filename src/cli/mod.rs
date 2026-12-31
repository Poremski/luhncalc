//! Command-line application logic.

mod args;
mod input;
mod output;

use std::io::{self, BufRead, BufWriter, Write};
use std::process::ExitCode;

use clap::Parser;
use luhncalc::DigitSequenceError;

use self::args::{Args, Operation, OutputMode};

/// Exit status for malformed input in explicit operation modes.
const EXIT_INVALID_INPUT: u8 = 2;

/// Exit status for input and output failures.
const EXIT_IO_ERROR: u8 = 3;

/// Processing outcome ordered by severity.
///
/// The ordering allows multiple results to be combined while
/// preserving the most severe outcome encountered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Status {
    Success,
    InvalidChecksum,
    InvalidInput,
}

impl Status {
    /// Convert a processing outcome into a process exit code.
    ///
    /// Preserve the legacy exit status for malformed input when
    /// analyzing a single positional argument.
    fn exit_code(self, args: &Args) -> ExitCode {
        match self {
            Self::Success => ExitCode::SUCCESS,

            Self::InvalidChecksum => ExitCode::FAILURE,

            Self::InvalidInput if !args.uses_stdin() && args.operation() == Operation::Analyze => {
                ExitCode::FAILURE
            }

            Self::InvalidInput => ExitCode::from(EXIT_INVALID_INPUT),
        }
    }
}

/// Parse command-line arguments and run the application.
pub(crate) fn run() -> ExitCode {
    let args = Args::parse();

    if let Err(error) = args.validate_options() {
        error.exit();
    }

    execute(&args)
}

/// Execute the selected operation using buffered standard output.
///
/// Output is explicitly flushed to detect deferred write errors.
fn execute(args: &Args) -> ExitCode {
    let stdout = io::stdout();
    let stderr = io::stderr();

    let mut writer = BufWriter::new(stdout.lock());
    let mut errors = stderr.lock();

    let mut status = Status::Success;

    let result = if args.uses_stdin() {
        let stdin = io::stdin();
        let mut reader = stdin.lock();

        process_stream(&mut reader, &mut writer, &mut errors, args, &mut status)
    } else {
        process_sequence(
            &mut writer,
            &mut errors,
            args,
            args.sequence.as_bytes(),
            None,
            &mut status,
        )
    };

    let result = result.and_then(|()| writer.flush());

    match result {
        Ok(()) => status.exit_code(args),

        Err(error) if error.kind() == io::ErrorKind::BrokenPipe => status.exit_code(args),

        Err(error) => {
            let _ = writeln!(errors, "Error: {error}");

            ExitCode::from(EXIT_IO_ERROR)
        }
    }
}

/// Process an input stream one sequence at a time.
///
/// Reuse a single byte buffer and continue processing after malformed
/// sequences or invalid checksums unless fail-fast mode is enabled.
///
/// # Errors
/// Returns an error if reading or writing fails.
fn process_stream<R: BufRead, W: Write, E: Write>(
    reader: &mut R,
    writer: &mut W,
    errors: &mut E,
    args: &Args,
    status: &mut Status,
) -> io::Result<()> {
    let mut buffer = Vec::new();
    let mut line_number = 0u64;

    let operation = args.operation();
    let output_mode = args.output_mode();

    while input::read_sequence(reader, &mut buffer)? {
        line_number += 1;

        // Separate human-readable analysis blocks with a blank line.
        if line_number > 1 && operation == Operation::Analyze && output_mode == OutputMode::Text {
            writer.write_all(b"\n")?;
        }

        process_sequence(writer, errors, args, &buffer, Some(line_number), status)?;

        // Stop after reporting the first unsuccessful result.
        if args.fail_fast && *status != Status::Success {
            break;
        }
    }

    if line_number == 0 {
        *status = Status::InvalidInput;

        writeln!(errors, "Error: standard input is empty")?;
    }

    Ok(())
}

/// Process a single sequence from an argument or input stream.
///
/// Malformed input is reported separately from checksum failures.
/// Streaming operations preserve one output record per input line
/// unless quiet mode is enabled.
///
/// # Errors
/// Returns an error if writing the result or diagnostic fails.
fn process_sequence<W: Write, E: Write>(
    writer: &mut W,
    errors: &mut E,
    args: &Args,
    sequence: &[u8],
    line_number: Option<u64>,
    status: &mut Status,
) -> io::Result<()> {
    let operation = args.operation();
    let output_mode = args.output_mode();

    let analysis = match luhncalc::analyze_bytes(sequence) {
        Ok(analysis) => analysis,

        Err(error) => {
            *status = Status::InvalidInput;

            return report_input_error(writer, errors, output_mode, &error, line_number);
        }
    };

    if operation == Operation::Validate && !analysis.valid {
        *status = (*status).max(Status::InvalidChecksum);
    }

    match output_mode {
        OutputMode::Text => output::write_result(writer, operation, sequence, analysis),

        OutputMode::Quiet => Ok(()),
    }
}

/// Report malformed input according to the selected output mode.
///
/// Human-readable diagnostics are written to stderr. Streaming
/// operations also emit an error placeholder to preserve record
/// alignment unless quiet mode is enabled.
///
/// # Errors
/// Returns an error if writing the diagnostic or placeholder fails.
fn report_input_error<W: Write, E: Write>(
    writer: &mut W,
    errors: &mut E,
    output_mode: OutputMode,
    error: &DigitSequenceError,
    line_number: Option<u64>,
) -> io::Result<()> {
    match output_mode {
        OutputMode::Text | OutputMode::Quiet => {
            match line_number {
                Some(line) => {
                    writeln!(errors, "Error: line {line}: {error}")?;

                    if output_mode == OutputMode::Text {
                        writer.write_all(b"error\n")?;
                    }
                }

                None => {
                    writeln!(errors, "Error: {error}")?;
                }
            }

            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
    fn preserves_invalid_checksum_status() {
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
    fn supports_windows_line_endings() {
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
    fn quiet_stream_validation() {
        let (status, output, errors) =
            run_stream(&["luhncalc", "-vq", "-"], b"12345678903\n1234567890\n");

        assert_eq!(status, ExitCode::FAILURE);
        assert!(output.is_empty());
        assert!(errors.is_empty());
    }

    /// Preserve errors during quiet batch validation.
    #[test]
    fn quiet_stream_preserves_errors() {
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
}
