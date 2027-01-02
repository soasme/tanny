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
    assert!(text.contains("FAIL hour_clock.ts::bad  invariant small at hour_clock.ts:4\n    1. init: hr=12"), "{text}");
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
    assert!(text.contains("FAIL hour_clock.ts::ok  runtime tick at hour_clock.ts:9: integer overflow"), "{text}");
}

#[test]
fn a_conformance_fail_of_a_document_gives_the_place_of_the_ensures_that_failed() {
    let doc = std::fs::read_to_string(fixture("hour_clock.json")).unwrap();
    let mut json: serde_json::Value = serde_json::from_str(&doc).unwrap();
    let primed = serde_json::json!({"k": "var", "name": "hr", "primed": true});
    json["specs"][0]["actions"][0]["ensures"] = serde_json::json!([
        {"expr": {"k": "op", "op": "int.ge", "args": [primed, {"k": "lit", "v": 1}]}, "at": [0, 6, 3]},
        {"expr": {"k": "op", "op": "int.le", "args": [primed, {"k": "lit", "v": 11}]}, "at": [0, 7, 3]}
    ]);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("ensured.json");
    std::fs::write(&path, json.to_string()).unwrap();
    let (code, text) = check(&path, &["-m", "ok"]);
    assert_eq!(code, Some(1), "{text}");
    assert!(text.contains("FAIL hour_clock.ts::ok  conformance tick at hour_clock.ts:7: ensures\n"), "{text}");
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

/// hour_clock.json with `tick`'s `hr + 1` replaced by what `f` makes of it.
fn with_tick(f: impl Fn(serde_json::Value) -> serde_json::Value) -> (tempfile::TempDir, std::path::PathBuf) {
    let doc = std::fs::read_to_string(fixture("hour_clock.json")).unwrap();
    let mut json: serde_json::Value = serde_json::from_str(&doc).unwrap();
    let then = &mut json["specs"][0]["actions"][0]["body"][0]["value"]["then"];
    *then = f(then.take());
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tick.json");
    std::fs::write(&path, json.to_string()).unwrap();
    (dir, path)
}

#[test]
fn a_wrap_whose_bounds_are_past_32_bits_keeps_a_value_inside_them() {
    for range in [serde_json::json!([0, 4294967295u64]), serde_json::json!([i64::MIN, i64::MAX])] {
        let (_dir, path) = with_tick(|x| serde_json::json!({"k": "op", "op": "int.wrap", "args": [x], "range": range}));
        let (code, text) = check(&path, &["-m", "ok"]);
        assert_eq!(code, Some(0), "{range}: {text}");
        assert!(text.contains("PASS hour_clock.ts::ok  12 states"), "{range}: {text}");
    }
}

#[test]
fn a_wrap_to_a_value_past_32_bits_is_unsupported_not_tanny_s_bug() {
    // u32's wrap of a negative number is past what TLA+ holds
    let (_dir, path) = with_tick(|x| {
        let less = serde_json::json!({"k": "op", "op": "int.sub", "args": [x, {"k": "lit", "v": 20}]});
        serde_json::json!({"k": "op", "op": "int.wrap", "args": [less], "range": [0, 4294967295u64]})
    });
    let (code, text) = check(&path, &["-m", "ok"]);
    assert_eq!(code, Some(2), "{text}");
    assert!(text.contains("ERROR hour_clock.ts::ok  unsupported"), "{text}");
}

#[test]
fn the_least_32_bit_integer_is_a_literal() {
    let (_dir, path) = with_tick(|x| {
        let least = serde_json::json!({"k": "lit", "v": -2147483648i64});
        let above = serde_json::json!({"k": "op", "op": "int.lt", "args": [least, x.clone()]});
        serde_json::json!({"k": "if", "cond": above, "then": x, "else": {"k": "lit", "v": 1}})
    });
    let (code, text) = check(&path, &["-m", "ok"]);
    assert_eq!(code, Some(0), "{text}");
    assert!(text.contains("PASS hour_clock.ts::ok  12 states"), "{text}");
}

#[test]
fn an_init_that_says_a_variable_is_empty_gives_its_value() {
    // `s.xs.length === 0 && 0 === s.seen.size`: TLC enumerates `v = e` only
    let (code, text) = check(&fixture("empty_init.json"), &[]);
    assert_eq!(code, Some(0), "{text}");
    assert!(text.contains("PASS empty_init.ts::model  3 states"), "{text}");
}

#[test]
fn a_guard_s_or_does_not_evaluate_its_right_where_its_left_holds() {
    // `s.o === undefined || s.o < p`: `undefined < p` is never evaluated
    let (code, text) = check(&fixture("or_guard.json"), &[]);
    assert_eq!(code, Some(0), "{text}");
    assert!(text.contains("PASS or_guard.ts::model  3 states"), "{text}");
}

#[test]
fn a_runtime_failure_after_a_list_is_emptied_is_named_for_its_action() {
    // `xs.reverse()` of [] is a function of no arguments, which Manyan
    // writes `()`; the probe for the failing action must read it as <<>>
    let (code, text) = check(&fixture("emptied.json"), &[]);
    assert_eq!(code, Some(1), "{text}");
    assert!(text.contains("FAIL emptied.rs::model  runtime tick at emptied.rs:14: integer overflow"), "{text}");
}

#[test]
fn a_counterexample_s_steps_are_ir_values_of_their_types() {
    let (code, text) = check(&fixture("steps.json"), &["--json"]);
    assert_eq!(code, Some(1), "{text}");
    let report: serde_json::Value = serde_json::from_str(&text).unwrap();
    let steps = &report["verdicts"][0]["steps"];
    assert_eq!(steps.as_array().unwrap().len(), 3, "{steps}");
    assert_eq!(steps[0]["action"], serde_json::Value::Null);
    assert_eq!(
        steps[0]["state"],
        serde_json::json!({
            "last": {"variant": ["None", []]}, "mode": {"variant": ["Idle", []]}, "owner": {"variant": ["None", []]},
            "seen": {"map": []}, "pair": {"tuple": [0, false]}
        })
    );
    assert_eq!(report["verdicts"][0]["at"], "steps.rs:29");
    assert!(steps[0].get("at").is_none(), "{steps}");
    assert_eq!(steps[1]["at"], "steps.rs:33");
    assert_eq!(steps[1]["action"], "take");
    assert_eq!(steps[1]["args"], serde_json::json!({"n": 1, "p": {"model": ["Proc", "p1"]}}));
    assert_eq!(
        steps[2]["state"],
        serde_json::json!({
            "last": {"variant": ["Some", [2]]}, "mode": {"variant": ["Busy", [2]]},
            "owner": {"variant": ["Some", [{"model": ["Proc", "p1"]}]]},
            "seen": {"map": [[1, true], [2, true]]}, "pair": {"tuple": [2, true]}
        })
    );
}

#[test]
fn a_counterexample_s_steps_hold_a_sequence_a_step_built_as_a_function() {
    // xs.reverse() of [] is a function of no arguments: it is still a sequence
    let (_, text) = check(&fixture("emptied.json"), &["--json"]);
    let report: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(report["verdicts"][0]["steps"][1]["state"], serde_json::json!({"n": 0, "xs": {"seq": []}}));
}

#[test]
fn a_loop_of_a_long_body_is_checked_in_time_linear_in_its_length() {
    // rustc's MIR of a binary search: some forty statements in a loop; a
    // chain of LET definitions naming the one before twice took time
    // exponential in its length
    let mut child = Command::new(env!("CARGO_BIN_EXE_tanny"))
        .arg("check")
        .arg(fixture("long_loop.json"))
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let start = std::time::Instant::now();
    while child.try_wait().unwrap().is_none() {
        if start.elapsed() > std::time::Duration::from_secs(60) {
            child.kill().unwrap();
            panic!("tanny check took more than a minute");
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    let out = child.wait_with_output().unwrap();
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(text.contains("PASS long_loop.rs::search_model  60 states"), "{text}");
}

#[test]
fn a_boolean_an_init_negates_has_its_initial_state() {
    // Init `!s.open && !s.locked`: TLC finds no initial state of `~v` alone
    let (code, text) = check(&fixture("door.json"), &[]);
    assert_eq!(code, Some(0), "{text}");
    assert!(text.contains("PASS door.rs::door_model  2 states"), "{text}");
}

#[test]
fn an_action_no_state_reached_enables_is_a_warning_of_its_pass() {
    // as Kani's vacuity check: unlock's requires holds in no state reached
    let (code, text) = check(&fixture("door.json"), &["--json"]);
    assert_eq!(code, Some(0), "{text}");
    let json: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(json["verdicts"][0]["warnings"], serde_json::json!(["never-taken"]));
    assert_eq!(json["verdicts"][0]["detail"], "2 states; never taken: unlock");
    // without unlock, every action is taken
    let mut doc: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(fixture("door.json")).unwrap()).unwrap();
    doc["specs"][0]["actions"].as_array_mut().unwrap().retain(|a| a["name"] != "unlock");
    doc["models"][0]["actions"].as_array_mut().unwrap().retain(|a| a != "unlock");
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("door.json");
    std::fs::write(&path, doc.to_string()).unwrap();
    let (code, text) = check(&path, &["--json"]);
    assert_eq!(code, Some(0), "{text}");
    let json: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(json["verdicts"][0]["warnings"], serde_json::json!([]), "{text}");
}

/// A stand-in for temporal-typing's TypeScript front-end, at `bin`: it adds
/// the arguments it was given to `args`, a line a call, and writes
/// hour_clock.json as its document.
#[cfg(unix)]
fn front_end(bin: &Path, args: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let script = format!("#!/bin/sh\necho \"$@\" >> '{}'\ncat '{}'\n", args.display(), fixture("hour_clock.json").display());
    std::fs::create_dir_all(bin.parent().unwrap()).unwrap();
    std::fs::write(bin, script).unwrap();
    std::fs::set_permissions(bin, std::fs::Permissions::from_mode(0o755)).unwrap();
}

#[cfg(unix)]
#[test]
fn a_typescript_file_is_checked_as_the_document_its_front_end_writes() {
    let dir = tempfile::tempdir().unwrap();
    let (bin, args, ts) = (dir.path().join("fe"), dir.path().join("args"), dir.path().join("hour_clock.ts"));
    front_end(&bin, &args);
    std::fs::write(&ts, "").unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_tanny")).args(["check"]).arg(&ts).env("TANNY_TYPESCRIPT", &bin).output().unwrap();
    let text = String::from_utf8(out.stdout).unwrap();
    assert_eq!(out.status.code(), Some(1), "{text}");
    assert!(text.contains("PASS hour_clock.ts::ok  12 states"), "{text}");
    assert!(text.contains("FAIL hour_clock.ts::bad  invariant small"), "{text}");
    assert_eq!(std::fs::read_to_string(&args).unwrap().trim(), format!("--ir {}", ts.display()));

    let out =
        Command::new(env!("CARGO_BIN_EXE_tanny")).args(["translate", "--json"]).arg(&ts).env("TANNY_TYPESCRIPT", &bin).output().unwrap();
    let json: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(json["models"].as_array().unwrap().len(), 2, "{json}");
}

#[cfg(unix)]
#[test]
fn the_front_end_is_the_package_s_own_in_a_node_modules_above_the_file() {
    let dir = tempfile::tempdir().unwrap();
    let args = dir.path().join("args");
    front_end(&dir.path().join("node_modules/.bin/temporal-typing"), &args);
    let ts = dir.path().join("src/specs/hour_clock.ts");
    std::fs::create_dir_all(ts.parent().unwrap()).unwrap();
    std::fs::write(&ts, "").unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_tanny")).arg("check").arg(&ts).env_remove("TANNY_TYPESCRIPT").output().unwrap();
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(text.contains("PASS hour_clock.ts::ok  12 states"), "{text}");
}

#[cfg(unix)]
#[test]
fn a_directory_is_checked_with_each_typescript_file_under_it_that_imports_temporal_typing() {
    let dir = tempfile::tempdir().unwrap();
    let (bin, args) = (dir.path().join("fe"), dir.path().join("args"));
    front_end(&bin, &args);
    let specs = dir.path().join("specs");
    let spec = "import { spec } from \"temporal-typing\";\n";
    for (file, text) in [
        ("a.ts", spec),
        ("sub/b.ts", "import { spec } from 'temporal-typing';\n"),
        ("plain.ts", "export const name = \"temporal-typing\";\n"),
        ("types.d.ts", spec),
        ("node_modules/pkg/c.ts", spec),
        (".cache/d.ts", spec),
    ] {
        let path = specs.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, text).unwrap();
    }
    let out = Command::new(env!("CARGO_BIN_EXE_tanny")).arg("check").arg(&specs).env("TANNY_TYPESCRIPT", &bin).output().unwrap();
    let text = String::from_utf8(out.stdout).unwrap();
    assert_eq!(text.matches("PASS hour_clock.ts::ok").count(), 2, "{text}");
    let read: Vec<String> = std::fs::read_to_string(&args).unwrap().lines().map(String::from).collect();
    assert_eq!(read, [format!("--ir {}", specs.join("a.ts").display()), format!("--ir {}", specs.join("sub/b.ts").display())]);
}

#[test]
fn with_no_front_end_a_typescript_file_is_refused_saying_how_to_get_one() {
    let dir = tempfile::tempdir().unwrap();
    let ts = dir.path().join("spec.ts");
    std::fs::write(&ts, "").unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_tanny"))
        .arg("check")
        .arg(&ts)
        .env_remove("TANNY_TYPESCRIPT")
        .env("PATH", dir.path())
        .output()
        .unwrap();
    let text = String::from_utf8(out.stdout).unwrap();
    assert_eq!(out.status.code(), Some(2), "{text}");
    assert!(text.contains("no-front-end") && text.contains("npm install temporal-typing"), "{text}");
}

#[test]
fn typescript_s_operations_check_as_python_s() {
    // ops.ts, of shift, flatMap, Math.abs, **=, bigint /, Map.get and
    // isDisjointFrom; its Python twin passes with as many states: 8 lists,
    // 3 values of n, 4 of b and 3 of m
    let (code, text) = check(&fixture("ops.json"), &[]);
    assert_eq!(code, Some(0), "{text}");
    assert!(text.contains("PASS ops.ts::opsModel  288 states"), "{text}");
}

#[test]
fn each_operator_of_the_ir_computes_what_docs_ir_md_says() {
    // facts.json: each invariant a fact of one operator of docs/ir.md §6.1,
    // as `seq.repeat([1, 2], 2) = [1, 2, 1, 2]`, which fails if tanny's
    // TLA⁺ computes another value; and a counter with loops in its step
    let (code, text) = check(&fixture("facts.json"), &[]);
    assert_eq!(code, Some(0), "{text}");
    assert!(text.contains("PASS facts.ts::factsModel  4 states"), "{text}");
    let doc = std::fs::read_to_string(fixture("facts.json")).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let check_doc = |doc: &serde_json::Value| {
        let path = dir.path().join("facts.json");
        std::fs::write(&path, doc.to_string()).unwrap();
        check(&path, &[])
    };
    // a fact wrong is the FAIL of its invariant
    let mut wrong: serde_json::Value = serde_json::from_str(&doc).unwrap();
    let repeat = wrong["specs"][0]["clauses"].as_array_mut().unwrap().iter_mut().find(|c| c["name"] == "repeat").unwrap();
    repeat["pred"]["expr"]["args"][1]["v"] = serde_json::json!({"seq": [1, 2, 1]});
    let (code, text) = check_doc(&wrong);
    assert_eq!(code, Some(1), "{text}");
    assert!(text.contains("FAIL facts.ts::factsModel  invariant repeat"), "{text}");
    // without fairness, the counter may stop short of 0 again
    let mut unfair: serde_json::Value = serde_json::from_str(&doc).unwrap();
    unfair["specs"][0]["clauses"].as_array_mut().unwrap().retain(|c| c["kind"] != "fairness");
    let (code, text) = check_doc(&unfair);
    assert_eq!(code, Some(1), "{text}");
    assert!(text.contains("property returns"), "{text}");
}

#[test]
fn a_python_document_s_counterexample_is_printed_in_python() {
    // docs/ir.md §8: a value of each kind, in a model of a case, a variable's
    // where, a constant's default and both constraints
    let (code, text) = check(&fixture("shown.json"), &[]);
    assert_eq!(code, Some(1), "{text}");
    assert!(text.contains("FAIL shown.py::shown_model  invariant unmoved at shown.py:1"), "{text}");
    let init = "1. init: n=0, flag=True, name='a', pair=(1, 'b'), single=(1,), items=[1, 2], empty=[], \
                frozen=(3,), s=frozenset({1, 2}), none_set=frozenset(), m={1: 'c'}, who=Proc('p1'), opt=None";
    let step = "2. go(p=Proc('p2')) at shown.py:1: n=1, who=Proc('p2')";
    assert!(text.contains(init) && text.contains(step), "{text}");
}

#[test]
fn a_model_whose_document_has_an_error_is_an_error_and_the_others_are_checked() {
    // diagnosed.ts: Broken's step has a try, which the front-end refuses
    let (code, text) = check(&fixture("diagnosed.json"), &[]);
    assert_eq!(code, Some(2), "{text}");
    assert!(text.contains("PASS diagnosed.ts::clockModel  2 states"), "{text}");
    assert!(text.contains("ERROR diagnosed.ts::brokenModel  unsupported: diagnosed.ts:24: try is not supported in a body"), "{text}");
    let out = Command::new(env!("CARGO_BIN_EXE_tanny")).args(["translate", "--json"]).arg(fixture("diagnosed.json")).output().unwrap();
    let json: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(json["models"][1]["error"]["code"], "unsupported", "{json}");
    let out =
        Command::new(env!("CARGO_BIN_EXE_tanny")).arg("translate").arg(fixture("diagnosed.json")).arg("brokenModel").output().unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("unsupported: diagnosed.ts:24"));
    // an error no model lists is outside every model: reported, and an error
    let mut doc: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(fixture("diagnosed.json")).unwrap()).unwrap();
    doc["models"].as_array_mut().unwrap().retain(|m| m["name"] != "brokenModel");
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("diagnosed.json");
    std::fs::write(&path, doc.to_string()).unwrap();
    let (code, text) = check(&path, &[]);
    assert_eq!(code, Some(2), "{text}");
    assert!(text.contains("PASS diagnosed.ts::clockModel  2 states"), "{text}");
    assert!(text.contains("diagnosed.ts:24: unsupported try is not supported in a body"), "{text}");
}

