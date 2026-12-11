//! What a model checks, clause by clause: each with a digest of its source,
//! normalized, so that `tanny diff` sees a clause dropped, edited or added,
//! and not one only reformatted. What clauses read, a helper function, a
//! module's constant or a `Pure` operator, is a clause of its own, which
//! each clause reading it names: an edit of one is named once.

/// The version of the digests: a report's clauses are compared only with
/// those of a report of the same version.
pub const DIGESTS: u32 = 2;

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use ruff_python_ast::comparable::{ComparableExpr, ComparableStmt};
use ruff_python_ast::visitor::transformer::{Transformer, walk_expr, walk_parameter};
use ruff_python_ast::visitor::{self, Visitor};
use ruff_python_ast::{Expr, Parameter, Stmt};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tanny_frontend::{ClauseKind, Function, Lambda, Model, Program, Spec, Type, Unit};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Clause {
    /// `init`, `invariant`, `requires`, `where`, `state_constraint`, ...
    pub kind: String,
    /// The action or function it belongs to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub of: Option<String>,
    /// Its own name, or the parameter's or variable's a `Where` is of.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// SHA-256 of its normalized source, in hex.
    pub digest: String,
}

impl Clause {
    fn new(kind: &str, of: Option<&str>, name: Option<&str>, canonical: &str) -> Clause {
        let digest = Sha256::digest(canonical.as_bytes()).iter().map(|b| format!("{b:02x}")).collect();
        Clause { kind: kind.into(), of: of.map(Into::into), name: name.map(Into::into), digest }
    }

    /// Whether it narrows what is checked, as a `Requires` does: one added
    /// checks less; one gone, more. A trusted function's contract is
    /// assumed: each part of it narrows.
    pub fn narrows(&self, trusted: &[String]) -> bool {
        let of_trusted = self.of.as_ref().is_some_and(|f| trusted.contains(f));
        match self.kind.as_str() {
            "requires" | "init" | "fairness" | "state_constraint" | "action_constraint" => true,
            "where" => self.of.is_some() && (self.name.as_deref() != Some("return") || of_trusted),
            "ensures" => of_trusted,
            _ => false,
        }
    }

    /// As `tanny diff` names it, with `of` (or `to`) before what it belongs to.
    pub fn shown(&self, of: &str) -> String {
        let mut out = self.kind.clone();
        if let Some(n) = &self.name {
            out.push_str(&format!(" {n}"));
        }
        if let Some(f) = &self.of {
            out.push_str(&format!(" {of} {f}"));
        }
        out
    }
}

/// What a Python model checks: of its specification, the clauses it
/// checks and those of the actions it takes; of a contract, the function's;
/// with the contracts its calls are taken by.
pub(crate) fn python(program: &Program, model: &Model, trusted: &[String]) -> Vec<Clause> {
    let mut out = Vec::new();
    let found = RefCell::new(BTreeMap::new());
    let spec = match &model.unit {
        Some(Unit::Spec(q)) => program.spec(q),
        _ => None,
    };
    let py = Py { program, spec, found: &found };
    match &model.unit {
        Some(Unit::Spec(_)) => {
            if let Some(spec) = spec {
                py.spec(spec, Some(model), &mut out);
            }
        }
        Some(Unit::Contract(q)) => Py { spec: None, ..py }.function(q, &mut out),
        None => {}
    }
    for (kind, l) in [("state_constraint", &model.state_constraint), ("action_constraint", &model.action_constraint)] {
        if let Some(l) = l {
            out.push(Clause::new(kind, None, None, &py.pred(l)));
        }
    }
    for f in model.by_contract.iter().chain(trusted) {
        Py { spec: None, ..py }.function(f, &mut out);
    }
    out.extend(read_clauses(found.into_inner()));
    out.sort();
    out.dedup();
    out
}

