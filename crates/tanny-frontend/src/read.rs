//! Reading files into a [`Program`].

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use ruff_python_ast::{self as ast, Expr, Stmt};
use ruff_source_file::LineIndex;
use ruff_text_size::{Ranged, TextSize};

use crate::ir::*;
use crate::{Program, model_unit};

mod plain;

/// Names a model lists, each where it is written.
type Names = Vec<(String, Loc)>;

struct File {
    path: PathBuf,
    module: String,
    source: String,
    index: LineIndex,
    body: Vec<Stmt>,
    /// Whether the user gave it, so its models are checked.
    given: bool,
}

/// The builtins tanny knows, by name.
const BUILTINS: &[&str] = &[
    "int",
    "bool",
    "str",
    "tuple",
    "list",
    "set",
    "frozenset",
    "dict",
    "range",
    "len",
    "min",
    "max",
    "abs",
    "sum",
    "all",
    "any",
    "enumerate",
    "sorted",
    "reversed",
    "zip",
    "property",
    "ValueError",
    "Exception",
    "object",
];

/// What a name at module level is bound to.
#[derive(Clone)]
enum Sym {
    /// A member of `temporal_typing`.
    Lib(String),
    /// A member of `typing` or `typing_extensions`.
    Typing(String),
    /// A member of `enum`.
    Enum(String),
    /// A member of `dataclasses`.
    Dataclass(String),
    /// `temporal_typing`, `typing`, `enum`, `dataclasses` or a module tanny reads, itself.
    LibModule,
    TypingModule,
    EnumModule,
    DataclassModule,
    Module(usize),
    /// A class, function or assignment at module level: the file and
    /// statement.
    Def(usize, usize),
    /// A builtin, by name.
    Builtin(String),
    /// Imported from a module no search root holds.
    Unresolved(String),
    Unknown,
}

pub(crate) struct Reader {
    roots: Vec<PathBuf>,
    /// Text read in place of a file's own.
    sources: Vec<(PathBuf, String)>,
    files: Vec<File>,
    program: Program,
    specs: HashMap<String, Option<Spec>>,
    /// Classes without @spec read for what they declare, as bases.
    bases: HashMap<String, Option<Spec>>,
    /// Each module-level name's type and value, by file and statement, read
    /// once: `T2 = Union[T1, T1]` reads T1 once, not twice at each level.
    types: RefCell<HashMap<(usize, usize), Result<Type, String>>>,
    values: RefCell<HashMap<(usize, usize), Result<Value, String>>>,
    /// A plain class is read as a type tanny does not check, not refused: see `opaque_ty`.
    opaque: std::cell::Cell<bool>,
    /// Each file given is read as plain code (docs/plain.md).
    pub(crate) plain: bool,
}

/// The most values a value a model gives may hold, as temporal-typing has it.
const MAX_VALUES: usize = 1_000_000;

/// How many values `v` holds, itself among them, up to past MAX_VALUES.
fn size(v: &Value) -> usize {
    let parts: Box<dyn Iterator<Item = &Value>> = match v {
        Value::Tuple(xs) | Value::List(xs) | Value::Set(xs) => Box::new(xs.iter()),
        Value::Dict(kvs) => Box::new(kvs.iter().flat_map(|(k, x)| [k, x])),
        Value::Record { fields, .. } => Box::new(fields.iter().map(|(_, x)| x)),
        _ => return 1,
    };
    let mut total = 1;
    for p in parts {
        total += size(p);
        if total > MAX_VALUES {
            break;
        }
    }
    total
}

/// A function's body after its docstring.
/// A module's statements as a type checker reads them: those under `if
/// TYPE_CHECKING:` (not its `else`), and those a `try` runs when its imports
/// succeed (not the `except ImportError:` that stands in for them), are the
/// module's own.
fn guarded(body: impl IntoIterator<Item = Stmt>) -> Vec<Stmt> {
    let checking = |e: &Expr| match e {
        Expr::Name(n) => n.id.as_str() == "TYPE_CHECKING",
        Expr::Attribute(a) => a.attr.id.as_str() == "TYPE_CHECKING",
        _ => false,
    };
    let named = |e: &Expr| matches!(e, Expr::Name(n) if matches!(n.id.as_str(), "ImportError" | "ModuleNotFoundError"));
    let import_error = |h: &ast::ExceptHandler| {
        let ast::ExceptHandler::ExceptHandler(h) = h;
        match h.type_.as_deref() {
            Some(Expr::Tuple(t)) => t.elts.iter().all(named),
            Some(e) => named(e),
            None => false,
        }
    };
    body.into_iter()
        .flat_map(|s| match s {
            Stmt::If(i) if checking(&i.test) => guarded(i.body),
            Stmt::Try(t) if !t.handlers.is_empty() && t.handlers.iter().all(import_error) => guarded(t.body.into_iter().chain(t.orelse)),
            s => vec![s],
        })
        .collect()
}

/// Whether a test is `__name__ == "__main__"`: false when the module is
/// imported, so what it guards never runs then.
fn is_main(test: &Expr) -> bool {
    let Expr::Compare(c) = test else { return false };
    let main = |e: &Expr| matches!(e, Expr::StringLiteral(s) if s.value.to_str() == "__main__");
    let name = |e: &Expr| matches!(e, Expr::Name(n) if n.id.as_str() == "__name__");
    matches!((&*c.ops, &*c.operands), ([ast::CmpOp::Eq], [l, r]) if (name(l) && main(r)) || (main(l) && name(r)))
}

/// Why a decorator of `name` is refused.
fn decorated(name: &str) -> String {
    format!("a decorator may replace {name} with what tanny does not read")
}

fn docstring_dropped(body: &[Stmt]) -> &[Stmt] {
    match body {
        [Stmt::Expr(e), rest @ ..] if matches!(&*e.value, Expr::StringLiteral(_)) => rest,
        _ => body,
    }
}

/// Whether a body is `...`, with or without a docstring: no body at all.
fn is_stub(body: &[Stmt]) -> bool {
    match docstring_dropped(body) {
        [] => true,
        [Stmt::Expr(e)] => matches!(&*e.value, Expr::EllipsisLiteral(_)),
        _ => false,
    }
}

/// Where Python reports a parse error. A block not indented is reported
/// at the token that is not, or the file's last line, where ruff has the
/// statement whose block it is.
fn parse_error_at(parsed: &ruff_python_parser::Parsed<ast::ModModule>, e: &ruff_python_parser::ParseError, source: &str) -> TextSize {
    use ruff_python_ast::token::TokenKind as K;
    let last = TextSize::of(source).saturating_sub(1.into()); // the last line, blank or not
    if !e.error.to_string().starts_with("Expected an indented block") {
        return e.location.start().min(last); // at the end of the file: its last line, as CPython says
    }
    let mut after = parsed.tokens().iter().skip_while(|t| t.start() < e.location.start()).skip_while(|t| t.kind() != K::Newline);
    match after.find(|t| !matches!(t.kind(), K::Newline | K::NonLogicalNewline | K::Comment | K::Indent | K::Dedent)) {
        Some(t) => t.start(),
        None => last,
    }
}

/// The clauses an annotation may hold: a method's, a type's, a class's.
const CLAUSES: &[&str] = &[
    "Action",
    "Requires",
    "Ensures",
    "Modifies",
    "Where",
    "Assume",
    "Init",
    "Invariant",
    "ActionInvariant",
    "Property",
    "Fairness",
    "Cover",
];
const CLASS_CLAUSES: &[&str] = &["Assume", "Init", "Invariant", "ActionInvariant", "Property", "Fairness", "Cover"];

/// The methods that change their object, as temporal-typing's front-end has them.
const MUTATORS: &[&str] = &[
    "append",
    "extend",
    "insert",
    "pop",
    "remove",
    "clear",
    "sort",
    "reverse",
    "add",
    "discard",
    "update",
    "difference_update",
    "intersection_update",
    "symmetric_difference_update",
    "popitem",
    "setdefault",
];

impl Reader {
    pub(crate) fn new(roots: &[PathBuf], sources: &[(PathBuf, String)]) -> Self {
        Self {
            roots: roots.to_vec(),
            sources: sources.to_vec(),
            files: Vec::new(),
            program: Program::default(),
            specs: HashMap::new(),
            bases: HashMap::new(),
            types: RefCell::default(),
            values: RefCell::default(),
            opaque: Default::default(),
            plain: false,
        }
    }

