//! The properties a plain module states, in an `if TYPE_CHECKING:` block that
//! never runs (docs/plain-properties.md).

use std::cell::Cell;

use super::*;
use crate::SOME;

/// temporal_typing's `name` as a clause is written: a name no Python code can
/// spell, so that only what a block states is temporal_typing's.
fn spelled(name: &str) -> String {
    format!("tanny.{name}")
}

/// What a block may import from `tanny`, and no predicate may call yet.
const VOCABULARY: &[&str] = &["action_constraint", "always", "eventually", "fair", "leads_to", "prime", "state_constraint", "strong_fair"];

/// `from tanny import ...`, which makes a block one of properties.
pub(super) fn from_tanny(s: &Stmt) -> bool {
    matches!(s, Stmt::ImportFrom(i) if i.level == 0 && i.module.as_ref().is_some_and(|m| m.id.as_str() == "tanny"))
}

/// What the module has that a property is read against.
pub(super) struct Module<'a> {
    pub(super) bound: BTreeSet<&'a str>,
    pub(super) state: &'a BTreeSet<String>,
    pub(super) actions: &'a BTreeSet<String>,
    pub(super) classes: BTreeSet<&'a str>,
    /// Each action's parameters' values, in order.
    pub(super) calls: BTreeMap<&'a str, Vec<&'a [Value]>>,
}

/// What a block has imported, and the clauses it has stated.
#[derive(Default)]
struct Block {
    imported: BTreeSet<String>,
    clauses: Vec<Clause>,
}

impl Block {
    /// A call of temporal_typing's `name`, which the block must import.
    fn op(&self, name: &str, args: Vec<Expr>, range: TextRange) -> Result<Expr, String> {
        if !self.imported.contains(name) {
            return Err(format!("import {name} from tanny in the block"));
        }
        let func = ast::ExprName { id: spelled(name).into(), ctx: ast::ExprContext::Load, range, node_index: Default::default() };
        let arguments = ast::Arguments { args: args.into(), keywords: Default::default(), range, node_index: Default::default() };
        Ok(Expr::Call(ast::ExprCall {
            func: Box::new(Expr::Name(func)),
            arguments,
            range_start: range.start(),
            node_index: Default::default(),
        }))
    }
}

/// `e` as a call of a name with no keywords: `f(a, b)`.
fn named_call(e: &Expr) -> Option<(&str, &[Expr])> {
    let Expr::Call(c) = e else { return None };
    let Expr::Name(f) = &*c.func else { return None };
    c.arguments.keywords.is_empty().then(|| (f.id.as_str(), &*c.arguments.args))
}

/// The formula of `name = e`.
fn property(block: &Block, e: &Expr, module: &Module) -> Result<(Expr, ClauseKind), String> {
    const FORMS: &str = "a property is always(P), eventually(P), always(eventually(P)), eventually(always(P)) or leads_to(P, Q)";
    let range = e.range();
    let prime = block.imported.contains("prime");
    // a predicate of a state, which `prime` is not
    let state = |p: &Expr| match predicate_of(p, module, prime)? {
        (body, ClauseKind::Invariant) => Ok::<_, String>(body),
        _ => Err("prime is of a step: only always(P) reads it".into()),
    };
    let formula = match named_call(e) {
        Some(("always", [p])) => match named_call(p) {
            Some(("eventually", [p])) => block.op("always", vec![block.op("eventually", vec![state(p)?], range)?], range)?,
            _ => {
                block.op("always", Vec::new(), range)?;
                return predicate_of(p, module, prime);
            }
        },
        Some(("eventually", [p])) => match named_call(p) {
            Some(("always", [p])) => block.op("eventually", vec![block.op("always", vec![state(p)?], range)?], range)?,
            _ => block.op("eventually", vec![state(p)?], range)?,
        },
        Some(("leads_to", [p, q])) => block.op("leads_to", vec![state(p)?, state(q)?], range)?,
        _ => return Err(FORMS.into()),
    };
    Ok((formula, ClauseKind::Property))
}

