//! Results for a set of files, the exit status, and text and JSON output.

use std::fmt::Write as _;

use serde::Serialize;

use crate::diagnostic::{Category, Diagnostic, Severity};
use crate::discover::Failure;
use crate::lint::LintOutput;
use crate::position::{LineIndex, Position};
use crate::rules;
use crate::settings::Settings;

/// Version of the JSON output schema. Incremented on incompatible changes.
pub const JSON_FORMAT_VERSION: u32 = 1;

/// Exit statuses. When several apply, the first in this order wins:
/// [`FAILURE`](exit::FAILURE), [`INCOMPLETE`](exit::INCOMPLETE),
/// [`FINDINGS`](exit::FINDINGS), [`SUCCESS`](exit::SUCCESS).
pub mod exit {
    /// Every input was fully analyzed and nothing reached the threshold.
    pub const SUCCESS: u8 = 0;
    /// A syntax error, or a rule finding at or above `fail-on`.
    pub const FINDINGS: u8 = 1;
    /// A usage, configuration or input/output failure.
    pub const FAILURE: u8 = 2;
    /// Some input was outside the analyzed SQL subset or over a limit.
    pub const INCOMPLETE: u8 = 3;
}

/// The result for one file.
#[derive(Clone, Debug)]
pub struct FileResult {
    /// The path shown in output.
    pub path: String,
    pub source: String,
    pub output: LintOutput,
}

/// Results for one run.
#[derive(Clone, Debug, Default)]
pub struct Report {
    pub files: Vec<FileResult>,
    /// Inputs that could not be read; each makes the run fail.
    pub failures: Vec<Failure>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Summary {
    pub files: usize,
    pub errors: usize,
    pub warnings: usize,
    pub incomplete_files: usize,
    pub failed_inputs: usize,
}

fn counts_as_finding(d: &Diagnostic, settings: &Settings) -> bool {
    match d.category {
        Category::Syntax => true,
        Category::Coverage => false,
        Category::Rule => d.severity >= settings.fail_on,
    }
}

impl Report {
    pub fn summary(&self) -> Summary {
        let mut s = Summary {
            files: self.files.len(),
            failed_inputs: self.failures.len(),
            ..Summary::default()
        };
        for f in &self.files {
            if f.output.has_incomplete_coverage() {
                s.incomplete_files += 1;
            }
            for d in &f.output.diagnostics {
                match d.severity {
                    Severity::Error => s.errors += 1,
                    Severity::Warning => s.warnings += 1,
                }
            }
        }
        s
    }

    /// The exit status for this report under `settings`.
    pub fn exit_code(&self, settings: &Settings) -> u8 {
        if !self.failures.is_empty() {
            exit::FAILURE
        } else if self
            .files
            .iter()
            .any(|f| f.output.has_incomplete_coverage())
        {
            exit::INCOMPLETE
        } else if self
            .files
            .iter()
            .flat_map(|f| &f.output.diagnostics)
            .any(|d| counts_as_finding(d, settings))
        {
            exit::FINDINGS
        } else {
            exit::SUCCESS
        }
    }

    fn has_syntax_error(&self) -> bool {
        self.files
            .iter()
            .flat_map(|f| &f.output.diagnostics)
            .any(|d| d.category == Category::Syntax)
    }

    /// One plain-text sentence on what to do next.
    pub fn next_action(&self, settings: &Settings) -> &'static str {
        match self.exit_code(settings) {
            exit::FAILURE => {
                "Fix the unreadable inputs reported on standard error, then run the check again."
            }
            exit::INCOMPLETE => {
                "Some statements are outside the analyzed SQL subset; review them by hand \
                 (see docs/SQL_SUBSET.md). Other findings are listed above."
            }
            exit::FINDINGS if self.has_syntax_error() => {
                "Correct the SQL syntax errors above; rule levels and fail-on cannot turn them off."
            }
            exit::FINDINGS => {
                "Fix the findings above, or change rule levels and fail-on in cubrid-sql-lint.toml."
            }
            _ => "No action needed.",
        }
    }