    pub(crate) fn run(mut self, paths: &[PathBuf]) -> Program {
        let mut given = Vec::new();
        for p in paths {
            collect(p, &mut given);
        }
        given.sort();
        given.dedup();
        for p in given {
            self.open(&p, true);
        }
        // the modules the given files import, as far as the search roots hold them
        let mut i = 0;
        while i < self.files.len() {
            // a module, and each name it gives that may be a submodule
            let imports: Vec<(String, u32)> = self.files[i]
                .body
                .iter()
                .flat_map(|s| match s {
                    Stmt::ImportFrom(f) => {
                        let m = f.module.as_ref().map(|m| m.id.to_string()).unwrap_or_default();
                        let subs = f.names.iter().map(|a| (dotted(&m, &a.name.id), f.level)).collect::<Vec<_>>();
                        [vec![(m, f.level)], subs].concat()
                    }
                    Stmt::Import(f) => f.names.iter().map(|a| (a.name.id.to_string(), 0)).collect(),
                    _ => Vec::new(),
                })
                .collect();
            for (module, level) in imports {
                if let Some(path) = self.find_module(i, &module, level) {
                    self.open(&path, false);
                }
            }
            i += 1;
        }
        for f in 0..self.files.len() {
            self.check_imports(f);
            self.check_decorators(f);
            self.check_runtime(f);
        }
        for f in 0..self.files.len() {
            for s in 0..self.files[f].body.len() {
                // a name defined twice is its last definition, as Python binds it
                let name = match &self.files[f].body[s] {
                    Stmt::ClassDef(c) => c.name.id.to_string(),
                    Stmt::FunctionDef(d) => d.name.id.to_string(),
                    _ => continue,
                };
                if !matches!(self.sym(f, &name), Sym::Def(g, t) if (g, t) == (f, s)) {
                    continue;
                }
                if let Stmt::ClassDef(c) = &self.files[f].body[s]
                    && !self.plain
                    && self.declares(f, c)
                {
                    let q = format!("{}.{}", self.files[f].module, c.name.id);
                    self.spec_at(f, s, &q);
                }
                if let Stmt::FunctionDef(_) = &self.files[f].body[s]
                    && let Some(func) = self.function(f, s)
                {
                    self.program.functions.push(func);
                }
            }
        }
        // each file's module, which a contract of a function of a module not
        // read is found by, before a model reads one
        self.program.modules = self.files.iter().map(|f| (f.path.clone(), f.module.clone(), f.source.clone())).collect();
        if self.plain {
            for f in 0..self.files.len() {
                if self.files[f].given {
                    self.collect_plain_enums(f);
                    self.collect_plain_records(f);
                }
            }
        }
        for f in 0..self.files.len() {
            let mut globals: Vec<(PathBuf, String, Result<Value, String>)> = Vec::new();
            for s in &self.files[f].body {
                let target = match s {
                    Stmt::Assign(a) if a.targets.len() == 1 => &a.targets[0],
                    Stmt::AnnAssign(a) if a.value.is_some() => &*a.target,
                    _ => continue,
                };
                if let Expr::Name(n) = target
                    && !globals.iter().any(|g| g.1 == n.id.as_str())
                {
                    globals.push((self.files[f].path.clone(), n.id.to_string(), self.named(f, &n.id, 0).and_then(within_tla)));
                }
            }
            self.program.globals.extend(globals);
            let shadowed: Vec<_> = BUILTINS
                .iter()
                .filter(|b| !matches!(self.sym(f, b), Sym::Builtin(_)))
                .map(|b| (self.files[f].path.clone(), b.to_string()))
                .collect();
            self.program.shadowed.extend(shadowed);
            let path = self.files[f].path.clone();
            let mut bound: Vec<String> = Vec::new();
            for s in &self.files[f].body {
                match s {
                    Stmt::Import(imp) => bound.extend(
                        imp.names.iter().map(|a| a.asname.as_ref().unwrap_or(&a.name).id.split('.').next().unwrap_or_default().to_string()),
                    ),
                    Stmt::ImportFrom(imp) => bound.extend(imp.names.iter().map(|a| a.asname.as_ref().unwrap_or(&a.name).id.to_string())),
                    _ => {}
                }
            }
            bound.dedup();
            for name in &bound {
                match self.sym(f, name) {
                    Sym::Module(g) => {
                        let module = self.files[g].module.clone();
                        self.program.module_names.push((path.clone(), name.clone(), module.clone()));
                        self.program.imports_from.push((path.clone(), module));
                    }
                    Sym::Def(g, _) if g != f => self.program.imports_from.push((path.clone(), self.files[g].module.clone())),
                    _ => {
                        if let Some(q) = self.external_name(f, name) {
                            self.program.external.push((path.clone(), name.clone(), q));
                        }
                    }
                }
            }
            for s in &self.files[f].body {
                let Stmt::ImportFrom(imp) = s else { continue };
                for alias in &imp.names {
                    let name = alias.asname.as_ref().unwrap_or(&alias.name).id.as_str();
                    match self.sym(f, name) {
                        Sym::Lib(member) => self.program.lib.push((self.files[f].path.clone(), name.to_string(), member)),
                        Sym::Def(g, t) if g != f => {
                            if let Stmt::FunctionDef(d) = &self.files[g].body[t] {
                                let qualname = format!("{}.{}", self.files[g].module, d.name.id);
                                self.program.imported.push((self.files[f].path.clone(), name.to_string(), qualname));
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
        self.program.specs = self.specs_read();
        for f in 0..self.files.len() {
            if self.files[f].given && !self.plain {
                for s in 0..self.files[f].body.len() {
                    self.model(f, s);
                }
            }
        }
        // a class a model names is read as a specification there, though
        // nothing read it as one before
        self.program.specs = self.specs_read();
        for f in 0..self.files.len() {
            if self.files[f].given && self.plain {
                self.plain(f);
            }
        }
        for f in 0..self.files.len() {
            for s in 0..self.files[f].body.len() {
                if self.is_model_value_class(f, s) {
                    let name = self.class_def(f, s).map(|c| c.name.id.to_string()).unwrap_or_default();
                    if !self.program.sorts.contains(&name) {
                        self.program.sorts.push(name);
                    }
                }
            }
        }
        self.program.modules = self.files.iter().map(|f| (f.path.clone(), f.module.clone(), f.source.clone())).collect();
        self.program
    }

    /// The specifications read so far, in the order of the source.
    fn specs_read(&self) -> Vec<Spec> {
        let mut specs: Vec<Spec> = self.specs.values().flatten().cloned().collect();
        specs.sort_by(|a, b| a.loc.cmp(&b.loc));
        specs
    }

    fn open(&mut self, path: &Path, given: bool) {
        let canon = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
        if let Some(f) = self.files.iter_mut().find(|f| f.path.canonicalize().ok().as_ref() == Some(&canon)) {
            f.given |= given;
            return;
        }
        let module = module_name(path);
        let text = self.sources.iter().find(|(p, _)| p.canonicalize().ok().as_ref() == Some(&canon)).map(|(_, s)| s.clone());
        let source = match text.map_or_else(|| std::fs::read_to_string(path), Ok) {
            Ok(s) => s,
            Err(e) => {
                self.diag("syntax-error", Loc { path: path.into(), line: 1, column: 1 }, format!("cannot read: {e}"), None);
                return;
            }
        };
        let index = LineIndex::from_source_text(&source);
        if let Some(other) = self.files.iter().find(|f| f.module == module) {
            let message = format!("module {module} is already read from {}", other.path.display());
            self.diag("duplicate-module", Loc { path: path.into(), line: 1, column: 1 }, message, None);
            return;
        }
        // what the parser or only the compiler rejects: the module is not read
        let parsed = ruff_python_parser::parse_unchecked_source(&source, ruff_python_ast::PySourceType::Python);
        let parsed = match parsed.errors().first() {
            Some(e) => Err((parse_error_at(&parsed, e, &source), e.error.to_string())),
            None => {
                let body: Vec<Stmt> = parsed.into_syntax().body.into_iter().collect();
                crate::syntax::syntax_error(&body, &source).map_or(Ok(body), Err)
            }
        };
        let (body, undefined) = match parsed {
            Ok(mut body) => {
                let undefined = crate::undefined::undefined(&body);
                unquote(&source, &mut body);
                // plain code is what runs, not what a type checker reads
                (if self.plain { body } else { guarded(body) }, undefined)
            }
            Err((at, message)) => {
                let lc = index.line_column(at, &source);
                let loc = Loc { path: path.into(), line: lc.line.get(), column: lc.column.get() };
                self.diag("syntax-error", loc, message, None);
                (Vec::new(), Vec::new())
            }
        };
        self.files.push(File { path: path.into(), module, source, index, body, given });
        for (at, message) in undefined {
            let loc = self.loc(self.files.len() - 1, at);
            self.diag("unknown-name", loc, message, None);
        }
    }

    fn find_module(&self, file: usize, module: &str, level: u32) -> Option<PathBuf> {
        let here = self.files[file].path.parent().unwrap_or(Path::new(".")).to_path_buf();
        let mut bases: Vec<PathBuf> = Vec::new();
        if level > 0 {
            let mut d = here.clone();
            for _ in 1..level {
                d = d.parent()?.to_path_buf();
            }
            bases.push(d);
        } else {
            bases.extend(self.roots.iter().cloned());
            bases.push(package_root(&here));
        }
        let rel: PathBuf = module.split('.').filter(|p| !p.is_empty()).collect();
        for b in bases {
            for candidate in [b.join(&rel).with_extension("py"), b.join(&rel).join("__init__.py")] {
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
        None
    }

    fn loc(&self, file: usize, offset: TextSize) -> Loc {
        let f = &self.files[file];
        let lc = f.index.line_column(offset, &f.source);
        Loc { path: f.path.clone(), line: lc.line.get(), column: lc.column.get() }
    }

    fn diag(&mut self, code: &'static str, loc: Loc, message: String, unit: Option<String>) {
        self.report(Diagnostic { code, severity: Severity::Error, loc, message, unit });
    }

    /// A diagnostic, once: a spec read as itself and as a base finds its faults twice.
    fn report(&mut self, d: Diagnostic) {
        if !self.program.diagnostics.contains(&d) {
            self.program.diagnostics.push(d);
        }
    }

    /// Refuses `**` among a call's arguments: what it names is not read.
    fn named_only(&mut self, file: usize, call: &ast::ExprCall, message: &str, unit: &Option<String>) {
        for kw in call.arguments.keywords.iter().filter(|k| k.arg.is_none()) {
            let loc = self.loc(file, kw.value.range().start());
            self.diag("unsupported", loc, message.into(), unit.clone());
        }
    }

    fn warn(&mut self, code: &'static str, loc: Loc, message: String, unit: Option<String>) {
        self.report(Diagnostic { code, severity: Severity::Warning, loc, message, unit });
    }

    // == Names ==

    /// What `name` is bound to at the module level of `file`.
    /// A field's default, as the dataclass makes it: `field(default=e)` is
    /// `e`, `field(default_factory=f)` is `f()`, and `field()` is none.
    fn default(&self, file: usize, value: &Expr) -> Option<Expr> {
        let Expr::Call(c) = value else { return Some(value.clone()) };
        let is_field = self.dataclass_lib(file, &c.func).as_deref() == Some("field");
        if !is_field {
            return Some(value.clone());
        }
        let kw = |k: &str| c.arguments.keywords.iter().find(|x| x.arg.as_ref().is_some_and(|a| a.id.as_str() == k)).map(|x| &x.value);
        if let Some(e) = kw("default") {
            return Some(e.clone());
        }
        match kw("default_factory")? {
            Expr::Lambda(l) if l.parameters.is_none() => Some((*l.body).clone()),
            f => {
                // the call field(...) itself, made f()
                let mut call = c.clone();
                call.func = Box::new(f.clone());
                call.arguments.args = Default::default();
                call.arguments.keywords = Default::default();
                Some(Expr::Call(call))
            }
        }
    }

    fn sym(&self, file: usize, name: &str) -> Sym {
        self.sym_depth(file, name, 0)
    }

    fn sym_depth(&self, file: usize, name: &str, depth: usize) -> Sym {
        if depth > 32 {
            return Sym::Unknown;
        }
        let mut found = None;
        for (i, s) in self.files[file].body.iter().enumerate() {
            match s {
                Stmt::ClassDef(c) if c.name.id.as_str() == name => found = Some(Sym::Def(file, i)),
                Stmt::FunctionDef(d) if d.name.id.as_str() == name => found = Some(Sym::Def(file, i)),
                Stmt::Assign(a) if a.targets.iter().any(|t| matches!(t, Expr::Name(n) if n.id.as_str() == name)) => {
                    found = Some(Sym::Def(file, i))
                }
                Stmt::AnnAssign(a) if matches!(&*a.target, Expr::Name(n) if n.id.as_str() == name) => found = Some(Sym::Def(file, i)),
                Stmt::Import(imp) => {
                    for alias in &imp.names {
                        // import a.b binds a; import a.b as c binds a.b
                        let module = match &alias.asname {
                            Some(_) => alias.name.id.as_str(),
                            None => alias.name.id.split('.').next().unwrap_or_default(),
                        };
                        if alias.asname.as_ref().unwrap_or(&alias.name).id.as_str().split('.').next() == Some(name) {
                            found = Some(match module {
                                "temporal_typing" => Sym::LibModule,
                                "typing" | "typing_extensions" => Sym::TypingModule,
                                "enum" => Sym::EnumModule,
                                "dataclasses" => Sym::DataclassModule,
                                _ => match self.find_module(file, module, 0).and_then(|p| self.file_of(&p)) {
                                    Some(f) => Sym::Module(f),
                                    None => Sym::Builtin(String::new()),
                                },
                            });
                        }
                    }
                }
                Stmt::ImportFrom(imp) => {
                    let module = imp.module.as_ref().map(|m| m.id.as_str()).unwrap_or("");
                    for alias in &imp.names {
                        let bound = alias.asname.as_ref().unwrap_or(&alias.name).id.as_str();
                        if bound != name {
                            continue;
                        }
                        let member = alias.name.id.to_string();
                        found = Some(match module {
                            "temporal_typing" if imp.level == 0 => Sym::Lib(member),
                            "typing" | "typing_extensions" if imp.level == 0 => Sym::Typing(member),
                            "enum" if imp.level == 0 => Sym::Enum(member),
                            "dataclasses" if imp.level == 0 => Sym::Dataclass(member),
                            "__future__" | "collections" | "abc" if imp.level == 0 => Sym::Builtin(member),
                            _ => match self.find_module(file, module, imp.level) {
                                Some(path) => match self.file_of(&path) {
                                    Some(other) => match self.sym_depth(other, &member, depth + 1) {
                                        // from . import lib: a submodule
                                        Sym::Unknown => self
                                            .find_module(file, &dotted(module, &member), imp.level)
                                            .and_then(|p| self.file_of(&p))
                                            .map_or(Sym::Unknown, Sym::Module),
                                        s => s,
                                    },
                                    None => Sym::Unresolved(module.to_string()),
                                },
                                None => Sym::Unresolved(module.to_string()),
                            },
                        });
                    }
                }
                _ => {}
            }
        }
        found.unwrap_or_else(|| if BUILTINS.contains(&name) { Sym::Builtin(name.to_string()) } else { Sym::Unknown })
    }

    /// Each name `from m import name` imports is one `m` gives, as
    /// temporal-typing's front-end has it; a relative import stays in its package.
    /// Refuses a name of temporal_typing used as a decorator: only @spec
    /// is one, and only of a class; every definition, however nested.
    fn check_decorators(&mut self, file: usize) {
        use ruff_python_ast::statement_visitor::{StatementVisitor, walk_stmt};
        struct Defs(Vec<(Vec<ast::Decorator>, bool)>);
        impl<'a> StatementVisitor<'a> for Defs {
            fn visit_stmt(&mut self, s: &'a Stmt) {
                match s {
                    Stmt::ClassDef(c) => self.0.push((c.decorator_list.to_vec(), true)),
                    Stmt::FunctionDef(d) => self.0.push((d.decorator_list.to_vec(), false)),
                    _ => {}
                }
                walk_stmt(self, s);
            }
        }
        let mut defs = Defs(Vec::new());
        defs.visit_body(&self.files[file].body);
        let mut found = Vec::new();
        for (decorators, class) in defs.0 {
            for d in &decorators {
                let named = match &d.expression {
                    Expr::Call(c) => &*c.func,
                    e => e,
                };
                let Some(m) = self.lib(file, named).filter(|m| crate::names::exported("temporal_typing", m)) else { continue };
                if m == "spec" && class {
                    continue;
                }
                let why = if m == "spec" { "@spec decorates a class only".into() } else { format!("{m} is not a decorator") };
                found.push((d.expression.range().start(), why));
            }
        }
        for (at, why) in found {
            let loc = self.loc(file, at);
            self.diag("misplaced-clause", loc, why, None);
        }
    }

    /// Refuses what runs when the module is imported and may change what
    /// tanny reads as declared: a statement at its top level other than a
    /// definition, an import or a name bound; a decorator other than
    /// `@property`, `@spec` and `@dataclass` (not frozen, whose writes
    /// raise); and in a class, a statement that branches or loops, a
    /// metaclass, or a special method that changes how its attributes are
    /// read or written, its values compared, or its subclasses made.
    fn check_runtime(&mut self, file: usize) {
        let mut found: Vec<(TextSize, String)> = Vec::new();
        let body = &self.files[file].body;
        for s in body {
            let what = match s {
                Stmt::Import(_) | Stmt::ImportFrom(_) | Stmt::FunctionDef(_) | Stmt::ClassDef(_) | Stmt::Pass(_) | Stmt::TypeAlias(_) => {
                    continue;
                }
                Stmt::Assign(a) if a.targets.iter().all(|t| matches!(t, Expr::Name(_))) => continue,
                Stmt::AnnAssign(a) if matches!(&*a.target, Expr::Name(_)) => continue,
                Stmt::AugAssign(a) if matches!(&*a.target, Expr::Name(_)) => continue,
                Stmt::Expr(e) if matches!(&*e.value, Expr::StringLiteral(_) | Expr::EllipsisLiteral(_)) => continue,
                Stmt::If(i) if is_main(&i.test) => continue,
                Stmt::If(i) if self.plain && plain::never_run(body, i) => continue,
                Stmt::Assign(_) | Stmt::AnnAssign(_) | Stmt::AugAssign(_) => "an assignment to what is not a name",
                Stmt::Expr(_) => "a statement that calls",
                _ => "a statement that is not a definition",
            };
            found
                .push((s.range().start(), format!("{what} runs when the module is imported, and may change what tanny reads as declared")));
        }
        let mut classes: Vec<&ast::StmtClassDef> = body.iter().filter_map(|s| s.as_class_def_stmt()).collect();
        let mut defs: Vec<&ast::StmtFunctionDef> = body.iter().filter_map(|s| s.as_function_def_stmt()).collect();
        while let Some(c) = classes.pop() {
            for d in &c.decorator_list {
                let named = match &d.expression {
                    Expr::Call(call) => &*call.func,
                    e => e,
                };
                let frozen = matches!(&d.expression, Expr::Call(call) if call.arguments.keywords.iter().any(|k| k.arg.as_ref().is_some_and(|a| a.id.as_str() == "frozen")));
                let dataclass = self.dataclass_lib(file, named).as_deref() == Some("dataclass");
                if self.lib(file, named).is_some() || (dataclass && (!frozen || self.plain)) {
                    continue;
                }
                let why =
                    if frozen { "a frozen dataclass raises at each write to its fields".into() } else { decorated(c.name.id.as_str()) };
                found.push((d.expression.range().start(), why));
            }
            if let Some(k) =
                c.arguments.iter().flat_map(|a| a.keywords.iter()).find(|k| k.arg.as_ref().is_some_and(|a| a.id.as_str() == "metaclass"))
            {
                found.push((k.range().start(), format!("a metaclass may change what {} declares", c.name.id)));
            }
            for s in &c.body {
                match s {
                    Stmt::ClassDef(inner) => classes.push(inner),
                    Stmt::FunctionDef(d) => {
                        let name = d.name.id.as_str();
                        if name.starts_with("__")
                            && name.ends_with("__")
                            && !matches!(name, "__init__" | "__post_init__" | "__repr__" | "__str__")
                        {
                            found.push((
                                d.range().start(),
                                format!("{name} changes what Python does with {}, which tanny does not follow", c.name.id),
                            ));
                        }
                        defs.push(d);
                    }
                    Stmt::If(_) | Stmt::For(_) | Stmt::While(_) | Stmt::With(_) | Stmt::Try(_) | Stmt::Match(_) => found.push((
                        s.range().start(),
                        format!("a statement that branches or loops in {} decides what it declares as it runs", c.name.id),
                    )),
                    _ => {}
                }
            }
        }
        for d in defs {
            for dec in &d.decorator_list {
                let named = match &dec.expression {
                    Expr::Call(call) => &*call.func,
                    e => e,
                };
                if self.lib(file, named).is_some() || matches!(self.resolve(file, named), Sym::Builtin(b) if b == "property") {
                    continue;
                }
                found.push((dec.expression.range().start(), decorated(d.name.id.as_str())));
            }
        }
        for (at, why) in found {
            let loc = self.loc(file, at);
            self.diag("unsupported", loc, why, None);
        }
    }

    fn check_imports(&mut self, file: usize) {
        let mut found = Vec::new();
        for s in &self.files[file].body {
            let Stmt::ImportFrom(imp) = s else { continue };
            let module = imp.module.as_ref().map_or("", |m| m.id.as_str());
            if imp.level as usize > package_depth(&self.files[file].path) + 1 {
                found.push((imp.range.start(), "unresolved-import", "this relative import goes above the top package".to_string()));
                continue;
            }
            let given = crate::names::NAMES.iter().find(|(m, _)| imp.level == 0 && *m == module).map(|(_, names)| *names);
            let local = self.find_module(file, module, imp.level).and_then(|p| self.file_of(&p));
            for a in imp.names.iter().filter(|a| a.name.id.as_str() != "*") {
                let name = a.name.id.as_str();
                let missing = match (given, local) {
                    (Some(names), _) => !names.contains(&name),
                    (None, Some(g)) => {
                        matches!(self.sym(g, name), Sym::Unknown | Sym::Builtin(_))
                            && self.find_module(file, &dotted(module, name), imp.level).is_none()
                    }
                    (None, None) => false, // unresolved: reported where it is used
                };
                if missing {
                    let what = if given.is_some() { "has" } else { "defines" };
                    let m = local.map_or(module.to_string(), |g| self.files[g].module.clone());
                    found.push((a.range.start(), "unknown-name", format!("{m} {what} no '{name}'")));
                }
            }
        }
        for (at, code, message) in found {
            let loc = self.loc(file, at);
            self.diag(code, loc, message, None);
        }
    }

    /// What a name, or a module's member `m.name`, is bound to.
    fn resolve(&self, file: usize, e: &Expr) -> Sym {
        match e {
            Expr::Name(n) => self.sym(file, &n.id),
            Expr::Attribute(a) => match self.resolve(file, &a.value) {
                Sym::Module(f) => self.sym(f, &a.attr.id),
                Sym::LibModule => Sym::Lib(a.attr.id.to_string()),
                Sym::TypingModule => Sym::Typing(a.attr.id.to_string()),
                Sym::EnumModule => Sym::Enum(a.attr.id.to_string()),
                Sym::DataclassModule => Sym::Dataclass(a.attr.id.to_string()),
                Sym::Unresolved(m) => Sym::Unresolved(m),
                _ => Sym::Unknown,
            },
            _ => Sym::Unknown,
        }
    }

    /// The qualified name of what `e` names from a module tanny does not
    /// read, as `json.loads` of `json.loads` after `import json`.
    fn external(&self, file: usize, e: &Expr) -> Option<String> {
        match e {
            Expr::Name(n) => self.external_name(file, &n.id),
            Expr::Attribute(a) => self.external(file, &a.value).map(|q| format!("{q}.{}", a.attr.id)),
            _ => None,
        }
    }

    /// The qualified name of a module-level name an import binds to a module
    /// tanny does not read, or to a name from one: `json` of `import json`,
    /// `json.loads` of `from json import loads`.
    fn external_name(&self, file: usize, name: &str) -> Option<String> {
        if !matches!(self.sym(file, name), Sym::Unresolved(_)) && !matches!(self.sym(file, name), Sym::Builtin(b) if b.is_empty()) {
            return None;
        }
        let mut found = None;
        for s in &self.files[file].body {
            match s {
                Stmt::Import(imp) => {
                    for alias in &imp.names {
                        let first = alias.name.id.split('.').next().unwrap_or_default();
                        match &alias.asname {
                            Some(a) if a.id.as_str() == name => found = Some(alias.name.id.to_string()),
                            None if first == name => found = Some(first.to_string()),
                            _ => {}
                        }
                    }
                }
                Stmt::ImportFrom(imp) if imp.level == 0 => {
                    let module = imp.module.as_ref().map(|m| m.id.as_str()).unwrap_or("");
                    for alias in &imp.names {
                        if alias.asname.as_ref().unwrap_or(&alias.name).id.as_str() == name {
                            found = Some(format!("{module}.{}", alias.name.id));
                        }
                    }
                }
                _ => {}
            }
        }
        found
    }

    fn file_of(&self, path: &Path) -> Option<usize> {
        let canon = path.canonicalize().ok()?;
        self.files.iter().position(|f| f.path.canonicalize().ok().as_ref() == Some(&canon))
    }

    /// The `temporal_typing` member an expression names, if any.
    fn lib(&self, file: usize, e: &Expr) -> Option<String> {
        match e {
            Expr::Name(n) => match self.sym(file, &n.id) {
                Sym::Lib(m) => Some(m),
                _ => None,
            },
            Expr::Attribute(a) => match &*a.value {
                Expr::Name(n) if matches!(self.sym(file, &n.id), Sym::LibModule) => Some(a.attr.id.to_string()),
                _ => None,
            },
            _ => None,
        }
    }

    fn typing(&self, file: usize, e: &Expr) -> Option<String> {
        match e {
            Expr::Name(n) => match self.sym(file, &n.id) {
                Sym::Typing(m) => Some(m),
                _ => None,
            },
            Expr::Attribute(a) => match &*a.value {
                Expr::Name(n) if matches!(self.sym(file, &n.id), Sym::TypingModule) => Some(a.attr.id.to_string()),
                _ => None,
            },
            _ => None,
        }
    }

    fn enum_lib(&self, file: usize, e: &Expr) -> Option<String> {
        match e {
            Expr::Name(n) => match self.sym(file, &n.id) {
                Sym::Enum(m) => Some(m),
                _ => None,
            },
            Expr::Attribute(a) => match &*a.value {
                Expr::Name(n) if matches!(self.sym(file, &n.id), Sym::EnumModule) => Some(a.attr.id.to_string()),
                _ => None,
            },
            _ => None,
        }
    }

    fn is_enum_class(&self, file: usize, c: &ast::StmtClassDef) -> bool {
        c.arguments.as_ref().is_some_and(|args| {
            args.keywords.is_empty() && matches!(&args.args[..], [b] if self.enum_lib(file, b).as_deref() == Some("Enum"))
        })
    }

    fn dataclass_lib(&self, file: usize, e: &Expr) -> Option<String> {
        match e {
            Expr::Name(n) => match self.sym(file, &n.id) {
                Sym::Dataclass(m) => Some(m),
                _ => None,
            },
            Expr::Attribute(a) => match &*a.value {
                Expr::Name(n) if matches!(self.sym(file, &n.id), Sym::DataclassModule) => Some(a.attr.id.to_string()),
                _ => None,
            },
            _ => None,
        }
    }

    /// The library member a call calls.
    fn lib_call<'e>(&self, file: usize, e: &'e Expr) -> Option<(String, &'e ast::ExprCall)> {
        match e {
            Expr::Call(c) => self.lib(file, &c.func).map(|m| (m, c)),
            _ => None,
        }
    }

    /// Whether a class declares a specification: @spec, a field with a
    /// role, or a method's annotation that names temporal_typing. A model
    /// or a refinement reads any class it names as one.
    fn declares(&self, file: usize, c: &ast::StmtClassDef) -> bool {
        let spec = |e: &Expr| self.lib(file, e).as_deref() == Some("spec");
        c.decorator_list.iter().any(|d| spec(&d.expression) || matches!(&d.expression, Expr::Call(c) if spec(&c.func)))
            || c.body.iter().any(|s| match s {
                Stmt::AnnAssign(a) => self.role(file, &a.annotation).is_some(),
                Stmt::FunctionDef(d) => d.returns.as_deref().is_some_and(|r| self.mentions_lib(file, r)),
                _ => false,
            })
    }

    /// The type of the alias at `stmt`, `Annotated[T, Where(...)]`, when
    /// only a Where of it does not read: one its front-end reports and drops.
    fn where_fails(&self, file: usize, stmt: usize) -> Option<Type> {
        let Stmt::Assign(a) = &self.files[file].body[stmt] else { return None };
        let Expr::Subscript(s) = &*a.value else { return None };
        let Expr::Tuple(t) = &*s.slice else { return None };
        if self.typing(file, &s.value).as_deref() != Some("Annotated") {
            return None;
        }
        let base = self.ty(file, &t.elts[0]).ok()?;
        t.elts[1..].iter().any(|e| matches!(self.where_(file, e), Some(Err(_)))).then_some(base)
    }

    /// A class clause called in an annotation, Init(...) or the like.
    fn class_clause(&self, file: usize, e: &Expr) -> Option<String> {
        use ruff_python_ast::visitor::{Visitor, walk_expr};
        struct Calls<'r> {
            reader: &'r Reader,
            file: usize,
            found: Option<String>,
        }
        impl<'a> Visitor<'a> for Calls<'_> {
            fn visit_expr(&mut self, e: &'a Expr) {
                if self.found.is_none()
                    && let Some((m, _)) = self.reader.lib_call(self.file, e)
                    && CLASS_CLAUSES.contains(&m.as_str())
                {
                    self.found = Some(m);
                }
                walk_expr(self, e);
            }
        }
        let mut calls = Calls { reader: self, file, found: None };
        calls.visit_expr(e);
        calls.found
    }

    /// The opaque functions the bodies of the actions named call, each once:
    /// those marked `Opaque()`, and by the name of the function `Opaque(f)`
    /// makes one the contract of.
    fn opaque_called(&self, spec: &Spec, actions: &[String]) -> Vec<Function> {
        self.called(spec, actions, &|file, c| match self.resolve(file, &c.func) {
            Sym::Def(..) => self.called_function(file, &c.func).filter(|f| f.opaque),
            _ => self.external(file, &c.func).and_then(|q| self.program.stub(&self.files[file].path, &q)).cloned(),
        })
    }

    /// The functions of another module with a contract and a body read that
    /// the bodies of the actions named call, each once: where tanny cannot
    /// read the body, a call is by the contract, trusted.
    fn contracts_called(&self, spec: &Spec, actions: &[String]) -> Vec<Function> {
        self.called(spec, actions, &|file, c| {
            self.called_function(file, &c.func).filter(|f| {
                !f.opaque
                    && !(f.requires.is_empty() && f.ensures.is_empty())
                    && f.qualname.rsplit_once('.').map(|(m, _)| m) != Some(self.files[file].module.as_str())
            })
        })
    }

    /// The function a call's callee names, if one tanny read.
    fn called_function(&self, file: usize, callee: &Expr) -> Option<Function> {
        let Sym::Def(f, s) = self.resolve(file, callee) else { return None };
        let Stmt::FunctionDef(d) = &self.files[f].body[s] else { return None };
        self.program.function(&format!("{}.{}", self.files[f].module, d.name.id)).cloned()
    }

    /// The functions the bodies of the actions named call that `pick` gives, each once.
    fn called(&self, spec: &Spec, actions: &[String], pick: &dyn Fn(usize, &ast::ExprCall) -> Option<Function>) -> Vec<Function> {
        use ruff_python_ast::visitor::{Visitor, walk_expr};
        struct Calls<'r> {
            file: usize,
            found: Vec<Function>,
            pick: &'r dyn Fn(usize, &ast::ExprCall) -> Option<Function>,
        }
        impl<'a> Visitor<'a> for Calls<'_> {
            fn visit_expr(&mut self, e: &'a Expr) {
                if let Expr::Call(c) = e
                    && let Some(func) = (self.pick)(self.file, c)
                    && !self.found.iter().any(|g| g.qualname == func.qualname)
                {
                    self.found.push(func);
                }
                walk_expr(self, e);
            }
        }
        let mut found = Vec::new();
        for a in spec.actions.iter().filter(|a| actions.contains(&a.name)) {
            let (Some(body), Some(file)) = (&a.body, self.files.iter().position(|f| f.path == a.loc.path)) else { continue };
            let mut calls = Calls { file, found, pick };
            for s in body {
                calls.visit_stmt(s);
            }
            found = calls.found;
        }
        found
    }

    /// Whether an annotation names anything of temporal_typing.
    fn mentions_lib(&self, file: usize, e: &Expr) -> bool {
        use ruff_python_ast::visitor::{Visitor, walk_expr};
        struct Names<'r> {
            reader: &'r Reader,
            file: usize,
            found: bool,
        }
        impl<'a> Visitor<'a> for Names<'_> {
            fn visit_expr(&mut self, e: &'a Expr) {
                self.found |= matches!(e, Expr::Name(_) | Expr::Attribute(_)) && self.reader.lib(self.file, e).is_some();
                walk_expr(self, e);
            }
        }
        let mut names = Names { reader: self, file, found: false };
        names.visit_expr(e);
        names.found
    }

    fn class_def(&self, file: usize, stmt: usize) -> Option<&ast::StmtClassDef> {
        match &self.files[file].body[stmt] {
            Stmt::ClassDef(c) => Some(c),
            _ => None,
        }
    }

    fn is_model_value_class(&self, file: usize, stmt: usize) -> bool {
        self.class_def(file, stmt).is_some_and(|c| {
            c.arguments.iter().flat_map(|a| a.args.iter()).any(|b| {
                self.lib(file, b).as_deref() == Some("ModelValue")
                    || matches!(b, Expr::Name(n) if matches!(self.sym(file, &n.id), Sym::Def(f, s) if self.is_model_value_class(f, s)))
            })
        })
    }

    // == Types ==

    fn ty(&self, file: usize, e: &Expr) -> Result<Type, String> {
        self.ty_depth(file, e, 0)
    }

    /// The type a plain class in `e` would give, as a variable of a type
    /// tanny does not check: a field so typed is refused, yet still known.
    fn opaque_ty(&self, file: usize, e: &Expr) -> Result<Type, String> {
        self.opaque.set(true);
        let t = self.ty(file, e);
        self.opaque.set(false);
        t
    }

    fn ty_depth(&self, file: usize, e: &Expr, depth: usize) -> Result<Type, String> {
        if depth > 64 {
            return Err("a type nested too deeply".into());
        }
        let sub = |e: &Expr| self.ty_depth(file, e, depth + 1);
        match e {
            Expr::NoneLiteral(_) => Ok(Type::None),
            Expr::StringLiteral(s) => {
                let parsed = ruff_python_parser::parse_expression(s.value.to_str()).map_err(|e| e.to_string())?;
                sub(&parsed.into_syntax().body)
            }
            Expr::BinOp(b) if b.op == ast::Operator::BitOr => Ok(union(vec![sub(&b.left)?, sub(&b.right)?])),
            Expr::Name(n) => match self.sym(file, &n.id) {
                Sym::Builtin(b) => match b.as_str() {
                    "int" => Ok(Type::Int),
                    "bool" => Ok(Type::Bool),
                    "str" => Ok(Type::Str),
                    "list" | "tuple" | "set" | "frozenset" | "dict" => Err(format!("a bare {b} says nothing of what it holds")),
                    _ => Err(format!("{b} is not a type a checker can check")),
                },
                Sym::Def(f, s) => {
                    if self.opaque.get()
                        && self.class_def(f, s).is_some()
                        && !self.is_model_value_class(f, s)
                        && self.program.enum_members(&self.files[f].path, &n.id).is_none()
                        && self.program.record(&self.files[f].path, &n.id).is_none()
                    {
                        return Ok(Type::Var(n.id.to_string()));
                    }
                    if let Some(t) = self.types.borrow().get(&(f, s)) {
                        return t.clone();
                    }
                    let t = self.named_type(f, s, &n.id, depth);
                    self.types.borrow_mut().insert((f, s), t.clone());
                    t
                }
                Sym::Unresolved(m) => Err(format!("{} is imported from {m}, which no search root holds", n.id)),
                _ => Err(format!("{} is not a type a checker can check", n.id)),
            },
            Expr::Subscript(s) => {
                let args: Vec<&Expr> = match &*s.slice {
                    Expr::Tuple(t) => t.elts.iter().collect(),
                    one => vec![one],
                };
                if let Some(t) = self.typing(file, &s.value) {
                    return match t.as_str() {
                        "Optional" => Ok(union(vec![sub(args[0])?, Type::None])),
                        "Union" => Ok(union(args.iter().map(|a| sub(a)).collect::<Result<_, _>>()?)),
                        "Literal" => Ok(Type::Literal(args.iter().map(|a| self.literal(file, a)).collect::<Result<_, _>>()?)),
                        "Annotated" => {
                            let base = sub(args[0])?;
                            if let Some((m, _)) =
                                args[1..].iter().filter_map(|a| self.lib_call(file, a)).find(|(m, _)| !CLAUSES.contains(&m.as_str()))
                            {
                                return Err(format!("{m}(...) is not metadata a type takes"));
                            }
                            let wheres = args[1..].iter().filter_map(|a| self.where_(file, a)).collect::<Result<Vec<_>, _>>()?;
                            Ok(if wheres.is_empty() { base } else { Type::Alias { name: String::new(), base: Box::new(base), wheres } })
                        }
                        other => Err(format!("{other}[...] is not a type a checker can check")),
                    };
                }
                if let Expr::Name(n) = &*s.value
                    && let Sym::Builtin(b) = self.sym(file, &n.id)
                {
                    return match (b.as_str(), args.as_slice()) {
                        ("tuple", [t, Expr::EllipsisLiteral(_)]) => Ok(Type::Seq { elem: Box::new(sub(t)?), list: false }),
                        ("list", [t]) => Ok(Type::Seq { elem: Box::new(sub(t)?), list: true }),
                        (s @ ("set" | "frozenset"), [t]) => Ok(Type::Set { elem: Box::new(sub(t)?), frozen: s == "frozenset" }),
                        ("dict", [k, v]) => Ok(Type::Dict(Box::new(sub(k)?), Box::new(sub(v)?))),
                        _ => Err(format!("{b}[...] of this form is not a type a checker can check")),
                    };
                }
                Err("this type is not one a checker can check".into())
            }
            _ => Err("this type is not one a checker can check".into()),
        }
    }

    fn named_type(&self, file: usize, stmt: usize, name: &str, depth: usize) -> Result<Type, String> {
        match &self.files[file].body[stmt] {
            Stmt::ClassDef(_) if self.is_model_value_class(file, stmt) => Ok(Type::Model(name.to_string())),
            Stmt::ClassDef(_) if self.program.enum_members(&self.files[file].path, name).is_some() => Ok(Type::Enum(name.to_string())),
            Stmt::ClassDef(_) if self.program.record(&self.files[file].path, name).is_some() => Ok(Type::Record(name.to_string())),
            Stmt::Assign(a) => {
                if let Expr::Call(c) = &*a.value
                    && self.typing(file, &c.func).as_deref() == Some("TypeVar")
                {
                    return Ok(Type::Var(name.to_string()));
                }
                let base = self.ty_depth(file, &a.value, depth + 1)?;
                Ok(match base {
                    Type::Alias { name: n, base, wheres } if n.is_empty() => Type::Alias { name: name.to_string(), base, wheres },
                    base => Type::Alias { name: name.to_string(), base: Box::new(base), wheres: Vec::new() },
                })
            }
            _ => Err(format!("{name} is not a type a checker can check")),
        }
    }

    /// A `Where(...)` in an `Annotated`: its predicate, or why it is none.
    fn where_(&self, file: usize, e: &Expr) -> Option<Result<Lambda, String>> {
        let (m, c) = self.lib_call(file, e)?;
        (m == "Where").then(|| {
            let l = self.lambda_arg(file, c).map_err(|(_, _, why)| why)?;
            if l.params.len() != 1 {
                return Err("a Where takes one parameter, the value".into());
            }
            Ok(l)
        })
    }

    /// A clause's predicate and description, `Clause(lambda ..., "description")`,
    /// or the error temporal-typing's front-end gives it: its code, where, and why.
    fn lambda_arg(&self, file: usize, c: &ast::ExprCall) -> Result<Lambda, (&'static str, TextSize, String)> {
        let label = spelled(&c.func);
        let mut args: Vec<&Expr> = c.arguments.args.iter().collect();
        for kw in &c.arguments.keywords {
            match kw.arg.as_ref().map(|a| a.id.as_str()) {
                Some("description") if args.len() <= 1 => args.push(&kw.value),
                Some("predicate") if args.is_empty() => args.insert(0, &kw.value),
                k => return Err(("bad-clause", kw.range.start(), format!("{label} takes no argument {}", k.unwrap_or("**")))),
            }
        }
        let (first, description) = match args[..] {
            [first] => (first, None),
            [first, Expr::StringLiteral(d)] => (first, Some(d.value.to_str().to_string())),
            [_, d] => return Err(("bad-clause", d.range().start(), format!("{label}'s description is a string literal"))),
            _ => return Err(("bad-clause", c.range().start(), format!("{label} takes a predicate and an optional description"))),
        };
        match first {
            Expr::Lambda(l)
                if l.parameters.as_ref().is_some_and(|p| {
                    p.iter_non_variadic_params().count() != p.len()
                        || !p.posonlyargs.is_empty()
                        || p.iter_non_variadic_params().any(|x| x.default.is_some())
                }) =>
            {
                Err(("unsupported", l.range.start(), format!("{label}'s lambda takes plain parameters only")))
            }
            _ => match (self.lambda(file, first), self.resolve(file, first)) {
                (Some(l), _) => Ok(Lambda { description, ..l }),
                (None, Sym::Unresolved(m)) => Err((
                    "unresolved-import",
                    first.range().start(),
                    format!("{} is imported from {m}, which no search root holds", spelled(first)),
                )),
                (None, _) => {
                    let written = &self.files[file].source[first.range()];
                    Err(("bad-clause", first.range().start(), format!("{label} takes a lambda or a module-level function, not {written}")))
                }
            },
        }
    }

    /// A clause's predicate, its error reported.
    fn predicate(&mut self, file: usize, c: &ast::ExprCall, unit: &Option<String>) -> Option<Lambda> {
        self.lambda_arg(file, c)
            .map_err(|(code, at, message)| {
                let loc = self.loc(file, at);
                self.diag(code, loc, message, unit.clone());
            })
            .ok()
    }

    /// A predicate: a lambda, or a module-level function.
    fn lambda(&self, file: usize, e: &Expr) -> Option<Lambda> {
        match e {
            Expr::Lambda(l) => Some(Lambda {
                params: l.parameters.iter().flat_map(|p| p.iter_non_variadic_params()).map(|p| p.parameter.name.id.to_string()).collect(),
                body: Ok((*l.body).clone()),
                loc: self.loc(file, l.range.start()),
                description: None,
            }),
            Expr::Name(_) | Expr::Attribute(_) => {
                let Sym::Def(f, s) = self.resolve(file, e) else { return None };
                let Stmt::FunctionDef(d) = &self.files[f].body[s] else { return None };
                let body = match docstring_dropped(&d.body) {
                    [Stmt::Return(ast::StmtReturn { value: Some(v), .. })] => Ok((**v).clone()),
                    _ => Err(format!("the predicate function {} is one return statement", d.name.id)),
                };
                Some(Lambda {
                    params: d.parameters.iter_non_variadic_params().map(|p| p.parameter.name.id.to_string()).collect(),
                    body,
                    loc: self.loc(f, d.name.range.start()),
                    description: None,
                })
            }
            _ => None,
        }
    }

    // == Specifications ==

    fn spec_at(&mut self, file: usize, stmt: usize, qualname: &str) -> Option<Spec> {
        if let Some(s) = self.specs.get(qualname) {
            return s.clone();
        }
        self.specs.insert(qualname.to_string(), None); // a cycle of bases reads as no specification
        let spec = self.read_spec(file, stmt, qualname);
        self.specs.insert(qualname.to_string(), spec.clone());
        spec
    }

    /// A base's declarations: a specification's, or a class's without
    /// @spec whose annotations name temporal_typing, a Protocol's.
    fn base_at(&mut self, file: usize, stmt: usize, qualname: &str) -> Option<Spec> {
        if self.class_def(file, stmt).is_some_and(|c| self.declares(file, c))
            && let Some(spec) = self.spec_at(file, stmt, qualname)
        {
            return Some(spec);
        }
        if let Some(b) = self.bases.get(qualname) {
            return b.clone();
        }
        self.bases.insert(qualname.to_string(), None);
        let base = self.read_spec(file, stmt, qualname);
        self.bases.insert(qualname.to_string(), base.clone());
        base
    }

    fn read_spec(&mut self, file: usize, stmt: usize, qualname: &str) -> Option<Spec> {
        let c = self.class_def(file, stmt)?.clone();
        let unit = Some(qualname.to_string());
        // each @spec, the lowest first, as Python applies them
        let mut calls: Vec<ast::ExprCall> = Vec::new();
        let mut decorated = false;
        for d in c.decorator_list.iter().rev() {
            let call = match &d.expression {
                Expr::Call(call) if self.lib(file, &call.func).as_deref() == Some("spec") => Some(call),
                e if self.lib(file, e).as_deref() == Some("spec") => None,
                _ => continue,
            };
            let loc = self.loc(file, d.expression.range().start());
            decorated = true;
            let Some(call) = call else {
                self.diag("bad-clause", loc, "@spec takes the clauses: @spec(name=Clause(...))".into(), unit.clone());
                continue;
            };
            if !calls.is_empty() {
                self.diag("duplicate-clause", loc, format!("@spec is applied to {} twice", c.name.id), unit.clone());
            }
            calls.push(call.clone());
        }
        let mut spec = Spec {
            name: c.name.id.to_string(),
            qualname: qualname.to_string(),
            constants: Vec::new(),
            variables: Vec::new(),
            clauses: Vec::new(),
            actions: Vec::new(),
            operators: Vec::new(),
            refinements: Vec::new(),
            unread: Vec::new(),
            bodied: Vec::new(),
            bases: Vec::new(),
            loc: self.loc(file, c.name.range.start()),
        };
        // bases first, in Python's order
        for base in c.arguments.iter().flat_map(|a| a.args.iter()).rev() {
            let target = match base {
                Expr::Subscript(s) => &*s.value,
                e => e,
            };
            if let Expr::Name(n) = target {
                match self.sym(file, &n.id) {
                    Sym::Def(f, s) if self.class_def(f, s).is_some() => {
                        let q = format!("{}.{}", self.files[f].module, n.id);
                        if let Some(b) = self.base_at(f, s, &q) {
                            spec.bases.push(q);
                            merge(&mut spec, b);
                        }
                    }
                    // a base of what is no @spec is not read: no error
                    Sym::Unresolved(m) if decorated => {
                        let loc = self.loc(file, base.range().start());
                        self.diag(
                            "unresolved-import",
                            loc,
                            format!("base {} is imported from {m}, which no search root holds", n.id),
                            unit.clone(),
                        );
                    }
                    _ => {}
                }
            }
        }
        // a clause of an upper @spec replaces a lower one's of its name
        let mut keywords: Vec<ast::Keyword> = Vec::new();
        for call in &calls {
            if !call.arguments.args.is_empty() {
                let loc = self.loc(file, call.range().start());
                self.diag("bad-clause", loc, "@spec takes its clauses by name".into(), unit.clone());
            }
            self.named_only(file, call, "@spec(**clauses) is not supported; name each clause", &unit);
            for kw in call.arguments.keywords.iter() {
                keywords.retain(|k| k.arg.is_none() || k.arg.as_ref().map(|a| a.id.as_str()) != kw.arg.as_ref().map(|a| a.id.as_str()));
                keywords.push(kw.clone());
            }
        }
        {
            for kw in &keywords {
                let Some(name) = kw.arg.as_ref().map(|a| a.id.to_string()) else { continue };
                let loc = self.loc(file, kw.range.start());
                // a name temporal_typing has not, tt.missing(...), is no clause of it
                let Some((m, c)) = self.lib_call(file, &kw.value).filter(|(m, _)| crate::names::exported("temporal_typing", m)) else {
                    self.diag("bad-clause", loc, format!("{name} is not a clause"), unit.clone());
                    continue;
                };
                let kind = match m.as_str() {
                    "Assume" => ClauseKind::Assume,
                    "Init" => ClauseKind::Init,
                    "Invariant" => ClauseKind::Invariant,
                    "ActionInvariant" => ClauseKind::ActionInvariant,
                    "Property" => ClauseKind::Property,
                    "Fairness" => ClauseKind::Fairness,
                    "Cover" => ClauseKind::Cover,
                    other => {
                        self.diag("misplaced-clause", loc, format!("{other} is not a class clause"), unit.clone());
                        continue;
                    }
                };
                if spec.clauses.iter().any(|c| c.name == name) {
                    let message = format!("the clause {name} has the name of one {} inherits", spec.name);
                    self.diag("duplicate-clause", loc, message, unit.clone());
                    continue;
                }
                let Some(pred) = self.predicate(file, c, &unit) else { continue };
                // a clause still, by its name, as a model lists it
                if pred.params.len() != 1 {
                    let message = format!("clause {name} takes the state, one parameter");
                    self.diag("bad-binding", pred.loc.clone(), message, unit.clone());
                }
                spec.clauses.push(Clause { name, kind, pred });
            }
        }
        let mut methods: Vec<ast::StmtFunctionDef> = Vec::new();
        for s in &c.body {
            match s {
                Stmt::AnnAssign(a) => {
                    let Expr::Name(n) = &*a.target else { continue };
                    let loc = self.loc(file, a.range.start());
                    if let Some(clause) = self.class_clause(file, &a.annotation) {
                        // as 0.2.0 had it
                        let message = format!("a class clause goes in the class's @spec({}={clause}(...))", n.id);
                        self.diag("misplaced-clause", loc, message, unit.clone());
                        continue;
                    }
                    let Some((role, mut inner, mut at)) = self.role(file, &a.annotation) else {
                        // a subscript of what is no name names nothing
                        if let Expr::Subscript(s) = &*a.annotation
                            && !matches!(&*s.value, Expr::Name(_) | Expr::Attribute(_))
                            && self.mentions_lib(file, &a.annotation)
                        {
                            let message = format!("'{}' is not defined", &self.files[file].source[s.value.range()]);
                            self.diag("unknown-name", loc, message, unit.clone());
                        } else if self.mentions_lib(file, &a.annotation)
                            && let Err(m) = self.ty(file, &a.annotation)
                        {
                            // no role, yet temporal-typing's: Action[int] is no type
                            self.diag("unsupported", loc, format!("{}: {m}", n.id), unit.clone());
                        }
                        continue;
                    };
                    // a role said twice is said once: State[State[int]] is State[int];
                    // an alias that names itself, X = State[X], says it without end
                    let mut said = 0;
                    while let Some((_, i, f)) = self.role(at, &inner).filter(|r| r.0 == role && !matches!(r.1, Expr::Tuple(_))) {
                        (inner, at, said) = (i, f, said + 1);
                        if said > 32 {
                            break;
                        }
                    }
                    if said > 32 {
                        self.diag("unsupported", loc, format!("{}: a type that names itself", n.id), unit.clone());
                        spec.unread.push((n.id.to_string(), role));
                        continue;
                    }
                    if let Some((other, inner, _)) = self.role(at, &inner) {
                        match inner {
                            Expr::Tuple(_) => {
                                self.diag("unsupported", loc, format!("{other:?} takes one type: {other:?}[T]"), unit.clone())
                            }
                            _ => self.diag("role-conflict", loc, format!("{} has two roles", n.id), unit.clone()),
                        }
                        spec.unread.push((n.id.to_string(), role)); // refused, still declared
                        continue;
                    }
                    let ty = match self.ty(at, &inner) {
                        Ok(t) => t,
                        Err(m) => {
                            self.diag("unsupported", loc.clone(), format!("{}: {m}", n.id), unit.clone());
                            // a plain class in it is still a type, refused: what reads or writes the field is read on
                            let Ok(t) = self.opaque_ty(at, &inner) else {
                                spec.unread.push((n.id.to_string(), role));
                                continue;
                            };
                            t
                        }
                    };
                    let default = a.value.as_deref().and_then(|v| self.default(file, v));
                    let value = default.as_ref().and_then(|d| self.value(file, d).ok());
                    let field = Field { name: n.id.to_string(), role, ty, default, value, loc };
                    spec.constants.retain(|f| f.name != field.name);
                    spec.variables.retain(|f| f.name != field.name);
                    if role == Role::Constant { spec.constants.push(field) } else { spec.variables.push(field) }
                }
                // an async method is no action nor operator, and read no further
                Stmt::FunctionDef(d) if d.is_async => {
                    if d.returns.as_deref().is_some_and(|r| self.mentions_lib(file, r)) {
                        let message = format!("{} is async; an action or operator is a plain def", d.name.id);
                        self.diag("unsupported", self.loc(file, d.name.range.start()), message, unit.clone());
                    }
                }
                // a method defined twice is its last definition, as Python binds it
                Stmt::FunctionDef(d) => match methods.iter_mut().find(|m| m.name.id == d.name.id) {
                    Some(m) => *m = d.clone(),
                    None => methods.push(d.clone()),
                },
                _ => {}
            }
        }
        for d in &methods {
            self.method(file, &mut spec, d, &methods);
        }
        spec.bodied.extend(methods.iter().filter(|d| !is_stub(&d.body)).map(|d| d.name.id.to_string()));
        // frames, now every method is known
        let writes: HashMap<String, Vec<String>> =
            methods.iter().map(|d| (d.name.id.to_string(), self_writes(&d.body, &methods, &mut HashSet::new()))).collect();
        for a in &mut spec.actions {
            if let Some(w) = writes.get(&a.name)
                && a.body.is_some()
            {
                a.writes = w.clone();
            }
            let primed: Vec<String> = a.pred.as_ref().map(primes).unwrap_or_default();
            a.frame = match (&a.modifies, &a.body) {
                (Some(m), _) => m.clone(),
                (None, Some(_)) => {
                    let mut f = a.writes.clone();
                    for p in primed {
                        let ghost = spec.variables.iter().any(|v| v.name == p && v.role == Role::Ghost);
                        if ghost && !f.contains(&p) {
                            f.push(p);
                        }
                    }
                    f
                }
                (None, None) => primed,
            };
        }
        // a Protocol is an interface: what implements it gives the initial values
        let protocol = c.arguments.iter().flat_map(|a| a.args.iter()).any(|b| {
            let head = if let Expr::Subscript(s) = b { &*s.value } else { b }; // Protocol[T] too
            self.typing(file, head).as_deref() == Some("Protocol")
        });
        for v in spec.variables.iter().filter(|_| !protocol) {
            let has_init = v.default.is_some()
                || spec.clauses.iter().any(|c| {
                    c.kind == ClauseKind::Init
                        && c.pred.params.first().is_some_and(|p| c.pred.body.as_ref().is_ok_and(|b| mentions(b, p, &v.name)))
                });
            if !has_init {
                self.diag("no-init", v.loc.clone(), format!("variable {} has no initial value", v.name), unit.clone());
            }
        }
        Some(spec)
    }

    /// `State[T]`, `Constant[T]` or `Ghost[T]`: the role and `T`.
    /// A field's role and the type it holds, in the file that writes it:
    /// `State[int]`, or a module-level alias of one, `Count = State[int]`.
    fn role(&self, file: usize, e: &Expr) -> Option<(Role, Expr, usize)> {
        self.role_depth(file, e, 0)
    }

    fn role_depth(&self, file: usize, e: &Expr, depth: usize) -> Option<(Role, Expr, usize)> {
        match e {
            Expr::Subscript(s) => {
                let role = match self.lib(file, &s.value)?.as_str() {
                    "State" => Role::State,
                    "Constant" => Role::Constant,
                    "Ghost" => Role::Ghost,
                    _ => return None,
                };
                Some((role, (*s.slice).clone(), file))
            }
            Expr::Name(_) | Expr::Attribute(_) if depth < 32 => match self.resolve(file, e) {
                Sym::Def(f, st) => match &self.files[f].body[st] {
                    Stmt::Assign(a) => self.role_depth(f, &a.value, depth + 1),
                    _ => None,
                },
                _ => None,
            },
            _ => None,
        }
    }

    /// The typed parameters; one without a type tanny reads is reported and left out.
    fn params(&mut self, file: usize, d: &ast::StmtFunctionDef, skip_self: bool, unit: &Option<String>) -> Vec<Param> {
        let mut out = Vec::new();
        for (i, p) in d.parameters.iter_non_variadic_params().enumerate() {
            if skip_self && i == 0 {
                continue;
            }
            let name = p.parameter.name.id.to_string();
            let loc = self.loc(file, p.parameter.range.start());
            let Some(ann) = &p.parameter.annotation else {
                self.diag("missing-type", loc, format!("parameter {name} has no annotation"), unit.clone());
                continue;
            };
            match self.ty(file, ann) {
                Ok(ty) => {
                    let written = self.files[file].source[ann.range()].to_string();
                    out.push(Param { name, ty, written });
                }
                Err(m) => {
                    self.diag("unsupported", loc, format!("parameter {name}: {m}"), unit.clone());
                }
            }
        }
        out
    }

    fn method(&mut self, file: usize, spec: &mut Spec, d: &ast::StmtFunctionDef, methods: &[ast::StmtFunctionDef]) {
        let unit = Some(spec.qualname.clone());
        let name = d.name.id.to_string();
        let loc = self.loc(file, d.name.range.start()); // the def line, as Python has it, not a decorator's
        let body = if is_stub(&d.body) { None } else { Some(d.body.iter().cloned().collect::<Vec<_>>()) };
        let Some(returns) = d.returns.as_deref() else {
            self.mutator(spec, d, loc);
            return;
        };
        // a subscript of what is no name names nothing: a plain method
        if let Expr::Subscript(s) = returns
            && !matches!(&*s.value, Expr::Name(_) | Expr::Attribute(_))
            && self.mentions_lib(file, returns)
        {
            let message = format!("'{}' is not defined", &self.files[file].source[s.value.range()]);
            self.diag("unknown-name", self.loc(file, s.value.range().start()), message, unit.clone());
            self.unread_method(file, spec, d, loc, &unit);
            return;
        }
        // Refines[A]
        if let Expr::Subscript(s) = returns
            && self.lib(file, &s.value).as_deref() == Some("Refines")
        {
            let target = match &*s.slice {
                Expr::Subscript(g) => &*g.value,
                e => e,
            };
            let target = match target {
                Expr::Name(n) => match self.sym(file, &n.id) {
                    Sym::Def(f, s) if self.class_def(f, s).is_some() => {
                        let q = format!("{}.{}", self.files[f].module, n.id);
                        self.spec_at(f, s, &q).map(|_| q)
                    }
                    Sym::Unresolved(m) => {
                        let l = self.loc(file, target.range().start());
                        self.diag(
                            "unresolved-import",
                            l,
                            format!("{} is imported from {m}, which no search root holds", n.id),
                            unit.clone(),
                        );
                        return;
                    }
                    _ => None,
                },
                _ => None,
            };
            let Some(target) = target else {
                self.diag("unknown-name", loc, format!("{name} refines no specification"), unit);
                return;
            };
            let refines = match docstring_dropped(&d.body) {
                [Stmt::Return(ast::StmtReturn { value: Some(v), .. })] => self.lib_call(file, v),
                _ => None,
            };
            let Some(("Refines", refines)) = refines.as_ref().map(|(m, c)| (m.as_str(), *c)).filter(|(_, c)| c.arguments.args.is_empty())
            else {
                let message = format!("{name}'s body is one statement: return Refines(name=expression, ...)");
                self.diag("unsupported", loc, message, unit);
                return;
            };
            self.named_only(file, refines, "Refines(**mapping) is not supported; name each variable", &unit);
            let mapping = refines
                .arguments
                .keywords
                .iter()
                .filter_map(|k| Some((k.arg.as_ref()?.id.to_string(), k.value.clone())))
                .collect::<Vec<_>>();
            spec.refinements.retain(|r| r.target != target);
            spec.refinements.push(Refinement { target, mapping, loc });
            return;
        }
        let (ret, clauses): (&Expr, Vec<&Expr>) = match returns {
            Expr::Subscript(s) if self.typing(file, &s.value).as_deref() == Some("Annotated") => match &*s.slice {
                Expr::Tuple(t) => (&t.elts[0], t.elts[1..].iter().collect()),
                one => (one, vec![]),
            },
            r => (r, vec![]),
        };
        let pure = match ret {
            Expr::Subscript(s) if self.lib(file, &s.value).as_deref() == Some("Pure") => Some(&*s.slice),
            _ => None,
        };
        // an annotation of temporal_typing's that does not read is a plain
        // method's, its clauses unread: a type, then metadata no clause
        let ours = self.mentions_lib(file, returns);
        let mut returns = self.ty(file, pure.unwrap_or(ret));
        // an alias whose Where does not read is refused, and the method read on with its type
        if let (Err(m), Expr::Name(n)) = (&returns, pure.unwrap_or(ret))
            && let Sym::Def(f, s) = self.sym(file, &n.id)
            && let Some(base) = self.where_fails(f, s)
        {
            self.diag("unsupported", loc.clone(), format!("{name}: {m}"), unit.clone());
            returns = Ok(base);
        }
        let unread = match &returns {
            Err(m) if ours => Some(match pure.unwrap_or(ret) {
                e if let Some((clause, _)) = self.lib_call(file, e).filter(|(m, _)| CLAUSES.contains(&m.as_str())) => {
                    ("misplaced-clause", loc.clone(), format!("{clause}(...) goes in Annotated: Annotated[T, {clause}(...)]"))
                }
                Expr::Call(c) if !matches!(self.resolve(file, &c.func), Sym::Unknown) => {
                    let written = &self.files[file].source[pure.unwrap_or(ret).range()];
                    ("unsupported", loc.clone(), format!("{written} is a call, not a type"))
                }
                // what is no type's name names nothing
                Expr::NumberLiteral(_) | Expr::BooleanLiteral(_) | Expr::BytesLiteral(_) | Expr::Call(_) => {
                    let written = &self.files[file].source[pure.unwrap_or(ret).range()];
                    ("unknown-name", loc.clone(), format!("'{written}' is not defined"))
                }
                _ => ("unsupported", loc.clone(), format!("{name}: {m}")),
            }),
            _ => clauses.iter().find_map(|c| {
                let (m, _) = self.lib_call(file, c).filter(|(m, _)| !CLAUSES.contains(&m.as_str()) && m != "Opaque")?;
                Some(("misplaced-clause", self.loc(file, c.range().start()), format!("{m}(...) is not metadata a type takes")))
            }),
        };
        if let Some((code, at, message)) = unread {
            self.diag(code, at, message, unit.clone());
            // Pure[T] is an operator still, whatever T; Pure[T, U] is not Pure
            if !pure.is_some_and(|t| !matches!(t, Expr::Tuple(_))) {
                self.unread_method(file, spec, d, loc, &unit);
            }
            return;
        }
        let mut action = None;
        let (mut requires, mut ensures, mut modifies) = (Vec::new(), Vec::new(), None);
        let mut where_ret = Vec::new();
        // the clauses only an action takes, each where it is written
        let mut metas: Vec<(String, Loc)> = Vec::new();
        let acts = pure.is_none()
            && (clauses.iter().any(|c| self.lib_call(file, c).is_some_and(|(m, _)| m == "Action"))
                || spec.actions.iter().any(|a| a.name == name));
        if acts && d.parameters.posonlyargs.is_empty() && d.parameters.args.is_empty() {
            self.diag("unsupported", loc, format!("the action {name} takes self"), unit);
            return;
        }
        // an override keeps its base's clauses: one Action, one Modifies along the MRO
        let base = spec.actions.iter().find(|a| a.name == name).cloned();
        for c in clauses {
            let Some((m, call)) = self.lib_call(file, c) else { continue };
            let given = !call.arguments.is_empty(); // Action() has no predicate
            if ["Requires", "Ensures", "Modifies"].contains(&m.as_str()) {
                metas.push((m.clone(), self.loc(file, c.range().start())));
                if !acts {
                    continue; // misplaced, its predicate unread
                }
            }
            match m.as_str() {
                "Action" if action.is_some() || base.is_some() => {
                    let at = self.loc(file, c.range().start());
                    self.diag("duplicate-clause", at, format!("{name} has more than one Action"), unit.clone());
                }
                "Modifies" if modifies.is_some() || base.as_ref().is_some_and(|b| b.modifies.is_some()) => {
                    let at = self.loc(file, c.range().start());
                    self.diag("duplicate-clause", at, format!("{name} has Modifies twice"), unit.clone());
                }
                "Action" => action = Some(given.then(|| self.predicate(file, call, &unit)).flatten()),
                "Requires" => requires.extend(self.predicate(file, call, &unit)),
                "Ensures" => ensures.extend(self.predicate(file, call, &unit)),
                "Where" => where_ret.extend(self.predicate(file, call, &unit)),
                "Modifies" => {
                    let mut names: Vec<String> = Vec::new();
                    for a in &call.arguments.args {
                        let at = self.loc(file, a.range().start());
                        let Expr::StringLiteral(v) = a else {
                            self.diag("bad-clause", at, "Modifies takes variable names as string literals".into(), unit.clone());
                            continue;
                        };
                        let v = v.value.to_str().to_string();
                        let (code, message) = if spec.declares(&v, false) {
                            if !names.contains(&v) {
                                names.push(v);
                                continue;
                            }
                            ("duplicate-clause", format!("Modifies names {v} twice"))
                        } else if spec.declares(&v, true) {
                            ("bad-write", format!("Modifies names {v}, which is a constant, not a variable"))
                        } else if methods.iter().any(|m| m.name.id == v) {
                            ("bad-write", format!("Modifies names {v}, which is a method, not a variable"))
                        } else {
                            ("unknown-name", format!("Modifies names '{v}', which is not a variable"))
                        };
                        self.diag(code, at, message, unit.clone());
                    }
                    modifies = Some(names)
                }
                "Opaque" => {
                    let l = self.loc(file, c.range().start());
                    let message = "Opaque marks a module-level function's return type, not a method's".to_string();
                    self.diag("misplaced-clause", l, message, unit.clone());
                }
                other => {
                    let l = self.loc(file, c.range().start());
                    self.diag("misplaced-clause", l, format!("{other} does not belong on a method"), unit.clone());
                }
            }
        }
        let is_property = d.decorator_list.iter().any(|dec| matches!(&dec.expression, Expr::Name(n) if n.id.as_str() == "property"));
        if pure.is_some() {
            let Ok(returns) = returns else { return };
            if action.is_some() {
                self.diag("role-conflict", loc, format!("{name} is both an action and Pure"), unit);
                return;
            }
            for (m, at) in metas {
                self.diag("misplaced-clause", at, format!("{m} belongs to an action; {name} is Pure"), unit.clone());
            }
            let params = self.params(file, d, true, &unit);
            spec.operators.retain(|o| o.name != name);
            spec.operators.push(Operator {
                name,
                params,
                body: d.body.iter().cloned().collect(),
                returns,
                inferred_return: false,
                property: is_property,
                keyword_only: !d.parameters.kwonlyargs.is_empty(),
                loc,
            });
            return;
        }
        // a stub over a base's body is a body still: one that does nothing, as Python runs it
        let inherited = base.as_ref().is_some_and(|b| b.body.is_some()) || spec.bodied.contains(&name);
        let body = body.or_else(|| inherited.then(|| d.body.iter().cloned().collect()));
        let Some(pred) = action.or_else(|| base.as_ref().map(|b| b.pred.clone())) else {
            for (m, at) in metas {
                let message = format!("{m} without Action: mark {name} as an action with Action(...)");
                self.diag("misplaced-clause", at, message, unit.clone());
            }
            self.mutator(spec, d, loc);
            return;
        };
        let params = self.params(file, d, true, &unit);
        let returns = match returns {
            Ok(t) if where_ret.is_empty() => t,
            Ok(t) => Type::Alias { name: String::new(), base: Box::new(t), wheres: where_ret },
            Err(m) => {
                self.diag("unsupported", loc, format!("{name}: {m}"), unit);
                // an override is called with its own parameters, not its base's
                if let Some(a) = spec.actions.iter_mut().find(|a| a.name == name) {
                    a.params = params;
                }
                return;
            }
        };
        // a clause binds the state, then the method's parameters by name
        for (l, result) in
            requires.iter().map(|l| (l, false)).chain(pred.iter().map(|l| (l, false))).chain(ensures.iter().map(|l| (l, true)))
        {
            for p in l.params.iter().skip(1) {
                if !(d.parameters.iter().skip(1).any(|q| q.name() == p) || (result && p == "result")) {
                    self.diag("bad-binding", l.loc.clone(), format!("parameter {p} binds nothing of {name}"), unit.clone());
                }
            }
        }
        if body.is_none() && pred.is_none() {
            // kept, refused: an override or a model still sees the action
            self.diag("no-transition", loc.clone(), format!("{name} has neither a body nor a predicate"), unit.clone());
        }
        if let Some(body) = &body {
            let mut raises = Vec::new();
            raise_after_write(body, methods, false, &mut raises);
            for at in raises {
                let message = "raise after the state has changed: a failed call must leave the state as it was".into();
                self.diag("unsupported", self.loc(file, at), message, unit.clone());
            }
        }
        spec.actions.retain(|a| a.name != name);
        let (inherited_requires, inherited_ensures, inherited_modifies) =
            base.map_or((Vec::new(), Vec::new(), None), |b| (b.requires, b.ensures, b.modifies));
        let action = Action {
            name,
            params,
            requires: [inherited_requires, requires].concat(),
            pred,
            ensures: [inherited_ensures, ensures].concat(),
            modifies: modifies.or(inherited_modifies),
            body,
            returns,
            frame: Vec::new(),
            writes: Vec::new(),
            loc,
        };
        spec.actions.push(action);
    }

    /// A public method, no action, that changes a variable itself: no check covers it.
    /// A method whose annotation does not read: a plain one, or an
    /// override of an action, called with its own parameters, not its base's.
    fn unread_method(&mut self, file: usize, spec: &mut Spec, d: &ast::StmtFunctionDef, loc: Loc, unit: &Option<String>) {
        self.mutator(spec, d, loc);
        let name = d.name.id.as_str();
        if spec.actions.iter().any(|a| a.name == name) {
            let params = self.params(file, d, true, unit);
            spec.actions.iter_mut().filter(|a| a.name == name).for_each(|a| a.params = params.clone());
        }
    }

    fn mutator(&mut self, spec: &Spec, d: &ast::StmtFunctionDef, loc: Loc) {
        let name = d.name.id.as_str();
        let Some(state) = d.parameters.posonlyargs.iter().chain(&d.parameters.args).next() else { return };
        if name.starts_with('_') || spec.actions.iter().any(|a| a.name == name) {
            return; // what overrides an action is one
        }
        let declared = |f: &String| spec.declares(f, false);
        if let Some(v) = fields_written(&d.body, state.name()).into_iter().find(declared) {
            let message = format!("{name} changes {v} but is no action: no check covers it");
            self.warn("unannotated-mutator", loc, message, Some(spec.qualname.clone()));
        }
    }

    // == Functions ==

    fn function(&mut self, file: usize, stmt: usize) -> Option<Function> {
        let Stmt::FunctionDef(d) = &self.files[file].body[stmt] else { return None };
        let d = d.clone();
        let qualname = format!("{}.{}", self.files[file].module, d.name.id);
        let unit = Some(qualname.clone());
        let returns = d.returns.as_deref()?;
        let (ret, clauses): (&Expr, Vec<&Expr>) = match returns {
            Expr::Subscript(s) if self.typing(file, &s.value).as_deref() == Some("Annotated") => match &*s.slice {
                Expr::Tuple(t) => (&t.elts[0], t.elts[1..].iter().collect()),
                one => (one, vec![]),
            },
            r => (r, vec![]),
        };
        let ret = match ret {
            Expr::Subscript(s) if self.lib(file, &s.value).as_deref() == Some("Pure") => &*s.slice,
            r => r,
        };
        // a type it cannot read: no function, its clauses unread, and a contract refused
        let returns = match self.ty(file, ret) {
            Ok(t) => t,
            Err(m) => {
                if clauses
                    .iter()
                    .any(|c| self.lib_call(file, c).is_some_and(|(m, _)| ["Requires", "Ensures", "Opaque"].contains(&m.as_str())))
                {
                    let at = self.loc(file, d.name.range.start());
                    self.diag("unsupported", at, format!("{}: {m}", d.name.id), unit);
                }
                return None;
            }
        };
        let (mut requires, mut ensures, mut wheres, mut opaque, mut stands_for) = (Vec::new(), Vec::new(), Vec::new(), false, None);
        let contract =
            clauses.iter().any(|c| self.lib_call(file, c).is_some_and(|(m, _)| ["Requires", "Ensures", "Opaque"].contains(&m.as_str())));
        for c in clauses {
            let Some((m, call)) = self.lib_call(file, c) else { continue };
            match m.as_str() {
                "Opaque" => {
                    opaque = true;
                    let (args, at) = (&call.arguments, self.loc(file, call.range().start()));
                    // a contract of a module only imported is read where used, as
                    // temporal-typing's front-end has it: its faults are its file's
                    let given = self.files[file].given;
                    if !given {
                        stands_for = args.args.first().filter(|_| args.args.len() == 1).and_then(|a| self.external(file, a));
                    } else if !args.keywords.is_empty() || args.args.len() > 1 {
                        let why = "Opaque takes the function it stands for, or nothing: Opaque(json.loads), Opaque()";
                        self.diag("bad-clause", at, why.into(), unit.clone());
                    } else if let Some(a) = args.args.first() {
                        match self.external(file, a) {
                            Some(q) => stands_for = Some(q),
                            None => {
                                let written = &self.files[file].source[a.range()];
                                let why = format!(
                                    "Opaque({written}) stands for a function of a module a checker does not read, as the standard \
                                     library's or a package's; this one it reads, or is not a function"
                                );
                                self.diag("bad-clause", at, why, unit.clone());
                            }
                        }
                    }
                }
                "Requires" => requires.extend(self.predicate(file, call, &unit)),
                "Ensures" => ensures.extend(self.predicate(file, call, &unit)),
                "Where" => wheres.extend(self.predicate(file, call, &unit)),
                // code's clauses are read, or refused, with its actions (docs/plain.md)
                other if CLAUSES.contains(&other) && !self.plain => {
                    let why = match (contract, CLASS_CLAUSES.contains(&other)) {
                        (true, _) => format!("a function takes Requires and Ensures, not {other}"),
                        (false, true) => format!("{other} goes in the class's @spec, not on a function"),
                        (false, false) => format!("{other} goes on an action method, not on a function"),
                    };
                    self.diag("misplaced-clause", self.loc(file, c.range().start()), why, unit.clone());
                }
                _ => {}
            }
        }
        if !contract && d.parameters.iter().any(|p| p.annotation().is_none()) {
            return None; // no contract: an untyped parameter is no error, only what tanny cannot call
        }
        let loc = self.loc(file, d.name.range.start()); // the def line, as Python has it, not a decorator's
        let params = self.params(file, &d, false, &unit);
        let keyword_only = d.parameters.kwonlyargs.first().map(|p| {
            let message = format!("parameter {}: keyword-only parameters are not supported", p.parameter.name.id);
            (self.loc(file, p.parameter.range.start()), message)
        });
        let refused = keyword_only.or_else(|| {
            d.parameters.iter_non_variadic_params().find_map(|p| {
                let ann = p.parameter.annotation.as_deref()?;
                let m = self.ty(file, ann).err()?;
                Some((self.loc(file, p.parameter.range.start()), format!("parameter {}: {m}", p.parameter.name.id)))
            })
        });
        for (l, result) in requires.iter().map(|l| (l, false)).chain(ensures.iter().map(|l| (l, true))) {
            for p in &l.params {
                if !(d.parameters.iter().any(|q| q.name() == p) || (result && p == "result")) {
                    self.diag("bad-binding", l.loc.clone(), format!("parameter {p} binds nothing of {}", d.name.id), unit.clone());
                }
            }
        }
        let returns = match wheres.is_empty() {
            true => returns,
            false => Type::Alias { name: String::new(), base: Box::new(returns), wheres },
        };
        Some(Function {
            name: d.name.id.to_string(),
            qualname,
            params,
            requires,
            ensures,
            // an opaque function's body is not read: its contract stands for it
            body: if opaque { Vec::new() } else { d.body.iter().cloned().collect() },
            returns,
            inferred_return: false,
            loc,
            refused,
            opaque,
            stands_for,
        })
    }

    // == Models ==

    fn model(&mut self, file: usize, stmt: usize) {
        const FIELDS: [&str; 9] = [
            "actions",
            "invariants",
            "properties",
            "constants",
            "domains",
            "state_constraint",
            "action_constraint",
            "check_deadlock",
            "by_contract",
        ];
        let Stmt::Assign(a) = &self.files[file].body[stmt] else { return };
        let [Expr::Name(target)] = a.targets.as_slice() else { return };
        if !matches!(self.sym(file, &target.id), Sym::Def(f, s) if (f, s) == (file, stmt)) {
            return; // bound again below: Python keeps the last
        }
        let Some(call) = self.model_call(file, &a.value, 0) else { return };
        // a domain given here, not by the model replace(...) starts from
        let own_domains = matches!(&*a.value, Expr::Call(c) if c.arguments.keywords.iter().any(|k| k.arg.as_ref().is_some_and(|a| a.id.as_str() == "domains")));
        let name = target.id.to_string();
        let loc = self.loc(file, a.range.start());
        let unit = Some(model_unit(&name, &self.files[file].path));
        let mut model = Model {
            name: name.clone(),
            loc: loc.clone(),
            unit: None,
            actions: Vec::new(),
            invariants: Vec::new(),
            properties: Vec::new(),
            constants: Vec::new(),
            symmetry: Vec::new(),
            domains: Vec::new(),
            guarded: Vec::new(),
            types: Vec::new(),
            state_constraint: None,
            action_constraint: None,
            check_deadlock: true,
            by_contract: Vec::new(),
        };
        let [subject] = &*call.arguments.args else {
            self.diag("bad-model", self.loc(file, call.range().start()), "Model takes one specification, then keywords".into(), unit);
            self.program.models.push(model);
            return;
        };
        for kw in &call.arguments.keywords {
            if let Some(arg) = kw.arg.as_ref().filter(|a| !FIELDS.contains(&a.as_str())) {
                self.diag("bad-model", self.loc(file, kw.range.start()), format!("Model has no field {arg}"), unit.clone());
            }
        }
        let unit_of = match self.resolve(file, subject) {
            Sym::Def(f, s) => {
                let named = match &self.files[f].body[s] {
                    Stmt::ClassDef(c) => c.name.id.to_string(),
                    Stmt::FunctionDef(d) => d.name.id.to_string(),
                    _ => String::new(),
                };
                let q = format!("{}.{named}", self.files[f].module);
                // a function's own error, or one of its module where a type it reads does not read
                let unread = self.program.function(&q).is_none();
                let path = &self.files[f].path;
                let refused = self.program.diagnostics.iter().any(|d| {
                    d.severity == Severity::Error && (d.unit.as_ref() == Some(&q) || unread && d.unit.is_none() && &d.loc.path == path)
                });
                if self.class_def(f, s).is_some() {
                    self.spec_at(f, s, &q).map(|_| Unit::Spec(q))
                } else if refused {
                    // what refuses the function refuses the model: nothing more to say, but
                    // where an error of the function's module does not reach the model's
                    if unread && f != file {
                        let at = self.loc(file, subject.range().start());
                        self.diag("bad-model", at, format!("{named} cannot be read"), unit);
                    }
                    model.unit = Some(Unit::Contract(q));
                    self.program.models.push(model);
                    return;
                } else if let Some(func) = self.program.function(&q) {
                    if func.opaque {
                        let at = self.loc(file, subject.range().start());
                        self.diag(
                            "bad-model",
                            at,
                            format!("{named} is opaque: its contract is trusted, so there is nothing to check"),
                            unit,
                        );
                        self.program.models.push(model);
                        return;
                    }
                    if func.requires.is_empty() && func.ensures.is_empty() {
                        let at = self.loc(file, subject.range().start());
                        self.diag("bad-model", at, format!("{named} has no Requires or Ensures, so there is nothing to check"), unit);
                        self.program.models.push(model);
                        return;
                    }
                    Some(Unit::Contract(q))
                } else {
                    None
                }
            }
            Sym::Unresolved(m) => {
                self.diag(
                    "unresolved-import",
                    loc.clone(),
                    format!("{} is imported from {m}, which no search root holds", spelled(subject)),
                    unit.clone(),
                );
                self.program.models.push(model);
                return;
            }
            _ => None,
        };
        let Some(u) = unit_of else {
            // where the specification is written: a model replace(...) makes of another is refused there once
            let r = subject.range();
            let written =
                self.files[file].source.get(r.start().to_usize()..r.end().to_usize()).map_or_else(|| spelled(subject), str::to_string);
            let message = format!("a Model's specification is a class or a function with a contract, not {written}");
            self.diag("bad-model", self.loc(file, subject.range().start()), message, unit);
            self.program.models.push(model);
            return;
        };
        model.unit = Some(u.clone());
        let mut explicit: (Option<Names>, Option<Names>, Option<Names>) = (None, None, None);
        let mut constant_locs: Names = Vec::new();
        // where a constant not bound is reported: the Model(...) call, that of the model replace(...) starts from
        let mut constants_at = self.loc(file, call.range().start());
        let mut constants_read = true;
        let mut domain_locs: Vec<(String, Loc)> = Vec::new();
        self.named_only(file, &call, "Model(**fields) is not supported; name each field", &unit);
        for kw in &call.arguments.keywords {
            let Some(arg) = kw.arg.as_ref().map(|a| a.id.to_string()) else { continue };
            let kloc = self.loc(file, kw.range.start());
            if !FIELDS.contains(&arg.as_str()) {
                continue; // reported above
            }
            if matches!(u, Unit::Contract(_)) && arg != "domains" {
                self.diag("bad-model", kloc, format!("a contract's model takes domains only, not {arg}"), unit.clone());
                continue;
            }
            match arg.as_str() {
                "actions" | "invariants" | "properties" => {
                    // each name where it is written, when the list is
                    let written: Vec<(Value, Loc)> = match &kw.value {
                        Expr::List(l) => {
                            l.elts.iter().map(|e| (self.value(file, e).unwrap_or(Value::None), self.loc(file, e.range().start()))).collect()
                        }
                        Expr::Tuple(t) => {
                            t.elts.iter().map(|e| (self.value(file, e).unwrap_or(Value::None), self.loc(file, e.range().start()))).collect()
                        }
                        e => match self.value(file, e) {
                            Ok(Value::List(xs) | Value::Tuple(xs) | Value::Set(xs)) => xs.into_iter().map(|x| (x, kloc.clone())).collect(),
                            _ => {
                                self.diag("bad-model", kloc, format!("{arg} is a list of names"), unit.clone());
                                continue;
                            }
                        },
                    };
                    let names: Names =
                        written.into_iter().filter_map(|(v, at)| if let Value::Str(n) = v { Some((n, at)) } else { None }).collect();
                    match arg.as_str() {
                        "actions" => explicit.0 = Some(names),
                        "invariants" => explicit.1 = Some(names),
                        _ => explicit.2 = Some(names),
                    }
                }
                "constants" => {
                    constants_at = kloc.clone();
                    let Expr::Dict(d) = &kw.value else {
                        self.diag("bad-model", kloc, "constants is a dict of names".into(), unit.clone());
                        constants_read = false;
                        continue;
                    };
                    for item in &d.items {
                        let Some(Expr::StringLiteral(k)) = &item.key else {
                            self.diag("bad-model", kloc.clone(), "constants are keyed by name".into(), unit.clone());
                            continue;
                        };
                        let at = self.loc(file, k.range.start());
                        let k = k.value.to_str().to_string();
                        constant_locs.push((k.clone(), at));
                        let Unit::Spec(q) = &u else { continue };
                        if !self.specs[q].as_ref().is_some_and(|s| s.constants.iter().any(|c| c.name == k)) {
                            continue; // no constant: its value unread
                        }
                        // Symmetry(xs): the set of model values xs, Symmetry() an empty one
                        let symmetry = self.lib_call(file, &item.value).filter(|(m, _)| m == "Symmetry").map(|(_, c)| c);
                        let v = match symmetry.map(|c| &*c.arguments.args) {
                            None => self.value(file, &item.value),
                            Some([]) => Ok(Value::Set(Vec::new())),
                            Some([a]) => self.value(file, a),
                            Some(_) => Err("Symmetry takes one set".into()),
                        };
                        let v = match v {
                            Ok(Value::Set(xs) | Value::List(xs) | Value::Tuple(xs))
                                if symmetry.is_some() && xs.iter().all(|x| matches!(x, Value::Model { .. })) =>
                            {
                                model.symmetry.push(k.clone());
                                Value::Set(xs)
                            }
                            Ok(_) if symmetry.is_some() => {
                                self.diag("bad-domain", kloc.clone(), "Symmetry holds model values".into(), unit.clone());
                                continue;
                            }
                            Ok(v) => v,
                            Err(m) => {
                                self.diag("unsupported", kloc.clone(), format!("constant {k}: {m}"), unit.clone());
                                continue;
                            }
                        };
                        model.constants.push((k, v));
                    }
                }
                "domains" => {
                    let Expr::Dict(d) = &kw.value else {
                        self.diag("bad-model", kloc, "domains is a dict of types".into(), unit.clone());
                        continue;
                    };
                    for item in &d.items {
                        let (key, ty) = match &item.key {
                            Some(k @ Expr::Name(n)) => match self.ty(file, k) {
                                Ok(t) => (n.id.to_string(), t),
                                Err(m) => {
                                    self.diag("unsupported", self.loc(file, n.range.start()), m, unit.clone());
                                    continue;
                                }
                            },
                            Some(Expr::NoneLiteral(_)) => ("None".into(), Type::None),
                            Some(Expr::StringLiteral(_)) | None => {
                                self.diag("bad-model", kloc.clone(), "domains are keyed by type, not by name".into(), unit.clone());
                                continue;
                            }
                            Some(k) => {
                                let message = format!("{} names no type", &self.files[file].source[k.range()]);
                                self.diag("unknown-name", self.loc(file, k.range().start()), message, unit.clone());
                                continue;
                            }
                        };
                        let vloc = self.loc(file, item.value.range().start());
                        match self.value(file, &item.value) {
                            Ok(Value::List(xs) | Value::Tuple(xs) | Value::Set(xs)) => {
                                if let Some(x) = xs.iter().find(|x| !ty.holds(x)) {
                                    let message = format!("the domain of {key} holds {x}, which is not of type {key}");
                                    self.diag("bad-domain", vloc, message, unit.clone());
                                }
                                // a domain that reads, which a parameter may use
                                if own_domains {
                                    let at = item.key.as_ref().map_or(item.value.range(), |k| k.range()).start();
                                    domain_locs.push((key.clone(), self.loc(file, at)));
                                }
                                model.domains.push((key, xs))
                            }
                            Ok(_) => self.diag("bad-domain", vloc, format!("the domain of {key} is not a finite collection"), unit.clone()),
                            Err(m) => self.diag("unsupported", kloc.clone(), format!("the domain of {key}: {m}"), unit.clone()),
                        }
                    }
                }
                "state_constraint" | "action_constraint" => match self.lambda(file, &kw.value) {
                    Some(l) => {
                        if arg == "state_constraint" {
                            model.state_constraint = Some(l)
                        } else {
                            model.action_constraint = Some(l)
                        }
                    }
                    None => self.diag("bad-model", kloc, format!("{arg} is a lambda"), unit.clone()),
                },
                "by_contract" => {
                    let (Expr::List(ast::ExprList { elts, .. }) | Expr::Tuple(ast::ExprTuple { elts, .. })) = &kw.value else {
                        self.diag("bad-model", kloc, "by_contract is a list of functions".into(), unit.clone());
                        continue;
                    };
                    for e in elts {
                        let at = self.loc(file, e.range().start());
                        let q = match self.resolve(file, e) {
                            Sym::Def(f, s) => match &self.files[f].body[s] {
                                Stmt::FunctionDef(d) => Some(format!("{}.{}", self.files[f].module, d.name.id)),
                                _ => None,
                            },
                            _ => None,
                        };
                        let written = self.files[file].source[e.range()].to_string();
                        match q.as_ref().and_then(|q| self.program.function(q)) {
                            Some(f) if f.opaque => {
                                let message =
                                    format!("{written} is opaque: its calls are by its contract already, which is trusted, not checked");
                                self.diag("bad-model", at, message, unit.clone());
                            }
                            Some(f) if !f.requires.is_empty() || !f.ensures.is_empty() => {
                                if model.by_contract.contains(&f.qualname) {
                                    self.diag("duplicate-clause", at, format!("by_contract names {written} twice"), unit.clone());
                                } else {
                                    model.by_contract.push(f.qualname.clone());
                                }
                            }
                            // a function whose own error refuses it refuses the model
                            _ if q.as_ref().is_some_and(|q| {
                                self.program.diagnostics.iter().any(|d| d.severity == Severity::Error && d.unit.as_ref() == Some(q))
                            }) => {}
                            _ => {
                                let message = format!("{written} has no Requires or Ensures, so it is no contract");
                                self.diag("bad-model", at, message, unit.clone());
                            }
                        }
                    }
                }
                "check_deadlock" => match &kw.value {
                    Expr::BooleanLiteral(b) => model.check_deadlock = b.value,
                    _ => self.diag("bad-model", kloc, "check_deadlock is True or False".into(), unit.clone()),
                },
                _ => unreachable!("a field"),
            }
        }
        let by_type = std::mem::take(&mut model.domains);
        model.types = by_type.clone();
        let mut used = Vec::new();
        match &u {
            Unit::Contract(q) => {
                let f = self.program.function(q).cloned().expect("read");
                for p in &f.params {
                    let key = format!("{}.{}", f.name, p.name);
                    if let Err(t) = self.domain(&mut model, &by_type, &key, &p.ty, &unit, &mut used) {
                        self.diag("missing-domain", model.loc.clone(), format!("{key} has no domain: give one for {t}"), unit.clone());
                    }
                }
            }
            Unit::Spec(q) => {
                let spec = self.specs[q].clone().expect("read");
                // each name one of the specification's, and once
                let has = |names: &[(String, Loc)], what: &str, this: &mut Self, all: &[String]| {
                    for (i, (n, at)) in names.iter().enumerate() {
                        if !all.contains(n) {
                            this.diag("unknown-name", at.clone(), format!("{} has no {what} {n}", spec.name), unit.clone());
                        } else if names[..i].iter().any(|(m, _)| m == n) {
                            let message =
                                format!("{} names {n} twice", if what == "property" { "properties".into() } else { format!("{what}s") });
                            this.diag("duplicate-clause", at.clone(), message, unit.clone());
                        }
                    }
                };
                let names = |e: &Option<Names>| {
                    e.as_ref().map(|ns| {
                        ns.iter().fold(Vec::new(), |mut out: Vec<String>, (n, _)| {
                            if !out.contains(n) {
                                out.push(n.clone());
                            }
                            out
                        })
                    })
                };
                let actions: Vec<String> = spec.actions.iter().map(|a| a.name.clone()).collect();
                let invariants: Vec<String> = spec
                    .clauses
                    .iter()
                    .filter(|c| matches!(c.kind, ClauseKind::Invariant | ClauseKind::ActionInvariant))
                    .map(|c| c.name.clone())
                    .collect();
                let properties: Vec<String> =
                    spec.clauses.iter().filter(|c| c.kind == ClauseKind::Property).map(|c| c.name.clone()).collect();
                let constants: Vec<String> = spec
                    .constants
                    .iter()
                    .map(|c| c.name.clone())
                    .chain(spec.unread.iter().filter(|u| u.1 == Role::Constant).map(|u| u.0.clone()))
                    .collect();
                model.actions = names(&explicit.0).unwrap_or(actions.clone());
                model.invariants = names(&explicit.1).unwrap_or(invariants.clone());
                model.properties = names(&explicit.2).unwrap_or(properties.clone());
                has(explicit.0.as_deref().unwrap_or_default(), "action", self, &actions);
                has(explicit.1.as_deref().unwrap_or_default(), "invariant", self, &invariants);
                has(explicit.2.as_deref().unwrap_or_default(), "property", self, &properties);
                has(&constant_locs, "constant", self, &constants);
                for (k, v) in &model.constants {
                    let Some(c) = spec.constants.iter().find(|c| &c.name == k) else { continue };
                    if !c.ty.holds(v) {
                        let at = constant_locs.iter().find(|(n, _)| n == k).map_or(constants_at.clone(), |(_, at)| at.clone());
                        self.diag("bad-domain", at, format!("the constant {k} is not of its type: {v}"), unit.clone());
                    }
                }
                for c in spec.constants.iter().filter(|_| constants_read) {
                    if c.default.is_none() && !model.constants.iter().any(|(k, _)| k == &c.name) {
                        self.diag(
                            "unbound-constant",
                            constants_at.clone(),
                            format!("constant {} is not bound in constants", c.name),
                            unit.clone(),
                        );
                    }
                }
                if model.actions.is_empty() {
                    self.diag("no-actions", loc.clone(), format!("{} has no action", spec.name), unit.clone());
                }
                // the actions quantified: the spec's, and those of what it refines
                let mut todo = vec![(spec.clone(), true)];
                let mut seen = HashSet::new();
                while let Some((s, own)) = todo.pop() {
                    if !seen.insert(s.qualname.clone()) {
                        continue;
                    }
                    for a in &s.actions {
                        if own && !model.actions.contains(&a.name) {
                            continue;
                        }
                        for p in &a.params {
                            let key = format!("{}.{}.{}", s.name, a.name, p.name);
                            let Err(t) = self.domain(&mut model, &by_type, &key, &p.ty, &unit, &mut used) else { continue };
                            // temporal-typing needs none for what a spec refines; tanny quantifies over one
                            let (code, how) =
                                if own { ("missing-domain", "") } else { ("unsupported", "tanny checks the refinement over one; ") };
                            self.diag(code, model.loc.clone(), format!("{key} has no domain: {how}give one for {t}"), unit.clone());
                        }
                    }
                    for r in &s.refinements {
                        if let Some(Some(t)) = self.specs.get(&r.target) {
                            todo.push((t.clone(), false));
                        }
                    }
                }
                // what a call taken by its contract quantifies over: each
                // parameter of a contract named, and the result of each and
                // of every opaque function the actions call
                let mut by_contract: Vec<(Function, bool)> =
                    model.by_contract.iter().filter_map(|q| self.program.function(q)).map(|f| (f.clone(), true)).collect();
                let called = self.opaque_called(&spec, &model.actions);
                let all: Vec<String> = spec.actions.iter().map(|a| a.name.clone()).collect();
                for f in self.opaque_called(&spec, &all) {
                    if !by_contract.iter().any(|(g, _)| g.qualname == f.qualname) {
                        by_contract.push((f, false));
                    }
                }
                // the result of each function of another module whose body
                // tanny may not read, where the call is by its contract
                for f in self.contracts_called(&spec, &model.actions) {
                    if !by_contract.iter().any(|(g, _)| g.qualname == f.qualname) {
                        let key = format!("{}.return", f.name);
                        let _ = self.domain(&mut model, &by_type, &key, &f.returns, &unit, &mut used);
                    }
                }
                for (f, checked) in &by_contract {
                    let params = if *checked { f.params.as_slice() } else { &[] };
                    let ret = Param { name: "return".into(), ty: f.returns.clone(), written: String::new() };
                    for p in params.iter().chain([&ret]) {
                        let key = format!("{}.{}", f.name, p.name);
                        let Err(t) = self.domain(&mut model, &by_type, &key, &p.ty, &unit, &mut used) else { continue };
                        // an action the model does not select may call it: refused where translated
                        if *checked || called.iter().any(|g| g.qualname == f.qualname) {
                            self.diag("missing-domain", model.loc.clone(), format!("{key} has no domain: give one for {t}"), unit.clone());
                        }
                    }
                }
                model.symmetry.retain(|n| constants.contains(n));
                if !model.symmetry.is_empty() && (!model.properties.is_empty() || !spec.refinements.is_empty()) {
                    self.warn(
                        "symmetry-dropped",
                        constants_at.clone(),
                        "a symmetry is unsound with a property or refinement: dropped".into(),
                        unit.clone(),
                    );
                    model.symmetry.clear();
                }
            }
        }
        // what a spec it cannot read uses is not known: that spec is refused
        let (Unit::Spec(q) | Unit::Contract(q)) = &u;
        let read = !self.program.diagnostics.iter().any(|d| d.severity == Severity::Error && d.unit.as_ref() == Some(q));
        for (key, at) in domain_locs.into_iter().filter(|_| read) {
            if !used.contains(&key) {
                self.warn("unused-domain", at, format!("no parameter the model {name} checks has the type {key}"), unit.clone());
            }
        }
        self.program.models.push(model);
    }

    /// The `Model(...)` call `e` is, through `dataclasses.replace(model, ...)`,
    /// with the keywords of each replace over those it replaces.
    fn model_call(&self, file: usize, e: &Expr, depth: usize) -> Option<ast::ExprCall> {
        let Expr::Call(c) = e else { return None };
        if self.lib(file, &c.func).as_deref() == Some("Model") {
            return Some(c.clone());
        }
        let replace = self.dataclass_lib(file, &c.func).as_deref() == Some("replace");
        if !replace || depth > 32 {
            return None;
        }
        let Sym::Def(f, s) = self.resolve(file, c.arguments.args.first()?) else { return None };
        let Stmt::Assign(a) = &self.files[f].body[s] else { return None };
        let mut inner = self.model_call(f, &a.value, depth + 1)?;
        let named = |k: &ast::Keyword| k.arg.as_ref().map(|a| a.id.to_string());
        let mut keywords: Vec<ast::Keyword> = inner
            .arguments
            .keywords
            .iter()
            .filter(|k| named(k).is_none() || !c.arguments.keywords.iter().any(|o| named(o) == named(k)))
            .cloned()
            .collect();
        keywords.extend(c.arguments.keywords.iter().cloned());
        inner.arguments.keywords = keywords.into();
        Some(inner)
    }

    /// A parameter's domain, from the model's domains by type (checker.md §6).
    fn domain(
        &mut self,
        model: &mut Model,
        by_type: &[(String, Vec<Value>)],
        key: &str,
        ty: &Type,
        unit: &Option<String>,
        used: &mut Vec<String>,
    ) -> Result<(), String> {
        match type_domain(ty, by_type, used)? {
            values if values.is_empty() => {
                self.diag("vacuous", model.loc.clone(), format!("the domain of {key} is empty"), unit.clone());
            }
            values => model.domains.push((key.to_string(), values)),
        }
        Ok(())
    }

    /// The value an expression a model gives has, without running it.
    fn value(&self, file: usize, e: &Expr) -> Result<Value, String> {
        self.value_depth(file, e, 0)
    }

    fn value_depth(&self, file: usize, e: &Expr, depth: usize) -> Result<Value, String> {
        if depth > 64 {
            return Err("nested too deeply".into());
        }
        let value = self.compute(file, e, depth)?;
        if size(&value) > MAX_VALUES {
            return Err(format!("more than {MAX_VALUES} values"));
        }
        Ok(value)
    }

    /// The value of a module's name: its last binding's, as Python's once
    /// the module has run, unless a statement the reader does not follow
    /// binds it too.
    fn named(&self, file: usize, name: &str, depth: usize) -> Result<Value, String> {
        let Sym::Def(f, s) = self.sym(file, name) else {
            return Err(format!("{name} is no value a model can give"));
        };
        if let Some(x) = self.values.borrow().get(&(f, s)) {
            return x.clone();
        }
        let body = &self.files[f].body;
        let (targets, value): (Vec<&Expr>, _) = match &body[s] {
            Stmt::Assign(a) => (a.targets.iter().collect(), Some(&*a.value)),
            Stmt::AnnAssign(a) => (vec![&*a.target], a.value.as_deref()),
            _ => (vec![], None),
        };
        let x = match value {
            _ if targets.iter().any(|t| rebound(body, t)) => Err(format!("{name} is bound again, as by +=, for or a tuple")),
            Some(v) => self.value_depth(f, v, depth),
            None => Err(format!("{name} is no value")),
        };
        self.values.borrow_mut().insert((f, s), x.clone());
        x
    }

    fn compute(&self, file: usize, e: &Expr, depth: usize) -> Result<Value, String> {
        let v = |e: &Expr| self.value_depth(file, e, depth + 1);
        let all = |es: &[Expr]| es.iter().map(v).collect::<Result<Vec<_>, _>>();
        match e {
            Expr::NumberLiteral(n) => match &n.value {
                ast::Number::Int(i) => i.as_i64().map(Value::Int).ok_or_else(|| "an integer too large".into()),
                _ => Err("not an integer".into()),
            },
            Expr::UnaryOp(u) if u.op == ast::UnaryOp::USub => match v(&u.operand)? {
                Value::Int(i) => Ok(Value::Int(-i)),
                _ => Err("not an integer".into()),
            },
            Expr::BooleanLiteral(b) => Ok(Value::Bool(b.value)),
            Expr::NoneLiteral(_) => Ok(Value::None),
            Expr::StringLiteral(s) => Ok(Value::Str(s.value.to_str().to_string())),
            Expr::Tuple(t) => Ok(Value::Tuple(all(&t.elts)?)),
            Expr::List(l) => Ok(Value::List(all(&l.elts)?)),
            Expr::Set(s) => set(all(&s.elts)?),
            Expr::Dict(d) => {
                let mut kvs: Vec<(Value, Value)> = Vec::new();
                for item in &d.items {
                    let k = v(item.key.as_ref().ok_or("** in a constant")?)?;
                    let x = v(&item.value)?;
                    // Python keeps a key's last value
                    match kvs.iter_mut().find(|(k2, _)| *k2 == k) {
                        Some(kv) => kv.1 = x,
                        None => kvs.push((k, x)),
                    }
                }
                distinct(kvs.iter().map(|(k, _)| k))?;
                kvs.sort();
                Ok(Value::Dict(kvs))
            }
            Expr::Name(n) => self.named(file, &n.id, depth + 1),
            Expr::Attribute(a) => {
                if let Expr::Name(n) = &*a.value
                    && let Some(members) = self.program.enum_members(&self.files[file].path, &n.id)
                {
                    let m = a.attr.id.as_str();
                    return if members.iter().any(|x| x == m) {
                        Ok(Value::Enum { sort: n.id.to_string(), name: m.to_string() })
                    } else {
                        Err(format!("{} has no member {m}", n.id))
                    };
                }
                Err("no value a model can give".into())
            }
            Expr::Call(c) => {
                let args = &c.arguments.args;
                let Expr::Name(n) = &*c.func else { return Err("a call a model cannot give".into()) };
                match self.sym(file, &n.id) {
                    Sym::Builtin(b) => match (b.as_str(), args.as_ref()) {
                        ("frozenset" | "set", []) => set(vec![]),
                        ("list", []) => Ok(Value::List(vec![])),
                        ("tuple", []) => Ok(Value::Tuple(vec![])),
                        ("dict", []) => Ok(Value::Dict(vec![])),
                        ("frozenset" | "set", [x]) => match v(x)? {
                            Value::Set(xs) | Value::List(xs) | Value::Tuple(xs) => set(xs),
                            _ => Err("frozenset of no collection".into()),
                        },
                        ("tuple" | "list", [x]) => match v(x)? {
                            // Python's order is its hashes', TLA⁺ has none: sorted(...) is one
                            Value::Set(_) => Err(format!("{b} of a set is in an order Python's hashes give")),
                            Value::List(xs) | Value::Tuple(xs) if b == "tuple" => Ok(Value::Tuple(xs)),
                            Value::List(xs) | Value::Tuple(xs) => Ok(Value::List(xs)),
                            _ => Err(format!("{b} of no collection")),
                        },
                        ("range", _) => {
                            let ints = args
                                .iter()
                                .map(|a| match v(a)? {
                                    Value::Int(i) => Ok(i),
                                    _ => Err("range of no integer".to_string()),
                                })
                                .collect::<Result<Vec<_>, _>>()?;
                            let (lo, hi, step) = match ints.as_slice() {
                                [hi] => (0, *hi, 1),
                                [lo, hi] => (*lo, *hi, 1),
                                [lo, hi, s] if *s != 0 => (*lo, *hi, *s),
                                _ => return Err("range of this form".into()),
                            };
                            let mut out = Vec::new();
                            let mut i = Some(lo);
                            while let Some(x) = i.filter(|&x| (step > 0 && x < hi) || (step < 0 && x > hi)) {
                                out.push(Value::Int(x));
                                if out.len() > MAX_VALUES {
                                    return Err(format!("more than {MAX_VALUES} values"));
                                }
                                i = x.checked_add(step);
                            }
                            Ok(Value::List(out))
                        }
                        ("len", [x]) => match v(x)? {
                            Value::Str(s) => Ok(Value::Int(s.chars().count() as i64)),
                            Value::Set(xs) | Value::List(xs) | Value::Tuple(xs) => Ok(Value::Int(xs.len() as i64)),
                            Value::Dict(kvs) => Ok(Value::Int(kvs.len() as i64)),
                            _ => Err("len of no collection".into()),
                        },
                        _ => Err(format!("{b}(...) is no value a model can give")),
                    },
                    // a set of model values, as a model's constant takes it
                    Sym::Lib(m) if m == "Symmetry" => match args.as_ref() {
                        [] => set(vec![]),
                        [x] => match v(x)? {
                            Value::Set(xs) | Value::List(xs) | Value::Tuple(xs) if xs.iter().all(|x| matches!(x, Value::Model { .. })) => {
                                set(xs)
                            }
                            _ => Err("Symmetry holds model values".into()),
                        },
                        _ => Err("Symmetry takes one set".into()),
                    },
                    Sym::Def(f, s) if self.is_model_value_class(f, s) => match args.as_ref() {
                        [Expr::StringLiteral(name)] => Ok(Value::Model { sort: n.id.to_string(), name: name.value.to_str().to_string() }),
                        _ => Err("a model value takes its name".into()),
                    },
                    _ => {
                        if let Some(rec) = self.program.record(&self.files[file].path, &n.id).cloned() {
                            if c.arguments.keywords.iter().any(|k| k.arg.is_none()) || args.iter().any(|a| matches!(a, Expr::Starred(_))) {
                                return Err(format!("{}(...): *args and **kwargs are not supported", rec.name));
                            }
                            if args.len() > rec.fields.len() {
                                return Err(format!("{} takes at most {} positional arguments", rec.name, rec.fields.len()));
                            }
                            let mut bound: Vec<Option<Value>> = vec![None; rec.fields.len()];
                            for (i, a) in args.iter().enumerate() {
                                bound[i] = Some(v(a)?);
                            }
                            for kw in &c.arguments.keywords {
                                let kw_name = kw.arg.as_ref().unwrap().id.as_str();
                                let Some(idx) = rec.fields.iter().position(|f| f.name == kw_name) else {
                                    return Err(format!("{} has no field {kw_name}", rec.name));
                                };
                                if bound[idx].is_some() {
                                    return Err(format!("{} got multiple values for field {kw_name}", rec.name));
                                }
                                bound[idx] = Some(v(&kw.value)?);
                            }
                            let mut fields = Vec::with_capacity(rec.fields.len());
                            for (f, val_opt) in rec.fields.iter().zip(bound) {
                                let val = match val_opt.or_else(|| f.value.clone()) {
                                    Some(val) => val,
                                    None => return Err(format!("{} missing required field {}", rec.name, f.name)),
                                };
                                if !f.ty.holds(&val) {
                                    return Err(format!("{}.{} got a value not of its declared type", rec.name, f.name));
                                }
                                fields.push((f.name.clone(), val));
                            }
                            return Ok(Value::Record { name: rec.name, is_tuple: rec.is_tuple, fields });
                        }
                        Err(format!("{}(...) is no value a model can give", n.id))
                    }
                }
            }
            _ => Err("no value a model can give".into()),
        }
    }

    fn literal(&self, file: usize, e: &Expr) -> Result<Value, String> {
        match e {
            Expr::StringLiteral(s) => Ok(Value::Str(s.value.to_str().to_string())),
            Expr::BooleanLiteral(b) => Ok(Value::Bool(b.value)),
            Expr::NoneLiteral(_) => Ok(Value::None),
            Expr::NumberLiteral(n) => match &n.value {
                ast::Number::Int(i) => i.as_i64().map(Value::Int).ok_or_else(|| "an integer too large".into()),
                _ => Err("a Literal of no integer".into()),
            },
            Expr::UnaryOp(u) if u.op == ast::UnaryOp::USub => match self.literal(file, &u.operand)? {
                Value::Int(i) => Ok(Value::Int(-i)),
                _ => Err("a Literal of this form".into()),
            },
            Expr::Attribute(a) => {
                if let Expr::Name(n) = &*a.value
                    && let Some(members) = self.program.enum_members(&self.files[file].path, &n.id)
                {
                    let m = a.attr.id.as_str();
                    return if members.iter().any(|x| x == m) {
                        Ok(Value::Enum { sort: n.id.to_string(), name: m.to_string() })
                    } else {
                        Err(format!("{} has no member {m}", n.id))
                    };
                }
                Err("a Literal of this form".into())
            }
            _ => Err("a Literal of this form".into()),
        }
    }
}

fn set(mut xs: Vec<Value>) -> Result<Value, String> {
    xs.sort();
    xs.dedup();
    distinct(&xs)?;
    Ok(Value::Set(xs))
}

/// Refuses keys of a set or dict where a bool meets an integer: TLA⁺
/// cannot compare them to build it, and Python holds `True == 1`.
fn distinct<'a>(keys: impl IntoIterator<Item = &'a Value>) -> Result<(), String> {
    /// What of a value TLA⁺ compares: a bool, an integer, those inside
    /// it, a tuple's by place.
    #[derive(PartialEq, Eq, PartialOrd, Ord)]
    enum Shape {
        Bool,
        Int,
        Tuple(Vec<Shape>),
        Of(Vec<Shape>),
        Other,
    }
    fn shape(v: &Value) -> Shape {
        match v {
            Value::Bool(_) => Shape::Bool,
            Value::Int(_) => Shape::Int,
            Value::Tuple(xs) => Shape::Tuple(xs.iter().map(shape).collect()),
            Value::Record { fields, .. } => Shape::Tuple(fields.iter().map(|(_, v)| shape(v)).collect()),
            Value::Set(xs) => shapes(xs),
            _ => Shape::Other,
        }
    }
    fn shapes<'a>(xs: impl IntoIterator<Item = &'a Value>) -> Shape {
        let mut out: Vec<Shape> = xs.into_iter().map(shape).collect();
        out.sort();
        out.dedup();
        Shape::Of(out)
    }
    fn meets(a: &Shape, b: &Shape) -> bool {
        match (a, b) {
            (Shape::Bool, Shape::Int) | (Shape::Int, Shape::Bool) => true,
            (Shape::Tuple(xs), Shape::Tuple(ys)) => xs.iter().zip(ys).any(|(x, y)| meets(x, y)),
            (Shape::Of(xs), Shape::Of(ys)) => xs.iter().any(|x| ys.iter().any(|y| meets(x, y))),
            _ => false,
        }
    }
    let keys = shapes(keys);
    if meets(&keys, &keys) {
        return Err("keys of bools and integers: Python holds True == 1, and TLA⁺ cannot compare them".into());
    }
    Ok(())
}

