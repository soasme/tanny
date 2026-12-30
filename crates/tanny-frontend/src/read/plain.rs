//! A module without Temporal Typing as a specification (docs/plain.md): its
//! module variables are the state, its functions that use them the actions.

use std::collections::{BTreeMap, BTreeSet};

use ruff_python_ast::visitor::transformer::{Transformer, walk_expr as transform_expr, walk_stmt as transform_stmt};
use ruff_python_ast::visitor::{Visitor, walk_comprehension, walk_expr, walk_stmt};
use ruff_python_ast::{self as ast, Expr, Stmt};
use ruff_text_size::{Ranged, TextRange};

use super::{MUTATORS, Reader, docstring_dropped, is_main, type_domain};
use crate::ir::*;

mod properties;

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
const REACHING: &[&str] = &["globals", "exec", "eval", "setattr", "delattr", "getattr", "hasattr", "vars", "locals", "__import__"];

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

/// What a class method does with `self` and module names.
#[derive(Default)]
struct ClassUses {
    self_read: BTreeSet<String>,
    self_written: BTreeSet<String>,
    self_called: BTreeSet<String>,
    named: BTreeSet<String>,
    global: BTreeSet<String>,
    assigned: BTreeSet<String>,
    changed: BTreeSet<String>,
    inner: BTreeSet<String>,
    has_assert_or_raise: bool,
    hidden: Vec<(TextRange, &'static str)>,
}

fn is_self(e: &Expr) -> bool {
    matches!(e, Expr::Name(n) if n.id.as_str() == "self")
}

impl ClassUses {
    fn of(d: &ast::StmtFunctionDef) -> ClassUses {
        let mut uses = ClassUses::default();
        uses.visit_body(&d.body);
        uses
    }

    fn root(&mut self, e: &Expr) {
        match e {
            Expr::Attribute(a) if is_self(&a.value) => {
                self.self_written.insert(a.attr.id.to_string());
            }
            Expr::Attribute(a) => self.root(&a.value),
            Expr::Subscript(s) => self.root(&s.value),
            Expr::Name(n) if n.id.as_str() == "self" => {
                self.hidden.push((n.range, "self is only used as self.name"));
            }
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
            Expr::Name(n) if n.id.as_str() == "self" => {
                self.hidden.push((n.range, "self cannot be reassigned"));
            }
            Expr::Name(n) => {
                self.assigned.insert(n.id.to_string());
            }
            e => self.root(e),
        }
    }
}

impl<'a> Visitor<'a> for ClassUses {
    fn visit_stmt(&mut self, s: &'a Stmt) {
        match s {
            Stmt::Global(g) => self.global.extend(g.names.iter().map(|n| n.id.to_string())),
            Stmt::Assign(a) => a.targets.iter().for_each(|t| self.target(t)),
            Stmt::AugAssign(a) => self.target(&a.target),
            Stmt::AnnAssign(a) => self.target(&a.target),
            Stmt::Delete(d) => {
                for t in &d.targets {
                    if let Expr::Attribute(a) = t
                        && is_self(&a.value)
                    {
                        self.hidden.push((t.range(), "deleting an attribute of self is not supported"));
                    }
                    self.target(t);
                }
            }
            Stmt::For(f) => self.target(&f.target),
            Stmt::Assert(_) | Stmt::Raise(_) => self.has_assert_or_raise = true,
            Stmt::FunctionDef(_) | Stmt::ClassDef(_) => self.hidden.push((s.range(), "define functions and classes in the module")),
            Stmt::Import(_) | Stmt::ImportFrom(_) => self.hidden.push((s.range(), "import at the top of the module")),
            Stmt::Nonlocal(_) | Stmt::With(_) | Stmt::Try(_) => self.hidden.push((s.range(), "this statement is not supported")),
            _ => {}
        }
        walk_stmt(self, s);
    }

