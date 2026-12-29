//! A module without Temporal Typing as a specification (docs/plain.md): its
//! module variables are the state, its functions that use them the actions.

use std::collections::BTreeSet;

use ruff_python_ast::visitor::transformer::{Transformer, walk_expr as transform_expr, walk_stmt as transform_stmt};
use ruff_python_ast::visitor::{Visitor, walk_comprehension, walk_expr, walk_stmt};
use ruff_python_ast::{self as ast, Expr, Stmt};
use ruff_text_size::{Ranged, TextRange};

use super::{MUTATORS, Reader, docstring_dropped, is_main, type_domain};
use crate::ir::*;

/// What a function does with names, not counting what it defines inside.
#[derive(Default)]
struct Uses {
    /// Every name read or written.
    named: BTreeSet<String>,
    /// Names `global` declares.
    global: BTreeSet<String>,
    /// Names bound by assignment or a loop.
    assigned: BTreeSet<String>,
    /// Names changed in place, as `x` of `x[k] = v` and `x.add(v)`.
    changed: BTreeSet<String>,
    /// Names bound by a comprehension or a lambda.
    inner: BTreeSet<String>,
}

impl Uses {
    fn of(d: &ast::StmtFunctionDef) -> Uses {
        let mut uses = Uses::default();
        uses.visit_body(&d.body);
        uses
    }

    fn root(&mut self, e: &Expr) {
        match e {
            Expr::Attribute(a) => self.root(&a.value),
            Expr::Subscript(s) => self.root(&s.value),
            Expr::Name(n) => {
                self.changed.insert(n.id.to_string());
            }
            _ => {}
        }
    }

    fn target(&mut self, e: &Expr) {
        match e {
            Expr::Tuple(t) => t.elts.iter().for_each(|e| self.target(e)),
            Expr::List(l) => l.elts.iter().for_each(|e| self.target(e)),
            Expr::Starred(s) => self.target(&s.value),
            Expr::Name(n) => {
                self.assigned.insert(n.id.to_string());
            }
            e => self.root(e),
        }
    }
}

impl<'a> Visitor<'a> for Uses {
    fn visit_stmt(&mut self, s: &'a Stmt) {
        match s {
            Stmt::Global(g) => self.global.extend(g.names.iter().map(|n| n.id.to_string())),
            Stmt::Assign(a) => a.targets.iter().for_each(|t| self.target(t)),
            Stmt::AugAssign(a) => self.target(&a.target),
            Stmt::AnnAssign(a) => self.target(&a.target),
            Stmt::Delete(d) => d.targets.iter().for_each(|t| self.target(t)),
            Stmt::For(f) => self.target(&f.target),
            _ => {}
        }
        walk_stmt(self, s);
    }

    fn visit_expr(&mut self, e: &'a Expr) {
        match e {
            Expr::Name(n) => {
                self.named.insert(n.id.to_string());
            }
            Expr::Call(c) => {
                if let Expr::Attribute(a) = &*c.func
                    && MUTATORS.contains(&a.attr.id.as_str())
                {
                    self.root(&a.value);
                }
            }
            Expr::Named(n) => self.target(&n.target),
            Expr::Lambda(l) => self.inner.extend(l.parameters.iter().flat_map(|p| p.iter()).map(|p| p.name().to_string())),
            _ => {}
        }
        walk_expr(self, e);
    }

    fn visit_comprehension(&mut self, c: &'a ast::Comprehension) {
        let mut bound = Uses::default();
        bound.target(&c.target);
        self.inner.extend(bound.assigned);
        walk_comprehension(self, c);
    }
}

/// An action's body as a method's: the state's names as `self.name`, each
/// keeping its place, `global` gone, and `raise` as the failure it is.
struct AsMethod<'a> {
    state: &'a BTreeSet<String>,
}

