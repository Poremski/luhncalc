//! Output formatting for command-line operations.

use std::io::{self, Write};

use luhncalc::Analysis;

use super::args::Operation;

/// Write the result of a completed Luhn operation.
///
/// The supplied sequence must contain validated ASCII digits.
/// Output is written directly to the provided writer without
/// allocating intermediate strings.
pub(super) fn write_result<W: Write>(
    writer: &mut W,
    operation: Operation,
    sequence: &[u8],
    analysis: Analysis,
) -> io::Result<()> {
    match operation {
        Operation::Analyze => {
            writer.write_all(b"Sequence:\t")?;
            writer.write_all(sequence)?;
            writer.write_all(b"\n")?;

            writeln!(writer, "Valid sequence:\t{}", analysis.valid)?;
            writeln!(writer, "Next digit:\t{}", analysis.next_check_digit)?;
        }

        Operation::Validate => {
            writeln!(writer, "{}", analysis.valid)?;
        }

        Operation::CheckDigit => {
            writeln!(writer, "{}", analysis.next_check_digit)?;
        }

        Operation::Append => {
            writer.write_all(sequence)?;
            writeln!(writer, "{}", analysis.next_check_digit)?;
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Generate output for a validly formatted input sequence.
    fn render(operation: Operation, sequence: &[u8]) -> Vec<u8> {
        let mut output = Vec::new();
        let analysis = luhncalc::analyze_bytes(sequence).unwrap();

        write_result(&mut output, operation, sequence, analysis).unwrap();

        output
    }

    /// Preserve the original analysis output format.
    #[test]
    fn writes_full_analysis() {
        let output = render(Operation::Analyze, b"1234567890");

        assert_eq!(
            output,
            b"Sequence:\t1234567890\nValid sequence:\tfalse\nNext digit:\t3\n"
        );
    }

    /// Print true for a valid sequence.
    #[test]
    fn writes_valid_result() {
        let output = render(Operation::Validate, b"12345678903");

        assert_eq!(output, b"true\n");
    }

    /// Print false for an invalid checksum.
    #[test]
    fn writes_invalid_result() {
        let output = render(Operation::Validate, b"1234567890");

        assert_eq!(output, b"false\n");
    }

    /// Print only the calculated check digit.
    #[test]
    fn writes_check_digit() {
        let output = render(Operation::CheckDigit, b"1234567890");

        assert_eq!(output, b"3\n");
    }

    /// Append the calculated check digit.
    #[test]
    fn writes_appended_sequence() {
        let output = render(Operation::Append, b"1234567890");

        assert_eq!(output, b"12345678903\n");
    }

    /// Preserve leading zeros when appending a check digit.
    #[test]
    fn preserves_leading_zeros() {
        let output = render(Operation::Append, b"0001234567890");

        assert_eq!(output, b"00012345678903\n");
    }

    /// Append a zero check digit correctly.
    #[test]
    fn appends_zero_check_digit() {
        let output = render(Operation::Append, b"19");

        assert_eq!(output, b"190\n");
    }

    /// Propagate errors from an output writer.
    #[test]
    fn propagates_write_errors() {
        let mut buffer = [0u8; 2];
        let mut writer = &mut buffer[..];

        let analysis = luhncalc::analyze_bytes(b"1234567890").unwrap();

        let error =
            write_result(&mut writer, Operation::Append, b"1234567890", analysis).unwrap_err();

        assert_eq!(error.kind(), io::ErrorKind::WriteZero);
    }
}
