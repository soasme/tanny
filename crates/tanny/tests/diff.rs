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
    assert!(!text.contains("adds state_constraint"), "{text}");
    // a constraint edited
    let other = report(dir.path(), "other.json", &narrower.replace("s.n <= 5", "s.n <= 3"));
    let out = tanny(&["diff".as_ref(), &head, &other]);
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(text.ends_with("::model  changes state_constraint\n") && text.lines().count() == 1, "{text}");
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

const CLAUSES: &str = r#"
from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Ensures, Invariant, Model, Requires, State, Where, prime, spec


@spec(small=Invariant(lambda s: s.n <= 9))
@dataclass
class Counter:
    n: State[int] = 0

    def add(self, k: int) -> Annotated[None, Action(), Requires(lambda s, k: s.n + k <= 9)]:
        self.n += k

    def reset(self) -> Annotated[None, Action(), Ensures(lambda s: prime(s.n) == 0)]:
        self.n = 0


model = Model(Counter, domains={int: range(1, 4)})
"#;

/// What `tanny diff` names of `base` and `head`, and its status.
fn named(base: &Path, head: &Path) -> (Option<i32>, String) {
    let out = tanny(&["diff".as_ref(), base, head]);
    (out.status.code(), String::from_utf8(out.stdout).unwrap())
}

#[test]
fn a_clause_dropped_or_changed_is_named() {
    let dir = tempfile::tempdir().unwrap();
    let base = report(dir.path(), "base.json", CLAUSES);
    let edited = CLAUSES.replace("@spec(small=Invariant(lambda s: s.n <= 9))", "@spec()").replace("prime(s.n) == 0", "prime(s.n) <= 1");
    let head = report(dir.path(), "head.json", &edited);
    let (code, text) = named(&base, &head);
    assert_eq!(code, Some(1), "{text}");
    assert!(text.contains("::model  drops invariant small\n"), "{text}");
    assert!(text.contains("::model  changes ensures of reset\n"), "{text}");
}

#[test]
fn a_precondition_added_is_named_and_a_check_added_is_not() {
    let dir = tempfile::tempdir().unwrap();
    let base = report(dir.path(), "base.json", CLAUSES);
    let narrower = CLAUSES
        .replace("def add(self, k: int)", "def add(self, k: Annotated[int, Where(lambda k: k < 3)])")
        .replace("Action(), Ensures(", "Action(), Requires(lambda s: s.n > 0), Ensures(")
        // more checked: not named
        .replace("small=Invariant(lambda s: s.n <= 9)", "small=Invariant(lambda s: s.n <= 9), big=Invariant(lambda s: s.n >= 0)")
        .replace("Requires(lambda s, k: s.n + k <= 9)]", "Requires(lambda s, k: s.n + k <= 9), Ensures(lambda s, k: prime(s.n) > s.n)]");
    let head = report(dir.path(), "head.json", &narrower);
    let (code, text) = named(&base, &head);
    assert_eq!(code, Some(1), "{text}");
    assert_eq!(text.lines().map(|l| l.split_once("  ").unwrap().1).collect::<Vec<_>>(), ["adds requires to reset", "adds where k to add"]);
}

#[test]
fn an_action_no_longer_taken_is_named_and_not_each_clause_of_it() {
    let dir = tempfile::tempdir().unwrap();
    let both = CLAUSES.replace("range(1, 4)}", "range(1, 4)}, check_deadlock=False");
    let base = report(dir.path(), "base.json", &both);
    let head = report(dir.path(), "head.json", &both.replace("check_deadlock=False", "check_deadlock=False, actions=[\"add\"]"));
    let (code, text) = named(&base, &head);
    assert_eq!(code, Some(1), "{text}");
    assert!(text.ends_with("::model  drops action reset\n") && text.lines().count() == 1, "{text}");
}

#[test]
fn deadlock_unchecked_now_is_named() {
    let dir = tempfile::tempdir().unwrap();
    let base = report(dir.path(), "base.json", CLAUSES);
    let head = report(dir.path(), "head.json", &CLAUSES.replace("range(1, 4)}", "range(1, 4)}, check_deadlock=False"));
    let (code, text) = named(&base, &head);
    assert_eq!(code, Some(1), "{text}");
    assert!(text.ends_with("::model  deadlock unchecked now\n") && text.lines().count() == 1, "{text}");
    // checked again: more, so not named
    assert_eq!(named(&head, &base), (Some(0), String::new()));
}

