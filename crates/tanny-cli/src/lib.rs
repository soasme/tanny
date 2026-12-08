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
pub struct SkillArgs {
    /// A file SKILL.md links to, as `references/patterns.md`.
    pub file: Option<String>,
}
