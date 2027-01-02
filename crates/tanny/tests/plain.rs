//! `tanny check` of code without hints: what it infers, and what it refuses
//! to guess (docs/plain.md).

use std::path::Path;
use std::process::Command;

fn tanny(args: &[&str]) -> (i32, String) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let out = Command::new(env!("CARGO_BIN_EXE_tanny")).args(args).current_dir(root).output().unwrap();
    (out.status.code().unwrap(), String::from_utf8(out.stdout).unwrap())
}

#[test]
fn a_guard_that_opens_the_function_is_the_domain_of_its_parameter() {
    let (code, guarded) = tanny(&["check", "tests/plain/pool_guarded.py"]);
    assert_eq!(code, 0, "{guarded}");
    // the pool of Literal hints reaches the same 7 states
    let (_, hinted) = tanny(&["check", "tests/plain/pool.py"]);
    assert!(hinted.contains("7 states") && guarded.contains("7 states"), "{hinted}{guarded}");
    assert!(guarded.contains("take.who ∈ {'a', 'b', 'c'}"), "{guarded}");
}

#[test]
fn a_list_or_set_no_function_writes_is_a_constant_that_gives_the_domain() {
    let (_, tuple) = tanny(&["check", "tests/plain/pool_guarded.py"]);
    for file in ["pool_guarded_list", "pool_guarded_set"] {
        let (code, out) = tanny(&["check", &format!("tests/plain/{file}.py")]);
        assert_eq!(code, 0, "{out}");
        assert!(out.contains("7 states") && tuple.contains("7 states"), "{tuple}{out}");
        assert!(out.contains("take.who ∈ {'a', 'b', 'c'}"), "{out}");
    }
}

#[test]
fn a_list_an_action_writes_is_state_and_the_error_names_the_write() {
    let (code, out) = tanny(&["check", "tests/plain/guard_collection_written.py"]);
    assert_eq!(code, 2, "{out}");
    assert!(
        out.contains("take.who has no domain: USERS in its guard is state, written at tests/plain/guard_collection_written.py:19."),
        "{out}"
    );
}

#[test]
fn inferred_shows_state_domains_guards_and_updates_with_their_lines() {
    let (code, out) = tanny(&["check", "--inferred", "tests/plain/pool_guarded.py"]);
    assert_eq!(code, 0, "{out}");
    let want = "\
tests/plain/pool_guarded.py::pool_guarded infers
  constant USERS = ('a', 'b', 'c')
  state free = 2
  state held = set()
  action take(who) at line 12
    who in {'a', 'b', 'c'}, from the guard at line 14
    guard line 14: return if who not in USERS or free == 0 or who in held
    update line 16: held.add(who)
    update line 17: free -= 1
  action give(who: str) at line 20
    who in {'a', 'b', 'c'}, from the guard at line 22
    guard line 22: return if who not in USERS or who not in held
    update line 24: held.remove(who)
    update line 25: free += 1
PASS ";
    assert!(out.starts_with(want), "{out}");
}

#[test]
fn a_hint_is_shown_apart_from_a_guard() {
    let (_, out) = tanny(&["check", "--inferred", "tests/plain/pool.py"]);
    assert!(out.contains("    who in {'a', 'b', 'c'}, from the hint Literal[\"a\", \"b\", \"c\"]\n"), "{out}");
}

#[test]
fn an_unbounded_int_is_an_error_that_names_the_parameter() {
    let (code, out) = tanny(&["check", "tests/plain/unbounded_int.py"]);
    assert_eq!(code, 2, "{out}");
    let want = "ERROR tests/plain/unbounded_int.py::unbounded_int (extracted)  missing-domain: tests/plain/unbounded_int.py:10: \
add.n has no domain: int has no values to call with. \
Hint it as n: Literal[1, 2], or begin add with `if n not in (1, 2): return`";
    assert!(out.starts_with(want), "{out}");
}

#[test]
fn a_parameter_with_no_hint_and_no_guard_is_an_error_that_names_it() {
    let (_, out) = tanny(&["check", "tests/plain/guard_not_first.py"]);
    assert!(out.contains("bump.n has no domain: it has no hint and no opening guard."), "{out}");
}

#[test]
fn a_guard_that_lets_other_values_through_is_no_domain() {
    let (code, out) = tanny(&["check", "tests/plain/guard_and.py"]);
    assert_eq!(code, 2, "{out}");
    assert!(out.contains("bump.n has no domain"), "{out}");
}