/// A union as typing makes it: flat, each member once, and one member
/// itself (`Union[int, int]` is `int`).
fn union(parts: Vec<Type>) -> Type {
    let mut out: Vec<Type> = Vec::new();
    for p in parts {
        let ps = match p {
            Type::Union(ps) => ps,
            p => vec![p],
        };
        for p in ps {
            if !out.contains(&p) {
                out.push(p);
            }
        }
    }
    if out.len() == 1 { out.pop().unwrap() } else { Type::Union(out) }
}

/// The values of a type, from the model's domains by the type's names
/// (its aliases as written, then the type under them), or from the type
/// itself; else the name to give one for.
/// The domain of `ty` from the model's, by type; each key looked up is `used`.
fn type_domain(ty: &Type, by_type: &[(String, Vec<Value>)], used: &mut Vec<String>) -> Result<Vec<Value>, String> {
    let mut lookup = |k: &str| {
        let found = by_type.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone());
        if found.is_some() {
            used.push(k.to_string());
        }
        found
    };
    match ty {
        Type::Alias { name, base, .. } => match (!name.is_empty()).then(|| lookup(name)).flatten() {
            Some(v) => Ok(v),
            None => type_domain(base, by_type, used).map_err(|e| if name.is_empty() { e } else { name.clone() }),
        },
        Type::Int => lookup("int").ok_or_else(|| "int".into()),
        Type::Str => lookup("str").ok_or_else(|| "str".into()),
        Type::Bool => Ok(lookup("bool").unwrap_or(vec![Value::Bool(false), Value::Bool(true)])),
        Type::None => Ok(vec![Value::None]),
        Type::Literal(vs) => Ok(vs.clone()),
        Type::Model(n) | Type::Enum(n) | Type::Var(n) => lookup(n).ok_or_else(|| n.clone()),
        Type::Record(n) => Err(n.clone()),
        Type::Union(ps) => {
            let mut out = Vec::new();
            for p in ps {
                out.extend(type_domain(p, by_type, used)?);
            }
            Ok(out)
        }
        Type::Seq { .. } | Type::Set { .. } | Type::Dict(..) | Type::Values(_) => Err("this collection type".into()),
    }
}

