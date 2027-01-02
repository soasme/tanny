//! Method bodies as TLA⁺ (checker.md §4.3). A body runs on a record: its
//! state variables `s_x`, its locals `l_x`, and how it stopped, `o`: "go"
//! while it runs on, "ret", "raise", "assert" (at `line`), "brk" or "cnt".
//! Each statement maps the record to the next; a loop is a recursive
//! operator.

use std::path::Path;

use ruff_python_ast::visitor::{Visitor, walk_expr};
use ruff_python_ast::{self as ast, Expr, Stmt};
use ruff_text_size::Ranged;
use tanny_frontend::{Program, RecordField, Type};

use crate::expr::{ANY, Cx, Mode, any, elem, hashable_with, is_bool, is_int, join, never_equal_with, parts};
use crate::{Error, Result, T};

/// Names a `match` pattern binds, in source order.
fn pattern_locals(p: &ast::Pattern, out: &mut Vec<String>) {
    fn push(out: &mut Vec<String>, id: &ast::Identifier) {
        let name = id.id.to_string();
        if !out.contains(&name) {
            out.push(name);
        }
    }
    match p {
        ast::Pattern::MatchAs(m) => {
            if let Some(inner) = &m.pattern {
                pattern_locals(inner, out);
            }
            if let Some(n) = &m.name {
                push(out, n);
            }
        }
        ast::Pattern::MatchStar(m) => {
            if let Some(n) = &m.name {
                push(out, n);
            }
        }
        ast::Pattern::MatchSequence(s) => s.patterns.iter().for_each(|x| pattern_locals(x, out)),
        ast::Pattern::MatchMapping(m) => {
            for item in &m.items {
                match item {
                    ast::MappingPatternItem::KeyPatternPair { pattern, .. } => pattern_locals(pattern, out),
                    ast::MappingPatternItem::Rest(n) => push(out, n),
                }
            }
        }
        ast::Pattern::MatchOr(o) => o.patterns.iter().for_each(|x| pattern_locals(x, out)),
        ast::Pattern::MatchClass(c) => c.arguments.items.iter().for_each(|x| pattern_locals(x.pattern(), out)),
        ast::Pattern::MatchValue(_) | ast::Pattern::MatchSingleton(_) => {}
    }
}

/// Whether a `match` pattern matches every value.
fn irrefutable(p: &ast::Pattern) -> bool {
    match p {
        ast::Pattern::MatchAs(m) => m.pattern.as_deref().is_none_or(irrefutable),
        ast::Pattern::MatchOr(o) => o.patterns.iter().any(irrefutable),
        _ => false,
    }
}

/// The locals a body assigns, in order.
pub fn locals(body: &[Stmt]) -> Vec<String> {
    fn target(e: &Expr, out: &mut Vec<String>) {
        match e {
            Expr::Name(n) if !out.contains(&n.id.to_string()) => out.push(n.id.to_string()),
            Expr::Tuple(t) => t.elts.iter().for_each(|x| target(x, out)),
            _ => {}
        }
    }
    fn walk(body: &[Stmt], out: &mut Vec<String>) {
        for s in body {
            match s {
                Stmt::Assign(a) => a.targets.iter().for_each(|t| target(t, out)),
                Stmt::AugAssign(a) => target(&a.target, out),
                Stmt::AnnAssign(a) => target(&a.target, out),
                Stmt::For(f) => {
                    target(&f.target, out);
                    walk(&f.body, out);
                }
                Stmt::While(w) => walk(&w.body, out),
                Stmt::If(i) => {
                    walk(&i.body, out);
                    for c in &i.elif_else_clauses {
                        walk(&c.body, out);
                    }
                }
                Stmt::Match(m) => {
                    for c in &m.cases {
                        pattern_locals(&c.pattern, out);
                        walk(&c.body, out);
                    }
                }
                _ => {}
            }
        }
    }
    let mut out = Vec::new();
    walk(body, &mut out);
    out
}

/// Whether `x = value` gives `x` a value nothing else holds, as
/// temporal-typing's front-end decides it.
fn is_fresh(program: &Program, path: &Path, value: &Expr) -> bool {
    match value {
        Expr::List(_)
        | Expr::Set(_)
        | Expr::Dict(_)
        | Expr::Tuple(_)
        | Expr::ListComp(_)
        | Expr::SetComp(_)
        | Expr::DictComp(_)
        | Expr::NumberLiteral(_)
        | Expr::StringLiteral(_)
        | Expr::BooleanLiteral(_)
        | Expr::NoneLiteral(_)
        | Expr::BinOp(_)
        | Expr::UnaryOp(_)
        | Expr::Compare(_) => true,
        // `a or b` gives one of them
        Expr::BoolOp(b) => b.values.iter().all(|v| is_fresh(program, path, v)),
        Expr::Subscript(s) => matches!(&*s.slice, Expr::Slice(_)),
        Expr::Call(c) => match &*c.func {
            Expr::Name(n) => match program.record(path, n.id.as_str()) {
                // a field's value can be changed through the record, so what
                // is given for one that can change must be fresh too
                Some(rec) => {
                    let fresh =
                        |f: Option<&RecordField>, v: &Expr| f.is_some_and(|f| !mutable(program, path, &f.ty) || is_fresh(program, path, v));
                    c.arguments.args.iter().enumerate().all(|(i, v)| fresh(rec.fields.get(i), v))
                        && c.arguments
                            .keywords
                            .iter()
                            .all(|k| fresh(rec.fields.iter().find(|f| Some(f.name.as_str()) == k.arg.as_deref()), &k.value))
                }
                None => ["list", "tuple", "set", "frozenset", "dict", "sorted"].contains(&n.id.as_str()),
            },
            Expr::Attribute(a) => a.attr.id.as_str() == "copy" && !own_call(value),
            _ => false,
        },
        _ => false,
    }
}

/// Whether a value of the type can change in place, or holds one that can.
fn mutable(program: &Program, path: &Path, t: &Type) -> bool {
    match t.bare() {
        Type::Seq { list: true, .. } | Type::Set { frozen: false, .. } | Type::Dict(..) => true,
        Type::Record(name) => {
            program.record(path, name).is_none_or(|r| !r.frozen || r.fields.iter().any(|f| mutable(program, path, &f.ty)))
        }
        Type::Union(ts) => ts.iter().any(|x| mutable(program, path, x)),
        t => elem(t).is_some_and(|x| mutable(program, path, &x)),
    }
}

/// Whether what the type holds can change in place.
fn nested(program: &Program, path: &Path, t: &Type) -> bool {
    match t.bare() {
        Type::Dict(k, v) => mutable(program, path, k) || mutable(program, path, v),
        Type::Record(name) => program.record(path, name).is_none_or(|r| r.fields.iter().any(|f| mutable(program, path, &f.ty))),
        Type::Union(ts) => ts.iter().any(|x| nested(program, path, x)),
        t => elem(t).is_some_and(|x| mutable(program, path, &x)),
    }
}

/// Whether what `value`, of type `t`, gives holds nothing that changes in
/// place and is held elsewhere too: Python keeps a reference where tanny
/// copies the value.
fn unshared(program: &Program, path: &Path, value: &Expr, t: &Type) -> bool {
    if !mutable(program, path, t) {
        return true;
    }
    let each = |xs: &[Expr]| elem(t).is_some_and(|x| xs.iter().all(|e| unshared(program, path, e, &x)));
    let item = |e: &Expr| matches!(t.bare(), Type::Dict(_, v) if unshared(program, path, e, v));
    match value {
        Expr::List(l) => each(&l.elts),
        Expr::Set(l) => each(&l.elts),
        Expr::Tuple(l) => each(&l.elts),
        Expr::ListComp(c) => each(std::slice::from_ref(&*c.elt)),
        Expr::SetComp(c) => each(std::slice::from_ref(&*c.elt)),
        Expr::Dict(d) => d.items.iter().all(|i| item(&i.value)),
        Expr::DictComp(c) => item(&c.value),
        Expr::If(i) => unshared(program, path, &i.body, t) && unshared(program, path, &i.orelse, t),
        Expr::Named(_) => false,
        Expr::Call(c)
            if let Expr::Name(n) = &*c.func
                && let Some(rec) = program.record(path, n.id.as_str()) =>
        {
            let pos_ok =
                c.arguments.args.iter().enumerate().all(|(i, a)| rec.fields.get(i).is_some_and(|f| unshared(program, path, a, &f.ty)));
            let kw_ok = c.arguments.keywords.iter().all(|kw| {
                kw.arg
                    .as_ref()
                    .and_then(|k| rec.fields.iter().find(|f| f.name == k.id.as_str()))
                    .is_some_and(|f| unshared(program, path, &kw.value, &f.ty))
            });
            pos_ok && kw_ok
        }
        value => !nested(program, path, t) && !own_call(value) && (is_fresh(program, path, value) || combined(value)),
    }
}

/// Whether `e` is a set method that gives a new set.
fn combined(e: &Expr) -> bool {
    matches!(e, Expr::Call(c) if matches!(&*c.func, Expr::Attribute(a)
        if ["union", "intersection", "difference", "symmetric_difference"].contains(&a.attr.id.as_str())))
}

/// Whether the module defines any `NamedTuple` with a mutable field.
fn has_mutable_namedtuple(program: &Program, path: &Path) -> bool {
    program.records.iter().any(|(p, r)| p == path && r.is_tuple && r.fields.iter().any(|f| mutable(program, path, &f.ty)))
}

/// What a copy of `e` still holds: nothing of a value a name holds, whose
/// items nothing changes through it (unless a `NamedTuple` may hold a mutable
/// field, whose items can be changed through its attribute).
fn copied(program: &Program, path: &Path, e: &Expr) -> Vec<String> {
    if !has_mutable_namedtuple(program, path) && root(e).is_some() { Vec::new() } else { held(program, path, e) }
}

/// Whether what `name` names, as `held` gives it, is a value of one of the
/// variables in `changed`. `self` alone, or a property or method of it, may
/// give any of them.
fn reaches(spec: Option<&tanny_frontend::Spec>, name: &str, changed: &[String]) -> bool {
    let Some(spec) = spec else { return false };
    let attr = match name.strip_prefix("self.") {
        Some(a) => a,
        None if name == "self" => "",
        None => return false,
    };
    let data = spec.variables.iter().any(|v| v.name == attr) || spec.constants.iter().any(|c| c.name == attr);
    if data { changed.iter().any(|c| c == attr) } else { !changed.is_empty() }
}

/// Whether `e` calls a method of `self`.
fn own_call(e: &Expr) -> bool {
    matches!(e, Expr::Call(c) if matches!(&*c.func, Expr::Attribute(a)
        if matches!(&*a.value, Expr::Name(n) if n.id.as_str() == "self")))
}

