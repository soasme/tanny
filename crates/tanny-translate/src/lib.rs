//! Give a model its meaning in TLA⁺ (docs/checker.md §5): a root module,
//! the modules of the specifications it refines, and a configuration,
//! with what each of their names means in Python, for the verdict.

mod body;
mod expr;

use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;

use ruff_python_ast::{BoolOp, CmpOp, Expr};
use tanny_frontend::{Action, ClauseKind, Function, Loc, Model, Program, Role, Spec, Type, Unit, Value};

pub use body::locals;
use expr::{Cx, Mode};

/// The module every translation extends: Python's operators.
pub const PRELUDE: &str = include_str!("Py.tla");

#[derive(Debug, Clone)]
pub enum Error {
    /// The user's: a construct no checker can check, at a place.
    User { code: &'static str, loc: Loc, message: String },
}

pub type Result<T> = std::result::Result<T, Error>;

/// What a checked TLA⁺ name stands for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Obligation {
    Assume(String),
    Invariant(String),
    /// The `Where` of a variable's type.
    Where(String),
    ActionInvariant(String),
    Property(String),
    Refinement {
        target: String,
        part: String,
    },
    Contract(String),
    /// A contract's `assert`, which its body reached and which did not hold.
    Assertion(String),
}

#[derive(Debug, Clone)]
pub struct Translation {
    /// Each module: its name and text. The first is the root.
    pub modules: Vec<(String, String)>,
    pub cfg: String,
    pub check_deadlock: bool,
    /// The invariants and properties checked, by TLA⁺ name.
    pub obligations: Vec<(String, Obligation)>,
    /// The variables, as the trace shows them: Python name, TLA⁺ name, type.
    pub variables: Vec<(String, String, Type)>,
    /// Each model value's TLA⁺ name and Python value.
    pub model_values: Vec<(String, Value)>,
    /// Plain data-only `@dataclass` and `NamedTuple` definitions in scope for formatting.
    pub records: Vec<tanny_frontend::RecordDef>,
    /// Each action the model selects: its operator name and Python name.
    /// `Step_name` is its steps, quantified over its parameters' domains.
    pub actions: Vec<(String, String)>,
    /// The action parameters' domains, as the verdict shows them.
    pub domains: Vec<(String, Vec<Value>)>,
    /// Of a marked translation, each statement of an action body that
    /// `PrintT("tanny-run|k")` and `TLCSet(k, 1)` mark as run, the first
    /// time it is, at `k - 1`: the action and where the statement is.
    /// Registers 1 to `marks.len()` must start at 0.
    pub marks: Vec<(String, Loc)>,
    /// Each `Cover`: the TLA⁺ state predicate of a reached state that
    /// satisfies it, and its name.
    pub covers: Vec<(String, String)>,
    /// Each `leads_to(p, q)` of a property the model checks, outside a
    /// quantifier: the TLA⁺ state predicate of a state that satisfies `p`,
    /// and the property's name.
    pub triggers: Vec<(String, String)>,
    /// The opaque functions an action calls, by qualified name, sorted:
    /// their contracts are trusted.
    pub trusted: Vec<String>,
    /// The functions of other modules an action calls by their contracts,
    /// trusted, as tanny cannot read their bodies: each qualified name, and
    /// why.
    pub unread: Vec<(String, String)>,
    /// What an inductive check ranges the state over, or why it cannot.
    pub typed: Result<Typed>,
}

impl Translation {
    pub fn program_record(&self, name: &str) -> Option<&tanny_frontend::RecordDef> {
        self.records.iter().find(|r| r.name == name)
    }
}

/// Every state of the variables' types, within the model's domains by type.
#[derive(Debug, Clone)]
pub struct Typed {
    /// Each TLA⁺ variable, and the set of its type's values.
    pub variables: Vec<(String, String)>,
    /// The model's domains it takes, by type.
    pub domains: Vec<(String, Vec<Value>)>,
}

type Specialized = (String, Vec<Type>, String, Type);

pub(crate) struct T<'p> {
    pub program: &'p Program,
    pub model: &'p Model,
    counter: Cell<usize>,
    helpers: RefCell<Vec<String>>,
    functions: RefCell<Vec<String>>,
    function_errors: RefCell<Vec<Error>>,
    /// Cached call-site specializations of helpers with omitted hints:
    /// `(key, widened_arg_types, tla_name, return_type)`.
    specialized: RefCell<Vec<Specialized>>,
    /// The `p` of each `leads_to(p, q)` translated since the clause began.
    pub leads: RefCell<Vec<String>>,
    /// The `p` of each `leads_to` of the model's own clauses, with the clause's name.
    triggers: RefCell<Vec<(String, String)>>,
    /// Helpers currently being specialized, for recursion cycle detection.
    specializing: RefCell<Vec<String>>,
    pub model_values: RefCell<BTreeSet<(String, String)>>,
    /// The statements marked, in a marked translation.
    pub marks: Option<RefCell<Vec<(String, Loc)>>>,
    /// The results of the calls taken by contract in the action translated:
    /// each its name and the set it is chosen from.
    choices: RefCell<Vec<(String, String)>>,
    /// The opaque functions an action calls, by qualified name.
    trusted: RefCell<BTreeSet<String>>,
    /// The actions whose bodies call a function by its contract.
    pub(crate) contracted: RefCell<BTreeSet<String>>,
    /// The functions whose bodies tanny cannot read, by qualified name, and
    /// why: None where it can.
    unread: RefCell<Vec<(String, Option<String>)>>,
    /// Those whose bodies tanny cannot read, as the caller is told of them.
    noted: &'p RefCell<Vec<(String, String)>>,
}

/// A model value or Python value as TLA⁺.
pub fn tla_value(v: &Value) -> String {
    let all = |xs: &[Value]| xs.iter().map(tla_value).collect::<Vec<_>>().join(", ");
    match v {
        Value::Bool(b) => if *b { "TRUE" } else { "FALSE" }.into(),
        Value::Int(i) if *i < 0 => format!("({i})"), // x * (-2), -(-2)
        Value::Int(i) => i.to_string(),
        Value::Str(s) => format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\"")),
        Value::None => "None".into(),
        Value::Model { sort, name } | Value::Enum { sort, name } => model_value_name(sort, name),
        Value::Tuple(xs) | Value::List(xs) => format!("<<{}>>", all(xs)),
        Value::Set(xs) => format!("{{{}}}", all(xs)),
        Value::Dict(kvs) if kvs.is_empty() => "PyEmpty".into(),
        Value::Dict(kvs) => {
            format!("({})", kvs.iter().map(|(k, v)| format!("{} :> {}", tla_value(k), tla_value(v))).collect::<Vec<_>>().join(" @@ "))
        }
        Value::Record { is_tuple: true, fields, .. } => {
            format!("<<{}>>", fields.iter().map(|(_, v)| tla_value(v)).collect::<Vec<_>>().join(", "))
        }
        Value::Record { is_tuple: false, name, fields } => {
            let mut parts = vec![format!("t__ |-> \"{name}\"")];
            for (k, v) in fields {
                parts.push(format!("f_{k} |-> {}", tla_value(v)));
            }
            format!("[{}]", parts.join(", "))
        }
    }
}

pub(crate) fn model_value_name(sort: &str, name: &str) -> String {
    let clean: String = name.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
    format!("{sort}_{clean}")
}

/// How a predicate is read: a test of a state or of a step, Python's; one
/// that chooses the initial states or the next, where `or` is TLA⁺'s
/// disjunction that TLC enumerates; or a temporal formula. A step's may
/// prime (semantics.md §2).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Pred {
    Constant,
    State,
    Step,
    Init,
    Next,
    Temporal,
    Fairness,
}

