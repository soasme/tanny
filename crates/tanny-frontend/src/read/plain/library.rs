//! Calls an action makes to code tanny does not read: a function of a module
//! the file imports, as `os.path.exists(p)` (docs/plain.md).
//!
//! Such a call is taken as Temporal Typing takes a call by contract: any
//! value of its result's domain, a choice of its own at each call, trusted.
//! Tanny knows the result from a stub the file states or from the few
//! functions it knows itself; any other call is refused where it is made.

use super::*;

/// The library functions whose parameters and result tanny knows: each reads
/// the world and changes nothing, so the result is any value of its type.
fn known(q: &str) -> Option<(Vec<Type>, Type)> {
    let (params, returns) = match q {
        "os.path.exists" | "os.path.isfile" | "os.path.isdir" | "os.path.islink" | "os.path.isabs" | "os.path.ismount"
        | "keyword.iskeyword" => (vec![Type::Str], Type::Bool),
        "math.isnan" | "math.isinf" | "math.isfinite" => (vec![Type::Int], Type::Bool),
        _ => return None,
    };
    Some((params, returns))
}

/// Whether a call can change a value of this type it is given: a list, set
/// or dict can, so a stub takes none of them.
fn changeable(ty: &Type) -> bool {
    match ty {
        Type::Seq { elem, list } => *list || changeable(elem),
        Type::Set { elem, frozen } => !frozen || changeable(elem),
        Type::Union(ts) => ts.iter().any(changeable),
        Type::Alias { base, .. } => changeable(base),
        Type::Values(_) | Type::Dict(..) | Type::Record(_) | Type::Var(_) => true,
        Type::Int | Type::Bool | Type::Str | Type::None | Type::Literal(_) | Type::Model(_) | Type::Enum(_) => false,
    }
}

/// The qualified name `Opaque(json.loads)` names: `json.loads`.
fn dotted(e: &Expr) -> Option<String> {
    match e {
        Expr::Name(n) => Some(n.id.to_string()),
        Expr::Attribute(a) => Some(format!("{}.{}", dotted(&a.value)?, a.attr.id)),
        _ => None,
    }
}

/// The calls of an expression tree outside a loop or comprehension that
/// name code tanny does not read, with where each is.
struct Calls<'a> {
    reader: &'a Reader,
    file: usize,
    found: Vec<(String, TextRange)>,
}

impl<'a> Visitor<'a> for Calls<'_> {
    fn visit_expr(&mut self, e: &'a Expr) {
        if let Expr::Call(c) = e
            && let Some(q) = self.reader.external(self.file, &c.func)
        {
            self.found.push((q, c.range()));
        }
        walk_expr(self, e);
    }
}

impl Reader {
    /// A stub of the block that never runs: `def f(x: T) -> Annotated[R, Opaque(m.g)]: ...`
    /// says the result of a call to `m.g`, which takes a `T`, is any value of `R`.
    pub(super) fn stub(&mut self, file: usize, d: &ast::StmtFunctionDef) -> Result<(), String> {
        let Some(Expr::Subscript(s)) = d.returns.as_deref() else { return Err("a stub returns Annotated[R, Opaque(m.g)]".into()) };
        let Expr::Tuple(t) = &*s.slice else { return Err("a stub returns Annotated[R, Opaque(m.g)]".into()) };
        let [returns, Expr::Call(opaque)] = &t.elts[..] else { return Err("a stub returns Annotated[R, Opaque(m.g)]".into()) };
        let q = match (&*opaque.func, &opaque.arguments.args[..]) {
            (Expr::Name(n), [named]) if n.id.as_str() == "Opaque" && opaque.arguments.keywords.is_empty() => dotted(named),
            _ => None,
        }
        .ok_or("a stub returns Annotated[R, Opaque(m.g)], naming the function it stands for")?;
        if !d.body.iter().all(|s| {
            matches!(s, Stmt::Pass(_))
                || matches!(s, Stmt::Expr(e) if e.value.is_ellipsis_literal_expr() || e.value.is_string_literal_expr())
        }) {
            return Err("a stub has no body but `...`".into());
        }
        let name = d.name.id.to_string();
        if self
            .program
            .functions
            .iter()
            .any(|f| f.name == name || (f.stands_for.as_deref() == Some(&q) && f.loc.path == self.files[file].path))
        {
            return Err(format!("{name} or {q} is stubbed twice"));
        }
        let mut params = Vec::new();
        for p in d.parameters.iter_non_variadic_params() {
            let Some(ann) = p.parameter.annotation.as_deref() else {
                return Err(format!("parameter {}: give its type", p.parameter.name.id));
            };
            if p.default.is_some() || d.parameters.vararg.is_some() || d.parameters.kwarg.is_some() {
                return Err("a stub's parameters have no default, *args or **kwargs".into());
            }
            let ty = self.ty(file, ann).map_err(|m| format!("parameter {}: {m}", p.parameter.name.id))?;
            if changeable(&ty) {
                return Err(format!(
                    "parameter {}: a call may change a list, set or dict it is given, so it is no pure call",
                    p.parameter.name.id
                ));
            }
            params.push(Param { name: p.parameter.name.id.to_string(), ty, written: self.files[file].source[ann.range()].to_string() });
        }
        let returns = self.ty(file, returns)?;
        self.opaque(file, name, q, params, returns, Some(d.name.range.start()));
        Ok(())
    }

