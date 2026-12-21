//! `tanny check --strict`, and `strict` of `[tool.tanny]`: Manyan answers as
//! TLA⁺ defines where TLC's answer is not TLA⁺'s. tests/regress/strict.py
//! is the model, whose `n` passes TLC's largest integer, 2**31 - 1.

use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

const SPEC: &str = include_str!("../../../tests/regress/strict.py");

fn tanny(dir: &Path, args: &[&str]) -> (i32, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_tanny")).args(args).current_dir(dir).output().unwrap();
    (out.status.code().unwrap(), String::from_utf8(out.stdout).unwrap())
}

fn project(pyproject: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("spec.py"), SPEC).unwrap();
    std::fs::write(dir.path().join("pyproject.toml"), pyproject).unwrap();
    dir
}

#[test]
fn an_integer_past_tlcs_largest_is_its_overflow_by_default_and_tla_s_value_when_strict() {
    let dir = project("");
    let (code, out) = tanny(dir.path(), &["check", "spec.py"]);
    assert_eq!(code, 2, "{out}");
    assert!(out.starts_with("ERROR spec.py::model  unsupported: an integer past what TLA⁺ holds") && out.contains("Overflow"), "{out}");
    let (code, out) = tanny(dir.path(), &["check", "--strict", "spec.py"]);
    assert_eq!((code, out.as_str()), (0, "PASS spec.py::model  4 states; bounded by state_constraint\n"));
}

#[test]
fn the_table_turns_it_on() {
    let dir = project("[tool.tanny]\nstrict = true\n");
    let (code, out) = tanny(dir.path(), &["check", "spec.py"]);
    assert_eq!((code, out.as_str()), (0, "PASS spec.py::model  4 states; bounded by state_constraint\n"));
    assert_eq!(tanny(project("[tool.tanny]\nstrict = \"yes\"\n").path(), &["check", "spec.py"]).0, 2, "a value of the wrong type");
}

#[test]
fn the_mcp_check_tool_takes_it_from_the_table() {
    for (table, verdict) in [("", "ERROR"), ("[tool.tanny]\nstrict = true\n", "PASS")] {
        let dir = project(table);
        let mut child = Command::new(env!("CARGO_BIN_EXE_tanny"))
            .arg("mcp")
            .current_dir(dir.path())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let call =
            r#"{"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "check", "arguments": {"paths": ["spec.py"]}}}"#;
        writeln!(child.stdin.take().unwrap(), "{call}").unwrap();
        let response: serde_json::Value = serde_json::from_slice(&child.wait_with_output().unwrap().stdout).unwrap();
        assert_eq!(response["result"]["structuredContent"]["verdicts"][0]["verdict"], verdict, "{response}");
    }
}

#[test]
fn the_manual_gives_the_model_and_its_two_verdicts() {
    let manual = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/manual.md")).unwrap();
    let model = SPEC.split_once("\"\"\"\n\n").unwrap().1;
    assert!(manual.contains(model), "docs/manual.md's Strict answers has tests/regress/strict.py's model");
    assert!(manual.contains(
        "tanny check --strict tests/regress/strict.py  # PASS tests/regress/strict.py::model  4 states; bounded by state_constraint"
    ));
}
