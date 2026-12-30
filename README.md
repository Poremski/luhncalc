# luhncalc

[![crates.io version][version]][crate]
[![CI][ci]][workflow]
[![API documentation][docs-badge]][docs]
[![Downloads][downloads]][crate]

Use `luhncalc` from the command line or Rust to check a digit sequence
against the Luhn algorithm and calculate the check digit to append.

For example, `1234567890` fails the Luhn check. Append `3` and the
resulting sequence, `12345678903`, passes.

## Command line

Install the latest published release with Cargo.

```sh
cargo install luhncalc
```

Pass the sequence as a single argument.

```sh
luhncalc 1234567890
```

```text
Sequence:       1234567890
Valid sequence: false
Next digit:     3
```

Run the check again with the suggested digit appended.

```sh
luhncalc 12345678903
```

```text
Sequence:       12345678903
Valid sequence: true
Next digit:     1
```

**Why does a valid sequence still have a next digit?** The two results
answer different questions. `Valid sequence` checks the digits as supplied.
`Next digit` treats the entire input as the start of a longer sequence.
Here, appending `1` makes `123456789031` valid too.

### Input and exit status

Supply one or more ASCII digits (`0–9`). Leading zeros are preserved.
Spaces, hyphens and non-ASCII digits are rejected.

| Exit code | Meaning |
| --- | --- |
| `0` | Analysis completed, even if the sequence failed the Luhn check. |
| `1` | The supplied sequence was empty or contained a character outside ASCII 0–9. |
| `2` | The command line was invalid, for example because the argument was missing. |

For a pass/fail decision in Rust, use [`validate`][validate] directly.

## Rust library

Add the crate to your project.

```sh
cargo add luhncalc
```

| Function | What it returns on success |
| --- | --- |
| [`validate`][validate] | A `bool` indicating whether the sequence passes the Luhn check. |
| [`calculate_check_digit`][calculate] | The `char` to append to the sequence. |
| [`analyze`][analyze] | An `Analysis` containing both `valid` and `next_check_digit`. |

Use `analyze` when you need both results. To build a valid sequence,
append the returned digit yourself.

```rust
use luhncalc::{analyze, validate, DigitSequenceError};

/// Append a check digit and verify the resulting sequence.
fn main() -> Result<(), DigitSequenceError> {
    let mut sequence = String::from("1234567890");
    let result = analyze(&sequence)?;

    assert!(!result.valid);
    assert_eq!(result.next_check_digit, '3');

    sequence.push(result.next_check_digit);
    assert!(validate(&sequence)?);

    Ok(())
}
```

### Error handling

All three functions accept `&str` and return a `Result`. A failed checksum
is a successful validation call with the value `false`. Malformed input
returns a [`DigitSequenceError`][error].

```rust
use luhncalc::{validate, DigitSequenceError};

assert_eq!(validate("1234567890"), Ok(false));
assert_eq!(validate(""), Err(DigitSequenceError::Empty));
assert_eq!(validate("12-34"), Err(DigitSequenceError::NonAsciiDigit));
```

## Implementation

The library computes both sums in a single pass, using constant extra
space and no heap allocations. It reduces each sum modulo 10 after each
block of 4,096 digits to prevent overflow on long inputs.

A passing checksum alone cannot establish that an identifier was issued
or that it meets a particular format's length requirements.

## Development

The minimum supported Rust version is [1.87](Cargo.toml).
From the repository root, run the tests in both build profiles.

```sh
cargo test --locked
cargo test --locked --release
```

See the [changelog](CHANGELOG.md) for release history.

## License

You may use this project under either the [MIT License](LICENSE-MIT)
or the [Apache License, Version 2.0](LICENSE-APACHE), at your option.

## Contribution

Unless you explicitly state otherwise, any contribution intentionally
submitted for inclusion in the work by you, as defined in the Apache-2.0
license, shall be dual licensed as above, without any additional terms
or conditions.

[version]: https://img.shields.io/crates/v/luhncalc.svg?style=flat-square
[crate]: https://crates.io/crates/luhncalc
[ci]: https://img.shields.io/github/actions/workflow/status/Poremski/luhncalc/ci.yml?branch=main&style=flat-square
[workflow]: https://github.com/Poremski/luhncalc/actions/workflows/ci.yml
[downloads]: https://img.shields.io/crates/d/luhncalc.svg?style=flat-square
[docs-badge]: https://img.shields.io/badge/docs-latest-blue.svg?style=flat-square
[docs]: https://docs.rs/luhncalc
[validate]: https://docs.rs/luhncalc/latest/luhncalc/fn.validate.html
[calculate]: https://docs.rs/luhncalc/latest/luhncalc/fn.calculate_check_digit.html
[analyze]: https://docs.rs/luhncalc/latest/luhncalc/fn.analyze.html
[error]: https://docs.rs/luhncalc/latest/luhncalc/enum.DigitSequenceError.html
