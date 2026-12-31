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
//!
//! Byte inputs must contain ASCII digits. No UTF-8 conversion is required.
//!
//! ```rust
//! use luhncalc::{analyze_bytes, calculate_check_digit_bytes, validate_bytes};
//!
//! assert_eq!(calculate_check_digit_bytes(b"1234567890"), Ok(b'3'));
//! assert_eq!(validate_bytes(b"12345678903"), Ok(true));
//! assert_eq!(analyze_bytes(b"12345678903").unwrap().next_check_digit, '1');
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
            Self::NonAsciiDigit => {
                write!(f, "digit sequence must contain only ASCII digits")
            }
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
    analyze_bytes(sequence.as_bytes())
}

/// Validate a sequence of ASCII digit bytes.
///
/// # Errors
/// Returns an error for empty input or any byte outside ASCII 0-9.
pub fn validate_bytes(sequence: &[u8]) -> Result<bool, DigitSequenceError> {
    Ok(analyze_bytes(sequence)?.valid)
}

/// Return the check digit as an ASCII byte in `b'0'..=b'9'`.
///
/// # Errors
/// Returns an error for empty input or any byte outside ASCII 0-9.
pub fn calculate_check_digit_bytes(sequence: &[u8]) -> Result<u8, DigitSequenceError> {
    // The computed character is always an ASCII digit.
    Ok(analyze_bytes(sequence)?.next_check_digit as u8)
}

/// Analyze ASCII bytes in one pass. The shared result stores the digit as a char.
///
/// # Errors
/// Returns an error for empty input or any byte outside ASCII 0-9.
pub fn analyze_bytes(sequence: &[u8]) -> Result<Analysis, DigitSequenceError> {
    if sequence.is_empty() {
        return Err(DigitSequenceError::Empty);
    }

    let mut validation_sum = 0u64;
    let mut check_digit_sum = 0u64;

    for chunk in sequence.rchunks(CHUNK_SIZE) {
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
mod tests;
