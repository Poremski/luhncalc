//! Command-line argument definitions and operation selection.

use clap::{ArgGroup, Parser};

/// Supported command-line operations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Operation {
    /// Validate the sequence and calculate its next check digit.
    Analyze,

    /// Validate the existing digit sequence.
    Validate,

    /// Calculate the next check digit.
    CheckDigit,

    /// Append the next check digit to the sequence.
    Append,
}

/// Supported command-line output modes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum OutputMode {
    /// Human-readable output.
    Text,

    /// Emit one JSON object per sequence.
    Json,

    /// Suppress normal output.
    Quiet,
}

/// Command-line arguments for luhncalc.
#[derive(Debug, Parser)]
#[command(author, version, about)]
#[command(group(
    ArgGroup::new("operation")
        .args(["validate", "check_digit", "append"])
        .multiple(false)
))]
pub(super) struct Args {
    /// An ASCII digit sequence or '-' to read one sequence per line from stdin.
    #[arg(value_name = "SEQUENCE")]
    pub(super) sequence: String,

    /// Validate the digit sequence.
    #[arg(short = 'v', long, help_heading = "Operations")]
    validate: bool,

    /// Calculate the next check digit.
    #[arg(short = 'c', long, help_heading = "Operations")]
    check_digit: bool,

    /// Append the next check digit to the sequence.
    #[arg(short = 'a', long, help_heading = "Operations")]
    append: bool,

    /// Write JSON for a single sequence or JSON Lines for stdin.
    #[arg(
        short = 'j',
        long,
        conflicts_with = "quiet",
        help_heading = "Output options"
    )]
    json: bool,

    /// Suppress normal output when validating sequences.
    #[arg(
        short = 'q',
        long,
        requires = "validate",
        conflicts_with_all = ["check_digit", "append"],
        help_heading = "Output options"
    )]
    quiet: bool,

    /// Stop processing at the first input or validation failure.
    #[arg(short = 'f', long, help_heading = "Processing options")]
    pub(super) fail_fast: bool,
}

impl Args {
    /// Resolve the requested operation.
    ///
    /// Clap ensures that operation flags are mutually exclusive.
    /// Full analysis is performed when no operation is specified.
    pub(super) fn operation(&self) -> Operation {
        if self.validate {
            Operation::Validate
        } else if self.check_digit {
            Operation::CheckDigit
        } else if self.append {
            Operation::Append
        } else {
            Operation::Analyze
        }
    }

    /// Resolve the requested output mode.
    ///
    /// Human-readable text is used when no output flag is specified.
    pub(super) fn output_mode(&self) -> OutputMode {
        if self.json {
            OutputMode::Json
        } else if self.quiet {
            OutputMode::Quiet
        } else {
            OutputMode::Text
        }
    }

    /// Return whether sequences should be read from standard input.
    pub(super) fn uses_stdin(&self) -> bool {
        self.sequence == "-"
    }

    /// Validate argument combinations that depend on positional values.
    ///
    /// Fail-fast processing is only meaningful for standard input.
    pub(super) fn validate_options(&self) -> Result<(), clap::Error> {
        use clap::CommandFactory;
        use clap::error::ErrorKind;

        if self.fail_fast && !self.uses_stdin() {
            return Err(Self::command().error(
                ErrorKind::ArgumentConflict,
                "--fail-fast requires standard input ('-')",
            ));
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests;
