#!/usr/bin/env bash
# Build a portable ZIP for the current OS and write SHA-256 checksums.
# Usage: scripts/package.sh
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

VERSION="$(grep -m1 '^version' Cargo.toml | sed -E 's/.*"([^"]+)".*/\1/')"
OS="$(uname -s | tr '[:upper:]' '[:lower:]')"
ARCH="$(uname -m)"
case "$OS" in
  mingw*|msys*|cygwin*) OS="windows" ;;
  darwin*) OS="macos" ;;
  linux*) OS="linux" ;;
esac

scripts/cargo.sh build --release -p greenroom

BIN="target/release/greenroom"
if [ -f "${BIN}.exe" ]; then
  BIN="${BIN}.exe"
fi
if [ ! -f "$BIN" ]; then
  echo "Release binary not found: $BIN" >&2
  exit 1
fi

NAME="greenroom-${VERSION}-${OS}-${ARCH}"
STAGE="dist/${NAME}"
rm -rf "$STAGE"
mkdir -p "$STAGE/docs" dist
cp "$BIN" "$STAGE/"
cp README.md "$STAGE/"
cp docs/USER_GUIDE.md docs/PRIVACY.md docs/TERMS.md docs/RELEASE_NOTES.md "$STAGE/docs/"

rm -f "dist/${NAME}.zip"
if command -v zip >/dev/null 2>&1; then
  (cd dist && zip -qr "${NAME}.zip" "${NAME}")
elif command -v python >/dev/null 2>&1; then
  # Python writes standard ZIP entries with forward slashes on every OS.
  python - "$STAGE" "dist/${NAME}.zip" <<'PY'
import os, sys, zipfile
stage, out = sys.argv[1], sys.argv[2]
base = os.path.dirname(stage)
with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as z:
    for root, dirs, files in os.walk(stage):
        dirs.sort()
        for name in sorted(files):
            full = os.path.join(root, name)
            arc = os.path.relpath(full, base).replace(os.sep, "/")
            z.write(full, arc)
PY
else
  powershell.exe -NoProfile -Command "Compress-Archive -Path 'dist/${NAME}' -DestinationPath 'dist/${NAME}.zip' -Force"
fi
rm -rf "$STAGE"

(cd dist && sha256sum "${NAME}.zip" > SHA256SUMS.txt)
echo "Package: dist/${NAME}.zip"
cat dist/SHA256SUMS.txt
