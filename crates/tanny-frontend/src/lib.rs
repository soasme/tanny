//! The front-end of docs/checker.md §1: read the files, never running them,
//! resolve their names and imports, and extract every specification,
//! contract and model, with the diagnostics of §9.

pub mod ir;
mod names;
mod read;
mod syntax;
mod undefined;

use std::path::{Path, PathBuf};

pub use ir::*;
pub use names::GIVEN;

/// The argument of a fairness that is of some call of an action, as `--plain`
/// reads `fair(take)`; no Python code can spell it.
pub const SOME: &str = "tanny.some";

/// Everything read from the files given.
#[derive(Debug, Default)]
pub struct Program {
    pub specs: Vec<Spec>,
    pub functions: Vec<Function>,
    pub models: Vec<Model>,
    pub diagnostics: Vec<Diagnostic>,
    /// Each file's module name and source.
    pub modules: Vec<(PathBuf, String, String)>,
    /// The `ModelValue` subclasses, by name.
    pub sorts: Vec<String>,
    /// Each plain `Enum` subclass: (file, class name, member names in order).
    pub enums: Vec<(PathBuf, String, Vec<String>)>,
    /// Each plain data-only `@dataclass` definition: (file, record def).
    pub records: Vec<(PathBuf, RecordDef)>,
    /// Each module's names bound at its top level by `=`, to a value a
    /// model can hold, as `N = 3`, or why tanny computes none: what a body or
    /// predicate there may read.
    pub globals: Vec<(PathBuf, String, Result<Value, String>)>,
    /// Each module's names for temporal_typing's members, as `prime` or
    /// `u` of `import unchanged as u`: (file, name, member).
    pub lib: Vec<(PathBuf, String, String)>,
    /// Each module's names for functions of other modules, as `bump` of
    /// `from helpers import bump`: (file, name, the function's qualname).
    pub imported: Vec<(PathBuf, String, String)>,
    /// Each module's names for modules tanny reads, as `helpers` of
    /// `import helpers`: (file, name, the module's name).
    pub module_names: Vec<(PathBuf, String, String)>,
    /// Each module's names for what modules tanny does not read give, as
    /// `json` of `import json` or `loads` of `from json import loads`:
    /// (file, name, its qualified name).
    pub external: Vec<(PathBuf, String, String)>,
    /// The modules tanny reads that each module imports from, by name.
    pub imports_from: Vec<(PathBuf, String)>,
    /// Each module's names of builtins it binds itself, as `max` of `def
    /// max` or `from builtins import min as max`: a call is not the builtin's.
    pub shadowed: Vec<(PathBuf, String)>,
}

impl Program {
    /// The place of an offset into a file read.
    pub fn locate(&self, path: &Path, offset: usize) -> Loc {
        let source = self.modules.iter().find(|m| m.0 == path).map(|m| m.2.as_str()).unwrap_or("");
        let before = &source[..offset.min(source.len())];
        let line = before.matches('\n').count() + 1;
        let column = before.rsplit('\n').next().map_or(0, |l| l.chars().count()) + 1;
        Loc { path: path.to_path_buf(), line, column }
    }

    pub fn global(&self, path: &Path, name: &str) -> Option<&Result<Value, String>> {
        self.globals.iter().find(|g| g.0 == path && g.1 == name).map(|g| &g.2)
    }

    /// The member names of a plain `Enum` class defined in `path`, in order.
    pub fn enum_members(&self, path: &Path, name: &str) -> Option<&[String]> {
        self.enums.iter().find(|e| e.0 == path && e.1 == name).map(|e| e.2.as_slice())
    }

    /// The definition of a plain data-only `@dataclass` in `path`.
    pub fn record(&self, path: &Path, name: &str) -> Option<&RecordDef> {
        self.records.iter().find(|(p, r)| p == path && r.name == name).map(|(_, r)| r)
    }

    /// The function of another module a module's name is, if it is one.
    pub fn imported(&self, path: &Path, name: &str) -> Option<&Function> {
        let qualname = self.imported.iter().find(|i| i.0 == path && i.1 == name).map(|i| i.2.as_str())?;
        self.function(qualname)
    }

    /// The module tanny reads that a module's name is, as `helpers` of `import helpers`.
    pub fn module_named(&self, path: &Path, name: &str) -> Option<&str> {
        self.module_names.iter().find(|m| m.0 == path && m.1 == name).map(|m| m.2.as_str())
    }