fn merge(spec: &mut Spec, base: Spec) {
    spec.constants.extend(base.constants);
    spec.variables.extend(base.variables);
    spec.unread.extend(base.unread);
    spec.bodied.extend(base.bodied);
    spec.clauses.extend(base.clauses);
    spec.actions.extend(base.actions);
    spec.operators.extend(base.operators);
    spec.refinements.extend(base.refinements);
    spec.bases.extend(base.bases);
}

/// The variables `prime(s.x)` names in a predicate.
fn primes(l: &Lambda) -> Vec<String> {
    let mut out = Vec::new();
    let state = l.params.first().cloned().unwrap_or_default();
    let Ok(body) = &l.body else { return out };
    walk_expr(body, &mut |e| {
        if let Expr::Call(c) = e
            && matches!(&*c.func, Expr::Name(n) if n.id.as_str() == "prime")
            && let Some(Expr::Attribute(a)) = c.arguments.args.first()
            && matches!(&*a.value, Expr::Name(n) if n.id.as_str() == state)
            && !out.contains(&a.attr.id.to_string())
        {
            out.push(a.attr.id.to_string());
        }
    });
    out
}

/// Whether a module binds the name `target` other than as `sym` reads it:
/// by `+=`, a tuple, `for`, `del`, or under an `if` or a loop.
fn rebound(body: &[Stmt], target: &Expr) -> bool {
    use ruff_python_ast::visitor::{Visitor, walk_expr, walk_stmt};
    struct V<'n>(&'n str, bool);
    impl<'a> Visitor<'a> for V<'_> {
        fn visit_stmt(&mut self, s: &'a Stmt) {
            if !matches!(s, Stmt::FunctionDef(_) | Stmt::ClassDef(_)) {
                walk_stmt(self, s)
            }
        }
        fn visit_expr(&mut self, e: &'a Expr) {
            if let Expr::Name(n) = e
                && n.id.as_str() == self.0
                && !n.ctx.is_load()
            {
                self.1 = true
            }
            walk_expr(self, e)
        }
    }
    let Expr::Name(name) = target else { return false };
    let mut v = V(name.id.as_str(), false);
    for s in body {
        match s {
            Stmt::Assign(a) if a.targets.iter().all(|t| matches!(t, Expr::Name(_))) => v.visit_expr(&a.value),
            Stmt::AnnAssign(a) if matches!(&*a.target, Expr::Name(_)) => a.value.iter().for_each(|x| v.visit_expr(x)),
            s => v.visit_stmt(s),
        }
    }
    v.1
}

