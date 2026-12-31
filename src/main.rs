#![forbid(unsafe_code)]

//! Command-line entry point for luhncalc.

mod cli;

use std::process::ExitCode;

/// Parse command-line arguments and execute the requested operation.
fn main() -> ExitCode {
    cli::run()
}
