//! `tanny check --plain` without hints: what it infers, and what it refuses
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
    let (code, guarded) = tanny(&["check", "--plain", "tests/plain/pool_guarded.py"]);
    assert_eq!(code, 0, "{guarded}");
    // the pool of Literal hints reaches the same 7 states
    let (_, hinted) = tanny(&["check", "--plain", "tests/plain/pool.py"]);
    assert!(hinted.contains("7 states") && guarded.contains("7 states"), "{hinted}{guarded}");
    assert!(guarded.contains("take.who ∈ {'a', 'b', 'c'}"), "{guarded}");
}

#[test]
fn a_list_or_set_no_function_writes_is_a_constant_that_gives_the_domain() {
    let (_, tuple) = tanny(&["check", "--plain", "tests/plain/pool_guarded.py"]);
    for file in ["pool_guarded_list", "pool_guarded_set"] {
        let (code, out) = tanny(&["check", "--plain", &format!("tests/plain/{file}.py")]);
        assert_eq!(code, 0, "{out}");
        assert!(out.contains("7 states") && tuple.contains("7 states"), "{tuple}{out}");
        assert!(out.contains("take.who ∈ {'a', 'b', 'c'}"), "{out}");
    }
}

#[test]
fn a_list_an_action_writes_is_state_and_the_error_names_the_write() {
    let (code, out) = tanny(&["check", "--plain", "tests/plain/guard_collection_written.py"]);
    assert_eq!(code, 2, "{out}");
    assert!(
        out.contains("take.who has no domain: USERS in its guard is state, written at tests/plain/guard_collection_written.py:19."),
        "{out}"
    );
}

#[test]
fn inferred_shows_state_domains_guards_and_updates_with_their_lines() {
    let (code, out) = tanny(&["check", "--plain", "--inferred", "tests/plain/pool_guarded.py"]);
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
    let (_, out) = tanny(&["check", "--plain", "--inferred", "tests/plain/pool.py"]);
    assert!(out.contains("    who in {'a', 'b', 'c'}, from the hint Literal[\"a\", \"b\", \"c\"]\n"), "{out}");
}

#[test]
fn an_unbounded_int_is_an_error_that_names_the_parameter() {
    let (code, out) = tanny(&["check", "--plain", "tests/plain/unbounded_int.py"]);
    assert_eq!(code, 2, "{out}");
    let want = "ERROR tests/plain/unbounded_int.py::unbounded_int  missing-domain: tests/plain/unbounded_int.py:10: \
add.n has no domain: int has no values to call with. \
Hint it as n: Literal[1, 2], or begin add with `if n not in (1, 2): return`";
    assert!(out.starts_with(want), "{out}");
}

#[test]
fn a_parameter_with_no_hint_and_no_guard_is_an_error_that_names_it() {
    let (_, out) = tanny(&["check", "--plain", "tests/plain/guard_not_first.py"]);
    assert!(out.contains("bump.n has no domain: it has no hint and no opening guard."), "{out}");
}

#[test]
fn a_guard_that_lets_other_values_through_is_no_domain() {
    let (code, out) = tanny(&["check", "--plain", "tests/plain/guard_and.py"]);
    assert_eq!(code, 2, "{out}");
    assert!(out.contains("bump.n has no domain"), "{out}");
}

#[test]
fn a_write_before_an_early_return_is_kept() {
    let (code, out) = tanny(&["check", "--plain", "tests/plain/early_return_keeps_writes.py"]);
    assert_eq!(code, 1, "{out}");
    assert!(out.starts_with("FAIL tests/plain/early_return_keeps_writes.py::early_return_keeps_writes  assertion look"), "{out}");
    assert!(out.contains("poke()"), "{out}");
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
        "PASS tests/plain/library_exists.py::library_exists  2 states; exists.return ∈ {False, True}; trusted: os.path.exists\n"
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
    assert!(out.starts_with("FAIL tests/plain/library_stub_fails.py::library_stub_fails  assertion throw"), "{out}");
    let (_, out) = tanny(&["check", "--plain", "--inferred", "tests/plain/library_stub.py"]);
    assert!(out.contains("  call random.randint gives one of {0, 1, 2}, from the stub at line 24, trusted not to raise\n"), "{out}");
}
