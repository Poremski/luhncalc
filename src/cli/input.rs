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
mod tests {
    use super::*;
    use std::io::Cursor;

    /// Read all sequences from an in-memory input stream.
    fn read_all(input: &[u8]) -> Vec<Vec<u8>> {
        let mut reader = Cursor::new(input);
        let mut buffer = Vec::new();
        let mut sequences = Vec::new();

        while read_sequence(&mut reader, &mut buffer).unwrap() {
            sequences.push(buffer.clone());
        }

        sequences
    }

    /// Read a single sequence with a Unix line ending.
    #[test]
    fn reads_single_sequence() {
        let sequences = read_all(b"1234567890\n");

        assert_eq!(sequences, vec![b"1234567890".to_vec()]);
    }

    /// Read multiple sequences with Unix line endings.
    #[test]
    fn reads_multiple_sequences() {
        let sequences = read_all(b"123\n456\n789\n");

        assert_eq!(
            sequences,
            vec![b"123".to_vec(), b"456".to_vec(), b"789".to_vec(),]
        );
    }

    /// Remove Windows line endings.
    #[test]
    fn supports_crlf() {
        let sequences = read_all(b"123\r\n456\r\n");

        assert_eq!(sequences, vec![b"123".to_vec(), b"456".to_vec()]);
    }

    /// Support mixed Unix and Windows line endings.
    #[test]
    fn supports_mixed_line_endings() {
        let sequences = read_all(b"123\n456\r\n789\n");

        assert_eq!(
            sequences,
            vec![b"123".to_vec(), b"456".to_vec(), b"789".to_vec(),]
        );
    }

    /// Preserve the final sequence without a trailing newline.
    #[test]
    fn supports_missing_final_newline() {
        let sequences = read_all(b"123\n456");

        assert_eq!(sequences, vec![b"123".to_vec(), b"456".to_vec()]);
    }

    /// Preserve empty lines for validation.
    #[test]
    fn preserves_empty_lines() {
        let sequences = read_all(b"123\n\n456\n");

        assert_eq!(
            sequences,
            vec![b"123".to_vec(), Vec::new(), b"456".to_vec(),]
        );
    }

    /// Return no sequences for an empty stream.
    #[test]
    fn handles_empty_stream() {
        assert!(read_all(b"").is_empty());
    }

    /// Preserve leading zeros.
    #[test]
    fn preserves_leading_zeros() {
        let sequences = read_all(b"000123\n");

        assert_eq!(sequences, vec![b"000123".to_vec()]);
    }

    /// Preserve whitespace for validation by the library.
    #[test]
    fn preserves_whitespace() {
        let sequences = read_all(b" 123 \n");

        assert_eq!(sequences, vec![b" 123 ".to_vec()]);
    }

    /// Preserve invalid UTF-8 without attempting string conversion.
    #[test]
    fn preserves_invalid_utf8() {
        let sequences = read_all(b"12\xff34\n");

        assert_eq!(sequences, vec![b"12\xff34".to_vec()]);
    }

    /// Preserve a standalone carriage return without a trailing LF.
    #[test]
    fn preserves_standalone_carriage_return() {
        let sequences = read_all(b"123\r");

        assert_eq!(sequences, vec![b"123\r".to_vec()]);
    }

    /// Read sequences larger than the internal reader buffer.
    #[test]
    fn supports_long_sequences() {
        let input = vec![b'9'; 1_000_000];

        let mut reader = io::BufReader::with_capacity(1024, Cursor::new(&input));

        let mut buffer = Vec::new();

        assert!(read_sequence(&mut reader, &mut buffer).unwrap());
        assert_eq!(buffer, input);

        assert!(!read_sequence(&mut reader, &mut buffer).unwrap());
    }

    /// Reuse allocated buffer capacity between input lines.
    #[test]
    fn reuses_buffer_capacity() {
        let mut reader = Cursor::new(b"1234567890\n123\n");
        let mut buffer = Vec::new();

        assert!(read_sequence(&mut reader, &mut buffer).unwrap());

        let capacity = buffer.capacity();

        assert!(read_sequence(&mut reader, &mut buffer).unwrap());
        assert_eq!(buffer, b"123");
        assert_eq!(buffer.capacity(), capacity);
    }
}
