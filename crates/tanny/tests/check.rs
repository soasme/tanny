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

const KINDS: &str = r#"
from dataclasses import dataclass, field
from typing import Annotated, Optional

from temporal_typing import Action, Invariant, Model, ModelValue, State, spec


class Proc(ModelValue):
    """A process."""


@spec(small=Invariant(lambda s: s.n < 2))
@dataclass
class Kinds:
    n: State[int] = 0
    on: State[bool] = False
    name: State[str] = ""
    last: State[Optional[int]] = None
    path: State[tuple[int, ...]] = ()
    log: State[list[str]] = field(default_factory=list)
    seen: State[frozenset[Proc]] = frozenset()
    count: State[dict[Proc, int]] = field(default_factory=dict)
    empty: State[dict[int, int]] = field(default_factory=dict)

    def step(self, p: Proc, k: int) -> Annotated[None, Action()]:
        self.n += k
        self.on = not self.on
        self.name = self.name + "a"
        self.last = k
        self.path = self.path + (k,)
        self.log.append("x")
        self.seen = self.seen | {p}
        self.count[p] = self.count.get(p, 0) + k


model = Model(Kinds, domains={Proc: [Proc("p1")], int: range(1, 2)}, check_deadlock=False)
"#;

#[test]
fn a_python_counterexample_s_steps_are_ir_values_of_its_trace() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("kinds.py");
    std::fs::write(&path, KINDS).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_tanny")).args(["check", "--json"]).arg(&path).output().unwrap();
    assert_eq!(out.status.code(), Some(1));
    let json: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let v = &json["verdicts"][0];
    let trace = v["trace"].as_array().unwrap();
    assert_eq!(
        trace[2],
        "3. step(p=Proc('p1'), k=1): n=2, on=False, name='aa', last=1, path=(1, 1), log=['x', 'x'], seen=frozenset({Proc('p1')}), count={Proc('p1'): 2}, empty={}"
    );
    let steps = v["steps"].as_array().unwrap();
    assert_eq!(steps.len(), trace.len());
    let p1 = serde_json::json!({"model": ["Proc", "p1"]});
    assert_eq!(steps[0]["action"], serde_json::Value::Null);
    assert_eq!(steps[0]["state"]["last"], serde_json::Value::Null);
    assert_eq!(steps[2]["action"], "step");
    assert_eq!(steps[2]["args"], serde_json::json!({"p": p1, "k": 1}));
    assert_eq!(
        steps[2]["state"],
        serde_json::json!({
            "n": 2, "on": false, "name": "aa", "last": 1, "path": {"seq": [1, 1]}, "log": {"seq": ["x", "x"]},
            "seen": {"set": [p1]}, "count": {"map": [[p1, 2]]}, "empty": {"map": []}
        })
    );
}

const CLOCK: &str = r#"
from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Invariant, Model, State, spec


@spec(in_range=Invariant(lambda s: 1 <= s.hr <= 12))
@dataclass
class HourClock:
    hr: State[int] = 1

    def tick(self, k: int) -> Annotated[None, Action()]:
        if self.hr + k > 12:
            self.hr = self.hr + k - 12
        elif k > 5:
            raise ValueError("too far")
        else:
            for _ in range(k):
                self.hr += 1


short = Model(HourClock, domains={int: range(1, 3)}, check_deadlock=False)
full = Model(HourClock, domains={int: range(1, 7)}, check_deadlock=False)
"#;

#[test]
fn a_line_of_an_action_no_reachable_state_runs_is_a_warning_of_its_pass() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("clock.py");
    std::fs::write(&path, CLOCK).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_tanny")).args(["check", "--json", "clock.py"]).current_dir(dir.path()).output().unwrap();
    assert_eq!(out.status.code(), Some(0));
    let json: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let (short, full) = (&json["verdicts"][0], &json["verdicts"][1]);
    assert_eq!(short["detail"], "12 states; tick.k ∈ {1, 2}; never run: clock.py:17");
    assert_eq!(short["warnings"], serde_json::json!(["never-run"]));
    assert_eq!(short["checked"]["unreached"], serde_json::json!(["clock.py:17"]));
    // k = 6 from a state at most 6 raises: each line runs
    assert_eq!(full["detail"], "12 states; tick.k ∈ 1..6");
    assert_eq!(full["warnings"], serde_json::json!([]));
    assert!(full["checked"].get("unreached").is_none(), "{full}");
}

#[test]
fn a_translation_marks_no_line() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("clock.py");
    std::fs::write(&path, CLOCK).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_tanny")).args(["translate"]).arg(&path).arg("short").output().unwrap();
    let text = String::from_utf8(out.stdout).unwrap();
    assert_eq!(out.status.code(), Some(0), "{text}");
    assert!(!text.contains("tanny-run") && !text.contains("TLCGet"), "{text}");
}