#[cfg(unix)]
#[test]
fn a_front_end_that_writes_no_document_is_an_error_saying_what_it_said() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let (bin, ts) = (dir.path().join("fe"), dir.path().join("spec.ts"));
    std::fs::write(&bin, "#!/bin/sh\necho 'tsc: out of memory' >&2\nexit 1\n").unwrap();
    std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::fs::write(&ts, "").unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_tanny")).arg("check").arg(&ts).env("TANNY_TYPESCRIPT", &bin).output().unwrap();
    let text = String::from_utf8(out.stdout).unwrap();
    assert_eq!(out.status.code(), Some(2), "{text}");
    assert!(text.contains("no-front-end") && text.contains("wrote no document: tsc: out of memory"), "{text}");
}

#[test]
fn an_ir_model_s_lines_are_not_marked() {
    // an IR statement has no line of its own: no never-run, unlike Python's
    let (_, text) = check(&fixture("hour_clock.json"), &["--json", "-m", "ok"]);
    let report: serde_json::Value = serde_json::from_str(&text).unwrap();
    let v = &report["verdicts"][0];
    assert_eq!(v["verdict"], "PASS", "{v}");
    assert!(v["checked"].get("unreached").is_none(), "{v}");
}

/// The verdict lines of `tanny check` of a document, each its model's.
fn lines(path: &Path) -> Vec<String> {
    check(path, &[]).1.lines().filter(|l| !l.starts_with(' ')).map(str::to_string).collect()
}