/// The value of each constant of a Python model's specification, as Python
/// prints it: the model's, or the default's.
pub(crate) fn python_constants(program: &Program, model: &Model) -> BTreeMap<String, String> {
    let Some(Unit::Spec(q)) = &model.unit else { return BTreeMap::new() };
    let Some(spec) = program.spec(q) else { return BTreeMap::new() };
    let mut out = BTreeMap::new();
    for c in &spec.constants {
        let value = match model.constants.iter().find(|(k, _)| k == &c.name) {
            Some((_, v)) => v.to_string(),
            None => match (&c.value, &c.default) {
                (Some(v), _) => v.to_string(),
                // a default the reader computes no value of: its syntax tree, with what it reads
                (None, Some(d)) => {
                    let found = RefCell::new(BTreeMap::new());
                    let py = Py { program, spec: Some(spec), found: &found };
                    let digest = Clause::new(
                        "constant",
                        None,
                        None,
                        &py.folded(format!("{:?}", ComparableExpr::from(d)), py.reads(&c.loc.path, &[], d)),
                    )
                    .digest;
                    format!("default {digest}")
                }
                (None, None) => continue,
            },
        };
        out.insert(c.name.clone(), value);
    }
    out
}

/// What a clause reads besides itself: a module's constant, a function it
/// calls, or a `Pure` operator of its specification.
enum Read<'p> {
    Global(PathBuf, String),
    Function(&'p Function),
    Operator(&'p Spec, &'p tanny_frontend::Operator),
}

/// A Python clause's digest, of its own syntax tree and of what it reads,
/// transitively, as the translation resolves each name. `spec` is the
/// specification whose operators a state's attributes name.
#[derive(Clone, Copy)]
struct Py<'p> {
    program: &'p Program,
    spec: Option<&'p Spec>,
    /// What the clauses read, transitively, by key: each a clause of its own.
    found: &'p RefCell<BTreeMap<String, String>>,
}

impl<'p> Py<'p> {
    /// A specification's clauses: of a model, those it checks; of one refined, all.
    fn spec(self, spec: &'p Spec, model: Option<&Model>, out: &mut Vec<Clause>) {
        let checks = |name: &String, names: fn(&Model) -> &Vec<String>| model.is_none_or(|m| names(m).contains(name));
        for c in &spec.clauses {
            let (kind, checked) = match c.kind {
                ClauseKind::Assume => ("assume", true),
                ClauseKind::Init => ("init", true),
                ClauseKind::Invariant => ("invariant", checks(&c.name, |m| &m.invariants)),
                ClauseKind::ActionInvariant => ("action-invariant", checks(&c.name, |m| &m.invariants)),
                ClauseKind::Property => ("property", checks(&c.name, |m| &m.properties)),
                ClauseKind::Fairness => ("fairness", true),
                ClauseKind::Cover => ("cover", true),
            };
            if checked {
                out.push(Clause::new(kind, None, Some(&c.name), &self.pred(&c.pred)));
            }
        }
        for f in spec.constants.iter().chain(&spec.variables) {
            self.wheres(&f.ty, None, &f.name, out);
        }
        for a in spec.actions.iter().filter(|a| checks(&a.name, |m| &m.actions)) {
            let of = Some(a.name.as_str());
            // an action is its predicate and its body, which a refinement, a
            // Cover or an invariant checks
            let pred = a.pred.as_ref().map(|l| self.pred(l)).unwrap_or_default();
            let action = match &a.body {
                Some(body) => {
                    let params: Vec<&str> = a.params.iter().map(|p| p.name.as_str()).chain(["self"]).collect();
                    self.folded(format!("{pred} {:?}", stmts(body)), self.body_reads(&a.loc.path, &params, body))
                }
                None => pred,
            };
            out.push(Clause::new("action", None, Some(&a.name), &action));
            out.extend(a.requires.iter().map(|l| Clause::new("requires", of, None, &self.pred(l))));
            out.extend(a.ensures.iter().map(|l| Clause::new("ensures", of, None, &self.pred(l))));
            if let Some(m) = &a.modifies {
                let mut m = m.clone();
                m.sort();
                out.push(Clause::new("modifies", of, None, &m.join(", ")));
            }
            for p in &a.params {
                self.wheres(&p.ty, of, &p.name, out);
            }
            self.wheres(&a.returns, of, "return", out);
        }
        // each operator a clause of its own, read or not
        for op in &spec.operators {
            self.folded(String::new(), vec![Read::Operator(spec, op)]);
        }
        // a refinement is its mapping and what the specification refined checks
        for r in &spec.refinements {
            let mut mapping: Vec<String> = r.mapping.iter().map(|(n, e)| format!("{n} = {:?}", ComparableExpr::from(e))).collect();
            mapping.sort();
            let reads = r.mapping.iter().flat_map(|(_, e)| self.reads(&r.loc.path, &[], e)).collect();
            let mut target = Vec::new();
            if let Some(t) = self.program.spec(&r.target) {
                Py { spec: Some(t), ..self }.spec(t, None, &mut target);
            }
            target.sort();
            out.push(Clause::new("refinement", None, Some(&r.target), &self.folded(format!("{mapping:?} {target:?}"), reads)));
        }
    }

