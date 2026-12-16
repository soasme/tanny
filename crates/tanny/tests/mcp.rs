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
    let failing = dir.path().join("failing.py");
    let passing = dir.path().join("passing.py");
    std::fs::write(&failing, FAILING_SPEC).unwrap();
    std::fs::write(&passing, PASSING_SPEC).unwrap();

    let responses = run_mcp(&[
        json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": { "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": { "name": "test", "version": "0.1" } }
        }),
        json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }),
        json!({ "jsonrpc": "2.0", "id": 2, "method": "ping" }),
        json!({ "jsonrpc": "2.0", "id": 3, "method": "tools/list" }),
        json!({
            "jsonrpc": "2.0",
            "id": 4,
            "method": "tools/call",
            "params": { "name": "check", "arguments": { "paths": [failing] } }
        }),
        json!({
            "jsonrpc": "2.0",
            "id": 5,
            "method": "tools/call",
            "params": { "name": "check", "arguments": { "paths": [passing] } }
        }),
        json!({
            "jsonrpc": "2.0",
            "id": 6,
            "method": "tools/call",
            "params": { "name": "translate", "arguments": { "path": passing, "model": "model" } }
        }),
        json!({
            "jsonrpc": "2.0",
            "id": 7,
            "method": "tools/call",
            "params": { "name": "mutate", "arguments": { "path": passing } }
        }),
    ]);

    // Notification produces no response: 7 requests -> 7 responses.
    assert_eq!(responses.len(), 7);

    assert_eq!(responses[0]["id"], 1);
    assert_eq!(responses[0]["result"]["protocolVersion"], "2025-06-18");
    assert_eq!(responses[0]["result"]["serverInfo"]["name"], "tanny");

    assert_eq!(responses[1]["id"], 2);
    assert_eq!(responses[1]["result"], json!({}));

    let tools = responses[2]["result"]["tools"].as_array().unwrap();
    let names: Vec<&str> = tools.iter().map(|t| t["name"].as_str().unwrap()).collect();
    assert_eq!(names, vec!["check", "translate", "mutate"]);

    // File check -> FAIL with counterexample
    let check_fail = &responses[3]["result"];
    assert_eq!(check_fail["isError"], false);
    assert_eq!(check_fail["structuredContent"]["schema_version"], 1);
    assert_eq!(check_fail["structuredContent"]["verdicts"][0]["verdict"], "FAIL");
    assert_eq!(check_fail["structuredContent"]["verdicts"][0]["kind"], "invariant");
    assert_eq!(check_fail["structuredContent"]["verdicts"][0]["name"], "small");
    let text = check_fail["content"][0]["text"].as_str().unwrap();
    assert!(text.contains("4. inc() at ") && text.contains("failing.py:") && text.contains(": n=3"), "{text}");
    assert!(check_fail["structuredContent"]["verdicts"][0]["at"].as_str().unwrap().contains("failing.py:"));

    // A passing model -> PASS
    let check_pass = &responses[4]["result"];
    assert_eq!(check_pass["isError"], false);
    assert_eq!(check_pass["structuredContent"]["verdicts"][0]["verdict"], "PASS");

    // Translate -> TLA+ modules and cfg
    let translated = &responses[5]["result"];
    assert_eq!(translated["isError"], false);
    assert_eq!(translated["structuredContent"]["schema_version"], 1);
    assert_eq!(translated["structuredContent"]["models"][0]["model"], "model");
    assert!(translated["structuredContent"]["models"][0]["error"].is_null());
    assert!(translated["structuredContent"]["models"][0]["cfg"].as_str().unwrap().contains("INVARIANT"));

    // Mutate -> each mutant of the passing model's body: one that raises
    // where it should not only takes inc less, and survives
    let mutated = &responses[6]["result"];
    assert_eq!(mutated["isError"], false);
    let model = &mutated["structuredContent"]["models"][0];
    assert_eq!((&model["verdict"], &model["killed"], &model["survived"]), (&json!("PASS"), &json!(8), &json!(2)));
    assert!(mutated["content"][0]["text"].as_str().unwrap().contains("::model  killed 8 of 10\n"));
}

#[test]
fn mcp_check_simulates() {
    let dir = tempfile::tempdir().unwrap();
    let passing = dir.path().join("passing.py");
    std::fs::write(&passing, PASSING_SPEC).unwrap();
    let responses = run_mcp(&[json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "tools/call",
        "params": { "name": "check", "arguments": { "paths": [passing], "simulate": 20, "depth": 5, "seed": 9 } }
    })]);
    let v = &responses[0]["result"]["structuredContent"]["verdicts"][0];
    assert_eq!(v["verdict"], "INCONCLUSIVE");
    assert_eq!(v["detail"], "no violation in 20 behaviors of 5 steps, seed 9");
}

#[test]
fn mcp_check_validates_a_trace() {
    let dir = tempfile::tempdir().unwrap();
    let passing = dir.path().join("passing.py");
    std::fs::write(&passing, PASSING_SPEC).unwrap();
    let trace = dir.path().join("trace.ndjson");
    std::fs::write(&trace, "{}\n{}\n").unwrap();
    let responses = run_mcp(&[json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "tools/call",
        "params": { "name": "check", "arguments": { "paths": [passing], "trace": trace } }
    })]);
    let v = &responses[0]["result"]["structuredContent"]["verdicts"][0];
    assert_eq!(v["verdict"], "PASS", "{v}");
    assert_eq!(v["detail"], "the trace's 2 states are a behavior of the model");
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
            "params": { "name": "check", "arguments": { "paths": ["a.py"], "source": "x = 1" } }
        }),
    ]);

    assert_eq!(responses[0]["error"]["code"], -32601);
    assert_eq!(responses[1]["error"]["code"], -32602);
    assert_eq!(responses[2]["result"]["isError"], true);
    assert_eq!(responses[3]["result"]["isError"], true);
}
