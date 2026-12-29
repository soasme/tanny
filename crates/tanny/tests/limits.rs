//! `tanny check --timeout` and `--memory`: a run of the checker stopped at a
//! limit has no verdict.

use std::path::Path;
use std::process::Command;

/// A billion states: no run finishes it.
const LARGE: &str = r#"
from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Invariant, Model, State, spec


@spec(ok=Invariant(lambda s: s.a >= 0))
@dataclass
class Large:
    a: State[int] = 0
    b: State[int] = 0
    c: State[int] = 0

    def up_a(self) -> Annotated[None, Action()]:
        self.a = (self.a + 1) % 1000

    def up_b(self) -> Annotated[None, Action()]:
        self.b = (self.b + 1) % 1000

    def up_c(self) -> Annotated[None, Action()]:
        self.c = (self.c + 1) % 1000


model = Model(Large)
"#;

fn tanny(dir: &Path, args: &[&str]) -> (i32, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_tanny")).args(args).current_dir(dir).output().unwrap();
    (out.status.code().unwrap(), String::from_utf8(out.stdout).unwrap())
}

#[test]
fn a_check_past_a_limit_is_an_error_of_that_kind() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("large.py"), LARGE).unwrap();
    for (flags, kind) in [
        (&["--timeout", "1"][..], "timeout"),
        (&["--memory", "1M"][..], "memory"),
        (&["--timeout", "1", "--simulate", "1000000000"][..], "timeout"),
    ] {
        let (code, out) = tanny(dir.path(), &[&["check"], flags, &["large.py"]].concat());
        assert_eq!(code, 2, "{flags:?}: {out}");
        assert!(out.starts_with(&format!("ERROR large.py::model  {kind}: The check ran out of ")), "{flags:?}: {out}");
    }
}

#[test]
fn a_size_is_a_number_with_a_unit_of_1024() {
    let dir = tempfile::tempdir().unwrap();
    for bad in ["0", "2T", "M", "-1", "1.5G"] {
        assert_eq!(tanny(dir.path(), &["check", "--memory", bad, "."]).0, 2, "{bad}");
    }
    assert_eq!(tanny(dir.path(), &["check", "--timeout", "0", "."]).0, 2);
    assert_eq!(tanny(dir.path(), &["check", "--memory", "2g", "."]).0, 0);
}
