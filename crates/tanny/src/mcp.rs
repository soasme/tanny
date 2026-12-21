//! `tanny mcp`: a Model Context Protocol (MCP) server over stdio.
//!
//! Speaks newline-delimited JSON-RPC 2.0 on standard input and output,
//! exposing `check`, `translate` and `mutate` with the same reports as `--json`.

use std::io::{self, BufRead, Write};
use std::path::PathBuf;
use std::process::ExitCode;

use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use tanny_cli::Config;

use crate::check::{Search, check_report, translate_report};
use crate::mutate::mutate_report;

/// The MCP revision that defines `structuredContent`; the only one served.
const PROTOCOL_VERSION: &str = "2025-06-18";

/// Serve requests until stdin ends, each tool's `root` and `workers`
/// defaulting to `config`'s.
pub fn serve(config: &Config) -> ExitCode {
    let mut stdout = io::stdout();
    for line in io::stdin().lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let Some(response) = handle(&line, config) else { continue };
        if writeln!(stdout, "{response}").is_err() || stdout.flush().is_err() {
            return ExitCode::from(2);
        }
    }
    ExitCode::SUCCESS
}

fn handle(line: &str, config: &Config) -> Option<Value> {
    let req: Value = match serde_json::from_str(line) {
        Ok(v) => v,
        Err(e) => return Some(rpc_error(Value::Null, -32700, format!("parse error: {e}"))),
    };
    // A notification carries no `id` and gets no response.
    let id = req.get("id").cloned()?;
    let Some(method) = req.get("method").and_then(Value::as_str) else {
        return Some(rpc_error(id, -32600, "missing method".into()));
    };
    let params = req.get("params").cloned().unwrap_or(Value::Null);
    Some(match method {
        "initialize" => rpc_ok(
            id,
            json!({
                "protocolVersion": PROTOCOL_VERSION,
                "capabilities": { "tools": {} },
                "serverInfo": { "name": "tanny", "version": env!("CARGO_PKG_VERSION") },
            }),
        ),
        "ping" => rpc_ok(id, json!({})),
        "tools/list" => rpc_ok(id, json!({ "tools": tools() })),
        "tools/call" => call(id, params, config),
        _ => rpc_error(id, -32601, format!("method not found: {method}")),
    })
}

fn rpc_ok(id: Value, result: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "result": result })
}

fn rpc_error(id: Value, code: i32, message: String) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