/// Whether `s.name` occurs in an expression over the state `s`.
fn mentions(e: &Expr, state: &str, name: &str) -> bool {
    let mut found = false;
    walk_expr(e, &mut |e| {
        if let Expr::Attribute(a) = e
            && a.attr.id.as_str() == name
            && matches!(&*a.value, Expr::Name(n) if n.id.as_str() == state)
        {
            found = true;
        }
    });
    found
}

pub(crate) fn walk_expr(e: &Expr, f: &mut dyn FnMut(&Expr)) {
    use ruff_python_ast::visitor::{Visitor, walk_expr as walk};
    struct V<'a>(&'a mut dyn FnMut(&Expr));
    impl<'a> Visitor<'a> for V<'_> {
        fn visit_expr(&mut self, e: &'a Expr) {
            (self.0)(e);
            walk(self, e);
        }
    }
    V(f).visit_expr(e);
}

/// Each `raise` a body reaches after it may have changed the state, as
/// temporal-typing's front-end finds them: a write before it on its path, or
/// one anywhere in a loop around it. Gives whether the body may have written.
fn raise_after_write(body: &[Stmt], methods: &[ast::StmtFunctionDef], mut wrote: bool, out: &mut Vec<TextSize>) -> bool {
    let writes = |b: &[Stmt]| !self_writes(b, methods, &mut HashSet::new()).is_empty();
    for s in body {
        wrote = match s {
            Stmt::Raise(r) => {
                if wrote {
                    out.push(r.range.start());
                }
                wrote
            }
            Stmt::If(i) => {
                let a = raise_after_write(&i.body, methods, wrote, out);
                let mut b = false;
                for c in &i.elif_else_clauses {
                    b |= raise_after_write(&c.body, methods, wrote, out); // every clause, for its raises
                }
                wrote || a || b
            }
            Stmt::For(ast::StmtFor { body, .. }) | Stmt::While(ast::StmtWhile { body, .. }) => {
                raise_after_write(body, methods, wrote || writes(body), out) || wrote
            }
            s => wrote || writes(std::slice::from_ref(s)),
        };
    }
    wrote
}

