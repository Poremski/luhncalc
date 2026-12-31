//! Command-line application logic.

mod args;
mod input;
mod json;
mod output;

use std::io::{self, BufRead, BufWriter, Write};
use std::process::ExitCode;

use clap::Parser;
use luhncalc::DigitSequenceError;

use self::args::{Args, Operation, OutputMode};

/// Exit status for malformed input outside legacy text analysis.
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
    /// analyzing a single positional argument in text mode.
    fn exit_code(self, args: &Args) -> ExitCode {
        match self {
            Self::Success => ExitCode::SUCCESS,

            Self::InvalidChecksum => ExitCode::FAILURE,

            Self::InvalidInput
                if !args.uses_stdin()
                    && args.operation() == Operation::Analyze
                    && args.output_mode() == OutputMode::Text =>
            {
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

        match output_mode {
            OutputMode::Json => json::write_empty_input(writer)?,
            OutputMode::Text | OutputMode::Quiet => {
                writeln!(errors, "Error: standard input is empty")?
            }
        }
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

        OutputMode::Json => json::write_result(writer, operation, sequence, analysis, line_number),

        OutputMode::Quiet => Ok(()),
    }
}

/// Report malformed input according to the selected output mode.
///
/// JSON errors are emitted as records on stdout.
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
        OutputMode::Json => json::write_error(writer, error, line_number),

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
mod tests;
