# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [1.1.1] - 2026-12-30

### Fixed

- Fix integer overflow when calculating check digits for long digit
  sequences, which could cause panics in debug builds and incorrect
  results in release builds.

### Changed

- Replace the external `luhn` dependency with an internal,
  allocation-free implementation.
- Calculate both Luhn checksums in a single pass.
- Improve performance and reduce memory usage.

### Added

- Add regression tests for integer overflow, block boundaries,
  leading zeros and invalid input.

## [1.1.0] - 2026-04-05

### Added

- Expose `luhncalc` as a reusable library crate with public validation and check-digit APIs
- Add unit tests for the library API

### Changed

- Refactor the CLI to use the library API internally
- Replace `structopt` with `clap`
- Tighten input validation to reject empty and non-ASCII digit sequences

## [1.0.1] - 2021-04-28

### Fixed

- Check if the digit sequence is a numeric string

## [1.0.0] - 2021-04-18

### Added

- Validate digit sequence using Luhn algorithm
- Calculate the sequence’s next validation digit

[unreleased]: https://github.com/Poremski/luhncalc/compare/v1.1.1...develop
[1.1.1]: https://github.com/Poremski/luhncalc/releases/tag/v1.1.1
[1.1.0]: https://github.com/Poremski/luhncalc/releases/tag/v1.1.0
[1.0.1]: https://github.com/poremski/luhncalc/releases/tag/v1.0.1
[1.0.0]: https://github.com/poremski/luhncalc/releases/tag/v1.0.0
