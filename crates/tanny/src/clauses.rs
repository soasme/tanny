//! What a model checks, clause by clause: each with a digest of its source,
//! normalized, so that `tanny diff` sees a clause dropped, edited or added,
//! and not one only reformatted.

use ruff_python_ast::comparable::{ComparableExpr, ComparableStmt};
use ruff_python_ast::visitor::transformer::{Transformer, walk_expr, walk_parameter};
use ruff_python_ast::{Expr, Parameter};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tanny_frontend::{ClauseKind, Lambda, Model, Program, Spec, Type, Unit};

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
    match &model.unit {
        Some(Unit::Spec(q)) => {
            if let Some(spec) = program.spec(q) {
                python_spec(program, spec, Some(model), &mut out);
            }
        }
        Some(Unit::Contract(q)) => python_function(program, q, &mut out),
        None => {}
    }
    for (kind, l) in [("state_constraint", &model.state_constraint), ("action_constraint", &model.action_constraint)] {
        if let Some(l) = l {
            out.push(Clause::new(kind, None, None, &lambda(l)));
        }
    }
    for f in model.by_contract.iter().chain(trusted) {
        python_function(program, f, &mut out);
    }
    out.sort();
    out.dedup();
    out
}

/// A specification's clauses: of a model, those it checks; of one refined, all.
fn python_spec(program: &Program, spec: &Spec, model: Option<&Model>, out: &mut Vec<Clause>) {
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
            out.push(Clause::new(kind, None, Some(&c.name), &lambda(&c.pred)));
        }
    }
    for f in spec.constants.iter().chain(&spec.variables) {
        wheres(&f.ty, None, &f.name, out);
    }
    for a in spec.actions.iter().filter(|a| checks(&a.name, |m| &m.actions)) {
        let of = Some(a.name.as_str());
        out.push(Clause::new("action", None, Some(&a.name), &a.pred.as_ref().map(lambda).unwrap_or_default()));
        out.extend(a.requires.iter().map(|l| Clause::new("requires", of, None, &lambda(l))));
        out.extend(a.ensures.iter().map(|l| Clause::new("ensures", of, None, &lambda(l))));
        if let Some(m) = &a.modifies {
            let mut m = m.clone();
            m.sort();
            out.push(Clause::new("modifies", of, None, &m.join(", ")));
        }
        for p in &a.params {
            wheres(&p.ty, of, &p.name, out);
        }
        wheres(&a.returns, of, "return", out);
    }
    for op in &spec.operators {
        let params: Vec<&str> = op.params.iter().map(|p| p.name.as_str()).collect();
        out.push(Clause::new("pure", None, Some(&op.name), &format!("{params:?} {:?}", stmts(&op.body))));
    }
    // a refinement is its mapping and what the specification refined checks
    for r in &spec.refinements {
        let mut mapping: Vec<String> = r.mapping.iter().map(|(n, e)| format!("{n} = {:?}", ComparableExpr::from(e))).collect();
        mapping.sort();
        let mut target = Vec::new();
        if let Some(t) = program.spec(&r.target) {
            python_spec(program, t, None, &mut target);
        }
        target.sort();
        out.push(Clause::new("refinement", None, Some(&r.target), &format!("{mapping:?} {target:?}")));
    }
}

fn python_function(program: &Program, qualname: &str, out: &mut Vec<Clause>) {
    let Some(f) = program.function(qualname) else { return };
    let of = Some(qualname);
    out.extend(f.requires.iter().map(|l| Clause::new("requires", of, None, &lambda(l))));
    out.extend(f.ensures.iter().map(|l| Clause::new("ensures", of, None, &lambda(l))));
    for p in &f.params {
        wheres(&p.ty, of, &p.name, out);
    }
    wheres(&f.returns, of, "return", out);
}

