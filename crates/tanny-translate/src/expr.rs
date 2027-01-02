//! Python expressions as TLA⁺ expressions, with Python's meaning
//! (checker.md §4.1, §4.2).

use ruff_python_ast::{self as ast, BoolOp, CmpOp, Expr, Number, Operator, UnaryOp};
use ruff_text_size::Ranged;
use tanny_frontend::{Spec, Type};

use crate::{Result, T, tla_value};

/// Where an expression is read.
#[derive(Clone)]
pub(crate) enum Mode {
    /// A predicate: its state parameter is the module's variables, and
    /// `prime` the next state's.
    Pred,
    /// A body: the state is the record named, its variables `s_x` and its
    /// locals `l_x`.
    Body(String),
}

#[derive(Clone)]
pub(crate) struct Cx<'a> {
    pub spec: Option<&'a Spec>,
    /// The specification's TLA⁺ prefix for its operators: "" or "Abs!".
    pub state: Option<String>,
    pub mode: Mode,
    /// Names bound by parameters and comprehensions: Python name, TLA⁺
    /// expression, type.
    pub bound: Vec<(String, String, Type)>,
    /// A body's locals: name and type.
    pub locals: Vec<(String, Type)>,
    /// Every name the body assigns: local throughout it, as Python has it,
    /// so never the module's.
    pub assigned: Vec<String>,
    /// The locals that hold a value nothing else holds, on every path here:
    /// only these may change in place (checker.md §4.3).
    pub fresh: Vec<String>,
    /// The state variables this body changes in place, and those any
    /// action of the specification does.
    pub changes_here: Vec<String>,
    pub changes_ever: Vec<String>,
    pub primed: bool,
    /// Where only constants and constant operators may stand (`Assume`).
    pub constant: bool,
    /// Where `weak_fairness` and `strong_fairness` may stand (`Fairness`).
    pub fairness: bool,
    /// Where `always`, `eventually`, fairness and `leads_to` may stand.
    pub temporal: bool,
    /// Where `prime` and `unchanged` may: a predicate of a step.
    pub step: bool,
    /// Where an `or` chooses among initial or next states: TLA⁺'s `\/`,
    /// each branch evaluated. Elsewhere it is Python's, the right side
    /// read only when the left is false.
    pub chooses: bool,
    /// The type a `return` gives.
    pub returns: Type,
    /// When inferring a helper's return type, collects each return expression's type.
    pub inferred: Option<std::rc::Rc<std::cell::RefCell<Vec<Type>>>>,
    pub path: std::path::PathBuf,
    /// The action whose statements here are marked as run: in the model's
    /// own action bodies, in a marked translation.
    pub marked: Option<String>,
    /// In an action's body, the action, and whether a call here is taken
    /// by its contract: not where it may run more than once in a step (a
    /// loop, a comprehension). None outside action bodies, where a call runs.
    pub by_contract: Option<(String, bool)>,
    /// Inside the argument of `prime` or `unchanged`: a state expression,
    /// where neither may stand again.
    pub within: Option<&'static str>,
}

impl<'a> Cx<'a> {
    pub fn bind(&self, name: &str, tla: String, ty: Type) -> Self {
        let mut c = self.clone();
        c.by_contract = c.by_contract.map(|(a, _)| (a, false));
        c.bound.retain(|b| b.0 != name);
        c.bound.push((name.to_string(), tla, ty));
        c
    }
}

fn is(e: &Expr, name: &str) -> bool {
    matches!(e, Expr::Name(n) if n.id.as_str() == name)
}

pub(crate) fn elem(t: &Type) -> Option<Type> {
    match t.bare() {
        Type::Seq { elem, .. } | Type::Set { elem, .. } | Type::Values(elem) => Some((**elem).clone()),
        Type::Dict(k, _) => Some((**k).clone()),
        _ => None,
    }
}

pub(crate) fn elem_with(program: &tanny_frontend::Program, path: &std::path::Path, t: &Type) -> Option<Type> {
    match t.bare() {
        Type::Record(name) => {
            let rec = program.record(path, name)?;
            if rec.is_tuple { Some(rec.fields.iter().map(|f| f.ty.clone()).fold(ANY, join)) } else { None }
        }
        _ => elem(t),
    }
}

fn is_tuple_like(program: &tanny_frontend::Program, path: &std::path::Path, t: &Type) -> bool {
    match t.bare() {
        Type::Seq { list: false, .. } => true,
        Type::Record(name) => program.record(path, name).is_some_and(|r| r.is_tuple),
        _ => false,
    }
}

fn const_int(e: &Expr) -> Option<i64> {
    match e {
        Expr::NumberLiteral(n) => match &n.value {
            Number::Int(i) => i.as_i64(),
            _ => None,
        },
        Expr::UnaryOp(u) if matches!(u.op, UnaryOp::USub) => const_int(&u.operand).and_then(i64::checked_neg),
        Expr::UnaryOp(u) if matches!(u.op, UnaryOp::UAdd) => const_int(&u.operand),
        _ => None,
    }
}

fn is_seq(t: &Type) -> bool {
    matches!(t.bare(), Type::Seq { .. })
}
fn is_set(t: &Type) -> bool {
    matches!(t.bare(), Type::Set { .. })
}
fn is_dict(t: &Type) -> bool {
    matches!(t.bare(), Type::Dict(..))
}
pub(crate) fn is_bool(t: &Type) -> bool {
    matches!(t.bare(), Type::Bool)
}
pub(crate) fn is_int(t: &Type) -> bool {
    matches!(t.bare(), Type::Int)
}
fn is_str(t: &Type) -> bool {
    matches!(t.bare(), Type::Str)
}
pub(crate) fn parts(t: &Type) -> Vec<Type> {
    match t.bare() {
        Type::Union(ps) => ps.clone(),
        t => vec![t.clone()],
    }
}

/// Whether comparing a value of `a` with one of `b`, there or inside them,
/// may compare what TLA⁺ cannot: a bool with an integer, which Python holds
/// equal to 1 or 0, or values of two kinds, as 1 and (1,), which Python
/// holds unequal. None compares with any value.
#[cfg(test)]
fn clash(a: &Type, b: &Type) -> bool {
    clash_with(&tanny_frontend::Program::default(), std::path::Path::new(""), a, b, 0)
}

pub(crate) fn clash_with(program: &tanny_frontend::Program, path: &std::path::Path, a: &Type, b: &Type, depth: usize) -> bool {
    if depth > 32 {
        return false;
    }
    parts(a).iter().any(|x| {
        parts(b).iter().any(|y| match (x.bare(), y.bare()) {
            (Type::None, _) | (_, Type::None) => false,
            (Type::Enum(_), Type::Enum(_)) => false,
            (Type::Int, Type::Bool) | (Type::Bool, Type::Int) => true,
            (Type::Record(r1), Type::Record(r2)) => match (program.record(path, r1), program.record(path, r2)) {
                (Some(d1), Some(d2)) if d1.is_tuple && d2.is_tuple => {
                    d1.fields.len() != d2.fields.len()
                        || d1.fields.iter().zip(&d2.fields).any(|(f1, f2)| clash_with(program, path, &f1.ty, &f2.ty, depth + 1))
                }
                (Some(d1), Some(d2)) if !d1.is_tuple && !d2.is_tuple => {
                    r1 == r2 && d1.fields.iter().any(|f| clash_with(program, path, &f.ty, &f.ty, depth + 1))
                }
                _ => never_equal_with(program, path, x, y),
            },
            (Type::Record(r), Type::Seq { elem, list: false }) | (Type::Seq { elem, list: false }, Type::Record(r)) => program
                .record(path, r)
                .is_some_and(|d| !d.is_tuple || d.fields.iter().any(|f| clash_with(program, path, &f.ty, elem, depth + 1))),
            (x, y) if never_equal_with(program, path, x, y) => true,
            (Type::Seq { elem: x, .. }, Type::Seq { elem: y, .. }) | (Type::Set { elem: x, .. }, Type::Set { elem: y, .. }) => {
                clash_with(program, path, x, y, depth + 1)
            }
            (Type::Dict(k1, v1), Type::Dict(k2, v2)) => {
                clash_with(program, path, k1, k2, depth + 1) || clash_with(program, path, v1, v2, depth + 1)
            }
            _ => false,
        })
    })
}

/// Whether Python hashes values of `t`, as a set's members and a dict's
/// keys must be: a list, a set or a dict it does not.
#[cfg(test)]
fn hashable(t: &Type) -> bool {
    hashable_with(&tanny_frontend::Program::default(), std::path::Path::new(""), t, 0)
}

pub(crate) fn hashable_with(program: &tanny_frontend::Program, path: &std::path::Path, t: &Type, depth: usize) -> bool {
    if depth > 32 {
        return false;
    }
    match t.bare() {
        Type::Seq { list: true, .. } | Type::Set { frozen: false, .. } | Type::Dict(..) | Type::Values(_) => false,
        Type::Seq { elem, .. } | Type::Set { elem, .. } => hashable_with(program, path, elem, depth + 1),
        Type::Record(name) => {
            program.record(path, name).is_some_and(|r| r.frozen && r.fields.iter().all(|f| hashable_with(program, path, &f.ty, depth + 1)))
        }
        Type::Union(ps) => ps.iter().all(|p| hashable_with(program, path, p, depth + 1)),
        _ => true,
    }
}

/// temporal_typing's operators a predicate calls.
const LIB: [&str; 10] =
    ["prime", "unchanged", "enabled", "implies", "choose", "always", "eventually", "leads_to", "weak_fairness", "strong_fairness"];

/// A type checked loosely: `Any` reads as whatever is asked of it.
pub(crate) const ANY: Type = Type::Union(Vec::new());

pub(crate) fn any(t: &Type) -> bool {
    matches!(t.bare(), Type::Union(ps) if ps.is_empty())
}

/// What `==` between values of two types can be: `None` when they may be equal.
/// The type a module's value has.
fn value_type(v: &tanny_frontend::Value) -> Type {
    use tanny_frontend::Value as V;
    let all = |xs: &[V]| xs.iter().map(value_type).fold(ANY, join);
    match v {
        V::Bool(_) => Type::Bool,
        V::Int(_) => Type::Int,
        V::Str(_) => Type::Str,
        V::None => Type::None,
        V::Model { sort, .. } => Type::Model(sort.clone()),
        V::Enum { sort, .. } => Type::Enum(sort.clone()),
        V::Record { name, .. } => Type::Record(name.clone()),
        V::Tuple(xs) => Type::Seq { elem: Box::new(all(xs)), list: false },
        V::List(xs) => Type::Seq { elem: Box::new(all(xs)), list: true },
        V::Set(xs) => Type::Set { elem: Box::new(all(xs)), frozen: false },
        V::Dict(kvs) => Type::Dict(
            Box::new(kvs.iter().map(|(k, _)| value_type(k)).fold(ANY, join)),
            Box::new(kvs.iter().map(|(_, x)| value_type(x)).fold(ANY, join)),
        ),
    }
}

#[cfg(test)]
pub(crate) fn never_equal(a: &Type, b: &Type) -> bool {
    never_equal_with(&tanny_frontend::Program::default(), std::path::Path::new(""), a, b)
}

pub(crate) fn never_equal_with(program: &tanny_frontend::Program, path: &std::path::Path, a: &Type, b: &Type) -> bool {
    use Type::*;
    let enum_sort = |t: &Type| -> Option<String> {
        match t.bare() {
            Enum(s) => Some(s.clone()),
            Literal(vs) => match vs.first() {
                Some(tanny_frontend::Value::Enum { sort, .. })
                    if vs.iter().all(|v| matches!(v, tanny_frontend::Value::Enum { sort: s, .. } if s == sort)) =>
                {
                    Some(sort.clone())
                }
                _ => Option::None,
            },
            _ => Option::None,
        }
    };
    if let (Some(x), Some(y)) = (enum_sort(a), enum_sort(b)) {
        return x != y;
    }
    if let (Record(x), Record(y)) = (a.bare(), b.bare()) {
        return match (program.record(path, x), program.record(path, y)) {
            (Some(rx), Some(ry)) if rx.is_tuple && ry.is_tuple => {
                rx.fields.len() != ry.fields.len()
                    || rx.fields.iter().zip(&ry.fields).any(|(f1, f2)| never_equal_with(program, path, &f1.ty, &f2.ty))
            }
            (Some(rx), Some(ry)) if rx.is_tuple != ry.is_tuple => true,
            _ => x != y,
        };
    }
    let kind = |t: &Type| -> Option<u8> {
        match t.bare() {
            Int | Bool => Some(0),
            Str => Some(1),
            // a list is never a tuple: [1] != (1,)
            Seq { list: false, .. } => Some(2),
            Seq { list: true, .. } => Some(5),
            Set { .. } => Some(3),
            Dict(..) => Some(4),
            None => Some(6),
            Enum(_) => Some(7),
            Record(name) if program.record(path, name).is_some_and(|r| r.is_tuple) => Some(2),
            Record(_) => Some(8),
            Literal(vs) if !vs.is_empty() && vs.iter().all(|v| matches!(v, tanny_frontend::Value::Str(_))) => Some(1),
            Literal(vs) if !vs.is_empty() && vs.iter().all(|v| matches!(v, tanny_frontend::Value::Enum { .. })) => Some(7),
            _ => Option::None,
        }
    };
    matches!((kind(a), kind(b)), (Some(x), Some(y)) if x != y)
}

