//! A module without Temporal Typing as a specification (docs/plain.md): its
//! module variables are the state, its functions that use them the actions.

use std::collections::{BTreeMap, BTreeSet};

use ruff_python_ast::visitor::transformer::{
    Transformer, walk_expr as transform_expr, walk_pattern as transform_pattern, walk_stmt as transform_stmt,
};
use ruff_python_ast::visitor::{Visitor, walk_comprehension, walk_expr, walk_pattern, walk_stmt};
use ruff_python_ast::{self as ast, Expr, Stmt};
use ruff_text_size::{Ranged, TextRange};

use super::{MUTATORS, Reader, docstring_dropped, is_main, type_domain};
use crate::ir::*;

mod annotations;
mod domain;
mod library;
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
    /// Where each of those names, and `global` ones, is first written.
    writes: BTreeMap<String, TextRange>,
    /// Names bound by a comprehension or a lambda.
    inner: BTreeSet<String>,
    /// Names bound by a `match`/`case` pattern.
    pattern_bound: Vec<(TextRange, String)>,
    /// What it does that no reading of the module's names covers.
    hidden: Vec<(TextRange, &'static str)>,
}

fn pattern_bound_id(p: &ast::Pattern) -> Option<&ast::Identifier> {
    match p {
        ast::Pattern::MatchAs(m) => m.name.as_ref(),
        ast::Pattern::MatchStar(m) => m.name.as_ref(),
        ast::Pattern::MatchMapping(m) => m.rest(),
        _ => None,
    }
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
                self.writes.entry(n.id.to_string()).or_insert(n.range);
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
                self.writes.entry(n.id.to_string()).or_insert(n.range);
            }
            e => self.root(e),
        }
    }
}

