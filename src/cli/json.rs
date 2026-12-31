//! JSON and JSON Lines output for validated ASCII digit sequences.

use std::io::{self, Write};

use luhncalc::{Analysis, DigitSequenceError};

use super::args::Operation;

/// Start a record and include the one-based line number for stdin.
fn start_record<W: Write>(writer: &mut W, line_number: Option<u64>) -> io::Result<()> {
    writer.write_all(b"{")?;
    if let Some(line) = line_number {
        write!(writer, "\"line\":{line},")?;
    }
    Ok(())
}

/// Write a compact object followed by a newline.
///
/// The caller must pass the sequence accepted by analyze_bytes and its
/// matching analysis. Only ASCII digits are interpolated as string data.
pub(super) fn write_result<W: Write>(
    writer: &mut W,
    operation: Operation,
    sequence: &[u8],
    analysis: Analysis,
    line_number: Option<u64>,
) -> io::Result<()> {
    let digit = analysis.next_check_digit;
    debug_assert!(sequence.iter().all(u8::is_ascii_digit));
    debug_assert!(digit.is_ascii_digit());

    start_record(writer, line_number)?;
    writer.write_all(b"\"sequence\":\"")?;
    writer.write_all(sequence)?;
    writer.write_all(b"\"")?;

    if matches!(operation, Operation::Analyze | Operation::Validate) {
        write!(writer, ",\"valid\":{}", analysis.valid)?;
    }

    if operation != Operation::Validate {
        write!(writer, ",\"next_check_digit\":\"{digit}\"")?;
    }

    if operation == Operation::Append {
        writer.write_all(b",\"result\":\"")?;
        writer.write_all(sequence)?;
        write!(writer, "{digit}\"")?;
    }

    writer.write_all(b"}\n")
}

/// Write a stable error code without echoing untrusted input.
pub(super) fn write_error<W: Write>(
    writer: &mut W,
    error: &DigitSequenceError,
    line_number: Option<u64>,
) -> io::Result<()> {
    let code = match error {
        DigitSequenceError::Empty => "empty_sequence",
        DigitSequenceError::NonAsciiDigit => "non_ascii_digit",
    };

    start_record(writer, line_number)?;
    writeln!(writer, "\"error\":\"{code}\"}}")
}

/// Report an empty stream without assigning a fictitious line number.
pub(super) fn write_empty_input<W: Write>(writer: &mut W) -> io::Result<()> {
    writer.write_all(b"{\"error\":\"empty_input\"}\n")
}

#[cfg(test)]
mod tests;
