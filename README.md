# cubrid-sql-lint

**Pre-release · In development · CUBRID Lab**

A reviewer can identify an unsafe UPDATE or DELETE before it reaches a database. An application can analyze in-memory SQL and associate diagnostics with the original source location. Dialect coverage is part of the result.

## Intended experience

Build from source with a stable Rust toolchain (`cargo build --release`), then run:

```sh
cubrid-sql-lint check queries/                 # text diagnostics
cubrid-sql-lint check queries/ --format json   # machine-readable output
cubrid-sql-lint rules                          # rule identifiers and defaults
```

Exit status 0 means everything was analyzed and passed, 1 means findings, 2 means a usage, configuration or input failure, and 3 means some SQL is outside the [analyzed subset](docs/SQL_SUBSET.md). Applications can call `cubrid_sql_lint::lint_with` on in-memory SQL and map diagnostics back to source ranges. No released binaries exist yet; [Compatibility](docs/SUPPORT_MATRIX.md) lists the targets checked so far.

Offline static analysis for CUBRID SQL files and Rust applications.

[Requirements](PRD.md) · [Rules](docs/rules/README.md) · [Configuration](docs/CONFIGURATION.md) · [Command line](docs/CLI.md) · [JSON output](docs/OUTPUT.md) · [Development sequence](ROADMAP.md) · [Compatibility](docs/SUPPORT_MATRIX.md) · [Contribute](CONTRIBUTING.md) · [MIT license](LICENSE)
