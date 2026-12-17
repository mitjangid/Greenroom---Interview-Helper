#!/usr/bin/env bash
# The Rust x86_64-pc-windows-gnu toolchain needs real MinGW `dlltool.exe`
# and `as.exe` on PATH for raw-dylib imports. The copies in the Rust toolchain
# are incomplete (dlltool cannot find an assembler), so this project keeps
# working copies in tools/bin.
#
# tools/bin must contain:
#   dlltool.exe, as.exe, libintl-8.dll, libz-1.dll, libzstd.dll,
#   libiconv-2.dll, libcharset-1.dll, libasprintf-0.dll
#
# They come from MSYS2 packages:
#   mingw-w64-x86_64-binutils
#   mingw-w64-x86_64-gettext-runtime
#   mingw-w64-x86_64-zlib
#   mingw-w64-x86_64-zstd
#   mingw-w64-x86_64-libiconv
#
# Usage if you already extracted those packages to a folder with mingw64/bin:
#   scripts/setup-windows-gnu.sh /path/to/extracted/mingw64/bin
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BIN="$ROOT/tools/bin"
mkdir -p "$BIN"

if [ "${1:-}" != "" ]; then
  SRC="$1"
  for f in dlltool.exe as.exe libintl-8.dll libz-1.dll libzstd.dll libiconv-2.dll libcharset-1.dll libasprintf-0.dll; do
    if [ -f "$SRC/$f" ]; then
      cp -f "$SRC/$f" "$BIN/$f"
    fi
  done
fi

missing=0
for f in dlltool.exe as.exe libintl-8.dll libz-1.dll libzstd.dll libiconv-2.dll libcharset-1.dll libasprintf-0.dll; do
  if [ ! -f "$BIN/$f" ]; then
    echo "missing tools/bin/$f" >&2
    missing=1
  fi
done

if [ "$missing" -ne 0 ]; then
  echo "Put the files above into tools/bin (see the header of this script)." >&2
  exit 1
fi

export PATH="$BIN:$PATH"
echo "Tools ready: $(dlltool --version | head -1)"