impl<'a> Visitor<'a> for Uses {
    fn visit_stmt(&mut self, s: &'a Stmt) {
        match s {
            Stmt::Global(g) => {
                for n in &g.names {
                    self.global.insert(n.id.to_string());
                    self.writes.entry(n.id.to_string()).or_insert(n.range);
                }
            }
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

    fn visit_pattern(&mut self, p: &'a ast::Pattern) {
        if let Some(n) = pattern_bound_id(p) {
            self.assigned.insert(n.id.to_string());
            self.pattern_bound.push((n.range, n.id.to_string()));
        }
        walk_pattern(self, p);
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

    fn visit_pattern(&mut self, p: &'a ast::Pattern) {
        if let Some(n) = pattern_bound_id(p) {
            if n.id.as_str() == "self" {
                self.hidden.push((n.range, "self cannot be reassigned"));
            } else {
                self.assigned.insert(n.id.to_string());
            }
        }
        walk_pattern(self, p);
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

/// A class method preserved so module objects can inline calls to it.
struct PlainMethod {
    name: String,
    params: Vec<String>,
    locals: BTreeSet<String>,
    body: Vec<Stmt>,
    self_written: BTreeSet<String>,
    has_return_value: bool,
    /// Names it takes from the module, which a caller's own must not hide.
    free: BTreeSet<String>,
    keyword_only: bool,
}

/// Parsed structure of a plain class, shared by standalone class models and
/// module-level object instances (`bank = Bank()`).
struct PlainClass {
    name: String,
    qualname: String,
    loc: Loc,
    range: TextRange,
    variables: Vec<Field>,
    constants: Vec<Field>,
    model_consts: Vec<(String, Value)>,
    operators: Vec<Operator>,
    actions: Vec<Action>,
    domains: Vec<(String, Vec<Value>)>,
    raw_methods: Vec<PlainMethod>,
    has_public_methods: bool,
    frozen: bool,
    structural_refusals: Vec<(TextRange, &'static str, String)>,
    standalone_refusals: Vec<(TextRange, &'static str, String)>,
}

/// Mangled names for one module-level object instance (`obj = Cls()`).
struct ObjectInfo {
    attrs: BTreeMap<String, String>,
    consts: BTreeMap<String, String>,
    ops: BTreeMap<String, String>,
    methods: BTreeMap<String, usize>,
    frozen: bool,
    cls_idx: usize,
}

fn fresh_name(taken: &mut BTreeSet<String>, base: String) -> String {
    let mut name = base.clone();
    let mut i = 1;
    while !taken.insert(name.clone()) {
        name = format!("{base}_{i}");
        i += 1;
    }
    name
}

fn ctor_call(e: &Expr, defined_classes: &BTreeSet<String>) -> Option<String> {
    let Expr::Call(c) = e else { return None };
    if !c.arguments.is_empty() {
        return None;
    }
    let Expr::Name(n) = &*c.func else { return None };
    defined_classes.contains(n.id.as_str()).then(|| n.id.to_string())
}

fn make_self_attr(name: &str, range: TextRange, ctx: ast::ExprContext) -> Expr {
    let this = ast::ExprName { id: "self".into(), ctx: ast::ExprContext::Load, range, node_index: Default::default() };
    Expr::Attribute(ast::ExprAttribute {
        value: Box::new(Expr::Name(this)),
        attr: ast::Identifier::new(name.to_string(), range),
        ctx,
        range,
        node_index: Default::default(),
    })
}

fn has_return_value(body: &[Stmt]) -> bool {
    struct V(bool);
    impl<'a> Visitor<'a> for V {
        fn visit_stmt(&mut self, s: &'a Stmt) {
            if let Stmt::Return(r) = s
                && r.value.is_some()
            {
                self.0 = true;
            }
            if !matches!(s, Stmt::FunctionDef(_) | Stmt::ClassDef(_)) {
                walk_stmt(self, s);
            }
        }
    }
    let mut v = V(false);
    v.visit_body(body);
    v.0
}

fn has_any_return(body: &[Stmt]) -> bool {
    struct V(bool);
    impl<'a> Visitor<'a> for V {
        fn visit_stmt(&mut self, s: &'a Stmt) {
            if matches!(s, Stmt::Return(_)) {
                self.0 = true;
            }
            if !matches!(s, Stmt::FunctionDef(_) | Stmt::ClassDef(_)) {
                walk_stmt(self, s);
            }
        }
    }
    let mut v = V(false);
    v.visit_body(body);
    v.0
}

/// Convert leading `if cond: return` guards into nested `if not (cond): rest`.
fn guard_to_if(stmts: &[Stmt]) -> Option<Vec<Stmt>> {
    let Some((first, rest)) = stmts.split_first() else { return Some(Vec::new()) };
    if let Stmt::If(i) = first
        && i.elif_else_clauses.is_empty()
        && matches!(&i.body[..], [Stmt::Return(r)] if r.value.is_none())
    {
        if has_any_return(std::slice::from_ref(first)) && matches!(&*i.test, Expr::Named(_)) {
            return None;
        }
        let body = guard_to_if(rest)?;
        if body.is_empty() {
            // keep the test evaluated in case it can fail at runtime
            return Some(vec![Stmt::If(ast::StmtIf {
                test: i.test.clone(),
                body: vec![Stmt::Pass(ast::StmtPass { range: i.range, node_index: Default::default() })].into(),
                elif_else_clauses: Vec::new(),
                range: i.range,
                node_index: Default::default(),
            })]);
        }
        let neg = Expr::UnaryOp(ast::ExprUnaryOp {
            op: ast::UnaryOp::Not,
            operand: i.test.clone(),
            range: i.test.range(),
            node_index: Default::default(),
        });
        return Some(vec![Stmt::If(ast::StmtIf {
            test: Box::new(neg),
            body: body.into(),
            elif_else_clauses: Vec::new(),
            range: i.range,
            node_index: Default::default(),
        })]);
    }
    if has_any_return(std::slice::from_ref(first)) {
        return None;
    }
    let mut out = vec![first.clone()];
    out.extend(guard_to_if(rest)?);
    Some(out)
}

/// Rewrite `self.<attr>` and `self.<helper>(...)` using an object's mangled names.
struct RewriteSelf<'a> {
    attrs: &'a BTreeMap<String, String>,
    consts: &'a BTreeMap<String, String>,
    ops: &'a BTreeMap<String, String>,
}

impl Transformer for RewriteSelf<'_> {
    fn visit_stmt(&self, s: &mut Stmt) {
        if let Stmt::Raise(r) = s {
            let no = Expr::BooleanLiteral(ast::ExprBooleanLiteral { value: false, range: r.range, node_index: Default::default() });
            *s = Stmt::Assert(ast::StmtAssert { test: Box::new(no), msg: None, range: r.range, node_index: Default::default() });
            return;
        }
        transform_stmt(self, s);
    }

    fn visit_expr(&self, e: &mut Expr) {
        match e {
            Expr::Call(c) => {
                if let Expr::Attribute(a) = &*c.func
                    && is_self(&a.value)
                    && let Some(op_name) = self.ops.get(a.attr.id.as_str())
                {
                    for arg in &mut c.arguments.args {
                        self.visit_expr(arg);
                    }
                    for kw in &mut c.arguments.keywords {
                        self.visit_expr(&mut kw.value);
                    }
                    *c.func = make_self_attr(op_name, a.range, a.ctx);
                    return;
                }
            }
            Expr::Attribute(a) if is_self(&a.value) => {
                if let Some(mangled) = self.attrs.get(a.attr.id.as_str()).or_else(|| self.consts.get(a.attr.id.as_str())) {
                    *e = make_self_attr(mangled, a.range, a.ctx);
                    return;
                }
            }
            _ => {}
        }
        transform_expr(self, e);
    }
}

/// Rename an inlined method's parameters and local variables to avoid clashes.
struct RenameLocals<'a> {
    names: &'a BTreeSet<String>,
    prefix: &'a str,
}

impl Transformer for RenameLocals<'_> {
    fn visit_expr(&self, e: &mut Expr) {
        if let Expr::Name(n) = e
            && self.names.contains(n.id.as_str())
        {
            n.id = format!("{}{}", self.prefix, n.id).into();
            return;
        }
        transform_expr(self, e);
    }

    fn visit_pattern(&self, p: &mut ast::Pattern) {
        match p {
            ast::Pattern::MatchAs(m) => {
                if let Some(n) = &mut m.name
                    && self.names.contains(n.id.as_str())
                {
                    n.id = format!("{}{}", self.prefix, n.id).into();
                }
            }
            ast::Pattern::MatchStar(m) => {
                if let Some(n) = &mut m.name
                    && self.names.contains(n.id.as_str())
                {
                    n.id = format!("{}{}", self.prefix, n.id).into();
                }
            }
            ast::Pattern::MatchMapping(m) => {
                for item in &mut m.items {
                    if let ast::MappingPatternItem::Rest(n) = item
                        && self.names.contains(n.id.as_str())
                    {
                        n.id = format!("{}{}", self.prefix, n.id).into();
                    }
                }
            }
            _ => {}
        }
        transform_pattern(self, p);
    }
}

/// What a module function does with module-level objects (`obj.attr`, `obj.m()`).
struct ObjUses<'a> {
    objs: &'a BTreeSet<String>,
    read: BTreeSet<(String, String)>,
    written: BTreeSet<(String, String)>,
    called: Vec<(String, String, TextRange, bool)>,
    stmt_call: Option<TextRange>,
    hidden: Vec<(TextRange, String)>,
}

impl<'a> ObjUses<'a> {
    fn of(d: &ast::StmtFunctionDef, objs: &'a BTreeSet<String>) -> ObjUses<'a> {
        let mut uses =
            ObjUses { objs, read: BTreeSet::new(), written: BTreeSet::new(), called: Vec::new(), stmt_call: None, hidden: Vec::new() };
        if !objs.is_empty() {
            uses.visit_body(&d.body);
        }
        uses
    }

    fn root(&mut self, e: &Expr) {
        match e {
            Expr::Attribute(a)
                if let Expr::Name(o) = &*a.value
                    && self.objs.contains(o.id.as_str()) =>
            {
                self.written.insert((o.id.to_string(), a.attr.id.to_string()));
            }
            Expr::Attribute(a) => self.root(&a.value),
            Expr::Subscript(s) => self.root(&s.value),
            Expr::Name(n) if self.objs.contains(n.id.as_str()) => {
                self.hidden.push((n.range, format!("{} is only used as {}.name", n.id, n.id)));
            }
            _ => {}
        }
    }

    fn target(&mut self, e: &Expr) {
        match e {
            Expr::Tuple(t) => t.elts.iter().for_each(|e| self.target(e)),
            Expr::List(l) => l.elts.iter().for_each(|e| self.target(e)),
            Expr::Starred(s) => self.target(&s.value),
            Expr::Name(n) if self.objs.contains(n.id.as_str()) => {
                self.hidden.push((n.range, format!("cannot rebind module object {}", n.id)));
            }
            e => self.root(e),
        }
    }
}

impl<'a> Visitor<'a> for ObjUses<'_> {
    fn visit_stmt(&mut self, s: &'a Stmt) {
        match s {
            Stmt::Expr(e) => {
                if let Expr::Call(c) = &*e.value {
                    let prev = self.stmt_call;
                    self.stmt_call = Some(c.range());
                    self.visit_expr(&e.value);
                    self.stmt_call = prev;
                    return;
                }
            }
            Stmt::Assign(a) => a.targets.iter().for_each(|t| self.target(t)),
            Stmt::AugAssign(a) => self.target(&a.target),
            Stmt::AnnAssign(a) => self.target(&a.target),
            Stmt::Delete(d) => {
                for t in &d.targets {
                    if let Expr::Attribute(a) = t
                        && let Expr::Name(o) = &*a.value
                        && self.objs.contains(o.id.as_str())
                    {
                        self.hidden.push((t.range(), format!("deleting an attribute of {} is not supported", o.id)));
                    }
                    self.target(t);
                }
            }
            Stmt::For(f) => self.target(&f.target),
            _ => {}
        }
        walk_stmt(self, s);
    }

    fn visit_expr(&mut self, e: &'a Expr) {
        let is_stmt = self.stmt_call == Some(e.range());
        let prev = self.stmt_call;
        self.stmt_call = None;
        match e {
            Expr::Call(c) => {
                if let Expr::Attribute(a) = &*c.func {
                    if let Expr::Name(o) = &*a.value
                        && self.objs.contains(o.id.as_str())
                    {
                        self.called.push((o.id.to_string(), a.attr.id.to_string(), c.range(), is_stmt));
                        self.visit_arguments(&c.arguments);
                        self.stmt_call = prev;
                        return;
                    }
                    if MUTATORS.contains(&a.attr.id.as_str()) {
                        self.root(&a.value);
                    }
                }
            }
            Expr::Attribute(a)
                if let Expr::Name(o) = &*a.value
                    && self.objs.contains(o.id.as_str()) =>
            {
                self.read.insert((o.id.to_string(), a.attr.id.to_string()));
                self.stmt_call = prev;
                return;
            }
            Expr::Name(n) if self.objs.contains(n.id.as_str()) => {
                self.hidden.push((n.range, format!("{} is only used as {}.name", n.id, n.id)));
                self.stmt_call = prev;
                return;
            }
            _ => {}
        }
        walk_expr(self, e);
        self.stmt_call = prev;
    }

    fn visit_pattern(&mut self, p: &'a ast::Pattern) {
        if let Some(n) = pattern_bound_id(p)
            && self.objs.contains(n.id.as_str())
        {
            self.hidden.push((n.range, format!("cannot rebind module object {}", n.id)));
        }
        walk_pattern(self, p);
    }
}

fn rewrite_obj_pattern(
    p: &mut ast::Pattern,
    objects: &BTreeMap<String, ObjectInfo>,
    local_objs: &BTreeSet<String>,
    refusals: &mut Vec<(TextRange, &'static str, String)>,
) {
    match p {
        ast::Pattern::MatchValue(v) => rewrite_obj_expr(&mut v.value, objects, local_objs, refusals),
        ast::Pattern::MatchSequence(s) => {
            for pat in &mut s.patterns {
                rewrite_obj_pattern(pat, objects, local_objs, refusals);
            }
        }
        ast::Pattern::MatchMapping(m) => {
            for item in &mut m.items {
                if let ast::MappingPatternItem::KeyPatternPair { key, pattern } = item {
                    rewrite_obj_expr(key, objects, local_objs, refusals);
                    rewrite_obj_pattern(pattern, objects, local_objs, refusals);
                }
            }
        }
        ast::Pattern::MatchAs(a) => {
            if let Some(pat) = &mut a.pattern {
                rewrite_obj_pattern(pat, objects, local_objs, refusals);
            }
        }
        ast::Pattern::MatchOr(o) => {
            for pat in &mut o.patterns {
                rewrite_obj_pattern(pat, objects, local_objs, refusals);
            }
        }
        ast::Pattern::MatchClass(c) => {
            rewrite_obj_expr(&mut c.cls, objects, local_objs, refusals);
            for item in &mut c.arguments.items {
                match item {
                    ast::PatternOrKeyword::Pattern(pat) => rewrite_obj_pattern(pat, objects, local_objs, refusals),
                    ast::PatternOrKeyword::Keyword(kw) => rewrite_obj_pattern(&mut kw.pattern, objects, local_objs, refusals),
                }
            }
        }
        ast::Pattern::MatchSingleton(_) | ast::Pattern::MatchStar(_) => {}
    }
}

/// Rewrite `obj.attr` and `obj.helper(...)` inside an expression.
fn rewrite_obj_expr(
    e: &mut Expr,
    objects: &BTreeMap<String, ObjectInfo>,
    local_objs: &BTreeSet<String>,
    refusals: &mut Vec<(TextRange, &'static str, String)>,
) {
    struct R<'a> {
        objects: &'a BTreeMap<String, ObjectInfo>,
        local_objs: &'a BTreeSet<String>,
        refusals: std::cell::RefCell<&'a mut Vec<(TextRange, &'static str, String)>>,
    }
    impl Transformer for R<'_> {
        fn visit_expr(&self, e: &mut Expr) {
            match e {
                Expr::Call(c) => {
                    if let Expr::Attribute(a) = &*c.func
                        && let Expr::Name(o) = &*a.value
                        && !self.local_objs.contains(o.id.as_str())
                        && let Some(info) = self.objects.get(o.id.as_str())
                    {
                        let obj = o.id.as_str();
                        let attr = a.attr.id.as_str();
                        if let Some(op_name) = info.ops.get(attr) {
                            for arg in &mut c.arguments.args {
                                self.visit_expr(arg);
                            }
                            for kw in &mut c.arguments.keywords {
                                self.visit_expr(&mut kw.value);
                            }
                            *c.func = make_self_attr(op_name, a.range, a.ctx);
                            return;
                        }
                        if info.methods.contains_key(attr) {
                            self.refusals.borrow_mut().push((c.range(), "unsupported", format!("call {obj}.{attr} as a statement")));
                            return;
                        }
                    }
                }
                Expr::Attribute(a)
                    if let Expr::Name(o) = &*a.value
                        && !self.local_objs.contains(o.id.as_str())
                        && let Some(info) = self.objects.get(o.id.as_str()) =>
                {
                    let obj = o.id.as_str();
                    let attr = a.attr.id.as_str();
                    if let Some(mangled) = info.attrs.get(attr).or_else(|| info.consts.get(attr)) {
                        *e = make_self_attr(mangled, a.range, a.ctx);
                        return;
                    }
                    if info.methods.contains_key(attr) {
                        self.refusals.borrow_mut().push((a.range, "unsupported", format!("cannot read method {obj}.{attr} as a value")));
                        return;
                    }
                }
                _ => {}
            }
            transform_expr(self, e);
        }
    }
    let r = R { objects, local_objs, refusals: std::cell::RefCell::new(refusals) };
    r.visit_expr(e);
}

/// Rewrite object attribute accesses and inline statement method calls in a
/// module action body, collecting every mangled state field the calls write.
#[allow(clippy::too_many_arguments)]
fn rewrite_objects_body(
    stmts: &mut Vec<Stmt>,
    in_tail: bool,
    objects: &BTreeMap<String, ObjectInfo>,
    classes: &[PlainClass],
    local_objs: &BTreeSet<String>,
    caller: &BTreeSet<String>,
    looped: bool,
    counter: &mut usize,
    writes: &mut BTreeSet<String>,
    refusals: &mut Vec<(TextRange, &'static str, String)>,
) {
    let original = std::mem::take(stmts);
    let len = original.len();
    for (idx, mut s) in original.into_iter().enumerate() {
        let stmt_tail = in_tail && idx + 1 == len;
        if let Stmt::Expr(ref e) = s
            && let Expr::Call(c) = &*e.value
            && let Expr::Attribute(a) = &*c.func
            && let Expr::Name(o) = &*a.value
            && !local_objs.contains(o.id.as_str())
            && let Some(info) = objects.get(o.id.as_str())
            && let Some(&midx) = info.methods.get(a.attr.id.as_str())
        {
            let obj = o.id.as_str();
            let method = &classes[info.cls_idx].raw_methods[midx];
            let call_range = c.range();
            if !c.arguments.keywords.is_empty() {
                refusals.push((call_range, "unsupported", format!("{obj}.{}: keyword arguments are not supported", method.name)));
                continue;
            }
            if c.arguments.args.len() != method.params.len() {
                refusals.push((call_range, "bad-arity", format!("{obj}.{} takes {} arguments", method.name, method.params.len())));
                continue;
            }
            if method.has_return_value {
                refusals.push((call_range, "unsupported", "a value computed and thrown away is not supported".into()));
                continue;
            }
            // the body is read as the caller's, so it must mean there what it means here
            if method.keyword_only {
                refusals.push((call_range, "unsupported", format!("{obj}.{}: keyword-only parameters are not supported", method.name)));
                continue;
            }
            if let Some(n) = method.free.iter().find(|n| caller.contains(*n)) {
                let message = format!("{obj}.{} reads {n}, which its caller binds: rename one", method.name);
                refusals.push((call_range, "unsupported", message));
                continue;
            }
            if looped && !method.locals.is_empty() {
                let message = format!("{obj}.{} has local variables: calling it in a loop is not supported", method.name);
                refusals.push((call_range, "unsupported", message));
                continue;
            }
            for attr in &method.self_written {
                if let Some(mangled) = info.attrs.get(attr) {
                    writes.insert(mangled.clone());
                }
            }
            *counter += 1;
            let prefix = format!("__m{counter}_");
            for (param, arg) in method.params.iter().zip(c.arguments.args.iter()) {
                let mut val = arg.clone();
                rewrite_obj_expr(&mut val, objects, local_objs, refusals);
                let target = Expr::Name(ast::ExprName {
                    id: format!("{prefix}{param}").into(),
                    ctx: ast::ExprContext::Store,
                    range: call_range,
                    node_index: Default::default(),
                });
                stmts.push(Stmt::Assign(ast::StmtAssign {
                    targets: vec![target],
                    value: Box::new(val),
                    range: call_range,
                    node_index: Default::default(),
                }));
            }
            let mut body = method.body.clone();
            let mut rename: BTreeSet<String> = method.params.iter().cloned().collect();
            rename.extend(method.locals.iter().cloned());
            RenameLocals { names: &rename, prefix: &prefix }.visit_body(&mut body);
            RewriteSelf { attrs: &info.attrs, consts: &info.consts, ops: &info.ops }.visit_body(&mut body);
            if stmt_tail || !has_any_return(&body) {
                stmts.extend(body);
            } else if let Some(converted) = guard_to_if(&body) {
                stmts.extend(converted);
            } else {
                let message = format!("early return inside a non-tail call to {obj}.{} is not supported", method.name);
                refusals.push((call_range, "unsupported", message));
            }
            continue;
        }
        macro_rules! rewrite_sub {
            ($b:expr, $tail:expr, $looped:expr) => {{
                let mut v: Vec<Stmt> = std::mem::take($b).into_iter().collect();
                rewrite_objects_body(&mut v, $tail, objects, classes, local_objs, caller, $looped, counter, writes, refusals);
                *$b = v.into();
            }};
        }
        match &mut s {
            Stmt::If(i) => {
                rewrite_obj_expr(&mut i.test, objects, local_objs, refusals);
                rewrite_sub!(&mut i.body, stmt_tail, looped);
                for clause in &mut i.elif_else_clauses {
                    if let Some(t) = &mut clause.test {
                        rewrite_obj_expr(t, objects, local_objs, refusals);
                    }
                    rewrite_sub!(&mut clause.body, stmt_tail, looped);
                }
            }
            Stmt::For(f) => {
                rewrite_obj_expr(&mut f.iter, objects, local_objs, refusals);
                rewrite_sub!(&mut f.body, false, true);
                rewrite_sub!(&mut f.orelse, stmt_tail, looped);
            }
            Stmt::While(w) => {
                rewrite_obj_expr(&mut w.test, objects, local_objs, refusals);
                rewrite_sub!(&mut w.body, false, true);
                rewrite_sub!(&mut w.orelse, stmt_tail, looped);
            }
            Stmt::Assign(a) => {
                for t in &mut a.targets {
                    rewrite_obj_expr(t, objects, local_objs, refusals);
                }
                rewrite_obj_expr(&mut a.value, objects, local_objs, refusals);
            }
            Stmt::AugAssign(a) => {
                rewrite_obj_expr(&mut a.target, objects, local_objs, refusals);
                rewrite_obj_expr(&mut a.value, objects, local_objs, refusals);
            }
            Stmt::AnnAssign(a) => {
                rewrite_obj_expr(&mut a.target, objects, local_objs, refusals);
                if let Some(v) = &mut a.value {
                    rewrite_obj_expr(v, objects, local_objs, refusals);
                }
            }
            Stmt::Delete(d) => {
                for t in &mut d.targets {
                    rewrite_obj_expr(t, objects, local_objs, refusals);
                }
            }
            Stmt::Assert(a) => {
                rewrite_obj_expr(&mut a.test, objects, local_objs, refusals);
                if let Some(m) = &mut a.msg {
                    rewrite_obj_expr(m, objects, local_objs, refusals);
                }
            }
            Stmt::Return(r) => {
                if let Some(v) = &mut r.value {
                    rewrite_obj_expr(v, objects, local_objs, refusals);
                }
            }
            Stmt::Expr(e) => {
                rewrite_obj_expr(&mut e.value, objects, local_objs, refusals);
            }
            Stmt::Raise(r) => {
                if let Some(v) = &mut r.exc {
                    rewrite_obj_expr(v, objects, local_objs, refusals);
                }
            }
            Stmt::Match(m) => {
                rewrite_obj_expr(&mut m.subject, objects, local_objs, refusals);
                for c in &mut m.cases {
                    rewrite_obj_pattern(&mut c.pattern, objects, local_objs, refusals);
                    if let Some(g) = &mut c.guard {
                        rewrite_obj_expr(g, objects, local_objs, refusals);
                    }
                    rewrite_sub!(&mut c.body, stmt_tail, looped);
                }
            }
            _ => {}
        }
        stmts.push(s);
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
/// no call but of an empty collection or a plain dataclass constructor.
fn inert(e: &Expr, records: &BTreeSet<String>) -> bool {
    struct Calls<'a> {
        records: &'a BTreeSet<String>,
        impure: bool,
    }
    impl<'a> Visitor<'a> for Calls<'_> {
        fn visit_expr(&mut self, e: &'a Expr) {
            match e {
                Expr::Call(c) if empty(c) => {}
                Expr::Call(c)
                    if matches!(&*c.func, Expr::Name(n) if self.records.contains(n.id.as_str()))
                        && !c.arguments.args.iter().any(|a| matches!(a, Expr::Starred(_)))
                        && c.arguments.keywords.iter().all(|k| k.arg.is_some()) =>
                {
                    for a in &c.arguments.args {
                        self.visit_expr(a);
                    }
                    for kw in &c.arguments.keywords {
                        self.visit_expr(&kw.value);
                    }
                }
                Expr::Call(_) | Expr::Named(_) | Expr::Await(_) | Expr::Yield(_) | Expr::YieldFrom(_) => self.impure = true,
                _ => walk_expr(self, e),
            }
        }
    }
    let mut calls = Calls { records, impure: false };
    calls.visit_expr(e);
    !calls.impure
}

/// `set()`, `list()`, `dict()` and `frozenset()`.
fn empty(c: &ast::ExprCall) -> bool {
    c.arguments.is_empty() && matches!(&*c.func, Expr::Name(n) if matches!(n.id.as_str(), "set" | "list" | "dict" | "frozenset"))
}

/// Canonical comparison key for Python enum member values (`False == 0`, `True == 1`).
#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum EnumKey {
    Num(i64),
    Str(String),
    None,
    Enum(String, String),
    Tuple(Vec<EnumKey>),
    List(Vec<EnumKey>),
    Set(Vec<EnumKey>),
    Dict(Vec<(EnumKey, EnumKey)>),
    Record(String, Vec<(String, EnumKey)>),
}

fn enum_value_key(v: &Value) -> EnumKey {
    match v {
        Value::Bool(b) => EnumKey::Num(i64::from(*b)),
        Value::Int(i) => EnumKey::Num(*i),
        Value::Str(s) => EnumKey::Str(s.clone()),
        Value::None => EnumKey::None,
        Value::Model { sort, name } | Value::Enum { sort, name } => EnumKey::Enum(sort.clone(), name.clone()),
        Value::Tuple(xs) => EnumKey::Tuple(xs.iter().map(enum_value_key).collect()),
        Value::List(xs) => EnumKey::List(xs.iter().map(enum_value_key).collect()),
        Value::Set(xs) => EnumKey::Set(xs.iter().map(enum_value_key).collect()),
        Value::Dict(kvs) => EnumKey::Dict(kvs.iter().map(|(k, x)| (enum_value_key(k), enum_value_key(x))).collect()),
        Value::Record { name, fields, .. } => {
            EnumKey::Record(name.clone(), fields.iter().map(|(k, x)| (k.clone(), enum_value_key(x))).collect())
        }
    }
}

/// Whether a value is written out, so that nothing else holds it; `whole`
/// where nothing can change it either.
fn written(e: &Expr, whole: bool, enums: &BTreeSet<String>, records: &BTreeMap<String, bool>) -> bool {
    let all = |xs: &[Expr]| xs.iter().all(|x| written(x, whole, enums, records));
    match e {
        Expr::NumberLiteral(_) | Expr::BooleanLiteral(_) | Expr::NoneLiteral(_) | Expr::StringLiteral(_) => true,
        Expr::Attribute(a) => matches!(&*a.value, Expr::Name(n) if enums.contains(n.id.as_str())),
        Expr::UnaryOp(u) => written(&u.operand, whole, enums, records),
        Expr::Tuple(t) => all(&t.elts),
        Expr::List(l) => !whole && all(&l.elts),
        Expr::Set(s) => !whole && all(&s.elts),
        Expr::Dict(d) => {
            !whole
                && d.items
                    .iter()
                    .all(|i| i.key.as_ref().is_some_and(|k| written(k, true, enums, records)) && written(&i.value, false, enums, records))
        }
        Expr::Call(c) => {
            if empty(c) && (!whole || matches!(&*c.func, Expr::Name(n) if n.id.as_str() == "frozenset")) {
                return true;
            }
            if let Expr::Name(n) = &*c.func
                && let Some(&immut) = records.get(n.id.as_str())
                && (!whole || immut)
                && !c.arguments.args.iter().any(|a| matches!(a, Expr::Starred(_)))
                && c.arguments.keywords.iter().all(|k| k.arg.is_some())
            {
                return c.arguments.args.iter().all(|a| written(a, whole, enums, records))
                    && c.arguments.keywords.iter().all(|kw| written(&kw.value, whole, enums, records));
            }
            false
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
        Value::Enum { sort, .. } => Type::Enum(sort.clone()),
        Value::Record { name, .. } => Type::Record(name.clone()),
        Value::Tuple(xs) => Type::Seq { elem: Box::new(one(&mut xs.iter())?), list: false },
        Value::List(xs) => Type::Seq { elem: Box::new(one(&mut xs.iter())?), list: true },
        Value::Set(xs) => Type::Set { elem: Box::new(one(&mut xs.iter())?), frozen: false },
        Value::Dict(kvs) => Type::Dict(Box::new(one(&mut kvs.iter().map(|kv| &kv.0))?), Box::new(one(&mut kvs.iter().map(|kv| &kv.1))?)),
        Value::None | Value::Model { .. } => return None,
    })
}

/// A parameter of integers, strings, or members of one enum written out is
/// used as one in the body, as `k + 1`; its domain is still the values written.
fn widened(ty: Type) -> Type {
    match ty {
        Type::Literal(ref values) if values.iter().all(|v| matches!(v, Value::Int(_))) => Type::Int,
        Type::Literal(ref values) if values.iter().all(|v| matches!(v, Value::Str(_))) => Type::Str,
        Type::Literal(ref values) => {
            if let Some(Value::Enum { sort, .. }) = values.first()
                && values.iter().all(|v| matches!(v, Value::Enum { sort: s, .. } if s == sort))
            {
                Type::Enum(sort.clone())
            } else {
                ty
            }
        }
        Type::Union(ps) => Type::Union(ps.into_iter().map(widened).collect()),
        _ => ty,
    }
}

impl Reader {
    fn is_auto_call(&self, file: usize, e: &Expr) -> bool {
        let Expr::Call(c) = e else { return false };
        c.arguments.is_empty() && self.enum_lib(file, &c.func).as_deref() == Some("auto")
    }

