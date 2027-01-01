//! `check --plain --replay`: run the program a FAIL was found in, with the
//! calls of its trace in order, and show the line the failure is on.

use std::io::Write;
use std::process::{Command, Stdio};

use serde_json::json;

use crate::check::Verdict;

/// Whether the program fails as the verdict says: run by `python3`, which
/// prints each call with the values it changes. A FAIL of another kind is
/// not run: a property is evaluated by Tanny, not by the program.
pub(crate) fn run(v: &Verdict) -> bool {
    let (Some(kind @ ("assertion" | "runtime")), Some(_)) = (v.kind.as_deref(), &v.failing) else {
        println!("replay: only an assertion or a runtime failure with a failing call is replayed");
        return true;
    };
    let line = v.at.as_deref().filter(|_| kind == "assertion").and_then(|a| a.rsplit_once(':')).map_or("", |(_, l)| l);
    let child =
        Command::new("python3").args(["-c", include_str!("replay.py"), &v.file, &v.model, kind, line]).stdin(Stdio::piped()).spawn();
    let Ok(mut child) = child else {
        println!("replay: cannot run python3");
        return false;
    };
    let job = json!({ "calls": v.calls, "variables": v.variables });
    let _ = child.stdin.take().expect("piped").write_all(job.to_string().as_bytes());
    child.wait().is_ok_and(|s| s.success())
}
