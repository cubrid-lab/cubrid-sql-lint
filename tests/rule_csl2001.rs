//! CSL2001 select-star and per-rule settings.

use cubrid_sql_lint::{Settings, Severity, lint, lint_with};

fn wildcard_spans(src: &str) -> Vec<String> {
    lint(src)
        .diagnostics
        .into_iter()
        .filter(|d| d.code == "CSL2001")
        .map(|d| {
            assert_eq!(d.severity, Severity::Warning);
            assert!(d.remedy.contains("List the columns"));
            d.span.text(src).to_string()
        })
        .collect()
}

#[test]
fn star_and_qualified_wildcards_are_reported() {
    assert_eq!(wildcard_spans("SELECT * FROM t"), ["*"]);
    assert_eq!(wildcard_spans("SELECT a.*, b.id FROM a, b"), ["a.*"]);
    assert_eq!(
        wildcard_spans("SELECT *, dba.t.* FROM dba.t"),
        ["*", "dba.t.*"]
    );
}

#[test]
fn count_star_is_exempt() {
    assert!(wildcard_spans("SELECT COUNT(*) FROM t").is_empty());
    assert!(wildcard_spans("SELECT a, COUNT(*) FROM t GROUP BY a HAVING COUNT(*) > 1").is_empty());
}

#[test]
fn exists_subqueries_are_exempt() {
    assert!(
        wildcard_spans("SELECT a FROM t WHERE EXISTS (SELECT * FROM u WHERE u.id = t.id)")
            .is_empty()
    );
    assert!(wildcard_spans("DELETE FROM t WHERE NOT EXISTS (SELECT * FROM u)").is_empty());
    assert!(wildcard_spans("SELECT a FROM t WHERE EXISTS ((SELECT * FROM u))").is_empty());
    assert!(
        wildcard_spans("SELECT a FROM t WHERE EXISTS ((SELECT * FROM u) UNION (SELECT * FROM v))")
            .is_empty()
    );
    assert_eq!(
        wildcard_spans("SELECT a FROM t WHERE EXISTS (SELECT 1 FROM (SELECT * FROM u) x)"),
        ["*"]
    );
}

#[test]
fn nested_queries_are_checked() {
    assert_eq!(wildcard_spans("SELECT x.a FROM (SELECT * FROM t) x"), ["*"]);
    assert_eq!(
        wildcard_spans("SELECT a FROM t WHERE a IN (SELECT * FROM u)"),
        ["*"]
    );
    assert_eq!(wildcard_spans("INSERT INTO t SELECT * FROM u"), ["*"]);
    assert_eq!(
        wildcard_spans("SELECT * FROM t UNION SELECT * FROM u"),
        ["*", "*"]
    );
    assert_eq!(
        wildcard_spans("(SELECT * FROM t) UNION (SELECT * FROM u)"),
        ["*", "*"]
    );
    assert_eq!(
        wildcard_spans("UPDATE t SET a = 1 WHERE id IN (SELECT * FROM u)"),
        ["*"]
    );
}

#[test]
fn settings_enable_disable_and_change_severity() {
    let src = "SELECT * FROM t; DELETE FROM t;";
    let codes = |s: &Settings| -> Vec<(&'static str, Severity)> {
        lint_with(src, s)
            .diagnostics
            .iter()
            .map(|d| (d.code, d.severity))
            .collect()
    };
    let mut s = Settings::default();
    assert_eq!(
        codes(&s),
        [("CSL2001", Severity::Warning), ("CSL1001", Severity::Error)]
    );
    s.apply_toml(
        "[rules]\nCSL2001 = \"error\"\nCSL1001 = \"warning\"\n",
        None,
    )
    .unwrap();
    assert_eq!(
        codes(&s),
        [("CSL2001", Severity::Error), ("CSL1001", Severity::Warning)]
    );
    s.apply_override("CSL2001=off").unwrap();
    assert_eq!(codes(&s), [("CSL1001", Severity::Warning)]);
}

#[test]
fn parser_diagnostics_are_not_configurable() {
    let mut s = Settings::default();
    s.apply_override("CSL1001=off").unwrap();
    s.apply_override("CSL2001=off").unwrap();
    let out = lint_with("MERGE INTO t USING s ON (1 = 1); SELECT FROM", &s);
    let codes: Vec<_> = out.diagnostics.iter().map(|d| d.code).collect();
    assert_eq!(codes, ["CSL0002", "CSL0001"]);
    assert!(s.apply_override("CSL0001=off").is_err());
}
