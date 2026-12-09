//! Calls taken by their contract (`Model(by_contract=...)`) and opaque
//! functions (`Opaque()`): temporal-typing's semantics.md §7 and §9.

use std::process::Command;

const BANK: &str = r#"
from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Ensures, Invariant, Model, Opaque, Requires, State, spec


def fee(amount: int) -> Annotated[int, Requires(lambda amount: amount >= 0), Ensures(lambda amount, result: 0 <= result <= amount)]:
    return amount // 3


def parse(text: str) -> Annotated[int, Opaque(), Ensures(lambda text, result: 0 <= result <= 2)]:
    import json
    return json.loads(text)["n"]


@spec(solvent=Invariant(lambda s: s.balance >= 0))
@dataclass
class Bank:
    balance: State[int] = 4
    paid: State[int] = 0

    def withdraw(self, amount: int) -> Annotated[None, Action()]:
        paid = fee(amount)
        if amount + paid > self.balance:
            raise ValueError("short")
        self.balance -= amount + paid
        self.paid = paid

    def load(self) -> Annotated[None, Action()]:
        if self.balance > 4:
            raise ValueError("full")
        self.balance += parse("{}")


model = Model(Bank, domains={int: range(0, 4)}, by_contract=[fee], check_deadlock=False)
"#;

/// `tanny check --json` of `source`, as `bank.py`: its verdicts.
fn verdicts(source: &str) -> Vec<serde_json::Value> {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("bank.py");
    std::fs::write(&path, source).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_tanny")).args(["check", "--json", "bank.py"]).current_dir(dir.path()).output().unwrap();
    let json: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    json["verdicts"].as_array().unwrap().clone()
}

fn failure(v: &serde_json::Value) -> (String, String, String) {
    let s = |k: &str| v[k].as_str().unwrap_or_default().to_string();
    (s("verdict"), s("kind"), s("name"))
}

#[test]
fn a_pass_names_the_contracts_it_took_calls_by_and_those_it_trusts() {
    let v = &verdicts(BANK)[0];
    assert_eq!(v["verdict"], "PASS", "{v}");
    assert_eq!(v["checked"]["domains"]["fee.amount"], serde_json::json!(["0", "1", "2", "3"]));
    assert_eq!(v["checked"]["domains"]["fee.return"], serde_json::json!(["0", "1", "2", "3"]));
    assert_eq!(v["checked"]["domains"]["parse.return"], serde_json::json!(["0", "1", "2", "3"]));
    assert_eq!(v["checked"]["trusted"], serde_json::json!(["bank.parse"]));
    assert!(v["detail"].as_str().unwrap().ends_with("; by contract: bank.fee; trusted: bank.parse"), "{v}");
}

#[test]
fn a_call_by_contract_returns_each_value_its_postconditions_allow() {
    // by its body fee is amount // 3; by its contract any of 0 to amount
    let states = |source: &str| verdicts(source)[0]["checked"]["states"].as_u64().unwrap();
    assert!(states(BANK) > states(&BANK.replace(", by_contract=[fee]", "")));
}

#[test]
fn a_call_its_precondition_refuses_fails() {
    let v = &verdicts(&BANK.replace("amount >= 0)", "amount > 0)"))[0];
    assert_eq!(failure(v), ("FAIL".into(), "precondition".into(), "fee".into()), "{v}");
    assert_eq!(v["detail"], "called from withdraw");
}

#[test]
fn a_call_no_value_of_the_domain_satisfies_fails_as_the_contract() {
    let v = &verdicts(&BANK.replace("<= result <= amount)", "<= result < amount)").replace("range(0, 4)", "range(1, 4)"))[0];
    assert_eq!(failure(v), ("FAIL".into(), "contract".into(), "fee".into()), "{v}");
    assert_eq!(v["detail"], "no value of the return type's domain satisfies its postconditions");
}

#[test]
fn a_contract_named_is_checked_before_the_search() {
    let v = &verdicts(&BANK.replace("return amount // 3", "return amount + 1"))[0];
    assert_eq!(failure(v), ("FAIL".into(), "contract".into(), "fee".into()), "{v}");
    assert!(v["trace"][0].as_str().unwrap().contains("amount="), "{v}");
}

#[test]
fn an_opaque_function_is_called_only_from_an_action_s_body() {
    let v = &verdicts(&BANK.replace("lambda s: s.balance >= 0", "lambda s: s.balance >= parse('0') - 9"))[0];
    assert_eq!(failure(v), ("ERROR".into(), "unsupported".into(), String::new()), "{v}");
    assert!(v["detail"].as_str().unwrap().ends_with("an opaque function is called only from an action's body"), "{v}");
}

#[test]
fn a_call_by_contract_in_a_loop_is_refused() {
    let looped =
        BANK.replace("        self.balance += parse(\"{}\")", "        for _ in range(1):\n            self.balance += parse(\"{}\")");
    let v = &verdicts(&looped)[0];
    assert_eq!(failure(v), ("ERROR".into(), "unsupported".into(), String::new()), "{v}");
}

#[test]
fn by_contract_names_contracts_that_are_not_opaque_each_once() {
    for (named, code) in [("parse", "bad-model"), ("len", "bad-model"), ("fee, fee", "duplicate-clause")] {
        let v = &verdicts(&BANK.replace("by_contract=[fee]", &format!("by_contract=[{named}]")))[0];
        assert_eq!(failure(v), ("ERROR".into(), code.into(), String::new()), "{named}: {v}");
    }
}

#[test]
fn a_model_of_an_opaque_function_is_an_error() {
    let v = &verdicts(&format!("{BANK}\nparsing = Model(parse, domains={{str: ['0']}})\n"))[1];
    assert_eq!(failure(v), ("ERROR".into(), "bad-model".into(), String::new()), "{v}");
}

#[test]
fn the_result_of_a_call_by_contract_has_a_domain() {
    let v = &verdicts(
        &BANK
            .replace("def parse(text: str) -> Annotated[int,", "def parse(text: str) -> Annotated[str,")
            .replace(" 0 <= result <= 2", " len(result) <= 2")
            .replace("self.balance += parse(\"{}\")", "self.balance += len(parse(\"{}\"))"),
    )[0];
    assert_eq!(failure(v), ("ERROR".into(), "missing-domain".into(), String::new()), "{v}");
    assert!(v["detail"].as_str().unwrap().contains("parse.return has no domain"), "{v}");
}

#[test]
fn a_call_whose_domain_its_where_empties_still_fails() {
    let empty = BANK
        .replace("def parse(text: str) -> Annotated[int,", "def parse(text: str) -> Annotated[Annotated[int, Where(lambda n: n > 9)],")
        .replace("Requires, State,", "Requires, State, Where,");
    let v = &verdicts(&empty)[0];
    assert_eq!(failure(v), ("FAIL".into(), "contract".into(), "parse".into()), "{v}");
}
