# Analyzed SQL subset

The parser recommended in [ADR 0001](adr/0001-parser-selection.md) analyzes the statements below. Everything else is reported with a coverage diagnostic (`CSL0002`), so it can never pass as fully analyzed. Coverage is part of every result.

Source: CUBRID manual revision `fe09d0426be26ab70bef8bc8bbeab4a6f9cb07ba`. The [corpus](../corpus/cases.toml) checks the boundaries with exact byte ranges. Nothing here has been run against a CUBRID server yet.

## Lexical rules

| Construct | Treatment |
|---|---|
| `-- ...`, `// ...` | Line comments up to the line break |
| `/* ... */` | Block comment, not nested; optimizer hints are comments too |
| `'...'` | String; `''` is a quote. A backslash is ordinary text (`no_backslash_escapes=yes`, the server default) |
| `N'..'`, `X'..'`, `B'..'`, `_utf8'..'` | String with a national, bit or charset prefix |
| `"..."`, `[...]`, `` `...` `` | Quoted identifiers (`ansi_quotes=yes`, the server default); they cannot contain `.`, `[` or `]` |
| `date'..'`, `time`, `datetime`, `timestamp`, the `tz`/`ltz` variants, `json'..'` | Typed literals |
| `0x..`, `0b..`, `1.5e-3`, `1.2F` | Numbers |
| `?`, `:name` | Host variables |
| Unicode letters | Allowed in bare identifiers; columns count Unicode scalar values |

A semicolon ends a statement only outside strings, quoted identifiers and comments. An unterminated string or block comment is a syntax error that runs to the end of the input.

## Statements

| Statement | Analyzed |
|---|---|
| SELECT | Select list with `*` and `t.*`, `DISTINCT`, FROM with tables, aliases, derived tables (with column aliases) and INNER, LEFT, RIGHT, CROSS and NATURAL joins; WHERE; `START WITH` and `CONNECT BY [NOCYCLE]` in either order; GROUP BY with `WITH ROLLUP`; HAVING; `UNION`, `INTERSECT`, `DIFFERENCE`/`EXCEPT`/`MINUS`; ORDER BY (including `ORDER SIBLINGS BY` and `NULLS FIRST/LAST`); `LIMIT n`, `LIMIT m, n`, `LIMIT n OFFSET m`; `FOR UPDATE [OF ...]` |
| INSERT | `VALUES` rows (including unparenthesized subqueries), `SET`, `DEFAULT VALUES`, a query, `ON DUPLICATE KEY UPDATE` |
| UPDATE | Single and multi-table (joins) with SET, WHERE, ORDER BY and LIMIT |
| DELETE | `DELETE [FROM] t [alias] [WHERE] [LIMIT]`, `DELETE t1, t2 FROM ...`, `DELETE FROM t1, t2 USING ...` |

Expressions cover arithmetic, bitwise, string concatenation (`||`), comparison (including `<=>`), `AND`/`OR`/`XOR`/`NOT`, `IS [NOT] NULL|TRUE|FALSE|UNKNOWN`, `[NOT] IN`, `[NOT] BETWEEN`, `[NOT] LIKE ... ESCAPE`, `REGEXP`/`RLIKE`, `EXISTS`, `ANY`/`SOME`/`ALL` subqueries, collection containment operators (`SETEQ`, `SUBSETEQ` and the others), `CASE`, `CAST`, `INTERVAL`, `PRIOR`, `CONNECT_BY_ROOT`, `COLLATE`, JSON `->` and `->>`, function calls with `*`, `DISTINCT` or ordinary arguments, scalar subqueries, row values and serial references such as `s.NEXT_VALUE`.

## Reported as incomplete coverage

- Any other statement, such as CREATE, ALTER, DROP, MERGE, REPLACE, TRUNCATE, SET, SHOW, PREPARE, CALL, `UPDATE STATISTICS` and statements starting with WITH.
- Common table expressions, including `INSERT ... WITH`.
- Analytic and ordered-set clauses: `OVER`, `WITHIN GROUP`, `KEEP`, `IGNORE NULLS`.
- Functions whose arguments use keywords (`EXTRACT(YEAR FROM d)`, `TRIM(BOTH 'x' FROM s)`, `POSITION(a IN b)`, `GROUP_CONCAT(... SEPARATOR ...)`).
- Collection literals (`{1, 2}`), remote dblink tables (`t@server`), table functions (`DBLINK(...)`, `JSON_TABLE(...)`), `VALUES` tables in FROM, inheritance specs (`ONLY`, `ALL ... EXCEPT`, `CLASS`, `TABLE(...)`), `JOIN ... USING (...)`, `USING INDEX`, `SELECT ... INTO`/`TO` host variables and the `(+)` outer join marker.

## Limits

| Limit | Value | Result |
|---|---|---|
| Input size | 16 MiB | `CSL0003`, nothing analyzed |
| Nesting of expressions and subqueries | 64 levels | `CSL0003` for that statement |

## Diagnostic codes

| Code | Category | Meaning |
|---|---|---|
| `CSL0001` | syntax | The statement is not valid SQL; the range marks where analysis stopped |
| `CSL0002` | coverage | A construct outside this subset; the statement is not fully analyzed |
| `CSL0003` | coverage | An analysis limit was exceeded |
