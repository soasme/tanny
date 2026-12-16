//! Where the source declares what a FAIL names, as `path:line`: each
//! action a trace takes, each clause that may fail, and each function or
//! `Pure` operator an `assert` may fail in.

use tanny_frontend::{ClauseKind, Loc, Model, Program, Unit};
use tanny_ir::ir::{ClauseKind as IrKind, Document};

use crate::check::relative;

/// Each place by its key: `action a`, `function f` (a function or a `Pure`
/// operator), or a FAIL's kind and name, as `invariant inv`, `refinement
/// step of Spec`, or `conformance a ensures 0` (the action's first `Ensures`).
#[derive(Clone, Default)]
pub(crate) struct Places(Vec<(String, String)>);

impl Places {
    fn add(&mut self, key: String, place: String) {
        self.0.push((key, place));
    }

    /// The place of `key`; none where two places have it.
    pub fn get(&self, key: &str) -> Option<String> {
        let mut found = self.0.iter().filter(|(k, _)| k == key).map(|(_, p)| p);
        let first = found.next()?;
        found.all(|p| p == first).then(|| first.clone())
    }
}

/// The kind of a FAIL a clause of this kind gives.
fn fails_as(kind: ClauseKind) -> Option<&'static str> {
    match kind {
        ClauseKind::Assume => Some("assumption"),
        ClauseKind::Invariant => Some("invariant"),
        ClauseKind::ActionInvariant => Some("action-invariant"),
        ClauseKind::Property => Some("property"),
        ClauseKind::Cover => Some("cover"),
        ClauseKind::Init | ClauseKind::Fairness => None,
    }
}

fn ir_fails_as(kind: IrKind) -> Option<&'static str> {
    match kind {
        IrKind::Assume => Some("assumption"),
        IrKind::Invariant => Some("invariant"),
        IrKind::ActionInvariant => Some("action-invariant"),
        IrKind::Property => Some("property"),
        IrKind::Cover => Some("cover"),
        IrKind::Fairness => None,
    }
}

/// The places of a Python model.
pub(crate) fn python(program: &Program, model: &Model) -> Places {
    let at = |l: &Loc| format!("{}:{}", relative(&l.path), l.line);
    let mut out = Places::default();
    for f in &program.functions {
        out.add(format!("function {}", f.name), at(&f.loc));
    }
    let Some(spec) = model.unit.as_ref().and_then(|u| if let Unit::Spec(q) = u { program.spec(q) } else { None }) else {
        return out;
    };
    let refined: Vec<_> = spec.refinements.iter().filter_map(|r| Some((r, program.spec(&r.target)?))).collect();
    for op in spec.operators.iter().chain(refined.iter().flat_map(|(_, abs)| &abs.operators)) {
        out.add(format!("function {}", op.name), at(&op.loc));
    }
    for c in &spec.clauses {
        if let Some(kind) = fails_as(c.kind) {
            out.add(format!("{kind} {}", c.name), at(&c.pred.loc));
        }
    }
    for (kind, fields) in [("assumption", &spec.constants), ("invariant", &spec.variables)] {
        for f in fields.iter().filter(|f| !f.ty.wheres().is_empty()) {
            out.add(format!("{kind} {}", f.name), at(&f.loc));
        }
    }
    for a in &spec.actions {
        out.add(format!("action {}", a.name), at(&a.loc));
        if let Some(p) = &a.pred {
            out.add(format!("conformance {} predicate", a.name), at(&p.loc));
        }
        for (i, e) in a.ensures.iter().enumerate() {
            out.add(format!("conformance {} ensures {i}", a.name), at(&e.loc));
        }
        for (i, w) in a.returns.wheres().iter().enumerate() {
            out.add(format!("conformance {} result {i}", a.name), at(&w.loc));
        }
    }
    for (r, abs) in refined {
        for part in ["init", "step"] {
            out.add(format!("refinement {part} of {}", abs.name), at(&r.loc));
        }
        for c in abs
            .clauses
            .iter()
            .filter(|c| matches!(c.kind, ClauseKind::Invariant | ClauseKind::ActionInvariant | ClauseKind::Property | ClauseKind::Fairness))
        {
            out.add(format!("refinement {} of {}", c.name, abs.name), at(&c.pred.loc));
        }
    }
    out
}

/// The places of a model of a Temporal IR document.
pub(crate) fn ir(doc: &Document, model: &tanny_ir::ir::Model) -> Places {
    let at = |a| doc.place(a);
    let mut out = Places::default();
    for f in &doc.functions {
        out.add(format!("function {}", f.name), at(&f.at));
    }
    let Some(spec) = model.spec.as_ref().and_then(|q| doc.spec(q)) else { return out };
    let refined: Vec<_> = spec.refinements.iter().filter_map(|r| Some((r, doc.spec(&r.target)?))).collect();
    for op in spec.operators.iter().chain(refined.iter().flat_map(|(_, abs)| &abs.operators)) {
        out.add(format!("function {}", op.name), at(&op.at));
    }
    for c in &spec.clauses {
        if let Some(kind) = ir_fails_as(c.kind) {
            out.add(format!("{kind} {}", c.name), at(&c.pred.at));
        }
    }
    for (kind, fields) in [("assumption", &spec.constants), ("invariant", &spec.variables)] {
        for f in fields.iter().filter(|f| !f.wheres.is_empty()) {
            out.add(format!("{kind} {}", f.name), at(&f.at));
        }
    }
    for a in &spec.actions {
        out.add(format!("action {}", a.name), at(&a.at));
        if let Some(p) = &a.pred {
            out.add(format!("conformance {} predicate", a.name), at(&p.at));
        }
        for (i, e) in a.ensures.iter().enumerate() {
            out.add(format!("conformance {} ensures {i}", a.name), at(&e.at));
        }
        for (i, w) in a.return_wheres.iter().enumerate() {
            out.add(format!("conformance {} result {i}", a.name), at(&w.at));
        }
    }
    for (r, abs) in refined {
        for part in ["init", "step"] {
            out.add(format!("refinement {part} of {}", abs.name), at(&r.at));
        }
        for c in abs.clauses.iter().filter(|c| !matches!(c.kind, IrKind::Assume | IrKind::Cover)) {
            out.add(format!("refinement {} of {}", c.name, abs.name), at(&c.pred.at));
        }
    }
    out
}