/// The names, and `self.x`, whose values what `e` gives may be or hold: all
/// it mentions, except where it is known to copy them.
fn held(program: &Program, path: &Path, e: &Expr) -> Vec<String> {
    let all = |xs: &[Expr]| xs.iter().flat_map(|x| held(program, path, x)).collect::<Vec<_>>();
    let copies = |xs: &[Expr]| xs.iter().flat_map(|x| copied(program, path, x)).collect::<Vec<_>>();
    match e {
        Expr::NumberLiteral(_) | Expr::StringLiteral(_) | Expr::BooleanLiteral(_) | Expr::NoneLiteral(_) | Expr::Compare(_) => Vec::new(),
        Expr::Name(n) => vec![n.id.to_string()],
        Expr::Attribute(a) if matches!(&*a.value, Expr::Name(n) if n.id.as_str() == "self") => vec![format!("self.{}", a.attr.id)],
        // a slice is a copy
        Expr::Subscript(s) if matches!(&*s.slice, Expr::Slice(_)) => copied(program, path, &s.value),
        Expr::Subscript(s) => held(program, path, &s.value),
        Expr::List(l) => all(&l.elts),
        Expr::Set(l) => all(&l.elts),
        Expr::Tuple(l) => all(&l.elts),
        Expr::If(i) => [held(program, path, &i.body), held(program, path, &i.orelse)].concat(),
        Expr::BoolOp(b) => all(&b.values),
        Expr::BinOp(b) => [copied(program, path, &b.left), copied(program, path, &b.right)].concat(),
        _ if own_call(e) => vec!["self".to_string()],
        Expr::Call(c) => match &*c.func {
            Expr::Name(n) if ["len", "sum", "any", "all", "abs", "int", "bool", "str", "range"].contains(&n.id.as_str()) => Vec::new(),
            Expr::Name(n) if ["list", "tuple", "set", "frozenset", "dict", "sorted"].contains(&n.id.as_str()) => copies(&c.arguments.args),
            Expr::Attribute(a) if a.attr.id.as_str() == "copy" => copied(program, path, &a.value),
            Expr::Attribute(a) if combined(e) => [copied(program, path, &a.value), copies(&c.arguments.args)].concat(),
            _ => mentioned(e),
        },
        e => mentioned(e),
    }
}

/// Every name, and `self.x`, anywhere in `e`.
fn mentioned(e: &Expr) -> Vec<String> {
    struct Names(Vec<String>);
    impl<'a> Visitor<'a> for Names {
        fn visit_expr(&mut self, e: &'a Expr) {
            match e {
                Expr::Name(n) => self.0.push(n.id.to_string()),
                Expr::Attribute(a) if matches!(&*a.value, Expr::Name(n) if n.id.as_str() == "self") => {
                    self.0.push(format!("self.{}", a.attr.id))
                }
                e => walk_expr(self, e),
            }
        }
    }
    let mut names = Names(Vec::new());
    names.visit_expr(e);
    names.0
}

/// As `held`, the names whose own values are held twice once `e` is stored:
/// an element read from one is held, but not the value it was read from,
/// which keeps its place alone, as nothing changes an item through it (unless
/// a `NamedTuple` may hold a mutable field, which can be mutated by attribute).
fn stored(program: &Program, path: &Path, e: &Expr) -> Vec<String> {
    let all = |xs: &[Expr]| xs.iter().flat_map(|x| stored(program, path, x)).collect::<Vec<_>>();
    match e {
        Expr::Subscript(s) if !matches!(&*s.slice, Expr::Slice(_)) && root(&s.value).is_some() => {
            if has_mutable_namedtuple(program, path) {
                held(program, path, e)
            } else {
                Vec::new()
            }
        }
        Expr::List(l) => all(&l.elts),
        Expr::Set(l) => all(&l.elts),
        Expr::Tuple(l) => all(&l.elts),
        Expr::If(i) => [stored(program, path, &i.body), stored(program, path, &i.orelse)].concat(),
        Expr::BoolOp(b) => all(&b.values),
        _ => held(program, path, e),
    }
}

/// What `value`, of type `ty`, holds is held where it is stored too: no
/// local of those is alone with its value any more, nor is a record one of
/// whose fields is `target`, as it can be changed through the record.
fn share(program: &Program, cx: &mut Cx, target: Option<&Expr>, value: &Expr, ty: &Type) {
    if !unshared(program, &cx.path, value, ty) {
        let mut stored = stored(program, &cx.path, value);
        stored.extend(target.filter(|t| t.is_attribute_expr()).and_then(root));
        cx.fresh.retain(|f| !stored.contains(f));
    }
}

/// The variables of `spec` whose values `body` changes in place.
fn changed_fields(program: &Program, path: &Path, spec: &tanny_frontend::Spec, body: &[Stmt]) -> Vec<String> {
    changed(body)
        .iter()
        .filter_map(|n| n.strip_prefix("self."))
        .filter(|n| spec.variables.iter().any(|v| v.name == *n && mutable(program, path, &v.ty)))
        .map(String::from)
        .collect()
}

/// The names, or `self.x`, a body changes in place.
fn changed(body: &[Stmt]) -> Vec<String> {
    fn is_in_place_target(t: &Expr) -> bool {
        t.is_subscript_expr() || matches!(t, Expr::Attribute(a) if !matches!(&*a.value, Expr::Name(n) if n.id.as_str() == "self"))
    }
    fn walk(body: &[Stmt], out: &mut Vec<String>) {
        let mutated = |t: &Expr, out: &mut Vec<String>| {
            let targets = match t {
                Expr::Tuple(t) => t.elts.iter().collect(),
                t => vec![t],
            };
            out.extend(targets.into_iter().filter(|t| is_in_place_target(t)).filter_map(root));
        };
        let popped = |v: &Expr, out: &mut Vec<String>| {
            if let Expr::Call(c) = v
                && let Expr::Attribute(a) = &*c.func
                && a.attr.id.as_str() == "pop"
            {
                out.extend(root(&a.value));
            }
        };
        for s in body {
            match s {
                Stmt::Assign(a) => {
                    a.targets.iter().for_each(|t| mutated(t, out));
                    popped(&a.value, out);
                }
                Stmt::AnnAssign(a) => {
                    mutated(&a.target, out);
                    if let Some(v) = &a.value {
                        popped(v, out);
                    }
                }
                Stmt::AugAssign(a) => out.extend(root(&a.target)),
                Stmt::Delete(d) => d.targets.iter().for_each(|t| mutated(t, out)),
                Stmt::Expr(e) => {
                    if let Expr::Call(c) = &*e.value
                        && let Expr::Attribute(a) = &*c.func
                    {
                        out.extend(root(&a.value));
                    }
                }
                Stmt::For(f) => {
                    mutated(&f.target, out);
                    walk(&f.body, out)
                }
                Stmt::While(w) => walk(&w.body, out),
                Stmt::If(i) => {
                    walk(&i.body, out);
                    i.elif_else_clauses.iter().for_each(|c| walk(&c.body, out));
                }
                Stmt::Match(m) => m.cases.iter().for_each(|c| walk(&c.body, out)),
                _ => {}
            }
        }
    }
    let mut out = Vec::new();
    walk(body, &mut out);
    out
}

/// The name, or `self.x`, an expression reads its value out of.
fn root(e: &Expr) -> Option<String> {
    match e {
        Expr::Name(n) => Some(n.id.to_string()),
        Expr::Attribute(a) if matches!(&*a.value, Expr::Name(n) if n.id.as_str() == "self") => Some(format!("self.{}", a.attr.id)),
        Expr::Attribute(a) => root(&a.value),
        Expr::Subscript(s) => root(&s.value),
        _ => None,
    }
}

/// The locals a body may leave holding a value that is shared: assigned one
/// that is not fresh, unpacked, a loop's target, or stored elsewhere.
fn made_shared(program: &Program, path: &Path, body: &[Stmt], out: &mut Vec<String>) {
    fn names(e: &Expr, out: &mut Vec<String>) {
        match e {
            Expr::Name(n) => out.push(n.id.to_string()),
            Expr::Tuple(t) => t.elts.iter().for_each(|x| names(x, out)),
            Expr::Attribute(_) => out.extend(root(e)),
            _ => {}
        }
    }
    for s in body {
        match s {
            Stmt::Assign(a) => out.extend(stored(program, path, &a.value)),
            Stmt::AnnAssign(a) => out.extend(a.value.as_deref().map(|v| stored(program, path, v)).unwrap_or_default()),
            Stmt::For(f) => out.extend(copied(program, path, &f.iter)),
            _ => {}
        }
        match s {
            Stmt::Expr(e) => {
                if let Expr::Call(c) = &*e.value {
                    // extend and update add what the argument holds, not it
                    let copies = matches!(&*c.func, Expr::Attribute(a) if ["extend", "update"].contains(&a.attr.id.as_str()));
                    out.extend(c.arguments.args.iter().flat_map(
                        |x| {
                            if copies { copied(program, path, x) } else { stored(program, path, x) }
                        },
                    ));
                }
            }
            Stmt::Assign(a) => match a.targets.as_slice() {
                [Expr::Name(_) | Expr::Attribute(_)] if is_fresh(program, path, &a.value) => {}
                ts => ts.iter().for_each(|t| names(t, out)),
            },
            Stmt::AnnAssign(a) if !a.value.as_deref().is_some_and(|v| is_fresh(program, path, v)) => names(&a.target, out),
            Stmt::For(f) => {
                names(&f.target, out);
                made_shared(program, path, &f.body, out);
            }
            Stmt::While(w) => made_shared(program, path, &w.body, out),
            Stmt::If(i) => {
                made_shared(program, path, &i.body, out);
                i.elif_else_clauses.iter().for_each(|c| made_shared(program, path, &c.body, out));
            }
            Stmt::Match(m) => {
                let mut pnames = Vec::new();
                for c in &m.cases {
                    pattern_locals(&c.pattern, &mut pnames);
                }
                if !pnames.is_empty() {
                    out.extend(stored(program, path, &m.subject));
                    out.extend(pnames);
                }
                for c in &m.cases {
                    made_shared(program, path, &c.body, out);
                }
            }
            _ => {}
        }
    }
}

fn set_fresh(cx: &mut Cx, target: &Expr, fresh: bool) {
    match target {
        Expr::Name(n) => {
            cx.fresh.retain(|f| f != n.id.as_str());
            if fresh {
                cx.fresh.push(n.id.to_string());
            }
        }
        Expr::Tuple(t) => t.elts.iter().for_each(|x| set_fresh(cx, x, false)),
        _ => {}
    }
}

/// The locals fresh on both paths.
fn meet(a: &[String], b: &[String]) -> Vec<String> {
    a.iter().filter(|x| b.contains(x)).cloned().collect()
}

/// Whether a body may raise.
pub(crate) fn raises(body: &[Stmt]) -> bool {
    body.iter().any(|s| match s {
        Stmt::Raise(_) => true,
        Stmt::If(i) => raises(&i.body) || i.elif_else_clauses.iter().any(|c| raises(&c.body)),
        Stmt::For(f) => raises(&f.body),
        Stmt::While(w) => raises(&w.body),
        Stmt::Match(m) => m.cases.iter().any(|c| raises(&c.body)),
        _ => false,
    })
}

/// Whether a body never reaches its end: it returns or raises on each path.
fn ends(body: &[Stmt]) -> bool {
    match body.last() {
        Some(Stmt::Return(_) | Stmt::Raise(_)) => true,
        Some(Stmt::If(i)) => {
            ends(&i.body)
                && i.elif_else_clauses.last().is_some_and(|c| c.test.is_none())
                && i.elif_else_clauses.iter().all(|c| ends(&c.body))
        }
        Some(Stmt::Match(m)) => {
            m.cases.iter().any(|c| c.guard.is_none() && irrefutable(&c.pattern)) && m.cases.iter().all(|c| ends(&c.body))
        }
        _ => false,
    }
}

/// What a body's statement changes: a local, or a state variable.
enum Place {
    Local(String),
    State(String),
}

impl Place {
    fn field(&self) -> String {
        match self {
            Place::Local(n) => format!("l_{n}"),
            Place::State(n) => format!("s_{n}"),
        }
    }
}