#[test]
fn a_write_before_an_early_return_is_kept() {
    let (code, out) = tanny(&["check", "tests/plain/early_return_keeps_writes.py"]);
    assert_eq!(code, 1, "{out}");
    assert!(
        out.starts_with("FAIL tests/plain/early_return_keeps_writes.py::early_return_keeps_writes (extracted)  assertion look"),
        "{out}"
    );
    assert!(out.contains("poke()"), "{out}");
}

#[test]
fn a_trace_ends_in_the_call_that_fails_and_shows_the_values_each_call_changes() {
    let (code, out) = tanny(&["check", "--plain", "tests/plain/pool_duplicate.py"]);
    assert_eq!(code, 1, "{out}");
    let want = "\
FAIL tests/plain/pool_duplicate.py::pool_duplicate (extracted)  assertion take at tests/plain/pool_duplicate.py:19: assert at line 19
    1. init: free=2, held=frozenset()
    2. take(who='a') at tests/plain/pool_duplicate.py:13: free=1, held=frozenset({'a'})
    3. take(who='a') at tests/plain/pool_duplicate.py:13: assertion at tests/plain/pool_duplicate.py:19
";
    assert_eq!(out, want);
    let (_, json) = tanny(&["check", "--plain", "--json", "tests/plain/pool_duplicate.py"]);
    assert!(json.contains("\"failing\": \"take(who='a')\""), "{json}");
}

#[test]
fn replay_runs_the_original_program_to_the_failing_line() {
    let (code, out) = tanny(&["check", "--plain", "--replay", "tests/plain/pool_duplicate.py"]);
    assert_eq!(code, 1, "{out}");
    let want = "\
replay tests/plain/pool_duplicate.py::pool_duplicate
  1. take(who='a'): free=1, held={'a'}
  2. take(who='a'): AssertionError
     tests/plain/pool_duplicate.py:19: assert free + len(held) == 2
reproduced: assertion at tests/plain/pool_duplicate.py:19
";
    assert!(out.ends_with(want), "{out}");
}

#[test]
fn replay_needs_no_plain_flag() {
    let (code, out) = tanny(&["check", "--replay", "tests/plain/pool_duplicate.py"]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("FAIL tests/plain/pool_duplicate.py::pool_duplicate (extracted)  assertion"), "{out}");
    assert!(out.ends_with("reproduced: assertion at tests/plain/pool_duplicate.py:19\n"), "{out}");
}

#[test]
fn replay_refuses_a_file_with_temporal_typing() {
    let dir = tempfile::tempdir().unwrap();
    let spec = "from dataclasses import dataclass\nfrom typing import Annotated\n\nfrom temporal_typing import Action, Invariant, Model, State, prime, spec\n\n\n\
                @spec(small=Invariant(lambda s: s.n <= 1))\n@dataclass\nclass Counter:\n    n: State[int] = 0\n\n    \
                def inc(self) -> Annotated[None, Action(lambda s: prime(s.n) == s.n + 1)]:\n        self.n += 1\n\n\nmodel = Model(Counter, check_deadlock=False)\n";
    std::fs::write(dir.path().join("counter.py"), spec).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_tanny")).args(["check", "--replay", "counter.py"]).current_dir(dir.path()).output().unwrap();
    let text = String::from_utf8(out.stdout).unwrap();
    assert_eq!(out.status.code(), Some(2), "{text}");
    assert!(text.starts_with("FAIL counter.py::model  invariant"), "{text}");
    assert!(text.ends_with(CODE_ONLY), "{text}");
}

const CODE_ONLY: &str =
    "replay: only code read as code is replayed: a Python file with no Temporal Typing, or a TypeScript module with --plain\n";

#[test]
fn replay_refuses_a_typescript_specification() {
    let (code, out) = typescript(&["check", "--replay", "tests/temporal-typing/typescript/examples/die_hard.ts"]);
    assert_eq!(code, 2, "{out}");
    assert!(out.contains("FAIL ") && out.ends_with(CODE_ONLY), "{out}");
}

