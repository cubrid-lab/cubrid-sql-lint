//! CSL2001 `select-star`: `*` or `t.*` in a select list.
//!
//! Policy:
//! - `*` and qualified wildcards (`t.*`, `dba.t.*`) are both reported; a
//!   qualified wildcard still changes shape when its table gains a column.
//! - `COUNT(*)` and other `f(*)` arguments are not projections and are exempt.
//! - The select list of an `EXISTS (...)` subquery is exempt; it never
//!   reaches the result.
//! - Wildcards in derived tables, scalar subqueries, `IN (SELECT * ...)` and
//!   `INSERT ... SELECT *` are reported.

use super::{Finding, RuleInfo};
use crate::ast::{SelectItem, Statement, for_each_query, query_selects};
use crate::diagnostic::Severity;

pub const INFO: RuleInfo = RuleInfo {
    id: "CSL2001",
    name: "select-star",
    default_severity: Severity::Warning,
    summary: "A wildcard select list depends on the current table definition",
};

pub(super) fn check(stmt: &Statement, source: &str, out: &mut Vec<Finding>) {
    for_each_query(stmt, &mut |query, ctx| {
        if ctx.in_exists {
            return;
        }
        for select in query_selects(query) {
            for item in &select.items {
                let SelectItem::Wildcard { qualifier, span } = item else {
                    continue;
                };
                let message = match qualifier {
                    None => "SELECT * returns every column of the tables in FROM".to_string(),
                    Some(q) => format!(
                        "{} returns every column of {}",
                        span.text(source),
                        q.span.text(source)
                    ),
                };
                out.push(Finding {
                    rule: &INFO,
                    span: *span,
                    message,
                    remedy: "List the columns the query needs, so a table change cannot silently \
                             change the result shape."
                        .to_string(),
                });
            }
        }
    });
}
