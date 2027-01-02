//! `tanny mutate`: whether the specification constrains the code.
//!
//! A PASS says the action bodies satisfy the specification, not that the
//! specification constrains them: a weak invariant passes almost any body.
//! Each mutant is an action body with one small bug planted; one the
//! specification still passes is a behaviour no clause notices. Each mutant
//! is checked in a process of its own, so that mutants run at once and one
//! that runs too long is stopped.

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::time::{Duration, Instant};

use ruff_python_ast::visitor::{Visitor, walk_expr, walk_stmt};
use ruff_python_ast::{BoolOp, CmpOp, Expr, Number, Operator, Stmt};
use ruff_text_size::Ranged;
use serde::{Deserialize, Serialize};
use tanny_cli::MutateArgs;
use tanny_frontend::{Model, Program, Type, Unit};

use crate::check::{SCHEMA_VERSION, Search, Verdict, diagnostic, relative, unread, verdict};

/// A mutant's time limit is this many times the model's own check, and
/// `GRACE` more, for the process it runs in.
pub(crate) const SLOWER: u32 = 10;
pub(crate) const GRACE: Duration = Duration::from_secs(2);

#[derive(Debug, Serialize)]
pub struct MutateReport {
    pub schema_version: u32,
    pub models: Vec<ModelReport>,
    pub unread: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct ModelReport {
    pub file: String,
    pub model: String,
    /// The model's own verdict: only a PASS is mutated.
    pub verdict: &'static str,
    /// The model's own check, as `tanny check` shows it.
    pub check: String,
    pub killed: usize,
    pub survived: usize,
    pub invalid: usize,
    pub timeout: usize,
    pub never_run: usize,
    /// The mutants `--max` left unchecked.
    pub unsampled: usize,
    pub mutants: Vec<Outcome>,
}

#[derive(Debug, Serialize)]
pub struct Outcome {
    pub file: String,
    pub line: usize,
    pub action: String,
    pub operator: &'static str,
    pub before: String,
    pub after: String,
    /// `killed`, `survived`, `invalid`, `timeout` or `never-run`.
    pub outcome: &'static str,
    /// What caught a killed mutant (`invariant`, `ensures`, ...), or the
    /// error code of an invalid one.
    pub kind: Option<String>,
    /// The clause that caught it.
    pub name: Option<String>,
    pub detail: String,
    /// What a survivor's PASS warns of that the model's does not, as
    /// `never taken: pop`: the mutant passes by not doing something.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub warns: Vec<String>,
}

/// A small bug in an action body: `text` in place of the source from
/// `start` to `end` of `path`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Mutant {
    path: PathBuf,
    start: usize,
    end: usize,
    text: String,
    /// The line of what it changes, and of the statement that holds it:
    /// a mutant changes nothing where that statement never runs.
    line: usize,
    statement: usize,
    action: String,
    operator: &'static str,
    before: String,
    after: String,
}

/// What a mutant's process prints: its verdict, without the trace.
#[derive(Serialize, Deserialize)]
pub(crate) struct Found {
    verdict: String,
    kind: Option<String>,
    name: Option<String>,
    detail: String,
}

