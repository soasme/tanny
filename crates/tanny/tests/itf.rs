//! `tanny check --itf DIR`: each FAIL's trace in ITF, read back by the `itf`
//! crate into typed states, as Quint Connect's model-based tests read
//! Quint's.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::process::Command;

use dashu_int::IBig;
use serde::Deserialize;

/// A FAIL whose trace holds every kind of value, and an action argument.
const KINDS: &str = r#"
from dataclasses import dataclass, field
from typing import Annotated

from temporal_typing import Action, Invariant, Model, ModelValue, State, spec


class Proc(ModelValue):
    pass


@spec(few=Invariant(lambda s: s.n < 2))
@dataclass
class Kinds:
    n: State[int] = 0
    seen: State[frozenset[int]] = frozenset()
    log: State[list[int]] = field(default_factory=list)
    owner: State[dict[int, Proc]] = field(default_factory=dict)
    last: State[int | None] = None

    def add(self, k: int) -> Annotated[None, Action()]:
        self.n += 1
        self.seen = self.seen | {k}
        self.log = self.log + [k]
        self.owner = {**self.owner, k: Proc("p1")}
        self.last = k


model = Model(Kinds, domains={int: range(1, 3)}, check_deadlock=False)
"#;

/// A lasso: `eventually` broken by stuttering at the initial state.
const LASSO: &str = r#"
from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Model, Property, State, eventually, prime, spec


@spec(done=Property(lambda s: eventually(s.n == 1)))
@dataclass
class Lazy:
    n: State[int] = 0

    def go(self) -> Annotated[None, Action(lambda s: s.n == 0 and prime(s.n) == 1)]:
        if self.n != 0:
            raise ValueError("done")
        self.n = 1


model = Model(Lazy, check_deadlock=False)
"#;

#[derive(Debug, PartialEq, Deserialize)]
#[serde(tag = "tag", content = "value")]
enum Opt {
    Some(IBig),
    None,
}

/// Python's `int | None`: an int as itself, None as Quint's.
#[derive(Debug, PartialEq, Deserialize)]
#[serde(untagged)]
enum IntOrNone {
    Int(IBig),
    None(Opt),
}

#[derive(Debug, Deserialize)]
struct Picks {
    k: Opt,
}

#[derive(Debug, Deserialize)]
struct KindsState {
    n: IBig,
    seen: BTreeSet<IBig>,
    log: Vec<IBig>,
    owner: BTreeMap<IBig, String>,
    last: IntOrNone,
    #[serde(rename = "mbt::actionTaken")]
    action: String,
    #[serde(rename = "mbt::nondetPicks")]
    picks: Picks,
}

#[derive(Debug, Deserialize)]
struct LazyState {
    n: IBig,
    #[serde(rename = "mbt::actionTaken")]
    action: String,
}

/// `tanny check --itf out spec.py` of `source`: the exit code and the trace
/// written for `model`, as JSON.
fn itf_of(source: &str) -> (i32, Option<String>) {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("spec.py"), source).unwrap();
    let out =
        Command::new(env!("CARGO_BIN_EXE_tanny")).args(["check", "--itf", "out", "spec.py"]).current_dir(dir.path()).output().unwrap();
    assert!(dir.path().join("out").is_dir());
    let path = dir.path().join("out/spec.model.itf.json");
    (out.status.code().unwrap(), Path::exists(&path).then(|| std::fs::read_to_string(&path).unwrap()))
}

#[test]
fn a_fail_is_an_itf_trace_with_the_action_taken_and_its_arguments() {
    let (code, text) = itf_of(KINDS);
    assert_eq!(code, 1);
    let trace = itf::trace_from_str::<KindsState>(&text.unwrap()).unwrap();
    assert_eq!(trace.vars, ["last", "log", "n", "owner", "seen", "mbt::actionTaken", "mbt::nondetPicks"]);
    assert_eq!(trace.loop_index, None);
    assert_eq!(trace.meta.format.as_deref(), Some("ITF"));
    let states: Vec<KindsState> = trace.states.into_iter().map(|s| s.value).collect();
    assert_eq!(states.len(), 3);
    let init = &states[0];
    assert_eq!((init.action.as_str(), &init.n, &init.last, &init.picks.k), ("init", &IBig::ZERO, &IntOrNone::None(Opt::None), &Opt::None));
    assert!(init.log.is_empty() && init.seen.is_empty() && init.owner.is_empty());
    let last = &states[2];
    let Opt::Some(k) = &last.picks.k else { panic!("{last:?}") };
    assert_eq!((last.action.as_str(), &last.n, &last.last), ("add", &IBig::from(2), &IntOrNone::Int(k.clone())));
    assert_eq!(last.log.len(), 2);
    assert_eq!(last.seen, last.log.iter().cloned().collect());
    assert_eq!(last.owner.get(k).map(String::as_str), Some("p1"));
}

#[test]
fn a_lasso_names_the_state_it_steps_back_to() {
    let (code, text) = itf_of(LASSO);
    assert_eq!(code, 1);
    let trace = itf::trace_from_str::<LazyState>(&text.unwrap()).unwrap();
    // `back to state 1`: the first state, ITF's index 0
    assert_eq!(trace.loop_index, Some(0));
    assert_eq!((trace.states[0].value.action.as_str(), &trace.states[0].value.n), ("init", &IBig::ZERO));
}

#[test]
fn a_pass_writes_no_trace() {
    let bounded = KINDS
        .replace("few=Invariant(lambda s: s.n < 2)", "counted=Invariant(lambda s: len(s.log) == s.n)")
        .replace("check_deadlock=False)", "check_deadlock=False, state_constraint=lambda s: s.n <= 2)");
    let (code, text) = itf_of(&bounded);
    assert_eq!(code, 0);
    assert!(text.is_none());
}
