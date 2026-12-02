//! `tanny mcp`: a Model Context Protocol (MCP) server over stdio.
//!
//! Speaks newline-delimited JSON-RPC 2.0 on standard input and output,
//! exposing `check` and `translate` with the same reports as `--json`.

use std::io::{self, BufRead, Write};
use std::path::{Component, Path, PathBuf};
use std::process::ExitCode;

use serde::Deserialize;
use serde_json::{Value, json};

use crate::check::{CheckReport, TranslateReport, check_report, translate_report};

const PROTOCOL_VERSION: &str = "2025-03-26";

pub fn serve() -> ExitCode {
    let stdin = io::stdin();
    let mut stdout = io::stdout();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let Some(response) = handle(line) else { continue };
        let payload = serde_json::to_string(&response).expect("json");
        if writeln!(stdout, "{payload}").is_err() || stdout.flush().is_err() {
            return ExitCode::from(1);
        }
    }
    ExitCode::SUCCESS
}

fn handle(line: &str) -> Option<Value> {
    let req: Value = match serde_json::from_str(line) {
        Ok(v) => v,
        Err(e) => return Some(rpc_error(Value::Null, -32700, format!("parse error: {e}"))),
    };
    let id = req.get("id").cloned();
    let Some(method) = req.get("method").and_then(Value::as_str) else {
        return id.map(|id| rpc_error(id, -32600, "missing method".into()));
    };
    // JSON-RPC notifications carry no `id` and expect no response.
    let id = id?;
    let params = req.get("params").cloned().unwrap_or(Value::Null);
    let response = match method {
        "initialize" => {
            let version = params.get("protocolVersion").and_then(Value::as_str).unwrap_or(PROTOCOL_VERSION);
            rpc_ok(
                id,
                json!({
                    "protocolVersion": version,
                    "capabilities": { "tools": {} },
                    "serverInfo": {
                        "name": "tanny",
                        "version": env!("CARGO_PKG_VERSION"),
                    }
                }),
            )
        }
        "ping" => rpc_ok(id, json!({})),
        "tools/list" => rpc_ok(id, json!({ "tools": tool_definitions() })),
        "tools/call" => handle_tool_call(id, params),
        _ => rpc_error(id, -32601, format!("method not found: {method}")),
    };
    Some(response)
}

fn rpc_ok(id: Value, result: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "result": result })
}

fn rpc_error(id: Value, code: i32, message: String) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

fn tool_ok(text: String, structured: Value) -> Value {
    json!({
        "content": [{ "type": "text", "text": text }],
        "structuredContent": structured,
        "isError": false,
    })
}

fn tool_err(message: impl Into<String>) -> Value {
    json!({
        "content": [{ "type": "text", "text": message.into() }],
        "isError": true,
    })
}

fn tool_definitions() -> Value {
    json!([
        {
            "name": "check",
            "description": "Model-check Python Temporal Typing specifications from files/directories or inline source, returning structured PASS/FAIL/ERROR verdicts and Python counterexample traces.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "paths": {
                        "type": "array",
                        "items": { "type": "string" },
                        "description": "Python files or directories to check. Provide either paths or source."
                    },
                    "source": {
                        "type": "string",
                        "description": "Inline Python source code to check without writing a file. Provide either source or paths."
                    },
                    "file": {
                        "type": "string",
                        "description": "Filename label for inline source (default: spec.py)."
                    },
                    "root": {
                        "type": "array",
                        "items": { "type": "string" },
                        "description": "Directories searched for absolute imports before each file's own package root."
                    },
                    "models": {
                        "type": "array",
                        "items": { "type": "string" },
                        "description": "Check only models matching these variable names."
                    },
                    "workers": {
                        "type": "integer",
                        "minimum": 1,
                        "default": 1,
                        "description": "Worker processes expanding states per check."
                    }
                },
                "additionalProperties": false
            }
        },
        {
            "name": "translate",
            "description": "Translate Temporal Typing models in a Python file or inline source into TLA+ modules and Main.cfg.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": {
                        "type": "string",
                        "description": "Python file defining the model. Provide either path or source."
                    },
                    "source": {
                        "type": "string",
                        "description": "Inline Python source code to translate. Provide either source or path."
                    },
                    "file": {
                        "type": "string",
                        "description": "Filename label for inline source (default: spec.py)."
                    },
                    "model": {
                        "type": "string",
                        "description": "Translate only this model name; omit to translate every model in the file."
                    },
                    "root": {
                        "type": "array",
                        "items": { "type": "string" },
                        "description": "Directories searched for absolute imports before the file's own package root."
                    }
                },
                "additionalProperties": false
            }
        }
    ])
}

