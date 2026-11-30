//! Names a module reads but never binds, as Python's scopes resolve them
//! (temporal-typing's front-end, its _names.py).

use std::collections::{HashMap, HashSet};

use ruff_python_ast::visitor::{self, Visitor};
use ruff_python_ast::{self as ast, Expr, ExprContext, Stmt};
use ruff_text_size::{Ranged, TextSize};

use crate::names::GIVEN;

/// Each name `body` reads that nothing binds, and each top-level name read
/// before its first binding: where, and why.
pub(crate) fn undefined(body: &[Stmt]) -> Vec<(TextSize, String)> {
    if top(body).any(|s| matches!(s, Stmt::ImportFrom(i) if i.names.iter().any(|a| &a.name == "*"))) {
        return Vec::new(); // what a star import binds is not known here
    }
    let lazy = body.iter().any(|s| {
        matches!(s, Stmt::ImportFrom(i) if i.module.as_ref().is_some_and(|m| m == "__future__") && i.names.iter().any(|a| &a.name == "annotations"))
    });
    let mut w = Scopes { scopes: vec![Scope::new(Kind::Module, None)], at: 0, lazy };
    w.visit_body(body);
    let bound: HashSet<&str> =
        w.scopes[0].bound.iter().chain(w.scopes.iter().flat_map(|s| s.global.intersection(&s.bound))).map(String::as_str).collect();
    let mut out = Vec::new();
    let mut missing: HashMap<&str, TextSize> = HashMap::new(); // where the module first reads each
    let mut handled: HashSet<&str> = HashSet::new();
    for (i, s) in w.scopes.iter().enumerate() {
        for (name, at) in &s.reads {
            if !w.global(i, name) || bound.contains(name.as_str()) || GIVEN.contains(&name.as_str()) {
                continue;
            }
            if w.in_class_comprehension(i) {
                out.push((*at, format!("'{name}' is not defined: a comprehension in a class body does not see the class's names")));
                handled.insert(name);
            } else {
                missing.entry(name).and_modify(|a| *a = (*a).min(*at)).or_insert(*at);
            }
        }
    }
    let mut missing: Vec<(TextSize, &str)> = missing.into_iter().filter(|(n, _)| !handled.contains(n)).map(|(n, at)| (at, n)).collect();
    missing.sort(); // in the order the module reads them, not the map's
    out.extend(missing.into_iter().map(|(at, n)| (at, format!("'{n}' is not defined"))));
    out.extend(before_binding(body, &bound, lazy));
    out
}

#[derive(PartialEq)]
enum Kind {
    Module,
    Class,
    Function,
    Comprehension,
}

struct Scope {
    kind: Kind,
    parent: Option<usize>,
    bound: HashSet<String>,
    global: HashSet<String>,
    nonlocal: HashSet<String>,
    reads: Vec<(String, TextSize)>,
}

impl Scope {
    fn new(kind: Kind, parent: Option<usize>) -> Self {
        Self { kind, parent, bound: HashSet::new(), global: HashSet::new(), nonlocal: HashSet::new(), reads: Vec::new() }
    }
}

struct Scopes {
    scopes: Vec<Scope>,
    at: usize,
    /// `from __future__ import annotations`: no annotation is run.
    lazy: bool,
}

impl Scopes {
    /// Whether `name`, read in scope `i`, is the module's: not bound in `i`
    /// nor in a function around it, a class's names unseen from within.
    fn global(&self, i: usize, name: &str) -> bool {
        let s = &self.scopes[i];
        if s.kind == Kind::Module || s.global.contains(name) {
            return true;
        }
        if s.bound.contains(name) || s.nonlocal.contains(name) {
            return false;
        }
        let mut p = s.parent;
        while let Some(j) = p {
            let s = &self.scopes[j];
            match s.kind {
                Kind::Module => return true,
                Kind::Class => {}
                _ if s.global.contains(name) => return true,
                _ if s.bound.contains(name) || s.nonlocal.contains(name) => return false,
                _ => {}
            }
            p = s.parent;
        }
        true
    }

