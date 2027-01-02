//! tanny's command line.

use std::path::{Path, PathBuf};

use clap::error::ErrorKind;
use clap::{Args, CommandFactory, FromArgMatches, Parser, Subcommand};
use serde::Deserialize;

/// Check Python's temporal typing: the behaviour temporal-typing declares,
/// by model checking with Manyan.
#[derive(Debug, Parser)]
#[command(name = "tanny", version, about, after_help = EXIT_STATUS)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

/// Each command's exit codes, `0`, `1` and `2`, `""` where it never
/// exits so: its `--help` prints them, and docs/manual.md's table of exit
/// codes is this one.
pub const EXIT_CODES: &[(&str, [&str; 3])] = &[
    (
        "check",
        [
            "every model passes, is inconclusive with --simulate, or none is selected",
            "a model fails, and none is an error",
            "a model is an error, a file cannot be read, or --itf cannot write",
        ],
    ),
    ("translate", ["every model selected is translated", "", "a model is refused or not found, or a file cannot be read"]),
    ("diff", ["nothing is checked less", "something is checked less", "a report cannot be read"]),
    ("mutate", ["no mutant survives", "a mutant survives", "a model does not pass or is not found, or a file cannot be read"]),
    ("mcp", ["its input ends", "", "it cannot write a response"]),
    ("skill", ["the file is printed", "", "the skill has no such file"]),
    ("lsp", ["its input ends, or exit follows shutdown", "exit comes before shutdown, as the protocol asks", "it cannot write a message"]),
];

/// What every command's exit codes mean.
const EXIT_STATUS: &str = "Exit status: 0 when nothing is found, 1 when something is (a FAIL, a mutant that
survives, a check weakened), 2 when Tanny cannot do what it was asked (an
ERROR, a file it cannot read, arguments that are wrong). Each command's
--help names its own.";

/// The exit codes `command` names in its `--help`.
fn exit_status(command: &str) -> String {
    let (_, codes) = EXIT_CODES.iter().find(|(c, _)| *c == command).expect("a command with exit codes");
    let lines = codes.iter().enumerate().filter(|(_, m)| !m.is_empty()).map(|(code, meaning)| format!("  {code}  {meaning}"));
    std::iter::once("Exit status:".to_string()).chain(lines).collect::<Vec<_>>().join("\n")
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Check every model in the files and directories given.
    #[command(after_help = exit_status("check"))]
    Check(CheckArgs),
    /// Print the TLA+ a model is checked as.
    #[command(after_help = exit_status("translate"))]
    Translate(TranslateArgs),
    /// Run a Model Context Protocol (MCP) server over stdio.
    #[command(after_help = exit_status("mcp"))]
    Mcp,
    /// Name what a check --json report checks less than an earlier one.
    #[command(after_help = exit_status("diff"))]
    Diff(DiffArgs),
    /// Print the agent skill for this version: SKILL.md, or a file it links to.
    #[command(after_help = exit_status("skill"))]
    Skill(SkillArgs),
    /// [experimental] Plant small bugs in action bodies and name each the specification still passes.
    #[command(after_help = exit_status("mutate"))]
    Mutate(MutateArgs),
    /// [experimental] Run a Language Server Protocol (LSP) server over stdio: each Python file's diagnostics as it is edited.
    #[command(after_help = exit_status("lsp"))]
    Lsp,
}