    fn parse_dataclass_decorator(&self, file: usize, c: &ast::StmtClassDef) -> Option<Result<bool, (TextRange, String)>> {
        let has_dc = c.decorator_list.iter().any(|d| {
            let named = match &d.expression {
                Expr::Call(call) => &*call.func,
                e => e,
            };
            self.dataclass_lib(file, named).as_deref() == Some("dataclass")
        });
        if !has_dc {
            return None;
        }
        let cls_name = c.name.id.as_str();
        if c.decorator_list.len() != 1 {
            return Some(Err((c.name.range, format!("{cls_name}: only @dataclass is supported on a class"))));
        }
        let dec = &c.decorator_list[0].expression;
        let Expr::Call(call) = dec else { return Some(Ok(false)) };
        if !call.arguments.args.is_empty() {
            return Some(Err((call.range(), format!("{cls_name}: @dataclass takes keyword arguments only"))));
        }
        let mut frozen = false;
        for kw in &call.arguments.keywords {
            let Some(arg) = kw.arg.as_ref() else {
                return Some(Err((kw.value.range(), format!("{cls_name}: **kwargs in @dataclass is not supported"))));
            };
            let Expr::BooleanLiteral(b) = &kw.value else {
                return Some(Err((kw.value.range(), format!("{cls_name}: @dataclass({arg}=...) expects True or False"))));
            };
            match (arg.id.as_str(), b.value) {
                ("frozen", v) => frozen = v,
                ("eq", true) | ("repr", _) | ("order", false) | ("init", true) | ("slots", false) | ("kw_only", false) => {}
                (other, v) => {
                    return Some(Err((kw.range(), format!("{cls_name}: @dataclass({other}={v}) is not supported"))));
                }
            }
        }
        Some(Ok(frozen))
    }

    fn parse_dataclass_field_default(
        &self,
        file: usize,
        expr: &Expr,
        enums: &BTreeSet<String>,
        records: &BTreeMap<String, bool>,
    ) -> Result<Expr, (TextRange, String)> {
        if let Expr::Call(c) = expr
            && self.dataclass_lib(file, &c.func).as_deref() == Some("field")
        {
            if !c.arguments.args.is_empty() {
                return Err((c.range(), "field() takes keyword arguments only".into()));
            }
            let mut default_expr: Option<Expr> = None;
            let mut factory_expr: Option<Expr> = None;
            for kw in &c.arguments.keywords {
                let Some(arg) = kw.arg.as_ref() else {
                    return Err((kw.value.range(), "**kwargs in field() is not supported".into()));
                };
                match arg.id.as_str() {
                    "default" => {
                        if !written(&kw.value, true, enums, records) {
                            return Err((kw.value.range(), "field(default=...) must be an immutable literal".into()));
                        }
                        default_expr = Some(kw.value.clone());
                    }
                    "default_factory" => {
                        let Expr::Name(n) = &kw.value else {
                            return Err((kw.value.range(), "field(default_factory=...) supports list, set, dict, or frozenset".into()));
                        };
                        if !matches!(n.id.as_str(), "list" | "set" | "dict" | "frozenset") {
                            return Err((kw.value.range(), "field(default_factory=...) supports list, set, dict, or frozenset".into()));
                        }
                        factory_expr = Some(Expr::Call(ast::ExprCall {
                            func: Box::new(kw.value.clone()),
                            arguments: ast::Arguments {
                                args: Default::default(),
                                keywords: Default::default(),
                                range: kw.value.range(),
                                node_index: Default::default(),
                            },
                            range_start: kw.value.range().start(),
                            node_index: Default::default(),
                        }));
                    }
                    other => {
                        return Err((kw.range(), format!("field({other}=...) is not supported")));
                    }
                }
            }
            return match (default_expr, factory_expr) {
                (Some(d), None) => Ok(d),
                (None, Some(f)) => Ok(f),
                _ => Err((c.range(), "field() requires either default= or default_factory=".into())),
            };
        }
        if !written(expr, true, enums, records) {
            return Err((expr.range(), "dataclass field default must be immutable; use field(default_factory=...)".into()));
        }
        Ok(expr.clone())
    }

