//! Byte spans and diagnostics shared by the parser and the rules.

use std::fmt;

/// A half-open byte range `start..end` into the analyzed source text.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Span {
    pub start: usize,
    pub end: usize,
}

impl Span {
    pub const fn new(start: usize, end: usize) -> Self {
        Self { start, end }
    }

    /// An empty range at `at`.
    pub const fn empty(at: usize) -> Self {
        Self { start: at, end: at }
    }

    /// The smallest span that covers both `self` and `other`.
    pub fn to(self, other: Span) -> Span {
        Span::new(self.start.min(other.start), self.end.max(other.end))
    }

    pub fn len(&self) -> usize {
        self.end - self.start
    }

    pub fn is_empty(&self) -> bool {
        self.start == self.end
    }

    /// The text this span covers in `source`.
    pub fn text<'s>(&self, source: &'s str) -> &'s str {
        &source[self.start..self.end]
    }
}

impl fmt::Display for Span {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}..{}", self.start, self.end)
    }
}

/// How serious a diagnostic is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Severity {
    Warning,
    Error,
}

impl Severity {
    pub fn as_str(self) -> &'static str {
        match self {
            Severity::Warning => "warning",
            Severity::Error => "error",
        }
    }
}

impl fmt::Display for Severity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// What produced a diagnostic. The category decides how it affects the
/// automation exit status.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Category {
    /// The input is not valid SQL for the analyzed dialect.
    Syntax,
    /// The input may be valid, but it is outside the verified subset or an
    /// analysis limit, so it was not fully analyzed.
    Coverage,
    /// A lint rule found something in fully parsed SQL.
    Rule,
}

impl Category {
    pub fn as_str(self) -> &'static str {
        match self {
            Category::Syntax => "syntax",
            Category::Coverage => "coverage",
            Category::Rule => "rule",
        }
    }
}

/// Stable codes for diagnostics that the parser emits.
pub mod codes {
    /// The input is not valid SQL.
    pub const SYNTAX_ERROR: &str = "CSL0001";
    /// The input uses a construct outside the verified subset.
    pub const UNSUPPORTED: &str = "CSL0002";
    /// The input exceeds a size or nesting limit.
    pub const LIMIT_EXCEEDED: &str = "CSL0003";
}

/// One finding, with the byte range it refers to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic {
    /// Stable identifier, such as `CSL0001`.
    pub code: &'static str,
    pub category: Category,
    pub severity: Severity,
    pub message: String,
    /// What the user can do next.
    pub remedy: String,
    pub span: Span,
}

impl Diagnostic {
    pub(crate) fn syntax(span: Span, message: impl Into<String>) -> Self {
        Self {
            code: codes::SYNTAX_ERROR,
            category: Category::Syntax,
            severity: Severity::Error,
            message: message.into(),
            remedy: "Correct the SQL at this location; analysis of this statement stopped here."
                .to_string(),
            span,
        }
    }

    pub(crate) fn unsupported(span: Span, what: &str) -> Self {
        Self {
            code: codes::UNSUPPORTED,
            category: Category::Coverage,
            severity: Severity::Warning,
            message: format!("{what} is outside the analyzed SQL subset"),
            remedy: "Review this statement manually; the linter did not fully analyze it. \
                     docs/SQL_SUBSET.md lists what is analyzed."
                .to_string(),
            span,
        }
    }

    pub(crate) fn limit(span: Span, message: impl Into<String>) -> Self {
        Self {
            code: codes::LIMIT_EXCEEDED,
            category: Category::Coverage,
            severity: Severity::Warning,
            message: message.into(),
            remedy: "Split the input into smaller files or statements, or review it manually."
                .to_string(),
            span,
        }
    }
}
