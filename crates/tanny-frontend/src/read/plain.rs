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
    /// What it does that no reading of the module's names covers.
    hidden: Vec<(TextRange, &'static str)>,
}

/// The builtins that reach a module's names by no name of them.
const REACHING: &[&str] = &["globals", "exec", "eval", "setattr", "delattr", "vars", "locals", "__import__"];

impl Uses {
    fn of(d: &ast::StmtFunctionDef) -> Uses {
        let mut uses = Uses::default();
        uses.visit_body(&d.body);
        if d.parameters.iter().any(|p| p.name().as_str() == "self") || uses.assigned.contains("self") || uses.named.contains("self") {
            uses.hidden.push((d.name.range, "name it other than self"));
        }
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
            Stmt::FunctionDef(_) | Stmt::ClassDef(_) => self.hidden.push((s.range(), "define functions and classes in the module")),
            Stmt::Import(_) | Stmt::ImportFrom(_) => self.hidden.push((s.range(), "import at the top of the module")),
            Stmt::Nonlocal(_) | Stmt::With(_) | Stmt::Try(_) => self.hidden.push((s.range(), "this statement is not supported")),
            _ => {}
        }
        walk_stmt(self, s);
    }

    fn visit_expr(&mut self, e: &'a Expr) {
        match e {
            Expr::Name(n) => {
                if REACHING.contains(&n.id.as_str()) {
                    self.hidden.push((n.range, "it reaches names by no name of them"));
                }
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

/// An `if TYPE_CHECKING:` that only imports what a type checker needs.
pub(super) fn never_run(module: &[Stmt], i: &ast::StmtIf) -> bool {
    let imports = |s: &Stmt| matches!(s, Stmt::Import(_) | Stmt::ImportFrom(_) | Stmt::Pass(_));
    type_checking(module, &i.test) && i.elif_else_clauses.is_empty() && i.body.iter().all(imports)
}

/// Whether a test is `typing`'s `TYPE_CHECKING`, which is false when run.
fn type_checking(module: &[Stmt], test: &Expr) -> bool {
    let typing = |m: &str| m == "typing" || m == "typing_extensions";
    let imported = |name: &str, from: Option<&str>| {
        module.iter().any(|s| match (s, from) {
            (Stmt::ImportFrom(i), None) => {
                i.level == 0
                    && i.module.as_ref().is_some_and(|m| typing(&m.id))
                    && i.names.iter().any(|a| a.name.id.as_str() == name && a.asname.is_none())
            }
            (Stmt::Import(i), Some(module)) => i.names.iter().any(|a| a.name.id.as_str() == module && a.asname.is_none()),
            _ => false,
        })
    };
    match test {
        Expr::Name(n) => n.id.as_str() == "TYPE_CHECKING" && imported("TYPE_CHECKING", None),
        Expr::Attribute(a) => {
            a.attr.id.as_str() == "TYPE_CHECKING"
                && matches!(&*a.value, Expr::Name(m) if typing(&m.id) && imported("TYPE_CHECKING", Some(&m.id)))
        }
        _ => false,
    }
}

/// Whether evaluating an expression runs nothing that could change a value:
/// no call but of an empty collection.
fn inert(e: &Expr) -> bool {
    struct Calls(bool);
    impl<'a> Visitor<'a> for Calls {
        fn visit_expr(&mut self, e: &'a Expr) {
            match e {
                Expr::Call(c) if empty(c) => {}
                Expr::Call(_) | Expr::Named(_) | Expr::Await(_) | Expr::Yield(_) | Expr::YieldFrom(_) => self.0 = true,
                _ => walk_expr(self, e),
            }
        }
    }
    let mut calls = Calls(false);
    calls.visit_expr(e);
    !calls.0
}

/// `set()`, `list()`, `dict()` and `frozenset()`.
fn empty(c: &ast::ExprCall) -> bool {
    c.arguments.is_empty() && matches!(&*c.func, Expr::Name(n) if matches!(n.id.as_str(), "set" | "list" | "dict" | "frozenset"))
}

/// Whether a value is written out, so that nothing else holds it; `whole`
/// where nothing can change it either.
fn written(e: &Expr, whole: bool) -> bool {
    let all = |xs: &[Expr]| xs.iter().all(|x| written(x, whole));
    match e {
        Expr::NumberLiteral(_) | Expr::BooleanLiteral(_) | Expr::NoneLiteral(_) | Expr::StringLiteral(_) => true,
        Expr::UnaryOp(u) => written(&u.operand, whole),
        Expr::Tuple(t) => all(&t.elts),
        Expr::List(l) => !whole && all(&l.elts),
        Expr::Set(s) => !whole && all(&s.elts),
        Expr::Dict(d) => !whole && d.items.iter().all(|i| i.key.as_ref().is_some_and(|k| written(k, true)) && written(&i.value, false)),
        Expr::Call(c) => empty(c) && (!whole || matches!(&*c.func, Expr::Name(n) if n.id.as_str() == "frozenset")),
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

/// A parameter of integers or of strings written out is used as one in the
/// body, as `k + 1`; its domain is still the values written.
fn widened(ty: Type) -> Type {
    match &ty {
        Type::Literal(values) if values.iter().all(|v| matches!(v, Value::Int(_))) => Type::Int,
        Type::Literal(values) if values.iter().all(|v| matches!(v, Value::Str(_))) => Type::Str,
        _ => ty,
    }
}

impl Reader {
    /// Whether an import names a module of the user's own.
    fn own_import(&self, file: usize, i: &ast::StmtImportFrom) -> bool {
        let module = i.module.as_ref().map_or("", |m| m.id.as_str());
        let found = |m: &str| self.find_module(file, m, i.level).is_some();
        i.level > 0 || found(module) || i.names.iter().any(|a| found(&format!("{module}.{}", a.name.id)))
    }

    /// Whether every parameter's hint gives the values to call with.
    fn callable(&mut self, file: usize, d: &ast::StmtFunctionDef) -> bool {
        let ps = &d.parameters;
        !d.is_async
            && ps.vararg.is_none()
            && ps.kwarg.is_none()
            && ps.iter_non_variadic_params().all(|p| {
                let ty = p.parameter.annotation.as_deref().and_then(|a| self.ty(file, a).ok());
                p.default.is_none() && ty.is_some_and(|t| type_domain(&t, &[], &mut Vec::new()).is_ok_and(|v| !v.is_empty()))
            })
    }

    /// The specification and model a file without Temporal Typing is.
    pub(super) fn plain(&mut self, file: usize) {
        let module = self.files[file].module.clone();
        let name = module.rsplit('.').next().unwrap_or(&module).to_string();
        let unit = Some(module.clone());
        let body = self.files[file].body.clone();
        let loc = self.loc(file, Default::default());
        let mut refusals: Vec<(TextRange, &str, String)> = Vec::new();

        // the names the module binds, each with its annotation and value
        let mut bound: Vec<(String, Option<&Expr>, &Expr, TextRange)> = Vec::new();
        let mut defs: Vec<&ast::StmtFunctionDef> = Vec::new();
        // every binding, to refuse a second of a name
        let mut binds: Vec<(String, TextRange)> = Vec::new();
        let unread = "what this runs at import is not read";
        let own = "a module of your own is not read yet: write what this file uses in it";
        for s in docstring_dropped(&body) {
            match s {
                Stmt::Assign(a) => match &a.targets[..] {
                    [Expr::Name(n)] if inert(&a.value) => {
                        binds.push((n.id.to_string(), a.range));
                        bound.push((n.id.to_string(), None, &*a.value, a.range));
                    }
                    _ => refusals.push((a.range, "unsupported", format!("{unread}: bind one name to a value written out"))),
                },
                Stmt::AnnAssign(a) => match (&*a.target, a.value.as_deref()) {
                    (_, None) => {}
                    (Expr::Name(n), Some(v)) if inert(v) => {
                        binds.push((n.id.to_string(), a.range));
                        bound.push((n.id.to_string(), Some(&*a.annotation), v, a.range));
                    }
                    _ => refusals.push((a.range, "unsupported", format!("{unread}: bind one name to a value written out"))),
                },
                Stmt::FunctionDef(d) => {
                    binds.push((d.name.id.to_string(), d.name.range));
                    let mut defaults = d.parameters.iter_non_variadic_params().filter_map(|p| p.default.as_deref());
                    if !d.decorator_list.is_empty() || !defaults.all(|e| written(e, true)) {
                        let message = format!("{}: {unread}: a decorator or a default that is not a value written out", d.name.id);
                        refusals.push((d.name.range, "unsupported", message));
                    }
                    defs.push(d);
                }
                Stmt::ClassDef(c) => {
                    binds.push((c.name.id.to_string(), c.name.range));
                    refusals.push((c.name.range, "unsupported", format!("{}: classes are not read yet", c.name.id)));
                }
                Stmt::Import(i) if i.names.iter().any(|a| self.find_module(file, &a.name.id, 0).is_some()) => {
                    refusals.push((i.range, "unsupported", own.into()));
                }
                Stmt::ImportFrom(i) if self.own_import(file, i) => refusals.push((i.range, "unsupported", own.into())),
                Stmt::Import(i) => binds.extend(i.names.iter().map(|a| {
                    let name = a.asname.as_ref().map_or_else(|| a.name.id.split('.').next().unwrap_or_default(), |n| n.id.as_str());
                    (name.to_string(), a.range)
                })),
                Stmt::ImportFrom(i) => binds.extend(i.names.iter().map(|a| (a.asname.as_ref().unwrap_or(&a.name).id.to_string(), a.range))),
                Stmt::Pass(_) => {}
                Stmt::If(i) if is_main(&i.test) && i.elif_else_clauses.is_empty() => {}
                Stmt::If(i) if never_run(&body, i) => {}
                Stmt::Expr(e) if e.value.is_string_literal_expr() => {}
                other => refusals.push((other.range(), "unsupported", unread.into())),
            }
        }
        let mut seen = BTreeSet::new();
        for (n, range) in &binds {
            if !seen.insert(n) || n == "*" {
                refusals.push((*range, "unsupported", format!("{n} is bound again: a module's names are bound once")));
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
            for (range, why) in &u.hidden {
                refusals.push((*range, "unsupported", format!("{}: {why}", d.name.id)));
            }
            for n in u.assigned.iter().chain(&u.changed).chain(&u.global) {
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
            // a value that can change is state, however it is reached
            for (n, _, value, _) in &bound {
                if u.named.contains(n) && !local(d, u, n) && !written(value, true) {
                    state.insert(n.clone());
                }
            }
        }

        // a second name of a state's value changes with it, read or not
        for (n, _, value, range) in &bound {
            let mut named = Uses::default();
            named.visit_expr(value);
            if let Some(shared) = named.named.iter().find(|x| state.contains(*x)) {
                let message = format!("{n} shares the value of {shared}: bind it a value written out");
                refusals.push((*range, "unsupported", message));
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
            let Some((_, annotation, value, range)) = bound.iter().find(|b| &b.0 == var) else { continue };
            let value = *value;
            if !written(value, false) {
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

        // every public function is an action; a helper, named with `_`, is not,
        // and may not use state
        let mut actions: BTreeSet<String> = BTreeSet::new();
        let mut stateful: BTreeSet<String> = BTreeSet::new();
        for (d, u) in &uses {
            let used = state.iter().find(|n| u.named.contains(*n) && !local(d, u, n));
            let name = d.name.id.to_string();
            if name.starts_with('_') {
                if let Some(n) = used {
                    let message = format!("{name} is a helper that uses {n}: only an action may");
                    refusals.push((d.name.range, "unsupported", message));
                }
            } else if used.is_some() {
                stateful.insert(name.clone());
                actions.insert(name);
            } else if self.callable(file, d) {
                actions.insert(name);
            } else {
                let message = format!("{name} is not checked: it uses no state, and its hints give no values to call it with");
                let at = self.loc(file, d.name.range.start());
                self.warn("not-checked", at, message, unit.clone());
            }
        }
        let mut domains = Vec::new();
        for (d, u) in &uses {
            let action = d.name.id.to_string();
            if let Some(called) = stateful.iter().find(|a| u.named.contains(*a)) {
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
                params.push(Param { name: param, ty: widened(ty), written });
            }
            let returns = match d.returns.as_deref() {
                Some(r) => self.ty(file, r).unwrap_or(Type::Var("_".into())),
                None => Type::Var("_".into()),
            };
            let locals: BTreeSet<String> = state.iter().filter(|n| !local(d, u, n)).cloned().collect();
            let mut body = d.body.to_vec();
            AsMethod { state: &locals }.visit_body(&mut body);
            let writes: Vec<String> = locals.iter().filter(|n| u.assigned.contains(*n) || u.changed.contains(*n)).cloned().collect();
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
        // and so are those of the functions an action calls
        let prefix = format!("{module}.");
        for f in self.program.functions.iter_mut().filter(|f| f.qualname.starts_with(&prefix)) {
            f.params.iter_mut().for_each(|p| p.ty = widened(p.ty.clone()));
        }
        if spec.actions.is_empty() && refusals.is_empty() {
            refusals.push((Default::default(), "no-actions", format!("{name} has no function that uses a variable it changes")));
        }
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