impl Reader {
    /// The clauses the blocks state. Everything in a block is read or refused.
    pub(super) fn properties(
        &mut self,
        file: usize,
        blocks: &[&ast::StmtIf],
        module: &Module,
        refusals: &mut Vec<(TextRange, &str, String)>,
    ) -> Vec<Clause> {
        let mut block = Block::default();
        for s in blocks.iter().flat_map(|i| &i.body) {
            let range = s.range();
            let mut refuse = |m: String| refusals.push((range, "unsupported", m));
            match s {
                Stmt::ImportFrom(i) if from_tanny(s) => {
                    for a in &i.names {
                        let name = a.name.id.as_str();
                        if a.asname.is_some() || !VOCABULARY.contains(&name) {
                            refuse(format!("import {name} from tanny under its own name, one of {}", VOCABULARY.join(", ")));
                        }
                        block.imported.insert(name.to_string());
                    }
                }
                Stmt::Pass(_) => {}
                Stmt::Assign(a) => {
                    let [Expr::Name(n)] = &a.targets[..] else {
                        refuse("a property is stated as name = always(P)".into());
                        continue;
                    };
                    let name = n.id.as_str();
                    if module.bound.contains(name) || block.clauses.iter().any(|c| c.name == name) {
                        refuse(format!("{name} is bound again: a property has a name of its own"));
                        continue;
                    }
                    match property(&block, &a.value, module) {
                        Ok((body, kind)) => {
                            let clause = self.clause(file, name.to_string(), kind, body, range);
                            block.clauses.push(clause);
                        }
                        Err(why) => refuse(format!("{name}: {why}")),
                    }
                }
                Stmt::Expr(e) => match self.fairness(file, &block, &e.value, module) {
                    // with no state no step changes it, so every fairness holds;
                    // Manyan rejects one over no variables
                    Ok(_) if module.state.is_empty() => {}
                    Ok((action, body)) => {
                        let name = format!("{action}_{}", block.clauses.len());
                        let clause = self.clause(file, name, ClauseKind::Fairness, body, range);
                        block.clauses.push(clause);
                    }
                    Err(why) => refuse(why),
                },
                _ => refuse("only from tanny import, properties and fairness are read in this block".into()),
            }
        }
        block.clauses
    }

    /// A clause of a block, with the names it calls made temporal_typing's.
    fn clause(&mut self, file: usize, name: String, kind: ClauseKind, body: Expr, range: TextRange) -> Clause {
        let path = self.files[file].path.clone();
        for op in VOCABULARY {
            if self.program.lib(&path, &spelled(op)).is_none() {
                let member = match *op {
                    "fair" => "weak_fairness",
                    "strong_fair" => "strong_fairness",
                    op => op,
                };
                self.program.lib.push((path.clone(), spelled(op), member.into()));
            }
        }
        let loc = self.loc(file, range.start());
        Clause { name, kind, pred: Lambda { params: vec!["self".into()], body: Ok(body), loc, description: None } }
    }