    fn function(self, qualname: &str, out: &mut Vec<Clause>) {
        let Some(f) = self.program.function(qualname) else { return };
        let of = Some(qualname);
        out.extend(f.requires.iter().map(|l| Clause::new("requires", of, None, &self.pred(l))));
        out.extend(f.ensures.iter().map(|l| Clause::new("ensures", of, None, &self.pred(l))));
        for p in &f.params {
            self.wheres(&p.ty, of, &p.name, out);
        }
        self.wheres(&f.returns, of, "return", out);
    }

    fn wheres(self, ty: &Type, of: Option<&str>, name: &str, out: &mut Vec<Clause>) {
        out.extend(ty.wheres().into_iter().map(|l| Clause::new("where", of, Some(name), &self.pred(l))));
    }

    /// A predicate's syntax tree, with what it reads.
    fn pred(self, l: &Lambda) -> String {
        let reads = match &l.body {
            Ok(body) => {
                let mut body = body.clone();
                Numbered(&l.params).visit_expr(&mut body);
                self.reads(&l.loc.path, &[], &body)
            }
            Err(_) => Vec::new(),
        };
        self.folded(lambda(l), reads)
    }

    /// `own`, with the name of everything it reads, transitively: what a
    /// clause that reads nothing does not change. The text of each is found,
    /// a clause of its own. A cycle of calls is read once around.
    fn folded(self, own: String, reads: Vec<Read<'p>>) -> String {
        let mut seen = Vec::new();
        let mut todo = reads;
        while let Some(r) = todo.pop() {
            let key = self.key(&r);
            if seen.contains(&key) {
                continue;
            }
            let (text, more) = self.own(&r);
            self.found.borrow_mut().entry(key.clone()).or_insert(text);
            todo.extend(more);
            seen.push(key);
        }
        seen.sort();
        if seen.is_empty() { own } else { format!("{own} reads {seen:?}") }
    }

    fn key(self, r: &Read) -> String {
        match r {
            Read::Global(path, n) => {
                let module = self.program.modules.iter().find(|m| &m.0 == path).map_or("", |m| m.1.as_str());
                format!("constant {module}.{n}")
            }
            Read::Function(f) => format!("function {}", f.qualname),
            Read::Operator(spec, op) => format!("pure {}.{}", spec.qualname, op.name),
        }
    }

    /// The text of what is read, and what it reads in turn.
    fn own(self, r: &Read<'p>) -> (String, Vec<Read<'p>>) {
        match r {
            Read::Global(path, n) => (format!("{:?}", self.program.global(path, n)), Vec::new()),
            Read::Function(f) => {
                let f: &'p Function = f;
                let at = Py { spec: None, ..self };
                let params: Vec<&str> = f.params.iter().map(|p| p.name.as_str()).collect();
                let mut preds: Vec<&Lambda> = f.requires.iter().chain(&f.ensures).collect();
                preds.extend(f.params.iter().flat_map(|p| p.ty.wheres()).chain(f.returns.wheres()));
                let mut reads = at.body_reads(&f.loc.path, &params, &f.body);
                for l in &preds {
                    if let Ok(body) = &l.body {
                        let mut body = body.clone();
                        Numbered(&l.params).visit_expr(&mut body);
                        reads.extend(at.reads(&l.loc.path, &[], &body));
                    }
                }
                let preds: Vec<String> = preds.into_iter().map(lambda).collect();
                (format!("{params:?} {preds:?} {:?}", stmts(&f.body)), reads)
            }
            Read::Operator(spec, op) => {
                let (spec, op): (&'p Spec, &'p tanny_frontend::Operator) = (spec, op);
                let params: Vec<&str> = op.params.iter().map(|p| p.name.as_str()).chain(["self"]).collect();
                let reads = Py { spec: Some(spec), ..self }.body_reads(&op.loc.path, &params, &op.body);
                (format!("{:?} {:?}", &params[..params.len() - 1], stmts(&op.body)), reads)
            }
        }
    }

