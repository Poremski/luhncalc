//! Unit tests for command-line argument parsing.

use super::*;
use clap::error::ErrorKind;

/// Verify that the default operation is full analysis.
#[test]
fn defaults_to_analysis() {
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
        let error = Args::try_parse_from(["luhncalc", first, second, "1234567890"]).unwrap_err();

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
    let args = Args::try_parse_from(["luhncalc", "--validate", "--quiet", "1234567890"]).unwrap();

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
fn accepts_quiet_validation_with_fail_fast() {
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
fn command_configuration_is_valid() {
    use clap::CommandFactory;

    Args::command().debug_assert();
}

/// Resolve both JSON flags without changing the default operation.
#[test]
fn accepts_json_output() {
    for flag in ["-j", "--json"] {
        let args = Args::try_parse_from(["luhncalc", flag, "00123"]).unwrap();
        assert_eq!(args.output_mode(), OutputMode::Json);
        assert_eq!(args.operation(), Operation::Analyze);
        assert_eq!(args.sequence, "00123");
    }
}

/// Allow JSON with each explicit operation for arguments and stdin.
#[test]
fn accepts_json_with_all_operations() {
    for (flags, operation) in [
        ("-jv", Operation::Validate),
        ("-jc", Operation::CheckDigit),
        ("-ja", Operation::Append),
    ] {
        for input in ["123", "-"] {
            let args = Args::try_parse_from(["luhncalc", flags, input]).unwrap();
            args.validate_options().unwrap();
            assert_eq!(args.output_mode(), OutputMode::Json);
            assert_eq!(args.operation(), operation);
            assert_eq!(args.uses_stdin(), input == "-");
        }
    }
}

/// Reject quiet JSON validation regardless of flag order.
#[test]
fn rejects_json_with_quiet() {
    for flags in [
        &["--json", "--quiet", "--validate"][..],
        &["--validate", "--quiet", "--json"],
        &["-jqv"],
        &["-vqj"],
    ] {
        let args = ["luhncalc"]
            .into_iter()
            .chain(flags.iter().copied())
            .chain(["-"]);
        assert_eq!(
            Args::try_parse_from(args).unwrap_err().kind(),
            ErrorKind::ArgumentConflict
        );
    }
}

/// Allow fail-fast JSON validation only for standard input.
#[test]
fn json_fail_fast_requires_stdin() {
    let args = Args::try_parse_from(["luhncalc", "-jvf", "-"]).unwrap();
    args.validate_options().unwrap();
    assert!(args.fail_fast);
    assert_eq!(args.output_mode(), OutputMode::Json);
    assert_eq!(args.operation(), Operation::Validate);

    let args = Args::try_parse_from(["luhncalc", "-jvf", "0"]).unwrap();
    assert_eq!(
        args.validate_options().unwrap_err().kind(),
        ErrorKind::ArgumentConflict
    );
}