impl Transformer for AsMethod<'_> {
    fn visit_stmt(&self, s: &mut Stmt) {
        match s {
            Stmt::Global(g) => *s = Stmt::Pass(ast::StmtPass { range: g.range, node_index: Default::default() }),
            Stmt::Raise(r) => {
                let no = Expr::BooleanLiteral(ast::ExprBooleanLiteral { value: false, range: r.range, node_index: Default::default() });
                *s = Stmt::Assert(ast::StmtAssert { test: Box::new(no), msg: None, range: r.range, node_index: Default::default() });
            }
            _ => transform_stmt(self, s),
        }
    }

    fn visit_expr(&self, e: &mut Expr) {
        if let Expr::Name(n) = e
            && self.state.contains(n.id.as_str())
        {
            let range: TextRange = n.range;
            let this = ast::ExprName { id: "self".into(), ctx: ast::ExprContext::Load, range, node_index: Default::default() };
            *e = Expr::Attribute(ast::ExprAttribute {
                value: Box::new(Expr::Name(this)),
                attr: ast::Identifier::new(n.id.clone(), range),
                ctx: n.ctx,
                range,
                node_index: Default::default(),
            });
            return;
        }
        transform_expr(self, e);
    }
}

/// Whether an expression makes a value nothing else holds.
fn fresh(e: &Expr) -> bool {
    match e {
        Expr::NumberLiteral(_) | Expr::BooleanLiteral(_) | Expr::NoneLiteral(_) | Expr::StringLiteral(_) => true,
        Expr::UnaryOp(u) => fresh(&u.operand),
        Expr::Tuple(t) => t.elts.iter().all(fresh),
        Expr::List(l) => l.elts.iter().all(fresh),
        Expr::Set(s) => s.elts.iter().all(fresh),
        Expr::Dict(d) => d.items.iter().all(|i| i.key.as_ref().is_some_and(fresh) && fresh(&i.value)),
        Expr::Call(c) => {
            c.arguments.is_empty() && matches!(&*c.func, Expr::Name(n) if matches!(n.id.as_str(), "set" | "list" | "dict" | "frozenset"))
        }
        _ => false,
    }
}

/// The type a value shows, where it shows one: not of `None` or an empty
/// collection.
fn type_of(v: &Value) -> Option<Type> {
    let one = |xs: &mut dyn Iterator<Item = &Value>| {
        let mut types = xs.map(type_of);
        let first = types.next()??;
        types.all(|t| t.as_ref() == Some(&first)).then_some(first)
    };
    Some(match v {
        Value::Bool(_) => Type::Bool,
        Value::Int(_) => Type::Int,
        Value::Str(_) => Type::Str,
        Value::Tuple(xs) => Type::Seq { elem: Box::new(one(&mut xs.iter())?), list: false },
        Value::List(xs) => Type::Seq { elem: Box::new(one(&mut xs.iter())?), list: true },
        Value::Set(xs) => Type::Set { elem: Box::new(one(&mut xs.iter())?), frozen: false },
        Value::Dict(kvs) => Type::Dict(Box::new(one(&mut kvs.iter().map(|kv| &kv.0))?), Box::new(one(&mut kvs.iter().map(|kv| &kv.1))?)),
        Value::None | Value::Model { .. } => return None,
    })
}

