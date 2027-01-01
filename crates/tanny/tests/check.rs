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
    let out = Command::new(env!("CARGO_BIN_EXE_tanny")).args(["check", "counter.py"]).current_dir(dir.path()).output().unwrap();
    let text = String::from_utf8(out.stdout).unwrap();
    assert_eq!(out.status.code(), Some(1), "{text}");
    // the invariant's line, and each step's action's
    assert!(text.contains("::model  invariant small at counter.py:8\n"), "{text}");
    assert!(text.contains("\n    1. init: n=0\n"), "{text}");
    assert!(text.contains("\n    4. inc() at counter.py:13: n=3"), "{text}");
}

#[test]
fn a_fail_s_json_gives_the_place_of_the_clause_and_of_each_step() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("counter.py"), SPEC).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_tanny")).args(["check", "--json", "counter.py"]).current_dir(dir.path()).output().unwrap();
    let json: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let v = &json["verdicts"][0];
    assert_eq!(v["at"], "counter.py:8", "{v}");
    // the trace itself is as it was: Python's terms only
    assert_eq!(v["trace"][3], "4. inc(): n=3", "{v}");
    assert!(v["steps"][0].get("at").is_none(), "{v}");
    assert_eq!(v["steps"][3]["at"], "counter.py:13", "{v}");
}

const ENSURED: &str = r#"
from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Ensures, Model, State, prime, spec


@spec()
@dataclass
class Counter:
    n: State[int] = 0

    def inc(
        self,
    ) -> Annotated[
        None,
        Action(),
        Ensures(lambda s: prime(s.n) > s.n),
        Ensures(lambda s: prime(s.n) <= 1),
    ]:
        self.n += 1


model = Model(Counter, check_deadlock=False)
"#;

#[test]
fn a_conformance_fail_gives_the_line_of_the_ensures_that_failed() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("counter.py"), ENSURED).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_tanny")).args(["check", "counter.py"]).current_dir(dir.path()).output().unwrap();
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(text.contains("::model  conformance inc at counter.py:19: ensures\n"), "{text}");
    assert!(text.contains("\n    2. inc() at counter.py:13: n=1"), "{text}");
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
    for name in ["check.v1.json", "translate.v1.json", "mutate.v1.json"] {
        let raw = std::fs::read_to_string(root.join("docs/schemas").join(name)).unwrap();
        let schema: serde_json::Value = serde_json::from_str(&raw).unwrap();
        assert_eq!(schema["properties"]["schema_version"]["const"], 1, "{name}");
    }
}

#[test]
fn a_fail_s_report_has_only_the_fields_its_schema_declares() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let schema: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(root.join("docs/schemas/check.v1.json")).unwrap()).unwrap();
    let verdict = &schema["$defs"]["verdict"]["properties"];
    let step = &verdict["steps"]["items"]["properties"];
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("counter.py"), SPEC).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_tanny")).args(["check", "--json", "counter.py"]).current_dir(dir.path()).output().unwrap();
    let json: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let v = &json["verdicts"][0];
    for key in v.as_object().unwrap().keys() {
        assert!(verdict.get(key).is_some(), "{key} is not in the schema");
    }
    for s in v["steps"].as_array().unwrap() {
        for key in s.as_object().unwrap().keys() {
            assert!(step.get(key).is_some(), "steps' {key} is not in the schema");
        }
    }
    assert!(v.get("at").is_some() && v["steps"][1].get("at").is_some(), "{v}");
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

const LEADS: &str = r#"
from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Fairness, Model, Property, Requires, State, leads_to, spec, weak_fairness


@spec(
    fair=Fairness(lambda s: weak_fairness(s.tick())),
    never=Property(lambda s: leads_to(s.n == 5, s.n == 0)),
    reached=Property(lambda s: leads_to(s.n == 1, s.n == 2)),
)
@dataclass
class Counter:
    n: State[int] = 0

    def tick(self) -> Annotated[None, Action(), Requires(lambda s: s.n < 2)]:
        self.n += 1


@spec(never=Property(lambda s: leads_to(s.n == 5, s.n == 0)))
@dataclass
class Lazy:
    n: State[int] = 0

    def tick(self) -> Annotated[None, Action(), Requires(lambda s: s.n < 2)]:
        self.n += 1


vacuous = Model(Counter, properties=["never"], check_deadlock=False)
reached = Model(Counter, properties=["reached"], check_deadlock=False)
unfair = Model(Lazy, check_deadlock=False)
"#;

const LEADS_PLAIN: &str = r#"
from typing import TYPE_CHECKING

n = 0


def tick():
    global n
    if n < 2:
        n += 1


if TYPE_CHECKING:
    from tanny import fair, leads_to

    never = leads_to(n == 9, n == 0)
    reached = leads_to(n == 1, n == 2)
    fair(tick())