    /// Whether scope `i` is a comprehension a class body runs.
    fn in_class_comprehension(&self, mut i: usize) -> bool {
        while self.scopes[i].kind == Kind::Comprehension {
            i = self.scopes[i].parent.unwrap_or_default();
            if self.scopes[i].kind == Kind::Class {
                return true;
            }
        }
        false
    }

    fn bind(&mut self, name: &str) {
        self.scopes[self.at].bound.insert(name.to_string());
    }

    fn enter(&mut self, kind: Kind) -> usize {
        self.scopes.push(Scope::new(kind, Some(self.at)));
        std::mem::replace(&mut self.at, self.scopes.len() - 1)
    }

    fn parameters(&mut self, p: &ast::Parameters, annotated: bool) {
        for d in p.iter_non_variadic_params().filter_map(|x| x.default.as_deref()) {
            self.visit_expr(d);
        }
        if annotated {
            for a in p.iter().filter_map(|x| x.annotation()) {
                self.annotation(a, !self.lazy);
            }
        }
    }

    /// An annotation, read only if it is run.
    fn annotation(&mut self, e: &Expr, run: bool) {
        if run {
            self.visit_expr(e);
        }
    }

    fn comprehension(&mut self, generators: &[ast::Comprehension], elts: &[&Expr]) {
        // the first iterable runs where the comprehension is written
        if let Some(g) = generators.first() {
            self.visit_expr(&g.iter);
        }
        let back = self.enter(Kind::Comprehension);
        for (i, g) in generators.iter().enumerate() {
            if i > 0 {
                self.visit_expr(&g.iter);
            }
            self.visit_expr(&g.target);
            for e in &g.ifs {
                self.visit_expr(e);
            }
        }
        for e in elts {
            self.visit_expr(e);
        }
        self.at = back;
    }
}

impl<'a> Visitor<'a> for Scopes {
    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        match stmt {
            Stmt::FunctionDef(d) => {
                for dec in &d.decorator_list {
                    self.visit_decorator(dec);
                }
                self.parameters(&d.parameters, true);
                if let Some(r) = d.returns.as_deref() {
                    self.annotation(r, !self.lazy);
                }
                self.bind(&d.name);
                let back = self.enter(Kind::Function);
                for p in d.parameters.iter() {
                    self.bind(p.name());
                }
                self.visit_body(&d.body);
                self.at = back;
            }
            Stmt::ClassDef(c) => {
                for dec in &c.decorator_list {
                    self.visit_decorator(dec);
                }
                if let Some(a) = &c.arguments {
                    self.visit_arguments(a);
                }
                self.bind(&c.name);
                let back = self.enter(Kind::Class);
                self.visit_body(&c.body);
                self.at = back;
            }
            Stmt::Global(g) => self.scopes[self.at].global.extend(g.names.iter().map(|n| n.to_string())),
            Stmt::Nonlocal(n) => self.scopes[self.at].nonlocal.extend(n.names.iter().map(|n| n.to_string())),
            Stmt::Import(i) => {
                for a in &i.names {
                    let bound = a.asname.as_ref().map_or_else(|| a.name.split('.').next().unwrap_or_default(), |n| n.as_str());
                    self.bind(bound);
                }
            }
            Stmt::ImportFrom(i) => {
                for a in &i.names {
                    self.bind(a.asname.as_ref().unwrap_or(&a.name));
                }
            }
            Stmt::AnnAssign(a) => {
                if let Some(v) = &a.value {
                    self.visit_expr(v);
                }
                // a function's own annotations are never run
                self.annotation(&a.annotation, !self.lazy && self.scopes[self.at].kind != Kind::Function);
                self.visit_expr(&a.target);
            }
            _ => visitor::walk_stmt(self, stmt),
        }
    }

    fn visit_expr(&mut self, expr: &'a Expr) {
        match expr {
            Expr::Name(n) => match n.ctx {
                ExprContext::Load => self.scopes[self.at].reads.push((n.id.to_string(), n.start())),
                _ => self.bind(&n.id),
            },
            Expr::Lambda(l) => {
                if let Some(p) = &l.parameters {
                    self.parameters(p, false);
                }
                let back = self.enter(Kind::Function);
                for p in l.parameters.iter().flat_map(|p| p.iter()) {
                    self.bind(p.name());
                }
                self.visit_expr(&l.body);
                self.at = back;
            }
            Expr::Named(n) => {
                self.visit_expr(&n.value);
                // bound where the comprehensions around it are written
                let mut i = self.at;
                while self.scopes[i].kind == Kind::Comprehension {
                    i = self.scopes[i].parent.unwrap_or_default();
                }
                if let Expr::Name(t) = &*n.target {
                    self.scopes[i].bound.insert(t.id.to_string());
                }
            }
            Expr::ListComp(c) => self.comprehension(&c.generators, &[&c.elt]),
            Expr::SetComp(c) => self.comprehension(&c.generators, &[&c.elt]),
            Expr::Generator(c) => self.comprehension(&c.generators, &[&c.elt]),
            Expr::DictComp(c) => {
                self.comprehension(&c.generators, &[c.key.as_deref(), Some(&c.value)].into_iter().flatten().collect::<Vec<_>>())
            }
            _ => visitor::walk_expr(self, expr),
        }
    }

    fn visit_except_handler(&mut self, h: &'a ast::ExceptHandler) {
        let ast::ExceptHandler::ExceptHandler(e) = h;
        if let Some(n) = &e.name {
            self.bind(n);
        }
        visitor::walk_except_handler(self, h);
    }

    fn visit_pattern(&mut self, p: &'a ast::Pattern) {
        let name = match p {
            ast::Pattern::MatchAs(m) => m.name.as_ref(),
            ast::Pattern::MatchStar(m) => m.name.as_ref(),
            ast::Pattern::MatchMapping(m) => m.rest.as_ref(),
            _ => None,
        };
        if let Some(n) = name {
            self.bind(n);
        }
        visitor::walk_pattern(self, p);
    }
}