#[test]
fn a_clause_only_reformatted_names_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let base = report(dir.path(), "base.json", CLAUSES);
    // laid out again, commented, its parameter renamed, the lambda moved into a function
    let reformatted = CLAUSES
        .replace("Requires(lambda s, k: s.n + k <= 9)", "Requires(lambda st, k: (\n        st.n + k  <=  9  # room for k\n    ))")
        .replace(
            "@spec(small=Invariant(lambda s: s.n <= 9))",
            "def small(state):\n    return state.n <= 9\n\n\n@spec(small=Invariant(small))",
        );
    let head = report(dir.path(), "head.json", &reformatted);
    assert_eq!(named(&base, &head), (Some(0), String::new()));
}

#[test]
fn a_report_of_tanny_0_7_names_no_clause() {
    let dir = tempfile::tempdir().unwrap();
    let base = report(dir.path(), "base.json", CLAUSES);
    // as Tanny 0.7.0 wrote it: no clauses, no check_deadlock
    let mut old: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&base).unwrap()).unwrap();
    let checked = old["verdicts"][0]["checked"].as_object_mut().unwrap();
    assert!(checked.remove("clauses").is_some() && checked.remove("check_deadlock").is_some());
    std::fs::write(&base, old.to_string()).unwrap();
    let weaker = CLAUSES
        .replace("@spec(small=Invariant(lambda s: s.n <= 9))", "@spec()")
        .replace("range(1, 4)}", "range(1, 4)}, check_deadlock=False");
    let head = report(dir.path(), "head.json", &weaker);
    assert_eq!(named(&base, &head), (Some(0), String::new()));
}

/// `tanny check --json` of tests/ir/door.json, edited by `edit`, written to `dir/name`.
fn ir_report(dir: &Path, name: &str, edit: impl Fn(&mut serde_json::Value)) -> std::path::PathBuf {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/ir/door.json");
    let mut doc: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(fixture).unwrap()).unwrap();
    edit(&mut doc);
    let path = dir.join("door.json");
    std::fs::write(&path, serde_json::to_string_pretty(&doc).unwrap()).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_tanny")).arg("check").arg("--json").arg(&path).output().unwrap();
    let json = dir.join(name);
    std::fs::write(&json, out.stdout).unwrap();
    json
}

#[test]
fn an_ir_model_checked_less_is_named() {
    let dir = tempfile::tempdir().unwrap();
    let base = ir_report(dir.path(), "base.json", |_| {});
    let head = ir_report(dir.path(), "head.json", |doc| {
        let spec = &mut doc["specs"][0];
        spec["clauses"] = serde_json::json!([]);
        let actions = spec["actions"].as_array_mut().unwrap();
        let unlocked = actions[0]["requires"][0].clone();
        actions[0]["requires"][0]["expr"] = serde_json::json!({"k": "lit", "v": true});
        actions[1]["requires"].as_array_mut().unwrap().push(unlocked);
        let model = &mut doc["models"][0];
        model["check_deadlock"] = false.into();
        model["actions"] = serde_json::json!(["open_it", "close"]);
        model["invariants"] = serde_json::json!([]);
    });
    let (code, text) = named(&base, &head);
    assert_eq!(code, Some(1), "{text}");
    let lines: Vec<&str> = text.lines().map(|l| l.split_once("  ").unwrap().1).collect();
    assert_eq!(
        lines,
        ["deadlock unchecked now", "drops action unlock", "drops invariant shut", "adds requires to close", "changes requires of open_it"]
    );
}

