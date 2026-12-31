//! Command-line application logic.

mod args;
mod output;

use std::io::{self, BufWriter, Write};
use std::process::ExitCode;

use clap::Parser;
use luhncalc::Analysis;

use self::args::{Args, Operation};

/// Exit status for malformed input in explicit operation modes.
const EXIT_INVALID_INPUT: u8 = 2;

/// Exit status for input and output failures.
const EXIT_IO_ERROR: u8 = 3;

/// Parse arguments and execute the requested operation.
pub(crate) fn run() -> ExitCode {
    let args = Args::parse();

    execute(&args)
}

/// Execute the requested operation using buffered standard output.
///
/// Output is explicitly flushed to ensure that deferred write errors
/// are detected before the application exits.
fn execute(args: &Args) -> ExitCode {
    let stdout = io::stdout();
    let mut writer = BufWriter::new(stdout.lock());

    let result = process_sequence(&mut writer, args, args.sequence.as_bytes()).and_then(|status| {
        writer.flush()?;

        Ok(status)
    });

    match result {
        Ok(status) => status,
        Err(error) => io_error_exit_code(error),
    }
}

/// Process a single ASCII digit sequence.
///
/// Quiet mode suppresses normal output while preserving validation
/// results and error messages.
fn process_sequence<W: Write>(
    writer: &mut W,
    args: &Args,
    sequence: &[u8],
) -> io::Result<ExitCode> {
    let operation = args.operation();

    let analysis = match luhncalc::analyze_bytes(sequence) {
        Ok(analysis) => analysis,
        Err(error) => {
            eprintln!("Error: {error}");

            return Ok(input_error_exit_code(operation));
        }
    };

    if !args.quiet {
        output::write_result(writer, operation, sequence, analysis)?;
    }

    Ok(operation_exit_code(operation, analysis))
}

/// Determine the exit status of a completed operation.
///
/// Only explicit validation treats an invalid checksum as a failure.
fn operation_exit_code(operation: Operation, analysis: Analysis) -> ExitCode {
    match operation {
        Operation::Validate if !analysis.valid => ExitCode::FAILURE,
        _ => ExitCode::SUCCESS,
    }
}

/// Determine the exit status for malformed input.
///
/// Preserve the legacy exit status for the default analysis mode.
fn input_error_exit_code(operation: Operation) -> ExitCode {
    match operation {
        Operation::Analyze => ExitCode::FAILURE,
        _ => ExitCode::from(EXIT_INVALID_INPUT),
    }
}

