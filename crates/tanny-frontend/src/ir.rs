//! What the front-end reads: specifications, contracts and models, with the
//! Python they are written in kept as ruff's syntax tree.

use std::path::PathBuf;

pub use ruff_python_ast::{Expr, Stmt};

/// A place in a file, from 1.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Loc {
    pub path: PathBuf,
    pub line: usize,
    pub column: usize,
}

impl std::fmt::Display for Loc {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}:{}:{}", self.path.display(), self.line, self.column)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Diagnostic {
    pub code: &'static str,
    pub severity: Severity,
    pub loc: Loc,
    pub message: String,
    /// The unit it refuses (a specification's or contract's qualified
    /// name, or a model's), or `None` for one outside any unit, which
    /// refuses every model of its file.
    pub unit: Option<String>,
}

/// A field of a plain `@dataclass` or `NamedTuple` record value type.
#[derive(Debug, Clone)]
pub struct RecordField {
    pub name: String,
    pub ty: Type,
    pub default: Option<Expr>,
    pub value: Option<Value>,
}

/// A plain data-only `@dataclass` or `NamedTuple` definition.
#[derive(Debug, Clone)]
pub struct RecordDef {
    pub name: String,
    pub frozen: bool,
    pub is_tuple: bool,
    pub fields: Vec<RecordField>,
}

/// A type as an annotation writes it.
#[derive(Debug, Clone, PartialEq)]
pub enum Type {
    Int,
    Bool,
    Str,
    None,
    /// `tuple[T, ...]` or `list[T]`.
    Seq {
        elem: Box<Type>,
        list: bool,
    },
    /// `frozenset[T]` or `set[T]`: a set is not hashable.
    Set {
        elem: Box<Type>,
        frozen: bool,
    },
    /// A dict's `values()`: its values may repeat, in an order tanny does
    /// not keep. No annotation names it.
    Values(Box<Type>),
    Dict(Box<Type>, Box<Type>),
    Union(Vec<Type>),
    Literal(Vec<Value>),
    /// A `ModelValue` subclass, by name.
    Model(String),
    /// A plain `Enum` subclass, by name.
    Enum(String),
    /// A plain data-only `@dataclass` or `NamedTuple` subclass, by name.
    Record(String),
    /// A `TypeVar`, by name.
    Var(String),
    /// A name for another type, with the `Where` predicates of
    /// `Annotated[T, Where(p)]`.
    Alias {
        name: String,
        base: Box<Type>,
        wheres: Vec<Lambda>,
    },
}

impl Type {
    /// The type under its aliases.
    pub fn bare(&self) -> &Type {
        match self {
            Type::Alias { base, .. } => base.bare(),
            t => t,
        }
    }

    /// Whether a value a model gives is of this type, element by element;
    /// a `Where` is the checker's to check, and a type variable holds any.
    pub fn holds(&self, v: &Value) -> bool {
        match (self.bare(), v) {
            (Type::Int, Value::Int(_)) | (Type::Bool, Value::Bool(_)) | (Type::Str, Value::Str(_)) | (Type::None, Value::None) => true,
            (Type::Model(t), Value::Model { sort, .. }) => t == sort,
            (Type::Enum(t), Value::Enum { sort, .. }) => t == sort,
            (Type::Record(t), Value::Record { name, .. }) => t == name,
            (Type::Literal(vs), v) => vs.contains(v),
            (Type::Seq { elem, .. }, Value::Tuple(xs) | Value::List(xs)) | (Type::Set { elem, .. }, Value::Set(xs)) => {
                xs.iter().all(|x| elem.holds(x))
            }
            (Type::Dict(k, t), Value::Dict(kvs)) => kvs.iter().all(|(x, y)| k.holds(x) && t.holds(y)),
            (Type::Union(ts), v) => ts.iter().any(|t| t.holds(v)),
            (Type::Var(_) | Type::Values(_), _) => true,
            _ => false,
        }
    }

    /// The `Where` predicates of this type and the aliases under it.
    pub fn wheres(&self) -> Vec<&Lambda> {
        match self {
            Type::Alias { base, wheres, .. } => wheres.iter().chain(base.wheres()).collect(),
            _ => Vec::new(),
        }
    }
}

