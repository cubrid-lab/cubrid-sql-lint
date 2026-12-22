//! Runs every case in `corpus/cases.toml` (the parser-selection corpus from
//! ADR 0001) and checks the class and exact diagnostic range.

use cubrid_sql_lint::{Category, StatementStatus, parse};
use serde::Deserialize;

#[derive(Deserialize)]
struct Corpus {
    case: Vec<Case>,
}

#[derive(Deserialize)]
struct Case {
    id: String,
    class: String,
    sql: String,
    statements: Option<usize>,
    span: Option<String>,
}

fn expected_range(case: &Case) -> (usize, usize) {
    let text = case
        .span
        .as_deref()
        .unwrap_or_else(|| panic!("{}: span missing", case.id));
    if text == "<eof>" {
        return (case.sql.len(), case.sql.len());
    }
    let start = case
        .sql
        .find(text)
        .unwrap_or_else(|| panic!("{}: span text not in sql", case.id));
    (start, start + text.len())
}

#[test]
fn corpus_cases_match_their_class() {
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/corpus/cases.toml"))
        .expect("read corpus");
    let corpus: Corpus = toml::from_str(&text).expect("parse corpus");
    let mut failures = Vec::new();
    for case in &corpus.case {
        let out = parse(&case.sql);
        let ranges = |cat: Category| -> Vec<(usize, usize)> {
            out.diagnostics
                .iter()
                .filter(|d| d.category == cat)
                .map(|d| (d.span.start, d.span.end))
                .collect()
        };
        let result = match case.class.as_str() {
            "valid" => {
                let want = case.statements.unwrap_or(1);
                if !out.is_fully_analyzed() {
                    Err(format!("not fully analyzed: {:?}", out.diagnostics))
                } else if out.statements.len() != want {
                    Err(format!(
                        "{} statements, expected {want}",
                        out.statements.len()
                    ))
                } else {
                    Ok(())
                }
            }
            "invalid" => {
                let want = expected_range(case);
                let got = ranges(Category::Syntax);
                if got.first() == Some(&want)
                    && out
                        .statements
                        .iter()
                        .any(|s| s.status == StatementStatus::SyntaxError)
                {
                    Ok(())
                } else {
                    Err(format!(
                        "syntax ranges {got:?}, expected {want:?}; {:?}",
                        out.diagnostics
                    ))
                }
            }
            "unsupported" => {
                let want = expected_range(case);
                let got = ranges(Category::Coverage);
                if out.has_syntax_errors() {
                    Err(format!("unexpected syntax error: {:?}", out.diagnostics))
                } else if got.first() == Some(&want) && !out.is_fully_analyzed() {
                    Ok(())
                } else {
                    Err(format!("coverage ranges {got:?}, expected {want:?}"))
                }
            }
            other => Err(format!("unknown class {other}")),
        };
        if let Err(e) = result {
            failures.push(format!("{} ({}): {e}", case.id, case.class));
        }
    }
    assert!(
        failures.is_empty(),
        "corpus failures:\n{}",
        failures.join("\n")
    );
    assert!(corpus.case.len() >= 38);
}