/// The variables a method body writes on `self`, through the methods it calls too.
fn self_writes(body: &[Stmt], methods: &[ast::StmtFunctionDef], seen: &mut HashSet<String>) -> Vec<String> {
    use ruff_python_ast::visitor::{Visitor, walk_expr, walk_stmt};
    struct V<'m> {
        out: Vec<String>,
        calls: Vec<String>,
        _m: std::marker::PhantomData<&'m ()>,
    }
    fn root(e: &Expr) -> Option<String> {
        match e {
            Expr::Attribute(a) if matches!(&*a.value, Expr::Name(n) if n.id.as_str() == "self") => Some(a.attr.id.to_string()),
            Expr::Attribute(a) => root(&a.value),
            Expr::Subscript(s) => root(&s.value),
            _ => None,
        }
    }
    impl<'a> Visitor<'a> for V<'_> {
        fn visit_stmt(&mut self, s: &'a Stmt) {
            let targets: Vec<&Expr> = match s {
                Stmt::Assign(a) => a.targets.iter().collect(),
                Stmt::AugAssign(a) => vec![&a.target],
                Stmt::AnnAssign(a) => vec![&a.target],
                Stmt::Delete(d) => d.targets.iter().collect(),
                _ => vec![],
            };
            for t in targets {
                let ts: Vec<&Expr> = match t {
                    Expr::Tuple(t) => t.elts.iter().collect(),
                    t => vec![t],
                };
                for t in ts {
                    if let Some(r) = root(t)
                        && !self.out.contains(&r)
                    {
                        self.out.push(r);
                    }
                }
            }
            if !matches!(s, Stmt::FunctionDef(_) | Stmt::ClassDef(_)) {
                walk_stmt(self, s);
            }
        }
        fn visit_expr(&mut self, e: &'a Expr) {
            if let Expr::Call(c) = e
                && let Expr::Attribute(a) = &*c.func
            {
                if MUTATORS.contains(&a.attr.id.as_str())
                    && let Some(r) = root(&a.value)
                    && !self.out.contains(&r)
                {
                    self.out.push(r);
                }
                if matches!(&*a.value, Expr::Name(n) if n.id.as_str() == "self") {
                    self.calls.push(a.attr.id.to_string());
                }
            }
            walk_expr(self, e);
        }
    }
    let mut v = V { out: Vec::new(), calls: Vec::new(), _m: std::marker::PhantomData };
    for s in body {
        v.visit_stmt(s);
    }
    for c in std::mem::take(&mut v.calls) {
        if seen.insert(c.clone())
            && let Some(m) = methods.iter().find(|m| m.name.id.as_str() == c)
        {
            for w in self_writes(&m.body, methods, seen) {
                if !v.out.contains(&w) {
                    v.out.push(w);
                }
            }
        }
    }
    v.out
}