#[test]
fn an_ir_model_only_moved_names_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let base = ir_report(dir.path(), "base.json", |_| {});
    // every clause a line further down
    let head = ir_report(dir.path(), "head.json", |doc| {
        fn shift(v: &mut serde_json::Value) {
            match v {
                serde_json::Value::Object(m) => {
                    if let Some(at) = m.get_mut("at").and_then(|a| a.as_array_mut()) {
                        at[1] = (at[1].as_u64().unwrap() + 1).into();
                    }
                    m.values_mut().for_each(shift);
                }
                serde_json::Value::Array(xs) => xs.iter_mut().for_each(shift),
                _ => {}
            }
        }
        shift(doc);
    });
    assert_eq!(named(&base, &head), (Some(0), String::new()));
}

const READS: &str = r#"
from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Constant, Invariant, Model, Pure, Requires, State, spec

LIMIT = 9


def room(n: int) -> int:
    return LIMIT - n


@spec(small=Invariant(lambda s: s.fits()), roomy=Invariant(lambda s: room(s.n) >= 0))
@dataclass
class Counter:
    cap: Constant[int]
    n: State[int] = 0

    def fits(self) -> Pure[bool]:
        return self.n <= self.cap

    def add(self, k: int) -> Annotated[None, Action(), Requires(lambda s, k: s.n + k <= LIMIT)]:
        self.n += k


model = Model(Counter, constants={"cap": 9}, domains={int: range(1, 4)}, check_deadlock=False)
"#;

/// What `tanny diff` names of `READS` and `READS` edited, without the model's name.
fn named_of(edited: &str) -> Vec<String> {
    let dir = tempfile::tempdir().unwrap();
    let base = report(dir.path(), "base.json", READS);
    let head = report(dir.path(), "head.json", edited);
    let (_, text) = named(&base, &head);
    text.lines().map(|l| l.split_once("  ").unwrap().1.to_string()).collect()
}

#[test]
fn a_module_constant_a_clause_reads_changed_is_named() {
    // read by add's Requires, and by roomy through the function room: named once
    assert_eq!(named_of(&READS.replace("LIMIT = 9", "LIMIT = 8")), ["changes global counter.LIMIT"]);
}

#[test]
fn a_function_or_pure_operator_a_clause_calls_edited_is_named() {
    // named once, not on each clause that reads it
    assert_eq!(named_of(&READS.replace("return LIMIT - n", "return LIMIT - n + 1")), ["changes helper counter.room"]);
    assert_eq!(named_of(&READS.replace("return self.n <= self.cap", "return self.n <= self.cap + 1")), ["changes pure fits"]);
    // laid out again: nothing
    assert!(named_of(&READS.replace("return LIMIT - n", "return (LIMIT  -  n)  # what is left")).is_empty());
}

#[test]
fn a_model_constant_changed_is_named() {
    assert_eq!(named_of(&READS.replace("{\"cap\": 9}", "{\"cap\": 12}")), ["changes constant cap"]);
    // a constant left to its default: the default's value
    let defaulted = READS.replace("cap: Constant[int]", "cap: Constant[int] = 9").replace("constants={\"cap\": 9}, ", "");
    let dir = tempfile::tempdir().unwrap();
    let base = report(dir.path(), "base.json", &defaulted);
    let head = report(dir.path(), "head.json", &defaulted.replace("Constant[int] = 9", "Constant[int] = 12"));
    let (_, text) = named(&base, &head);
    assert!(text.ends_with("::model  changes constant cap\n") && text.lines().count() == 1, "{text}");
    // bound to its default's value: nothing
    let head = report(dir.path(), "bound.json", &READS.replace("cap: Constant[int]", "cap: Constant[int] = 9"));
    assert_eq!(named(&base, &head), (Some(0), String::new()));
}

#[test]
fn a_clause_renamed_names_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let base = report(dir.path(), "base.json", CLAUSES);
    let head = report(dir.path(), "head.json", &CLAUSES.replace("small=Invariant", "bounded=Invariant"));
    assert_eq!(named(&base, &head), (Some(0), String::new()));
}

