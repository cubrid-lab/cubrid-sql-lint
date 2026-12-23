# Binary qualification

`input/` holds original SQL files covering CRLF line endings, multibyte text, nested directories, a syntax error, an unsupported statement and both rules. `input/**` is stored without line-ending conversion (see `.gitattributes`). `expected/` holds the exact output every target must produce:

| File | Content |
|---|---|
| `check.json` | `check queries --no-config --format json` |
| `check.txt` | `check queries --no-config` |
| `rules.txt` | `rules` |
| `exit-code.txt` | The exit status of `check` (3: one file is not fully analyzed) |

Run `scripts/qualify.sh BINARY` from any directory. It needs only bash and diff. With `QUALIFY_REQUIRE_NO_RUST=1` it exits 1 if `cargo` or `rustc` is on PATH; the workflow sets it on every target. After a deliberate output change, run `scripts/qualify.sh target/release/cubrid-sql-lint --update`; `tests/qualification.rs` fails until the files match the code.

## Record

Executed checks only. Targets without an entry are unverified.

### 2026-12-22, x86_64-unknown-linux-gnu, local

- Built with rustc 1.97.0 on Ubuntu 24.04 (glibc 2.39), `cargo build --release --locked`; packaged with `scripts/package.sh`.
- Archive: `cubrid-sql-lint-0.1.0-x86_64-unknown-linux-gnu.tar.gz`, SHA-256 `1f2484c2d3fc828eedbd06c3ba49727cebd45b6afbde8a5f88c25f22384b4563` (a local build; CI archives will have their own checksums).
- Highest glibc symbol version: `GLIBC_2.34`; needed libraries: `libgcc_s.so.1`, `libc.so.6`.
- Unpacked into an empty directory and run with `unshare -rn` (no network) and `PATH=/usr/bin:/bin` (no `cargo` or `rustc` found). The checksum verified, and `scripts/qualify.sh` reproduced every expected file with exit status 3.
- Limitation: Rust stayed installed on the host's disk, so this is not a clean-host run. The workflow's container run covers that.

### 2026-12-22, all six targets, CI

- Workflow run [51062307399](https://github.com/cubrid-lab/cubrid-sql-lint/actions/runs/51062307399) of `Qualify binaries` on commit `07e55f4`, built with the stable toolchain on the runners in the [support matrix](../docs/SUPPORT_MATRIX.md). Every build, checksum verification and `scripts/qualify.sh` run passed.
- Linux archives ran in `debian:bookworm-slim` (glibc 2.36) with `--network none` and no Rust installed. macOS and Windows archives ran with Rust directories removed from PATH; Rust stayed on the runner disk and the network was not disabled.
- Correction: on `x86_64-apple-darwin` the runner links `cargo` into `/usr/local/bin`, which the PATH filter of that run did not remove, and its `! command -v` check does not stop a `bash -e` step. The job log shows `/usr/local/bin/cargo` and the script's note that Rust was on PATH, so that target ran with Rust on PATH and is not shown independent of Rust by this run. The other five logs show no Rust on PATH. The workflow now drops every PATH directory that holds `cargo`, `rustc` or `rustup` and fails if either is still found.
- Checksums from that run (CI builds are not bit-for-bit reproducible, so later runs differ):

```text
6ed1464e8959071d80e32d56d06a393ded008b7c409753fd67a37041dc8b8127  cubrid-sql-lint-0.1.0-x86_64-unknown-linux-gnu.tar.gz
2bae4a3a9fd0cc74c7a26e4894ffa04bc553b7a71b1a07218bacbd3e27cd2d14  cubrid-sql-lint-0.1.0-aarch64-unknown-linux-gnu.tar.gz
8826f0c3206477d541ea733c5ec97c4b94e1a3ff1252b2beb139823781ffc1bf  cubrid-sql-lint-0.1.0-x86_64-apple-darwin.tar.gz
2fa12ad7ec98b720623fd1a171df8f18db09e8693118268ab3a6c3b71600097e  cubrid-sql-lint-0.1.0-aarch64-apple-darwin.tar.gz
f3bd6ad231b95115f5ed3180abb791afcce120a648b4dff7838bc8b3f5e9cb9b  cubrid-sql-lint-0.1.0-x86_64-pc-windows-msvc.zip
a764c3aefd02ea41515be795a9dac2436070f6f373a4ffe412f530cc0d6c863c  cubrid-sql-lint-0.1.0-aarch64-pc-windows-msvc.zip
```