#[derive(Debug, Args)]
pub struct CheckArgs {
    /// Python and TypeScript files, directories of them, and Temporal IR
    /// documents (.json); `paths` of [tool.tanny] in pyproject.toml when none.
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
    /// [experimental] Check that a trace of the implementation, its states in this file,
    /// is a behavior of each model: ndJSON, a state a line, each an object
    /// of some of the variables' values in Temporal IR.
    #[arg(long, value_name = "FILE", conflicts_with = "simulate")]
    pub trace: Option<PathBuf>,
    /// [experimental] Check that the invariants are inductive within the
    /// model's domains: they hold initially, and every step from a state of
    /// the variables' types where they hold keeps them.
    #[arg(long, conflicts_with_all = ["simulate", "trace"])]
    pub inductive: bool,
    /// Where TLC's answer is not TLA+'s, check with TLA+'s, as the reference
    /// semantics Manyan ships decides it: integers go on past 2**31 - 1, to 480 bits.
    #[arg(long)]
    pub strict: bool,
    /// [experimental] Check Python or TypeScript without Temporal Typing:
    /// module variables are the state, the functions that use them the actions.
    #[arg(long, conflicts_with_all = ["trace", "inductive"])]
    pub plain: bool,
    /// [experimental] With --plain, show what was inferred before each verdict:
    /// the state and its initial values, each action's domains, guards and
    /// updates, with their lines.
    #[arg(long, requires = "plain", conflicts_with = "json")]
    pub inferred: bool,
    /// [experimental] With --plain, run the original program after each
    /// assertion or runtime FAIL: call the trace's functions in order, show
    /// the values they change, and the failing line.
    #[arg(long, requires = "plain", conflicts_with = "json")]
    pub replay: bool,
    /// [experimental] Stop each run of the checker after this many seconds,
    /// with ERROR timeout.
    #[arg(long, value_name = "SECONDS", value_parser = clap::value_parser!(u64).range(1..))]
    pub timeout: Option<u64>,
    /// [experimental] Stop each run of the checker when it holds this much
    /// memory, as 500M or 2G, with ERROR memory.
    #[arg(long, value_name = "SIZE", value_parser = size)]
    pub memory: Option<u64>,
}

/// A size in bytes: a whole number with K, M or G, of 1024, or bytes.
fn size(text: &str) -> Result<u64, String> {
    let (digits, unit) = match text.char_indices().last() {
        Some((i, 'K' | 'k')) => (&text[..i], 1 << 10),
        Some((i, 'M' | 'm')) => (&text[..i], 1 << 20),
        Some((i, 'G' | 'g')) => (&text[..i], 1 << 30),
        _ => (text, 1),
    };
    digits.parse().ok().and_then(|n: u64| n.checked_mul(unit)).filter(|&n| n > 0).ok_or_else(|| "a size is as 500M or 2G".into())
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

/// `[tool.tanny]` of a project's pyproject.toml: the defaults of the
/// arguments of the same names, which the command line overrides.
#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    /// What `tanny check` checks when given no paths.
    pub paths: Vec<PathBuf>,
    /// `--root`, of `check`, `translate`, `mutate`, the MCP tools and the
    /// language server.
    pub root: Vec<PathBuf>,
    /// `--workers`, of `check` and the MCP `check` tool.
    pub workers: Option<u32>,
    /// `--strict`, of `check` and the MCP `check` tool.
    pub strict: bool,
}

#[derive(Deserialize)]
struct Pyproject {
    tool: Option<Tool>,
}

#[derive(Deserialize)]
struct Tool {
    tanny: Option<Config>,
}

impl Config {
    /// The `[tool.tanny]` of the nearest pyproject.toml that has one, in
    /// `dir` or above it, its paths made relative to the current directory
    /// as `dir` is; the default where none has one.
    pub fn nearest(dir: &Path) -> Result<Config, String> {
        let abs = std::env::current_dir().map_err(|e| e.to_string())?.join(dir);
        let mut up = dir.to_path_buf();
        for _ in abs.ancestors() {
            let file = up.join("pyproject.toml");
            if file.is_file() {
                let text = std::fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
                let pyproject: Pyproject = toml::from_str(&text).map_err(|e| format!("{}: {e}", file.display()))?;
                if let Some(mut config) = pyproject.tool.and_then(|t| t.tanny) {
                    for path in config.paths.iter_mut().chain(&mut config.root) {
                        *path = up.join(&*path);
                    }
                    return Ok(config);
                }
            }
            up.push("..");
        }
        Ok(Config::default())
    }