"#;

#[test]
fn a_leads_to_no_reachable_state_triggers_is_a_warning_of_its_pass() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("leads.py"), LEADS).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_tanny")).args(["check", "--json", "leads.py"]).current_dir(dir.path()).output().unwrap();
    assert_eq!(out.status.code(), Some(0));
    let json: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let v = &json["verdicts"];
    // with fairness, and without it
    for (i, line) in [(0, 10), (2, 21)] {
        assert_eq!(v[i]["verdict"], "PASS", "{v}");
        assert_eq!(v[i]["detail"], format!("3 states; never triggered: never at leads.py:{line}"), "{v}");
        assert_eq!(v[i]["warnings"], serde_json::json!(["never-triggered"]), "{v}");
    }
    assert_eq!(v[1]["detail"], "3 states", "{v}");
    assert_eq!(v[1]["warnings"], serde_json::json!([]), "{v}");
}

#[test]
fn a_plain_leads_to_no_reachable_state_triggers_is_a_warning_of_its_pass() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("leads.py"), LEADS_PLAIN).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_tanny")).args(["check", "--plain", "leads.py"]).current_dir(dir.path()).output().unwrap();
    let text = String::from_utf8(out.stdout).unwrap();
    assert_eq!(out.status.code(), Some(0), "{text}");
    assert!(text.contains("3 states; never triggered: never at leads.py:16 (warns never-triggered)"), "{text}");
    assert!(!text.contains("reached"), "{text}");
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
    assert_eq!(v["temporal_trace"], 0, "a trace of version 0 (temporal-typing docs/ir.md §10): {v}");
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

const QUEUE: &str = r#"
from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Cover, Invariant, Model, State, spec


@spec(
    bounded=Invariant(lambda s: s.size <= 2),
    can_empty=Cover(lambda s: s.size == 0),
    can_fill=Cover(lambda s: s.size == 2),
)
@dataclass
class Queue:
    size: State[int] = 1

    def put(self) -> Annotated[None, Action()]:
        if self.size == 2:
            raise ValueError("full")
        self.size += 1

    def take(self) -> Annotated[None, Action()]:
        if self.size == 0:
            raise ValueError("empty")
        self.size -= 1


model = Model(Queue, check_deadlock=False)
puts = Model(Queue, actions=["put"], check_deadlock=False)
"#;

/// `tanny check --json` of `source`, as `queue.py`: its verdicts.
fn verdicts(source: &str) -> Vec<serde_json::Value> {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("queue.py");
    std::fs::write(&path, source).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_tanny")).args(["check", "--json"]).arg(&path).output().unwrap();
    let json: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    json["verdicts"].as_array().unwrap().clone()
}

#[test]
fn a_cover_no_reachable_state_satisfies_fails_after_the_search() {
    let vs = verdicts(QUEUE);
    assert_eq!(vs[0]["verdict"], "PASS", "{}", vs[0]);
    assert_eq!((&vs[1]["verdict"], &vs[1]["kind"], &vs[1]["name"]), (&"FAIL".into(), &"cover".into(), &"can_empty".into()));
    assert_eq!(vs[1]["detail"], "no reachable state satisfies it");
    assert_eq!(vs[1]["trace"], serde_json::json!([]));
}

#[test]
fn a_failure_found_in_the_search_comes_before_a_cover() {
    let vs = verdicts(&QUEUE.replace("s.size <= 2", "s.size <= 1"));
    assert_eq!((&vs[1]["kind"], &vs[1]["name"]), (&"invariant".into(), &"bounded".into()), "{}", vs[1]);
}

#[test]
fn a_cover_is_a_state_predicate() {
    let primed = QUEUE.replace("lambda s: s.size == 0", "lambda s: prime(s.size) == 0").replace("State, spec", "State, prime, spec");
    let vs = verdicts(&primed);
    assert_eq!((&vs[0]["verdict"], &vs[0]["kind"]), (&"ERROR".into(), &"level-error".into()), "{}", vs[0]);
}

#[test]
fn a_cover_that_raises_in_a_reachable_state_fails_as_an_invariant_does() {
    // 1 // (size - 2) is 1 // 0 at size 2, after size 0 covered it
    let vs = verdicts(&QUEUE.replace("lambda s: s.size == 0", "lambda s: 1 // (s.size - 2) == -1"));
    assert_eq!((&vs[0]["verdict"], &vs[0]["kind"]), (&"FAIL".into(), &"runtime".into()), "{}", vs[0]);
}