pub fn mutate(args: &MutateArgs) -> ExitCode {
    if crate::blood::is_blood(&args.path) {
        eprintln!("tanny mutate does not read Blood: a mutant would change the IR of the compiler, not the program");
        return ExitCode::from(2);
    }
    if let Some(one) = &args.one {
        return check_one(args, one);
    }
    let jobs = args.jobs.unwrap_or_else(|| std::thread::available_parallelism().map_or(1, |n| n.get())).max(1);
    let report = if crate::ir::is_document(&args.path) {
        crate::mutate_ir::report(&args.path, args.model.as_deref(), args.max, jobs)
    } else {
        mutate_report(&args.path, &args.root, args.model.as_deref(), args.max, jobs)
    };
    if args.json {
        println!("{}", serde_json::to_string_pretty(&report).expect("json"));
    } else if !report.models.is_empty() || !report.unread.is_empty() {
        println!("{}", text(&report));
    }
    if report.models.is_empty() && args.model.is_some() {
        eprintln!("no model {} in {}", args.model.as_deref().unwrap_or(""), args.path.display());
        return ExitCode::from(2);
    }
    if report.models.iter().any(|m| m.verdict != "PASS") || !report.unread.is_empty() {
        ExitCode::from(2)
    } else if report.models.iter().any(|m| m.survived > 0) {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}

/// The report as `tanny mutate` prints it: per model, how many mutants
/// were killed, then each survivor and each timeout, and each line no
/// state runs.
pub fn text(report: &MutateReport) -> String {
    let mut out = Vec::new();
    for m in &report.models {
        if m.verdict != "PASS" {
            out.push(m.check.clone());
            continue;
        }
        let mut head = format!("{}::{}  killed {} of {}", m.file, m.model, m.killed, m.killed + m.survived);
        for (n, what) in [(m.invalid, "invalid"), (m.timeout, "timed out"), (m.never_run, "on never-run lines"), (m.unsampled, "unsampled")]
        {
            if n > 0 {
                head.push_str(&format!("; {n} {what}"));
            }
        }
        out.push(head);
        for o in &m.mutants {
            let what = match o.outcome {
                "survived" => "survives",
                "timeout" => "times out",
                _ => continue,
            };
            let warns = if o.warns.is_empty() { String::new() } else { format!(", but {}", o.warns.join("; ")) };
            out.push(format!("{}:{}  {}  {} → {}  {what}{warns}", o.file, o.line, o.action, o.before, o.after));
        }
        let mut idle: Vec<(&str, usize, &str)> =
            m.mutants.iter().filter(|o| o.outcome == "never-run").map(|o| (o.file.as_str(), o.line, o.action.as_str())).collect();
        idle.dedup();
        for (file, line, action) in idle {
            let n = m.mutants.iter().filter(|o| o.outcome == "never-run" && o.file == file && o.line == line).count();
            out.push(format!("{file}:{line}  {action}  never runs: {n} mutant{} unchecked", if n == 1 { "" } else { "s" }));
        }
    }
    out.extend(report.unread.iter().cloned());
    out.join("\n")
}

pub fn mutate_report(path: &Path, roots: &[PathBuf], only: Option<&str>, max: Option<usize>, jobs: usize) -> MutateReport {
    let program = tanny_frontend::load(&[path.to_path_buf()], roots);
    let mut report = MutateReport { schema_version: SCHEMA_VERSION, models: Vec::new(), unread: Vec::new() };
    for (index, model) in program.models.iter().enumerate().filter(|(_, m)| only.is_none_or(|n| m.name == n)) {
        let started = Instant::now();
        let v = verdict(&program, model, &Search::default());
        let limit = started.elapsed() * SLOWER + GRACE;
        let mut m = ModelReport {
            file: v.file.clone(),
            model: v.model.clone(),
            verdict: v.verdict,
            check: v.line(),
            killed: 0,
            survived: 0,
            invalid: 0,
            timeout: 0,
            never_run: 0,
            unsampled: 0,
            mutants: Vec::new(),
        };
        if v.verdict == "PASS" {
            let mutants = mutants(&program, model);
            let (idle, run): (Vec<usize>, Vec<usize>) = (0..mutants.len()).partition(|&i| never_runs(&v, &mutants[i]));
            let sampled = sample(&run, max);
            m.unsampled = run.len() - sampled.len();
            let found = run_all(&sampled, jobs, limit, |i| {
                let mut cmd = Command::new(std::env::current_exe().expect("tanny's own path"));
                cmd.arg("mutate").arg(path).arg("--one").arg(format!("{index}:{i}"));
                for r in roots {
                    cmd.arg("--root").arg(r);
                }
                Some(cmd)
            });
            let mut outcomes: Vec<(usize, Option<Found>)> =
                idle.iter().map(|&i| (i, None)).chain(found.into_iter().map(|(i, f)| (i, Some(f)))).collect();
            outcomes.sort_by_key(|(i, _)| *i);
            for (i, found) in outcomes {
                let o = outcome(&mutants[i], found, &v.detail);
                match o.outcome {
                    "killed" => m.killed += 1,
                    "survived" => m.survived += 1,
                    "invalid" => m.invalid += 1,
                    "timeout" => m.timeout += 1,
                    _ => m.never_run += 1,
                }
                m.mutants.push(o);
            }
        }
        report.models.push(m);
    }
    report.unread = unread(&program).into_iter().map(diagnostic).collect();
    report
}

/// The mutant's outcome from its verdict: none for one never run, and a
/// verdict of `timeout` for one stopped.
fn outcome(m: &Mutant, found: Option<Found>, passed: &str) -> Outcome {
    planted(relative(&m.path), m.line, &m.action, m.operator, &m.before, &m.after, found, passed)
}

/// The outcome of a mutant planted at `file:line` in `action`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn planted(
    file: String,
    line: usize,
    action: &str,
    operator: &'static str,
    before: &str,
    after: &str,
    found: Option<Found>,
    passed: &str,
) -> Outcome {
    let mut o = Outcome {
        file,
        line,
        action: action.into(),
        operator,
        before: before.into(),
        after: after.into(),
        outcome: "never-run",
        kind: None,
        name: None,
        detail: String::new(),
        warns: Vec::new(),
    };
    if let Some(f) = found {
        o.outcome = match f.verdict.as_str() {
            "PASS" => "survived",
            "FAIL" => "killed",
            "timeout" => "timeout",
            _ => "invalid",
        };
        (o.kind, o.name, o.detail) = (f.kind, f.name, f.detail);
        if o.outcome == "survived" {
            let had: Vec<&str> = passed.split("; ").collect();
            o.warns = o.detail.split("; ").filter(|p| p.starts_with("never ") && !had.contains(p)).map(String::from).collect();
        }
    }
    o
}