/// Whether some value of `ty` is no value of `declared`, down to the
/// elements of a collection: `(1, (2,))` is no `tuple[int, ...]`.
pub(crate) fn not_of(program: &tanny_frontend::Program, path: &std::path::Path, declared: &Type, ty: &Type) -> bool {
    let parts = |t: &Type| match t.bare() {
        Type::Union(ps) => ps.clone(),
        t => vec![t.clone()],
    };
    let declared = parts(declared);
    !declared.is_empty() && parts(ty).iter().any(|v| declared.iter().all(|d| apart(program, path, d, v)))
}

fn apart(program: &tanny_frontend::Program, path: &std::path::Path, d: &Type, v: &Type) -> bool {
    match (d.bare(), v.bare()) {
        (Type::Record(x), Type::Record(y)) => return x != y,
        (Type::Record(_), Type::Seq { .. }) | (Type::Seq { .. }, Type::Record(_)) => return true,
        _ => {}
    }
    never_equal_with(program, path, d, v)
        || is_int(d) && is_bool(v)
        || is_bool(d) && is_int(v)
        || match (d.bare(), v.bare()) {
            (Type::Seq { elem: a, list: x }, Type::Seq { elem: b, list: y }) => x == y && not_of(program, path, a, b),
            (Type::Set { elem: a, .. }, Type::Set { elem: b, .. }) => not_of(program, path, a, b),
            (Type::Dict(ak, av), Type::Dict(bk, bv)) => not_of(program, path, ak, bk) || not_of(program, path, av, bv),
            _ => false,
        }
}

impl<'p> T<'p> {
    pub(crate) fn unsupported(&self, cx: &Cx, at: &impl Ranged, what: impl Into<String>) -> crate::Error {
        crate::Error::User { code: "unsupported", loc: self.program.locate(&cx.path, at.range().start().to_usize()), message: what.into() }
    }

    /// An expression's truth, as Python tests it.
    pub(crate) fn truth(&self, cx: &Cx, e: &Expr) -> Result<String> {
        if let Some(t) = self.chosen(cx, e, true)? {
            return Ok(t);
        }
        let (t, ty) = self.expr(cx, e)?;
        self.test(cx, e, &t, &ty)
    }

    /// Where a step is chosen, a primed bool field tested for its truth, as
    /// `prime(s.on)` or `not prime(s.on)`, is `v_on' = TRUE` or `= FALSE`:
    /// TLC assigns a primed variable only by an `=` or a `\in`.
    fn chosen(&self, cx: &Cx, e: &Expr, holds: bool) -> Result<Option<String>> {
        if !cx.chooses || !self.primed_field(cx, e) {
            return Ok(None);
        }
        let (t, ty) = self.expr(cx, e)?;
        Ok(is_bool(&ty).then(|| format!("({t} = {})", if holds { "TRUE" } else { "FALSE" })))
    }

    /// `prime(s.x)`: a state's field in the next state.
    fn primed_field(&self, cx: &Cx, e: &Expr) -> bool {
        matches!(
            e,
            Expr::Call(c)
                if matches!(&*c.func, Expr::Name(n) if self.program.lib(&cx.path, n.id.as_str()) == Some("prime"))
                    && c.arguments.args.len() == 1
                    && is_field(&c.arguments.args[0])
        )
    }

