//! `check --replay`: run the program a FAIL was found in, with the
//! calls of its trace in order, and show the line the failure is on.

use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

use serde_json::json;

use crate::check::Verdict;

/// The exceptions Python raises where Tanny's runtime error says `detail`: none
/// where the trace does not name one. An assertion's is read from its line.
fn raised(detail: &str) -> Vec<&'static str> {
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

/// Whether the program fails as the verdict says: run by `python3` or, of a
/// TypeScript module, `node`, which prints each call with the values it
/// changes. Of an assertion or a runtime failure it ends in the call that
/// fails; of a property that a loop breaks, it runs the prefix and the loop
/// once, and says which state repeats. A FAIL of another kind is not run: an
/// invariant is evaluated by Tanny, not by the program. Only code that was
/// read as code is run: a specification's actions are not its functions.
pub(crate) fn run(v: &Verdict, plain: bool) -> bool {
    let typescript = crate::ir::is_typescript(Path::new(&v.file));
    if crate::blood::is_blood(Path::new(&v.file)) {
        println!("replay: Blood is not replayed: a `blood test` that makes the calls of the trace runs them");
        return false;
    }
    if !(v.extracted || typescript && plain) {
        println!("replay: only code read as code is replayed: a Python file with no Temporal Typing, or a TypeScript module with --plain");
        return false;
    }
    let kind = match (v.kind.as_deref(), &v.failing, v.loop_to) {
        (Some(kind @ ("assertion" | "runtime")), Some(_), _) => kind,
        (Some("property"), _, Some(_)) => "property",
        _ => {
            println!("replay: only an assertion or a runtime failure with a failing call, or a property a loop breaks, is replayed");
            return true;
        }
    };
    let line = v.at.as_deref().filter(|_| kind == "assertion").and_then(|a| a.rsplit_once(':')).map_or("", |(_, l)| l);
    let mut command = if typescript {
        let mut node = Command::new("node");
        node.args(["--input-type=module", "-e", include_str!("replay.mjs")]).arg(crate::ir::front_end(Path::new(&v.file)));
        node
    } else {
        let mut python = Command::new("python3");
        python.args(["-c", include_str!("replay.py")]);
        python
    };
    let Ok(mut child) = command.args([&v.file, &v.model, kind, line]).stdin(Stdio::piped()).spawn() else {
        println!("replay: cannot run {}", if typescript { "node" } else { "python3" });
        return false;
    };
    let raised = if typescript { Vec::new() } else { raised(&v.detail) };
    let job = json!({ "calls": v.calls, "variables": v.variables, "raised": raised, "loop_to": v.loop_to });
    let _ = child.stdin.take().expect("piped").write_all(job.to_string().as_bytes());
    child.wait().is_ok_and(|s| s.success())
}

#[cfg(test)]
mod tests {
    use super::raised;

    #[test]
    fn a_runtime_error_names_the_exception_python_raises() {
        assert_eq!(raised("integer division or modulo by zero"), ["ZeroDivisionError"]);
        assert_eq!(raised("pop from empty list"), ["IndexError"]);
        assert!(raised("choose found no element").is_empty());
    }
}
