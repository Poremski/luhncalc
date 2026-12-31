//! Command-line application logic.

mod args;

use std::process::ExitCode;

use clap::Parser;

use self::args::Args;

/// Parse command-line arguments and run the application.
pub(crate) fn run() -> ExitCode {
    let args = Args::parse();

    execute(&args)
}

/// Analyze the supplied digit sequence and display the result.
fn execute(args: &Args) -> ExitCode {
    let analysis = match luhncalc::analyze(&args.sequence) {
        Ok(analysis) => analysis,
        Err(error) => {
            eprintln!("Error: {error}");

            return ExitCode::FAILURE;
        }
    };

    println!("Sequence:\t{}", args.sequence);
    println!("Valid sequence:\t{}", analysis.valid);
    println!("Next digit:\t{}", analysis.next_check_digit);

    ExitCode::SUCCESS
}
