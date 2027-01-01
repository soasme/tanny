//! The values a plain action's parameter takes, where its function opens with
//! a guard that sets them (docs/plain.md).

use std::collections::BTreeMap;

use ruff_python_ast::{self as ast, BoolOp, CmpOp, Expr, Stmt};

use super::docstring_dropped;

/// The guard that opens `d`, after its docstring and `global` lines, and bounds its
/// parameter `p`: `if p not in C: return`, or an `or` of tests that starts with it,
/// and no `else`. A call with a value outside `C` returns at once, so it is no step.
pub(super) fn opening_guard<'a>(d: &'a ast::StmtFunctionDef, p: &str) -> Option<(&'a ast::StmtIf, &'a Expr)> {
    let Some(Stmt::If(i)) = docstring_dropped(&d.body).iter().find(|s| !s.is_global_stmt()) else { return None };
    let returns_at_once = matches!(&i.body[..], [Stmt::Return(r)] if r.value.as_deref().is_none_or(Expr::is_none_literal_expr));
    let first = match &*i.test {
        Expr::BoolOp(b) if b.op == BoolOp::Or => b.values.first()?,
        test => test,
    };
    let Expr::Compare(c) = first else { return None };
    let ([CmpOp::NotIn], [Expr::Name(n), set]) = (&c.ops[..], &c.operands[..]) else { return None };
    (returns_at_once && i.elif_else_clauses.is_empty() && n.id.as_str() == p).then_some((i, set))
}

/// The items of a tuple, list or set written out, or of a module constant that is one.
pub(super) fn items<'a>(e: &'a Expr, constants: &BTreeMap<&str, &'a Expr>) -> Option<&'a [Expr]> {
    fn written(e: &Expr) -> Option<&[Expr]> {
        match e {
            Expr::Tuple(t) => Some(&t.elts),
            Expr::List(l) => Some(&l.elts),
            Expr::Set(s) => Some(&s.elts),
            _ => None,
        }
    }
    written(e).or_else(|| match e {
        Expr::Name(n) => written(constants.get(n.id.as_str())?),
        _ => None,
    })
}
