# Incremental 0.x roadmap

Each row is one independently scoped work item. Keys are planning references. Start with evidence and resolve dependencies before assigning implementation. Rank is the recommended sequence among eligible items; high priority can remain blocked.

| Rank | Work item | Priority | Size | Requires |
|---:|---|---|---|---|
| 1 | SQL-LINT-01 — research: select a parser against a CUBRID corpus | high | L | None |
| 2 | SQL-LINT-02 — feat: parse the verified SQL subset offline | high | M | SQL-LINT-01 |
| 3 | SQL-LINT-03 — feat: flag unqualified updates and deletes | high | M | SQL-LINT-02 |
| 4 | SQL-LINT-04 — feat: configure quality rules with stable identifiers | medium | M | SQL-LINT-02 |
| 5 | SQL-LINT-05 — feat: report file diagnostics for CI | high | M | SQL-LINT-03, SQL-LINT-04 |
| 6 | SQL-LINT-06 — chore: qualify offline lint binaries | medium | M | SQL-LINT-05 |

Release decisions belong to this repository. Select a small verified slice per 0.x release. EXPLAIN, autofix, SQL execution, IDE/LSP and WASM are deferred. Offline mode requires no driver.

[Compatibility and binary qualification](docs/SUPPORT_MATRIX.md)