#[test]
fn a_leads_to_of_a_document_no_state_triggers_is_a_warning_of_its_pass() {
    let (code, text) = check(&fixture("never_triggered.json"), &["--json"]);
    assert_eq!(code, Some(0), "{text}");
    let report: serde_json::Value = serde_json::from_str(&text).unwrap();
    let v = &report["verdicts"];
    // with fairness, and without it
    for (i, line) in [(0, 5), (2, 19)] {
        assert_eq!(v[i]["verdict"], "PASS", "{v}");
        assert_eq!(v[i]["detail"], format!("3 states; never triggered: never at never_triggered.ts:{line}"), "{v}");
        assert_eq!(v[i]["warnings"], serde_json::json!(["never-triggered"]), "{v}");
    }
    assert_eq!(v[1]["detail"], "3 states", "{v}");
    assert_eq!(v[1]["warnings"], serde_json::json!([]), "{v}");
}

#[test]
fn a_cover_of_a_document_is_checked() {
    let text = lines(&fixture("cover.json")).join("\n");
    assert!(text.contains("PASS cover.ts::reached  4 states"), "{text}");
    assert!(text.contains("FAIL cover.ts::guardedAway  cover canFill at cover.ts:15: no reachable state satisfies it"), "{text}");
    assert!(text.contains("FAIL cover.ts::constrainedAway  cover canFill"), "{text}");
    assert!(text.contains("FAIL cover.ts::failureFirst  invariant small at cover.ts:34"), "{text}");
}