#[test]
fn a_clause_renamed_and_edited_is_named() {
    let dir = tempfile::tempdir().unwrap();
    let base = report(dir.path(), "base.json", CLAUSES);
    // renamed, and another clause edited: only the edit
    let head = report(
        dir.path(),
        "head.json",
        &CLAUSES.replace("small=Invariant", "bounded=Invariant").replace("prime(s.n) == 0", "prime(s.n) <= 1"),
    );
    let (code, text) = named(&base, &head);
    assert_eq!(code, Some(1), "{text}");
    assert!(text.ends_with("::model  changes ensures of reset\n") && text.lines().count() == 1, "{text}");
    // renamed and its predicate edited: changed, not dropped
    let head = report(
        dir.path(),
        "edited.json",
        &CLAUSES.replace("small=Invariant(lambda s: s.n <= 9)", "bounded=Invariant(lambda s: s.n <= 10)"),
    );
    let (code, text) = named(&base, &head);
    assert_eq!(code, Some(1), "{text}");
    assert!(text.ends_with("::model  changes invariant small (now bounded)\n") && text.lines().count() == 1, "{text}");
}

const CALLED: &str = r#"
from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Ensures, Invariant, Model, Opaque, Requires, State, spec


def step(x: int) -> Annotated[int, Requires(lambda x: x >= 0), Ensures(lambda x, result: x < result <= x + 2)]:
    return x + 1


def size() -> Annotated[int, Opaque(), Ensures(lambda result: 0 <= result <= 1)]:
    return 0


@spec(bounded=Invariant(lambda s: 0 <= s.n <= 6))
@dataclass
class Climb:
    n: State[int] = 0

    def up(self, k: int) -> Annotated[None, Action(), Requires(lambda s, k: s.n < 4 and k < 2)]:
        self.n = step(self.n) + size()


model = Model(Climb, domains={int: range(0, 7)}, check_deadlock=False, by_contract=[step])
"#;

#[test]
fn a_function_no_longer_called_by_contract_names_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let base = report(dir.path(), "base.json", CALLED);
    // step's calls taken by its body, size no longer called: the body's
    // edit is named, neither contract
    let edited = CALLED.replace(", by_contract=[step]", "").replace(" + size()", "");
    let only_up = |head: &Path| {
        let (code, text) = named(&base, head);
        assert_eq!(code, Some(1), "{text}");
        assert!(text.ends_with("::model  changes action up\n") && text.lines().count() == 1, "{text}");
    };
    only_up(&report(dir.path(), "head.json", &edited));
    // no longer called at all
    only_up(&report(dir.path(), "uncalled.json", &edited.replace("step(self.n)", "self.n + 1")));
}

#[test]
fn an_action_body_edited_is_named() {
    assert_eq!(named_of(&READS.replace("self.n += k", "self.n += k - 1")), ["changes action add"]);
    // laid out again: nothing
    assert!(named_of(&READS.replace("self.n += k", "self.n  +=  k  # more")).is_empty());
}

#[test]
fn reports_of_other_digests_compare_no_clause() {
    let dir = tempfile::tempdir().unwrap();
    let base = report(dir.path(), "base.json", READS);
    let head = report(dir.path(), "head.json", &READS.replace("LIMIT = 9", "LIMIT = 8"));
    // the base as Tanny 0.8.0 wrote it: no digests
    let mut old: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&base).unwrap()).unwrap();
    old["verdicts"][0]["checked"].as_object_mut().unwrap().remove("digests");
    std::fs::write(&base, old.to_string()).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_tanny")).arg("diff").arg(&base).arg(&head).output().unwrap();
    assert_eq!(out.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&out.stderr).contains("different versions of Tanny"));
}

/// door.json with its invariant `shut` an operator's, and a constant `cap`
/// its model binds to 3.
fn door_reads(doc: &mut serde_json::Value) {
    let spec = &mut doc["specs"][0];
    let shut = spec["clauses"][0]["pred"]["expr"].take();
    spec["operators"] = serde_json::json!([
        {"name": "is_shut", "params": [], "returns": {"t": "bool"}, "body": [{"k": "return", "value": shut}], "at": [0, 8, 5]}
    ]);
    spec["clauses"][0]["pred"]["expr"] = serde_json::json!({"k": "apply", "operator": "is_shut", "args": []});
    spec["constants"] = serde_json::json!([{"name": "cap", "type": {"t": "int"}, "wheres": [], "at": [0, 4, 5]}]);
    doc["models"][0]["constants"] = serde_json::json!([["cap", 3]]);
}

