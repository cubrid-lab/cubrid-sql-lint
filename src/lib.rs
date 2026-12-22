//! Offline static analysis for CUBRID SQL.
//!
//! [`parse`] splits source text into statements and builds a minimal, spanned
//! syntax tree for the verified subset described in `docs/SQL_SUBSET.md`.
//! Input outside the subset produces a coverage diagnostic, so it can never
//! pass as fully analyzed. [`lint`] runs the rules listed in [`RULES`] over
//! the parsed statements. No database driver or network access is used.

pub mod ast;
pub mod diagnostic;
pub mod discover;
pub mod lexer;
pub mod lint;
pub mod parser;
pub mod position;
pub mod report;
pub mod rules;
pub mod settings;

pub use diagnostic::{Category, Diagnostic, Severity, Span};
pub use lint::{LintOutput, lint, lint_with};
pub use parser::{ParseOutput, ParsedStatement, StatementStatus, parse};
pub use position::{LineIndex, Position};
pub use report::{Report, exit};
pub use rules::{RULES, RuleInfo};
pub use settings::{ConfigError, RuleLevel, Settings};
