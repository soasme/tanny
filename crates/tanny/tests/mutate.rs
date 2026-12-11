use std::path::Path;
use std::process::{Command, Output};

/// A counter whose invariant is weak: a step that changes nothing passes it.
const WEAK: &str = r#"
from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Invariant, Model, Requires, State, prime, spec


@spec(bounded=Invariant(lambda s: 0 <= s.n <= 9))
@dataclass
class Counter:
    n: State[int] = 0

    def add(self, k: int) -> Annotated[None, Requires(lambda s, k: s.n + k <= 9), Action()]:
        m = self.n + k
        self.n = m


model = Model(Counter, domains={int: range(1, 4)}, check_deadlock=False)
"#;

/// The same counter, its action's predicate saying what the body does.
fn strong() -> String {
    WEAK.replace("Action()", "Action(lambda s, k: prime(s.n) == s.n + k)")
}

fn mutate(dir: &Path, spec: &str, args: &[&str]) -> (Option<i32>, String) {
    std::fs::write(dir.join("counter.py"), spec).unwrap();
    let out: Output =
        Command::new(env!("CARGO_BIN_EXE_tanny")).arg("mutate").arg("counter.py").args(args).current_dir(dir).output().unwrap();
    (out.status.code(), String::from_utf8(out.stdout).unwrap())
}

#[test]
fn a_mutant_a_weak_invariant_passes_survives() {
    let dir = tempfile::tempdir().unwrap();
    let (code, text) = mutate(dir.path(), WEAK, &[]);
    assert_eq!(code, Some(1), "{text}");
    // deleting `m = ...` leaves `m` undefined: an ERROR, not counted
    assert!(text.starts_with("counter.py::model  killed 1 of 2; 1 invalid\n"), "{text}");
    assert!(text.contains("counter.py:15  add  self.n = m → pass  survives"), "{text}");
}

#[test]
fn a_strong_specification_kills_every_mutant() {
    let dir = tempfile::tempdir().unwrap();
    let (code, text) = mutate(dir.path(), &strong(), &[]);
    assert_eq!(code, Some(0), "{text}");
    assert_eq!(text, "counter.py::model  killed 2 of 2; 1 invalid\n");
}

#[test]
fn a_mutant_on_a_line_no_state_runs_is_not_a_survivor() {
    let dir = tempfile::tempdir().unwrap();
    let spec = strong().replace("        m = self.n + k\n", "        if self.n > 9:\n            self.n = 0\n        m = self.n + k\n");
    let (_, text) = mutate(dir.path(), &spec, &[]);
    assert!(text.contains("counter.py:15  add  never runs: 2 mutants unchecked"), "{text}");
    assert!(!text.contains("self.n = 0 → pass"), "{text}");
    assert!(text.contains("; 2 on never-run lines"), "{text}");
}

#[test]
fn json_gives_each_mutant_and_what_killed_it() {
    let dir = tempfile::tempdir().unwrap();
    let (code, text) = mutate(dir.path(), WEAK, &["--json"]);
    assert_eq!(code, Some(1), "{text}");
    let json: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(json["schema_version"], 1);
    let model = &json["models"][0];
    assert_eq!(
        (&model["verdict"], &model["killed"], &model["survived"], &model["invalid"]),
        (&"PASS".into(), &1.into(), &1.into(), &1.into())
    );
    let mutants = model["mutants"].as_array().unwrap();
    let minus = mutants.iter().find(|m| m["after"] == "self.n - k").unwrap();
    assert_eq!((&minus["outcome"], &minus["operator"]), (&"killed".into(), &"arithmetic".into()));
    assert_eq!((&minus["kind"], &minus["name"]), (&"invariant".into(), &"bounded".into()));
    assert_eq!((&minus["file"], &minus["line"], &minus["action"]), (&"counter.py".into(), &14.into(), &"add".into()));
    let deleted = mutants.iter().find(|m| m["before"] == "m = self.n + k").unwrap();
    assert_eq!(deleted["outcome"], "invalid");
}

#[test]
fn max_checks_that_many_mutants() {
    let dir = tempfile::tempdir().unwrap();
    let (_, text) = mutate(dir.path(), &strong(), &["--max", "1"]);
    assert!(text.ends_with("; 2 unsampled\n"), "{text}");
}

#[test]
fn a_mutant_that_runs_too_long_is_stopped() {
    let dir = tempfile::tempdir().unwrap();
    // `-=` takes n down without end
    let spec = WEAK.replace("0 <= s.n <= 9", "s.n <= 9").replace("m = self.n + k\n        self.n = m", "self.n += k");
    let (_, text) = mutate(dir.path(), &spec, &[]);
    assert!(text.contains("counter.py:14  add  self.n += k → self.n -= k  times out"), "{text}");
    assert!(text.contains("; 1 timed out"), "{text}");
}

#[test]
fn a_model_that_does_not_pass_is_not_mutated() {
    let dir = tempfile::tempdir().unwrap();
    let (code, text) = mutate(dir.path(), &WEAK.replace("<= 9))", "<= 5))"), &[]);
    assert_eq!(code, Some(2), "{text}");
    assert!(text.starts_with("FAIL counter.py::model  invariant bounded"), "{text}");
}

#[test]
fn a_model_not_found_is_an_error() {
    let dir = tempfile::tempdir().unwrap();
    let (code, _) = mutate(dir.path(), WEAK, &["nothing"]);
    assert_eq!(code, Some(2));
}

