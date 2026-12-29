//! `tanny check --trace FILE`: whether a trace of the implementation, its
//! states logged as it ran, is a behavior of the model, as MongoDB, Azure
//! CCF and etcd check their systems' logs against their specs. Manyan's
//! `-validateTrace` searches the behaviors whose states are the trace's;
//! Tanny gives it the trace in the translation's terms, in ITF.

use std::path::Path;

use manyan::{Options, Status, Value as Tla};
use serde_json::{Map, Value as Json, json};
use tanny_ir::ir::Value as Ir;

use crate::check::{Job, TRACE, Verdict, domain, judge, limit, run_with, steps, trace};

/// Each state of the trace: the index of each variable it names, in
/// `Job::variables`, and its value.
type State = Vec<(usize, Tla)>;

/// The verdict of the trace at `path` against the job's model.
pub(crate) fn validated(v: &mut Verdict, t: &Job, path: &Path) {
    let states = match read(t, path) {
        Ok(s) => s,
        Err(e) => {
            v.kind = Some("bad-trace".into());
            v.detail = format!("{}: {e}", path.display());
            return;
        }
    };
    let dir = match tempfile::tempdir() {
        Ok(d) => d,
        Err(e) => {
            v.kind = Some("internal".into());
            v.detail = e.to_string();
            return;
        }
    };
    let itf = dir.path().join("trace.itf.json");
    if let Err(e) = std::fs::write(&itf, itf_text(t, &states)) {
        v.kind = Some("internal".into());
        v.detail = e.to_string();
        return;
    }
    // the behaviors themselves: no invariant, and no bound but the trace's
    let mut job = t.clone();
    job.cfg = t
        .cfg
        .lines()
        .filter(|l| !["INVARIANT", "PROPERTY", "CONSTRAINT", "ACTION_CONSTRAINT", "SYMMETRY"].iter().any(|k| l.starts_with(k)))
        .map(|l| format!("{l}\n"))
        .collect();
    let options = Options { check_deadlock: false, validate_trace: Some(itf), ..t.options() };
    let o = match run_with(&job, &options) {
        Ok(o) => o,
        Err(e) => {
            v.kind = Some("internal".into());
            v.detail = e;
            return;
        }
    };
    match o.status {
        Status::Timeout => return limit(v, &o, "timeout"),
        Status::Memory => return limit(v, &o, "memory"),
        _ => {}
    }
    let n = states.len();
    let shown = |i: usize| -> String {
        states[i].iter().map(|(j, x)| format!("{}={}", t.variables[*j].0, t.show.var(*j, x))).collect::<Vec<_>>().join(", ")
    };
    let state =
        |i: usize| if states[i].is_empty() { format!("state {}, any state", i + 1) } else { format!("state {}, {}", i + 1, shown(i)) };
    if o.output.contains("are a behavior of the specification.") {
        v.verdict = "PASS";
        v.detail = format!("the trace's {n} states are a behavior of the model");
    } else if o.output.contains("No initial state of the specification is the trace's first state.") {
        v.verdict = "FAIL";
        v.kind = Some("trace".into());
        v.detail = format!("no initial state is the trace's {}", state(0));
    } else if let Some(k) = first_unmatched(&o.output) {
        v.verdict = "FAIL";
        v.kind = Some("trace".into());
        v.detail = format!("no step of the model from the trace's first {} states reaches its {}", k - 1, state(k - 1));
        // an argument the implementation took, outside the model's domains, is no step of it
        if !t.domains.is_empty() {
            let shown: Vec<String> = t.domains.iter().map(|(k, vs)| format!("{k} ∈ {}", domain(vs))).collect();
            v.detail.push_str(&format!("; its steps take {}", shown.join(", ")));
        }
        v.trace = trace(t, &o, false);
        v.shown = trace(t, &o, true);
        v.set_steps(steps(t, &o));
    } else {
        // an error in the model's own steps, as a check finds it
        judge(v, &job, &o);
        if v.verdict == "PASS" {
            v.verdict = "ERROR";
            v.kind = Some("internal".into());
            v.detail = format!("Manyan neither found nor refused the trace's behavior: {}", o.output.trim());
        }
    }
}

