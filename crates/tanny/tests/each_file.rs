//! `tanny check` reads each file as it is: Temporal Typing where it imports
//! it, else as the code it is.
use std::path::Path;
use std::process::Command;

const CODE: &str = "free = 2\n\n\ndef take():\n    global free\n    if free > 0:\n        free -= 1\n    assert free >= 0\n";

const SPEC: &str = r#"
from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Invariant, Model, State, prime, spec


@spec(small=Invariant(lambda s: s.n <= 3))
@dataclass
class Counter:
    n: State[int] = 0

    def inc(self) -> Annotated[None, Action(lambda s: s.n < 3 and prime(s.n) == s.n + 1)]:
        if self.n >= 3:
            raise ValueError("done")
        self.n += 1


model = Model(Counter, check_deadlock=False)
"#;

fn check(dir: &Path, args: &[&str]) -> (Option<i32>, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_tanny")).arg("check").args(args).current_dir(dir).output().unwrap();
    (out.status.code(), String::from_utf8(out.stdout).unwrap())
}

fn write(dir: &Path, files: &[(&str, &str)]) {
    for (name, text) in files {
        std::fs::write(dir.join(name), text).unwrap();
    }
}

#[test]
fn code_is_checked_with_no_flag_and_says_it_was_extracted() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), &[("pool.py", CODE)]);
    let (code, text) = check(dir.path(), &["pool.py"]);
    assert_eq!(code, Some(0), "{text}");
    assert!(text.starts_with("PASS pool.py::pool (extracted)  3 states"), "{text}");
}

#[test]
fn plain_is_an_alias_that_changes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), &[("pool.py", CODE), ("counter.py", SPEC)]);
    for file in ["pool.py", "counter.py"] {
        assert_eq!(check(dir.path(), &[file]), check(dir.path(), &["--plain", file]));
    }
}

#[test]
fn a_specification_is_checked_as_written() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), &[("counter.py", SPEC)]);
    let (code, text) = check(dir.path(), &["counter.py"]);
    assert_eq!(code, Some(0), "{text}");
    assert!(text.starts_with("PASS counter.py::model  "), "{text}");
}

#[test]
fn a_file_with_both_is_checked_as_the_specification() {
    let dir = tempfile::tempdir().unwrap();
    let both = format!("{SPEC}\n\nfree = 2\n\n\ndef take():\n    global free\n    free -= 1\n    assert free >= 0\n");
    write(dir.path(), &[("both.py", &both)]);
    let (code, text) = check(dir.path(), &["both.py"]);
    assert_eq!(code, Some(0), "{text}");
    assert_eq!(text.lines().count(), 1, "{text}");
    assert!(text.starts_with("PASS both.py::model  "), "{text}");
}

#[test]
fn a_directory_reads_each_file_its_own_way() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), &[("pool.py", CODE), ("counter.py", SPEC), ("helper.py", "def _double(x):\n    return 2 * x\n")]);
    let (code, text) = check(dir.path(), &["."]);
    assert_eq!(code, Some(0), "{text}");
    assert!(text.contains("PASS ./counter.py::model  "), "{text}");
    assert!(text.contains("PASS ./pool.py::pool (extracted)  "), "{text}");
    assert!(text.ends_with("skipped 1 file with nothing to check\n"), "{text}");
}

#[test]
fn a_directory_with_nothing_to_check_passes_and_says_so() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), &[("a.py", "def _f(x):\n    return x\n"), ("b.py", "import os\n")]);
    let (code, text) = check(dir.path(), &["."]);
    assert_eq!(code, Some(0), "{text}");
    assert_eq!(text, "skipped 2 files with nothing to check\n");
}

#[test]
fn a_file_named_with_nothing_to_check_is_an_error() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), &[("a.py", "def _f(x):\n    return x\n")]);
    let (code, text) = check(dir.path(), &["a.py"]);
    assert_eq!(code, Some(2), "{text}");
    assert!(text.contains("no-actions"), "{text}");
}

#[test]
fn what_extraction_refuses_is_never_a_pass() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), &[("bad.py", "import random\nn = 0\n\n\ndef bump():\n    global n\n    n = random.randint(0, 3)\n")]);
    let (code, text) = check(dir.path(), &["bad.py"]);
    assert_eq!(code, Some(2), "{text}");
    assert!(text.starts_with("ERROR bad.py::bad (extracted)  "), "{text}");
}
