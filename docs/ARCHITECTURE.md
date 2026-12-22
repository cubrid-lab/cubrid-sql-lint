# Proposed architecture

The library takes source text and effective rule settings. The lexer and parser preserve byte ranges; [SQL_SUBSET.md](SQL_SUBSET.md) lists what is analyzed and what is reported as incomplete coverage. Rules consume supported AST nodes only. Convert byte offsets into one-based Unicode-scalar columns for display, retain half-open byte ranges for integrations. CLI handles discovery, configuration and exit status. Cap recursion and input size with explicit diagnostics.

## Dependencies under evaluation

Evaluate a span-preserving Rust SQL parser through the dialect decision. Gate adoption on corpus results, maintenance and applicable notices. [ADR 0001](adr/0001-parser-selection.md) records the corpus run against sqlparser-rs and recommends a project-owned parser for the verified subset. No driver dependency. Evaluate clap for argument parsing and serde/serde_json for output. Choose versions and features after checking binary size, platform coverage, security advisories, licenses and MSRV. Keep the CLI boundary inside this repository.

## Failure contract

0 for fully analyzed input without threshold findings, 1 for syntax errors or findings at the configured threshold, 2 for usage, configuration or I/O failure, 3 for incomplete dialect coverage. Precedence is 2, 3, 1, 0.

## Decision gate

Record the first roadmap investigation in [the ADR index](adr/README.md). Preserve unknown and unsupported states throughout the pipeline.
