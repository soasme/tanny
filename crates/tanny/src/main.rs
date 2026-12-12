use std::process::ExitCode;

use clap::Parser;
use tanny_cli::{Cli, Command};

mod check;
mod clauses;
mod diff;
mod ir;
mod itf;
mod mcp;
mod mutate;
mod mutate_ir;
mod skill;
mod validate;

fn main() -> ExitCode {
    let cli = Cli::parse();
    match cli.command {
        Command::Check(args) => check::check(&args),
        Command::Translate(args) => check::translate(&args),
        Command::Mcp => mcp::serve(),
        Command::Diff(args) => diff::diff(&args),
        Command::Skill(args) => skill::print(&args),
        Command::Mutate(args) => mutate::mutate(&args),
    }
}
