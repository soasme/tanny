//! The Temporal Typing a module of code carries in its functions' return
//! types (docs/plain.md): `Requires`, `Ensures` and `Modifies`. The body stays
//! the transition: none of them makes a function an action, and none is
//! trusted, except that `Requires` limits the calls that are made.

use super::properties::{Module, predicate_of};
use super::*;

/// What a function's return type adds to it as an action.
#[derive(Default)]
pub(super) struct Notes {
    pub(super) requires: Vec<Lambda>,
    pub(super) ensures: Vec<Lambda>,
    pub(super) modifies: Option<Vec<String>>,
}

impl Reader {
    /// The calls of temporal_typing's in `d`'s return type, `Annotated[T, ...]`: the member, the call and its place.
    fn metadata<'d>(&self, file: usize, d: &'d ast::StmtFunctionDef) -> Vec<(String, &'d ast::ExprCall, TextRange)> {
        let Some(Expr::Subscript(s)) = d.returns.as_deref() else { return Vec::new() };
        let Expr::Tuple(t) = &*s.slice else { return Vec::new() };
        if self.typing(file, &s.value).as_deref() != Some("Annotated") {
            return Vec::new();
        }
        t.elts[1..].iter().filter_map(|c| self.lib_call(file, c).map(|(member, call)| (member, call, c.range()))).collect()
    }

    /// Whether an annotation names temporal_typing and is not `Annotated[...]` at its top: what is read
    /// there is not reached under `Optional`, `|` or a name.
    pub(super) fn buried(&self, file: usize, e: &Expr) -> bool {
        let direct = matches!(e, Expr::Subscript(s) if self.typing(file, &s.value).as_deref() == Some("Annotated"));
        !direct && self.mentions_lib(file, e)
    }

    /// What a class's method says of itself in Requires, Ensures or Modifies, which only a function is read for.
    pub(super) fn method_notes(&self, file: usize, c: &ast::StmtClassDef, refusals: &mut Vec<(TextRange, &'static str, String)>) {
        for m in c.body.iter().filter_map(|s| s.as_function_def_stmt()) {
            for (member, _, at) in self.metadata(file, m) {
                if ["Requires", "Ensures", "Modifies"].contains(&member.as_str()) {
                    let message = format!("{}.{}: {member} is read on a module's function, not on a method", c.name.id, m.name.id);
                    refusals.push((at, "unsupported", message));
                }
            }
        }
    }

    /// The clauses of `d`'s return type. An action's are read; the same on
    /// anything else is refused, as they would be checked by nothing.
    pub(super) fn notes(
        &mut self,
        file: usize,
        d: &ast::StmtFunctionDef,
        action: bool,
        module: &Module,
        refusals: &mut Vec<(TextRange, &'static str, String)>,
    ) -> Notes {
        let mut notes = Notes::default();
        let name = d.name.id.as_str();
        // a clause under Optional, `|` or an alias is where no one reads it
        for (e, what) in d
            .returns
            .as_deref()
            .map(|r| (r, "return type"))
            .into_iter()
            .chain(d.parameters.iter_non_variadic_params().filter_map(|p| p.parameter.annotation.as_deref()).map(|a| (a, "parameter")))
        {
            if self.buried(file, e) {
                refusals.push((
                    e.range(),
                    "unsupported",
                    format!("{name}: write the {what} as Annotated[T, ...], with no Optional or | around it"),
                ));
            }
        }
        let params: BTreeSet<&str> = d.parameters.iter_non_variadic_params().map(|p| p.name().as_str()).collect();
        for (member, call, at) in self.metadata(file, d) {
            match member.as_str() {
                "Where" => {}
                "Requires" | "Ensures" | "Modifies" if !action => {
                    refusals.push((at, "unsupported", format!("{name} is no action: its {member} would be checked by nothing")));
                }
                "Requires" | "Ensures" => {
                    let ensures = member == "Ensures";
                    let lambda = match self.lambda_arg(file, call) {
                        Ok(l) => l,
                        Err((code, at, message)) => {
                            refusals.push((TextRange::empty(at), code, message));
                            continue;
                        }
                    };
                    let bad = lambda.params.iter().find(|p| !(params.contains(p.as_str()) || (ensures && *p == "result")));
                    let shadow = lambda.params.iter().find(|p| module.state.contains(*p));
                    let predicate = match (&lambda.body, bad, shadow) {
                        (_, Some(p), _) => Err(format!("parameter {p} binds nothing of {name}")),
                        (_, _, Some(p)) => Err(format!("parameter {p} is a state variable's name: name it other than {p}")),
                        (Err(m), ..) => Err(m.clone()),
                        (Ok(body), ..) => predicate_of(body, module, ensures).map(|(body, _)| body),
                    };
                    match predicate {
                        Ok(body) => {
                            self.vocabulary(file);
                            let params = std::iter::once("self".to_string()).chain(lambda.params.clone()).collect();
                            let lambda = Lambda { params, body: Ok(body), ..lambda };
                            if ensures { &mut notes.ensures } else { &mut notes.requires }.push(lambda);
                        }
                        Err(why) => refusals.push((at, "unsupported", format!("{name}: {member}: {why}"))),
                    }
                }
                _ => {}
            }
            if member == "Modifies" && action {
                if notes.modifies.is_some() {
                    refusals.push((at, "duplicate-clause", format!("{name} has Modifies twice")));
                    continue;
                }
                let mut names: Vec<String> = Vec::new();
                for a in &call.arguments.args {
                    let Expr::StringLiteral(v) = a else {
                        refusals.push((a.range(), "bad-clause", "Modifies takes variable names as string literals".into()));
                        continue;
                    };
                    let v = v.value.to_str().to_string();
                    let (code, message) = if names.contains(&v) {
                        ("duplicate-clause", format!("Modifies names {v} twice"))
                    } else if module.state.contains(&v) {
                        names.push(v);
                        continue;
                    } else if module.bound.contains(v.as_str()) {
                        ("bad-write", format!("Modifies names {v}, which is no state: nothing changes it"))
                    } else {
                        ("unknown-name", format!("Modifies names '{v}', which is not a variable"))
                    };
                    refusals.push((a.range(), code, message));
                }
                notes.modifies = Some(names);
            }
            if !["Where", "Requires", "Ensures", "Modifies"].contains(&member.as_str()) {
                let message = format!("{name}: {member} is for a specification: the body of {name} is its transition");
                refusals.push((at, "unsupported", message));
            }
        }
        notes
    }
}