impl<'p> T<'p> {
    /// A change in place of `place`: refused when it is a local that may
    /// share its value with the state or a caller.
    fn changes(&self, cx: &Cx, place: &Place, at: &impl Ranged) -> Result<()> {
        match place {
            Place::Local(n) if !cx.fresh.contains(n) => {
                Err(self.unsupported(cx, at, format!("{n} may be shared with the state or a caller; change a copy, as in {n} = list({n})")))
            }
            _ => Ok(()),
        }
    }

    /// Refuses keeping `value`, of type `ty`, in `place` where Python would
    /// keep a reference that a later change in place shows through. A local
    /// lasts the step, so only this body's changes show; the state lasts, so
    /// any action's do.
    ///
    /// `item` is that `value` goes into the container `place` holds, through
    /// which nothing changes it again.
    fn keeps(&self, cx: &Cx, place: &Place, item: bool, value: &Expr, ty: &Type) -> Result<()> {
        // `self.x = self.x` makes no second holder
        let same = !item
            && matches!((place, value), (Place::State(f), Expr::Attribute(a))
                if a.attr.id.as_str() == f && matches!(&*a.value, Expr::Name(n) if n.id.as_str() == "self"));
        if same || unshared(self.program, &cx.path, value, ty) {
            return Ok(());
        }
        let changed = |n: &str, by: &[String]| reaches(cx.spec, n, by);
        let shows = match place {
            Place::Local(_) => held(self.program, &cx.path, value).iter().any(|n| changed(n, &cx.changes_here)),
            Place::State(f) => match (value, !item) {
                // a local alone with its value, which holds nothing that changes
                (Expr::Name(n), direct) if !nested(self.program, &cx.path, ty) && cx.fresh.iter().any(|x| x == n.id.as_str()) => {
                    direct && cx.changes_here.contains(f)
                }
                (_, direct) => {
                    direct && cx.changes_ever.contains(f)
                        || held(self.program, &cx.path, value)
                            .iter()
                            .any(|n| changed(n, &cx.changes_ever) || cx.assigned.contains(n) && !cx.changes_ever.is_empty())
                }
            },
        };
        if shows {
            return Err(self.unsupported(
                cx,
                value,
                "Python would share this value where tanny copies it; keep a copy, as list(x), set(x) or dict(x) of values that do not change",
            ));
        }
        Ok(())
    }

    /// The record a body starts from: `state` gives each variable's value.
    pub(crate) fn start(&self, cx: &Cx, state: impl Fn(&str) -> String, locals: &[String], params: &[tanny_frontend::Param]) -> String {
        let mut fields: Vec<String> = Vec::new();
        if let Some(spec) = cx.spec {
            for v in &spec.variables {
                fields.push(format!("s_{} |-> {}", v.name, state(&v.name)));
            }
        }
        for l in locals {
            // a parameter the body assigns starts as the argument
            let init = if params.iter().any(|p| &p.name == l) { format!("a_{l}") } else { "Undef".into() };
            fields.push(format!("l_{l} |-> {init}"));
        }
        fields.extend(["o |-> \"go\"".into(), "ret |-> None".into(), "line |-> 0".into()]);
        format!("[{}]", fields.join(", "))
    }

    /// A function's or action's body, run from `st0`: one that reaches its
    /// end returns None.
    pub(crate) fn lower_body(&self, cx: &mut Cx, body: &[Stmt]) -> Result<String> {
        if !ends(body)
            && let Some(s) = body.last()
        {
            if let Some(inf) = &cx.inferred {
                inf.borrow_mut().push(Type::None);
            } else {
                self.of_type(cx, s, &cx.returns, &Type::None)?;
            }
        }
        if let Some(spec) = cx.spec {
            cx.changes_here = changed_fields(self.program, &cx.path, spec, body);
            let bodies = || spec.actions.iter().filter_map(|a| a.body.as_deref());
            cx.changes_ever = bodies().flat_map(|b| changed_fields(self.program, &cx.path, spec, b)).collect();
        }
        self.block(cx, body, "st0")
    }

    /// A body run from the record `st`, as an expression of the record it ends with.
    pub(crate) fn block(&self, cx: &mut Cx, body: &[Stmt], st: &str) -> Result<String> {
        let mut lets = Vec::new();
        let mut cur = st.to_string();
        let mut may_stop = false;
        for s in body {
            let mut here = cx.clone();
            here.mode = Mode::Body(cur.clone());
            let (e, stops) = self.stmt(&mut here, s, &cur)?;
            cx.locals = here.locals;
            cx.fresh = here.fresh;
            let e = self.mark(cx, s, e);
            if e == cur {
                continue;
            }
            let next = self.fresh("st");
            let e = if may_stop { format!("IF {cur}.o # \"go\" THEN {cur} ELSE {e}") } else { e };
            lets.push(format!("{next} == {e}"));
            cur = next;
            may_stop |= stops;
        }
        Ok(if lets.is_empty() { cur } else { format!("LET {} IN {cur}", lets.join("\n      ")) })
    }

    /// The statement `s`, whose record is `e`, marked as run where it is
    /// marked: the first time it is evaluated it prints its mark.
    fn mark(&self, cx: &Cx, s: &Stmt, e: String) -> String {
        let (Some(marks), Some(action)) = (&self.marks, &cx.marked) else { return e };
        marks.borrow_mut().push((action.clone(), self.program.locate(&cx.path, s.range().start().to_usize())));
        let k = marks.borrow().len();
        let m = self.fresh("m");
        format!("LET {m} == {e} IN IF TLCGet({k}) = 1 \\/ (PrintT(\"tanny-run|{k}\") /\\ TLCSet({k}, 1)) THEN {m} ELSE {m}")
    }

    /// `n` is assigned a value of type `ty`: from here on it is a known name,
    /// as temporal-typing reads a body, in order.
    fn set_local_type(cx: &mut Cx, n: &str, ty: Type) {
        match cx.locals.iter_mut().find(|l| l.0 == n) {
            Some(l) => l.1 = join(std::mem::replace(&mut l.1, ANY), ty),
            None => cx.locals.push((n.to_string(), ty)),
        }
    }

