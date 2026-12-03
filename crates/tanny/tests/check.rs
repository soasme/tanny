use std::process::Command;

const SPEC: &str = r#"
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

#[test]
fn a_violation_is_a_fail_with_its_trace_in_python_terms() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("counter.py");
    std::fs::write(&path, SPEC).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_tanny")).arg("check").arg(&path).output().unwrap();
    let text = String::from_utf8(out.stdout).unwrap();
    assert_eq!(out.status.code(), Some(1), "{text}");
    assert!(text.contains("::model  invariant small"), "{text}");
    assert!(text.contains("4. inc(): n=3"), "{text}");
}

#[test]
fn a_construct_outside_python_a_checker_accepts_is_an_error() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("counter.py");
    std::fs::write(&path, SPEC.replace("self.n += 1", "self.n = self.n / 1")).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_tanny")).args(["check", "--json"]).arg(&path).output().unwrap();
    let json: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert_eq!(json["schema_version"], 1);
    assert_eq!(json["verdicts"][0]["kind"], "unsupported");
}

#[test]
fn translate_json_emits_versioned_schema() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("counter.py");
    std::fs::write(&path, SPEC).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_tanny")).args(["translate", "--json"]).arg(&path).output().unwrap();
    let json: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(json["schema_version"], 1);
    assert!(json["prelude"].is_string());
    assert_eq!(json["models"][0]["model"], "model");
    assert!(json["models"][0]["error"].is_null());
    assert!(json["models"][0]["modules"].is_array());
    assert!(json["models"][0]["cfg"].is_string());
    assert_eq!(json["unread"], serde_json::json!([]));
}

#[test]
fn published_json_schemas_are_valid_json() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for name in ["check.v1.json", "translate.v1.json"] {
        let raw = std::fs::read_to_string(root.join("docs/schemas").join(name)).unwrap();
        let schema: serde_json::Value = serde_json::from_str(&raw).unwrap();
        assert_eq!(schema["properties"]["schema_version"]["const"], 1, "{name}");
    }
}

#[test]
fn a_file_only_the_compiler_rejects_is_an_error() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("counter.py");
    let twice = "class Counter:\n    def twice(self, a: int, a: int) -> None: ...";
    std::fs::write(&path, SPEC.replace("class Counter:", twice)).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_tanny")).arg("check").arg(&path).output().unwrap();
    let text = String::from_utf8(out.stdout).unwrap();
    assert_eq!(out.status.code(), Some(2), "{text}");
    assert!(text.contains("counter.py:11:29: syntax-error"), "{text}");
}

const DOOR: &str = r#"
from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Init, Model, Requires, State, prime, spec


@spec(init=Init(lambda s: not s.open and not s.locked))
@dataclass
class Door:
    open: State[bool]
    locked: State[bool]

    def open_it(self) -> Annotated[None, Requires(lambda s: not s.locked), Action(lambda s: prime(s.open))]:
        self.open = True

    def unlock(self) -> Annotated[None, Requires(lambda s: s.locked), Action(lambda s: not prime(s.locked))]:
        self.locked = False


door_model = Model(Door)
"#;

#[test]
fn a_boolean_an_init_negates_has_its_initial_state() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("door.py");
    std::fs::write(&path, DOOR).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_tanny")).arg("check").arg(&path).output().unwrap();
    let text = String::from_utf8(out.stdout).unwrap();
    assert_eq!(out.status.code(), Some(0), "{text}");
    assert!(text.contains("::door_model  2 states"), "{text}");
}

#[test]
fn an_action_no_state_reached_enables_is_a_warning_of_its_pass() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("door.py");
    std::fs::write(&path, DOOR).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_tanny")).arg("check").arg(&path).output().unwrap();
    let text = String::from_utf8(out.stdout).unwrap();
    assert_eq!(out.status.code(), Some(0), "{text}");
    assert!(text.contains("::door_model  2 states; never taken: unlock (warns never-taken)"), "{text}");
}
