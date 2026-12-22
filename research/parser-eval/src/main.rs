//! Runs `corpus/cases.toml` against sqlparser-rs with several dialects and
//! prints a Markdown table. Usage: `cargo run --release -- ../../corpus/cases.toml`.

use serde::Deserialize;
use sqlparser::dialect::{Dialect, GenericDialect, MySqlDialect, OracleDialect};
use sqlparser::parser::Parser;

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
}

fn run(dialect: &dyn Dialect, case: &Case) -> String {
    match Parser::parse_sql(dialect, &case.sql) {
        Ok(stmts) => {
            let want = case.statements.unwrap_or(1);
            if stmts.len() == want {
                "accept".to_string()
            } else {
                format!("accept ({} stmts)", stmts.len())
            }
        }
        Err(e) => {
            let msg = e.to_string().replace('|', "\\|");
            let msg: String = msg.chars().take(70).collect();
            format!("reject: {msg}")
        }
    }
}

fn verdict(class: &str, outcome: &str) -> &'static str {
    let accepted = outcome.starts_with("accept");
    match (class, accepted) {
        ("valid", true) => "ok",
        ("valid", false) => "false reject",
        ("invalid", true) => "false accept",
        ("invalid", false) => "ok",
        // A general parser has no notion of "outside the verified subset".
        ("unsupported", true) => "silent accept",
        ("unsupported", false) => "reject (no coverage signal)",
        _ => "?",
    }
}

fn main() {
    let path = std::env::args().nth(1).expect("path to cases.toml");
    let text = std::fs::read_to_string(path).expect("read corpus");
    let corpus: Corpus = toml::from_str(&text).expect("parse corpus");
    let dialects: [(&str, Box<dyn Dialect>); 3] = [
        ("MySql", Box::new(MySqlDialect {})),
        ("Oracle", Box::new(OracleDialect {})),
        ("Generic", Box::new(GenericDialect {})),
    ];
    println!("| Case | Class | {} |", dialects.iter().map(|d| d.0).collect::<Vec<_>>().join(" | "));
    println!("|---|---|---|---|---|");
    let mut tally = std::collections::BTreeMap::<(String, &str), usize>::new();
    for case in &corpus.case {
        let mut cells = Vec::new();
        for (name, d) in &dialects {
            let out = run(d.as_ref(), case);
            let v = verdict(&case.class, &out);
            *tally.entry((name.to_string(), v)).or_default() += 1;
            cells.push(format!("{v} — {out}"));
        }
        println!("| `{}` | {} | {} |", case.id, case.class, cells.join(" | "));
    }
    println!();
    for ((d, v), n) in tally {
        println!("- {d}: {v} = {n}");
    }
}