    /// A loop's turns, translated by `turn` from the locals `cx` holds: a
    /// later turn finds a local of any type an earlier one assigned it, so
    /// the loop is translated again, from those types, until a turn gives
    /// its locals no type they did not hold. What a translation thrown away
    /// made is dropped.
    fn turns<'c, R>(&self, cx: &mut Cx<'c>, at: &Stmt, turn: impl Fn(&Cx<'c>) -> Result<(R, Cx<'c>)>) -> Result<(R, Cx<'c>)> {
        for _ in 0..8 {
            let made = self.checkpoint();
            let (r, inner) = turn(cx)?;
            let mut entry = cx.locals.clone();
            for (n, ty) in &mut entry {
                if let Some((_, t)) = inner.locals.iter().find(|l| &l.0 == n) {
                    *ty = join(std::mem::replace(ty, ANY), t.clone());
                }
            }
            if entry == cx.locals {
                return Ok((r, inner));
            }
            self.rollback(made);
            cx.locals = entry;
        }
        Err(self.unsupported(cx, at, "a local's type grows on every turn of this loop: give a local values of one type"))
    }

    /// After a branch: what either path assigned is known, of either type.
    fn merge(cx: &mut Cx, path: &Cx) {
        for (n, ty) in &path.locals {
            Self::set_local_type(cx, n, ty.clone());
        }
    }

    fn place(&self, cx: &Cx, e: &Expr) -> Result<Place> {
        match e {
            Expr::Name(n) => Ok(Place::Local(n.id.to_string())),
            Expr::Attribute(a) if matches!(&*a.value, Expr::Name(n) if n.id.as_str() == "self") => {
                let name = a.attr.id.to_string();
                let spec = cx.spec.ok_or_else(|| self.unsupported(cx, e, "self outside a specification"))?;
                if spec.constants.iter().any(|c| c.name == name) {
                    return Err(Error::User {
                        code: "bad-write",
                        loc: self.program.locate(&cx.path, e.range().start().to_usize()),
                        message: format!("{name} is a constant"),
                    });
                }
                if spec.actions.iter().any(|a| a.name == name) || spec.operators.iter().any(|o| o.name == name) {
                    return Err(Error::User {
                        code: "bad-write",
                        loc: self.program.locate(&cx.path, e.range().start().to_usize()),
                        message: format!("{name} is not a variable; it cannot be assigned"),
                    });
                }
                if !spec.variables.iter().any(|v| v.name == name) {
                    return Err(Error::User {
                        code: "unknown-name",
                        loc: self.program.locate(&cx.path, e.range().start().to_usize()),
                        message: format!("{} declares no variable {name}", spec.name),
                    });
                }
                Ok(Place::State(name))
            }
            _ => Err(self.unsupported(cx, e, "this assignment target is not supported")),
        }
    }

    /// Walk a nested dataclass attribute chain (`self.p.x` or `p.a.b`) to its
    /// root `Place`, checking `frozen` on the owning dataclass when `for_write`.
    fn attr_chain(&self, cx: &Cx, target: &Expr, for_write: bool) -> Result<(Place, Vec<String>, Type)> {
        let mut attrs: Vec<&ast::ExprAttribute> = Vec::new();
        let mut base = target;
        while let Expr::Attribute(a) = base {
            if matches!(&*a.value, Expr::Name(n) if n.id.as_str() == "self") {
                break;
            }
            attrs.push(a);
            base = &a.value;
        }
        if attrs.is_empty() || std::ptr::eq(base, target) {
            return Err(self.unsupported(cx, target, "this assignment target is not supported"));
        }
        attrs.reverse();
        let root_place = self.place(cx, base)?;
        let mut cur_ty = match &root_place {
            Place::State(n) => cx.spec.expect("a state").variables.iter().find(|v| &v.name == n).expect("declared").ty.clone(),
            Place::Local(n) => cx.locals.iter().find(|(k, _)| k == n).map(|(_, t)| t.clone()).unwrap_or(ANY),
        };
        let mut field_names = Vec::with_capacity(attrs.len());
        let len = attrs.len();
        for (i, a) in attrs.iter().enumerate() {
            let Type::Record(rec_name) = cur_ty.bare().clone() else {
                return Err(self.unsupported(cx, *a, format!("cannot assign attribute {} on this value", a.attr.id)));
            };
            let Some(rec) = self.program.record(&cx.path, &rec_name) else {
                return Err(self.unsupported(cx, *a, format!("cannot assign attribute {} on {rec_name}", a.attr.id)));
            };
            let attr = a.attr.id.as_str();
            let Some(idx) = rec.fields.iter().position(|f| f.name == attr) else {
                return Err(Error::User {
                    code: "unknown-name",
                    loc: self.program.locate(&cx.path, a.range().start().to_usize()),
                    message: format!("{rec_name} has no field {attr}"),
                });
            };
            let f = &rec.fields[idx];
            if for_write && i + 1 == len && rec.frozen {
                let kind = if rec.is_tuple { "NamedTuple" } else { "frozen dataclass" };
                return Err(self.unsupported(cx, *a, format!("cannot assign to field {attr} of {kind} {rec_name}")));
            }
            field_names.push(if rec.is_tuple { format!("[{}]", idx + 1) } else { format!(".f_{attr}") });
            cur_ty = f.ty.clone();
        }
        Ok((root_place, field_names, cur_ty))
    }

    fn except_update(cur: &str, place: &Place, path: &[String], new_val: &str) -> String {
        if path.is_empty() {
            return format!("[{cur} EXCEPT !.{} = {new_val}]", place.field());
        }
        let suffix = path.concat();
        match place {
            Place::State(n) => format!("[{cur} EXCEPT !.s_{n}{suffix} = {new_val}]"),
            Place::Local(n) => format!("[{cur} EXCEPT !.l_{n} = [PyLocal({cur}.l_{n}) EXCEPT !{suffix} = {new_val}]]"),
        }
    }

    fn is_nested_attr(target: &Expr) -> bool {
        matches!(target, Expr::Attribute(a) if !matches!(&*a.value, Expr::Name(n) if n.id.as_str() == "self"))
    }

    /// Assign `value` (TLA⁺, of type `ty`) to `target` in the record `cur`.
    fn assign(&self, cx: &mut Cx, target: &Expr, value: String, ty: Type, cur: &str) -> Result<String> {
        match target {
            Expr::Subscript(s) => {
                let (place, path, bt) = if Self::is_nested_attr(&s.value) {
                    self.attr_chain(cx, &s.value, false)?
                } else {
                    let place = self.place(cx, &s.value)?;
                    let (_, bt) = self.expr(cx, &s.value)?;
                    (place, Vec::new(), bt)
                };
                self.changes(cx, &place, target)?;
                let (base, _) = self.expr(cx, &s.value)?;
                let new = match bt.bare() {
                    Type::Dict(key, _) => {
                        let (k, kt) = self.expr(cx, &s.slice)?;
                        self.key(cx, target, key, &kt)?;
                        format!("PyPut({base}, {k}, {value})")
                    }
                    Type::Seq { list: true, .. } => format!("PySetIx({base}, {}, {value})", self.int(cx, &s.slice)?),
                    _ => return Err(self.unsupported(cx, target, "only lists and dicts are assigned by subscript")),
                };
                // a state variable's item is of its declared type; a local's
                // type grows by the value, checked where the local is stored
                if path.is_empty() {
                    match (&place, bt.bare()) {
                        (Place::State(_), Type::Dict(_, item) | Type::Seq { elem: item, .. }) => self.of_type(cx, target, item, &ty)?,
                        (Place::Local(n), Type::Dict(key, item)) => {
                            Self::set_local_type(cx, n, Type::Dict(key.clone(), Box::new(join((**item).clone(), ty))))
                        }
                        (Place::Local(n), Type::Seq { elem, list }) => {
                            Self::set_local_type(cx, n, Type::Seq { elem: Box::new(join((**elem).clone(), ty)), list: *list })
                        }
                        _ => {}
                    }
                } else if let Type::Dict(_, item) | Type::Seq { elem: item, .. } = bt.bare() {
                    self.of_type(cx, target, item, &ty)?;
                }
                Ok(Self::except_update(cur, &place, &path, &new))
            }
            // the value, then each target from the left, each read in the
            // record the one before it gave: xs[i], xs[j] = xs[j], xs[i]
            Expr::Tuple(t) => {
                let value = format!("PyUnpack({}, {})", self.as_seq(cx, target, &value, &ty)?, t.elts.len());
                let field_tys: Option<Vec<Type>> = self.namedtuple(cx, &ty).map(|rec| rec.fields.iter().map(|f| f.ty.clone()).collect());
                let fallback = self.elem_of(cx, &ty).unwrap_or(ANY);
                let tmp = self.fresh("t");
                let mut lets = Vec::new();
                let mut at = cur.to_string();
                for (i, x) in t.elts.iter().enumerate() {
                    let item_ty = field_tys.as_ref().and_then(|fs| fs.get(i)).cloned().unwrap_or_else(|| fallback.clone());
                    let mode = std::mem::replace(&mut cx.mode, Mode::Body(at.clone()));
                    let next = self.assign(cx, x, format!("{tmp}[{}]", i + 1), item_ty, &at);
                    cx.mode = mode;
                    let r = self.fresh("st");
                    lets.push(format!("{r} == {}", next?));
                    at = r;
                }
                Ok(format!("LET {tmp} == {value}\n      {} IN {at}", lets.join("\n      ")))
            }
            _ if Self::is_nested_attr(target) => {
                let (place, path, declared) = self.attr_chain(cx, target, true)?;
                self.changes(cx, &place, target)?;
                self.of_type(cx, target, &declared, &ty)?;
                Ok(Self::except_update(cur, &place, &path, &value))
            }
            _ => {
                let place = self.place(cx, target)?;
                match &place {
                    Place::Local(n) => Self::set_local_type(cx, n, ty),
                    Place::State(n) => {
                        let declared = &cx.spec.expect("a state").variables.iter().find(|v| &v.name == n).expect("declared").ty;
                        self.of_type(cx, target, declared, &ty)?;
                    }
                }
                Ok(format!("[{cur} EXCEPT !.{} = {value}]", place.field()))
            }
        }
    }

    /// `keeps`, of each target of an assignment.
    fn kept(&self, cx: &Cx, target: &Expr, value: &Expr, ty: &Type) -> Result<()> {
        match target {
            // unpacked: each target keeps an element
            Expr::Tuple(t) => {
                let field_tys: Option<Vec<Type>> = self.namedtuple(cx, ty).map(|rec| rec.fields.iter().map(|f| f.ty.clone()).collect());
                let fallback = self.elem_of(cx, ty);
                if field_tys.is_none() && fallback.is_none() {
                    return Ok(());
                }
                let values: Vec<&Expr> = match value {
                    Expr::Tuple(v) if v.elts.len() == t.elts.len() => v.elts.iter().collect(),
                    _ => vec![value; t.elts.len()],
                };
                // one target after another: a value one keeps, the next shares
                let mut cx = cx.clone();
                for (i, (t, v)) in t.elts.iter().zip(values).enumerate() {
                    let x = field_tys.as_ref().and_then(|fs| fs.get(i)).cloned().or_else(|| fallback.clone()).unwrap_or(ANY);
                    self.kept(&cx, t, v, &x)?;
                    share(self.program, &mut cx, Some(t), v, &x);
                }
                Ok(())
            }
            Expr::Subscript(s) => {
                let place =
                    if Self::is_nested_attr(&s.value) { self.attr_chain(cx, &s.value, false)?.0 } else { self.place(cx, &s.value)? };
                self.keeps(cx, &place, true, value, ty)
            }
            target if Self::is_nested_attr(target) => {
                let (place, _, _) = self.attr_chain(cx, target, true)?;
                // a field, unlike an item, can be changed in place
                self.keeps(cx, &place, false, value, ty)
            }
            target => self.keeps(cx, &self.place(cx, target)?, false, value, ty),
        }
    }

    /// `target = src.pop(...)` for a simple name or attribute target.
    fn assign_pop(&self, cx: &mut Cx, s: &Stmt, target: &Expr, value: &Expr, cur: &str) -> Option<Result<(String, bool)>> {
        let Expr::Call(c) = value else { return None };
        let Expr::Attribute(attr) = &*c.func else { return None };
        if attr.attr.id.as_str() != "pop" || !c.arguments.keywords.is_empty() || !matches!(target, Expr::Name(_) | Expr::Attribute(_)) {
            return None;
        }
        Some((|| {
            let (src, src_path, bt) = if Self::is_nested_attr(&attr.value) {
                self.attr_chain(cx, &attr.value, false)?
            } else {
                let src = self.place(cx, &attr.value)?;
                let (_, bt) = self.expr(cx, &attr.value)?;
                (src, Vec::new(), bt)
            };
            self.changes(cx, &src, s)?;
            let (base, _) = self.expr(cx, &attr.value)?;
            let (val_expr, val_ty, next_src) = match bt.bare() {
                Type::Seq { elem, list: true } if c.arguments.args.is_empty() => {
                    (format!("PyLast({base})"), (**elem).clone(), format!("PyPop({base})"))
                }
                Type::Seq { list: true, .. } => return Err(self.unsupported(cx, s, "pop takes 0 arguments here")),
                Type::Dict(k, v) if c.arguments.args.len() == 1 => {
                    let (key, kt) = self.expr(cx, &c.arguments.args[0])?;
                    self.key(cx, s, k, &kt)?;
                    (format!("PyKey({base}, {key})"), (**v).clone(), format!("PyDel({base}, {key})"))
                }
                Type::Dict(..) => return Err(self.unsupported(cx, s, "pop takes 1 argument here")),
                _ => return Err(self.unsupported(cx, s, "method pop is not supported here")),
            };
            self.kept(cx, target, value, &val_ty)?;
            share(self.program, cx, Some(target), value, &val_ty);
            let dst = if Self::is_nested_attr(target) { self.attr_chain(cx, target, true)?.0 } else { self.place(cx, target)? };
            let out = if dst.field() == src.field() && src_path.is_empty() && !Self::is_nested_attr(target) {
                self.assign(cx, target, val_expr, val_ty, cur)?
            } else {
                let after_src = Self::except_update(cur, &src, &src_path, &next_src);
                self.assign(cx, target, val_expr, val_ty, &after_src)?
            };
            set_fresh(cx, target, false);
            Ok((out, false))
        })())
    }

    /// A statement: the record it gives, and whether it may stop the body.
    fn stmt(&self, cx: &mut Cx, s: &Stmt, cur: &str) -> Result<(String, bool)> {
        let line = || self.program.locate(&cx.path, s.range().start().to_usize()).line;
        match s {
            Stmt::Pass(_) => Ok((cur.to_string(), false)),
            Stmt::Expr(e) if matches!(&*e.value, Expr::StringLiteral(_)) => Ok((cur.to_string(), false)),
            Stmt::Assign(a) => {
                let [target] = a.targets.as_slice() else {
                    return Err(self.unsupported(cx, s, "chained assignment is not supported: assign each name on its own line"));
                };
                // a tuple assigned from a tuple display: every value first, then every target
                if let (Expr::Tuple(t), Expr::Tuple(v)) = (target, &*a.value)
                    && t.elts.len() == v.elts.len()
                    && !v.elts.iter().any(|x| matches!(x, Expr::Starred(_)))
                    && t.elts.iter().all(|x| matches!(x, Expr::Name(_)))
                {
                    let mut fields = Vec::new();
                    let mut types = Vec::new();
                    for (x, y) in t.elts.iter().zip(&v.elts) {
                        let (val, ty) = self.expr(cx, y)?;
                        let place = self.place(cx, x)?;
                        self.keeps(cx, &place, false, y, &ty)?;
                        share(self.program, cx, None, y, &ty);
                        fields.push((place, val));
                        types.push(ty);
                    }
                    for ((p, _), ty) in fields.iter().zip(types) {
                        if let Place::Local(n) = p {
                            Self::set_local_type(cx, n, ty);
                        }
                    }
                    let ex: Vec<String> = fields.iter().map(|(p, v)| format!("!.{} = {v}", p.field())).collect();
                    set_fresh(cx, target, false);
                    return Ok((format!("[{cur} EXCEPT {}]", ex.join(", ")), false));
                }
                if let Some(res) = self.assign_pop(cx, s, target, &a.value, cur) {
                    return res;
                }
                let (value, ty) = self.expr(cx, &a.value)?;
                self.kept(cx, target, &a.value, &ty)?;
                share(self.program, cx, Some(target), &a.value, &ty);
                let out = self.assign(cx, target, value, ty, cur)?;
                set_fresh(cx, target, is_fresh(self.program, &cx.path, &a.value));
                Ok((out, false))
            }
            Stmt::AnnAssign(a) => match &a.value {
                Some(v) => {
                    if let Some(res) = self.assign_pop(cx, s, &a.target, v, cur) {
                        return res;
                    }
                    let (value, ty) = self.expr(cx, v)?;
                    self.kept(cx, &a.target, v, &ty)?;
                    share(self.program, cx, Some(&a.target), v, &ty);
                    let out = self.assign(cx, &a.target, value, ty, cur)?;
                    set_fresh(cx, &a.target, is_fresh(self.program, &cx.path, v));
                    Ok((out, false))
                }
                None => Ok((cur.to_string(), false)),
            },
            Stmt::AugAssign(a) => {
                if Self::is_nested_attr(&a.target) {
                    self.attr_chain(cx, &a.target, true)?;
                } else if let Expr::Attribute(_) = &*a.target {
                    self.place(cx, &a.target)?; // what is assigned, before it is read
                }
                let op = Expr::BinOp(ast::ExprBinOp {
                    node_index: Default::default(),
                    range: a.range,
                    left: a.target.clone(),
                    op: a.op,
                    right: a.value.clone(),
                });
                let (value, ty) = self.expr(cx, &op)?;
                if mutable(self.program, &cx.path, &ty) {
                    // items are never changed in place, so a copy of a
                    // container may keep them
                    if a.target.is_subscript_expr() {
                        return Err(self.unsupported(cx, s, "an item is changed in place; assign it a new value, as xs[k] = xs[k] + ys"));
                    }
                    if let Expr::Name(_) | Expr::Attribute(_) = &*a.target {
                        let place = if Self::is_nested_attr(&a.target) {
                            self.attr_chain(cx, &a.target, true)?.0
                        } else {
                            self.place(cx, &a.target)?
                        };
                        self.changes(cx, &place, s)?;
                    }
                    if nested(self.program, &cx.path, &ty) && !unshared(self.program, &cx.path, &a.value, &ty) {
                        return Err(self.unsupported(cx, s, "Python would share what this adds where tanny copies it"));
                    }
                }
                let out = self.assign(cx, &a.target, value, ty, cur)?;
                set_fresh(cx, &a.target, true);
                Ok((out, false))
            }
            Stmt::Delete(d) => {
                let mut out = cur.to_string();
                for t in &d.targets {
                    let Expr::Subscript(sub) = t else { return Err(self.unsupported(cx, s, "del of a dict's key only")) };
                    let (place, path, bt) = if Self::is_nested_attr(&sub.value) {
                        self.attr_chain(cx, &sub.value, false)?
                    } else {
                        let place = self.place(cx, &sub.value)?;
                        let (_, bt) = self.expr(cx, &sub.value)?;
                        (place, Vec::new(), bt)
                    };
                    self.changes(cx, &place, t)?;
                    let (base, _) = self.expr(cx, &sub.value)?;
                    let Type::Dict(k, _) = bt.bare() else { return Err(self.unsupported(cx, s, "del of a dict's key only")) };
                    let (key, kt) = self.expr(cx, &sub.slice)?;
                    self.key(cx, t, k, &kt)?;
                    out = Self::except_update(&out, &place, &path, &format!("PyDel({base}, {key})"));
                }
                Ok((out, false))
            }
            Stmt::Expr(e) => {
                let Expr::Call(c) = &*e.value else {
                    return Err(self.unsupported(cx, s, "a value computed and thrown away is not supported"));
                };
                if let Some(q) = self.library_of(cx, &c.func) {
                    let message = format!("{q} is called for its effect, which tanny does not read: a call to it gives a value");
                    return Err(self.unsupported(cx, s, message));
                }
                let Expr::Attribute(a) = &*c.func else {
                    return Err(self.unsupported(cx, s, "a value computed and thrown away is not supported"));
                };
                if matches!(&*a.value, Expr::Name(n) if n.id.as_str() == "self") {
                    return Err(self.unsupported(cx, s, format!("calling {} from a body is not supported yet", a.attr.id)));
                }
                let (place, path, bt) = if Self::is_nested_attr(&a.value) {
                    self.attr_chain(cx, &a.value, false)?
                } else {
                    let place = self.place(cx, &a.value)?;
                    let (_, bt) = self.expr(cx, &a.value)?;
                    (place, Vec::new(), bt)
                };
                self.changes(cx, &place, s)?;
                let (base, _) = self.expr(cx, &a.value)?;
                let takes = match a.attr.id.as_str() {
                    "clear" | "sort" | "reverse" => 0,
                    "pop" if matches!(bt.bare(), Type::Seq { .. }) => 0,
                    _ => 1,
                };
                // Python may take more (pop(i), sort(key=...)): what tanny does not is unsupported
                if c.arguments.args.len() != takes || !c.arguments.keywords.is_empty() {
                    let s_ = if takes == 1 { "" } else { "s" };
                    return Err(self.unsupported(cx, s, format!("{} takes {takes} argument{s_} here", a.attr.id)));
                }
                let arg = |i: usize| -> Result<(String, Type)> {
                    match c.arguments.args.get(i) {
                        Some(x) => self.expr(cx, x),
                        None => Err(self.unsupported(cx, s, format!("{} takes an argument", a.attr.id))),
                    }
                };
                // the type of what a call adds to the list or set, if it adds
                let mut added = None;
                let new = match (bt.bare(), a.attr.id.as_str()) {
                    (Type::Seq { list: true, .. }, "append") => {
                        let (v, vt) = arg(0)?;
                        added = Some(vt);
                        format!("Append({base}, {v})")
                    }
                    (Type::Seq { list: true, .. }, "extend") => {
                        let (t, ty) = arg(0)?;
                        added = self.elem_of(cx, &ty);
                        format!("({base} \\o {})", self.as_seq(cx, &c.arguments.args[0], &t, &ty)?)
                    }
                    (Type::Seq { list: true, .. }, "pop") => format!("PyPop({base})"),
                    (Type::Seq { elem, list: true }, "remove") => {
                        let (v, vt) = arg(0)?;
                        self.comparable(cx, s, elem, &vt)?;
                        format!("PySeqRemove({base}, {v})")
                    }
                    (Type::Seq { list: true, .. }, "clear") => "<<>>".into(),
                    (Type::Seq { list: true, .. }, "sort") => {
                        self.ordered(cx, s, &bt)?;
                        format!("PySortSeq({base})")
                    }
                    (Type::Seq { list: true, .. }, "reverse") => format!("PyReversed({base})"),
                    (Type::Set { elem: x, frozen: false }, m @ ("add" | "discard" | "remove")) => {
                        let (v, vt) = arg(0)?;
                        self.key(cx, s, x, &vt)?;
                        match m {
                            "add" => {
                                added = Some(vt);
                                format!("({base} \\cup {{{v}}})")
                            }
                            "discard" => format!("PyDiscard({base}, {v})"),
                            _ => format!("PyRemove({base}, {v})"),
                        }
                    }
                    (Type::Set { frozen: false, .. }, "clear") => "{}".into(),
                    (Type::Set { elem: x, frozen: false }, "update") => {
                        let (t, ty) = arg(0)?;
                        let item_ty = self.elem_of(cx, &ty);
                        self.key(cx, s, x, &item_ty.clone().unwrap_or(ANY))?;
                        added = item_ty;
                        format!("({base} \\cup {})", self.as_set(cx, &c.arguments.args[0], &t, &ty)?)
                    }
                    (Type::Dict(..), "update") => match arg(0)? {
                        (t, ty) if matches!(ty.bare(), Type::Dict(..)) => {
                            self.comparable(cx, s, &bt, &ty)?;
                            format!("({t} @@ {base})")
                        }
                        _ => return Err(self.unsupported(cx, s, "update takes a dict here")),
                    },
                    (Type::Dict(..), "clear") => "PyEmpty".into(),
                    (Type::Dict(k, _), "pop") => {
                        let (key, kt) = arg(0)?;
                        self.key(cx, s, k, &kt)?;
                        format!("PyDel({base}, {key})")
                    }
                    (_, m) => return Err(self.unsupported(cx, s, format!("method {m} is not supported in a body"))),
                };
                if let Some(x) = c.arguments.args.first() {
                    // extend and update add what the argument holds, not it:
                    // nothing is shared where that cannot change
                    let kept = match a.attr.id.as_str() {
                        "extend" | "update" => Some(self.expr(cx, x)?.1).filter(|t| nested(self.program, &cx.path, t)),
                        _ => added.clone(),
                    };
                    if let Some(v) = &kept {
                        self.keeps(cx, &place, true, x, v)?;
                        share(self.program, cx, None, x, v);
                    }
                }
                // as an item assigned by subscript: a state variable's member
                // is of its declared type; a local's type grows by it
                if path.is_empty() {
                    match (&place, bt.bare(), added) {
                        (Place::State(_), Type::Set { elem: x, .. } | Type::Seq { elem: x, .. }, Some(v)) => self.of_type(cx, s, x, &v)?,
                        (Place::Local(n), Type::Set { elem: x, frozen }, Some(v)) => {
                            Self::set_local_type(cx, n, Type::Set { elem: Box::new(join((**x).clone(), v)), frozen: *frozen })
                        }
                        (Place::Local(n), Type::Seq { elem: x, list }, Some(v)) => {
                            Self::set_local_type(cx, n, Type::Seq { elem: Box::new(join((**x).clone(), v)), list: *list })
                        }
                        _ => {}
                    }
                } else if let (Type::Set { elem: x, .. } | Type::Seq { elem: x, .. }, Some(v)) = (bt.bare(), added) {
                    self.of_type(cx, s, x, &v)?;
                }
                Ok((Self::except_update(cur, &place, &path, &new), false))
            }
            Stmt::Return(r) => {
                let (v, ty) = match &r.value {
                    Some(v) => self.expr(cx, v)?,
                    None => ("None".into(), Type::None),
                };
                if let Some(inf) = &cx.inferred {
                    inf.borrow_mut().push(ty);
                } else {
                    self.of_type(cx, s, &cx.returns, &ty)?;
                }
                Ok((format!("[{cur} EXCEPT !.o = \"ret\", !.ret = {v}]"), true))
            }
            Stmt::Raise(_) => Ok((format!("[{cur} EXCEPT !.o = \"raise\"]"), true)),
            Stmt::Assert(a) => {
                let c = self.truth(cx, &a.test)?;
                Ok((format!("IF {c} THEN {cur} ELSE [{cur} EXCEPT !.o = \"assert\", !.line = {}]", line()), true))
            }
            Stmt::Break(_) => Ok((format!("[{cur} EXCEPT !.o = \"brk\"]"), true)),
            Stmt::Continue(_) => Ok((format!("[{cur} EXCEPT !.o = \"cnt\"]"), true)),
            Stmt::If(i) => {
                let c = self.truth(cx, &i.test)?;
                let mut then = cx.clone();
                let a = self.block(&mut then, &i.body, cur)?;
                // read in order, as temporal-typing reads a body: what the branch
                // above assigns is a known name, unbound when run
                let mut other = cx.clone();
                Self::merge(&mut other, &then);
                let b = self.elif(&mut other, &i.elif_else_clauses, cur)?;
                Self::merge(cx, &then);
                Self::merge(cx, &other);
                cx.fresh = meet(&then.fresh, &other.fresh);
                Ok((format!("(IF {c} THEN {a} ELSE {b})"), true))
            }
            Stmt::While(w) => {
                if !w.orelse.is_empty() {
                    return Err(self.unsupported(
                        cx,
                        s,
                        "while ... else is not supported: set a flag before break, and test it after the loop",
                    ));
                }
                let name = self.fresh("While");
                let params: Vec<String> = cx.bound.iter().map(|b| b.1.clone()).collect();
                // fresh in the loop: what no turn of it can make shared
                let mut shared = Vec::new();
                made_shared(self.program, &cx.path, &w.body, &mut shared);
                cx.fresh.retain(|f| !shared.contains(f));
                let at = line();
                let ((c, body), inner) = self.turns(cx, s, |cx| {
                    let mut inner = cx.clone();
                    inner.mode = Mode::Body("w".into());
                    inner.by_contract = inner.by_contract.map(|(a, _)| (a, false));
                    let c = self.truth(&inner, &w.test)?;
                    let body = self.block(&mut inner, &w.body, "w")?;
                    Ok(((c, body), inner))
                })?;
                // the types the loop gives its locals hold on its first test too
                cx.locals = inner.locals.clone();
                cx.fresh = meet(&cx.fresh, &inner.fresh);
                let mut again = cx.clone();
                again.mode = Mode::Body("w".into());
                again.by_contract = inner.by_contract.clone();
                let c = if c.is_empty() { self.truth(&again, &w.test)? } else { c };
                // the record is passed by name: bound once, it is evaluated once
                // n: the turns taken, which Turns bounds
                let call = |r: &str, n: &str| {
                    [r.to_string(), n.to_string()].into_iter().chain(params.iter().cloned()).collect::<Vec<_>>().join(", ")
                };
                self.helper(format!(
                    "RECURSIVE {name}({})\n{name}({}) == LET w == w_ IN\n  IF w.o # \"go\" \\/ ~{c} THEN w ELSE\n  IF n = Turns THEN PyLoop({}) ELSE\n  LET r == {body} IN\n  IF r.o = \"brk\" THEN [r EXCEPT !.o = \"go\"]\n  ELSE IF r.o \\in {{\"go\", \"cnt\"}} THEN {name}({})\n  ELSE r",
                    vec!["_"; params.len() + 2].join(", "),
                    call("w_", "n"),
                    at,
                    call("[r EXCEPT !.o = \"go\"]", "n + 1"),
                ));
                Ok((format!("{name}({})", call(cur, "0")), true))
            }
            Stmt::For(f) => {
                if !f.orelse.is_empty() || f.is_async {
                    return Err(self.unsupported(
                        cx,
                        s,
                        "for ... else is not supported: set a flag before break, and test it after the loop",
                    ));
                }
                let (src, st) = self.expr(cx, &f.iter)?;
                let changes = changed(&f.body);
                let fields: Vec<String> = changes.iter().filter_map(|n| n.strip_prefix("self.")).map(String::from).collect();
                if held(self.program, &cx.path, &f.iter).iter().any(|x| changes.contains(x) || reaches(cx.spec, x, &fields)) {
                    return Err(self.unsupported(cx, s, "the loop changes what it iterates over; iterate over a copy, as list(x)"));
                }
                let seq = self.as_seq(cx, &f.iter, &src, &st)?;
                // the target keeps an element: of a display, a reference to
                // what is written in it; of a NamedTuple, a field it can mutate
                if nested(self.program, &cx.path, &st) && (root(&f.iter).is_none() || self.namedtuple(cx, &st).is_some()) {
                    self.keeps(cx, &Place::Local(String::new()), false, &f.iter, &st)?;
                    share(self.program, cx, None, &f.iter, &st);
                }
                let name = self.fresh("For");
                let params: Vec<String> = cx.bound.iter().map(|b| b.1.clone()).collect();
                let mut shared = Vec::new();
                made_shared(self.program, &cx.path, std::slice::from_ref(s), &mut shared);
                cx.fresh.retain(|f| !shared.contains(f));
                let ((start, body), inner) = self.turns(cx, s, |cx| {
                    let mut inner = cx.clone();
                    inner.by_contract = inner.by_contract.map(|(a, _)| (a, false));
                    let item_ty = self.elem_of(&inner, &st).unwrap_or(ANY);
                    let start = self.assign(&mut inner, &f.target, "q[i]".into(), item_ty, "w")?;
                    inner.mode = Mode::Body("w0".into());
                    let body = self.block(&mut inner, &f.body, "w0")?;
                    Ok(((start, body), inner))
                })?;
                cx.locals = inner.locals.clone();
                cx.fresh = meet(&cx.fresh, &inner.fresh);
                let call = |r: &str, i: &str| {
                    [r.to_string(), "q".into(), i.to_string()].into_iter().chain(params.iter().cloned()).collect::<Vec<_>>().join(", ")
                };
                self.helper(format!(
                    "RECURSIVE {name}({})\n{name}({}) == LET w == w_ IN\n  IF w.o # \"go\" \\/ i > Len(q) THEN w ELSE\n  LET w0 == {start}\n      r == {body} IN\n  IF r.o = \"brk\" THEN [r EXCEPT !.o = \"go\"]\n  ELSE IF r.o \\in {{\"go\", \"cnt\"}} THEN {name}({})\n  ELSE r",
                    vec!["_"; params.len() + 3].join(", "),
                    call("w_", "i"),
                    call("[r EXCEPT !.o = \"go\"]", "i + 1"),
                ));
                Ok((format!("{name}({})", call(cur, "1").replacen(", q,", &format!(", {seq},"), 1)), true))
            }
            Stmt::Try(_) => Err(self.unsupported(
                cx,
                s,
                "try is not supported in a body: test with if what would raise; a raise outside try disables the step",
            )),
            Stmt::With(_) => Err(self.unsupported(cx, s, "with is not supported in a body")),
            Stmt::Match(m) => {
                let (subj_expr, subj_ty, subj_shape) = self.subject_shape(cx, &m.subject)?;
                let subj_var = self.fresh("m_");
                let subj = Subject { tla: subj_var.clone(), ty: subj_ty, shape: subj_shape, ast: Some(&m.subject) };
                let body = self.match_cases(cx, &subj, &m.cases, cur)?;
                Ok((format!("(LET {subj_var} == {subj_expr} IN Strict({subj_var}, {body}))"), true))
            }
            Stmt::Global(_) | Stmt::Nonlocal(_) => {
                Err(self.unsupported(cx, s, "global and nonlocal are not supported in a body: keep the value in a State field"))
            }
            Stmt::Import(_) | Stmt::ImportFrom(_) => Err(self.unsupported(cx, s, "import is not supported in a body")),
            Stmt::FunctionDef(_) | Stmt::ClassDef(_) => Err(self.unsupported(
                cx,
                s,
                "a nested def or class is not supported in a body: define it at the top of the module, as a Pure function",
            )),
            _ => Err(self.unsupported(cx, s, "this statement is not supported in a body")),
        }
    }

    fn elif(&self, cx: &mut Cx, clauses: &[ast::ElifElseClause], cur: &str) -> Result<String> {
        match clauses.split_first() {
            None => Ok(cur.to_string()),
            Some((c, rest)) => match &c.test {
                None => self.block(cx, &c.body, cur),
                Some(test) => {
                    let t = self.truth(cx, test)?;
                    let mut then = cx.clone();
                    let a = self.block(&mut then, &c.body, cur)?;
                    Self::merge(cx, &then);
                    let b = self.elif(cx, rest, cur)?;
                    cx.fresh = meet(&cx.fresh, &then.fresh);
                    Ok(format!("(IF {t} THEN {a} ELSE {b})"))
                }
            },
        }
    }

    fn subject_shape<'a>(&self, cx: &Cx, e: &'a Expr) -> Result<(String, Type, SubjectShape<'a>)> {
        let elts = match e {
            Expr::Tuple(t) if !t.elts.iter().any(Expr::is_starred_expr) => Some((&t.elts[..], false)),
            Expr::List(l) if !l.elts.iter().any(Expr::is_starred_expr) => Some((&l.elts[..], true)),
            _ => None,
        };
        if let Some((elts, list)) = elts {
            let mut tla_parts = Vec::with_capacity(elts.len());
            let mut items = Vec::with_capacity(elts.len());
            let mut elem_ty = ANY;
            for x in elts {
                let (t, ty, shape) = self.subject_shape(cx, x)?;
                elem_ty = if items.is_empty() { ty.clone() } else { join(elem_ty, ty.clone()) };
                tla_parts.push(t);
                items.push((ty, shape, Some(x)));
            }
            let ty = Type::Seq { elem: Box::new(elem_ty), list };
            return Ok((format!("<<{}>>", tla_parts.join(", ")), ty, SubjectShape::Seq(items)));
        }
        let (t, ty) = self.expr(cx, e)?;
        Ok((t, ty, SubjectShape::Single))
    }

    fn match_pattern<'a>(&self, cx: &Cx, subj: &Subject<'a>, pat: &ast::Pattern) -> Result<PatMatch<'a>> {
        use ast::Pattern as P;
        match pat {
            P::MatchAs(m) => {
                let mut pm = match &m.pattern {
                    None => PatMatch::always(),
                    Some(inner) => self.match_pattern(cx, subj, inner)?,
                };
                if let Some(n) = &m.name {
                    let b = PatBinds::Single { name: n.id.to_string(), tla: subj.tla.clone(), ty: subj.ty.clone(), ast: subj.ast };
                    pm.binds = PatBinds::and(pm.binds, b);
                }
                Ok(pm)
            }
            P::MatchSingleton(s) => match s.value {
                ast::Singleton::None => {
                    if any(&subj.ty) {
                        return Ok(PatMatch::cond(format!("({} = None)", subj.tla)));
                    }
                    let (has_bool, has_none, has_other) = singleton_kinds(&subj.ty);
                    if !has_none {
                        Ok(PatMatch::cond("FALSE".into()))
                    } else if !has_bool && !has_other {
                        Ok(PatMatch::always())
                    } else {
                        Ok(PatMatch::cond(format!("({} = None)", subj.tla)))
                    }
                }
                ast::Singleton::True | ast::Singleton::False => {
                    if any(&subj.ty) {
                        return Err(self.unsupported(cx, pat, "bool singleton pattern requires a known subject type"));
                    }
                    let (has_bool, _, has_other) = singleton_kinds(&subj.ty);
                    if !has_bool {
                        Ok(PatMatch::cond("FALSE".into()))
                    } else if !has_other {
                        let b = if matches!(s.value, ast::Singleton::True) { "TRUE" } else { "FALSE" };
                        Ok(PatMatch::cond(format!("({} = {b})", subj.tla)))
                    } else {
                        Err(self.unsupported(cx, pat, "bool singleton pattern over a mixed union type is not supported"))
                    }
                }
            },
            P::MatchValue(v) => {
                let (val_tla, val_ty) = self.expr(cx, &v.value)?;
                let sb = is_single_bool(&subj.ty);
                let si = is_single_int(&subj.ty);
                let vb = is_single_bool(&val_ty);
                let vi = is_single_int(&val_ty);
                if (sb && vi) || (si && vb) {
                    let lhs = if sb { format!("(IF {} THEN 1 ELSE 0)", subj.tla) } else { subj.tla.clone() };
                    let rhs = if vb { format!("(IF {val_tla} THEN 1 ELSE 0)") } else { val_tla };
                    return Ok(PatMatch::cond(format!("({lhs} = {rhs})")));
                }
                if never_equal_with(self.program, &cx.path, &subj.ty, &val_ty) {
                    return Ok(PatMatch::cond(format!("Strict({val_tla}, FALSE)")));
                }
                self.comparable(cx, &*v.value, &subj.ty, &val_ty)?;
                Ok(PatMatch::cond(format!("({} = {val_tla})", subj.tla)))
            }
            P::MatchOr(o) => {
                let mut alts: Vec<PatMatch> = Vec::with_capacity(o.patterns.len());
                for p in &o.patterns {
                    alts.push(self.match_pattern(cx, subj, p)?);
                }
                let has_binds = alts.iter().any(|a| !a.binds.is_empty());
                if !has_binds {
                    let cond = alts.into_iter().rev().fold("FALSE".to_string(), |acc, a| match (a.cond.as_str(), acc.as_str()) {
                        ("TRUE", _) => "TRUE".into(),
                        ("FALSE", _) => acc,
                        (_, "FALSE") => a.cond,
                        _ => format!("(IF {} THEN TRUE ELSE {acc})", a.cond),
                    });
                    return Ok(PatMatch::cond(cond));
                }
                let live: Vec<PatMatch> = alts.into_iter().filter(|a| a.cond != "FALSE").collect();
                if live.is_empty() {
                    return Ok(PatMatch::cond("FALSE".into()));
                }
                let cond = live.iter().rev().fold("FALSE".to_string(), |acc, a| match (a.cond.as_str(), acc.as_str()) {
                    ("TRUE", _) => "TRUE".into(),
                    (_, "FALSE") => a.cond.clone(),
                    _ => format!("(IF {} THEN TRUE ELSE {acc})", a.cond),
                });
                let binds = PatBinds::Or(live.into_iter().map(|a| (a.cond, a.binds)).collect());
                Ok(PatMatch { cond, binds })
            }
            P::MatchSequence(seq) => {
                if any(&subj.ty) {
                    return Err(self.unsupported(cx, pat, "sequence pattern requires a known subject type"));
                }
                let ps = parts(&subj.ty);
                let is_seq_part = |p: &Type| matches!(p.bare(), Type::Seq { .. }) || self.namedtuple(cx, p).is_some();
                let has_seq = ps.iter().any(is_seq_part);
                if !has_seq {
                    return Ok(PatMatch::cond("FALSE".into()));
                }
                let all_seq_or_none = ps.iter().all(|p| is_seq_part(p) || matches!(p.bare(), Type::None));
                if !all_seq_or_none {
                    return Err(self.unsupported(cx, pat, "sequence pattern over a mixed union type is not supported"));
                }
                let needs_none = ps.iter().any(|p| matches!(p.bare(), Type::None));
                let seq_elem = ps
                    .iter()
                    .filter_map(|p| match p.bare() {
                        Type::Seq { elem, .. } => Some((**elem).clone()),
                        _ => self.namedtuple_elem(cx, p),
                    })
                    .reduce(join)
                    .unwrap_or(ANY);
                let single_nt = {
                    let mut nts = ps.iter().filter(|p| !matches!(p.bare(), Type::None));
                    match (nts.next(), nts.next()) {
                        (Some(only), None) => self.namedtuple(cx, only),
                        _ => None,
                    }
                };
                let star_idx = seq.patterns.iter().position(|p| matches!(p, P::MatchStar(_)));
                let shape_items = match &subj.shape {
                    SubjectShape::Seq(items) => Some(items.as_slice()),
                    SubjectShape::Single => None,
                };
                let nt_len = single_nt.map(|r| r.fields.len());
                let (len_ok, len_check) = match star_idx {
                    None => {
                        let n = seq.patterns.len();
                        let ok = shape_items.is_none_or(|items| items.len() == n) && nt_len.is_none_or(|len| len == n);
                        (ok, format!("(Len({}) = {n})", subj.tla))
                    }
                    Some(_) => {
                        let min_len = seq.patterns.len() - 1;
                        let ok = shape_items.is_none_or(|items| items.len() >= min_len) && nt_len.is_none_or(|len| len >= min_len);
                        (ok, format!("(Len({}) >= {min_len})", subj.tla))
                    }
                };
                if !len_ok {
                    return Ok(PatMatch::cond("FALSE".into()));
                }
                let mut inner_conds: Vec<String> = Vec::new();
                let mut binds = PatBinds::None;
                let mut match_item = |binds: &mut PatBinds<'a>,
                                      p: &ast::Pattern,
                                      idx_tla: String,
                                      item_info: Option<&(Type, SubjectShape<'a>, Option<&'a Expr>)>,
                                      nt_field_ty: Option<&Type>|
                 -> Result<()> {
                    let (ty, shape, ast_opt) = match item_info {
                        Some((t, sh, a)) => (t.clone(), sh.clone(), *a),
                        None => (nt_field_ty.cloned().unwrap_or_else(|| seq_elem.clone()), SubjectShape::Single, None),
                    };
                    let sub = Subject { tla: idx_tla, ty, shape, ast: ast_opt };
                    let pm = self.match_pattern(cx, &sub, p)?;
                    if pm.cond != "TRUE" {
                        inner_conds.push(pm.cond);
                    }
                    let prev = std::mem::replace(binds, PatBinds::None);
                    *binds = PatBinds::and(prev, pm.binds);
                    Ok(())
                };
                match star_idx {
                    None => {
                        for (i, p) in seq.patterns.iter().enumerate() {
                            let fty = single_nt.and_then(|r| r.fields.get(i)).map(|f| &f.ty);
                            match_item(&mut binds, p, format!("{}[{}]", subj.tla, i + 1), shape_items.and_then(|it| it.get(i)), fty)?;
                        }
                    }
                    Some(si) => {
                        let pre = &seq.patterns[..si];
                        let post = &seq.patterns[si + 1..];
                        for (i, p) in pre.iter().enumerate() {
                            let fty = single_nt.and_then(|r| r.fields.get(i)).map(|f| &f.ty);
                            match_item(&mut binds, p, format!("{}[{}]", subj.tla, i + 1), shape_items.and_then(|it| it.get(i)), fty)?;
                        }
                        if let P::MatchStar(star) = &seq.patterns[si]
                            && let Some(n) = &star.name
                        {
                            let star_tla = format!("SubSeq({}, {}, Len({}) - {})", subj.tla, pre.len() + 1, subj.tla, post.len());
                            let star_ty = Type::Seq { elem: Box::new(seq_elem.clone()), list: true };
                            binds =
                                PatBinds::and(binds, PatBinds::Single { name: n.id.to_string(), tla: star_tla, ty: star_ty, ast: None });
                        }
                        for (j, p) in post.iter().enumerate() {
                            let off = post.len() - j - 1;
                            let idx = if off == 0 {
                                format!("{}[Len({})]", subj.tla, subj.tla)
                            } else {
                                format!("{}[Len({}) - {off}]", subj.tla, subj.tla)
                            };
                            let info = shape_items.and_then(|it| it.get(it.len() - post.len() + j));
                            let fty = single_nt.and_then(|r| r.fields.get(r.fields.len() - post.len() + j)).map(|f| &f.ty);
                            match_item(&mut binds, p, idx, info, fty)?;
                        }
                    }
                }
                let body_cond = chain_and(&inner_conds);
                let mut cond = match (shape_items.is_some() || single_nt.is_some(), body_cond.as_str()) {
                    (_, "FALSE") => "FALSE".into(),
                    (true, c) => c.to_string(),
                    (false, "TRUE") => len_check,
                    (false, c) => format!("(IF {len_check} THEN {c} ELSE FALSE)"),
                };
                if needs_none && cond != "FALSE" {
                    cond = format!("(IF ({} # None) THEN {cond} ELSE FALSE)", subj.tla);
                }
                if cond == "FALSE" {
                    binds = PatBinds::None;
                }
                Ok(PatMatch { cond, binds })
            }
            P::MatchMapping(map) => {
                if any(&subj.ty) {
                    return Err(self.unsupported(cx, pat, "mapping pattern requires a known subject type"));
                }
                let ps = parts(&subj.ty);
                let has_dict = ps.iter().any(|p| matches!(p.bare(), Type::Dict(..)));
                if !has_dict {
                    return Ok(PatMatch::cond("FALSE".into()));
                }
                let all_dict_or_none = ps.iter().all(|p| matches!(p.bare(), Type::Dict(..) | Type::None));
                if !all_dict_or_none {
                    return Err(self.unsupported(cx, pat, "mapping pattern over a mixed union type is not supported"));
                }
                let needs_none = ps.iter().any(|p| matches!(p.bare(), Type::None));
                let (dk, dv) = ps
                    .iter()
                    .filter_map(|p| match p.bare() {
                        Type::Dict(k, v) => Some(((**k).clone(), (**v).clone())),
                        _ => None,
                    })
                    .reduce(|(k1, v1), (k2, v2)| (join(k1, k2), join(v1, v2)))
                    .unwrap_or((ANY, ANY));
                let mut key_tlas: Vec<String> = Vec::new();
                let mut checks: Vec<(String, String)> = Vec::new();
                let mut binds = PatBinds::None;
                for item in &map.items {
                    if let ast::MappingPatternItem::KeyPatternPair { key, pattern } = item {
                        let (k_tla, k_ty) = self.expr(cx, key)?;
                        if !hashable_with(self.program, &cx.path, &k_ty, 0) {
                            return Err(self.unsupported(cx, key, "unhashable key in mapping pattern"));
                        }
                        if never_equal_with(self.program, &cx.path, &dk, &k_ty) {
                            return Ok(PatMatch::cond(format!("Strict({k_tla}, FALSE)")));
                        }
                        self.comparable(cx, key, &dk, &k_ty)?;
                        let val_subj =
                            Subject { tla: format!("{}[{k_tla}]", subj.tla), ty: dv.clone(), shape: SubjectShape::Single, ast: None };
                        let pm = self.match_pattern(cx, &val_subj, pattern)?;
                        checks.push((format!("({k_tla} \\in DOMAIN {})", subj.tla), pm.cond));
                        key_tlas.push(k_tla);
                        binds = PatBinds::and(binds, pm.binds);
                    }
                }
                for item in &map.items {
                    if let ast::MappingPatternItem::Rest(n) = item {
                        let rest_tla = key_tlas.iter().fold(subj.tla.clone(), |acc, k| format!("PyDel({acc}, {k})"));
                        let rest_ty = Type::Dict(Box::new(dk.clone()), Box::new(dv.clone()));
                        binds = PatBinds::and(binds, PatBinds::Single { name: n.id.to_string(), tla: rest_tla, ty: rest_ty, ast: None });
                    }
                }
                let mut cond = checks.into_iter().rev().fold("TRUE".to_string(), |acc, (has_k, vc)| {
                    if vc == "FALSE" || acc == "FALSE" {
                        format!("(IF {has_k} THEN FALSE ELSE FALSE)")
                    } else if vc == "TRUE" && acc == "TRUE" {
                        has_k
                    } else if vc == "TRUE" {
                        format!("(IF {has_k} THEN {acc} ELSE FALSE)")
                    } else if acc == "TRUE" {
                        format!("(IF {has_k} THEN {vc} ELSE FALSE)")
                    } else {
                        format!("(IF {has_k} THEN (IF {vc} THEN {acc} ELSE FALSE) ELSE FALSE)")
                    }
                });
                if needs_none && cond != "FALSE" {
                    cond = format!("(IF ({} # None) THEN {cond} ELSE FALSE)", subj.tla);
                }
                Ok(PatMatch { cond, binds })
            }
            P::MatchClass(_) => Err(self.unsupported(cx, pat, "class patterns in match are not supported")),
            P::MatchStar(_) => Err(self.unsupported(cx, pat, "star pattern outside a sequence pattern")),
        }
    }

    fn apply_binds(&self, cx: &mut Cx, subj: &Subject<'_>, binds: &PatBinds, cur: &str) -> Result<String> {
        let mut types: Vec<(String, Type)> = Vec::new();
        self.check_and_collect_binds(cx, subj, binds, &mut types)?;
        for (name, ty) in types {
            Self::set_local_type(cx, &name, ty);
            cx.fresh.retain(|f| f != &name);
        }
        Ok(emit_binds(binds, cur))
    }

    fn check_and_collect_binds(&self, cx: &mut Cx, subj: &Subject<'_>, binds: &PatBinds, out: &mut Vec<(String, Type)>) -> Result<()> {
        match binds {
            PatBinds::None => Ok(()),
            PatBinds::Single { name, ty, ast, .. } => {
                if let Some(expr) = ast {
                    self.keeps(cx, &Place::Local(name.clone()), false, expr, ty)?;
                    share(self.program, cx, None, expr, ty);
                } else if mutable(self.program, &cx.path, ty)
                    && let Some(root_expr) = subj.ast
                {
                    self.keeps(cx, &Place::Local(name.clone()), true, root_expr, &subj.ty)?;
                    share(self.program, cx, None, root_expr, &subj.ty);
                }
                if let Some((_, existing)) = out.iter_mut().find(|(k, _)| k == name) {
                    *existing = join(existing.clone(), ty.clone());
                } else {
                    out.push((name.clone(), ty.clone()));
                }
                Ok(())
            }
            PatBinds::Seq(xs) => {
                for x in xs {
                    self.check_and_collect_binds(cx, subj, x, out)?;
                }
                Ok(())
            }
            PatBinds::Or(alts) => {
                for (_, b) in alts {
                    self.check_and_collect_binds(cx, subj, b, out)?;
                }
                Ok(())
            }
        }
    }

    fn match_cases(&self, cx: &mut Cx, subj: &Subject<'_>, cases: &[ast::MatchCase], cur: &str) -> Result<String> {
        let Some((first, rest)) = cases.split_first() else {
            return Ok(cur.to_string());
        };
        let pm = self.match_pattern(cx, subj, &first.pattern)?;
        let mut bound_cx = cx.clone();
        let has_binds = !pm.binds.is_empty();
        let bound_tla = if pm.cond == "FALSE" {
            let mut dead_names = Vec::new();
            pattern_locals(&first.pattern, &mut dead_names);
            for n in dead_names {
                Self::set_local_type(&mut bound_cx, &n, ANY);
            }
            cur.to_string()
        } else if has_binds {
            self.apply_binds(&mut bound_cx, subj, &pm.binds, cur)?
        } else {
            cur.to_string()
        };
        if first.guard.is_none() && pm.cond == "TRUE" {
            let start_rec = if has_binds { self.fresh("mb_") } else { cur.to_string() };
            let mut body_cx = bound_cx.clone();
            let body = self.block(&mut body_cx, &first.body, &start_rec)?;
            Self::merge(cx, &body_cx);
            cx.fresh = body_cx.fresh;
            return Ok(if has_binds { format!("(LET {start_rec} == {bound_tla} IN {body})") } else { body });
        }
        if pm.cond == "FALSE" {
            // still check the dead case body so type/unsupported errors surface
            let mut body_cx = bound_cx.clone();
            if let Some(g) = &first.guard {
                self.truth(&body_cx, g)?;
            }
            let _ = self.block(&mut body_cx, &first.body, cur)?;
            Self::merge(cx, &body_cx);
            return self.match_cases(cx, subj, rest, cur);
        }
        if let Some(g) = &first.guard {
            if has_binds {
                let rec = self.fresh("mb_");
                let mut gcx = bound_cx.clone();
                gcx.mode = Mode::Body(rec.clone());
                let g_tla = self.truth(&gcx, g)?;
                let mut body_cx = bound_cx.clone();
                let body = self.block(&mut body_cx, &first.body, &rec)?;
                if pm.cond == "TRUE" {
                    let mut else_cx = bound_cx.clone();
                    let else_tla = self.match_cases(&mut else_cx, subj, rest, &rec)?;
                    Self::merge(cx, &body_cx);
                    Self::merge(cx, &else_cx);
                    cx.fresh = meet(&body_cx.fresh, &else_cx.fresh);
                    return Ok(format!("(LET {rec} == {bound_tla} IN IF {g_tla} THEN {body} ELSE {else_tla})"));
                }
                let k = self.fresh("mk_");
                let r = self.fresh("mr_");
                let mut else_cx = cx.clone();
                Self::merge(&mut else_cx, &bound_cx);
                let else_tla = self.match_cases(&mut else_cx, subj, rest, &r)?;
                Self::merge(cx, &body_cx);
                Self::merge(cx, &else_cx);
                cx.fresh = meet(&body_cx.fresh, &else_cx.fresh);
                return Ok(format!(
                    "(LET {k}({r}) == {else_tla} IN IF {} THEN (LET {rec} == {bound_tla} IN IF {g_tla} THEN {body} ELSE {k}({rec})) ELSE {k}({cur}))",
                    pm.cond
                ));
            }
            let g_tla = self.truth(cx, g)?;
            let mut body_cx = bound_cx.clone();
            let body = self.block(&mut body_cx, &first.body, cur)?;
            let mut else_cx = cx.clone();
            let else_tla = self.match_cases(&mut else_cx, subj, rest, cur)?;
            Self::merge(cx, &body_cx);
            Self::merge(cx, &else_cx);
            cx.fresh = meet(&body_cx.fresh, &else_cx.fresh);
            let test = if pm.cond == "TRUE" { g_tla } else { format!("(IF {} THEN {g_tla} ELSE FALSE)", pm.cond) };
            return Ok(format!("(IF {test} THEN {body} ELSE {else_tla})"));
        }
        let rec = if has_binds { self.fresh("mb_") } else { cur.to_string() };
        let mut body_cx = bound_cx.clone();
        let body = self.block(&mut body_cx, &first.body, &rec)?;
        let then_tla = if has_binds { format!("(LET {rec} == {bound_tla} IN {body})") } else { body };
        let mut else_cx = cx.clone();
        let else_tla = self.match_cases(&mut else_cx, subj, rest, cur)?;
        Self::merge(cx, &body_cx);
        Self::merge(cx, &else_cx);
        cx.fresh = meet(&body_cx.fresh, &else_cx.fresh);
        Ok(format!("(IF {} THEN {then_tla} ELSE {else_tla})", pm.cond))
    }
}

