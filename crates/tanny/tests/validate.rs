//! `tanny check --trace FILE`: whether a trace of the implementation is a
//! behavior of the model.

use std::process::Command;

use serde_json::Value;

/// A claim table: each value kind, a model value inside a dict, an argument
/// with a domain, and a value that recurs, as the trace returns to it.
const CLAIMS: &str = r#"
from dataclasses import dataclass, field
from typing import Annotated

from temporal_typing import Action, Invariant, Model, ModelValue, State, spec


class Proc(ModelValue):
    pass


@spec(few=Invariant(lambda s: s.n < 9))
@dataclass
class Claims:
    n: State[int] = 0
    seen: State[frozenset[int]] = frozenset()
    log: State[list[int]] = field(default_factory=list)
    owner: State[dict[int, Proc]] = field(default_factory=dict)
    last: State[int | None] = None
    name: State[str] = "None"

    def claim(self, k: int) -> Annotated[None, Action()]:
        self.n += 1
        self.seen = self.seen | {k}
        self.log = self.log + [k]
        self.owner = {**self.owner, k: Proc("p1")}
        self.last = k

    def clear(self) -> Annotated[None, Action()]:
        self.n = 0
        self.seen = frozenset()
        self.log = []
        self.owner = {}
        self.last = None


model = Model(Claims, domains={int: range(1, 3)}, check_deadlock=False, state_constraint=lambda s: s.n <= 2)
"#;

/// `tanny check --json --trace trace spec.py` of `source` and the trace's
/// `lines`: the exit code and the verdict.
fn validate(source: &str, lines: &[&str]) -> (i32, Value) {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("spec.py"), source).unwrap();
    std::fs::write(dir.path().join("trace.ndjson"), lines.join("\n") + "\n").unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_tanny"))
        .args(["check", "--json", "--trace", "trace.ndjson", "spec.py"])
        .current_dir(dir.path())
        .output()
        .unwrap();
    let report: Value = serde_json::from_slice(&out.stdout).unwrap();
    (out.status.code().unwrap(), report["verdicts"][0].clone())
}

const INIT: &str = r#"{"n": 0, "seen": {"set": []}, "log": {"seq": []}, "owner": {"map": []}, "last": null, "name": "None"}"#;

#[test]
fn a_trace_of_some_variables_returning_to_a_state_is_a_behavior() {
    let (code, v) = validate(
        CLAIMS,
        &[
            INIT,
            r#"{"n": 1, "seen": {"set": [2]}, "log": {"seq": [2]}, "owner": {"map": [[2, {"model": ["Proc", "p1"]}]]}, "last": 2}"#,
            r#"{"n": 2, "owner": {"map": [[1, {"model": ["Proc", "p1"]}], [2, {"model": ["Proc", "p1"]}]]}}"#,
            // past the model's bound, which a trace is not held to
            r#"{"n": 3}"#,
            r#"{}"#,
            INIT,
        ],
    );
    assert_eq!((code, v["verdict"].as_str()), (0, Some("PASS")), "{v}");
    assert_eq!(v["detail"], "the trace's 6 states are a behavior of the model");
    assert!(v.get("temporal_trace").is_none(), "{v}");
}

