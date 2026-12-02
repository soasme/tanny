//! `tanny check`: a verdict for each model (docs/checker.md §7, §8).

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use manyan::{Options, Status, Value as Tla};
use serde::Serialize;
use tanny_cli::{CheckArgs, TranslateArgs};
use tanny_frontend::{Diagnostic, Model, Program, Severity, Type, Value};
use tanny_translate::{Obligation, PRELUDE, Translation};

/// Version of the `tanny check --json` and `tanny translate --json` schemas.
pub const SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Serialize)]
pub struct CheckReport {
    pub schema_version: u32,
    pub verdicts: Vec<Verdict>,
    pub diagnostics: Vec<String>,
    pub unread: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct TranslateError {
    pub code: String,
    pub detail: String,
}

#[derive(Debug, Serialize)]
pub struct TranslatedModel {
    pub model: String,
    pub error: Option<TranslateError>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub modules: Option<Vec<(String, String)>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cfg: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct TranslateReport {
    pub schema_version: u32,
    pub prelude: &'static str,
    pub models: Vec<TranslatedModel>,
    pub unread: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct Verdict {
    pub file: String,
    pub model: String,
    /// PASS, FAIL or ERROR.
    pub verdict: &'static str,
    /// A FAIL's or ERROR's kind: `invariant`, `conformance`, `unsupported`, ...
    pub kind: Option<String>,
    /// What failed: the clause, action or function.
    pub name: Option<String>,
    pub detail: String,
    pub warnings: Vec<String>,
    pub trace: Vec<String>,
}

impl Verdict {
    pub(crate) fn line(&self) -> String {
        let what = [self.kind.as_deref(), self.name.as_deref()].into_iter().flatten().collect::<Vec<_>>().join(" ");
        let mut out = format!("{} {}::{}  ", self.verdict, self.file, self.model);
        if !what.is_empty() {
            out.push_str(&what);
            if !self.detail.is_empty() {
                out.push_str(": ");
            }
        }
        out.push_str(&self.detail);
        if !self.warnings.is_empty() {
            out.push_str(&format!(" (warns {})", self.warnings.join(", ")));
        }
        for t in &self.trace {
            out.push_str("\n    ");
            out.push_str(t);
        }
        out
    }
}

fn diagnostic(d: &Diagnostic) -> String {
    format!("{}: {} {}", d.loc, d.code, d.message)
}

pub fn check_report(paths: &[PathBuf], roots: &[PathBuf], models: &[String], workers: u32) -> CheckReport {
    let program = tanny_frontend::load(paths, roots);
    let mut verdicts = Vec::new();
    for model in &program.models {
        if !models.is_empty() && !models.contains(&model.name) {
            continue;
        }
        verdicts.push(verdict(&program, model, workers));
    }
    let diagnostics = program.diagnostics.iter().map(diagnostic).collect();
    let unread = unread(&program).into_iter().map(diagnostic).collect();
    CheckReport { schema_version: SCHEMA_VERSION, verdicts, diagnostics, unread }
}

pub fn check(args: &CheckArgs) -> ExitCode {
    if args.json {
        let report = check_report(&args.paths, &args.root, &args.model, args.workers);
        println!("{}", serde_json::to_string_pretty(&report).expect("json"));
        return check_exit_code(&report);
    }
    let program = tanny_frontend::load(&args.paths, &args.root);
    let mut verdicts = Vec::new();
    for model in &program.models {
        if !args.model.is_empty() && !args.model.contains(&model.name) {
            continue;
        }
        let v = verdict(&program, model, args.workers);
        if !(args.quiet && v.verdict == "PASS") {
            println!("{}", v.line());
        }
        verdicts.push(v);
    }
    let unread = unread(&program);
    for d in &unread {
        println!("{}", diagnostic(d));
    }
    if verdicts.iter().any(|v| v.verdict == "ERROR") || !unread.is_empty() {
        ExitCode::from(2)
    } else if verdicts.iter().any(|v| v.verdict == "FAIL") {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}

fn check_exit_code(report: &CheckReport) -> ExitCode {
    if report.verdicts.iter().any(|v| v.verdict == "ERROR") || !report.unread.is_empty() {
        ExitCode::from(2)
    } else if report.verdicts.iter().any(|v| v.verdict == "FAIL") {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}

pub fn translate(args: &TranslateArgs) -> ExitCode {
    let program = tanny_frontend::load(std::slice::from_ref(&args.path), &args.root);
    if args.json {
        let report = translate_report_of(&program, args.model.as_deref());
        let refused = report.models.iter().any(|m| m.error.is_some()) || !report.unread.is_empty();
        println!("{}", serde_json::to_string_pretty(&report).expect("json"));
        return if refused { ExitCode::from(2) } else { ExitCode::SUCCESS };
    }
    let name = args.model.as_deref().expect("a model, without --json");
    let Some(model) = program.models.iter().find(|m| m.name == name) else {
        eprintln!("no model {name} in {}", args.path.display());
        return ExitCode::from(2);
    };
    let errors = program.errors_of(model);
    if !errors.is_empty() {
        for d in errors {
            eprintln!("{}", diagnostic(d));
        }
        return ExitCode::from(2);
    }
    match tanny_translate::translate(&program, model) {
        Ok(t) => {
            for (name, text) in &t.modules {
                println!("\\* {name}.tla\n{text}\n");
            }
            println!("\\* Main.cfg\n{}", t.cfg);
            ExitCode::SUCCESS
        }
        Err(tanny_translate::Error::User { code, loc, message }) => {
            eprintln!("{loc}: {code} {message}");
            ExitCode::from(2)
        }
    }
}

pub fn translate_report(path: &Path, roots: &[PathBuf], only: Option<&str>) -> TranslateReport {
    let program = tanny_frontend::load(&[path.to_path_buf()], roots);
    translate_report_of(&program, only)
}

/// Each model's modules and configuration, or the error that refused it;
/// the prelude once, and what no model holds.
fn translate_report_of(program: &Program, only: Option<&str>) -> TranslateReport {
    let mut models = Vec::new();
    for model in program.models.iter().filter(|m| only.is_none_or(|n| m.name == n)) {
        let refused = |code: &str, path: &Path, line: usize, message: &str| TranslatedModel {
            model: model.name.clone(),
            error: Some(TranslateError { code: code.to_string(), detail: format!("{}:{line}: {message}", relative(path)) }),
            modules: None,
            cfg: None,
        };
        models.push(match program.errors_of(model).first() {
            Some(d) => refused(d.code, &d.loc.path, d.loc.line, &d.message),
            None => match tanny_translate::translate(program, model) {
                Ok(t) => TranslatedModel { model: model.name.clone(), error: None, modules: Some(t.modules), cfg: Some(t.cfg) },
                Err(tanny_translate::Error::User { code, loc, message }) => refused(code, &loc.path, loc.line, &message),
            },
        });
    }
    let unread = unread(program).into_iter().map(diagnostic).collect();
    TranslateReport { schema_version: SCHEMA_VERSION, prelude: PRELUDE, models, unread }
}

/// An error outside every model, as a file that does not compile: none of its models is read.
fn unread(program: &Program) -> Vec<&Diagnostic> {
    program
        .diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Error && d.unit.is_none())
        .filter(|d| !program.models.iter().any(|m| program.errors_of(m).contains(d)))
        .collect()
}

fn relative(path: &Path) -> String {
    let cwd = std::env::current_dir().ok();
    cwd.and_then(|c| path.strip_prefix(&c).ok().map(|p| p.display().to_string())).unwrap_or_else(|| path.display().to_string())
}

fn verdict(program: &Program, model: &Model, workers: u32) -> Verdict {
    let mut v = Verdict {
        file: relative(&model.loc.path),
        model: model.name.clone(),
        verdict: "ERROR",
        kind: None,
        name: None,
        detail: String::new(),
        warnings: Vec::new(),
        trace: Vec::new(),
    };
    let diagnostics = program.diagnostics_of(model);
    v.warnings = diagnostics.iter().filter(|d| d.severity == Severity::Warning).map(|d| d.code.to_string()).collect();
    v.warnings.dedup();
    if let Some(d) = diagnostics.iter().find(|d| d.severity == Severity::Error) {
        v.kind = Some(d.code.into());
        v.detail = format!("{}:{}: {}", relative(&d.loc.path), d.loc.line, d.message);
        return v;
    }
    let t = match tanny_translate::translate(program, model) {
        Ok(t) => t,
        Err(tanny_translate::Error::User { code, loc, message }) => {
            v.kind = Some(code.into());
            v.detail = format!("{}:{}: {message}", relative(&loc.path), loc.line);
            return v;
        }
    };
    match run(&t, workers) {
        Ok(outcome) => {
            judge(&mut v, model, &t, &outcome);
            // a failure in what is checked is named for it: the contract, or the
            // action whose step fails, not an operator or function it calls
            if let Some(kind @ ("runtime" | "assertion")) = v.kind.clone().as_deref() {
                let contract =
                    t.obligations.iter().find_map(|(_, o)| if let Obligation::Assertion(f) = o { Some(f.clone()) } else { None });
                let in_invariant = kind == "runtime" && outcome.output.contains("Evaluating invariant ");
                let owner =
                    if in_invariant { None } else { contract.or_else(|| outcome.states.last().and_then(|s| failing_action(&t, s, kind))) };
                if let Some(owner) = owner {
                    if kind == "assertion" && v.name.as_deref() != Some(&owner) {
                        v.detail = format!("{} in {}", v.detail, v.name.as_deref().unwrap_or(""));
                    }
                    v.name = Some(owner);
                }
            }
        }
        Err(e) => {
            v.kind = Some("internal".into());
            v.detail = e;
        }
    }
    v
}

fn run(t: &Translation, workers: u32) -> Result<manyan::Outcome, String> {
    let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
    let write = |name: &str, text: &str| std::fs::write(dir.path().join(name), text).map_err(|e| e.to_string());
    write("Py.tla", PRELUDE)?;
    for (name, text) in &t.modules {
        write(&format!("{name}.tla"), text)?;
    }
    write("Main.cfg", &t.cfg)?;
    let options = Options { check_deadlock: t.check_deadlock, workers, ..Options::default() };
    manyan::check(&dir.path().join("Main"), &options).map_err(|e| e.to_string())
}

/// The action whose step fails, as `kind`, at `last`, the state the failure
/// was met in: Manyan stops at that state, the end of the step before.
/// Each action is checked alone from `last`, with no invariant.
fn failing_action(t: &Translation, last: &manyan::Value, kind: &str) -> Option<String> {
    let manyan::Value::Function(fields) = last else { return None };
    let state: Vec<String> = fields.iter().map(|(n, v)| format!("{} = {v}", n.to_string().trim_matches('"'))).collect();
    let init = format!("Probe == {}\nProbeStop == Strict(vars, FALSE)\n====", state.join(" /\\ "));
    let cfg: Vec<&str> = t
        .cfg
        .lines()
        .filter(|l| !["SPECIFICATION", "INVARIANT", "PROPERTY", "CONSTRAINT", "ACTION_CONSTRAINT"].iter().any(|k| l.starts_with(k)))
        .collect();
    for (_, python) in &t.actions {
        let mut probe = t.clone();
        let main = &mut probe.modules[0].1;
        *main = format!("{}{init}", main.trim_end().strip_suffix("====")?);
        probe.cfg = format!("INIT Probe\nNEXT Step_{python}\nACTION_CONSTRAINT ProbeStop\n{}\n", cfg.join("\n"));
        probe.check_deadlock = false;
        let o = run(&probe, 1).ok()?;
        if o.status != Status::Ok && tanny_message(&o.output).is_some_and(|m| m[0] == kind) {
            return Some(python.clone());
        }
    }
    None
}

/// The message of the first `Assert` tanny's translation failed:
/// `tanny|kind|name|detail`.
fn tanny_message(output: &str) -> Option<Vec<String>> {
    let at = output.find("\"tanny|")?;
    let rest = &output[at + 1..];
    let end = rest.find('"')?;
    Some(rest[..end].split('|').skip(1).map(str::to_string).collect())
}

fn judge(v: &mut Verdict, model: &Model, t: &Translation, o: &manyan::Outcome) {
    v.trace = trace(t, o);
    // a failure tanny's translation tags is the user's, however Manyan met it:
    // in a step, an invariant or an action property
    if o.status != Status::Ok
        && let Some(m) = tanny_message(&o.output)
    {
        return tagged(v, &m);
    }
    let obligation = |name: &str| t.obligations.iter().find(|(n, _)| n == name).map(|(_, ob)| ob.clone());
    let fail = |v: &mut Verdict, kind: &str, name: String, detail: String| {
        v.verdict = "FAIL";
        v.kind = Some(kind.into());
        v.name = Some(name);
        v.detail = detail;
    };
    match o.status {
        Status::Ok => {
            if o.distinct == Some(0) {
                v.kind = Some("vacuous".into());
                v.detail = "no initial state".into();
                v.trace.clear();
                return;
            }
            v.verdict = "PASS";
            v.trace.clear();
            let mut parts = vec![format!("{} states", o.distinct.unwrap_or(0))];
            if !t.domains.is_empty() {
                let shown: Vec<String> = t.domains.iter().map(|(k, vs)| format!("{k} ∈ {}", domain(vs))).collect();
                parts.push(shown.join(", "));
            }
            if model.state_constraint.is_some() {
                parts.push("bounded by state_constraint".into());
            }
            if !model.symmetry.is_empty() {
                parts.push(format!("symmetry of {}", model.symmetry.join(", ")));
            }
            v.detail = parts.join("; ");
        }
        Status::Safety | Status::Liveness | Status::Assumption => {
            let ob = o.violated.iter().find_map(|n| obligation(n));
            match ob {
                Some(Obligation::Invariant(n)) => fail(v, "invariant", n, String::new()),
                Some(Obligation::Where(n)) => fail(v, "invariant", n.clone(), format!("the Where of {n}'s type")),
                Some(Obligation::ActionInvariant(n)) => fail(v, "action-invariant", n, String::new()),
                Some(Obligation::Property(n)) => fail(v, "property", n, String::new()),
                Some(Obligation::Assume(n)) => fail(v, "assumption", n, String::new()),
                Some(Obligation::Refinement { target, part }) => fail(v, "refinement", part, format!("of {target}")),
                Some(Obligation::Contract(n)) => fail(v, "contract", n, String::new()),
                Some(Obligation::Assertion(n)) => {
                    let line = match o.states.last().and_then(|s| s.field("stop")) {
                        Some(Tla::Tuple(xs)) => xs.get(1).map(|l| python_any(t, l)).unwrap_or_default(),
                        _ => String::new(),
                    };
                    fail(v, "assertion", n, format!("assert at line {line}"))
                }
                None if o.status == Status::Assumption => {
                    let name = assumption_name(t, &o.output).unwrap_or_default();
                    let detail = if name.is_empty() { first_error(&o.output) } else { String::new() };
                    fail(v, "assumption", name, detail);
                }
                None => rejected(v, o),
            }
        }
        Status::Deadlock => fail(v, "deadlock", String::new(), "no action is enabled".into()),
        _ => rejected(v, o),
    }
}

/// Map `Error: Assumption line N, ... of module Main is false.` back to the
/// Python `Assume` (or constant `Where`) name defined on line `N` of `Main.tla`.
fn assumption_name(t: &Translation, output: &str) -> Option<String> {
    let at = output.find("Assumption line ")?;
    let rest = &output[at + "Assumption line ".len()..];
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    let line_no: usize = digits.parse().ok()?;
    let main = t.modules.first()?.1.as_str();
    let line = main.lines().nth(line_no.checked_sub(1)?)?.trim();
    let def = line.strip_prefix("ASSUME ")?.split(" ==").next()?.trim();
    t.obligations.iter().find_map(|(n, ob)| match ob {
        Obligation::Assume(name) if n == def => Some(name.clone()),
        _ => None,
    })
}

/// The FAIL of an `Assert` tanny's translation tagged `tanny|kind|...`.
fn tagged(v: &mut Verdict, m: &[String]) {
    v.verdict = "FAIL";
    v.kind = Some(m[0].clone());
    if m[0] == "runtime" {
        v.name = Some(String::new());
        v.detail = m.get(1).cloned().unwrap_or_default();
        return;
    }
    let detail = m.get(2).cloned().unwrap_or_default();
    v.name = Some(m.get(1).cloned().unwrap_or_default());
    v.detail = if m[0] == "assertion" { format!("assert at line {detail}") } else { detail };
}

/// Manyan's error: an integer past its bound, or a translation it refused.
fn rejected(v: &mut Verdict, o: &manyan::Outcome) {
    let error = first_error(&o.output);
    v.verdict = "ERROR";
    // Python's integers have no bound; TLA⁺'s do. Where TLC reports it as an
    // exception, in an action constraint, the message is past its first lines.
    if o.output.contains("Overflow when computing") || o.output.contains("can't handle a number this big") {
        v.kind = Some("unsupported".into());
        v.detail = format!("an integer past what TLA⁺ holds: {error}");
        return;
    }
    v.kind = Some("internal".into());
    v.detail = format!("Manyan rejected tanny's translation ({:?}): {error}; this is tanny's bug", o.status);
}

fn first_error(output: &str) -> String {
    output
        .lines()
        .filter(|l| !l.trim().is_empty() && !l.starts_with("Manyan") && !l.starts_with("Running"))
        .take(4)
        .collect::<Vec<_>>()
        .join(" ")
}

fn domain(vs: &[Value]) -> String {
    let ints: Option<Vec<i64>> = vs.iter().map(|v| if let Value::Int(i) = v { Some(*i) } else { None }).collect();
    if let Some(is) = ints
        && is.len() > 2
        && is.windows(2).all(|w| w[1] == w[0] + 1)
    {
        return format!("{}..{}", is[0], is[is.len() - 1]);
    }
    format!("{{{}}}", vs.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(", "))
}

/// The counterexample, in Python terms.
fn trace(t: &Translation, o: &manyan::Outcome) -> Vec<String> {
    let mut out = Vec::new();
    for (i, state) in o.states.iter().enumerate() {
        let step = o.actions.get(i).map(|a| action(t, a)).unwrap_or_default();
        let step = if i == 0 { "init".to_string() } else { step };
        let vars: Vec<String> =
            t.variables.iter().filter_map(|(n, tla, ty)| state.field(tla).map(|v| format!("{n}={}", python(t, v, ty)))).collect();
        out.push(format!("{}. {step}: {}", i + 1, vars.join(", ")));
    }
    if let Some(l) = o.loop_to {
        out.push(format!("back to state {l}"));
    }
    out
}

fn action(t: &Translation, a: &Tla) -> String {
    let name = match a.field("name") {
        Some(Tla::Str(s)) => s.clone(),
        _ => return String::new(),
    };
    let python = t.actions.iter().find(|(tla, _)| tla == &name).map(|(_, p)| p.clone()).unwrap_or(name);
    let args: Vec<String> = match a.field("context") {
        Some(Tla::Function(kvs)) => kvs
            .iter()
            .filter_map(|(k, v)| match k {
                Tla::Str(k) if k.starts_with("a_") => Some(format!("{}={}", &k[2..], python_any(t, v))),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    };
    format!("{python}({})", args.join(", "))
}

fn python_any(t: &Translation, v: &Tla) -> String {
    python(t, v, &Type::Union(Vec::new()))
}

/// A TLA⁺ value as Python prints the value it stands for.
fn python(t: &Translation, v: &Tla, ty: &Type) -> String {
    let elem = |ty: &Type| match ty.bare() {
        Type::Seq { elem, .. } | Type::Set { elem, .. } | Type::Values(elem) => (**elem).clone(),
        _ => Type::Union(Vec::new()),
    };
    let items = |xs: &[Tla], ty: &Type| xs.iter().map(|x| python(t, x, ty)).collect::<Vec<_>>().join(", ");
    match v {
        Tla::Bool(b) => if *b { "True" } else { "False" }.into(),
        Tla::Int(i) => i.to_string(),
        Tla::Str(s) => format!("'{s}'"),
        Tla::Model(m) => t.model_values.iter().find(|(n, _)| n == m).map(|(_, v)| v.to_string()).unwrap_or_else(|| m.clone()),
        Tla::Tuple(xs) => match ty.bare() {
            Type::Seq { list: true, .. } => format!("[{}]", items(xs, &elem(ty))),
            _ if xs.len() == 1 => format!("({},)", items(xs, &elem(ty))),
            _ => format!("({})", items(xs, &elem(ty))),
        },
        Tla::Set(xs) if xs.is_empty() => "frozenset()".into(),
        Tla::Set(xs) => format!("frozenset({{{}}})", items(xs, &elem(ty))),
        Tla::Function(kvs) => {
            let (kt, vt) = match ty.bare() {
                Type::Dict(k, v) => ((**k).clone(), (**v).clone()),
                _ => (Type::Union(Vec::new()), Type::Union(Vec::new())),
            };
            if kvs.is_empty() && matches!(ty.bare(), Type::Seq { .. }) {
                return "()".into();
            }
            format!(
                "{{{}}}",
                kvs.iter().map(|(k, v)| format!("{}: {}", python(t, k, &kt), python(t, v, &vt))).collect::<Vec<_>>().join(", ")
            )
        }
        Tla::Other(s) => s.clone(),
    }
}