    /// What a body reads: neither its parameters nor its locals.
    fn body_reads(self, path: &Path, params: &[&str], body: &[Stmt]) -> Vec<Read<'p>> {
        let mut names = Names::default();
        for s in body {
            names.visit_stmt(s);
        }
        let mut bound: Vec<String> = params.iter().map(|p| p.to_string()).collect();
        bound.extend(tanny_translate::locals(body));
        self.resolved(path, &bound, names)
    }

    /// What an expression of the module at `path` reads.
    fn reads(self, path: &Path, bound: &[String], e: &Expr) -> Vec<Read<'p>> {
        let mut names = Names::default();
        names.visit_expr(e);
        self.resolved(path, bound, names)
    }

    /// Each name resolved as the translation resolves it: a call to a
    /// module's function or one it imports, a module's constant, a state's
    /// `Pure` operator. temporal_typing's own are none of these.
    fn resolved(self, path: &Path, bound: &[String], names: Names) -> Vec<Read<'p>> {
        let free = |n: &String| !bound.contains(n) && !names.bound.contains(n);
        let mut out = Vec::new();
        for n in names.loads.iter().filter(|n| free(n)) {
            if self.program.global(path, n).is_some() {
                out.push(Read::Global(path.to_path_buf(), n.clone()));
            }
        }
        for n in names.calls.iter().filter(|n| free(n) && self.program.lib(path, n).is_none()) {
            if let Some(f) = self.program.function_named(path, n) {
                out.push(Read::Function(f));
            }
        }
        if let Some(spec) = self.spec {
            for n in &names.attrs {
                if let Some(op) = spec.operators.iter().find(|o| &o.name == n) {
                    out.push(Read::Operator(spec, op));
                }
            }
        }
        out
    }
}

/// The names an expression or statement reads, calls, or takes an
/// attribute of, and those it binds.
#[derive(Default)]
struct Names {
    loads: Vec<String>,
    calls: Vec<String>,
    attrs: Vec<String>,
    bound: Vec<String>,
}

impl<'a> Visitor<'a> for Names {
    fn visit_expr(&mut self, e: &'a Expr) {
        match e {
            Expr::Name(n) => self.loads.push(n.id.to_string()),
            Expr::Call(c) => {
                if let Expr::Name(n) = &*c.func {
                    self.calls.push(n.id.to_string());
                }
            }
            Expr::Attribute(a) if matches!(&*a.value, Expr::Name(_)) => self.attrs.push(a.attr.id.to_string()),
            Expr::Lambda(l) => {
                if let Some(ps) = &l.parameters {
                    self.bound.extend(ps.iter().map(|p| p.name().to_string()));
                }
            }
            Expr::Named(n) => {
                if let Expr::Name(t) = &*n.target {
                    self.bound.push(t.id.to_string());
                }
            }
            _ => {}
        }
        visitor::walk_expr(self, e);
    }

    fn visit_comprehension(&mut self, c: &'a ruff_python_ast::Comprehension) {
        let mut targets = Names::default();
        targets.visit_expr(&c.target);
        self.bound.extend(targets.loads);
        visitor::walk_comprehension(self, c);
    }
}

/// A predicate's syntax tree, without places, its parameters numbered:
/// what neither its layout, its comments nor its parameters' names change.
fn lambda(l: &Lambda) -> String {
    match &l.body {
        Ok(body) => {
            let mut body = body.clone();
            Numbered(&l.params).visit_expr(&mut body);
            format!("{:?}", ComparableExpr::from(&body))
        }
        Err(why) => why.clone(),
    }
}

fn stmts(body: &[ruff_python_ast::Stmt]) -> Vec<ComparableStmt<'_>> {
    body.iter().map(ComparableStmt::from).collect()
}

/// Each of the parameters as `#i`, its place among them: a name no Python
/// source has. Every name, bound or read, is renamed, so a lambda inside
/// that binds one stays apart.
struct Numbered<'a>(&'a [String]);

impl Numbered<'_> {
    fn renamed(&self, name: &str) -> Option<ruff_python_ast::name::Name> {
        self.0.iter().position(|p| p == name).map(|i| format!("#{i}").into())
    }
}

