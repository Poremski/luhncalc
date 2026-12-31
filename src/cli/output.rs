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
mod tests;
