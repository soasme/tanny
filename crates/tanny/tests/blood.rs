//! `tanny check` and `tanny translate` of Blood packages (docs/blood.md): the
//! programs of tests/blood, with the model of each as a golden in
//! tests/blood/expected. They need the Blood compiler, which decides what a
//! program means, at the version the goldens were written with: they skip
//! without it, and fail without it where TANNY_REQUIRE_BLOOD is set, as in CI.
//! BLESS=1 writes the goldens.

use std::path::{Path, PathBuf};
use std::process::Command;

/// The compiler release of the goldens.
const COMPILER: &str = "0.0.26";

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn tanny(args: &[&str]) -> (i32, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_tanny")).args(args).current_dir(root()).output().unwrap();
    (out.status.code().unwrap(), String::from_utf8(out.stdout).unwrap(), String::from_utf8(out.stderr).unwrap())
}

/// Whether the compiler of the goldens is here; else why the test stops.
fn compiler() -> bool {
    let command = std::env::var("TANNY_BLOOD").unwrap_or_else(|_| "blood".into());
    let version = Command::new(&command).arg("--version").output().ok().and_then(|o| String::from_utf8(o.stdout).ok()).unwrap_or_default();
    if version.starts_with(&format!("blood {COMPILER} ")) {
        return true;
    }
    assert!(std::env::var_os("TANNY_REQUIRE_BLOOD").is_none(), "blood {COMPILER} is required, and `{command} --version` says {version:?}");
    eprintln!("skipped: blood {COMPILER} is not here (`{command} --version` says {version:?})");
    false
}

/// `text` is the golden `tests/blood/expected/NAME`, which BLESS=1 writes.
fn golden(name: &str, text: &str) {
    let path = root().join("tests/blood/expected").join(name);
    if std::env::var_os("BLESS").is_some() {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, text).unwrap();
    }
    let want = std::fs::read_to_string(&path).unwrap_or_else(|_| panic!("no golden {}: BLESS=1 writes it", path.display()));
    assert_eq!(text, want, "{name} differs from its golden: BLESS=1 writes it");
}

/// The verdict of a package, its exit code, and its model when it has one.
fn program(name: &str, code: i32, start: &str, has_model: bool) {
    if !compiler() {
        return;
    }
    let dir = format!("tests/blood/{name}");
    let (got, out, err) = tanny(&["check", &dir]);
    assert_eq!(got, code, "{name}: {out}{err}");
    assert!(out.starts_with(start), "{name}: {out}");
    golden(&format!("{name}.check"), &out);
    let (got, model, err) = tanny(&["translate", &dir, name]);
    if has_model {
        assert_eq!(got, 0, "{name}: {err}");
        golden(&format!("{name}.tla"), &model);
    } else {
        assert_eq!(got, 2, "{name}: {model}");
    }
}

#[test]
fn a_pool_of_slots_passes() {
    program("pool", 0, "PASS tests/blood/pool/main.blood::pool (extracted)  3 states\n", true);
}

#[test]
fn loops_branches_and_a_flag_pass_with_the_values_of_their_parameters() {
    program(
        "ticks",
        0,
        "PASS tests/blood/ticks/main.blood::ticks (extracted)  16 states; advance.by ∈ 1..3, reset.hard ∈ {false, true}\n",
        true,
    );
}

#[test]
fn a_match_on_an_enum_of_the_state_and_of_a_parameter_passes() {
    program("gate", 0, "PASS tests/blood/gate/main.blood::gate (extracted)  9 states; reset.to ∈ {Idle, Busy, Done}\n", true);
}

#[test]
fn an_approval_that_does_not_count_the_ones_before_it_is_a_race_the_assert_finds() {
    let start =
        "FAIL tests/blood/account_race/main.blood::account_race (extracted)  assertion pay at tests/blood/account_race/main.blood:15";
    program("account_race", 1, start, true);
    if !compiler() {
        return;
    }
    // the trace is the calls that lead to the failing assert, on the lines of the source
    let (_, out, _) = tanny(&["check", "tests/blood/account_race"]);
    assert!(out.contains("2. approve(amount=1) at tests/blood/account_race/main.blood:8: approved=1\n"), "{out}");
    assert!(out.contains("3. approve(amount=2) at tests/blood/account_race/main.blood:8: approved=3\n"), "{out}");
}