enum SubjectShape<'a> {
    Single,
    Seq(Vec<(Type, SubjectShape<'a>, Option<&'a Expr>)>),
}

impl Clone for SubjectShape<'_> {
    fn clone(&self) -> Self {
        match self {
            SubjectShape::Single => SubjectShape::Single,
            SubjectShape::Seq(xs) => SubjectShape::Seq(xs.clone()),
        }
    }
}

struct Subject<'a> {
    tla: String,
    ty: Type,
    shape: SubjectShape<'a>,
    ast: Option<&'a Expr>,
}

enum PatBinds<'a> {
    None,
    Single { name: String, tla: String, ty: Type, ast: Option<&'a Expr> },
    Seq(Vec<PatBinds<'a>>),
    Or(Vec<(String, PatBinds<'a>)>),
}

impl<'a> PatBinds<'a> {
    fn is_empty(&self) -> bool {
        match self {
            PatBinds::None => true,
            PatBinds::Single { .. } => false,
            PatBinds::Seq(xs) => xs.iter().all(PatBinds::is_empty),
            PatBinds::Or(alts) => alts.iter().all(|(_, b)| b.is_empty()),
        }
    }

    fn and(a: PatBinds<'a>, b: PatBinds<'a>) -> PatBinds<'a> {
        match (a, b) {
            (PatBinds::None, x) | (x, PatBinds::None) => x,
            (PatBinds::Seq(mut xs), y) => {
                xs.push(y);
                PatBinds::Seq(xs)
            }
            (x, y) => PatBinds::Seq(vec![x, y]),
        }
    }
}

struct PatMatch<'a> {
    cond: String,
    binds: PatBinds<'a>,
}

impl<'a> PatMatch<'a> {
    fn always() -> Self {
        PatMatch { cond: "TRUE".into(), binds: PatBinds::None }
    }

    fn cond(cond: String) -> Self {
        PatMatch { cond, binds: PatBinds::None }
    }
}

fn has_or(binds: &PatBinds<'_>) -> bool {
    match binds {
        PatBinds::Or(_) => true,
        PatBinds::Seq(xs) => xs.iter().any(has_or),
        _ => false,
    }
}

fn emit_binds(binds: &PatBinds<'_>, cur: &str) -> String {
    if !has_or(binds) {
        let mut updates = Vec::new();
        collect_single_binds(binds, &mut updates);
        if !updates.is_empty() {
            return format!("[{cur} EXCEPT {}]", updates.join(", "));
        }
        return cur.to_string();
    }
    match binds {
        PatBinds::Single { name, tla, .. } => format!("[{cur} EXCEPT !.l_{name} = {tla}]"),
        PatBinds::Or(alts) => {
            let Some((_, last_b)) = alts.last() else {
                return cur.to_string();
            };
            let mut out = emit_binds(last_b, cur);
            for (c, b) in alts[..alts.len() - 1].iter().rev() {
                out = format!("(IF {c} THEN {} ELSE {out})", emit_binds(b, cur));
            }
            out
        }
        PatBinds::Seq(xs) => xs.iter().fold(cur.to_string(), |acc, x| emit_binds(x, &acc)),
        PatBinds::None => cur.to_string(),
    }
}

fn collect_single_binds(binds: &PatBinds<'_>, out: &mut Vec<String>) {
    match binds {
        PatBinds::Single { name, tla, .. } => out.push(format!("!.l_{name} = {tla}")),
        PatBinds::Seq(xs) => {
            for x in xs {
                collect_single_binds(x, out);
            }
        }
        _ => {}
    }
}

fn chain_and(conds: &[String]) -> String {
    conds.iter().rev().fold("TRUE".to_string(), |acc, c| match (c.as_str(), acc.as_str()) {
        ("FALSE", _) | (_, "FALSE") => "FALSE".into(),
        ("TRUE", _) => acc,
        (_, "TRUE") => c.clone(),
        _ => format!("(IF {c} THEN {acc} ELSE FALSE)"),
    })
}

/// Returns `(has_bool, has_none, has_other)` for a type (expanding unions and literals).
fn singleton_kinds(t: &Type) -> (bool, bool, bool) {
    let mut has_bool = false;
    let mut has_none = false;
    let mut has_other = false;
    for p in parts(t) {
        match p.bare() {
            Type::Bool => has_bool = true,
            Type::None => has_none = true,
            Type::Literal(vs) if !vs.is_empty() => {
                for v in vs {
                    match v {
                        tanny_frontend::Value::Bool(_) => has_bool = true,
                        tanny_frontend::Value::None => has_none = true,
                        _ => has_other = true,
                    }
                }
            }
            _ => has_other = true,
        }
    }
    (has_bool, has_none, has_other)
}

fn is_single_bool(t: &Type) -> bool {
    is_bool(t) || matches!(t.bare(), Type::Literal(vs) if !vs.is_empty() && vs.iter().all(|v| matches!(v, tanny_frontend::Value::Bool(_))))
}

fn is_single_int(t: &Type) -> bool {
    is_int(t) || matches!(t.bare(), Type::Literal(vs) if !vs.is_empty() && vs.iter().all(|v| matches!(v, tanny_frontend::Value::Int(_))))
}
