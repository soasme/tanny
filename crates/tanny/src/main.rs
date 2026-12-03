use std::process::ExitCode;

use clap::Parser;
use tanny_cli::{Cli, Command};

mod check;
mod ir;
mod mcp;

fn main() -> ExitCode {
    let cli = Cli::parse();
    match cli.command {
        Command::Check(args) => check::check(&args),
        Command::Translate(args) => check::translate(&args),
        Command::Mcp => mcp::serve(),
    }
}
