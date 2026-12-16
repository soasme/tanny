use std::io::{Read, Write};
use std::path::Path;
use std::process::{Command, Stdio};

use serde_json::{Value, json};

const SHAPES: &str = r#"
from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Invariant, State, prime, spec


@spec(small=Invariant(lambda s: s.n <= 3))
@dataclass
class Counter:
    n: State[int] = 0

    def inc(self) -> Annotated[None, Action(lambda s: s.n < 3 and prime(s.n) == s.n + 1)]:
        self.n += 1
"#;

const COUNTER: &str = "from temporal_typing import Model\nfrom shapes import Counter\n\nmodel = Model(Counter)\n";

/// What the server writes for `messages`, each framed as LSP frames it, and its exit code.
fn run_lsp(cwd: &Path, messages: &[Value]) -> (Vec<Value>, Option<i32>) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_tanny"))
        .arg("lsp")
        .current_dir(cwd)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    {
        let mut stdin = child.stdin.take().unwrap();
        for msg in messages {
            let body = msg.to_string();
            write!(stdin, "Content-Length: {}\r\n\r\n{body}", body.len()).unwrap();
        }
    }
    let mut out = String::new();
    child.stdout.take().unwrap().read_to_string(&mut out).unwrap();
    let status = child.wait().unwrap();
    let mut replies = Vec::new();
    let mut rest = out.as_str();
    while let Some((header, after)) = rest.split_once("\r\n\r\n") {
        let length: usize = header.strip_prefix("Content-Length: ").unwrap().parse().unwrap();
        replies.push(serde_json::from_str(&after[..length]).unwrap());
        rest = &after[length..];
    }
    assert!(rest.is_empty(), "unframed output: {rest:?}");
    (replies, status.code())
}

fn notify(method: &str, params: Value) -> Value {
    json!({ "jsonrpc": "2.0", "method": method, "params": params })
}

fn did_open(uri: &str, text: &str) -> Value {
    notify("textDocument/didOpen", json!({ "textDocument": { "uri": uri, "languageId": "python", "version": 1, "text": text } }))
}

fn diagnostics(reply: &Value) -> &Vec<Value> {
    assert_eq!(reply["method"], "textDocument/publishDiagnostics");
    reply["params"]["diagnostics"].as_array().unwrap()
}

#[test]
fn lsp_publishes_the_diagnostics_of_the_text_being_edited() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("pyproject.toml"), "[tool.tanny]\nroot = [\"src\"]\n").unwrap();
    std::fs::create_dir(dir.path().join("src")).unwrap();
    std::fs::write(dir.path().join("src/shapes.py"), SHAPES).unwrap();
    std::fs::create_dir(dir.path().join("specs")).unwrap();
    let file = dir.path().join("specs/counter.py");
    std::fs::write(&file, COUNTER).unwrap();
    let uri = format!("file://{}", file.display().to_string().replace(' ', "%20"));
    // an emoji is two UTF-16 code units, one character to the front-end
    let edited = "from temporal_typing import Model\nfrom shapes import Counter\n\nx = '😀'; model = Model(Counter, nope=1)\n";

    // started elsewhere: the [tool.tanny] read is the file's
    let elsewhere = tempfile::tempdir().unwrap();
    let (replies, code) = run_lsp(
        elsewhere.path(),
        &[
            json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": { "processId": null, "rootUri": null, "capabilities": {} } }),
            notify("initialized", json!({})),
            did_open(&uri, COUNTER),
            notify(
                "textDocument/didChange",
                json!({ "textDocument": { "uri": uri, "version": 2 }, "contentChanges": [{ "text": edited }] }),
            ),
            notify("textDocument/didSave", json!({ "textDocument": { "uri": uri } })),
            notify("textDocument/didClose", json!({ "textDocument": { "uri": uri } })),
            json!({ "jsonrpc": "2.0", "id": 2, "method": "textDocument/hover", "params": {} }),
            json!({ "jsonrpc": "2.0", "id": 3, "method": "shutdown" }),
            notify("exit", Value::Null),
        ],
    );
    assert_eq!(code, Some(0));
    assert_eq!(replies.len(), 7, "{replies:#?}");
    assert_eq!(replies[0]["id"], 1);
    assert_eq!(replies[0]["result"]["capabilities"]["textDocumentSync"]["change"], 1);
    // root of [tool.tanny] finds shapes: nothing to say
    assert_eq!(diagnostics(&replies[1]), &Vec::<Value>::new());
    // the editor's text, not the file's
    let expected = vec![json!({
        "range": { "start": { "line": 3, "character": 33 }, "end": { "line": 3, "character": 40 } },
        "severity": 1,
        "code": "bad-model",
        "source": "tanny",
        "message": "Model has no field nope",
    })];
    assert_eq!(diagnostics(&replies[2]), &expected);
    assert_eq!(diagnostics(&replies[3]), &expected, "on save");
    assert_eq!(diagnostics(&replies[4]), &Vec::<Value>::new(), "on close");
    assert_eq!(replies[5]["error"]["code"], -32601);
    assert_eq!(replies[6], json!({ "jsonrpc": "2.0", "id": 3, "result": null }));
}

#[test]
fn lsp_without_root_cannot_find_the_import_and_names_a_wrong_config() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("counter.py");
    std::fs::write(&file, COUNTER).unwrap();
    std::fs::create_dir(dir.path().join("wrong")).unwrap();
    std::fs::write(dir.path().join("wrong/pyproject.toml"), "[tool.tanny]\nnope = 1\n").unwrap();
    let wrong = dir.path().join("wrong/counter.py");
    let (replies, code) = run_lsp(
        dir.path(),
        &[
            did_open(&format!("file://{}", file.display()), COUNTER),
            did_open(&format!("file://{}", wrong.display()), COUNTER),
            notify("exit", Value::Null),
        ],
    );
    assert_eq!(code, Some(1), "exit before shutdown");
    let codes: Vec<&Value> = diagnostics(&replies[0]).iter().map(|d| &d["code"]).collect();
    assert_eq!(codes, [&json!("unresolved-import")]);
    let message = diagnostics(&replies[1])[0]["message"].as_str().unwrap();
    assert!(message.contains("pyproject.toml") && message.contains("nope"), "{message}");
}