/// Top-level statements, with those under a top-level `if` or `try`: where a star import can be.
fn top(body: &[Stmt]) -> Box<dyn Iterator<Item = &Stmt> + '_> {
    Box::new(body.iter().flat_map(|s| {
        let inner: Vec<&Stmt> = match s {
            Stmt::If(i) => i.body.iter().chain(i.elif_else_clauses.iter().flat_map(|c| &c.body)).collect(),
            Stmt::Try(t) => {
                let handlers = t.handlers.iter().flat_map(|h| &h.as_except_handler().unwrap().body);
                t.body.iter().chain(handlers).chain(&t.orelse).chain(&t.finalbody).collect()
            }
            _ => Vec::new(),
        };
        std::iter::once(s).chain(inner.into_iter().flat_map(|s| top(std::slice::from_ref(s))))
    }))
}

/// Top-level statements that read a module name only a later statement binds.
fn before_binding(body: &[Stmt], bound: &HashSet<&str>, lazy: bool) -> Vec<(TextSize, String)> {
    // past a branch, which statements ran is not known: stop
    let end = body.iter().position(|s| matches!(s, Stmt::If(_)) || matches!(s, Stmt::Try(t) if !t.is_star));
    let flat = &body[..end.map_or(body.len(), |e| e + 1)];
    let mut first: HashMap<String, usize> = HashMap::new();
    for (i, s) in flat.iter().enumerate() {
        for name in binds(s) {
            first.entry(name).or_insert(i);
        }
    }
    let mut out = Vec::new();
    let mut reported = HashSet::new();
    for (i, s) in flat.iter().enumerate() {
        for n in eager_reads(s, lazy) {
            let name = n.id.as_str();
            if first.get(name).is_some_and(|&f| f > i) && bound.contains(name) && reported.insert(name) {
                out.push((n.start(), format!("'{name}' is used before it is defined")));
            }
        }
    }
    out
}

fn binds(s: &Stmt) -> Vec<String> {
    match s {
        Stmt::FunctionDef(d) => vec![d.name.to_string()],
        Stmt::ClassDef(c) => vec![c.name.to_string()],
        Stmt::Import(i) => {
            i.names.iter().map(|a| a.asname.as_ref().unwrap_or(&a.name).split('.').next().unwrap_or_default().to_string()).collect()
        }
        Stmt::ImportFrom(i) => i.names.iter().map(|a| a.asname.as_ref().unwrap_or(&a.name).to_string()).collect(),
        _ => {
            let mut names = Names { all: true, out: Vec::new() };
            names.visit_stmt(s);
            names.out.into_iter().filter(|n| n.ctx == ExprContext::Store).map(|n| n.id.to_string()).collect()
        }
    }
}