    pub(crate) fn namedtuple(&self, cx: &Cx, ty: &Type) -> Option<&'p tanny_frontend::RecordDef> {
        match ty.bare() {
            Type::Record(name) => self.program.record(&cx.path, name).filter(|r| r.is_tuple),
            _ => None,
        }
    }

    pub(crate) fn namedtuple_elem(&self, cx: &Cx, ty: &Type) -> Option<Type> {
        let rec = self.namedtuple(cx, ty)?;
        Some(rec.fields.iter().map(|f| f.ty.clone()).fold(ANY, join))
    }

    pub(crate) fn elem_of(&self, cx: &Cx, ty: &Type) -> Option<Type> {
        elem_with(self.program, &cx.path, ty)
    }

    /// Python's truth of `t`, a value of `ty`, as a boolean.
    fn test(&self, cx: &Cx, at: &Expr, t: &str, ty: &Type) -> Result<String> {
        truthy_with(self.program, &cx.path, t, ty).ok_or_else(|| match (at, ty.bare()) {
            // a local a loop or a branch assigned values of other types
            (Expr::Name(n), Type::Union(ps)) => {
                let kinds: Vec<String> = ps.iter().map(a_value).collect();
                self.unsupported(
                    cx,
                    at,
                    format!("the truth of {} here, which holds {}: give a local values of one type", n.id, kinds.join(" or ")),
                )
            }
            _ => self.unsupported(cx, at, "the truth of a value of either of two types"),
        })
    }

    /// A sequence of numbers to add: its bools as 1 and 0, as Python adds
    /// them. A sequence of both is refused: TLA⁺ tells a bool from an
    /// integer only by its type.
    fn numbers(&self, cx: &Cx, at: &Expr, t: &str, ty: &Type) -> Result<String> {
        let e = self.elem_of(cx, ty).unwrap_or(ANY);
        if is_bool(&e) {
            let i = self.fresh("i");
            return Ok(format!("[{i} \\in DOMAIN {t} |-> IF {t}[{i}] THEN 1 ELSE 0]"));
        }
        if matches!(e.bare(), Type::Union(ps) if ps.iter().any(is_bool)) {
            return Err(self.unsupported(cx, at, "a sum of bools and integers: write int(b) for each bool"));
        }
        if !(is_int(&e) || any(&e)) {
            return Err(self.unsupported(cx, at, "a sum of values not numbers"));
        }
        Ok(t.to_string())
    }

    pub(crate) fn int(&self, cx: &Cx, e: &Expr) -> Result<String> {
        let (t, ty) = self.expr(cx, e)?;
        if is_bool(&ty) {
            return Ok(format!("(IF {t} THEN 1 ELSE 0)"));
        }
        // int | None: Python fails where it is None
        let has_int =
            matches!(ty.bare(), Type::Union(ps) if ps.iter().any(is_int) && ps.iter().all(|p| is_int(p) || matches!(p.bare(), Type::None)));
        if has_int {
            return Ok(format!("PyNotNone({t})"));
        }
        if !(is_int(&ty) || any(&ty)) {
            return Err(self.unsupported(cx, e, "an integer is expected here"));
        }
        Ok(t)
    }

    /// A field's default, which must be of its declared type.
    pub(crate) fn default(&self, cx: &Cx, e: &Expr, declared: &Type) -> Result<String> {
        let (t, ty) = self.expr(cx, e)?;
        self.of_type(cx, e, declared, &ty)?;
        Ok(t)
    }

    /// A value stored is of its declared type: Python fails only where the
    /// value is used, Manyan wherever it is, and a bool is not its integer.
    pub(crate) fn of_type(&self, cx: &Cx, at: &impl Ranged, declared: &Type, ty: &Type) -> Result<()> {
        if not_of(self.program, &cx.path, declared, ty) {
            return Err(self.unsupported(cx, at, "a value not of its declared type"));
        }
        Ok(())
    }

    pub(crate) fn expr(&self, cx: &Cx, e: &Expr) -> Result<(String, Type)> {
        match e {
            Expr::NumberLiteral(n) => match &n.value {
                Number::Int(i) => match i.as_i64() {
                    Some(v) => Ok((v.to_string(), Type::Int)),
                    None => Err(self.unsupported(cx, e, "an integer this large is not supported")),
                },
                Number::Float(_) | Number::Complex { .. } => {
                    Err(self.unsupported(cx, e, "floats are not supported: count in integers of a smaller unit, as cents"))
                }
            },
            Expr::BooleanLiteral(b) => Ok((if b.value { "TRUE" } else { "FALSE" }.into(), Type::Bool)),
            Expr::NoneLiteral(_) => Ok(("None".into(), Type::None)),
            Expr::StringLiteral(s) => Ok((tla_value(&tanny_frontend::Value::Str(s.value.to_str().to_string())), Type::Str)),
            Expr::Name(n) => self.name(cx, e, n.id.as_str()),
            Expr::Attribute(a) => self.attribute(cx, e, a),
            Expr::UnaryOp(u) => match u.op {
                UnaryOp::Not => match self.chosen(cx, &u.operand, false)? {
                    Some(t) => Ok((t, Type::Bool)),
                    None => Ok((format!("~({})", self.truth(cx, &u.operand)?), Type::Bool)),
                },
                UnaryOp::USub => Ok((format!("(-{})", self.int(cx, &u.operand)?), Type::Int)),
                UnaryOp::UAdd => Ok((self.int(cx, &u.operand)?, Type::Int)),
                UnaryOp::Invert => Err(self.unsupported(cx, e, "~ is not supported: write -x - 1")),
            },
            Expr::BinOp(b) => self.binop(cx, e, b),
            Expr::BoolOp(b) => self.boolop(cx, b),
            Expr::Compare(c) => self.compare(cx, c),
            Expr::If(i) => {
                let c = self.truth(cx, &i.test)?;
                let (a, ta) = self.expr(cx, &i.body)?;
                let (b, tb) = self.expr(cx, &i.orelse)?;
                Ok((format!("(IF {c} THEN {a} ELSE {b})"), join(ta, tb)))
            }
            Expr::Tuple(t) => self.display(cx, &t.elts, false),
            Expr::List(l) => self.display(cx, &l.elts, true),
            Expr::Set(s) => {
                let (mut items, mut sets) = (Vec::new(), Vec::new());
                let mut ty = ANY;
                for x in &s.elts {
                    if let Expr::Starred(st) = x {
                        let (t, xt) = self.expr(cx, &st.value)?;
                        ty = join(ty, self.elem_of(cx, &xt).unwrap_or(ANY));
                        sets.push(self.as_set(cx, &st.value, &t, &xt)?);
                    } else {
                        let (t, xt) = self.expr(cx, x)?;
                        ty = join(ty, xt);
                        items.push(t);
                    }
                }
                self.keys(cx, e, &ty)?;
                sets.insert(0, format!("{{{}}}", items.join(", ")));
                Ok((format!("({})", sets.join(" \\cup ")), Type::Set { elem: Box::new(ty), frozen: false }))
            }
            Expr::Dict(d) => {
                // later keys win, as @@ gives its left operand's
                let mut parts = Vec::new();
                let (mut kt, mut vt) = (ANY, ANY);
                for item in &d.items {
                    match &item.key {
                        Some(k) => {
                            let (k, t1) = self.expr(cx, k)?;
                            let (v, t2) = self.expr(cx, &item.value)?;
                            kt = join(kt, t1);
                            vt = join(vt, t2);
                            parts.push(format!("({k} :> {v})"));
                        }
                        None => {
                            let (d, t) = self.expr(cx, &item.value)?;
                            match t.bare() {
                                Type::Dict(k, v) => {
                                    kt = join(kt, (**k).clone());
                                    vt = join(vt, (**v).clone());
                                }
                                _ if any(&t) => {}
                                _ => return Err(self.unsupported(cx, &item.value, "** of a dict only")),
                            }
                            parts.push(d);
                        }
                    }
                }
                self.keys(cx, e, &kt)?;
                parts.reverse();
                let text = if parts.is_empty() { "PyEmpty".to_string() } else { format!("({})", parts.join(" @@ ")) };
                Ok((text, Type::Dict(Box::new(kt), Box::new(vt))))
            }
            Expr::Subscript(s) => self.subscript(cx, e, s),
            Expr::Call(c) => self.call(cx, e, c),
            Expr::Generator(g) => self.comprehension(cx, e, &g.elt, &g.generators, "tuple"),
            Expr::ListComp(g) => self.comprehension(cx, e, &g.elt, &g.generators, "list"),
            Expr::SetComp(g) => self.comprehension(cx, e, &g.elt, &g.generators, "set"),
            Expr::DictComp(d) => {
                let [g] = &d.generators[..] else {
                    return Err(self.unsupported(cx, e, "a dict comprehension takes one for"));
                };
                if let Expr::Tuple(tup) = &g.target {
                    let [Expr::Name(kn), Expr::Name(vn)] = &tup.elts[..] else {
                        return Err(self.unsupported(cx, e, "a dict comprehension binds one name or a (k, v) pair"));
                    };
                    let (src, st) = self.expr(cx, &g.iter)?;
                    let (kt, vt) = match &g.iter {
                        Expr::Call(c) => match &*c.func {
                            Expr::Attribute(a) if a.attr.id.as_str() == "items" => {
                                let (_, dt) = self.expr(cx, &a.value)?;
                                match dt.bare() {
                                    Type::Dict(k, v) => ((**k).clone(), (**v).clone()),
                                    _ => (ANY, ANY),
                                }
                            }
                            _ => {
                                let e_ty = self.elem_of(cx, &st).unwrap_or(ANY);
                                let inner_ty = self.elem_of(cx, &e_ty).unwrap_or(ANY);
                                (inner_ty.clone(), inner_ty)
                            }
                        },
                        _ => {
                            let e_ty = self.elem_of(cx, &st).unwrap_or(ANY);
                            let inner_ty = self.elem_of(cx, &e_ty).unwrap_or(ANY);
                            (inner_ty.clone(), inner_ty)
                        }
                    };
                    if !matches!(d.key.as_deref(), Some(Expr::Name(k)) if k.id == kn.id) {
                        return Err(self.unsupported(cx, e, "a dict comprehension keyed by its own variable only"));
                    }
                    let pair = self.fresh("b_p_");
                    let inner = cx.bind(&kn.id, format!("{pair}[1]"), kt.clone()).bind(&vn.id, format!("{pair}[2]"), vt.clone());
                    let mut pairs = self.as_set(cx, &g.iter, &src, &st)?;
                    for f in &g.ifs {
                        pairs = format!("{{{pair} \\in {pairs} : {}}}", self.truth(&inner, f)?);
                    }
                    self.keys(cx, e, &kt)?;
                    let (val, out_vt) = self.expr(&inner, &d.value)?;
                    let (ps, kvar) = (self.fresh("ps"), self.fresh(&format!("b_{}_", kn.id)));
                    return Ok((
                        format!(
                            "(LET {ps} == {pairs} IN [{kvar} \\in {{{pair}[1] : {pair} \\in {ps}}} |-> LET {pair} == CHOOSE {pair} \\in {ps} : {pair}[1] = {kvar} IN {val}])"
                        ),
                        Type::Dict(Box::new(kt), Box::new(out_vt)),
                    ));
                }
                let Expr::Name(v) = &g.target else { return Err(self.unsupported(cx, e, "a dict comprehension binds one name")) };
                let (src, st) = self.expr(cx, &g.iter)?;
                let et = self.elem_of(cx, &st).unwrap_or(ANY);
                let var = self.fresh(&format!("b_{}_", v.id));
                let inner = cx.bind(&v.id, var.clone(), et.clone());
                if !matches!(d.key.as_deref(), Some(Expr::Name(k)) if k.id == v.id) {
                    return Err(self.unsupported(cx, e, "a dict comprehension keyed by its own variable only"));
                }
                let mut set = self.as_set(cx, &g.iter, &src, &st)?;
                for f in &g.ifs {
                    set = format!("{{{var} \\in {set} : {}}}", self.truth(&inner, f)?);
                }
                self.keys(cx, e, &et)?;
                let (val, vt) = self.expr(&inner, &d.value)?;
                Ok((format!("[{var} \\in {set} |-> {val}]"), Type::Dict(Box::new(et), Box::new(vt))))
            }
            Expr::Slice(_) => Err(self.unsupported(cx, e, "a slice outside a subscript is not supported")),
            Expr::Lambda(_) => Err(self.unsupported(cx, e, "lambdas are not supported here")),
            Expr::Named(_) => Err(self.unsupported(cx, e, ":= is not supported")),
            Expr::FString(_) | Expr::TString(_) => Err(self.unsupported(cx, e, "f-strings are not supported")),
            Expr::Starred(_) => Err(self.unsupported(cx, e, "* is supported inside a display only")),
            _ => Err(self.unsupported(cx, e, "this expression is not supported")),
        }
    }

    fn display(&self, cx: &Cx, elts: &[Expr], list: bool) -> Result<(String, Type)> {
        let mut chunks: Vec<String> = Vec::new();
        let mut run: Vec<String> = Vec::new();
        let mut ty = ANY;
        for x in elts {
            if let Expr::Starred(s) = x {
                let (t, st) = self.expr(cx, &s.value)?;
                if !run.is_empty() {
                    chunks.push(format!("<<{}>>", run.join(", ")));
                    run.clear();
                }
                ty = join(ty, self.elem_of(cx, &st).unwrap_or(ANY));
                chunks.push(self.as_seq(cx, &s.value, &t, &st)?);
            } else {
                let (t, xt) = self.expr(cx, x)?;
                ty = join(ty, xt);
                run.push(t);
            }
        }
        if !run.is_empty() || chunks.is_empty() {
            chunks.push(format!("<<{}>>", run.join(", ")));
        }
        let text = if chunks.len() == 1 { chunks.pop().unwrap() } else { format!("({})", chunks.join(" \\o ")) };
        Ok((text, Type::Seq { elem: Box::new(ty), list }))
    }

    /// A collection iterated in order. Python iterates a set in its hash
    /// order and a dict in insertion order, and TLA⁺ keeps neither: refused.
    pub(crate) fn as_seq(&self, cx: &Cx, at: &Expr, t: &str, ty: &Type) -> Result<String> {
        match ty.bare() {
            Type::Seq { .. } => Ok(t.to_string()),
            Type::Record(_) if self.namedtuple(cx, ty).is_some() => Ok(t.to_string()),
            Type::Set { .. } => Err(self.unsupported(cx, at, "a set is iterated in an order tanny cannot know: iterate sorted(...)")),
            Type::Dict(..) | Type::Values(_) => {
                Err(self.unsupported(cx, at, "a dict is iterated in insertion order, which tanny does not keep: iterate sorted(...)"))
            }
            _ if any(ty) => Ok(t.to_string()),
            _ => Err(self.unsupported(cx, at, "a sequence is expected here")),
        }
    }

    /// Refuses ordering the items of `ty` unless they are ints: TLA⁺ orders
    /// nothing else, and Python's order of strs, bools and tuples is its own.
    pub(crate) fn ordered(&self, cx: &Cx, at: &impl Ranged, ty: &Type) -> Result<()> {
        if !self.elem_of(cx, ty).is_some_and(|e| is_int(&e)) {
            return Err(self.unsupported(cx, at, "an order of values not ints: only ints are ordered here"));
        }
        Ok(())
    }

    /// Refuses comparing values of two types that TLA⁺ cannot compare (see
    /// `clash`). Each `=` tanny writes, `in`, `count`, a dict's key, is such
    /// a comparison.
    pub(crate) fn comparable(&self, cx: &Cx, at: &impl Ranged, a: &Type, b: &Type) -> Result<()> {
        if clash_with(self.program, &cx.path, a, b, 0) {
            return Err(self.unsupported(cx, at, "a comparison of values of two kinds, as a bool and an integer: write int(b) for a bool"));
        }
        Ok(())
    }

    /// Refuses looking up a key of type `key` in a set or dict whose members
    /// or keys are of `members`: Python hashes it, and TLA⁺ compares them.
    pub(crate) fn key(&self, cx: &Cx, at: &impl Ranged, members: &Type, key: &Type) -> Result<()> {
        if !hashable_with(self.program, &cx.path, key, 0) {
            return Err(self.unsupported(cx, at, "a list, set or dict looked up in a set or dict: Python does not hash it"));
        }
        self.comparable(cx, at, members, key)
    }

    /// Refuses the members of a set, or keys of a dict, of `ty` when Python
    /// does not hash them or TLA⁺ cannot compare them to make the set.
    pub(crate) fn keys(&self, cx: &Cx, at: &impl Ranged, ty: &Type) -> Result<()> {
        if !hashable_with(self.program, &cx.path, ty, 0) {
            return Err(self.unsupported(cx, at, "a list, set or dict in a set or as a dict's key: Python does not hash it"));
        }
        if clash_with(self.program, &cx.path, ty, ty, 0) {
            return Err(self.unsupported(cx, at, "a set or dict of values of two kinds, as bools and integers: write int(b) for a bool"));
        }
        Ok(())
    }

    pub(crate) fn as_set(&self, cx: &Cx, at: &Expr, t: &str, ty: &Type) -> Result<String> {
        match ty.bare() {
            Type::Seq { elem, .. } => {
                self.keys(cx, at, elem)?;
                Ok(format!("PyElems({t})"))
            }
            Type::Record(_) if self.namedtuple(cx, ty).is_some() => {
                let et = self.namedtuple_elem(cx, ty).unwrap_or(ANY);
                self.keys(cx, at, &et)?;
                Ok(format!("PyElems({t})"))
            }
            Type::Set { .. } => Ok(t.to_string()),
            Type::Dict(..) => Ok(format!("DOMAIN {t}")),
            Type::Values(_) => Ok(format!("PyValues({t})")),
            _ if any(ty) => Ok(t.to_string()),
            _ => Err(self.unsupported(cx, at, "a collection is expected here")),
        }
    }

    fn name(&self, cx: &Cx, e: &Expr, n: &str) -> Result<(String, Type)> {
        if let Some((_, t, ty)) = cx.bound.iter().rev().find(|b| b.0 == n) {
            return Ok((t.clone(), ty.clone()));
        }
        if let Mode::Body(st) = &cx.mode
            && let Some((_, ty)) = cx.locals.iter().find(|l| l.0 == n)
        {
            return Ok((format!("PyLocal({st}.l_{n})"), ty.clone()));
        }
        if !cx.assigned.iter().any(|a| a == n) {
            match self.program.global(&cx.path, n) {
                Some(Ok(v)) => {
                    crate::model_values_in(v, &mut self.model_values.borrow_mut());
                    return Ok((crate::tla_value(v), value_type(v)));
                }
                Some(Err(why)) => return Err(self.unsupported(cx, e, format!("{n} is no value tanny computes: {why}"))),
                None => {}
            }
            if self.program.enum_members(&cx.path, n).is_some() {
                return Err(self.unsupported(cx, e, format!("{n} is an Enum; use {n}.MEMBER")));
            }
            if self.program.record(&cx.path, n).is_some() {
                return Err(self.unsupported(cx, e, format!("{n} is a dataclass; call it as {n}(...)")));
            }
        }
        if self.program.lib(&cx.path, n).is_some() || tanny_frontend::GIVEN.contains(&n) {
            return Err(self.unsupported(cx, e, format!("{n} is not a value; call it")));
        }
        Err(crate::Error::User {
            code: "unknown-name",
            loc: self.program.locate(&cx.path, e.range().start().to_usize()),
            message: if cx.assigned.iter().any(|a| a == n) {
                format!("{n} is read before the function assigns it: a name a function assigns is its own, unless global says otherwise")
            } else {
                format!("name {n} is not defined")
            },
        })
    }

    fn is_state(&self, cx: &Cx, e: &Expr) -> bool {
        match (&cx.state, &cx.mode) {
            (Some(s), Mode::Pred) => is(e, s),
            (_, Mode::Body(_)) => is(e, "self"),
            _ => false,
        }
    }

    fn attribute(&self, cx: &Cx, e: &Expr, a: &ast::ExprAttribute) -> Result<(String, Type)> {
        if let Expr::Name(n) = &*a.value
            && !cx.bound.iter().any(|b| b.0 == n.id.as_str())
            && !cx.assigned.iter().any(|l| l == n.id.as_str())
            && let Some(members) = self.program.enum_members(&cx.path, n.id.as_str())
        {
            let m = a.attr.id.as_str();
            return if members.iter().any(|x| x == m) {
                self.model_values.borrow_mut().insert((n.id.to_string(), m.to_string()));
                Ok((crate::model_value_name(&n.id, m), Type::Enum(n.id.to_string())))
            } else {
                Err(crate::Error::User {
                    code: "unknown-name",
                    loc: self.program.locate(&cx.path, e.range().start().to_usize()),
                    message: format!("{} has no member {m}", n.id),
                })
            };
        }
        if let Expr::Name(n) = &*a.value
            && !cx.bound.iter().any(|b| b.0 == n.id.as_str())
            && !cx.assigned.iter().any(|l| l == n.id.as_str())
            && self.program.record(&cx.path, n.id.as_str()).is_some()
        {
            return Err(self.unsupported(cx, e, format!("access fields on a {} instance, not on class {}", n.id, n.id)));
        }
        if !self.is_state(cx, &a.value) {
            let (base, bt) = self.expr(cx, &a.value)?;
            if let Type::Record(rec_name) = bt.bare()
                && let Some(rec) = self.program.record(&cx.path, rec_name)
            {
                let attr = a.attr.id.as_str();
                return match rec.fields.iter().position(|f| f.name == attr) {
                    Some(idx) => {
                        let f = &rec.fields[idx];
                        let expr = if rec.is_tuple { format!("PyIx({base}, {idx})") } else { format!("{base}.f_{}", f.name) };
                        Ok((expr, f.ty.clone()))
                    }
                    None if rec.is_tuple && attr.starts_with('_') => {
                        Err(self.unsupported(cx, e, format!("attribute {attr} is not supported here")))
                    }
                    None => Err(crate::Error::User {
                        code: "unknown-name",
                        loc: self.program.locate(&cx.path, e.range().start().to_usize()),
                        message: format!("{rec_name} has no field {attr}"),
                    }),
                };
            }
            return Err(self.unsupported(cx, e, format!("attribute {} is not supported here", a.attr.id)));
        }
        let spec = cx.spec.expect("a state has a specification");
        let name = a.attr.id.as_str();
        if let Some(f) = spec.constants.iter().find(|f| f.name == name) {
            return Ok((crate::var(name), f.ty.clone()));
        }
        if let Some(f) = spec.variables.iter().find(|f| f.name == name) {
            if cx.constant {
                return Err(crate::Error::User {
                    code: "level-error",
                    loc: self.program.locate(&cx.path, e.range().start().to_usize()),
                    message: format!("Assume is about constants only, not state variable {name}"),
                });
            }
            return Ok(match &cx.mode {
                Mode::Pred if cx.primed => (format!("{}'", crate::var(name)), f.ty.clone()),
                Mode::Pred => (crate::var(name), f.ty.clone()),
                Mode::Body(st) => (format!("{st}.s_{name}"), f.ty.clone()),
            });
        }
        if let Some(op) = spec.operators.iter().find(|o| o.name == name && o.property) {
            if cx.constant {
                return Err(crate::Error::User {
                    code: "level-error",
                    loc: self.program.locate(&cx.path, e.range().start().to_usize()),
                    message: format!("Assume is about constants only, not state operator {name}"),
                });
            }
            self.callable(cx, e, name, &op.body)?;
            return Ok((format!("P_{name}({})", self.state_record(cx)), op.returns.clone()));
        }
        if spec.actions.iter().any(|a| a.name == name) {
            return Err(self.unsupported(cx, e, format!("{name} is an action, not a value")));
        }
        if spec.operators.iter().any(|o| o.name == name) {
            return Err(self.unsupported(cx, e, format!("{name} is an operator; call it, as in {name}()")));
        }
        Err(crate::Error::User {
            code: "unknown-name",
            loc: self.program.locate(&cx.path, e.range().start().to_usize()),
            message: format!("{} has no member {name}", spec.name),
        })
    }

    /// The state as a record `[s_x |-> ...]`, for an operator.
    pub(crate) fn state_record(&self, cx: &Cx) -> String {
        match &cx.mode {
            Mode::Body(st) => st.clone(),
            Mode::Pred if cx.primed => "Cur'".into(),
            Mode::Pred => "Cur".into(),
        }
    }

    fn binop(&self, cx: &Cx, e: &Expr, b: &ast::ExprBinOp) -> Result<(String, Type)> {
        let (l, lt) = self.expr(cx, &b.left)?;
        let (r, rt) = self.expr(cx, &b.right)?;
        let ints = |this: &Self| -> Result<(String, String)> { Ok((this.int(cx, &b.left)?, this.int(cx, &b.right)?)) };
        if is_set(&lt) || is_dict(&lt) {
            // Python's set and dict operators take their own kind only
            if !(is_set(&lt) && is_set(&rt) || is_dict(&lt) && is_dict(&rt) || any(&rt)) {
                return Err(self.unsupported(cx, e, format!("{} of a set or dict and a value of another kind", b.op.as_str())));
            }
            self.comparable(cx, e, &lt, &rt)?; // \cup, \cap and @@ compare members
        }
        let nt_l = self.namedtuple(cx, &lt).is_some();
        let nt_r = self.namedtuple(cx, &rt).is_some();
        let tup_l = is_tuple_like(self.program, &cx.path, &lt);
        let tup_r = is_tuple_like(self.program, &cx.path, &rt);
        match b.op {
            Operator::Add if never_equal_with(self.program, &cx.path, &lt, &rt) => {
                Err(self.unsupported(cx, e, "a + of values of two kinds"))
            }
            Operator::Add if (nt_l || nt_r) && (tup_l || any(&lt)) && (tup_r || any(&rt)) => {
                let le = self.elem_of(cx, &lt).unwrap_or(ANY);
                let re = self.elem_of(cx, &rt).unwrap_or(ANY);
                Ok((format!("({l} \\o {r})"), Type::Seq { elem: Box::new(join(le, re)), list: false }))
            }
            Operator::Add if nt_l || nt_r => Err(self.unsupported(cx, e, "a + of values of two kinds")),
            Operator::Add if is_seq(&lt) && (is_seq(&rt) || any(&rt)) || any(&lt) && is_seq(&rt) => {
                Ok((format!("({l} \\o {r})"), join(lt, rt)))
            }
            Operator::Add if is_str(&lt) && (is_str(&rt) || any(&rt)) || any(&lt) && is_str(&rt) => {
                Ok((format!("({l} \\o {r})"), Type::Str))
            }
            Operator::Add if is_seq(&lt) || is_seq(&rt) || is_str(&lt) || is_str(&rt) => {
                Err(self.unsupported(cx, e, "a + of values of two kinds"))
            }
            Operator::Add => {
                let (l, r) = ints(self)?;
                Ok((format!("({l} + {r})"), Type::Int))
            }
            Operator::Sub if is_set(&lt) => Ok((format!("({l} \\ {r})"), lt)),
            Operator::Sub => {
                let (l, r) = ints(self)?;
                Ok((format!("({l} - {r})"), Type::Int))
            }
            Operator::Mult if nt_l => {
                let et = self.namedtuple_elem(cx, &lt).unwrap_or(ANY);
                Ok((format!("PyTimes({l}, {})", self.int(cx, &b.right)?), Type::Seq { elem: Box::new(et), list: false }))
            }
            Operator::Mult if nt_r => {
                let et = self.namedtuple_elem(cx, &rt).unwrap_or(ANY);
                Ok((format!("PyTimes({r}, {})", self.int(cx, &b.left)?), Type::Seq { elem: Box::new(et), list: false }))
            }
            Operator::Mult if is_seq(&lt) => Ok((format!("PyTimes({l}, {})", self.int(cx, &b.right)?), lt)),
            Operator::Mult if is_seq(&rt) => Ok((format!("PyTimes({r}, {})", self.int(cx, &b.left)?), rt)),
            Operator::Mult => {
                let (l, r) = ints(self)?;
                Ok((format!("({l} * {r})"), Type::Int))
            }
            Operator::FloorDiv => {
                let (l, r) = ints(self)?;
                Ok((format!("PyDiv({l}, {r})"), Type::Int))
            }
            Operator::Mod => {
                let (l, r) = ints(self)?;
                Ok((format!("PyMod({l}, {r})"), Type::Int))
            }
            // a negative power is a float, which no declared type holds
            Operator::Pow => match &*b.right {
                Expr::NumberLiteral(n) if matches!(n.value, Number::Int(_)) => {
                    Ok((format!("PyPow({}, {r})", self.int(cx, &b.left)?), Type::Int))
                }
                _ => Err(self.unsupported(cx, e, "** takes a non-negative integer, as in x ** 2: a negative power is a float")),
            },
            Operator::BitOr if is_set(&lt) => Ok((format!("({l} \\cup {r})"), join(lt, rt))),
            Operator::BitOr if is_dict(&lt) => Ok((format!("({r} @@ {l})"), join(lt, rt))),
            Operator::BitAnd if is_set(&lt) => Ok((format!("({l} \\cap {r})"), lt)),
            Operator::BitXor if is_set(&lt) => Ok((format!("(({l} \\ {r}) \\cup ({r} \\ {l}))"), join(lt, rt))),
            Operator::Div => Err(self.unsupported(cx, e, "/ gives a float: use //")),
            _ => Err(self.unsupported(cx, e, format!("{} is not supported here", b.op.as_str()))),
        }
    }

    fn boolop(&self, cx: &Cx, b: &ast::ExprBoolOp) -> Result<(String, Type)> {
        let part = |v: &Expr| match self.chosen(cx, v, true)? {
            Some(t) => Ok((t, Type::Bool)),
            None => self.expr(cx, v),
        };
        let parts: Vec<(String, Type)> = b.values.iter().map(part).collect::<Result<_>>()?;
        if parts.iter().all(|(_, t)| is_bool(t) || any(t)) && (b.op == BoolOp::And || cx.temporal || cx.chooses) {
            let op = if b.op == BoolOp::And { " /\\ " } else { " \\/ " };
            return Ok((format!("({})", parts.iter().map(|p| p.0.as_str()).collect::<Vec<_>>().join(op)), Type::Bool));
        }
        // an operand, as Python gives one
        let mut it = parts.into_iter().rev();
        let (mut acc, mut ty) = it.next().unwrap();
        for ((t, tt), v) in it.zip(b.values.iter().rev().skip(1)) {
            let test = self.test(cx, v, &t, &tt)?;
            acc = if b.op == BoolOp::And { format!("(IF {test} THEN {acc} ELSE {t})") } else { format!("(IF {test} THEN {t} ELSE {acc})") };
            ty = join(ty, tt);
        }
        Ok((acc, ty))
    }

    fn compare(&self, cx: &Cx, c: &ast::ExprCompare) -> Result<(String, Type)> {
        let mut parts = Vec::new();
        let mut left = &c.operands[0];
        for (op, right) in c.ops.iter().zip(c.comparators().iter()) {
            parts.push(self.compare1(cx, left, *op, right)?);
            left = right;
        }
        Ok((if parts.len() == 1 { parts.pop().unwrap() } else { format!("({})", parts.join(" /\\ ")) }, Type::Bool))
    }

    fn compare1(&self, cx: &Cx, l: &Expr, op: CmpOp, r: &Expr) -> Result<String> {
        // identity is equality only for the singletons (None, True, False, Enum)
        let singleton = |e: &Expr| matches!(e, Expr::NoneLiteral(_) | Expr::BooleanLiteral(_));
        let (a, at) = self.expr(cx, l)?;
        let (b, bt) = self.expr(cx, r)?;
        let is_enum_singleton = |t: &Type| {
            let ps = parts(t);
            !ps.is_empty()
                && ps.iter().any(|p| matches!(p.bare(), Type::Enum(_)))
                && ps.iter().all(|p| matches!(p.bare(), Type::Enum(_) | Type::None))
        };
        if matches!(op, CmpOp::Is | CmpOp::IsNot) && !singleton(l) && !singleton(r) && !is_enum_singleton(&at) && !is_enum_singleton(&bt) {
            return Err(self.unsupported(cx, r, "is compares with None, True or False only; use =="));
        }
        let scalars = (is_bool(&at) && is_int(&bt)) || (is_int(&at) && is_bool(&bt));
        let (a, b) = if scalars { (self.int(cx, l)?, self.int(cx, r)?) } else { (a, b) };
        if matches!(at.bare(), Type::Values(_)) || matches!(bt.bare(), Type::Values(_)) && !matches!(op, CmpOp::In | CmpOp::NotIn) {
            return Err(self.unsupported(cx, r, "a dict's values() compared: Python holds it equal only to itself"));
        }
        if matches!(op, CmpOp::In | CmpOp::NotIn) {
            match bt.bare() {
                Type::Set { elem, .. } | Type::Dict(elem, _) => self.key(cx, r, elem, &at)?,
                Type::Seq { elem, .. } | Type::Values(elem) => self.comparable(cx, r, elem, &at)?,
                Type::Record(_) if self.namedtuple(cx, &bt).is_some() => {
                    self.comparable(cx, r, &self.namedtuple_elem(cx, &bt).unwrap_or(ANY), &at)?;
                }
                _ if any(&bt) => {}
                _ => return Err(self.unsupported(cx, r, "in takes a collection")),
            }
        } else if !scalars
            && !(matches!(op, CmpOp::Eq | CmpOp::NotEq | CmpOp::Is | CmpOp::IsNot) && never_equal_with(self.program, &cx.path, &at, &bt))
        {
            self.comparable(cx, r, &at, &bt)?;
        }
        let neq = never_equal_with(self.program, &cx.path, &at, &bt);
        Ok(match op {
            // where == chooses a state, it binds the variable it compares
            CmpOp::Eq | CmpOp::Is if cx.chooses && neq => {
                return Err(self.unsupported(cx, r, "an == of values never equal, where it chooses a state"));
            }
            // unequal by type, once both are evaluated, as Python does
            CmpOp::Eq | CmpOp::Is if neq => format!("Strict(<<{a}, {b}>>, FALSE)"),
            CmpOp::NotEq | CmpOp::IsNot if neq => format!("Strict(<<{a}, {b}>>, TRUE)"),
            CmpOp::Eq | CmpOp::Is => format!("({a} = {b})"),
            CmpOp::NotEq | CmpOp::IsNot => format!("({a} # {b})"),
            CmpOp::Lt | CmpOp::LtE | CmpOp::Gt | CmpOp::GtE if is_set(&at) || is_set(&bt) => {
                if !(is_set(&at) && (is_set(&bt) || any(&bt)) || any(&at)) {
                    return Err(self.unsupported(cx, r, "a set ordered with a value not a set"));
                }
                let (x, y) = if matches!(op, CmpOp::Lt | CmpOp::LtE) { (&a, &b) } else { (&b, &a) };
                if matches!(op, CmpOp::LtE | CmpOp::GtE) {
                    format!("({x} \\subseteq {y})")
                } else {
                    format!("({x} \\subseteq {y} /\\ {x} # {y})")
                }
            }
            CmpOp::Lt | CmpOp::LtE | CmpOp::Gt | CmpOp::GtE => {
                for (e, t) in [(l, &at), (r, &bt)] {
                    if !(is_int(t) || is_bool(t) || any(t)) {
                        return Err(self.unsupported(cx, e, "only integers and sets are ordered here"));
                    }
                }
                // False < True, as 0 < 1
                let (a, b) = if is_bool(&at) || is_bool(&bt) { (self.int(cx, l)?, self.int(cx, r)?) } else { (a, b) };
                let o = match op {
                    CmpOp::Lt => "<",
                    CmpOp::LtE => "<=",
                    CmpOp::Gt => ">",
                    _ => ">=",
                };
                format!("({a} {o} {b})")
            }
            CmpOp::In | CmpOp::NotIn => {
                // a state's field (or primed field) reads with no failure: then a set,
                // which TLC enumerates, as Init's s.hr in range(1, 13) and Action's prime(s.x) in (...) must be
                let field = is_field(l) || self.primed_field(cx, l);
                let t = match bt.bare() {
                    Type::Seq { .. } if field => format!("({a} \\in PyElems({b}))"),
                    Type::Seq { .. } => format!("PyIn({a}, {b})"),
                    Type::Record(_) if self.namedtuple(cx, &bt).is_some() && field => format!("({a} \\in PyElems({b}))"),
                    Type::Record(_) if self.namedtuple(cx, &bt).is_some() => format!("PyIn({a}, {b})"),
                    Type::Dict(..) => format!("({a} \\in DOMAIN {b})"),
                    Type::Values(_) => format!("({a} \\in PyValues({b}))"),
                    _ => format!("({a} \\in {b})"),
                };
                if op == CmpOp::In { t } else { format!("~{t}") }
            }
        })
    }

    fn subscript(&self, cx: &Cx, e: &Expr, s: &ast::ExprSubscript) -> Result<(String, Type)> {
        let (v, vt) = self.expr(cx, &s.value)?;
        if let Expr::Slice(sl) = &*s.slice {
            if sl.step.is_some() {
                return Err(self.unsupported(
                    cx,
                    e,
                    "a slice with a step is not supported: build it with a comprehension over range(start, stop, step)",
                ));
            }
            let lo = match &sl.lower {
                Some(x) => self.int(cx, x)?,
                None => "0".into(),
            };
            let hi = match &sl.upper {
                Some(x) => self.int(cx, x)?,
                None => format!("Len({v})"),
            };
            if let Some(et) = self.namedtuple_elem(cx, &vt) {
                return Ok((format!("PySlice({v}, {lo}, {hi})"), Type::Seq { elem: Box::new(et), list: false }));
            }
            if !(is_seq(&vt) || any(&vt)) {
                return Err(self.unsupported(cx, e, "only sequences are sliced"));
            }
            return Ok((format!("PySlice({v}, {lo}, {hi})"), vt));
        }
        if let Some(rec) = self.namedtuple(cx, &vt) {
            let ix = self.int(cx, &s.slice)?;
            let ty = const_int(&s.slice)
                .and_then(|k| {
                    let len = rec.fields.len() as i64;
                    let norm = if k < 0 { k + len } else { k };
                    if norm >= 0 && norm < len { rec.fields.get(norm as usize).map(|f| f.ty.clone()) } else { None }
                })
                .unwrap_or_else(|| self.namedtuple_elem(cx, &vt).unwrap_or(ANY));
            return Ok((format!("PyIx({v}, {ix})"), ty));
        }
        match vt.bare() {
            Type::Seq { elem, .. } => Ok((format!("PyIx({v}, {})", self.int(cx, &s.slice)?), (**elem).clone())),
            Type::Dict(key, val) => {
                let (k, kt) = self.expr(cx, &s.slice)?;
                self.key(cx, e, key, &kt)?;
                Ok((format!("PyKey({v}, {k})"), (**val).clone()))
            }
            _ if any(&vt) => Ok((format!("PyIx({v}, {})", self.int(cx, &s.slice)?), ANY)),
            _ => Err(self.unsupported(cx, e, "only sequences and dicts are subscripted")),
        }
    }

    fn comprehension(&self, cx: &Cx, e: &Expr, elt: &Expr, gens: &[ast::Comprehension], kind: &str) -> Result<(String, Type)> {
        let Some((g, rest)) = gens.split_first() else {
            return Err(self.unsupported(cx, e, "a comprehension needs at least one for"));
        };
        let Expr::Name(v) = &g.target else { return Err(self.unsupported(cx, e, "a comprehension binds one name")) };
        let (src, st) = self.expr(cx, &g.iter)?;
        let et = self.elem_of(cx, &st).unwrap_or(ANY);
        let var = self.fresh(&format!("b_{}_", v.id));
        let inner = cx.bind(&v.id, var.clone(), et);
        if kind == "set" || is_set(&st) {
            if kind != "set" {
                return Err(self.unsupported(cx, e, "a sequence built from a set has no order: build a set"));
            }
            let mut set = self.as_set(cx, &g.iter, &src, &st)?;
            for f in &g.ifs {
                set = format!("{{{var} \\in {set} : {}}}", self.truth(&inner, f)?);
            }
            if rest.is_empty() {
                let (body, bt) = self.expr(&inner, elt)?;
                self.keys(cx, elt, &bt)?;
                return Ok((format!("{{{body} : {var} \\in {set}}}"), Type::Set { elem: Box::new(bt), frozen: false }));
            }
            let (nested, nt) = self.comprehension(&inner, e, elt, rest, "set")?;
            return Ok((format!("UNION {{{nested} : {var} \\in {set}}}"), nt));
        }
        let mut seq = self.as_seq(cx, &g.iter, &src, &st)?;
        for f in &g.ifs {
            seq = format!("SelectSeq({seq}, LAMBDA {var} : {})", self.truth(&inner, f)?);
        }
        // TLA⁺ binds no name twice in one scope: each comprehension its own
        let (q, k) = (self.fresh("q"), self.fresh("k"));
        if rest.is_empty() {
            let (body, bt) = self.expr(&inner, elt)?;
            return Ok((
                format!("LET {q} == {seq} IN [{k} \\in 1..Len({q}) |-> LET {var} == {q}[{k}] IN {body}]"),
                Type::Seq { elem: Box::new(bt), list: kind == "list" },
            ));
        }
        let (nested, nt) = self.comprehension(&inner, e, elt, rest, kind)?;
        Ok((format!("LET {q} == {seq} IN PyConcat([{k} \\in 1..Len({q}) |-> LET {var} == {q}[{k}] IN {nested}])"), nt))
    }

    /// `all(...)`, `any(...)` and `sum(...)` over a generator: a quantifier
    /// or a sum, never a sequence.
    fn quantify(&self, cx: &Cx, e: &Expr, arg: &Expr, q: &str) -> Result<(String, Type)> {
        let (elt, gens) = match arg {
            Expr::Generator(g) => (&*g.elt, &g.generators),
            Expr::ListComp(g) => (&*g.elt, &g.generators),
            other => {
                let (t, ty) = self.expr(cx, other)?;
                let set = self.as_set(cx, other, &t, &ty)?;
                let x = self.fresh("x");
                let holds = self.test(cx, other, &x, &self.elem_of(cx, &ty).unwrap_or(ANY))?;
                return Ok(match q {
                    "\\A" => (format!("(\\A {x} \\in {set} : {holds})"), Type::Bool),
                    "\\E" => (format!("(\\E {x} \\in {set} : {holds})"), Type::Bool),
                    _ if matches!(ty.bare(), Type::Values(_)) => {
                        (format!("PySum({})", self.numbers(cx, other, &format!("PyBag({t})"), &ty)?), Type::Int)
                    }
                    // a sum has no order: of a set, of a dict's keys; True is 1
                    _ if is_set(&ty) || is_dict(&ty) => match self.elem_of(cx, &ty).unwrap_or(ANY).bare() {
                        Type::Bool => (format!("Cardinality({{{x} \\in {set} : {x}}})"), Type::Int),
                        Type::Union(ps) if ps.iter().any(is_bool) => {
                            return Err(self.unsupported(cx, other, "a sum of bools and integers: write int(b) for each bool"));
                        }
                        e if is_int(e) || any(e) => (format!("PySumSet({set})"), Type::Int),
                        _ => return Err(self.unsupported(cx, other, "a sum of values not numbers")),
                    },
                    _ => (format!("PySum({})", self.numbers(cx, other, &self.as_seq(cx, other, &t, &ty)?, &ty)?), Type::Int),
                });
            }
        };
        if q == "sum" {
            let (t, ty) = self.comprehension(cx, e, elt, gens, "tuple")?;
            return Ok((format!("PySum({})", self.numbers(cx, e, &t, &ty)?), Type::Int));
        }
        let mut text = String::new();
        let mut inner = cx.clone();
        let mut closes = 0;
        for g in gens.iter() {
            let Expr::Name(v) = &g.target else { return Err(self.unsupported(cx, e, "a comprehension binds one name")) };
            let (src, st) = self.expr(&inner, &g.iter)?;
            let var = self.fresh(&format!("b_{}_", v.id));
            let set = self.as_set(&inner, &g.iter, &src, &st)?;
            inner = inner.bind(&v.id, var.clone(), self.elem_of(&inner, &st).unwrap_or(ANY));
            text.push_str(&format!("({q} {var} \\in {set} : "));
            closes += 1;
            for f in &g.ifs {
                let c = self.truth(&inner, f)?;
                text.push_str(&if q == "\\A" { format!("({c}) => ") } else { format!("({c}) /\\ ") });
            }
        }
        let body = if cx.temporal { self.expr(&inner, elt)?.0 } else { self.truth(&inner, elt)? };
        text.push_str(&body);
        text.push_str(&")".repeat(closes));
        Ok((text, Type::Bool))
    }

    fn call(&self, cx: &Cx, e: &Expr, c: &ast::ExprCall) -> Result<(String, Type)> {
        if let Expr::Name(n) = &*c.func
            && !cx.bound.iter().any(|b| b.0 == n.id.as_str())
            && !cx.assigned.iter().any(|a| a == n.id.as_str())
            && self.program.record(&cx.path, n.id.as_str()).is_some()
        {
            return self.record_call(cx, e, n.id.as_str(), &c.arguments);
        }
        let args = &c.arguments.args;
        if !c.arguments.keywords.is_empty() {
            return Err(self.unsupported(cx, e, "keyword arguments are not supported here"));
        }
        match &*c.func {
            Expr::Name(n) => {
                let n = n.id.as_str();
                if cx.bound.iter().any(|b| b.0 == n) || cx.assigned.iter().any(|a| a == n) {
                    return Err(self.unsupported(cx, e, format!("{n} is not callable")));
                }
                // temporal_typing's operators by the names a module gives them
                let n = match self.program.lib(&cx.path, n) {
                    Some(member) => member,
                    None if LIB.contains(&n) => {
                        return Err(crate::Error::User {
                            code: "unknown-name",
                            loc: self.program.locate(&cx.path, e.range().start().to_usize()),
                            message: format!("name {n} is not defined"),
                        });
                    }
                    None => n,
                };
                // a module's own name is what Python calls, though a builtin's
                if let Some(f) = self.function_named(cx, n) {
                    return self.function_call(cx, e, n, f, args);
                }
                if let Some(q) = self.program.external(&cx.path, n) {
                    return self.stood_for(cx, e, n, q, args);
                }
                if self.program.shadows(&cx.path, n) {
                    return Err(self.unsupported(cx, e, format!("a call to {n}, which the module binds, is not supported")));
                }
                self.builtin(cx, e, n, args)
            }
            Expr::Attribute(a) if self.is_state(cx, &a.value) => {
                let spec = cx.spec.expect("a state has a specification");
                let name = a.attr.id.as_str();
                if let Some(op) = spec.operators.iter().find(|o| o.name == name && !o.property) {
                    if cx.constant {
                        return Err(crate::Error::User {
                            code: "level-error",
                            loc: self.program.locate(&cx.path, e.range().start().to_usize()),
                            message: format!("Assume is about constants only, not state operator {name}"),
                        });
                    }
                    if op.params.len() != args.len() {
                        return Err(crate::Error::User {
                            code: "bad-arity",
                            loc: self.program.locate(&cx.path, e.range().start().to_usize()),
                            message: format!("{name} takes {} arguments", op.params.len()),
                        });
                    }
                    if op.keyword_only {
                        return Err(self.unsupported(cx, e, format!("{name}: keyword-only parameters are not supported")));
                    }
                    self.callable(cx, e, name, &op.body)?;
                    if op.inferred_return || op.params.iter().any(|p| any(&p.ty)) {
                        let mut parts = vec![self.state_record(cx)];
                        let mut arg_types = Vec::with_capacity(args.len());
                        for (x, p) in args.iter().zip(&op.params) {
                            let (t, ty) = self.expr(cx, x)?;
                            if !any(&p.ty) && not_of(self.program, &cx.path, &p.ty, &ty) {
                                return Err(self.unsupported(
                                    cx,
                                    x,
                                    format!("an argument not of the declared type of {name}'s parameter {}", p.name),
                                ));
                            }
                            parts.push(t);
                            arg_types.push(ty);
                        }
                        let (tla_name, ret_ty) = self.specialize_operator(cx, e, spec, op, &arg_types)?;
                        return Ok((format!("{tla_name}({})", parts.join(", ")), ret_ty));
                    }
                    let mut parts = vec![self.state_record(cx)];
                    for x in args {
                        parts.push(self.expr(cx, x)?.0);
                    }
                    return Ok((format!("P_{name}({})", parts.join(", ")), op.returns.clone()));
                }
                if spec.actions.iter().any(|x| x.name == name) {
                    return Err(crate::Error::User {
                        code: "misplaced-clause",
                        loc: self.program.locate(&cx.path, e.range().start().to_usize()),
                        message: format!("{name} is an action: call it inside enabled, weak_fairness or strong_fairness"),
                    });
                }
                Err(self.unsupported(cx, e, format!("{name} is no operator of {}", spec.name)))
            }
            Expr::Attribute(a) => match self.module_call(cx, e, a, args) {
                Some(r) => r,
                None => self.method(cx, e, a, args),
            },
            _ => Err(self.unsupported(cx, e, "this call is not supported")),
        }
    }

    /// An action called inside `enabled` or a fairness: its operator applied.
    fn action_call(&self, cx: &Cx, e: &Expr) -> Result<String> {
        let Expr::Call(c) = e else { return Err(self.unsupported(cx, e, "an action call is expected here")) };
        let Expr::Attribute(a) = &*c.func else { return Err(self.unsupported(cx, e, "an action call is expected here")) };
        let spec = cx.spec.expect("a state has a specification");
        let Some(action) = spec.actions.iter().find(|x| x.name == a.attr.id.as_str()) else {
            return Err(self.unsupported(cx, e, format!("{} is no action of {}", a.attr.id, spec.name)));
        };
        // some call of it: its step in `Next`
        if matches!(&c.arguments.args[..], [Expr::Name(n)] if n.id.as_str() == tanny_frontend::SOME) {
            return Ok(format!("Step_{}", action.name));
        }
        if action.params.len() != c.arguments.args.len() {
            return Err(crate::Error::User {
                code: "bad-arity",
                loc: self.program.locate(&cx.path, e.range().start().to_usize()),
                message: format!("{} takes {} arguments", action.name, action.params.len()),
            });
        }
        let args = c.arguments.args.iter().map(|x| self.expr(cx, x).map(|r| r.0)).collect::<Result<Vec<_>>>()?;
        Ok(if args.is_empty() { format!("A_{}", action.name) } else { format!("A_{}({})", action.name, args.join(", ")) })
    }

    fn builtin(&self, cx: &Cx, e: &Expr, n: &str, args: &[Expr]) -> Result<(String, Type)> {
        let arity = |k: usize| -> Result<()> {
            if args.len() == k {
                Ok(())
            } else {
                Err(crate::Error::User {
                    code: "bad-arity",
                    loc: self.program.locate(&cx.path, e.range().start().to_usize()),
                    message: format!("{n} takes {k} argument{}", if k == 1 { "" } else { "s" }),
                })
            }
        };
        let temporal = |this: &Self| -> Result<String> {
            if let Some(outer) = cx.within {
                return Err(crate::Error::User {
                    code: "level-error",
                    loc: this.program.locate(&cx.path, e.range().start().to_usize()),
                    message: format!("{n} inside {outer}: its argument is a state expression, not a temporal one"),
                });
            }
            if !cx.temporal {
                return Err(crate::Error::User {
                    code: "level-error",
                    loc: this.program.locate(&cx.path, e.range().start().to_usize()),
                    message: format!("{n} belongs in a Property or Fairness clause"),
                });
            }
            Ok(String::new())
        };
        if matches!(n, "prime" | "unchanged" | "enabled" | "choose") && !matches!(cx.mode, Mode::Pred) {
            return Err(self.unsupported(cx, e, format!("{n} belongs in a predicate")));
        }
        if let (Some(outer), "prime" | "unchanged") = (cx.within, n) {
            return Err(crate::Error::User {
                code: "level-error",
                loc: self.program.locate(&cx.path, e.range().start().to_usize()),
                message: format!("{n} inside {outer}: its argument is a state expression, not a step"),
            });
        }
        if matches!(n, "prime" | "unchanged") && !cx.step {
            return Err(crate::Error::User {
                code: "level-error",
                loc: self.program.locate(&cx.path, e.range().start().to_usize()),
                message: format!("{n} belongs in an Action, ActionInvariant, Ensures or action_constraint"),
            });
        }
        match n {
            "prime" => {
                arity(1)?;
                let mut p = cx.clone();
                p.primed = true;
                p.within = Some("prime");
                self.expr(&p, &args[0])
            }
            "unchanged" => {
                let mut inner = cx.clone();
                inner.within = Some("unchanged");
                let vs = args.iter().map(|a| self.expr(&inner, a).map(|r| r.0)).collect::<Result<Vec<_>>>()?;
                Ok((format!("UNCHANGED <<{}>>", vs.join(", ")), Type::Bool))
            }
            "enabled" => {
                arity(1)?;
                if cx.constant {
                    return Err(crate::Error::User {
                        code: "level-error",
                        loc: self.program.locate(&cx.path, e.range().start().to_usize()),
                        message: "enabled belongs in a state, step or temporal predicate".into(),
                    });
                }
                let mut inner = cx.clone();
                inner.primed = false;
                let call = self.action_call(&inner, &args[0])?;
                Ok((if cx.primed { format!("(ENABLED {call})'") } else { format!("(ENABLED {call})") }, Type::Bool))
            }
            "implies" => {
                arity(2)?;
                Ok((format!("({} => {})", self.truth(cx, &args[0])?, self.truth(cx, &args[1])?), Type::Bool))
            }
            "choose" => {
                if args.is_empty() || args.len() > 2 {
                    return Err(crate::Error::User {
                        code: "bad-arity",
                        loc: self.program.locate(&cx.path, e.range().start().to_usize()),
                        message: "choose takes 1 or 2 arguments".into(),
                    });
                }
                let (src, st) = self.expr(cx, &args[0])?;
                let set = self.as_set(cx, &args[0], &src, &st)?;
                let et = self.elem_of(cx, &st).unwrap_or(ANY);
                let (svar, xvar) = (self.fresh("cs"), self.fresh("cx"));
                if args.len() == 1 {
                    return Ok((
                        format!(
                            "(LET {svar} == {set} IN IF {svar} # {{}} THEN CHOOSE {xvar} \\in {svar} : TRUE ELSE PyFail(\"choose found no element\"))"
                        ),
                        et,
                    ));
                }
                let Expr::Lambda(l) = &args[1] else {
                    return Err(self.unsupported(cx, &args[1], "choose's predicate must be a lambda"));
                };
                let Some(params) = &l.parameters else {
                    return Err(self.unsupported(cx, &args[1], "choose's lambda takes one parameter"));
                };
                if params.args.len() != 1 {
                    return Err(self.unsupported(cx, &args[1], "choose's lambda takes one parameter"));
                }
                let pname = params.args[0].parameter.name.id.as_str();
                let inner = cx.bind(pname, xvar.clone(), et.clone());
                let pred = self.truth(&inner, &l.body)?;
                Ok((
                    format!(
                        "(LET {svar} == {set} IN IF \\E {xvar} \\in {svar} : {pred} THEN CHOOSE {xvar} \\in {svar} : {pred} ELSE PyFail(\"choose found no element\"))"
                    ),
                    et,
                ))
            }
            "always" => {
                arity(1)?;
                temporal(self)?;
                let body = self.truth(cx, &args[0])?;
                // wrap constant literals so Manyan keeps the enclosing Prop_<name> instead of naming it FALSE
                let body = if matches!(&args[0], Expr::BooleanLiteral(_)) { format!("Strict(vars, {body})") } else { body };
                Ok((format!("[]({body})"), Type::Bool))
            }
            "eventually" => {
                arity(1)?;
                temporal(self)?;
                Ok((format!("<>({})", self.truth(cx, &args[0])?), Type::Bool))
            }
            "leads_to" => {
                arity(2)?;
                temporal(self)?;
                let p = self.truth(cx, &args[0])?;
                // under a quantifier, `p` has a free name
                if cx.bound.is_empty() {
                    self.leads.borrow_mut().push(p.clone());
                }
                Ok((format!("(({p}) ~> ({}))", self.truth(cx, &args[1])?), Type::Bool))
            }
            "weak_fairness" | "strong_fairness" => {
                arity(1)?;
                if !cx.fairness {
                    return Err(crate::Error::User {
                        code: "misplaced-clause",
                        loc: self.program.locate(&cx.path, e.range().start().to_usize()),
                        message: format!("{n} belongs in a Fairness clause"),
                    });
                }
                // fairness forces a step that changes state, so it would force the value of a call
                // that does, which the function need never return: a PASS of a liveness property
                if let Expr::Call(c) = &args[0]
                    && let Expr::Attribute(a) = &*c.func
                    && self.contracted.borrow().contains(a.attr.id.as_str())
                {
                    let what = format!(
                        "{n} of {}, which calls a function by its contract: fairness would make the function return the value that changes state",
                        a.attr.id
                    );
                    return Err(self.unsupported(cx, e, what));
                }
                let op = if n == "weak_fairness" { "WF" } else { "SF" };
                Ok((format!("{op}_vars({})", self.action_call(cx, &args[0])?), Type::Bool))
            }
            "len" => {
                arity(1)?;
                let (t, ty) = self.expr(cx, &args[0])?;
                Ok((
                    match ty.bare() {
                        Type::Set { .. } => format!("Cardinality({t})"),
                        Type::Dict(..) | Type::Values(_) => format!("Cardinality(DOMAIN {t})"),
                        Type::Seq { .. } | Type::Str => format!("Len({t})"),
                        Type::Record(_) if self.namedtuple(cx, &ty).is_some() => format!("Len({t})"),
                        _ if any(&ty) => format!("Len({t})"),
                        _ => return Err(self.unsupported(cx, &args[0], "len of a value not a collection")),
                    },
                    Type::Int,
                ))
            }
            "abs" => {
                arity(1)?;
                Ok((format!("PyAbs({})", self.int(cx, &args[0])?), Type::Int))
            }
            "min" | "max" => match args {
                [x] => {
                    let (t, ty) = self.expr(cx, x)?;
                    self.ordered(cx, x, &ty)?;
                    let set = self.as_set(cx, x, &t, &ty)?;
                    Ok((format!("Py{}Set({set})", if n == "min" { "Min" } else { "Max" }), self.elem_of(cx, &ty).unwrap_or(Type::Int)))
                }
                [_, ..] => {
                    let mut it = args.iter();
                    let mut acc = self.int(cx, it.next().unwrap())?;
                    for x in it {
                        acc = format!("Py{}2({acc}, {})", if n == "min" { "Min" } else { "Max" }, self.int(cx, x)?);
                    }
                    Ok((acc, Type::Int))
                }
                [] => {
                    arity(1)?;
                    unreachable!()
                }
            },
            "sum" => {
                arity(1)?;
                self.quantify(cx, e, &args[0], "sum")
            }
            "all" => {
                arity(1)?;
                self.quantify(cx, e, &args[0], "\\A")
            }
            "any" => {
                arity(1)?;
                self.quantify(cx, e, &args[0], "\\E")
            }
            "range" => {
                let ints = args.iter().map(|a| self.int(cx, a)).collect::<Result<Vec<_>>>()?;
                let seq = Type::Seq { elem: Box::new(Type::Int), list: false };
                match ints.as_slice() {
                    [b] => Ok((format!("PyRange(0, {b})"), seq)),
                    [a, b] => Ok((format!("PyRange({a}, {b})"), seq)),
                    [a, b, c] => Ok((format!("PyRange3({a}, {b}, {c})"), seq)),
                    _ => Err(self.unsupported(cx, e, "range takes 1 to 3 arguments")),
                }
            }
            "tuple" | "list" => match args {
                [] => Ok(("<<>>".into(), Type::Seq { elem: Box::new(ANY), list: n == "list" })),
                [Expr::Generator(g)] => self.comprehension(cx, e, &g.elt, &g.generators, n),
                [x] => {
                    let (t, ty) = self.expr(cx, x)?;
                    Ok((
                        self.as_seq(cx, x, &t, &ty)?,
                        Type::Seq { elem: Box::new(self.elem_of(cx, &ty).unwrap_or(ANY)), list: n == "list" },
                    ))
                }
                _ => {
                    arity(1)?;
                    unreachable!()
                }
            },
            "set" | "frozenset" => match args {
                [] => Ok(("{}".into(), Type::Set { elem: Box::new(ANY), frozen: n == "frozenset" })),
                [Expr::Generator(g)] => {
                    let (t, ty) = self.comprehension(cx, e, &g.elt, &g.generators, "set")?;
                    Ok((t, Type::Set { elem: Box::new(self.elem_of(cx, &ty).unwrap_or(ANY)), frozen: n == "frozenset" }))
                }
                [x] => {
                    let (t, ty) = self.expr(cx, x)?;
                    let members = self.elem_of(cx, &ty).unwrap_or(ANY);
                    self.keys(cx, x, &members)?;
                    Ok((self.as_set(cx, x, &t, &ty)?, Type::Set { elem: Box::new(members), frozen: n == "frozenset" }))
                }
                _ => {
                    arity(1)?;
                    unreachable!()
                }
            },
            "dict" => match args {
                [] => Ok(("PyEmpty".into(), Type::Dict(Box::new(ANY), Box::new(ANY)))),
                [x] => {
                    let (t, ty) = self.expr(cx, x)?;
                    if !is_dict(&ty) {
                        return Err(self.unsupported(cx, e, "dict of a dict only"));
                    }
                    Ok((t, ty))
                }
                _ => {
                    arity(1)?;
                    unreachable!()
                }
            },
            "sorted" => {
                arity(1)?;
                let (t, ty) = self.expr(cx, &args[0])?;
                self.ordered(cx, &args[0], &ty)?;
                let text = match ty.bare() {
                    Type::Seq { .. } => format!("PySortSeq({t})"),
                    Type::Values(_) => format!("PySortSeq(PyBag({t}))"),
                    _ => format!("PySorted({})", self.as_set(cx, &args[0], &t, &ty)?),
                };
                Ok((text, Type::Seq { elem: Box::new(self.elem_of(cx, &ty).unwrap_or(ANY)), list: true }))
            }
            "reversed" => {
                arity(1)?;
                let (t, ty) = self.expr(cx, &args[0])?;
                let out_ty = match self.namedtuple_elem(cx, &ty) {
                    Some(et) => Type::Seq { elem: Box::new(et), list: false },
                    None => ty.clone(),
                };
                Ok((format!("PyReversed({})", self.as_seq(cx, &args[0], &t, &ty)?), out_ty))
            }
            "enumerate" => {
                arity(1)?;
                let (t, ty) = self.expr(cx, &args[0])?;
                let seq = self.as_seq(cx, &args[0], &t, &ty)?;
                let et = join(Type::Int, self.elem_of(cx, &ty).unwrap_or(ANY));
                Ok((
                    format!("PyEnumerate({seq})"),
                    Type::Seq { elem: Box::new(Type::Seq { elem: Box::new(et), list: false }), list: false },
                ))
            }
            "zip" => {
                arity(2)?;
                let (ta, tya) = self.expr(cx, &args[0])?;
                let (tb, tyb) = self.expr(cx, &args[1])?;
                let sa = self.as_seq(cx, &args[0], &ta, &tya)?;
                let sb = self.as_seq(cx, &args[1], &tb, &tyb)?;
                let et = join(self.elem_of(cx, &tya).unwrap_or(ANY), self.elem_of(cx, &tyb).unwrap_or(ANY));
                Ok((format!("PyZip({sa}, {sb})"), Type::Seq { elem: Box::new(Type::Seq { elem: Box::new(et), list: false }), list: false }))
            }
            _ => {
                if let Some((text, ty)) = self.model_value_call(cx, n, args)? {
                    return Ok((text, ty));
                }
                Err(self.unsupported(cx, e, format!("a call to {n} is not supported")))
            }
        }
    }

    /// A call to the module-level function `f`, by the name `n`.
    fn function_call(&self, cx: &Cx, e: &Expr, n: &str, f: &tanny_frontend::Function, args: &[Expr]) -> Result<(String, Type)> {
        if let Some((at, why)) = &f.refused {
            return Err(crate::Error::User {
                code: "unsupported",
                loc: self.program.locate(&cx.path, e.range().start().to_usize()),
                message: format!("{n}'s {why}, at line {}", at.line),
            });
        }
        if f.params.len() != args.len() {
            return Err(crate::Error::User {
                code: "bad-arity",
                loc: self.program.locate(&cx.path, e.range().start().to_usize()),
                message: format!("{n} takes {} arguments", f.params.len()),
            });
        }
        // a function of another module whose body tanny cannot read:
        // in an action's body, its contract, trusted, stands for it
        let here = self.program.modules.iter().find(|m| m.0 == cx.path).map(|m| m.1.as_str());
        let unread = if !f.opaque
            && !self.model.by_contract.contains(&f.qualname)
            && cx.by_contract.is_some()
            && !(f.requires.is_empty() && f.ensures.is_empty())
            && f.qualname.rsplit_once('.').map(|(m, _)| m) != here
        {
            self.unreadable(f)
        } else {
            None
        };
        if let Some(why) = unread {
            let Some((action, true)) = &cx.by_contract else {
                let message = format!(
                    "{n} is called by its contract, as tanny cannot read its body ({why}), which a loop or comprehension does not take: call it once, outside it"
                );
                return Err(self.unsupported(cx, e, message));
            };
            let key = format!("{}.return", f.name);
            if !self.model.domains.iter().any(|(k, _)| k == &key) {
                return Err(crate::Error::User {
                    code: "missing-domain",
                    loc: self.model.loc.clone(),
                    message: format!(
                        "{key} has no domain: give one for the type of its result, as {n} is called by its contract where tanny cannot read its body ({why})"
                    ),
                });
            }
            let parts = self.arguments(cx, f, args)?;
            return Ok((self.by_contract(f, e, action, parts)?, f.returns.clone()));
        }
        if f.opaque || self.model.by_contract.contains(&f.qualname) {
            match &cx.by_contract {
                Some((action, true)) => {
                    let parts = self.arguments(cx, f, args)?;
                    return Ok((self.by_contract(f, e, action, parts)?, f.returns.clone()));
                }
                Some((_, false)) => {
                    let message =
                        format!("{n} is called by its contract, which a loop or comprehension does not take: call it once, outside it");
                    return Err(self.unsupported(cx, e, message));
                }
                None if f.opaque => {
                    let message = format!("{n} is opaque: an opaque function is called only from an action's body");
                    return Err(self.unsupported(cx, e, message));
                }
                None => {}
            }
        }
        self.callable(cx, e, n, &f.body)?;
        if f.inferred_return || f.params.iter().any(|p| any(&p.ty)) {
            let mut arg_tlas = Vec::with_capacity(args.len());
            let mut arg_types = Vec::with_capacity(args.len());
            for (x, p) in args.iter().zip(&f.params) {
                let (t, ty) = self.expr(cx, x)?;
                if !any(&p.ty) && not_of(self.program, &cx.path, &p.ty, &ty) {
                    return Err(self.unsupported(
                        cx,
                        x,
                        format!("an argument not of the declared type of {}'s parameter {}", f.name, p.name),
                    ));
                }
                arg_tlas.push(t);
                arg_types.push(ty);
            }
            let (tla_name, ret_ty) = self.specialize_function(cx, e, f, &arg_types)?;
            let call = if arg_tlas.is_empty() { tla_name } else { format!("{tla_name}({})", arg_tlas.join(", ")) };
            return Ok((call, ret_ty));
        }
        let parts = self.arguments(cx, f, args)?;
        self.need_function(f);
        // TLA⁺ calls a definition of no parameters by its name alone
        let call = if parts.is_empty() { crate::fn_name(f) } else { format!("{}({})", crate::fn_name(f), parts.join(", ")) };
        Ok((call, f.returns.clone()))
    }

    /// Each argument of a call to `f`, of its parameter's declared type:
    /// Python fails only where the value is used, Manyan wherever it is.
    fn arguments(&self, cx: &Cx, f: &tanny_frontend::Function, args: &[Expr]) -> Result<Vec<String>> {
        let each = |(a, p): (&Expr, &tanny_frontend::Param)| {
            let (t, ty) = self.expr(cx, a)?;
            if not_of(self.program, &cx.path, &p.ty, &ty) {
                return Err(self.unsupported(cx, a, format!("an argument not of the declared type of {}'s parameter {}", f.name, p.name)));
            }
            Ok(t)
        };
        args.iter().zip(&f.params).map(each).collect()
    }

    /// A call to `q`, a function of a module tanny does not read, by the
    /// name `n`: by the contract `Opaque(q)` gives it, in an action's body.
    fn stood_for(&self, cx: &Cx, e: &Expr, n: &str, q: &str, args: &[Expr]) -> Result<(String, Type)> {
        let Some(f) = self.program.stub(&cx.path, q) else {
            let message =
                format!("{q} is not read, and nothing says what it returns or changes: give it a stub, Annotated[R, Opaque({q})]");
            return Err(self.unsupported(cx, e, message));
        };
        if f.params.len() != args.len() {
            return Err(crate::Error::User {
                code: "bad-arity",
                loc: self.program.locate(&cx.path, e.range().start().to_usize()),
                message: format!("{n} takes {} arguments", f.params.len()),
            });
        }
        match &cx.by_contract {
            Some((action, true)) => {
                let parts = self.arguments(cx, f, args)?;
                Ok((self.by_contract(f, e, action, parts)?, f.returns.clone()))
            }
            Some((_, false)) => {
                let message = format!(
                    "{n} is called by {}'s contract, which a loop or comprehension does not take: call it once, outside it",
                    f.name
                );
                Err(self.unsupported(cx, e, message))
            }
            None => Err(self.unsupported(cx, e, format!("{n} is taken by {}'s contract, which only an action's body calls it by", f.name))),
        }
    }

    /// The qualified name of the function of a module tanny does not read that
    /// `func` names, as `os.path.exists` of `os.path.exists`.
    pub(crate) fn library_of(&self, cx: &Cx, func: &Expr) -> Option<String> {
        let mut names = Vec::new();
        let mut at = func;
        while let Expr::Attribute(a) = at {
            names.push(a.attr.id.as_str());
            at = &a.value;
        }
        let Expr::Name(root) = at else { return None };
        let root = root.id.as_str();
        if cx.bound.iter().any(|b| b.0 == root) || cx.assigned.iter().any(|l| l == root) {
            return None;
        }
        names.push(self.program.external(&cx.path, root)?);
        names.reverse();
        Some(names.join("."))
    }

    /// A call through a module's name, as `helpers.bump(n)` or
    /// `json.loads(text)`: None where `a` is no module's name but a value's.
    fn module_call(&self, cx: &Cx, e: &Expr, a: &ast::ExprAttribute, args: &[Expr]) -> Option<Result<(String, Type)>> {
        let mut names = vec![a.attr.id.as_str()];
        let mut at = &*a.value;
        while let Expr::Attribute(inner) = at {
            names.push(inner.attr.id.as_str());
            at = &inner.value;
        }
        let Expr::Name(root) = at else { return None };
        let root = root.id.as_str();
        if cx.bound.iter().any(|b| b.0 == root) || cx.assigned.iter().any(|l| l == root) {
            return None;
        }
        names.reverse();
        let shown = format!("{root}.{}", names.join("."));
        if let Some(module) = self.program.module_named(&cx.path, root) {
            let [name] = names.as_slice() else { return Some(Err(self.unsupported(cx, e, format!("{shown}() is not supported")))) };
            let f = self.program.function(&format!("{module}.{name}"))?;
            return Some(self.function_call(cx, e, &shown, f, args));
        }
        let q = self.program.external(&cx.path, root)?;
        Some(self.stood_for(cx, e, &shown, &format!("{q}.{}", names.join(".")), args))
    }

    fn record_call(&self, cx: &Cx, e: &Expr, name: &str, arguments: &ast::Arguments) -> Result<(String, Type)> {
        let rec = self.program.record(&cx.path, name).expect("checked");
        if arguments.args.iter().any(|a| matches!(a, Expr::Starred(_))) || arguments.keywords.iter().any(|k| k.arg.is_none()) {
            return Err(self.unsupported(cx, e, format!("{name}(...): *args and **kwargs are not supported")));
        }
        if arguments.args.len() > rec.fields.len() {
            return Err(crate::Error::User {
                code: "bad-arity",
                loc: self.program.locate(&cx.path, e.range().start().to_usize()),
                message: format!("{name} takes at most {} positional arguments", rec.fields.len()),
            });
        }
        let mut slots: Vec<Option<(String, Type)>> = vec![None; rec.fields.len()];
        for (i, a) in arguments.args.iter().enumerate() {
            let (t, ty) = self.expr(cx, a)?;
            self.of_type(cx, a, &rec.fields[i].ty, &ty)?;
            slots[i] = Some((t, ty));
        }
        for kw in &arguments.keywords {
            let kw_name = kw.arg.as_ref().unwrap().id.as_str();
            let Some(idx) = rec.fields.iter().position(|f| f.name == kw_name) else {
                return Err(crate::Error::User {
                    code: "unknown-name",
                    loc: self.program.locate(&cx.path, kw.range().start().to_usize()),
                    message: format!("{name} has no field {kw_name}"),
                });
            };
            if slots[idx].is_some() {
                return Err(self.unsupported(cx, kw, format!("{name} got multiple values for field {kw_name}")));
            }
            let (t, ty) = self.expr(cx, &kw.value)?;
            self.of_type(cx, &kw.value, &rec.fields[idx].ty, &ty)?;
            slots[idx] = Some((t, ty));
        }
        let mut vals = Vec::with_capacity(rec.fields.len());
        for (f, slot) in rec.fields.iter().zip(slots) {
            let val_tla = match slot {
                Some((t, _)) => t,
                None => match &f.value {
                    Some(v) => {
                        crate::model_values_in(v, &mut self.model_values.borrow_mut());
                        tla_value(v)
                    }
                    None => {
                        return Err(crate::Error::User {
                            code: "bad-arity",
                            loc: self.program.locate(&cx.path, e.range().start().to_usize()),
                            message: format!("{name} missing required field {}", f.name),
                        });
                    }
                },
            };
            vals.push((f.name.as_str(), val_tla));
        }
        if rec.is_tuple {
            let items: Vec<&str> = vals.iter().map(|(_, v)| v.as_str()).collect();
            Ok((format!("<<{}>>", items.join(", ")), Type::Record(name.to_string())))
        } else {
            let mut parts = vec![format!("t__ |-> \"{name}\"")];
            for (k, v) in vals {
                parts.push(format!("f_{k} |-> {v}"));
            }
            Ok((format!("[{}]", parts.join(", ")), Type::Record(name.to_string())))
        }
    }

    fn model_value_call(&self, _cx: &Cx, n: &str, args: &[Expr]) -> Result<Option<(String, Type)>> {
        if let [Expr::StringLiteral(s)] = args
            && self.program.sorts.iter().any(|s| s == n)
        {
            let v = tanny_frontend::Value::Model { sort: n.to_string(), name: s.value.to_str().to_string() };
            self.model_values.borrow_mut().insert((n.to_string(), s.value.to_str().to_string()));
            return Ok(Some((tla_value(&v), Type::Model(n.to_string()))));
        }
        Ok(None)
    }

    fn method(&self, cx: &Cx, e: &Expr, a: &ast::ExprAttribute, args: &[Expr]) -> Result<(String, Type)> {
        let (v, vt) = self.expr(cx, &a.value)?;
        let arg = |i: usize| -> Result<(String, Type)> {
            match args.get(i) {
                Some(x) => self.expr(cx, x),
                None => Err(crate::Error::User {
                    code: "bad-arity",
                    loc: self.program.locate(&cx.path, e.range().start().to_usize()),
                    message: format!("{} takes more arguments", a.attr.id),
                }),
            }
        };
        // the argument as a set, and the type of the receiver's members with its
        let set_of = |this: &Self, i: usize| -> Result<(String, Type)> {
            let (t, ty) = arg(i)?;
            let (mine, its) = (self.elem_of(cx, &vt).unwrap_or(ANY), self.elem_of(cx, &ty).unwrap_or(ANY));
            this.comparable(cx, &args[i], &mine, &its)?;
            this.keys(cx, &args[i], &its)?;
            let Type::Set { frozen, .. } = vt.bare() else { unreachable!("a set's method") };
            Ok((this.as_set(cx, &args[i], &t, &ty)?, Type::Set { elem: Box::new(join(mine, its)), frozen: *frozen }))
        };
        Ok(match (vt.bare(), a.attr.id.as_str()) {
            (Type::Set { .. }, "union") => {
                let (o, ty) = set_of(self, 0)?;
                (format!("({v} \\cup {o})"), ty)
            }
            (Type::Set { .. }, "intersection") => (format!("({v} \\cap {})", set_of(self, 0)?.0), vt),
            (Type::Set { .. }, "difference") => (format!("({v} \\ {})", set_of(self, 0)?.0), vt),
            (Type::Set { .. }, "symmetric_difference") => {
                let (o, ty) = set_of(self, 0)?;
                (format!("(({v} \\ {o}) \\cup ({o} \\ {v}))"), ty)
            }
            (Type::Set { .. }, "issubset") => (format!("({v} \\subseteq {})", set_of(self, 0)?.0), Type::Bool),
            (Type::Set { .. }, "issuperset") => (format!("({} \\subseteq {v})", set_of(self, 0)?.0), Type::Bool),
            (Type::Set { .. }, "isdisjoint") => (format!("({v} \\cap {} = {{}})", set_of(self, 0)?.0), Type::Bool),
            (Type::Set { .. } | Type::Seq { list: true, .. } | Type::Dict(..), "copy") => (v, vt),
            (Type::Dict(k, _), "keys") => (format!("DOMAIN {v}"), Type::Set { elem: k.clone(), frozen: false }),
            // the dict itself, its values counted by key
            (Type::Dict(_, val), "values") => (v, Type::Values(val.clone())),
            (Type::Dict(k, val), "items") => (
                format!("PyItems({v})"),
                Type::Set {
                    elem: Box::new(Type::Seq { elem: Box::new(join((**k).clone(), (**val).clone())), list: false }),
                    frozen: false,
                },
            ),
            (Type::Dict(key, val), "get") => {
                let (k, kt) = arg(0)?;
                self.key(cx, e, key, &kt)?;
                let (d, dt) = if args.len() > 1 { arg(1)? } else { ("None".into(), Type::None) };
                (format!("PyGet({v}, {k}, {d})"), join((**val).clone(), dt))
            }
            (Type::Seq { elem, .. }, m @ ("index" | "count")) => {
                let (x, xt) = arg(0)?;
                self.comparable(cx, e, elem, &xt)?;
                (format!("{}({v}, {x})", if m == "index" { "PyIndex" } else { "PyCount" }), Type::Int)
            }
            (Type::Record(_), m @ ("index" | "count")) if self.namedtuple(cx, &vt).is_some() => {
                // a field shadows the method, and calling its value raises TypeError
                if self.namedtuple(cx, &vt).is_some_and(|r| r.fields.iter().any(|f| f.name == m)) {
                    return Err(self.unsupported(cx, e, format!("call field {m} of a NamedTuple as a method")));
                }
                let (x, xt) = arg(0)?;
                self.comparable(cx, e, &self.namedtuple_elem(cx, &vt).unwrap_or(ANY), &xt)?;
                (format!("{}({v}, {x})", if m == "index" { "PyIndex" } else { "PyCount" }), Type::Int)
            }
            (_, m) => return Err(self.unsupported(cx, e, format!("method {m} is not supported here"))),
        })
    }
}

