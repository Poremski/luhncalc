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
        if self.quiet {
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
mod tests {
    use super::*;
    use clap::error::ErrorKind;

    /// Verify that the default operation is full analysis.
    #[test]
    fn defaults_to_analyze() {
        let args = Args::try_parse_from(["luhncalc", "1234567890"]).unwrap();

        assert_eq!(args.operation(), Operation::Analyze);
    }

    /// Verify that both short and long operation flags are supported.
    #[test]
    fn parses_operation_flags() {
        for (flag, expected) in [
            ("-v", Operation::Validate),
            ("--validate", Operation::Validate),
            ("-c", Operation::CheckDigit),
            ("--check-digit", Operation::CheckDigit),
            ("-a", Operation::Append),
            ("--append", Operation::Append),
        ] {
            let args = Args::try_parse_from(["luhncalc", flag, "1234567890"]).unwrap();

            assert_eq!(args.operation(), expected);
        }
    }

    /// Reject conflicting operation flags.
    #[test]
    fn rejects_conflicting_operations() {
        for (first, second) in [
            ("--validate", "--check-digit"),
            ("--validate", "--append"),
            ("--check-digit", "--append"),
        ] {
            let error =
                Args::try_parse_from(["luhncalc", first, second, "1234567890"]).unwrap_err();

            assert_eq!(error.kind(), ErrorKind::ArgumentConflict);
        }
    }

    /// Reject combined short flags for conflicting operations.
    #[test]
    fn rejects_conflicting_short_flags() {
        for flags in ["-vc", "-va", "-ca", "-vca"] {
            let error = Args::try_parse_from(["luhncalc", flags, "1234567890"]).unwrap_err();

            assert_eq!(error.kind(), ErrorKind::ArgumentConflict);
        }
    }

    /// Require a positional digit sequence.
    #[test]
    fn requires_sequence() {
        let error = Args::try_parse_from(["luhncalc"]).unwrap_err();

        assert_eq!(error.kind(), ErrorKind::MissingRequiredArgument);
    }

    /// Preserve leading zeros in the supplied sequence.
    #[test]
    fn preserves_leading_zeros() {
        let args = Args::try_parse_from(["luhncalc", "--append", "000123"]).unwrap();

        assert_eq!(args.sequence, "000123");
    }

    /// Use human-readable output by default.
    #[test]
    fn defaults_to_text_output() {
        let args = Args::try_parse_from(["luhncalc", "1234567890"]).unwrap();

        assert_eq!(args.output_mode(), OutputMode::Text);
    }

    /// Use text output for all operations without output flags.
    #[test]
    fn operations_default_to_text_output() {
        for flag in ["-v", "-c", "-a"] {
            let args = Args::try_parse_from(["luhncalc", flag, "1234567890"]).unwrap();

            assert_eq!(args.output_mode(), OutputMode::Text);
        }
    }

    /// Enable quiet mode with explicit validation.
    #[test]
    fn accepts_quiet_with_validation() {
        let args =
            Args::try_parse_from(["luhncalc", "--validate", "--quiet", "1234567890"]).unwrap();

        assert_eq!(args.operation(), Operation::Validate);
        assert_eq!(args.output_mode(), OutputMode::Quiet);
    }

    /// Accept combined short flags in either order.
    #[test]
    fn accepts_combined_quiet_validation_flags() {
        for flags in ["-vq", "-qv"] {
            let args = Args::try_parse_from(["luhncalc", flags, "1234567890"]).unwrap();

            assert_eq!(args.operation(), Operation::Validate);
            assert_eq!(args.output_mode(), OutputMode::Quiet);
        }
    }

    /// Reject quiet mode without explicit validation.
    #[test]
    fn quiet_requires_validation() {
        let error = Args::try_parse_from(["luhncalc", "--quiet", "1234567890"]).unwrap_err();

        assert_eq!(error.kind(), ErrorKind::MissingRequiredArgument);
    }

    /// Reject quiet mode with incompatible operations.
    #[test]
    fn rejects_quiet_with_other_operations() {
        for operation in ["--check-digit", "--append"] {
            let error =
                Args::try_parse_from(["luhncalc", operation, "--quiet", "1234567890"]).unwrap_err();

            assert_eq!(error.kind(), ErrorKind::ArgumentConflict);
        }
    }

    /// Recognize a single dash as standard input.
    #[test]
    fn accepts_stdin() {
        let args = Args::try_parse_from(["luhncalc", "-"]).unwrap();

        assert!(args.uses_stdin());
        assert_eq!(args.operation(), Operation::Analyze);
        assert_eq!(args.output_mode(), OutputMode::Text);
    }

    /// Recognize standard input with all supported operations.
    #[test]
    fn accepts_stdin_with_operations() {
        for (flag, expected) in [
            ("-v", Operation::Validate),
            ("-c", Operation::CheckDigit),
            ("-a", Operation::Append),
        ] {
            let args = Args::try_parse_from(["luhncalc", flag, "-"]).unwrap();

            assert!(args.uses_stdin());
            assert_eq!(args.operation(), expected);
            assert_eq!(args.output_mode(), OutputMode::Text);
        }
    }

    /// Support quiet validation of standard input.
    #[test]
    fn accepts_quiet_stdin_validation() {
        let args = Args::try_parse_from(["luhncalc", "-vq", "-"]).unwrap();

        assert!(args.uses_stdin());
        assert_eq!(args.output_mode(), OutputMode::Quiet);
    }

    /// Treat a regular digit sequence as a positional argument.
    #[test]
    fn regular_sequence_does_not_use_stdin() {
        let args = Args::try_parse_from(["luhncalc", "1234567890"]).unwrap();

        assert!(!args.uses_stdin());
    }

    /// Verify that fail-fast mode is disabled by default.
    #[test]
    fn fail_fast_is_disabled_by_default() {
        let args = Args::try_parse_from(["luhncalc", "-"]).unwrap();

        assert!(!args.fail_fast);
    }

    /// Accept fail-fast mode when reading from standard input.
    #[test]
    fn accepts_fail_fast_with_stdin() {
        for flag in ["-f", "--fail-fast"] {
            let args = Args::try_parse_from(["luhncalc", flag, "-"]).unwrap();

            assert!(args.fail_fast);
            assert!(args.validate_options().is_ok());
        }
    }

    /// Accept fail-fast mode with all supported operations.
    #[test]
    fn accepts_fail_fast_with_operations() {
        for flags in ["-vf", "-cf", "-af", "-vqf"] {
            let args = Args::try_parse_from(["luhncalc", flags, "-"]).unwrap();

            assert!(args.fail_fast);
            assert!(args.validate_options().is_ok());
        }
    }

    /// Preserve quiet output when combined with fail-fast mode.
    #[test]
    fn accepts_quiet_fail_fast_output() {
        let args = Args::try_parse_from(["luhncalc", "-vqf", "-"]).unwrap();

        assert_eq!(args.operation(), Operation::Validate);
        assert_eq!(args.output_mode(), OutputMode::Quiet);
        assert!(args.fail_fast);
        assert!(args.uses_stdin());
    }

    /// Reject fail-fast mode for positional digit sequences.
    #[test]
    fn rejects_fail_fast_without_stdin() {
        let args = Args::try_parse_from(["luhncalc", "--fail-fast", "1234567890"]).unwrap();

        let error = args.validate_options().unwrap_err();

        assert_eq!(error.kind(), ErrorKind::ArgumentConflict);
    }

    /// Preserve normal argument handling without fail-fast mode.
    #[test]
    fn accepts_regular_input_without_fail_fast() {
        let args = Args::try_parse_from(["luhncalc", "--validate", "1234567890"]).unwrap();

        assert!(args.validate_options().is_ok());
    }

    /// Verify that the Clap configuration is internally consistent.
    #[test]
    fn verifies_command_configuration() {
        use clap::CommandFactory;

        Args::command().debug_assert();
    }
}