/// A value a model gives: a constant, or an element of a domain.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Value {
    Bool(bool),
    Int(i64),
    Str(String),
    None,
    /// A model value: its `ModelValue` subclass and name.
    Model {
        sort: String,
        name: String,
    },
    /// An enum member: its `Enum` subclass and member name.
    Enum {
        sort: String,
        name: String,
    },
    /// A plain `@dataclass` or `NamedTuple` value: its class name and field values in order.
    Record {
        name: String,
        is_tuple: bool,
        fields: Vec<(String, Value)>,
    },
    Tuple(Vec<Value>),
    List(Vec<Value>),
    Set(Vec<Value>),
    Dict(Vec<(Value, Value)>),
}

impl std::fmt::Display for Value {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        fn items(f: &mut std::fmt::Formatter<'_>, xs: &[Value]) -> std::fmt::Result {
            for (i, x) in xs.iter().enumerate() {
                if i > 0 {
                    f.write_str(", ")?;
                }
                write!(f, "{x}")?;
            }
            Ok(())
        }
        match self {
            Value::Bool(b) => f.write_str(if *b { "True" } else { "False" }),
            Value::Int(i) => write!(f, "{i}"),
            Value::Str(s) => write!(f, "'{s}'"),
            Value::None => f.write_str("None"),
            Value::Model { sort, name } => write!(f, "{sort}('{name}')"),
            Value::Enum { sort, name } => write!(f, "{sort}.{name}"),
            Value::Record { name, fields, .. } => {
                write!(f, "{name}(")?;
                for (i, (k, v)) in fields.iter().enumerate() {
                    if i > 0 {
                        f.write_str(", ")?;
                    }
                    write!(f, "{k}={v}")?;
                }
                f.write_str(")")
            }
            Value::Tuple(xs) if xs.len() == 1 => write!(f, "({},)", xs[0]),
            Value::Tuple(xs) => {
                f.write_str("(")?;
                items(f, xs)?;
                f.write_str(")")
            }
            Value::List(xs) => {
                f.write_str("[")?;
                items(f, xs)?;
                f.write_str("]")
            }
            Value::Set(xs) if xs.is_empty() => f.write_str("frozenset()"),
            Value::Set(xs) => {
                f.write_str("frozenset({")?;
                items(f, xs)?;
                f.write_str("})")
            }
            Value::Dict(kvs) => {
                f.write_str("{")?;
                for (i, (k, v)) in kvs.iter().enumerate() {
                    if i > 0 {
                        f.write_str(", ")?;
                    }
                    write!(f, "{k}: {v}")?;
                }
                f.write_str("}")
            }
        }
    }
}

/// A predicate: a lambda, or a module-level function used as one.
#[derive(Debug, Clone, PartialEq)]
pub struct Lambda {
    pub params: Vec<String>,
    /// The lambda's body, or a module-level function's one `return`; what
    /// makes a function no predicate, said where a model uses it.
    pub body: Result<Expr, String>,
    pub loc: Loc,
    /// The description a clause gives, as `Where(p, "positive")`.
    pub description: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Constant,
    State,
    Ghost,
}

