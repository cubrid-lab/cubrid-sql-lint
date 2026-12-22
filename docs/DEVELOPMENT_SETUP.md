# Development setup

For planning contributions, clone this repository, read the [requirements](../PRD.md) and check relative document links and issue dependencies. No Rust installation or network database is required for documentation work.

For code changes, install a stable Rust toolchain (1.85 or newer) and run `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test`. The test suite runs the [parser corpus](../corpus/cases.toml) and needs no database or network. For new behavior, first record the accepted scope and dependency revisions. Select a stable Rust toolchain and record the lowest version that builds the chosen feature set. Use original UTF-8 fixtures on disk, including CRLF, multibyte names and unsupported syntax. Run baseline analysis with networking disabled. See [qualification criteria](SUPPORT_MATRIX.md).
