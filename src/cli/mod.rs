//! Command-line application logic.

mod args;

use std::process::ExitCode;

use clap::Parser;
use luhncalc::Analysis;

use self::args::{Args, Operation};

/// Exit status for malformed input in explicit operation modes.
const EXIT_INVALID_INPUT: u8 = 2;

/// Parse command-line arguments and run the application.
pub(crate) fn run() -> ExitCode {
    let args = Args::parse();

    execute(&args)
}

/// Execute the requested operation for the supplied digit sequence.
fn execute(args: &Args) -> ExitCode {
    let operation = args.operation();

    let analysis = match luhncalc::analyze(&args.sequence) {
        Ok(analysis) => analysis,
        Err(error) => {
            eprintln!("Error: {error}");

            return input_error_exit_code(operation);
        }
    };

    print_result(operation, &args.sequence, analysis);

    operation_exit_code(operation, analysis)
}

/// Print the result of the requested operation.
fn print_result(operation: Operation, sequence: &str, analysis: Analysis) {
    match operation {
        Operation::Analyze => {
            println!("Sequence:\t{sequence}");
            println!("Valid sequence:\t{}", analysis.valid);
            println!("Next digit:\t{}", analysis.next_check_digit);
        }

        Operation::Validate => {
            println!("{}", analysis.valid);
        }

        Operation::CheckDigit => {
            println!("{}", analysis.next_check_digit);
        }

        Operation::Append => {
            println!("{sequence}{}", analysis.next_check_digit);
        }
    }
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
        for operation in [Operation::CheckDigit, Operation::Append] {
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
}
