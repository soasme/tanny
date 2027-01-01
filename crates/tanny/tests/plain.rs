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