#[test]
fn arithmetic_boolean_operators_and_every_kind_of_loop_pass() {
    program(
        "ops",
        0,
        "PASS tests/blood/ops/main.blood::ops (extracted)  89 states; mix.d ∈ 0..3, mix.on ∈ {false, true}, split.by ∈ 1..3\n",
        true,
    );
}

#[test]
fn two_tasks_that_read_a_seat_and_then_take_it_book_it_twice() {
    let start = "FAIL tests/blood/seats_race/main.blood::seats_race (extracted)  assertion step_1 at tests/blood/seats_race/main.blood:15";
    program("seats_race", 1, start, true);
    if !compiler() {
        return;
    }
    // each task reads the seat before the other takes it; the atomics are where the tasks interleave
    let (_, out, _) = tanny(&["check", "tests/blood/seats_race"]);
    assert!(out.contains("start_reserve_1() at tests/blood/seats_race/main.blood:9: t1_pc=1\n"), "{out}");
    assert!(out.contains("booked=2"), "{out}");
    assert!(!out.contains("i0_r_"), "a trace shows no local of a task: {out}");
}

#[test]
fn a_seat_taken_by_one_atomic_swap_is_booked_once() {
    program("seats_fixed", 0, "PASS tests/blood/seats_fixed/main.blood::seats_fixed (extracted)  56 states\n", true);
}

#[test]
fn the_approval_that_counts_the_ones_before_it_passes() {
    program(
        "account_fixed",
        0,
        "PASS tests/blood/account_fixed/main.blood::account_fixed (extracted)  6 states; approve.amount ∈ {1, 2}\n",
        true,
    );
}

#[test]
fn a_state_in_a_namespace_and_a_file_of_its_own_passes() {
    program("tank", 0, "PASS tests/blood/tank/src/state.blood::tank (extracted)  4 states\n", true);
}

#[test]
fn a_requires_keeps_an_action_from_being_called_and_an_ensures_that_fails_is_a_failure() {
    program("vault", 0, "PASS tests/blood/vault/main.blood::vault (extracted)  9 states\n", true);
    let start = "FAIL tests/blood/vault_broken/main.blood::vault_broken (extracted)  runtime take at tests/blood/vault_broken/main.blood:6: ensures violation\n";
    program("vault_broken", 1, start, true);
}

#[test]
fn an_overflow_the_compiler_traps_is_a_failure_of_the_model() {
    if !compiler() {
        return;
    }
    let (code, out, _) = tanny(&["check", "tests/blood/overflow"]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("runtime grow at tests/blood/overflow/main.blood:7: integer overflow"), "{out}");
    golden("overflow.check", &out);
}

/// Each refusal names the construct and the line.
#[test]
fn what_tanny_does_not_read_is_refused_by_name() {
    let refused = [
        ("refused_fails", "refused_fails.push has `fails`", 7),
        ("refused_tasks", "refused_tasks.record has `needs`: Blood's concurrency", 5),
        ("refused_sync", "refused_sync.record uses `Mutex`: Blood's concurrency", 6),
        ("refused_cas", "refused_cas.bump uses compare_exchange", 5),
        ("refused_mixed", "refused_mixed.set takes the state as `mut`, and the state has atomics", 9),
        ("refused_provide", "refused_provide.record uses `provide`: Blood's effects", 6),
        ("refused_collection", "refused_collection.note uses something tanny does not read yet", 5),
        ("refused_default", "field level of refused_default.Gauge has no default", 3),
        (
            "refused_domain",
            "missing-domain: tests/blood/refused_domain/main.blood:5: add.n has no domain: u8 has no values to call with",
            5,
        ),
    ];
    for (name, says, line) in refused {
        let want = format!("tests/blood/{name}/main.blood:{line}");
        if !compiler() {
            return;
        }
        let (code, out, _) = tanny(&["check", &format!("tests/blood/{name}")]);
        assert_eq!(code, 2, "{name}: {out}");
        assert!(out.starts_with("ERROR "), "{out}");
        assert!(out.contains(says) && out.contains(&want), "{name}: {out}");
        golden(&format!("{name}.check"), &out);
    }
}

