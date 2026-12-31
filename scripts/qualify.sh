#!/usr/bin/env bash
# Runs a packaged cubrid-sql-lint binary on the qualification inputs and
# compares its output with the recorded expectations. Needs only bash and
# diff; no Rust toolchain, database or network. With QUALIFY_REQUIRE_NO_RUST=1
# it fails when cargo or rustc is on PATH.
#
# Usage: scripts/qualify.sh path/to/cubrid-sql-lint[.exe] [--update]
set -euo pipefail

if [ $# -lt 1 ]; then
  echo "usage: $0 BINARY [--update]" >&2
  exit 2
fi
bin_dir=$(cd "$(dirname "$1")" && pwd)
bin="$bin_dir/$(basename "$1")"
root=$(cd "$(dirname "$0")/.." && pwd)
expected="$root/qualification/expected"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

if command -v cargo >/dev/null 2>&1 || command -v rustc >/dev/null 2>&1; then
  if [ "${QUALIFY_REQUIRE_NO_RUST:-0}" = 1 ]; then
    echo "error: QUALIFY_REQUIRE_NO_RUST=1 but a Rust toolchain is on PATH ($(command -v cargo || command -v rustc))" >&2
    exit 1
  fi
  echo "note: a Rust toolchain is on PATH; this run does not show independence from Rust" >&2
fi

cd "$root/qualification/input"
status=0
"$bin" check queries --no-config --format json >"$work/check.json" 2>"$work/check.stderr" || status=$?
"$bin" check queries --no-config >"$work/check.txt" 2>/dev/null || true
"$bin" rules >"$work/rules.txt"
echo "$status" >"$work/exit-code.txt"

if [ "${2:-}" = "--update" ]; then
  mkdir -p "$expected"
  cp "$work/check.json" "$work/check.txt" "$work/rules.txt" "$work/exit-code.txt" "$expected/"
  echo "updated $expected"
  exit 0
fi

failed=0
for f in check.json check.txt rules.txt exit-code.txt; do
  if ! diff -u "$expected/$f" "$work/$f"; then
    echo "MISMATCH: $f" >&2
    failed=1
  fi
done
if [ "$failed" -ne 0 ]; then
  exit 1
fi
echo "qualified: $("$bin" --version) produced the expected diagnostics and exit status $status"