#[test]
fn a_state_no_step_reaches_fails_with_the_behavior_up_to_it() {
    let (code, v) = validate(CLAIMS, &[INIT, r#"{"n": 1, "seen": {"set": [2]}}"#, r#"{"n": 2, "seen": {"set": [2, 3]}}"#]);
    assert_eq!((code, v["verdict"].as_str(), v["kind"].as_str()), (1, Some("FAIL"), Some("trace")), "{v}");
    assert_eq!(
        v["detail"],
        "no step of the model from the trace's first 2 states reaches its state 3, n=2, seen=frozenset({2, 3}); \
         its steps take claim.k ∈ {1, 2}"
    );
    assert_eq!(v["temporal_trace"], 0, "{v}");
    let steps = v["steps"].as_array().unwrap();
    assert_eq!(steps.len(), 2);
    assert_eq!((steps[1]["action"].as_str(), &steps[1]["args"]["k"]), (Some("claim"), &Value::from(2)));
}

#[test]
fn a_first_state_no_initial_state_is_fails() {
    let (code, v) = validate(CLAIMS, &[r#"{"n": 1}"#]);
    assert_eq!((code, v["kind"].as_str()), (1, Some("trace")), "{v}");
    assert_eq!(v["detail"], "no initial state is the trace's state 1, n=1");
}

#[test]
fn a_trace_that_is_no_trace_is_an_error() {
    for (lines, detail) in [
        (&[][..], "the trace has no states"),
        (&[r#"{"m": 1}"#][..], "line 1: the model has no variable m, but n, seen, log, owner, last, name"),
        (&[INIT, r#"[1]"#][..], "line 2: a state is an object of the variables' values"),
        (&[r#"{"seen": [1]}"#][..], "line 1: seen: [1] is no Temporal IR value"),
        // of another type: "None" is not None, though ITF writes both "None"
        (&[r#"{"last": "None"}"#][..], r#"line 1: last: "None" is no value of last's type"#),
        (&[r#"{"name": null}"#][..], "line 1: name: null is no value of name's type"),
        (&[r#"{"seen": {"seq": [1]}}"#][..], r#"line 1: seen: {"seq":[1]} is no value of seen's type"#),
        (
            &[r#"{"owner": {"map": [[1, {"model": ["Lock", "p1"]}]]}}"#][..],
            r#"line 1: owner: {"map":[[1,{"model":["Lock","p1"]}]]} is no value of owner's type"#,
        ),
        (&[r#"{"last": {"variant": ["Some", [1]]}}"#][..], r#"line 1: last: {"variant":["Some",[1]]} is no value of last's type"#),
        (&["{"][..], "line 1: EOF while parsing an object at line 1 column 1"),
        (&[r##"{"#temporal_trace": 1, "n": 0}"##][..], "the trace is of version 1, and Tanny reads version 0"),
    ] {
        let (code, v) = validate(CLAIMS, lines);
        assert_eq!((code, v["kind"].as_str()), (2, Some("bad-trace")), "{v}");
        assert_eq!(v["detail"].as_str().unwrap(), format!("trace.ndjson: {detail}"));
    }
}

#[test]
fn a_trace_names_its_version_in_its_first_state() {
    let first = INIT.replacen('{', r##"{"#temporal_trace": 0, "##, 1);
    let (code, v) = validate(CLAIMS, &[&first, r##"{"#temporal_trace": 0, "n": 1}"##]);
    assert_eq!((code, v["verdict"].as_str()), (0, Some("PASS")), "{v}");
}

#[test]
fn a_json_array_is_a_trace_and_quint_fields_are_no_variables() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("spec.py"), CLAIMS).unwrap();
    let trace = format!(r##"[{INIT}, {{"#meta": {{}}, "mbt::actionTaken": "claim", "n": 1}}]"##);
    std::fs::write(dir.path().join("trace.json"), trace).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_tanny"))
        .args(["check", "--trace", "trace.json", "spec.py"])
        .current_dir(dir.path())
        .output()
        .unwrap();
    assert_eq!(String::from_utf8_lossy(&out.stdout), "PASS spec.py::model  the trace's 2 states are a behavior of the model\n");
}

#[test]
fn a_trace_is_not_simulated() {
    let out =
        Command::new(env!("CARGO_BIN_EXE_tanny")).args(["check", "--trace", "t.ndjson", "--simulate", "5", "spec.py"]).output().unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("cannot be used with"));
}

/// Each FAIL of tests/ir whose trace is a behavior: its states, as the
/// trace of an implementation, are one.
#[test]
fn the_trace_of_each_fail_of_the_ir_documents_is_a_behavior() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/ir");
    let tmp = tempfile::tempdir().unwrap();
    let mut validated = 0;
    for entry in std::fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        let out = Command::new(env!("CARGO_BIN_EXE_tanny")).args(["check", "--json"]).arg(&path).output().unwrap();
        let report: Value = serde_json::from_slice(&out.stdout).unwrap();
        for v in report["verdicts"].as_array().unwrap() {
            let behavior = ["invariant", "deadlock", "property", "action-invariant", "refinement"];
            let Some(steps) = v["steps"].as_array().filter(|_| behavior.contains(&v["kind"].as_str().unwrap_or(""))) else { continue };
            let trace = tmp.path().join("trace.ndjson");
            std::fs::write(&trace, steps.iter().map(|s| s["state"].to_string() + "\n").collect::<String>()).unwrap();
            let model = v["model"].as_str().unwrap();
            let out = Command::new(env!("CARGO_BIN_EXE_tanny"))
                .args(["check", "--json", "-m", model, "--trace"])
                .arg(&trace)
                .arg(&path)
                .output()
                .unwrap();
            let again: Value = serde_json::from_slice(&out.stdout).unwrap();
            let found = &again["verdicts"][0];
            assert_eq!(found["verdict"], "PASS", "{}::{model}: {found}", path.display());
            validated += 1;
        }
    }
    assert!(validated >= 4, "{validated}");
}
