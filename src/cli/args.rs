//! Command-line argument definitions.

use clap::Parser;

/// Command-line arguments for luhncalc.
#[derive(Debug, Parser)]
#[command(author, version, about)]
pub(super) struct Args {
    /// An ASCII digit sequence.
    #[arg(value_name = "SEQUENCE")]
    pub(super) sequence: String,
}