impl Transformer for Numbered<'_> {
    fn visit_expr(&self, expr: &mut Expr) {
        if let Expr::Name(n) = expr
            && let Some(id) = self.renamed(&n.id)
        {
            n.id = id;
        }
        walk_expr(self, expr);
    }

    fn visit_parameter(&self, p: &mut Parameter) {
        if let Some(id) = self.renamed(&p.name.id) {
            p.name.id = id;
        }
        walk_parameter(self, p);
    }
}

/// What a model of a Temporal IR document checks, as of a Python one.
pub(crate) fn ir(doc: &tanny_ir::ir::Document, model: &tanny_ir::ir::Model, trusted: &[String]) -> Vec<Clause> {
    let mut out = Vec::new();
    let found = RefCell::new(BTreeMap::new());
    let spec = model.spec.as_ref().and_then(|q| doc.spec(q));
    let at = Ir { doc, spec, found: &found };
    if let Some(spec) = spec {
        at.spec(spec, Some(model), &mut out);
    }
    if let Some(q) = &model.contract {
        Ir { spec: None, ..at }.function(q, &mut out);
    }
    for (kind, p) in [("state_constraint", &model.state_constraint), ("action_constraint", &model.action_constraint)] {
        if let Some(p) = p {
            out.push(Clause::new(kind, None, None, &at.expr(&p.expr)));
        }
    }
    for f in model.by_contract.iter().map(|c| &c.function).chain(trusted) {
        Ir { spec: None, ..at }.function(f, &mut out);
    }
    out.extend(read_clauses(found.into_inner()));
    out.sort();
    out.dedup();
    out
}

/// An IR clause's digest, of its own canonical JSON and of the operators
/// and functions it applies, transitively. `spec` is the specification
/// whose operators it applies.
#[derive(Clone, Copy)]
struct Ir<'d> {
    doc: &'d tanny_ir::ir::Document,
    spec: Option<&'d tanny_ir::ir::Spec>,
    found: &'d RefCell<BTreeMap<String, String>>,
}

impl<'d> Ir<'d> {
    fn spec(self, spec: &'d tanny_ir::ir::Spec, model: Option<&tanny_ir::ir::Model>, out: &mut Vec<Clause>) {
        use tanny_ir::ir::ClauseKind;
        let checks = |name: &String, names: fn(&tanny_ir::ir::Model) -> &Vec<String>| model.is_none_or(|m| names(m).contains(name));
        out.extend(spec.init.iter().map(|p| Clause::new("init", None, None, &self.expr(&p.expr))));
        for c in &spec.clauses {
            let (kind, checked) = match c.kind {
                ClauseKind::Assume => ("assume", true),
                ClauseKind::Invariant => ("invariant", checks(&c.name, |m| &m.invariants)),
                ClauseKind::ActionInvariant => ("action-invariant", checks(&c.name, |m| &m.invariants)),
                ClauseKind::Property => ("property", checks(&c.name, |m| &m.properties)),
                ClauseKind::Fairness => ("fairness", true),
                ClauseKind::Cover => ("cover", true),
            };
            if checked {
                out.push(Clause::new(kind, None, Some(&c.name), &self.expr(&c.pred.expr)));
            }
        }
        for f in spec.constants.iter().chain(&spec.variables) {
            self.wheres(&f.wheres, None, &f.name, out);
        }
        for a in spec.actions.iter().filter(|a| checks(&a.name, |m| &m.actions)) {
            let of = Some(a.name.as_str());
            let pred = a.pred.as_ref().map(|p| self.expr(&p.expr)).unwrap_or_default();
            let action = match &a.body {
                Some(body) => self.folded(format!("{pred} {}", json(body)), self.reads(body)),
                None => pred,
            };
            out.push(Clause::new("action", None, Some(&a.name), &action));
            out.extend(a.requires.iter().map(|p| Clause::new("requires", of, None, &self.expr(&p.expr))));
            out.extend(a.ensures.iter().map(|p| Clause::new("ensures", of, None, &self.expr(&p.expr))));
            let mut frame = a.frame.clone();
            frame.sort();
            out.push(Clause::new("modifies", of, None, &frame.join(", ")));
            for p in &a.params {
                self.wheres(&p.wheres, of, &p.name, out);
            }
            self.wheres(&a.return_wheres, of, "return", out);
        }
        for op in &spec.operators {
            self.folded(String::new(), vec![IrRead::Operator(spec, op)]);
        }
        for r in &spec.refinements {
            let mut mapping: Vec<String> = r.mapping.iter().map(|(n, e)| format!("{n} = {}", json(e))).collect();
            mapping.sort();
            let reads = r.mapping.iter().flat_map(|(_, e)| self.reads(e)).collect();
            let mut target = Vec::new();
            if let Some(t) = self.doc.spec(&r.target) {
                Ir { spec: Some(t), ..self }.spec(t, None, &mut target);
            }
            target.sort();
            out.push(Clause::new("refinement", None, Some(&r.target), &self.folded(format!("{mapping:?} {target:?}"), reads)));
        }
    }

