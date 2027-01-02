//! `check --replay`: run the program a FAIL was found in, with the
//! calls of its trace in order, and show the line the failure is on.

use std::io::Write;
use std::process::{Command, Stdio};

use serde_json::json;

use crate::check::Verdict;

/// The exceptions Python raises where Tanny's runtime error says `detail`: none
/// where the trace does not name one.
fn raised(kind: &str, detail: &str) -> Vec<&'static str> {
    if kind == "assertion" {
        return vec!["AssertionError"];
    }
    let named = |words: &[&str]| words.iter().any(|w| detail.contains(w));
    match () {
        _ if named(&["division or modulo by zero", "division by zero"]) => vec!["ZeroDivisionError"],
        _ if named(&["pop from empty list"]) => vec!["IndexError"],
        _ if named(&["not in list", "not in the sequence", "cannot unpack"]) => vec!["ValueError"],
        _ if named(&["read before it is assigned"]) => vec!["UnboundLocalError"],
        _ if named(&["an operation on None"]) => vec!["TypeError", "AttributeError"],
        _ if named(&["KeyError"]) => vec!["KeyError"],
        _ => Vec::new(),
    }
}

/// Whether the program fails as the verdict says: run by `python3`, which
/// prints each call with the values it changes. A FAIL of another kind is
/// not run: a property is evaluated by Tanny, not by the program. Only code
/// that was read as code is run: a specification's actions are not its functions.
pub(crate) fn run(v: &Verdict) -> bool {
    if !v.extracted {
        println!("replay: only a Python file read as code, with no Temporal Typing, is replayed");
        return false;
    }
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
    let job = json!({ "calls": v.calls, "variables": v.variables, "raised": raised(kind, &v.detail) });
    let _ = child.stdin.take().expect("piped").write_all(job.to_string().as_bytes());
    child.wait().is_ok_and(|s| s.success())
}

#[cfg(test)]
mod tests {
    use super::raised;

    #[test]
    fn a_runtime_error_names_the_exception_python_raises() {
        assert_eq!(raised("runtime", "integer division or modulo by zero"), ["ZeroDivisionError"]);
        assert_eq!(raised("runtime", "pop from empty list"), ["IndexError"]);
        assert_eq!(raised("assertion", "assert at line 3"), ["AssertionError"]);
        assert!(raised("runtime", "choose found no element").is_empty());
    }
}