/// A value of `ty`, as a message names it.
fn a_value(ty: &Type) -> String {
    match ty.bare() {
        Type::Bool => "a bool".into(),
        Type::Int => "an int".into(),
        Type::Str => "a str".into(),
        Type::None => "None".into(),
        Type::Seq { list: true, .. } => "a list".into(),
        Type::Seq { .. } => "a tuple".into(),
        Type::Set { .. } => "a set".into(),
        Type::Dict(..) => "a dict".into(),
        Type::Model(n) | Type::Enum(n) => format!("a {n}"),
        Type::Record(n) => format!("a {n}"),
        _ => "a value of another type".into(),
    }
}

/// `s.x`: a state's field.
fn is_field(e: &Expr) -> bool {
    matches!(e, Expr::Attribute(attr) if matches!(&*attr.value, Expr::Name(_)))
}

/// Python's truth of a value of a type, if TLA⁺ can test it.
fn truthy_with(program: &tanny_frontend::Program, path: &std::path::Path, t: &str, ty: &Type) -> Option<String> {
    let always_truthy_record = |name: &str| program.record(path, name).is_some_and(|r| !r.is_tuple || !r.fields.is_empty());
    Some(match ty.bare() {
        Type::Bool => t.to_string(),
        Type::Int => format!("({t} # 0)"),
        Type::Seq { .. } => format!("({t} # <<>>)"),
        Type::Set { .. } => format!("({t} # {{}})"),
        Type::Dict(..) | Type::Values(_) => format!("(DOMAIN {t} # {{}})"),
        Type::None => "FALSE".into(),
        Type::Enum(_) => format!("Strict({t}, TRUE)"),
        Type::Record(name) if program.record(path, name).is_some_and(|r| r.is_tuple && r.fields.is_empty()) => {
            format!("Strict({t}, FALSE)")
        }
        Type::Record(_) => format!("Strict({t}, TRUE)"),
        Type::Str => format!("({t} # \"\")"),
        Type::Union(ps)
            if ps.iter().any(|p| matches!(p.bare(), Type::None))
                && ps.iter().all(|p| match p.bare() {
                    Type::None | Type::Model(_) | Type::Enum(_) | Type::Var(_) => true,
                    Type::Record(name) => always_truthy_record(name),
                    _ => false,
                }) =>
        {
            format!("({t} # None)")
        }
        _ if any(ty) => t.to_string(),
        Type::Union(_) => return None,
        _ => t.to_string(),
    })
}