    fn opaque(&mut self, file: usize, name: String, q: String, params: Vec<Param>, returns: Type, at: Option<ruff_text_size::TextSize>) {
        // a function tanny knows is at no line
        let loc = at.map_or_else(|| Loc { line: 0, ..self.loc(file, Default::default()) }, |at| self.loc(file, at));
        self.program.functions.push(Function {
            qualname: q.clone(),
            name,
            params,
            requires: Vec::new(),
            ensures: Vec::new(),
            body: Vec::new(),
            returns,
            inferred_return: false,
            loc,
            refused: None,
            opaque: true,
            stands_for: Some(q),
        });
    }

    /// The functions of other modules the actions call, each a function that
    /// stands for it with the domain of its result: a stub's, or the one tanny
    /// knows. A call that has neither is left for translation to refuse.
    pub(super) fn library(
        &mut self,
        file: usize,
        clauses: &[Clause],
        actions: &[Action],
        domains: &mut Vec<(String, Vec<Value>)>,
        refusals: &mut Vec<(TextRange, &'static str, String)>,
    ) {
        let mut found = Vec::new();
        for a in actions {
            let mut calls = Calls { reader: self, file, found: Vec::new() };
            a.body.iter().flatten().for_each(|s| calls.visit_stmt(s));
            // a method of a module object is copied into each action that calls it, one
            // copy to a call: two calls of it in a step would share one choice
            for (i, (q, at)) in calls.found.iter().enumerate() {
                if calls.found[..i].iter().any(|(_, other)| other == at) {
                    refusals.push((*at, "unsupported", format!("{q} is called twice by {}, through one method: each call is a choice of its own, which a method copied twice cannot give", a.name)));
                }
            }
            // fairness forces a step that changes state, so it would force the value of the call
            // that does, which the library need never give: a wider step relation loses behaviours
            let fair = |c: &&Clause| {
                c.kind == ClauseKind::Fairness
                    && c.name
                        .strip_prefix(a.name.as_str())
                        .and_then(|n| n.strip_prefix('_'))
                        .is_some_and(|n| n.bytes().all(|b| b.is_ascii_digit()))
            };
            if let (Some(_), Some((q, at))) = (clauses.iter().find(fair), calls.found.first()) {
                refusals.push((
                    *at,
                    "unsupported",
                    format!(
                        "fair or strong_fair of {}, which calls {q}: fairness would make the library return the value that changes state",
                        a.name
                    ),
                ));
            }
            found.extend(calls.found);
        }
        // a helper's too, which translation then refuses by what it says
        let mut calls = Calls { reader: self, file, found };
        for s in self.program.functions.iter().filter(|f| !f.opaque).flat_map(|f| &f.body) {
            calls.visit_stmt(s);
        }
        let found = calls.found;
        let enum_domains = self.enum_domains(file);
        let path = self.files[file].path.clone();
        for (q, at) in found {
            let mine = |f: &&Function| f.stands_for.as_deref() == Some(&q) && f.loc.path == path;
            if !self.program.functions.iter().any(|f| mine(&f))
                && let Some((types, returns)) = known(&q)
            {
                let params =
                    types.into_iter().enumerate().map(|(i, ty)| Param { name: format!("a{i}"), written: format!("{ty:?}"), ty }).collect();
                // named by its last word, as `exists`, unless another function has it
                let last = q.rsplit('.').next().unwrap_or(&q).to_string();
                let name = if self.program.functions.iter().any(|f| f.name == last) { q.replace('.', "_") } else { last };
                self.opaque(file, name, q.clone(), params, returns, None);
            }
            let Some(f) = self.program.functions.iter().find(mine) else { continue };
            let key = format!("{}.return", f.name);
            if domains.iter().any(|d| d.0 == key) {
                continue;
            }
            match type_domain(&f.returns, &enum_domains, &mut Vec::new()) {
                Ok(values) if !values.is_empty() => domains.push((key, values)),
                _ => {
                    let message = format!("{q} returns a type with no values to choose from: its stub may return Literal[1, 2], or bool");
                    refusals.push((at, "missing-domain", message));
                }
            }
        }
    }
}