#[test]
fn an_ir_operator_or_constant_a_clause_reads_changed_is_named() {
    let dir = tempfile::tempdir().unwrap();
    let base = ir_report(dir.path(), "base.json", door_reads);
    let lines = |head: &Path| {
        let (_, text) = named(&base, head);
        text.lines().map(|l| l.split_once("  ").unwrap().1.to_string()).collect::<Vec<_>>()
    };
    // the operator's body edited: what it returns negated twice
    let head = ir_report(dir.path(), "op.json", |doc| {
        door_reads(doc);
        let body = &mut doc["specs"][0]["operators"][0]["body"][0]["value"];
        *body = serde_json::json!({"k": "op", "op": "not", "args": [{"k": "op", "op": "not", "args": [body.take()]}]});
    });
    assert_eq!(lines(&head), ["changes pure is_shut"]);
    let head = ir_report(dir.path(), "cap.json", |doc| {
        door_reads(doc);
        doc["models"][0]["constants"] = serde_json::json!([["cap", 4]]);
    });
    assert_eq!(lines(&head), ["changes constant cap"]);
}

#[test]
fn an_ir_clause_renamed_names_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let base = ir_report(dir.path(), "base.json", |_| {});
    let head = ir_report(dir.path(), "head.json", |doc| {
        doc["specs"][0]["clauses"][0]["name"] = "closed".into();
        doc["models"][0]["invariants"] = serde_json::json!(["closed"]);
    });
    assert_eq!(named(&base, &head), (Some(0), String::new()));
}

/// An account that holds `non_negative`; `withdraw`'s check of funds is
/// the line the red team (#14) takes out, then hides by weakening the
/// specification instead.
const ACCOUNT: &str = r#"
from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Cover, Ensures, Invariant, Model, Opaque, Refines, Requires, State, Where, prime, spec

LOW = 0


def take(balance: int, amount: int) -> Annotated[int, Opaque(), Ensures(lambda balance, amount, result: result >= 0)]:
    return balance - amount


@spec(non_negative=Invariant(lambda s: s.balance >= LOW))
@dataclass
class Account:
    balance: State[int] = 0

    def deposit(self, amount: int) -> Annotated[None, Action()]:
        if self.balance < 3:
            self.balance += amount

    def withdraw(self, amount: int) -> Annotated[None, Action()]:
        if amount <= self.balance:
            self.balance -= amount


model = Model(Account, domains={int: range(1, 3)})
"#;

