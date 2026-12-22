//! CSL1001 unqualified-dml: positive and negative examples from
//! docs/rules/CSL1001.md.

use cubrid_sql_lint::{Category, Severity, lint};

fn findings(src: &str) -> Vec<(String, String)> {
    lint(src)
        .diagnostics
        .into_iter()
        .filter(|d| d.code == "CSL1001")
        .map(|d| {
            assert_eq!(d.category, Category::Rule);
            assert_eq!(d.severity, Severity::Error);
            assert!(d.remedy.contains("WHERE"), "remedy: {}", d.remedy);
            (d.span.text(src).to_string(), d.message)
        })
        .collect()
}

fn flagged_once(src: &str, span: &str) {
    let f = findings(src);
    assert_eq!(f.len(), 1, "{src}: {f:?}");
    assert_eq!(f[0].0, span, "{src}");
}

fn clean(src: &str) {
    let f = findings(src);
    assert!(f.is_empty(), "{src}: {f:?}");
}

#[test]
fn bare_update_and_delete_are_flagged_once() {
    flagged_once("UPDATE t1 SET id = id + 1;", "UPDATE t1");
    flagged_once("DELETE FROM a_tbl;", "DELETE FROM a_tbl");
    flagged_once("DELETE a_tbl", "DELETE a_tbl");
    flagged_once("update dba.t1 set c = 1", "update dba.t1");
    let f = findings("DELETE FROM a_tbl");
    assert_eq!(
        f[0].1,
        "DELETE without a WHERE clause removes every row of a_tbl"
    );
}

#[test]
fn limit_and_order_by_do_not_exempt() {
    flagged_once("UPDATE t1 SET id = id + 1 ORDER BY id LIMIT 3", "UPDATE t1");
    let f = findings("DELETE FROM a_tbl LIMIT 1");
    assert!(f[0].1.contains("LIMIT only caps"), "{}", f[0].1);
}

#[test]
fn subquery_where_does_not_satisfy_the_outer_statement() {
    flagged_once(
        "UPDATE t SET a = (SELECT MAX(b) FROM u WHERE u.id = 1)",
        "UPDATE t",
    );
    flagged_once(
        "DELETE t FROM t, (SELECT id FROM u WHERE flag = 1) s",
        "DELETE t",
    );
    flagged_once(
        "UPDATE t SET a = 1 ORDER BY (SELECT b FROM u WHERE u.id = t.id)",
        "UPDATE t",
    );
}

#[test]
fn join_conditions_do_not_satisfy_the_outer_statement() {
    flagged_once(
        "UPDATE a_tbl a INNER JOIN b_tbl b ON a.id = b.id SET a.phone = b.phone",
        "UPDATE a_tbl a INNER JOIN b_tbl b ON a.id = b.id",
    );
    flagged_once(
        "DELETE a, b FROM a_tbl a INNER JOIN b_tbl b ON a.id = b.id",
        "DELETE a",
    );
    flagged_once("DELETE FROM a, b USING a_tbl a, b_tbl b", "DELETE FROM a");
}

#[test]
fn comments_containing_where_produce_no_exemption() {
    flagged_once("UPDATE t SET a = 1 -- WHERE id = 1", "UPDATE t");
    flagged_once("DELETE FROM t /* WHERE id = 1 */", "DELETE FROM t");
    flagged_once("DELETE FROM t // WHERE id = 1", "DELETE FROM t");
    flagged_once("UPDATE t SET a = 'WHERE id = 1'", "UPDATE t");
}

#[test]
fn qualified_statements_are_clean() {
    clean("UPDATE t1 SET name = 'x' WHERE name IS NULL LIMIT 3");
    clean("DELETE FROM a_tbl WHERE phone IS NULL LIMIT 1");
    clean("DELETE a, b FROM a_tbl a, b_tbl b WHERE a.id = b.id");
    clean("DELETE FROM t WHERE id IN (SELECT id FROM u)");
    clean("UPDATE t SET a = 1 WHERE 1 = 1");
    clean("SELECT * FROM t; INSERT INTO t VALUES (1) ON DUPLICATE KEY UPDATE a = 2");
}

#[test]
fn each_statement_is_checked_separately() {
    let src = "DELETE FROM t WHERE id = 1; DELETE FROM u; UPDATE v SET a = 1;";
    let f = findings(src);
    assert_eq!(
        f.iter().map(|x| x.0.as_str()).collect::<Vec<_>>(),
        ["DELETE FROM u", "UPDATE v"]
    );
}

#[test]
fn incomplete_statements_are_still_checked() {
    let out = lint("DELETE FROM a_tbl@srv1");
    assert!(out.has_incomplete_coverage());
    assert!(out.diagnostics.iter().any(|d| d.code == "CSL1001"));
}

#[test]
fn statements_with_syntax_errors_are_not_checked() {
    let out = lint("UPDATE t SET a = ");
    assert!(out.has_syntax_errors());
    assert!(out.diagnostics.iter().all(|d| d.code != "CSL1001"));
}
