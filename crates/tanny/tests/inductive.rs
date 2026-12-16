//! `tanny check --inductive`: whether the invariants are inductive within
//! the model's domains. tests/regress/inductive.py has the verdicts.

use std::path::Path;
use std::process::{Command, Output};

/// A counter whose `small` holds in every state the constraint keeps, but
/// not inductively: from 3, `inc` steps to 4. A `Cover` and a property an
/// inductive check does not check.
const COUNTER: &str = r#"
from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Cover, Invariant, Model, Property, State, always, spec


@spec(
    small=Invariant(lambda s: s.n <= LIMIT),
    two=Cover(lambda s: s.n == 2),
    bounded=Property(lambda s: always(s.n <= 9)),
)
@dataclass
class Counter:
    n: State[int] = 0

    def inc(self) -> Annotated[None, Action()]:
        self.n += 1

    def reset(self) -> Annotated[None, Action()]:
        self.n = 0


LIMIT = 3
model = Model(Counter, domains={int: range(0, 5)}, state_constraint=lambda s: s.n < 3, check_deadlock=False)
"#;

fn tanny(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_tanny")).args(args).current_dir(dir).output().unwrap()
}

/// The one verdict of `tanny check --json spec.py` with `args`, and the exit code.
fn verdict(source: &str, args: &[&str]) -> (serde_json::Value, i32) {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("spec.py"), source).unwrap();
    let out = tanny(dir.path(), &[&["check", "--json", "spec.py"], args].concat());
    let json: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    (json["verdicts"][0].clone(), out.status.code().unwrap())
}

#[test]
fn a_step_that_breaks_an_invariant_is_a_counterexample_to_induction_past_the_constraint() {
    assert_eq!(verdict(COUNTER, &[]).0["verdict"], "PASS");
    let (v, code) = verdict(COUNTER, &["--inductive"]);
    assert_eq!((v["verdict"].as_str(), v["kind"].as_str(), v["name"].as_str(), code), (Some("FAIL"), Some("induction"), Some("small"), 1));
    assert_eq!(v["trace"], serde_json::json!(["1. in the domains: n=3", "2. inc(): n=4"]));
    assert!(v.get("checked").is_none());
}

#[test]
fn an_inductive_pass_names_its_domains_and_what_it_did_not_check() {
    let (v, code) = verdict(&COUNTER.replace("LIMIT = 3", "LIMIT = 4").replace("+= 1", "= min(self.n + 1, 4)"), &["--inductive"]);
    assert_eq!((v["verdict"].as_str(), code), (Some("PASS"), 0));
    assert_eq!(v["detail"], "inductive within int ∈ 0..4; 5 states; properties and covers unchecked");
    // nothing for `tanny diff` to hold it to: it is no PASS of the reachable states
    assert!(v.get("checked").is_none());
}

#[test]
fn a_temporal_ir_document_gives_no_domains_by_type() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/ir");
    let out = tanny(&fixtures, &["check", "steps.json", "--inductive"]);
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(text.starts_with("ERROR steps.rs::model  unsupported: an inductive check ranges each variable"), "{text}");
    assert_eq!(out.status.code(), Some(2));
}

#[test]
fn inductive_is_neither_a_simulation_nor_a_trace() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("spec.py"), COUNTER).unwrap();
    for flag in [["--simulate", "5"], ["--trace", "run.ndjson"]] {
        let out = tanny(dir.path(), &[&["check", "spec.py", "--inductive"], &flag[..]].concat());
        assert_eq!(out.status.code(), Some(2), "{flag:?}");
    }
}