    fn visit_expr(&mut self, e: &'a Expr) {
        match e {
            Expr::Call(c) => {
                if let Expr::Attribute(a) = &*c.func {
                    if is_self(&a.value) {
                        self.self_called.insert(a.attr.id.to_string());
                        self.visit_arguments(&c.arguments);
                        return;
                    }
                    if MUTATORS.contains(&a.attr.id.as_str()) {
                        self.root(&a.value);
                    }
                }
            }
            Expr::Attribute(a) if is_self(&a.value) => {
                self.self_read.insert(a.attr.id.to_string());
                return;
            }
            Expr::Name(n) if n.id.as_str() == "self" => {
                self.hidden.push((n.range, "self is only used as self.name"));
                return;
            }
            Expr::Name(n) => {
                if REACHING.contains(&n.id.as_str()) {
                    self.hidden.push((n.range, "it reaches names by no name of them"));
                }
                self.named.insert(n.id.to_string());
            }
            Expr::Named(n) => self.target(&n.target),
            Expr::Lambda(l) => {
                for p in l.parameters.iter().flat_map(|p| p.iter()) {
                    let name = p.name().to_string();
                    if name == "self" {
                        self.hidden.push((p.range(), "name it other than self"));
                    }
                    self.inner.insert(name);
                }
            }
            _ => {}
        }
        walk_expr(self, e);
    }