/// Each field of `state` that `body` assigns, deletes from or changes in
/// place, as `self.x[k].append(v)` does: in the body itself, as
/// temporal-typing's front-end has it, not in the methods it calls.
fn fields_written(body: &[Stmt], state: &str) -> Vec<String> {
    use ruff_python_ast::visitor::{Visitor, walk_expr, walk_stmt};
    struct V<'s> {
        state: &'s str,
        out: Vec<String>,
    }
    impl V<'_> {
        /// `x` of `state.x`, `state.x[k]` or `state.x.y`, anywhere in `target`.
        fn target(&mut self, target: &Expr) {
            let parts = match target {
                Expr::Tuple(ast::ExprTuple { elts, .. }) | Expr::List(ast::ExprList { elts, .. }) => elts.iter().collect(),
                t => vec![t],
            };
            for mut e in parts {
                if let Expr::Starred(s) = e {
                    e = &s.value;
                }
                if matches!(e, Expr::Tuple(_) | Expr::List(_)) {
                    self.target(e);
                    continue;
                }
                while let Expr::Attribute(ast::ExprAttribute { value, .. }) | Expr::Subscript(ast::ExprSubscript { value, .. }) = e {
                    if let (Expr::Attribute(a), Expr::Name(n)) = (e, &**value)
                        && n.id.as_str() == self.state
                    {
                        self.out.push(a.attr.id.to_string());
                        break;
                    }
                    e = value;
                }
            }
        }
    }
    impl<'a> Visitor<'a> for V<'_> {
        fn visit_stmt(&mut self, s: &'a Stmt) {
            match s {
                Stmt::Assign(a) => a.targets.iter().for_each(|t| self.target(t)),
                Stmt::Delete(d) => d.targets.iter().for_each(|t| self.target(t)),
                Stmt::AugAssign(a) => self.target(&a.target),
                Stmt::AnnAssign(a) => self.target(&a.target),
                _ => {}
            }
            walk_stmt(self, s);
        }
        fn visit_expr(&mut self, e: &'a Expr) {
            if let Expr::Call(c) = e
                && let Expr::Attribute(a) = &*c.func
                && MUTATORS.contains(&a.attr.id.as_str())
            {
                self.target(&a.value);
            }
            walk_expr(self, e);
        }
    }
    let mut v = V { state, out: Vec::new() };
    v.visit_body(body);
    v.out
}