/// A specification's variable or constant in TLA⁺. Prefixed, as a
/// parameter (`a_`) and a local (`l_`) are, so that no Python name is a
/// TLA⁺ word (`IF`), a standard operator (`Len`) or one of tanny's (`Init`).
pub(crate) fn var(name: &str) -> String {
    format!("v_{name}")
}

/// A TLA⁺ identifier for a function, from its qualified name: a module's
/// file may be named as no TLA⁺ identifier is (`my-spec.py`).
pub(crate) fn fn_name(f: &Function) -> String {
    format!("F_{}", f.qualname.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect::<String>())
}

pub(crate) fn model_values_in(v: &Value, out: &mut BTreeSet<(String, String)>) {
    match v {
        Value::Model { sort, name } | Value::Enum { sort, name } => {
            out.insert((sort.clone(), name.clone()));
        }
        Value::Tuple(xs) | Value::List(xs) | Value::Set(xs) => xs.iter().for_each(|x| model_values_in(x, out)),
        Value::Dict(kvs) => kvs.iter().for_each(|(k, v)| {
            model_values_in(k, out);
            model_values_in(v, out)
        }),
        Value::Record { fields, .. } => fields.iter().for_each(|(_, v)| model_values_in(v, out)),
        _ => {}
    }
}

/// Translate a model that has no errors.
pub fn translate(program: &Program, model: &Model) -> Result<Translation> {
    translate_with(program, model, false).0
}

/// The translation, and the functions of other modules whose calls it
/// takes by their contracts as tanny cannot read their bodies, each with
/// why: found as far as it got, should it fail.
pub fn translate_noting_unread(program: &Program, model: &Model) -> (Result<Translation>, Vec<(String, String)>) {
    translate_with(program, model, false)
}

/// The translation with each statement of the model's action bodies
/// marked: the checker prints it the first time it runs (`Translation::marks`).
pub fn translate_marked(program: &Program, model: &Model) -> Result<Translation> {
    translate_with(program, model, true).0
}

fn translate_with(program: &Program, model: &Model, marked: bool) -> (Result<Translation>, Vec<(String, String)>) {
    let unread = RefCell::new(Vec::new());
    let result = translate_into(program, model, marked, &unread);
    (result, unread.into_inner())
}

fn translate_into(program: &Program, model: &Model, marked: bool, noted: &RefCell<Vec<(String, String)>>) -> Result<Translation> {
    let t = T {
        program,
        model,
        counter: Cell::new(0),
        helpers: RefCell::new(Vec::new()),
        functions: RefCell::new(Vec::new()),
        function_errors: RefCell::new(Vec::new()),
        specialized: RefCell::new(Vec::new()),
        leads: RefCell::new(Vec::new()),
        triggers: RefCell::new(Vec::new()),
        specializing: RefCell::new(Vec::new()),
        model_values: RefCell::new(BTreeSet::new()),
        marks: marked.then(|| RefCell::new(Vec::new())),
        choices: RefCell::new(Vec::new()),
        trusted: RefCell::new(BTreeSet::new()),
        contracted: RefCell::new(BTreeSet::new()),
        unread: RefCell::new(Vec::new()),
        noted,
    };
    let mut mv = BTreeSet::new();
    for (_, v) in &model.constants {
        model_values_in(v, &mut mv);
    }
    for (_, vs) in &model.domains {
        for v in vs {
            model_values_in(v, &mut mv);
        }
    }
    for (_, _, v) in &program.globals {
        let Ok(v) = v else { continue };
        model_values_in(v, &mut mv);
    }
    *t.model_values.borrow_mut() = mv;
    let mut translation = match model.unit.as_ref().expect("a model without errors has a unit") {
        Unit::Spec(q) => t.spec_model(program.spec(q).expect("read"))?,
        Unit::Contract(q) => t.contract_model(program.function(q).expect("read"))?,
    };
    translation.marks = t.marks.as_ref().map(RefCell::take).unwrap_or_default();
    translation.trusted = t.trusted.take().into_iter().collect();
    translation.unread =
        t.unread.take().into_iter().filter_map(|(q, why)| translation.trusted.contains(&q).then_some((q.clone(), why?))).collect();
    // a function called that has no operator: its body's error is the model's
    match t.function_errors.into_inner().into_iter().next() {
        Some(e) => Err(e),
        None => Ok(translation),
    }
}

impl<'p> T<'p> {
    pub(crate) fn fresh(&self, prefix: &str) -> String {
        let n = self.counter.get() + 1;
        self.counter.set(n);
        format!("{prefix}{n}")
    }

    pub(crate) fn helper(&self, text: String) {
        self.helpers.borrow_mut().push(text);
    }

    /// The helpers, marks and specializations made so far, to go back to
    /// with `rollback`.
    pub(crate) fn checkpoint(&self) -> (usize, usize, usize) {
        let marks = self.marks.as_ref().map_or(0, |m| m.borrow().len());
        (self.helpers.borrow().len(), marks, self.specialized.borrow().len())
    }

    /// Drop the helpers and marks made since `checkpoint`: a translation
    /// thrown away leaves nothing behind.
    pub(crate) fn rollback(&self, (helpers, marks, specialized): (usize, usize, usize)) {
        self.helpers.borrow_mut().truncate(helpers);
        // a specialization is a helper: forgotten with it, it is made again
        self.specialized.borrow_mut().truncate(specialized);
        if let Some(m) = &self.marks {
            m.borrow_mut().truncate(marks);
        }
    }

