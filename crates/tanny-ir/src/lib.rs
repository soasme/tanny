//! Check a model of the Temporal IR (temporal-typing's docs/ir.md): the
//! declarations of any language a front-end reads, given their meaning in
//! TLA⁺ as docs/checker.md §5 says.

pub mod ir;
mod lower;

pub use ir::{Document, Language, parse};
pub use lower::{Translation, UNSUPPORTED, translate};

/// The module every translation extends: the IR's operators.
pub const PRELUDE: &str = include_str!("Ir.tla");