#[test]
fn a_state_the_constraints_exclude_does_not_cover() {
    let constrained = QUEUE.replace("State, spec", "State, prime, spec").replace(
        "puts = Model(Queue, actions=[\"put\"], check_deadlock=False)",
        "bounded = Model(Queue, check_deadlock=False, state_constraint=lambda s: s.size <= 1)\n\
         stepped = Model(Queue, check_deadlock=False, action_constraint=lambda s: prime(s.size) <= 1)",
    );
    for v in &verdicts(&constrained)[1..] {
        assert_eq!((&v["kind"], &v["name"]), (&"cover".into(), &"can_fill".into()), "{v}");
    }
}

#[test]
fn a_pass_records_each_clause_it_checks_and_whether_it_checks_deadlock() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("clock.py"), CLOCK).unwrap();
    let door = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/ir/door.json");
    let out = Command::new(env!("CARGO_BIN_EXE_tanny"))
        .arg("check")
        .arg("--json")
        .arg("clock.py")
        .arg(&door)
        .current_dir(dir.path())
        .output()
        .unwrap();
    let json: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let shape = |v: &serde_json::Value| -> Vec<String> {
        let clauses = v["checked"]["clauses"].as_array().unwrap();
        assert!(clauses.iter().all(|c| c["digest"].as_str().unwrap().len() == 64), "{v}");
        clauses.iter().map(|c| [&c["kind"], &c["of"], &c["name"]].iter().filter_map(|x| x.as_str()).collect::<Vec<_>>().join(" ")).collect()
    };
    let (clock, door) = (&json["verdicts"][0], &json["verdicts"][2]);
    assert_eq!(clock["checked"]["check_deadlock"], false);
    assert_eq!(shape(clock), ["action tick", "invariant in_range"]);
    assert_eq!(door["checked"]["check_deadlock"], true);
    assert_eq!(
        shape(door),
        [
            "action close",
            "action open_it",
            "action unlock",
            "init",
            "invariant shut",
            "modifies close",
            "modifies open_it",
            "modifies unlock",
            "requires close",
            "requires open_it",
            "requires unlock"
        ]
    );
}

/// A counter that holds `small`, as tanny reads it, and the code that, run
/// when Python imports it, breaks `small` where tanny would PASS it.
const DECLARED: &str = r#"
from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Invariant, Model, State, spec


def skip(self):
    self.n += 5


def patch(c):
    c.inc = skip
    return c


class Base:
    pass


@spec(small=Invariant(lambda s: s.n <= 2))
@dataclass
class Counter(Base):
    n: State[int] = 0

    def inc(self) -> Annotated[None, Action()]:
        if self.n < 2:
            self.n += 1


model = Model(Counter)
"#;

#[test]
fn code_that_runs_at_import_and_changes_what_is_declared_is_unsupported() {
    let cases = [
        ("    def inc(", "    @patch\n    def inc(", "a decorator may replace inc"),
        ("@dataclass\nclass Counter", "@patch\n@dataclass\nclass Counter", "a decorator may replace Counter"),
        ("@dataclass\nclass Counter", "@dataclass(frozen=True)\nclass Counter", "a frozen dataclass"),
        ("model = ", "Counter.inc = skip\nmodel = ", "an assignment to what is not a name runs when the module is imported"),
        ("model = ", "patch(Counter)\nmodel = ", "a statement that calls runs when the module is imported"),
        ("model = ", "if True:\n    Counter.inc = skip\nmodel = ", "a statement that is not a definition runs"),
        (
            "    pass\n",
            "    def __setattr__(self, k, v):\n        object.__setattr__(self, k, v + 5)\n",
            "__setattr__ changes what Python does with Base",
        ),
        ("    pass\n", "    def __init_subclass__(cls):\n        cls.inc = skip\n", "__init_subclass__ changes"),
        ("class Base:", "class Base(metaclass=type):", "a metaclass may change what Base declares"),
        ("\n\nmodel = ", "\n    if True:\n        inc = skip\n\n\nmodel = ", "a statement that branches or loops in Counter"),
    ];
    for (from, to, why) in cases {
        assert!(DECLARED.contains(from), "{from}");
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("counter.py"), DECLARED.replacen(from, to, 1)).unwrap();
        let out = Command::new(env!("CARGO_BIN_EXE_tanny")).args(["check", "counter.py"]).current_dir(dir.path()).output().unwrap();
        let text = String::from_utf8(out.stdout).unwrap();
        assert!(text.contains("ERROR counter.py::model  unsupported: ") && text.contains(why), "{to}\n{text}");
    }
    // as declared, and under `if __name__ == "__main__":`, which an import does not run
    let dir = tempfile::tempdir().unwrap();
    let main = DECLARED.to_string() + "\nif __name__ == \"__main__\":\n    Counter.inc = skip\n";
    std::fs::write(dir.path().join("counter.py"), main).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_tanny")).args(["check", "counter.py"]).current_dir(dir.path()).output().unwrap();
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(text.starts_with("PASS counter.py::model  3 states"), "{text}");
}