    pub(crate) fn function_named(&self, cx: &Cx, name: &str) -> Option<&'p Function> {
        self.program.function_named(&cx.path, name)
    }

    /// Why tanny cannot read the function `f`'s body, its first error, or
    /// None if it can: found by translating it, which is undone if it fails.
    pub(crate) fn unreadable(&self, f: &Function) -> Option<String> {
        if let Some((_, why)) = self.unread.borrow().iter().find(|(q, _)| q == &f.qualname) {
            return why.clone();
        }
        let (helpers, functions, errors) =
            (self.helpers.borrow().len(), self.functions.borrow().len(), self.function_errors.borrow().len());
        let specialized = self.specialized.borrow().len();
        self.need_function(f);
        let why = self
            .function_errors
            .borrow()
            .get(errors)
            .map(|Error::User { loc, message, .. }| format!("{}:{}: {message}", loc.path.display(), loc.line));
        if why.is_some() {
            self.helpers.borrow_mut().truncate(helpers);
            self.specialized.borrow_mut().truncate(specialized);
            self.functions.borrow_mut().truncate(functions);
            self.function_errors.borrow_mut().truncate(errors);
        }
        self.unread.borrow_mut().push((f.qualname.clone(), why.clone()));
        if let Some(w) = &why {
            self.noted.borrow_mut().push((f.qualname.clone(), w.clone()));
        }
        why
    }

    /// Define a module-level function as an operator, once.
    pub(crate) fn specialize_function(&self, cx: &Cx, at: &Expr, f: &Function, arg_types: &[Type]) -> Result<(String, Type)> {
        let norm: Vec<Type> = arg_types.iter().map(widen_arg).collect();
        if let Some((_, _, tla, ret)) = self.specialized.borrow().iter().find(|(k, ts, _, _)| k == &f.qualname && ts == &norm) {
            return Ok((tla.clone(), ret.clone()));
        }
        if self.specializing.borrow().contains(&f.qualname) {
            return Err(self.unsupported(cx, at, format!("recursive helper {} needs a return type hint", f.name)));
        }
        self.specializing.borrow_mut().push(f.qualname.clone());
        let res = (|| -> Result<(String, Type)> {
            let mut spec_params = Vec::with_capacity(f.params.len());
            for (p, arg_ty) in f.params.iter().zip(&norm) {
                if crate::expr::any(&p.ty) {
                    if crate::expr::any(arg_ty) {
                        return Err(self.unsupported(cx, at, format!("cannot infer type of {}'s parameter {}", f.name, p.name)));
                    }
                    spec_params.push(tanny_frontend::Param { name: p.name.clone(), ty: arg_ty.clone(), written: p.written.clone() });
                } else {
                    spec_params.push(p.clone());
                }
            }
            let locals = body::locals(&f.body);
            let cx_fn = self.cx(None, &f.loc.path, Mode::Body("st0".into()));
            let mut cx_fn = self.bind_params(cx_fn, &spec_params, &locals);
            cx_fn.returns = f.returns.clone();
            let collector = f.inferred_return.then(|| std::rc::Rc::new(RefCell::new(Vec::new())));
            cx_fn.inferred = collector.clone();
            cx_fn.assigned = locals.clone();
            let start = self.start(&cx_fn, |_| String::new(), &locals, &spec_params);
            let b = self.lower_body(&mut cx_fn, &f.body)?;
            let ret_ty = match collector {
                Some(inf) => {
                    let collected = inf.borrow();
                    let inferred = collected.iter().cloned().reduce(crate::expr::join).unwrap_or(Type::None);
                    if crate::expr::any(&inferred) {
                        return Err(self.unsupported(cx, at, format!("cannot infer return type of {}", f.name)));
                    }
                    inferred
                }
                None => f.returns.clone(),
            };
            let tla_name = self.fresh(&format!("{}_", fn_name(f)));
            let params: Vec<String> = spec_params.iter().map(|p| format!("a_{}", p.name)).collect();
            self.helper(routine(&tla_name, &f.name, &params, &start, &b));
            self.specialized.borrow_mut().push((f.qualname.clone(), norm, tla_name.clone(), ret_ty.clone()));
            Ok((tla_name, ret_ty))
        })();
        self.specializing.borrow_mut().pop();
        res
    }

    pub(crate) fn specialize_operator(
        &self,
        cx: &Cx,
        at: &Expr,
        spec: &'p Spec,
        op: &'p tanny_frontend::Operator,
        arg_types: &[Type],
    ) -> Result<(String, Type)> {
        let key = format!("op:{}:{}", spec.qualname, op.name);
        let norm: Vec<Type> = arg_types.iter().map(widen_arg).collect();
        if let Some((_, _, tla, ret)) = self.specialized.borrow().iter().find(|(k, ts, _, _)| k == &key && ts == &norm) {
            return Ok((tla.clone(), ret.clone()));
        }
        if self.specializing.borrow().contains(&key) {
            return Err(self.unsupported(cx, at, format!("recursive helper {} needs a return type hint", op.name)));
        }
        self.specializing.borrow_mut().push(key.clone());
        let res = (|| -> Result<(String, Type)> {
            let mut spec_params = Vec::with_capacity(op.params.len());
            for (p, arg_ty) in op.params.iter().zip(&norm) {
                if crate::expr::any(&p.ty) {
                    if crate::expr::any(arg_ty) {
                        return Err(self.unsupported(cx, at, format!("cannot infer type of {}'s parameter {}", op.name, p.name)));
                    }
                    spec_params.push(tanny_frontend::Param { name: p.name.clone(), ty: arg_ty.clone(), written: p.written.clone() });
                } else {
                    spec_params.push(p.clone());
                }
            }
            let locals = body::locals(&op.body);
            let cx_op = self.cx(Some(spec), &op.loc.path, Mode::Body("st0".into()));
            let mut cx_op = self.bind_params(cx_op, &spec_params, &locals);
            cx_op.returns = op.returns.clone();
            let collector = op.inferred_return.then(|| std::rc::Rc::new(RefCell::new(Vec::new())));
            cx_op.inferred = collector.clone();
            cx_op.assigned = locals.clone();
            let start = self.start(&cx_op, |v| format!("S.s_{v}"), &locals, &spec_params);
            let b = self.lower_body(&mut cx_op, &op.body)?;
            let ret_ty = match collector {
                Some(inf) => {
                    let collected = inf.borrow();
                    let inferred = collected.iter().cloned().reduce(crate::expr::join).unwrap_or(Type::None);
                    if crate::expr::any(&inferred) {
                        return Err(self.unsupported(cx, at, format!("cannot infer return type of {}", op.name)));
                    }
                    inferred
                }
                None => op.returns.clone(),
            };
            let tla_name = self.fresh(&format!("P_{}_", op.name));
            let params: Vec<String> = std::iter::once("S".to_string()).chain(spec_params.iter().map(|p| format!("a_{}", p.name))).collect();
            self.helper(routine(&tla_name, &op.name, &params, &start, &b));
            self.specialized.borrow_mut().push((key.clone(), norm, tla_name.clone(), ret_ty.clone()));
            Ok((tla_name, ret_ty))
        })();
        self.specializing.borrow_mut().pop();
        res
    }

    pub(crate) fn need_function(&self, f: &Function) {
        let name = fn_name(f);
        if self.functions.borrow().contains(&name) {
            return;
        }
        self.functions.borrow_mut().push(name.clone());
        let locals = body::locals(&f.body);
        let cx = self.cx(None, &f.loc.path, Mode::Body("st0".into()));
        let mut cx = self.bind_params(cx, &f.params, &locals);
        cx.returns = f.returns.clone();
        cx.assigned = locals.clone();
        let start = self.start(&cx, |_| String::new(), &locals, &f.params);
        match self.lower_body(&mut cx, &f.body) {
            Ok(b) => {
                let params: Vec<String> = f.params.iter().map(|p| format!("a_{}", p.name)).collect();
                self.helper(routine(&name, &f.name, &params, &start, &b));
            }
            Err(e) => self.function_errors.borrow_mut().push(e),
        }
    }

    /// A call to `f` in `action`'s body, taken by its contract (semantics.md
    /// §9): a choice among the values of its return type's domain that its
    /// postconditions hold of, each a step of its own. An infeasible choice
    /// gives the step of a feasible one, which the search counts once.
    pub(crate) fn by_contract(&self, f: &Function, at: &Expr, action: &str, args: Vec<String>) -> Result<String> {
        let name = format!("C{}", fn_name(f));
        self.contracted.borrow_mut().insert(action.to_string());
        if !self.functions.borrow().contains(&name) {
            self.functions.borrow_mut().push(name.clone());
            let params: Vec<String> = f.params.iter().map(|p| format!("a_{}", p.name)).collect();
            let names: Vec<(String, String, Type)> =
                f.params.iter().map(|p| (p.name.clone(), format!("a_{}", p.name), p.ty.clone())).collect();
            let mut pre = Vec::new();
            for p in &f.params {
                for w in p.ty.wheres() {
                    pre.push(self.where_on(w, &format!("a_{}", p.name), &p.ty)?);
                }
            }
            for r in &f.requires {
                pre.push(self.pred(None, r, &names, Pred::State, false)?);
            }
            let mut with_result = names.clone();
            with_result.push(("result".into(), "x".into(), f.returns.clone()));
            let post_parts = f.ensures.iter().map(|e| self.pred(None, e, &with_result, Pred::State, false)).collect::<Result<Vec<_>>>()?;
            let domain = self.result_domain(f)?;
            // the postconditions of a result `v`
            let post = |v: &str| format!("{name}_post({})", params.iter().map(String::as_str).chain([v]).collect::<Vec<_>>().join(", "));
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
            self.helper(format!("{} == {}\n{name}({}) == {body}", post("x"), conj(&post_parts), all.join(", ")));
        }
        if f.opaque || self.unread.borrow().iter().any(|(q, why)| q == &f.qualname && why.is_some()) {
            self.trusted.borrow_mut().insert(f.qualname.clone());
        }
        // one choice a call, however often its expression is translated
        let site = format!("c_{}_", ruff_text_size::Ranged::range(at).start().to_usize());
        if !self.choices.borrow().iter().any(|(c, _)| c == &site) {
            let set = self.result_domain(f)?;
            self.choices.borrow_mut().push((site.clone(), set));
        }
        Ok(format!("{name}({})", args.into_iter().chain([site, format!("\"{action}\"")]).collect::<Vec<_>>().join(", ")))
    }

    /// The values a call taken by its contract may return: the model's
    /// domain of its return type, where the type's `Where` holds.
    fn result_domain(&self, f: &Function) -> Result<String> {
        let key = format!("{}.return", f.name);
        if !self.model.domains.iter().any(|(k, _)| k == &key) {
            // the model's actions call it with one: an action it does not select
            return Err(Error::User {
                code: "unsupported",
                loc: f.loc.clone(),
                message: format!("{key} has no domain, where an action the model does not select calls {}: give it one", f.name),
            });
        }
        self.domain_set(&key, &f.returns)
    }

    /// A call to an operator or function whose body is `body`: refused when
    /// the body may raise, as nothing at the call stands for the exception.
    pub(crate) fn callable(&self, cx: &Cx, at: &Expr, name: &str, body: &[ruff_python_ast::Stmt]) -> Result<()> {
        if body::raises(body) {
            return Err(Error::User {
                code: "unsupported",
                loc: self.program.locate(&cx.path, ruff_text_size::Ranged::range(at).start().to_usize()),
                message: format!("{name} may raise, and a call to it is not supported where it may"),
            });
        }
        Ok(())
    }

    fn cx(&self, spec: Option<&'p Spec>, path: &std::path::Path, mode: Mode) -> Cx<'p> {
        Cx {
            spec,
            state: None,
            mode,
            bound: Vec::new(),
            locals: Vec::new(),
            assigned: Vec::new(),
            fresh: Vec::new(),
            changes_here: Vec::new(),
            changes_ever: Vec::new(),
            primed: false,
            constant: false,
            fairness: false,
            temporal: false,
            step: false,
            chooses: false,
            returns: crate::expr::ANY,
            inferred: None,
            path: path.to_path_buf(),
            marked: None,
            by_contract: None,
            within: None,
        }
    }

    /// The parameters bound by name; one the body assigns is a local, which
    /// holds the argument until it is assigned (#5).
    fn bind_params(&self, mut cx: Cx<'p>, params: &[tanny_frontend::Param], locals: &[String]) -> Cx<'p> {
        for p in params {
            if locals.contains(&p.name) {
                cx.locals.push((p.name.clone(), p.ty.clone()));
            } else {
                cx = cx.bind(&p.name, format!("a_{}", p.name), p.ty.clone());
            }
        }
        cx
    }

    /// A predicate over the state `spec`'s, its first parameter, with the
    /// rest bound by name as `names` gives them.
    fn pred(
        &self,
        spec: Option<&'p Spec>,
        l: &tanny_frontend::Lambda,
        names: &[(String, String, Type)],
        kind: Pred,
        state_first: bool,
    ) -> Result<String> {
        let mut cx = self.cx(spec, &l.loc.path, Mode::Pred);
        cx.constant = kind == Pred::Constant;
        cx.fairness = kind == Pred::Fairness;
        cx.temporal = matches!(kind, Pred::Temporal | Pred::Fairness);
        cx.chooses = matches!(kind, Pred::Init | Pred::Next);
        // no formula of TLA⁺ holds a bare step, so a Property has no prime
        cx.step = matches!(kind, Pred::Step | Pred::Next | Pred::Fairness);
        let rest = if state_first {
            cx.state = l.params.first().cloned();
            &l.params[1.min(l.params.len())..]
        } else {
            &l.params[..]
        };
        for p in rest {
            if let Some((_, tla, ty)) = names.iter().find(|n| &n.0 == p) {
                cx = cx.bind(p, tla.clone(), ty.clone());
            }
        }
        let body = l.body.as_ref().map_err(|m| Error::User { code: "unsupported", loc: l.loc.clone(), message: m.clone() })?;
        // Python's truth of every clause, a property's too: a formula of
        // no temporal operator is a state predicate, of the first state
        self.truth(&cx, body)
    }

    /// A `Where` predicate applied to a TLA⁺ value.
    fn where_on(&self, l: &tanny_frontend::Lambda, tla: &str, ty: &Type) -> Result<String> {
        let names: Vec<(String, String, Type)> = l.params.iter().map(|p| (p.clone(), tla.to_string(), ty.bare().clone())).collect();
        self.pred(None, l, &names, Pred::State, false)
    }

    fn domain_set(&self, key: &str, ty: &Type) -> Result<String> {
        let values = self.model.domains.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone()).unwrap_or_default();
        let mut set = format!("{{{}}}", values.iter().map(tla_value).collect::<Vec<_>>().join(", "));
        for w in ty.wheres() {
            set = format!("{{x \\in {set} : {}}}", self.where_on(w, "x", ty)?);
        }
        Ok(set)
    }

    /// A specification's operators, actions, Init, Next and clauses: the
    /// body of its module. `own` is whether the model's selections apply.
    fn spec_body(&self, spec: &'p Spec, own: bool, out: &mut Vec<String>) -> Result<()> {
        // TLA+ has no state without a variable, Python one: then `v_`, always 0
        let none = spec.variables.is_empty();
        let mut vars: Vec<String> = spec.variables.iter().map(|v| var(&v.name)).collect();
        if none {
            vars.push(var(""));
        }
        out.push(format!("VARIABLES {}", vars.join(", ")));
        out.push(format!("vars == <<{}>>", vars.join(", ")));
        // a record needs a field: with none, the empty function
        let cur: Vec<String> = spec.variables.iter().map(|v| format!("s_{} |-> {}", v.name, var(&v.name))).collect();
        out.push(if cur.is_empty() { "Cur == <<>>".into() } else { format!("Cur == [{}]", cur.join(", ")) });
        let mut defs = Vec::new();
        for op in &spec.operators {
            if op.inferred_return || op.params.iter().any(|p| crate::expr::any(&p.ty)) {
                continue;
            }
            let locals = body::locals(&op.body);
            let mut cx = self.bind_params(self.cx(Some(spec), &op.loc.path, Mode::Body("st0".into())), &op.params, &locals);
            cx.returns = op.returns.clone();
            cx.assigned = locals.clone();
            let start = self.start(&cx, |v| format!("S.s_{v}"), &locals, &op.params);
            let b = self.lower_body(&mut cx, &op.body)?;
            let params: Vec<String> = std::iter::once("S".to_string()).chain(op.params.iter().map(|p| format!("a_{}", p.name))).collect();
            // a helper, so before the action bodies that call it (#3)
            self.helper(routine(&format!("P_{}", op.name), &op.name, &params, &start, &b));
        }
        let (selected, unselected): (Vec<&Action>, Vec<&Action>) =
            spec.actions.iter().partition(|a| !own || self.model.actions.contains(&a.name));
        for a in unselected {
            // unselected actions may still be referenced by enabled(...)
            defs.push(self.action(spec, a)?);
        }
        let mut next = Vec::new();
        for a in &selected {
            for p in &a.params {
                let key = format!("{}.{}.{}", spec.name, a.name, p.name);
                defs.push(format!("D_{}_{} == {}", a.name, p.name, self.domain_set(&key, &p.ty)?));
            }
            defs.push(self.action(spec, a)?);
            let call = if a.params.is_empty() {
                format!("A_{}", a.name)
            } else {
                format!("A_{}({})", a.name, a.params.iter().map(|p| format!("a_{}", p.name)).collect::<Vec<_>>().join(", "))
            };
            let quant: String = a.params.iter().map(|p| format!("\\E a_{} \\in D_{}_{} : ", p.name, a.name, p.name)).collect();
            // each action's steps, alone: what names the action a runtime failure is in
            let still = if none { " /\\ UNCHANGED v_" } else { "" };
            defs.push(format!("Step_{} == {quant}{call}{still}", a.name));
            next.push(format!("Step_{}", a.name));
        }
        // Init: the Init clauses, and each default where none mentions the variable
        let mut init = Vec::new();
        if none {
            init.push("v_ = 0".to_string());
        }
        for v in &spec.variables {
            let mentioned = spec.clauses.iter().any(|c| {
                c.kind == ClauseKind::Init
                    && c.pred.body.as_ref().is_ok_and(|b| mentions(b, c.pred.params.first().map_or("", |s| s), &v.name))
            });
            if !mentioned && let Some(d) = &v.default {
                let cx = self.cx(Some(spec), &v.loc.path, Mode::Pred);
                init.push(format!("{} = {}", var(&v.name), self.default(&cx, d, &v.ty)?));
            } else if matches!(v.ty.bare(), Type::Bool) {
                // a boolean is enumerated first: TLC finds no initial state
                // of `~v` alone, which does not give `v` a value
                init.push(format!("{} \\in BOOLEAN", var(&v.name)));
            }
        }
        for c in spec.clauses.iter().filter(|c| c.kind == ClauseKind::Init) {
            init.push(self.pred(Some(spec), &c.pred, &[], Pred::Init, true)?);
        }
        defs.push(format!("Init == {}", conj(&init)));
        defs.push(format!(
            "Next == {}",
            if next.is_empty() { "FALSE".into() } else { next.iter().map(|n| format!("\\/ {n}")).collect::<Vec<_>>().join("\n        ") }
        ));
        let mut fair = Vec::new();
        for c in &spec.clauses {
            let (prefix, kind) = match c.kind {
                ClauseKind::Assume => ("Asm", Pred::Constant),
                ClauseKind::Invariant => ("Inv", Pred::State),
                ClauseKind::ActionInvariant => ("ActInv", Pred::Step),
                ClauseKind::Property => ("Prop", Pred::Temporal),
                ClauseKind::Fairness => ("Fair", Pred::Fairness),
                ClauseKind::Cover => ("Cover", Pred::State),
                ClauseKind::Init => continue,
            };
            let body = self.pred(Some(spec), &c.pred, &[], kind, true)?;
            let leads = self.leads.take();
            if own {
                self.triggers.borrow_mut().extend(leads.into_iter().map(|p| (p, c.name.clone())));
            }
            match c.kind {
                ClauseKind::Assume => defs.push(format!("ASSUME Asm_{} == {body}", c.name)),
                // [A]_vars asks nothing of a step that changes nothing: A is
                // not evaluated there, so it cannot fail there
                ClauseKind::ActionInvariant => defs.push(format!("ActInv_{} == [][vars' = vars \\/ {body}]_vars", c.name)),
                ClauseKind::Fairness => {
                    defs.push(format!("Fair_{} == {body}", c.name));
                    fair.push(format!("Fair_{}", c.name));
                }
                // a state predicate even where Python's reads no variable: TLC
                // checks no constant-level invariant
                ClauseKind::Invariant | ClauseKind::Cover => defs.push(format!("{prefix}_{} == Strict(vars, {body})", c.name)),
                _ => defs.push(format!("{prefix}_{} == {body}", c.name)),
            }
        }
        for c in &spec.constants {
            for (i, w) in c.ty.wheres().iter().enumerate() {
                defs.push(format!("ASSUME AsmWhere_{}_{i} == {}", c.name, self.where_on(w, &var(&c.name), &c.ty)?));
            }
        }
        for v in &spec.variables {
            let ws = v.ty.wheres();
            if !ws.is_empty() {
                let parts = ws.iter().map(|w| self.where_on(w, &var(&v.name), &v.ty)).collect::<Result<Vec<_>>>()?;
                defs.push(format!("Where_{} == {}", v.name, conj(&parts)));
            }
        }
        defs.push(format!("Fair == {}", conj(&fair)));
        defs.push("Spec == Init /\\ [][Next]_vars /\\ Fair".into());
        // helpers first: what the definitions call
        out.extend(self.helpers.borrow_mut().drain(..));
        out.extend(defs);
        Ok(())
    }

    /// An action's operator (semantics.md §5): its guard, its transition and
    /// frame, and, with both a predicate and a body, the body's conformance
    /// to the predicate.
    fn action(&self, spec: &'p Spec, a: &'p Action) -> Result<String> {
        let names: Vec<(String, String, Type)> = a.params.iter().map(|p| (p.name.clone(), format!("a_{}", p.name), p.ty.clone())).collect();
        let head = if a.params.is_empty() {
            format!("A_{}", a.name)
        } else {
            format!("A_{}({})", a.name, a.params.iter().map(|p| format!("a_{}", p.name)).collect::<Vec<_>>().join(", "))
        };
        let mut parts = Vec::new();
        for r in &a.requires {
            parts.push(self.pred(Some(spec), r, &names, Pred::State, true)?);
        }
        let unchanged = |frame: &[String]| -> Vec<String> {
            spec.variables.iter().filter(|v| !frame.contains(&v.name)).map(|v| var(&v.name)).collect()
        };
        let Some(body) = &a.body else {
            parts.push(self.pred(Some(spec), a.pred.as_ref().expect("a transition"), &names, Pred::Next, true)?);
            let u = unchanged(&a.frame);
            if !u.is_empty() {
                parts.push(format!("UNCHANGED <<{}>>", u.join(", ")));
            }
            return Ok(format!("{head} ==\n  {}", conj_lines(&parts)));
        };
        // the body, run
        let locals = body::locals(body);
        let mut cx = self.bind_params(self.cx(Some(spec), &a.loc.path, Mode::Body("st0".into())), &a.params, &locals);
        cx.returns = a.returns.clone();
        cx.assigned = locals.clone();
        cx.marked = (self.model.unit == Some(Unit::Spec(spec.qualname.clone()))).then(|| a.name.clone());
        cx.by_contract = Some((a.name.clone(), true));
        let start = self.start(&cx, var, &locals, &a.params);
        let b = self.lower_body(&mut cx, body)?;
        // the result of each call taken by its contract, chosen for the step
        let choices = self.choices.take();
        let run = format!("Run_{}", a.name);
        let params: Vec<String> = a.params.iter().map(|p| format!("a_{}", p.name)).chain(choices.iter().map(|(c, _)| c.clone())).collect();
        let call = if params.is_empty() { run.clone() } else { format!("{run}({})", params.join(", ")) };
        self.helper(format!("{call} == LET st0 == {start} IN {b}"));
        let tag = |kind: &str, what: &str| format!("\"tanny|{kind}|{}|{what}\"", a.name);
        let mut step =
            vec![format!("Assert(r.o # \"assert\", \"tanny|assertion|{}|\" \\o ToString(r.line))", a.name), "r.o # \"raise\"".to_string()];
        let ghosts = ghost_definitions(spec, a);
        for v in &spec.variables {
            let in_frame = a.frame.contains(&v.name);
            let written = a.writes.contains(&v.name);
            if in_frame && written {
                step.push(format!("{}' = r.s_{}", var(&v.name), v.name));
            } else if in_frame {
                match ghosts.iter().find(|(g, _)| g == &v.name) {
                    Some((_, e)) => {
                        let lam = a.pred.as_ref().expect("a ghost's predicate");
                        let mut pcx = self.cx(Some(spec), &lam.loc.path, Mode::Pred);
                        pcx.state = lam.params.first().cloned();
                        for (n, t, ty) in &names {
                            pcx = pcx.bind(n, t.clone(), ty.clone());
                        }
                        step.push(format!("{}' = {}", var(&v.name), self.expr(&pcx, e)?.0));
                    }
                    None => step.push(format!("{0}' = {0}", var(&v.name))),
                }
            } else {
                step.push(format!("{0}' = {0}", var(&v.name)));
                if written {
                    step.push(format!("Assert(r.s_{} = {}, {})", v.name, var(&v.name), tag("conformance", &format!("frame {}", v.name))));
                }
            }
        }
        // a choice is searched only where the step's variables depend on it: with none, the dummy's
        if spec.variables.is_empty() {
            step.push("v_' = v_".into());
        }
        let mut with_result = names.clone();
        with_result.push(("result".into(), "r.ret".into(), a.returns.clone()));
        if let Some(p) = &a.pred {
            step.push(format!("Assert({}, {})", self.pred(Some(spec), p, &names, Pred::Step, true)?, tag("conformance", "predicate")));
        }
        // each `Ensures` and `Where` by its index, for the verdict's place of it
        for (i, e) in a.ensures.iter().enumerate() {
            let ensures = self.pred(Some(spec), e, &with_result, Pred::Step, true)?;
            step.push(format!("Assert({ensures}, {})", tag("conformance", &format!("ensures|{i}"))));
        }
        for (i, w) in a.returns.wheres().into_iter().enumerate() {
            step.push(format!("Assert({}, {})", self.where_on(w, "r.ret", &a.returns)?, tag("conformance", &format!("result|{i}"))));
        }
        // one choice at least: a call whose domain allows nothing still fails (tests/tla/ByContract.tla)
        let choose: String = choices.iter().map(|(c, set)| format!("\\E {c} \\in (IF {set} = {{}} THEN {{None}} ELSE {set}) : ")).collect();
        parts.push(format!("{choose}LET r == {call} IN\n     {}", conj_lines(&step).replace('\n', "\n   ")));
        Ok(format!("{head} ==\n  {}", conj_lines(&parts)))
    }

    fn header(&self, name: &str) -> Vec<String> {
        vec![format!("---- MODULE {name} ----"), "EXTENDS Integers, Sequences, FiniteSets, TLC, Py".into()]
    }

    /// A module's text, once every module is translated: it declares each
    /// model value, as the configuration does, those an action's body names
    /// too, which are found only as it is translated, after the header.
    fn module_text(&self, mut text: Vec<String>) -> String {
        let mvs: Vec<String> = self.model_values.borrow().iter().map(|(s, n)| model_value_name(s, n)).collect();
        if !mvs.is_empty() {
            text.insert(2, format!("CONSTANTS {}", mvs.join(", ")));
        }
        text.join("\n")
    }

    fn spec_model(&self, spec: &'p Spec) -> Result<Translation> {
        let model = self.model;
        // the specifications it refines, each its own module
        let mut modules = Vec::new();
        let mut obligations = Vec::new();
        let mut refinement_defs = Vec::new();
        for (i, r) in spec.refinements.iter().enumerate() {
            let abs = self.program.spec(&r.target).expect("read");
            let mname = format!("Abs{}_{}", i + 1, abs.name);
            let mut text = self.header(&mname);
            if !abs.constants.is_empty() {
                text.push(format!("CONSTANTS {}", abs.constants.iter().map(|c| var(&c.name)).collect::<Vec<_>>().join(", ")));
            }
            self.spec_body(abs, false, &mut text)?;
            text.push("====".into());
            // the mapping
            let mut with = Vec::new();
            let cx = {
                let mut c = self.cx(Some(spec), &r.loc.path, Mode::Pred);
                c.state = Some("self".into());
                c
            };
            for f in abs.constants.iter().chain(&abs.variables) {
                match r.mapping.iter().find(|(k, _)| k == &f.name) {
                    Some((_, e)) => with.push(format!("{} <- {}", var(&f.name), self.expr(&cx, e)?.0)),
                    None if f.role == Role::Constant && spec.constants.iter().any(|c| c.name == f.name) => {}
                    None => {
                        return Err(Error::User {
                            code: "missing-mapping",
                            loc: r.loc.clone(),
                            message: format!("the refinement of {} does not say what {} is", abs.name, f.name),
                        });
                    }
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
                let (name, def) = match c.kind {
                    ClauseKind::Fairness => (format!("{inst}_fair_{}", c.name), format!("{inst}!Fair_{}", c.name)),
                    ClauseKind::Invariant => (format!("{inst}_inv_{}", c.name), format!("[]{inst}!Inv_{}", c.name)),
                    ClauseKind::ActionInvariant => (format!("{inst}_act_{}", c.name), format!("{inst}!ActInv_{}", c.name)),
                    ClauseKind::Property => (format!("{inst}_prop_{}", c.name), format!("{inst}!Prop_{}", c.name)),
                    _ => continue,
                };
                parts.push((name, def, part(&c.name)));
            }
            for (name, def, ob) in parts {
                refinement_defs.push(format!("{name} == {def}"));
                // a formula that only names another, Manyan reports by that one
                if !def.starts_with('[') {
                    obligations.push((def, ob.clone()));
                }
                obligations.push((name, ob));
            }
            modules.push((mname, text));
        }
        // the root
        let mut text = self.header("Main");
        for c in &spec.constants {
            let value = match model.constants.iter().find(|(k, _)| k == &c.name) {
                Some((_, v)) => tla_value(v),
                None => {
                    let cx = self.cx(Some(spec), &c.loc.path, Mode::Pred);
                    self.default(&cx, c.default.as_ref().expect("bound"), &c.ty)?
                }
            };
            text.push(format!("{} == {value}", var(&c.name)));
        }
        self.spec_body(spec, true, &mut text)?;
        text.extend(self.functions_text());
        let mut cfg = vec!["SPECIFICATION Spec".to_string()];
        let mut invariants = Vec::new();
        let mut properties = Vec::new();
        for c in &spec.clauses {
            match c.kind {
                ClauseKind::Invariant if model.invariants.contains(&c.name) => {
                    invariants.push(format!("Inv_{}", c.name));
                    obligations.push((format!("Inv_{}", c.name), Obligation::Invariant(c.name.clone())));
                }
                ClauseKind::ActionInvariant if model.invariants.contains(&c.name) => {
                    properties.push(format!("ActInv_{}", c.name));
                    obligations.push((format!("ActInv_{}", c.name), Obligation::ActionInvariant(c.name.clone())));
                }
                ClauseKind::Property if model.properties.contains(&c.name) => {
                    properties.push(format!("Prop_{}", c.name));
                    obligations.push((format!("Prop_{}", c.name), Obligation::Property(c.name.clone())));
                }
                ClauseKind::Assume => obligations.push((format!("Asm_{}", c.name), Obligation::Assume(c.name.clone()))),
                _ => {}
            }
        }
        for c in &spec.constants {
            for (i, _) in c.ty.wheres().iter().enumerate() {
                obligations.push((format!("AsmWhere_{}_{i}", c.name), Obligation::Assume(c.name.clone())));
            }
        }
        for v in &spec.variables {
            if !v.ty.wheres().is_empty() {
                invariants.push(format!("Where_{}", v.name));
                obligations.push((format!("Where_{}", v.name), Obligation::Where(v.name.clone())));
            }
        }
        for (name, ob) in &obligations {
            if matches!(ob, Obligation::Refinement { .. }) && !name.contains('!') {
                properties.push(name.clone());
            }
        }
        if let Some(l) = &model.state_constraint {
            text.push(format!("Constraint == Strict(vars, {})", self.pred(Some(spec), l, &[], Pred::State, true)?));
            cfg.push("CONSTRAINT Constraint".into());
        }
        if let Some(l) = &model.action_constraint {
            text.push(format!("ActionConstraint == Strict(vars, {})", self.pred(Some(spec), l, &[], Pred::Step, true)?));
            cfg.push("ACTION_CONSTRAINT ActionConstraint".into());
        }
        if !model.symmetry.is_empty() {
            let mut sets = Vec::new();
            for name in &model.symmetry {
                if let Some((_, Value::Set(xs))) = model.constants.iter().find(|(k, _)| k == name) {
                    sets.push(format!("Permutations({{{}}})", xs.iter().map(tla_value).collect::<Vec<_>>().join(", ")));
                }
            }
            text.push(format!("Symmetry == {}", sets.join(" \\cup ")));
            cfg.push("SYMMETRY Symmetry".into());
        }
        text.extend(refinement_defs);
        text.push("====".into());
        // before the model values are declared: it may name more
        let typed = self.typed(spec);
        self.finish(&mut cfg, &invariants, &properties);
        let mut all = vec![("Main".to_string(), self.module_text(text))];
        // a state the constraint excludes is not reached, though it is checked
        let kept = if model.state_constraint.is_some() { "Constraint /\\ " } else { "" };
        let covers = spec
            .clauses
            .iter()
            .filter(|c| c.kind == ClauseKind::Cover)
            .map(|c| (format!("{kept}Cover_{}", c.name), c.name.clone()))
            .collect();
        let triggers = self
            .triggers
            .take()
            .into_iter()
            .filter(|(_, name)| model.properties.contains(name))
            .map(|(p, name)| (format!("{kept}Strict(vars, {p})"), name))
            .collect();
        all.extend(modules.into_iter().map(|(name, text)| (name, self.module_text(text))));
        let mut domains = Vec::new();
        for a in spec.actions.iter().filter(|a| model.actions.contains(&a.name)) {
            for p in &a.params {
                let key = format!("{}.{}.{}", spec.name, a.name, p.name);
                if let Some((_, v)) = model.domains.iter().find(|(k, _)| k == &key) {
                    domains.push((format!("{}.{}", a.name, p.name), v.clone()));
                }
            }
        }
        // a function's, for its calls taken by contract: `f.param`, `f.return`
        domains.extend(model.domains.iter().filter(|(k, _)| k.matches('.').count() == 1).cloned());
        Ok(Translation {
            modules: all,
            cfg: cfg.join("\n") + "\n",
            check_deadlock: model.check_deadlock,
            obligations,
            variables: spec.variables.iter().map(|v| (v.name.clone(), var(&v.name), v.ty.clone())).collect(),
            model_values: self.model_values_list(),
            records: self.program.records.iter().filter(|(p, _)| p == &self.model.loc.path).map(|(_, r)| r.clone()).collect(),
            actions: spec
                .actions
                .iter()
                .filter(|a| model.actions.contains(&a.name))
                .map(|a| (format!("A_{}", a.name), a.name.clone()))
                .collect(),
            domains,
            marks: Vec::new(),
            covers,
            triggers,
            trusted: Vec::new(),
            unread: Vec::new(),
            typed,
        })
    }

    /// Each variable in its type's values: the model's domain by type for
    /// an `int`, a `str`, a model value or a type variable, as a parameter
    /// takes one (checker.md §6), and every set or dict of those.
    fn typed(&self, spec: &Spec) -> Result<Typed> {
        let mut domains = Vec::new();
        let mut variables = Vec::new();
        for v in &spec.variables {
            let set = self.type_set(&v.ty, &mut domains).map_err(|(code, why)| Error::User {
                code,
                loc: v.loc.clone(),
                message: format!("an inductive check ranges {} over its type, and {why}", v.name),
            })?;
            variables.push((var(&v.name), set));
        }
        if spec.variables.is_empty() {
            variables.push((var(""), "{0}".into()));
        }
        Ok(Typed { variables, domains })
    }

    fn type_set(&self, ty: &Type, used: &mut Vec<(String, Vec<Value>)>) -> std::result::Result<String, (&'static str, String)> {
        let missing = |key: &str| ("missing-domain", format!("the model gives no domain for {key}"));
        Ok(match ty {
            Type::Alias { name, base, .. } => match (!name.is_empty()).then(|| self.typed_domain(name, used)).flatten() {
                Some(set) => set,
                None => {
                    self.type_set(base, used).map_err(|e| if name.is_empty() || e.0 != "missing-domain" { e } else { missing(name) })?
                }
            },
            Type::Int => self.typed_domain("int", used).ok_or_else(|| missing("int"))?,
            Type::Str => self.typed_domain("str", used).ok_or_else(|| missing("str"))?,
            Type::Bool => self.typed_domain("bool", used).unwrap_or_else(|| "BOOLEAN".into()),
            Type::None => "{None}".into(),
            Type::Literal(vs) => format!("{{{}}}", vs.iter().map(tla_value).collect::<Vec<_>>().join(", ")),
            Type::Model(n) | Type::Enum(n) | Type::Var(n) => self.typed_domain(n, used).ok_or_else(|| missing(n))?,
            Type::Union(ts) => {
                let sets = ts.iter().map(|t| self.type_set(t, used)).collect::<std::result::Result<Vec<_>, _>>()?;
                if sets.is_empty() { "{}".into() } else { format!("({})", sets.join(" \\cup ")) }
            }
            Type::Set { elem, .. } => format!("SUBSET {}", self.type_set(elem, used)?),
            // a dict is a function of its keys: one for each set of keys
            Type::Dict(k, v) => {
                let ks = self.fresh("ks");
                format!("UNION {{[{ks} -> {}] : {ks} \\in SUBSET {}}}", self.type_set(v, used)?, self.type_set(k, used)?)
            }
            Type::Seq { .. } | Type::Values(_) => return Err(("unsupported", "a sequence's length has no bound".into())),
            Type::Record(name) => {
                let kind = if self.program.records.iter().any(|(_, r)| &r.name == name && r.is_tuple) { "NamedTuple" } else { "dataclass" };
                return Err(("unsupported", format!("a {kind} has no finite domain here")));
            }
        })
    }

    /// The model's domain of the type named `key`, as a TLA⁺ set, noted as `used`.
    fn typed_domain(&self, key: &str, used: &mut Vec<(String, Vec<Value>)>) -> Option<String> {
        let (_, values) = self.model.types.iter().find(|(k, _)| k == key)?;
        if !used.iter().any(|(k, _)| k == key) {
            used.push((key.to_string(), values.clone()));
        }
        values.iter().for_each(|v| model_values_in(v, &mut self.model_values.borrow_mut()));
        Some(format!("{{{}}}", values.iter().map(tla_value).collect::<Vec<_>>().join(", ")))
    }

    fn model_values_list(&self) -> Vec<(String, Value)> {
        let mut out = vec![("None".to_string(), Value::None)];
        for (s, n) in self.model_values.borrow().iter() {
            let value = if self.program.enums.iter().any(|(_, cls, _)| cls == s) {
                Value::Enum { sort: s.clone(), name: n.clone() }
            } else {
                Value::Model { sort: s.clone(), name: n.clone() }
            };
            out.push((model_value_name(s, n), value));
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

    fn functions_text(&self) -> Vec<String> {
        self.helpers.borrow_mut().drain(..).collect()
    }

    /// A contract (semantics.md §7): over every argument in the domains,
    /// where the guard holds, the body returns a result the `Ensures` hold of.
    fn contract_model(&self, f: &'p Function) -> Result<Translation> {
        let model = self.model;
        let mut text = self.header("Main");
        let args: Vec<String> = f.params.iter().map(|p| format!("arg_{}", p.name)).collect();
        let mut vars = args.clone();
        vars.push("result".into());
        // how the body ended, its `o` and `line`, so that the contract's
        // invariant reads a variable and not the body again
        vars.push("stop".into());
        text.push(format!("VARIABLES {}", vars.join(", ")));
        text.push(format!("vars == <<{}>>", vars.join(", ")));
        let names: Vec<(String, String, Type)> =
            f.params.iter().map(|p| (p.name.clone(), format!("arg_{}", p.name), p.ty.clone())).collect();
        let mut guard = Vec::new();
        for r in &f.requires {
            guard.push(self.pred(None, r, &names, Pred::State, false)?);
        }
        self.need_function(f);
        let mut defs = Vec::new();
        let mut init = Vec::new();
        for p in &f.params {
            let key = format!("{}.{}", f.name, p.name);
            defs.push(format!("D_{} == {}", p.name, self.domain_set(&key, &p.ty)?));
            init.push(format!("arg_{0} \\in D_{0}", p.name));
        }
        defs.push(format!("Guard == {}", conj(&guard)));
        let record = format!("R_{}", fn_name(f));
        let call = if args.is_empty() { record } else { format!("{record}({})", args.join(", ")) };
        init.push(format!(
            "\\E r \\in {{IF Guard THEN {call} ELSE [o |-> \"go\", ret |-> None, line |-> 0]}} : result = r.ret /\\ stop = <<r.o, r.line>>"
        ));
        defs.push(format!("Init == {}", conj(&init)));
        defs.push("Next == UNCHANGED vars".into());
        defs.push("Spec == Init /\\ [][Next]_vars".into());
        let mut with_result = names.clone();
        with_result.push(("result".into(), "result".into(), f.returns.clone()));
        let mut ens = Vec::new();
        for e in &f.ensures {
            ens.push(self.pred(None, e, &with_result, Pred::State, false)?);
        }
        for w in f.returns.wheres() {
            ens.push(self.where_on(w, "result", &f.returns)?);
        }
        // the body returns (semantics.md §7): every assert holds, and no raise
        ens.insert(0, "stop[1] # \"raise\"".into());
        defs.push("Asserts == stop[1] # \"assert\"".into());
        defs.push(format!("Contract == Guard => {}", conj(&ens)));
        text.extend(self.functions_text());
        text.extend(defs);
        text.push("====".into());
        let mut cfg = vec!["SPECIFICATION Spec".to_string()];
        self.finish(&mut cfg, &["Asserts".to_string(), "Contract".to_string()], &[]);
        Ok(Translation {
            modules: vec![("Main".into(), self.module_text(text))],
            cfg: cfg.join("\n") + "\n",
            check_deadlock: false,
            obligations: vec![
                ("Asserts".into(), Obligation::Assertion(f.name.clone())),
                ("Contract".into(), Obligation::Contract(f.name.clone())),
            ],
            variables: f
                .params
                .iter()
                .map(|p| (p.name.clone(), format!("arg_{}", p.name), p.ty.clone()))
                .chain([("result".to_string(), "result".to_string(), f.returns.clone())])
                .collect(),
            model_values: self.model_values_list(),
            records: self.program.records.iter().filter(|(p, _)| p == &self.model.loc.path).map(|(_, r)| r.clone()).collect(),
            actions: Vec::new(),
            domains: model.domains.clone(),
            marks: Vec::new(),
            covers: Vec::new(),
            triggers: Vec::new(),
            trusted: Vec::new(),
            unread: Vec::new(),
            typed: Err(Error::User {
                code: "unsupported",
                loc: model.loc.clone(),
                message: "a contract has no state, and no invariant to check inductively".into(),
            }),
        })
    }
}

/// An operator a body or predicate calls, as two: `R_name`, the record its
/// body ends in, and `name`, its value. The value evaluates every argument
/// first, as Python does, and fails where the body's `assert` fails.
fn routine(name: &str, label: &str, params: &[String], start: &str, body: &str) -> String {
    let head = |n: &str| if params.is_empty() { n.to_string() } else { format!("{n}({})", params.join(", ")) };
    let record = head(&format!("R_{name}"));
    let value = format!(
        "LET r == {record} IN IF r.o = \"assert\" THEN Assert(FALSE, \"tanny|assertion|{label}|\" \\o ToString(r.line)) ELSE r.ret"
    );
    let value = if params.is_empty() { value } else { format!("Strict(<<{}>>, {value})", params.join(", ")) };
    format!("{record} == LET st0 == {start} IN {body}\n{} == {value}", head(name))
}

fn widen_arg(ty: &Type) -> Type {
    match ty {
        Type::Literal(vs) if !vs.is_empty() && vs.iter().all(|v| matches!(v, Value::Int(_))) => Type::Int,
        Type::Literal(vs) if !vs.is_empty() && vs.iter().all(|v| matches!(v, Value::Bool(_))) => Type::Bool,
        Type::Literal(vs) if !vs.is_empty() && vs.iter().all(|v| matches!(v, Value::Str(_))) => Type::Str,
        Type::Literal(vs) if !vs.is_empty() && vs.iter().all(|v| matches!(v, Value::None)) => Type::None,
        Type::Literal(vs) => {
            if let Some(Value::Enum { sort, .. }) = vs.first()
                && vs.iter().all(|v| matches!(v, Value::Enum { sort: s, .. } if s == sort))
            {
                Type::Enum(sort.clone())
            } else {
                ty.clone()
            }
        }
        Type::Seq { elem, list } => Type::Seq { elem: Box::new(widen_arg(elem)), list: *list },
        Type::Set { elem, frozen } => Type::Set { elem: Box::new(widen_arg(elem)), frozen: *frozen },
        Type::Dict(k, v) => Type::Dict(Box::new(widen_arg(k)), Box::new(widen_arg(v))),
        Type::Union(ps) if !ps.is_empty() => ps.iter().map(widen_arg).reduce(crate::expr::join).unwrap_or(crate::expr::ANY),
        _ => ty.clone(),
    }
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

/// Whether `s.name` occurs in an expression over the state `s`.
fn mentions(e: &Expr, state: &str, name: &str) -> bool {
    use ruff_python_ast::visitor::{Visitor, walk_expr};
    struct V<'a> {
        state: &'a str,
        name: &'a str,
        found: bool,
    }
    impl<'b> Visitor<'b> for V<'_> {
        fn visit_expr(&mut self, e: &'b Expr) {
            if let Expr::Attribute(a) = e
                && a.attr.id.as_str() == self.name
                && matches!(&*a.value, Expr::Name(n) if n.id.as_str() == self.state)
            {
                self.found = true;
            }
            walk_expr(self, e);
        }
    }
    let mut v = V { state, name, found: false };
    v.visit_expr(e);
    v.found
}

/// The ghosts an action's body leaves to its predicate: each conjunct
/// `prime(s.g) == e` of the predicate, for a ghost `g` the body does not write.
fn ghost_definitions<'a>(spec: &Spec, a: &'a Action) -> Vec<(String, &'a Expr)> {
    let Some(p) = &a.pred else { return Vec::new() };
    let state = p.params.first().map_or("", |s| s.as_str());
    let Ok(body) = &p.body else { return Vec::new() };
    let mut conjuncts = vec![body];
    let mut out = Vec::new();
    while let Some(e) = conjuncts.pop() {
        match e {
            Expr::BoolOp(b) if b.op == BoolOp::And => conjuncts.extend(b.values.iter()),
            Expr::Compare(c) if c.ops.len() == 1 && c.ops[0] == CmpOp::Eq => {
                if let Expr::Call(call) = &c.operands[0]
                    && matches!(&*call.func, Expr::Name(n) if n.id.as_str() == "prime")
                    && let Some(Expr::Attribute(at)) = call.arguments.args.first()
                {
                    let g = at.attr.id.to_string();
                    let is_ghost = spec.variables.iter().any(|v| v.name == g && v.role == Role::Ghost);
                    if is_ghost && !a.writes.contains(&g) && matches!(&*at.value, Expr::Name(n) if n.id.as_str() == state) {
                        out.push((g, &c.operands[1]));
                    }
                }
            }
            _ => {}
        }
    }
    out
}
