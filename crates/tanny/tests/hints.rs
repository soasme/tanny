//! Each refusal that says what to write instead says what tanny checks.

use std::process::Command;

const SPEC: &str = r#"
from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Model, Pure, State, spec

HELPER

@spec()
@dataclass
class C:
    n: State[int] = 0
    xs: State[tuple[int, ...]] = (1, 2, 3, 4)

    def step(self) -> Annotated[None, Action()]:
BODY
        self.n = (self.n + 1) % 3


model = Model(C, check_deadlock=False)
"#;

/// The verdict and detail of `body`, written in the action, with `helper` above the class.
fn check(helper: &str, body: &str) -> (String, String) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("c.py");
    let body: String = body.lines().map(|l| format!("        {l}\n")).collect();
    std::fs::write(&path, SPEC.replace("HELPER", helper).replace("BODY\n", &body)).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_tanny")).args(["check", "--json"]).arg(&path).output().unwrap();
    let json: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let v = &json["verdicts"][0];
    (v["verdict"].as_str().unwrap().into(), v["detail"].as_str().unwrap().into())
}

#[test]
fn a_refusal_s_rewrite_is_checked() {
    // what is refused, the hint it gives, and the rewrite the hint asks for
    let cases: &[(&str, &str, &str, &str)] = &[
        ("", "a = b = self.n", "assign each name on its own line", "a = self.n\nb = self.n"),
        (
            "",
            "for x in self.xs:\n    if x == 2:\n        break\nelse:\n    a = 0",
            "set a flag before break",
            "found = False\nfor x in self.xs:\n    if x == 2:\n        found = True\n        break\nif not found:\n    a = 0",
        ),
        ("", "i = 0\nwhile i < 2:\n    i += 1\nelse:\n    a = 0", "set a flag before break", "i = 0\nwhile i < 2:\n    i += 1\na = 0"),
        ("", "try:\n    a = 6 // self.n\nexcept ZeroDivisionError:\n    a = 0", "test with if", "a = 6 // self.n if self.n != 0 else 0"),
        (
            "",
            "match self.n:\n    case 0:\n        a = 1\n    case _:\n        a = 2",
            "write it as if and elif",
            "if self.n == 0:\n    a = 1\nelse:\n    a = 2",
        ),
        ("", "global g\ng = self.n", "keep the value in a State field", "a = self.n"),
        (
            "def twice(x: int) -> Pure[int]:\n    return 2 * x",
            "def once(x: int) -> int:\n    return x\na = once(self.n)",
            "define it at the top of the module, as a Pure function",
            "a = twice(self.n)",
        ),
        ("", "a = 1.5", "count in integers of a smaller unit", "a = 150"),
        ("", "a = ~self.n", "write -x - 1", "a = -self.n - 1"),
        ("", "a = self.xs[::2]", "a comprehension over range(start, stop, step)", "a = [self.xs[i] for i in range(0, len(self.xs), 2)]"),
    ];
    for (helper, refused, hint, rewrite) in cases {
        let (verdict, detail) = check(helper, refused);
        assert_eq!(verdict, "ERROR", "{refused}: {detail}");
        assert!(detail.contains(hint), "{refused}: {detail}");
        let (verdict, detail) = check(helper, rewrite);
        assert_eq!(verdict, "PASS", "{rewrite}: {detail}");
    }
}

#[test]
fn a_set_operator_with_another_kind_is_refused_naming_the_operator() {
    // the comparison of members would refuse it too, saying less
    let (verdict, detail) = check("", "a = frozenset({self.n}) - (self.n,)");
    assert_eq!(verdict, "ERROR", "{detail}");
    assert!(detail.contains("- of a set or dict and a value of another kind"), "{detail}");
}