fn tools() -> Value {
    let roots = json!({
        "type": "array",
        "items": { "type": "string" },
        "description": "Directories searched for absolute imports before each file's own package root; root of [tool.tanny] in pyproject.toml when omitted."
    });
    json!([
        {
            "name": "check",
            "description": "Model-check the Temporal Typing models in Python files or directories: a PASS, FAIL or ERROR verdict per model, with a Python counterexample on FAIL. With simulate, check random behaviors instead of every state: a violation is a FAIL, none found INCONCLUSIVE. With trace, check that a trace of the implementation is a behavior of each model instead: PASS, or a FAIL that names the trace's first state no step reaches.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "paths": { "type": "array", "items": { "type": "string" }, "minItems": 1, "description": "Python files or directories to check." },
                    "root": roots,
                    "models": { "type": "array", "items": { "type": "string" }, "description": "Check only the models with these variable names." },
                    "workers": { "type": "integer", "minimum": 1, "description": "Worker processes expanding states per check; workers of [tool.tanny] in pyproject.toml, else 1, when omitted." },
                    "simulate": { "type": "integer", "minimum": 1, "description": "Check this many random behaviors instead of every state, for a model too large to check whole." },
                    "depth": { "type": "integer", "minimum": 1, "default": 100, "description": "With simulate, the steps in each behavior." },
                    "seed": { "type": "integer", "description": "With simulate, the seed the behaviors are chosen by; the verdict names the one used." },
                    "trace": { "type": "string", "description": "A trace of the implementation: ndJSON, a state a line, each an object of some of the variables' values in Temporal IR, as a FAIL's steps give them. Not with simulate." }
                },
                "required": ["paths"],
                "additionalProperties": false
            }
        },
        {
            "name": "translate",
            "description": "Print the TLA+ modules and Main.cfg that the Temporal Typing models in a Python file are checked as.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "Python file defining the models." },
                    "root": roots,
                    "model": { "type": "string", "description": "Translate only this model; every model when omitted." }
                },
                "required": ["path"],
                "additionalProperties": false
            }
        },
        {
            "name": "mutate",
            "description": "Plant small bugs in the action bodies of each Temporal Typing model that passes, check each, and name each one the specification still passes: a behaviour change no clause notices.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "Python file or directory to mutate." },
                    "root": roots,
                    "model": { "type": "string", "description": "Mutate only this model; every model when omitted." },
                    "max": { "type": "integer", "minimum": 1, "description": "Check at most this many mutants of each model, spread evenly over them." }
                },
                "required": ["path"],
                "additionalProperties": false
            }
        }
    ])
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CheckInput {
    paths: Vec<PathBuf>,
    root: Option<Vec<PathBuf>>,
    #[serde(default)]
    models: Vec<String>,
    workers: Option<u32>,
    simulate: Option<u64>,
    #[serde(default = "hundred")]
    depth: u64,
    seed: Option<i64>,
    trace: Option<PathBuf>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TranslateInput {
    path: PathBuf,
    root: Option<Vec<PathBuf>>,
    model: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MutateInput {
    path: PathBuf,
    root: Option<Vec<PathBuf>>,
    model: Option<String>,
    max: Option<usize>,
}

fn hundred() -> u64 {
    100
}

fn call(id: Value, params: Value, config: &Config) -> Value {
    let root = |r: Option<Vec<PathBuf>>| r.unwrap_or_else(|| config.root.clone());
    let name = params.get("name").and_then(Value::as_str).unwrap_or_default();
    let args = params.get("arguments").cloned().unwrap_or_else(|| json!({}));
    let result = match name {
        "check" => run(args, |i: CheckInput| {
            // a trace is the behaviors to search: none simulated
            let simulate = i.simulate.filter(|_| i.trace.is_none());
            let search = Search::simulating(i.workers.or(config.workers).unwrap_or(1).max(1), simulate, i.depth, i.seed)
                .validating(i.trace)
                .strictly(config.strict);
            let report = check_report(&i.paths, &root(i.root), &i.models, &search, |_| {});
            let mut lines: Vec<String> = report.verdicts.iter().map(|v| v.line()).collect();
            lines.extend(report.unread.iter().cloned());
            (lines.join("\n"), serde_json::to_value(&report))
        }),
        "translate" => run(args, |i: TranslateInput| {
            let report = translate_report(&i.path, &root(i.root), i.model.as_deref());
            let text = serde_json::to_string_pretty(&report).unwrap_or_default();
            (text, serde_json::to_value(&report))
        }),
        "mutate" => run(args, |i: MutateInput| {
            let jobs = std::thread::available_parallelism().map_or(1, |n| n.get());
            let report = mutate_report(&i.path, &root(i.root), i.model.as_deref(), i.max, jobs);
            (crate::mutate::text(&report), serde_json::to_value(&report))
        }),
        _ => return rpc_error(id, -32602, format!("unknown tool: {name}")),
    };
    rpc_ok(id, result)
}

/// A tool's result: its text, and the same report as `--json` as `structuredContent`;
/// arguments that do not fit the tool's schema are an error the agent can read and fix.
fn run<I: DeserializeOwned>(args: Value, f: impl FnOnce(I) -> (String, serde_json::Result<Value>)) -> Value {
    match serde_json::from_value(args) {
        Ok(input) => {
            let (text, report) = f(input);
            json!({ "content": [{ "type": "text", "text": text }], "structuredContent": report.expect("json"), "isError": false })
        }
        Err(e) => json!({ "content": [{ "type": "text", "text": format!("invalid arguments: {e}") }], "isError": true }),
    }
}
