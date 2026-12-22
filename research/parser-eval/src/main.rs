//! Runs `corpus/cases.toml` against sqlparser-rs with several dialects and
//! prints a Markdown table. Usage: `cargo run --release -- ../../corpus/cases.toml`.

use serde::Deserialize;
use sqlparser::dialect::{Dialect, GenericDialect, MySqlDialect, OracleDialect, SnowflakeDialect};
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

/// A custom dialect that reports itself as Snowflake, so the shared
/// tokenizer treats `//` as a line comment, and accepts the three CUBRID
/// identifier quotes. Every other Snowflake-specific behavior comes with it.
#[derive(Debug)]
struct CubridLike;

impl Dialect for CubridLike {
    fn dialect(&self) -> std::any::TypeId {
        std::any::TypeId::of::<SnowflakeDialect>()
    }

    fn is_identifier_start(&self, ch: char) -> bool {
        ch.is_alphabetic() || ch == '_'
    }

    fn is_identifier_part(&self, ch: char) -> bool {
        ch.is_alphanumeric() || ch == '_' || ch == '#' || ch == '$'
    }

    fn is_delimited_identifier_start(&self, ch: char) -> bool {
        matches!(ch, '"' | '[' | '`')
    }
}

/// Outcome of one parse, before scoring.
enum Outcome {
    /// Parsed into the expected number of statements.
    Accept,
    /// Parsed, but into a different number of statements.
    WrongCount(usize),
    /// Parsed, but double-quoted identifiers became string literals.
    QuotesAsStrings,
    Reject(String),
}

fn run(dialect: &dyn Dialect, case: &Case) -> Outcome {
    match Parser::parse_sql(dialect, &case.sql) {
        Ok(stmts) => {
            let want = case.statements.unwrap_or(1);
            if stmts.len() != want {
                Outcome::WrongCount(stmts.len())
            } else if case.sql.contains('"') && format!("{stmts:?}").contains("DoubleQuotedString") {
                Outcome::QuotesAsStrings
            } else {
                Outcome::Accept
            }
        }
        Err(e) => {
            let msg = e.to_string().replace('|', "\\|");
            Outcome::Reject(msg.chars().take(70).collect())
        }
    }
}

fn describe(outcome: &Outcome) -> String {
    match outcome {
        Outcome::Accept => "accept".to_string(),
        Outcome::WrongCount(n) => format!("accept ({n} statements)"),
        Outcome::QuotesAsStrings => "accept (double quotes read as strings)".to_string(),
        Outcome::Reject(m) => format!("reject: {m}"),
    }
}

fn verdict(class: &str, outcome: &Outcome) -> &'static str {
    let accepted = !matches!(outcome, Outcome::Reject(_));
    match (class, accepted) {
        ("valid", true) if matches!(outcome, Outcome::Accept) => "ok",
        ("valid", true) => "misparse",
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
    let dialects: [(&str, Box<dyn Dialect>); 4] = [
        ("MySql", Box::new(MySqlDialect {})),
        ("Oracle", Box::new(OracleDialect {})),
        ("Generic", Box::new(GenericDialect {})),
        ("CubridLike", Box::new(CubridLike)),
    ];
    println!("| Case | Class | {} |", dialects.iter().map(|d| d.0).collect::<Vec<_>>().join(" | "));
    println!("|---|---|---|---|---|---|");
    let mut tally = std::collections::BTreeMap::<(String, &str), usize>::new();
    for case in &corpus.case {
        let mut cells = Vec::new();
        for (name, d) in &dialects {
            let out = run(d.as_ref(), case);
            let v = verdict(&case.class, &out);
            *tally.entry((name.to_string(), v)).or_default() += 1;
            cells.push(format!("{v} — {}", describe(&out)));
        }
        println!("| `{}` | {} | {} |", case.id, case.class, cells.join(" | "));
    }
    println!();
    for ((d, v), n) in tally {
        println!("- {d}: {v} = {n}");
    }
}