    fn visit_comprehension(&mut self, c: &'a ast::Comprehension) {
        let mut bound = ClassUses::default();
        bound.target(&c.target);
        if bound.assigned.contains("self") {
            self.hidden.push((c.target.range(), "name it other than self"));
        }
        self.inner.extend(bound.assigned);
        walk_comprehension(self, c);
    }
}

/// Whether `d` has positional `self` as its first parameter with no default.
fn has_self_param(d: &ast::StmtFunctionDef) -> bool {
    let ps = &d.parameters;
    let first = ps.posonlyargs.first().or_else(|| ps.args.first());
    first.is_some_and(|p| p.parameter.name.id.as_str() == "self" && p.default.is_none()) && ps.vararg.is_none() && ps.kwarg.is_none()
}

/// Whether `c` has no base class other than `object`.
fn plain_bases(c: &ast::StmtClassDef) -> bool {
    match &c.arguments {
        None => true,
        Some(args) => {
            args.keywords.is_empty()
                && match &args.args[..] {
                    [] => true,
                    [Expr::Name(n)] => n.id.as_str() == "object",
                    _ => false,
                }
        }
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

/// An `if TYPE_CHECKING:` that only imports what a type checker needs, or
/// states properties.
pub(super) fn never_run(module: &[Stmt], i: &ast::StmtIf) -> bool {
    let imports = |s: &Stmt| matches!(s, Stmt::Import(_) | Stmt::ImportFrom(_) | Stmt::Pass(_));
    type_checking(module, &i.test)
        && i.elif_else_clauses.is_empty()
        && (i.body.iter().all(imports) || i.body.iter().any(properties::from_tanny))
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

    /// Whether every parameter's hint (skipping `self` when `method`) gives the values to call with.
    fn callable_params(&mut self, file: usize, d: &ast::StmtFunctionDef, method: bool) -> bool {
        let ps = &d.parameters;
        !d.is_async
            && ps.vararg.is_none()
            && ps.kwarg.is_none()
            && ps.iter_non_variadic_params().skip(usize::from(method)).all(|p| {
                let ty = p.parameter.annotation.as_deref().and_then(|a| self.ty(file, a).ok());
                p.default.is_none() && ty.is_some_and(|t| type_domain(&t, &[], &mut Vec::new()).is_ok_and(|v| !v.is_empty()))
            })
    }

    fn callable(&mut self, file: usize, d: &ast::StmtFunctionDef) -> bool {
        self.callable_params(file, d, false)
    }

    /// Lower the parameter list of a public plain action (skipping `self` for methods).
    #[allow(clippy::too_many_arguments)]
    fn action_params(
        &mut self,
        file: usize,
        owner: &str,
        d: &ast::StmtFunctionDef,
        method: bool,
        domains: &mut Vec<(String, Vec<Value>)>,
        refusals: &mut Vec<(TextRange, &'static str, String)>,
    ) -> Vec<Param> {
        let action = d.name.id.as_str();
        let mut params = Vec::new();
        for p in d.parameters.iter_non_variadic_params().skip(usize::from(method)) {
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
                Ok(values) if !values.is_empty() => domains.push((format!("{owner}.{action}.{param}"), values)),
                _ => {
                    let message = format!("{action}.{param}: only bool, Literal and unions of them with None give the values");
                    refusals.push((at, "missing-domain", message));
                }
            }
            let written = self.files[file].source[ann.range()].to_string();
            params.push(Param { name: param, ty: widened(ty), written });
        }
        params
    }

    /// Read a plain class definition into its own `Spec` and `Model`.
    #[allow(clippy::too_many_arguments)]
    fn plain_class(
        &mut self,
        file: usize,
        module: &str,
        c: &ast::StmtClassDef,
        mod_names: &BTreeSet<String>,
        mod_bound: &[(String, Option<&Expr>, &Expr, TextRange)],
        mod_state: &BTreeSet<String>,
        mod_stateful: &BTreeSet<String>,
        file_refusals: &mut Vec<(TextRange, &'static str, String)>,
    ) {
        let cls_name = c.name.id.to_string();
        let qualname = format!("{module}.{cls_name}");
        let unit = Some(qualname.clone());
        let cls_loc = self.loc(file, c.name.range.start());
        let mut refusals: Vec<(TextRange, &'static str, String)> = Vec::new();

        if cls_name.starts_with('_') {
            refusals.push((c.name.range, "unsupported", format!("{cls_name}: private classes are not read yet")));
        }
        if !c.decorator_list.is_empty() {
            refusals.push((c.name.range, "unsupported", format!("{cls_name}: decorated classes are not read yet")));
        }
        if c.type_params.is_some() {
            refusals.push((c.name.range, "unsupported", format!("{cls_name}: generic classes are not read yet")));
        }
        if !plain_bases(c) {
            refusals.push((c.name.range, "unsupported", format!("{cls_name}: classes with bases are not read yet")));
        }

        let mut class_hints: Vec<(String, &Expr, TextRange)> = Vec::new();
        let mut class_consts: Vec<(String, Option<&Expr>, &Expr, TextRange)> = Vec::new();
        let mut init_def: Option<&ast::StmtFunctionDef> = None;
        let mut methods: Vec<&ast::StmtFunctionDef> = Vec::new();
        let mut seen_methods = BTreeSet::new();
        let mut seen_attrs = BTreeSet::new();
        let mut seen_hints = BTreeSet::new();

        for s in docstring_dropped(&c.body) {
            match s {
                Stmt::Pass(_) => {}
                Stmt::Expr(e) if e.value.is_string_literal_expr() => {}
                Stmt::AnnAssign(a) => match (&*a.target, a.value.as_deref()) {
                    (Expr::Name(n), None) => {
                        let attr = n.id.to_string();
                        if !seen_hints.insert(attr.clone()) {
                            refusals.push((a.range, "unsupported", format!("{cls_name}.{attr} is annotated twice")));
                        }
                        class_hints.push((attr, &*a.annotation, a.range));
                    }
                    (Expr::Name(n), Some(v)) if written(v, true) => {
                        let attr = n.id.to_string();
                        if !seen_attrs.insert(attr.clone()) {
                            refusals.push((a.range, "unsupported", format!("{cls_name}.{attr} is bound again")));
                        }
                        class_consts.push((attr, Some(&*a.annotation), v, a.range));
                    }
                    (Expr::Name(n), Some(_)) => {
                        let message = format!("{cls_name}.{}: set mutable attributes on self in __init__", n.id);
                        refusals.push((a.range, "unsupported", message));
                    }
                    _ => refusals.push((a.range, "unsupported", format!("{cls_name}: unsupported class attribute"))),
                },
                Stmt::Assign(a) => match &a.targets[..] {
                    [Expr::Name(n)] if written(&a.value, true) => {
                        let attr = n.id.to_string();
                        if !seen_attrs.insert(attr.clone()) {
                            refusals.push((a.range, "unsupported", format!("{cls_name}.{attr} is bound again")));
                        }
                        class_consts.push((attr, None, &*a.value, a.range));
                    }
                    [Expr::Name(n)] => {
                        let message = format!("{cls_name}.{}: set mutable attributes on self in __init__", n.id);
                        refusals.push((a.range, "unsupported", message));
                    }
                    _ => refusals.push((a.range, "unsupported", format!("{cls_name}: bind one class attribute to a value written out"))),
                },
                Stmt::FunctionDef(d) => {
                    let mname = d.name.id.to_string();
                    if !seen_methods.insert(mname.clone()) {
                        refusals.push((d.name.range, "unsupported", format!("{cls_name}.{mname} is defined again")));
                        continue;
                    }
                    let mut defaults = d.parameters.iter_non_variadic_params().filter_map(|p| p.default.as_deref());
                    if d.is_async || !d.decorator_list.is_empty() || !defaults.all(|e| written(e, true)) {
                        let message = format!("{cls_name}.{mname}: methods must be plain def with literal defaults");
                        refusals.push((d.name.range, "unsupported", message));
                        continue;
                    }
                    if !has_self_param(d) {
                        let message = format!("{cls_name}.{mname}: first parameter must be self with no default");
                        refusals.push((d.name.range, "unsupported", message));
                        continue;
                    }
                    if mname == "__init__" {
                        init_def = Some(d);
                    } else if mname.starts_with("__") && mname.ends_with("__") {
                        refusals.push((d.name.range, "unsupported", format!("{cls_name}.{mname}: dunder methods are not read yet")));
                    } else {
                        methods.push(d);
                    }
                }
                other => {
                    refusals.push((other.range(), "unsupported", format!("{cls_name}: unsupported statement in class body")));
                }
            }
        }

        let mut spec = Spec {
            name: cls_name.clone(),
            qualname: qualname.clone(),
            constants: Vec::new(),
            variables: Vec::new(),
            unread: Vec::new(),
            bodied: Vec::new(),
            clauses: Vec::new(),
            actions: Vec::new(),
            operators: Vec::new(),
            refinements: Vec::new(),
            bases: Vec::new(),
            loc: cls_loc.clone(),
        };
        let mut model_consts: Vec<(String, Value)> = Vec::new();

        // read __init__(self): only plain self.attr = literal assignments
        let mut init_vars = BTreeSet::new();
        if let Some(init) = init_def {
            if init.parameters.iter_non_variadic_params().count() != 1 {
                refusals.push((init.name.range, "unsupported", format!("{cls_name}.__init__ may take only self")));
            }
            for s in docstring_dropped(&init.body) {
                let (attr, ann, value, range) = match s {
                    Stmt::Pass(_) => continue,
                    Stmt::Expr(e) if e.value.is_string_literal_expr() => continue,
                    Stmt::Assign(a) => match &a.targets[..] {
                        [Expr::Attribute(at)] if is_self(&at.value) => (at.attr.id.to_string(), None, &*a.value, a.range),
                        _ => {
                            refusals.push((a.range, "unsupported", format!("{cls_name}.__init__: assign only self.attr = value")));
                            continue;
                        }
                    },
                    Stmt::AnnAssign(a) => match (&*a.target, a.value.as_deref()) {
                        (Expr::Attribute(at), Some(v)) if is_self(&at.value) => (at.attr.id.to_string(), Some(&*a.annotation), v, a.range),
                        _ => {
                            refusals.push((a.range, "unsupported", format!("{cls_name}.__init__: assign only self.attr = value")));
                            continue;
                        }
                    },
                    other => {
                        let message = format!("{cls_name}.__init__: only self.attr = value statements are supported");
                        refusals.push((other.range(), "unsupported", message));
                        continue;
                    }
                };
                if !init_vars.insert(attr.clone()) {
                    refusals.push((range, "unsupported", format!("{cls_name}.{attr} is set twice in __init__")));
                    continue;
                }
                if seen_methods.contains(&attr) {
                    refusals.push((range, "unsupported", format!("{cls_name}.{attr} has the name of a method")));
                    continue;
                }
                if !written(value, false) {
                    let message = format!("{cls_name}.{attr}: initial value must be written out, as 0, [] or set()");
                    refusals.push((value.range(), "unsupported", message));
                    continue;
                }
                let computed = self.value(file, value);
                let hint = ann.or_else(|| class_hints.iter().find(|(n, _, _)| n == &attr).map(|(_, h, _)| *h));
                let ty = match hint {
                    Some(a) => self.ty(file, a),
                    None => computed.as_ref().ok().and_then(type_of).ok_or_else(|| "say its type, as self.x: int | None = None".into()),
                };
                match (ty, computed) {
                    (Ok(ty), Ok(v)) => {
                        let loc = self.loc(file, range.start());
                        spec.variables.push(Field { name: attr, role: Role::State, ty, default: Some(value.clone()), value: Some(v), loc });
                    }
                    (Err(m), _) | (_, Err(m)) => refusals.push((range, "unsupported", format!("{cls_name}.{attr}: {m}"))),
                }
            }
        }

        // analyze method bodies
        let method_uses: Vec<(&ast::StmtFunctionDef, ClassUses)> = methods.iter().map(|d| (*d, ClassUses::of(d))).collect();
        let all_written: BTreeSet<String> = method_uses.iter().flat_map(|(_, u)| u.self_written.iter().cloned()).collect();
        let const_names: BTreeSet<String> = class_consts.iter().map(|(n, _, _, _)| n.clone()).collect();
        let all_method_names: BTreeSet<String> = methods.iter().map(|d| d.name.id.to_string()).collect();

        // class-level immutable constants not overridden by __init__
        for (cname, ann, value, range) in &class_consts {
            if init_vars.contains(cname) {
                continue;
            }
            if seen_methods.contains(cname) {
                refusals.push((*range, "unsupported", format!("{cls_name}.{cname} has the name of a method")));
                continue;
            }
            if all_written.contains(cname) {
                refusals.push((*range, "unsupported", format!("{cls_name}.{cname}: set {cname} in __init__")));
                continue;
            }
            let computed = self.value(file, value);
            let ty = match ann {
                Some(a) => self.ty(file, a),
                None => computed.as_ref().ok().and_then(type_of).ok_or_else(|| "say its type".into()),
            };
            match (ty, computed) {
                (Ok(ty), Ok(v)) => {
                    let loc = self.loc(file, range.start());
                    model_consts.push((cname.clone(), v.clone()));
                    spec.constants.push(Field {
                        name: cname.clone(),
                        role: Role::Constant,
                        ty,
                        default: Some((*value).clone()),
                        value: Some(v),
                        loc,
                    });
                }
                (Err(m), _) | (_, Err(m)) => refusals.push((*range, "unsupported", format!("{cls_name}.{cname}: {m}"))),
            }
        }

        let local_name = |d: &ast::StmtFunctionDef, u: &ClassUses, n: &str| {
            d.parameters.iter().any(|p| p.name().as_str() == n) || (u.assigned.contains(n) && !u.global.contains(n))
        };

        let mut public_actions: BTreeSet<String> = BTreeSet::new();
        for (d, u) in &method_uses {
            let mname = d.name.id.to_string();
            for (range, why) in &u.hidden {
                refusals.push((*range, "unsupported", format!("{cls_name}.{mname}: {why}")));
            }
            // module-state isolation: refuse at file level so every model fails closed
            if !u.global.is_empty() {
                let message = format!("{cls_name}.{mname}: global in a class method is not supported");
                file_refusals.push((d.name.range, "unsupported", message));
            }
            for n in u.changed.iter() {
                if !local_name(d, u, n) && mod_names.contains(n) {
                    let message = format!("{cls_name}.{mname} changes module variable {n}");
                    file_refusals.push((d.name.range, "unsupported", message));
                }
            }
            if let Some(called) = mod_stateful.iter().find(|a| u.named.contains(*a) && !local_name(d, u, a)) {
                let message = format!("{cls_name}.{mname} calls module action {called}");
                file_refusals.push((d.name.range, "unsupported", message));
            }
            for (n, _, value, _) in mod_bound {
                if u.named.contains(n) && !local_name(d, u, n) && (mod_state.contains(n) || !written(value, true)) {
                    let message = format!("{cls_name}.{mname} reads module state {n}");
                    file_refusals.push((d.name.range, "unsupported", message));
                }
            }
            if u.named.contains(&cls_name) && !local_name(d, u, &cls_name) {
                let message = format!("{cls_name}.{mname}: use self.name instead of {cls_name}");
                refusals.push((d.name.range, "unsupported", message));
            }
            for attr in &u.self_written {
                if !init_vars.contains(attr) && !const_names.contains(attr) {
                    refusals.push((d.name.range, "unsupported", format!("{cls_name}.{mname} sets {attr}, which __init__ does not set")));
                }
            }
            for attr in &u.self_read {
                if !init_vars.contains(attr) && !const_names.contains(attr) && !all_method_names.contains(attr) {
                    refusals.push((d.name.range, "unknown-name", format!("{cls_name} has no attribute {attr}")));
                }
            }
            if mname.starts_with('_') {
                if !u.self_written.is_empty() {
                    refusals.push((
                        d.name.range,
                        "unsupported",
                        format!("{cls_name}.{mname} is a helper that changes self: only an action may"),
                    ));
                }
                if u.has_assert_or_raise {
                    refusals.push((d.name.range, "unsupported", format!("{cls_name}.{mname} is a helper that asserts or raises")));
                }
                if let Some(called) = u.self_called.iter().find(|m| !m.starts_with('_')) {
                    refusals.push((d.name.range, "unsupported", format!("{cls_name}.{mname} calls action {called}")));
                }
            } else {
                let uses_self = !u.self_read.is_empty() || !u.self_written.is_empty() || !u.self_called.is_empty();
                if uses_self || self.callable_params(file, d, true) {
                    public_actions.insert(mname);
                } else {
                    let message = format!(
                        "{cls_name}.{mname} is not checked: it uses no self attribute, and its hints give no values to call it with"
                    );
                    let at = self.loc(file, d.name.range.start());
                    self.warn("not-checked", at, message, unit.clone());
                }
            }
        }

        // build helpers (spec.operators) and actions (spec.actions)
        let mut domains = Vec::new();
        for (d, u) in &method_uses {
            let mname = d.name.id.to_string();
            if mname.starts_with('_') {
                let mut params = Vec::new();
                let mut ok = true;
                for p in d.parameters.iter_non_variadic_params().skip(1) {
                    let pname = p.parameter.name.id.to_string();
                    let Some(ann) = p.parameter.annotation.as_deref() else {
                        refusals.push((p.parameter.range, "unsupported", format!("{cls_name}.{mname}.{pname}: add a type hint")));
                        ok = false;
                        continue;
                    };
                    match self.ty(file, ann) {
                        Ok(ty) => {
                            let written = self.files[file].source[ann.range()].to_string();
                            params.push(Param { name: pname, ty: widened(ty), written });
                        }
                        Err(m) => {
                            refusals.push((p.parameter.range, "unsupported", format!("{cls_name}.{mname}.{pname}: {m}")));
                            ok = false;
                        }
                    }
                }
                let returns = match d.returns.as_deref() {
                    Some(r) => match self.ty(file, r) {
                        Ok(t) => t,
                        Err(m) => {
                            refusals.push((r.range(), "unsupported", format!("{cls_name}.{mname}: {m}")));
                            ok = false;
                            Type::Var("_".into())
                        }
                    },
                    None => {
                        refusals.push((d.name.range, "unsupported", format!("{cls_name}.{mname}: add a return type hint")));
                        ok = false;
                        Type::Var("_".into())
                    }
                };
                if ok {
                    spec.operators.push(Operator {
                        name: mname,
                        params,
                        body: d.body.to_vec(),
                        returns,
                        property: false,
                        keyword_only: !d.parameters.kwonlyargs.is_empty(),
                        loc: self.loc(file, d.name.range.start()),
                    });
                }
                continue;
            }
            if let Some(called) = u.self_called.iter().find(|m| !m.starts_with('_')) {
                let message = format!("{cls_name}.{mname} calls {called}, an action: move what they share to a helper");
                refusals.push((d.name.range, "unsupported", message));
            }
            if !public_actions.contains(&mname) {
                continue;
            }
            let params = self.action_params(file, &cls_name, d, true, &mut domains, &mut refusals);
            let returns = match d.returns.as_deref() {
                Some(r) => self.ty(file, r).unwrap_or(Type::Var("_".into())),
                None => Type::Var("_".into()),
            };
            let mut body = d.body.to_vec();
            AsMethod { state: &BTreeSet::new() }.visit_body(&mut body);
            let writes: Vec<String> = u.self_written.iter().filter(|a| init_vars.contains(*a)).cloned().collect();
            spec.actions.push(Action {
                name: mname,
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
            refusals.push((c.name.range, "no-actions", format!("{cls_name} has no public method to check")));
        }
        for (range, code, message) in refusals {
            let at = self.loc(file, range.start());
            self.diag(code, at, message, unit.clone());
        }
        self.program.models.push(Model {
            name: cls_name,
            loc: cls_loc,
            unit: Some(Unit::Spec(qualname)),
            actions: spec.actions.iter().map(|a| a.name.clone()).collect(),
            invariants: Vec::new(),
            properties: Vec::new(),
            constants: model_consts,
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

    /// The specification and model a file without Temporal Typing is.
    pub(super) fn plain(&mut self, file: usize) {
        let module = self.files[file].module.clone();
        let name = module.rsplit('.').next().unwrap_or(&module).to_string();
        let unit = Some(module.clone());
        let body = self.files[file].body.clone();
        let loc = self.loc(file, Default::default());
        let mut refusals: Vec<(TextRange, &str, String)> = Vec::new();
        let mut file_refusals: Vec<(TextRange, &str, String)> = Vec::new();

        // the names the module binds, each with its annotation and value
        let mut bound: Vec<(String, Option<&Expr>, &Expr, TextRange)> = Vec::new();
        let mut defs: Vec<&ast::StmtFunctionDef> = Vec::new();
        let mut classes: Vec<&ast::StmtClassDef> = Vec::new();
        let mut blocks: Vec<&ast::StmtIf> = Vec::new();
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
                    classes.push(c);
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
                Stmt::If(i) if never_run(&body, i) => {
                    if i.body.iter().any(properties::from_tanny) {
                        blocks.push(i);
                    }
                }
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
            let params = self.action_params(file, &name, d, false, &mut domains, &mut refusals);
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
        let taken = binds.iter().map(|b| b.0.as_str()).collect();
        let classed = classes.iter().map(|c| c.name.id.as_str()).collect();
        let values = |action: &str, p: &Param| {
            let key = format!("{name}.{action}.{}", p.name);
            domains.iter().find(|d| d.0 == key).map_or(&[][..], |d| &d.1[..])
        };
        let calls: BTreeMap<&str, Vec<&[Value]>> =
            spec.actions.iter().map(|a| (a.name.as_str(), a.params.iter().map(|p| values(&a.name, p)).collect())).collect();
        let against = properties::Module { bound: taken, state: &state, actions: &actions, classes: classed, calls };
        spec.clauses = self.properties(file, &blocks, &against, &mut refusals);
        let has_module = classes.is_empty()
            || !blocks.is_empty()
            || !state.is_empty()
            || defs.iter().any(|d| !d.name.id.starts_with('_'))
            || !refusals.is_empty();
        // a class may call a module's helpers, so what is refused of the module
        // is refused of its classes too
        if !classes.is_empty() {
            file_refusals.append(&mut refusals);
        }
        for c in &classes {
            self.plain_class(file, &module, c, &names, &bound, &state, &stateful, &mut file_refusals);
        }
        for (range, code, message) in file_refusals {
            let at = self.loc(file, range.start());
            self.diag(code, at, message, None);
        }
        if !has_module {
            return;
        }
        if spec.actions.is_empty() && refusals.is_empty() {
            refusals.push((Default::default(), "no-actions", format!("{name} has no function that uses a variable it changes")));
        }
        for (range, code, message) in refusals {
            let at = self.loc(file, range.start());
            self.diag(code, at, message, unit.clone());
        }
        let checked =
            |kinds: &[ClauseKind]| spec.clauses.iter().filter(|c| kinds.contains(&c.kind)).map(|c| c.name.clone()).collect::<Vec<_>>();
        let invariants = checked(&[ClauseKind::Invariant, ClauseKind::ActionInvariant]);
        let properties = checked(&[ClauseKind::Property]);
        self.program.models.push(Model {
            name: name.clone(),
            loc: loc.clone(),
            unit: Some(Unit::Spec(module.clone())),
            actions: spec.actions.iter().map(|a| a.name.clone()).collect(),
            invariants,
            properties,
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
