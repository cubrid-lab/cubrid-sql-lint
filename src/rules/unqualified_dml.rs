//! CSL1001 `unqualified-dml`: UPDATE or DELETE without an outer WHERE clause.
//!
//! The rule looks at statement structure, not text. A WHERE clause inside a
//! subquery, a join's ON condition, ORDER BY or LIMIT does not count: none of
//! them restricts which rows the outer statement may change. Comments are not
//! part of the syntax tree, so a comment containing WHERE never counts. Any
//! outer WHERE clause satisfies the rule; it does not judge selectivity.

use super::{Finding, RuleInfo};
use crate::ast::{Statement, StatementKind, TableRef};
use crate::diagnostic::{Severity, Span};

pub const INFO: RuleInfo = RuleInfo {
    id: "CSL1001",
    name: "unqualified-dml",
    default_severity: Severity::Error,
    summary: "UPDATE or DELETE without a WHERE clause affects every row",
};

fn target_name(t: &TableRef, source: &str) -> Option<String> {
    match t {
        TableRef::Named { name, .. } if !name.parts.is_empty() => {
            Some(name.span.text(source).to_string())
        }
        TableRef::Join { left, .. } => target_name(left, source),
        _ => None,
    }
}

fn describe(tables: &[TableRef], source: &str) -> String {
    let names: Vec<String> = tables
        .iter()
        .filter_map(|t| target_name(t, source))
        .collect();
    match names.as_slice() {
        [] => "the target table".to_string(),
        [one] => one.clone(),
        many => many.join(", "),
    }
}

pub(super) fn check(stmt: &Statement, source: &str, out: &mut Vec<Finding>) {
    let (verb, keyword, targets, has_where, has_limit, effect) = match &stmt.kind {
        StatementKind::Update(u) => (
            "UPDATE",
            u.keyword,
            &u.tables,
            u.selection.is_some(),
            u.limit.is_some(),
            "changes",
        ),
        StatementKind::Delete(d) => (
            "DELETE",
            d.keyword,
            &d.targets,
            d.selection.is_some(),
            d.limit.is_some(),
            "removes",
        ),
        _ => return,
    };
    if has_where {
        return;
    }
    let end = targets.first().map_or(keyword.end, |t| t.span().end);
    let what = describe(targets, source);
    let mut message = format!("{verb} without a WHERE clause {effect} every row of {what}");
    if has_limit {
        message.push_str("; LIMIT only caps how many arbitrary rows are affected");
    }
    let remedy = if verb == "DELETE" {
        "Add a WHERE clause that selects the rows to remove. If removing every row is intended, \
         state it with a condition such as WHERE 1 = 1, or use TRUNCATE in a reviewed migration."
    } else {
        "Add a WHERE clause that selects the rows to change. If changing every row is intended, \
         state it with a condition such as WHERE 1 = 1."
    };
    out.push(Finding {
        rule: &INFO,
        span: Span::new(keyword.start, end),
        message,
        remedy: remedy.to_string(),
    });
}