/// Whether the mutant is on a line no reachable state runs, or in an
/// action no reachable state takes: it passes as the model does.
fn never_runs(v: &Verdict, m: &Mutant) -> bool {
    let at = format!("{}:{}", relative(&m.path), m.statement);
    let unreached = v.checked.as_ref().is_some_and(|c| c.unreached.contains(&at));
    let idle = v.detail.split("; ").find_map(|p| p.strip_prefix("never taken: ")).is_some_and(|a| a.split(", ").any(|a| a == m.action));
    unreached || idle
}

/// At most `max` of `all`, spread evenly over them.
pub(crate) fn sample(all: &[usize], max: Option<usize>) -> Vec<usize> {
    match max {
        Some(n) if n < all.len() => (0..n).map(|i| all[i * all.len() / n]).collect(),
        _ => all.to_vec(),
    }
}

/// Check each mutant numbered in `todo`, `jobs` at once, each in a process
/// of its own that `command` gives, stopped past `limit`. The process prints
/// a `Found`, or a `tanny check --json` report of one verdict.
pub(crate) fn run_all(todo: &[usize], jobs: usize, limit: Duration, command: impl Fn(usize) -> Option<Command>) -> Vec<(usize, Found)> {
    // what a process stopped leaves in its temporary directory goes with this one
    let tmp = tempfile::tempdir().ok();
    let mut todo = todo.iter().rev().copied().collect::<Vec<_>>();
    let mut running: Vec<(usize, std::process::Child, Instant)> = Vec::new();
    let mut done = Vec::new();
    while !todo.is_empty() || !running.is_empty() {
        while running.len() < jobs
            && let Some(i) = todo.pop()
        {
            let Some(mut cmd) = command(i) else {
                done.push((i, crashed("its document could not be written".into())));
                continue;
            };
            if let Some(t) = &tmp {
                cmd.env("TMPDIR", t.path());
            }
            let child = cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn();
            match child {
                Ok(c) => running.push((i, c, Instant::now())),
                Err(e) => done.push((i, crashed(e.to_string()))),
            }
        }
        let mut k = 0;
        while k < running.len() {
            let (i, child, started) = &mut running[k];
            let (i, exited) = (*i, child.try_wait());
            if matches!(exited, Ok(None)) && started.elapsed() < limit {
                k += 1;
                continue;
            }
            let (_, mut child, _) = running.swap_remove(k);
            let found = match exited {
                Ok(Some(_)) => {
                    let out = child.wait_with_output();
                    out.map_err(|e| e.to_string())
                        .and_then(|o| found(&o.stdout).ok_or_else(|| String::from_utf8_lossy(&o.stderr).trim().to_string()))
                }
                Ok(None) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    Ok(Found {
                        verdict: "timeout".into(),
                        kind: None,
                        name: None,
                        detail: format!("still running after {:.1}s", limit.as_secs_f64()),
                    })
                }
                Err(e) => Err(e.to_string()),
            };
            done.push((i, found.unwrap_or_else(crashed)));
        }
        if !running.is_empty() {
            std::thread::sleep(Duration::from_millis(5));
        }
    }
    done
}

