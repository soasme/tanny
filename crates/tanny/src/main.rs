use std::process::ExitCode;

use tanny_cli::Command;

mod blood;
mod check;
mod clauses;
mod diff;
mod inferred;
mod ir;
mod itf;
mod lsp;
mod mcp;
mod mutate;
mod mutate_ir;
mod places;
mod react;
mod replay;
mod skill;
mod validate;

fn main() -> ExitCode {
    let (cli, config) = tanny_cli::parse();
    match cli.command {
        Command::Check(args) => check::check(&args),
        Command::Translate(args) => check::translate(&args),
        Command::Mcp => mcp::serve(&config),
        Command::Diff(args) => diff::diff(&args),
        Command::Skill(args) => skill::print(&args),
        Command::Mutate(args) => mutate::mutate(&args),
        Command::Lsp => lsp::serve(),
    }
}
