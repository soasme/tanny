//! `tanny check --simulate`: random behaviors instead of every state.

use std::path::Path;
use std::process::{Command, Output};

/// A counter that breaks `small` at its third step, and a `Cover` and a
/// property a simulation does not check.
const COUNTER: &str = r#"
from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Cover, Invariant, Model, Property, State, always, prime, spec


@spec(
    small=Invariant(lambda s: s.n <= LIMIT),
    two=Cover(lambda s: s.n == 2),
    bounded=Property(lambda s: always(s.n <= 9)),
)
@dataclass
class Counter:
    n: State[int] = 0

    def inc(self) -> Annotated[None, Action(lambda s: s.n < 5 and prime(s.n) == s.n + 1)]:
        if self.n >= 5:
            raise ValueError("done")
        self.n += 1

    def reset(self) -> Annotated[None, Action(lambda s: prime(s.n) == 0)]:
        self.n = 0


LIMIT = 2
model = Model(Counter, check_deadlock=False)
"#;

/// A model whose calls are taken by a contract that does not hold.
const BROKEN_CONTRACT: &str = r#"
from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Ensures, Model, State, spec


def half(n: int) -> Annotated[int, Ensures(lambda n, result: result * 2 == n)]:
    return n // 2


@spec()
@dataclass
class Halver:
    n: State[int] = 0

    def set(self, k: int) -> Annotated[None, Action()]:
        self.n = half(k)


model = Model(Halver, domains={int: range(0, 4)}, by_contract=[half], check_deadlock=False)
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
fn a_violation_a_behavior_reaches_fails_with_that_behavior_and_a_seed_repeats_it() {
    let args = ["--simulate", "200", "--depth", "10", "--seed", "3"];
    let (v, code) = verdict(COUNTER, &args);
    assert_eq!((v["verdict"].as_str(), v["kind"].as_str(), v["name"].as_str(), code), (Some("FAIL"), Some("invariant"), Some("small"), 1));
    let trace = v["trace"].as_array().unwrap();
    assert_eq!(trace[0], "1. init: n=0");
    assert!(trace.last().unwrap().as_str().unwrap().ends_with("n=3"), "{trace:?}");
    assert_eq!(verdict(COUNTER, &args).0, v);
}

#[test]
fn no_violation_found_is_inconclusive_and_names_what_it_did_not_check() {
    let fixed = COUNTER.replace("LIMIT = 2", "LIMIT = 5");
    let (v, code) = verdict(&fixed, &["--simulate", "50", "--depth", "10", "--seed", "5"]);
    assert_eq!((v["verdict"].as_str(), code), (Some("INCONCLUSIVE"), 0));
    assert_eq!(v["detail"], "no violation in 50 behaviors of 10 steps, seed 5; properties and covers unchecked");
    // nothing for `tanny diff` to hold it to: it is not a PASS
    assert!(v.get("checked").is_none());
    // checked whole, it passes
    assert_eq!(verdict(&fixed, &[]).0["verdict"], "PASS");
}

#[test]
fn a_contract_calls_are_taken_by_is_checked_whole() {
    let (v, code) = verdict(BROKEN_CONTRACT, &["--simulate", "10", "--seed", "1"]);
    assert_eq!((v["verdict"].as_str(), v["kind"].as_str(), v["name"].as_str(), code), (Some("FAIL"), Some("contract"), Some("half"), 1));
}

#[test]
fn a_temporal_ir_document_is_simulated_too() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/ir");
    let out = tanny(&fixtures, &["check", "steps.json", "hour_clock.json", "--simulate", "100", "--seed", "2"]);
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(text.starts_with("FAIL steps.rs::model  invariant few"), "{text}");
    assert!(text.contains("INCONCLUSIVE hour_clock.ts::ok  no violation in 100 behaviors of 100 steps, seed 2"), "{text}");
    assert_eq!(out.status.code(), Some(1));
}

#[test]
fn depth_and_seed_need_simulate() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("spec.py"), COUNTER).unwrap();
    for flag in [["--depth", "5"], ["--seed", "1"]] {
        let out = tanny(dir.path(), &[&["check", "spec.py"], &flag[..]].concat());
        assert_eq!(out.status.code(), Some(2), "{flag:?}");
    }
}
