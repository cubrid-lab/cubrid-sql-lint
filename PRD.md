# Product requirements

A reviewer can identify an unsafe UPDATE or DELETE before it reaches a database. An application can analyze in-memory SQL and associate diagnostics with the original source location. Dialect coverage is part of the result.

## Planned capabilities and acceptance

### select a parser against a CUBRID corpus

Construct original examples from versioned manuals for quoting, comments, hierarchical queries, serial references and bounded DML. Compare an extensible parser with a narrow project-owned parser. Accept when the following can be observed: Publish a decision table for valid, invalid and unsupported statements with exact spans and upstream license obligations. Record false accepts, false rejects, maintenance cost and fallback.

### parse the verified SQL subset offline

Produce a minimal spanned AST for verified statements. Preserve statement boundaries through literals, comments and malformed input. Accept when the following can be observed: A semicolon in a literal stays inside its statement. Malformed input yields a ranged diagnostic. Unsupported constructs produce incomplete coverage and cannot pass as fully analyzed.

### flag unqualified updates and deletes

Use statement structure for UPDATE and DELETE. Document treatment of LIMIT and nested predicates for the selected dialect. Accept when the following can be observed: Bare DML is flagged once. A subquery WHERE cannot satisfy a missing outer predicate. Comments containing WHERE produce no exemption. Positive and negative examples include rule ID and remediation.

### configure quality rules with stable identifiers

Introduce one scoped quality rule for SELECT star projections and a project configuration for per-rule enablement and severity. Accept when the following can be observed: COUNT(*) is exempt. Qualified wildcards follow the documented policy. Unknown keys and rule IDs yield a location and actionable error. Explicit CLI settings take documented precedence.

### report file diagnostics for CI

Expose a library entry point for source text and a CLI accepting files and directories. Report file, rule ID, severity, span and remedy as text or JSON. Accept when the following can be observed: A nested directory yields stable relative paths without following symlink cycles. CRLF and multibyte input map to documented one-based columns. Invalid configuration, unreadable input and lint findings have documented exits.

## Automation contract under review

0 for fully analyzed input without threshold findings, 1 for syntax errors or findings at the configured threshold, 2 for usage, configuration or I/O failure, 3 for incomplete dialect coverage. Precedence is 2, 3, 1, 0. JSON goes to stdout, operational diagnostics to stderr. Give machine fields stable names and include a format version. Explain the next user action in plain text.

## Boundaries

EXPLAIN, autofix, SQL execution, IDE/LSP and WASM are deferred. Offline mode requires no driver.

## Official references

- [sql/identifier.rst](https://github.com/CUBRID/cubrid-manual/blob/fe09d0426be26ab70bef8bc8bbeab4a6f9cb07ba/en/sql/identifier.rst)
- [sql/query/update.rst](https://github.com/CUBRID/cubrid-manual/blob/fe09d0426be26ab70bef8bc8bbeab4a6f9cb07ba/en/sql/query/update.rst)
- [sql/query/delete.rst](https://github.com/CUBRID/cubrid-manual/blob/fe09d0426be26ab70bef8bc8bbeab4a6f9cb07ba/en/sql/query/delete.rst)
- [sql/query/hq.rst](https://github.com/CUBRID/cubrid-manual/blob/fe09d0426be26ab70bef8bc8bbeab4a6f9cb07ba/en/sql/query/hq.rst)

[Organization planning record](https://github.com/cubrid-lab/.github/issues/103)
