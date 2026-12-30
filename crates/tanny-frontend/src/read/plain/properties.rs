//! The properties a plain module states, in an `if TYPE_CHECKING:` block that
//! never runs (docs/plain-properties.md).

use super::*;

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
                    match predicate_of(predicate, module) {
                        Ok(body) => {
                            let loc = self.loc(file, range.start());
                            let pred = Lambda { params: vec!["self".into()], body: Ok(body), loc, description: None };
                            clauses.push(Clause { name: name.to_string(), kind: ClauseKind::Invariant, pred });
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

/// A predicate as a method's expression, when all it does is read.
fn predicate_of(e: &Expr, module: &Module) -> Result<Expr, String> {
    let mut uses = Uses::default();
    uses.visit_expr(e);
    if let Some((_, why)) = uses.hidden.first() {
        return Err((*why).into());
    }
    if !uses.assigned.is_empty() || !uses.changed.is_empty() {
        return Err("a predicate changes nothing".into());
    }
    if let Some(n) = uses.named.iter().find(|n| VOCABULARY.contains(&n.as_str())) {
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
    AsMethod { state: module.state }.visit_expr(&mut body);
    Ok(body)
}
