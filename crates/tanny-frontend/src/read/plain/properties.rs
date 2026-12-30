//! The properties a plain module states, in an `if TYPE_CHECKING:` block that
//! never runs (docs/plain-properties.md).

use std::cell::Cell;

use super::*;

/// `prime` as a predicate is read: a name no Python code can spell, so that
/// only a predicate's `prime` is temporal_typing's.
const PRIME: &str = "tanny.prime";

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
        let mut imported: BTreeSet<&str> = BTreeSet::new();
        let mut clauses: Vec<Clause> = Vec::new();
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
                        imported.insert(name);
                    }
                }
                Stmt::Pass(_) => {}
                Stmt::Assign(a) => {
                    let ([Expr::Name(n)], Expr::Call(c)) = (&a.targets[..], &*a.value) else {
                        refuse("a property is stated as name = always(P)".into());
                        continue;
                    };
                    let name = n.id.as_str();
                    let (Expr::Name(f), [predicate], true) = (&*c.func, &*c.arguments.args, c.arguments.keywords.is_empty()) else {
                        refuse(format!("{name}: only name = always(P) is checked yet"));
                        continue;
                    };
                    if f.id.as_str() != "always" || !imported.contains("always") {
                        refuse(format!("{name}: only name = always(P), with always imported from tanny, is checked yet"));
                        continue;
                    }
                    if module.bound.contains(name) || clauses.iter().any(|c| c.name == name) {
                        refuse(format!("{name} is bound again: a property has a name of its own"));
                        continue;
                    }
                    match predicate_of(predicate, module, imported.contains("prime")) {
                        Ok((body, kind)) => {
                            let loc = self.loc(file, range.start());
                            if kind == ClauseKind::ActionInvariant {
                                self.program.lib.push((self.files[file].path.clone(), PRIME.into(), "prime".into()));
                            }
                            let pred = Lambda { params: vec!["self".into()], body: Ok(body), loc, description: None };
                            clauses.push(Clause { name: name.to_string(), kind, pred });
                        }
                        Err(why) => refuse(format!("{name}: {why}")),
                    }
                }
                _ => refuse("only from tanny import and name = always(P) are checked yet in this block".into()),
            }
        }
        clauses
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
            f.id = PRIME.into();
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
