# cubrid-sql-lint

**Pre-release · In development · CUBRID Lab**

A reviewer can identify an unsafe UPDATE or DELETE before it reaches a database. An application can analyze in-memory SQL and associate diagnostics with the original source location. Dialect coverage is part of the result.

## Intended experience

Proposed invocation for design review: `cubrid-sql-lint check queries/ --format json`. The library parser for the [analyzed SQL subset](docs/SQL_SUBSET.md) is in place; there is no installable tool or verified support target yet.

Offline static analysis for CUBRID SQL files and Rust applications.

[Requirements](PRD.md) · [Rules](docs/rules/README.md) · [Configuration](docs/CONFIGURATION.md) · [Development sequence](ROADMAP.md) · [Compatibility](docs/SUPPORT_MATRIX.md) · [Contribute](CONTRIBUTING.md) · [MIT license](LICENSE)
