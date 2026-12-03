//! `tanny check` of Temporal IR documents (temporal-typing's docs/ir.md).

use std::path::Path;
use std::process::Command;

fn fixture(name: &str) -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/ir").join(name)
}

fn check(path: &Path, args: &[&str]) -> (Option<i32>, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_tanny")).arg("check").args(args).arg(path).output().unwrap();
    (out.status.code(), String::from_utf8(out.stdout).unwrap())
}

#[test]
fn a_document_is_checked_and_its_trace_is_in_the_source_language() {
    let (code, text) = check(&fixture("hour_clock.json"), &[]);
    assert_eq!(code, Some(1), "{text}");
    assert!(text.contains("PASS hour_clock.ts::ok  12 states"), "{text}");
    assert!(text.contains("FAIL hour_clock.ts::bad  invariant small\n    1. init: hr=12"), "{text}");
}

#[test]
fn a_bounded_integer_past_its_range_is_a_runtime_failure_of_its_action() {
    let doc = std::fs::read_to_string(fixture("hour_clock.json")).unwrap();
    let mut json: serde_json::Value = serde_json::from_str(&doc).unwrap();
    json["specs"][0]["actions"][0]["body"][0]["value"]["then"]["range"] = serde_json::json!([0, 11]);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("narrow.json");
    std::fs::write(&path, json.to_string()).unwrap();
    let (code, text) = check(&path, &["-m", "ok"]);
    assert_eq!(code, Some(1), "{text}");
    assert!(text.contains("FAIL hour_clock.ts::ok  runtime tick: integer overflow"), "{text}");
}

#[test]
fn a_document_of_another_version_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("future.json");
    std::fs::write(&path, r#"{"temporal_ir": 99, "language": "rust", "files": []}"#).unwrap();
    let (code, text) = check(&path, &[]);
    assert_eq!(code, Some(2), "{text}");
    assert!(text.contains("version 99 is not read by this tanny"), "{text}");
}
