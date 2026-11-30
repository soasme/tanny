//! What Python's compiler rejects that its parser takes: a parameter named
//! twice, a late `from __future__`, `return` outside a function, and the
//! like, found by ruff's SemanticSyntaxChecker.

use std::cell::RefCell;

use ruff_python_ast::visitor::{self, Visitor};
use ruff_python_ast::{self as ast, Expr, PythonVersion, Stmt};
use ruff_python_parser::semantic_errors::{
    LazyImportContext, SemanticSyntaxChecker, SemanticSyntaxContext, SemanticSyntaxError, SemanticSyntaxErrorKind as Kind,
};
use ruff_text_size::{TextRange, TextSize};

/// The first error compiling `body` finds, if any: where, and why.
pub(crate) fn syntax_error(body: &[Stmt], source: &str) -> Option<(TextSize, String)> {
    let future_annotations = body.iter().any(|s| {
        matches!(s, Stmt::ImportFrom(i) if i.module.as_ref().is_some_and(|m| m == "__future__") && i.names.iter().any(|a| &a.name == "annotations"))
    });
    let mut c = Compiler {
        source,
        future_annotations,
        frames: vec![(Frame::Module, 0, declared(body))],
        checker: Default::default(),
        errors: Default::default(),
        late: Vec::new(),
    };
    c.visit_body(body);
    let found = c.errors.into_inner().into_iter().map(|e| {
        let at = match e.kind {
            // CPython finds it at the declaration
            Kind::LoadBeforeGlobalDeclaration { start, .. } | Kind::LoadBeforeNonlocalDeclaration { start, .. } => start,
            _ => e.range.start(),
        };
        (stage(&e.kind), at, e.to_string())
    });
    found.chain(c.late.into_iter().map(|(at, m)| (0, at, m))).min().map(|(_, at, m)| (at, m))
}

/// When CPython's compiler finds an error: building the symbol table, in
/// the order of the source; resolving it; or generating code.
fn stage(k: &Kind) -> u8 {
    match k {
        Kind::NonlocalWithoutBinding(..) | Kind::NonlocalAndGlobal(..) => 1,
        Kind::DuplicateKeywordArgument(..)
        | Kind::ReturnOutsideFunction
        | Kind::YieldOutsideFunction(..)
        | Kind::BreakOutsideLoop
        | Kind::ContinueOutsideLoop
        | Kind::NonlocalDeclarationAtModuleLevel
        | Kind::ReturnInGenerator
        | Kind::MultipleCaseAssignment(..)
        | Kind::IrrefutableCasePattern(..)
        | Kind::DuplicateMatchKey(..)
        | Kind::DuplicateMatchClassAttribute(..)
        | Kind::DifferentMatchPatternBindings
        | Kind::MultipleStarredNamesInSequencePattern
        | Kind::MultipleStarredExpressions
        | Kind::SingleStarredAssignment
        | Kind::YieldFromInAsyncFunction => 2,
        _ => 0,
    }
}

/// A name a scope declares global, or nonlocal, and where.
struct Declared {
    name: String,
    at: TextSize,
    nonlocal: bool,
}

/// What a scope's body declares: not the functions' and classes' in it.
fn declared(body: &[Stmt]) -> Vec<Declared> {
    use ruff_python_ast::statement_visitor::{StatementVisitor, walk_stmt};
    struct Walk(Vec<Declared>);
    impl<'a> StatementVisitor<'a> for Walk {
        fn visit_stmt(&mut self, s: &'a Stmt) {
            let (names, at, nonlocal) = match s {
                Stmt::Global(g) => (&g.names, g.range.start(), false),
                Stmt::Nonlocal(n) => (&n.names, n.range.start(), true),
                Stmt::FunctionDef(_) | Stmt::ClassDef(_) => return,
                _ => return walk_stmt(self, s),
            };
            self.0.extend(names.iter().map(|n| Declared { name: n.to_string(), at, nonlocal }));
        }
    }
    let mut w = Walk(Vec::new());
    w.visit_body(body);
    w.0
}

enum Frame {
    Module,
    Class,
    /// A def's or lambda's, async or not, with its parameters.
    Function(bool, Vec<String>),
    /// Async or not, a generator expression or not.
    Comprehension(bool, bool),
}

struct Compiler<'s> {
    source: &'s str,
    future_annotations: bool,
    /// Each scope around, with how many loops in it are around, and what
    /// it declares global or nonlocal.
    frames: Vec<(Frame, usize, Vec<Declared>)>,
    checker: SemanticSyntaxChecker,
    errors: RefCell<Vec<SemanticSyntaxError>>,
    /// What the checker does not find: a name bound before its declaration.
    late: Vec<(TextSize, String)>,
}

