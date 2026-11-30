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
    assert_eq!(json["verdicts"][0]["kind"], "unsupported");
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
