//! What `check --plain --inferred` shows of a module Tanny read without
//! Temporal Typing: its state with initial values, and each action's
//! values, guards and updates, with the lines they are on.

use std::fmt::Write;

use ruff_python_ast::{Expr, Stmt};
use ruff_text_size::{Ranged, TextRange};
use tanny_frontend::{Model, Program, Unit, Value};

use crate::check::relative;

pub(crate) fn show(program: &Program, model: &Model) -> String {
    let Some(Unit::Spec(qualname)) = &model.unit else { return String::new() };
    let Some(spec) = program.spec(qualname) else { return String::new() };
    if !program.errors_of(model).is_empty() {
        return String::new();
    }
    let source = std::fs::read_to_string(&model.loc.path).unwrap_or_default();
    let text = |range: TextRange| source[range].split_whitespace().collect::<Vec<_>>().join(" ");
    let line = |offset: usize| source[..offset].matches('\n').count() + 1;
    let mut out = format!("{}::{} infers\n", relative(&model.loc.path), model.name);
    for (path, name, value) in &program.globals {
        if let (true, Ok(value), false) = (*path == model.loc.path, value, spec.variables.iter().any(|f| f.name == *name)) {
            let _ = writeln!(out, "  constant {name} = {value}");
        }
    }
    for f in &spec.variables {
        let init = f.default.as_ref().map_or_else(|| "?".into(), |d| text(d.range()));
        let _ = writeln!(out, "  state {} = {init}", f.name);
    }
    for a in &spec.actions {
        let params: Vec<String> =
            a.params.iter().map(|p| if p.written.is_empty() { p.name.clone() } else { format!("{}: {}", p.name, p.written) }).collect();
        let _ = writeln!(out, "  action {}({}) at line {}", a.name, params.join(", "), a.loc.line);
        for p in &a.params {
            let key = format!("{}.{}.{}", spec.name, a.name, p.name);
            let Some((_, values)) = model.domains.iter().find(|(k, _)| *k == key) else { continue };
            let values = values.iter().map(Value::to_string).collect::<Vec<_>>().join(", ");
            let from = match model.guarded.iter().find(|(k, _)| *k == key) {
                Some((_, at)) => format!("the guard at line {}", at.line),
                None => format!("the hint {}", p.written),
            };
            let _ = writeln!(out, "    {} in {{{values}}}, from {from}", p.name);
        }
        let body = a.body.as_deref().unwrap_or_default();
        for s in body {
            if let Stmt::If(i) = s
                && i.elif_else_clauses.is_empty()
                && matches!(&i.body[..], [Stmt::Return(r)] if r.value.is_none())
            {
                let _ = writeln!(out, "    guard line {}: return if {}", line(s.start().into()), text(i.test.range()));
            }
        }
        let mut updates = Vec::new();
        updating(body, &a.writes, &mut updates);
        for s in updates {
            let _ = writeln!(out, "    update line {}: {}", line(s.start().into()), text(s));
        }
    }
    // the calls taken as a choice of their result: what they stand for
    for f in program.functions.iter().filter(|f| f.opaque) {
        let Some((_, values)) = model.domains.iter().find(|(k, _)| *k == format!("{}.return", f.name)) else { continue };
        let values = values.iter().map(Value::to_string).collect::<Vec<_>>().join(", ");
        let from = if f.loc.line == 0 { "what tanny knows of it".into() } else { format!("the stub at line {}", f.loc.line) };
        let _ = writeln!(
            out,
            "  call {} gives one of {{{values}}}, from {from}, trusted not to raise",
            f.stands_for.as_deref().unwrap_or(&f.name)
        );
    }
    out
}

/// The statements of `body`, nested ones too, that change one of `writes`.
fn updating(body: &[Stmt], writes: &[String], found: &mut Vec<TextRange>) {
    let writes_it = |e: &Expr| root(e).is_some_and(|v| writes.iter().any(|w| w == v));
    for s in body {
        let changes = match s {
            Stmt::If(i) => {
                updating(&i.body, writes, found);
                i.elif_else_clauses.iter().for_each(|c| updating(&c.body, writes, found));
                false
            }
            Stmt::For(f) => {
                updating(&f.body, writes, found);
                false
            }
            Stmt::While(w) => {
                updating(&w.body, writes, found);
                false
            }
            Stmt::Assign(a) => a.targets.iter().any(writes_it),
            Stmt::AugAssign(a) => writes_it(&a.target),
            Stmt::AnnAssign(a) => writes_it(&a.target),
            Stmt::Delete(d) => d.targets.iter().any(writes_it),
            Stmt::Expr(e) => matches!(&*e.value, Expr::Call(c) if matches!(&*c.func, Expr::Attribute(a) if writes_it(&a.value))),
            _ => false,
        };
        if changes {
            found.push(s.range());
        }
    }
}

/// The state variable that a target or a receiver is of: `self.held` of `self.held[k]`.
fn root(e: &Expr) -> Option<&str> {
    match e {
        Expr::Attribute(a) if matches!(&*a.value, Expr::Name(n) if n.id.as_str() == "self") => Some(a.attr.as_str()),
        Expr::Attribute(a) => root(&a.value),
        Expr::Subscript(s) => root(&s.value),
        _ => None,
    }
}
