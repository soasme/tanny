//! `tanny lsp`: a Language Server Protocol (LSP 3.17) server over stdio.
//!
//! Publishes the front-end's diagnostics of each Python file the editor
//! opens, changes or saves: those `tanny check --json` reports, read by the
//! same reader, from the editor's text instead of the file's. No model is
//! checked.

use std::collections::BTreeMap;
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use serde_json::{Value, json};
use tanny_cli::Config;
use tanny_frontend::{Diagnostic, Severity};

/// Serve messages until stdin ends or `exit` comes.
pub fn serve() -> ExitCode {
    let mut input = io::stdin().lock();
    let mut out = io::stdout();
    // each open document's text, by URI
    let mut open: BTreeMap<String, String> = BTreeMap::new();
    let mut shutdown = false;
    while let Some(message) = read(&mut input) {
        let method = message.get("method").and_then(Value::as_str).unwrap_or_default();
        let params = message.get("params").cloned().unwrap_or(Value::Null);
        let uri = params["textDocument"]["uri"].as_str().unwrap_or_default().to_string();
        let mut replies = Vec::new();
        match method {
            "exit" => return if shutdown { ExitCode::SUCCESS } else { ExitCode::from(1) },
            "textDocument/didOpen" => {
                open.insert(uri.clone(), params["textDocument"]["text"].as_str().unwrap_or_default().to_string());
            }
            // full sync: the last change is the whole text
            "textDocument/didChange" => {
                if let Some(text) = params["contentChanges"].as_array().and_then(|c| c.last()).and_then(|c| c["text"].as_str()) {
                    open.insert(uri.clone(), text.to_string());
                }
            }
            "textDocument/didClose" => {
                open.remove(&uri);
                replies.push(publish(&uri, Vec::new()));
            }
            _ => {}
        }
        if method.starts_with("textDocument/did")
            && let Some(text) = open.get(&uri)
            && let Some(path) = python_path(&uri)
        {
            replies.push(publish(&uri, diagnostics(&path, text, &open)));
        }
        // a request carries an `id`; a notification gets no response
        if let Some(id) = message.get("id").cloned() {
            replies.push(match method {
                "initialize" => ok(
                    id,
                    json!({
                        "capabilities": { "textDocumentSync": { "openClose": true, "change": 1, "save": true } },
                        "serverInfo": { "name": "tanny", "version": env!("CARGO_PKG_VERSION") },
                    }),
                ),
                "shutdown" => {
                    shutdown = true;
                    ok(id, Value::Null)
                }
                _ => json!({ "jsonrpc": "2.0", "id": id, "error": { "code": -32601, "message": format!("method not found: {method}") } }),
            });
        }
        for reply in replies {
            let body = reply.to_string();
            if write!(out, "Content-Length: {}\r\n\r\n{body}", body.len()).is_err() || out.flush().is_err() {
                return ExitCode::from(2);
            }
        }
    }
    ExitCode::SUCCESS
}

/// The next message: `Content-Length` headers, a blank line, the JSON.
/// None when the input ends or cannot be read.
fn read(input: &mut impl BufRead) -> Option<Value> {
    let mut length = None;
    loop {
        let mut line = String::new();
        if input.read_line(&mut line).ok()? == 0 {
            return None;
        }
        let line = line.trim_end();
        if line.is_empty() {
            break;
        }
        if let Some((name, value)) = line.split_once(':')
            && name.eq_ignore_ascii_case("content-length")
        {
            length = value.trim().parse::<usize>().ok();
        }
    }
    let mut body = vec![0; length?];
    input.read_exact(&mut body).ok()?;
    Some(serde_json::from_slice(&body).unwrap_or(Value::Null))
}

fn ok(id: Value, result: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "result": result })
}

fn publish(uri: &str, diagnostics: Vec<Value>) -> Value {
    json!({ "jsonrpc": "2.0", "method": "textDocument/publishDiagnostics", "params": { "uri": uri, "diagnostics": diagnostics } })
}

/// The path of a `file:` URI of a Python file.
fn python_path(uri: &str) -> Option<PathBuf> {
    let path = PathBuf::from(percent_decode(uri.strip_prefix("file://")?)?);
    (path.extension()? == "py").then_some(path)
}

fn percent_decode(s: &str) -> Option<String> {
    let mut bytes = Vec::with_capacity(s.len());
    let mut rest = s.as_bytes();
    while let Some((&b, tail)) = rest.split_first() {
        if b == b'%' {
            let hex = std::str::from_utf8(tail.get(..2)?).ok()?;
            bytes.push(u8::from_str_radix(hex, 16).ok()?);
            rest = &tail[2..];
        } else {
            bytes.push(b);
            rest = tail;
        }
    }
    String::from_utf8(bytes).ok()
}

/// The front-end's diagnostics of the file at `path`, as `tanny check` run
/// in its directory reads it, but with each open document's text for its
/// file's; or what is wrong with the `[tool.tanny]` it would read.
fn diagnostics(path: &Path, text: &str, open: &BTreeMap<String, String>) -> Vec<Value> {
    let config = match Config::nearest(path.parent().unwrap_or(path)) {
        Ok(config) => config,
        Err(e) => {
            return vec![
                json!({ "range": { "start": { "line": 0, "character": 0 }, "end": { "line": 0, "character": 0 } }, "severity": 1, "source": "tanny", "message": e }),
            ];
        }
    };
    let sources: Vec<(PathBuf, String)> = open.iter().filter_map(|(uri, text)| Some((python_path(uri)?, text.clone()))).collect();
    let program = tanny_frontend::load_with(&[path.to_path_buf()], &config.root, &sources);
    program.diagnostics.iter().filter(|d| d.loc.path == path).map(|d| lsp_diagnostic(d, text)).collect()
}

/// A diagnostic, from where it is to the end of its line; LSP counts a
/// line's characters in UTF-16, the front-end in code points.
fn lsp_diagnostic(d: &Diagnostic, text: &str) -> Value {
    let line = d.loc.line.saturating_sub(1);
    let chars = text.lines().nth(line).unwrap_or_default().chars();
    let start: usize = chars.clone().take(d.loc.column.saturating_sub(1)).map(char::len_utf16).sum();
    let end: usize = chars.map(char::len_utf16).sum::<usize>().max(start);
    json!({
        "range": { "start": { "line": line, "character": start }, "end": { "line": line, "character": end } },
        "severity": if d.severity == Severity::Error { 1 } else { 2 },
        "code": d.code,
        "source": "tanny",
        "message": d.message,
    })
}