    fn is_immutable_type(&self, file: usize, ty: &Type) -> bool {
        match ty.bare() {
            Type::Int | Type::Bool | Type::Str | Type::None | Type::Enum(_) | Type::Model(_) | Type::Literal(_) => true,
            Type::Seq { elem, list: false } => self.is_immutable_type(file, elem),
            Type::Set { elem, frozen: true } => self.is_immutable_type(file, elem),
            Type::Union(ps) => ps.iter().all(|p| self.is_immutable_type(file, p)),
            Type::Record(name) => self
                .program
                .record(&self.files[file].path, name)
                .is_some_and(|r| r.frozen && r.fields.iter().all(|f| self.is_immutable_type(file, &f.ty))),
            _ => false,
        }
    }

    fn record_immutability(&self, file: usize) -> BTreeMap<String, bool> {
        let path = &self.files[file].path;
        self.program
            .records
            .iter()
            .filter(|(p, _)| p == path)
            .map(|(_, r)| (r.name.clone(), r.frozen && r.fields.iter().all(|f| self.is_immutable_type(file, &f.ty))))
            .collect()
    }

    fn is_namedtuple_class(&self, file: usize, c: &ast::StmtClassDef) -> bool {
        c.arguments.as_ref().is_some_and(|args| args.args.iter().any(|b| self.typing(file, b).as_deref() == Some("NamedTuple")))
    }

    fn is_data_record(&self, file: usize, c: &ast::StmtClassDef) -> bool {
        (self.parse_dataclass_decorator(file, c).is_some() && !c.body.iter().any(|s| matches!(s, Stmt::FunctionDef(_))))
            || self.is_namedtuple_class(file, c)
    }

