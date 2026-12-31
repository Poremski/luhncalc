//! Buffered input handling for command-line operations.

use std::io::{self, BufRead};

/// Read the next digit sequence into a reusable byte buffer.
///
/// LF and CRLF line endings are removed. All other bytes are
/// preserved for validation by the library.
///
/// Returns false when the end of the input stream is reached.
///
/// # Errors
/// Returns an error if reading from the input stream fails.
pub(super) fn read_sequence<R: BufRead>(reader: &mut R, buffer: &mut Vec<u8>) -> io::Result<bool> {
    buffer.clear();

    let bytes_read = reader.read_until(b'\n', buffer)?;

    if bytes_read == 0 {
        return Ok(false);
    }

    if buffer.last() == Some(&b'\n') {
        buffer.pop();

        if buffer.last() == Some(&b'\r') {
            buffer.pop();
        }
    }

    Ok(true)
}

#[cfg(test)]
mod tests;