pub(crate) fn collect(path: &Path, out: &mut Vec<PathBuf>) {
    if path.is_dir() {
        let Ok(entries) = std::fs::read_dir(path) else { return };
        let mut entries: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
        entries.sort();
        for p in entries {
            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if name.starts_with('.') || name == "__pycache__" {
                continue;
            }
            if p.is_dir() || name.ends_with(".py") {
                collect(&p, out);
            }
        }
    } else {
        out.push(path.to_path_buf());
    }
}

/// The directory above the package a directory is in.
fn package_root(dir: &Path) -> PathBuf {
    let mut d = dir.to_path_buf();
    while d.join("__init__.py").is_file() {
        match d.parent() {
            Some(p) => d = p.to_path_buf(),
            None => break,
        }
    }
    d
}

/// A file's dotted name, as Python knows it.
/// How many packages hold the module at `path`: `.` is the innermost.
fn package_depth(path: &Path) -> usize {
    let mut n = 0;
    let mut d = path.parent();
    while let Some(dir) = d.filter(|d| d.join("__init__.py").is_file()) {
        n += 1;
        d = dir.parent();
    }
    n
}

fn module_name(path: &Path) -> String {
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_string();
    let mut parts = if stem == "__init__" { vec![] } else { vec![stem] };
    let mut d = path.parent().map(Path::to_path_buf);
    while let Some(dir) = d {
        if !dir.join("__init__.py").is_file() {
            break;
        }
        if let Some(n) = dir.file_name().and_then(|n| n.to_str()) {
            parts.push(n.to_string());
        }
        d = dir.parent().map(Path::to_path_buf);
    }
    parts.reverse();
    parts.join(".")
}

/// A constant whose integers TLA⁺ holds: Manyan's, like TLC's, are 32-bit.
fn within_tla(v: Value) -> Result<Value, String> {
    fn ok(v: &Value) -> bool {
        match v {
            Value::Int(i) => i32::try_from(*i).is_ok(),
            Value::Tuple(xs) | Value::List(xs) | Value::Set(xs) => xs.iter().all(ok),
            Value::Dict(kvs) => kvs.iter().all(|(k, v)| ok(k) && ok(v)),
            Value::Record { fields, .. } => fields.iter().all(|(_, v)| ok(v)),
            _ => true,
        }
    }
    if ok(&v) { Ok(v) } else { Err("it holds an integer past TLA⁺'s 32 bits".into()) }
}

/// `module.member`, `member` where the module is the package itself (`from . import m`).
fn dotted(module: &str, member: &str) -> String {
    if module.is_empty() { member.to_string() } else { format!("{module}.{member}") }
}

/// A name, or `m.name`, as written.
fn spelled(e: &Expr) -> String {
    match e {
        Expr::Name(n) => n.id.to_string(),
        Expr::Attribute(a) => format!("{}.{}", spelled(&a.value), a.attr.id),
        _ => "it".into(),
    }
}

/// Each annotation written as a string, `-> "Annotated[None, Action()]"`,
/// as the expression it holds, at its place in the source.
fn unquote(source: &str, body: &mut [Stmt]) {
    let parse = |e: &mut Expr| {
        if let Expr::StringLiteral(s) = e
            && let Some(lit) = s.as_single_part_string()
            && let Ok(parsed) = ruff_python_parser::parse_string_annotation(source, lit)
        {
            *e = *parsed.into_syntax().body;
        }
    };
    for stmt in body {
        match stmt {
            Stmt::AnnAssign(a) => parse(&mut a.annotation),
            Stmt::ClassDef(c) => unquote(source, &mut c.body),
            Stmt::FunctionDef(d) => {
                if let Some(r) = d.returns.as_deref_mut() {
                    parse(r);
                }
                let ps = &mut *d.parameters;
                for p in ps.posonlyargs.iter_mut().chain(ps.args.iter_mut()).chain(ps.kwonlyargs.iter_mut()) {
                    if let Some(a) = p.parameter.annotation.as_deref_mut() {
                        parse(a);
                    }
                }
            }
            _ => {}
        }
    }
}