impl Compiler<'_> {
    fn frame(&self) -> &Frame {
        &self.frames.last().expect("the module's").0
    }

    /// The nearest scope that is not a comprehension.
    fn around(&self) -> &Frame {
        self.frames.iter().rev().map(|f| &f.0).find(|f| !matches!(f, Frame::Comprehension(..))).expect("the module's")
    }

    /// How the nearest scope that is not a comprehension declares `name`,
    /// in the order of the source.
    fn declarations(&self, name: &str) -> impl Iterator<Item = &Declared> {
        let (_, _, d) = self.frames.iter().rev().find(|f| !matches!(f.0, Frame::Comprehension(..))).expect("the module's");
        d.iter().filter(move |d| d.name == name)
    }

    /// A name bound before a global or nonlocal statement that declares it.
    fn bound(&mut self, name: &str, at: TextSize) {
        if matches!(self.frame(), Frame::Comprehension(..)) {
            return; // what an inlined comprehension binds is its own
        }
        let found = self.declarations(name).find(|d| at < d.at).map(|d| (d.at, if d.nonlocal { "nonlocal" } else { "global" }));
        if let Some((declared, kind)) = found {
            self.late.push((declared, format!("name '{name}' is assigned to before {kind} declaration")));
        }
    }

    fn within(&mut self, frame: Frame, body: &[Stmt], visit: impl FnOnce(&mut Self)) {
        self.frames.push((frame, 0, declared(body)));
        visit(self);
        self.frames.pop();
    }

    fn comprehension(&mut self, generators: &[ast::Comprehension], elts: &[&Expr], generator: bool) {
        // the first iterable runs where the comprehension is written
        if let Some(g) = generators.first() {
            self.visit_expr(&g.iter);
        }
        let frame = Frame::Comprehension(generators.iter().any(|g| g.is_async), generator);
        self.within(frame, &[], |c| {
            for (i, g) in generators.iter().enumerate() {
                if i > 0 {
                    c.visit_expr(&g.iter);
                }
                c.visit_expr(&g.target);
                for e in &g.ifs {
                    c.visit_expr(e);
                }
            }
            for e in elts {
                c.visit_expr(e);
            }
        });
    }
}

fn names(p: &ast::Parameters) -> Vec<String> {
    p.iter().map(|x| x.name().to_string()).collect()
}

impl<'a> Visitor<'a> for Compiler<'_> {
    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        let mut checker = std::mem::take(&mut self.checker);
        checker.visit_stmt(stmt, self);
        self.checker = checker;
        match stmt {
            Stmt::FunctionDef(d) => {
                for dec in &d.decorator_list {
                    self.visit_decorator(dec);
                }
                self.visit_parameters(&d.parameters);
                if let Some(r) = &d.returns {
                    self.visit_annotation(r);
                }
                self.within(Frame::Function(d.is_async, names(&d.parameters)), &d.body, |c| c.visit_body(&d.body));
                self.bound(&d.name, d.range.start());
            }
            Stmt::ClassDef(k) => {
                for dec in &k.decorator_list {
                    self.visit_decorator(dec);
                }
                if let Some(a) = &k.arguments {
                    self.visit_arguments(a);
                }
                self.within(Frame::Class, &k.body, |c| c.visit_body(&k.body));
                self.bound(&k.name, k.range.start());
            }
            Stmt::For(ast::StmtFor { body, orelse, .. }) | Stmt::While(ast::StmtWhile { body, orelse, .. }) => {
                match stmt {
                    Stmt::For(f) => {
                        self.visit_expr(&f.iter);
                        self.visit_expr(&f.target);
                    }
                    Stmt::While(w) => self.visit_expr(&w.test),
                    _ => {}
                }
                self.frames.last_mut().expect("the module's").1 += 1;
                self.visit_body(body);
                self.frames.last_mut().expect("the module's").1 -= 1;
                self.visit_body(orelse);
            }
            _ => visitor::walk_stmt(self, stmt),
        }
    }

    fn visit_except_handler(&mut self, h: &'a ast::ExceptHandler) {
        let ast::ExceptHandler::ExceptHandler(e) = h;
        if let Some(n) = &e.name {
            self.bound(n, n.range.start());
        }
        visitor::walk_except_handler(self, h);
    }

    fn visit_expr(&mut self, expr: &'a Expr) {
        let mut checker = std::mem::take(&mut self.checker);
        checker.visit_expr(expr, self);
        self.checker = checker;
        match expr {
            Expr::Lambda(l) => {
                if let Some(p) = &l.parameters {
                    self.visit_parameters(p);
                }
                let params = l.parameters.as_deref().map(names).unwrap_or_default();
                self.within(Frame::Function(false, params), &[], |c| c.visit_expr(&l.body));
            }
            Expr::Name(n) if !n.ctx.is_load() => {
                self.bound(&n.id, n.range.start());
            }
            Expr::ListComp(c) => self.comprehension(&c.generators, &[&c.elt], false),
            Expr::SetComp(c) => self.comprehension(&c.generators, &[&c.elt], false),
            Expr::Generator(c) => self.comprehension(&c.generators, &[&c.elt], true),
            Expr::DictComp(c) => {
                self.comprehension(&c.generators, &[c.key.as_deref(), Some(&c.value)].into_iter().flatten().collect::<Vec<_>>(), false)
            }
            _ => visitor::walk_expr(self, expr),
        }
    }
}