#[derive(Deserialize)]
struct ToolCallParams {
    name: String,
    #[serde(default)]
    arguments: Value,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CheckInput {
    #[serde(default)]
    paths: Option<Vec<PathBuf>>,
    #[serde(default)]
    source: Option<String>,
    #[serde(default)]
    file: Option<String>,
    #[serde(default)]
    root: Vec<PathBuf>,
    #[serde(default)]
    models: Vec<String>,
    #[serde(default = "default_workers")]
    workers: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TranslateInput {
    #[serde(default)]
    path: Option<PathBuf>,
    #[serde(default)]
    source: Option<String>,
    #[serde(default)]
    file: Option<String>,
    #[serde(default)]
    model: Option<String>,
    #[serde(default)]
    root: Vec<PathBuf>,
}

fn default_workers() -> u32 {
    1
}

fn handle_tool_call(id: Value, params: Value) -> Value {
    let call: ToolCallParams = match serde_json::from_value(params) {
        Ok(c) => c,
        Err(e) => return rpc_error(id, -32602, format!("invalid tools/call params: {e}")),
    };
    let args = if call.arguments.is_null() { json!({}) } else { call.arguments };
    let result = match call.name.as_str() {
        "check" => match serde_json::from_value::<CheckInput>(args) {
            Ok(input) => run_check(input),
            Err(e) => tool_err(format!("invalid check arguments: {e}")),
        },
        "translate" => match serde_json::from_value::<TranslateInput>(args) {
            Ok(input) => run_translate(input),
            Err(e) => tool_err(format!("invalid translate arguments: {e}")),
        },
        other => return rpc_error(id, -32602, format!("unknown tool: {other}")),
    };
    rpc_ok(id, result)
}

fn run_check(input: CheckInput) -> Value {
    let workers = input.workers.max(1);
    let report = match (input.paths, input.source) {
        (Some(paths), None) if !paths.is_empty() => check_report(&paths, &input.root, &input.models, workers),
        (None, Some(source)) => {
            let (dir, path, label) = match write_temp_source(&source, input.file.as_deref()) {
                Ok(v) => v,
                Err(e) => return tool_err(e),
            };
            let mut r = check_report(&[path], &input.root, &input.models, workers);
            strip_temp_prefix_check(&mut r, dir.path(), &label);
            r
        }
        (Some(_), Some(_)) => return tool_err("provide either `paths` or `source`, not both"),
        _ => return tool_err("provide non-empty `paths` or `source`"),
    };
    let text = format_check_summary(&report);
    let structured = serde_json::to_value(&report).expect("json");
    tool_ok(text, structured)
}

fn run_translate(input: TranslateInput) -> Value {
    let report = match (input.path, input.source) {
        (Some(path), None) => translate_report(&path, &input.root, input.model.as_deref()),
        (None, Some(source)) => {
            let (dir, path, label) = match write_temp_source(&source, input.file.as_deref()) {
                Ok(v) => v,
                Err(e) => return tool_err(e),
            };
            let mut r = translate_report(&path, &input.root, input.model.as_deref());
            strip_temp_prefix_translate(&mut r, dir.path(), &label);
            r
        }
        (Some(_), Some(_)) => return tool_err("provide either `path` or `source`, not both"),
        _ => return tool_err("provide `path` or `source`"),
    };
    let text = format_translate_summary(&report);
    let structured = serde_json::to_value(&report).expect("json");
    tool_ok(text, structured)
}

fn write_temp_source(source: &str, file: Option<&str>) -> Result<(tempfile::TempDir, PathBuf, String), String> {
    let name = sanitize_file_name(file.unwrap_or("spec.py"))?;
    let dir = tempfile::tempdir().map_err(|e| format!("failed to create temp dir: {e}"))?;
    let path = dir.path().join(&name);
    std::fs::write(&path, source).map_err(|e| format!("failed to write temp source: {e}"))?;
    Ok((dir, path, name))
}

fn sanitize_file_name(raw: &str) -> Result<String, String> {
    let mut comps = Path::new(raw).components();
    match (comps.next(), comps.next()) {
        (Some(Component::Normal(name)), None) => {
            let s = name.to_string_lossy();
            if s.is_empty() { Err("invalid `file` name".into()) } else { Ok(s.into_owned()) }
        }
        _ => Err("`file` must be a single filename without directory components".into()),
    }
}

fn replace_prefix(text: &mut String, temp_path: &str, label: &str) {
    if text.contains(temp_path) {
        *text = text.replace(temp_path, label);
    }
}

fn strip_temp_prefix_check(report: &mut CheckReport, dir: &Path, label: &str) {
    let full = dir.join(label).display().to_string();
    for v in &mut report.verdicts {
        replace_prefix(&mut v.file, &full, label);
        replace_prefix(&mut v.detail, &full, label);
    }
    for d in &mut report.diagnostics {
        replace_prefix(d, &full, label);
    }
    for u in &mut report.unread {
        replace_prefix(u, &full, label);
    }
}

fn strip_temp_prefix_translate(report: &mut TranslateReport, dir: &Path, label: &str) {
    let full = dir.join(label).display().to_string();
    for m in &mut report.models {
        if let Some(err) = &mut m.error {
            replace_prefix(&mut err.detail, &full, label);
        }
    }
    for u in &mut report.unread {
        replace_prefix(u, &full, label);
    }
}

fn format_check_summary(report: &CheckReport) -> String {
    let mut lines: Vec<String> = report.verdicts.iter().map(|v| v.line()).collect();
    lines.extend(report.unread.iter().cloned());
    if lines.is_empty() { "no models found".into() } else { lines.join("\n") }
}

fn format_translate_summary(report: &TranslateReport) -> String {
    let mut parts = Vec::new();
    for m in &report.models {
        if let Some(err) = &m.error {
            parts.push(format!("ERROR {}: {} {}", m.model, err.code, err.detail));
            continue;
        }
        if let Some(modules) = &m.modules {
            for (name, text) in modules {
                parts.push(format!("\\* {name}.tla\n{text}"));
            }
        }
        if let Some(cfg) = &m.cfg {
            parts.push(format!("\\* Main.cfg\n{cfg}"));
        }
    }
    parts.extend(report.unread.iter().cloned());
    if parts.is_empty() { "no models found".into() } else { parts.join("\n\n") }
}