/// What the replay script of `language` (`py` or `mjs`) says of the module `m` whose `f` is called, as `job` says the trace is.
fn replayed_job(language: &str, body: &str, kind: &str, line: &str, job: &str) -> (i32, String) {
    use std::io::Write;
    use std::process::Stdio;
    let dir = tempfile::tempdir().unwrap();
    let file = format!("m.{}", if language == "py" { "py" } else { "ts" });
    std::fs::write(dir.path().join(&file), body).unwrap();
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("src/replay.{language}"));
    let front_end = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/temporal-typing/typescript/dist/src/cli.js");
    let mut command = if language == "py" {
        let mut python = Command::new("python3");
        python.arg(script).args([&file, "m", kind, line]);
        python
    } else {
        let mut node = Command::new("node");
        node.args(["--input-type=module", "-e", &std::fs::read_to_string(script).unwrap()]).arg(front_end).args([&file, "m", kind, line]);
        node
    };
    let mut child = command.current_dir(dir.path()).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    child.stdin.take().unwrap().write_all(job.as_bytes()).unwrap();
    let out = child.wait_with_output().unwrap();
    (out.status.code().unwrap(), String::from_utf8(out.stdout).unwrap())
}

/// What `replay.py` says of a module whose `f` is called, as a trace that names `raised` and `line` has it.
fn replayed(body: &str, kind: &str, line: &str, raised: &[&str]) -> (i32, String) {
    let job = format!(r#"{{"calls": ["f()"], "variables": [], "raised": {raised:?}, "loop_to": null}}"#);
    replayed_job("py", body, kind, line, &job)
}

/// What `replay.mjs` says of a module whose `f` is called.
fn replayed_typescript(body: &str, kind: &str, line: &str, raised: &[&str]) -> (i32, String) {
    let job = format!(r#"{{"calls": ["f()"], "variables": [], "raised": {raised:?}, "loop_to": null}}"#);
    replayed_job("mjs", body, kind, line, &job)
}

#[test]
fn replay_says_reproduced_only_of_the_exception_the_trace_has() {
    let body = "def f():\n    return 1 // 0\n";
    let (code, out) = replayed(body, "runtime", "", &["ZeroDivisionError"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.ends_with("reproduced: runtime at m.py:2\n"), "{out}");
    let (code, out) = replayed(body, "runtime", "", &["KeyError"]);
    assert_eq!(code, 1, "{out}");
    assert!(out.ends_with("not reproduced: the trace has KeyError, the call raised ZeroDivisionError\n"), "{out}");
    let (code, out) = replayed(body, "runtime", "", &[]);
    assert_eq!(code, 0, "{out}");
    assert!(out.ends_with("reproduced: runtime at m.py:2; the trace names no exception\n"), "{out}");
}

#[test]
fn replay_says_what_differs_of_the_line_and_of_the_exception() {
    let (code, out) = replayed("def f():\n    assert False\n", "assertion", "2", &[]);
    assert_eq!(code, 0, "{out}");
    let (code, out) = replayed("def f():\n    raise ValueError('closed')\n", "assertion", "2", &[]);
    assert_eq!(code, 0, "{out}");
    let body = "def f():\n    if False:\n        assert False\n    raise KeyError\n";
    let (code, out) = replayed(body, "assertion", "3", &[]);
    assert_eq!(code, 1, "{out}");
    assert!(
        out.ends_with(
            "not reproduced: the trace has AssertionError, the call raised KeyError; the trace has line 3, the call raised at line 4\n"
        ),
        "{out}"
    );
    let (code, out) = replayed("def f():\n    assert False\n", "assertion", "5", &[]);
    assert_eq!(code, 1, "{out}");
    assert!(out.ends_with("not reproduced: the trace has line 5, the call raised at line 2\n"), "{out}");
}

#[test]
fn replay_runs_nothing_where_the_check_passes() {
    let (code, out) = tanny(&["check", "--plain", "--replay", "tests/plain/pool_sum.py"]);
    assert_eq!(code, 0, "{out}");
    assert!(!out.contains("replay"), "{out}");
}

#[test]
fn replay_does_not_run_an_invariant_failure() {
    let (code, out) = tanny(&["check", "--plain", "--replay", "tests/plain/object_property_broken.py"]);
    assert_eq!(code, 1, "{out}");
    assert!(out.ends_with(NOT_RUN), "{out}");
}

const NOT_RUN: &str = "replay: only an assertion or a runtime failure with a failing call, or a property a loop breaks, is replayed\n";

#[test]
fn replay_runs_the_prefix_and_the_loop_of_a_property_failure_and_says_which_state_repeats() {
    let (code, out) = tanny(&["check", "--replay", "tests/plain/live_not_for_good.py"]);
    assert_eq!(code, 1, "{out}");
    let want = "\
replay tests/plain/live_not_for_good.py::live_not_for_good
  1. toggle(): opened=True
  2. enter(): done=True
  loop from state 3: done=True, opened=True
  3. toggle(): opened=False
  4. toggle(): opened=True
reproduced: state 3 repeats
";
    assert!(out.ends_with(want), "{out}");
}

#[test]
fn replay_of_a_loop_with_no_call_says_the_first_state_repeats() {
    let (code, out) = tanny(&["check", "--replay", "tests/plain/live_unfair.py"]);
    assert_eq!(code, 1, "{out}");
    assert!(out.ends_with("  loop from state 1: free=2, held=set()\nreproduced: state 1 repeats\n"), "{out}");
}

#[test]
fn replay_says_not_reproduced_where_the_loop_does_not_return_to_its_state() {
    let body = "n = 0\n\n\ndef f():\n    global n\n    n += 1\n";
    let job = r#"{"calls": ["f()", "f()"], "variables": ["n"], "raised": [], "loop_to": 2}"#;
    let (code, out) = replayed_job("py", body, "property", "", job);
    assert_eq!(code, 1, "{out}");
    assert!(out.ends_with("  loop from state 2: n=1\n  2. f(): n=2\nnot reproduced: the loop ends in n=2, not state 2's n=1\n"), "{out}");
    let body = "let n = 0;\n\nexport function f() {\n  n += 1;\n}\n";
    let (code, out) = replayed_job("mjs", body, "property", "", job);
    assert_eq!(code, 1, "{out}");
    assert!(out.ends_with("  loop from state 2: n=1\n  2. f(): n=2\nnot reproduced: the loop ends in n=2, not state 2's n=1\n"), "{out}");
}

#[test]
fn replay_of_a_typescript_module_says_which_state_repeats() {
    let body = "let open = false;\n\nexport function f() {\n  open = !open;\n}\n";
    let job = r#"{"calls": ["f()", "f()", "f()"], "variables": ["open"], "raised": [], "loop_to": 2}"#;
    let (code, out) = replayed_job("mjs", body, "property", "", job);
    assert_eq!(code, 0, "{out}");
    let want =
        "  1. f(): open=true\n  loop from state 2: open=true\n  2. f(): open=false\n  3. f(): open=true\nreproduced: state 2 repeats\n";
    assert!(out.ends_with(want), "{out}");
}

#[test]
fn replay_reaches_the_line_of_a_runtime_error() {
    let (_, out) = tanny(&["check", "--plain", "--replay", "tests/plain/raises_without_assert.py"]);
    assert!(out.ends_with("reproduced: runtime at tests/plain/raises_without_assert.py:18\n"), "{out}");
}

#[test]
fn replay_runs_a_typescript_module_to_the_failing_line() {
    let (code, out) = typescript(&["check", "--plain", "--replay", "tests/plain/pool_duplicate.ts"]);
    assert_eq!(code, 1, "{out}");
    let want = "\
replay tests/plain/pool_duplicate.ts::pool_duplicate
  1. take(who=\"a\"): free=1, held=Set {\"a\"}
  2. take(who=\"a\"): Error free and held slots do not sum to capacity
     tests/plain/pool_duplicate.ts:15: if (free + held.size !== 2) throw new Error(\"free and held slots do not sum to capacity\");
reproduced: assertion at tests/plain/pool_duplicate.ts:15
";
    assert!(out.ends_with(want), "{out}");
}

#[test]
fn replay_calls_the_methods_of_a_typescript_class_with_their_arguments_in_order() {
    let (code, out) = typescript(&["check", "--plain", "--replay", "tests/plain/class_pool_duplicate.ts"]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("replay tests/plain/class_pool_duplicate.ts::Pool\n  1. take(who=\"a\", n=1): Error free and held"), "{out}");
    assert!(out.ends_with("reproduced: assertion at tests/plain/class_pool_duplicate.ts:16\n"), "{out}");
}

#[test]
fn replay_reads_the_exception_of_a_typescript_assertion_from_its_line() {
    let (code, out) = typescript(&["check", "--plain", "--replay", "tests/plain/assert_import.ts"]);
    assert_eq!(code, 1, "{out}");
    assert!(
        out.ends_with("     tests/plain/assert_import.ts:14: assert(n <= 2);\nreproduced: assertion at tests/plain/assert_import.ts:14\n"),
        "{out}"
    );
}

#[test]
fn replay_says_what_differs_of_a_typescript_exception_and_line() {
    let (code, out) = replayed_typescript("export function f() {\n  throw new TypeError(\"x\");\n}\n", "assertion", "2", &[]);
    assert_eq!(code, 0, "{out}");
    let body = "export function f() {\n  if (false) {\n    throw new RangeError(\"x\");\n  }\n  throw new TypeError(\"y\");\n}\n";
    let (code, out) = replayed_typescript(body, "assertion", "3", &[]);
    assert_eq!(code, 1, "{out}");
    let want = "not reproduced: the trace has RangeError, the call raised TypeError; the trace has line 3, the call raised at line 5\n";
    assert!(out.ends_with(want), "{out}");
}

#[test]
fn replay_says_a_typescript_module_that_does_not_load_is_not_reproduced() {
    let (code, out) = typescript(&["check", "--plain", "--replay", "tests/plain/library_fails.ts"]);
    assert_eq!(code, 2, "{out}");
    assert!(out.ends_with("not reproduced: the module raised Error at import: Cannot find module 'fancy'\n"), "{out}");
}

/// The TypeScript front-end that `make frontend` builds: it says where the compiler is.
fn typescript(args: &[&str]) -> (i32, String) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let front_end = root.join("tests/temporal-typing/typescript/dist/src/cli.js");
    assert!(front_end.exists(), "build the TypeScript front-end first: make frontend");
    let out = Command::new(env!("CARGO_BIN_EXE_tanny")).args(args).env("TANNY_TYPESCRIPT", front_end).current_dir(root).output().unwrap();
    (out.status.code().unwrap(), String::from_utf8(out.stdout).unwrap())
}

#[test]
fn a_typescript_pool_has_the_states_of_the_python_pool() {
    let (_, python) = tanny(&["check", "--plain", "tests/plain/pool.py"]);
    let (code, typescript) = typescript(&["check", "--plain", "tests/plain/pool.ts"]);
    assert_eq!(code, 0, "{typescript}");
    assert!(python.contains("7 states") && typescript.contains("7 states"), "{python}{typescript}");
    assert!(typescript.contains(r#"take.who ∈ {"a", "b", "c"}"#), "{typescript}");
}

#[test]
fn a_typescript_parameter_with_no_type_of_values_and_no_guard_is_an_error_that_names_it() {
    let (code, out) = typescript(&["check", "--plain", "tests/plain/unbounded_int.ts"]);
    assert_eq!(code, 2, "{out}");
    assert!(
        out.contains("missing-domain: tests/plain/unbounded_int.ts:") && out.contains("add.n has no domain: number has no values"),
        "{out}"
    );
}

#[test]
fn a_typescript_guard_gives_the_domain_and_a_collection_a_function_writes_does_not() {
    let (code, out) = typescript(&["check", "--plain", "tests/plain/pool_guarded.ts"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("7 states") && out.contains(r#"take.who ∈ {"a", "b", "c"}"#), "{out}");
    let (code, out) = typescript(&["check", "--plain", "tests/plain/guard_collection_written.ts"]);
    assert_eq!(code, 2, "{out}");
    assert!(out.contains("USERS in its guard is state, written at tests/plain/guard_collection_written.ts:12."), "{out}");
}

#[test]
fn a_throw_is_a_failure_with_the_calls_that_reach_it() {
    let (code, out) = typescript(&["check", "--plain", "tests/plain/pool_duplicate.ts"]);
    assert_eq!(code, 1, "{out}");
    assert!(
        out.contains("FAIL tests/plain/pool_duplicate.ts::pool_duplicate  assertion take at tests/plain/pool_duplicate.ts:15"),
        "{out}"
    );
    assert!(
        out.contains("1. init: free=2, held=Set {}")
            && out.contains(r#"2. take(who="a") at tests/plain/pool_duplicate.ts:11: free=1, held=Set {"a"}"#),
        "{out}"
    );
}

#[test]
fn inferred_shows_what_was_read_of_a_typescript_module() {
    let (code, out) = typescript(&["check", "--plain", "--inferred", "tests/plain/pool_guarded.ts"]);
    assert_eq!(code, 0, "{out}");
    assert!(
        out.starts_with("tests/plain/pool_guarded.ts::pool_guarded infers\n  constant USERS = [\"a\", \"b\", \"c\"]\n  state free = 2\n"),
        "{out}"
    );
    assert!(out.contains("    who in {\"a\", \"b\", \"c\"}, from the guard at line 13\n    guard line 13: return if !USERS.includes(who) || free === 0 || held.has(who)\n    update line 14: held.add(who)\n"), "{out}");
}

#[test]
fn without_a_front_end_a_typescript_module_is_an_error_that_says_so() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let out = Command::new(env!("CARGO_BIN_EXE_tanny"))
        .args(["check", "--plain", "tests/plain/pool.ts"])
        .env("TANNY_TYPESCRIPT", "/nonexistent/temporal-typing")
        .current_dir(root)
        .output()
        .unwrap();
    let text = String::from_utf8(out.stdout).unwrap();
    assert_eq!(out.status.code(), Some(2), "{text}");
    assert!(
        text.contains("tests/plain/pool.ts: no-front-end tanny reads TypeScript with temporal-typing's front-end, and finds none"),
        "{text}"
    );
}

#[test]
fn a_call_into_a_library_is_any_value_of_its_result_and_is_named_as_trusted() {
    let (code, out) = tanny(&["check", "--plain", "tests/plain/library_exists.py"]);
    assert_eq!(code, 0, "{out}");
    assert_eq!(
        out,
        "PASS tests/plain/library_exists.py::library_exists (extracted)  2 states; exists.return ∈ {False, True}; trusted: os.path.exists\n"
    );
    let (code, out) = typescript(&["check", "--plain", "tests/plain/library_roll.ts"]);
    assert_eq!(code, 0, "{out}");
    assert_eq!(out, "PASS tests/plain/library_roll.ts::library_roll  3 states; roll.return ∈ 0..2; trusted: fancy.roll\n");
}

#[test]
fn a_call_with_an_unknown_effect_is_refused_with_its_line() {
    let (code, out) = tanny(&["check", "--plain", "tests/plain/library_unknown.py"]);
    assert_eq!(code, 2, "{out}");
    assert!(out.contains("library_unknown.py:14: shutil.which is not read, and nothing says what it returns or changes"), "{out}");
    let (code, out) = typescript(&["check", "--plain", "tests/plain/library_unknown.ts"]);
    assert_eq!(code, 2, "{out}");
    assert!(out.contains("library_unknown.ts:") && out.contains("not-installed.roll is not read"), "{out}");
}

#[test]
fn a_stub_gives_the_result_of_a_call_and_a_failing_value_is_found() {
    let (code, out) = tanny(&["check", "--plain", "tests/plain/library_stub_fails.py"]);
    assert_eq!(code, 1, "{out}");
    assert!(out.starts_with("FAIL tests/plain/library_stub_fails.py::library_stub_fails (extracted)  assertion throw"), "{out}");
    let (_, out) = tanny(&["check", "--plain", "--inferred", "tests/plain/library_stub.py"]);
    assert!(out.contains("  call random.randint gives one of {0, 1, 2}, from the stub at line 24, trusted not to raise\n"), "{out}");
}

#[test]
fn a_redundant_invariant_and_the_write_sets_leave_the_reachable_states_as_they_were() {
    let (code, plain) = tanny(&["check", "tests/plain/pool.py"]);
    assert_eq!(code, 0, "{plain}");
    let (code, annotated) = tanny(&["check", "tests/plain/annotated_pool.py"]);
    assert_eq!(code, 0, "{annotated}");
    assert!(plain.contains("7 states") && annotated.contains("7 states"), "{plain}{annotated}");
}

#[test]
fn a_write_set_that_omits_a_variable_the_body_changes_fails_on_the_call_that_changes_it() {
    let (code, out) = tanny(&["check", "tests/plain/modifies_omits_held.py"]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("conformance take at tests/plain/modifies_omits_held.py:15: frame held"), "{out}");
}

#[test]
fn requires_and_a_where_on_a_parameter_leave_out_the_calls_that_fail_them() {
    for file in ["requires_limits_calls", "parameter_where"] {
        let (code, out) = tanny(&["check", &format!("tests/plain/{file}.py")]);
        assert_eq!(code, 0, "{out}");
        assert!(out.contains("4 states"), "{out}");
    }
}

#[test]
fn a_file_that_declares_a_model_is_still_a_specification() {
    let (code, out) = tanny(&["check", "tests/temporal-typing/examples/semaphore.py"]);
    assert_eq!(code, 0, "{out}");
    assert!(!out.contains("(extracted)"), "{out}");
}
