//! Each exit code of each command, as docs/manual.md's table of exit codes
//! gives them: 0 when nothing is found, 1 when something is, 2 when Tanny
//! cannot do what it was asked.

use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

/// A counter its invariant bounds: `bound` 3 passes, 2 fails. Its action
/// says what the body does, so each mutant is killed.
fn counter(bound: u32) -> String {
    format!(
        r#"
from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Invariant, Model, Requires, State, prime, spec


@spec(small=Invariant(lambda s: s.n <= {bound}))
@dataclass
class Counter:
    n: State[int] = 0

    def inc(self) -> Annotated[None, Requires(lambda s: s.n < 3), Action(lambda s: prime(s.n) == s.n + 1)]:
        self.n += 1


model = Model(Counter, check_deadlock=False)
"#
    )
}

/// The project every command runs in: a passing model, a failing one, one
/// that is an error, one whose action predicate a mutant survives, and a
/// report of each.
fn project() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    std::fs::write(d.join("pass.py"), counter(3)).unwrap();
    std::fs::write(d.join("fail.py"), counter(2)).unwrap();
    std::fs::write(d.join("error.py"), counter(3).replace("self.n += 1", "self.n = self.n / 1")).unwrap();
    std::fs::write(d.join("weak.py"), counter(3).replace("Action(lambda s: prime(s.n) == s.n + 1)", "Action()")).unwrap();
    std::fs::write(d.join("itf"), "a file, not a directory").unwrap();
    for name in ["pass", "fail"] {
        let out = tanny(d, &["check", "--json", &format!("{name}.py")]);
        std::fs::write(d.join(format!("{name}.json")), out.1).unwrap();
    }
    dir
}

fn tanny(dir: &Path, args: &[&str]) -> (i32, Vec<u8>) {
    let out = Command::new(env!("CARGO_BIN_EXE_tanny")).args(args).current_dir(dir).output().unwrap();
    (out.status.code().expect("an exit code"), out.stdout)
}

fn code(dir: &Path, args: &[&str]) -> i32 {
    tanny(dir, args).0
}

#[test]
fn check() {
    let dir = project();
    let d = dir.path();
    assert_eq!(code(d, &["check", "pass.py"]), 0);
    assert_eq!(code(d, &["check", "pass.py", "--simulate", "10", "--seed", "1"]), 0, "INCONCLUSIVE");
    assert_eq!(code(d, &["check", "pass.py", "-m", "none"]), 0, "no model selected");
    assert_eq!(code(d, &["check", "pass.py", "fail.py"]), 1);
    assert_eq!(code(d, &["check", "fail.py", "error.py"]), 2, "an ERROR, with a FAIL");
    assert_eq!(code(d, &["check", "missing.py"]), 2);
    assert_eq!(code(d, &["check", "fail.py", "--itf", "itf"]), 2);
    assert_eq!(code(d, &["check"]), 2, "no path");
}

#[test]
fn translate() {
    let dir = project();
    let d = dir.path();
    assert_eq!(code(d, &["translate", "pass.py", "model"]), 0);
    assert_eq!(code(d, &["translate", "--json", "pass.py"]), 0);
    assert_eq!(code(d, &["translate", "error.py", "model"]), 2);
    assert_eq!(code(d, &["translate", "--json", "error.py"]), 2);
    assert_eq!(code(d, &["translate", "pass.py", "none"]), 2);
    assert_eq!(code(d, &["translate", "missing.py", "model"]), 2);
}

#[test]
fn diff() {
    let dir = project();
    let d = dir.path();
    assert_eq!(code(d, &["diff", "pass.json", "pass.json"]), 0);
    assert_eq!(code(d, &["diff", "pass.json", "fail.json"]), 1);
    assert_eq!(code(d, &["diff", "pass.json", "missing.json"]), 2);
}

#[test]
fn mutate() {
    let dir = project();
    let d = dir.path();
    assert_eq!(code(d, &["mutate", "pass.py"]), 0);
    assert_eq!(code(d, &["mutate", "weak.py"]), 1);
    assert_eq!(code(d, &["mutate", "fail.py"]), 2, "a model that does not pass");
    assert_eq!(code(d, &["mutate", "pass.py", "none"]), 2);
    assert_eq!(code(d, &["mutate", "missing.py"]), 2);
}

#[test]
fn mcp() {
    let run = |close_stdout: bool| {
        let mut child = Command::new(env!("CARGO_BIN_EXE_tanny")).arg("mcp").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
        if close_stdout {
            drop(child.stdout.take());
        }
        let mut stdin = child.stdin.take().unwrap();
        writeln!(stdin, r#"{{"jsonrpc": "2.0", "id": 1, "method": "ping"}}"#).unwrap();
        drop(stdin);
        child.wait_with_output().unwrap().status.code()
    };
    assert_eq!(run(false), Some(0));
    assert_eq!(run(true), Some(2), "a response it cannot write");
}

#[test]
fn skill() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(code(dir.path(), &["skill"]), 0);
    assert_eq!(code(dir.path(), &["skill", "missing.md"]), 2);
}

#[test]
fn help_version_and_wrong_arguments() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    assert_eq!(code(d, &["--help"]), 0);
    assert_eq!(code(d, &["--version"]), 0);
    assert_eq!(code(d, &["check", "--help"]), 0);
    assert_eq!(code(d, &["no-such-command"]), 2);
    assert_eq!(code(d, &["check", "--no-such-flag", "x.py"]), 2);
}
