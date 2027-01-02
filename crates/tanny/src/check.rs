//! `tanny check`: a verdict for each model (docs/checker.md §7, §8).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::rc::Rc;
use std::time::Duration;

use manyan::{Options, Status, Value as Tla};
use serde::{Deserialize, Serialize};
use tanny_cli::{CheckArgs, TranslateArgs};
use tanny_frontend::{Diagnostic, Model, Program, Severity, Type, Value};
use tanny_translate::{Obligation, PRELUDE, Translation};

use crate::clauses::Clause;
use crate::places::Places;

/// Version of the `tanny check --json` and `tanny translate --json` schemas.
pub const SCHEMA_VERSION: u32 = 1;
/// The version of the traces Tanny writes and reads (temporal-typing docs/ir.md §10-11).
pub const TRACE: u32 = 0;

#[derive(Debug, Serialize)]
pub struct CheckReport {
    pub schema_version: u32,
    pub verdicts: Vec<Verdict>,
    pub diagnostics: Vec<String>,
    pub unread: Vec<String>,
    /// The files of a directory with nothing to check.
    #[serde(skip)]
    pub skipped: usize,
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
    /// Where a FAIL is in the source, as `path:line`: the clause or `assert`
    /// that failed, or, where no one clause did, the action or function
    /// `name` names. None where the source gives no place.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub at: Option<String>,
    pub warnings: Vec<String>,
    pub trace: Vec<String>,
    /// The trace as the text output shows it: each step with its action's place.
    #[serde(skip)]
    pub shown: Vec<String>,
    /// The version of the trace `steps` is (temporal-typing docs/ir.md
    /// §10): `TRACE` where there are steps.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) temporal_trace: Option<u32>,
    /// The trace as values a front-end reads back (temporal-typing
    /// docs/ir.md §2): each step's action and arguments, and the state after.
    /// None where a value is not one.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) steps: Vec<Step>,
    /// The step, from 1, a lasso's last state steps back to, as the trace's
    /// `back to state N` says: for an ITF trace's `loop`.
    #[serde(skip)]
    pub loop_to: Option<usize>,
    /// Each parameter of the model's actions, by name, sorted: an ITF
    /// trace's `mbt::nondetPicks` names each in every state.
    #[serde(skip)]
    pub params: Vec<String>,
    /// What a PASS checked, for `tanny diff` to compare.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub checked: Option<Checked>,
    /// What `--inferred` shows of the module read, before the verdict.
    #[serde(skip)]
    pub inferred: String,
    /// The call that fails, of an assertion or runtime FAIL: the trace's last
    /// step, which reaches no state, as `take(who='a')`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub failing: Option<String>,
    /// Each call of the trace in order, the failing one last: what `--replay` runs.
    #[serde(skip)]
    pub calls: Vec<String>,
    /// The names of the state variables, as the source has them.
    #[serde(skip)]
    pub variables: Vec<String>,
    /// Read from code with no Temporal Typing, as the line says.
    #[serde(skip)]
    pub extracted: bool,
}

fn first_digests() -> u32 {
    1
}

/// What a PASS covered: a narrower one passes more easily.
#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub struct Checked {
    pub states: u64,
    /// Each action parameter's domain, every value as the source language prints it.
    pub domains: BTreeMap<String, Vec<String>>,
    pub bounded: bool,
    pub symmetry: Vec<String>,
    /// The lines of action bodies no reachable state runs, as `path:line`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unreached: Vec<String>,
    /// The opaque functions the model's actions call, by qualified name,
    /// sorted: their contracts are trusted, not checked.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub trusted: Vec<String>,
    /// Whether a state no action leaves fails. None in a report of Tanny
    /// 0.7.0 or older, as are the clauses.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub check_deadlock: Option<bool>,
    /// Each clause checked, and each action taken, sorted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clauses: Option<Vec<Clause>>,
    /// The version of the clauses' digests (`clauses::DIGESTS`): 1 in a
    /// report of Tanny 0.8.0 or older, which has none.
    #[serde(default = "first_digests")]
    pub digests: u32,
    /// Each constant's value, by name, as the source language prints it.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub constants: BTreeMap<String, String>,
}

#[derive(Debug, Serialize)]
pub struct Step {
    /// The action taken to reach the state; none for the initial state.
    pub action: Option<String>,
    pub args: serde_json::Map<String, serde_json::Value>,
    pub state: serde_json::Map<String, serde_json::Value>,
    /// Where the action is in the source, as `path:line`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub at: Option<String>,
}

impl Verdict {
    /// An ERROR of `model` in `file`, with nothing said yet.
    pub(crate) fn new(file: String, model: String) -> Verdict {
        Verdict {
            file,
            model,
            verdict: "ERROR",
            kind: None,
            name: None,
            detail: String::new(),
            at: None,
            warnings: Vec::new(),
            trace: Vec::new(),
            shown: Vec::new(),
            temporal_trace: None,
            steps: Vec::new(),
            loop_to: None,
            params: Vec::new(),
            checked: None,
            inferred: String::new(),
            failing: None,
            calls: Vec::new(),
            variables: Vec::new(),
            extracted: false,
        }
    }

    pub(crate) fn set_steps(&mut self, steps: Vec<Step>) {
        self.temporal_trace = (!steps.is_empty()).then_some(TRACE);
        self.steps = steps;
    }

    pub(crate) fn line(&self) -> String {
        let what = [self.kind.as_deref(), self.name.as_deref()].into_iter().flatten().collect::<Vec<_>>().join(" ");
        let read = if self.extracted { " (extracted)" } else { "" };
        let mut out = format!("{} {}::{}{read}  ", self.verdict, self.file, self.model);
        if !what.is_empty() {
            out.push_str(&what);
            if let Some(at) = &self.at {
                out.push_str(&format!(" at {at}"));
            }
            if !self.detail.is_empty() {
                out.push_str(": ");
            }
        }
        out.push_str(&self.detail);
        if !self.warnings.is_empty() {
            out.push_str(&format!(" (warns {})", self.warnings.join(", ")));
        }
        for t in &self.shown {
            out.push_str("\n    ");
            out.push_str(t);
        }
        out
    }
}

pub(crate) fn diagnostic(d: &Diagnostic) -> String {
    format!("{}: {} {}", d.loc, d.code, d.message)
}

/// Check each selected model, telling `each` its verdict as soon as it is found.
/// How a check searches a model's states: every one, with `workers`
/// processes; random behaviors, as `simulate` says; the behaviors with
/// the states of a trace of the implementation, `trace`; or, `inductive`,
/// a step from each state of the types' domains the invariants hold in.
#[derive(Debug, Clone, Default)]
pub struct Search {
    pub workers: u32,
    pub simulate: Option<manyan::Simulate>,
    pub trace: Option<PathBuf>,
    pub inductive: bool,
    /// Read each TypeScript module as code, without Temporal Typing.
    pub plain: bool,
    /// Show what a plain module's reading inferred, before each verdict.
    pub inferred: bool,
    /// What every Manyan run of a check takes: `strict`, `timeout` and
    /// `memory`.
    pub options: Options,
}

impl Search {
    /// `behaviors` random behaviors of `depth` steps, chosen by `seed`, or
    /// by a seed of the clock's when none is given.
    pub fn simulating(workers: u32, behaviors: Option<u64>, depth: u64, seed: Option<i64>) -> Search {
        let clock = || {
            let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
            (now.as_nanos() % i64::MAX as u128) as i64
        };
        let simulate = behaviors.map(|behaviors| manyan::Simulate {
            behaviors: Some(behaviors),
            depth: Some(depth),
            seed: Some(seed.unwrap_or_else(clock)),
        });
        Search { workers, simulate, ..Search::default() }
    }

    /// The behaviors with the states of the trace at `path`.
    pub fn validating(self, path: Option<PathBuf>) -> Search {
        Search { trace: path, ..self }
    }

    /// Whether the invariants are inductive, where `inductive`.
    pub fn inducting(self, inductive: bool) -> Search {
        Search { inductive, ..self }
    }

    /// Whether Manyan answers as TLA⁺ defines, where `strict`.
    pub fn strictly(mut self, strict: bool) -> Search {
        self.options.strict = strict;
        self
    }

    /// Where each run of Manyan stops: after `seconds`, or holding `bytes`.
    pub fn limited(mut self, seconds: Option<u64>, bytes: Option<u64>) -> Search {
        self.options.timeout = seconds.map(Duration::from_secs);
        self.options.memory = bytes;
        self
    }

    /// TypeScript modules as code, where `plain`.
    pub fn plainly(self, plain: bool) -> Search {
        Search { plain, ..self }
    }

    /// What a plain module's reading inferred, shown before its verdict, where `inferred`.
    pub fn showing(self, inferred: bool) -> Search {
        Search { inferred, ..self }
    }