    fn function(self, qualname: &str, out: &mut Vec<Clause>) {
        let Some(f) = self.doc.function(qualname) else { return };
        let of = Some(qualname);
        out.extend(f.requires.iter().map(|p| Clause::new("requires", of, None, &self.expr(&p.expr))));
        out.extend(f.ensures.iter().map(|p| Clause::new("ensures", of, None, &self.expr(&p.expr))));
        for p in &f.params {
            self.wheres(&p.wheres, of, &p.name, out);
        }
        self.wheres(&f.return_wheres, of, "return", out);
    }

    fn wheres(self, ws: &[tanny_ir::ir::Where], of: Option<&str>, name: &str, out: &mut Vec<Clause>) {
        out.extend(
            ws.iter()
                .map(|w| Clause::new("where", of, Some(name), &self.folded(format!("{} {}", w.bind, json(&w.expr)), self.reads(&w.expr)))),
        );
    }

    /// An expression's canonical JSON, with what it applies.
    fn expr(self, e: &tanny_ir::ir::Expr) -> String {
        self.folded(json(e), self.reads(e))
    }

    /// `own`, with the name of each operator and function it applies,
    /// transitively; the text of each is found, a clause of its own. A
    /// cycle is read once around.
    fn folded(self, own: String, reads: Vec<IrRead<'d>>) -> String {
        let mut seen = Vec::new();
        let mut todo = reads;
        while let Some(r) = todo.pop() {
            let key = match &r {
                IrRead::Function(f) => format!("function {}", f.qualname),
                IrRead::Operator(spec, op) => format!("pure {}.{}", spec.qualname, op.name),
            };
            if seen.contains(&key) {
                continue;
            }
            let (text, more) = self.own(&r);
            self.found.borrow_mut().entry(key.clone()).or_insert(text);
            todo.extend(more);
            seen.push(key);
        }
        seen.sort();
        if seen.is_empty() { own } else { format!("{own} reads {seen:?}") }
    }

    fn own(self, r: &IrRead<'d>) -> (String, Vec<IrRead<'d>>) {
        match *r {
            IrRead::Function(f) => {
                let at = Ir { spec: None, ..self };
                let params: Vec<&str> = f.params.iter().map(|p| p.name.as_str()).collect();
                let wheres: Vec<(&str, &tanny_ir::ir::Where)> = f
                    .params
                    .iter()
                    .flat_map(|p| p.wheres.iter().map(|w| (p.name.as_str(), w)))
                    .chain(f.return_wheres.iter().map(|w| ("return", w)))
                    .collect();
                let preds: Vec<&tanny_ir::ir::Expr> =
                    f.requires.iter().chain(&f.ensures).map(|p| &p.expr).chain(wheres.iter().map(|(_, w)| &w.expr)).collect();
                let mut reads: Vec<IrRead<'d>> = preds.iter().flat_map(|e| at.reads(e)).collect();
                if let Some(body) = &f.body {
                    reads.extend(at.reads(body));
                }
                let wheres: Vec<String> = wheres.iter().map(|(n, w)| format!("{n} {} {}", w.bind, json(&w.expr))).collect();
                let preds: Vec<String> = f.requires.iter().chain(&f.ensures).map(|p| json(&p.expr)).collect();
                (format!("{params:?} {wheres:?} {preds:?} {}", f.body.as_ref().map(json).unwrap_or_default()), reads)
            }
            IrRead::Operator(spec, op) => {
                let params: Vec<&str> = op.params.iter().map(|p| p.name.as_str()).collect();
                (format!("{params:?} {}", json(&op.body)), Ir { spec: Some(spec), ..self }.reads(&op.body))
            }
        }
    }

