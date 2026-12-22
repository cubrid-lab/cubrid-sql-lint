//! Lint rules. Each rule has a stable identifier that configuration and
//! output use; identifiers are never reused for a different check.

use crate::ast::Statement;
use crate::diagnostic::{Category, Diagnostic, Severity, Span};

mod select_star;
mod unqualified_dml;

/// Static description of a rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RuleInfo {
    /// Stable identifier, such as `CSL1001`.
    pub id: &'static str,
    /// Short kebab-case name for people.
    pub name: &'static str,
    pub default_severity: Severity,
    pub summary: &'static str,
}

/// Every rule, in identifier order.
pub const RULES: &[RuleInfo] = &[unqualified_dml::INFO, select_star::INFO];

/// Looks up a rule by its identifier, ignoring ASCII case.
pub fn rule(id: &str) -> Option<&'static RuleInfo> {
    RULES.iter().find(|r| r.id.eq_ignore_ascii_case(id))
}

/// A rule finding before settings decide its severity.
pub(crate) struct Finding {
    pub rule: &'static RuleInfo,
    pub span: Span,
    pub message: String,
    pub remedy: String,
}

impl Finding {
    pub(crate) fn into_diagnostic(self, severity: Severity) -> Diagnostic {
        Diagnostic {
            code: self.rule.id,
            category: Category::Rule,
            severity,
            message: self.message,
            remedy: self.remedy,
            span: self.span,
        }
    }
}

/// Runs every rule on one parsed statement.
pub(crate) fn check_statement(stmt: &Statement, source: &str, out: &mut Vec<Finding>) {
    unqualified_dml::check(stmt, source, out);
    select_star::check(stmt, source, out);
}
