# Compatibility and distribution

Status: pre-release. No binaries are published. Version support describes the [analyzed SQL subset](SQL_SUBSET.md) and corpus results; no CUBRID server version has been verified against the corpus yet.

## Rust

| Item | Value | Evidence |
|---|---|---|
| Minimum supported Rust (MSRV) | 1.85 | `cargo +1.85 test --locked` passed on Linux x86-64 on 2026-12-22; edition 2024 needs 1.85, and `clap`, `serde_spanned`, `toml_parser` and `toml_writer` declare 1.85. The CI `msrv` job repeats the check |
| Public analysis API | `parse`, `lint`, `lint_with`, `Settings`, `Report`, `LineIndex` | Covered by the test suite; 0.x rules for breaking changes apply (below) |

## Targets

Archives are named `cubrid-sql-lint-<version>-<target>.tar.gz` (Linux, macOS) or `.zip` (Windows), each with a `.sha256` file. Each archive holds the executable, `LICENSE`, `THIRD_PARTY_NOTICES.md` and `README.md`. The [qualify workflow](../.github/workflows/qualify.yml) builds them, verifies the checksum, unpacks the archive and runs [scripts/qualify.sh](../scripts/qualify.sh), which must reproduce [qualification/expected](../qualification/expected) exactly. A pull request runs the tests and the qualification on Linux only. macOS and Windows run after a merge to `main`, on a `v*` tag and when the workflow is started by hand, so a problem there shows only after the merge.

| OS | Target | Build runner | Qualification | Status |
|---|---|---|---|---|
| Linux | x86_64-unknown-linux-gnu | ubuntu-22.04 | Debian bookworm-slim container, `--network none`, no Rust | Qualified in CI run 51062307399 (2026-12-22); a local run the same day used no container and had Rust on disk |
| Linux | aarch64-unknown-linux-gnu | ubuntu-22.04-arm | Same as above on ARM64 | Qualified in CI run 51062307399 (2026-12-22) |
| macOS | x86_64-apple-darwin | macos-15-intel | Every PATH directory holding Rust tools removed; network not disabled | Qualified in CI run 51401078531 (2026-12-25), the first completed run with the corrected PATH check; Gatekeeper launch of a downloaded archive not yet checked |
| macOS | aarch64-apple-darwin | macos-latest | Every PATH directory holding Rust tools removed; network not disabled | Qualified in CI run 51062307399 (2026-12-22); Gatekeeper launch of a downloaded archive not yet checked |
| Windows | x86_64-pc-windows-msvc | windows-2025 | Every PATH directory holding Rust tools removed; network not disabled | Qualified in CI run 51062307399 (2026-12-22) on a runner with Visual Studio; required DLLs not recorded and clean host not checked |
| Windows | aarch64-pc-windows-msvc | windows-11-arm | Every PATH directory holding Rust tools removed; network not disabled | Qualified in CI run 51062307399 (2026-12-22) on a runner with Visual Studio; required DLLs not recorded and clean host not checked |

A target is advertised only after its workflow run passes and the run's archive names and `SHA256SUMS` are copied into the [qualification record](../qualification/README.md#record); runs 51062307399 and 51401078531 are recorded there. The record job also prints each checksum as a check annotation. On macOS and Windows the hosted runners keep Rust installed on disk; the runs show that the binary works without Rust on PATH, not on a host that never had Rust. For x86_64-apple-darwin only run 51401078531 shows this, because the earlier run still had `cargo` on PATH (see the record's correction). Downloaded-archive launch (Gatekeeper quarantine) and the macOS deployment floor still need a manual check before macOS is advertised.

On Windows, nobody has listed the DLLs that the executable needs. The build does not ask for a static C runtime, and `rustc --print cfg` shows no `crt-static` for either target, so the executable probably needs `VCRUNTIME140.dll` from the Microsoft Visual C++ Redistributable. The hosted runners have Visual Studio, so a passing run does not show whether the program starts on a host without it. Before Windows is advertised, record the DLL list from the archive and state the requirement, or build with `-C target-feature=+crt-static`, and run the archive on a host without Visual Studio.

The tool opens no network connections; it reads only the paths it is given and an optional configuration file.

## Dependencies and notices

`THIRD_PARTY_NOTICES.md` lists every Cargo dependency linked into the executable (proc-macro and build-only crates excluded) with its declared license and its license files, copied verbatim. It does not cover the Rust standard library and the crates inside it, which are linked too; their notices must be added before an archive is published. All listed crates are MIT, Apache-2.0, Unlicense or dual-licensed with one of them. Regenerate it with `python3 scripts/third-party-notices.py` after a dependency change; CI fails when it is out of date. Review dependency updates per repository and requalify affected targets.

## Distribution policy

Prefer per-target GitHub Releases archives with version and target in the file name, a checksum, the MIT text and the third-party notices. Qualify on a clean host without Rust. Each advertised target analyzes the same local input without network or Rust installed and produces equivalent diagnostics. Consider package managers only with demonstrated user demand and a named maintainer.

During 0.x, document incompatible CLI, exit-code, JSON, and library API changes before release; use a minor increment for breaking changes and a patch for compatible fixes. Record any MSRV increase, migration guidance and the last compatible version.
