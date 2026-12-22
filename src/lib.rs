//! Offline static analysis for CUBRID SQL.
//!
//! [`parse`] splits source text into statements and builds a minimal, spanned
//! syntax tree for the verified subset described in `docs/SQL_SUBSET.md`.
//! Input outside the subset produces a coverage diagnostic, so it can never
//! pass as fully analyzed. No database driver or network access is used.

pub mod ast;
pub mod diagnostic;
pub mod lexer;
pub mod parser;

pub use diagnostic::{Category, Diagnostic, Severity, Span};
pub use parser::{ParseOutput, ParsedStatement, StatementStatus, parse};
