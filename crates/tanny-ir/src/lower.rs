//! A model of the Temporal IR as TLA⁺ (docs/checker.md §5): a root module,
//! a module for each specification it refines, and a configuration.
//!
//! The IR is resolved and checked by its front-end, so what this module
//! cannot translate is its own bug or the front-end's: an internal error.

use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;

use tanny_translate::Obligation;

use crate::ir::{Action, Arm, ClauseKind, Document, Expr, Function, Model, Param, Pred, Spec, Stmt, Tagged, Type, Value, Where};

#[derive(Debug, Clone)]
pub struct Translation {
    /// Each module: its name and text. The first is the root.
    pub modules: Vec<(String, String)>,
    pub cfg: String,
    pub check_deadlock: bool,
    pub obligations: Vec<(String, Obligation)>,
    /// The variables as the trace shows them: source name, TLA⁺ name, type.
    pub variables: Vec<(String, String, Type)>,
    /// Each model value's TLA⁺ name and value.
    pub model_values: Vec<(String, Value)>,
    /// Each action the model selects: its operator name and source name.
    pub actions: Vec<(String, String)>,
    /// The parameters' domains, as the verdict shows them, with their types.
    pub domains: Vec<(String, Vec<Value>, Type)>,
    /// Each `cover`: the TLA⁺ state predicate of a reached state that
    /// satisfies it, and its name.
    pub covers: Vec<(String, String)>,
    /// Each `leads_to(p, q)` of a property the model checks, outside a
    /// binding: the TLA⁺ state predicate of a state that satisfies `p`,
    /// and the property's name.
    pub triggers: Vec<(String, String)>,
    /// The opaque functions an action calls, by qualified name, sorted.
    pub trusted: Vec<String>,
}

/// What a front-end does not refuse and tanny does: a user's ERROR
/// `unsupported`, where another error is the front-end's bug or tanny's.
pub const UNSUPPORTED: &str = "unsupported|";

/// What the translation could not do: the front-end's or tanny's bug.
pub type Result<T> = std::result::Result<T, String>;

/// Where an expression is read.
#[derive(Clone)]
enum Mode {
    /// A predicate: the state is the module's variables.
    Pred,
    /// A body: the state is the record named, `s_x`, and its locals `l_x`.
    Body(String),
}

#[derive(Clone)]
struct Cx<'a> {
    spec: Option<&'a Spec>,
    mode: Mode,
    /// Names bound by `fn`, `let`, `case` and a `Where`: IR name, TLA⁺ expression.
    bound: Vec<(String, String)>,
    /// Parameters: IR name, TLA⁺ name.
    params: Vec<(String, String)>,
    result: Option<String>,
    /// A body's locals, each a field of its record.
    locals: Vec<String>,
    /// In an action's body, the action, and whether a call here is taken
    /// by its contract: not where it may run more than once in a step.
    by_contract: Option<(String, bool)>,
}

impl Cx<'_> {
    fn bind(&self, name: &str, tla: String) -> Self {
        let mut c = self.clone();
        c.by_contract = c.by_contract.map(|(a, _)| (a, false));
        c.bound.retain(|b| b.0 != name);
        c.bound.push((name.to_string(), tla));
        c
    }

    /// The names a helper operator defined at the top takes, to read what is
    /// bound where it is used.
    fn passed(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for (_, t) in self.params.iter().chain(&self.bound) {
            if t.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') && !out.contains(t) {
                out.push(t.clone());
            }
        }
        out
    }
}

struct T<'d> {
    doc: &'d Document,
    model: &'d Model,
    counter: Cell<usize>,
    helpers: RefCell<Vec<String>>,
    functions: RefCell<Vec<String>>,
    model_values: RefCell<BTreeSet<(String, String)>>,
    /// The results of the calls taken by contract in the action translated:
    /// each call's expression, by address, and its choice's name and set.
    choices: RefCell<Vec<(usize, String, String)>>,
    trusted: RefCell<BTreeSet<String>>,
    /// The actions whose bodies call a function by its contract.
    contracted: RefCell<BTreeSet<String>>,
    /// The `p` of each `leads_to(p, q)` translated since the clause began.
    leads: RefCell<Vec<String>>,
    /// The `p` of each `leads_to` of the specification's clauses, with the clause's name.
    triggers: RefCell<Vec<(String, String)>>,
}

/// A TLA⁺ identifier for any name.
fn ident(name: &str) -> String {
    name.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect()
}

fn var(name: &str) -> String {
    format!("v_{}", ident(name))
}

fn model_value_name(sort: &str, name: &str) -> String {
    format!("{}_{}", ident(sort), ident(name))
}

fn int(i: i64) -> String {
    match i {
        // TLC reads a literal of 31 bits at most: -2147483648 is written as a difference
        i64::MIN => "(-9223372036854775807 - 1)".into(),
        -2147483648 => "(-2147483647 - 1)".into(),
        i if i < 0 => format!("({i})"),
        i => i.to_string(),
    }
}