/// What a mutant's process printed: a `Found`, or a check report's one verdict.
fn found(stdout: &[u8]) -> Option<Found> {
    if let Ok(f) = serde_json::from_slice::<Found>(stdout) {
        return Some(f);
    }
    let report: serde_json::Value = serde_json::from_slice(stdout).ok()?;
    if let Some(v) = report["verdicts"].get(0) {
        let text = |k: &str| v[k].as_str().map(String::from);
        return Some(Found {
            verdict: text("verdict")?,
            kind: text("kind"),
            name: text("name"),
            detail: text("detail").unwrap_or_default(),
        });
    }
    // a document not read, or no model of it: its errors
    let unread: Vec<&str> = report["unread"].as_array()?.iter().filter_map(|u| u.as_str()).collect();
    Some(Found { verdict: "ERROR".into(), kind: Some("unread".into()), name: None, detail: unread.join("; ") })
}

fn crashed(detail: String) -> Found {
    Found { verdict: "ERROR".into(), kind: Some("internal".into()), name: None, detail }
}

/// `tanny mutate PATH --one M:I`: check the mutant `I` of the model `M`,
/// and print what was found.
fn check_one(args: &MutateArgs, one: &str) -> ExitCode {
    let (m, i) = match one.split_once(':').map(|(m, i)| (m.parse::<usize>(), i.parse::<usize>())) {
        Some((Ok(m), Ok(i))) => (m, i),
        _ => {
            eprintln!("--one takes MODEL:MUTANT, two numbers");
            return ExitCode::from(2);
        }
    };
    let program = tanny_frontend::load(std::slice::from_ref(&args.path), &args.root);
    let Some(model) = program.models.get(m) else { return ExitCode::from(2) };
    let Some(mutant) = mutants(&program, model).into_iter().nth(i) else { return ExitCode::from(2) };
    let source = program.modules.iter().find(|f| f.0 == mutant.path).map(|f| f.2.as_str()).unwrap_or("");
    let text = format!("{}{}{}", &source[..mutant.start], mutant.text, &source[mutant.end..]);
    let mutated = tanny_frontend::load_with(std::slice::from_ref(&args.path), &args.root, &[(mutant.path.clone(), text)]);
    let Some(model) = mutated.models.iter().find(|x| x.name == model.name && x.loc.path == model.loc.path) else {
        return ExitCode::from(2);
    };
    let v = verdict(&mutated, model, &Search::default());
    let found = Found { verdict: v.verdict.into(), kind: v.kind, name: v.name, detail: v.detail };
    println!("{}", serde_json::to_string(&found).expect("json"));
    ExitCode::SUCCESS
}

/// The mutants of the bodies a model checks: of its specification's
/// actions it takes, or of its contract's function; of each function they
/// call, transitively, and each its calls are taken by the contract of,
/// whose contract the model checks first. Not of a function trusted, whose
/// body is not read. In the order of the source; each once.
fn mutants(program: &Program, model: &Model) -> Vec<Mutant> {
    let mut bodies: Vec<(&str, &[Stmt], &Type, &Path)> = Vec::new();
    match &model.unit {
        Some(Unit::Spec(q)) => {
            for a in program.spec(q).map(|s| s.actions.as_slice()).unwrap_or_default() {
                if let Some(body) = &a.body
                    && model.actions.contains(&a.name)
                {
                    bodies.push((&a.name, body, &a.returns, &a.loc.path));
                }
            }
        }
        Some(Unit::Contract(q)) => {
            if let Some(f) = program.function(q).filter(|f| !f.opaque) {
                bodies.push((&f.name, &f.body, &f.returns, &f.loc.path));
            }
        }
        None => {}
    }
    let unread = tanny_translate::translate_noting_unread(program, model).1;
    let readable = |f: &&tanny_frontend::Function| !f.opaque && !unread.iter().any(|(q, _)| q == &f.qualname);
    let mut functions: Vec<&tanny_frontend::Function> =
        model.by_contract.iter().filter_map(|q| program.function(q)).filter(readable).collect();
    let mut todo: Vec<(&[Stmt], &Path)> = bodies.iter().map(|b| (b.1, b.3)).collect();
    todo.extend(functions.iter().map(|f| (f.body.as_slice(), f.loc.path.as_path())));
    while let Some((body, path)) = todo.pop() {
        let mut calls = Calls { program, path, out: Vec::new() };
        for s in body {
            calls.visit_stmt(s);
        }
        for f in calls.out.into_iter().filter(readable) {
            let own = matches!(&model.unit, Some(Unit::Contract(q)) if q == &f.qualname);
            if !own && !functions.iter().any(|g| g.qualname == f.qualname) {
                functions.push(f);
                todo.push((&f.body, &f.loc.path));
            }
        }
    }
    bodies.extend(functions.iter().map(|f| (f.name.as_str(), f.body.as_slice(), &f.returns, f.loc.path.as_path())));
    let mut out = Vec::new();
    for (action, body, returns, path) in bodies {
        let Some(source) = program.modules.iter().find(|m| m.0 == path).map(|m| m.2.as_str()) else { continue };
        let mut planter = Planter { source, path, action, returns, statements: Vec::new(), out: &mut out };
        for s in body {
            planter.visit_stmt(s);
        }
    }
    out.sort();
    out.dedup_by(|a, b| (&a.path, a.start, a.end, &a.text) == (&b.path, b.start, b.end, &b.text));
    out
}

