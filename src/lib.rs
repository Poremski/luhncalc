#![no_std]
#![forbid(unsafe_code)]

//! Reusable helpers for validating digit sequences with the Luhn algorithm.
//!
//! # Examples
//!
//! ```rust
//! use luhncalc::{analyze, calculate_check_digit, validate};
//!
//! # fn main() -> Result<(), luhncalc::DigitSequenceError> {
//! assert!(!validate("1234567890")?);
//! assert_eq!(calculate_check_digit("1234567890")?, '3');
//!
//! let analysis = analyze("12345678903")?;
//! assert!(analysis.valid);
//! assert_eq!(analysis.next_check_digit, '1');
//! # Ok(())
//! # }
//! ```

use core::error::Error;
use core::fmt;

/// The combined result of validating a digit sequence and computing the next
/// check digit for that sequence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Analysis {
    /// Whether the provided sequence already passes the Luhn check.
    pub valid: bool,
    /// The digit that would make the provided sequence valid when appended.
    pub next_check_digit: char,
}

/// Error returned when the provided digit sequence cannot be processed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DigitSequenceError {
    /// The provided sequence was empty.
    Empty,
    /// The provided sequence contained characters outside ASCII `0-9`.
    NonAsciiDigit,
}

impl fmt::Display for DigitSequenceError {
    /// Format the input error.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => write!(f, "digit sequence cannot be empty"),
            Self::NonAsciiDigit => write!(f, "digit sequence must contain only ASCII digits"),
        }
    }
}

impl Error for DigitSequenceError {}

/// Full blocks must have even length to preserve digit weighting.
const CHUNK_SIZE: usize = 4096;
const _: () = assert!(CHUNK_SIZE > 0 && CHUNK_SIZE & 1 == 0);

/// Check the existing sequence, including its final digit.
///
/// # Errors
/// Returns an error for empty input or any byte outside ASCII 0-9.
pub fn validate(sequence: &str) -> Result<bool, DigitSequenceError> {
    Ok(analyze(sequence)?.valid)
}

/// Return the digit to append to the entire sequence.
///
/// # Errors
/// Returns an error for empty input or any byte outside ASCII 0-9.
pub fn calculate_check_digit(sequence: &str) -> Result<char, DigitSequenceError> {
    Ok(analyze(sequence)?.next_check_digit)
}

/// Compute both Luhn sums in one pass without allocating.
///
/// # Errors
/// Returns an error for empty input or any byte outside ASCII 0-9.
pub fn analyze(sequence: &str) -> Result<Analysis, DigitSequenceError> {
    if sequence.is_empty() {
        return Err(DigitSequenceError::Empty);
    }

    let mut validation_sum = 0u64;
    let mut check_digit_sum = 0u64;

    for chunk in sequence.as_bytes().rchunks(CHUNK_SIZE) {
        for (index, &byte) in chunk.iter().rev().enumerate() {
            if !byte.is_ascii_digit() {
                return Err(DigitSequenceError::NonAsciiDigit);
            }

            let digit = u64::from(byte - b'0');
            let doubled = if digit >= 5 { digit * 2 - 9 } else { digit * 2 };

            // Appending a digit swaps the weights of all existing digits.
            if index % 2 == 0 {
                validation_sum += digit;
                check_digit_sum += doubled;
            } else {
                validation_sum += doubled;
                check_digit_sum += digit;
            }
        }

        // Each sum is at most 9 + 4096 * 9 before reduction.
        validation_sum %= 10;
        check_digit_sum %= 10;
    }

    Ok(Analysis {
        valid: validation_sum == 0,
        next_check_digit: char::from(b'0' + ((10 - check_digit_sum) % 10) as u8),
    })
}

// Enable the standard library for unit tests.
#[cfg(test)]
extern crate std;

#[cfg(test)]
mod tests {
    use super::*;
    use std::format;

    /// Validates invalid sequence.
    #[test]
    fn validates_invalid_sequence() {
        assert_eq!(validate("1234567890"), Ok(false));
    }

    /// Validates valid sequence.
    #[test]
    fn validates_valid_sequence() {
        assert_eq!(validate("12345678903"), Ok(true));
    }

    /// Calculates next check digit.
    #[test]
    fn calculates_next_check_digit() {
        assert_eq!(calculate_check_digit("1234567890"), Ok('3'));
    }