    /// Collect and validate plain data-only `@dataclass` and `NamedTuple`
    /// definitions before reading module globals so `Point(0, 0)` resolves as
    /// a value.
    pub(super) fn collect_plain_records(&mut self, file: usize) {
        let body = self.files[file].body.clone();
        let path = self.files[file].path.clone();
        let all_enums: BTreeSet<String> = self.program.enums.iter().filter(|(p, _, _)| p == &path).map(|(_, cls, _)| cls.clone()).collect();
        let mut seen_records = BTreeSet::new();
        let mut refusals: Vec<(TextRange, &'static str, String)> = Vec::new();

        for s in docstring_dropped(&body) {
            let Stmt::ClassDef(c) = s else { continue };
            let is_tuple = self.is_namedtuple_class(file, c);
            let dec = if is_tuple {
                None
            } else {
                let Some(d) = self.parse_dataclass_decorator(file, c) else { continue };
                if c.body.iter().any(|stmt| matches!(stmt, Stmt::FunctionDef(_))) {
                    continue;
                }
                Some(d)
            };
            let cls_name = c.name.id.to_string();
            if !seen_records.insert(cls_name.clone()) {
                continue;
            }
            let before = refusals.len();
            let frozen = if is_tuple {
                if !c.decorator_list.is_empty() {
                    refusals.push((c.name.range, "unsupported", format!("{cls_name}: decorators on NamedTuple are not supported")));
                }
                if cls_name.starts_with('_') {
                    refusals.push((c.name.range, "unsupported", format!("{cls_name}: private NamedTuple is not read yet")));
                }
                if c.type_params.is_some() {
                    refusals.push((c.name.range, "unsupported", format!("{cls_name}: generic NamedTuple is not read yet")));
                }
                let ok_bases = c.arguments.as_ref().is_some_and(|args| {
                    args.args.len() == 1 && args.keywords.is_empty() && self.typing(file, &args.args[0]).as_deref() == Some("NamedTuple")
                });
                if !ok_bases {
                    refusals.push((
                        c.name.range,
                        "unsupported",
                        format!("{cls_name}: NamedTuple with extra bases or keywords is not supported"),
                    ));
                }
                true
            } else {
                let f = match dec.unwrap() {
                    Ok(f) => f,
                    Err((range, msg)) => {
                        refusals.push((range, "unsupported", msg));
                        false
                    }
                };
                if cls_name.starts_with('_') {
                    refusals.push((c.name.range, "unsupported", format!("{cls_name}: private dataclasses are not read yet")));
                }
                if c.type_params.is_some() {
                    refusals.push((c.name.range, "unsupported", format!("{cls_name}: generic dataclasses are not read yet")));
                }
                if !plain_bases(c) {
                    refusals.push((c.name.range, "unsupported", format!("{cls_name}: dataclasses with bases are not read yet")));
                }
                f
            };
            let kind = if is_tuple { "NamedTuple" } else { "dataclass" };
            let immut = self.record_immutability(file);
            let mut fields: Vec<RecordField> = Vec::new();
            let mut seen_fields: BTreeSet<String> = BTreeSet::new();
            let mut saw_default = false;
            for stmt in docstring_dropped(&c.body) {
                match stmt {
                    Stmt::Pass(_) => {}
                    Stmt::Expr(e) if e.value.is_string_literal_expr() => {}
                    Stmt::FunctionDef(f) if is_tuple => {
                        refusals.push((f.range, "unsupported", format!("{cls_name}: NamedTuple methods are not supported")));
                    }
                    Stmt::AnnAssign(a) => {
                        let Expr::Name(n) = &*a.target else {
                            refusals.push((a.range, "unsupported", format!("{cls_name}: unsupported {kind} field")));
                            continue;
                        };
                        let fname = n.id.to_string();
                        if fname.starts_with('_') || !fname.is_ascii() {
                            refusals.push((
                                a.range,
                                "unsupported",
                                format!("{cls_name}.{fname}: private, dunder, or non-ASCII field names are not supported"),
                            ));
                            continue;
                        }
                        if !seen_fields.insert(fname.clone()) {
                            refusals.push((a.range, "unsupported", format!("{cls_name}.{fname} is defined twice")));
                            continue;
                        }
                        let ty = match self.ty(file, &a.annotation) {
                            Ok(ty) => ty,
                            Err(m) => {
                                refusals.push((a.annotation.range(), "unsupported", format!("{cls_name}.{fname}: {m}")));
                                continue;
                            }
                        };
                        let (default, value) = match a.value.as_deref() {
                            Some(raw) => {
                                saw_default = true;
                                let def_res = if is_tuple {
                                    if written(raw, true, &all_enums, &immut) {
                                        Ok(raw.clone())
                                    } else {
                                        Err((raw.range(), "default value must be an immutable literal".to_string()))
                                    }
                                } else {
                                    self.parse_dataclass_field_default(file, raw, &all_enums, &immut)
                                };
                                match def_res {
                                    Ok(def_expr) => match self.value(file, &def_expr) {
                                        Ok(val) => {
                                            if !ty.holds(&val) {
                                                let msg = format!("{cls_name}.{fname}: default value is not of its declared type");
                                                refusals.push((raw.range(), "unsupported", msg));
                                                continue;
                                            }
                                            (Some(def_expr), Some(val))
                                        }
                                        Err(m) => {
                                            refusals.push((raw.range(), "unsupported", format!("{cls_name}.{fname}: {m}")));
                                            continue;
                                        }
                                    },
                                    Err((range, msg)) => {
                                        refusals.push((range, "unsupported", format!("{cls_name}.{fname}: {msg}")));
                                        continue;
                                    }
                                }
                            }
                            None => {
                                if saw_default {
                                    let msg = format!("{cls_name}.{fname}: non-default field cannot follow default field");
                                    refusals.push((a.range, "unsupported", msg));
                                    continue;
                                }
                                (None, None)
                            }
                        };
                        fields.push(RecordField { name: fname, ty, default, value });
                    }
                    other => {
                        refusals.push((other.range(), "unsupported", format!("{cls_name}: unsupported statement in {kind} body")));
                    }
                }
            }
            if refusals.len() == before {
                self.program.records.push((path.clone(), RecordDef { name: cls_name, frozen, is_tuple, fields }));
            }
        }
        for (range, code, message) in refusals {
            let at = self.loc(file, range.start());
            self.diag(code, at, message, None);
        }
    }

    fn enum_domains(&self, file: usize) -> Vec<(String, Vec<Value>)> {
        let path = &self.files[file].path;
        self.program
            .enums
            .iter()
            .filter(|(p, _, _)| p == path)
            .map(|(_, cls, members)| (cls.clone(), members.iter().map(|m| Value::Enum { sort: cls.clone(), name: m.clone() }).collect()))
            .collect()
    }

    /// Collect and validate plain `class Color(Enum):` definitions before
    /// reading module globals so `Color.RED` resolves as a value.
    pub(super) fn collect_plain_enums(&mut self, file: usize) {
        let body = self.files[file].body.clone();
        let empty_enums = BTreeSet::new();
        let mut seen_enums = BTreeSet::new();
        let mut refusals: Vec<(TextRange, &'static str, String)> = Vec::new();
        let mut found: Vec<(String, Vec<String>)> = Vec::new();

        for s in docstring_dropped(&body) {
            let Stmt::ClassDef(c) = s else { continue };
            if !self.is_enum_class(file, c) {
                continue;
            }
            let cls_name = c.name.id.to_string();
            if !seen_enums.insert(cls_name.clone()) {
                continue;
            }
            let before = refusals.len();
            if cls_name.starts_with('_') {
                refusals.push((c.name.range, "unsupported", format!("{cls_name}: private enums are not read yet")));
            }
            if !c.decorator_list.is_empty() {
                refusals.push((c.name.range, "unsupported", format!("{cls_name}: decorated enums are not read yet")));
            }
            if c.type_params.is_some() {
                refusals.push((c.name.range, "unsupported", format!("{cls_name}: generic enums are not read yet")));
            }
            let mut members: Vec<String> = Vec::new();
            let mut seen_members: BTreeSet<String> = BTreeSet::new();
            let mut seen_keys: Vec<EnumKey> = Vec::new();
            let mut used_auto: Option<bool> = None;

            for stmt in docstring_dropped(&c.body) {
                let (member, value, range) = match stmt {
                    Stmt::Pass(_) => continue,
                    Stmt::Expr(e) if e.value.is_string_literal_expr() => continue,
                    Stmt::Assign(a) => match &a.targets[..] {
                        [Expr::Name(n)] => (n.id.to_string(), &*a.value, a.range),
                        _ => {
                            refusals.push((a.range, "unsupported", format!("{cls_name}: bind one enum member at a time")));
                            continue;
                        }
                    },
                    Stmt::AnnAssign(a) => match (&*a.target, a.value.as_deref()) {
                        (Expr::Name(n), Some(v)) => (n.id.to_string(), v, a.range),
                        _ => {
                            refusals.push((a.range, "unsupported", format!("{cls_name}: enum members need a value")));
                            continue;
                        }
                    },
                    other => {
                        refusals.push((other.range(), "unsupported", format!("{cls_name}: unsupported statement in Enum body")));
                        continue;
                    }
                };
                if member.starts_with('_') || !member.is_ascii() {
                    let message = format!("{cls_name}.{member}: private, dunder, or non-ASCII Enum members are not supported");
                    refusals.push((range, "unsupported", message));
                    continue;
                }
                if !seen_members.insert(member.clone()) {
                    refusals.push((range, "unsupported", format!("{cls_name}.{member} is defined twice")));
                    continue;
                }
                if self.is_auto_call(file, value) {
                    if used_auto == Some(false) {
                        refusals.push((range, "unsupported", format!("{cls_name}: mixing auto() and explicit values is not supported")));
                        continue;
                    }
                    used_auto = Some(true);
                } else {
                    if used_auto == Some(true) {
                        refusals.push((range, "unsupported", format!("{cls_name}: mixing auto() and explicit values is not supported")));
                        continue;
                    }
                    used_auto = Some(false);
                    if !written(value, true, &empty_enums, &BTreeMap::new()) {
                        let message = format!("{cls_name}.{member}: Enum values must be immutable literals or auto()");
                        refusals.push((value.range(), "unsupported", message));
                        continue;
                    }
                    match self.value(file, value) {
                        Ok(val) => {
                            let k = enum_value_key(&val);
                            if seen_keys.contains(&k) {
                                refusals.push((range, "unsupported", format!("{cls_name}.{member} aliases an earlier member value")));
                                continue;
                            }
                            seen_keys.push(k);
                        }
                        Err(m) => {
                            refusals.push((value.range(), "unsupported", format!("{cls_name}.{member}: {m}")));
                            continue;
                        }
                    }
                }
                members.push(member);
            }
            if refusals.len() == before {
                found.push((cls_name, members));
            }
        }
        for (range, code, message) in refusals {
            let at = self.loc(file, range.start());
            self.diag(code, at, message, None);
        }
        let path = self.files[file].path.clone();
        for (cls_name, members) in found {
            self.program.enums.push((path.clone(), cls_name, members));
        }
    }

    /// Whether an import names a module of the user's own.
    fn own_import(&self, file: usize, i: &ast::StmtImportFrom) -> bool {
        let module = i.module.as_ref().map_or("", |m| m.id.as_str());
        let found = |m: &str| self.find_module(file, m, i.level).is_some();
        i.level > 0 || found(module) || i.names.iter().any(|a| found(&format!("{module}.{}", a.name.id)))
    }

    /// Whether every parameter's hint (skipping `self` when `method`) gives the values to call with.
    fn callable_params(&mut self, file: usize, d: &ast::StmtFunctionDef, method: bool) -> bool {
        let ps = &d.parameters;
        let enum_domains = self.enum_domains(file);
        !d.is_async
            && ps.vararg.is_none()
            && ps.kwarg.is_none()
            && ps.iter_non_variadic_params().skip(usize::from(method)).all(|p| {
                let ty = p.parameter.annotation.as_deref().and_then(|a| self.ty(file, a).ok());
                p.default.is_none() && ty.is_some_and(|t| type_domain(&t, &enum_domains, &mut Vec::new()).is_ok_and(|v| !v.is_empty()))
            })
    }

    fn callable(&mut self, file: usize, d: &ast::StmtFunctionDef) -> bool {
        self.callable_params(file, d, false)
    }

    /// The values of `p`, a parameter of `d`, that its opening guard leaves, with the guard's place:
    /// all ints or all strings, as the guard's collection writes them.
    fn guarded_domain(
        &self,
        file: usize,
        d: &ast::StmtFunctionDef,
        p: &str,
        constants: &BTreeMap<&str, &Expr>,
    ) -> Option<(Vec<Value>, Type, Loc)> {
        let (guard, set) = domain::opening_guard(d, p)?;
        let mut values = domain::items(set, constants)?.iter().map(|e| self.value(file, e).ok()).collect::<Option<Vec<_>>>()?;
        values.sort();
        values.dedup();
        let ty = match values.first()? {
            Value::Int(_) if values.iter().all(|v| matches!(v, Value::Int(_))) => Type::Int,
            Value::Str(_) if values.iter().all(|v| matches!(v, Value::Str(_))) => Type::Str,
            _ => return None,
        };
        Some((values, ty, self.loc(file, guard.range.start())))
    }

    /// Lower the parameter list of a public plain action (skipping `self` for methods). A
    /// module function's parameter with no values from its hint may take them from its opening guard.
    #[allow(clippy::too_many_arguments)]
    fn action_params(
        &mut self,
        file: usize,
        owner: &str,
        d: &ast::StmtFunctionDef,
        method: bool,
        constants: &BTreeMap<&str, &Expr>,
        written_at: &BTreeMap<String, Loc>,
        domains: &mut Vec<(String, Vec<Value>)>,
        guarded: &mut Vec<(String, Loc)>,
        refusals: &mut Vec<(TextRange, &'static str, String)>,
    ) -> Vec<Param> {
        let action = d.name.id.as_str();
        let enum_domains = self.enum_domains(file);
        let mut params = Vec::new();
        for p in d.parameters.iter_non_variadic_params().skip(usize::from(method)) {
            let param = p.parameter.name.id.to_string();
            let at = p.parameter.range;
            let key = format!("{owner}.{action}.{param}");
            if p.default.is_some() {
                refusals.push((at, "unsupported", format!("{action}: an action's parameter has no default")));
            }
            let hint = p.parameter.annotation.as_deref();
            let ty = match hint.map(|a| self.ty(file, a)) {
                Some(Err(m)) => {
                    refusals.push((at, "unsupported", format!("{action}.{param}: {m}")));
                    continue;
                }
                ty => ty.and_then(Result::ok),
            };
            let written = hint.map_or_else(String::new, |a| self.files[file].source[a.range()].to_string());
            match ty.as_ref().map(|t| type_domain(t, &enum_domains, &mut Vec::new())) {
                Some(Ok(values)) if !values.is_empty() => {
                    domains.push((key, values));
                    params.push(Param { name: param, ty: widened(ty.expect("a type")), written });
                    continue;
                }
                _ => {}
            }
            let guard = if method { None } else { self.guarded_domain(file, d, &param, constants) };
            match guard {
                Some((values, guard_ty, loc)) if ty.as_ref().is_none_or(|t| *t == guard_ty) => {
                    domains.push((key.clone(), values));
                    guarded.push((key, loc));
                    params.push(Param { name: param, ty: guard_ty, written });
                }
                _ => {
                    let state_guard = domain::opening_guard(d, &param).and_then(|(_, set)| match set {
                        Expr::Name(n) => Some((n.id.as_str(), written_at.get(n.id.as_str())?)),
                        _ => None,
                    });
                    let why = match (&ty, state_guard) {
                        (_, Some((n, at))) => format!("{n} in its guard is state, written at {}:{}", at.path.display(), at.line),
                        (Some(_), _) => format!("{written} has no values to call with"),
                        (None, _) => "it has no hint and no opening guard".into(),
                    };
                    let message = format!(
                        "{action}.{param} has no domain: {why}. Hint it as {param}: Literal[1, 2], \
                         or begin {action} with `if {param} not in (1, 2): return`"
                    );
                    refusals.push((at, "missing-domain", message));
                }
            }
        }
        params
    }

    /// Parse a plain class definition into `PlainClass` metadata for standalone
    /// checking and for module-level object instantiation (`bank = Bank()`).
    #[allow(clippy::too_many_arguments)]
    fn parse_plain_class(
        &mut self,
        file: usize,
        module: &str,
        c: &ast::StmtClassDef,
        mod_names: &BTreeSet<String>,
        mod_bound: &[(String, Option<&Expr>, &Expr, TextRange)],
        mod_state: &BTreeSet<String>,
        mod_stateful: &BTreeSet<String>,
        mod_objects: &BTreeSet<String>,
        mod_enums: &BTreeSet<String>,
        mod_records: &BTreeMap<String, bool>,
        file_refusals: &mut Vec<(TextRange, &'static str, String)>,
    ) -> PlainClass {
        let cls_name = c.name.id.to_string();
        let qualname = format!("{module}.{cls_name}");
        let unit = Some(qualname.clone());
        let cls_loc = self.loc(file, c.name.range.start());
        let mut structural_refusals: Vec<(TextRange, &'static str, String)> = Vec::new();
        let mut standalone_refusals: Vec<(TextRange, &'static str, String)> = Vec::new();

        if cls_name.starts_with('_') {
            structural_refusals.push((c.name.range, "unsupported", format!("{cls_name}: private classes are not read yet")));
        }
        let dc_frozen = match self.parse_dataclass_decorator(file, c) {
            Some(Ok(f)) => Some(f),
            Some(Err((range, msg))) => {
                structural_refusals.push((range, "unsupported", msg));
                Some(false)
            }
            None => {
                if !c.decorator_list.is_empty() {
                    structural_refusals.push((c.name.range, "unsupported", format!("{cls_name}: decorated classes are not read yet")));
                }
                None
            }
        };
        let frozen = dc_frozen.unwrap_or(false);
        if c.type_params.is_some() {
            structural_refusals.push((c.name.range, "unsupported", format!("{cls_name}: generic classes are not read yet")));
        }
        if !plain_bases(c) {
            structural_refusals.push((c.name.range, "unsupported", format!("{cls_name}: classes with bases are not read yet")));
        }

        let mut class_hints: Vec<(String, &Expr, TextRange)> = Vec::new();
        let mut class_consts: Vec<(String, Option<&Expr>, &Expr, TextRange)> = Vec::new();
        let mut dc_fields: Vec<(String, &Expr, Option<&Expr>, TextRange)> = Vec::new();
        let mut init_def: Option<&ast::StmtFunctionDef> = None;
        let mut methods: Vec<&ast::StmtFunctionDef> = Vec::new();
        let mut seen_methods = BTreeSet::new();
        let mut seen_attrs = BTreeSet::new();
        let mut seen_hints = BTreeSet::new();

        for s in docstring_dropped(&c.body) {
            match s {
                Stmt::Pass(_) => {}
                Stmt::Expr(e) if e.value.is_string_literal_expr() => {}
                Stmt::AnnAssign(a) if dc_frozen.is_some() => match &*a.target {
                    Expr::Name(n) => {
                        let attr = n.id.to_string();
                        if !seen_attrs.insert(attr.clone()) {
                            structural_refusals.push((a.range, "unsupported", format!("{cls_name}.{attr} is bound again")));
                        }
                        dc_fields.push((attr, &*a.annotation, a.value.as_deref(), a.range));
                    }
                    _ => structural_refusals.push((a.range, "unsupported", format!("{cls_name}: unsupported class attribute"))),
                },
                Stmt::AnnAssign(a) => match (&*a.target, a.value.as_deref()) {
                    (Expr::Name(n), None) => {
                        let attr = n.id.to_string();
                        if !seen_hints.insert(attr.clone()) {
                            structural_refusals.push((a.range, "unsupported", format!("{cls_name}.{attr} is annotated twice")));
                        }
                        class_hints.push((attr, &*a.annotation, a.range));
                    }
                    (Expr::Name(n), Some(v)) if written(v, true, mod_enums, mod_records) => {
                        let attr = n.id.to_string();
                        if !seen_attrs.insert(attr.clone()) {
                            structural_refusals.push((a.range, "unsupported", format!("{cls_name}.{attr} is bound again")));
                        }
                        class_consts.push((attr, Some(&*a.annotation), v, a.range));
                    }
                    (Expr::Name(n), Some(_)) => {
                        let message = format!("{cls_name}.{}: set mutable attributes on self in __init__", n.id);
                        structural_refusals.push((a.range, "unsupported", message));
                    }
                    _ => structural_refusals.push((a.range, "unsupported", format!("{cls_name}: unsupported class attribute"))),
                },
                Stmt::Assign(a) => match &a.targets[..] {
                    [Expr::Name(n)] if written(&a.value, true, mod_enums, mod_records) => {
                        let attr = n.id.to_string();
                        if !seen_attrs.insert(attr.clone()) {
                            structural_refusals.push((a.range, "unsupported", format!("{cls_name}.{attr} is bound again")));
                        }
                        class_consts.push((attr, None, &*a.value, a.range));
                    }
                    [Expr::Name(n)] => {
                        let message = format!("{cls_name}.{}: set mutable attributes on self in __init__", n.id);
                        structural_refusals.push((a.range, "unsupported", message));
                    }
                    _ => structural_refusals.push((
                        a.range,
                        "unsupported",
                        format!("{cls_name}: bind one class attribute to a value written out"),
                    )),
                },
                Stmt::FunctionDef(d) => {
                    let mname = d.name.id.to_string();
                    if !seen_methods.insert(mname.clone()) {
                        structural_refusals.push((d.name.range, "unsupported", format!("{cls_name}.{mname} is defined again")));
                        continue;
                    }
                    let mut defaults = d.parameters.iter_non_variadic_params().filter_map(|p| p.default.as_deref());
                    if d.is_async || !d.decorator_list.is_empty() || !defaults.all(|e| written(e, true, mod_enums, mod_records)) {
                        let message = format!("{cls_name}.{mname}: methods must be plain def with literal defaults");
                        structural_refusals.push((d.name.range, "unsupported", message));
                        continue;
                    }
                    if !has_self_param(d) {
                        let message = format!("{cls_name}.{mname}: first parameter must be self with no default");
                        structural_refusals.push((d.name.range, "unsupported", message));
                        continue;
                    }
                    if dc_frozen.is_some() && matches!(mname.as_str(), "__init__" | "__post_init__") {
                        let message = format!("{cls_name}.{mname}: custom {mname} on @dataclass is not supported");
                        structural_refusals.push((d.name.range, "unsupported", message));
                    } else if mname == "__init__" {
                        init_def = Some(d);
                    } else if mname.starts_with("__") && mname.ends_with("__") {
                        structural_refusals.push((
                            d.name.range,
                            "unsupported",
                            format!("{cls_name}.{mname}: dunder methods are not read yet"),
                        ));
                    } else {
                        methods.push(d);
                    }
                }
                other => {
                    structural_refusals.push((other.range(), "unsupported", format!("{cls_name}: unsupported statement in class body")));
                }
            }
        }

        let mut variables: Vec<Field> = Vec::new();
        let mut constants: Vec<Field> = Vec::new();
        let mut model_consts: Vec<(String, Value)> = Vec::new();
        let mut operators: Vec<Operator> = Vec::new();
        let mut actions: Vec<Action> = Vec::new();
        let mut raw_methods: Vec<PlainMethod> = Vec::new();

        // read __init__(self) or @dataclass fields
        let mut init_vars = BTreeSet::new();
        if dc_frozen.is_some() {
            for (attr, ann, raw_default, range) in dc_fields {
                if !init_vars.insert(attr.clone()) {
                    continue;
                }
                if seen_methods.contains(&attr) {
                    structural_refusals.push((range, "unsupported", format!("{cls_name}.{attr} has the name of a method")));
                    continue;
                }
                let Some(raw) = raw_default else {
                    structural_refusals.push((range, "unsupported", format!("{cls_name}.{attr}: dataclass field needs a default")));
                    continue;
                };
                let def_expr = match self.parse_dataclass_field_default(file, raw, mod_enums, mod_records) {
                    Ok(e) => e,
                    Err((r, m)) => {
                        structural_refusals.push((r, "unsupported", format!("{cls_name}.{attr}: {m}")));
                        continue;
                    }
                };
                match (self.ty(file, ann), self.value(file, &def_expr)) {
                    (Ok(ty), Ok(v)) => {
                        let loc = self.loc(file, range.start());
                        variables.push(Field { name: attr, role: Role::State, ty, default: Some(def_expr), value: Some(v), loc });
                    }
                    (Err(m), _) | (_, Err(m)) => structural_refusals.push((range, "unsupported", format!("{cls_name}.{attr}: {m}"))),
                }
            }
        }
        if let Some(init) = init_def {
            if init.parameters.iter_non_variadic_params().count() != 1 {
                structural_refusals.push((init.name.range, "unsupported", format!("{cls_name}.__init__ may take only self")));
            }
            for s in docstring_dropped(&init.body) {
                let (attr, ann, value, range) = match s {
                    Stmt::Pass(_) => continue,
                    Stmt::Expr(e) if e.value.is_string_literal_expr() => continue,
                    Stmt::Assign(a) => match &a.targets[..] {
                        [Expr::Attribute(at)] if is_self(&at.value) => (at.attr.id.to_string(), None, &*a.value, a.range),
                        _ => {
                            structural_refusals.push((
                                a.range,
                                "unsupported",
                                format!("{cls_name}.__init__: assign only self.attr = value"),
                            ));
                            continue;
                        }
                    },
                    Stmt::AnnAssign(a) => match (&*a.target, a.value.as_deref()) {
                        (Expr::Attribute(at), Some(v)) if is_self(&at.value) => (at.attr.id.to_string(), Some(&*a.annotation), v, a.range),
                        _ => {
                            structural_refusals.push((
                                a.range,
                                "unsupported",
                                format!("{cls_name}.__init__: assign only self.attr = value"),
                            ));
                            continue;
                        }
                    },
                    other => {
                        let message = format!("{cls_name}.__init__: only self.attr = value statements are supported");
                        structural_refusals.push((other.range(), "unsupported", message));
                        continue;
                    }
                };
                if !init_vars.insert(attr.clone()) {
                    structural_refusals.push((range, "unsupported", format!("{cls_name}.{attr} is set twice in __init__")));
                    continue;
                }
                if seen_methods.contains(&attr) {
                    structural_refusals.push((range, "unsupported", format!("{cls_name}.{attr} has the name of a method")));
                    continue;
                }
                if !written(value, false, mod_enums, mod_records) {
                    let message = format!("{cls_name}.{attr}: initial value must be written out, as 0, [] or set()");
                    structural_refusals.push((value.range(), "unsupported", message));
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
                        variables.push(Field { name: attr, role: Role::State, ty, default: Some(value.clone()), value: Some(v), loc });
                    }
                    (Err(m), _) | (_, Err(m)) => structural_refusals.push((range, "unsupported", format!("{cls_name}.{attr}: {m}"))),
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
                structural_refusals.push((*range, "unsupported", format!("{cls_name}.{cname} has the name of a method")));
                continue;
            }
            if all_written.contains(cname) {
                structural_refusals.push((*range, "unsupported", format!("{cls_name}.{cname}: set {cname} in __init__")));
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
                    constants.push(Field {
                        name: cname.clone(),
                        role: Role::Constant,
                        ty,
                        default: Some((*value).clone()),
                        value: Some(v),
                        loc,
                    });
                }
                (Err(m), _) | (_, Err(m)) => structural_refusals.push((*range, "unsupported", format!("{cls_name}.{cname}: {m}"))),
            }
        }

        let local_name = |d: &ast::StmtFunctionDef, u: &ClassUses, n: &str| {
            d.parameters.iter().any(|p| p.name().as_str() == n) || (u.assigned.contains(n) && !u.global.contains(n))
        };

        let mut public_actions: BTreeSet<String> = BTreeSet::new();
        let mut has_public_methods = false;
        for (d, u) in &method_uses {
            let mname = d.name.id.to_string();
            for (range, why) in &u.hidden {
                structural_refusals.push((*range, "unsupported", format!("{cls_name}.{mname}: {why}")));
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
                } else if !local_name(d, u, n) && mod_enums.contains(n) {
                    let message = format!("{cls_name}.{mname} changes Enum {n}");
                    file_refusals.push((d.name.range, "unsupported", message));
                }
            }
            if let Some(called) = mod_stateful.iter().find(|a| u.named.contains(*a) && !local_name(d, u, a)) {
                let message = format!("{cls_name}.{mname} calls module action {called}");
                file_refusals.push((d.name.range, "unsupported", message));
            }
            if let Some(obj) = mod_objects.iter().find(|o| u.named.contains(*o) && !local_name(d, u, o)) {
                let message = format!("{cls_name}.{mname} uses module object {obj}");
                file_refusals.push((d.name.range, "unsupported", message));
            }
            for (n, _, value, _) in mod_bound {
                if u.named.contains(n) && !local_name(d, u, n) && (mod_state.contains(n) || !written(value, true, mod_enums, mod_records)) {
                    let message = format!("{cls_name}.{mname} reads module state {n}");
                    file_refusals.push((d.name.range, "unsupported", message));
                }
            }
            if u.named.contains(&cls_name) && !local_name(d, u, &cls_name) {
                let message = format!("{cls_name}.{mname}: use self.name instead of {cls_name}");
                structural_refusals.push((d.name.range, "unsupported", message));
            }
            for attr in &u.self_written {
                if !init_vars.contains(attr) && !const_names.contains(attr) {
                    structural_refusals.push((
                        d.name.range,
                        "unsupported",
                        format!("{cls_name}.{mname} sets {attr}, which __init__ does not set"),
                    ));
                } else if frozen && init_vars.contains(attr) {
                    structural_refusals.push((
                        d.name.range,
                        "unsupported",
                        format!("cannot assign to field {attr} of frozen dataclass {cls_name}"),
                    ));
                }
            }
            for attr in &u.self_read {
                if !init_vars.contains(attr) && !const_names.contains(attr) && !all_method_names.contains(attr) {
                    structural_refusals.push((d.name.range, "unknown-name", format!("{cls_name} has no attribute {attr}")));
                }
            }
            if mname.starts_with('_') {
                if !u.self_written.is_empty() {
                    structural_refusals.push((
                        d.name.range,
                        "unsupported",
                        format!("{cls_name}.{mname} is a helper that changes self: only an action may"),
                    ));
                }
                if u.has_assert_or_raise {
                    structural_refusals.push((
                        d.name.range,
                        "unsupported",
                        format!("{cls_name}.{mname} is a helper that asserts or raises"),
                    ));
                }
                if let Some(called) = u.self_called.iter().find(|m| !m.starts_with('_')) {
                    structural_refusals.push((d.name.range, "unsupported", format!("{cls_name}.{mname} calls action {called}")));
                }
            } else {
                has_public_methods = true;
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
                if d.is_async {
                    structural_refusals.push((d.name.range, "unsupported", format!("{cls_name}.{mname}: async helper is not supported")));
                    ok = false;
                }
                if !d.decorator_list.is_empty() {
                    structural_refusals.push((
                        d.name.range,
                        "unsupported",
                        format!("{cls_name}.{mname}: decorated helper is not supported"),
                    ));
                    ok = false;
                }
                if d.parameters.vararg.is_some() || d.parameters.kwarg.is_some() {
                    structural_refusals.push((
                        d.name.range,
                        "unsupported",
                        format!("{cls_name}.{mname}: *args and **kwargs are not supported"),
                    ));
                    ok = false;
                }
                for p in d.parameters.iter_non_variadic_params().skip(1) {
                    let pname = p.parameter.name.id.to_string();
                    if p.default.is_some() {
                        structural_refusals.push((
                            p.parameter.range,
                            "unsupported",
                            format!("{cls_name}.{mname}.{pname}: default parameter values are not supported"),
                        ));
                        ok = false;
                        continue;
                    }
                    let Some(ann) = p.parameter.annotation.as_deref() else {
                        params.push(Param { name: pname, ty: Type::Union(Vec::new()), written: String::new() });
                        continue;
                    };
                    match self.ty(file, ann) {
                        Ok(ty) => {
                            let written = self.files[file].source[ann.range()].to_string();
                            params.push(Param { name: pname, ty: widened(ty), written });
                        }
                        Err(m) => {
                            structural_refusals.push((p.parameter.range, "unsupported", format!("{cls_name}.{mname}.{pname}: {m}")));
                            ok = false;
                        }
                    }
                }
                let (returns, inferred_return) = match d.returns.as_deref() {
                    Some(r) => match self.ty(file, r) {
                        Ok(t) => (t, false),
                        Err(m) => {
                            structural_refusals.push((r.range(), "unsupported", format!("{cls_name}.{mname}: {m}")));
                            ok = false;
                            (Type::Var("_".into()), false)
                        }
                    },
                    None => (Type::Union(Vec::new()), true),
                };
                if ok {
                    operators.push(Operator {
                        name: mname,
                        params,
                        body: d.body.to_vec(),
                        returns,
                        inferred_return,
                        property: false,
                        keyword_only: !d.parameters.kwonlyargs.is_empty(),
                        loc: self.loc(file, d.name.range.start()),
                    });
                }
                continue;
            }
            if let Some(called) = u.self_called.iter().find(|m| !m.starts_with('_')) {
                let message = format!("{cls_name}.{mname} calls {called}, an action: move what they share to a helper");
                structural_refusals.push((d.name.range, "unsupported", message));
            }
            let param_names: Vec<String> =
                d.parameters.iter_non_variadic_params().skip(1).map(|p| p.parameter.name.id.to_string()).collect();
            let param_set: BTreeSet<&str> = param_names.iter().map(String::as_str).collect();
            let locals: BTreeSet<String> =
                u.assigned.iter().filter(|n| n.as_str() != "self" && !param_set.contains(n.as_str())).cloned().collect();
            let self_written: BTreeSet<String> = u.self_written.iter().filter(|a| init_vars.contains(*a)).cloned().collect();
            let free = u.named.iter().filter(|n| n.as_str() != "self" && !param_set.contains(n.as_str()) && !locals.contains(*n));
            raw_methods.push(PlainMethod {
                name: mname.clone(),
                free: free.cloned().collect(),
                keyword_only: !d.parameters.kwonlyargs.is_empty(),
                params: param_names,
                locals,
                body: d.body.to_vec(),
                self_written: self_written.clone(),
                has_return_value: has_return_value(&d.body),
            });
            if !public_actions.contains(&mname) {
                continue;
            }
            let params = self.action_params(
                file,
                &cls_name,
                d,
                true,
                &BTreeMap::new(),
                &BTreeMap::new(),
                &mut domains,
                &mut Vec::new(),
                &mut standalone_refusals,
            );
            let returns = match d.returns.as_deref() {
                Some(r) => self.ty(file, r).unwrap_or(Type::Var("_".into())),
                None => Type::Var("_".into()),
            };
            let mut body = d.body.to_vec();
            AsMethod { state: &BTreeSet::new() }.visit_body(&mut body);
            let writes: Vec<String> = self_written.into_iter().collect();
            actions.push(Action {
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
        PlainClass {
            name: cls_name,
            qualname,
            loc: cls_loc,
            range: c.name.range,
            variables,
            constants,
            model_consts,
            operators,
            actions,
            domains,
            raw_methods,
            has_public_methods,
            frozen,
            structural_refusals,
            standalone_refusals,
        }
    }

    /// Emit a standalone `Spec` and `Model` for a parsed plain class.
    fn emit_plain_class(&mut self, file: usize, cls: &PlainClass) {
        let unit = Some(cls.qualname.clone());
        let mut refusals: Vec<(TextRange, &str, String)> = Vec::new();
        refusals.extend(cls.structural_refusals.iter().cloned());
        refusals.extend(cls.standalone_refusals.iter().cloned());
        let mut domains = cls.domains.clone();
        self.library(file, &[], &cls.actions, &mut domains, &mut refusals);
        if cls.actions.is_empty() && refusals.is_empty() {
            refusals.push((cls.range, "no-actions", format!("{} has no public method to check", cls.name)));
        }
        for (range, code, message) in refusals {
            let at = self.loc(file, range.start());
            self.diag(code, at, message, unit.clone());
        }
        let spec = Spec {
            name: cls.name.clone(),
            qualname: cls.qualname.clone(),
            constants: cls.constants.clone(),
            variables: cls.variables.clone(),
            unread: Vec::new(),
            bodied: Vec::new(),
            clauses: Vec::new(),
            actions: cls.actions.clone(),
            operators: cls.operators.clone(),
            refinements: Vec::new(),
            bases: Vec::new(),
            loc: cls.loc.clone(),
        };
        self.program.models.push(Model {
            name: cls.name.clone(),
            loc: cls.loc.clone(),
            unit: Some(Unit::Spec(cls.qualname.clone())),
            actions: spec.actions.iter().map(|a| a.name.clone()).collect(),
            invariants: Vec::new(),
            properties: Vec::new(),
            constants: cls.model_consts.clone(),
            symmetry: Vec::new(),
            domains,
            guarded: Vec::new(),
            types: self.enum_domains(file),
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
        let mut refusals: Vec<(TextRange, &'static str, String)> = Vec::new();
        let mut file_refusals: Vec<(TextRange, &'static str, String)> = Vec::new();

        // the names the module binds, each with its annotation and value
        let mut bound: Vec<(String, Option<&Expr>, &Expr, TextRange)> = Vec::new();
        let mut objects: Vec<(String, String, TextRange)> = Vec::new();
        // a name annotated, as `x: T`, and bound by a later (or earlier) `x = v`
        let mut annotated: Vec<(String, &Expr, TextRange)> = Vec::new();
        let all_enums: BTreeSet<String> =
            self.program.enums.iter().filter(|(p, _, _)| p == &self.files[file].path).map(|(_, cls, _)| cls.clone()).collect();
        let all_records: BTreeMap<String, bool> = self.record_immutability(file);
        let mut defined_classes: BTreeSet<String> = BTreeSet::new();
        let mut defined_enums: BTreeSet<String> = BTreeSet::new();
        let mut defined_records: BTreeSet<String> = BTreeSet::new();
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
                    [Expr::Name(n)] if inert(&a.value, &defined_records) => {
                        binds.push((n.id.to_string(), a.range));
                        bound.push((n.id.to_string(), None, &*a.value, a.range));
                    }
                    [Expr::Name(n)] if let Some(cls) = ctor_call(&a.value, &defined_classes) => {
                        binds.push((n.id.to_string(), a.range));
                        objects.push((n.id.to_string(), cls, a.range));
                    }
                    _ => refusals.push((a.range, "unsupported", format!("{unread}: bind one name to a value written out"))),
                },
                Stmt::AnnAssign(a) => match (&*a.target, a.value.as_deref()) {
                    (Expr::Name(n), None) => annotated.push((n.id.to_string(), &*a.annotation, a.range)),
                    (_, None) if self.mentions_lib(file, &a.annotation) => {
                        refusals.push((a.range, "unsupported", format!("{unread}: annotate a name, as x: T")))
                    }
                    (_, None) => {}
                    (Expr::Name(n), Some(v)) if inert(v, &defined_records) => {
                        binds.push((n.id.to_string(), a.range));
                        bound.push((n.id.to_string(), Some(&*a.annotation), v, a.range));
                    }
                    (Expr::Name(n), Some(v))
                        if let Some(cls) = ctor_call(v, &defined_classes)
                            && matches!(&*a.annotation, Expr::Name(ann) if ann.id.as_str() == cls) =>
                    {
                        binds.push((n.id.to_string(), a.range));
                        objects.push((n.id.to_string(), cls, a.range));
                    }
                    _ => refusals.push((a.range, "unsupported", format!("{unread}: bind one name to a value written out"))),
                },
                Stmt::FunctionDef(d) => {
                    binds.push((d.name.id.to_string(), d.name.range));
                    let mut defaults = d.parameters.iter_non_variadic_params().filter_map(|p| p.default.as_deref());
                    if !d.decorator_list.is_empty() || !defaults.all(|e| written(e, true, &all_enums, &all_records)) {
                        let message = format!("{}: {unread}: a decorator or a default that is not a value written out", d.name.id);
                        refusals.push((d.name.range, "unsupported", message));
                    }
                    defs.push(d);
                }
                Stmt::ClassDef(c) => {
                    binds.push((c.name.id.to_string(), c.name.range));
                    if self.is_enum_class(file, c) {
                        defined_enums.insert(c.name.id.to_string());
                    } else if self.is_data_record(file, c) {
                        defined_records.insert(c.name.id.to_string());
                    } else {
                        defined_classes.insert(c.name.id.to_string());
                        classes.push(c);
                    }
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
        // `x: T` then `x = v` is `x: T = v`, as Python has it
        annotated.extend(bound.iter().filter_map(|(n, a, _, range)| Some((n.clone(), (*a)?, *range))));
        let mut seen = BTreeSet::new();
        for (n, _, range) in &annotated {
            if !seen.insert(n) {
                refusals.push((*range, "unsupported", format!("{n} is annotated again: a module's names are annotated once")));
            }
        }
        for b in bound.iter_mut().filter(|b| b.1.is_none()) {
            b.1 = annotated.iter().find(|a| a.0 == b.0).map(|a| a.1);
        }
        for (n, a, range) in &annotated {
            if !bound.iter().any(|b| &b.0 == n) && self.mentions_lib(file, a) {
                refusals.push((
                    *range,
                    "unsupported",
                    format!("{n} is annotated, yet bound to no value written out: its annotation is not read"),
                ));
            }
        }
        let mut seen = BTreeSet::new();
        for (n, range) in &binds {
            if !seen.insert(n) || n == "*" {
                refusals.push((*range, "unsupported", format!("{n} is bound again: a module's names are bound once")));
            }
        }
        let names: BTreeSet<String> = bound.iter().map(|b| b.0.clone()).collect();
        let obj_names: BTreeSet<String> = objects.iter().map(|o| o.0.clone()).collect();

        // what each function writes of the module's names
        let uses: Vec<(&ast::StmtFunctionDef, Uses)> = defs.iter().map(|d| (*d, Uses::of(d))).collect();
        let local = |d: &ast::StmtFunctionDef, u: &Uses, n: &str| {
            d.parameters.iter().any(|p| p.name().as_str() == n) || (u.assigned.contains(n) && !u.global.contains(n))
        };
        let mut state = BTreeSet::new();
        let mut written_at: BTreeMap<String, Loc> = BTreeMap::new();
        for (d, u) in &uses {
            for (range, why) in &u.hidden {
                refusals.push((*range, "unsupported", format!("{}: {why}", d.name.id)));
            }
            for (range, pat_name) in &u.pattern_bound {
                if u.global.contains(pat_name) {
                    refusals.push((*range, "unsupported", format!("binding global {pat_name} in a match pattern is not supported")));
                }
            }
            for n in u.assigned.iter().chain(&u.changed).chain(&u.global) {
                if local(d, u, n) {
                    continue;
                }
                if names.contains(n) {
                    state.insert(n.clone());
                    written_at.entry(n.clone()).or_insert_with(|| self.loc(file, u.writes[n].start()));
                } else if obj_names.contains(n) {
                    if u.global.contains(n) || u.assigned.contains(n) {
                        refusals.push((d.name.range, "unsupported", format!("{}: cannot rebind module object {n}", d.name.id)));
                    }
                } else {
                    let message = format!("{} changes {n}, which this module does not bind to a value", d.name.id);
                    refusals.push((d.name.range, "unsupported", message));
                }
            }
            // a value that can change is state, however it is reached
            for (n, _, value, _) in &bound {
                if u.named.contains(n) && !local(d, u, n) && !written(value, true, &defined_enums, &all_records) {
                    state.insert(n.clone());
                }
            }
        }

        // a second name of a state's value or object changes with it, read or not
        for (n, _, value, range) in &bound {
            let mut named = Uses::default();
            named.visit_expr(value);
            if let Some(shared) = named.named.iter().find(|x| state.contains(*x)) {
                let message = format!("{n} shares the value of {shared}: bind it a value written out");
                refusals.push((*range, "unsupported", message));
            }
            if let Some(shared) = named.named.iter().find(|x| obj_names.contains(*x)) {
                let message = format!("{n} shares the object {shared}: do not alias module objects");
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
        let mut model_consts: Vec<(String, Value)> = Vec::new();
        for var in &state {
            let Some((_, annotation, value, range)) = bound.iter().find(|b| &b.0 == var) else { continue };
            let value = *value;
            if !written(value, false, &all_enums, &all_records) {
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

        // every public function is an action; compute stateful names first so
        // class methods know which module functions are actions
        let mut actions: BTreeSet<String> = BTreeSet::new();
        let mut stateful: BTreeSet<String> = BTreeSet::new();
        let mut non_local_obj_uses: Vec<ObjUses> = Vec::new();
        let mut local_obj_sets: Vec<BTreeSet<String>> = Vec::new();
        for (d, u) in &uses {
            let local_objs: BTreeSet<String> = obj_names.iter().filter(|o| local(d, u, o)).cloned().collect();
            local_obj_sets.push(local_objs);
        }
        // parse classes once so we can expand module objects into module state
        let mut parsed_classes: Vec<PlainClass> = Vec::new();
        for c in &classes {
            parsed_classes.push(self.parse_plain_class(
                file,
                &module,
                c,
                &names,
                &bound,
                &state,
                &stateful,
                &obj_names,
                &all_enums,
                &all_records,
                &mut file_refusals,
            ));
        }
        let mut taken_names: BTreeSet<String> = binds.iter().map(|b| b.0.clone()).collect();
        let mut obj_infos: BTreeMap<String, ObjectInfo> = BTreeMap::new();
        let mut instantiated: BTreeSet<String> = BTreeSet::new();
        for (obj_name, cls_name, range) in &objects {
            instantiated.insert(cls_name.clone());
            let Some(cls_idx) = parsed_classes.iter().position(|pc| &pc.name == cls_name) else {
                refusals.push((*range, "unsupported", format!("{obj_name}: class {cls_name} is not defined")));
                continue;
            };
            let pc = &parsed_classes[cls_idx];
            if !pc.structural_refusals.is_empty() {
                refusals.extend(pc.structural_refusals.iter().cloned());
            }
            let mut attrs = BTreeMap::new();
            for v in &pc.variables {
                let mangled = fresh_name(&mut taken_names, format!("{obj_name}__{}", v.name));
                state.insert(mangled.clone());
                spec.variables.push(Field { name: mangled.clone(), ..v.clone() });
                attrs.insert(v.name.clone(), mangled);
            }
            let mut consts = BTreeMap::new();
            for cfield in &pc.constants {
                let mangled = fresh_name(&mut taken_names, format!("{obj_name}__{}", cfield.name));
                spec.constants.push(Field { name: mangled.clone(), ..cfield.clone() });
                if let Some(val) = &cfield.value {
                    model_consts.push((mangled.clone(), val.clone()));
                }
                consts.insert(cfield.name.clone(), mangled);
            }
            let mut ops = BTreeMap::new();
            for op in &pc.operators {
                let mangled = fresh_name(&mut taken_names, format!("{obj_name}__{}", op.name));
                ops.insert(op.name.clone(), mangled);
            }
            for op in &pc.operators {
                let mut body = op.body.clone();
                RewriteSelf { attrs: &attrs, consts: &consts, ops: &ops }.visit_body(&mut body);
                spec.operators.push(Operator { name: ops[&op.name].clone(), body, ..op.clone() });
            }
            let methods: BTreeMap<String, usize> = pc.raw_methods.iter().enumerate().map(|(i, m)| (m.name.clone(), i)).collect();
            obj_infos.insert(obj_name.clone(), ObjectInfo { attrs, consts, ops, methods, frozen: pc.frozen, cls_idx });
        }

        // validate module function uses against module state AND module objects
        let mut active_sets: Vec<BTreeSet<String>> = Vec::new();
        for (i, (_, _)) in uses.iter().enumerate() {
            let active: BTreeSet<String> = obj_names.iter().filter(|o| !local_obj_sets[i].contains(*o)).cloned().collect();
            active_sets.push(active);
        }
        for (i, (d, u)) in uses.iter().enumerate() {
            let ou = ObjUses::of(d, &active_sets[i]);
            let used_obj = !ou.read.is_empty() || !ou.written.is_empty() || !ou.called.is_empty();
            let used_state = state.iter().find(|n| u.named.contains(*n) && !local(d, u, n));
            let name = d.name.id.to_string();
            if name.starts_with('_') {
                if let Some(n) = used_state {
                    let message = format!("{name} is a helper that uses {n}: only an action may");
                    refusals.push((d.name.range, "unsupported", message));
                } else if used_obj {
                    let message = format!("{name} is a helper that uses a module object: only an action may");
                    refusals.push((d.name.range, "unsupported", message));
                }
                let qualname = format!("{module}.{name}");
                if !self.program.functions.iter().any(|f| f.qualname == qualname) {
                    let mut refused: Option<(Loc, String)> = None;
                    let mut refuse = |range: TextRange, msg: String| {
                        if refused.is_none() {
                            refused = Some((self.loc(file, range.start()), msg));
                        }
                    };
                    if d.is_async {
                        refuse(d.name.range, "async helper is not supported".into());
                    } else if !d.decorator_list.is_empty() {
                        refuse(d.name.range, "decorated helper is not supported".into());
                    } else if d.parameters.vararg.is_some() || d.parameters.kwarg.is_some() {
                        refuse(d.name.range, "*args and **kwargs are not supported".into());
                    } else if let Some(kw) = d.parameters.kwonlyargs.first() {
                        refuse(
                            kw.parameter.range,
                            format!("parameter {}: keyword-only parameters are not supported", kw.parameter.name.id),
                        );
                    } else if used_state.is_some() || used_obj {
                        refuse(d.name.range, format!("{name} uses module state"));
                    } else if let Some((range, why)) = u.hidden.first() {
                        refuse(*range, (*why).to_string());
                    }
                    let mut params = Vec::new();
                    for p in d.parameters.iter_non_variadic_params() {
                        let pname = p.parameter.name.id.to_string();
                        if p.default.is_some() {
                            refuse(p.parameter.range, format!("parameter {pname}: default parameter values are not supported"));
                            continue;
                        }
                        match p.parameter.annotation.as_deref() {
                            Some(ann) => match self.ty(file, ann) {
                                Ok(ty) => {
                                    let written = self.files[file].source[ann.range()].to_string();
                                    params.push(Param { name: pname, ty: widened(ty), written });
                                }
                                Err(m) => refuse(p.parameter.range, format!("parameter {pname}: {m}")),
                            },
                            None => params.push(Param { name: pname, ty: Type::Union(Vec::new()), written: String::new() }),
                        }
                    }
                    let (returns, inferred_return) = match d.returns.as_deref() {
                        Some(r) => match self.ty(file, r) {
                            Ok(t) => (t, false),
                            Err(m) => {
                                refuse(r.range(), m);
                                (Type::Union(Vec::new()), false)
                            }
                        },
                        None => (Type::Union(Vec::new()), true),
                    };
                    self.program.functions.push(Function {
                        name: name.clone(),
                        qualname,
                        params,
                        requires: Vec::new(),
                        ensures: Vec::new(),
                        body: d.body.to_vec(),
                        returns,
                        inferred_return,
                        loc: self.loc(file, d.name.range.start()),
                        refused,
                        opaque: false,
                        stands_for: None,
                    });
                }
            } else if used_state.is_some() || used_obj {
                stateful.insert(name.clone());
                actions.insert(name);
            } else if self.callable(file, d) {
                actions.insert(name);
            } else {
                let message = format!("{name} is not checked: it uses no state, and its hints give no values to call it with");
                let at = self.loc(file, d.name.range.start());
                self.warn("not-checked", at, message, unit.clone());
            }
            non_local_obj_uses.push(ou);
        }
        // re-check class methods now that module `stateful` actions are known
        for pc in &parsed_classes {
            if let Some(c) = classes.iter().find(|c| c.name.id.as_str() == pc.name) {
                for m in c.body.iter().filter_map(|s| s.as_function_def_stmt()) {
                    let u = ClassUses::of(m);
                    let local_m =
                        |n: &str| m.parameters.iter().any(|p| p.name().as_str() == n) || (u.assigned.contains(n) && !u.global.contains(n));
                    if let Some(called) = stateful.iter().find(|a| u.named.contains(*a) && !local_m(a)) {
                        file_refusals.push((
                            m.name.range,
                            "unsupported",
                            format!("{}.{} calls module action {called}", pc.name, m.name.id),
                        ));
                    }
                }
            }
        }

        let mut domains = Vec::new();
        let mut guarded = Vec::new();
        // a list or set no function writes is a constant, though reading it makes it state
        let constants: BTreeMap<&str, &Expr> =
            bound.iter().filter(|b| !written_at.contains_key(&b.0)).map(|b| (b.0.as_str(), b.2)).collect();
        let mut inline_counter = 0usize;
        for (i, (d, u)) in uses.iter().enumerate() {
            let action = d.name.id.to_string();
            let ou = &non_local_obj_uses[i];
            for (range, why) in &ou.hidden {
                refusals.push((*range, "unsupported", format!("{action}: {why}")));
            }
            let mut direct_writes: BTreeSet<String> = BTreeSet::new();
            for (obj, attr) in &ou.written {
                if let Some(info) = obj_infos.get(obj) {
                    if let Some(mangled) = info.attrs.get(attr) {
                        if info.frozen {
                            let cls_name = &parsed_classes[info.cls_idx].name;
                            refusals.push((
                                d.name.range,
                                "unsupported",
                                format!("cannot assign to field {attr} of frozen dataclass {cls_name}"),
                            ));
                        } else {
                            direct_writes.insert(mangled.clone());
                        }
                    } else if info.consts.contains_key(attr) {
                        refusals.push((d.name.range, "unsupported", format!("{action} writes constant {obj}.{attr}")));
                    } else {
                        refusals.push((d.name.range, "unsupported", format!("{action} sets {obj}.{attr}, which __init__ does not set")));
                    }
                }
            }
            for (obj, attr) in &ou.read {
                if let Some(info) = obj_infos.get(obj)
                    && !info.attrs.contains_key(attr)
                    && !info.consts.contains_key(attr)
                    && !info.ops.contains_key(attr)
                    && !info.methods.contains_key(attr)
                {
                    refusals.push((d.name.range, "unknown-name", format!("{obj} has no attribute {attr}")));
                }
            }
            for (obj, attr, range, is_stmt) in &ou.called {
                if let Some(info) = obj_infos.get(obj) {
                    if info.methods.contains_key(attr) {
                        if !is_stmt {
                            refusals.push((*range, "unsupported", format!("call {obj}.{attr} as a statement")));
                        }
                    } else if !info.ops.contains_key(attr) {
                        refusals.push((*range, "unknown-name", format!("{obj} has no method {attr}")));
                    }
                }
            }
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
            if let Some(o) = active_sets[i].iter().find(|o| u.inner.contains(*o)) {
                refusals.push((d.name.range, "unsupported", format!("{action} binds {o}, a module object's name, inside it")));
            }
            let ps = &d.parameters;
            if d.is_async || !d.decorator_list.is_empty() || ps.vararg.is_some() || ps.kwarg.is_some() {
                let message = format!("{action} is an action: a plain def, with no decorator, *args or **kwargs");
                refusals.push((d.name.range, "unsupported", message));
                continue;
            }
            let params = self.action_params(file, &name, d, false, &constants, &written_at, &mut domains, &mut guarded, &mut refusals);
            let returns = match d.returns.as_deref() {
                Some(r) => self.ty(file, r).unwrap_or(Type::Var("_".into())),
                None => Type::Var("_".into()),
            };
            let locals: BTreeSet<String> = state.iter().filter(|n| !local(d, u, n)).cloned().collect();
            let mut body = d.body.to_vec();
            let mut writes_set: BTreeSet<String> =
                locals.iter().filter(|n| u.assigned.contains(*n) || u.changed.contains(*n)).cloned().collect();
            writes_set.extend(direct_writes);
            if !obj_infos.is_empty() {
                let mut caller: BTreeSet<String> = u.assigned.difference(&u.global).cloned().collect();
                caller.extend(d.parameters.iter().map(|p| p.name().to_string()));
                rewrite_objects_body(
                    &mut body,
                    true,
                    &obj_infos,
                    &parsed_classes,
                    &local_obj_sets[i],
                    &caller,
                    false,
                    &mut inline_counter,
                    &mut writes_set,
                    &mut refusals,
                );
            }
            AsMethod { state: &locals }.visit_body(&mut body);
            let writes: Vec<String> = writes_set.into_iter().collect();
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
        let obj_props: BTreeMap<String, properties::ObjectProps> = obj_infos
            .iter()
            .map(|(k, info)| {
                (
                    k.clone(),
                    properties::ObjectProps {
                        attrs: info.attrs.clone(),
                        consts: info.consts.clone(),
                        ops: info.ops.clone(),
                        methods: info.methods.keys().cloned().collect(),
                    },
                )
            })
            .collect();
        let taken = binds.iter().map(|b| b.0.as_str()).collect();
        let classed = classes.iter().map(|c| c.name.id.as_str()).collect();
        let values = |action: &str, p: &Param| {
            let key = format!("{name}.{action}.{}", p.name);
            domains.iter().find(|d| d.0 == key).map_or(&[][..], |d| &d.1[..])
        };
        let calls: BTreeMap<&str, Vec<&[Value]>> =
            spec.actions.iter().map(|a| (a.name.as_str(), a.params.iter().map(|p| values(&a.name, p)).collect())).collect();
        let against = properties::Module {
            bound: taken,
            state: &state,
            actions: &actions,
            classes: classed,
            objects: &obj_props,
            enums: &all_enums,
            records: &all_records,
            calls,
            imports_prime: matches!(self.sym(file, "prime"), crate::read::Sym::Lib(m) if m == "prime"),
        };
        let notes: Vec<_> = defs
            .iter()
            .map(|d| (d.name.id.to_string(), self.notes(file, d, actions.contains(d.name.id.as_str()), &against, &mut refusals)))
            .collect();
        self.unread_annotations(file, &body, &mut file_refusals);
        spec.clauses = self.properties(file, &blocks, &against, &mut refusals);
        for (name, notes) in notes {
            let Some(a) = spec.actions.iter_mut().find(|a| a.name == name) else { continue };
            a.requires = notes.requires;
            a.ensures = notes.ensures;
            if let Some(m) = notes.modifies {
                a.frame = m.clone();
                a.modifies = Some(m);
            }
        }
        self.library(file, &spec.clauses, &spec.actions, &mut domains, &mut refusals);
        let has_module = classes.is_empty()
            || !objects.is_empty()
            || !blocks.is_empty()
            || !state.is_empty()
            || defs.iter().any(|d| !d.name.id.starts_with('_'))
            || !refusals.is_empty();
        // a class may call a module's helpers, so what is refused of the module
        // is refused of its classes too
        if !classes.is_empty() {
            file_refusals.append(&mut refusals);
        }
        let has_file_refusals =
            !file_refusals.is_empty() || self.program.diagnostics.iter().any(|d| d.loc.path == self.files[file].path && d.unit.is_none());
        for pc in &parsed_classes {
            if pc.has_public_methods || !instantiated.contains(&pc.name) {
                self.emit_plain_class(file, pc);
            }
        }
        for (range, code, message) in file_refusals {
            let at = self.loc(file, range.start());
            self.diag(code, at, message, None);
        }
        if !has_module {
            return;
        }
        if spec.actions.is_empty() && refusals.is_empty() && !has_file_refusals {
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
            constants: model_consts,
            symmetry: Vec::new(),
            domains,
            guarded,
            types: self.enum_domains(file),
            state_constraint: None,
            action_constraint: None,
            check_deadlock: false,
            by_contract: Vec::new(),
        });
        self.program.specs.push(spec);
    }
}