    /// Every state: a function's contract is checked so, simulating,
    /// validating a trace, checking induction or not.
    pub(crate) fn every(&self) -> Search {
        Search { workers: self.workers, options: self.options.clone(), ..Search::default() }
    }
}

pub fn check_report(
    paths: &[PathBuf],
    roots: &[PathBuf],
    models: &[String],
    search: &Search,
    mut each: impl FnMut(&Verdict),
) -> CheckReport {
    let (mut documents, python): (Vec<PathBuf>, Vec<PathBuf>) = paths.iter().cloned().partition(|p| crate::ir::is_document(p));
    // a directory's TypeScript specifications, after its Python ones
    for dir in python.iter().filter(|p| p.is_dir()) {
        crate::ir::typescript_files(dir, &mut documents);
        crate::blood::packages(dir, &mut documents);
    }
    let mut report =
        CheckReport { schema_version: SCHEMA_VERSION, verdicts: Vec::new(), diagnostics: Vec::new(), unread: Vec::new(), skipped: 0 };
    // each Python file is read as it says: as Temporal Typing, else as the code it is
    let listed = tanny_frontend::python_files(&python);
    let (specs, code): (Vec<PathBuf>, Vec<PathBuf>) = listed.iter().cloned().partition(|f| tanny_frontend::is_specification(f));
    let explicit: Vec<&PathBuf> = python.iter().filter(|p| !p.is_dir()).collect();
    for (files, extracted) in [(specs, false), (code, true)] {
        if files.is_empty() {
            continue;
        }
        let program = if extracted { tanny_frontend::load_plain(&files, roots) } else { tanny_frontend::load(&files, roots) };
        let nothing = |m: &Model| program.errors_of(m).first().is_some_and(|d| d.code == "no-actions");
        // a file of a directory with nothing to check is counted, not given a verdict
        let empty: Vec<&PathBuf> = files
            .iter()
            .filter(|f| !explicit.contains(f))
            .filter(|f| program.models.iter().filter(|m| m.loc.path == **f).all(nothing))
            .collect();
        report.skipped += empty.len();
        let search = Search { inferred: search.inferred && extracted, ..search.clone() };
        for model in
            program.models.iter().filter(|m| models.is_empty() || models.contains(&m.name)).filter(|m| !empty.contains(&&m.loc.path))
        {
            let mut v = verdict(&program, model, &search);
            v.extracted = extracted;
            each(&v);
            report.verdicts.push(v);
        }
        report.diagnostics.extend(program.diagnostics.iter().map(diagnostic));
        report.unread.extend(unread(&program).into_iter().map(diagnostic));
    }
    for path in &documents {
        crate::ir::check(path, models, search, &mut report, &mut each);
    }
    report
}

