#!/usr/bin/env bash
# Packages a release binary with its license texts and writes a SHA-256
# checksum file next to the archive. Uses tar.gz on Linux and macOS and zip
# on Windows.
#
# Usage: scripts/package.sh TARGET BINARY OUT_DIR
set -euo pipefail

target=$1
binary=$2
out=$(mkdir -p "$3" && cd "$3" && pwd)
root=$(cd "$(dirname "$0")/.." && pwd)
version=$(sed -n 's/^version = "\(.*\)"/\1/p' "$root/Cargo.toml" | head -1)
name="cubrid-sql-lint-$version-$target"
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT

mkdir "$stage/$name"
cp "$binary" "$stage/$name/"
cp "$root/LICENSE" "$root/THIRD_PARTY_NOTICES.md" "$root/README.md" "$stage/$name/"

case "$target" in
  *windows*)
    archive="$name.zip"
    (cd "$stage" && 7z a -tzip -bso0 "$out/$archive" "$name" >/dev/null)
    ;;
  *)
    archive="$name.tar.gz"
    (cd "$stage" && tar -czf "$out/$archive" "$name")
    ;;
esac

cd "$out"
if command -v sha256sum >/dev/null 2>&1; then
  sha256sum "$archive" >"$archive.sha256"
else
  shasum -a 256 "$archive" >"$archive.sha256"
fi
cat "$archive.sha256"