impl Reader {
    /// The specification and model a file without Temporal Typing is.
    pub(super) fn plain(&mut self, file: usize) {
        let module = self.files[file].module.clone();
        let name = module.rsplit('.').next().unwrap_or(&module).to_string();
        let unit = Some(module.clone());
        let body = self.files[file].body.clone();
        let loc = self.loc(file, Default::default());
        let mut refusals: Vec<(TextRange, &str, String)> = Vec::new();

        // the names the module binds, each with its annotation and value
        let mut bound: Vec<(String, Option<&Expr>, Option<&Expr>, TextRange)> = Vec::new();
        let mut defs: Vec<&ast::StmtFunctionDef> = Vec::new();
        for s in docstring_dropped(&body) {
            match s {
                Stmt::Assign(a) => match &a.targets[..] {
                    [Expr::Name(n)] => bound.push((n.id.to_string(), None, Some(&*a.value), a.range)),
                    _ => refusals.push((a.range, "unsupported", "bind one name a statement".into())),
                },
                Stmt::AnnAssign(a) => {
                    if let (Expr::Name(n), Some(v)) = (&*a.target, a.value.as_deref()) {
                        bound.push((n.id.to_string(), Some(&*a.annotation), Some(v), a.range));
                    }
                }
                Stmt::AugAssign(a) => refusals.push((a.range, "unsupported", "a name is bound once".into())),
                Stmt::FunctionDef(d) => defs.push(d),
                Stmt::Import(_) | Stmt::ImportFrom(_) | Stmt::ClassDef(_) | Stmt::Pass(_) => {}
                Stmt::If(i) if is_main(&i.test) => {}
                Stmt::Expr(e) if matches!(&*e.value, Expr::StringLiteral(_)) => {}
                // every other statement is refused as what runs at import
                _ => {}
            }
        }
        let names: BTreeSet<String> = bound.iter().map(|b| b.0.clone()).collect();

        // what each function writes of the module's names
        let uses: Vec<(&ast::StmtFunctionDef, Uses)> = defs.iter().map(|d| (*d, Uses::of(d))).collect();
        let local = |d: &ast::StmtFunctionDef, u: &Uses, n: &str| {
            d.parameters.iter().any(|p| p.name().as_str() == n) || (u.assigned.contains(n) && !u.global.contains(n))
        };
        let mut state = BTreeSet::new();
        for (d, u) in &uses {
            for n in u.assigned.iter().chain(&u.changed) {
                if local(d, u, n) {
                    continue;
                }
                if names.contains(n) {
                    state.insert(n.clone());
                } else {
                    let message = format!("{} changes {n}, which this module does not bind to a value", d.name.id);
                    refusals.push((d.name.range, "unsupported", message));
                }
            }
        }

        let mut spec = Spec {
            name: name.clone(),
            qualname: module.clone(),
            constants: Vec::new(),
            variables: Vec::new(),
            unread: Vec::new(),
            bodied: Vec::new(),
            clauses: Vec::new(),
            actions: Vec::new(),
            operators: Vec::new(),
            refinements: Vec::new(),
            bases: Vec::new(),
            loc: loc.clone(),
        };
        for var in &state {
            let of: Vec<_> = bound.iter().filter(|b| &b.0 == var).collect();
            let (_, annotation, value, range) = of[0];
            let value = value.expect("bound to a value");
            if of.len() > 1 {
                refusals.push((of[1].3, "unsupported", format!("{var} is bound again: a state variable is bound once")));
            }
            if !fresh(value) {
                let message = format!("{var} is state: its initial value is written out, as 0, [] or set()");
                refusals.push((value.range(), "unsupported", message));
                continue;
            }
            let computed = self.value(file, value);
            let ty = match annotation {
                Some(a) => self.ty(file, a),
                None => computed.as_ref().ok().and_then(type_of).ok_or_else(|| "say its type, as x: int | None = None".into()),
            };
            match (ty, computed) {
                (Ok(ty), Ok(v)) => {
                    let loc = self.loc(file, range.start());
                    let default = Some(value.clone());
                    spec.variables.push(Field { name: var.clone(), role: Role::State, ty, default, value: Some(v), loc });
                }
                (Err(m), _) | (_, Err(m)) => refusals.push((*range, "unsupported", format!("{var}: {m}"))),
            }
        }

        // an action uses the state; a helper does not
        let mut actions: BTreeSet<String> = BTreeSet::new();
        for (d, u) in &uses {
            let used: Vec<&String> = state.iter().filter(|n| u.named.contains(*n) && !local(d, u, n)).collect();
            if used.is_empty() {
                continue;
            }
            if d.name.id.starts_with('_') {
                let message = format!("{} is a helper that uses {}: only an action may", d.name.id, used[0]);
                refusals.push((d.name.range, "unsupported", message));
            } else {
                actions.insert(d.name.id.to_string());
            }
        }
        let mut domains = Vec::new();
        for (d, u) in &uses {
            let action = d.name.id.to_string();
            if let Some(called) = actions.iter().find(|a| u.named.contains(*a)) {
                let message = format!("{action} calls {called}, an action: move what they share to a helper");
                refusals.push((d.name.range, "unsupported", message));
            }
            if !actions.contains(&action) {
                continue;
            }
            if let Some(n) = state.iter().find(|n| u.inner.contains(*n)) {
                refusals.push((d.name.range, "unsupported", format!("{action} binds {n}, a state variable's name, inside it")));
            }
            let ps = &d.parameters;
            if d.is_async || !d.decorator_list.is_empty() || ps.vararg.is_some() || ps.kwarg.is_some() {
                let message = format!("{action} is an action: a plain def, with no decorator, *args or **kwargs");
                refusals.push((d.name.range, "unsupported", message));
                continue;
            }
            let mut params = Vec::new();
            for p in ps.iter_non_variadic_params() {
                let param = p.parameter.name.id.to_string();
                let at = p.parameter.range;
                if p.default.is_some() {
                    refusals.push((at, "unsupported", format!("{action}: an action's parameter has no default")));
                }
                let Some(ann) = p.parameter.annotation.as_deref() else {
                    let message = format!("{action}.{param} has no type hint: say its values, as {param}: Literal[1, 2]");
                    refusals.push((at, "missing-domain", message));
                    continue;
                };
                let ty = match self.ty(file, ann) {
                    Ok(ty) => ty,
                    Err(m) => {
                        refusals.push((at, "unsupported", format!("{action}.{param}: {m}")));
                        continue;
                    }
                };
                match type_domain(&ty, &[], &mut Vec::new()) {
                    Ok(values) if !values.is_empty() => domains.push((format!("{name}.{action}.{param}"), values)),
                    _ => {
                        let message = format!("{action}.{param}: only bool, Literal and unions of them with None give the values");
                        refusals.push((at, "missing-domain", message));
                    }
                }
                let written = self.files[file].source[ann.range()].to_string();
                params.push(Param { name: param, ty, written });
            }
            let returns = match d.returns.as_deref() {
                Some(r) => self.ty(file, r).unwrap_or(Type::Var("_".into())),
                None => Type::Var("_".into()),
            };
            let locals: BTreeSet<String> = state.iter().filter(|n| !local(d, u, n)).cloned().collect();
            let mut body = d.body.to_vec();
            AsMethod { state: &locals }.visit_body(&mut body);
            let writes: Vec<String> =
                locals.iter().filter(|n| u.assigned.contains(*n) || u.changed.contains(*n)).cloned().collect();
            spec.actions.push(Action {
                name: action,
                params,
                requires: Vec::new(),
                pred: None,
                ensures: Vec::new(),
                modifies: None,
                body: Some(body),
                returns,
                frame: writes.clone(),
                writes,
                loc: self.loc(file, d.name.range.start()),
            });
        }
        if spec.actions.is_empty() && refusals.is_empty() {
            refusals.push((Default::default(), "no-actions", format!("{name} has no function that uses a variable it changes")));
        }
        // a function read as one called: what it lacks as such, an action need not have
        self.program.diagnostics.retain(|d| !d.unit.as_ref().is_some_and(|u| actions.iter().any(|a| u == &format!("{module}.{a}"))));
        for (range, code, message) in refusals {
            let at = self.loc(file, range.start());
            self.diag(code, at, message, unit.clone());
        }
        self.program.models.push(Model {
            name: name.clone(),
            loc: loc.clone(),
            unit: Some(Unit::Spec(module.clone())),
            actions: spec.actions.iter().map(|a| a.name.clone()).collect(),
            invariants: Vec::new(),
            properties: Vec::new(),
            constants: Vec::new(),
            symmetry: Vec::new(),
            domains,
            types: Vec::new(),
            state_constraint: None,
            action_constraint: None,
            check_deadlock: false,
            by_contract: Vec::new(),
        });
        self.program.specs.push(spec);
    }
}
