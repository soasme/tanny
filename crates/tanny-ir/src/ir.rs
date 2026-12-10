//! The Temporal IR, as temporal-typing's docs/ir.md defines it: what a
//! front-end of any language hands a checker.

use serde::{Deserialize, Serialize};

/// The version of docs/ir.md this crate reads.
pub const VERSION: u32 = 0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    Python,
    Typescript,
    Rust,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Document {
    pub temporal_ir: u32,
    pub language: Language,
    pub files: Vec<String>,
    #[serde(default)]
    pub specs: Vec<Spec>,
    #[serde(default)]
    pub functions: Vec<Function>,
    #[serde(default)]
    pub models: Vec<Model>,
    #[serde(default)]
    pub diagnostics: Vec<Diagnostic>,
}

impl Document {
    pub fn spec(&self, qualname: &str) -> Option<&Spec> {
        self.specs.iter().find(|s| s.qualname == qualname)
    }

    pub fn function(&self, qualname: &str) -> Option<&Function> {
        self.functions.iter().find(|f| f.qualname == qualname)
    }

    /// `at` as `file:line`.
    pub fn place(&self, at: &At) -> String {
        format!("{}:{}", self.files.get(at.0).map_or("?", String::as_str), at.1)
    }
}

/// `[file, line, column]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, Serialize)]
pub struct At(pub usize, pub usize, pub usize);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Error,
    Warning,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Diagnostic {
    pub code: String,
    pub severity: Severity,
    pub at: At,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(untagged)]
pub enum Value {
    None(()),
    Bool(bool),
    Int(i64),
    Str(String),
    Tagged(Tagged),
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(rename_all = "lowercase", deny_unknown_fields)]
pub enum Tagged {
    Tuple(Vec<Value>),
    Seq(Vec<Value>),
    Set(Vec<Value>),
    Map(Vec<(Value, Value)>),
    Model(String, String),
    Variant(String, Vec<Value>),
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "t", rename_all = "lowercase", deny_unknown_fields)]
pub enum Type {
    Int { name: Option<String> },
    Bool { name: Option<String> },
    Str { name: Option<String> },
    None { name: Option<String> },
    Seq { of: Box<Type>, name: Option<String> },
    Tuple { of: Vec<Type>, name: Option<String> },
    Set { of: Box<Type>, name: Option<String> },
    Map { key: Box<Type>, value: Box<Type>, name: Option<String> },
    Union { of: Vec<Type>, name: Option<String> },
    Literal { of: Vec<Value>, name: Option<String> },
    Sort { name: String },
    Variants { name: String, cases: Vec<Case> },
    Var { name: String },
}

