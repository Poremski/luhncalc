//! Unit tests for the Luhn algorithm and public API.

use super::*;
use std::format;

/// Verify that a well-formed sequence with an invalid checksum returns false.
#[test]
fn returns_false_for_invalid_checksum() {
    assert_eq!(validate("1234567890"), Ok(false));
}

/// Verify that a sequence with a valid checksum returns true.
#[test]
fn returns_true_for_valid_checksum() {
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

/// Rejects non-ASCII digits.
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
fn matches_known_luhn_test_vector() {
    assert_eq!(calculate_check_digit("7992739871"), Ok('3'));
    assert_eq!(validate("79927398713"), Ok(true));
    assert_eq!(validate("79927398714"), Ok(false));
}

/// Reproduce the previous eight-bit overflow and stress many blocks.
#[test]
fn handles_long_sequences_without_overflow() {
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

/// Check ASCII output, including a zero check digit.
#[test]
fn returns_check_digits_as_ascii_bytes() {
    assert_eq!(calculate_check_digit_bytes(b"7992739871"), Ok(b'3'));
    assert_eq!(calculate_check_digit_bytes(b"19"), Ok(b'0'));
    assert_eq!(validate_bytes(b"79927398713"), Ok(true));
    assert_eq!(validate_bytes(b"79927398714"), Ok(false));
}

/// Check empty slices, raw numeric values and invalid UTF-8.
#[test]
fn rejects_invalid_bytes() {
    use DigitSequenceError::{Empty, NonAsciiDigit};

    for (input, error) in [
        (&b""[..], Empty),
        (&[1, 2, 3], NonAsciiDigit),
        (b"1\x002", NonAsciiDigit),
        (b"12\xff", NonAsciiDigit),
        (b"12 3", NonAsciiDigit),
    ] {
        assert_eq!(validate_bytes(input), Err(error.clone()));

        assert_eq!(calculate_check_digit_bytes(input), Err(error.clone()));

        assert_eq!(analyze_bytes(input), Err(error));
    }
}

/// Compare all three pairs of public functions.
#[test]
fn byte_and_string_apis_agree() {
    for input in ["", "0", "00019", "123", "79927398713", "１２３", "1-2"] {
        let bytes = input.as_bytes();

        assert_eq!(analyze_bytes(bytes), analyze(input));
        assert_eq!(validate_bytes(bytes), validate(input));

        assert_eq!(
            calculate_check_digit_bytes(bytes).map(char::from),
            calculate_check_digit(input)
        );
    }
}
