# Working on cubrid-sql-lint

Read the PRD, roadmap and local contributor guide before changing behavior. Implementation follows the roadmap work items; check the [analyzed subset](docs/SQL_SUBSET.md) before changing parser behavior. Run `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` before opening a PR. Preserve the project boundary: EXPLAIN, autofix, SQL execution, IDE/LSP and WASM are deferred. Offline mode requires no driver.

Use original fixtures based on versioned CUBRID documentation or observed disposable-instance behavior. Record source revision, privilege context and the smallest check covering the changed contract. Separate executed checks from expected outcomes. Keep compatibility statements within the evidence matrix.

Apply the [organization PR review standard](https://github.com/cubrid-lab/.github/blob/main/docs/PR_REVIEW_STANDARD.md). Check the current head, applicable checks and outstanding reviews. Obtain independent review for public APIs, library code, release notes and delivery workflows. Resolve review comments before merge.