    /// Returns full analysis.
    #[test]
    fn returns_full_analysis() {
        assert_eq!(
            analyze("12345678903"),
            Ok(Analysis {
                valid: true,
                next_check_digit: '1',
            })
        );
    }

    /// Rejects empty sequences.
    #[test]
    fn rejects_empty_sequences() {
        assert_eq!(analyze(""), Err(DigitSequenceError::Empty));
    }

    /// Rejects non ascii digits.
    #[test]
    fn rejects_non_ascii_digits() {
        assert_eq!(analyze("12A3"), Err(DigitSequenceError::NonAsciiDigit));
        assert_eq!(analyze("１２３"), Err(DigitSequenceError::NonAsciiDigit));
    }

    /// Cover single digits, leading zeros and a zero check digit.
    #[test]
    fn handles_zeros_and_single_digits() {
        assert_eq!(validate("0"), Ok(true));
        assert_eq!(validate("7"), Ok(false));
        assert_eq!(validate("0000000000"), Ok(true));
        assert_eq!(calculate_check_digit("0000000000"), Ok('0'));
        assert_eq!(calculate_check_digit("19"), Ok('0'));
        assert_eq!(validate("00012345678903"), Ok(true));
        assert_eq!(calculate_check_digit("0001234567890"), Ok('3'));
    }

    /// Check a known valid number and a changed check digit.
    #[test]
    fn checks_known_vector() {
        assert_eq!(calculate_check_digit("7992739871"), Ok('3'));
        assert_eq!(validate("79927398713"), Ok(true));
        assert_eq!(validate("79927398714"), Ok(false));
    }

    /// Reproduce the previous eight-bit overflow and stress many blocks.
    #[test]
    fn prevents_checksum_overflow() {
        for (length, valid, next_check_digit) in [(29, false, '9'), (1_000_000, true, '0')] {
            let input = "9".repeat(length);
            assert_eq!(validate(&input), Ok(valid));
            assert_eq!(calculate_check_digit(&input), Ok(next_check_digit));
        }
    }

    /// Verify all entry points, including errors beyond the first block.
    #[test]
    fn rejects_invalid_input_consistently() {
        assert_eq!(validate(""), Err(DigitSequenceError::Empty));
        assert_eq!(calculate_check_digit(""), Err(DigitSequenceError::Empty));
        let long = format!("x{}", "1".repeat(CHUNK_SIZE));
        for input in [
            "123 456",
            "123-456",
            "+123",
            "１２３",
            "١٢٣",
            "123\n",
            &long,
        ] {
            assert_eq!(validate(input), Err(DigitSequenceError::NonAsciiDigit));
            assert_eq!(analyze(input), Err(DigitSequenceError::NonAsciiDigit));
            assert_eq!(
                calculate_check_digit(input),
                Err(DigitSequenceError::NonAsciiDigit)
            );
        }
    }

    /// Check the append property for every five-digit sequence.
    #[test]
    fn appended_check_digit_produces_valid_sequence() {
        for number in 0..100_000 {
            let mut input = format!("{number:05}");
            let digit = calculate_check_digit(&input).unwrap();
            input.push(digit);
            assert_eq!(validate(&input), Ok(true));
        }
    }

    /// Use a forward pass and a lookup table as an independent test oracle.
    fn reference_sum(input: &str, append: bool) -> usize {
        const DOUBLE: [usize; 10] = [0, 2, 4, 6, 8, 1, 3, 5, 7, 9];
        let length = input.len() + usize::from(append);
        let mut sum = 0;
        for (i, byte) in input.bytes().enumerate() {
            let digit = usize::from(byte - b'0');
            sum += if (length - i) & 1 == 0 {
                DOUBLE[digit]
            } else {
                digit
            };
        }
        sum
    }

    /// Check both weighting patterns around single and multiple block boundaries.
    #[test]
    fn preserves_weights_across_blocks() {
        let data = "183056274".repeat(CHUNK_SIZE);
        for blocks in [1, 2, 4] {
            let boundary = blocks * CHUNK_SIZE;
            for length in (boundary - 1)..=(boundary + 1) {
                let input = &data[..length];
                let expected = Analysis {
                    valid: reference_sum(input, false).is_multiple_of(10),
                    next_check_digit: char::from(
                        b'0' + ((10 - reference_sum(input, true) % 10) % 10) as u8,
                    ),
                };
                assert_eq!(analyze(input), Ok(expected), "length {length}");
            }
        }
    }
}
