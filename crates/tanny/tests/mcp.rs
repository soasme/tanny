use std::io::Write;
use std::process::{Command, Stdio};

use serde_json::{Value, json};

const FAILING_SPEC: &str = r#"
from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Invariant, Model, State, prime, spec


@spec(small=Invariant(lambda s: s.n <= 2))
@dataclass
class Counter:
    n: State[int] = 0

    def inc(self) -> Annotated[None, Action(lambda s: s.n < 3 and prime(s.n) == s.n + 1)]:
        if self.n >= 3:
            raise ValueError("done")
        self.n += 1


model = Model(Counter, check_deadlock=False)
"#;

const PASSING_SPEC: &str = r#"
from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Invariant, Model, State, prime, spec


@spec(small=Invariant(lambda s: s.n <= 3))
@dataclass
class Counter:
    n: State[int] = 0

    def inc(self) -> Annotated[None, Action(lambda s: s.n < 3 and prime(s.n) == s.n + 1)]:
        if self.n >= 3:
            raise ValueError("done")
        self.n += 1


model = Model(Counter, check_deadlock=False)
"#;

fn run_mcp(messages: &[Value]) -> Vec<Value> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_tanny"))
        .arg("mcp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    {
        let mut stdin = child.stdin.take().unwrap();
        for msg in messages {
            writeln!(stdin, "{}", serde_json::to_string(msg).unwrap()).unwrap();
        }
    }
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8(out.stdout).unwrap().lines().filter(|l| !l.trim().is_empty()).map(|l| serde_json::from_str(l).unwrap()).collect()
}

#[test]
fn mcp_initialize_list_and_call_tools() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("counter.py");
    std::fs::write(&path, FAILING_SPEC).unwrap();

    let responses = run_mcp(&[
        json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": { "protocolVersion": "2025-03-26", "capabilities": {}, "clientInfo": { "name": "test", "version": "0.1" } }
        }),
        json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }),
        json!({ "jsonrpc": "2.0", "id": 2, "method": "ping" }),
        json!({ "jsonrpc": "2.0", "id": 3, "method": "tools/list" }),
        json!({
            "jsonrpc": "2.0",
            "id": 4,
            "method": "tools/call",
            "params": { "name": "check", "arguments": { "paths": [path.to_str().unwrap()] } }
        }),
        json!({
            "jsonrpc": "2.0",
            "id": 5,
            "method": "tools/call",
            "params": { "name": "check", "arguments": { "source": PASSING_SPEC, "file": "ok.py" } }
        }),
        json!({
            "jsonrpc": "2.0",
            "id": 6,
            "method": "tools/call",
            "params": { "name": "translate", "arguments": { "source": PASSING_SPEC, "file": "ok.py", "model": "model" } }
        }),
    ]);

    // Notification produces no response: 6 requests -> 6 responses.
    assert_eq!(responses.len(), 6);

    assert_eq!(responses[0]["id"], 1);
    assert_eq!(responses[0]["result"]["protocolVersion"], "2025-03-26");
    assert_eq!(responses[0]["result"]["serverInfo"]["name"], "tanny");

    assert_eq!(responses[1]["id"], 2);
    assert_eq!(responses[1]["result"], json!({}));

    let tools = responses[2]["result"]["tools"].as_array().unwrap();
    let names: Vec<&str> = tools.iter().map(|t| t["name"].as_str().unwrap()).collect();
    assert_eq!(names, vec!["check", "translate"]);

    // File check -> FAIL with counterexample
    let check_fail = &responses[3]["result"];
    assert_eq!(check_fail["isError"], false);
    assert_eq!(check_fail["structuredContent"]["schema_version"], 1);
    assert_eq!(check_fail["structuredContent"]["verdicts"][0]["verdict"], "FAIL");
    assert_eq!(check_fail["structuredContent"]["verdicts"][0]["kind"], "invariant");
    assert_eq!(check_fail["structuredContent"]["verdicts"][0]["name"], "small");
    assert!(check_fail["content"][0]["text"].as_str().unwrap().contains("4. inc(): n=3"));

    // Inline source check -> PASS with clean filename label
    let check_pass = &responses[4]["result"];
    assert_eq!(check_pass["isError"], false);
    assert_eq!(check_pass["structuredContent"]["verdicts"][0]["file"], "ok.py");
    assert_eq!(check_pass["structuredContent"]["verdicts"][0]["verdict"], "PASS");

    // Inline source translate -> TLA+ modules and cfg
    let translated = &responses[5]["result"];
    assert_eq!(translated["isError"], false);
    assert_eq!(translated["structuredContent"]["schema_version"], 1);
    assert_eq!(translated["structuredContent"]["models"][0]["model"], "model");
    assert!(translated["structuredContent"]["models"][0]["error"].is_null());
    assert!(translated["structuredContent"]["models"][0]["cfg"].as_str().unwrap().contains("INVARIANT"));
}

#[test]
fn mcp_reports_invalid_requests_and_tool_arguments() {
    let responses = run_mcp(&[
        json!({ "jsonrpc": "2.0", "id": 1, "method": "unknown/method" }),
        json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/call",
            "params": { "name": "nope", "arguments": {} }
        }),
        json!({
            "jsonrpc": "2.0",
            "id": 3,
            "method": "tools/call",
            "params": { "name": "check", "arguments": {} }
        }),
        json!({
            "jsonrpc": "2.0",
            "id": 4,
            "method": "tools/call",
            "params": { "name": "check", "arguments": { "source": PASSING_SPEC, "file": "../escape.py" } }
        }),
    ]);

    assert_eq!(responses[0]["error"]["code"], -32601);
    assert_eq!(responses[1]["error"]["code"], -32602);
    assert_eq!(responses[2]["result"]["isError"], true);
    assert_eq!(responses[3]["result"]["isError"], true);
}