#[test]
fn mutate_and_replay_say_they_do_not_read_blood() {
    if !compiler() {
        return;
    }
    let (code, _, err) = tanny(&["mutate", "tests/blood/pool"]);
    assert_eq!(
        (code, err.as_str()),
        (2, "tanny mutate does not read Blood: a mutant would change the IR of the compiler, not the program\n")
    );
    let (code, out, _) = tanny(&["check", "--replay", "tests/blood/account_race"]);
    assert_eq!(code, 2, "{out}");
    assert!(out.ends_with("replay: Blood is not replayed: a `blood test` that makes the calls of the trace runs them\n"), "{out}");
    let (code, out, _) = tanny(&["check", "--inductive", "tests/blood/pool"]);
    assert_eq!(code, 2, "{out}");
    assert!(out.contains("an inductive check ranges each variable over its type's domain"), "{out}");
}

#[test]
fn a_directory_of_packages_is_checked_package_by_package() {
    if !compiler() {
        return;
    }
    let (code, out, _) = tanny(&["check", "tests/blood"]);
    assert_eq!(code, 2, "{out}");
    assert!(out.contains("PASS tests/blood/pool/main.blood::pool"), "{out}");
    assert!(out.contains("FAIL tests/blood/account_race/main.blood::account_race"), "{out}");
}

#[test]
fn without_the_compiler_the_file_is_unread_and_says_how_to_get_it() {
    let out = Command::new(env!("CARGO_BIN_EXE_tanny"))
        .args(["check", "tests/blood/pool"])
        .env("TANNY_BLOOD", "/nonexistent/blood")
        .current_dir(root())
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout).to_string() + &String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(2), "{text}");
    assert!(text.contains("no-front-end tanny reads Blood with its compiler"), "{text}");
}

/// Blood's own `blood test` runs the calls of a trace, in a copy of the package with a test that makes them.
fn replay(name: &str, test: &str) -> String {
    let dir = tempfile::tempdir().unwrap();
    let copy = dir.path().join(name);
    std::fs::create_dir_all(&copy).unwrap();
    for f in ["package.blood", "main.blood"] {
        std::fs::copy(root().join("tests/blood").join(name).join(f), copy.join(f)).unwrap();
    }
    let mut source = std::fs::read_to_string(copy.join("main.blood")).unwrap();
    source.push_str(test);
    std::fs::write(copy.join("main.blood"), source).unwrap();
    let command = std::env::var("TANNY_BLOOD").unwrap_or_else(|_| "blood".into());
    let out = Command::new(command).arg("test").current_dir(&copy).output().unwrap();
    assert!(!out.status.success(), "the trace of {name} does not fail in Blood");
    String::from_utf8_lossy(&out.stdout).to_string() + &String::from_utf8_lossy(&out.stderr)
}

#[test]
fn blood_fails_the_calls_of_each_trace_tanny_reports_where_tanny_says() {
    if !compiler() {
        return;
    }
    let race = replay(
        "account_race",
        "
test \"the trace\" {
    let a = Account {}
    let .Some(one) = Amount.check(1) else { return }
    let .Some(two) = Amount.check(2) else { return }
    approve(mut a, one)
    approve(mut a, two)
    pay(mut a)
}
",
    );
    assert!(race.contains("blood trap: assertion_failed in account_race:account_race.pay at main.blood:15"), "{race}");
    let over = replay(
        "overflow",
        "
test \"the trace\" {
    let m = Meter {}
    let .Some(a) = Big.check(100) else { return }
    let .Some(b) = Big.check(156) else { return }
    grow(mut m, a)
    grow(mut m, b)
}
",
    );
    assert!(over.contains("blood trap: integer_overflow in overflow:overflow.grow"), "{over}");
    let post = replay("vault_broken", "\ntest \"the trace\" {\n    let v = Vault {}\n    let r = take(mut v)\n}\n");
    assert!(post.contains("blood trap: ensures_violation in vault_broken:vault_broken.take"), "{post}");
}

#[cfg(unix)]
#[test]
fn another_release_of_the_compiler_is_not_read() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let fake = dir.path().join("blood");
    std::fs::write(&fake, "#!/bin/sh\necho 'blood 0.0.99 (#abc)'\n").unwrap();
    std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_tanny"))
        .args(["check", "tests/blood/pool"])
        .env("TANNY_BLOOD", &fake)
        .current_dir(root())
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stderr).to_string() + &String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(2), "{text}");
    assert!(
        text.contains(&format!("tanny reads Blood release {COMPILER}, and `{} --version` says blood 0.0.99 (#abc)", fake.display())),
        "{text}"
    );
}
