//! Method bodies as TLA⁺ (checker.md §4.3). A body runs on a record: its
//! state variables `s_x`, its locals `l_x`, and how it stopped, `o`: "go"
//! while it runs on, "ret", "raise", "assert" (at `line`), "brk" or "cnt".
//! Each statement maps the record to the next; a loop is a recursive
//! operator.

use ruff_python_ast::{self as ast, Expr, Stmt};
use ruff_text_size::Ranged;
use tanny_frontend::Type;

use crate::expr::{ANY, Cx, Mode, elem, join};
use crate::{Error, Result, T};

/// The locals a body assigns, in order.
pub(crate) fn locals(body: &[Stmt]) -> Vec<String> {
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
                _ => {}
            }
        }
    }
    let mut out = Vec::new();
    walk(body, &mut out);
    out
}

/// Whether a body may raise.
pub(crate) fn raises(body: &[Stmt]) -> bool {
    body.iter().any(|s| match s {
        Stmt::Raise(_) => true,
        Stmt::If(i) => raises(&i.body) || i.elif_else_clauses.iter().any(|c| raises(&c.body)),
        Stmt::For(f) => raises(&f.body),
        Stmt::While(w) => raises(&w.body),
        _ => false,
    })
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
    /// The record a body starts from: `state` gives each variable's value.
    pub(crate) fn start(&self, cx: &Cx, state: impl Fn(&str) -> String, locals: &[String]) -> String {
        let mut fields: Vec<String> = Vec::new();
        if let Some(spec) = cx.spec {
            for v in &spec.variables {
                fields.push(format!("s_{} |-> {}", v.name, state(&v.name)));
            }
        }
        for l in locals {
            fields.push(format!("l_{l} |-> Undef"));
        }
        fields.extend(["o |-> \"go\"".into(), "ret |-> None".into(), "line |-> 0".into()]);
        format!("[{}]", fields.join(", "))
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

    fn set_local_type(cx: &mut Cx, n: &str, ty: Type) {
        if let Some(l) = cx.locals.iter_mut().find(|l| l.0 == n) {
            l.1 = join(std::mem::replace(&mut l.1, ANY), ty);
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

    /// Assign `value` (TLA⁺, of type `ty`) to `target` in the record `cur`.
    fn assign(&self, cx: &mut Cx, target: &Expr, value: String, ty: Type, cur: &str) -> Result<String> {
        match target {
            Expr::Subscript(s) => {
                let place = self.place(cx, &s.value)?;
                let (base, bt) = self.expr(cx, &s.value)?;
                let new = match bt.bare() {
                    Type::Dict(..) => format!("PyPut({base}, {}, {value})", self.expr(cx, &s.slice)?.0),
                    Type::Seq { .. } => format!("PySetIx({base}, {}, {value})", self.int(cx, &s.slice)?),
                    _ => return Err(self.unsupported(cx, target, "only lists and dicts are assigned by subscript")),
                };
                if let Place::Local(n) = &place {
                    let elem_ty = match bt.bare() {
                        Type::Seq { elem, list } => Type::Seq { elem: Box::new(join((**elem).clone(), ty)), list: *list },
                        other => other.clone(),
                    };
                    Self::set_local_type(cx, n, elem_ty);
                }
                Ok(format!("[{cur} EXCEPT !.{} = {new}]", place.field()))
            }
            Expr::Tuple(t) => {
                let tmp = self.fresh("t");
                let mut fields = Vec::new();
                for (i, x) in t.elts.iter().enumerate() {
                    let place = self.place(cx, x)?;
                    if let Place::Local(n) = &place {
                        Self::set_local_type(cx, n, elem(&ty).unwrap_or(ANY));
                    }
                    fields.push(format!("!.{} = {tmp}[{}]", place.field(), i + 1));
                }
                Ok(format!("LET {tmp} == {value} IN [{cur} EXCEPT {}]", fields.join(", ")))
            }
            _ => {
                let place = self.place(cx, target)?;
                if let Place::Local(n) = &place {
                    Self::set_local_type(cx, n, ty);
                }
                Ok(format!("[{cur} EXCEPT !.{} = {value}]", place.field()))
            }
        }
    }

    /// A statement: the record it gives, and whether it may stop the body.
    fn stmt(&self, cx: &mut Cx, s: &Stmt, cur: &str) -> Result<(String, bool)> {
        let line = || self.program.locate(&cx.path, s.range().start().to_usize()).line;
        match s {
            Stmt::Pass(_) => Ok((cur.to_string(), false)),
            Stmt::Expr(e) if matches!(&*e.value, Expr::StringLiteral(_) | Expr::EllipsisLiteral(_)) => Ok((cur.to_string(), false)),
            Stmt::Assign(a) => {
                let [target] = a.targets.as_slice() else { return Err(self.unsupported(cx, s, "chained assignment is not supported")) };
                // a tuple assigned from a tuple display: every value first, then every target
                if let (Expr::Tuple(t), Expr::Tuple(v)) = (target, &*a.value)
                    && t.elts.len() == v.elts.len()
                    && !v.elts.iter().any(|x| matches!(x, Expr::Starred(_)))
                {
                    let mut fields = Vec::new();
                    let mut types = Vec::new();
                    for (x, y) in t.elts.iter().zip(&v.elts) {
                        let (val, ty) = self.expr(cx, y)?;
                        fields.push((self.place(cx, x)?, val));
                        types.push(ty);
                    }
                    for ((p, _), ty) in fields.iter().zip(types) {
                        if let Place::Local(n) = p {
                            Self::set_local_type(cx, n, ty);
                        }
                    }
                    let ex: Vec<String> = fields.iter().map(|(p, v)| format!("!.{} = {v}", p.field())).collect();
                    return Ok((format!("[{cur} EXCEPT {}]", ex.join(", ")), false));
                }
                let (value, ty) = self.expr(cx, &a.value)?;
                Ok((self.assign(cx, target, value, ty, cur)?, false))
            }
            Stmt::AnnAssign(a) => match &a.value {
                Some(v) => {
                    let (value, ty) = self.expr(cx, v)?;
                    Ok((self.assign(cx, &a.target, value, ty, cur)?, false))
                }
                None => Ok((cur.to_string(), false)),
            },
            Stmt::AugAssign(a) => {
                let op = Expr::BinOp(ast::ExprBinOp {
                    node_index: Default::default(),
                    range: a.range,
                    left: a.target.clone(),
                    op: a.op,
                    right: a.value.clone(),
                });
                let (value, ty) = self.expr(cx, &op)?;
                Ok((self.assign(cx, &a.target, value, ty, cur)?, false))
            }
            Stmt::Delete(d) => {
                let mut out = cur.to_string();
                for t in &d.targets {
                    let Expr::Subscript(sub) = t else { return Err(self.unsupported(cx, s, "del of a dict's key only")) };
                    let place = self.place(cx, &sub.value)?;
                    let (base, _) = self.expr(cx, &sub.value)?;
                    let key = self.expr(cx, &sub.slice)?.0;
                    out = format!("[{out} EXCEPT !.{} = PyDel({base}, {key})]", place.field());
                }
                Ok((out, false))
            }
            Stmt::Expr(e) => {
                let Expr::Call(c) = &*e.value else {
                    return Err(self.unsupported(cx, s, "a value computed and thrown away is not supported"));
                };
                let Expr::Attribute(a) = &*c.func else {
                    return Err(self.unsupported(cx, s, "a value computed and thrown away is not supported"));
                };
                if matches!(&*a.value, Expr::Name(n) if n.id.as_str() == "self") {
                    return Err(self.unsupported(cx, s, format!("calling {} from a body is not supported yet", a.attr.id)));
                }
                let place = self.place(cx, &a.value)?;
                if let Place::Local(n) = &place
                    && !cx.locals.iter().any(|l| &l.0 == n)
                {
                    return Err(self.unsupported(cx, s, format!("{n} may share its value: change a copy")));
                }
                let (base, bt) = self.expr(cx, &a.value)?;
                let takes = match a.attr.id.as_str() {
                    "clear" => 0,
                    "pop" if matches!(bt.bare(), Type::Seq { .. }) => 0,
                    _ => 1,
                };
                if c.arguments.args.len() != takes {
                    return Err(Error::User {
                        code: "bad-arity",
                        loc: self.program.locate(&cx.path, s.range().start().to_usize()),
                        message: format!("{} takes {takes} argument{} here", a.attr.id, if takes == 1 { "" } else { "s" }),
                    });
                }
                let arg = |i: usize| -> Result<(String, Type)> {
                    match c.arguments.args.get(i) {
                        Some(x) => self.expr(cx, x),
                        None => Err(self.unsupported(cx, s, format!("{} takes an argument", a.attr.id))),
                    }
                };
                let new = match (bt.bare(), a.attr.id.as_str()) {
                    (Type::Seq { .. }, "append") => format!("Append({base}, {})", arg(0)?.0),
                    (Type::Seq { .. }, "extend") => format!("({base} \\o {})", arg(0)?.0),
                    (Type::Seq { .. }, "pop") => format!("PyPop({base})"),
                    (Type::Seq { .. }, "clear") => "<<>>".into(),
                    (Type::Set(_), "add") => format!("({base} \\cup {{{}}})", arg(0)?.0),
                    (Type::Set(_), "discard") => format!("PyDiscard({base}, {})", arg(0)?.0),
                    (Type::Set(_), "remove") => format!("PyRemove({base}, {})", arg(0)?.0),
                    (Type::Set(_), "clear") => "{}".into(),
                    (Type::Set(_), "update") => format!("({base} \\cup {})", arg(0)?.0),
                    (Type::Dict(..), "update") => format!("({} @@ {base})", arg(0)?.0),
                    (Type::Dict(..), "clear") => "PyEmpty".into(),
                    (Type::Dict(..), "pop") => format!("PyDel({base}, {})", arg(0)?.0),
                    (_, m) => return Err(self.unsupported(cx, s, format!("method {m} is not supported in a body"))),
                };
                Ok((format!("[{cur} EXCEPT !.{} = {new}]", place.field()), false))
            }
            Stmt::Return(r) => {
                let (v, _) = match &r.value {
                    Some(v) => self.expr(cx, v)?,
                    None => ("None".into(), Type::None),
                };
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
                let mut other = cx.clone();
                let b = self.elif(&mut other, &i.elif_else_clauses, cur)?;
                for l in cx.locals.iter_mut() {
                    let t1 = then.locals.iter().find(|x| x.0 == l.0).map(|x| x.1.clone()).unwrap_or(ANY);
                    let t2 = other.locals.iter().find(|x| x.0 == l.0).map(|x| x.1.clone()).unwrap_or(ANY);
                    l.1 = join(join(std::mem::replace(&mut l.1, ANY), t1), t2);
                }
                Ok((format!("(IF {c} THEN {a} ELSE {b})"), true))
            }
            Stmt::While(w) => {
                if !w.orelse.is_empty() {
                    return Err(self.unsupported(cx, s, "while ... else is not supported"));
                }
                let name = self.fresh("While");
                let params: Vec<String> = cx.bound.iter().map(|b| b.1.clone()).collect();
                let mut inner = cx.clone();
                inner.mode = Mode::Body("w".into());
                let c = self.truth(&inner, &w.test)?;
                let body = self.block(&mut inner, &w.body, "w")?;
                // the types the loop gives its locals hold on its first test too
                cx.locals = inner.locals.clone();
                let mut again = cx.clone();
                again.mode = Mode::Body("w".into());
                let c = if c.is_empty() { self.truth(&again, &w.test)? } else { c };
                // the record is passed by name: bound once, it is evaluated once
                let args = std::iter::once("w_".to_string()).chain(params.iter().cloned()).collect::<Vec<_>>().join(", ");
                let call = |r: &str| std::iter::once(r.to_string()).chain(params.iter().cloned()).collect::<Vec<_>>().join(", ");
                self.helper(format!(
                    "RECURSIVE {name}({})\n{name}({args}) == LET w == w_ IN\n  IF w.o # \"go\" \\/ ~{c} THEN w ELSE\n  LET r == {body} IN\n  IF r.o = \"brk\" THEN [r EXCEPT !.o = \"go\"]\n  ELSE IF r.o \\in {{\"go\", \"cnt\"}} THEN {name}({})\n  ELSE r",
                    vec!["_"; params.len() + 1].join(", "),
                    call("[r EXCEPT !.o = \"go\"]"),
                ));
                Ok((format!("{name}({})", call(cur)), true))
            }
            Stmt::For(f) => {
                if !f.orelse.is_empty() || f.is_async {
                    return Err(self.unsupported(cx, s, "for ... else is not supported"));
                }
                let (src, st) = self.expr(cx, &f.iter)?;
                let seq = self.as_seq(cx, &f.iter, &src, &st)?;
                let name = self.fresh("For");
                let params: Vec<String> = cx.bound.iter().map(|b| b.1.clone()).collect();
                let mut inner = cx.clone();
                let start = self.assign(&mut inner, &f.target, "q[i]".into(), elem(&st).unwrap_or(ANY), "w")?;
                inner.mode = Mode::Body("w0".into());
                let body = self.block(&mut inner, &f.body, "w0")?;
                cx.locals = inner.locals.clone();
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
            Stmt::Try(_) => Err(self.unsupported(cx, s, "try is not supported in a body")),
            Stmt::With(_) => Err(self.unsupported(cx, s, "with is not supported in a body")),
            Stmt::Match(_) => Err(self.unsupported(cx, s, "match is not supported in a body")),
            Stmt::Global(_) | Stmt::Nonlocal(_) => Err(self.unsupported(cx, s, "global and nonlocal are not supported in a body")),
            Stmt::Import(_) | Stmt::ImportFrom(_) => Err(self.unsupported(cx, s, "import is not supported in a body")),
            Stmt::FunctionDef(_) | Stmt::ClassDef(_) => Err(self.unsupported(cx, s, "a nested def or class is not supported in a body")),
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
                    let b = self.elif(cx, rest, cur)?;
                    for l in cx.locals.iter_mut() {
                        if let Some(x) = then.locals.iter().find(|x| x.0 == l.0) {
                            l.1 = join(std::mem::replace(&mut l.1, ANY), x.1.clone());
                        }
                    }
                    Ok(format!("(IF {t} THEN {a} ELSE {b})"))
                }
            },
        }
    }
}