impl Type {
    /// The name the source gives the type, if it gives one.
    pub fn name(&self) -> Option<&str> {
        match self {
            Type::Int { name }
            | Type::Bool { name }
            | Type::Str { name }
            | Type::None { name }
            | Type::Seq { name, .. }
            | Type::Tuple { name, .. }
            | Type::Set { name, .. }
            | Type::Map { name, .. }
            | Type::Union { name, .. }
            | Type::Literal { name, .. } => name.as_deref(),
            Type::Sort { name } | Type::Variants { name, .. } | Type::Var { name } => Some(name),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Case {
    pub tag: String,
    pub of: Vec<Type>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pred {
    pub expr: Expr,
    pub at: At,
    pub description: Option<String>,
}

/// A predicate of one value, bound to the local `bind`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Where {
    pub bind: String,
    pub expr: Expr,
    pub at: At,
    pub description: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Field {
    pub name: String,
    #[serde(rename = "type")]
    pub ty: Type,
    #[serde(default)]
    pub ghost: bool,
    pub default: Option<Value>,
    #[serde(default)]
    pub wheres: Vec<Where>,
    pub at: At,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClauseKind {
    Assume,
    Invariant,
    ActionInvariant,
    Property,
    Fairness,
    Cover,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Clause {
    pub kind: ClauseKind,
    pub name: String,
    pub pred: Pred,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Param {
    pub name: String,
    #[serde(rename = "type")]
    pub ty: Type,
    #[serde(default)]
    pub wheres: Vec<Where>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Action {
    pub name: String,
    #[serde(default)]
    pub params: Vec<Param>,
    pub returns: Type,
    #[serde(default)]
    pub return_wheres: Vec<Where>,
    #[serde(default)]
    pub requires: Vec<Pred>,
    pub pred: Option<Pred>,
    #[serde(default)]
    pub ensures: Vec<Pred>,
    pub frame: Vec<String>,
    pub body: Option<Vec<Stmt>>,
    pub at: At,
}

/// A `Pure` operator.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Operator {
    pub name: String,
    #[serde(default)]
    pub params: Vec<Param>,
    pub returns: Type,
    pub body: Vec<Stmt>,
    pub at: At,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Refinement {
    pub name: String,
    pub target: String,
    pub mapping: Vec<(String, Expr)>,
    pub at: At,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Spec {
    pub name: String,
    pub qualname: String,
    pub at: At,
    #[serde(default)]
    pub constants: Vec<Field>,
    #[serde(default)]
    pub variables: Vec<Field>,
    #[serde(default)]
    pub init: Vec<Pred>,
    #[serde(default)]
    pub clauses: Vec<Clause>,
    #[serde(default)]
    pub operators: Vec<Operator>,
    #[serde(default)]
    pub actions: Vec<Action>,
    #[serde(default)]
    pub refinements: Vec<Refinement>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Function {
    pub name: String,
    pub qualname: String,
    #[serde(default)]
    pub params: Vec<Param>,
    pub returns: Type,
    #[serde(default)]
    pub return_wheres: Vec<Where>,
    #[serde(default)]
    pub requires: Vec<Pred>,
    #[serde(default)]
    pub ensures: Vec<Pred>,
    /// None of an opaque function, whose body the front-end has not read.
    pub body: Option<Vec<Stmt>>,
    #[serde(default)]
    pub opaque: bool,
    pub at: At,
}

/// A function whose calls in action bodies are taken by its contract, with
/// the values of its parameters and of its result, `return`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ContractCall {
    pub function: String,
    pub domains: Vec<(String, Vec<Value>)>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Model {
    pub name: String,
    pub at: At,
    pub spec: Option<String>,
    pub contract: Option<String>,
    #[serde(default)]
    pub constants: Vec<(String, Value)>,
    #[serde(default)]
    pub domains: Vec<(String, Vec<Value>)>,
    #[serde(default)]
    pub actions: Vec<String>,
    #[serde(default)]
    pub invariants: Vec<String>,
    #[serde(default)]
    pub properties: Vec<String>,
    #[serde(default)]
    pub symmetry: Vec<String>,
    pub state_constraint: Option<Pred>,
    pub action_constraint: Option<Pred>,
    pub check_deadlock: bool,
    #[serde(default)]
    pub by_contract: Vec<ContractCall>,
    #[serde(default)]
    pub diagnostics: Vec<usize>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Arm<B> {
    pub tag: String,
    #[serde(default)]
    pub binds: Vec<String>,
    pub body: B,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(tag = "k", rename_all = "snake_case", deny_unknown_fields)]
pub enum Expr {
    Lit {
        v: Value,
    },
    Var {
        name: String,
        #[serde(default)]
        primed: bool,
    },
    Const {
        name: String,
    },
    Param {
        name: String,
    },
    Local {
        name: String,
    },
    Result,
    Op {
        op: String,
        args: Vec<Expr>,
        range: Option<(serde_json::Number, serde_json::Number)>,
    },
    If {
        cond: Box<Expr>,
        then: Box<Expr>,
        #[serde(rename = "else")]
        otherwise: Box<Expr>,
    },
    Let {
        name: String,
        value: Box<Expr>,
        body: Box<Expr>,
    },
    Fn {
        params: Vec<String>,
        body: Box<Expr>,
    },
    Apply {
        operator: Option<String>,
        function: Option<String>,
        args: Vec<Expr>,
    },
    Tuple {
        items: Vec<Expr>,
    },
    Seq {
        items: Vec<Expr>,
    },
    Set {
        items: Vec<Expr>,
    },
    Map {
        entries: Vec<(Expr, Expr)>,
    },
    Variant {
        tag: String,
        of: Vec<Expr>,
    },
    Case {
        of: Box<Expr>,
        arms: Vec<Arm<Expr>>,
        #[serde(rename = "else")]
        otherwise: Option<Box<Expr>>,
    },
    Fail {
        message: String,
    },
    Prime {
        arg: Box<Expr>,
    },
    Unchanged {
        args: Vec<Expr>,
    },
    Enabled {
        action: String,
        args: Vec<Expr>,
    },
    Always {
        arg: Box<Expr>,
    },
    Eventually {
        arg: Box<Expr>,
    },
    LeadsTo {
        args: Vec<Expr>,
    },
    Fair {
        strong: bool,
        action: String,
        args: Vec<Expr>,
        on: Option<Box<Expr>>,
    },
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(tag = "k", rename_all = "snake_case", deny_unknown_fields)]
pub enum Stmt {
    Assign {
        var: Option<String>,
        local: Option<String>,
        value: Expr,
    },
    If {
        cond: Expr,
        then: Vec<Stmt>,
        #[serde(rename = "else", default)]
        otherwise: Vec<Stmt>,
    },
    Case {
        of: Expr,
        arms: Vec<Arm<Vec<Stmt>>>,
        #[serde(rename = "else")]
        otherwise: Option<Vec<Stmt>>,
    },
    While {
        cond: Expr,
        body: Vec<Stmt>,
        at: Option<At>,
    },
    For {
        var: String,
        over: Expr,
        body: Vec<Stmt>,
    },
    Break,
    Continue,
    Return {
        value: Option<Expr>,
    },
    Assert {
        cond: Expr,
        at: At,
    },
    Refuse {
        at: Option<At>,
    },
    Fail {
        message: String,
        at: Option<At>,
    },
}

/// Read a document, refusing a version this crate does not read.
pub fn parse(text: &str) -> Result<Document, String> {
    let doc: Document = serde_json::from_str(text).map_err(|e| format!("not a Temporal IR document: {e}"))?;
    if doc.temporal_ir != VERSION {
        return Err(format!("Temporal IR version {} is not read by this tanny, which reads version {VERSION}", doc.temporal_ir));
    }
    Ok(doc)
}
