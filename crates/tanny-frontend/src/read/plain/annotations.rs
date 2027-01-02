//! The Temporal Typing a module of code carries in its functions' return
//! types (docs/plain.md): `Requires`, `Ensures` and `Modifies`. The body stays
//! the transition: none of them makes a function an action, and none is
//! trusted, except that `Requires` limits the calls that are made.

use ruff_python_ast::visitor::{Visitor, walk_body, walk_stmt};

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

    /// What the annotations of a module carry that nothing reads, as `Optional[Annotated[None, Modifies()]]`
    /// or a `Where` on a local variable: a clause the reader does not consume is refused, never dropped.
    pub(super) fn unread_annotations(&self, file: usize, body: &[Stmt], refusals: &mut Vec<(TextRange, &'static str, String)>) {
        let mut sweep = Sweep { reader: self, file, scope: Scope::Module, refusals: Vec::new() };
        for s in body {
            sweep.visit_stmt(s);
        }
        refusals.append(&mut sweep.refusals);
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

/// Where a statement is: what its annotations may carry depends on it.
#[derive(Clone, Copy)]
enum Scope {
    Module,
    /// A class whose variables are read: no decorator and no base.
    Class(bool),
    Method,
    Local,
}

/// What an annotation at a place may carry: a `Where` in the type of a
/// variable, a parameter or a result; `Requires`, `Ensures` and `Modifies` only as the whole return type of a
/// module's function.
#[derive(Clone, Copy)]
struct Place {
    what: &'static str,
    wheres: bool,
    clauses: bool,
}

const VARIABLE: Place = Place { what: "a variable", wheres: true, clauses: false };
const PARAMETER: Place = Place { what: "a parameter", wheres: true, clauses: false };
const RESULT: Place = Place { what: "a method's result", wheres: true, clauses: false };
const FUNCTION_RESULT: Place = Place { what: "a function's result", wheres: true, clauses: true };

fn unread(what: &'static str) -> Place {
    Place { what, wheres: false, clauses: false }
}

/// How much of an annotation a part is.
#[derive(Clone, Copy)]
enum Read {
    Root,
    Under,
    Part,
}

struct Sweep<'r> {
    reader: &'r Reader,
    file: usize,
    scope: Scope,
    refusals: Vec<(TextRange, &'static str, String)>,
}

impl Sweep<'_> {
    /// Every `Annotated[T, ...]` in `annotation`, also in a string inside it, and its temporal_typing metadata.
    fn annotation(&mut self, annotation: &Expr, place: Place) {
        self.expr(annotation, place, Read::Root, None);
    }

    /// `read` is how much of `e` is the annotation itself: all of it, the type under an `Annotated`, or a part of another type.
    fn expr(&mut self, e: &Expr, place: Place, read: Read, quoted: Option<TextRange>) {
        match e {
            Expr::StringLiteral(s) => {
                if let Ok(parsed) = ruff_python_parser::parse_expression(s.value.to_str()) {
                    self.expr(&parsed.into_syntax().body, place, Read::Part, Some(quoted.unwrap_or(s.range)));
                }
            }
            Expr::Subscript(s) => {
                let typing = self.reader.typing(self.file, &s.value);
                let args: Vec<&Expr> = match &*s.slice {
                    Expr::Tuple(t) => t.elts.iter().collect(),
                    one => vec![one],
                };
                if typing.as_deref() == Some("Literal") {
                    return;
                }
                if typing.as_deref() == Some("Annotated") {
                    for c in &args[1..] {
                        if let Some((member, _)) = self.reader.lib_call(self.file, c) {
                            self.metadata(&member, quoted.unwrap_or(c.range()), place, read);
                        }
                    }
                    // `Annotated[Annotated[T, a], b]` is `Annotated[T, a, b]`, for a Where: a function's clauses are read in the outer one
                    self.expr(args[0], place, if matches!(read, Read::Part) { Read::Part } else { Read::Under }, quoted);
                } else {
                    args.iter().for_each(|x| self.expr(x, place, Read::Part, quoted));
                }
            }
            Expr::BinOp(b) => {
                self.expr(&b.left, place, Read::Part, quoted);
                self.expr(&b.right, place, Read::Part, quoted);
            }
            _ => {}
        }
    }

    fn metadata(&mut self, member: &str, at: TextRange, place: Place, read: Read) {
        let message = match (member == "Where", read) {
            (true, Read::Root | Read::Under) if place.wheres => return,
            (false, Read::Root) if place.clauses => return,
            (true, Read::Part) => {
                "Where is read as the whole type, `Annotated[Optional[T], Where(...)]`, not inside Optional, a union or another type"
                    .to_string()
            }
            (true, _) => format!("Where on {} is not read: nothing would check it", place.what),
            (false, _) if place.clauses => {
                format!(
                    "{member} is read as the whole return type of a module's function, `Annotated[T, {member}(...)]`, not in another type"
                )
            }
            (false, _) => format!("{member} is read in the return type of a module's function, not on {}", place.what),
        };
        self.refusals.push((at, "unsupported", message));
    }
}

impl<'a> Visitor<'a> for Sweep<'_> {
    fn visit_stmt(&mut self, s: &'a Stmt) {
        let scope = self.scope;
        match s {
            Stmt::AnnAssign(a) => {
                let place = match (scope, &*a.target) {
                    (Scope::Module, _) | (Scope::Class(true), Expr::Name(_)) => VARIABLE,
                    (Scope::Method, Expr::Attribute(t)) if matches!(&*t.value, Expr::Name(n) if n.id.as_str() == "self") => VARIABLE,
                    (Scope::Class(false), _) => unread("a field of a decorated class"),
                    _ => unread("a local variable"),
                };
                self.annotation(&a.annotation, place);
            }
            Stmt::FunctionDef(d) => {
                let nested = matches!(scope, Scope::Method | Scope::Local);
                let parameter = if nested { unread("a parameter of a nested function") } else { PARAMETER };
                for p in d.parameters.iter() {
                    if let Some(a) = p.annotation() {
                        self.annotation(a, if p.is_variadic() { unread("a variadic parameter") } else { parameter });
                    }
                }
                if let Some(r) = d.returns.as_deref() {
                    let place = match scope {
                        Scope::Module => FUNCTION_RESULT,
                        Scope::Class(_) => RESULT,
                        _ => unread("a nested function's result"),
                    };
                    self.annotation(r, place);
                }
                self.scope = if matches!(scope, Scope::Class(_)) { Scope::Method } else { Scope::Local };
                walk_body(self, &d.body);
            }
            Stmt::ClassDef(c) => {
                let read = c.decorator_list.is_empty() && c.arguments.as_ref().is_none_or(|a| a.is_empty());
                self.scope = if matches!(scope, Scope::Module) { Scope::Class(read) } else { Scope::Local };
                walk_body(self, &c.body);
            }
            other => {
                self.scope = Scope::Local;
                walk_stmt(self, other);
            }
        }
        self.scope = scope;
    }
}
