//! What Python's compiler rejects that its parser takes: a parameter named
//! twice, a late `from __future__`, `return` outside a function, and the
//! like, found by ruff's SemanticSyntaxChecker.

use std::cell::RefCell;

use ruff_python_ast::visitor::{self, Visitor};
use ruff_python_ast::{self as ast, Expr, PythonVersion, Stmt};
use ruff_python_parser::semantic_errors::{LazyImportContext, SemanticSyntaxChecker, SemanticSyntaxContext, SemanticSyntaxError};
use ruff_text_size::{TextRange, TextSize};

/// The first error compiling `body` finds, if any: where, and why.
pub(crate) fn syntax_error(body: &[Stmt], source: &str) -> Option<(TextSize, String)> {
    let future_annotations = body.iter().any(|s| {
        matches!(s, Stmt::ImportFrom(i) if i.module.as_ref().is_some_and(|m| m == "__future__") && i.names.iter().any(|a| &a.name == "annotations"))
    });
    let mut c =
        Compiler { source, future_annotations, frames: vec![(Frame::Module, 0)], checker: Default::default(), errors: Default::default() };
    c.visit_body(body);
    c.errors.into_inner().into_iter().map(|e| (e.range.start(), e.to_string())).min_by_key(|e| e.0)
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
    /// Each scope around, with how many loops in it are around.
    frames: Vec<(Frame, usize)>,
    checker: SemanticSyntaxChecker,
    errors: RefCell<Vec<SemanticSyntaxError>>,
}

impl Compiler<'_> {
    fn frame(&self) -> &Frame {
        &self.frames.last().expect("the module's").0
    }

    /// The nearest scope that is not a comprehension.
    fn around(&self) -> &Frame {
        self.frames.iter().rev().map(|f| &f.0).find(|f| !matches!(f, Frame::Comprehension(..))).expect("the module's")
    }

    fn within(&mut self, frame: Frame, visit: impl FnOnce(&mut Self)) {
        self.frames.push((frame, 0));
        visit(self);
        self.frames.pop();
    }

    fn comprehension(&mut self, generators: &[ast::Comprehension], elts: &[&Expr], generator: bool) {
        // the first iterable runs where the comprehension is written
        if let Some(g) = generators.first() {
            self.visit_expr(&g.iter);
        }
        let frame = Frame::Comprehension(generators.iter().any(|g| g.is_async), generator);
        self.within(frame, |c| {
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
                self.within(Frame::Function(d.is_async, names(&d.parameters)), |c| c.visit_body(&d.body));
            }
            Stmt::ClassDef(k) => {
                for dec in &k.decorator_list {
                    self.visit_decorator(dec);
                }
                if let Some(a) = &k.arguments {
                    self.visit_arguments(a);
                }
                self.within(Frame::Class, |c| c.visit_body(&k.body));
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
                self.within(Frame::Function(false, params), |c| c.visit_expr(&l.body));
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

    // Where a name is declared global, and whether a scope around binds a
    // name: not tracked, so what they find is never reported.
    fn global(&self, _: &str) -> Option<TextRange> {
        None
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

    fn report_semantic_error(&self, error: SemanticSyntaxError) {
        self.errors.borrow_mut().push(error);
    }

    fn in_loop_context(&self) -> bool {
        self.frames.last().is_some_and(|f| f.1 > 0)
    }

    fn is_bound_parameter(&self, name: &str) -> bool {
        matches!(self.frame(), Frame::Function(_, params) if params.iter().any(|p| p == name))
    }
}