    /// `fair(f)`, of some call of `f`, or `fair(f(1))`, of that one.
    fn fairness<'e>(&mut self, file: usize, block: &Block, e: &'e Expr, module: &Module) -> Result<(&'e str, Expr), String> {
        let Some((op @ ("fair" | "strong_fair"), [of])) = named_call(e) else {
            return Err("only fair(f) and strong_fair(f) stand on a line of their own".into());
        };
        let range = e.range();
        let (action, args) = match of {
            Expr::Name(n) => (n.id.as_str(), None),
            of => match named_call(of) {
                Some((action, args)) => (action, Some(args)),
                None => return Err(format!("{op} is of an action, as {op}(f) or {op}(f(1))")),
            },
        };
        let Some(domains) = module.calls.get(action) else {
            return Err(format!("{op} is of an action: {action} is none"));
        };
        let args = match args {
            None => {
                let some = ast::ExprName { id: SOME.into(), ctx: ast::ExprContext::Load, range, node_index: Default::default() };
                vec![Expr::Name(some)]
            }
            Some(args) => {
                // a call the program never makes would be assumed made
                let made = args.len() == domains.len()
                    && args.iter().zip(domains).all(|(a, d)| written(a, true) && self.value(file, a).is_ok_and(|v| d.contains(&v)));
                if !made {
                    return Err(format!("{op}({action}(...)) is of a call {action} takes, each argument a value of its hint written out"));
                }
                args.to_vec()
            }
        };
        let this = ast::ExprName { id: "self".into(), ctx: ast::ExprContext::Load, range, node_index: Default::default() };
        let method = ast::ExprAttribute {
            value: Box::new(Expr::Name(this)),
            attr: ast::Identifier::new(action, range),
            ctx: ast::ExprContext::Load,
            range,
            node_index: Default::default(),
        };
        let arguments = ast::Arguments { args: args.into(), keywords: Default::default(), range, node_index: Default::default() };
        let call = ast::ExprCall {
            func: Box::new(Expr::Attribute(method)),
            arguments,
            range_start: range.start(),
            node_index: Default::default(),
        };
        Ok((action, block.op(op, vec![Expr::Call(call)], range)?))
    }
}

/// Each `prime(x)` of a state variable's name as `PRIME`'s.
struct Primes<'a> {
    state: &'a BTreeSet<String>,
    found: Cell<bool>,
}

impl Transformer for Primes<'_> {
    fn visit_expr(&self, e: &mut Expr) {
        if let Expr::Call(c) = e
            && c.arguments.keywords.is_empty()
            && let [Expr::Name(x)] = &*c.arguments.args
            && self.state.contains(x.id.as_str())
            && let Expr::Name(f) = &mut *c.func
            && f.id.as_str() == "prime"
        {
            f.id = spelled("prime").into();
            self.found.set(true);
            return;
        }
        transform_expr(self, e);
    }
}

/// A predicate as a method's expression, when all it does is read, and what it
/// is of: every state, or with `prime`, every step.
fn predicate_of(e: &Expr, module: &Module, prime: bool) -> Result<(Expr, ClauseKind), String> {
    let mut uses = Uses::default();
    uses.visit_expr(e);
    if let Some((_, why)) = uses.hidden.first() {
        return Err((*why).into());
    }
    if !uses.assigned.is_empty() || !uses.changed.is_empty() {
        return Err("a predicate changes nothing".into());
    }
    if let Some(n) = uses.named.iter().find(|n| VOCABULARY.contains(&n.as_str()) && n.as_str() != "prime") {
        return Err(format!("{n} is not checked in a predicate yet"));
    }
    if let Some(n) = uses.named.iter().find(|n| module.actions.contains(*n)) {
        return Err(format!("it calls {n}, an action"));
    }
    // a module has no objects of its classes yet: one made here is no state
    if let Some(n) = uses.named.iter().find(|n| module.classes.contains(n.as_str())) {
        return Err(format!("{n} is a class: a property is of the module's variables"));
    }
    if uses.named.contains("self") {
        return Err("name it other than self".into());
    }
    if let Some(n) = uses.inner.iter().find(|n| module.state.contains(*n)) {
        return Err(format!("it binds {n}, a state variable's name, inside it"));
    }
    let mut body = e.clone();
    let mut kind = ClauseKind::Invariant;
    if uses.named.contains("prime") {
        if !prime || module.bound.contains("prime") || uses.inner.contains("prime") {
            return Err("prime is the one imported from tanny, and no other".into());
        }
        let primes = Primes { state: module.state, found: Cell::new(false) };
        primes.visit_expr(&mut body);
        let mut left = Uses::default();
        left.visit_expr(&body);
        if left.named.contains("prime") || !primes.found.get() {
            return Err("prime is of one state variable's name, as prime(x): what no function changes has no next value".into());
        }
        kind = ClauseKind::ActionInvariant;
    }
    AsMethod { state: module.state }.visit_expr(&mut body);
    Ok((body, kind))
}
