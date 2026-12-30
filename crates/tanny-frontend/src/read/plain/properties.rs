//! The properties a plain module states, in an `if TYPE_CHECKING:` block that
//! never runs (docs/plain-properties.md).

use std::cell::{Cell, RefCell};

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

/// What a module-level object exposes to a property predicate.
pub(super) struct ObjectProps {
    pub(super) attrs: BTreeMap<String, String>,
    pub(super) consts: BTreeMap<String, String>,
    pub(super) ops: BTreeMap<String, String>,
    pub(super) methods: BTreeSet<String>,
}

/// What the module has that a property is read against.
pub(super) struct Module<'a> {
    pub(super) bound: BTreeSet<&'a str>,
    pub(super) state: &'a BTreeSet<String>,
    pub(super) actions: &'a BTreeSet<String>,
    pub(super) classes: BTreeSet<&'a str>,
    pub(super) objects: &'a BTreeMap<String, ObjectProps>,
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

fn self_attr(name: &str, range: TextRange, ctx: ast::ExprContext) -> Expr {
    let this = ast::ExprName { id: "self".into(), ctx: ast::ExprContext::Load, range, node_index: Default::default() };
    Expr::Attribute(ast::ExprAttribute {
        value: Box::new(Expr::Name(this)),
        attr: ast::Identifier::new(name.to_string(), range),
        ctx,
        range,
        node_index: Default::default(),
    })
}

/// Each `prime(x)` of a state variable or `prime(obj.attr)` of an object's
/// state attribute as `PRIME`'s.
struct Primes<'a> {
    state: &'a BTreeSet<String>,
    objects: &'a BTreeMap<String, ObjectProps>,
    found: Cell<bool>,
}

impl Transformer for Primes<'_> {
    fn visit_expr(&self, e: &mut Expr) {
        if let Expr::Call(c) = e
            && c.arguments.keywords.is_empty()
            && let [arg] = &mut *c.arguments.args
            && let Expr::Name(f) = &*c.func
            && f.id.as_str() == "prime"
        {
            match arg {
                Expr::Name(x) if self.state.contains(x.id.as_str()) => {
                    if let Expr::Name(f) = &mut *c.func {
                        f.id = PRIME.into();
                    }
                    self.found.set(true);
                    return;
                }
                Expr::Attribute(a)
                    if let Expr::Name(o) = &*a.value
                        && let Some(info) = self.objects.get(o.id.as_str())
                        && let Some(mangled) = info.attrs.get(a.attr.id.as_str()) =>
                {
                    *arg = self_attr(mangled, a.range, a.ctx);
                    if let Expr::Name(f) = &mut *c.func {
                        f.id = PRIME.into();
                    }
                    self.found.set(true);
                    return;
                }
                _ => {}
            }
        }
        transform_expr(self, e);
    }
}

/// Rewrite object field reads and pure helper calls in a property predicate,
/// failing closed on state-changing methods, bare object references, or
/// unknown attributes.
struct ObjPropsRewrite<'a> {
    objects: &'a BTreeMap<String, ObjectProps>,
    error: RefCell<Option<String>>,
}

impl ObjPropsRewrite<'_> {
    fn fail(&self, message: String) {
        let mut err = self.error.borrow_mut();
        if err.is_none() {
            *err = Some(message);
        }
    }
}

impl Transformer for ObjPropsRewrite<'_> {
    fn visit_expr(&self, e: &mut Expr) {
        match e {
            Expr::Call(c) => {
                if let Expr::Attribute(a) = &*c.func
                    && let Expr::Name(o) = &*a.value
                    && let Some(info) = self.objects.get(o.id.as_str())
                {
                    let obj = o.id.as_str();
                    let attr = a.attr.id.as_str();
                    if let Some(op_name) = info.ops.get(attr) {
                        for arg in &mut c.arguments.args {
                            self.visit_expr(arg);
                        }
                        for kw in &mut c.arguments.keywords {
                            self.visit_expr(&mut kw.value);
                        }
                        *c.func = self_attr(op_name, a.range, a.ctx);
                        return;
                    }
                    if info.methods.contains(attr) {
                        self.fail(format!("it calls {obj}.{attr}, a method that changes state"));
                        return;
                    }
                    if info.attrs.contains_key(attr) || info.consts.contains_key(attr) {
                        self.fail(format!("{obj}.{attr} is not callable"));
                        return;
                    }
                    self.fail(format!("{obj} has no attribute {attr}"));
                    return;
                }
            }
            Expr::Attribute(a) => {
                if let Expr::Name(o) = &*a.value
                    && let Some(info) = self.objects.get(o.id.as_str())
                {
                    let obj = o.id.as_str();
                    let attr = a.attr.id.as_str();
                    if let Some(mangled) = info.attrs.get(attr).or_else(|| info.consts.get(attr)) {
                        *e = self_attr(mangled, a.range, a.ctx);
                        return;
                    }
                    if info.methods.contains(attr) {
                        self.fail(format!("it references {obj}.{attr}, a method that changes state"));
                        return;
                    }
                    if info.ops.contains_key(attr) {
                        self.fail(format!("{obj}.{attr} is a helper; call it as {obj}.{attr}(...)"));
                        return;
                    }
                    self.fail(format!("{obj} has no attribute {attr}"));
                    return;
                }
            }
            Expr::Name(n) if self.objects.contains_key(n.id.as_str()) => {
                self.fail(format!("{} is only used as {}.name", n.id, n.id));
                return;
            }
            _ => {}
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
    if let Some(n) = uses.named.iter().find(|n| module.classes.contains(n.as_str())) {
        return Err(format!("{n} is a class: a property is of the module's variables"));
    }
    if uses.named.contains("self") {
        return Err("name it other than self".into());
    }
    if let Some(n) = uses.inner.iter().find(|n| module.state.contains(*n) || module.objects.contains_key(*n)) {
        return Err(format!("it binds {n}, a state variable's name, inside it"));
    }
    let mut body = e.clone();
    let mut kind = ClauseKind::Invariant;
    if uses.named.contains("prime") {
        if !prime || module.bound.contains("prime") || uses.inner.contains("prime") {
            return Err("prime is the one imported from tanny, and no other".into());
        }
        let primes = Primes { state: module.state, objects: module.objects, found: Cell::new(false) };
        primes.visit_expr(&mut body);
        let mut left = Uses::default();
        left.visit_expr(&body);
        if left.named.contains("prime") || !primes.found.get() {
            return Err("prime is of one state variable's name, as prime(x): what no function changes has no next value".into());
        }
        kind = ClauseKind::ActionInvariant;
    }
    let obj_rewrite = ObjPropsRewrite { objects: module.objects, error: RefCell::new(None) };
    obj_rewrite.visit_expr(&mut body);
    if let Some(err) = obj_rewrite.error.into_inner() {
        return Err(err);
    }
    AsMethod { state: module.state }.visit_expr(&mut body);
    Ok((body, kind))
}