impl SemanticSyntaxContext for Compiler<'_> {
    fn future_annotations_or_stub(&self) -> bool {
        self.future_annotations
    }

    fn lazy_import_context(&self) -> Option<LazyImportContext> {
        None
    }

    fn python_version(&self) -> PythonVersion {
        PythonVersion::PY314
    }

    fn source(&self) -> &str {
        self.source
    }

    // Whether a scope around binds a name: not tracked, so what it finds
    // is never reported.
    fn global(&self, name: &str) -> Option<TextRange> {
        if matches!(self.frame(), Frame::Comprehension(..)) {
            return None; // what an inlined comprehension reads is its own
        }
        self.declarations(name).find(|d| !d.nonlocal).map(|d| TextRange::empty(d.at))
    }

    fn has_nonlocal_binding(&self, _: &str) -> bool {
        true
    }

    fn in_async_context(&self) -> bool {
        matches!(self.around(), Frame::Function(true, _))
    }

    fn in_await_allowed_context(&self) -> bool {
        matches!(self.around(), Frame::Function(..))
    }

    fn in_yield_allowed_context(&self) -> bool {
        matches!(self.frame(), Frame::Function(..))
    }

    fn in_sync_comprehension(&self) -> bool {
        self.frames
            .iter()
            .rev()
            .map(|f| &f.0)
            .take_while(|f| matches!(f, Frame::Comprehension(..)))
            .any(|f| matches!(f, Frame::Comprehension(false, _)))
    }

    fn in_class_body_comprehension(&self) -> bool {
        matches!(self.around(), Frame::Class)
    }

    fn in_module_scope(&self) -> bool {
        matches!(self.frame(), Frame::Module)
    }

    fn in_function_scope(&self) -> bool {
        matches!(self.frame(), Frame::Function(..))
    }

    fn in_generator_context(&self) -> bool {
        matches!(self.frame(), Frame::Comprehension(_, true))
    }

    fn in_notebook(&self) -> bool {
        false
    }

    fn report_semantic_error(&self, mut error: SemanticSyntaxError) {
        if let Kind::AnnotatedGlobal(name) = &error.kind
            && let Some(d) = self.declarations(name).find(|d| !d.nonlocal)
        {
            error.range = TextRange::empty(d.at); // CPython finds it at the declaration
        }
        self.errors.borrow_mut().push(error);
    }

    fn in_loop_context(&self) -> bool {
        self.frames.last().is_some_and(|f| f.1 > 0)
    }

    fn is_bound_parameter(&self, name: &str) -> bool {
        matches!(self.frame(), Frame::Function(_, params) if params.iter().any(|p| p == name))
    }
}

#[cfg(test)]
mod tests {
    /// The line of the error Python's compiler finds first, as CPython 3.14 finds it.
    fn line(source: &str) -> Option<usize> {
        let parsed = ruff_python_parser::parse_module(source).unwrap();
        super::syntax_error(&parsed.syntax().body, source).map(|(at, _)| source[..at.to_usize()].lines().count())
    }

    #[test]
    fn as_cpython_finds_them() {
        let cases = [
            // bound before a declaration of it, the first or one after
            ("def f():\n    C = 1\n    global C\n", Some(3)),
            ("def f():\n    global C\n    C = 1\n    global C\n", Some(4)),
            ("def f():\n    def g(): pass\n    global g\n", Some(3)),
            ("def f():\n    try: pass\n    except E as e: pass\n    global e\n", Some(4)),
            ("def f():\n    for C in y: pass\n    global C\n", Some(3)),
            ("def f():\n    del C\n    global C\n", Some(3)),
            ("def f():\n    x = 0\n    def g():\n        x = 1\n        nonlocal x\n", Some(5)),
            ("def f():\n    print(C)\n    global C\n", Some(3)),
            ("def f():\n    C: int\n    global C\n", Some(3)),
            ("def f():\n    [x for x in C]\n    global C\n", Some(3)),
            // what is not bound in the function's own scope
            ("def f():\n    import os\n    global os\n", None),
            ("def f():\n    [C for C in y]\n    global C\n", None),
            ("def f():\n    [C for x in y]\n    global C\n", None),
            ("def f():\n    global C\n    C = 1\n", None),
            ("global C\nC = 1\n", None),
            // the symbol table's errors before the code generator's
            ("f(a=1, a=2)\ndef g(s, s): pass\n", Some(2)),
            ("break\ndef g(s, s): pass\n", Some(2)),
            ("def g(s, s): pass\nf(a=1, a=2)\n", Some(1)),
        ];
        for (source, want) in cases {
            assert_eq!(line(source), want, "{source}");
        }
    }
}