/// The type of a value either of two types gives.
pub(crate) fn join(a: Type, b: Type) -> Type {
    if any(&a) {
        return b;
    }
    if any(&b) || a == b {
        return a;
    }
    match (a.bare().clone(), b.bare().clone()) {
        (Type::Seq { elem: x, list }, Type::Seq { elem: y, .. }) => Type::Seq { elem: Box::new(join(*x, *y)), list },
        (Type::Set { elem: x, frozen }, Type::Set { elem: y, .. }) => Type::Set { elem: Box::new(join(*x, *y)), frozen },
        (Type::Dict(k1, v1), Type::Dict(k2, v2)) => Type::Dict(Box::new(join(*k1, *k2)), Box::new(join(*v1, *v2))),
        (x, y) if x == y => x,
        (x, y) => Type::Union(vec![x, y]).flatten(),
    }
}

trait Flatten {
    fn flatten(self) -> Self;
}

impl Flatten for Type {
    fn flatten(self) -> Type {
        match self {
            Type::Union(ps) => {
                let mut out: Vec<Type> = Vec::new();
                for p in ps {
                    match p.flatten() {
                        Type::Union(qs) => {
                            for q in qs {
                                if !out.contains(&q) {
                                    out.push(q)
                                }
                            }
                        }
                        q => {
                            if !out.contains(&q) {
                                out.push(q)
                            }
                        }
                    }
                }
                Type::Union(out)
            }
            t => t,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seq(elem: Type, list: bool) -> Type {
        Type::Seq { elem: Box::new(elem), list }
    }
    fn set(elem: Type, frozen: bool) -> Type {
        Type::Set { elem: Box::new(elem), frozen }
    }
    fn dict(k: Type, v: Type) -> Type {
        Type::Dict(Box::new(k), Box::new(v))
    }
    fn union(ps: &[Type]) -> Type {
        Type::Union(ps.to_vec())
    }

    #[test]
    fn what_tla_cannot_compare() {
        use Type::{Bool, Int, None, Str};
        // TLA⁺ compares values of one kind; Python, any two
        for (a, b) in [
            (Int, Bool),
            (Int, Str),
            (seq(Int, false), seq(Bool, false)),
            (seq(seq(Int, true), false), seq(seq(Int, false), false)), // [1] inside, (1,) inside
            (set(Int, true), set(Str, false)),
            (dict(Int, Int), dict(Int, Bool)),
            (union(&[Int, Str]), Int),
        ] {
            assert!(clash(&a, &b) && clash(&b, &a), "{a:?} with {b:?}");
        }
        for (a, b) in [
            (Int, Int),
            (Int, None),
            (union(&[Int, None]), Int),
            (seq(Int, true), seq(Int, true)),
            (set(Int, true), set(Int, false)), // a set equals a frozenset of its members
            (dict(Str, Int), dict(Str, Int)),
            (ANY, Int),
            (ANY, Str),
        ] {
            assert!(!clash(&a, &b) && !clash(&b, &a), "{a:?} with {b:?}");
        }
    }

    #[test]
    fn what_python_hashes() {
        use Type::{Bool, Int, None, Str};
        for t in [Int, Bool, Str, None, seq(Int, false), set(Int, true), seq(set(Int, true), false), ANY] {
            assert!(hashable(&t), "{t:?}");
        }
        for t in [
            seq(Int, true),
            set(Int, false),
            dict(Int, Int),
            Type::Values(Box::new(Int)),
            seq(seq(Int, true), false), // a tuple holding a list
            union(&[Int, seq(Int, true)]),
        ] {
            assert!(!hashable(&t), "{t:?}");
        }
    }

    #[test]
    fn values_either_of_two_types_gives() {
        use Type::{Int, None, Str};
        assert_eq!(join(ANY, Int), Int);
        assert_eq!(join(Int, ANY), Int);
        assert_eq!(join(Int, Int), Int);
        assert_eq!(join(Int, None), union(&[Int, None]));
        assert_eq!(join(union(&[Int, None]), union(&[None, Str])), union(&[Int, None, Str]));
        assert_eq!(join(seq(Int, true), seq(Str, false)), seq(union(&[Int, Str]), true));
        // set | frozenset is a set, frozenset | set a frozenset: the left's
        assert_eq!(join(set(Int, false), set(Int, true)), set(Int, false));
        assert_eq!(join(set(Int, true), set(Int, false)), set(Int, true));
    }

    #[test]
    fn values_never_equal() {
        use Type::{Bool, Int, None, Str};
        // Python: True == 1, [1] != (1,), {} != set()
        assert!(!never_equal(&Int, &Bool));
        assert!(never_equal(&seq(Int, true), &seq(Int, false)));
        assert!(never_equal(&dict(Int, Int), &set(Int, true)));
        assert!(never_equal(&Str, &Int));
        assert!(never_equal(&None, &Int));
        assert!(!never_equal(&union(&[Int, Str]), &Int));
        assert!(!never_equal(&ANY, &Int));
    }
}