fn string(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

fn conj(parts: &[String]) -> String {
    match parts {
        [] => "TRUE".into(),
        [one] => one.clone(),
        many => format!("({})", many.join(" /\\ ")),
    }
}

fn conj_lines(parts: &[String]) -> String {
    match parts {
        [] => "TRUE".into(),
        many => many.iter().map(|p| format!("/\\ {p}")).collect::<Vec<_>>().join("\n  "),
    }
}

fn call(name: &str, args: &[String]) -> String {
    if args.is_empty() { name.to_string() } else { format!("{name}({})", args.join(", ")) }
}

/// Translate a model that has no errors.
pub fn translate(doc: &Document, model: &Model) -> Result<Translation> {
    let t = T {
        doc,
        model,
        counter: Cell::new(0),
        helpers: RefCell::new(Vec::new()),
        functions: RefCell::new(Vec::new()),
        model_values: RefCell::new(BTreeSet::new()),
        choices: RefCell::new(Vec::new()),
        trusted: RefCell::new(BTreeSet::new()),
        contracted: RefCell::new(BTreeSet::new()),
        leads: RefCell::new(Vec::new()),
        triggers: RefCell::new(Vec::new()),
    };
    if let Some(q) = &model.spec {
        let mut translation = t.spec_model(doc.spec(q).ok_or_else(|| format!("the model {} names no specification {q}", model.name))?)?;
        translation.trusted = t.trusted.take().into_iter().collect();
        Ok(translation)
    } else if let Some(q) = &model.contract {
        t.contract_model(doc.function(q).ok_or_else(|| format!("the model {} names no function {q}", model.name))?)
    } else {
        Err(format!("the model {} checks nothing", model.name))
    }
}

impl<'d> T<'d> {
    fn fresh(&self, prefix: &str) -> String {
        let n = self.counter.get() + 1;
        self.counter.set(n);
        format!("{prefix}{n}")
    }

    fn helper(&self, text: String) {
        self.helpers.borrow_mut().push(text);
    }

    fn value(&self, v: &Value) -> String {
        let all = |xs: &[Value]| xs.iter().map(|x| self.value(x)).collect::<Vec<_>>().join(", ");
        match v {
            Value::None(()) => "None".into(),
            Value::Bool(b) => if *b { "TRUE" } else { "FALSE" }.into(),
            Value::Int(i) => int(*i),
            Value::Str(s) => string(s),
            Value::Tagged(Tagged::Tuple(xs) | Tagged::Seq(xs)) => format!("<<{}>>", all(xs)),
            Value::Tagged(Tagged::Set(xs)) => format!("{{{}}}", all(xs)),
            Value::Tagged(Tagged::Map(kvs)) if kvs.is_empty() => "IrEmpty".into(),
            Value::Tagged(Tagged::Map(kvs)) => {
                format!("({})", kvs.iter().map(|(k, v)| format!("{} :> {}", self.value(k), self.value(v))).collect::<Vec<_>>().join(" @@ "))
            }
            Value::Tagged(Tagged::Model(sort, name)) => {
                self.model_values.borrow_mut().insert((sort.clone(), name.clone()));
                model_value_name(sort, name)
            }
            Value::Tagged(Tagged::Variant(tag, xs)) => format!("[tag |-> {}, of |-> <<{}>>]", string(tag), all(xs)),
        }
    }

    fn cx(&self, spec: Option<&'d Spec>, mode: Mode) -> Cx<'d> {
        Cx { spec, mode, bound: Vec::new(), params: Vec::new(), result: None, locals: Vec::new(), by_contract: None }
    }

    fn with_params(&self, mut cx: Cx<'d>, params: &[Param], prefix: &str) -> Cx<'d> {
        for p in params {
            cx.params.push((p.name.clone(), format!("{prefix}{}", ident(&p.name))));
        }
        cx
    }

    // -----------------------------------------------------------------
    // Expressions
    // -----------------------------------------------------------------

    fn expr(&self, cx: &Cx, e: &Expr) -> Result<String> {
        Ok(match e {
            Expr::Lit { v } => self.value(v),
            Expr::Var { name, primed } => match &cx.mode {
                Mode::Pred => format!("{}{}", var(name), if *primed { "'" } else { "" }),
                Mode::Body(_) if *primed => return Err(format!("a body reads {name} after the step")),
                Mode::Body(cur) => format!("{cur}.s_{}", ident(name)),
            },
            Expr::Const { name } => var(name),
            Expr::Param { name } => {
                cx.params.iter().find(|p| &p.0 == name).map(|p| p.1.clone()).ok_or_else(|| format!("no parameter {name}"))?
            }
            Expr::Local { name } => match cx.bound.iter().rev().find(|b| &b.0 == name) {
                Some((_, t)) => t.clone(),
                None => match &cx.mode {
                    Mode::Body(cur) if cx.locals.contains(name) => format!("IrLocal({cur}.l_{})", ident(name)),
                    _ => return Err(format!("no local {name}")),
                },
            },
            Expr::Result => cx.result.clone().ok_or("result outside an Ensures")?,
            Expr::Op { op, args, range: None } => self.op(cx, op, args)?,
            Expr::Op { op, args, range: Some((lo, hi)) } => self.bounded(cx, op, args, lo, hi)?,
            Expr::If { cond, then, otherwise } => {
                format!("(IF {} THEN {} ELSE {})", self.expr(cx, cond)?, self.expr(cx, then)?, self.expr(cx, otherwise)?)
            }
            Expr::Let { name, value, body } => {
                let n = format!("{}_{}", self.fresh("b"), ident(name));
                let v = self.expr(cx, value)?;
                let b = self.expr(&cx.bind(name, n.clone()), body)?;
                format!("(LET {n} == {v} IN Strict({n}, {b}))")
            }
            Expr::Fn { .. } => return Err("a function outside an operator's argument".into()),
            Expr::Apply { operator: Some(name), args, .. } => {
                let spec = cx.spec.ok_or("an operator outside a specification")?;
                if !spec.operators.iter().any(|o| &o.name == name) {
                    return Err(format!("{} has no operator {name}", spec.name));
                }
                let state = match &cx.mode {
                    Mode::Pred => "Cur".to_string(),
                    Mode::Body(cur) => cur.clone(),
                };
                let mut all = vec![state];
                for a in args {
                    all.push(self.expr(cx, a)?);
                }
                call(&format!("P_{}", ident(name)), &all)
            }
            Expr::Apply { function: Some(q), args, .. } => {
                let f = self.doc.function(q).ok_or_else(|| format!("no function {q}"))?;
                let all = args.iter().map(|a| self.expr(cx, a)).collect::<Result<Vec<_>>>()?;
                match (self.model.by_contract.iter().find(|c| &c.function == q), &cx.by_contract) {
                    (Some(c), Some((action, true))) => return self.by_contract(f, c, action, e, all),
                    (Some(_), Some((_, false))) => {
                        return Err(format!(
                            "{UNSUPPORTED}{} is called by its contract, which a loop or a fn does not take: call it once, outside it",
                            f.name
                        ));
                    }
                    _ => {}
                }
                self.need_function(f)?;
                call(&format!("F_{}", ident(q)), &all)
            }
            Expr::Apply { .. } => return Err("an apply of nothing".into()),
            Expr::Tuple { items } | Expr::Seq { items } => format!("<<{}>>", self.list(cx, items)?),
            Expr::Set { items } => format!("{{{}}}", self.list(cx, items)?),
            Expr::Map { entries } if entries.is_empty() => "IrEmpty".into(),
            Expr::Map { entries } => {
                // a later key wins, and @@ prefers its left
                let mut parts = Vec::new();
                for (k, v) in entries.iter().rev() {
                    parts.push(format!("{} :> {}", self.expr(cx, k)?, self.expr(cx, v)?));
                }
                format!("({})", parts.join(" @@ "))
            }
            Expr::Variant { tag, of } => format!("[tag |-> {}, of |-> <<{}>>]", string(tag), self.list(cx, of)?),
            Expr::Case { of, arms, otherwise } => {
                let t = self.fresh("c");
                let mut out = match otherwise {
                    Some(e) => self.expr(cx, e)?,
                    None => "IrFail(\"no arm matches the value\")".into(),
                };
                for arm in arms.iter().rev() {
                    let (inner, lets) = self.arm(cx, &t, arm);
                    let body = self.expr(&inner, &arm.body)?;
                    out = format!("IF {t}.tag = {} THEN {lets}{body} ELSE {out}", string(&arm.tag));
                }
                format!("(LET {t} == {} IN {out})", self.expr(cx, of)?)
            }
            Expr::Fail { message } => format!("IrFail({})", string(message)),
            Expr::Prime { arg } => format!("({})'", self.expr(cx, arg)?),
            Expr::Unchanged { args } => format!("UNCHANGED <<{}>>", self.list(cx, args)?),
            Expr::Enabled { action, args } => format!("ENABLED {}", self.action_call(cx, action, args)?),
            Expr::Always { arg } => format!("[]({})", self.expr(cx, arg)?),
            Expr::Eventually { arg } => format!("<>({})", self.expr(cx, arg)?),
            Expr::LeadsTo { args } => match args.as_slice() {
                [p, q] => {
                    let p = self.expr(cx, p)?;
                    // under a binding, `p` has a free name
                    if cx.bound.is_empty() {
                        self.leads.borrow_mut().push(p.clone());
                    }
                    format!("(({p}) ~> ({}))", self.expr(cx, q)?)
                }
                _ => return Err("leads_to takes two arguments".into()),
            },
            Expr::Fair { strong, action, args, on } => {
                // fairness forces a step that changes state, so it would force the value of a call
                // that does, which the function need never return: a PASS of a liveness property
                if self.contracted.borrow().contains(action) {
                    return Err(format!(
                        "{UNSUPPORTED}fairness of {action}, which calls a function by its contract: fairness would make the function return the value that changes state"
                    ));
                }
                let sub = match on {
                    Some(e) => format!("<<{}>>", self.expr(cx, e)?),
                    None => "vars".into(),
                };
                format!("{}_{sub}({})", if *strong { "SF" } else { "WF" }, self.action_call(cx, action, args)?)
            }
        })
    }

    fn list(&self, cx: &Cx, items: &[Expr]) -> Result<String> {
        Ok(items.iter().map(|x| self.expr(cx, x)).collect::<Result<Vec<_>>>()?.join(", "))
    }

    /// A `case` arm's fields bound: the context, and the `LET` that binds them.
    fn arm<'c, B>(&self, cx: &Cx<'c>, t: &str, arm: &Arm<B>) -> (Cx<'c>, String) {
        let mut inner = cx.clone();
        let mut lets = Vec::new();
        for (i, b) in arm.binds.iter().enumerate() {
            let n = format!("{}_{}", self.fresh("b"), ident(b));
            lets.push(format!("{n} == {t}.of[{}]", i + 1));
            inner = inner.bind(b, n);
        }
        let lets = if lets.is_empty() { String::new() } else { format!("LET {} IN ", lets.join("\n      ")) };
        (inner, lets)
    }

    fn action_call(&self, cx: &Cx, action: &str, args: &[Expr]) -> Result<String> {
        let spec = cx.spec.ok_or("an action outside a specification")?;
        if !spec.actions.iter().any(|a| a.name == action) {
            return Err(format!("{} has no action {action}", spec.name));
        }
        let all = args.iter().map(|a| self.expr(cx, a)).collect::<Result<Vec<_>>>()?;
        Ok(call(&format!("A_{}", ident(action)), &all))
    }

    /// A `fn` argument: its TLA⁺ parameter names, and its body over them.
    fn lambda(&self, cx: &Cx, e: &Expr, arity: usize) -> Result<(Vec<String>, String)> {
        let Expr::Fn { params, body } = e else { return Err("an operator takes a fn here".into()) };
        if params.len() != arity {
            return Err(format!("a fn of {} parameters where one of {arity} is taken", params.len()));
        }
        let mut inner = cx.clone();
        let mut names = Vec::new();
        for p in params {
            let n = format!("{}_{}", self.fresh("b"), ident(p));
            inner = inner.bind(p, n.clone());
            names.push(n);
        }
        Ok((names, self.expr(&inner, body)?))
    }

    /// An integer operator that fails outside `lo..hi` (docs/ir.md §6.2).
    /// TLA⁺'s integers have 32 bits: a bound past them is no check, as a
    /// value past them is Manyan's error. At a bound, addition, subtraction,
    /// negation, `abs` and division are checked before they compute, so
    /// that `i32`'s overflow is the user's failure, not Manyan's.
    fn bounded(&self, cx: &Cx, op: &str, args: &[Expr], lo: &serde_json::Number, hi: &serde_json::Number) -> Result<String> {
        let fits = |n: &serde_json::Number| n.as_i64().filter(|i| i32::try_from(*i).is_ok());
        let (lo, hi) = (fits(lo).map(int), fits(hi).map(int));
        if lo.is_none() && hi.is_none() {
            return self.op(cx, op, args);
        }
        let x = self.fresh("x");
        let y = self.fresh("y");
        let either = |l: Option<String>, h: Option<String>| -> Vec<String> { l.into_iter().chain(h).collect() };
        let before: Vec<String> = match op {
            "int.add" => either(
                lo.as_ref().map(|lo| format!("({y} < 0 /\\ {x} < {lo} - {y})")),
                hi.as_ref().map(|hi| format!("({y} >= 0 /\\ {x} > {hi} - {y})")),
            ),
            "int.sub" => either(
                lo.as_ref().map(|lo| format!("({y} >= 0 /\\ {x} < {lo} + {y})")),
                hi.as_ref().map(|hi| format!("({y} < 0 /\\ {x} > {hi} + {y})")),
            ),
            "int.neg" | "int.abs" => {
                let neg = either(
                    lo.as_ref().map(|lo| format!("({x} > 0 /\\ -{x} < {lo})")),
                    hi.as_ref().map(|hi| format!("({x} < 0 /\\ {x} < -{hi})")),
                );
                if op == "int.abs" { hi.iter().map(|hi| format!("({x} < 0 /\\ {x} < -{hi})")).collect() } else { neg }
            }
            "int.div_trunc" => hi.iter().map(|hi| format!("({x} < 0 /\\ {y} = -1 /\\ {x} < -{hi})")).collect(),
            _ => Vec::new(),
        };
        let (lets, value) = match (op, args.len()) {
            ("int.wrap", 1) => {
                let v = self.expr(cx, &args[0])?;
                return Ok(match (&lo, &hi) {
                    (Some(l), Some(h)) => format!("IrWrap({v}, {l}, {h})"),
                    // a bound past 32 bits: every integer TLC holds is inside it, and
                    // one past the other bound wraps to an integer TLC does not hold
                    (Some(l), None) => format!("(LET {x} == {v} IN IF {x} < {l} THEN IrPast ELSE {x})"),
                    (None, Some(h)) => format!("(LET {x} == {v} IN IF {x} > {h} THEN IrPast ELSE {x})"),
                    (None, None) => v,
                });
            }
            (_, 1) => {
                let inner = cx.bind("#x", x.clone());
                (format!("{x} == {}", self.expr(cx, &args[0])?), self.op(&inner, op, &[Expr::Local { name: "#x".into() }])?)
            }
            (_, 2) => {
                let inner = cx.bind("#x", x.clone()).bind("#y", y.clone());
                let both = [Expr::Local { name: "#x".into() }, Expr::Local { name: "#y".into() }];
                (format!("{x} == {} {y} == {}", self.expr(cx, &args[0])?, self.expr(cx, &args[1])?), self.op(&inner, op, &both)?)
            }
            _ => return Err(format!("{op} takes no range")),
        };
        let checked = if before.is_empty() {
            format!("(LET {lets} IN {value})")
        } else {
            format!("(LET {lets} IN IF {} THEN IrFail(\"integer overflow\") ELSE {value})", before.join(" \\/ "))
        };
        let r = self.fresh("r");
        let after = either(lo.map(|lo| format!("{r} < {lo}")), hi.map(|hi| format!("{r} > {hi}")));
        Ok(format!("(LET {r} == {checked} IN IF {} THEN IrFail(\"integer overflow\") ELSE {r})", after.join(" \\/ ")))
    }

    fn op(&self, cx: &Cx, op: &str, args: &[Expr]) -> Result<String> {
        let n = |want: usize| -> Result<()> {
            if args.len() == want { Ok(()) } else { Err(format!("{op} takes {want} arguments, not {}", args.len())) }
        };
        let a = |i: usize| -> Result<String> { self.expr(cx, &args[i]) };
        let lam = |i: usize, arity: usize| self.lambda(cx, &args[i], arity);
        let bin = |f: &str| -> Result<String> {
            n(2)?;
            Ok(format!("({} {f} {})", a(0)?, a(1)?))
        };
        let fun = |f: &str, want: usize| -> Result<String> {
            n(want)?;
            let all = (0..want).map(a).collect::<Result<Vec<_>>>()?;
            Ok(format!("{f}({})", all.join(", ")))
        };
        // an operator over the elements of a sequence, each bound in `body`
        let over_seq = |make: &dyn Fn(&str, &str, &str) -> String| -> Result<String> {
            n(2)?;
            let q = self.fresh("q");
            let (ps, body) = lam(1, 1)?;
            Ok(format!("(LET {q} == {} IN {})", a(0)?, make(&q, &ps[0], &body)))
        };
        Ok(match op {
            "not" => {
                n(1)?;
                self.truth(cx, &args[0], false)?
            }
            "and" | "or" => {
                n(2)?;
                let f = if op == "and" { "/\\" } else { "\\/" };
                format!("({} {f} {})", self.truth(cx, &args[0], true)?, self.truth(cx, &args[1], true)?)
            }
            "implies" => bin("=>")?,
            "eq" | "ne" => {
                n(2)?;
                // a variable first, so that TLC reads it as one it may assign
                let assigns = |e: &Expr| matches!(e, Expr::Var { .. });
                let (l, r) = if assigns(&args[1]) && !assigns(&args[0]) { (a(1)?, a(0)?) } else { (a(0)?, a(1)?) };
                format!("({l} {} {r})", if op == "eq" { "=" } else { "#" })
            }
            "int.add" => bin("+")?,
            "int.sub" => bin("-")?,
            "int.mul" => bin("*")?,
            "int.neg" => {
                n(1)?;
                format!("(-({}))", a(0)?)
            }
            "int.abs" => fun("IrAbs", 1)?,
            "int.pow" => fun("IrPow", 2)?,
            "int.div_floor" => fun("IrDivFloor", 2)?,
            "int.mod_floor" => fun("IrModFloor", 2)?,
            "int.div_trunc" => fun("IrDivTrunc", 2)?,
            "int.rem_trunc" => fun("IrRemTrunc", 2)?,
            "int.lt" => bin("<")?,
            "int.le" => bin("<=")?,
            "int.gt" => bin(">")?,
            "int.ge" => bin(">=")?,
            "int.min" => fun("IrMin", 2)?,
            "int.max" => fun("IrMax", 2)?,
            "int.wrap" => {
                n(1)?;
                a(0)?
            }
            "seq.len" => fun("Len", 1)?,
            "seq.at" => fun("IrAt", 2)?,
            "seq.at_py" => fun("IrAtPy", 2)?,
            "seq.set" => fun("IrSet", 3)?,
            "seq.set_py" => fun("IrSetPy", 3)?,
            "seq.slice" => fun("IrSlice", 3)?,
            "seq.slice_py" => fun("IrSlicePy", 3)?,
            "seq.concat" => bin("\\o")?,
            "seq.append" => fun("Append", 2)?,
            "seq.first" => fun("IrFirst", 1)?,
            "seq.last" => fun("IrLast", 1)?,
            "seq.drop_last" => fun("IrDropLast", 1)?,
            "seq.drop_first" => fun("IrDropFirst", 1)?,
            "seq.contains" => {
                n(2)?;
                // as \in, which TLC enumerates in Init and Next
                let s = a(0)?;
                format!("({} \\in IrElems({s}))", a(1)?)
            }
            "seq.count" => fun("IrCount", 2)?,
            "seq.index_of" => fun("IrIndexOf", 2)?,
            "seq.reverse" => fun("IrReverse", 1)?,
            "seq.sort" => fun("IrSort", 1)?,
            "seq.range" => fun("IrRange", 2)?,
            "seq.repeat" => fun("IrRepeat", 2)?,
            "seq.zip" => fun("IrZip", 2)?,
            "seq.enumerate" => fun("IrEnumerate", 1)?,
            "seq.elems" => fun("IrElems", 1)?,
            "seq.sum" => fun("IrSum", 1)?,
            "seq.min" => fun("IrSeqMin", 1)?,
            "seq.max" => fun("IrSeqMax", 1)?,
            "seq.map" => over_seq(&|q, x, body| format!("[k \\in 1..Len({q}) |-> LET {x} == {q}[k] IN {body}]"))?,
            "seq.filter" => over_seq(&|q, x, body| format!("SelectSeq({q}, LAMBDA {x} : {body})"))?,
            "seq.flat_map" => over_seq(&|q, x, body| format!("IrConcatAll([k \\in 1..Len({q}) |-> LET {x} == {q}[k] IN {body}])"))?,
            "seq.all" => over_seq(&|q, x, body| format!("\\A k \\in 1..Len({q}) : LET {x} == {q}[k] IN {body}"))?,
            "seq.any" => over_seq(&|q, x, body| format!("\\E k \\in 1..Len({q}) : LET {x} == {q}[k] IN {body}"))?,
            "seq.fold" => {
                n(3)?;
                let (ps, body) = lam(2, 2)?;
                format!("IrFold({}, {}, LAMBDA {}, {} : {body})", a(0)?, a(1)?, ps[0], ps[1])
            }
            "set.card" => fun("Cardinality", 1)?,
            "set.contains" => {
                n(2)?;
                let s = a(0)?;
                format!("({} \\in {s})", a(1)?)
            }
            "set.union" => bin("\\cup")?,
            "set.inter" => bin("\\cap")?,
            "set.diff" => bin("\\")?,
            "set.symdiff" => {
                n(2)?;
                let (s, t) = (self.fresh("s"), self.fresh("s"));
                format!("(LET {s} == {} {t} == {} IN ({s} \\ {t}) \\cup ({t} \\ {s}))", a(0)?, a(1)?)
            }
            "set.subset" => bin("\\subseteq")?,
            "set.psubset" => {
                n(2)?;
                let (s, t) = (self.fresh("s"), self.fresh("s"));
                format!("(LET {s} == {} {t} == {} IN {s} \\subseteq {t} /\\ {s} # {t})", a(0)?, a(1)?)
            }
            "set.insert" => {
                n(2)?;
                format!("({} \\cup {{{}}})", a(0)?, a(1)?)
            }
            "set.discard" => {
                n(2)?;
                format!("({} \\ {{{}}})", a(0)?, a(1)?)
            }
            "set.remove" => fun("IrRemove", 2)?,
            "set.range" => {
                n(2)?;
                format!("({}..({} - 1))", a(0)?, a(1)?)
            }
            "set.sorted" => fun("IrSorted", 1)?,
            "set.sum" => fun("IrSetSum", 1)?,
            "set.min" => fun("IrSetMin", 1)?,
            "set.max" => fun("IrSetMax", 1)?,
            "set.map" => {
                n(2)?;
                let (ps, body) = lam(1, 1)?;
                format!("{{{body} : {} \\in {}}}", ps[0], a(0)?)
            }
            "set.filter" => {
                n(2)?;
                let (ps, body) = lam(1, 1)?;
                format!("{{{} \\in {} : {body}}}", ps[0], a(0)?)
            }
            "set.all" | "set.any" => {
                n(2)?;
                let (ps, body) = lam(1, 1)?;
                format!("(\\{} {} \\in {} : {body})", if op == "set.all" { "A" } else { "E" }, ps[0], a(0)?)
            }
            "set.choose" => {
                n(2)?;
                let (ps, body) = lam(1, 1)?;
                let s = self.fresh("s");
                format!(
                    "(LET {s} == {} IN IF \\E {x} \\in {s} : {body} THEN CHOOSE {x} \\in {s} : {body} ELSE IrFail(\"no value to choose\"))",
                    a(0)?,
                    x = ps[0]
                )
            }
            "map.len" => {
                n(1)?;
                format!("Cardinality(DOMAIN {})", a(0)?)
            }
            "map.has" => {
                n(2)?;
                let m = a(0)?;
                format!("({} \\in DOMAIN {m})", a(1)?)
            }
            "map.get" => fun("IrGet", 2)?,
            "map.get_or" => fun("IrGetOr", 3)?,
            "map.put" => fun("IrPut", 3)?,
            "map.del" => fun("IrDel", 2)?,
            "map.remove" => fun("IrRemoveKey", 2)?,
            "map.keys" => {
                n(1)?;
                format!("(DOMAIN {})", a(0)?)
            }
            "map.items" => fun("IrItems", 1)?,
            "map.values" => fun("IrValues", 1)?,
            "map.from_set" => {
                n(2)?;
                let (ps, body) = lam(1, 1)?;
                format!("[{} \\in {} |-> {body}]", ps[0], a(0)?)
            }
            "tuple.get" => {
                n(2)?;
                let Expr::Lit { v: Value::Int(i) } = &args[1] else { return Err("tuple.get takes a literal index".into()) };
                format!("{}[{}]", a(0)?, i + 1)
            }
            "variant.is" => {
                n(2)?;
                let Expr::Lit { v: Value::Str(tag) } = &args[1] else { return Err("variant.is takes a literal tag".into()) };
                format!("({}.tag = {})", a(0)?, string(tag))
            }
            _ => return Err(format!("no operator {op}")),
        })
    }

    // -----------------------------------------------------------------
    // Bodies
    // -----------------------------------------------------------------

    /// The record a body starts from: `state` gives each variable's value.
    fn start(&self, cx: &Cx, state: impl Fn(&str) -> String) -> String {
        let mut fields: Vec<String> = Vec::new();
        if let Some(spec) = cx.spec {
            for v in &spec.variables {
                fields.push(format!("s_{} |-> {}", ident(&v.name), state(&v.name)));
            }
        }
        for l in &cx.locals {
            fields.push(format!("l_{} |-> Undef", ident(l)));
        }
        fields.extend(["o |-> \"go\"".into(), "ret |-> None".into(), "line |-> 0".into()]);
        format!("[{}]", fields.join(", "))
    }

    /// A body run from the record `st`, as an expression of the record it ends with.
    fn block(&self, cx: &Cx, body: &[Stmt], st: &str) -> Result<String> {
        let mut lets = Vec::new();
        let mut cur = st.to_string();
        let mut may_stop = false;
        // each statement is an operator of the record before it: Manyan, as
        // TLC, evaluates a LET definition each time it is named, where an
        // operator's argument is evaluated once; a chain of definitions
        // naming the one before twice would take time exponential in its length
        for s in body {
            let p = self.fresh("p");
            let mut here = cx.clone();
            here.mode = Mode::Body(p.clone());
            let (e, stops) = self.stmt(&here, s, &p)?;
            let e = if may_stop { format!("IF {p}.o # \"go\" THEN {p} ELSE {e}") } else { e };
            let (step, next) = (self.fresh("S"), self.fresh("st"));
            lets.push(format!("{step}({p}) == {e}"));
            lets.push(format!("{next} == {step}({cur})"));
            cur = next;
            may_stop |= stops;
        }
        Ok(if lets.is_empty() { cur } else { format!("LET {} IN {cur}", lets.join("\n      ")) })
    }

    /// A statement: the record it gives, and whether it may stop the body.
    fn stmt(&self, cx: &Cx, s: &Stmt, cur: &str) -> Result<(String, bool)> {
        Ok(match s {
            Stmt::Assign { var: Some(v), local: None, value } => {
                let spec = cx.spec.ok_or("a variable assigned outside a specification")?;
                if !spec.variables.iter().any(|x| &x.name == v) {
                    return Err(format!("{} has no variable {v}", spec.name));
                }
                (format!("[{cur} EXCEPT !.s_{} = {}]", ident(v), self.expr(cx, value)?), false)
            }
            Stmt::Assign { var: None, local: Some(l), value } => {
                (format!("[{cur} EXCEPT !.l_{} = {}]", ident(l), self.expr(cx, value)?), false)
            }
            Stmt::Assign { .. } => return Err("an assignment to a variable or a local, not both".into()),
            Stmt::If { cond, then, otherwise } => {
                let c = self.expr(cx, cond)?;
                (format!("(IF {c} THEN {} ELSE {})", self.block(cx, then, cur)?, self.block(cx, otherwise, cur)?), true)
            }
            Stmt::Case { of, arms, otherwise } => {
                let t = self.fresh("c");
                let mut out = match otherwise {
                    Some(b) => self.block(cx, b, cur)?,
                    None => "IrFail(\"no arm matches the value\")".into(),
                };
                for arm in arms.iter().rev() {
                    let (inner, lets) = self.arm(cx, &t, arm);
                    let body = self.block(&inner, &arm.body, cur)?;
                    out = format!("IF {t}.tag = {} THEN {lets}{body} ELSE {out}", string(&arm.tag));
                }
                (format!("(LET {t} == {} IN {out})", self.expr(cx, of)?), true)
            }
            Stmt::While { cond, body, at } => {
                let name = self.fresh("While");
                let params = cx.passed();
                let mut inner = cx.clone();
                inner.mode = Mode::Body("w".into());
                inner.by_contract = inner.by_contract.map(|(a, _)| (a, false));
                let c = self.expr(&inner, cond)?;
                let b = self.block(&inner, body, "w")?;
                let args = |r: &str, n: &str| {
                    [r.to_string(), n.to_string()].into_iter().chain(params.iter().cloned()).collect::<Vec<_>>().join(", ")
                };
                self.helper(format!(
                    "RECURSIVE {name}({})\n{name}({}) == LET w == w_ IN\n  IF w.o # \"go\" \\/ ~({c}) THEN w ELSE\n  IF n = Turns THEN IrLoop({}) ELSE\n  LET r == {b} IN\n  IF r.o = \"brk\" THEN [r EXCEPT !.o = \"go\"]\n  ELSE IF r.o \\in {{\"go\", \"cnt\"}} THEN {name}({})\n  ELSE r",
                    vec!["_"; params.len() + 2].join(", "),
                    args("w_", "n"),
                    at.map_or(0, |a| a.1),
                    args("[r EXCEPT !.o = \"go\"]", "n + 1"),
                ));
                (format!("{name}({})", args(cur, "0")), true)
            }
            Stmt::For { var: v, over, body } => {
                let seq = self.expr(cx, over)?;
                let name = self.fresh("For");
                let params = cx.passed();
                let mut inner = cx.clone();
                inner.mode = Mode::Body("w0".into());
                inner.by_contract = inner.by_contract.map(|(a, _)| (a, false));
                let b = self.block(&inner, body, "w0")?;
                let args = |r: &str, q: &str, i: &str| {
                    [r.to_string(), q.to_string(), i.to_string()].into_iter().chain(params.iter().cloned()).collect::<Vec<_>>().join(", ")
                };
                self.helper(format!(
                    "RECURSIVE {name}({})\n{name}({}) == LET w == w_ IN\n  IF w.o # \"go\" \\/ i > Len(q) THEN w ELSE\n  LET w0 == [w EXCEPT !.l_{} = q[i]]\n      r == {b} IN\n  IF r.o = \"brk\" THEN [r EXCEPT !.o = \"go\"]\n  ELSE IF r.o \\in {{\"go\", \"cnt\"}} THEN {name}({})\n  ELSE r",
                    vec!["_"; params.len() + 3].join(", "),
                    args("w_", "q", "i"),
                    ident(v),
                    args("[r EXCEPT !.o = \"go\"]", "q", "i + 1"),
                ));
                (format!("{name}({})", args(cur, &seq, "1")), true)
            }
            Stmt::Break => (format!("[{cur} EXCEPT !.o = \"brk\"]"), true),
            Stmt::Continue => (format!("[{cur} EXCEPT !.o = \"cnt\"]"), true),
            Stmt::Return { value } => {
                let v = match value {
                    Some(v) => self.expr(cx, v)?,
                    None => "None".into(),
                };
                (format!("[{cur} EXCEPT !.o = \"ret\", !.ret = {v}]"), true)
            }
            Stmt::Assert { cond, at } => {
                let c = self.expr(cx, cond)?;
                (format!("IF {c} THEN {cur} ELSE [{cur} EXCEPT !.o = \"assert\", !.line = {}]", at.1), true)
            }
            Stmt::Refuse { .. } => (format!("[{cur} EXCEPT !.o = \"raise\"]"), true),
            Stmt::Fail { message, .. } => (format!("IrFail({})", string(message)), true),
        })
    }

    /// The locals a body assigns, and its loops bind.
    fn locals(body: &[Stmt], out: &mut Vec<String>) {
        for s in body {
            match s {
                Stmt::Assign { local: Some(l), .. } if !out.contains(l) => out.push(l.clone()),
                Stmt::For { var: v, body, .. } => {
                    if !out.contains(v) {
                        out.push(v.clone());
                    }
                    Self::locals(body, out);
                }
                Stmt::While { body, .. } => Self::locals(body, out),
                Stmt::If { then, otherwise, .. } => {
                    Self::locals(then, out);
                    Self::locals(otherwise, out);
                }
                Stmt::Case { arms, otherwise, .. } => {
                    arms.iter().for_each(|a| Self::locals(&a.body, out));
                    if let Some(o) = otherwise {
                        Self::locals(o, out);
                    }
                }
                _ => {}
            }
        }
    }

    /// The variables a body assigns.
    fn writes(body: &[Stmt], out: &mut Vec<String>) {
        for s in body {
            match s {
                Stmt::Assign { var: Some(v), .. } if !out.contains(v) => out.push(v.clone()),
                Stmt::For { body, .. } | Stmt::While { body, .. } => Self::writes(body, out),
                Stmt::If { then, otherwise, .. } => {
                    Self::writes(then, out);
                    Self::writes(otherwise, out);
                }
                Stmt::Case { arms, otherwise, .. } => {
                    arms.iter().for_each(|a| Self::writes(&a.body, out));
                    if let Some(o) = otherwise {
                        Self::writes(o, out);
                    }
                }
                _ => {}
            }
        }
    }

    /// A routine's body as two operators: `R_name`, the record it ends in,
    /// and `name`, its value, which fails where an `assert` of it fails or it
    /// refuses: a refusal is a failure where nothing stands for it.
    fn routine(
        &self,
        name: &str,
        label: &str,
        cx: &mut Cx,
        params: &[String],
        body: &[Stmt],
        state: impl Fn(&str) -> String,
    ) -> Result<String> {
        let mut locals = Vec::new();
        Self::locals(body, &mut locals);
        cx.locals = locals;
        let start = self.start(cx, state);
        let b = self.block(cx, body, "st0")?;
        let head = |n: &str| call(n, params);
        let record = head(&format!("R_{name}"));
        let value = format!(
            "LET r == {record} IN IF r.o = \"assert\" THEN Assert(FALSE, \"tanny|assertion|{label}|\" \\o ToString(r.line)) ELSE IF r.o = \"raise\" THEN IrFail(\"{label} refused\") ELSE r.ret"
        );
        let value = if params.is_empty() { value } else { format!("Strict(<<{}>>, {value})", params.join(", ")) };
        Ok(format!("{record} == LET st0 == {start} IN {b}\n{} == {value}", head(name)))
    }

    fn need_function(&self, f: &'d Function) -> Result<()> {
        let name = format!("F_{}", ident(&f.qualname));
        if self.functions.borrow().contains(&name) {
            return Ok(());
        }
        self.functions.borrow_mut().push(name.clone());
        let mut cx = self.with_params(self.cx(None, Mode::Body("st0".into())), &f.params, "a_");
        let params: Vec<String> = cx.params.iter().map(|p| p.1.clone()).collect();
        let body = f.body.as_ref().ok_or_else(|| format!("{} is opaque, and called where its body would run", f.qualname))?;
        let text = self.routine(&name, &f.name, &mut cx, &params, body, |_| String::new())?;
        self.helper(text);
        Ok(())
    }

    // -----------------------------------------------------------------
    // Specifications
    // -----------------------------------------------------------------

    fn pred(&self, cx: &Cx, p: &Pred) -> Result<String> {
        self.truth(cx, &p.expr, true)
    }

    /// A predicate, or an operand of its `and`, `or` or `not`: a primed
    /// variable tested is `v' = TRUE` or `= FALSE`, as TLC assigns one only by
    /// an `=` or a `\in`.
    fn truth(&self, cx: &Cx, e: &Expr, holds: bool) -> Result<String> {
        let t = self.expr(cx, e)?;
        Ok(match (e, holds) {
            (Expr::Var { primed: true, .. }, true) => format!("({t} = TRUE)"),
            (Expr::Var { primed: true, .. }, false) => format!("({t} = FALSE)"),
            (_, true) => t,
            (_, false) => format!("~({t})"),
        })
    }

    fn where_on(&self, spec: Option<&'d Spec>, w: &Where, tla: &str) -> Result<String> {
        let cx = self.cx(spec, Mode::Pred).bind(&w.bind, tla.to_string());
        self.expr(&cx, &w.expr)
    }

    fn domain_set(&self, spec: Option<&'d Spec>, key: &str, p: &Param) -> Result<String> {
        let values = self.model.domains.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone()).unwrap_or_default();
        self.values_set(spec, &values, p)
    }

    /// The values given, where `p`'s `wheres` hold.
    fn values_set(&self, spec: Option<&'d Spec>, values: &[Value], p: &Param) -> Result<String> {
        let mut set = format!("{{{}}}", values.iter().map(|v| self.value(v)).collect::<Vec<_>>().join(", "));
        for w in &p.wheres {
            set = format!("{{x \\in {set} : {}}}", self.where_on(spec, w, "x")?);
        }
        Ok(set)
    }

    /// A specification's operators, actions, Init, Next and clauses: the
    /// body of its module. `own` is whether the model's selections apply.
    fn spec_body(&self, spec: &'d Spec, own: bool, out: &mut Vec<String>) -> Result<()> {
        // TLA+ has no state without a variable: then `v_`, always 0
        let none = spec.variables.is_empty();
        let mut vars: Vec<String> = spec.variables.iter().map(|v| var(&v.name)).collect();
        if none {
            vars.push(var(""));
        }
        out.push(format!("VARIABLES {}", vars.join(", ")));
        out.push(format!("vars == <<{}>>", vars.join(", ")));
        let cur: Vec<String> = spec.variables.iter().map(|v| format!("s_{} |-> {}", ident(&v.name), var(&v.name))).collect();
        out.push(if cur.is_empty() { "Cur == <<>>".into() } else { format!("Cur == [{}]", cur.join(", ")) });
        let mut defs = Vec::new();
        for op in &spec.operators {
            let mut cx = self.with_params(self.cx(Some(spec), Mode::Body("st0".into())), &op.params, "a_");
            let params: Vec<String> = std::iter::once("S".to_string()).chain(cx.params.iter().map(|p| p.1.clone())).collect();
            let text =
                self.routine(&format!("P_{}", ident(&op.name)), &op.name, &mut cx, &params, &op.body, |v| format!("S.s_{}", ident(v)))?;
            self.helper(text);
        }
        let (selected, unselected): (Vec<&Action>, Vec<&Action>) =
            spec.actions.iter().partition(|a| !own || self.model.actions.contains(&a.name));
        for a in unselected {
            // unselected actions may still be named by enabled(...)
            defs.push(self.action(spec, a)?);
        }
        let mut next = Vec::new();
        for a in &selected {
            for p in &a.params {
                let key = format!("{}.{}.{}", spec.name, a.name, p.name);
                defs.push(format!("D_{}_{} == {}", ident(&a.name), ident(&p.name), self.domain_set(Some(spec), &key, p)?));
            }
            defs.push(self.action(spec, a)?);
            let args: Vec<String> = a.params.iter().map(|p| format!("a_{}", ident(&p.name))).collect();
            let quant: String =
                a.params.iter().map(|p| format!("\\E a_{} \\in D_{}_{} : ", ident(&p.name), ident(&a.name), ident(&p.name))).collect();
            let still = if none { " /\\ UNCHANGED v_" } else { "" };
            defs.push(format!("Step_{} == {quant}{}{still}", ident(&a.name), call(&format!("A_{}", ident(&a.name)), &args)));
            next.push(format!("Step_{}", ident(&a.name)));
        }
        let cx = self.cx(Some(spec), Mode::Pred);
        let mut init = Vec::new();
        if none {
            init.push("v_ = 0".to_string());
        }
        // a boolean is enumerated first: TLC finds no initial state of `~v`
        // alone, which does not give `v` a value
        for v in spec.variables.iter().filter(|v| matches!(v.ty, Type::Bool { .. })) {
            init.push(format!("{} \\in BOOLEAN", var(&v.name)));
        }
        for p in &spec.init {
            let p = Pred { expr: enumerable(&p.expr), ..p.clone() };
            init.push(self.pred(&cx, &p)?);
        }
        defs.push(format!("Init == {}", conj(&init)));
        defs.push(format!(
            "Next == {}",
            if next.is_empty() { "FALSE".into() } else { next.iter().map(|n| format!("\\/ {n}")).collect::<Vec<_>>().join("\n        ") }
        ));
        let mut fair = Vec::new();
        for c in &spec.clauses {
            let body = self.pred(&cx, &c.pred)?;
            let name = ident(&c.name);
            let leads = self.leads.take();
            self.triggers.borrow_mut().extend(leads.into_iter().map(|p| (p, c.name.clone())));
            match c.kind {
                ClauseKind::Assume => defs.push(format!("ASSUME Asm_{name} == {body}")),
                // [A]_vars asks nothing of a step that changes nothing
                ClauseKind::ActionInvariant => defs.push(format!("ActInv_{name} == [][vars' = vars \\/ {body}]_vars")),
                ClauseKind::Fairness => {
                    defs.push(format!("Fair_{name} == {body}"));
                    fair.push(format!("Fair_{name}"));
                }
                // a state predicate even where it reads no variable: TLC
                // checks no constant-level invariant
                ClauseKind::Invariant => defs.push(format!("Inv_{name} == Strict(vars, {body})")),
                ClauseKind::Cover => defs.push(format!("Cover_{name} == Strict(vars, {body})")),
                ClauseKind::Property => defs.push(format!("Prop_{name} == {body}")),
            }
        }
        for c in &spec.constants {
            for (i, w) in c.wheres.iter().enumerate() {
                defs.push(format!("ASSUME AsmWhere_{}_{i} == {}", ident(&c.name), self.where_on(Some(spec), w, &var(&c.name))?));
            }
        }
        for v in &spec.variables {
            if !v.wheres.is_empty() {
                let parts = v.wheres.iter().map(|w| self.where_on(Some(spec), w, &var(&v.name))).collect::<Result<Vec<_>>>()?;
                defs.push(format!("Where_{} == Strict(vars, {})", ident(&v.name), conj(&parts)));
            }
        }
        defs.push(format!("Fair == {}", conj(&fair)));
        defs.push("Spec == Init /\\ [][Next]_vars /\\ Fair".into());
        out.extend(self.helpers.borrow_mut().drain(..));
        out.extend(defs);
        Ok(())
    }

    /// An action's operator (semantics.md §5): its guard, its transition and
    /// frame, and, with a predicate and a body, the body's conformance.
    fn action(&self, spec: &'d Spec, a: &'d Action) -> Result<String> {
        let pcx = self.with_params(self.cx(Some(spec), Mode::Pred), &a.params, "a_");
        let args: Vec<String> = pcx.params.iter().map(|p| p.1.clone()).collect();
        let head = call(&format!("A_{}", ident(&a.name)), &args);
        let mut parts = Vec::new();
        // a guard is of the state: TLC splits an action at a disjunction and
        // evaluates each side, where `||` would not evaluate the right of a
        // true left; under IF it is an expression, and short-circuits
        for r in &a.requires {
            parts.push(format!("(IF {} THEN TRUE ELSE FALSE)", self.pred(&pcx, r)?));
        }
        let unchanged = |frame: &[String]| -> Vec<String> {
            spec.variables.iter().filter(|v| !frame.contains(&v.name)).map(|v| var(&v.name)).collect()
        };
        let Some(body) = &a.body else {
            parts.push(self.pred(&pcx, a.pred.as_ref().ok_or_else(|| format!("{} has no transition", a.name))?)?);
            let u = unchanged(&a.frame);
            if !u.is_empty() {
                parts.push(format!("UNCHANGED <<{}>>", u.join(", ")));
            }
            return Ok(format!("{head} ==\n  {}", conj_lines(&parts)));
        };
        let mut bcx = self.with_params(self.cx(Some(spec), Mode::Body("st0".into())), &a.params, "a_");
        let mut locals = Vec::new();
        Self::locals(body, &mut locals);
        bcx.locals = locals;
        bcx.by_contract = Some((a.name.clone(), true));
        let start = self.start(&bcx, var);
        let b = self.block(&bcx, body, "st0")?;
        // the result of each call taken by its contract, chosen for the step
        let choices = self.choices.take();
        let run_args: Vec<String> = args.iter().cloned().chain(choices.iter().map(|(_, c, _)| c.clone())).collect();
        let run = call(&format!("Run_{}", ident(&a.name)), &run_args);
        self.helper(format!("{run} == LET st0 == {start} IN {b}"));
        let tag = |kind: &str, what: &str| format!("\"tanny|{kind}|{}|{what}\"", a.name);
        let mut step =
            vec![format!("Assert(r.o # \"assert\", \"tanny|assertion|{}|\" \\o ToString(r.line))", a.name), "r.o # \"raise\"".to_string()];
        let mut writes = Vec::new();
        Self::writes(body, &mut writes);
        let ghosts = ghost_definitions(spec, a, &writes);
        for v in &spec.variables {
            let in_frame = a.frame.contains(&v.name);
            let written = writes.contains(&v.name);
            if in_frame && written {
                step.push(format!("{}' = r.s_{}", var(&v.name), ident(&v.name)));
            } else if in_frame {
                match ghosts.iter().find(|(g, _)| g == &v.name) {
                    Some((_, e)) => step.push(format!("{}' = {}", var(&v.name), self.expr(&pcx, e)?)),
                    None => step.push(format!("{0}' = {0}", var(&v.name))),
                }
            } else {
                step.push(format!("{0}' = {0}", var(&v.name)));
                if written {
                    step.push(format!(
                        "Assert(r.s_{} = {}, {})",
                        ident(&v.name),
                        var(&v.name),
                        tag("conformance", &format!("frame {}", v.name))
                    ));
                }
            }
        }
        // a choice is searched only where the step's variables depend on it: with none, the dummy's
        if spec.variables.is_empty() {
            step.push("v_' = v_".into());
        }
        let mut with_result = pcx.clone();
        with_result.result = Some("r.ret".into());
        if let Some(p) = &a.pred {
            step.push(format!("Assert({}, {})", self.pred(&pcx, p)?, tag("conformance", "predicate")));
        }
        // each `ensures` and `where` by its index, for the verdict's place of it
        for (i, e) in a.ensures.iter().enumerate() {
            step.push(format!("Assert({}, {})", self.pred(&with_result, e)?, tag("conformance", &format!("ensures|{i}"))));
        }
        for (i, w) in a.return_wheres.iter().enumerate() {
            step.push(format!("Assert({}, {})", self.where_on(Some(spec), w, "r.ret")?, tag("conformance", &format!("result|{i}"))));
        }
        // one choice at least: a call whose domain allows nothing still fails
        let choose: String =
            choices.iter().map(|(_, c, set)| format!("\\E {c} \\in (IF {set} = {{}} THEN {{None}} ELSE {set}) : ")).collect();
        parts.push(format!("{choose}LET r == {run} IN\n     {}", conj_lines(&step).replace('\n', "\n   ")));
        Ok(format!("{head} ==\n  {}", conj_lines(&parts)))
    }

    /// A call to `f` in `action`'s body, taken by its contract (semantics.md
    /// §9), as tanny-translate takes a Python one: a choice among the values
    /// of its return type's domain that its postconditions hold of.
    fn by_contract(&self, f: &'d Function, c: &crate::ir::ContractCall, action: &str, at: &Expr, args: Vec<String>) -> Result<String> {
        let name = format!("CF_{}", ident(&f.qualname));
        self.contracted.borrow_mut().insert(action.to_string());
        let values = c
            .domains
            .iter()
            .find(|(k, _)| k == "return")
            .map(|(_, v)| v.clone())
            .ok_or_else(|| format!("{} has no domain of its result", f.qualname))?;
        let result = Param { name: "return".into(), ty: f.returns.clone(), wheres: f.return_wheres.clone() };
        let domain = self.values_set(None, &values, &result)?;
        if !self.functions.borrow().contains(&name) {
            self.functions.borrow_mut().push(name.clone());
            let cx = self.with_params(self.cx(None, Mode::Pred), &f.params, "a_");
            let params: Vec<String> = cx.params.iter().map(|p| p.1.clone()).collect();
            let mut pre = Vec::new();
            for p in &f.params {
                for w in &p.wheres {
                    pre.push(self.where_on(None, w, &format!("a_{}", ident(&p.name)))?);
                }
            }
            for r in &f.requires {
                pre.push(self.pred(&cx, r)?);
            }
            let mut with_result = cx.clone();
            with_result.result = Some("x".into());
            let post_parts = f.ensures.iter().map(|e| self.pred(&with_result, e)).collect::<Result<Vec<_>>>()?;
            let post = |v: &str| call(&format!("{name}_post"), &params.iter().cloned().chain([v.to_string()]).collect::<Vec<_>>());
            let fail = |kind: &str, what: &str| format!("\"tanny|{kind}|{}|{what}\"", f.name);
            let body = format!(
                "LET D == {domain} IN\n  IF Assert({}, {} \\o at)\n     /\\ Assert(\\E x \\in D : {}, {})\n  THEN IF {} THEN c ELSE CHOOSE x \\in D : {} ELSE c",
                conj(&pre),
                fail("precondition", "called from "),
                post("x"),
                fail("contract", "no value of the return type's domain satisfies its postconditions"),
                post("c"),
                post("x"),
            );
            let body = if params.is_empty() { body } else { format!("Strict(<<{}>>, {body})", params.join(", ")) };
            let all: Vec<String> = params.iter().cloned().chain(["c".into(), "at".into()]).collect();
            self.helper(format!("{} == {}\n{} == {body}", post("x"), conj(&post_parts), call(&name, &all)));
        }
        if f.opaque {
            self.trusted.borrow_mut().insert(f.qualname.clone());
        }
        // one choice a call, however often its expression is translated
        let address = at as *const Expr as usize;
        let known = self.choices.borrow().iter().find(|(a, _, _)| *a == address).map(|(_, c, _)| c.clone());
        let site = match known {
            Some(c) => c,
            None => {
                let c = self.fresh("c_");
                self.choices.borrow_mut().push((address, c.clone(), domain));
                c
            }
        };
        Ok(call(&name, &args.into_iter().chain([site, string(action)]).collect::<Vec<_>>()))
    }

    fn header(&self, name: &str, body: Vec<String>) -> String {
        let mut out = vec![format!("---- MODULE {name} ----"), "EXTENDS Integers, Sequences, FiniteSets, TLC, Ir".into()];
        let mvs: Vec<String> = self.model_values.borrow().iter().map(|(s, n)| model_value_name(s, n)).collect();
        if !mvs.is_empty() {
            out.push(format!("CONSTANTS {}", mvs.join(", ")));
        }
        out.extend(body);
        out.push("====".into());
        out.join("\n")
    }

    fn collect_model_values(&self) {
        for (_, v) in &self.model.constants {
            self.value(v);
        }
        for (_, vs) in &self.model.domains {
            vs.iter().for_each(|v| {
                self.value(v);
            });
        }
    }

    /// That the model names only what its specification has, and gives
    /// each parameter it quantifies over a domain: a front-end resolves them
    /// all (docs/ir.md §4), and a name not there would check nothing.
    fn selections(&self, spec: &Spec) -> Result<()> {
        let model = self.model;
        let has = |kinds: &[ClauseKind], n: &String| spec.clauses.iter().any(|c| &c.name == n && kinds.contains(&c.kind));
        let missing = model
            .actions
            .iter()
            .filter(|n| !spec.actions.iter().any(|a| &a.name == *n))
            .map(|n| format!("action {n}"))
            .chain(
                model
                    .invariants
                    .iter()
                    .filter(|n| !has(&[ClauseKind::Invariant, ClauseKind::ActionInvariant], n))
                    .map(|n| format!("invariant {n}")),
            )
            .chain(model.properties.iter().filter(|n| !has(&[ClauseKind::Property], n)).map(|n| format!("property {n}")));
        if let Some(what) = missing.into_iter().next() {
            return Err(format!("the model {} names {what}, which {} has not", model.name, spec.name));
        }
        for a in spec.actions.iter().filter(|a| model.actions.contains(&a.name)) {
            for p in &a.params {
                let key = format!("{}.{}.{}", spec.name, a.name, p.name);
                if !model.domains.iter().any(|(k, _)| k == &key) {
                    return Err(format!("the model {} gives no domain for {key}", model.name));
                }
            }
        }
        Ok(())
    }

    fn spec_model(&self, spec: &'d Spec) -> Result<Translation> {
        let model = self.model;
        self.selections(spec)?;
        self.collect_model_values();
        let mut bodies = Vec::new();
        let mut obligations = Vec::new();
        let mut refinement_defs = Vec::new();
        for (i, r) in spec.refinements.iter().enumerate() {
            let abs = self.doc.spec(&r.target).ok_or_else(|| format!("no specification {}", r.target))?;
            let mname = format!("Abs{}_{}", i + 1, ident(&abs.name));
            let mut text = Vec::new();
            if !abs.constants.is_empty() {
                text.push(format!("CONSTANTS {}", abs.constants.iter().map(|c| var(&c.name)).collect::<Vec<_>>().join(", ")));
            }
            self.spec_body(abs, false, &mut text)?;
            let cx = self.cx(Some(spec), Mode::Pred);
            let mut with = Vec::new();
            for f in abs.constants.iter().chain(&abs.variables) {
                match r.mapping.iter().find(|(k, _)| k == &f.name) {
                    Some((_, e)) => with.push(format!("{} <- {}", var(&f.name), self.expr(&cx, e)?)),
                    None if spec.constants.iter().any(|c| c.name == f.name) && abs.constants.iter().any(|c| c.name == f.name) => {}
                    None => return Err(format!("the refinement of {} does not say what {} is", abs.name, f.name)),
                }
            }
            if abs.variables.is_empty() {
                with.push(format!("{} <- 0", var("")));
            }
            let inst = format!("R{}", i + 1);
            refinement_defs.push(format!(
                "{inst} == INSTANCE {mname}{}",
                if with.is_empty() { String::new() } else { format!(" WITH {}", with.join(", ")) }
            ));
            let target = abs.name.clone();
            let part = |p: &str| Obligation::Refinement { target: target.clone(), part: p.to_string() };
            let mut parts = vec![
                (format!("{inst}_init"), format!("{inst}!Init"), part("init")),
                (format!("{inst}_step"), format!("[][{inst}!Next]_({inst}!vars)"), part("step")),
            ];
            for c in &abs.clauses {
                let n = ident(&c.name);
                let (name, def) = match c.kind {
                    ClauseKind::Fairness => (format!("{inst}_fair_{n}"), format!("{inst}!Fair_{n}")),
                    ClauseKind::Invariant => (format!("{inst}_inv_{n}"), format!("[]{inst}!Inv_{n}")),
                    ClauseKind::ActionInvariant => (format!("{inst}_act_{n}"), format!("{inst}!ActInv_{n}")),
                    ClauseKind::Property => (format!("{inst}_prop_{n}"), format!("{inst}!Prop_{n}")),
                    ClauseKind::Assume | ClauseKind::Cover => continue,
                };
                parts.push((name, def, part(&c.name)));
            }
            for (name, def, ob) in parts {
                refinement_defs.push(format!("{name} == {def}"));
                if !def.starts_with('[') {
                    obligations.push((def, ob.clone()));
                }
                obligations.push((name, ob));
            }
            bodies.push((mname, text));
        }
        let mut text = Vec::new();
        for c in &spec.constants {
            let value = match model.constants.iter().find(|(k, _)| k == &c.name) {
                Some((_, v)) => self.value(v),
                None => self.value(c.default.as_ref().ok_or_else(|| format!("the constant {} is not bound", c.name))?),
            };
            text.push(format!("{} == {value}", var(&c.name)));
        }
        self.spec_body(spec, true, &mut text)?;
        let mut cfg = vec!["SPECIFICATION Spec".to_string()];
        let mut invariants = Vec::new();
        let mut properties = Vec::new();
        for c in &spec.clauses {
            let n = ident(&c.name);
            match c.kind {
                ClauseKind::Invariant if model.invariants.contains(&c.name) => {
                    invariants.push(format!("Inv_{n}"));
                    obligations.push((format!("Inv_{n}"), Obligation::Invariant(c.name.clone())));
                }
                ClauseKind::ActionInvariant if model.invariants.contains(&c.name) => {
                    properties.push(format!("ActInv_{n}"));
                    obligations.push((format!("ActInv_{n}"), Obligation::ActionInvariant(c.name.clone())));
                }
                ClauseKind::Property if model.properties.contains(&c.name) => {
                    properties.push(format!("Prop_{n}"));
                    obligations.push((format!("Prop_{n}"), Obligation::Property(c.name.clone())));
                }
                ClauseKind::Assume => obligations.push((format!("Asm_{n}"), Obligation::Assume(c.name.clone()))),
                _ => {}
            }
        }
        for c in &spec.constants {
            for (i, _) in c.wheres.iter().enumerate() {
                obligations.push((format!("AsmWhere_{}_{i}", ident(&c.name)), Obligation::Assume(c.name.clone())));
            }
        }
        for v in &spec.variables {
            if !v.wheres.is_empty() {
                invariants.push(format!("Where_{}", ident(&v.name)));
                obligations.push((format!("Where_{}", ident(&v.name)), Obligation::Where(v.name.clone())));
            }
        }
        for (name, ob) in &obligations {
            if matches!(ob, Obligation::Refinement { .. }) && !name.contains('!') {
                properties.push(name.clone());
            }
        }
        let cx = self.cx(Some(spec), Mode::Pred);
        if let Some(p) = &model.state_constraint {
            text.push(format!("Constraint == Strict(vars, {})", self.pred(&cx, p)?));
            cfg.push("CONSTRAINT Constraint".into());
        }
        if let Some(p) = &model.action_constraint {
            text.push(format!("ActionConstraint == Strict(vars, {})", self.pred(&cx, p)?));
            cfg.push("ACTION_CONSTRAINT ActionConstraint".into());
        }
        if !model.symmetry.is_empty() {
            let mut sets = Vec::new();
            for name in &model.symmetry {
                if let Some((_, Value::Tagged(Tagged::Set(xs)))) = model.constants.iter().find(|(k, _)| k == name) {
                    sets.push(format!("Permutations({{{}}})", xs.iter().map(|x| self.value(x)).collect::<Vec<_>>().join(", ")));
                }
            }
            text.push(format!("Symmetry == {}", sets.join(" \\cup ")));
            cfg.push("SYMMETRY Symmetry".into());
        }
        text.extend(self.helpers.borrow_mut().drain(..));
        text.extend(refinement_defs);
        self.finish(&mut cfg, &invariants, &properties);
        let mut modules = vec![("Main".to_string(), self.header("Main", text))];
        for (name, body) in bodies {
            let header = self.header(&name, body);
            modules.push((name, header));
        }
        let mut domains = Vec::new();
        for a in spec.actions.iter().filter(|a| model.actions.contains(&a.name)) {
            for p in &a.params {
                let key = format!("{}.{}.{}", spec.name, a.name, p.name);
                if let Some((_, v)) = model.domains.iter().find(|(k, _)| k == &key) {
                    domains.push((format!("{}.{}", a.name, p.name), v.clone(), p.ty.clone()));
                }
            }
        }
        // a function's, for its calls taken by contract: `f.param`, `f.return`
        for c in &model.by_contract {
            let f = self.doc.function(&c.function).ok_or_else(|| format!("no function {}", c.function))?;
            for (k, v) in &c.domains {
                let ty = f.params.iter().find(|p| &p.name == k).map_or(&f.returns, |p| &p.ty);
                domains.push((format!("{}.{k}", f.name), v.clone(), ty.clone()));
            }
        }
        // a state the constraint excludes is not reached, though it is checked
        let kept = if model.state_constraint.is_some() { "Constraint /\\ " } else { "" };
        let covers = spec
            .clauses
            .iter()
            .filter(|c| c.kind == ClauseKind::Cover)
            .map(|c| (format!("{kept}Cover_{}", ident(&c.name)), c.name.clone()))
            .collect();
        let triggers = self
            .triggers
            .take()
            .into_iter()
            .filter(|(_, name)| model.properties.contains(name))
            .map(|(p, name)| (format!("{kept}Strict(vars, {p})"), name))
            .collect();
        Ok(Translation {
            modules,
            cfg: cfg.join("\n") + "\n",
            check_deadlock: model.check_deadlock,
            obligations,
            variables: spec.variables.iter().map(|v| (v.name.clone(), var(&v.name), v.ty.clone())).collect(),
            model_values: self.model_values_list(),
            actions: spec
                .actions
                .iter()
                .filter(|a| model.actions.contains(&a.name))
                .map(|a| (format!("A_{}", ident(&a.name)), a.name.clone()))
                .collect(),
            domains,
            covers,
            triggers,
            trusted: Vec::new(),
        })
    }

    fn model_values_list(&self) -> Vec<(String, Value)> {
        let mut out = vec![("None".to_string(), Value::None(()))];
        for (s, n) in self.model_values.borrow().iter() {
            out.push((model_value_name(s, n), Value::Tagged(Tagged::Model(s.clone(), n.clone()))));
        }
        out
    }

    fn finish(&self, cfg: &mut Vec<String>, invariants: &[String], properties: &[String]) {
        let mvs = self.model_values_list();
        cfg.push(format!("CONSTANTS\n  Undef = Undef\n{}", mvs.iter().map(|(n, _)| format!("  {n} = {n}")).collect::<Vec<_>>().join("\n")));
        if !invariants.is_empty() {
            cfg.push(format!("INVARIANT {}", invariants.join(" ")));
        }
        if !properties.is_empty() {
            cfg.push(format!("PROPERTY {}", properties.join(" ")));
        }
    }

    /// A contract (semantics.md §7): over every argument in the domains,
    /// where the guard holds, the body returns a result the `ensures` hold of.
    fn contract_model(&self, f: &'d Function) -> Result<Translation> {
        let model = self.model;
        self.collect_model_values();
        let mut text = Vec::new();
        let args: Vec<String> = f.params.iter().map(|p| format!("arg_{}", ident(&p.name))).collect();
        let mut vars = args.clone();
        vars.push("result".into());
        vars.push("stop".into());
        text.push(format!("VARIABLES {}", vars.join(", ")));
        text.push(format!("vars == <<{}>>", vars.join(", ")));
        let cx = self.with_params(self.cx(None, Mode::Pred), &f.params, "arg_");
        let mut guard = Vec::new();
        for r in &f.requires {
            guard.push(self.pred(&cx, r)?);
        }
        for p in &f.params {
            for w in &p.wheres {
                guard.push(self.where_on(None, w, &format!("arg_{}", ident(&p.name)))?);
            }
        }
        self.need_function(f)?;
        let mut defs = Vec::new();
        let mut init = Vec::new();
        for p in &f.params {
            let key = format!("{}.{}", f.name, p.name);
            let values = model.domains.iter().find(|(k, _)| k == &key).map(|(_, v)| v.clone()).unwrap_or_default();
            defs.push(format!("D_{} == {{{}}}", ident(&p.name), values.iter().map(|v| self.value(v)).collect::<Vec<_>>().join(", ")));
            init.push(format!("arg_{0} \\in D_{0}", ident(&p.name)));
        }
        defs.push(format!("Guard == {}", conj(&guard)));
        let record = call(&format!("R_F_{}", ident(&f.qualname)), &args);
        init.push(format!(
            "\\E r \\in {{IF Guard THEN {record} ELSE [o |-> \"go\", ret |-> None, line |-> 0]}} : result = r.ret /\\ stop = <<r.o, r.line>>"
        ));
        defs.push(format!("Init == {}", conj(&init)));
        defs.push("Next == UNCHANGED vars".into());
        defs.push("Spec == Init /\\ [][Next]_vars".into());
        let mut with_result = cx.clone();
        with_result.result = Some("result".into());
        let mut ens = vec!["stop[1] # \"raise\"".to_string()];
        for e in &f.ensures {
            ens.push(self.pred(&with_result, e)?);
        }
        for w in &f.return_wheres {
            ens.push(self.where_on(None, w, "result")?);
        }
        defs.push("Asserts == stop[1] # \"assert\"".into());
        defs.push(format!("Contract == Guard => {}", conj(&ens)));
        text.extend(self.helpers.borrow_mut().drain(..));
        text.extend(defs);
        let mut cfg = vec!["SPECIFICATION Spec".to_string()];
        self.finish(&mut cfg, &["Asserts".to_string(), "Contract".to_string()], &[]);
        let mut domains = Vec::new();
        for p in &f.params {
            if let Some((_, v)) = model.domains.iter().find(|(k, _)| k == &format!("{}.{}", f.name, p.name)) {
                domains.push((p.name.clone(), v.clone(), p.ty.clone()));
            }
        }
        Ok(Translation {
            modules: vec![("Main".into(), self.header("Main", text))],
            cfg: cfg.join("\n") + "\n",
            check_deadlock: false,
            obligations: vec![
                ("Asserts".into(), Obligation::Assertion(f.name.clone())),
                ("Contract".into(), Obligation::Contract(f.name.clone())),
            ],
            variables: f
                .params
                .iter()
                .map(|p| (p.name.clone(), format!("arg_{}", ident(&p.name)), p.ty.clone()))
                .chain([("result".to_string(), "result".to_string(), f.returns.clone())])
                .collect(),
            model_values: self.model_values_list(),
            actions: Vec::new(),
            domains,
            covers: Vec::new(),
            triggers: Vec::new(),
            trusted: Vec::new(),
        })
    }
}

/// The ghosts an action's body leaves to its predicate: each conjunct
/// `eq(prime var g, e)` of the predicate, for a ghost `g` the body does not write.
fn ghost_definitions<'a>(spec: &Spec, a: &'a Action, writes: &[String]) -> Vec<(String, &'a Expr)> {
    let Some(p) = &a.pred else { return Vec::new() };
    let mut conjuncts = vec![&p.expr];
    let mut out = Vec::new();
    while let Some(e) = conjuncts.pop() {
        match e {
            Expr::Op { op, args, .. } if op == "and" => conjuncts.extend(args.iter()),
            Expr::Op { op, args, .. } if op == "eq" && args.len() == 2 => {
                for (l, r) in [(&args[0], &args[1]), (&args[1], &args[0])] {
                    if let Expr::Var { name, primed: true } = l
                        && spec.variables.iter().any(|v| &v.name == name && v.ghost)
                        && !writes.contains(name)
                    {
                        out.push((name.clone(), r));
                        break;
                    }
                }
            }
            _ => {}
        }
    }
    out
}