/// N of `No behavior of the specification has the trace's first N states.`
fn first_unmatched(output: &str) -> Option<usize> {
    let rest = output.split_once("No behavior of the specification has the trace's first ")?.1;
    rest.split_whitespace().next()?.parse().ok()
}

/// The trace's states: ndJSON, an object a line, of the variables' values
/// in Temporal IR by their source names; or one JSON array of them. A
/// field from `#` on, as ITF's `#meta`, or of a name with `::`, as Quint's
/// `mbt::actionTaken`, is no variable; the first state's `#temporal_trace`
/// is the trace's version, 0 if none.
fn read(t: &Job, path: &Path) -> Result<Vec<State>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let objects: Vec<(usize, Json)> = if text.trim_start().starts_with('[') {
        let all: Vec<Json> = serde_json::from_str(&text).map_err(|e| e.to_string())?;
        all.into_iter().enumerate().map(|(i, x)| (i + 1, x)).collect()
    } else {
        let mut out = Vec::new();
        for (i, line) in text.lines().enumerate().filter(|(_, l)| !l.trim().is_empty()) {
            out.push((i + 1, serde_json::from_str(line).map_err(|e| format!("line {}: {e}", i + 1))?));
        }
        out
    };
    if objects.is_empty() {
        return Err("the trace has no states".into());
    }
    if let Some(version) = objects[0].1.get("#temporal_trace").filter(|v| v.as_u64() != Some(TRACE.into())) {
        return Err(format!("the trace is of version {version}, and Tanny reads version {TRACE}"));
    }
    let names = || t.variables.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>().join(", ");
    let mut states = Vec::new();
    for (line, object) in objects {
        let Json::Object(fields) = object else { return Err(format!("line {line}: a state is an object of the variables' values")) };
        let mut state = State::new();
        for (name, value) in fields {
            if name.starts_with('#') || name.contains("::") {
                continue;
            }
            let Some(j) = t.variables.iter().position(|(n, _)| *n == name) else {
                return Err(format!("line {line}: the model has no variable {name}, but {}", names()));
            };
            let ir: Ir =
                serde_json::from_value(value.clone()).map_err(|_| format!("line {line}: {name}: {value} is no Temporal IR value"))?;
            // a value of another type, as "None" for None, which ITF writes alike
            if !t.show.fits(j, &ir) {
                return Err(format!("line {line}: {name}: {value} is no value of {name}'s type"));
            }
            let tla = t.show.tla_of(&ir).ok_or_else(|| format!("line {line}: {name}: {value} is no value of the model's language"))?;
            state.push((j, tla));
        }
        states.push(state);
    }
    Ok(states)
}

/// The trace in ITF, for Manyan: each variable by its TLA⁺ name.
fn itf_text(t: &Job, states: &[State]) -> String {
    let states: Vec<Json> =
        states.iter().map(|s| Json::Object(s.iter().map(|(j, x)| (t.variables[*j].1.clone(), itf(x))).collect::<Map<_, _>>())).collect();
    let vars: Vec<&str> = t.variables.iter().map(|(_, tla)| tla.as_str()).collect();
    json!({ "#meta": { "format": "ITF" }, "vars": vars, "states": states }).to_string()
}

/// A TLA⁺ value in ITF, as Manyan reads it: a model value is a string,
/// which it reads as the model value of that name.
fn itf(v: &Tla) -> Json {
    let all = |xs: &[Tla]| xs.iter().map(itf).collect::<Vec<_>>();
    match v {
        Tla::Bool(b) => json!(b),
        Tla::Int(i) => json!({ "#bigint": i.to_string() }),
        Tla::Str(s) | Tla::Model(s) | Tla::Other(s) => json!(s),
        Tla::Tuple(xs) => json!({ "#tup": all(xs) }),
        Tla::Set(xs) => json!({ "#set": all(xs) }),
        Tla::Function(kvs) => json!({ "#map": kvs.iter().map(|(k, x)| json!([itf(k), itf(x)])).collect::<Vec<_>>() }),
    }
}