#[test]
fn a_document_s_calls_are_taken_by_their_contract() {
    let text = lines(&fixture("by_contract.json")).join("\n");
    assert!(
        text.contains("PASS by_contract.ts::byContract  6 states; bump.x ∈ 0..6, bump.return ∈ 0..6; by contract: by_contract.bump"),
        "{text}"
    );
    assert!(text.contains("FAIL by_contract.ts::contractFirst  contract wrong at by_contract.ts:25"), "{text}");
    assert!(text.contains("FAIL by_contract.ts::precondition  precondition bump at by_contract.ts:17: called from step"), "{text}");
    assert!(text.contains("FAIL by_contract.ts::domainLacks  contract bump at by_contract.ts:17: no value"), "{text}");
}

/// by_contract.json, changed by `f`, as a document of its own.
fn by_contract_with(f: impl Fn(&mut serde_json::Value)) -> (tempfile::TempDir, std::path::PathBuf) {
    let mut json: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(fixture("by_contract.json")).unwrap()).unwrap();
    f(&mut json);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("changed.json");
    std::fs::write(&path, json.to_string()).unwrap();
    (dir, path)
}

#[test]
fn an_opaque_function_s_contract_is_trusted_and_its_body_never_read() {
    // wrong breaks its contract; opaque, it is not checked first, and has no
    // body: its calls are taken by it until no value of 0..2 is above n, and the
    // state constraint stops the search before
    let (_dir, path) = by_contract_with(|json| {
        let wrong = json["functions"].as_array_mut().unwrap().iter_mut().find(|f| f["name"] == "wrong").unwrap();
        wrong["opaque"] = true.into();
        wrong["body"] = serde_json::Value::Null;
    });
    let (_, text) = check(&path, &["-m", "contractFirst", "--json"]);
    let json: serde_json::Value = serde_json::from_str(&text).unwrap();
    let v = &json["verdicts"][0];
    assert_eq!((&v["kind"], &v["name"]), (&"contract".into(), &"wrong".into()), "{v}");
    assert_eq!(v["trace"][1], "2. step(): n=2", "{v}");
    let (_dir, path) = by_contract_with(|json| {
        let wrong = json["functions"].as_array_mut().unwrap().iter_mut().find(|f| f["name"] == "wrong").unwrap();
        wrong["opaque"] = true.into();
        wrong["body"] = serde_json::Value::Null;
        let model = json["models"].as_array_mut().unwrap().iter_mut().find(|m| m["name"] == "contractFirst").unwrap();
        model["state_constraint"] = serde_json::json!({"expr": {"k": "op", "op": "int.lt", "args": [{"k": "var", "name": "n"}, {"k": "lit", "v": 1}]}, "at": [0, 1, 1]});
    });
    let (_, text) = check(&path, &["-m", "contractFirst", "--json"]);
    let json: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(json["verdicts"][0]["checked"]["trusted"], serde_json::json!(["by_contract.wrong"]), "{json}");
}