/// Names a top-level statement reads when it runs: not those in function bodies or lambdas.
fn eager_reads(s: &Stmt, lazy: bool) -> Vec<&ast::ExprName> {
    let mut roots: Vec<&Expr> = Vec::new();
    match s {
        Stmt::FunctionDef(d) => {
            roots.extend(d.decorator_list.iter().map(|x| &x.expression));
            roots.extend(d.parameters.iter_non_variadic_params().filter_map(|p| p.default.as_deref()));
            if !lazy {
                let p = &d.parameters;
                roots.extend(p.args.iter().chain(&p.kwonlyargs).filter_map(|x| x.annotation()));
                roots.extend(d.returns.as_deref());
            }
        }
        Stmt::ClassDef(c) => {
            roots.extend(c.decorator_list.iter().map(|x| &x.expression));
            roots.extend(c.arguments.iter().flat_map(|a| a.args.iter().chain(a.keywords.iter().map(|k| &k.value))));
        }
        Stmt::If(i) => roots.push(&i.test),
        Stmt::Try(t) if !t.is_star => {}
        Stmt::AnnAssign(a) => {
            roots.extend(a.value.as_deref());
            if !lazy {
                roots.push(&a.annotation);
            }
        }
        Stmt::Import(_) | Stmt::ImportFrom(_) => {}
        _ => {
            let mut names = Names { all: false, out: Vec::new() };
            names.visit_stmt(s);
            return names.out.into_iter().filter(|n| n.ctx == ExprContext::Load).collect();
        }
    }
    let mut names = Names { all: false, out: Vec::new() };
    for r in roots {
        names.visit_expr(r);
    }
    names.out.into_iter().filter(|n| n.ctx == ExprContext::Load).collect()
}

/// The names under a node: all of them, or not those in functions and lambdas.
struct Names<'a> {
    all: bool,
    out: Vec<&'a ast::ExprName>,
}

impl<'a> Visitor<'a> for Names<'a> {
    fn visit_stmt(&mut self, s: &'a Stmt) {
        if self.all || !matches!(s, Stmt::FunctionDef(_)) {
            visitor::walk_stmt(self, s);
        }
    }

    fn visit_expr(&mut self, e: &'a Expr) {
        match e {
            Expr::Name(n) => self.out.push(n),
            Expr::Lambda(_) if !self.all => {}
            _ => visitor::walk_expr(self, e),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::undefined;

    /// The line and name of each name not defined, in order.
    fn missing(source: &str) -> Vec<(usize, String)> {
        let parsed = ruff_python_parser::parse_module(source).unwrap();
        let mut out: Vec<(usize, String)> = undefined(&parsed.syntax().body)
            .into_iter()
            .map(|(at, why)| (source[..at.to_usize()].lines().count(), why.split('\'').nth(1).unwrap_or_default().to_string()))
            .collect();
        out.sort();
        out
    }

    #[test]
    fn in_the_order_the_module_reads_them() {
        let source = "a\nb\nc\nd\ne\nf\ng\nh\n";
        for _ in 0..8 {
            let order: Vec<String> = undefined(&ruff_python_parser::parse_module(source).unwrap().syntax().body)
                .into_iter()
                .map(|(_, why)| why.split('\'').nth(1).unwrap_or_default().to_string())
                .collect();
            assert_eq!(order, ["a", "b", "c", "d", "e", "f", "g", "h"]);
        }
    }

    #[test]
    fn where_the_module_reads_it() {
        let source = "squares = [i * i for i in range(3)]
leaked = i
counted = [(last := k) for k in range(3)]
after = last

def doubled(n):
    return n * 2

halved = n // 2

def make():
    step = 2
    class Inner:
        steps = [step for _ in range(2)]
        lost = [gone for _ in range(2)]
";
        let want = [(2, "i"), (9, "n"), (15, "gone")].map(|(l, n)| (l, n.to_string()));
        assert_eq!(missing(source), want);
    }
}
