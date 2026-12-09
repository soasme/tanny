use std::path::Path;
use std::process::{Command, Output};

const SPEC: &str = r#"
from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Invariant, Model, State, prime, spec


@spec(bounded=Invariant(lambda s: s.n <= 9))
@dataclass
class Counter:
    n: State[int] = 0

    def add(self, k: int) -> Annotated[None, Action(lambda s, k: s.n + k <= 9 and prime(s.n) == s.n + k)]:
        if self.n + k > 9:
            raise ValueError("full")
        self.n += k


model = Model(Counter, domains={int: range(1, 4)}, check_deadlock=False)
"#;

fn tanny(args: &[&Path]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_tanny")).args(args).output().unwrap()
}

/// `tanny check --json` of `spec`, written to `dir/name`.
fn report(dir: &Path, name: &str, spec: &str) -> std::path::PathBuf {
    let path = dir.join("counter.py");
    std::fs::write(&path, spec).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_tanny")).arg("check").arg("--json").arg(&path).output().unwrap();
    let json = dir.join(name);
    std::fs::write(&json, out.stdout).unwrap();
    json
}

#[test]
fn a_report_checks_no_less_than_itself() {
    let dir = tempfile::tempdir().unwrap();
    let base = report(dir.path(), "base.json", SPEC);
    let out = tanny(&["diff".as_ref(), &base, &base]);
    assert_eq!(out.status.code(), Some(0), "{}", String::from_utf8_lossy(&out.stdout));
    assert!(out.stdout.is_empty());
}

#[test]
fn a_pass_that_checks_less_is_named() {
    let dir = tempfile::tempdir().unwrap();
    let base = report(dir.path(), "base.json", SPEC);
    let narrower = SPEC
        .replace("range(1, 4)", "range(1, 2)")
        .replace("check_deadlock=False", "check_deadlock=False, state_constraint=lambda s: s.n <= 5");
    let head = report(dir.path(), "head.json", &narrower);
    let out = tanny(&["diff".as_ref(), &base, &head]);
    let text = String::from_utf8(out.stdout).unwrap();
    assert_eq!(out.status.code(), Some(1), "{text}");
    assert!(text.contains("::model  add.k lost 2, 3"), "{text}");
    assert!(text.contains("::model  bounded by state_constraint now"), "{text}");
}

#[test]
fn a_model_gone_is_named() {
    let dir = tempfile::tempdir().unwrap();
    let base = report(dir.path(), "base.json", SPEC);
    let head = report(dir.path(), "head.json", &SPEC.replace("model = Model(", "other = Model("));
    let out = tanny(&["diff".as_ref(), &base, &head]);
    let text = String::from_utf8(out.stdout).unwrap();
    assert_eq!(out.status.code(), Some(1), "{text}");
    assert!(text.contains("::model  no longer checked"), "{text}");
}

#[test]
fn a_line_no_state_runs_now_is_named() {
    let dir = tempfile::tempdir().unwrap();
    let base = report(dir.path(), "base.json", SPEC);
    // no k is past 3: the raise for one never runs
    let head = report(
        dir.path(),
        "head.json",
        &SPEC.replace("raise ValueError(\"full\")", "raise ValueError(\"full\")\n        if k > 3:\n            raise ValueError(\"big\")"),
    );
    let out = tanny(&["diff".as_ref(), &base, &head]);
    let text = String::from_utf8(out.stdout).unwrap();
    assert_eq!(out.status.code(), Some(1), "{text}");
    assert!(text.contains("::model  warns never-run"), "{text}");
    assert!(text.contains("counter.py:17 now"), "{text}");
    // lines only moved: none is named
    let moved = report(
        dir.path(),
        "moved.json",
        &SPEC
            .replace("raise ValueError(\"full\")", "raise ValueError(\"full\")\n        if k > 3:\n            raise ValueError(\"big\")")
            .replace("class Counter:", "class Counter:\n    \"\"\"A counter.\"\"\"\n"),
    );
    let out = tanny(&["diff".as_ref(), &head, &moved]);
    assert_eq!(out.status.code(), Some(0), "{}", String::from_utf8_lossy(&out.stdout));
}

#[test]
fn a_function_trusted_now_is_named() {
    let dir = tempfile::tempdir().unwrap();
    let base = report(dir.path(), "base.json", SPEC);
    // the step's size is an opaque function's now, its contract trusted
    let opaque = SPEC
        .replace("from temporal_typing import Action,", "from temporal_typing import Action, Ensures, Opaque,")
        .replace(
            "@spec(",
            "def size(k: int) -> Annotated[int, Opaque(), Ensures(lambda k, result: result == k)]:\n    return k\n\n\n@spec(",
        )
        .replace("self.n += k", "self.n += size(k)");
    let head = report(dir.path(), "head.json", &opaque);
    let out = tanny(&["diff".as_ref(), &base, &head]);
    let text = String::from_utf8(out.stdout).unwrap();
    assert_eq!(out.status.code(), Some(1), "{text}");
    assert!(text.contains("::model  trusts counter.size now"), "{text}");
}