#[test]
fn a_call_by_contract_in_a_loop_of_a_document_is_refused() {
    let (_dir, path) = by_contract_with(|json| {
        let climb = json["specs"].as_array_mut().unwrap().iter_mut().find(|s| s["name"] == "Climb").unwrap();
        let step = climb["actions"].as_array_mut().unwrap().iter_mut().find(|a| a["name"] == "step").unwrap();
        let body = step["body"].take();
        step["body"] = serde_json::json!([{"k": "while", "cond": {"k": "lit", "v": false}, "body": body, "at": null}]);
    });
    let (code, text) = check(&path, &["-m", "byContract"]);
    assert_eq!(code, Some(2), "{text}");
    assert!(text.contains("ERROR by_contract.ts::byContract  unsupported: "), "{text}");
}

#[test]
fn a_primed_bool_tested_for_its_truth_is_assigned() {
    // door.json's open_it as `open'`, close as `not open'` (#9)
    let doc = std::fs::read_to_string(fixture("door.json")).unwrap();
    let mut json: serde_json::Value = serde_json::from_str(&doc).unwrap();
    let primed = serde_json::json!({"k": "var", "name": "open", "primed": true});
    for (i, expr) in [(0, primed.clone()), (1, serde_json::json!({"k": "op", "op": "not", "args": [primed]}))] {
        let action = &mut json["specs"][0]["actions"][i];
        action["body"] = serde_json::Value::Null;
        action["pred"] = serde_json::json!({"expr": expr, "at": [0, 11, 16]});
    }
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("door.json");
    std::fs::write(&path, json.to_string()).unwrap();
    let (code, text) = check(&path, &[]);
    assert_eq!(code, Some(0), "{text}");
    assert!(text.contains("PASS door.rs::door_model  2 states"), "{text}");
}