    /// The qualified name of what a module's name gives from a module tanny
    /// does not read, as `json.loads` of `loads` after `from json import loads`.
    pub fn external(&self, path: &Path, name: &str) -> Option<&str> {
        self.external.iter().find(|m| m.0 == path && m.1 == name).map(|m| m.2.as_str())
    }

    /// The function `Opaque(f)` makes the contract of `f`, by `f`'s qualified
    /// name, in the module of `path` or a module it imports from, or one named
    /// as what it stands for, as a plain module's stub is.
    pub fn stub(&self, path: &Path, qualname: &str) -> Option<&Function> {
        let module = self.modules.iter().find(|m| m.0 == path).map(|m| m.1.as_str())?;
        let seen = |f: &Function| {
            let of = f.qualname.rsplit_once('.').map_or("", |(m, _)| m);
            of == module || (f.qualname == qualname && f.loc.path == path) || self.imports_from.iter().any(|(p, m)| p == path && m == of)
        };
        self.functions.iter().find(|f| f.stands_for.as_deref() == Some(qualname) && seen(f))
    }

    /// Whether a module binds a builtin's name itself.
    pub fn shadows(&self, path: &Path, name: &str) -> bool {
        self.shadowed.iter().any(|s| s.0 == path && s.1 == name)
    }

    /// The member of temporal_typing a module's name is, if it is one.
    pub fn lib(&self, path: &Path, name: &str) -> Option<&str> {
        self.lib.iter().find(|l| l.0 == path && l.1 == name).map(|l| l.2.as_str())
    }

    /// The function a module's name calls: the module's own, or one it
    /// imports.
    pub fn function_named(&self, path: &Path, name: &str) -> Option<&Function> {
        let module = self.modules.iter().find(|m| m.0 == path).map(|m| m.1.as_str())?;
        self.function(&format!("{module}.{name}")).or_else(|| self.imported(path, name))
    }

    pub fn spec(&self, qualname: &str) -> Option<&Spec> {
        self.specs.iter().find(|s| s.qualname == qualname)
    }

    pub fn function(&self, qualname: &str) -> Option<&Function> {
        self.functions.iter().find(|f| f.qualname == qualname)
    }

    /// The units a model reads: its own, what it checks, and the
    /// specifications refined, transitively.
    fn units_of(&self, model: &Model) -> Vec<String> {
        let mut units = vec![model.name.clone() + "@" + &model.loc.path.display().to_string()];
        let mut todo: Vec<String> = match &model.unit {
            Some(Unit::Spec(q)) | Some(Unit::Contract(q)) => vec![q.clone()],
            None => vec![],
        };
        while let Some(q) = todo.pop() {
            if units.contains(&q) {
                continue;
            }
            if let Some(spec) = self.spec(&q) {
                todo.extend(spec.refinements.iter().map(|r| r.target.clone()));
                todo.extend(spec.bases.iter().cloned());
            }
            units.push(q);
        }
        units
    }

    /// The diagnostics of what the model reads (checker.md §1).
    pub fn diagnostics_of(&self, model: &Model) -> Vec<&Diagnostic> {
        let units = self.units_of(model);
        let files: Vec<&Path> = units
            .iter()
            .filter_map(|u| self.spec(u).map(|s| s.loc.path.as_path()).or_else(|| self.function(u).map(|f| f.loc.path.as_path())))
            .chain([model.loc.path.as_path()])
            .collect();
        self.diagnostics
            .iter()
            .filter(|d| match &d.unit {
                Some(u) => units.contains(u),
                None => files.contains(&d.loc.path.as_path()),
            })
            .collect()
    }

    pub fn errors_of(&self, model: &Model) -> Vec<&Diagnostic> {
        self.diagnostics_of(model).into_iter().filter(|d| d.severity == Severity::Error).collect()
    }
}

/// A model's unit key in diagnostics.
pub fn model_unit(model_name: &str, path: &Path) -> String {
    format!("{model_name}@{}", path.display())
}

/// Read the Python files and directories given, with `roots` searched for
/// imports before each file's own directory.
pub fn load(paths: &[PathBuf], roots: &[PathBuf]) -> Program {
    load_with(paths, roots, &[])
}