/// An init predicate as TLC enumerates it: each conjunct that says a variable
/// is empty, as `len(xs) == 0`, says what it is, `xs == []`. TLC finds an
/// initial value in `v = e` or `v \in S` only.
fn enumerable(e: &Expr) -> Expr {
    let Expr::Op { op, args, range } = e else { return e.clone() };
    match (op.as_str(), &args[..]) {
        ("and", _) => Expr::Op { op: op.clone(), args: args.iter().map(enumerable).collect(), range: range.clone() },
        ("eq", [a, b]) => emptiness(a, b).or_else(|| emptiness(b, a)).unwrap_or_else(|| e.clone()),
        _ => e.clone(),
    }
}

/// `var == empty`, where `size` is the size of a variable and `zero` is 0.
fn emptiness(size: &Expr, zero: &Expr) -> Option<Expr> {
    if !matches!(zero, Expr::Lit { v: Value::Int(0) }) {
        return None;
    }
    let Expr::Op { op, args, .. } = size else { return None };
    let [v @ Expr::Var { primed: false, .. }] = &args[..] else { return None };
    let nothing = match op.as_str() {
        "seq.len" => Expr::Seq { items: vec![] },
        "set.card" => Expr::Set { items: vec![] },
        "map.len" => Expr::Map { entries: vec![] },
        _ => return None,
    };
    Some(Expr::Op { op: "eq".into(), args: vec![v.clone(), nothing], range: None })
}
