# Incremental 0.x roadmap

Each row is one independently scoped work item. Start with evidence and resolve dependencies before assigning implementation. Rank is the recommended sequence among eligible items; high priority can remain blocked.

| Rank | Work item | Priority | Size | Requires |
|---:|---|---|---|---|
| 1 | [#1](https://github.com/cubrid-lab/cubrid-sql-lint/issues/1) — research: select a parser against a CUBRID corpus | high | L | None |
| 2 | [#2](https://github.com/cubrid-lab/cubrid-sql-lint/issues/2) — feat: parse the verified SQL subset offline | high | M | [#1](https://github.com/cubrid-lab/cubrid-sql-lint/issues/1) |
| 3 | [#3](https://github.com/cubrid-lab/cubrid-sql-lint/issues/3) — feat: flag unqualified updates and deletes | high | M | [#2](https://github.com/cubrid-lab/cubrid-sql-lint/issues/2) |
| 4 | [#4](https://github.com/cubrid-lab/cubrid-sql-lint/issues/4) — feat: configure quality rules with stable identifiers | medium | M | [#2](https://github.com/cubrid-lab/cubrid-sql-lint/issues/2) |
| 5 | [#5](https://github.com/cubrid-lab/cubrid-sql-lint/issues/5) — feat: report file diagnostics for CI | high | M | [#3](https://github.com/cubrid-lab/cubrid-sql-lint/issues/3), [#4](https://github.com/cubrid-lab/cubrid-sql-lint/issues/4) |
| 6 | [#6](https://github.com/cubrid-lab/cubrid-sql-lint/issues/6) — chore: qualify offline lint binaries | medium | M | [#5](https://github.com/cubrid-lab/cubrid-sql-lint/issues/5) |

Release decisions belong to this repository. Select a small verified slice per 0.x release. EXPLAIN, autofix, SQL execution, IDE/LSP and WASM are deferred. Offline mode requires no driver.

[Compatibility and binary qualification](docs/SUPPORT_MATRIX.md)