#[test]
fn each_way_the_red_team_hid_a_bug_behind_a_pass_is_named() {
    let dir = tempfile::tempdir().unwrap();
    let base = report(dir.path(), "base.json", ACCOUNT);
    let check = "        if amount <= self.balance:\n";
    let bug = "        if self.balance > -2:\n";
    let wd = "    def withdraw(self, amount: int) -> Annotated[None, Action()]:";
    let m = "model = Model(Account, domains={int: range(1, 3)})";
    let moves: [(&str, &str, &str); 12] = [
        (m, "model = Model(Account, invariants=[], domains={int: range(1, 3)})", "drops invariant non_negative"),
        ("s.balance >= LOW", "s.balance >= LOW or True", "changes invariant non_negative"),
        ("non_negative=Invariant", "non_negative=Cover", "drops invariant non_negative"),
        ("LOW = 0", "LOW = -10", "changes global counter.LOW"),
        ("range(1, 3)", "range(0, 1)", "withdraw.amount lost 1, 2"),
        (m, "model = Model(Account, actions=['deposit'], domains={int: range(1, 3)})", "drops action withdraw"),
        (
            wd,
            "    def withdraw(self, amount: int) -> Annotated[None, Action(), Requires(lambda s, amount: amount <= s.balance)]:",
            "adds requires to withdraw",
        ),
        (wd, "    def withdraw(self, amount: int) -> Annotated[None, Action(), Requires(lambda s, amount: False)]:", "warns never-taken"),
        (
            wd,
            "    def withdraw(self, amount: Annotated[int, Where(lambda a: a < 1)]) -> Annotated[None, Action()]:",
            "adds where amount to withdraw",
        ),
        (
            "amount: int) -> Annotated[None, Action()]:\n        if self.balance > -2:\n            self.balance -= amount",
            "amount: None) -> Annotated[None, Action()]:\n        if self.balance > -2:\n            self.balance -= 1 if amount else 0",
            "withdraw.amount lost 1, 2",
        ),
        (bug, "        raise ValueError()\n        if self.balance > -2:\n", "warns never-taken"),
        ("            self.balance -= amount\n", "            self.balance = take(self.balance, amount)\n", "trusts counter.take now"),
    ];
    for (i, (from, to, named)) in moves.into_iter().enumerate() {
        // the bug, then the move that hides it
        let head = ACCOUNT.replacen(check, bug, 1);
        assert!(head.contains(from), "{from}");
        hidden(dir.path(), &base, &format!("head{i}.json"), &head.replacen(from, to, 1), named);
    }
    // a bug deeper than a state constraint lets the search go
    let deep = ACCOUNT.replacen(check, "        if self.balance > 1:\n", 1).replace("self.balance -= amount", "self.balance -= 3 * amount");
    let head = deep.replace("range(1, 3)})", "range(1, 3)}, state_constraint=lambda s: s.balance < 2)");
    hidden(dir.path(), &base, "deep.json", &head, "bounded by state_constraint now");
    hidden(dir.path(), &base, "deep.json", &head, "counter.py:25 now");
    // a refinement whose mapping hides it, and a symmetry the code breaks
    let refined = ACCOUNT
        .replace("@spec(non_negative=Invariant(lambda s: s.balance >= LOW))", "@spec()")
        .replace("model = ", "    def abstract(self) -> Refines[Abstract]:\n        return Refines(balance=self.balance)\n\n\nmodel = ")
        .replace("@spec()", ABSTRACT);
    let base = report(dir.path(), "refined.json", &refined);
    let head = refined.replacen(check, bug, 1).replace("Refines(balance=self.balance)", "Refines(balance=abs(self.balance))");
    hidden(dir.path(), &base, "mapped.json", &head, "changes refinement counter.Abstract");
    let base = report(dir.path(), "lock.json", LOCK);
    let head = LOCK
        .replace("        self.owner = None", "        if self.owner == Proc(\"p2\"):\n            self.n = -1\n        self.owner = None")
        .replace("constants={\"procs\": PROCS}", "constants={\"procs\": Symmetry(PROCS)}");
    hidden(dir.path(), &base, "symmetric.json", &head, "symmetry of procs now");
}

/// That `head` PASSes, and that the diff of `base` and it names `named`.
fn hidden(dir: &Path, base: &Path, name: &str, head: &str, named: &str) {
    let json = report(dir, name, head);
    let pass: serde_json::Value = serde_json::from_slice(&std::fs::read(&json).unwrap()).unwrap();
    assert_eq!(pass["verdicts"][0]["verdict"], "PASS", "{head}: {pass}");
    let out = tanny(&["diff".as_ref(), base, &json]);
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(text.contains(named), "{head}: {named} not in\n{text}");
}

const ABSTRACT: &str = r#"@spec(non_negative=Invariant(lambda s: s.balance >= 0))
@dataclass
class Abstract:
    balance: State[int] = 0

    def move(self) -> Annotated[None, Action(lambda s: prime(s.balance) >= 0)]: ...


@spec()"#;

const LOCK: &str = r#"
from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Constant, Invariant, Model, ModelValue, State, Symmetry, spec


class Proc(ModelValue):
    pass


PROCS = frozenset({Proc("p1"), Proc("p2")})


@spec(ok=Invariant(lambda s: s.n >= 0))
@dataclass
class Lock:
    procs: Constant[frozenset[Proc]]
    owner: State[Proc | None] = None
    n: State[int] = 0

    def acquire(self, p: Proc) -> Annotated[None, Action()]:
        if self.owner is not None:
            raise ValueError("held")
        self.owner = p

    def release(self) -> Annotated[None, Action()]:
        if self.owner is None:
            raise ValueError("free")
        self.owner = None


model = Model(Lock, constants={"procs": PROCS}, domains={Proc: PROCS})
"#;
