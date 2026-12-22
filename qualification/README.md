# Binary qualification

`input/` holds original SQL files covering CRLF line endings, multibyte text, nested directories, a syntax error, an unsupported statement and both rules. `input/**` is stored without line-ending conversion (see `.gitattributes`). `expected/` holds the exact output every target must produce:

| File | Content |
|---|---|
| `check.json` | `check queries --no-config --format json` |
| `check.txt` | `check queries --no-config` |
| `rules.txt` | `rules` |
| `exit-code.txt` | The exit status of `check` (3: one file is not fully analyzed) |

Run `scripts/qualify.sh BINARY` from any directory. It needs only bash and diff. After a deliberate output change, run `scripts/qualify.sh target/release/cubrid-sql-lint --update`; `tests/qualification.rs` fails until the files match the code.

## Record

Executed checks only. Targets without an entry are unverified.

### 2026-12-22, x86_64-unknown-linux-gnu, local

- Built with rustc 1.97.0 on Ubuntu 24.04 (glibc 2.39), `cargo build --release --locked`; packaged with `scripts/package.sh`.
- Archive: `cubrid-sql-lint-0.1.0-x86_64-unknown-linux-gnu.tar.gz`, SHA-256 `1f2484c2d3fc828eedbd06c3ba49727cebd45b6afbde8a5f88c25f22384b4563` (a local build; CI archives will have their own checksums).
- Highest glibc symbol version: `GLIBC_2.34`; needed libraries: `libgcc_s.so.1`, `libc.so.6`.
- Unpacked into an empty directory and run with `unshare -rn` (no network) and `PATH=/usr/bin:/bin` (no `cargo` or `rustc` found). The checksum verified, and `scripts/qualify.sh` reproduced every expected file with exit status 3.
- Limitation: Rust stayed installed on the host's disk, so this is not a clean-host run. The workflow's container run covers that.