/// Each Python file under `paths`, a directory's in order.
pub fn python_files(paths: &[PathBuf]) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for p in paths {
        read::collect(p, &mut files);
    }
    files.sort();
    files.dedup();
    files
}

/// Whether a Python file is a specification: it imports `temporal_typing`
/// and declares a model, with `@spec` or `Model(...)`, or has no state of its
/// own, as a library of contracts has. Any other file is read as the code it
/// is, with the annotations of Temporal Typing it carries (docs/plain.md).
pub fn is_specification(path: &Path) -> bool {
    let Ok(source) = std::fs::read_to_string(path) else { return false };
    let parsed = ruff_python_parser::parse_unchecked_source(&source, ruff_python_ast::PySourceType::Python);
    if !parsed.errors().is_empty() {
        return source.contains("temporal_typing");
    }
    let body = parsed.into_syntax().body;
    imports(&body) && (body.iter().any(declares) || !body.iter().any(has_state))
}

/// Whether a statement is a class decorated with `spec`, or a call of `Model`.
fn declares(s: &ruff_python_ast::Stmt) -> bool {
    use ruff_python_ast::{Expr, Stmt};
    let named = |e: &Expr, want: &str| match e {
        Expr::Name(n) => n.id.as_str() == want,
        Expr::Attribute(a) => a.attr.id.as_str() == want,
        _ => false,
    };
    let called = |e: &Expr, want: &str| matches!(e, Expr::Call(c) if named(&c.func, want));
    match s {
        Stmt::ClassDef(c) => c.decorator_list.iter().any(|d| named(&d.expression, "spec") || called(&d.expression, "spec")),
        Stmt::Assign(a) => called(&a.value, "Model"),
        Stmt::Expr(e) => called(&e.value, "Model"),
        _ => false,
    }
}

/// Whether a statement binds a name to a value written out, as `free = 2` or
/// `held: set[str] = set()`: what a module of code keeps its state in.
fn has_state(s: &ruff_python_ast::Stmt) -> bool {
    use ruff_python_ast::{Expr, Stmt};
    let written = |e: &Expr| match e {
        Expr::NumberLiteral(_) | Expr::StringLiteral(_) | Expr::BooleanLiteral(_) | Expr::NoneLiteral(_) => true,
        Expr::List(_) | Expr::Tuple(_) | Expr::Set(_) | Expr::Dict(_) => true,
        Expr::Call(c) => {
            c.arguments.args.is_empty() && matches!(&*c.func, Expr::Name(n) if ["set", "list", "dict"].contains(&n.id.as_str()))
        }
        _ => false,
    };
    match s {
        Stmt::Assign(a) => written(&a.value),
        Stmt::AnnAssign(a) => a.value.as_deref().is_some_and(written),
        _ => false,
    }
}

/// Whether statements import `temporal_typing`, as a type checker reads them:
/// under `if` and `try` too.
fn imports(body: &[ruff_python_ast::Stmt]) -> bool {
    use ruff_python_ast::Stmt;
    let root = |m: &str| m.split('.').next() == Some("temporal_typing");
    body.iter().any(|s| match s {
        Stmt::Import(i) => i.names.iter().any(|a| root(&a.name.id)),
        Stmt::ImportFrom(i) => i.level == 0 && i.module.as_ref().is_some_and(|m| root(&m.id)),
        Stmt::If(i) => imports(&i.body) || i.elif_else_clauses.iter().any(|c| imports(&c.body)),
        Stmt::Try(t) => {
            imports(&t.body)
                || t.handlers.iter().any(|h| imports(h.as_except_handler().map_or(&[][..], |h| &h.body)))
                || imports(&t.orelse)
                || imports(&t.finalbody)
        }
        _ => false,
    })
}

/// As `load`, with each file given read as the code it is, without Temporal
/// Typing (docs/plain.md).
pub fn load_plain(paths: &[PathBuf], roots: &[PathBuf]) -> Program {
    let mut reader = read::Reader::new(roots, &[]);
    reader.plain = true;
    reader.run(paths)
}

/// As `load`, with each file of `sources` read as the text given with it.
pub fn load_with(paths: &[PathBuf], roots: &[PathBuf], sources: &[(PathBuf, String)]) -> Program {
    read::Reader::new(roots, sources).run(paths)
}