/// The module-level functions a body calls: by a name the module binds
/// them to, or as `module.f`.
struct Calls<'p> {
    program: &'p Program,
    path: &'p Path,
    out: Vec<&'p tanny_frontend::Function>,
}

impl<'a> Visitor<'a> for Calls<'_> {
    fn visit_expr(&mut self, expr: &'a Expr) {
        if let Expr::Call(c) = expr {
            let f = match &*c.func {
                Expr::Name(n) if self.program.lib(self.path, &n.id).is_none() => self.program.function_named(self.path, &n.id),
                Expr::Attribute(a) => match &*a.value {
                    Expr::Name(m) => self
                        .program
                        .module_named(self.path, &m.id)
                        .and_then(|module| self.program.function(&format!("{module}.{}", a.attr.id))),
                    _ => None,
                },
                _ => None,
            };
            self.out.extend(f);
        }
        walk_expr(self, expr);
    }
}

/// Plants each mutant of a body.
struct Planter<'a> {
    source: &'a str,
    path: &'a Path,
    action: &'a str,
    returns: &'a Type,
    /// The lines of the statements the walk is in.
    statements: Vec<usize>,
    out: &'a mut Vec<Mutant>,
}

impl Planter<'_> {
    fn line(&self, at: usize) -> usize {
        self.source[..at].matches('\n').count() + 1
    }

    /// The mutant that writes `text` from `start` to `end`, shown as the
    /// node from `from` to `to` before and after.
    fn plant(&mut self, operator: &'static str, (from, to): (usize, usize), (start, end): (usize, usize), text: &str) {
        let s = self.source;
        let after = format!("{}{text}{}", &s[from..start], &s[end..to]);
        let mutant = Mutant {
            path: self.path.to_path_buf(),
            start,
            end,
            text: text.into(),
            line: self.line(from),
            statement: self.statements.last().copied().unwrap_or_else(|| self.line(from)),
            action: self.action.into(),
            operator,
            before: shown(&s[from..to]),
            after: shown(&after),
        };
        self.out.push(mutant);
    }

    /// The operator `token` between two operands, from `a` to `b`: past
    /// spaces, parentheses and comments.
    fn token(&self, a: usize, b: usize, token: &str) -> Option<(usize, usize)> {
        let mut at = a;
        while at < b {
            let rest = &self.source[at..b];
            if rest.starts_with('#') {
                at += rest.find('\n').unwrap_or(rest.len());
            } else if rest.starts_with(token) {
                return Some((at, at + token.len()));
            } else {
                at += rest.chars().next().map_or(1, char::len_utf8);
            }
        }
        None
    }

    /// Each `old` between consecutive operands written as `new`: one mutant.
    fn swap(&mut self, operator: &'static str, node: (usize, usize), between: &[(usize, usize)], old: &str, new: &str) {
        let tokens: Option<Vec<(usize, usize)>> = between.iter().map(|&(a, b)| self.token(a, b, old)).collect();
        let Some(tokens) = tokens.filter(|t| !t.is_empty()) else { return };
        // a mutant is one splice: the operands between the tokens are kept
        let (start, end) = (tokens[0].0, tokens[tokens.len() - 1].1);
        let mut text = String::new();
        for (k, t) in tokens.iter().enumerate() {
            text.push_str(new);
            if let Some(next) = tokens.get(k + 1) {
                text.push_str(&self.source[t.1..next.0]);
            }
        }
        self.plant(operator, node, (start, end), &text);
    }
}