#[derive(Debug, Clone)]
pub struct Field {
    pub name: String,
    pub role: Role,
    pub ty: Type,
    pub default: Option<Expr>,
    /// The default's value, where the reader computes it as a model's.
    pub value: Option<Value>,
    pub loc: Loc,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClauseKind {
    Assume,
    Init,
    Invariant,
    ActionInvariant,
    Property,
    Fairness,
    /// A state some reachable state must satisfy.
    Cover,
}

#[derive(Debug, Clone)]
pub struct Clause {
    pub name: String,
    pub kind: ClauseKind,
    pub pred: Lambda,
}

#[derive(Debug, Clone)]
pub struct Param {
    pub name: String,
    pub ty: Type,
    /// The annotation as written, by which a model's domains are keyed.
    pub written: String,
}

#[derive(Debug, Clone)]
pub struct Action {
    pub name: String,
    pub params: Vec<Param>,
    pub requires: Vec<Lambda>,
    pub pred: Option<Lambda>,
    pub ensures: Vec<Lambda>,
    pub modifies: Option<Vec<String>>,
    pub body: Option<Vec<Stmt>>,
    pub returns: Type,
    /// The variables it may change (checker.md §3).
    pub frame: Vec<String>,
    /// The variables its body writes.
    pub writes: Vec<String>,
    pub loc: Loc,
}

/// A `Pure` method or property.
#[derive(Debug, Clone)]
pub struct Operator {
    pub name: String,
    pub params: Vec<Param>,
    pub body: Vec<Stmt>,
    pub returns: Type,
    /// Its return type was omitted and must be inferred at each call site.
    pub inferred_return: bool,
    pub property: bool,
    /// It has a keyword-only parameter, which tanny would bind by position: a
    /// call of it is refused.
    pub keyword_only: bool,
    pub loc: Loc,
}

#[derive(Debug, Clone)]
pub struct Refinement {
    /// The qualified name of the specification refined.
    pub target: String,
    /// What each abstract variable or constant is, over this specification.
    pub mapping: Vec<(String, Expr)>,
    pub loc: Loc,
}

#[derive(Debug, Clone)]
pub struct Spec {
    pub name: String,
    /// `module.Name`, unique in a program.
    pub qualname: String,
    pub constants: Vec<Field>,
    pub variables: Vec<Field>,
    /// Fields whose type does not read, with their roles: refused, yet declared.
    pub unread: Vec<(String, Role)>,
    /// The methods with a body, along the MRO: an Action() stub over one runs it.
    pub bodied: Vec<String>,
    pub clauses: Vec<Clause>,
    pub actions: Vec<Action>,
    pub operators: Vec<Operator>,
    pub refinements: Vec<Refinement>,
    /// The classes it has declarations of, by qualified name: its bases', too.
    pub bases: Vec<String>,
    pub loc: Loc,
}

impl Spec {
    pub fn field(&self, name: &str) -> Option<&Field> {
        self.constants.iter().chain(&self.variables).find(|f| f.name == name)
    }

    /// Whether the specification declares `name` a constant, or a variable,
    /// read or refused.
    pub fn declares(&self, name: &str, constant: bool) -> bool {
        let read = if constant { &self.constants } else { &self.variables };
        read.iter().any(|f| f.name == name) || self.unread.iter().any(|(n, r)| n == name && (*r == Role::Constant) == constant)
    }
}

/// A module-level function with `Requires`, `Ensures` or `Opaque`, or one
/// a specification calls.
#[derive(Debug, Clone)]
pub struct Function {
    pub name: String,
    pub qualname: String,
    pub params: Vec<Param>,
    pub requires: Vec<Lambda>,
    pub ensures: Vec<Lambda>,
    pub body: Vec<Stmt>,
    pub returns: Type,
    /// Its return type was omitted and must be inferred at each call site.
    pub inferred_return: bool,
    pub loc: Loc,
    /// A parameter of a type tanny cannot read, as `float`: where it is, and
    /// why. A call to the function is refused saying so (#4).
    pub refused: Option<(Loc, String)>,
    /// `Opaque()`: its body is not read, and its contract is trusted.
    pub opaque: bool,
    /// `Opaque(f)`: the qualified name of `f`, a function of a module tanny
    /// does not read, whose calls the contract stands for.
    pub stands_for: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unit {
    Spec(String),
    Contract(String),
}

#[derive(Debug, Clone)]
pub struct Model {
    pub name: String,
    pub loc: Loc,
    /// What it checks, by qualified name; `None` when it cannot be read.
    pub unit: Option<Unit>,
    pub actions: Vec<String>,
    pub invariants: Vec<String>,
    pub properties: Vec<String>,
    pub constants: Vec<(String, Value)>,
    /// The constants a `Symmetry` binds, when the model may use it.
    pub symmetry: Vec<String>,
    /// Each quantified parameter's values, by `Spec.action.param` (or
    /// `function.param` for a contract, and for a call by contract;
    /// `function.return` for its result).
    pub domains: Vec<(String, Vec<Value>)>,
    /// The domains that the reader took from the guard that opens an action, by
    /// the same keys, and the guard's place, not from a hint.
    pub guarded: Vec<(String, Loc)>,
    /// The domains as the model gives them, by type: what an inductive
    /// check ranges each variable over.
    pub types: Vec<(String, Vec<Value>)>,
    pub state_constraint: Option<Lambda>,
    pub action_constraint: Option<Lambda>,
    pub check_deadlock: bool,
    /// The contracts whose calls in action bodies are taken by their
    /// contract, by qualified name, in the order named.
    pub by_contract: Vec<String>,
}
