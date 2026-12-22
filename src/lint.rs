//! Runs the parser and the rules over one source text.

use crate::diagnostic::Diagnostic;
use crate::parser::{ParseOutput, parse};
use crate::rules;
use crate::settings::Settings;

/// Parser output plus every diagnostic, in source order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LintOutput {
    pub parse: ParseOutput,
    /// Syntax, coverage and rule diagnostics sorted by position.
    pub diagnostics: Vec<Diagnostic>,
}

impl LintOutput {
    pub fn has_incomplete_coverage(&self) -> bool {
        self.parse.has_incomplete_coverage()
    }

    pub fn has_syntax_errors(&self) -> bool {
        self.parse.has_syntax_errors()
    }
}

/// Lints `source` with every rule at its default severity.
pub fn lint(source: &str) -> LintOutput {
    lint_with(source, &Settings::default())
}

/// Lints `source` with `settings`; rules set to off produce nothing.
pub fn lint_with(source: &str, settings: &Settings) -> LintOutput {
    let parse = parse(source);
    let mut findings = Vec::new();
    for stmt in parse.statements.iter().filter_map(|s| s.ast.as_ref()) {
        rules::check_statement(stmt, source, &mut findings);
    }
    let mut diagnostics = parse.diagnostics.clone();
    diagnostics.extend(findings.into_iter().filter_map(|f| {
        settings
            .severity(f.rule.id)
            .map(|sev| f.into_diagnostic(sev))
    }));
    diagnostics.sort_by(|a, b| a.span.cmp(&b.span).then(a.code.cmp(b.code)));
    LintOutput { parse, diagnostics }
}
