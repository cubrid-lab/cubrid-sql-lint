# ADR 0001: Parser selection against a CUBRID corpus

- State: Proposed. Recommendation: a narrow, project-owned parser. A maintainer records acceptance in the [index](README.md).
- Work item: [#1](https://github.com/cubrid-lab/cubrid-sql-lint/issues/1) (SQL-LINT-01)
- Evidence date: 2026-12-22
- Manual revision: CUBRID manual `fe09d0426be26ab70bef8bc8bbeab4a6f9cb07ba`, English pages under `en/`

## Question

Can a configurable Rust SQL parser tell CUBRID syntax apart from unsupported input well enough for an offline linter, or should the project own a narrow parser for a verified subset?

## Corpus

[`corpus/cases.toml`](../../corpus/cases.toml) holds 38 original cases written from the manual pages for identifiers, comments, literals, hierarchical queries, serials, SELECT, UPDATE, DELETE, MERGE, CTEs and analytic functions. Each case names its manual page and one class:

- **valid** (23): CUBRID accepts it and the 0.x subset must analyze it fully.
- **invalid** (8): CUBRID rejects it and the linter must report a ranged syntax error.
- **unsupported** (7): CUBRID accepts it, but the 0.x subset does not analyze it, so the linter must report incomplete coverage instead of passing it.

Executed checks and expectations are kept apart:

- **Executed:** the sqlparser-rs run below (rustc 1.97.0, Linux x86-64, no database).
- **Expected, not executed:** the class of each case comes from the manual text. No case has been run against a CUBRID server yet. Before a release claims a CUBRID version, run the valid and invalid cases on a disposable instance of that version and record the version, the `ansi_quotes` and `no_backslash_escapes` settings and the privilege context.

The corpus assumes the server defaults `ansi_quotes=yes` (double quotes enclose identifiers) and `no_backslash_escapes=yes` (a backslash is an ordinary character).

## Options

1. **sqlparser-rs 0.64.0** (Apache DataFusion), with its MySQL, Oracle or Generic dialect, or a custom dialect built on its tokenizer.
2. **A narrow, project-owned parser**: a hand-written lexer and recursive-descent parser for SELECT, INSERT, UPDATE and DELETE, which reports anything else as unsupported.

## Results for sqlparser-rs

Full per-case output: [`research/parser-eval/RESULTS.md`](../../research/parser-eval/RESULTS.md), produced by [`research/parser-eval`](../../research/parser-eval), a stand-alone crate that never enters the shipped build.

| Dialect | Correct | False rejects (valid) | False accepts (invalid) | Unsupported accepted silently | Unsupported rejected without a coverage signal |
|---|---:|---:|---:|---:|---:|
| MySql | 27 | 3 | 1 | 6 | 1 |
| Oracle | 25 | 5 | 1 | 6 | 1 |
| Generic | 26 | 3 | 2 | 6 | 1 |

What the numbers mean for this project:

- **False rejects come from CUBRID lexical rules.** `//` line comments fail in every dialect, and square-bracket identifiers fail in all three tested dialects. Oracle also rejects backtick identifiers, `UPDATE ... ORDER BY` and `DELETE a, b FROM ...`; MySql rejects `DELETE a_tbl WHERE ...` without FROM. A custom dialect can enable brackets (the MsSql dialect does), but comment syntax lives in the shared tokenizer, so `//` would need an upstream change or a fork.
- **False accepts:** `[hello.world]` is accepted everywhere, although the manual forbids dots in enclosed identifiers; Generic also accepts a trailing comma in a select list.
- **No coverage signal.** CREATE, MERGE, analytic functions, CTEs, dblink tables (`a_tbl@srv1`) and `SELECT ... INTO :x` all parse. The parser cannot say "this is outside what we verified", so the linter would have to allow-list AST variants across a large, fast-changing AST. Collection literals are rejected as syntax errors, which would report valid CUBRID as broken.
- **Positions are points, not ranges.** Errors carry one line and column; AST spans are line and column pairs and are empty for some nodes. The linter needs half-open byte ranges.

## Decision table

"Required" is the outcome the 0.x subset must produce, with the exact half-open byte range for diagnostics. "sqlparser-rs" is the best of the three dialects. The project-owned parser is checked against every row by the test suite introduced with [#2](https://github.com/cubrid-lab/cubrid-sql-lint/issues/2); until that lands, the column states requirements, not results.

| Case | Class | Required (byte range) | sqlparser-rs best dialect |
|---|---|---|---|
| `quote-double` | valid | full analysis | accepted |
| `quote-bracket` | valid | full analysis | false reject |
| `quote-backtick` | valid | full analysis | accepted (MySql, Generic) |
| `quote-multibyte` | valid | full analysis | accepted |
| `string-doubled-quote-semicolon` | valid | full analysis, one statement | accepted |
| `string-typed-literals` | valid | full analysis | accepted |
| `comment-dash` | valid | full analysis | accepted |
| `comment-double-slash` | valid | full analysis | false reject |
| `comment-block` | valid | full analysis | accepted |
| `hq-start-connect` | valid | full analysis | accepted |
| `hq-connect-start-nocycle` | valid | full analysis | accepted |
| `serial-next-value` | valid | full analysis | accepted |
| `serial-current-value` | valid | full analysis | accepted |
| `update-where-limit` | valid | full analysis | accepted |
| `update-order-by` | valid | full analysis | accepted (MySql, Generic) |
| `update-default-schema` | valid | full analysis | accepted |
| `update-join` | valid | full analysis | accepted |
| `delete-where-limit` | valid | full analysis | accepted |
| `delete-no-from` | valid | full analysis | accepted (Oracle, Generic) |
| `delete-multi-from` | valid | full analysis | accepted (MySql) |
| `delete-multi-using` | valid | full analysis | accepted |
| `delete-subquery-where` | valid | full analysis | accepted |
| `boundary-two-statements` | valid | full analysis, two statements | accepted |
| `quote-bracket-dot` | invalid | syntax error 7..20 `[hello.world]` | false accept |
| `string-unterminated` | invalid | syntax error 7..19 `'abc FROM t;` | rejected, point position only |
| `comment-block-unterminated` | invalid | syntax error 9..24 `/* never closed` | rejected, point position only |
| `update-missing-set` | invalid | syntax error 10..15 `WHERE` | rejected, point position only |
| `update-missing-column` | invalid | syntax error 14..15 `=` | rejected, point position only |
| `delete-dangling-operator` | invalid | syntax error 25..26 `;` | rejected, point position only |
| `select-unbalanced-paren` | invalid | syntax error 14..18 `FROM` | rejected, point position only |
| `select-trailing-comma` | invalid | syntax error 10..14 `FROM` | rejected, point position only (MySql, Oracle) |
| `unsupported-create` | unsupported | incomplete coverage 0..6 `CREATE` | silent accept |
| `unsupported-merge` | unsupported | incomplete coverage 0..5 `MERGE` | silent accept |
| `unsupported-analytic` | unsupported | incomplete coverage 23..40 `OVER (ORDER BY a)` | silent accept |
| `unsupported-remote-table` | unsupported | incomplete coverage 17..22 `@srv1` | silent accept |
| `unsupported-cte` | unsupported | incomplete coverage 0..4 `WITH` | silent accept |
| `unsupported-collection` | unsupported | incomplete coverage 7..16 `{1, 2, 3}` | syntax error |
| `unsupported-select-into` | unsupported | incomplete coverage 9..16 `INTO :x` | silent accept |

## Comparison

| | sqlparser-rs 0.64.0 | Project-owned parser |
|---|---|---|
| False rejects on this corpus | 3 to 5, all from CUBRID lexical rules | Must be 0; enforced by tests |
| False accepts on this corpus | 1 to 2 | Must be 0; enforced by tests |
| Unsupported input | Accepted or rejected; no "incomplete" state | First-class incomplete coverage with a range |
| Diagnostic positions | Line and column points | Half-open byte ranges, converted for display |
| Size | About 77,000 lines of Rust in `src/` | A few thousand lines for the subset |
| Maintenance cost | Frequent 0.x releases with AST changes; allow-listing must follow every release | Every new construct is written and tested here; grows with the subset |
| License obligations | Apache-2.0; binaries must ship the license text and the NOTICE ("Apache DataFusion sqlparser-rs, Copyright 2024-2026 The Apache Software Foundation") | None beyond this project's MIT license |
| CUBRID lexical rules | `//` comments need a tokenizer change or fork | Implemented directly |

## Recommendation

Build the narrow, project-owned parser for the verified subset: SELECT (including hierarchical clauses and set operators), INSERT, single- and multi-table UPDATE, and all three DELETE forms. Every other statement or construct produces an incomplete-coverage diagnostic with its byte range, so it can never pass as fully analyzed.

The deciding reasons are the missing coverage signal and the CUBRID lexical rules (`//` comments, bracket identifiers). Both are central to an offline linter that must not claim analysis it did not do, and neither is fixable with a dialect setting alone.

## Fallback

If the owned parser's maintenance cost outgrows its value (for example, when DDL or MERGE coverage is requested), re-run this corpus against the then-current sqlparser-rs with a custom dialect. Adopt it only if the corpus passes without false accepts and the project can add an allow-list that maps every unvetted AST variant to incomplete coverage. Ship the Apache-2.0 license and NOTICE with any binary that includes it.

## Ambiguities recorded for follow-up

- The identifier page lists `_a` and `#ack` as illegal while saying `_` and `#` may start an identifier. The corpus avoids both until a server run settles it.
- The comment page describes `//` and `--` as making "the entire line" a comment. The corpus only uses them after a statement token or on a line of their own.