fn wheres(ty: &Type, of: Option<&str>, name: &str, out: &mut Vec<Clause>) {
    out.extend(ty.wheres().into_iter().map(|l| Clause::new("where", of, Some(name), &lambda(l))));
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
    if let Some(spec) = model.spec.as_ref().and_then(|q| doc.spec(q)) {
        ir_spec(doc, spec, Some(model), &mut out);
    }
    if let Some(q) = &model.contract {
        ir_function(doc, q, &mut out);
    }
    for (kind, p) in [("state_constraint", &model.state_constraint), ("action_constraint", &model.action_constraint)] {
        if let Some(p) = p {
            out.push(Clause::new(kind, None, None, &json(&p.expr)));
        }
    }
    for f in model.by_contract.iter().map(|c| &c.function).chain(trusted) {
        ir_function(doc, f, &mut out);
    }
    out.sort();
    out.dedup();
    out
}

fn ir_spec(doc: &tanny_ir::ir::Document, spec: &tanny_ir::ir::Spec, model: Option<&tanny_ir::ir::Model>, out: &mut Vec<Clause>) {
    use tanny_ir::ir::ClauseKind;
    let checks = |name: &String, names: fn(&tanny_ir::ir::Model) -> &Vec<String>| model.is_none_or(|m| names(m).contains(name));
    out.extend(spec.init.iter().map(|p| Clause::new("init", None, None, &json(&p.expr))));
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
            out.push(Clause::new(kind, None, Some(&c.name), &json(&c.pred.expr)));
        }
    }
    for f in spec.constants.iter().chain(&spec.variables) {
        ir_wheres(&f.wheres, None, &f.name, out);
    }
    for a in spec.actions.iter().filter(|a| checks(&a.name, |m| &m.actions)) {
        let of = Some(a.name.as_str());
        out.push(Clause::new("action", None, Some(&a.name), &a.pred.as_ref().map(|p| json(&p.expr)).unwrap_or_default()));
        out.extend(a.requires.iter().map(|p| Clause::new("requires", of, None, &json(&p.expr))));
        out.extend(a.ensures.iter().map(|p| Clause::new("ensures", of, None, &json(&p.expr))));
        let mut frame = a.frame.clone();
        frame.sort();
        out.push(Clause::new("modifies", of, None, &frame.join(", ")));
        for p in &a.params {
            ir_wheres(&p.wheres, of, &p.name, out);
        }
        ir_wheres(&a.return_wheres, of, "return", out);
    }
    for op in &spec.operators {
        let params: Vec<&str> = op.params.iter().map(|p| p.name.as_str()).collect();
        out.push(Clause::new("pure", None, Some(&op.name), &format!("{params:?} {}", json(&op.body))));
    }
    for r in &spec.refinements {
        let mut mapping: Vec<String> = r.mapping.iter().map(|(n, e)| format!("{n} = {}", json(e))).collect();
        mapping.sort();
        let mut target = Vec::new();
        if let Some(t) = doc.spec(&r.target) {
            ir_spec(doc, t, None, &mut target);
        }
        target.sort();
        out.push(Clause::new("refinement", None, Some(&r.target), &format!("{mapping:?} {target:?}")));
    }
}

fn ir_function(doc: &tanny_ir::ir::Document, qualname: &str, out: &mut Vec<Clause>) {
    let Some(f) = doc.function(qualname) else { return };
    let of = Some(qualname);
    out.extend(f.requires.iter().map(|p| Clause::new("requires", of, None, &json(&p.expr))));
    out.extend(f.ensures.iter().map(|p| Clause::new("ensures", of, None, &json(&p.expr))));
    for p in &f.params {
        ir_wheres(&p.wheres, of, &p.name, out);
    }
    ir_wheres(&f.return_wheres, of, "return", out);
}

fn ir_wheres(ws: &[tanny_ir::ir::Where], of: Option<&str>, name: &str, out: &mut Vec<Clause>) {
    out.extend(ws.iter().map(|w| Clause::new("where", of, Some(name), &format!("{} {}", w.bind, json(&w.expr)))));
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