    /// The operators and functions an expression or body applies.
    fn reads(self, ir: &impl Serialize) -> Vec<IrRead<'d>> {
        fn walk(v: &serde_json::Value, out: &mut Vec<(Option<String>, Option<String>)>) {
            match v {
                serde_json::Value::Object(m) => {
                    if m.get("k").and_then(|k| k.as_str()) == Some("apply") {
                        let name = |k: &str| m.get(k).and_then(|x| x.as_str()).map(String::from);
                        out.push((name("operator"), name("function")));
                    }
                    m.values().for_each(|x| walk(x, out));
                }
                serde_json::Value::Array(xs) => xs.iter().for_each(|x| walk(x, out)),
                _ => {}
            }
        }
        let mut applied = Vec::new();
        walk(&serde_json::to_value(ir).expect("IR is JSON"), &mut applied);
        let mut out = Vec::new();
        for (operator, function) in applied {
            if let (Some(n), Some(spec)) = (operator, self.spec)
                && let Some(op) = spec.operators.iter().find(|o| o.name == n)
            {
                out.push(IrRead::Operator(spec, op));
            }
            if let Some(f) = function.and_then(|q| self.doc.function(&q)) {
                out.push(IrRead::Function(f));
            }
        }
        out
    }
}

/// What the clauses read, each a clause of its own: `helper` (a function
/// a clause or a body calls), `global` (a module's constant), `pure` (an
/// operator), each named.
fn read_clauses(found: BTreeMap<String, String>) -> Vec<Clause> {
    found
        .into_iter()
        .filter_map(|(key, text)| {
            let (kind, name) = key.split_once(' ')?;
            let (kind, name) = match kind {
                "function" => ("helper", name),
                "constant" => ("global", name),
                // an operator by its own name, as the specification calls it
                _ => ("pure", name.rsplit_once('.').map_or(name, |(_, n)| n)),
            };
            Some(Clause::new(kind, None, Some(name), &text))
        })
        .collect()
}

/// What an IR clause applies: an operator of its specification, or a function.
#[derive(Clone, Copy)]
enum IrRead<'d> {
    Function(&'d tanny_ir::ir::Function),
    Operator(&'d tanny_ir::ir::Spec, &'d tanny_ir::ir::Operator),
}

/// IR as canonical JSON: keys sorted, no space, and no place (`at`) in it.
fn json(ir: &impl Serialize) -> String {
    fn placeless(v: &mut serde_json::Value) {
        match v {
            serde_json::Value::Object(m) => {
                m.remove("at");
                m.values_mut().for_each(placeless);
            }
            serde_json::Value::Array(xs) => xs.iter_mut().for_each(placeless),
            _ => {}
        }
    }
    let mut v = serde_json::to_value(ir).expect("IR is JSON");
    placeless(&mut v);
    v.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn digest(source: &str) -> String {
        let module = ruff_python_parser::parse_module(source).unwrap();
        let ruff_python_ast::Stmt::Expr(e) = &module.syntax().body[0] else { panic!() };
        let Expr::Lambda(l) = &*e.value else { panic!() };
        let params = l.parameters.as_ref().map(|p| p.iter().map(|x| x.name().to_string()).collect()).unwrap_or_default();
        let l = Lambda {
            params,
            body: Ok((*l.body).clone()),
            loc: tanny_frontend::Loc { path: Default::default(), line: 1, column: 1 },
            description: None,
        };
        Clause::new("invariant", None, None, &lambda(&l)).digest
    }

    #[test]
    fn a_digest_is_of_the_syntax_tree() {
        let d = digest("lambda s: s.n <= 9");
        assert_eq!(d, digest("lambda s: (\n    s.n   <= 9  # small\n)"));
        assert_eq!(d, digest("lambda state: state.n <= 9"));
        assert_ne!(d, digest("lambda s: s.n <= 10"));
        assert_ne!(d, digest("lambda s: s.m <= 9"));
        // a lambda inside binds its own: one returns its argument, one a
        assert_ne!(digest("lambda s: (lambda s: s)"), digest("lambda a: (lambda s: a)"));
        // the same in every build: a new canonical form names every clause changed
        assert_eq!(d, "7cd3bb64296143fc349082ef744221651072f1f66f7a0b30bbcd1f2a3fec124b");
    }
}