    /// Human-readable diagnostics and a summary line.
    pub fn to_text(&self, settings: &Settings) -> String {
        let mut out = String::new();
        for f in &self.files {
            let index = LineIndex::new(&f.source);
            for d in &f.output.diagnostics {
                let p = index.position(d.span.start);
                let _ = writeln!(
                    out,
                    "{}:{}:{}: {}[{}] {}\n  help: {}",
                    f.path, p.line, p.column, d.severity, d.code, d.message, d.remedy
                );
            }
        }
        let s = self.summary();
        let plural = |n: usize, word: &str| format!("{n} {word}{}", if n == 1 { "" } else { "s" });
        let _ = write!(
            out,
            "{} checked: {}, {}",
            plural(s.files, "file"),
            plural(s.errors, "error"),
            plural(s.warnings, "warning")
        );
        if s.incomplete_files > 0 {
            let _ = write!(
                out,
                ", {} not fully analyzed",
                plural(s.incomplete_files, "file")
            );
        }
        if s.failed_inputs > 0 {
            let _ = write!(out, ", {} unreadable", plural(s.failed_inputs, "input"));
        }
        let _ = writeln!(out, ".\n{}", self.next_action(settings));
        out
    }

    /// The JSON document described in docs/OUTPUT.md.
    pub fn to_json(&self, settings: &Settings) -> String {
        let files = self
            .files
            .iter()
            .map(|f| {
                let index = LineIndex::new(&f.source);
                JsonFile {
                    path: &f.path,
                    coverage: if f.output.has_incomplete_coverage() {
                        "incomplete"
                    } else {
                        "complete"
                    },
                    diagnostics: f
                        .output
                        .diagnostics
                        .iter()
                        .map(|d| JsonDiagnostic {
                            code: d.code,
                            rule: rules::rule(d.code).map(|r| r.name),
                            category: d.category.as_str(),
                            severity: d.severity.as_str(),
                            message: &d.message,
                            remedy: &d.remedy,
                            span: JsonSpan {
                                start: index.position(d.span.start).into(),
                                end: index.position(d.span.end).into(),
                                byte_start: d.span.start,
                                byte_end: d.span.end,
                            },
                        })
                        .collect(),
                }
            })
            .collect();
        let s = self.summary();
        let doc = JsonReport {
            format_version: JSON_FORMAT_VERSION,
            tool: JsonTool {
                name: env!("CARGO_PKG_NAME"),
                version: env!("CARGO_PKG_VERSION"),
            },
            exit_code: self.exit_code(settings),
            summary: JsonSummary {
                files: s.files,
                errors: s.errors,
                warnings: s.warnings,
                incomplete_files: s.incomplete_files,
                failed_inputs: s.failed_inputs,
            },
            files,
            failures: self
                .failures
                .iter()
                .map(|f| JsonFailure {
                    path: &f.path,
                    message: &f.message,
                })
                .collect(),
        };
        let mut text = serde_json::to_string_pretty(&doc).expect("report serializes");
        text.push('\n');
        text
    }
}

#[derive(Serialize)]
struct JsonReport<'a> {
    format_version: u32,
    tool: JsonTool,
    exit_code: u8,
    summary: JsonSummary,
    files: Vec<JsonFile<'a>>,
    failures: Vec<JsonFailure<'a>>,
}

#[derive(Serialize)]
struct JsonTool {
    name: &'static str,
    version: &'static str,
}

#[derive(Serialize)]
struct JsonSummary {
    files: usize,
    errors: usize,
    warnings: usize,
    incomplete_files: usize,
    failed_inputs: usize,
}

#[derive(Serialize)]
struct JsonFile<'a> {
    path: &'a str,
    coverage: &'static str,
    diagnostics: Vec<JsonDiagnostic<'a>>,
}

#[derive(Serialize)]
struct JsonDiagnostic<'a> {
    code: &'static str,
    rule: Option<&'static str>,
    category: &'static str,
    severity: &'static str,
    message: &'a str,
    remedy: &'a str,
    span: JsonSpan,
}

#[derive(Serialize)]
struct JsonSpan {
    start: JsonPosition,
    end: JsonPosition,
    byte_start: usize,
    byte_end: usize,
}

#[derive(Serialize)]
struct JsonPosition {
    line: usize,
    column: usize,
}

impl From<Position> for JsonPosition {
    fn from(p: Position) -> Self {
        Self {
            line: p.line,
            column: p.column,
        }
    }
}

#[derive(Serialize)]
struct JsonFailure<'a> {
    path: &'a str,
    message: &'a str,
}