pub fn check(args: &CheckArgs) -> ExitCode {
    let search = Search::simulating(args.workers, args.simulate, args.depth, args.seed)
        .validating(args.trace.clone())
        .inducting(args.inductive)
        .strictly(args.strict)
        .limited(args.timeout, args.memory)
        .plainly(args.plain)
        .showing(args.inferred);
    let mut unreplayed = false;
    let report = check_report(&args.paths, &args.root, &args.model, &search, |v| {
        if !args.json && !(args.quiet && v.verdict == "PASS") {
            print!("{}", v.inferred);
            println!("{}", v.line());
        }
        if args.replay && v.verdict == "FAIL" {
            unreplayed |= !crate::replay::run(v, args.plain);
        }
    });
    if let Some(dir) = &args.itf
        && let Err(e) = crate::itf::write_all(dir, &report.verdicts)
    {
        eprintln!("{}: {e}", dir.display());
        return ExitCode::from(2);
    }
    if args.json {
        println!("{}", serde_json::to_string_pretty(&report).expect("json"));
    } else {
        for d in &report.unread {
            println!("{d}");
        }
        if report.skipped > 0 {
            println!(
                "skipped {} with nothing to check",
                if report.skipped == 1 { "1 file".into() } else { format!("{} files", report.skipped) }
            );
        }
    }
    if report.verdicts.iter().any(|v| v.verdict == "ERROR") || !report.unread.is_empty() || unreplayed {
        ExitCode::from(2)
    } else if report.verdicts.iter().any(|v| v.verdict == "FAIL") {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}

pub fn translate(args: &TranslateArgs) -> ExitCode {
    if crate::ir::is_document(&args.path) {
        return crate::ir::translate(args);
    }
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
    if crate::ir::is_document(path) {
        return crate::ir::translate_report(path, only);
    }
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
pub(crate) fn unread(program: &Program) -> Vec<&Diagnostic> {
    program
        .diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Error && d.unit.is_none())
        .filter(|d| !program.models.iter().any(|m| program.errors_of(m).contains(d)))
        .collect()
}

pub(crate) fn relative(path: &Path) -> String {
    let cwd = std::env::current_dir().ok();
    cwd.and_then(|c| path.strip_prefix(&c).ok().map(|p| p.display().to_string())).unwrap_or_else(|| path.display().to_string())
}

pub(crate) fn verdict(program: &Program, model: &Model, search: &Search) -> Verdict {
    let mut v = Verdict::new(relative(&model.loc.path), model.name.clone());
    if search.inferred {
        v.inferred = crate::inferred::show(program, model);
    }
    let diagnostics = program.diagnostics_of(model);
    v.warnings = diagnostics.iter().filter(|d| d.severity == Severity::Warning).map(|d| d.code.to_string()).collect();
    v.warnings.dedup();
    if let Some(d) = diagnostics.iter().find(|d| d.severity == Severity::Error) {
        v.kind = Some(d.code.into());
        v.detail = format!("{}:{}: {}", relative(&d.loc.path), d.loc.line, d.message);
        return v;
    }
    let (t, unread) = tanny_translate::translate_noting_unread(program, model);
    // a function of another module whose body tanny cannot read: trusted
    if !unread.is_empty() && !v.warnings.iter().any(|w| w == "unread-body") {
        v.warnings.push("unread-body".into());
    }
    let t = match t {
        Ok(t) => t,
        Err(tanny_translate::Error::User { code, loc, message }) => {
            v.kind = Some(code.into());
            v.detail = format!("{}:{}: {message}", relative(&loc.path), loc.line);
            return v;
        }
    };
    // a domain no parameter has the type of, but a variable has, an
    // inductive check uses: the warning ends with the type
    if search.inductive
        && let Ok(typed) = &t.typed
        && diagnostics
            .iter()
            .filter(|d| d.code == "unused-domain")
            .all(|d| typed.domains.iter().any(|(k, _)| d.message.ends_with(&format!(" type {k}"))))
    {
        v.warnings.retain(|w| w != "unused-domain");
    }
    // each contract its calls are taken by, checked first, as its own model
    for q in &model.by_contract {
        let contract = Model { unit: Some(tanny_frontend::Unit::Contract(q.clone())), by_contract: Vec::new(), ..model.clone() };
        match tanny_translate::translate(program, &contract) {
            Ok(t) => judged(&mut v, &Job::python(t, program, &contract, &search.options), &search.every()),
            Err(tanny_translate::Error::User { code, loc, message }) => {
                v.kind = Some(code.into());
                v.detail = format!("{}:{}: {message}", relative(&loc.path), loc.line);
            }
        }
        if v.verdict != "PASS" {
            return v;
        }
        (v.verdict, v.detail, v.checked) = ("ERROR", String::new(), None);
        v.warnings.retain(|w| !["never-taken", "never-run"].contains(&w.as_str()));
    }
    let mut job = Job::python(t, program, model, &search.options);
    job.by_contract = model.by_contract.clone();
    job.marked = tanny_translate::translate_marked(program, model)
        .ok()
        .map(|m| Marked { marks: m.marks.iter().map(|(a, l)| (a.clone(), (relative(&l.path), l.line))).collect(), modules: m.modules });
    judged(&mut v, &job, search);
    v
}

/// What a check runs, and how it shows what it finds, whichever front-end
/// read the model.
#[derive(Clone)]
pub(crate) struct Job {
    pub modules: Vec<(String, String)>,
    pub cfg: String,
    pub check_deadlock: bool,
    /// The search's `Search::options`.
    pub options: Options,
    pub obligations: Vec<(String, Obligation)>,
    /// Each action's operator name and source name.
    pub actions: Vec<(String, String)>,
    /// The module the translation extends: its name and text.
    pub prelude: (&'static str, &'static str),
    /// The variables: source name and TLA⁺ name, in the order `show` knows them.
    pub variables: Vec<(String, String)>,
    pub show: Rc<dyn Show>,
    /// The domains: parameter, and each value as the source language prints it.
    pub domains: Vec<(String, Vec<String>)>,
    /// The same values as TLA⁺ writes them, to call an action with one.
    pub tla_domains: Vec<(String, Vec<String>)>,
    pub bounded: bool,
    pub symmetry: Vec<String>,
    /// Of a Python model, its translation with each statement of its
    /// action bodies marked.
    pub marked: Option<Marked>,
    /// Each `Cover`: its TLA⁺ state predicate and its source name.
    pub covers: Vec<(String, String)>,
    /// Each `leads_to`: the TLA⁺ state predicate of its `p`, and its property's name.
    pub triggers: Vec<(String, String)>,
    /// The functions whose calls are taken by their contract, which was
    /// checked; and those whose contract is trusted. Qualified names.
    pub by_contract: Vec<String>,
    pub trusted: Vec<String>,
    /// What the model checks, clause by clause.
    pub clauses: Vec<Clause>,
    /// Each constant's value, as the source language prints it.
    pub constants: BTreeMap<String, String>,
    /// Where the source declares each action and clause.
    pub places: Places,
    /// What an inductive check ranges the state over: each TLA⁺ variable
    /// and the set of its type's values, and the model's domains by type
    /// it takes, as the source language prints them; or the ERROR's kind
    /// and detail of why it cannot.
    pub typed: Result<Typed, (String, String)>,
    /// How a trace names its first state.
    pub first: &'static str,
    /// Whether a variable is the translation's own, which a trace does not show.
    pub hidden: fn(&str) -> bool,
}

pub(crate) type Typed = (Vec<(String, String)>, Vec<(String, Vec<String>)>);

#[derive(Clone)]
pub(crate) struct Marked {
    pub modules: Vec<(String, String)>,
    /// Each mark's action, file and line, by register.
    pub marks: Vec<(String, (String, usize))>,
}

/// How a TLA⁺ value is printed in the source language's terms.
pub(crate) trait Show {
    /// The value of the variable at `index` of `Job::variables`.
    fn var(&self, index: usize, v: &Tla) -> String;
    /// A value of no known type.
    fn any(&self, v: &Tla) -> String;
    /// The variable at `index` as an IR value, none where it is not one.
    fn ir_var(&self, index: usize, v: &Tla) -> Option<serde_json::Value>;
    /// The argument `param` of the action `action` as an IR value.
    fn ir_arg(&self, action: &str, param: &str, v: &Tla) -> Option<serde_json::Value>;
    /// An IR value as TLA⁺ holds it, none where the language has no such
    /// value. A model value the model has none of is the one it would be.
    fn tla_of(&self, v: &tanny_ir::ir::Value) -> Option<Tla>;
    /// Whether an IR value is one of the type of the variable at `index`.
    fn fits(&self, index: usize, v: &tanny_ir::ir::Value) -> bool;
}

struct PythonShow {
    t: Translation,
    /// Each action's parameters and their types, by the action's name.
    params: Vec<(String, Vec<(String, Type)>)>,
}

impl Show for PythonShow {
    fn var(&self, index: usize, v: &Tla) -> String {
        python(&self.t, v, &self.t.variables[index].2)
    }
    fn any(&self, v: &Tla) -> String {
        python_any(&self.t, v)
    }
    fn ir_var(&self, index: usize, v: &Tla) -> Option<serde_json::Value> {
        serde_json::to_value(ir(&self.t, v, &self.t.variables[index].2)?).ok()
    }
    fn ir_arg(&self, action: &str, param: &str, v: &Tla) -> Option<serde_json::Value> {
        let ty = self.params.iter().find(|(a, _)| a == action).and_then(|(_, ps)| ps.iter().find(|(p, _)| p == param)).map(|(_, t)| t);
        serde_json::to_value(ir(&self.t, v, ty.unwrap_or(&Type::Union(Vec::new())))?).ok()
    }
    fn tla_of(&self, v: &tanny_ir::ir::Value) -> Option<Tla> {
        use tanny_ir::ir::{Tagged, Value as Ir};
        let all = |xs: &[Ir]| xs.iter().map(|x| self.tla_of(x)).collect::<Option<Vec<_>>>();
        Some(match v {
            Ir::None(()) => Tla::Model("None".into()),
            Ir::Bool(b) => Tla::Bool(*b),
            Ir::Int(i) => Tla::Int(*i),
            Ir::Str(s) => Tla::Str(s.clone()),
            Ir::Tagged(Tagged::Tuple(xs) | Tagged::Seq(xs)) => Tla::Tuple(all(xs)?),
            Ir::Tagged(Tagged::Set(xs)) => Tla::Set(all(xs)?),
            Ir::Tagged(Tagged::Map(kvs)) => {
                Tla::Function(kvs.iter().map(|(k, x)| Some((self.tla_of(k)?, self.tla_of(x)?))).collect::<Option<_>>()?)
            }
            Ir::Tagged(Tagged::Model(sort, name)) => Tla::Model(
                self.t
                    .model_values
                    .iter()
                    .find(|(_, m)| matches!(m, Value::Model { sort: s, name: n } | Value::Enum { sort: s, name: n } if s == sort && n == name))
                    .map_or_else(|| format!("{sort}_{name}"), |(tla, _)| tla.clone()),
            ),
            Ir::Tagged(Tagged::Variant(..)) => return None,
        })
    }
    fn fits(&self, index: usize, v: &tanny_ir::ir::Value) -> bool {
        fits(&self.t.variables[index].2, v)
    }
}

/// Whether an IR value is a Python value of type `ty`.
fn fits(ty: &Type, v: &tanny_ir::ir::Value) -> bool {
    use tanny_ir::ir::{Tagged, Value as Ir};
    let all = |xs: &[Ir], t: &Type| xs.iter().all(|x| fits(t, x));
    match (ty.bare(), v) {
        (Type::Union(ts), _) if ts.is_empty() => true,
        (Type::Union(ts), v) => ts.iter().any(|t| fits(t, v)),
        (Type::Var(_), _) => true,
        (Type::Literal(ls), v) => ls.iter().any(|l| match (l, v) {
            (Value::Bool(a), Ir::Bool(b)) => a == b,
            (Value::Int(a), Ir::Int(b)) => a == b,
            (Value::Str(a), Ir::Str(b)) => a == b,
            (Value::Enum { sort, name }, Ir::Tagged(Tagged::Model(s, n))) => sort == s && name == n,
            (Value::None, Ir::None(())) => true,
            _ => false,
        }),
        (Type::Int, Ir::Int(_)) | (Type::Bool, Ir::Bool(_)) | (Type::Str, Ir::Str(_)) | (Type::None, Ir::None(())) => true,
        (Type::Seq { elem, .. } | Type::Values(elem), Ir::Tagged(Tagged::Seq(xs) | Tagged::Tuple(xs))) => all(xs, elem),
        (Type::Set { elem, .. }, Ir::Tagged(Tagged::Set(xs))) => all(xs, elem),
        (Type::Dict(k, t), Ir::Tagged(Tagged::Map(kvs))) => kvs.iter().all(|(a, b)| fits(k, a) && fits(t, b)),
        (Type::Model(sort) | Type::Enum(sort), Ir::Tagged(Tagged::Model(s, _))) => s == sort,
        _ => false,
    }
}

impl Job {
    fn python(t: Translation, program: &Program, model: &Model, options: &Options) -> Job {
        let spec = match &model.unit {
            Some(tanny_frontend::Unit::Spec(q)) => program.spec(q),
            _ => None,
        };
        let params = spec
            .map(|s| {
                s.actions.iter().map(|a| (a.name.clone(), a.params.iter().map(|p| (p.name.clone(), p.ty.clone())).collect())).collect()
            })
            .unwrap_or_default();
        Job {
            modules: t.modules.clone(),
            cfg: t.cfg.clone(),
            check_deadlock: t.check_deadlock,
            options: options.clone(),
            obligations: t.obligations.clone(),
            actions: t.actions.clone(),
            prelude: ("Py", PRELUDE),
            variables: t.variables.iter().map(|(n, tla, _)| (n.clone(), tla.clone())).collect(),
            domains: t.domains.iter().map(|(k, vs)| (k.clone(), vs.iter().map(Value::to_string).collect())).collect(),
            tla_domains: t.domains.iter().map(|(k, vs)| (k.clone(), vs.iter().map(tanny_translate::tla_value).collect())).collect(),
            bounded: model.state_constraint.is_some(),
            symmetry: model.symmetry.clone(),
            covers: t.covers.clone(),
            triggers: t.triggers.clone(),
            by_contract: Vec::new(),
            trusted: t.trusted.clone(),
            clauses: crate::clauses::python(program, model, &t.trusted),
            constants: crate::clauses::python_constants(program, model),
            places: crate::places::python(program, model),
            typed: match &t.typed {
                Ok(typed) => Ok((
                    typed.variables.clone(),
                    typed.domains.iter().map(|(k, vs)| (k.clone(), vs.iter().map(Value::to_string).collect())).collect(),
                )),
                Err(tanny_translate::Error::User { code, loc, message }) => {
                    Err((code.to_string(), format!("{}:{}: {message}", relative(&loc.path), loc.line)))
                }
            },
            first: "init",
            hidden: |_| false,
            show: Rc::new(PythonShow { t, params }),
            marked: None,
        }
    }
}

impl Job {
    /// Manyan's options for a run of this job.
    pub(crate) fn options(&self) -> Options {
        Options { check_deadlock: self.check_deadlock, ..self.options.clone() }
    }
}

/// Run the job and give the verdict it finds.
pub(crate) fn judged(v: &mut Verdict, t: &Job, search: &Search) {
    if let Some(sim) = &search.simulate {
        return simulated(v, t, sim);
    }
    if let Some(path) = &search.trace {
        return crate::validate::validated(v, t, path);
    }
    if search.inductive {
        return inductive(v, t, search.workers);
    }
    let workers = search.workers;
    // the run that marks what it reaches: a Cover is checked only there
    let (outcome, seen) = match taken_job(t).map(|job| run(&job, workers)) {
        Some(Ok(o))
            if !t.covers.is_empty()
                || matches!(
                    o.status,
                    Status::Ok | Status::Safety | Status::Liveness | Status::Deadlock | Status::Timeout | Status::Memory
                ) =>
        {
            let seen = (
                printed(&o.output, "tanny-taken"),
                printed(&o.output, "tanny-run"),
                printed(&o.output, "tanny-cover"),
                printed(&o.output, "tanny-trigger"),
            );
            (Ok(o), Some(seen))
        }
        Some(Err(e)) if !t.covers.is_empty() => (Err(e), None),
        _ => (run(t, workers), None),
    };
    match outcome {
        Ok(outcome) => {
            judge(v, t, &outcome);
            if v.verdict == "PASS"
                && let Some((taken, ran, covered, triggered)) = seen
            {
                if let Some((_, name)) = t.covers.iter().find(|(_, c)| !covered.contains(c)) {
                    v.verdict = "FAIL";
                    v.kind = Some("cover".into());
                    v.name = Some(name.clone());
                    v.detail = "no reachable state satisfies it".into();
                    v.at = failed_at(t, v, None);
                    v.checked = None;
                    return;
                }
                let idle: Vec<String> = t.actions.iter().map(|(_, a)| a.clone()).filter(|a| !taken.contains(a)).collect();
                if !idle.is_empty() {
                    v.detail.push_str(&format!("; never taken: {}", idle.join(", ")));
                    v.warnings.push("never-taken".into());
                }
                let unreached = unreached(t, &taken, &ran);
                if !unreached.is_empty() {
                    v.detail.push_str(&format!("; never run: {}", lines(&unreached)));
                    v.warnings.push("never-run".into());
                    if let Some(c) = &mut v.checked {
                        c.unreached = unreached.iter().map(|(f, l)| format!("{f}:{l}")).collect();
                    }
                }
                let mut untriggered: Vec<String> = Vec::new();
                for (i, (_, name)) in t.triggers.iter().enumerate().filter(|(_, (p, _))| state_level(p)) {
                    let at = t.places.get(&format!("property {name}"));
                    let said = format!("{name} at {}", at.as_deref().unwrap_or("?"));
                    if !triggered.contains(&i.to_string()) && !untriggered.contains(&said) {
                        untriggered.push(said);
                    }
                }
                if !untriggered.is_empty() {
                    v.detail.push_str(&format!("; never triggered: {}", untriggered.join(", ")));
                    v.warnings.push("never-triggered".into());
                }
            }
            named(v, t, &outcome);
        }
        Err(e) => {
            v.kind = Some("internal".into());
            v.detail = e;
        }
    }
}

/// A failure in what is checked named for it: the contract, or the action
/// whose step fails, not an operator or function it calls.
fn named(v: &mut Verdict, t: &Job, outcome: &manyan::Outcome) {
    if let Some(kind @ ("runtime" | "assertion")) = v.kind.clone().as_deref() {
        let contract = t.obligations.iter().find_map(|(_, o)| if let Obligation::Assertion(f) = o { Some(f.clone()) } else { None });
        let in_invariant = kind == "runtime" && outcome.output.contains("Evaluating invariant ");
        let owner = if in_invariant { None } else { contract.or_else(|| outcome.states.last().and_then(|s| failing_action(t, s, kind))) };
        if let Some(owner) = owner {
            if kind == "assertion" && v.name.as_deref() != Some(&owner) {
                v.detail = format!("{} in {}", v.detail, v.name.as_deref().unwrap_or(""));
            }
            if let Some(call) = outcome.states.last().and_then(|s| failing_call(t, s, &owner, kind)) {
                let place = t.places.get(&format!("action {owner}")).map(|p| format!(" at {p}")).unwrap_or_default();
                let at = v.at.as_ref().map(|a| format!(" at {a}")).unwrap_or_default();
                v.shown.push(format!("{}. {call}{place}: {kind}{at}", v.trace.len() + 1));
                v.calls.push(call.clone());
                v.failing = Some(call);
            }
            v.name = Some(owner);
            if v.at.is_none() {
                v.at = failed_at(t, v, None);
            }
        }
    }
}

/// Whether the invariants are inductive within the model's domains, as
/// TLC checks `Init == TypeOK /\ Inv` to depth 1: they hold in each initial
/// state, and each step from a state of the variables' types, within the
/// domains, where they hold keeps them. A step that does not is a
/// counterexample to induction, from a state no behavior may reach. Nothing
/// is checked past the step: not the constraints, which bound a search of
/// what is reachable, nor properties or covers, which are of behaviors.
/// Three runs, each only if the one before passes: the initial states; each
/// state of the domains, for an invariant that raises there; each step.
fn inductive(v: &mut Verdict, t: &Job, workers: u32) {
    let (typed, domains) = match &t.typed {
        Ok(typed) => typed,
        Err((kind, detail)) => {
            (v.kind, v.detail) = (Some(kind.clone()), detail.clone());
            return;
        }
    };
    let body = t.modules[0].1.trim_end().trim_end_matches("====");
    let line = t.cfg.lines().find(|l| l.starts_with("INVARIANT ")).unwrap_or_default();
    let invariants: Vec<&str> = line.split_whitespace().skip(1).collect();
    let kept: String = t
        .cfg
        .lines()
        .filter(|l| {
            !["SPECIFICATION", "INVARIANT", "PROPERTY", "CONSTRAINT", "ACTION_CONSTRAINT", "SYMMETRY"].iter().any(|k| l.starts_with(k))
        })
        .map(|l| format!("{l}\n"))
        .collect();
    let job = |defs: String, cfg: String, first| Job {
        modules: std::iter::once(("Main".to_string(), format!("{body}{defs}====\n"))).chain(t.modules[1..].iter().cloned()).collect(),
        cfg: format!("{cfg}{kept}"),
        check_deadlock: false,
        bounded: false,
        symmetry: Vec::new(),
        marked: None,
        covers: Vec::new(),
        first,
        ..t.clone()
    };
    // the initial states, each with no step from it
    let init =
        job("TannyStop == Strict(vars, FALSE)\n".into(), format!("SPECIFICATION Spec\nACTION_CONSTRAINT TannyStop\n{line}\n"), "init");
    let all = |f: &dyn Fn(&(String, String)) -> String| typed.iter().map(f).collect::<Vec<_>>().join(" /\\ ");
    let held: String = invariants.iter().map(|i| format!(" /\\ {i}")).collect();
    let domain_defs = format!("TannyTyped == {}\nTannyHeld == TannyTyped{held}\n", all(&|(x, set)| format!("{x} \\in {set}")));
    // each state of the domains the invariants raise in, the invariants
    // evaluated in the order declared: stepped into from a seed, a state
    // outside every type, as Manyan shows no initial state one raises in
    let defs = format!(
        "{domain_defs}TannySeed == {}\nTannyEval == TannySeed \\/ TannyHeld \\/ TRUE\nTannyEnter == {}\nTannyAll == TannySeed /\\ [][TannySeed /\\ TannyEnter]_vars\n",
        all(&|(x, _)| format!("{x} = Undef")),
        all(&|(x, set)| format!("{x}' \\in {set}")),
    );
    let evaluated = job(defs, "SPECIFICATION TannyAll\nINVARIANT TannyEval\n".into(), "in the domains");
    // from each state of the domains the invariants hold in, each step,
    // which must keep each
    let mut defs = format!("{domain_defs}TannySpec == TannyTyped /\\ [][Next]_vars\n");
    let mut kept_by = Vec::new();
    for (i, inv) in invariants.iter().enumerate() {
        defs.push_str(&format!("TannyKept_{i} == [][{inv}']_vars\n"));
        kept_by.push(format!("TannyKept_{i}"));
    }
    let properties = if kept_by.is_empty() { String::new() } else { format!("PROPERTY {}\n", kept_by.join(" ")) };
    let mut step = job(defs, format!("SPECIFICATION TannySpec\nCONSTRAINT TannyHeld\n{properties}"), "in the domains");
    for (name, inv) in kept_by.into_iter().zip(&invariants) {
        if let Some((_, ob)) = t.obligations.iter().find(|(n, _)| n == inv) {
            step.obligations.push((name, ob.clone()));
        }
    }
    // each run, whether its traces start at the seed, and where a failure
    // past the initial states is: in a state no behavior may reach
    let runs = [
        (&init, false, ""),
        (&evaluated, true, "an invariant raises in a state of the domains, which may be unreachable"),
        (&step, false, "from a state of the domains where the invariants hold, which may be unreachable"),
    ];
    let mut failed = "";
    for (job, seeded, from) in runs {
        (v.verdict, v.kind, v.detail, v.checked) = ("ERROR", None, String::new(), None);
        match run(job, workers) {
            Ok(mut o) => {
                if seeded && !o.states.is_empty() {
                    o.states.remove(0);
                    o.actions.remove(0);
                }
                judge(v, job, &o);
                named(v, job, &o);
            }
            Err(e) => (v.kind, v.detail) = (Some("internal".into()), e),
        }
        if v.verdict != "PASS" {
            failed = from;
            break;
        }
    }
    let within = domains.iter().map(|(k, vs)| format!("{k} ∈ {}", domain(vs))).collect::<Vec<_>>().join(", ");
    let within = if within.is_empty() { "inductive".to_string() } else { format!("inductive within {within}") };
    match v.verdict {
        "PASS" => {
            // no PASS of every reachable state, for tanny diff to compare
            v.checked = None;
            let mut parts = vec![within, v.detail.clone()];
            let properties = t.cfg.lines().any(|l| l.starts_with("PROPERTY"));
            let unchecked: Vec<&str> = [(properties, "properties"), (!t.covers.is_empty(), "covers")]
                .into_iter()
                .filter_map(|(has, what)| has.then_some(what))
                .collect();
            if !unchecked.is_empty() {
                parts.push(format!("{} unchecked", unchecked.join(" and ")));
            }
            v.detail = parts.join("; ");
        }
        "FAIL" if !failed.is_empty() && v.kind.as_deref() == Some("invariant") => {
            v.kind = Some("induction".into());
            let breaks = format!("not {within}: a step from a state of the domains where the invariants hold breaks it");
            v.detail = if v.detail.is_empty() { breaks } else { format!("{}; {breaks}", v.detail) };
        }
        "FAIL" if !failed.is_empty() => v.detail = format!("{}; {failed}", v.detail),
        _ => {}
    }
}

/// Random behaviors' verdict: a FAIL as a check's, with the behavior that
/// fails as its trace; else INCONCLUSIVE, as the states no behavior reached
/// may fail. Temporal properties and covers are not checked: a behavior cut
/// at its depth tells neither.
fn simulated(v: &mut Verdict, t: &Job, sim: &manyan::Simulate) {
    let mut job = t.clone();
    job.cfg = t.cfg.lines().filter(|l| !l.starts_with("PROPERTY")).map(|l| format!("{l}\n")).collect();
    let options = Options { simulate: Some(sim.clone()), ..t.options() };
    match run_with(&job, &options) {
        Ok(o) => judge(v, &job, &o),
        Err(e) => {
            v.kind = Some("internal".into());
            v.detail = e;
            return;
        }
    }
    if v.verdict != "PASS" {
        return;
    }
    v.verdict = "INCONCLUSIVE";
    v.checked = None;
    let mut parts = vec![format!(
        "no violation in {} behaviors of {} steps, seed {}",
        sim.behaviors.unwrap_or_default(),
        sim.depth.unwrap_or_default(),
        sim.seed.unwrap_or_default()
    )];
    // the domains, constraint, symmetry and contracts a PASS names, after its states
    parts.extend(v.detail.split("; ").skip(1).map(str::to_string));
    let properties = t.cfg.lines().any(|l| l.starts_with("PROPERTY"));
    let unchecked: Vec<&str> =
        [(properties, "properties"), (!t.covers.is_empty(), "covers")].into_iter().filter_map(|(has, what)| has.then_some(what)).collect();
    if !unchecked.is_empty() {
        parts.push(format!("{} unchecked", unchecked.join(" and ")));
    }
    v.detail = parts.join("; ");
}

fn run(t: &Job, workers: u32) -> Result<manyan::Outcome, String> {
    run_with(t, &Options { workers, ..t.options() })
}

pub(crate) fn run_with(t: &Job, options: &Options) -> Result<manyan::Outcome, String> {
    let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
    let write = |name: &str, text: &str| std::fs::write(dir.path().join(name), text).map_err(|e| e.to_string());
    write(&format!("{}.tla", t.prelude.0), t.prelude.1)?;
    for (name, text) in &t.modules {
        write(&format!("{name}.tla"), text)?;
    }
    write("Main.cfg", &t.cfg)?;
    manyan::check(&dir.path().join("Main"), options).map_err(|e| e.to_string())
}

/// A value as TLA⁺ reads it. Manyan writes a function of no arguments `()`;
/// it is the empty sequence, `<<>>`, which TLA⁺ holds equal to it.
pub(crate) fn tla(v: &manyan::Value) -> String {
    use manyan::Value::*;
    let list = |xs: &[manyan::Value]| xs.iter().map(tla).collect::<Vec<_>>().join(", ");
    match v {
        Tuple(xs) => format!("<<{}>>", list(xs)),
        Set(xs) => format!("{{{}}}", list(xs)),
        Function(pairs) if pairs.is_empty() => "<<>>".into(),
        Function(pairs) => {
            format!("({})", pairs.iter().map(|(k, x)| format!("{} :> {}", tla(k), tla(x))).collect::<Vec<_>>().join(" @@ "))
        }
        _ => v.to_string(),
    }
}

/// The action whose step fails, as `kind`, at `last`, the state the failure
/// was met in: Manyan stops at that state, the end of the step before.
/// Each action is checked alone from `last`, with no invariant.
fn failing_action(t: &Job, last: &manyan::Value, kind: &str) -> Option<String> {
    probe_actions(t, last, |o| o.status != Status::Ok && tanny_message(&o.output).is_some_and(|m| m[0] == kind))
}

/// The variables a step leaves unsaid, as Manyan names them: an action
/// predicate that primes one on some of its paths only (#6).
fn undetermined(t: &Job, output: &str) -> Option<Vec<String>> {
    if !output.contains("not completely specified by the next-state action") {
        return None;
    }
    let rest = output.split_once("is not defined:").or_else(|| output.split_once("are not defined:"))?.1;
    let line = rest.split("Error:").next().unwrap_or(rest);
    let named: Vec<&str> = line.split(|c: char| c.is_whitespace() || c == ',' || c == '.').filter(|w| !w.is_empty()).collect();
    let vars: Vec<String> = t.variables.iter().filter(|(_, tla)| named.contains(&tla.as_str())).map(|(py, _)| py.clone()).collect();
    (!vars.is_empty()).then_some(vars)
}

/// The variable an initial state was evaluated without: an `Init` clause
/// that mentions it, as `s.x >= 0`, without saying what it is, which TLC
/// cannot enumerate.
fn unstarted(t: &Job, output: &str) -> Option<String> {
    let rest = output.split_once("In evaluation, the identifier ")?.1;
    let name = rest.split_once(" is either undefined")?.0;
    t.variables.iter().find(|(_, tla)| tla == name).map(|(py, _)| py.clone())
}

/// The ERROR of a step that does not say what a variable becomes, naming
/// the variable and, found by a probe of each action, the action.
fn undetermined_error(v: &mut Verdict, t: &Job, o: &manyan::Outcome, vars: &[String]) {
    v.verdict = "ERROR";
    v.kind = Some("unsupported".into());
    // the last state whole: Manyan may show the successor it could not finish
    let action = o
        .states
        .iter()
        .rev()
        .filter(|s| matches!(s, manyan::Value::Function(fs) if fs.len() == t.variables.len()))
        .find_map(|s| probe_actions(t, s, |p| undetermined(t, &p.output).is_some()));
    let (them, it) = if vars.len() == 1 { (vars[0].clone(), "it") } else { (vars.join(", "), "them") };
    let what = match action {
        Some(a) => format!("action {a}'s predicate"),
        None => "an action's predicate".into(),
    };
    v.detail = format!(
        "{what} gives no value to {them} on some of its paths; say what {it} becomes on each, as prime(s.{}) == s.{} where unchanged",
        vars[0], vars[0]
    );
}

/// The action that, run alone from `last`, gives an outcome `failed` holds of.
fn probe_actions(t: &Job, last: &manyan::Value, failed: impl Fn(&manyan::Outcome) -> bool) -> Option<String> {
    t.actions.iter().find(|(tla, _)| probe(t, last, &step_of(tla), &failed)).map(|(_, source)| source.clone())
}

/// The operator of all the steps of an action, as `A_take` gives `Step_take`.
fn step_of(action: &str) -> String {
    format!("Step_{}", action.strip_prefix("A_").unwrap_or(action))
}

/// Whether the step `next` from `last`, alone and with no invariant, gives
/// an outcome `failed` holds of.
fn probe(t: &Job, last: &manyan::Value, next: &str, failed: impl Fn(&manyan::Outcome) -> bool) -> bool {
    let manyan::Value::Function(fields) = last else { return false };
    let state: Vec<String> = fields.iter().map(|(n, v)| format!("{} = {}", n.to_string().trim_matches('"'), tla(v))).collect();
    let init = format!("Probe == {}\nProbeNext == {next}\nProbeStop == Strict(vars, FALSE)\n====", state.join(" /\\ "));
    let cfg: Vec<&str> = t
        .cfg
        .lines()
        .filter(|l| !["SPECIFICATION", "INVARIANT", "PROPERTY", "CONSTRAINT", "ACTION_CONSTRAINT"].iter().any(|k| l.starts_with(k)))
        .collect();
    let mut probe = t.clone();
    let main = &mut probe.modules[0].1;
    let Some(body) = main.trim_end().strip_suffix("====") else { return false };
    *main = format!("{body}{init}");
    probe.cfg = format!("INIT Probe\nNEXT ProbeNext\nACTION_CONSTRAINT ProbeStop\n{}\n", cfg.join("\n"));
    probe.check_deadlock = false;
    run(&probe, 1).is_ok_and(|o| failed(&o))
}

/// The call of `action`, as `take(who='a')`, that fails as `kind` from
/// `last`: found among the calls of the parameters' domains by halving them,
/// each half tried as one step.
fn failing_call(t: &Job, last: &manyan::Value, action: &str, kind: &str) -> Option<String> {
    let operator = &t.actions.iter().find(|(_, source)| source == action)?.0;
    let params: Vec<&str> = t.domains.iter().filter_map(|(k, _)| k.strip_prefix(action)?.strip_prefix('.')).collect();
    let values = |from: &[(String, Vec<String>)]| -> Vec<Vec<String>> {
        params
            .iter()
            .map(|p| from.iter().find(|(k, _)| k == &format!("{action}.{p}")).map(|(_, vs)| vs.clone()).unwrap_or_default())
            .collect()
    };
    let (python, tla) = (values(&t.domains), values(&t.tla_domains));
    if python.iter().zip(&tla).any(|(p, t)| p.len() != t.len()) {
        return None;
    }
    let mut calls: Vec<Vec<usize>> = vec![Vec::new()];
    for vs in &python {
        calls = calls.iter().flat_map(|c| (0..vs.len()).map(move |i| [c.as_slice(), &[i]].concat())).collect();
    }
    let step = |c: &Vec<usize>| {
        let args: Vec<&str> = c.iter().zip(&tla).map(|(&i, vs)| vs[i].as_str()).collect();
        let call = if args.is_empty() { operator.clone() } else { format!("{operator}({})", args.join(", ")) };
        if t.variables.is_empty() { format!("{call} /\\ UNCHANGED v_") } else { call }
    };
    let failed = |o: &manyan::Outcome| o.status != Status::Ok && tanny_message(&o.output).is_some_and(|m| m[0] == kind);
    while calls.len() > 1 {
        let half = calls[..calls.len() / 2].to_vec();
        let next = half.iter().map(step).collect::<Vec<_>>().join(" \\/ ");
        calls = if probe(t, last, &next, failed) { half } else { calls[half.len()..].to_vec() };
    }
    let c = calls.first()?;
    if !probe(t, last, &step(c), failed) {
        return None;
    }
    let args: Vec<String> = c.iter().zip(&params).zip(&python).map(|((&i, p), vs)| format!("{p}={}", vs[i])).collect();
    Some(format!("{action}({})", args.join(", ")))
}

/// The job that also prints each action the first time a reachable state
/// enables it, each statement marked the first time it runs, and each
/// `Cover` the first time a reachable state satisfies it: registers 1 to
/// the marks' count are the marks', the actions' after them, then the covers'.
fn taken_job(t: &Job) -> Option<Job> {
    let mut job = t.clone();
    let marks = match &t.marked {
        Some(m) => {
            job.modules = m.modules.clone();
            m.marks.len()
        }
        None => 0,
    };
    let main = &mut job.modules[0].1;
    let body = main.trim_end().strip_suffix("====")?;
    let seen: Vec<String> = t
        .actions
        .iter()
        .enumerate()
        .map(|(i, (_, a))| {
            let k = marks + i + 1;
            format!("    /\\ (TLCGet({k}) = 1 \\/ ~ENABLED Step_{a} \\/ (PrintT(\"tanny-taken|{a}\") /\\ TLCSet({k}, 1)))")
        })
        .chain(t.triggers.iter().enumerate().filter(|(_, (p, _))| state_level(p)).map(|(i, (p, _))| {
            let k = marks + t.actions.len() + t.covers.len() + i + 1;
            format!("    /\\ (TLCGet({k}) = 1 \\/ ~({p}) \\/ (PrintT(\"tanny-trigger|{i}\") /\\ TLCSet({k}, 1)))")
        }))
        .collect();
    let set: String =
        (1..=marks + t.actions.len() + t.covers.len() + t.triggers.len()).map(|k| format!("ASSUME TLCSet({k}, 0)\n")).collect();
    let mut text = format!("{body}{set}TannySeen ==\n    /\\ TRUE\n{}\n", seen.join("\n"));
    job.cfg = format!("{}\nINVARIANT TannySeen\n", t.cfg);
    if !t.covers.is_empty() {
        // a cover is satisfied in an initial state, or in a successor of a step
        // the action constraint allows: not in every state an invariant is
        // checked in. Each is evaluated in every state reached: one that fails there fails.
        let mark = |prime: &str| -> String {
            let each = t.covers.iter().enumerate().map(|(i, (tla, name))| {
                let k = marks + t.actions.len() + i + 1;
                format!("(~({tla}){prime} \\/ TLCGet({k}) = 1 \\/ (PrintT(\"tanny-cover|{name}\") /\\ TLCSet({k}, 1)))")
            });
            each.collect::<Vec<_>>().join(" /\\ ")
        };
        let allowed = if t.cfg.lines().any(|l| l == "ACTION_CONSTRAINT ActionConstraint") { "ActionConstraint /\\ " } else { "" };
        text.push_str(&format!("TannySpec == Spec /\\ {}\nTannyStep == {allowed}{}\n", mark(""), mark("'")));
        job.cfg = job.cfg.replace("SPECIFICATION Spec\n", "SPECIFICATION TannySpec\n") + "ACTION_CONSTRAINT TannyStep\n";
    }
    *main = text + "====\n";
    Some(job)
}

/// Whether a TLA⁺ formula is of one state, as an invariant may be: a `p` with
/// a temporal operator or a prime is not, and is not watched.
fn state_level(tla: &str) -> bool {
    !["[]", "<>", "~>", "WF_", "SF_", "'"].iter().any(|op| tla.contains(op))
}

/// What the job's `PrintT("tag|what")` printed: each `what`.
fn printed(output: &str, tag: &str) -> Vec<String> {
    output.split(&format!("\"{tag}|")).skip(1).filter_map(|r| r.split_once('"')).map(|(a, _)| a.to_string()).collect()
}

/// The lines of the actions taken that no mark printed of ran: a line runs
/// where any statement on it does. An action never taken is named as one.
/// Sorted, each once.
fn unreached(t: &Job, taken: &[String], ran: &[String]) -> Vec<(String, usize)> {
    let Some(Marked { marks, .. }) = &t.marked else { return Vec::new() };
    let ran: Vec<&(String, usize)> =
        marks.iter().enumerate().filter(|(i, _)| ran.contains(&(i + 1).to_string())).map(|(_, (_, l))| l).collect();
    let mut out: Vec<(String, usize)> =
        marks.iter().filter(|(a, l)| taken.contains(a) && !ran.contains(&l)).map(|(_, l)| l.clone()).collect();
    out.sort();
    out.dedup();
    out
}

/// Lines as a verdict shows them: `a.py:3, 7, b.py:2`.
fn lines(ls: &[(String, usize)]) -> String {
    let mut out: Vec<String> = Vec::new();
    for (i, (f, l)) in ls.iter().enumerate() {
        out.push(if i > 0 && ls[i - 1].0 == *f { l.to_string() } else { format!("{f}:{l}") });
    }
    out.join(", ")
}

/// The message of the first `Assert` tanny's translation failed:
/// `tanny|kind|name|detail`.
fn tanny_message(output: &str) -> Option<Vec<String>> {
    let at = output.find("\"tanny|")?;
    let rest = &output[at + 1..];
    let end = rest.find('"')?;
    Some(rest[..end].split('|').skip(1).map(str::to_string).collect())
}

pub(crate) fn judge(v: &mut Verdict, t: &Job, o: &manyan::Outcome) {
    v.at = None;
    v.trace = trace(t, o, false);
    v.shown = trace(t, o, true);
    v.set_steps(steps(t, o));
    // a lasso's last call steps back into its loop, unless it loops at its last state: it stays there
    let last = o.states.len() - usize::from(o.loop_to.is_some_and(|l| l == o.states.len()));
    v.calls = (1..=last).filter_map(|i| o.actions.get(i).map(|a| action(t, a))).collect();
    v.variables = t.variables.iter().map(|(n, _)| n.clone()).collect();
    v.loop_to = o.loop_to;
    v.params = t
        .domains
        .iter()
        .filter_map(|(k, _)| k.split_once('.').filter(|(a, _)| t.actions.iter().any(|(_, p)| p == a)).map(|(_, p)| p.to_string()))
        .collect();
    v.params.sort();
    v.params.dedup();
    // a failure tanny's translation tags is the user's, however Manyan met it:
    // in a step, an invariant or an action property
    if o.status != Status::Ok
        && let Some(m) = tanny_message(&o.output)
    {
        tagged(v, &m);
        v.at = failed_at(t, v, m.get(3).map(String::as_str));
        return;
    }
    let obligation = |name: &str| t.obligations.iter().find(|(n, _)| n == name).map(|(_, ob)| ob.clone());
    let fail = |v: &mut Verdict, kind: &str, name: String, detail: String| {
        v.verdict = "FAIL";
        v.kind = Some(kind.into());
        v.name = Some(name);
        v.detail = detail;
        v.at = failed_at(t, v, None);
    };
    match o.status {
        Status::Ok => {
            if o.distinct == Some(0) {
                v.kind = Some("vacuous".into());
                v.detail = "no initial state".into();
                v.trace.clear();
                v.shown.clear();
                v.set_steps(Vec::new());
                return;
            }
            v.verdict = "PASS";
            v.trace.clear();
            v.shown.clear();
            v.set_steps(Vec::new());
            let states = o.distinct.unwrap_or(0);
            v.checked = Some(Checked {
                states,
                domains: t.domains.iter().cloned().collect(),
                bounded: t.bounded,
                symmetry: t.symmetry.clone(),
                unreached: Vec::new(),
                trusted: t.trusted.clone(),
                check_deadlock: Some(t.check_deadlock),
                clauses: Some(t.clauses.clone()),
                digests: crate::clauses::DIGESTS,
                constants: t.constants.clone(),
            });
            let mut parts = vec![format!("{states} states")];
            if !t.domains.is_empty() {
                let shown: Vec<String> = t.domains.iter().map(|(k, vs)| format!("{k} ∈ {}", domain(vs))).collect();
                parts.push(shown.join(", "));
            }
            if t.bounded {
                parts.push("bounded by state_constraint".into());
            }
            if !t.symmetry.is_empty() {
                parts.push(format!("symmetry of {}", t.symmetry.join(", ")));
            }
            if !t.by_contract.is_empty() {
                parts.push(format!("by contract: {}", t.by_contract.join(", ")));
            }
            if !t.trusted.is_empty() {
                parts.push(format!("trusted: {}", t.trusted.join(", ")));
            }
            v.detail = parts.join("; ");
        }
        Status::Safety | Status::Liveness | Status::Assumption => {
            let ob = o.violated.iter().find_map(|n| obligation(n).or_else(|| obligation(&defined_at(t, n)?)));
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
                        Some(Tla::Tuple(xs)) => xs.get(1).map(|l| t.show.any(l)).unwrap_or_default(),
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
        Status::Timeout => limit(v, o, "timeout"),
        Status::Memory => limit(v, o, "memory"),
        _ => match (undetermined(t, &o.output), unstarted(t, &o.output)) {
            (Some(vars), _) => undetermined_error(v, t, o, &vars),
            (None, Some(x)) => {
                v.verdict = "ERROR";
                v.kind = Some("unsupported".into());
                v.detail = format!(
                    "the Init clauses do not say what {x} starts as, as s.{x} == v or s.{x} in (...) does; its default is not taken where one mentions it"
                );
            }
            (None, None) => rejected(v, o),
        },
    }
}

/// The definition a place lies in, `line N, col C to ... of module M`, as
/// Main names it: TLC names a conjunct it splits off a property by its
/// place, as `R1!Init`'s `v_d = 1 /\ v_e = 0` in the instance's module.
fn defined_at(t: &Job, place: &str) -> Option<String> {
    let line: usize = place.strip_prefix("line ")?.split(',').next()?.parse().ok()?;
    let module = place.rsplit_once(" of module ")?.1;
    let text = &t.modules.iter().find(|(m, _)| m == module)?.1;
    let defined = |l: &str| l.split_once(" == ").map(|(n, d)| (n.to_string(), d.to_string()));
    let name = text.lines().take(line).filter_map(defined).filter(|(n, _)| n.chars().all(|c| c.is_alphanumeric() || c == '_')).last()?.0;
    let (main, main_text) = t.modules.first()?;
    if module == main {
        return Some(name);
    }
    let instance = main_text.lines().filter_map(defined).find(|(_, d)| d.split_whitespace().take(2).eq(["INSTANCE", module]))?.0;
    Some(format!("{instance}!{name}"))
}

/// Map `Error: Assumption line N, ... of module Main is false.` back to the
/// Python `Assume` (or constant `Where`) name defined on line `N` of `Main.tla`.
fn assumption_name(t: &Job, output: &str) -> Option<String> {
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

/// Where a FAIL is in the source: the clause that failed, as `kind name`,
/// with a refinement's target or a conformance's clause and its `index`
/// among the action's; the line of an `assert`, in the action or function
/// it is in; else the action, or the function of a contract, the FAIL names.
fn failed_at(t: &Job, v: &Verdict, index: Option<&str>) -> Option<String> {
    let (kind, name) = (v.kind.as_deref()?, v.name.as_deref()?);
    let action = || t.places.get(&format!("action {name}"));
    let function = || t.places.get(&format!("function {name}"));
    match kind {
        "assertion" => {
            let line = v.detail.strip_prefix("assert at line ")?;
            let place = action().or_else(function)?;
            Some(format!("{}:{line}", place.rsplit_once(':')?.0))
        }
        "contract" | "precondition" => function(),
        "refinement" | "conformance" => {
            let clause = [kind, name, &v.detail].into_iter().chain(index).collect::<Vec<_>>().join(" ");
            t.places.get(&clause).or_else(action)
        }
        _ => t.places.get(&format!("{kind} {name}")).or_else(action),
    }
}

/// Where the action of step `i` of the trace is.
fn step_at(t: &Job, o: &manyan::Outcome, i: usize) -> Option<String> {
    let Some(Tla::Str(name)) = o.actions.get(i).filter(|_| i > 0)?.field("name") else { return None };
    let source = t.actions.iter().find(|(tla, _)| tla == name).map_or(name, |(_, p)| p);
    t.places.get(&format!("action {source}"))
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

/// A run stopped at `--timeout` or `--memory`: no verdict.
pub(crate) fn limit(v: &mut Verdict, o: &manyan::Outcome, kind: &str) {
    v.verdict = "ERROR";
    v.kind = Some(kind.into());
    v.detail = o.error.clone().unwrap_or_default().trim().to_string();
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

/// A domain as a verdict shows it: consecutive integers as a range.
pub(crate) fn domain(vs: &[String]) -> String {
    let ints: Option<Vec<i64>> = vs.iter().map(|v| v.parse().ok()).collect();
    if let Some(is) = ints
        && is.len() > 2
        && is.windows(2).all(|w| w[1] == w[0] + 1)
    {
        return format!("{}..{}", is[0], is[is.len() - 1]);
    }
    format!("{{{}}}", vs.join(", "))
}

/// The counterexample, in the source language's terms; with `places`, as the
/// text output shows it: with the place of each step's action, and after the
/// initial state only the values the step changes.
pub(crate) fn trace(t: &Job, o: &manyan::Outcome, places: bool) -> Vec<String> {
    let mut out = Vec::new();
    for (n, state) in o.states.iter().enumerate() {
        let step = o.actions.get(n).map(|a| action(t, a)).unwrap_or_default();
        let step = if n == 0 { t.first.to_string() } else { step };
        let step = match step_at(t, o, n).filter(|_| places) {
            Some(at) => format!("{step} at {at}"),
            None => step,
        };
        let vars: Vec<String> = t
            .variables
            .iter()
            .enumerate()
            .filter(|(_, (name, _))| !(t.hidden)(name))
            .filter(|(_, (_, tla))| !places || n == 0 || state.field(tla) != o.states[n - 1].field(tla))
            .filter_map(|(i, (name, tla))| state.field(tla).map(|v| format!("{name}={}", t.show.var(i, v))))
            .collect();
        let vars = if vars.is_empty() && n > 0 { "unchanged".to_string() } else { vars.join(", ") };
        out.push(format!("{}. {step}: {vars}", n + 1));
    }
    if let Some(l) = o.loop_to {
        out.push(format!("back to state {l}"));
    }
    out
}

/// The trace as IR values: none unless every value is one.
pub(crate) fn steps(t: &Job, o: &manyan::Outcome) -> Vec<Step> {
    let mut out = Vec::new();
    for (i, state) in o.states.iter().enumerate() {
        let (action, mut args) = (None, serde_json::Map::new());
        let action = match (i, o.actions.get(i)) {
            (0, _) | (_, None) => action,
            (_, Some(a)) => {
                let Some(Tla::Str(name)) = a.field("name") else { return Vec::new() };
                let source = t.actions.iter().find(|(tla, _)| tla == name).map(|(_, p)| p.clone()).unwrap_or(name.clone());
                if let Some(Tla::Function(kvs)) = a.field("context") {
                    for (k, v) in kvs {
                        if let Tla::Str(k) = k
                            && let Some(p) = k.strip_prefix("a_")
                        {
                            let Some(v) = t.show.ir_arg(&source, p, v) else { return Vec::new() };
                            args.insert(p.to_string(), v);
                        }
                    }
                }
                Some(source)
            }
        };
        let mut vars = serde_json::Map::new();
        for (j, (n, tla)) in t.variables.iter().enumerate() {
            if let Some(v) = state.field(tla) {
                let Some(v) = t.show.ir_var(j, v) else { return Vec::new() };
                vars.insert(n.clone(), v);
            }
        }
        out.push(Step { action, args, state: vars, at: step_at(t, o, i) });
    }
    out
}

fn action(t: &Job, a: &Tla) -> String {
    let name = match a.field("name") {
        Some(Tla::Str(s)) => s.clone(),
        _ => return String::new(),
    };
    let python = t.actions.iter().find(|(tla, _)| tla == &name).map(|(_, p)| p.clone()).unwrap_or(name);
    let args: Vec<String> = match a.field("context") {
        Some(Tla::Function(kvs)) => kvs
            .iter()
            .filter_map(|(k, v)| match k {
                Tla::Str(k) if k.starts_with("a_") => Some(format!("{}={}", &k[2..], t.show.any(v))),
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
            Type::Dict(..) if xs.is_empty() => "{}".into(),
            Type::Seq { list: true, .. } => format!("[{}]", items(xs, &elem(ty))),
            Type::Record(cls) if t.program_record(cls).is_some_and(|r| r.is_tuple && r.fields.len() == xs.len()) => {
                let rec = t.program_record(cls).expect("checked");
                let fields: Vec<String> = rec.fields.iter().zip(xs).map(|(f, v)| format!("{}={}", f.name, python(t, v, &f.ty))).collect();
                format!("{cls}({})", fields.join(", "))
            }
            Type::Union(ps) => {
                let mut matches = ps.iter().filter_map(|p| match p.bare() {
                    Type::Record(cls) => t.program_record(cls).filter(|r| r.is_tuple && r.fields.len() == xs.len()),
                    _ => None,
                });
                if let (Some(rec), None) = (matches.next(), matches.next()) {
                    let fields: Vec<String> =
                        rec.fields.iter().zip(xs).map(|(f, v)| format!("{}={}", f.name, python(t, v, &f.ty))).collect();
                    format!("{}({})", rec.name, fields.join(", "))
                } else if xs.len() == 1 {
                    format!("({},)", items(xs, &elem(ty)))
                } else {
                    format!("({})", items(xs, &elem(ty)))
                }
            }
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
            if kvs.is_empty() {
                if let Type::Record(cls) = ty.bare()
                    && t.program_record(cls).is_some_and(|r| r.is_tuple && r.fields.is_empty())
                {
                    return format!("{cls}()");
                }
                if matches!(ty.bare(), Type::Seq { .. }) {
                    return "()".into();
                }
            }
            if let Some((_, Tla::Str(cls))) = kvs.iter().find(|(k, _)| matches!(k, Tla::Str(s) if s == "t__")) {
                let rec = t.program_record(cls);
                let fields: Vec<String> = kvs
                    .iter()
                    .filter_map(|(k, v)| match k {
                        Tla::Str(s) if s != "t__" => {
                            let fname = s.strip_prefix("f_").unwrap_or(s);
                            let fty = rec.and_then(|r| r.fields.iter().find(|f| f.name == fname)).map(|f| &f.ty);
                            Some(format!("{fname}={}", python(t, v, fty.unwrap_or(&Type::Union(Vec::new())))))
                        }
                        _ => None,
                    })
                    .collect();
                return format!("{cls}({})", fields.join(", "));
            }
            format!(
                "{{{}}}",
                kvs.iter().map(|(k, v)| format!("{}: {}", python(t, k, &kt), python(t, v, &vt))).collect::<Vec<_>>().join(", ")
            )
        }
        Tla::Other(s) => s.clone(),
    }
}

/// A TLA⁺ value as the IR value (temporal-typing docs/ir.md §2) of the
/// Python value of type `ty` it stands for; none where it is not one.
fn ir(t: &Translation, v: &Tla, ty: &Type) -> Option<tanny_ir::ir::Value> {
    use tanny_ir::ir::{Tagged, Value as Ir};
    let any = Type::Union(Vec::new());
    // of a union, the member a value of this shape is
    let members: Vec<&Type> = match ty.bare() {
        Type::Union(ts) => ts.iter().map(Type::bare).collect(),
        t => vec![t],
    };
    let seq = members.iter().find_map(|t| match t {
        Type::Seq { elem, .. } | Type::Values(elem) => Some(&**elem),
        _ => None,
    });
    let dict = members.iter().find_map(|t| if let Type::Dict(k, v) = t { Some((&**k, &**v)) } else { None });
    let set = members.iter().find_map(|t| if let Type::Set { elem, .. } = t { Some(&**elem) } else { None });
    let all = |xs: &[&Tla], ty: &Type| xs.iter().map(|x| ir(t, x, ty)).collect::<Option<Vec<_>>>();
    Some(match v {
        Tla::Bool(b) => Ir::Bool(*b),
        Tla::Int(i) => Ir::Int(*i),
        Tla::Str(s) => Ir::Str(s.clone()),
        Tla::Model(m) if m == "None" => Ir::None(()),
        Tla::Model(m) => match t.model_values.iter().find(|(n, _)| n == m)? {
            (_, Value::Model { sort, name } | Value::Enum { sort, name }) => Ir::Tagged(Tagged::Model(sort.clone(), name.clone())),
            _ => return None,
        },
        Tla::Set(xs) => Ir::Tagged(Tagged::Set(all(&xs.iter().collect::<Vec<_>>(), set.unwrap_or(&any))?)),
        // TLA⁺ holds a sequence the function of 1..n it is, and an empty dict <<>>
        Tla::Tuple(_) | Tla::Function(_) => {
            let pairs: Vec<(Tla, &Tla)> = match v {
                Tla::Tuple(xs) => xs.iter().enumerate().map(|(i, x)| (Tla::Int(i as i64 + 1), x)).collect(),
                Tla::Function(kvs) => kvs.iter().map(|(k, x)| (k.clone(), x)).collect(),
                _ => unreachable!(),
            };
            let is_seq = match (seq, dict) {
                (Some(_), None) => true,
                (None, Some(_)) => false,
                (None, None) => matches!(v, Tla::Tuple(_)),
                (Some(_), Some(_)) => return None,
            };
            if is_seq {
                if pairs.iter().enumerate().any(|(i, (k, _))| *k != Tla::Int(i as i64 + 1)) {
                    return None;
                }
                Ir::Tagged(Tagged::Seq(all(&pairs.iter().map(|(_, x)| *x).collect::<Vec<_>>(), seq.unwrap_or(&any))?))
            } else {
                let (kt, vt) = dict.unwrap_or((&any, &any));
                let kvs = pairs.iter().map(|(k, x)| Some((ir(t, k, kt)?, ir(t, x, vt)?))).collect::<Option<Vec<_>>>()?;
                Ir::Tagged(Tagged::Map(kvs))
            }
        }
        Tla::Other(_) => return None,
    })
}