#[test]
fn a_model_that_names_what_its_specification_has_not_is_refused_not_passed() {
    // each checked nothing of what it named, and passed (red team, #14)
    type Edit = fn(&mut serde_json::Value);
    let edits: [(&str, &str, Edit); 4] = [
        ("hour_clock.json", "names invariant smal, which HourClock has not", |j| {
            j["models"][1]["invariants"] = serde_json::json!(["smal"])
        }),
        ("hour_clock.json", "names invariant tick, which HourClock has not", |j| {
            j["models"][1]["invariants"] = serde_json::json!(["tick"])
        }),
        ("hour_clock.json", "names action tock, which HourClock has not", |j| {
            j["models"][1]["actions"] = serde_json::json!(["tick", "tock"])
        }),
        ("steps.json", "gives no domain for Steps.take.n", |j| j["models"][0]["domains"][0][0] = serde_json::json!("Steps.take.m")),
    ];
    for (fixture_name, why, edit) in edits {
        let mut json: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(fixture(fixture_name)).unwrap()).unwrap();
        edit(&mut json);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("edited.json");
        std::fs::write(&path, json.to_string()).unwrap();
        let (code, text) = check(&path, &[]);
        assert_eq!(code, Some(2), "{text}");
        assert!(text.contains(why), "{why}: {text}");
    }
    // and one that leaves out which it checks is no document: a front-end names them all
    let mut json: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(fixture("hour_clock.json")).unwrap()).unwrap();
    json["models"][1].as_object_mut().unwrap().remove("invariants");
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("unnamed.json");
    std::fs::write(&path, json.to_string()).unwrap();
    let (code, text) = check(&path, &[]);
    assert_eq!(code, Some(2), "{text}");
    assert!(text.contains("missing field `invariants`"), "{text}");
}

#[test]
fn a_fold_takes_the_elements_in_order_from_the_left() {
    // 123 only from 0, over 1, 2, 3 in turn: else `tick` breaks `small`
    let (_dir, path) = with_tick(|x| {
        let op = |op: &str, args: serde_json::Value| serde_json::json!({"k": "op", "op": op, "args": args});
        let lit = |v: i64| serde_json::json!({"k": "lit", "v": v});
        let param = |name: &str| serde_json::json!({"k": "local", "name": name});
        let step = serde_json::json!({"k": "fn", "params": ["a", "e"], "body": op("int.add", serde_json::json!([op("int.mul", serde_json::json!([param("a"), lit(10)])), param("e")]))});
        let fold = op("seq.fold", serde_json::json!([op("seq.range", serde_json::json!([lit(1), lit(4)])), lit(0), step]));
        serde_json::json!({"k": "if", "cond": op("eq", serde_json::json!([fold, lit(123)])), "then": x, "else": lit(100)})
    });
    let (code, text) = check(&path, &["-m", "ok"]);
    assert_eq!(code, Some(0), "{text}");
    assert!(text.contains("PASS hour_clock.ts::ok  12 states"), "{text}");
}
