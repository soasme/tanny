//! `[tool.tanny]` in pyproject.toml: the defaults of the arguments, which
//! the command line overrides.

use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

const SPEC: &str = r#"
from dataclasses import dataclass
from typing import Annotated

from limits import room
from temporal_typing import Action, Invariant, Model, Requires, State, prime, spec


@spec(small=Invariant(lambda s: s.n <= 3))
@dataclass
class Counter:
    n: State[int] = 0

    def inc(self) -> Annotated[None, Requires(lambda s: room(s.n)), Action(lambda s: prime(s.n) == s.n + 1)]:
        self.n += 1


model = Model(Counter, check_deadlock=False)
"#;

const PYPROJECT: &str = r#"
[project]
name = "counter"

[tool.tanny]
paths = ["specs"]
root = ["src"]
workers = 2
"#;

/// A project whose spec, in specs/, imports from src/, and a subdirectory.
fn project(pyproject: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    std::fs::create_dir_all(d.join("specs/sub")).unwrap();
    std::fs::create_dir_all(d.join("src")).unwrap();
    std::fs::write(d.join("specs/counter.py"), SPEC).unwrap();
    std::fs::write(d.join("src/limits.py"), "def room(n: int) -> bool:\n    return n < 3\n").unwrap();
    std::fs::write(d.join("pyproject.toml"), pyproject).unwrap();
    dir
}

fn tanny(dir: &Path, args: &[&str]) -> (i32, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_tanny")).args(args).current_dir(dir).output().unwrap();
    (out.status.code().unwrap(), String::from_utf8(out.stdout).unwrap(), String::from_utf8(out.stderr).unwrap())
}

#[test]
fn check_takes_its_paths_root_and_workers_from_the_table() {
    let dir = project(PYPROJECT);
    let (code, out, _) = tanny(dir.path(), &["check"]);
    assert_eq!((code, out.as_str()), (0, "PASS specs/counter.py::model  4 states\n"));
    let (_, help, _) = tanny(dir.path(), &["check", "--help"]);
    for default in ["[default: specs]", "[default: src]", "[default: 2]"] {
        assert!(help.contains(default), "{help}");
    }
}

#[test]
fn its_paths_are_of_the_pyproject_s_directory() {
    let dir = project(PYPROJECT);
    // a pyproject.toml with no [tool.tanny] on the way is passed over
    std::fs::write(dir.path().join("specs/sub/pyproject.toml"), "[project]\nname = \"sub\"\n").unwrap();
    let (code, out, _) = tanny(&dir.path().join("specs/sub"), &["check"]);
    assert_eq!((code, out.as_str()), (0, "PASS ../../specs/counter.py::model  4 states\n"));
}

#[test]
fn the_command_line_overrides_the_table() {
    let dir = project(PYPROJECT);
    std::fs::write(dir.path().join("other.py"), SPEC.replace("from limits import room\n", "").replace("room(s.n)", "s.n < 2")).unwrap();
    let (code, out, _) = tanny(dir.path(), &["check", "other.py"]);
    assert_eq!((code, out.as_str()), (0, "PASS other.py::model  3 states\n"));
    // --root replaces the table's, so room is not found
    let (code, out, _) = tanny(dir.path(), &["check", "--root", "specs"]);
    assert_eq!(code, 2, "{out}");
}

#[test]
fn translate_and_mutate_take_its_root() {
    let dir = project(PYPROJECT);
    assert_eq!(tanny(dir.path(), &["translate", "specs/counter.py", "model"]).0, 0);
    assert_eq!(tanny(dir.path(), &["mutate", "specs/counter.py"]).0, 0);
    let dir = project("");
    assert_eq!(tanny(dir.path(), &["translate", "specs/counter.py", "model"]).0, 2, "without the table, room is not found");
    assert_eq!(tanny(dir.path(), &["check"]).0, 2, "without the table, check needs paths");
}

#[test]
fn an_unknown_key_is_an_error() {
    let dir = project("[tool.tanny]\nworker = 2\n");
    let (code, _, err) = tanny(dir.path(), &["check", "specs"]);
    assert_eq!(code, 2);
    assert!(err.contains("pyproject.toml") && err.contains("unknown field `worker`"), "{err}");
    let dir = project("[tool.tanny]\nworkers = \"two\"\n");
    assert_eq!(tanny(dir.path(), &["check", "specs"]).0, 2);
}

#[test]
fn mcp_tools_take_its_root() {
    let dir = project(PYPROJECT);
    let mut child = Command::new(env!("CARGO_BIN_EXE_tanny"))
        .arg("mcp")
        .current_dir(dir.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let call = r#"{"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "check", "arguments": {"paths": ["specs"]}}}"#;
    writeln!(child.stdin.take().unwrap(), "{call}").unwrap();
    let out = child.wait_with_output().unwrap();
    let response: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(response["result"]["structuredContent"]["verdicts"][0]["verdict"], "PASS", "{response}");
}