    /// The command line, with the defaults this gives.
    fn command(&self) -> clap::Command {
        let mut command = Cli::command();
        let paths = |ps: &[PathBuf]| ps.iter().map(|p| p.clone().into_os_string()).collect::<Vec<_>>();
        if !self.paths.is_empty() {
            command = command.mut_subcommand("check", |c| c.mut_arg("paths", |a| a.required(false).default_values(paths(&self.paths))));
        }
        if let Some(workers) = self.workers {
            command = command.mut_subcommand("check", |c| c.mut_arg("workers", |a| a.default_value(workers.to_string())));
        }
        if self.strict {
            command = command.mut_subcommand("check", |c| c.mut_arg("strict", |a| a.default_value("true")));
        }
        if !self.root.is_empty() {
            for name in ["check", "translate", "mutate"] {
                command = command.mut_subcommand(name, |c| c.mut_arg("root", |a| a.default_values(paths(&self.root))));
            }
        }
        command
    }
}

/// The command line, its defaults from `[tool.tanny]`, and that config,
/// which the MCP server's tools and the language server take their defaults from.
pub fn parse() -> (Cli, Config) {
    let config = Config::nearest(Path::new("")).unwrap_or_else(|e| Cli::command().error(ErrorKind::InvalidValue, e).exit());
    let cli = Cli::from_arg_matches(&config.command().get_matches()).unwrap_or_else(|e| e.exit());
    (cli, config)
}

#[cfg(test)]
mod tests {
    use clap::CommandFactory;

    use super::{Cli, EXIT_CODES};

    fn manual() -> String {
        std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/manual.md")).unwrap()
    }

    /// The lines of the manual's section `heading`, to the next of its level.
    fn section(manual: &str, heading: &str) -> Vec<String> {
        let start = manual.find(heading).unwrap_or_else(|| panic!("the manual has {heading}"));
        let rest = &manual[start + heading.len()..];
        rest[..rest.find("\n## ").unwrap_or(rest.len())].lines().map(|l| l.replace('`', "")).collect()
    }

    #[test]
    fn the_manual_gives_the_exit_codes_help_does() {
        let rows: Vec<Vec<String>> = section(&manual(), "## Exit Codes")
            .iter()
            .filter(|l| l.starts_with("| tanny "))
            .map(|l| l.trim_matches('|').split(" | ").map(|c| c.trim().replace('—', "")).collect())
            .collect();
        let ours: Vec<Vec<String>> = EXIT_CODES
            .iter()
            .map(|(command, codes)| std::iter::once(format!("tanny {command}")).chain(codes.iter().map(|c| c.to_string())).collect())
            .collect();
        assert_eq!(rows, ours, "docs/manual.md's table of exit codes is EXIT_CODES");
        let mut cli = Cli::command();
        for sub in cli.get_subcommands_mut().filter(|s| s.get_name() != "help") {
            assert!(EXIT_CODES.iter().any(|(c, _)| *c == sub.get_name()), "{} has exit codes", sub.get_name());
            assert!(sub.render_long_help().to_string().contains("Exit status:\n  0  "), "{} --help", sub.get_name());
        }
    }

    #[test]
    fn the_manual_names_what_help_marks_experimental() {
        let marked = |help: Option<&clap::builder::StyledStr>| help.is_some_and(|h| h.to_string().starts_with("[experimental] "));
        let cli = Cli::command();
        let mut ours = Vec::new();
        for sub in cli.get_subcommands() {
            if marked(sub.get_about()) {
                ours.push(format!("- tanny {}", sub.get_name()));
            }
            for arg in sub.get_arguments().filter(|a| marked(a.get_help())) {
                ours.push(format!("- tanny {} --{}", sub.get_name(), arg.get_long().expect("a flag")));
            }
        }
        let listed: Vec<String> = section(&manual(), "## Stability").into_iter().filter(|l| l.starts_with("- tanny ")).collect();
        assert_eq!(listed, ours, "docs/manual.md's Stability lists what --help marks [experimental]");
    }
}