/// Handle input and output errors.
///
/// A closed downstream pipe is treated as normal termination.
fn io_error_exit_code(error: io::Error) -> ExitCode {
    match error.kind() {
        io::ErrorKind::BrokenPipe => ExitCode::SUCCESS,
        _ => {
            eprintln!("Error: {error}");

            ExitCode::from(EXIT_IO_ERROR)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Create an analysis result for exit status tests.
    fn analysis(valid: bool) -> Analysis {
        Analysis {
            valid,
            next_check_digit: '3',
        }
    }

    /// Full analysis must succeed regardless of checksum validity.
    #[test]
    fn analysis_always_succeeds_for_well_formed_input() {
        for valid in [true, false] {
            assert_eq!(
                operation_exit_code(Operation::Analyze, analysis(valid)),
                ExitCode::SUCCESS
            );
        }
    }

    /// Explicit validation must succeed for valid sequences.
    #[test]
    fn validation_succeeds_for_valid_sequences() {
        assert_eq!(
            operation_exit_code(Operation::Validate, analysis(true)),
            ExitCode::SUCCESS
        );
    }

    /// Explicit validation must fail for invalid checksums.
    #[test]
    fn validation_fails_for_invalid_checksums() {
        assert_eq!(
            operation_exit_code(Operation::Validate, analysis(false)),
            ExitCode::FAILURE
        );
    }

    /// Check digit calculation and appending must ignore checksum validity.
    #[test]
    fn calculation_operations_ignore_checksum_validity() {
        for operation in [
            Operation::Validate,
            Operation::CheckDigit,
            Operation::Append,
        ] {
            if operation == Operation::Validate {
                continue;
            }

            for valid in [true, false] {
                assert_eq!(
                    operation_exit_code(operation, analysis(valid)),
                    ExitCode::SUCCESS
                );
            }
        }
    }

    /// Preserve the original exit status for malformed input.
    #[test]
    fn preserves_legacy_input_error_exit_code() {
        assert_eq!(input_error_exit_code(Operation::Analyze), ExitCode::FAILURE);
    }

    /// Explicit operations must distinguish malformed input from invalid checksums.
    #[test]
    fn explicit_operations_return_input_error() {
        for operation in [
            Operation::Validate,
            Operation::CheckDigit,
            Operation::Append,
        ] {
            assert_eq!(
                input_error_exit_code(operation),
                ExitCode::from(EXIT_INVALID_INPUT)
            );
        }
    }

    /// Quiet validation must preserve the success exit status.
    #[test]
    fn quiet_validation_succeeds_for_valid_sequences() {
        let args = Args::try_parse_from(["luhncalc", "-vq", "12345678903"]).unwrap();

        assert_eq!(execute(&args), ExitCode::SUCCESS);
    }

    /// Quiet validation must preserve the failure exit status.
    #[test]
    fn quiet_validation_fails_for_invalid_checksums() {
        let args = Args::try_parse_from(["luhncalc", "-vq", "1234567890"]).unwrap();

        assert_eq!(execute(&args), ExitCode::FAILURE);
    }

    /// Quiet validation must preserve malformed input errors.
    #[test]
    fn quiet_validation_rejects_malformed_input() {
        let args = Args::try_parse_from(["luhncalc", "-vq", "12ABC"]).unwrap();

        assert_eq!(execute(&args), ExitCode::from(EXIT_INVALID_INPUT));
    }

    /// Quiet validation must not write normal output.
    #[test]
    fn quiet_mode_suppresses_output() {
        let args = Args::try_parse_from(["luhncalc", "-vq", "12345678903"]).unwrap();

        let mut output = Vec::new();

        let status = process_sequence(&mut output, &args, args.sequence.as_bytes()).unwrap();

        assert_eq!(status, ExitCode::SUCCESS);
        assert!(output.is_empty());
    }

    /// Quiet mode must preserve invalid checksum status.
    #[test]
    fn quiet_mode_suppresses_invalid_checksum_output() {
        let args = Args::try_parse_from(["luhncalc", "-vq", "1234567890"]).unwrap();

        let mut output = Vec::new();

        let status = process_sequence(&mut output, &args, args.sequence.as_bytes()).unwrap();

        assert_eq!(status, ExitCode::FAILURE);
        assert!(output.is_empty());
    }

    /// Normal validation must write the result and a newline.
    #[test]
    fn validation_writes_output() {
        let args = Args::try_parse_from(["luhncalc", "-v", "12345678903"]).unwrap();

        let mut output = Vec::new();

        let status = process_sequence(&mut output, &args, args.sequence.as_bytes()).unwrap();

        assert_eq!(status, ExitCode::SUCCESS);
        assert_eq!(output, b"true\n");
    }

    /// Treat a closed downstream pipe as normal termination.
    #[test]
    fn broken_pipe_exits_successfully() {
        let error = io::Error::from(io::ErrorKind::BrokenPipe);

        assert_eq!(io_error_exit_code(error), ExitCode::SUCCESS);
    }

    /// Return the designated exit status for other I/O failures.
    #[test]
    fn io_failure_returns_io_error() {
        let error = io::Error::from(io::ErrorKind::PermissionDenied);

        assert_eq!(io_error_exit_code(error), ExitCode::from(EXIT_IO_ERROR));
    }
}
