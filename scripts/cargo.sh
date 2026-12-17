#!/usr/bin/env bash
# Run cargo with the local windows-gnu helper tools on PATH.
# Usage: scripts/cargo.sh test --workspace
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
if [ -d "$ROOT/tools/bin" ]; then
  export PATH="$ROOT/tools/bin:$PATH"
fi

# SQLCipher (bundled with rusqlite) needs a C compiler. On Windows GNU,
# tools/gcc holds a portable MinGW-w64 GCC (see scripts/setup-windows-gnu.sh).
if [ -x "$ROOT/tools/gcc/bin/gcc.exe" ]; then
  export PATH="$ROOT/tools/gcc/bin:$PATH"
  export CC_x86_64_pc_windows_gnu="$ROOT/tools/gcc/bin/gcc.exe"
  export AR_x86_64_pc_windows_gnu="$ROOT/tools/gcc/bin/ar.exe"
  export CC="$ROOT/tools/gcc/bin/gcc.exe"
  export AR="$ROOT/tools/gcc/bin/ar.exe"
fi

# OpenSSL (vendored for SQLCipher) needs Locale::Maketext::Simple from Perl.
if [ -d "$ROOT/tools/perl5" ]; then
  PERL_ROOT="$ROOT"
  if command -v cygpath >/dev/null 2>&1; then
    PERL_ROOT="$(cygpath -w "$ROOT")"
  fi
  export PERL5LIB="$PERL_ROOT\\tools\\perl5${PERL5LIB:+;$PERL5LIB}"
fi
exec cargo "$@"