#[test]
fn a_survivor_that_stops_an_action_says_so() {
    // deleting the step up passes the invariant, but nothing ever steps down
    let spec = r#"
from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Invariant, Model, Requires, State, spec


@spec(bounded=Invariant(lambda s: 0 <= s.n <= 2))
@dataclass
class Counter:
    n: State[int] = 0

    def up(self) -> Annotated[None, Requires(lambda s: s.n < 2), Action()]:
        self.n += 1

    def down(self) -> Annotated[None, Requires(lambda s: s.n > 0), Action()]:
        self.n -= 1


model = Model(Counter, check_deadlock=False)
"#;
    let dir = tempfile::tempdir().unwrap();
    let (code, text) = mutate(dir.path(), spec, &[]);
    assert_eq!(code, Some(1), "{text}");
    assert!(text.contains("counter.py:14  up  self.n += 1 → pass  survives, but never taken: down"), "{text}");
    let (_, json) = mutate(dir.path(), spec, &["--json"]);
    let report: serde_json::Value = serde_json::from_str(&json).unwrap();
    let warns: Vec<&serde_json::Value> = report["models"][0]["mutants"].as_array().unwrap().iter().filter_map(|m| m.get("warns")).collect();
    assert_eq!(warns, [&serde_json::json!(["never taken: down"]); 2], "{json}");
}

#[test]
fn a_function_an_action_calls_is_mutated_and_a_trusted_one_is_not() {
    let spec = r#"
from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Ensures, Invariant, Model, Opaque, Requires, State, spec


def bump(n: int) -> int:
    return n + 1


def size() -> Annotated[int, Opaque(), Ensures(lambda result: 0 <= result <= 1)]:
    return 0


@spec(exact=Invariant(lambda s: s.n == s.steps))
@dataclass
class Counter:
    n: State[int] = 0
    steps: State[int] = 0

    def up(self) -> Annotated[None, Requires(lambda s: s.n < 3), Action()]:
        self.n = bump(self.n) + size() * 0
        self.steps += 1


model = Model(Counter, domains={int: range(0, 2)}, check_deadlock=False)
"#;
    let dir = tempfile::tempdir().unwrap();
    let (_, json) = mutate(dir.path(), spec, &["--json"]);
    let report: serde_json::Value = serde_json::from_str(&json).unwrap();
    let mutants = report["models"][0]["mutants"].as_array().unwrap();
    let of = |f: &str| mutants.iter().filter(|m| m["action"] == f).count();
    // bump's return deleted, an ERROR, and 0, `-` and its 1 up and down, each killed
    assert_eq!(of("bump"), 5, "{json}");
    let outcomes: Vec<&serde_json::Value> = mutants.iter().filter(|m| m["action"] == "bump").map(|m| &m["outcome"]).collect();
    assert_eq!(outcomes, ["invalid", "killed", "killed", "killed", "killed"], "{json}");
    assert_eq!(of("size"), 0, "{json}");
}

#[test]
fn an_ir_document_is_mutated() {
    let dir = tempfile::tempdir().unwrap();
    let doc = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/ir/door.json");
    let out = Command::new(env!("CARGO_BIN_EXE_tanny")).arg("mutate").arg(&doc).current_dir(dir.path()).output().unwrap();
    let text = String::from_utf8(out.stdout).unwrap();
    assert_eq!(out.status.code(), Some(1), "{text}");
    assert!(text.starts_with("door.rs::door_model  killed 0 of 2; 1 on never-run lines\n"), "{text}");
    assert!(text.contains("door.rs:16  close  self.open = false → (deleted)  survives\n"), "{text}");
    let out = Command::new(env!("CARGO_BIN_EXE_tanny")).arg("mutate").arg(&doc).arg("--json").current_dir(dir.path()).output().unwrap();
    let report: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(report["models"][0]["mutants"][0]["operator"], "delete");
}

#[test]
fn ir_functions_are_mutated_and_an_unread_document_is_reported() {
    let dir = tempfile::tempdir().unwrap();
    let ir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/ir");
    let out = Command::new(env!("CARGO_BIN_EXE_tanny"))
        .arg("mutate")
        .arg(ir.join("by_contract.json"))
        .arg("--json")
        .current_dir(dir.path())
        .output()
        .unwrap();
    let report: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let mutants = report["models"][0]["mutants"].as_array().unwrap();
    // bump, which step calls, is mutated too, and an `int` return replaced
    assert!(mutants.iter().any(|m| m["action"] == "bump"), "{report}");
    assert!(mutants.iter().any(|m| m["operator"] == "return"), "{report}");
    // --model, and --max
    let out = Command::new(env!("CARGO_BIN_EXE_tanny"))
        .args(["mutate", "--max", "2"])
        .arg(ir.join("facts.json"))
        .arg("factsModel")
        .current_dir(dir.path())
        .output()
        .unwrap();
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(text.starts_with("facts.ts::factsModel  killed ") && text.contains("unsampled"), "{text}");
    // a document that cannot be read
    std::fs::write(dir.path().join("bad.json"), "{").unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_tanny")).args(["mutate", "bad.json"]).current_dir(dir.path()).output().unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stdout).contains("bad.json: syntax-error"), "{out:?}");
}
