//! tanny's command line.

use std::path::PathBuf;

use clap::{Args, Parser, Subcommand};

/// Check Python's temporal typing: the behaviour temporal-typing declares,
/// by model checking with Manyan.
#[derive(Debug, Parser)]
#[command(name = "tanny", version, about)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Check every model in the files and directories given.
    Check(CheckArgs),
    /// Print the TLA+ a model is checked as.
    Translate(TranslateArgs),
    /// Run a Model Context Protocol (MCP) server over stdio.
    Mcp,
    /// Name what a check --json report checks less than an earlier one.
    Diff(DiffArgs),
    /// Print the agent skill for this version: SKILL.md, or a file it links to.
    Skill(SkillArgs),
    /// Plant small bugs in action bodies and name each the specification still passes.
    Mutate(MutateArgs),
}

#[derive(Debug, Args)]
pub struct CheckArgs {
    /// Python and TypeScript files, directories of them, and Temporal IR documents (.json).
    #[arg(required = true)]
    pub paths: Vec<PathBuf>,
    /// A directory searched for imports before each file's own.
    #[arg(long)]
    pub root: Vec<PathBuf>,
    /// Give the verdicts as JSON.
    #[arg(long)]
    pub json: bool,
    /// Print only what is not a PASS.
    #[arg(short, long)]
    pub quiet: bool,
    /// Check only the models of these names.
    #[arg(short, long)]
    pub model: Vec<String>,
    /// Processes expanding states in each check.
    #[arg(long, default_value_t = 1)]
    pub workers: u32,
    /// Check this many random behaviors instead of every state: a
    /// violation fails, and none found is INCONCLUSIVE, not a PASS.
    #[arg(long, value_name = "BEHAVIORS")]
    pub simulate: Option<u64>,
    /// With --simulate, the steps in each behavior.
    #[arg(long, default_value_t = 100, requires = "simulate")]
    pub depth: u64,
    /// Write each FAIL's trace to this directory in ITF, the trace format
    /// of Apalache and Quint, as `<file>.<model>.itf.json`.
    #[arg(long, value_name = "DIR")]
    pub itf: Option<PathBuf>,
    /// With --simulate, the seed the behaviors are chosen by: the same
    /// seed, the same behaviors. A random one when not given.
    #[arg(long, requires = "simulate")]
    pub seed: Option<i64>,
    /// Check that a trace of the implementation, its states in this file,
    /// is a behavior of each model: ndJSON, a state a line, each an object
    /// of some of the variables' values in Temporal IR.
    #[arg(long, value_name = "FILE", conflicts_with = "simulate")]
    pub trace: Option<PathBuf>,
}

#[derive(Debug, Args)]
pub struct TranslateArgs {
    /// The Python file, TypeScript file or Temporal IR document that holds the model.
    pub path: PathBuf,
    /// The model's name; with --json, every model's when none is given.
    #[arg(required_unless_present = "json")]
    pub model: Option<String>,
    /// A directory searched for imports before the file's own.
    #[arg(long)]
    pub root: Vec<PathBuf>,
    /// Give each model's TLA+, or what refused it, as JSON.
    #[arg(long)]
    pub json: bool,
}

#[derive(Debug, Args)]
pub struct DiffArgs {
    /// The earlier report, as `tanny check --json` gave it.
    pub base: PathBuf,
    /// The later report.
    pub head: PathBuf,
}

#[derive(Debug, Args)]
pub struct MutateArgs {
    /// A Python file or a directory of them.
    pub path: PathBuf,
    /// Mutate only the model of this name.
    pub model: Option<String>,
    /// A directory searched for imports before each file's own.
    #[arg(long)]
    pub root: Vec<PathBuf>,
    /// Give the outcomes as JSON.
    #[arg(long)]
    pub json: bool,
    /// Check at most this many mutants of each model, spread evenly over them.
    #[arg(long)]
    pub max: Option<usize>,
    /// Mutants checked at once; the machine's parallelism when not given.
    #[arg(long)]
    pub jobs: Option<usize>,
    /// Check the one mutant numbered `model:mutant` and print its verdict:
    /// what `tanny mutate` runs each mutant as.
    #[arg(long, hide = true)]
    pub one: Option<String>,
}

#[derive(Debug, Args)]
pub struct SkillArgs {
    /// A file SKILL.md links to, as `references/patterns.md`.
    pub file: Option<String>,
}