/// Source as a mutant is shown: on one line, its first if it spans many.
fn shown(s: &str) -> String {
    let mut lines = s.lines();
    let first = lines.next().unwrap_or("").trim_end();
    if lines.next().is_some() { format!("{first} …") } else { first.to_string() }
}

fn range<T: Ranged>(node: &T) -> (usize, usize) {
    (node.start().to_usize(), node.end().to_usize())
}

/// The operator another of the same precedence replaces.
fn arithmetic(op: Operator) -> Option<(&'static str, &'static str)> {
    match op {
        Operator::Add => Some(("+", "-")),
        Operator::Sub => Some(("-", "+")),
        _ => None,
    }
}

fn comparison(op: CmpOp) -> Option<(&'static str, &'static str)> {
    match op {
        CmpOp::Lt => Some(("<", "<=")),
        CmpOp::LtE => Some(("<=", "<")),
        CmpOp::Gt => Some((">", ">=")),
        CmpOp::GtE => Some((">=", ">")),
        CmpOp::Eq => Some(("==", "!=")),
        CmpOp::NotEq => Some(("!=", "==")),
        _ => None,
    }
}

impl<'a> Visitor<'a> for Planter<'_> {
    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        let node = range(stmt);
        self.statements.push(self.line(node.0));
        let docstring = matches!(stmt, Stmt::Expr(e) if e.value.is_string_literal_expr());
        if !matches!(stmt, Stmt::Pass(_)) && !docstring {
            // a statement deleted keeps the lines after it where they were
            let pass = format!("pass{}", "\n".repeat(self.source[node.0..node.1].matches('\n').count()));
            self.plant("delete", node, node, &pass);
        }
        match stmt {
            Stmt::AugAssign(a) => {
                if let Some((old, new)) = arithmetic(a.op) {
                    let between = [(a.target.end().to_usize(), a.value.start().to_usize())];
                    self.swap("arithmetic", node, &between, &format!("{old}="), &format!("{new}="));
                }
            }
            Stmt::If(i) => {
                for test in std::iter::once(&*i.test).chain(i.elif_else_clauses.iter().filter_map(|c| c.test.as_ref())) {
                    let t = range(test);
                    self.plant("condition", t, t, &format!("not ({})", &self.source[t.0..t.1]));
                }
            }
            Stmt::Return(r) => {
                if let Some(v) = &r.value {
                    let t = range(&**v);
                    let zero = matches!(&**v, Expr::NumberLiteral(n) if matches!(&n.value, Number::Int(i) if i.as_i64() == Some(0)));
                    let other = match self.returns.bare() {
                        Type::Bool => Some(format!("not ({})", &self.source[t.0..t.1])),
                        Type::Int => Some(if zero { "1" } else { "0" }.to_string()),
                        _ => None,
                    };
                    if let Some(other) = other {
                        self.plant("return", node, t, &other);
                    }
                }
            }
            _ => {}
        }
        walk_stmt(self, stmt);
        self.statements.pop();
    }

    fn visit_expr(&mut self, expr: &'a Expr) {
        let node = range(expr);
        match expr {
            Expr::NumberLiteral(n) => {
                if let Number::Int(i) = &n.value
                    && let Some(i) = i.as_i64()
                {
                    self.plant("integer", node, node, &(i + 1).to_string());
                    if i > 0 {
                        self.plant("integer", node, node, &(i - 1).to_string());
                    }
                }
            }
            Expr::BinOp(b) => {
                if let Some((old, new)) = arithmetic(b.op) {
                    self.swap("arithmetic", node, &[(b.left.end().to_usize(), b.right.start().to_usize())], old, new);
                }
            }
            Expr::Compare(c) => {
                let operands = &c.operands;
                for (k, op) in c.ops.iter().enumerate() {
                    if let Some((old, new)) = comparison(*op) {
                        let between = (operands[k].end().to_usize(), operands[k + 1].start().to_usize());
                        self.swap("comparison", node, &[between], old, new);
                    }
                }
            }
            Expr::BoolOp(b) => {
                let (old, new) = match b.op {
                    BoolOp::And => ("and", "or"),
                    BoolOp::Or => ("or", "and"),
                };
                let between: Vec<(usize, usize)> = b.values.windows(2).map(|w| (w[0].end().to_usize(), w[1].start().to_usize())).collect();
                self.swap("boolean", node, &between, old, new);
            }
            _ => {}
        }
        walk_expr(self, expr);
    }
}
